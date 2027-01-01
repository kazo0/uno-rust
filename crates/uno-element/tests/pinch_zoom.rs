//! Zoomed content of a ScrollViewer (TREE-14, 13-06): where it stands, what a tap on it hits, how far
//! it scrolls, and the pinch of two fingers. Uno has no tests for a pinch; the ported zoom rows are in
//! `scroll_viewer_snap_zoom.rs`.
//!
//! [`place`] reads each place twice, from the transforms that the hit test uses and from the visuals
//! that make the picture, and both have to say the same.

mod support;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::scrolling::{ScrollBar, ScrollEventArgs, ScrollEventType, ScrollViewer};
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_box_item::ListBoxItem;
use uno_element::{
    Border, Button, ContentControl, Control, ControlTemplate, EventIndex, Flyout, FlyoutBase, Grid, ItemCollection,
    ItemsControl, ItemsPanelTemplate, ItemsPresenter, Popup, RoutedEventArgs, ScaleTransform, ScrollContentPresenter, StackPanel,
    TemplateContext, TemplateFactory, UIElement, VirtualizingStackPanel, VisualTreeHelper, prepare_frame,
    top_most_element_at,
    window_input,
};
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_SCROLLBAR_SCROLL, EVENT_UIELEMENT_HOLDING, EVENT_UIELEMENT_TAPPED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, PROP_SCROLLVIEWER_MAXZOOMFACTOR,
    PROP_SCROLLVIEWER_MINZOOMFACTOR, PROP_SCROLLVIEWER_ZOOMMODE,
    PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_RENDERTRANSFORM,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{Point, SizeF, Thickness};

type Element = Strong<DependencyObject>;

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn align(element: &DependencyObject, horizontal: i64, vertical: i64) {
    set(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(horizontal));
    set(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(vertical));
}

/// `element` with this size at the top left corner of its slot.
fn sized(element: Element, width: f64, height: f64) -> Element {
    support::set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    align(&element, 0, 0);
    element
}

fn margin(element: &DependencyObject, left: f64, top: f64, right: f64, bottom: f64) {
    support::set_thickness(element, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left, top, right, bottom });
}

fn border() -> Element {
    let border = Border::create();
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::create()));
    border
}

/// `children` with their left and top in a Grid of this size that can be hit.
fn grid(width: f64, height: f64, children: &[(&Element, f64, f64)]) -> Element {
    let grid = sized(Grid::create(), width, height);
    set(&grid, PROP_PANEL_BACKGROUND, Value::Object(SolidColorBrush::create()));
    for (child, left, top) in children {
        margin(child, *left, *top, 0.0, 0.0);
        support::append_child(&grid, child);
    }
    grid
}

fn templated(control: Element, template: fn(&mut TemplateContext) -> Element) -> Element {
    let template = ControlTemplate::create_for_target(control.type_index(), TemplateFactory::new(template));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
}

fn viewer_template(cx: &mut TemplateContext) -> Element {
    let root = Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    support::append_child(&root, &presenter);
    let bar = ScrollBar::create();
    cx.register_name("VerticalScrollBar", &bar).expect("VerticalScrollBar");
    support::append_child(&root, &bar);
    root
}

/// A ScrollViewer that pans on both axes and zooms, without inertia.
fn viewer(width: f64, height: f64, content: &Element) -> Element {
    let viewer = sized(templated(ScrollViewer::create(), viewer_template), width, height);
    ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("Content");
    set(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, Value::Enum(1));
    set(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, Value::Enum(1));
    set(&viewer, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(false));
    set(&viewer, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(1));
    viewer
}

fn settle(root: &support::TestRoot) {
    for _ in 0..8 {
        root.layout().expect("layout");
        root.pump();
    }
    draw(root);
}

/// A frame, which lays out and gives the visuals what the layout found.
fn draw(root: &support::TestRoot) {
    prepare_frame(&root.content_root(), 0).expect("frame");
}

fn load(content: &Element) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 800.0, height: 800.0 }, 1.0);
    root.set_content(content);
    settle(&root);
    root
}

fn change_view(viewer: &Element, x: Option<f64>, y: Option<f64>, zoom: Option<f32>) {
    ScrollViewer::change_view_with_animation(viewer, x, y, zoom, true).expect("ChangeView");
}

/// Where the point `(x, y)` of `element` stands in the window. The picture has to say the same.
#[track_caller]
fn place(element: &Element, (x, y): (f64, f64)) -> (f64, f64) {
    let m = UIElement::transform_to_visual(element, None);
    let place = (x * m.m11 + y * m.m21 + m.offset_x, x * m.m12 + y * m.m22 + m.offset_y);
    let m = UIElement::visual(element).total_matrix().map(f64::from);
    let drawn = (x * m[0] + y * m[4] + m[12], x * m[1] + y * m[5] + m[13]);
    assert_near(drawn, place, 0.01, "the picture, compared with the transforms");
    place
}

#[track_caller]
fn assert_near(actual: (f64, f64), expected: (f64, f64), tolerance: f64, what: &str) {
    assert!(
        (actual.0 - expected.0).abs() <= tolerance && (actual.1 - expected.1).abs() <= tolerance,
        "{what}: {actual:?}, expected {expected:?}"
    );
}

/// Whether a tap at this place in the window would reach `element` or something in it.
fn is_hit(root: &support::TestRoot, (x, y): (f64, f64), element: &Element) -> bool {
    let mut current = top_most_element_at(&root.content_root(), Point { x, y });
    while let Some(hit) = current {
        if hit.ptr_eq(element) {
            return true;
        }
        current = VisualTreeHelper::get_parent(&hit);
    }
    false
}

// ---- lists ----

/// The Fluent shape of a ListBox: a ScrollViewer around the ItemsPresenter.
fn list_template(cx: &mut TemplateContext) -> Element {
    let viewer = viewer(f64::NAN, f64::NAN, &ItemsPresenter::create());
    align(&viewer, 3, 3);
    cx.register_name("ScrollViewer", &viewer).expect("ScrollViewer");
    viewer
}

const ROW: f64 = 30.0;

/// A ListBox of 200 x 300 with `count` rows of 30 px, which scrolls by items.
struct List {
    list: Element,
}

impl List {
    fn new(count: usize) -> List {
        fn panel(cx: &mut TemplateContext) -> Element {
            cx.ctx().and_then(|ctx| ctx.downcast_ref::<Element>()).cloned().expect("the panel")
        }
        let list = sized(templated(ListBox::create(), list_template), 200.0, 300.0);
        let factory = TemplateFactory::with_context(panel, Rc::new(VirtualizingStackPanel::create()));
        ItemsControl::set_items_panel(&list, Some(&ItemsPanelTemplate::create(factory))).expect("ItemsPanel");
        let items = ItemsControl::items(&list);
        for _ in 0..count {
            let item = templated(ListBoxItem::create(), |_| border());
            support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, ROW);
            ItemCollection::append(&items, Value::Object(item));
        }
        List { list }
    }

    fn viewer(&self) -> Element {
        Control::template_root(&self.list).expect("ScrollViewer")
    }

    fn row(&self, index: u32) -> Element {
        ItemsControl::container_from_index(&self.list, index).unwrap_or_else(|| {
            panic!("row {index} is out of sight: the list stands at {}", ScrollViewer::vertical_offset(&self.viewer()))
        })
    }

    /// How far the top of the row stands below the top of the list, and how high it is, on the screen.
    #[track_caller]
    fn stands(&self, index: u32) -> (f64, f64) {
        let row = self.row(index);
        let top = place(&row, (0.0, 0.0)).1;
        (top - place(&self.list, (0.0, 0.0)).1, place(&row, (0.0, ROW)).1 - top)
    }

    fn realized(&self) -> Vec<u32> {
        let count = ItemCollection::size(&ItemsControl::items(&self.list));
        (0..count).filter(|index| ItemsControl::container_from_index(&self.list, *index).is_some()).collect()
    }
}

// ---- Task 1: the picture, the hit test and the range ----

/// Content of 400 px at zoom 2 in a view of 300 px ends at offset 500, and the arrange goes there too.
#[test]
fn zoomed_content_shows_its_last_pixel() {
    let content = grid(400.0, 400.0, &[]);
    let viewer = viewer(300.0, 300.0, &content);
    let root = load(&viewer);
    change_view(&viewer, Some(500.0), Some(500.0), Some(2.0));
    settle(&root);
    assert_eq!((ScrollViewer::horizontal_offset(&viewer), ScrollViewer::vertical_offset(&viewer)), (500.0, 500.0));
    assert_near(place(&content, (400.0, 400.0)), (300.0, 300.0), 0.01, "ChangeView: the lower right corner");

    let bar = Control::get_template_child(&viewer, "VerticalScrollBar").expect("scroll bar");
    for (value, bottom) in [(100.0, 700.0), (500.0, 300.0)] {
        let mut args = RoutedEventArgs::new();
        args.set_payload(ScrollEventArgs { scroll_event_type: ScrollEventType::ThumbTrack, new_value: value });
        uno_element::raise_direct_event(&bar, EventIndex(EVENT_SCROLLBAR_SCROLL), &mut args);
        settle(&root);
        assert_near(place(&content, (400.0, 400.0)), (300.0, bottom), 0.01, "the thumb");
    }
}

/// The presenter clips its content, so what is outside the view is not drawn and cannot be tapped.
#[test]
fn a_point_outside_the_view_hits_no_zoomed_content() {
    let content = grid(400.0, 400.0, &[]);
    let viewer = viewer(300.0, 300.0, &content);
    let page = grid(800.0, 800.0, &[(&viewer, 200.0, 200.0)]);
    let root = load(&page);
    for (zoom, offset) in [(1.0, 50.0), (2.0, 250.0)] {
        change_view(&viewer, Some(offset), Some(offset), Some(zoom));
        settle(&root);
        assert!(is_hit(&root, (210.0, 210.0), &content), "inside, zoom {zoom}");
        for point in [(190.0, 210.0), (210.0, 190.0), (510.0, 210.0), (210.0, 510.0)] {
            assert!(!is_hit(&root, point, &content), "{point:?} is outside, zoom {zoom}");
        }
    }
}

/// Between the call that sets the zoom and the next layout both still show the old one.
#[test]
fn the_picture_and_the_hit_test_agree_before_the_layout() {
    let button = sized(border(), 20.0, 20.0);
    let content = grid(400.0, 400.0, &[(&button, 100.0, 100.0)]);
    let viewer = viewer(300.0, 300.0, &content);
    let root = load(&viewer);
    let mut last = place(&button, (0.0, 0.0));
    for (zoom, expected) in [(2.0, (200.0, 200.0)), (0.5, (100.0, 100.0)), (1.0, (100.0, 100.0))] {
        change_view(&viewer, None, None, Some(zoom));
        assert_near(place(&button, (0.0, 0.0)), last, 0.01, "before the layout");
        settle(&root);
        last = place(&button, (0.0, 0.0));
        assert_near(last, expected, 0.01, "after the layout");
        assert!(is_hit(&root, (last.0 + 1.0, last.1 + 1.0), &button), "zoom {zoom}");
        assert!(!is_hit(&root, (last.0 - 1.0, last.1 - 1.0), &button), "zoom {zoom}");
    }
}

/// Zoomed content is one picture with its margin, however it is aligned, and a smaller one stands in
/// the middle. At zoom 1 the layout places it, as before.
#[test]
fn zoomed_content_keeps_its_margin_and_stands_in_the_middle() {
    let mut wrong = Vec::new();
    let mut check = |what: String, actual: (f64, f64), expected: (f64, f64)| {
        if (actual.0 - expected.0).abs() > 0.01 || (actual.1 - expected.1).abs() > 0.01 {
            wrong.push(format!("{what}: {actual:?}, expected {expected:?}"));
        }
    };
    // Explicit size, each alignment: 100 px and margins of 10 and 30 px in a view of 300 px.
    for alignment in 0..4 {
        let content = sized(border(), 100.0, 100.0);
        align(&content, alignment, alignment);
        margin(&content, 10.0, 10.0, 30.0, 30.0);
        let viewer = viewer(300.0, 300.0, &content);
        let root = load(&viewer);
        for zoom in [0.5, 2.0] {
            change_view(&viewer, None, None, Some(zoom));
            settle(&root);
            let zoom = f64::from(zoom);
            let left = (300.0 - 140.0 * zoom) / 2.0 + 10.0 * zoom;
            check(format!("alignment {alignment}, zoom {zoom}"), place(&content, (0.0, 0.0)), (left, left));
        }
        change_view(&viewer, Some(1000.0), Some(1000.0), Some(4.0));
        settle(&root);
        let end = 300.0 - 30.0 * 4.0;
        check(format!("alignment {alignment}, the end at zoom 4"), place(&content, (100.0, 100.0)), (end, end));
        change_view(&viewer, None, None, Some(1.0));
        settle(&root);
        let left = 10.0 + [0.0, 80.0, 160.0, 80.0][alignment as usize];
        check(format!("alignment {alignment}, zoom 1 again"), place(&content, (0.0, 0.0)), (left, left));
    }
    // A StackPanel that is as wide as the view, because it stretches, and not as its content wants.
    let content = StackPanel::create();
    support::append_child(&content, &sized(border(), 100.0, 100.0));
    let viewer = viewer(300.0, 300.0, &content);
    let root = load(&viewer);
    assert_eq!(UIElement::render_size(&content).width, 300.0);
    change_view(&viewer, None, None, Some(0.5));
    settle(&root);
    check("stretched, zoom 0.5".into(), place(&content, (0.0, 0.0)), (75.0, 75.0));
    change_view(&viewer, Some(300.0), Some(300.0), Some(2.0));
    settle(&root);
    assert_eq!(ScrollViewer::horizontal_offset(&viewer), 300.0);
    check("stretched, the end at zoom 2".into(), place(&content, (300.0, 300.0)), (300.0, 300.0));
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_item_panel_is_hit_where_it_is_drawn() {
    let list = List::new(100);
    let root = load(&list.list);
    change_view(&list.viewer(), None, None, Some(2.0));
    settle(&root);
    assert_eq!(ScrollViewer::zoom_factor(&list.viewer()), 2.0, "the factor is stored");
    for index in [0, 3, 9] {
        assert_eq!(list.stands(index), (f64::from(index) * ROW, ROW), "row {index}");
        assert!(is_hit(&root, (100.0, f64::from(index) * ROW + 15.0), &list.row(index)), "row {index}");
    }
}

#[test]
fn a_scrolled_list_with_a_stored_zoom_stands_at_its_rows() {
    let list = List::new(100);
    let root = load(&list.list);
    change_view(&list.viewer(), None, Some(10.0), None);
    settle(&root);
    let rows = list.realized();
    assert_eq!(list.stands(10), (0.0, ROW));
    change_view(&list.viewer(), None, None, Some(2.0));
    settle(&root);
    assert_eq!(ScrollViewer::vertical_offset(&list.viewer()), 10.0);
    assert_eq!(list.stands(10), (0.0, ROW), "row 10 stands at the top edge");
    assert_eq!(list.stands(19), (270.0, ROW), "and row 19 at the lower one");
    assert_eq!(list.realized(), rows, "the view holds as many rows as at zoom 1");

    let hand = Hand::on(&root);
    hand.down(1, (100.0, 200.0));
    hand.by(1, 0.0, -10.0);
    hand.by(1, 0.0, -30.0);
    settle(&root);
    assert_near(list.stands(11), (0.0, ROW), 0.5, "a finger of 30 px moves it by a row");
    hand.up(1);
}

/// At zoom 0.5 the count of the items was halved, and half of the list could not be reached.
#[test]
fn a_list_with_a_stored_small_zoom_reaches_its_last_row() {
    let list = List::new(100);
    let root = load(&list.list);
    let viewer = list.viewer();
    let height = ScrollViewer::scrollable_height(&viewer);
    assert_eq!(height, 90.0);
    change_view(&viewer, None, None, Some(0.5));
    settle(&root);
    assert_eq!(ScrollViewer::scrollable_height(&viewer), height);

    change_view(&viewer, None, Some(90.0), None);
    settle(&root);
    assert_eq!(list.stands(99), (270.0, ROW), "ChangeView");
    settle(&root);
    assert_eq!(list.stands(99), (270.0, ROW), "and it stays there");

    // Zoom and offset in one call.
    change_view(&viewer, None, Some(0.0), Some(1.0));
    settle(&root);
    change_view(&viewer, None, Some(90.0), Some(0.5));
    settle(&root);
    assert_eq!(list.stands(99), (270.0, ROW), "ChangeView with the zoom");

    change_view(&viewer, None, Some(0.0), None);
    settle(&root);
    let bar = Control::get_template_child(&viewer, "VerticalScrollBar").expect("scroll bar");
    let mut args = RoutedEventArgs::new();
    args.set_payload(ScrollEventArgs { scroll_event_type: ScrollEventType::ThumbTrack, new_value: 90.0 });
    uno_element::raise_direct_event(&bar, EventIndex(EVENT_SCROLLBAR_SCROLL), &mut args);
    settle(&root);
    assert_eq!(list.stands(99), (270.0, ROW), "the thumb");

    change_view(&viewer, None, Some(85.0), None);
    settle(&root);
    let hand = Hand::on(&root);
    hand.down(1, (100.0, 280.0));
    hand.by(1, 0.0, -10.0);
    for _ in 0..5 {
        hand.by(1, 0.0, -50.0);
        settle(&root);
    }
    hand.up(1);
    settle(&root);
    assert_near(list.stands(99), (270.0, ROW), 0.5, "a finger");
}

/// The range of a list is a count of items also in the call that sets the zoom.
#[test]
fn a_zoom_that_is_set_on_a_long_list_leaves_its_offset() {
    let list = List::new(1000);
    let root = load(&list.list);
    let viewer = list.viewer();
    change_view(&viewer, None, Some(500.0), None);
    settle(&root);
    // A press ends what ChangeView asked for, which would bring the list back at the next layout.
    let hand = Hand::on(&root);
    hand.down(1, (100.0, 100.0));
    hand.up(1);
    change_view(&viewer, None, None, Some(2.0));
    settle(&root);
    assert_eq!(list.stands(500), (0.0, ROW), "the zoom alone");
    change_view(&viewer, None, Some(600.0), Some(0.5));
    settle(&root);
    assert_eq!(list.stands(600), (0.0, ROW), "with an offset");
}

#[test]
fn a_list_in_place_of_zoomed_content_has_no_zoom() {
    let viewer = viewer(200.0, 300.0, &grid(400.0, 400.0, &[]));
    let root = load(&viewer);
    change_view(&viewer, None, None, Some(2.0));
    settle(&root);

    let control = ItemsControl::create();
    fn panel(_cx: &mut TemplateContext) -> Element {
        VirtualizingStackPanel::create()
    }
    ItemsControl::set_items_panel(&control, Some(&ItemsPanelTemplate::create(TemplateFactory::new(panel)))).expect("ItemsPanel");
    for _ in 0..100 {
        ItemCollection::append(&ItemsControl::items(&control), Value::Object(sized(border(), 200.0, ROW)));
    }
    ContentControl::set_content(&viewer, Value::Object(control.clone())).expect("Content");
    draw(&root);
    let row = |index| ItemsControl::container_from_index(&control, index).expect("row");
    assert_near(place(&row(3), (0.0, ROW)), (0.0, 4.0 * ROW), 0.01, "the lower edge of row 3");
    let count = (0..100).filter(|index| ItemsControl::container_from_index(&control, *index).is_some()).count();
    settle(&root);
    assert_near(place(&row(3), (0.0, ROW)), (0.0, 4.0 * ROW), 0.01, "later too");
    assert!(count >= 10, "ten rows fill the view, not the five of zoom 2: {count}");
    assert_eq!(ScrollViewer::scrollable_height(&viewer), 90.0);
}

/// The same content element first with a StackPanel, which zooms, and then with a panel that does not.
#[test]
fn content_that_becomes_a_list_loses_its_scale() {
    let control = ItemsControl::create();
    for _ in 0..100 {
        ItemCollection::append(&ItemsControl::items(&control), Value::Object(sized(border(), 200.0, ROW)));
    }
    let viewer = viewer(200.0, 300.0, &control);
    let root = load(&viewer);
    change_view(&viewer, None, None, Some(2.0));
    settle(&root);
    assert_eq!(UIElement::visual(&control).scale()[0], 2.0);
    fn panel(_cx: &mut TemplateContext) -> Element {
        VirtualizingStackPanel::create()
    }
    ItemsControl::set_items_panel(&control, Some(&ItemsPanelTemplate::create(TemplateFactory::new(panel)))).expect("ItemsPanel");
    // The presenter does not hear of the new panel by itself.
    UIElement::invalidate_measure(&Control::get_template_child(&viewer, "ScrollContentPresenter").expect("presenter"));
    settle(&root);
    assert_eq!(UIElement::visual(&control).scale()[0], 1.0);
    let row = ItemsControl::container_from_index(&control, 3).expect("row");
    assert_near(place(&row, (0.0, ROW)), (0.0, 4.0 * ROW), 0.01, "the lower edge of row 3");
}

#[test]
fn flyouts_open_at_the_button_that_is_drawn() {
    let button = sized(border(), 40.0, 20.0);
    let content = grid(1000.0, 1000.0, &[(&button, 200.0, 300.0)]);
    let viewer = viewer(600.0, 600.0, &content);
    let root = load(&viewer);
    change_view(&viewer, Some(100.0), Some(200.0), Some(2.0));
    settle(&root);
    // Drawn from (300, 400) to (380, 440).
    let open = |context: bool| {
        let flyout = Flyout::create();
        Flyout::set_content(&flyout, Value::Object(sized(border(), 60.0, 60.0))).expect("Content");
        if context {
            set(&button, PROP_UIELEMENT_CONTEXTFLYOUT, Value::Object(flyout.clone()));
            let hand = Hand::on(&root);
            hand.right_click((340.0, 420.0));
        } else {
            FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
        }
        draw(&root);
        assert!(FlyoutBase::is_open(&flyout), "context: {context}");
        let popups = VisualTreeHelper::get_open_popups(&root.content_root());
        let presenter = Popup::child(&popups[0]).expect("presenter");
        let size = UIElement::render_size(&presenter);
        let (left, top) = place(&presenter, (0.0, 0.0));
        FlyoutBase::hide(&flyout);
        settle(&root);
        (left + f64::from(size.width) / 2.0, top + f64::from(size.height))
    };
    assert_near(open(false), (340.0, 396.0), 0.51, "above the middle of the button, with 4 px between");
    let (middle, bottom) = open(true);
    assert!((middle - 340.0).abs() < 40.0 && (bottom - 420.0).abs() < 80.0, "at the pointer: {middle}, {bottom}");
}

/// Content that stretches but fills less than its slot, like an Image that keeps its proportions.
#[test]
fn zoomed_content_that_does_not_fill_its_slot_shows_its_last_pixel() {
    let content = border();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_MAXHEIGHT, 150.0);
    let viewer = viewer(300.0, 300.0, &content);
    let root = load(&viewer);
    let size = UIElement::render_size(&content);
    assert_eq!((size.width, size.height), (300.0, 150.0));
    for (zoom, at, start, end) in [
        (3.0, 1000.0, (-600.0, -150.0), (300.0, 300.0)),
        (1.6, 0.0, (0.0, 30.0), (480.0, 270.0)),
        (0.4, 0.0, (90.0, 120.0), (210.0, 180.0)),
    ] {
        change_view(&viewer, Some(at), Some(at), Some(zoom));
        settle(&root);
        assert_near(place(&content, (0.0, 0.0)), start, 0.01, "the start");
        assert_near(place(&content, (300.0, 150.0)), end, 0.01, "the end");
    }
}

// ---- fingers ----

const MS: u64 = 1_000_000;

thread_local! {
    /// The time of the last event. It goes on from one [`Hand`] to the next.
    static NOW_MS: Cell<u64> = const { Cell::new(1000) };
}

/// The fingers on one window. Each event comes 8 ms after the one before it.
struct Hand<'a> {
    root: &'a support::TestRoot,
    places: RefCell<HashMap<u32, (f64, f64)>>,
    down: support::FingersDown,
}

impl Hand<'_> {
    fn on(root: &support::TestRoot) -> Hand<'_> {
        Hand { root, places: RefCell::default(), down: Default::default() }
    }

    fn send(&self, kind: InputKind, id: u32) {
        self.wait(8);
        let (x, y) = self.places.borrow()[&id];
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | self.down.primary_flag(kind, id);
        if matches!(kind, InputKind::PointerDown | InputKind::PointerMove) {
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = InputEvent::new(kind, NOW_MS.get() * MS)
            .with_pointer(id, PointerDeviceKind::Touch, x, y)
            .with_flags(flags);
        let event = if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) };
        window_input(&self.root.content_root(), &event).expect("input");
    }

    /// Lets time pass without an event.
    fn wait(&self, ms: u64) {
        NOW_MS.set(NOW_MS.get() + ms);
    }

    fn down(&self, id: u32, at: (f64, f64)) {
        self.places.borrow_mut().insert(id, at);
        self.send(InputKind::PointerDown, id);
    }

    fn to(&self, id: u32, at: (f64, f64)) {
        self.places.borrow_mut().insert(id, at);
        self.send(InputKind::PointerMove, id);
    }

    fn by(&self, id: u32, dx: f64, dy: f64) {
        let (x, y) = self.places.borrow()[&id];
        self.to(id, (x + dx, y + dy));
    }

    fn up(&self, id: u32) {
        self.send(InputKind::PointerUp, id);
    }

    /// Both fingers to these places at the same time.
    fn both_to(&self, first: (f64, f64), second: (f64, f64)) {
        self.to(1, first);
        NOW_MS.set(NOW_MS.get() - 8);
        self.to(2, second);
    }

    /// The fingers 1 and 2 beside `centre`, `distance` px apart.
    fn pinch_to(&self, (x, y): (f64, f64), distance: f64) {
        self.both_to((x - distance / 2.0, y), (x + distance / 2.0, y));
    }

    /// Puts two fingers down beside `centre` and starts the gesture: they are 120 px apart then.
    fn start_pinch(&self, (x, y): (f64, f64)) {
        self.down(1, (x - 50.0, y));
        self.down(2, (x + 50.0, y));
        self.pinch_to((x, y), 120.0);
        settle(self.root);
    }

    fn right_click(&self, (x, y): (f64, f64)) {
        use uno_host::input_event::UNO_INPUT_FLAG_RIGHT_BUTTON;
        for (kind, flags) in [
            (InputKind::PointerDown, UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON),
            (InputKind::PointerUp, 0),
        ] {
            self.wait(8);
            let event = InputEvent::new(kind, NOW_MS.get() * MS)
                .with_pointer(9, PointerDeviceKind::Mouse, x, y)
                .with_flags(flags | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY);
            window_input(&self.root.content_root(), &event).expect("input");
        }
        self.root.pump();
    }
}

// ---- Task 2: two fingers ----

/// The point of `element` that is drawn at this place in the window.
#[track_caller]
fn under(element: &Element, (x, y): (f64, f64)) -> (f64, f64) {
    let (ox, oy) = place(element, (0.0, 0.0));
    let (ax, ay) = place(element, (1000.0, 0.0));
    let (bx, by) = place(element, (0.0, 1000.0));
    let (ax, ay, bx, by) = ((ax - ox) / 1000.0, (ay - oy) / 1000.0, (bx - ox) / 1000.0, (by - oy) / 1000.0);
    let det = ax * by - ay * bx;
    let (x, y) = (x - ox, y - oy);
    ((x * by - y * bx) / det, (ax * y - ay * x) / det)
}

fn offsets(viewer: &Element) -> (f64, f64) {
    (ScrollViewer::horizontal_offset(viewer), ScrollViewer::vertical_offset(viewer))
}

/// The point of large content under this place in the window, by the numbers of the ScrollViewer: the
/// layout rounds the picture to whole pixels.
#[track_caller]
fn hold(viewer: &Element, at: (f64, f64)) -> (f64, f64) {
    let (zoom, offset, at) = (f64::from(ScrollViewer::zoom_factor(viewer)), offsets(viewer), under(viewer, at));
    ((offset.0 + at.0) / zoom, (offset.1 + at.1) / zoom)
}

/// Where the point that [`hold`] gave stands now, and that the picture shows it there.
#[track_caller]
fn stands(viewer: &Element, content: &Element, held: (f64, f64)) -> (f64, f64) {
    let (zoom, offset) = (f64::from(ScrollViewer::zoom_factor(viewer)), offsets(viewer));
    let at = place(viewer, (held.0 * zoom - offset.0, held.1 * zoom - offset.1));
    let (one, two) = (place(viewer, (0.0, 0.0)).1, place(viewer, (0.0, 1.0)).1);
    assert_near(place(content, held), at, 0.51 * (two - one).max(1.0), "the picture, compared with the offsets");
    at
}

/// Pinches from a start zoom to twice and half of it, in one step and in 20, and with a pan of the
/// centre. The content under the centre at the start has to be under it at the end.
fn check_pinch(what: &str, root: &support::TestRoot, viewer: &Element, content: &Element, wrong: &mut Vec<String>) {
    let centre = place(viewer, (180.0, 210.0));
    for (ratio, (dx, dy)) in [(2.0, (0.0, 0.0)), (0.5, (0.0, 0.0)), (2.0, (60.0, -20.0)), (0.5, (-20.0, 60.0))] {
        for steps in [1, 20] {
            change_view(viewer, Some(1800.0), Some(1700.0), Some(1.0));
            settle(root);
            let hand = Hand::on(root);
            hand.start_pinch(centre);
            let held = hold(viewer, centre);
            let start = f64::from(ScrollViewer::zoom_factor(viewer));
            for step in 1..=steps {
                let part = f64::from(step) / f64::from(steps);
                let at = (centre.0 + dx * part, centre.1 + dy * part);
                hand.pinch_to(at, 120.0 * (1.0 + (ratio - 1.0) * part));
                if step % 3 == 0 {
                    settle(root);
                }
            }
            settle(root);
            let zoom = f64::from(ScrollViewer::zoom_factor(viewer)) / start;
            let end = (centre.0 + dx, centre.1 + dy);
            let stands = stands(viewer, content, held);
            let is_right = (zoom - ratio).abs() < 0.01
                && (stands.0 - end.0).abs() < 0.1
                && (stands.1 - end.1).abs() < 0.1;
            if !is_right {
                wrong.push(format!(
                    "{what}, to {ratio} in {steps} steps with a pan of {dx}, {dy}: \
                     the point stands at {stands:?}, expected {end:?}; zoom {zoom}"
                ));
            }
            hand.up(1);
            hand.up(2);
            settle(root);
        }
    }
}

#[test]
fn the_point_between_the_fingers_stays() {
    let mut wrong = Vec::new();
    let new = || {
        let content = grid(4000.0, 4000.0, &[]);
        (viewer(400.0, 400.0, &content), content)
    };

    let (area, content) = new();
    let root = load(&area);
    check_pinch("in the corner of the window", &root, &area, &content, &mut wrong);

    let (area, content) = new();
    let root = load(&grid(800.0, 800.0, &[(&area, 200.0, 150.0)]));
    check_pinch("200 px from the edge", &root, &area, &content, &mut wrong);

    for scale in [0.5, 1.5] {
        let (area, content) = new();
        let transform = ScaleTransform::create();
        ScaleTransform::set_scale_x(&transform, scale).expect("ScaleX");
        ScaleTransform::set_scale_y(&transform, scale).expect("ScaleY");
        set(&area, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(transform));
        let root = load(&grid(800.0, 800.0, &[(&area, 100.0, 100.0)]));
        check_pinch(&format!("scaled by {scale}"), &root, &area, &content, &mut wrong);
    }

    let (area, content) = new();
    set(&area, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(1));
    let root = load(&grid(800.0, 800.0, &[(&area, 200.0, 150.0)]));
    check_pinch("right to left", &root, &area, &content, &mut wrong);

    let (area, content) = new();
    let outer = viewer(700.0, 700.0, &grid(1000.0, 1000.0, &[(&area, 100.0, 100.0)]));
    let root = load(&outer);
    change_view(&outer, Some(100.0), Some(100.0), Some(1.5));
    settle(&root);
    check_pinch("in another zoomed one", &root, &area, &content, &mut wrong);
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!((ScrollViewer::zoom_factor(&outer), offsets(&outer)), (1.5, (100.0, 100.0)), "the outer one");
}

/// Many small steps end where one large step does, also at the smallest zoom factor.
#[test]
fn a_slow_pinch_does_not_drift() {
    for (from, side) in [(1.0, 4000.0), (0.5, 8000.0), (0.1, 40000.0)] {
        let content = grid(side, side, &[]);
        let area = viewer(400.0, 400.0, &content);
        let root = load(&area);
        change_view(&area, Some(1800.0), Some(1700.0), Some(from));
        settle(&root);
        let hand = Hand::on(&root);
        hand.start_pinch((180.0, 210.0));
        let held = hold(&area, (180.0, 210.0));
        for step in 1..=600 {
            hand.pinch_to((180.0, 210.0), 120.0 + f64::from(step) * 0.1);
        }
        settle(&root);
        let zoom = f64::from(ScrollViewer::zoom_factor(&area)) / f64::from(from);
        // The gesture starts with the first finger, at 110 px.
        assert!((zoom - 180.0 / 110.0).abs() < 0.001, "from 110 px to 180 at {from}: {zoom}");
        assert_near(stands(&area, &content, held), (180.0, 210.0), 0.1, "after 600 steps of 0.1 px");
    }
}

/// From 1 on a change up to 0.0001 counts as none, as in Uno. Below, it counts in relation to the factor.
#[test]
fn a_small_change_of_the_zoom_factor_by_the_app() {
    for (from, to, is_taken) in [
        (1.0_f32, 1.00005_f32, false),
        (1.0, 1.0002, true),
        (4.0, 4.00005, false),
        (4.0, 4.0002, true),
        (0.5, 0.50002, false),
        (0.5, 0.5002, true),
        (0.1, 0.100005, false),
        (0.1, 0.10005, true),
    ] {
        for by_change_view in [true, false] {
            let area = viewer(400.0, 400.0, &grid(4000.0, 4000.0, &[]));
            let root = load(&area);
            change_view(&area, None, None, Some(from));
            settle(&root);
            if by_change_view {
                change_view(&area, None, None, Some(to));
            } else {
                ScrollViewer::zoom_to_factor(&area, to).expect("ZoomToFactor");
            }
            settle(&root);
            let expected = if is_taken { to } else { from };
            assert_eq!(ScrollViewer::zoom_factor(&area), expected, "{from} to {to}, ChangeView: {by_change_view}");
        }
    }
}

#[test]
fn the_zoom_stops_at_its_limits_and_the_way_back_works_at_once() {
    let content = grid(4000.0, 4000.0, &[]);
    let area = viewer(400.0, 400.0, &content);
    set(&area, PROP_SCROLLVIEWER_MAXZOOMFACTOR, Value::F64(2.0));
    set(&area, PROP_SCROLLVIEWER_MINZOOMFACTOR, Value::F64(0.75));
    let root = load(&area);
    for (limit, there, further, back, factor) in [(2.0, 300.0, 390.0, 312.0, 1.6), (0.75, 80.0, 70.0, 84.0, 0.9)] {
        change_view(&area, Some(1800.0), Some(1700.0), Some(1.0));
        settle(&root);
        let hand = Hand::on(&root);
        hand.start_pinch((200.0, 200.0));
        hand.pinch_to((200.0, 200.0), there);
        settle(&root);
        assert_eq!(f64::from(ScrollViewer::zoom_factor(&area)), limit);
        hand.pinch_to((200.0, 200.0), further);
        settle(&root);
        assert_eq!(f64::from(ScrollViewer::zoom_factor(&area)), limit, "it stops");
        let held = hold(&area, (200.0, 200.0));
        // Across the line of the fingers, or the first one that moves brings them much closer.
        hand.pinch_to((200.0, 220.0), further);
        settle(&root);
        let zoom = f64::from(ScrollViewer::zoom_factor(&area));
        assert!((zoom - limit).abs() < 0.01, "{zoom}, expected {limit}");
        assert_near(stands(&area, &content, held), (200.0, 220.0), 0.1, "beyond the limit it only pans");
        hand.pinch_to((200.0, 220.0), back);
        settle(&root);
        let zoom = f64::from(ScrollViewer::zoom_factor(&area));
        assert!((zoom - factor).abs() < 0.01, "back at once: {zoom}, expected {factor}");
        assert_near(stands(&area, &content, held), (200.0, 220.0), 0.1, "and on the way back");
        hand.up(1);
        hand.up(2);
        settle(&root);
    }
}

/// The factor that a point is divided by is never below 0.1, whatever the app sets.
#[test]
fn a_pinch_at_the_smallest_zoom_keeps_its_point() {
    let content = grid(20_000.0, 20_000.0, &[]);
    let area = viewer(400.0, 400.0, &content);
    set(&area, PROP_SCROLLVIEWER_MINZOOMFACTOR, Value::F64(0.0));
    let root = load(&area);
    change_view(&area, Some(800.0), Some(800.0), Some(0.15));
    settle(&root);
    let hand = Hand::on(&root);
    hand.start_pinch((200.0, 200.0));
    let held = hold(&area, (200.0, 200.0));
    for distance in [60.0, 30.0, 60.0] {
        hand.pinch_to((200.0, 200.0), distance);
        settle(&root);
        let zoom = ScrollViewer::zoom_factor(&area);
        assert!((0.1..0.25).contains(&zoom), "{zoom}");
        assert_near(stands(&area, &content, held), (200.0, 200.0), 0.1, "the point");
    }
}

#[test]
fn a_pinch_shows_no_empty_space_beside_large_content() {
    let content = grid(1000.0, 1000.0, &[]);
    let area = viewer(400.0, 400.0, &content);
    let root = load(&area);
    for (offset, at) in [(0.0, (320.0, 320.0)), (600.0, (80.0, 80.0))] {
        change_view(&area, Some(offset), Some(offset), Some(1.0));
        settle(&root);
        let hand = Hand::on(&root);
        hand.start_pinch(at);
        for distance in [110.0, 90.0, 70.0, 55.0] {
            hand.pinch_to(at, distance);
            settle(&root);
            let (start, end) = (place(&content, (0.0, 0.0)), place(&content, (1000.0, 1000.0)));
            let zoom = ScrollViewer::zoom_factor(&area);
            let is_full = start.0.max(start.1) < 0.01 && end.0.min(end.1) > 399.99;
            assert!(is_full, "{zoom}: {start:?} {end:?}");
        }
        hand.up(1);
        hand.up(2);
        settle(&root);
    }
}

thread_local! {
    static HEARD: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn listen(element: &Element, event: u32, name: &'static &'static str) {
    extern "C" fn on_event(name: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        // SAFETY: `listen` passes a reference that lives as long as the program.
        let name = unsafe { *(name as *const &'static str) };
        HEARD.with_borrow_mut(|heard| heard.push(name));
    }
    UIElement::add_handler(element, EventIndex(event), on_event, std::ptr::from_ref(name) as *mut c_void, None, false);
}

/// Content that fits can be pinched. It stands in the middle, grows out of the view, and from then on
/// follows the fingers, also in the gesture that began with nothing to pan.
#[test]
fn small_content_can_be_pinched_and_grows_out_of_the_view() {
    let content = grid(100.0, 100.0, &[]);
    let area = viewer(400.0, 400.0, &content);
    let root = load(&grid(800.0, 800.0, &[(&area, 100.0, 100.0)]));
    assert_eq!(place(&content, (0.0, 0.0)), (100.0, 100.0), "at zoom 1 the layout places it");
    let hand = Hand::on(&root);
    hand.start_pinch((160.0, 160.0));
    assert!(ScrollViewer::zoom_factor(&area) > 1.0, "it zooms");
    // The step that is known: from the corner into the middle.
    assert_near(place(&content, (50.0, 50.0)), (300.0, 300.0), 0.51, "in the middle");
    hand.pinch_to((160.0, 160.0), 240.0);
    settle(&root);
    assert_near(place(&content, (50.0, 50.0)), (300.0, 300.0), 0.51, "still");
    for distance in [400.0, 600.0, 800.0] {
        hand.pinch_to((300.0, 300.0), distance);
    }
    settle(&root);
    assert!(ScrollViewer::zoom_factor(&area) > 6.0);
    let held = hold(&area, (300.0, 300.0));
    hand.pinch_to((330.0, 280.0), 820.0);
    settle(&root);
    assert_near(stands(&area, &content, held), (330.0, 280.0), 0.1, "larger than the view, it follows the centre");
}

#[test]
fn one_finger_on_small_content_is_a_tap_a_hold_or_a_pan_of_the_outer_one() {
    let content = grid(100.0, 100.0, &[]);
    listen(&content, EVENT_UIELEMENT_TAPPED, &"tapped");
    listen(&content, EVENT_UIELEMENT_HOLDING, &"holding");
    let area = viewer(300.0, 300.0, &content);
    let outer = viewer(400.0, 400.0, &grid(1000.0, 1000.0, &[(&area, 0.0, 100.0)]));
    let root = load(&outer);
    let hand = Hand::on(&root);
    hand.down(1, (50.0, 150.0));
    hand.up(1);
    assert_eq!(HEARD.take(), ["tapped"]);

    hand.wait(1000);
    root.pump_at((NOW_MS.get() + 8) * MS);
    hand.down(1, (50.0, 150.0));
    hand.wait(800);
    root.pump_at(NOW_MS.get() * MS);
    support::drain_posted_work();
    assert_eq!(HEARD.take(), ["holding"]);
    hand.up(1);
    HEARD.take();

    hand.wait(1000);
    hand.down(1, (50.0, 150.0));
    hand.by(1, 0.0, -10.0);
    let start = offsets(&outer).1;
    hand.by(1, 0.0, -40.0);
    settle(&root);
    assert_eq!((offsets(&outer).1 - start, offsets(&area)), (40.0, (0.0, 0.0)));
    hand.up(1);
    assert_eq!(HEARD.take(), [""; 0]);
}

#[test]
fn the_outer_one_gets_only_the_pan_that_is_left() {
    let content = grid(600.0, 600.0, &[]);
    let inner = viewer(300.0, 300.0, &content);
    set(&inner, PROP_SCROLLVIEWER_MAXZOOMFACTOR, Value::F64(2.0));
    let outer = viewer(400.0, 400.0, &grid(2000.0, 2000.0, &[(&inner, 200.0, 200.0)]));
    let root = load(&outer);
    change_view(&outer, Some(200.0), Some(200.0), None);
    change_view(&inner, Some(100.0), Some(100.0), None);
    settle(&root);
    let hand = Hand::on(&root);
    hand.start_pinch((150.0, 150.0));
    // Beyond the limit of the inner one: the outer one still gets no scale.
    for distance in [180.0, 240.0, 300.0, 360.0] {
        hand.pinch_to((150.0, 150.0), distance);
        settle(&root);
    }
    assert_eq!(ScrollViewer::zoom_factor(&inner), 2.0);
    assert_eq!((ScrollViewer::zoom_factor(&outer), offsets(&outer)), (1.0, (200.0, 200.0)), "a pinch without a pan");

    // Down to the start of the inner one, and 50 px further.
    let (left, top) = offsets(&inner);
    for step in 1..=50 {
        hand.pinch_to((150.0, 150.0 + (top + 50.0) * f64::from(step) / 50.0), 360.0);
    }
    settle(&root);
    assert_near(offsets(&inner), (left, 0.0), 0.5, "the inner one stands at its start");
    // Each finger that moves alone changes the distance a little, and with it the zoom.
    assert_near(offsets(&outer), (200.0, 150.0), 1.0, "the rest goes out");
    assert_eq!(ScrollViewer::zoom_factor(&outer), 1.0);
}

#[test]
fn without_zoom_two_fingers_pan() {
    let content = grid(1000.0, 1000.0, &[]);
    let inner = viewer(300.0, 300.0, &content);
    set(&inner, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(0));
    let root = load(&inner);
    change_view(&inner, Some(100.0), Some(100.0), None);
    settle(&root);
    let hand = Hand::on(&root);
    hand.start_pinch((150.0, 150.0));
    let start = offsets(&inner);
    hand.pinch_to((130.0, 110.0), 200.0);
    settle(&root);
    assert_eq!(ScrollViewer::zoom_factor(&inner), 1.0);
    assert_near(offsets(&inner), (start.0 + 20.0, start.1 + 40.0), 0.01, "they pan");

    // The scale it does not take is for one around it that zooms.
    let content = grid(1000.0, 1000.0, &[]);
    let inner = viewer(300.0, 300.0, &content);
    set(&inner, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(0));
    let outer = viewer(400.0, 400.0, &grid(1000.0, 1000.0, &[(&inner, 0.0, 0.0)]));
    let root = load(&outer);
    let hand = Hand::on(&root);
    hand.start_pinch((150.0, 150.0));
    let start = ScrollViewer::zoom_factor(&outer);
    hand.pinch_to((150.0, 150.0), 180.0);
    settle(&root);
    assert_eq!(ScrollViewer::zoom_factor(&inner), 1.0);
    assert!((ScrollViewer::zoom_factor(&outer) / start - 1.5).abs() < 0.001);
}

#[test]
fn two_fingers_pan_a_list_and_do_not_zoom_it() {
    let list = List::new(100);
    let root = load(&list.list);
    let hand = Hand::on(&root);
    hand.down(1, (60.0, 200.0));
    hand.down(2, (140.0, 200.0));
    hand.both_to((50.0, 200.0), (150.0, 200.0));
    hand.both_to((50.0, 190.0), (150.0, 190.0));
    settle(&root);
    let start = place(&list.row(3), (0.0, 0.0)).1;
    hand.both_to((20.0, 130.0), (180.0, 130.0));
    settle(&root);
    assert_eq!(ScrollViewer::zoom_factor(&list.viewer()), 1.0);
    assert_near((0.0, place(&list.row(3), (0.0, 0.0)).1), (0.0, start - 60.0), 0.51, "60 px");
}

/// Runs the coast of `viewer` to its end in frames of 16 ms.
fn coast(hand: &Hand, viewer: &Element) {
    for _ in 0..1000 {
        if !ScrollViewer::is_fling_running(viewer) {
            break;
        }
        hand.wait(16);
        hand.root.pump();
        prepare_frame(&hand.root.content_root(), NOW_MS.get() * MS).expect("frame");
    }
    assert!(!ScrollViewer::is_fling_running(viewer), "it ends");
    settle(hand.root);
}

#[test]
fn a_finger_in_zoomed_content_moves_a_list_by_its_own_distance() {
    let list = List::new(100);
    let content = grid(1000.0, 1000.0, &[(&list.list, 0.0, 0.0)]);
    let outer = viewer(700.0, 700.0, &content);
    let root = load(&outer);
    change_view(&outer, Some(0.0), Some(100.0), Some(2.0));
    settle(&root);
    let inner = list.viewer();
    for viewer in [&inner, &outer] {
        // Without inertia the movement of the release is lost.
        set(viewer, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(true));
    }
    let row = |index| place(&list.row(index), (0.0, 0.0)).1;
    let hand = Hand::on(&root);
    hand.down(1, (100.0, 300.0));
    hand.by(1, 0.0, -10.0);
    settle(&root);
    let start = row(5);
    hand.by(1, 0.0, -40.0);
    settle(&root);
    assert_near((0.0, row(5)), (0.0, start - 40.0), 0.51, "40 px of the finger");
    assert_near((0.0, ScrollViewer::vertical_offset(&inner)), (0.0, 20.0 / ROW), 0.01, "20 px of the list");
    assert_eq!(offsets(&outer), (0.0, 100.0));

    // The movement that comes with the release.
    let start = row(5);
    hand.places.borrow_mut().insert(1, (100.0, 230.0));
    hand.wait(100);
    hand.up(1);
    settle(&root);
    assert_near((0.0, row(5)), (0.0, start - 20.0), 0.51, "20 px with the release");

    // At the end of the list the rest goes to the outer one, in its own pixels.
    change_view(&inner, None, Some(90.0), None);
    settle(&root);
    let bottom = row(99);
    hand.down(1, (100.0, 400.0));
    hand.by(1, 0.0, -10.0);
    hand.by(1, 0.0, -40.0);
    settle(&root);
    assert_near((0.0, row(99)), (0.0, bottom - 40.0), 0.51, "the outer one moves on");
    assert_near(offsets(&outer), (0.0, 140.0), 0.51, "by 40 px");
    hand.places.borrow_mut().insert(1, (100.0, 330.0));
    hand.wait(100);
    hand.up(1);
    settle(&root);
    assert_near(offsets(&outer), (0.0, 160.0), 0.51, "and by 20 px with the release");

    // A flick: the list coasts with the speed of the finger on the screen, half of it in its own pixels.
    let flick = |zoom: f32| {
        change_view(&outer, Some(0.0), Some(0.0), Some(zoom));
        change_view(&inner, None, Some(0.0), None);
        settle(&root);
        let hand = Hand::on(&root);
        hand.down(1, (100.0, 280.0));
        for _ in 0..10 {
            hand.by(1, 0.0, -8.0);
        }
        root.layout().expect("layout");
        let start = ScrollViewer::vertical_offset(&inner);
        hand.up(1);
        assert!(ScrollViewer::is_fling_running(&inner), "it coasts at zoom {zoom}");
        coast(&hand, &inner);
        (ScrollViewer::vertical_offset(&inner) - start) * ROW
    };
    let (one, two) = (flick(1.0), flick(2.0));
    // The distance of a coast grows a little less than with the square of its speed.
    assert!(one > 100.0 && two < one / 2.0, "at half the speed less than half as far: {one} and {two}");
}

/// Both fingers go up by 4 px every 8 ms, the second one lifts 32 ms before the first.
fn coast_after_two_fingers(second: Option<f64>) -> f64 {
    let area = viewer(300.0, 300.0, &grid(300.0, 5000.0, &[]));
    set(&area, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(true));
    set(&area, PROP_SCROLLVIEWER_ZOOMMODE, Value::Enum(0));
    let root = load(&area);
    change_view(&area, None, Some(2000.0), None);
    settle(&root);
    let hand = Hand::on(&root);
    hand.down(1, (150.0, 200.0));
    if let Some(distance) = second {
        hand.down(2, (150.0, 200.0 + distance));
    }
    for _ in 0..12 {
        match second {
            None => hand.by(1, 0.0, -4.0),
            Some(distance) => {
                let y = hand.places.borrow()[&1].1 - 4.0;
                hand.both_to((150.0, y), (150.0, y + distance));
            }
        }
    }
    if second.is_some() {
        hand.up(2);
        NOW_MS.set(NOW_MS.get() - 8);
    }
    for _ in 0..4 {
        hand.by(1, 0.0, -4.0);
    }
    let start = offsets(&area).1;
    hand.up(1);
    coast(&hand, &area);
    offsets(&area).1 - start
}

#[test]
fn the_last_of_two_fingers_coasts_with_its_own_speed() {
    let alone = coast_after_two_fingers(None);
    assert!(alone > 50.0, "{alone}");
    let after = [60.0, -60.0].map(|distance| coast_after_two_fingers(Some(distance)));
    assert!(after.iter().all(|coast| (coast - alone).abs() < 15.0), "{after:?}, alone {alone}");
}

#[test]
fn a_finger_that_rests_after_a_pinch_starts_no_coast() {
    let area = viewer(400.0, 400.0, &grid(4000.0, 4000.0, &[]));
    set(&area, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, Value::Bool(true));
    let root = load(&area);
    for rest_ms in [0, 24, 200] {
        change_view(&area, Some(1000.0), Some(1000.0), Some(1.0));
        settle(&root);
        let hand = Hand::on(&root);
        hand.start_pinch((200.0, 200.0));
        for distance in [140.0, 170.0, 200.0, 240.0] {
            hand.pinch_to((200.0, 200.0), distance);
        }
        hand.up(1);
        settle(&root);
        let start = offsets(&area);
        hand.wait(rest_ms);
        hand.up(2);
        assert!(!ScrollViewer::is_fling_running(&area), "rested {rest_ms} ms");
        settle(&root);
        assert_eq!(offsets(&area), start, "rested {rest_ms} ms");
    }
}

#[test]
fn a_pinch_clicks_no_button() {
    let content = grid(1000.0, 1000.0, &[]);
    for left in [20.0, 220.0] {
        let button = sized(templated(Button::create(), |_| border()), 160.0, 160.0);
        margin(&button, left, 120.0, 0.0, 0.0);
        listen(&button, EVENT_BUTTONBASE_CLICK, &"click");
        support::append_child(&content, &button);
    }
    let area = viewer(400.0, 400.0, &content);
    let root = load(&area);
    let hand = Hand::on(&root);
    hand.down(1, (100.0, 200.0));
    hand.up(1);
    assert_eq!(HEARD.take(), ["click"], "a tap does");
    hand.wait(1000);
    hand.down(1, (150.0, 200.0));
    hand.down(2, (250.0, 200.0));
    for distance in [120.0, 130.0, 120.0, 100.0] {
        hand.pinch_to((200.0, 200.0), distance);
    }
    hand.up(1);
    hand.up(2);
    settle(&root);
    assert_eq!(HEARD.take(), [""; 0]);
}

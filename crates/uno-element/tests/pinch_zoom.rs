//! Zoomed content of a ScrollViewer (TREE-14, 13-06): where it stands, what a tap on it hits, how far
//! it scrolls, and the pinch of two fingers. Uno has no tests for a pinch; the ported zoom rows are in
//! `scroll_viewer_snap_zoom.rs`.
//!
//! [`place`] reads each place twice, from the transforms that the hit test uses and from the visuals
//! that make the picture, and both have to say the same.

mod support;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use uno_base::Strong;
use uno_element::scrolling::{ScrollBar, ScrollEventArgs, ScrollEventType, ScrollViewer};
use uno_element::selectors::list_box::ListBox;
use uno_element::selectors::list_box_item::ListBoxItem;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, EventIndex, Flyout, FlyoutBase, Grid, ItemCollection,
    ItemsControl, ItemsPanelTemplate, ItemsPresenter, Popup, RoutedEventArgs, ScrollContentPresenter, StackPanel,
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
    EVENT_SCROLLBAR_SCROLL, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
    PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_ISSCROLLINERTIAENABLED, PROP_SCROLLVIEWER_ZOOMMODE,
    PROP_UIELEMENT_CONTEXTFLYOUT,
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

/// The fingers on one window. Each event comes 8 ms after the one before it.
struct Hand<'a> {
    root: &'a support::TestRoot,
    now_ms: Cell<u64>,
    places: RefCell<HashMap<u32, (f64, f64)>>,
}

impl Hand<'_> {
    fn on(root: &support::TestRoot) -> Hand<'_> {
        Hand { root, now_ms: Cell::new(1000), places: RefCell::default() }
    }

    fn send(&self, kind: InputKind, id: u32) {
        self.wait(8);
        let (x, y) = self.places.borrow()[&id];
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if matches!(kind, InputKind::PointerDown | InputKind::PointerMove) {
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = InputEvent::new(kind, self.now_ms.get() * MS)
            .with_pointer(id, PointerDeviceKind::Touch, x, y)
            .with_flags(flags);
        let event = if kind == InputKind::PointerUp { event } else { event.with_pressure(1.0) };
        window_input(&self.root.content_root(), &event).expect("input");
    }

    /// Lets time pass without an event.
    fn wait(&self, ms: u64) {
        self.now_ms.set(self.now_ms.get() + ms);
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

    fn right_click(&self, (x, y): (f64, f64)) {
        use uno_host::input_event::UNO_INPUT_FLAG_RIGHT_BUTTON;
        for (kind, flags) in [
            (InputKind::PointerDown, UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON),
            (InputKind::PointerUp, 0),
        ] {
            self.wait(8);
            let event = InputEvent::new(kind, self.now_ms.get() * MS)
                .with_pointer(9, PointerDeviceKind::Mouse, x, y)
                .with_flags(flags | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY);
            window_input(&self.root.content_root(), &event).expect("input");
        }
        self.root.pump();
    }
}

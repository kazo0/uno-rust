//! Returning to the live tree starts a new layout (winui@14364e6c
//! uielement.cpp:1494, LayoutStorage.cpp:11-22, framework.cpp:1867-1878).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;

use support::TestRoot;
use uno_base::Strong;
use uno_element::commands::{AppBarButton, CommandBar, CommandBarOverflowPresenter};
use uno_element::repeater::{ItemsRepeater, StackLayout};
use uno_element::scrolling::ScrollViewer;
use uno_element::selectors::list_view::ListView;
use uno_element::{
    Border, ContentControl, Control, ControlTemplate, DataTemplate, DependencyObjectCollection,
    EntranceThemeTransition, Flyout, FlyoutBase, FrameworkElement, Grid, ItemCollection, ItemsControl,
    Popup, RoutedEventArgs, ScrollContentPresenter, StackPanel, TemplateFactory, TransitionCollection,
    UIElement, VisualState, VisualStateGroup, VisualStateManager, VisualTreeHelper, composition_target,
    theme_layer,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_styling::{ResourceDictionary, Setter, SetterBaseCollection, Style};
use uno_types::{Size, SizeF};

type Element = Strong<DependencyObject>;

fn window() -> TestRoot {
    TestRoot::new(SizeF { width: 200.0, height: 200.0 }, 1.0)
}

fn block(width: f64, height: f64) -> Element {
    let child = Border::create();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    child
}

thread_local! {
    static SIZES: RefCell<Vec<(Size, Size)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
    let size = args.size_changed().unwrap();
    SIZES.with_borrow_mut(|events| events.push((size.previous_size, size.new_size)));
}

fn watch(child: &Element) {
    UIElement::add_handler(child, FrameworkElement::SIZE_CHANGED, record, null_mut(), None, false);
}

#[test]
fn size_changed_comes_again_after_coming_back() {
    let root = window();
    let parent = Border::create();
    let child = block(50.0, 20.0);
    watch(&child);
    root.set_content(&parent);
    let expected = [(Size::default(), Size { width: 50.0, height: 20.0 })];
    for _ in 0..2 {
        Border::set_child(&parent, Some(&child)).unwrap();
        root.layout().unwrap();
        assert_eq!(SIZES.take(), expected);
        root.layout().unwrap();
        assert!(SIZES.take().is_empty());
        Border::set_child(&parent, None).unwrap();
    }
}

#[test]
fn an_element_moved_to_another_parent_has_its_new_place() {
    let root = window();
    let factory = SkiaDrawingFactory::load_default().unwrap();
    let panel = StackPanel::create();
    let first = block(200.0, 40.0);
    let second = block(200.0, 40.0);
    support::append_child(&panel, &first);
    support::append_child(&panel, &second);
    let child = block(200.0, 40.0);
    let brush = SolidColorBrush::from_string("#FF00FF00").unwrap();
    child.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(brush)).unwrap();
    Border::set_child(&first, Some(&child)).unwrap();
    root.set_content(&panel);
    let draw = |time| {
        let frame = composition_target::frame(&root.content_root(), &factory, time).unwrap();
        let mut target = factory.create_software_target(200, 200).unwrap();
        uno_composition::frame_snapshot::replay(&frame, target.session());
        let pixels = target.read_pixels();
        [20, 60].map(|y: usize| {
            let i = 4 * (200 * y + 20);
            pixels[i..i + 4] == [0, 255, 0, 255]
        })
    };
    assert_eq!(draw(0), [true, false]);
    Border::set_child(&first, None).unwrap();
    Border::set_child(&second, Some(&child)).unwrap();
    assert_eq!(draw(16_000_000), [false, true]);
    assert_eq!(UIElement::transform_to_visual(&child, None).offset_y, 40.0);
    assert_eq!(UIElement::render_size(&child).height, 40.0);
}

#[test]
fn a_layout_transition_of_a_returning_element_starts_where_win_ui_starts() {
    // LayoutTransition.cpp, OnLayoutChanged / ProcessLoadTrigger: after a layout away,
    // a new entrance starts at the new destination plus FromVerticalOffset.
    let root = window();
    let panel = StackPanel::create();
    let child = block(50.0, 20.0);
    let transitions = TransitionCollection::create();
    let entrance = EntranceThemeTransition::create();
    EntranceThemeTransition::set_from_vertical_offset(&entrance, 24.0).unwrap();
    TransitionCollection::add(&transitions, &entrance).unwrap();
    child.set_value(PropertyIndex(PROP_UIELEMENT_TRANSITIONS), Value::Object(transitions)).unwrap();
    let parent = Border::create();
    Border::set_child(&parent, Some(&child)).unwrap();
    support::append_child(&panel, &parent);
    root.set_content(&panel);
    let factory = SkiaDrawingFactory::load_default().unwrap();
    let frame = |time| composition_target::frame(&root.content_root(), &factory, time).unwrap();
    frame(0);
    frame(1_000_000_000);
    assert!(!uno_element::is_transitioning(&child));
    Border::set_child(&parent, None).unwrap();
    support::append_child(&panel, &block(200.0, 60.0));
    frame(1_016_000_000);
    support::append_child(&panel, &child);
    frame(1_032_000_000);
    assert!(uno_element::is_transitioning(&child));
    assert_eq!(UIElement::layout_slot(&child).unwrap().y, 60.0);
    let transform = theme_layer::transform(&child);
    let translation = PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEY);
    assert_eq!(transform.get_value(translation), Value::F64(24.0));
    frame(2_032_000_000);
    assert!(!uno_element::is_transitioning(&child));
    assert_eq!(UIElement::layout_slot(&child).unwrap().y, 60.0);
}

#[test]
fn a_flyout_that_opens_again_is_placed_once() {
    thread_local! {
        static PLACEMENTS: Cell<u32> = const { Cell::new(0) };
    }
    extern "C" fn placed(_: *mut c_void, _: *const DependencyObject, _: *const uno_props::PropertyChange) {
        PLACEMENTS.set(PLACEMENTS.get() + 1);
    }
    let root = window();
    let target = block(20.0, 20.0);
    root.set_content(&target);
    root.layout().unwrap();
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(block(40.0, 20.0))).unwrap();
    let mut first = None;
    for _ in 0..2 {
        FlyoutBase::show_at(&flyout, &target).unwrap();
        let popups = VisualTreeHelper::get_open_popups(&root.content_root());
        assert_eq!(popups.len(), 1);
        let popup = &popups[0];
        // No placement before SizeChanged. Reset the offset on close so that an
        // identical placement on reopening is observable as a property change.
        assert_eq!(Popup::horizontal_offset(popup), 0.0);
        let offset = PropertyIndex(PROP_POPUP_HORIZONTALOFFSET);
        let token = popup.register_property_changed_callback(offset, placed, null_mut());
        let presenter = Popup::child(popup).unwrap();
        let handler = UIElement::add_handler(&presenter, FrameworkElement::SIZE_CHANGED, record, null_mut(), None, false);
        root.layout().unwrap();
        root.pump();
        root.layout().unwrap();
        assert_eq!(PLACEMENTS.take(), 1);
        assert_eq!(SIZES.take().len(), 1);
        let position = (Popup::horizontal_offset(popup), Popup::vertical_offset(popup));
        assert_eq!(position.0, 80.0);
        assert_eq!(position, *first.get_or_insert(position));
        let actual = UIElement::transform_to_visual(&presenter, None);
        assert_eq!((actual.offset_x, actual.offset_y), position);
        popup.unregister_property_changed_callback(offset, token);
        UIElement::remove_handler(&presenter, handler);
        FlyoutBase::hide(&flyout);
        Popup::set_horizontal_offset(popup, 0.0).unwrap();
        root.layout().unwrap();
    }
}

fn overflow_bar() -> Element {
    let bar = CommandBar::create();
    let resources = ResourceDictionary::create();
    ResourceDictionary::insert(&resources, "CommandBarOverflowMaxWidth".into(), Value::F64(250.0));
    bar.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES), Value::Object(resources)).unwrap();
    let template = ControlTemplate::create(TemplateFactory::new(|cx| {
        let layout = Grid::create();
        cx.register_name("LayoutRoot", &layout).unwrap();
        let menu = block(100.0, 40.0);
        cx.register_name("OverflowContentRoot", &menu).unwrap();
        let presenter = CommandBarOverflowPresenter::create();
        cx.register_name("SecondaryItemsControl", &presenter).unwrap();
        let template = ControlTemplate::create(TemplateFactory::new(|_| {
            let root = Grid::create();
            let modes = VisualStateGroup::create_named("DisplayModeStates");
            for name in ["DisplayModeDefault", "FullWidthOpenDown", "FullWidthOpenUp"] {
                VisualStateGroup::add_state(&modes, &VisualState::create_named(name)).unwrap();
            }
            VisualStateManager::set_visual_state_groups(&root, &[modes]).unwrap();
            root
        }));
        Control::set_template(&presenter, Some(&template)).unwrap();
        Border::set_child(&menu, Some(&presenter)).unwrap();
        let popup = Popup::create();
        Popup::set_child(&popup, Some(&menu)).unwrap();
        cx.register_name("OverflowPopup", &popup).unwrap();
        support::append_child(&layout, &popup);
        layout
    }));
    Control::set_template(&bar, Some(&template)).unwrap();
    DependencyObjectCollection::append(&CommandBar::secondary_commands(&bar), Value::Object(AppBarButton::create())).unwrap();
    bar
}

#[test]
fn the_overflow_menu_of_a_command_bar_is_right_when_it_opens_again() {
    let root = window();
    let bar = overflow_bar();
    let panel = StackPanel::create();
    support::append_child(&panel, &bar);
    root.set_content(&panel);
    root.layout().unwrap();
    let menu = Control::get_template_child(&bar, "OverflowContentRoot").unwrap();
    let presenter = Control::get_template_child(&bar, "SecondaryItemsControl").unwrap();
    watch(&menu);
    for (width, expected) in [(200.0, "FullWidthOpenDown"), (300.0, "DisplayModeDefault")] {
        root.content_root().set_size(SizeF { width, height: 200.0 });
        root.layout().unwrap();
        CommandBar::set_is_open(&bar, true).unwrap();
        root.layout().unwrap();
        root.pump();
        root.layout().unwrap();
        assert!(Popup::is_open(&Control::get_template_child(&bar, "OverflowPopup").unwrap()));
        let template = Control::template_root(&presenter).unwrap();
        let group = &VisualStateManager::visual_state_groups(&template)[0];
        let state = VisualStateGroup::current_state(group).unwrap();
        assert_eq!(VisualState::name(&state).as_deref(), Some(expected));
        assert_eq!(SIZES.take(), [(Size::default(), Size { width: 100.0, height: 40.0 })]);
        CommandBar::set_is_open(&bar, false).unwrap();
        root.layout().unwrap();
    }
}

#[derive(Default)]
struct Rows {
    // A recycled container may remain in the live tree across many prepared items.
    events: Vec<u32>,
    handlers: std::collections::HashMap<usize, uno_element::HandlerToken>,
}

thread_local! {
    static ROWS: RefCell<Rows> = RefCell::default();
}

extern "C" fn resize(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    ROWS.with_borrow_mut(|rows| rows.events[ctx as usize] += 1);
    // A real measure invalidation on the first event. The second write is idempotent.
    support::set_f64(sender, PROP_FRAMEWORKELEMENT_MINWIDTH, 10.0);
}

extern "C" fn prepared(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
    use uno_element::repeater::ItemsRepeaterElementPreparedEventArgs;
    use uno_element::virtualization::modern_collection_base_panel_container_content_changing::ContainerContentChangingEventArgs;

    let row = if let Some(change) = args.payload::<ContainerContentChangingEventArgs>() {
        if change.in_recycle_queue() {
            return;
        }
        change.item_container()
    } else {
        ItemsRepeaterElementPreparedEventArgs::element(args.payload::<Element>().unwrap()).unwrap()
    };
    let key = std::ptr::from_ref(&*row).addr();
    ROWS.with_borrow_mut(|rows| {
        if let Some(token) = rows.handlers.remove(&key) {
            UIElement::remove_handler(&row, token);
        }
        let index = rows.events.len();
        rows.events.push(0);
        let token = UIElement::add_handler(&row, FrameworkElement::SIZE_CHANGED, resize, index as *mut c_void, None, false);
        rows.handlers.insert(key, token);
    });
}

fn scroll_rows(list_view: bool) {
    let root = window();
    let list = if list_view { ListView::create() } else { ItemsRepeater::create() };
    let items = if list_view { ItemsControl::items(&list) } else { ItemCollection::create() };
    for index in 0..1000 {
        ItemCollection::append(&items, Value::Str(format!("Row {index}").into()));
    }
    if list_view {
        let style = Style::create_for_target(TypeIndex(TYPE_LISTVIEWITEM));
        let height = Setter::create_with(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(20.0));
        SetterBaseCollection::add(&Style::setters(&style), &height).unwrap();
        ItemsControl::set_item_container_style(&list, Some(&style)).unwrap();
    } else {
        let template = DataTemplate::create(TemplateFactory::new(|_| {
            let row = StackPanel::create();
            support::set_f64(&row, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
            row
        }));
        ItemsRepeater::set_item_template(&list, Some(&template)).unwrap();
        ItemsRepeater::set_items_source(&list, Value::Object(items)).unwrap();
        ItemsRepeater::set_layout(&list, Some(&StackLayout::create())).unwrap();
    }
    let viewer = ScrollViewer::create();
    let template = ControlTemplate::create(TemplateFactory::new(|cx| {
        let presenter = ScrollContentPresenter::create();
        cx.register_name("ScrollContentPresenter", &presenter).unwrap();
        let border = Border::create();
        cx.register_name("Root", &border).unwrap();
        Border::set_child(&border, Some(&presenter)).unwrap();
        border
    }));
    Control::set_template(&viewer, Some(&template)).unwrap();
    ContentControl::set_content(&viewer, Value::Object(list.clone())).unwrap();
    support::set_enum(&viewer, PROP_SCROLLVIEWER_VERTICALSCROLLBARVISIBILITY, 1);
    support::set_enum(&viewer, PROP_SCROLLVIEWER_VERTICALSCROLLMODE, 1);
    let event = if list_view { EVENT_LISTVIEWBASE_CONTAINERCONTENTCHANGING } else { EVENT_ITEMSREPEATER_ELEMENTPREPARED };
    UIElement::add_handler(&list, uno_element::EventIndex(event), prepared, null_mut(), None, false);
    root.set_content(&viewer);
    for start in (0..=990).step_by(10) {
        let offset = f64::from(start * 20);
        ScrollViewer::change_view_with_animation(&viewer, None, Some(offset), None, true).unwrap();
        for _ in 0..3 {
            root.layout().unwrap();
            root.pump();
        }
        assert_eq!(ScrollViewer::vertical_offset(&viewer), offset);
        // A container may stay live while it is rebound to many data items.
        // Check every visible row, including those that never had to reenter.
        for index in start..start + 10 {
            let row = if list_view {
                ItemsControl::container_from_index(&list, index)
            } else {
                ItemsRepeater::try_get_element(&list, index as i32)
            }.unwrap();
            assert_eq!(UIElement::render_size(&row).height, 20.0);
            let key = std::ptr::from_ref(&*row).addr();
            assert!(ROWS.with_borrow(|rows| rows.handlers.contains_key(&key)), "row {index}");
            assert_eq!(row.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MINWIDTH)), Value::F64(10.0));
        }
        assert_eq!(uno_element::take_layout_error(), None);
    }
    let events = ROWS.take().events;
    println!("ListView={list_view}, {} entries, {} events", events.len(), events.iter().sum::<u32>());
    assert!(events.len() >= 1000);
    assert!(events.iter().all(|&count| count <= 2), "{events:?}");
}

#[test]
fn reused_items_do_not_make_a_layout_cycle() {
    scroll_rows(true);
    scroll_rows(false);
}

#[test]
fn a_zero_size_presenter_still_gets_its_target_point() {
    use uno_element::FlyoutShowOptions;
    use uno_types::PointF;

    let root = window();
    let target = Grid::create();
    root.set_content(&target);
    root.layout().unwrap();
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(block(0.0, 0.0))).unwrap();
    let options = FlyoutShowOptions::create();
    FlyoutShowOptions::set_position(&options, Some(PointF { x: 55.0, y: 75.0 })).unwrap();
    FlyoutBase::show_at_with_options(&flyout, Some(&target), Some(&options)).unwrap();
    root.layout().unwrap();
    let popup = &VisualTreeHelper::get_open_popups(&root.content_root())[0];
    assert_eq!(UIElement::render_size(&Popup::child(popup).unwrap()), SizeF::default());
    assert_eq!((Popup::horizontal_offset(popup), Popup::vertical_offset(popup)), (55.0, 75.0));
    FlyoutBase::hide(&flyout);
}

#[test]
fn a_capture_after_reentry_uses_the_new_layout() {
    let root = window();
    let parent = Border::create();
    let child = block(50.0, 20.0);
    Border::set_child(&parent, Some(&child)).unwrap();
    root.set_content(&parent);
    root.layout().unwrap();
    Border::set_child(&parent, None).unwrap();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 75.0);
    Border::set_child(&parent, Some(&child)).unwrap();
    assert_eq!(UIElement::render_size(&child), SizeF::default());
    assert_eq!(UIElement::layout_slot(&child), None);
    let factory = SkiaDrawingFactory::load_default().unwrap();
    let mut bitmap = uno_element::RenderTargetBitmap::new(&factory);
    let _ = bitmap.render_async(&child).unwrap();
    assert_eq!((bitmap.pixel_width(), bitmap.pixel_height()), (75, 20));
}

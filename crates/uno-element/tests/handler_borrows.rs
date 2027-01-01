//! A handler of an app may change the control that is calling it, and may do with its event what it
//! likes (OBJM-10, CO-16, CO-84): no borrow of the port is open while code of the app runs, and a
//! payload that is gone has a default.
//!
//! The handlers are `extern "C"` functions, so a panic below one ends the test process.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_element::repeater::{
    FlowLayout, ItemsRepeater, ItemsRepeaterElementPreparedEventArgs, LinedFlowLayout, StackLayout, UniformGridLayout,
};
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, Button, ContentControl, Control, ControlTemplate, DataTemplate, EventIndex, FrameworkElement, HandlerToken, ItemCollection,
    RoutedEventArgs, ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, UIElement, prepare_frame, window_input,
};
use uno_host::input_event::{
    InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_ITEMSREPEATER_ELEMENTCLEARING, EVENT_ITEMSREPEATER_ELEMENTPREPARED, PROP_BORDER_BACKGROUND,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_BORDER,
    PROP_ITEMSREPEATER_VERTICALCACHELENGTH, TYPE_BUTTON, TYPE_SCROLLVIEWER,
};
use uno_props::{
    ClassVTable, DependencyObject, SolidColorBrush, UnhandledExceptionEventArgs, Value, handler_nesting,
};
use uno_styling::application::Application;
use uno_types::{RectF, SizeF};

type Element = Strong<DependencyObject>;

const MS: u64 = 1_000_000;
const PREPARED: u32 = EVENT_ITEMSREPEATER_ELEMENTPREPARED;

// ---- handlers that are closures ----

type Action = Rc<dyn Fn(&Element, &mut RoutedEventArgs)>;

thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// What the template root with an arrange of its own does in the next one.
    static IN_ARRANGE: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

extern "C" fn run_action(ctx: *mut c_void, sender: &DependencyObject, args: &mut RoutedEventArgs) {
    let action = ACTIONS.with_borrow(|actions| Rc::clone(&actions[ctx.addr()]));
    let sender = uno_base::Weak::from_ref(sender).upgrade().expect("a live sender");
    action(&sender, args);
}

fn on(element: &Element, event: u32, action: impl Fn(&Element, &mut RoutedEventArgs) + 'static) -> HandlerToken {
    let index = ACTIONS.with_borrow_mut(|actions| {
        actions.push(Rc::new(action));
        actions.len() - 1
    });
    UIElement::add_handler(element, EventIndex(event), run_action, std::ptr::without_provenance_mut(index), None, false)
}

/// `action` at the first ElementPrepared of the item `index`.
fn at_prepared(repeater: &Element, index: i32, action: impl FnOnce(&Element) + 'static) {
    let action = Cell::new(Some(action));
    on(repeater, PREPARED, move |repeater, args| {
        if index_of(args) == index
            && let Some(action) = action.take()
        {
            action(repeater);
        }
    });
}

fn index_of(args: &RoutedEventArgs) -> i32 {
    ItemsRepeaterElementPreparedEventArgs::index(args.payload::<Element>().expect("the payload"))
}

extern "C" fn keep_report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
}

#[track_caller]
fn assert_one_report() {
    let reports = REPORTS.take();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("ItemsRepeater"), "{reports:?}");
}

// ---- repeaters ----

/// Keeps the reports for the app in [`REPORTS`].
fn listen_to_reports() {
    thread_local! {
        static LISTENS: Cell<bool> = const { Cell::new(false) };
    }
    if !LISTENS.replace(true) {
        Application::add_unhandled_exception(keep_report, null_mut());
    }
}

fn window() -> TestRoot {
    listen_to_reports();
    TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0)
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("set_value");
}

fn arrange_with_action(element: &DependencyObject, rect: RectF) -> SizeF {
    // An element that the repeater put aside is arranged too, far away.
    let in_use = element.parent().is_some_and(|parent| ItemsRepeater::get_element_index(&parent, element) >= 0);
    if in_use && let Some(action) = IN_ARRANGE.take() {
        action();
    }
    Border::class_vtable().find_arrange_override().expect("the arrange of a Border")(element, rect)
}

/// A Border of the app that runs [`IN_ARRANGE`].
static ACTING_BORDER: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BORDER),
    base: Some(Border::class_vtable()),
    arrange_override: Some(arrange_with_action),
    ..ClassVTable::EMPTY
};

fn recipe(cx: &mut TemplateContext) -> Element {
    let number = cx.ctx().and_then(|ctx| ctx.downcast_ref::<u32>().copied()).expect("the number");
    let border = DependencyObject::with_type(TypeIndex(TYPE_BORDER), &ACTING_BORDER);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, f64::from(number));
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    border
}

/// A template whose elements are `number` wide and 20 high.
fn template(number: u32) -> Element {
    DataTemplate::create(TemplateFactory::with_context(recipe, Rc::new(number)))
}

fn set_template(repeater: &Element, number: u32) {
    ItemsRepeater::set_item_template(repeater, Some(&template(number))).expect("ItemTemplate");
}

fn texts(items: &[&str]) -> Value {
    let collection = ItemCollection::create();
    for item in items {
        ItemCollection::append(&collection, Value::Str((*item).into()));
    }
    Value::Object(collection)
}

fn grid_layout() -> Element {
    let layout = UniformGridLayout::create();
    UniformGridLayout::set_min_item_width(&layout, 50.0).expect("MinItemWidth");
    UniformGridLayout::set_min_item_height(&layout, 20.0).expect("MinItemHeight");
    layout
}

/// A repeater with the items a, b and c and the template 10.
fn repeater(layout: &Element) -> Element {
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_layout(&repeater, Some(layout)).expect("Layout");
    ItemsRepeater::set_items_source(&repeater, texts(&["a", "b", "c"])).expect("ItemsSource");
    set_template(&repeater, 10);
    repeater
}

/// The item and the width of each element that has a size, in the order of the items.
fn shown(repeater: &Element) -> Vec<(String, u32)> {
    (0..50)
        .map_while(|index| ItemsRepeater::try_get_element(repeater, index))
        .filter(|element| UIElement::render_size(element).height > 0.0)
        .map(|element| {
            let text = match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)) {
                Value::Str(text) => text.to_string(),
                other => format!("{other:?}"),
            };
            let Value::F64(width) = element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)) else {
                panic!("a width")
            };
            (text, width as u32)
        })
        .collect()
}

fn all(items: &[&str], width: u32) -> Vec<(String, u32)> {
    items.iter().map(|item| ((*item).to_owned(), width)).collect()
}

fn top(element: &Element) -> f64 {
    UIElement::transform_to_visual(element, None).offset_y
}

/// When [`change_during_layout`] makes the change.
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    /// The anchor is there, the other elements are not.
    FirstPrepared,
    /// The layout asked its element manager for the element.
    SecondPrepared,
    /// In the arrange of the first element.
    Arrange,
}

const ALWAYS: [When; 3] = [When::FirstPrepared, When::SecondPrepared, When::Arrange];

/// Runs `change` in a layout, and then the rest of the same layout.
fn change_during_layout(repeater: &Element, when: When, change: impl FnOnce(&Element) + 'static) -> TestRoot {
    let root = window();
    root.set_content(repeater);
    let done = Rc::new(Cell::new(false));
    let seen = Rc::clone(&done);
    let change = move |repeater: &Element| {
        seen.set(true);
        change(repeater);
    };
    if when == When::Arrange {
        let repeater = repeater.clone();
        IN_ARRANGE.set(Some(Box::new(move || change(&repeater))));
    } else {
        at_prepared(repeater, i32::from(when == When::SecondPrepared), change);
    }
    root.layout().expect("layout");
    assert!(done.get(), "the handler ran");
    assert!(REPORTS.take().is_empty() && handler_nesting::stops() == 0);
    root
}

// ---- a repeater that is changed while it is laid out ----

/// Without a template the items themselves are the elements, and `ItemTemplate` is really empty.
#[test]
fn the_first_template_may_come_during_the_layout() {
    for (when, layout) in [
        (When::SecondPrepared, StackLayout::create()),
        (When::FirstPrepared, StackLayout::create()),
        (When::SecondPrepared, grid_layout()),
    ] {
        let repeater = ItemsRepeater::create();
        ItemsRepeater::set_layout(&repeater, Some(&layout)).expect("Layout");
        let items = ItemCollection::create();
        for _ in 0..3 {
            let item = Border::create();
            support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
            ItemCollection::append(&items, Value::Object(item));
        }
        ItemsRepeater::set_items_source(&repeater, Value::Object(items)).expect("ItemsSource");
        let _root = change_during_layout(&repeater, when, |repeater| set_template(repeater, 20));
        assert_eq!(shown(&repeater).iter().map(|(_, width)| *width).collect::<Vec<_>>(), [20, 20, 20]);
    }
}

/// The port itself sets a template for items that are no elements and have none. That one counts at
/// once: no item is prepared more often than with a template of the app.
#[test]
fn items_without_a_template_are_not_prepared_again() {
    let root = window();
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, texts(&["a", "b", "c"])).expect("ItemsSource");
    let prepared = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&prepared);
    on(&repeater, PREPARED, move |_, args| seen.borrow_mut().push(index_of(args)));
    root.set_content(&repeater);
    root.layout().expect("layout");
    // The first 0 is from the measure that had no viewport yet.
    assert_eq!(*prepared.borrow(), [0, 0, 1, 2]);
    assert!(ItemsRepeater::item_template(&repeater).is_some());
}

/// An element, and after it an item that needs the template of the port.
#[test]
fn a_source_may_have_elements_and_other_items() {
    let root = window();
    let repeater = ItemsRepeater::create();
    let items = ItemCollection::create();
    let item = Border::create();
    support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    ItemCollection::append(&items, Value::Object(item.clone()));
    for text in ["b", "c"] {
        ItemCollection::append(&items, Value::Str(text.into()));
    }
    ItemsRepeater::set_items_source(&repeater, Value::Object(items)).expect("ItemsSource");
    root.set_content(&repeater);
    root.layout().expect("layout");
    // As in WinUI, the repeater has a template from now on, and it is for every item.
    for index in 0..3 {
        let element = ItemsRepeater::try_get_element(&repeater, index).expect("an element");
        assert_eq!(element.type_index(), TypeIndex(uno_meta::tables::TYPE_TEXTBLOCK), "{index}");
    }
    assert!(item.parent().is_none());
}

#[test]
fn a_later_template_may_come_during_the_layout() {
    for when in ALWAYS {
        for layout in [StackLayout::create(), grid_layout()] {
            let repeater = repeater(&layout);
            let _root = change_during_layout(&repeater, when, |repeater| set_template(repeater, 20));
            assert_eq!(shown(&repeater), all(&["a", "b", "c"], 20), "{when:?}");
        }
    }
}

#[test]
fn another_source_may_come_during_the_layout() {
    for when in ALWAYS {
        let repeater = repeater(&StackLayout::create());
        let root = change_during_layout(&repeater, when, |repeater| {
            ItemsRepeater::set_items_source(repeater, texts(&["d", "e"])).expect("ItemsSource");
        });
        assert_eq!(shown(&repeater), all(&["d", "e"], 10), "{when:?}");
        // The new collection is heard.
        let Value::Object(items) = repeater.get_value(PropertyIndex(uno_meta::tables::PROP_ITEMSREPEATER_ITEMSSOURCE)) else {
            panic!("the source")
        };
        ItemCollection::append(&items, Value::Str("f".into()));
        root.layout().expect("layout");
        assert_eq!(shown(&repeater), all(&["d", "e", "f"], 10));
    }
}

#[test]
fn another_layout_may_come_during_the_layout() {
    for when in ALWAYS {
        let repeater = repeater(&StackLayout::create());
        let _root = change_during_layout(&repeater, when, |repeater| {
            ItemsRepeater::set_layout(repeater, Some(&grid_layout())).expect("Layout");
        });
        assert_eq!(shown(&repeater), all(&["a", "b", "c"], 10), "{when:?}");
        let second = ItemsRepeater::try_get_element(&repeater, 1).expect("an element");
        assert_eq!(top(&second), 0.0, "side by side, {when:?}");
    }
}

/// Two changes in one handler are applied in the order in which they were written, and of two
/// changes of one property the last one wins.
#[test]
fn a_source_and_a_template_may_come_in_one_handler() {
    for when in ALWAYS {
        let repeater = repeater(&StackLayout::create());
        let _root = change_during_layout(&repeater, when, |repeater| {
            set_template(repeater, 15);
            ItemsRepeater::set_items_source(repeater, texts(&["d", "e"])).expect("ItemsSource");
            set_template(repeater, 20);
        });
        assert_eq!(shown(&repeater), all(&["d", "e"], 20), "{when:?}");
    }
}

/// An edit of the old source and then another source: the old one is not heard any more.
#[test]
fn an_edit_and_then_another_source_may_come_in_one_handler() {
    let repeater = ItemsRepeater::create();
    let Value::Object(old) = texts(&["a", "b", "c"]) else { unreachable!() };
    ItemsRepeater::set_items_source(&repeater, Value::Object(old.clone())).expect("ItemsSource");
    set_template(&repeater, 10);
    let edited = old.clone();
    let root = change_during_layout(&repeater, When::FirstPrepared, move |repeater| {
        ItemCollection::remove_at(&edited, 0).expect("remove");
        ItemsRepeater::set_items_source(repeater, texts(&["d", "e"])).expect("ItemsSource");
    });
    assert_eq!(shown(&repeater), all(&["d", "e"], 10));
    ItemCollection::clear(&old);
    root.layout().expect("layout");
    assert_eq!(shown(&repeater), all(&["d", "e"], 10));
}

#[test]
fn a_property_may_become_empty_during_the_layout() {
    for when in ALWAYS {
        let without_source = repeater(&StackLayout::create());
        let _root = change_during_layout(&without_source, when, |repeater| {
            ItemsRepeater::set_items_source(repeater, Value::Null).expect("ItemsSource");
        });
        assert!(shown(&without_source).is_empty() && ItemsRepeater::items_source_view(&without_source).is_none());

        // The default layout is a StackLayout.
        let without_layout = repeater(&grid_layout());
        let _root = change_during_layout(&without_layout, when, |repeater| {
            ItemsRepeater::set_layout(repeater, None).expect("Layout");
        });
        assert_eq!(shown(&without_layout), all(&["a", "b", "c"], 10));
        assert_eq!(top(&ItemsRepeater::try_get_element(&without_layout, 1).expect("an element")), 20.0);

        // The default template is a TextBlock.
        let without_template = repeater(&StackLayout::create());
        let _root = change_during_layout(&without_template, when, |repeater| {
            ItemsRepeater::set_item_template(repeater, None).expect("ItemTemplate");
        });
        let first = ItemsRepeater::try_get_element(&without_template, 0).expect("an element");
        assert_eq!(first.type_index(), TypeIndex(uno_meta::tables::TYPE_TEXTBLOCK), "{when:?}");
    }
}

// ---- a repeater that is changed in every pass ----

/// Each ElementPrepared sets a new template, `limit` times.
fn change_every_time(repeater: &Element, limit: u32) -> (HandlerToken, Rc<Cell<u32>>) {
    let calls = Rc::new(Cell::new(0));
    let seen = Rc::clone(&calls);
    let token = on(repeater, PREPARED, move |repeater, _| {
        if seen.get() < limit {
            seen.set(seen.get() + 1);
            assert!(seen.get() <= 10_000, "this does not end");
            set_template(repeater, 20 + seen.get());
        }
    });
    (token, calls)
}

fn button_template(_: &mut TemplateContext) -> Element {
    let root = Border::create();
    set(&root, PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")));
    root
}

fn click_at(root: &TestRoot, x: f64, y: f64) {
    for (kind, pressed) in [(InputKind::PointerMove, false), (InputKind::PointerDown, true), (InputKind::PointerUp, false)] {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if pressed {
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, MS).with_flags(flags);
        window_input(&root.content_root(), &event).expect("valid input event");
    }
}

#[track_caller]
fn assert_something_is_shown(repeater: &Element) {
    assert!(!shown(repeater).is_empty(), "the repeater shows nothing");
}

#[test]
fn runaway_template_in_every_prepared() {
    for layout in [StackLayout::create(), grid_layout()] {
        let root = window();
        let stops = handler_nesting::stops();
        let panel = StackPanel::create();
        let button = Button::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template));
        Control::set_template(&button, Some(&template)).expect("Template");
        support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
        let clicks = Rc::new(Cell::new(0));
        let seen = Rc::clone(&clicks);
        on(&button, EVENT_BUTTONBASE_CLICK, move |_, _| seen.set(seen.get() + 1));
        let repeater = repeater(&layout);
        let (token, calls) = change_every_time(&repeater, u32::MAX);
        support::append_child(&panel, &button);
        support::append_child(&panel, &repeater);
        root.set_content(&panel);

        prepare_frame(&root.content_root(), 0).expect("the frame is drawn");
        assert_eq!(handler_nesting::stops() - stops, 1);
        assert_one_report();
        assert_something_is_shown(&repeater);
        assert!(calls.get() < 250, "{} calls in the first frame", calls.get());

        for frame in 1..=10 {
            if frame == 1 {
                click_at(&root, 20.0, 20.0);
            }
            root.pump();
            assert_eq!(clicks.get(), 1, "the button hears of the click");
            let before = calls.get();
            prepare_frame(&root.content_root(), frame * 16 * MS).expect("the frame is drawn");
            assert!(calls.get() - before <= 6, "one change in each frame, {} calls", calls.get() - before);
            assert_something_is_shown(&repeater);
        }
        assert!(REPORTS.take().is_empty(), "one report");

        assert!(UIElement::remove_handler(&repeater, token));
        for frame in 11..14 {
            root.pump();
            prepare_frame(&root.content_root(), frame * 16 * MS).expect("the frame is drawn");
        }
        assert_eq!(shown(&repeater), all(&["a", "b", "c"], 20 + calls.get()), "the last template");
        assert!(!root.has_posted_work());

        // The next one is counted from the beginning.
        let (token, _) = change_every_time(&repeater, 5);
        set_template(&repeater, 300);
        prepare_frame(&root.content_root(), 15 * 16 * MS).expect("the frame is drawn");
        assert_eq!(shown(&repeater), all(&["a", "b", "c"], 25));
        assert!(REPORTS.take().is_empty() && UIElement::remove_handler(&repeater, token));
    }
}

/// The arrange of an element sets a new template, `limit` times: once in each pass.
fn change_in_every_arrange(repeater: &Element, limit: u32, calls: Rc<Cell<u32>>) {
    let repeater = repeater.clone();
    IN_ARRANGE.set(Some(Box::new(move || {
        if calls.get() < limit {
            calls.set(calls.get() + 1);
            assert!(calls.get() <= 10_000, "this does not end");
            set_template(&repeater, 20 + calls.get());
            change_in_every_arrange(&repeater, limit, calls);
        }
    })));
}

/// 30 passes that the pass before caused are allowed, the next one is reported.
#[test]
fn runaway_begins_after_thirty_passes() {
    for (passes, in_arrange) in [(30, false), (31, false), (30, true), (31, true)] {
        let case = format!("{passes} passes, in arrange: {in_arrange}");
        let root = window();
        let repeater = repeater(&StackLayout::create());
        ItemsRepeater::set_items_source(&repeater, texts(&["a"])).expect("ItemsSource");
        // A StackLayout asks twice for the first element of all, so the first pass has two changes.
        let changes = if in_arrange { passes } else { passes + 1 };
        let calls = if in_arrange {
            let calls = Rc::new(Cell::new(0));
            change_in_every_arrange(&repeater, changes, Rc::clone(&calls));
            calls
        } else {
            change_every_time(&repeater, changes).1
        };
        root.set_content(&repeater);
        root.layout().expect("layout");
        assert_eq!(calls.get(), changes, "{case}");
        let stopped = passes > 30;
        assert_eq!(REPORTS.take().len(), usize::from(stopped), "{case}");
        assert_eq!(shown(&repeater), all(&["a"], 20 + changes - u32::from(stopped)), "{case}: the frame");
        root.pump();
        root.layout().expect("layout");
        assert_eq!(shown(&repeater), all(&["a"], 20 + changes), "{case}: the next frame");
        assert!(REPORTS.take().is_empty());
        IN_ARRANGE.take();
    }
}

/// Without a queue the change that waits comes with the next measure.
#[test]
fn runaway_without_a_dispatcher_keeps_the_change() {
    listen_to_reports();
    let repeater = repeater(&StackLayout::create());
    ItemsRepeater::set_items_source(&repeater, texts(&["a"])).expect("ItemsSource");
    // Two changes in the first pass and one in each of the others.
    let (_, calls) = change_every_time(&repeater, 32);
    let size = SizeF { width: 400.0, height: 300.0 };
    let pass = || {
        UIElement::invalidate_measure(&repeater);
        UIElement::measure(&repeater, size);
        UIElement::arrange(&repeater, RectF { x: 0.0, y: 0.0, width: size.width, height: size.height });
    };
    for _ in 0..31 {
        pass();
    }
    assert_eq!((calls.get(), REPORTS.take().len()), (32, 1));
    assert_eq!(shown(&repeater), all(&["a"], 51));
    pass();
    assert_eq!(shown(&repeater), all(&["a"], 52));
}

/// A StackLayout gives up after 60 measures without a LayoutUpdated. A repeater that has many of them
/// behind it must not be empty when the changes come.
#[test]
fn runaway_template_after_forty_measures() {
    for endless in [true, false] {
        let root = window();
        let stops = handler_nesting::stops();
        let panel = StackPanel::create();
        let repeater = repeater(&StackLayout::create());
        ItemsRepeater::set_items_source(&repeater, Value::Null).expect("ItemsSource");
        let sibling = Border::create();
        support::set_f64(&sibling, PROP_FRAMEWORKELEMENT_HEIGHT, 1.0);
        let (rounds, target, calls) = (Cell::new(0), repeater.clone(), Rc::new(Cell::new(0)));
        let seen = Rc::clone(&calls);
        on(&sibling, FrameworkElement::SIZE_CHANGED.0, move |sibling, _| {
            rounds.set(rounds.get() + 1);
            // Each round has two measures.
            if rounds.get() < 20 {
                support::set_f64(sibling, PROP_FRAMEWORKELEMENT_HEIGHT, f64::from(1 + rounds.get()));
                UIElement::invalidate_measure(&target);
            } else if rounds.get() == 20 {
                let (_, counted) = change_every_time(&target, if endless { u32::MAX } else { 1 });
                let seen = Rc::clone(&seen);
                on(&target, PREPARED, move |_, _| seen.set(counted.get()));
                ItemsRepeater::set_items_source(&target, texts(&["a", "b"])).expect("ItemsSource");
            }
        });
        support::append_child(&panel, &sibling);
        support::append_child(&panel, &repeater);
        root.set_content(&panel);
        prepare_frame(&root.content_root(), 0).expect("the frame is drawn");
        assert!(calls.get() > 0, "the handler ran");
        let result = (handler_nesting::stops() - stops, shown(&repeater).is_empty());
        assert_eq!(result, (u32::from(endless), false), "stops and empty, endless: {endless}");
        if endless {
            assert_one_report();
        } else {
            assert_eq!(shown(&repeater), all(&["a", "b"], 21));
            assert!(REPORTS.take().is_empty());
        }
    }
}

// ---- a collection that is changed by the handlers of its repeater ----

fn scroll_viewer_template(cx: &mut TemplateContext) -> Element {
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    let root = Border::create();
    Border::set_child(&root, Some(&presenter)).expect("Child");
    root
}

/// A ScrollViewer that fills the window, with a repeater for the items 0 to 1999 in it.
struct Scrolled {
    root: TestRoot,
    viewer: Element,
    repeater: Element,
    items: Element,
}

fn scrolled(layout: &Element) -> Scrolled {
    let repeater = repeater(layout);
    set_template(&repeater, 50);
    set(&repeater, PROP_ITEMSREPEATER_VERTICALCACHELENGTH, Value::F64(0.5));
    let items = ItemCollection::create();
    for number in 0..2000 {
        ItemCollection::append(&items, text(&number.to_string()));
    }
    ItemsRepeater::set_items_source(&repeater, Value::Object(items.clone())).expect("ItemsSource");
    let viewer = ScrollViewer::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(&viewer, Some(&template)).expect("Template");
    ContentControl::set_content(&viewer, Value::Object(repeater.clone())).expect("Content");
    listen_to_reports();
    let root = TestRoot::new(SizeF { width: 400.0, height: 100.0 }, 1.0);
    Scrolled { root, viewer, repeater, items }
}

fn scroll_to(viewer: &Element, offset: f64) {
    ScrollViewer::change_view_with_animation(viewer, None, Some(offset), None, true).expect("a finite offset");
}

impl Scrolled {
    fn show(&self) {
        self.root.set_content(&self.viewer);
        self.settle();
    }

    fn settle(&self) {
        for _ in 0..3 {
            self.root.layout().expect("layout");
            self.root.pump();
        }
    }

    /// Each element shows the item of its index, each item once, and the viewport has no gap.
    #[track_caller]
    fn assert_shows_the_collection(&self, case: &str) {
        let count = ItemCollection::size(&self.items);
        let viewport = UIElement::render_size(&self.viewer).height.min(count as f32 * 20.0);
        let (mut rows, mut elements) = (Vec::new(), Vec::new());
        for index in 0..count {
            let Some(element) = ItemsRepeater::try_get_element(&self.repeater, index as i32) else {
                if rows.is_empty() { continue } else { break }
            };
            assert_eq!(
                element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)),
                ItemCollection::get_at(&self.items, index).expect("an item"),
                "{case}: the item {index}"
            );
            assert!(!elements.iter().any(|other: &Element| other.ptr_eq(&element)), "{case}: {index} twice");
            rows.push(top(&element));
            elements.push(element);
        }
        assert!(ItemsRepeater::try_get_element(&self.repeater, count as i32).is_none(), "{case}: too many");
        let columns = rows.iter().filter(|row| **row == rows[0]).count() as u32;
        let end = viewport.min(count.div_ceil(columns.max(1)) as f32 * 20.0);
        for y in (0..end as i32).step_by(10) {
            let y = f64::from(y) + 1.0;
            assert!(rows.iter().any(|row| (*row..*row + 20.0).contains(&y)), "{case}: a gap at {y}: {rows:?}");
        }
    }
}

fn text(text: &str) -> Value {
    Value::Str(text.into())
}

type Edit = (&'static str, fn(&DependencyObject));

/// An edit of an item that is not there any more does nothing.
const EDITS: [Edit; 9] = [
    ("nothing", |_| ()),
    ("insert at 0", |items| { ItemCollection::insert_at(items, 0, text("new")).ok(); }),
    ("insert at 2", |items| { ItemCollection::insert_at(items, 2, text("new")).ok(); }),
    ("remove the first", |items| { ItemCollection::remove_at(items, 0).ok(); }),
    ("remove the next ones", |items| {
        for _ in 0..3 {
            ItemCollection::remove_at(items, 3).ok();
        }
    }),
    ("replace two", |items| {
        ItemCollection::set_at(items, 1, text("new")).ok();
        ItemCollection::set_at(items, 4, text("newer")).ok();
    }),
    ("keep two", |items| {
        while ItemCollection::size(items) > 2 {
            ItemCollection::remove_at_end(items).ok();
        }
    }),
    ("clear", |items| ItemCollection::clear(items)),
    ("other items", |items| {
        ItemCollection::clear(items);
        for item in ["x", "y", "z"] {
            ItemCollection::append(items, text(item));
        }
    }),
];

fn layouts() -> [(&'static str, Element); 4] {
    let flow = FlowLayout::create();
    let lines = LinedFlowLayout::create();
    LinedFlowLayout::set_line_height(&lines, 20.0).expect("LineHeight");
    [("stack", StackLayout::create()), ("grid", grid_layout()), ("flow", flow), ("lines", lines)]
}

/// What a handler does: it edits the items, reads the elements and scrolls.
fn act(edit: Edit, scroll: Option<f64>, scene: &Scrolled) -> impl Fn(&Element) + 'static + use<> {
    let (items, viewer) = (scene.items.clone(), scene.viewer.clone());
    move |repeater| {
        edit.1(&items);
        for index in 0..40 {
            if let Some(element) = ItemsRepeater::try_get_element(repeater, index) {
                assert_eq!(ItemsRepeater::get_element_index(repeater, &element), index);
            }
        }
        if let Some(offset) = scroll {
            scroll_to(&viewer, offset);
        }
    }
}

#[test]
fn an_element_prepared_handler_may_change_the_collection() {
    for edit in EDITS {
        for scroll in [None, Some(400.0)] {
            for at in [0, 1, 4] {
                for (name, layout) in layouts() {
                    let scene = scrolled(&layout);
                    at_prepared(&scene.repeater, at, act(edit, scroll, &scene));
                    scene.show();
                    let case = format!("{name}, {}, {scroll:?}, at {at}", edit.0);
                    scene.assert_shows_the_collection(&case);
                }
            }
        }
    }
}

/// What makes elements leave, another offset or an edit of the app, and where the handler scrolls to.
type Cause = (&'static str, fn(&Scrolled), Option<f64>);

#[test]
fn an_element_clearing_handler_may_change_the_collection() {
    let causes: [Cause; 4] = [
        ("scroll", |scene| scroll_to(&scene.viewer, 4000.0), None),
        ("remove", |scene| ItemCollection::remove_at(&scene.items, 1).expect("RemoveAt"), Some(400.0)),
        ("replace", |scene| ItemCollection::set_at(&scene.items, 1, text("set")).expect("SetAt"), None),
        ("clear", |scene| ItemCollection::clear(&scene.items), Some(400.0)),
    ];
    for (cause, run, scroll) in causes {
        for edit in EDITS {
            for (name, layout) in layouts() {
                let scene = scrolled(&layout);
                scene.show();
                let action = Cell::new(Some(act(edit, scroll, &scene)));
                let calls = Rc::new(Cell::new(0));
                let seen = Rc::clone(&calls);
                on(&scene.repeater, EVENT_ITEMSREPEATER_ELEMENTCLEARING, move |repeater, _| {
                    seen.set(seen.get() + 1);
                    if let Some(action) = action.take() {
                        action(repeater);
                    }
                });
                run(&scene);
                scene.settle();
                let case = format!("{cause}, {name}, {}, {scroll:?}", edit.0);
                // A LinedFlowLayout lets an item that is gone fade out before it is cleared.
                assert!(calls.get() > 0 || name == "lines" && cause != "scroll", "{case}: the handler ran");
                scene.assert_shows_the_collection(&case);
            }
        }
    }
}

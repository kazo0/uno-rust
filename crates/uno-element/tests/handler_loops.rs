//! Loops that start again at the same level because of a handler of the app (OBJM-10, CO-85). The
//! guard against nested handlers does not see them, so each loop counts its rounds: 250 are allowed,
//! then the app gets one error and the window can still be used.
//!
//! A handler here gives up after [`MOST_CALLS`], so that a test also ends when the limit is missing.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_binding::{BindingSource, PropertyPathListener};
use uno_element::dropdowns::combo_box::ComboBox;
use uno_element::repeater::{ItemsRepeater, StackLayout};
use uno_element::selectors::list_view::ListView;
use uno_element::selectors::list_view_base::ListViewBase;
use uno_element::selectors::selector;
use uno_element::selectors::selector_item::SelectorItem;
use uno_element::{
    Border, Button, CollectionChange, ContentControl, ContentPresenter, ContentRoot, Control, ControlTemplate,
    DataTemplate, EventIndex, FrameworkElement, Grid, ItemCollection, ItemsControl, ItemsPresenter, Panel, Popup,
    RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, UIElement, UIElementCollection, prepare_frame,
    update_layout, window_input,
};
use uno_host::input_event::{
    InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_SELECTOR_SELECTIONCHANGED, PROP_BORDER_BACKGROUND, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_SELECTOR_SELECTEDITEM, TYPE_BUTTON,
    TYPE_COMBOBOX, TYPE_COMBOBOXITEM, TYPE_LISTVIEWITEM,
};
use uno_props::{DependencyObject, SolidColorBrush, UnhandledExceptionEventArgs, Value, handler_nesting};
use uno_styling::application::Application;
use uno_styling::{Setter, SetterBaseCollection, Style};
use uno_types::SizeF;

type Element = Strong<DependencyObject>;

const MS: u64 = 1_000_000;
const MOST_CALLS: u32 = 10_000;
/// `MAX_HANDLER_ROUNDS`, written out, so that a change of the limit is seen here.
const ROUNDS: usize = 250;

// ---- handlers that are closures ----

type Action = Rc<dyn Fn(&Element)>;
type Observer = Rc<dyn Fn(CollectionChange, u32)>;

thread_local! {
    static ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
    static OBSERVERS: RefCell<Vec<Observer>> = const { RefCell::new(Vec::new()) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// What the app does when it hears of a stop.
    static ON_REPORT: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

extern "C" fn run_action(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    let action = ACTIONS.with_borrow(|actions| Rc::clone(&actions[ctx.addr()]));
    action(&uno_base::Weak::from_ref(sender).upgrade().expect("a live sender"));
}

fn on(element: &Element, event: EventIndex, action: impl Fn(&Element) + 'static) {
    let index = ACTIONS.with_borrow_mut(|actions| {
        actions.push(Rc::new(action));
        actions.len() - 1
    });
    UIElement::add_handler(element, event, run_action, std::ptr::without_provenance_mut(index), None, false);
}

extern "C" fn run_observer(ctx: *mut c_void, change: CollectionChange, index: u32) {
    let observer = OBSERVERS.with_borrow(|observers| Rc::clone(&observers[ctx.addr()]));
    observer(change, index);
}

fn observer_context(observer: impl Fn(CollectionChange, u32) + 'static) -> *mut c_void {
    let index = OBSERVERS.with_borrow_mut(|observers| {
        observers.push(Rc::new(observer));
        observers.len() - 1
    });
    std::ptr::without_provenance_mut(index)
}

fn observe(items: &Element, observer: impl Fn(CollectionChange, u32) + 'static) {
    ItemCollection::add_vector_changed(items, run_observer, observer_context(observer));
}

extern "C" fn keep_report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
    if let Some(action) = ON_REPORT.take() {
        action();
    }
}

fn on_report(action: impl FnOnce() + 'static) {
    ON_REPORT.set(Some(Box::new(action)));
}

#[track_caller]
fn assert_one_report(names: &str) {
    let reports = REPORTS.take();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains(names), "{reports:?}");
}

#[track_caller]
fn assert_no_report() {
    let reports = REPORTS.take();
    assert!(reports.is_empty(), "{reports:?}");
}

fn window() -> TestRoot {
    thread_local! {
        static LISTENS: Cell<bool> = const { Cell::new(false) };
    }
    if !LISTENS.replace(true) {
        Application::add_unhandled_exception(keep_report, null_mut());
    }
    TestRoot::new(SizeF { width: 400.0, height: 300.0 }, 1.0)
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("set_value");
}

fn add_child(panel: &Element, child: &Element) {
    UIElementCollection::append(&Panel::children(panel).expect("children"), Value::Object(child.clone()))
        .expect("append");
}

fn child_count(panel: &Element) -> u32 {
    UIElementCollection::size(&Panel::children(panel).expect("children"))
}

fn click(root: &TestRoot, element: &Element) {
    let place = UIElement::transform_to_visual(element, None);
    let size = UIElement::render_size(element);
    let (x, y) = (place.offset_x + f64::from(size.width) / 2.0, place.offset_y + f64::from(size.height) / 2.0);
    for (kind, pressed) in [(InputKind::PointerMove, false), (InputKind::PointerDown, true), (InputKind::PointerUp, false)] {
        let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        if pressed {
            flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        }
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, MS).with_flags(flags);
        window_input(&root.content_root(), &event).expect("valid input event");
    }
}

fn blue_border(_: &mut TemplateContext) -> Element {
    let border = Border::create();
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")));
    border
}

/// A Button, and how many times it was clicked.
fn button() -> (Element, Rc<Cell<u32>>) {
    let button = Button::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(blue_border));
    Control::set_template(&button, Some(&template)).expect("Template");
    support::set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    let clicks = Rc::new(Cell::new(0));
    let seen = Rc::clone(&clicks);
    on(&button, EventIndex(EVENT_BUTTONBASE_CLICK), move |_| seen.set(seen.get() + 1));
    (button, clicks)
}

// ---- Loaded ----

/// Elements whose Loaded handler adds the next one.
struct Chain {
    /// Gets the new elements; `None`: the element that was just loaded gets them.
    panel: Option<Element>,
    /// New elements for each handler.
    fan: u32,
    /// Elements that may still be added.
    left: Cell<u32>,
    loaded: RefCell<Vec<Element>>,
}

impl Chain {
    fn new(panel: Option<&Element>, left: u32) -> Rc<Chain> {
        Chain::with_fan(panel, left, 1)
    }

    fn with_fan(panel: Option<&Element>, left: u32, fan: u32) -> Rc<Chain> {
        Rc::new(Chain { panel: panel.cloned(), fan, left: Cell::new(left), loaded: RefCell::default() })
    }

    fn element(self: &Rc<Self>) -> Element {
        let border = Border::create();
        let chain = Rc::clone(self);
        on(&border, FrameworkElement::LOADED, move |sender| {
            chain.loaded.borrow_mut().push(sender.clone());
            for _ in 0..chain.fan.min(chain.left.get()) {
                chain.left.set(chain.left.get() - 1);
                let next = chain.element();
                match &chain.panel {
                    Some(panel) => add_child(panel, &next),
                    None => Border::set_child(sender, Some(&next)).expect("Child"),
                }
            }
        });
        border
    }

    fn count(&self) -> usize {
        self.loaded.borrow().len()
    }

    #[track_caller]
    fn assert_each_once(&self) {
        let loaded = self.loaded.borrow();
        let mut addresses: Vec<_> = loaded.iter().map(|element| std::ptr::from_ref(&**element)).collect();
        addresses.sort();
        addresses.dedup();
        assert_eq!(addresses.len(), loaded.len(), "an element got two Loaded events");
    }
}

fn layout_and_pump(root: &TestRoot) {
    root.layout().expect("layout");
    root.pump();
}

/// A window with a panel as its content.
fn window_with_panel() -> (TestRoot, Element) {
    let root = window();
    let panel = StackPanel::create();
    root.set_content(&panel);
    layout_and_pump(&root);
    (root, panel)
}

fn ancestors(element: &Element) -> usize {
    std::iter::successors(element.parent(), |element| element.parent()).count()
}

/// The reports about Loaded. The layout has a limit for nested elements with a report of its own.
fn reports_about_loaded() -> usize {
    REPORTS.take().iter().filter(|report| report.contains("Loaded")).count()
}

/// Nested trees need more stack than a test thread has; plan 28-05 limits the depth of the layout.
fn on_a_large_stack(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(16 << 20).spawn(test).expect("thread").join().expect("the test");
}

#[test]
fn runaway_loaded_is_spread_over_the_passes() {
    let (root, panel) = window_with_panel();
    let (button, clicks) = button();
    let borders = StackPanel::create();
    add_child(&panel, &button);
    add_child(&panel, &borders);
    let chain = Chain::new(Some(&borders), MOST_CALLS);
    add_child(&borders, &chain.element());
    layout_and_pump(&root);
    assert_eq!(chain.count(), ROUNDS);
    assert_one_report("Loaded");

    for pass in 1..=20 {
        layout_and_pump(&root);
        assert_eq!(chain.count(), ROUNDS + pass as usize);
        click(&root, &button);
        assert_eq!(clicks.get(), pass);
    }

    chain.left.set(0);
    layout_and_pump(&root);
    assert_eq!(chain.count(), ROUNDS + 21, "the element that still waited");
    layout_and_pump(&root);
    assert!(!root.has_posted_work(), "nothing asks for another pass");
    assert_eq!(chain.count() as u32, child_count(&borders));
    chain.assert_each_once();

    // The next chain has all its rounds again.
    let next = Chain::new(Some(&borders), ROUNDS as u32 - 1);
    add_child(&borders, &next.element());
    layout_and_pump(&root);
    assert_eq!(next.count(), ROUNDS);
    assert_no_report();
    assert_eq!(handler_nesting::stops(), 1);
}

#[test]
fn a_chain_of_250_loaded_handlers_runs_in_one_pump() {
    let (root, panel) = window_with_panel();
    let chain = Chain::new(Some(&panel), ROUNDS as u32 - 1);
    add_child(&panel, &chain.element());
    layout_and_pump(&root);
    assert_eq!(chain.count(), ROUNDS);
    assert_no_report();
    layout_and_pump(&root);
    assert!(!root.has_posted_work());
}

#[test]
fn runaway_begins_with_the_251st_loaded_handler() {
    let (root, panel) = window_with_panel();
    let chain = Chain::new(Some(&panel), ROUNDS as u32);
    add_child(&panel, &chain.element());
    layout_and_pump(&root);
    assert_eq!(chain.count(), ROUNDS);
    assert_one_report("Loaded");
    layout_and_pump(&root);
    assert_eq!(chain.count(), ROUNDS + 1);
    assert_no_report();
}

#[test]
fn a_thousand_elements_from_one_loaded_handler_are_one_round() {
    let (root, panel) = window_with_panel();
    let many = Chain::new(None, 0);
    let first = Border::create();
    let (seen, parent) = (Rc::clone(&many), panel.clone());
    on(&first, FrameworkElement::LOADED, move |_| {
        for _ in 0..1000 {
            add_child(&parent, &seen.element());
        }
    });
    add_child(&panel, &first);
    layout_and_pump(&root);
    assert_eq!(many.count(), 1000);
    many.assert_each_once();
    assert_no_report();
}

/// A frame raises one round, and the work item of the dispatcher another one. Without a layout in
/// between, the work item leaves the entries to the next frame and does not ask for itself again.
#[test]
fn runaway_loaded_raises_one_round_in_a_frame() {
    let (root, panel) = window_with_panel();
    let chain = Chain::new(Some(&panel), MOST_CALLS);
    add_child(&panel, &chain.element());
    prepare_frame(&root.content_root(), MS).expect("a frame");
    assert_eq!(chain.count(), ROUNDS);
    assert_one_report("Loaded");
    root.pump();
    assert_eq!(chain.count(), ROUNDS + 1);
    for _ in 0..3 {
        root.pump();
    }
    assert!(!root.has_posted_work(), "a root that is not laid out must not keep the dispatcher awake");
    assert_eq!(chain.count(), ROUNDS + 1);
    prepare_frame(&root.content_root(), 2 * MS).expect("a frame");
    assert_eq!(chain.count(), ROUNDS + 2);
}

#[test]
fn runaway_loaded_in_one_window_leaves_the_others_alone() {
    let (root, panel) = window_with_panel();
    let other = ContentRoot::new();
    other.set_size(SizeF { width: 400.0, height: 300.0 });
    let other_panel = StackPanel::create();
    other.set_root_visual(Some(other_panel.clone())).expect("the other window");
    update_layout(&other).expect("layout");
    root.pump();
    // This one is never laid out, so its entry waits for ever.
    let hidden = ContentRoot::new();
    let waits = Chain::new(None, 0);
    hidden.set_root_visual(Some(waits.element())).expect("the hidden window");

    let chain = Chain::new(Some(&panel), MOST_CALLS);
    add_child(&panel, &chain.element());
    layout_and_pump(&root);
    assert_one_report("Loaded");

    let honest = Chain::new(Some(&other_panel), 2);
    add_child(&other_panel, &honest.element());
    for frame in 1..=3 {
        prepare_frame(&other, frame * MS).expect("a frame of the other window");
    }
    assert_eq!(honest.count(), 3);
    assert_eq!(chain.count(), ROUNDS, "the frames of the other window raise nothing here");

    chain.left.set(0);
    layout_and_pump(&root);
    layout_and_pump(&root);
    assert_eq!(waits.count(), 0);
    let next = Chain::new(Some(&panel), ROUNDS as u32 - 1);
    add_child(&panel, &next.element());
    layout_and_pump(&root);
    assert_eq!(next.count(), ROUNDS, "a window that waits does not keep the slow state");
    assert_no_report();
}

/// Each element adds two, so the rounds double and 250 of them would never end.
#[test]
fn runaway_loaded_that_doubles() {
    let (root, panel) = window_with_panel();
    let (button, clicks) = button();
    let borders = StackPanel::create();
    add_child(&panel, &button);
    add_child(&panel, &borders);
    let chain = Chain::with_fan(Some(&borders), 4 * MOST_CALLS, 2);
    add_child(&borders, &chain.element());
    layout_and_pump(&root);
    let first = chain.count();
    assert!(first <= MOST_CALLS as usize + 1, "{first} events in one pass");
    assert_one_report("Loaded");
    for pass in 1..=3 {
        let before = chain.count();
        layout_and_pump(&root);
        let raised = chain.count() - before;
        assert!((1..=ROUNDS + 1).contains(&raised), "{raised} events in one pass");
        click(&root, &button);
        assert_eq!(clicks.get(), pass);
    }
    // Everything that waits still gets its event.
    chain.left.set(0);
    for _ in 0..3 {
        layout_and_pump(&root);
    }
    assert_eq!(chain.count() as u32, child_count(&borders));
    chain.assert_each_once();
    assert_no_report();
}

#[test]
fn runaway_loaded_when_the_report_adds_an_element() {
    let (root, panel) = window_with_panel();
    let chain = Chain::new(Some(&panel), MOST_CALLS);
    add_child(&panel, &chain.element());
    let late = Chain::new(None, 0);
    let (element, parent) = (late.element(), panel.clone());
    on_report(move || add_child(&parent, &element));
    layout_and_pump(&root);
    assert_one_report("Loaded");
    assert_eq!(late.count(), 0);
    layout_and_pump(&root);
    assert_eq!(late.count(), 1);
}

/// The layout stops at its depth limit. This static tree needs only one round of Loaded,
/// so every element still receives the event and only the layout reports a stop.
#[test]
fn runaway_layout_three_hundred_nested_elements_all_get_loaded() {
    on_a_large_stack(|| {
        let (root, panel) = window_with_panel();
        let all = Chain::new(None, 0);
        let mut tree = all.element();
        for _ in 1..300 {
            let parent = all.element();
            Border::set_child(&parent, Some(&tree)).expect("Child");
            tree = parent;
        }
        add_child(&panel, &tree);
        layout_and_pump(&root);
        assert_eq!(all.count(), 300);
        all.assert_each_once();
        assert_one_report("nested too deep for the layout");
    });
}

#[test]
fn runaway_loaded_into_the_last_element() {
    on_a_large_stack(|| {
        let (root, panel) = window_with_panel();
        let chain = Chain::new(None, MOST_CALLS);
        add_child(&panel, &chain.element());
        layout_and_pump(&root);
        assert_eq!(reports_about_loaded(), 1);
        let depth = || {
            let last = chain.loaded.borrow().last().cloned().expect("an element");
            ancestors(&Border::child(&last).unwrap_or(last)) + 1
        };
        assert!(depth() <= 260, "{} levels", depth());
        layout_and_pump(&root);
        let (levels, loaded) = (depth(), chain.count());
        for _ in 0..20 {
            layout_and_pump(&root);
        }
        assert_eq!((depth(), chain.count()), (levels, loaded));
        assert!(levels <= 260, "{levels} levels");
        assert!(!root.has_posted_work(), "nothing asks for another pass");
        chain.assert_each_once();

        let beside = Chain::new(None, 0);
        add_child(&panel, &beside.element());
        layout_and_pump(&root);
        assert_eq!(beside.count(), 1);
        assert_eq!(reports_about_loaded(), 0);
    });
}

/// An element that was left out, and the one below it, get Loaded once they are higher up.
#[test]
fn runaway_loaded_left_out_then_moved_up() {
    for still_slow in [true, false] {
        on_a_large_stack(move || {
            let (root, panel) = window_with_panel();
            // This chain keeps the list in the slow state.
            let beside = Chain::new(Some(&panel), MOST_CALLS);
            add_child(&panel, &beside.element());
            let deep = Chain::new(None, MOST_CALLS);
            add_child(&panel, &deep.element());
            for _ in 0..5 {
                layout_and_pump(&root);
            }
            assert_eq!(reports_about_loaded(), 1);
            let last = deep.loaded.borrow().last().cloned().expect("an element");
            let left_out = Border::child(&last).expect("the element that was left out");
            assert!(ancestors(&left_out) > 250);
            assert!(ancestors(&last) <= 250, "only elements with more than 250 ancestors are left out");

            let below = Chain::new(None, 0);
            Border::set_child(&left_out, Some(&below.element())).expect("Child");
            for _ in 0..3 {
                layout_and_pump(&root);
            }
            assert_eq!(below.count(), 0);
            deep.left.set(0);
            if !still_slow {
                beside.left.set(0);
                layout_and_pump(&root);
                layout_and_pump(&root);
                assert!(!root.has_posted_work());
            }
            let unloaded = Rc::new(Cell::new(0));
            let seen = Rc::clone(&unloaded);
            on(&left_out, FrameworkElement::UNLOADED, move |_| seen.set(seen.get() + 1));

            let before = deep.count();
            Border::set_child(&last, None).expect("Child");
            add_child(&panel, &left_out);
            for _ in 0..3 {
                layout_and_pump(&root);
            }
            assert_eq!((deep.count() - before, below.count()), (1, 1), "slow: {still_slow}");
            deep.assert_each_once();
            // As in WinUI, Unloaded does not ask whether there was a Loaded.
            assert_eq!(unloaded.get(), 1);
        });
    }
}

// ---- selection ----

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

fn texts(items: &[&str]) -> Element {
    let collection = ItemCollection::create();
    for item in items {
        ItemCollection::append(&collection, text(item));
    }
    collection
}

fn contents(collection: &Element) -> Vec<Value> {
    (0..ItemCollection::size(collection)).map(|i| ItemCollection::get_at(collection, i).expect("item")).collect()
}

fn item_template(_: &mut TemplateContext) -> Element {
    let root = Border::create();
    set(&root, PROP_BORDER_BACKGROUND, Value::Object(SolidColorBrush::from_string("#FF0000FF").expect("brush")));
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    root
}

fn combo_template(cx: &mut TemplateContext) -> Element {
    let root = Grid::create();
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter).expect("ContentPresenter");
    support::append_child(&root, &presenter);
    let border = Border::create();
    cx.register_name("PopupBorder", &border).expect("PopupBorder");
    Border::set_child(&border, Some(&ItemsPresenter::create())).expect("Child");
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&border)).expect("Popup child");
    cx.register_name("Popup", &popup).expect("Popup");
    support::append_child(&root, &popup);
    root
}

/// A ListView, or a ComboBox with an open list, and how many times its selection changed.
fn selector_with(combo: bool, items: &[&str]) -> (TestRoot, Element) {
    let root = window();
    let (control, item_type) = if combo {
        let combo = ComboBox::create();
        let template = ControlTemplate::create_for_target(TypeIndex(TYPE_COMBOBOX), TemplateFactory::new(combo_template));
        Control::set_template(&combo, Some(&template)).expect("Template");
        support::set_f64(&combo, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
        (combo, TypeIndex(TYPE_COMBOBOXITEM))
    } else {
        (ListView::create(), TypeIndex(TYPE_LISTVIEWITEM))
    };
    set_item_style(&control, item_type);
    for item in items {
        ItemCollection::append(&ItemsControl::items(&control), text(item));
    }
    root.set_content(&control);
    root.layout().expect("layout");
    if combo {
        ComboBox::set_is_drop_down_open(&control, true).expect("IsDropDownOpen");
    }
    layout_and_pump(&root);
    (root, control)
}

fn set_item_style(control: &Element, item_type: TypeIndex) {
    let style = Style::create_for_target(item_type);
    let template = ControlTemplate::create_for_target(item_type, TemplateFactory::new(item_template));
    let setter = Setter::create_with(PropertyIndex(PROP_CONTROL_TEMPLATE), Value::Object(template));
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    ItemsControl::set_item_container_style(control, Some(&style)).expect("ItemContainerStyle");
}

/// What a handler for SelectionChanged does, and how many times it ran.
struct Selecting {
    calls: Cell<u32>,
    active: Cell<bool>,
}

fn on_selection(control: &Element, action: impl Fn(&Element, u32) + 'static) -> Rc<Selecting> {
    let state = Rc::new(Selecting { calls: Cell::new(0), active: Cell::new(true) });
    let seen = Rc::clone(&state);
    on(control, EventIndex(EVENT_SELECTOR_SELECTIONCHANGED), move |control| {
        seen.calls.set(seen.calls.get() + 1);
        if seen.active.get() && seen.calls.get() <= MOST_CALLS {
            action(control, seen.calls.get());
        }
    });
    state
}

/// The three properties, `SelectedItems` and the containers say the same.
#[track_caller]
fn assert_selection_fits(control: &Element, combo: bool) {
    let items = selector::item_values(control);
    let index = selector::selected_index(control);
    let item = usize::try_from(index).map_or(Value::Null, |index| items[index].clone());
    assert_eq!(selector::selected_item(control), item, "SelectedIndex is {index}");
    assert_eq!(selector::selected_value(control), item, "SelectedIndex is {index}");
    let marked: Vec<i32> = (0..items.len() as u32)
        .filter(|index| SelectorItem::is_selected(&ItemsControl::container_from_index(control, *index).expect("container")))
        .map(|index| index as i32)
        .collect();
    let expected: Vec<i32> = (index >= 0).then_some(index).into_iter().collect();
    assert_eq!(marked, expected, "the containers that are shown as selected");
    if !combo {
        let expected: Vec<Value> = (index >= 0).then_some(item).into_iter().collect();
        assert_eq!(contents(&ListViewBase::selected_items(control)), expected, "SelectedItems");
    }
}

#[track_caller]
fn assert_the_next_click_selects(root: &TestRoot, control: &Element, combo: bool, index: u32, handler: &Selecting) {
    handler.active.set(false);
    layout_and_pump(root);
    handler.calls.set(0);
    click(root, &ItemsControl::container_from_index(control, index).expect("container"));
    assert_eq!(selector::selected_index(control), index as i32);
    assert_eq!(handler.calls.get(), 1);
    assert_selection_fits(control, combo);
}

#[test]
fn runaway_selection_ends_with_one_state() {
    for (combo, states) in [(false, (0, 1)), (true, (0, 1)), (false, (0, -1)), (true, (0, -1))] {
        let (root, control) = selector_with(combo, &["a", "b", "c"]);
        let handler = on_selection(&control, move |control, _| {
            let next = if selector::selected_index(control) == states.0 { states.1 } else { states.0 };
            selector::set_selected_index(control, next).expect("SelectedIndex");
        });
        selector::set_selected_index(&control, states.0).expect("SelectedIndex");
        assert_eq!(handler.calls.get() as usize, ROUNDS, "combo {combo}, states {states:?}");
        assert_one_report("SelectionChanged");
        assert_selection_fits(&control, combo);
        layout_and_pump(&root);
        assert_selection_fits(&control, combo);
        assert_the_next_click_selects(&root, &control, combo, 2, &handler);
        assert_no_report();
    }
}

#[test]
fn runaway_selection_with_a_removed_item() {
    for combo in [false, true] {
        for last in [1, 100, 248, 249, 250] {
            let (root, control) = selector_with(combo, &["a", "b", "c", "d"]);
            let handler = on_selection(&control, move |control, call| {
                let now = selector::selected_index(control);
                if call == last {
                    let items = ItemsControl::items(control);
                    ItemCollection::remove_at(&items, now as u32).expect("the selected item");
                }
                selector::set_selected_index(control, i32::from(now == 0)).expect("SelectedIndex");
            });
            selector::set_selected_index(&control, 0).expect("SelectedIndex");
            assert_one_report("SelectionChanged");
            // The app hears that its last selected item is gone, also after the stop.
            assert!(handler.calls.get() == 251 || last != 250, "{} calls", handler.calls.get());
            assert_selection_fits(&control, combo);
            layout_and_pump(&root);
            assert_selection_fits(&control, combo);
            assert_eq!(selector::item_values(&control).len(), 3);
            assert_the_next_click_selects(&root, &control, combo, 2, &handler);
        }
    }
}

/// An observer of `SelectedItem` writes `SelectedIndex` while the control writes the two. The
/// control does not listen to that write, so the last time nobody may make one.
#[test]
fn runaway_selection_with_an_observer() {
    extern "C" fn select_the_last(_: *mut c_void, control: *const DependencyObject, _: *const uno_props::PropertyChange) {
        let _ = selector::set_selected_index(unsafe { &*control }, 2);
    }
    let (root, control) = selector_with(false, &["a", "b", "c", "d"]);
    let handler = on_selection(&control, |control, call| {
        // The property itself says what the observer wrote.
        let now = selector::selected_item(control);
        let items = ItemsControl::items(control);
        if call == 250 {
            assert!(ItemCollection::remove(&items, &now));
        }
        let first = ItemCollection::get_at(&items, 0).expect("an item");
        if call == 251 {
            // The event for the removed item. This write is undone, and the observer sees that.
            selector::set_selected_item(control, text("d")).expect("SelectedItem");
        } else {
            selector::set_selected_index(control, i32::from(now == first)).expect("SelectedIndex");
        }
    });
    let item = PropertyIndex(PROP_SELECTOR_SELECTEDITEM);
    let token = control.register_property_changed_callback(item, select_the_last, null_mut());
    selector::set_selected_index(&control, 0).expect("SelectedIndex");
    assert_one_report("SelectionChanged");
    assert_selection_fits(&control, false);
    control.unregister_property_changed_callback(item, token);
    handler.active.set(false);
    selector::set_selected_index(&control, 1).expect("SelectedIndex");
    layout_and_pump(&root);
    assert_selection_fits(&control, false);
}

/// The handler selects two others each time, so the rounds double.
#[test]
fn runaway_selection_that_doubles() {
    let (root, control) = selector_with(false, &["a", "b", "c", "d", "e"]);
    let handler = on_selection(&control, |control, _| {
        let now = selector::selected_index(control);
        for step in 1..=2 {
            selector::set_selected_index(control, (now + step) % 5).expect("SelectedIndex");
        }
    });
    selector::set_selected_index(&control, 0).expect("SelectedIndex");
    assert_one_report("SelectionChanged");
    assert_selection_fits(&control, false);
    assert_the_next_click_selects(&root, &control, false, 4, &handler);
}

#[test]
fn a_selection_that_is_corrected_ends_without_a_report() {
    for combo in [false, true] {
        for corrections in [1, 10, 200] {
            let (root, control) = selector_with(combo, &["a", "b", "c"]);
            let handler = on_selection(&control, move |control, call| {
                if call <= corrections {
                    let next = (selector::selected_index(control) + 1) % 3;
                    selector::set_selected_index(control, next).expect("SelectedIndex");
                }
            });
            selector::set_selected_index(&control, 0).expect("SelectedIndex");
            assert_eq!(handler.calls.get(), corrections + 1);
            assert_eq!(selector::selected_index(&control), (corrections % 3) as i32);
            assert_selection_fits(&control, combo);
            drop(root);
            assert_no_report();
        }
    }
}

#[test]
fn runaway_selection_when_the_report_selects() {
    let (_root, control) = selector_with(false, &["a", "b", "c"]);
    let handler = on_selection(&control, |control, _| {
        let next = i32::from(selector::selected_index(control) == 0);
        selector::set_selected_index(control, next).expect("SelectedIndex");
    });
    let (list, state) = (control.clone(), Rc::clone(&handler));
    on_report(move || {
        state.active.set(false);
        selector::set_selected_index(&list, 2).expect("SelectedIndex");
    });
    selector::set_selected_index(&control, 0).expect("SelectedIndex");
    assert_one_report("SelectionChanged");
    assert_eq!(selector::selected_index(&control), 2);
    assert_selection_fits(&control, false);
}

// ---- collections ----

fn repeated(_: &mut TemplateContext) -> Element {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    border
}

/// What an observer does for each change.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    Append,
    ReplaceTheFirst,
    RemoveTheFirst,
}

/// A ListView and an ItemsRepeater on one collection, and an observer of the app.
struct Lists {
    root: TestRoot,
    source: Element,
    list: Element,
    repeater: Element,
    changes: Rc<RefCell<Vec<(CollectionChange, u32)>>>,
    active: Rc<Cell<bool>>,
}

impl Lists {
    fn new(answers: &[Answer], app_first: bool, count: usize) -> Lists {
        let root = window();
        let items: Vec<String> = (0..count).map(|i| format!("item {i}")).collect();
        let source = texts(&items.iter().map(String::as_str).collect::<Vec<_>>());
        let changes: Rc<RefCell<Vec<(CollectionChange, u32)>>> = Rc::default();
        let active = Rc::new(Cell::new(true));
        let observers = || {
            for (number, answer) in answers.iter().copied().enumerate() {
                let (items, log, active) = (source.clone(), Rc::clone(&changes), Rc::clone(&active));
                let calls = Cell::new(0);
                observe(&source, move |change, index| {
                    if number == 0 {
                        log.borrow_mut().push((change, index));
                    }
                    calls.set(calls.get() + 1);
                    if !active.get() || calls.get() > MOST_CALLS {
                        return;
                    }
                    let new = || text(&format!("new {}", ItemCollection::size(&items)));
                    match answer {
                        Answer::Append => drop(ItemCollection::append(&items, new())),
                        Answer::ReplaceTheFirst => ItemCollection::set_at(&items, 0, text(&format!("{}", calls.get()))).expect("an item"),
                        Answer::RemoveTheFirst => drop(ItemCollection::remove_at(&items, 0)),
                    }
                });
            }
        };
        if app_first {
            observers();
        }
        let list = ListView::create();
        set_item_style(&list, TypeIndex(TYPE_LISTVIEWITEM));
        support::set_f64(&list, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
        ItemsControl::set_items_source(&list, Value::Object(source.clone())).expect("ItemsSource");
        let repeater = ItemsRepeater::create();
        ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
        ItemsRepeater::set_item_template(&repeater, Some(&DataTemplate::create(TemplateFactory::new(repeated)))).expect("ItemTemplate");
        ItemsRepeater::set_items_source(&repeater, Value::Object(source.clone())).expect("ItemsSource");
        if !app_first {
            observers();
        }
        let panel = StackPanel::create();
        add_child(&panel, &list);
        add_child(&panel, &repeater);
        root.set_content(&panel);
        layout_and_pump(&root);
        Lists { root, source, list, repeater, changes, active }
    }

    #[track_caller]
    fn assert_shows_the_source(&self, what: &str) {
        let items = contents(&self.source);
        assert_eq!(selector::item_values(&self.list), items, "{what}: the items of the ListView");
        let in_list: Vec<Value> = (0..items.len() as u32)
            .filter_map(|index| ItemsControl::container_from_index(&self.list, index))
            .map(|container| ContentControl::content(&container))
            .collect();
        assert!(in_list.len() >= items.len().min(5), "{what}: {} containers", in_list.len());
        assert_eq!(in_list, items[..in_list.len()], "{what}: the containers");
        let in_repeater: Vec<Value> = (0..items.len() as i32)
            .map_while(|index| ItemsRepeater::try_get_element(&self.repeater, index))
            .map(|element| element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)))
            .collect();
        assert!(in_repeater.len() >= items.len().min(5), "{what}: {} elements", in_repeater.len());
        assert_eq!(in_repeater, items[..in_repeater.len()], "{what}: the elements of the repeater");
    }
}

#[test]
fn runaway_collection_ends_with_the_same_items() {
    for answers in [&[Answer::Append][..], &[Answer::ReplaceTheFirst], &[Answer::ReplaceTheFirst, Answer::Append]] {
        for app_first in [true, false] {
            let what = format!("{answers:?}, app first {app_first}");
            let lists = Lists::new(answers, app_first, 3);
            ItemCollection::append(&lists.source, text("start"));
            assert!(lists.changes.borrow().len() <= 5_000, "{what}: {} changes", lists.changes.borrow().len());
            assert_one_report("collection");
            layout_and_pump(&lists.root);
            lists.assert_shows_the_source(&what);

            lists.active.set(false);
            lists.changes.borrow_mut().clear();
            let size = ItemCollection::size(&lists.source);
            ItemCollection::append(&lists.source, text("end"));
            assert_eq!(*lists.changes.borrow(), [(CollectionChange::ItemInserted, size)], "{what}");
            layout_and_pump(&lists.root);
            lists.assert_shows_the_source(&what);
            assert_no_report();
        }
    }
}

#[test]
fn runaway_items_observer_does_not_leave_the_list_one_change_behind() {
    check_items_observer(false);
}

#[test]
fn runaway_binding_source_observer_does_not_leave_the_list_one_change_behind() {
    check_items_observer(true);
}

fn check_items_observer(via_binding: bool) {
    let lists = Lists::new(&[], false, 3);
    let calls = Rc::new(Cell::new(0));
    let seen = Rc::clone(&calls);
    let active = Rc::clone(&lists.active);
    let source = lists.source.clone();
    let ctx = observer_context(move |_, _| {
        seen.set(seen.get() + 1);
        if active.get() && seen.get() < MOST_CALLS {
            ItemCollection::set_at(&source, 0, text(&format!("edit {}", seen.get()))).expect("first item");
        }
    });
    let items = ItemsControl::items(&lists.list);
    let first = PropertyPathListener::from_path("[0]", |_, _| {}, null_mut()).expect("indexer");
    first.start(BindingSource::Object(items.clone()));
    if via_binding {
        BindingSource::Object(items).subscribe_collection(run_observer, ctx);
    } else {
        ItemCollection::add_vector_changed(&items, run_observer, ctx);
    }
    ItemCollection::append(&lists.source, text("start"));
    assert_one_report("collection");
    assert!((2..MOST_CALLS).contains(&calls.get()));
    layout_and_pump(&lists.root);
    lists.assert_shows_the_source("after the final reset");
    assert_eq!(first.value(), ItemCollection::get_at(&lists.source, 0).ok());

    lists.active.set(false);
    let before = calls.get();
    ItemCollection::append(&lists.source, text("next"));
    assert_eq!(calls.get(), before + 1);
    layout_and_pump(&lists.root);
    lists.assert_shows_the_source("after an independent change");
    assert_no_report();
}

/// One observer with two new items for each change: 250 rounds would be 2^250 items.
#[test]
fn runaway_collection_that_doubles() {
    let root = window();
    let source = texts(&["a"]);
    let (items, calls) = (source.clone(), Rc::new(Cell::new(0)));
    let seen = Rc::clone(&calls);
    observe(&source, move |_, _| {
        seen.set(seen.get() + 1);
        if seen.get() <= 5 * MOST_CALLS {
            ItemCollection::append(&items, text("new"));
            ItemCollection::append(&items, text("new"));
        }
    });
    ItemCollection::append(&source, text("b"));
    assert!(calls.get() <= 5_000, "{} changes", calls.get());
    assert_one_report("collection");
    drop(root);
}

/// The end of the loop comes by itself when nothing is left to remove.
#[test]
fn a_collection_that_empties_itself_ends_without_a_report() {
    let lists = Lists::new(&[Answer::RemoveTheFirst], false, 200);
    ItemCollection::append(&lists.source, text("start"));
    assert_eq!(ItemCollection::size(&lists.source), 0);
    layout_and_pump(&lists.root);
    lists.assert_shows_the_source("empty");
    assert_no_report();
}

#[test]
fn a_thousand_items_from_one_observer_are_one_round() {
    let root = window();
    let source = texts(&[]);
    let changes: Rc<RefCell<Vec<(CollectionChange, u32)>>> = Rc::default();
    let (items, log) = (source.clone(), Rc::clone(&changes));
    observe(&source, move |change, index| {
        log.borrow_mut().push((change, index));
        if log.borrow().len() == 1 {
            for i in 0..1000 {
                ItemCollection::append(&items, Value::I32(i));
            }
        }
    });
    ItemCollection::append(&source, text("start"));
    let expected: Vec<_> = (0..=1000).map(|index| (CollectionChange::ItemInserted, index)).collect();
    assert_eq!(*changes.borrow(), expected);
    assert_no_report();
    drop(root);
}

#[test]
fn runaway_collection_begins_with_round_251() {
    for (answers, reports) in [(ROUNDS - 1, 0), (ROUNDS, 1)] {
        let root = window();
        let source = texts(&[]);
        let (items, calls) = (source.clone(), Rc::new(Cell::new(0)));
        let seen = Rc::clone(&calls);
        observe(&source, move |_, _| {
            seen.set(seen.get() + 1);
            if seen.get() <= answers {
                ItemCollection::append(&items, text("new"));
            }
        });
        ItemCollection::append(&source, text("start"));
        // The 251st is the Reset in place of the change.
        assert_eq!(calls.get(), answers + 1);
        assert_eq!(ItemCollection::size(&source) as usize, answers + 1);
        assert_eq!(REPORTS.take().len(), reports);
        drop(root);
    }
}

#[test]
fn runaway_collection_when_the_report_appends() {
    let lists = Lists::new(&[Answer::Append], false, 3);
    let (source, active, changes) = (lists.source.clone(), Rc::clone(&lists.active), Rc::clone(&lists.changes));
    on_report(move || {
        active.set(false);
        changes.borrow_mut().clear();
        ItemCollection::append(&source, text("from the report"));
    });
    ItemCollection::append(&lists.source, text("start"));
    assert_one_report("collection");
    let last = ItemCollection::size(&lists.source) - 1;
    assert_eq!(*lists.changes.borrow(), [(CollectionChange::ItemInserted, last)]);
    layout_and_pump(&lists.root);
    lists.assert_shows_the_source("after the report");
}

#[test]
fn runaway_observer_on_a_fresh_vector_at_each_level() {
    use uno_element::ObservableVector;

    thread_local! {
        static CALLS: Cell<usize> = const { Cell::new(0) };
    }
    extern "C" fn again(_: *mut c_void, change: CollectionChange, _: u32) {
        CALLS.set(CALLS.get() + 1);
        if CALLS.get() < 320 && change != CollectionChange::ItemChanged {
            let next = ObservableVector::new();
            next.add_vector_changed(again, null_mut());
            if change == CollectionChange::Reset {
                next.append(text("insert"));
            } else {
                next.replace_all(Vec::new());
            }
        }
    }

    on_a_large_stack(|| {
        let _root = window();
        let source = ObservableVector::new();
        source.add_vector_changed(again, null_mut());
        source.append(text("start"));
        let count = CALLS.get();
        assert!((2..320).contains(&count), "{count} callbacks");
        assert_one_report("VectorChanged");
        source.set_at(0, text("after")).expect("replace");
        assert_eq!(CALLS.get(), count + 1);
        assert_no_report();
    });
}

/// A change of one collection makes the observer of the other one change both, so the loop of the
/// second runs inside of each round of the first. Each of them reports once.
#[test]
fn runaway_collections_that_feed_each_other() {
    let root = window();
    let (one, two) = (texts(&["a"]), texts(&["a"]));
    let calls = Rc::new(Cell::new(0));
    for (own, other) in [(&one, &two), (&two, &one)] {
        let (own, other, seen) = (own.clone(), other.clone(), Rc::clone(&calls));
        observe(&own.clone(), move |_, _| {
            seen.set(seen.get() + 1);
            if seen.get() <= 5 * MOST_CALLS {
                ItemCollection::append(&own, text("new"));
                ItemCollection::append(&other, text("new"));
            }
        });
    }
    ItemCollection::append(&one, text("b"));
    assert!(calls.get() <= 2_000, "{} changes", calls.get());
    let reports = REPORTS.take();
    assert!((1..=4).contains(&reports.len()), "{reports:?}");
    drop(root);
}

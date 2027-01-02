//! A layout that never comes to rest does not keep a window from being drawn (OBJM-10, plan
//! 28-05): the app gets one error, the last places are drawn, and input works.
//!
//! WinUI ends such a layout with `AG_E_LAYOUT_CYCLE` (`LayoutManager.cpp` near 469), and the
//! process ends when nobody handles it. See
//! `tracking/deviations/28-05-a-layout-cycle-does-not-end-the-frame.md`.
//!
//! A tree that is nested too deep does not fill the stack either: the innermost elements are left
//! out. WinUI fails there (`CLayoutManager::EnterMeasure`), see
//! `tracking/deviations/28-05-elements-below-250-levels.md`.
//!
//! Every test that forces a stop begins with `runaway_`, so that the rest of the suite can run
//! without one.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::rc::Rc;
use std::time::Duration;

use support::TestRoot;
use uno_base::Strong;
use uno_binding::{Binding, set_binding};
use uno_element::repeater::{
    ElementFactory, ElementFactoryError, ElementFactoryOverrides, ItemsRepeater, Layout, NonVirtualizingLayout,
    NonVirtualizingLayoutOverrides, StackLayout,
};
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, Button, ContentControl, Control, ControlTemplate, EventIndex, FrameworkElement, Grid, HandlerToken,
    ItemCollection, LayoutError, MAX_LAYOUT_DEPTH, Panel, Popup, RelativePanel, RoutedEventArgs, RoutedEventHandlerFn,
    ScrollContentPresenter, StackPanel, TemplateContext, TemplateFactory, TextBlock, UIElement, UIElementCollection,
    composition_target, window_input,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::input_event::{
    InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_RELATIVEPANEL_LEFTOF, PROP_STACKPANEL_ORIENTATION, PROP_TEXTBLOCK_TEXT, TYPE_BUTTON, TYPE_ELEMENTFACTORY,
    TYPE_NONVIRTUALIZINGLAYOUT, TYPE_PANEL, TYPE_SCROLLVIEWER,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, SolidColorBrush, UnhandledExceptionEventArgs, Value};
use uno_styling::application::Application;
use uno_types::{RectF, SizeF, Thickness};

const WINDOW: SizeF = SizeF { width: 400.0, height: 300.0 };
const WIDTH: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH);
const ACTUAL_WIDTH: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALWIDTH);

/// After this many calls a handler, callback or panel changes nothing more, so that a fault of the
/// port is a red test and not a test that hangs.
const MAX_CALLS: u32 = 10_000;

const BLUE: [u8; 4] = [0, 0, 255, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];

thread_local! {
    /// Calls of the code of the app that changes the layout.
    static CALLS: Cell<u32> = const { Cell::new(0) };
    static CLICKS: Cell<u32> = const { Cell::new(0) };
    static LOADED: Cell<u32> = const { Cell::new(0) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The text that the subscriber of UnhandledException writes, when there is one.
    static TEXT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    /// The two panels of [`MEASURE_PAIR`].
    static PAIR: RefCell<Vec<Strong<DependencyObject>>> = const { RefCell::new(Vec::new()) };
    /// The steps that [`next_step`] has left, last one first.
    static STEPS: RefCell<Vec<Step>> = const { RefCell::new(Vec::new()) };
}

/// Counts a call; `false` means: change nothing more.
fn may_change() -> bool {
    CALLS.set(CALLS.get() + 1);
    CALLS.get() < MAX_CALLS
}

extern "C" fn count_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLICKS.set(CLICKS.get() + 1);
}

extern "C" fn count_loaded(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    LOADED.set(LOADED.get() + 1);
}

extern "C" fn keep_report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
    if let Some(text) = TEXT.with_borrow(Clone::clone) {
        text.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), Value::Str(Rc::from("The layout stopped."))).expect("Text");
    }
}

fn reports() -> usize {
    REPORTS.with_borrow(Vec::len)
}

/// One report since the last look, and it names the layout.
#[track_caller]
fn assert_one_report() {
    let reports = REPORTS.take();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert!(reports[0].contains("layout"), "{reports:?}");
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF { x, y, width, height }
}

fn set_width(element: &DependencyObject, width: f64) {
    element.set_value(WIDTH, Value::F64(width)).expect("Width");
}

fn number(element: &DependencyObject, property: PropertyIndex) -> f64 {
    match element.get_value(property) {
        Value::F64(value) => value,
        other => panic!("{other:?}"),
    }
}

fn put_at_the_left_top(element: &DependencyObject) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
}

fn put_at(element: &DependencyObject, left: f64, top: f64) {
    support::set_thickness(
        element,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness { left, top, right: 0.0, bottom: 0.0 },
    );
}

/// A Border of this size and colour at the left top.
fn block(width: f64, height: f64, color: &str) -> Strong<DependencyObject> {
    let border = Border::create();
    set_width(&border, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    put_at_the_left_top(&border);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::from_string(color).expect("colour")),
        )
        .expect("Background");
    border
}

/// `content` under `levels` Borders at the left top.
fn nested(levels: usize, content: Strong<DependencyObject>) -> Strong<DependencyObject> {
    (0..levels).fold(content, |content, _| {
        let border = Border::create();
        put_at_the_left_top(&border);
        Border::set_child(&border, Some(&content)).expect("child");
        border
    })
}

fn on(element: &Strong<DependencyObject>, event: EventIndex, handler: RoutedEventHandlerFn) -> HandlerToken {
    UIElement::add_handler(element, event, handler, null_mut(), None, false)
}

/// Runs `test` on a thread of its own and fails when it does not end.
fn within_a_minute(test: fn()) {
    let (done, wait) = std::sync::mpsc::channel();
    let thread = std::thread::spawn(move || {
        test();
        let _ = done.send(());
    });
    match wait.recv_timeout(Duration::from_secs(60)) {
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("this does not end"),
        _ => thread.join().expect("the test on its own thread"),
    }
}

// ---- the window ----

/// A window with `page`, and a blue Button of 80 by 60 in its right bottom corner.
struct Scene {
    root: TestRoot,
    page: Strong<DependencyObject>,
    button: Strong<DependencyObject>,
    factory: SkiaDrawingFactory,
    frames: Cell<u64>,
}

fn button_template(_: &mut TemplateContext) -> Strong<DependencyObject> {
    block(80.0, 60.0, "#FF0000FF")
}

impl Scene {
    fn new(page: Strong<DependencyObject>) -> Scene {
        let root = TestRoot::new(WINDOW, 1.0);
        Application::add_unhandled_exception(keep_report, null_mut());
        let button = Button::create();
        let template =
            ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template));
        Control::set_template(&button, Some(&template)).expect("Template");
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 2);
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 2);
        on(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count_click);
        on(&button, FrameworkElement::LOADED, count_loaded);
        let window = Grid::create();
        support::append_child(&window, &page);
        support::append_child(&window, &button);
        root.set_content(&window);
        let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
        Scene { root, page, button, factory, frames: Cell::new(0) }
    }

    fn with(element: &Strong<DependencyObject>) -> Scene {
        let page = Grid::create();
        support::append_child(&page, element);
        Scene::new(page)
    }

    fn now(&self) -> u64 {
        self.frames.get() * 16_666_667
    }

    fn try_frame(&self) -> Result<Vec<u8>, LayoutError> {
        self.frames.set(self.frames.get() + 1);
        let snapshot = composition_target::frame(&self.root.content_root(), &self.factory, self.now())?;
        let (width, height) = (WINDOW.width as u32, WINDOW.height as u32);
        let mut target = self.factory.create_software_target(width, height).expect("software target");
        uno_composition::frame_snapshot::replay(&snapshot, target.session());
        Ok(target.read_pixels())
    }

    /// Draws a frame, which has the Button in it.
    #[track_caller]
    fn frame(&self) -> Vec<u8> {
        let pixels = self.try_frame().expect("the frame is drawn");
        assert_eq!(pixel(&pixels, 360, 270), BLUE, "the Button");
        pixels
    }

    fn wants_a_frame(&self) -> bool {
        let status = composition_target::frame_status(&self.root.content_root(), self.now());
        status.again || status.wake_at_ns.is_some()
    }

    /// Clicks the Button between two frames; its handler runs.
    #[track_caller]
    fn click(&self) {
        let before = CLICKS.get();
        for (kind, pressed) in [(InputKind::PointerDown, true), (InputKind::PointerUp, false)] {
            let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
            if pressed {
                flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
            }
            let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, 360.0, 270.0, self.now());
            window_input(&self.root.content_root(), &event.with_flags(flags)).expect("a pointer event");
        }
        self.root.pump_at(self.now());
        assert_eq!(CLICKS.get(), before + 1, "the click reaches the Button");
    }
}

fn pixel(pixels: &[u8], x: usize, y: usize) -> [u8; 4] {
    let at = (y * WINDOW.width as usize + x) * 4;
    pixels[at..at + 4].try_into().expect("four bytes")
}

// ---- the three events of the layout ----

/// One step wider, then one step narrower.
extern "C" fn resize(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    if may_change() {
        let width = number(sender, WIDTH);
        set_width(sender, if width.rem_euclid(2.0) == 0.0 { width + 1.0 } else { width - 1.0 });
    }
}

extern "C" fn measure_again(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    if may_change() {
        UIElement::invalidate_measure(sender);
    }
}

/// To the right, then to the left.
extern "C" fn move_it(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    if may_change() {
        let left = if UIElement::layout_offset(sender).x < 15.0 { 20.0 } else { 10.0 };
        put_at(sender, left, 0.0);
    }
}

/// An endless handler for one of the three events: a report for the first frame, and none for the
/// frames that follow.
#[track_caller]
fn endless(event: EventIndex, handler: RoutedEventHandlerFn) {
    let element = block(50.0, 50.0, "#FF00FF00");
    let scene = Scene::with(&element);
    let token = on(&element, event, handler);

    let pixels = scene.frame();
    assert_eq!(pixel(&pixels, 30, 25), GREEN);
    println!("{} calls in the first frame", CALLS.take());
    assert_one_report();
    assert_eq!(LOADED.get(), 1);
    scene.click();

    for frame in 0..20 {
        set_width(&element, 60.0 + f64::from(frame) * 2.0);
        put_at(&element, 0.0, 10.0 + f64::from(frame));
        scene.frame();
        let calls = CALLS.take();
        assert!((1..=10).contains(&calls), "{calls} calls in a later frame");
    }
    assert_eq!(reports(), 0);

    assert!(UIElement::remove_handler(&element, token));
    set_width(&element, 50.0);
    scene.frame();
    assert!(!scene.wants_a_frame(), "the window is at rest");
    assert_eq!((CALLS.get(), reports()), (0, 0));

    on(&element, event, handler);
    set_width(&element, 52.0);
    put_at(&element, 5.0, 0.0);
    scene.frame();
    assert!(CALLS.get() > 10, "250 rounds again");
    assert_one_report();
}

#[test]
fn runaway_size_changed() {
    endless(FrameworkElement::SIZE_CHANGED, resize);
}

#[test]
fn runaway_layout_updated() {
    endless(FrameworkElement::LAYOUT_UPDATED, measure_again);
}

#[test]
fn runaway_effective_viewport_changed() {
    endless(FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED, move_it);
}

#[test]
fn runaway_three_events_in_one_window() {
    let page = Grid::create();
    for (event, handler) in [
        (FrameworkElement::SIZE_CHANGED, resize as RoutedEventHandlerFn),
        (FrameworkElement::LAYOUT_UPDATED, measure_again),
        (FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED, move_it),
    ] {
        let element = block(50.0, 50.0, "#FF00FF00");
        support::append_child(&page, &element);
        on(&element, event, handler);
    }
    let scene = Scene::new(page);
    scene.frame();
    assert_one_report();
    scene.click();
}

/// Arranges its own element one larger.
extern "C" fn arrange_larger(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    if may_change() {
        let sender = uno_base::Weak::from_ref(sender).upgrade().expect("the sender lives");
        let size = UIElement::render_size(&sender);
        UIElement::arrange(&sender, rect(0.0, 0.0, size.width + 1.0, size.height + 1.0));
    }
}

/// A Border without a size of its own, which arranges itself again when its size changed.
fn element_that_arranges() -> Strong<DependencyObject> {
    let element = Border::create();
    on(&element, FrameworkElement::SIZE_CHANGED, arrange_larger);
    element
}

#[test]
fn runaway_size_changed_that_arranges() {
    let scene = Scene::with(&element_that_arranges());
    scene.frame();
    assert!(CALLS.take() <= 250);
    assert_one_report();
    scene.click();

    let root = TestRoot::new(WINDOW, 1.0);
    root.set_content(&element_that_arranges());
    assert_eq!(root.layout(), Err(LayoutError::Cycle));
    assert!(CALLS.take() <= 250);
    assert_eq!(uno_element::size_changed_queue_len(), 0);
}

// ---- a layout that changes itself ----

/// Makes the sender 10 wider than it is.
extern "C" fn grow(_: *mut c_void, sender: *const DependencyObject, _: *const PropertyChange) {
    if may_change() {
        // SAFETY: the sender lives during the call.
        let sender = unsafe { &*sender };
        set_width(sender, number(sender, ACTUAL_WIDTH) + 10.0);
    }
}

/// An element that grows with each arrange, its callback, and the element under five Borders.
fn growing() -> (Strong<DependencyObject>, u64, Strong<DependencyObject>) {
    let element = block(10.0, 20.0, "#FF00FF00");
    let token = element.register_property_changed_callback(ACTUAL_WIDTH, grow, null_mut());
    let outer = nested(5, element.clone());
    (element, token, outer)
}

#[test]
fn runaway_actual_width_callback() {
    within_a_minute(|| {
        let (element, token, outer) = growing();
        let scene = Scene::with(&outer);
        scene.frame();
        let first = CALLS.take();
        println!("{first} calls in the first frame");
        assert!(first < 1_000, "{first} calls");
        assert_one_report();
        assert_eq!(LOADED.get(), 1);
        assert!(scene.wants_a_frame());
        scene.click();

        for frame in 0..20 {
            support::set_f64(&scene.button, PROP_FRAMEWORKELEMENT_WIDTH, 80.0 + f64::from(frame));
            scene.frame();
            let calls = CALLS.take();
            if frame == 0 {
                println!("{calls} calls in a later frame");
            }
            assert!(calls < 100, "{calls} calls in a later frame");
        }
        assert_eq!(reports(), 0);

        element.unregister_property_changed_callback(ACTUAL_WIDTH, token);
        scene.frame();
        scene.frame();
        assert!(!scene.wants_a_frame(), "the window comes to rest");
        scene.click();
        assert_eq!(reports(), 0);
    });
}

#[test]
fn runaway_actual_width_callback_through_update_layout() {
    within_a_minute(|| {
        let root = TestRoot::new(WINDOW, 1.0);
        let (.., outer) = growing();
        root.set_content(&outer);
        assert_eq!(root.layout(), Err(LayoutError::Cycle));
        assert!(CALLS.get() < 1_000, "{} calls", CALLS.get());
    });
}

#[test]
fn runaway_actual_width_bound() {
    within_a_minute(|| {
        // Gives the Border all the width that it wants.
        let panel = StackPanel::create();
        support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, 1);
        put_at_the_left_top(&panel);
        let border = block(10.0, 20.0, "#FF00FF00");
        support::set_thickness(
            &border,
            PROP_FRAMEWORKELEMENT_MARGIN,
            Thickness { left: 5.0, top: 0.0, right: 5.0, bottom: 0.0 },
        );
        support::append_child(&panel, &border);
        let binding = Binding::with_path("ActualWidth");
        Binding::set_source(&binding, Value::Object(panel.clone())).expect("Source");
        set_binding(&border, WIDTH, &binding);

        let scene = Scene::with(&nested(5, panel.clone()));
        scene.frame();
        assert_one_report();
        assert_eq!(LOADED.get(), 1);
        assert!(scene.wants_a_frame());
        scene.click();
        for _ in 0..20 {
            scene.frame();
        }
        assert_eq!(reports(), 0);
        assert!(UIElement::render_size(&panel).width > WINDOW.width);
    });
}

// ---- panels of the app ----

fn children(panel: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let Some(children) = Panel::children(panel) else { return Vec::new() };
    (0..UIElementCollection::size(&children))
        .filter_map(|index| match UIElementCollection::get_at(&children, index) {
            Ok(Value::Object(child)) => Some(child),
            _ => None,
        })
        .collect()
}

fn for_each_child(panel: &DependencyObject, f: &mut dyn FnMut(&Strong<DependencyObject>)) {
    children(panel).iter().for_each(f);
}

const PANEL: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    // These two are not inherited.
    for_each_child: Some(for_each_child),
    drain_class_data: Panel::class_vtable().drain_class_data,
    ..ClassVTable::EMPTY
};

fn panel(vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), vtable);
    put_at_the_left_top(&panel);
    panel
}

/// Two panels that grow by one and ask each other for a new measure, without a limit: the turns of
/// nested measures are limited by the port only after more than [`MAX_CALLS`].
static MEASURE_PAIR: ClassVTable = ClassVTable { measure_override: Some(measure_pair), ..PANEL };

fn measure_pair(element: &DependencyObject, _: SizeF) -> SizeF {
    CALLS.set(CALLS.get() + 1);
    let other = PAIR.with_borrow(|pair| pair.iter().find(|panel| !std::ptr::eq(&***panel, element)).cloned());
    UIElement::invalidate_measure(&other.expect("the other panel"));
    let size = UIElement::desired_size(element);
    SizeF { width: size.width + 1.0, height: size.height + 1.0 }
}

fn stack_of_the_pair() -> Strong<DependencyObject> {
    let stack = StackPanel::create();
    PAIR.set(vec![panel(&MEASURE_PAIR), panel(&MEASURE_PAIR)]);
    PAIR.with_borrow(|pair| pair.iter().for_each(|panel| support::append_child(&stack, panel)));
    stack
}

#[test]
fn runaway_panels_that_grow() {
    within_a_minute(|| {
        let content = (0..20).fold(stack_of_the_pair(), |content, _| {
            let stack = StackPanel::create();
            support::append_child(&stack, &content);
            stack
        });
        let scene = Scene::with(&scroll_viewer(300.0, 200.0, &content));
        scene.frame();
        println!("{} measures in the first frame", CALLS.take());
        assert_one_report();
        scene.click();
        scene.frame();
        println!("{} measures in a later frame", CALLS.take());
        assert_eq!(reports(), 0);
        PAIR.take();
    });
}

#[test]
fn runaway_panels_in_measure() {
    let scene = Scene::with(&stack_of_the_pair());
    scene.frame();
    assert_one_report();
    for panel in PAIR.take() {
        assert!(UIElement::layout_slot(&panel).is_some(), "the panel has a place");
        assert!(UIElement::render_size(&panel).width > 0.0);
    }
    scene.click();
}

static MEASURES_ITSELF: ClassVTable = ClassVTable { measure_override: Some(measure_itself), ..PANEL };

fn measure_itself(element: &DependencyObject, _: SizeF) -> SizeF {
    if may_change() {
        UIElement::invalidate_measure(element);
    }
    SizeF { width: 20.0, height: 20.0 }
}

#[test]
fn a_panel_that_invalidates_itself_in_its_measure_comes_to_rest() {
    let scene = Scene::with(&panel(&MEASURES_ITSELF));
    scene.frame();
    assert_eq!((CALLS.get(), reports()), (1, 0));
    assert!(!scene.wants_a_frame());
}

static ARRANGE_ASKS_FOR_MEASURE: ClassVTable =
    ClassVTable { measure_override: Some(fixed_size), arrange_override: Some(arrange_asks_for_measure), ..PANEL };

fn fixed_size(_: &DependencyObject, _: SizeF) -> SizeF {
    SizeF { width: 20.0, height: 20.0 }
}

fn arrange_asks_for_measure(element: &DependencyObject, size: RectF) -> SizeF {
    if may_change() {
        UIElement::invalidate_measure(element);
    }
    SizeF { width: size.width, height: size.height }
}

#[test]
fn runaway_panel_in_arrange() {
    within_a_minute(|| {
        let scene = Scene::with(&nested(5, panel(&ARRANGE_ASKS_FOR_MEASURE)));
        scene.frame();
        let calls = CALLS.take();
        println!("{calls} calls in the first frame");
        assert!(calls < 1_000, "{calls} calls");
        assert_one_report();
        scene.click();
    });
}

#[test]
fn a_wrong_relative_panel_beside_an_endless_layout_gives_its_own_error() {
    within_a_minute(|| {
        let (.., outer) = growing();
        let wrong = RelativePanel::create();
        let child = Border::create();
        child
            .set_value(PropertyIndex(PROP_RELATIVEPANEL_LEFTOF), Value::Str(Rc::from("nobody")))
            .expect("LeftOf");
        support::append_child(&wrong, &child);
        let scene = Scene::with(&outer);
        support::append_child(&scene.page, &wrong);
        assert_eq!(scene.try_frame().err(), Some(LayoutError::RelativePanelNameNotFound));
        assert_eq!(reports(), 0);
    });
}

// ---- next to the limit ----

/// What a handler for LayoutUpdated does: the one costs three rounds, the other two.
#[derive(Clone, Copy)]
enum Step {
    Measure,
    Arrange,
}

extern "C" fn next_step(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    match STEPS.with_borrow_mut(Vec::pop) {
        Some(Step::Measure) => UIElement::invalidate_measure(sender),
        Some(Step::Arrange) => UIElement::invalidate_arrange(sender),
        None => {}
    }
}

/// Draws one frame whose layout needs 3 + 3 * `measures` + 2 * `arranges` rounds.
fn frame_with_rounds(measures: usize, arranges: usize) {
    let element = block(50.0, 50.0, "#FF00FF00");
    let scene = Scene::with(&element);
    on(&element, FrameworkElement::LAYOUT_UPDATED, next_step);
    let mut steps = vec![Step::Measure; measures];
    steps.resize(measures + arranges, Step::Arrange);
    STEPS.set(steps);
    scene.frame();
}

#[test]
fn a_layout_that_comes_to_rest_in_the_last_round_is_not_reported() {
    for (measures, arranges) in [(82, 0), (81, 2)] {
        frame_with_rounds(measures, arranges);
        assert_eq!(STEPS.with_borrow(Vec::len), 0);
        assert_eq!(reports(), 0, "{} rounds", 3 + 3 * measures + 2 * arranges);
    }
}

#[test]
fn runaway_one_round_more_than_the_limit() {
    frame_with_rounds(82, 1);
    assert_one_report();
}

#[test]
fn runaway_report_that_changes_a_text() {
    support::install_committed_fonts();
    let text = TextBlock::create();
    put_at_the_left_top(&text);
    TEXT.set(Some(text.clone()));
    let element = block(50.0, 50.0, "#FF00FF00");
    let scene = Scene::with(&element);
    support::append_child(&scene.page, &text);
    on(&element, FrameworkElement::SIZE_CHANGED, resize);
    scene.frame();
    assert_one_report();
    scene.frame();
    assert!(UIElement::render_size(&text).width > 50.0, "{:?}", UIElement::render_size(&text));
    TEXT.take();
}

// ---- a list and a popup in the same window ----

fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("Root");
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
    Border::set_child(&root, Some(&presenter)).expect("child");
    root
}

fn scroll_viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let scroller = ScrollViewer::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(scroll_viewer_template));
    Control::set_template(&scroller, Some(&template)).expect("Template");
    ContentControl::set_content(&scroller, Value::Object(content.clone())).expect("Content");
    set_width(&scroller, width);
    support::set_f64(&scroller, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    put_at_the_left_top(&scroller);
    scroller
}

fn green_item(
    _: &DependencyObject,
    _: &Value,
    _: Option<&Strong<DependencyObject>>,
) -> Result<Option<Strong<DependencyObject>>, ElementFactoryError> {
    Ok(Some(block(100.0, 50.0, "#FF00FF00")))
}

static ITEM_OVERRIDES: ElementFactoryOverrides =
    ElementFactoryOverrides { get_element_core: Some(green_item), recycle_element_core: None };

static ITEM_FACTORY: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ELEMENTFACTORY),
    base: Some(ElementFactory::class_vtable()),
    overrides: Some(&ITEM_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// A list of 1000 items, 50 high each.
fn repeater() -> Strong<DependencyObject> {
    let items = ItemCollection::create();
    for index in 0..1000 {
        ItemCollection::append(&items, Value::I32(index));
    }
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &ITEM_FACTORY, None);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(items)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    repeater
}

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    SizeChanged,
    ActualWidth,
}

fn beside_a_repeater(fault: Fault, list_first: bool) {
    let faulty = match fault {
        Fault::SizeChanged => {
            let element = block(50.0, 20.0, "#FF00FF00");
            on(&element, FrameworkElement::SIZE_CHANGED, resize);
            element
        }
        Fault::ActualWidth => growing().2,
    };
    let repeater = repeater();
    let scroller = scroll_viewer(150.0, 100.0, &repeater);
    let page = StackPanel::create();
    let mut elements = [scroller.clone(), faulty];
    if !list_first {
        elements.reverse();
    }
    elements.iter().for_each(|element| support::append_child(&page, element));
    let scene = Scene::new(page);
    let top = if list_first { 0 } else { 20 };
    let green = |pixels: &[u8]| [top + 10, top + 60, top + 95].map(|y| pixel(pixels, 50, y));

    let pixels = scene.frame();
    assert_one_report();
    assert_eq!(green(&pixels), [GREEN; 3], "the first items");

    ScrollViewer::change_view_with_animation(&scroller, None, Some(10_000.0), None, true).expect("ChangeView");
    scene.frame();
    let pixels = scene.frame();
    assert_eq!(ScrollViewer::vertical_offset(&scroller), 10_000.0);
    assert!(ItemsRepeater::try_get_element(&repeater, 201).is_some(), "item 201 exists");
    assert_eq!(green(&pixels), [GREEN; 3], "the items after scrolling");
    scene.click();

    if fault == Fault::ActualWidth {
        let popup = Popup::create();
        Popup::set_child(&popup, Some(&block(60.0, 60.0, "#FFFF0000"))).expect("child");
        Popup::set_horizontal_offset(&popup, 200.0).expect("HorizontalOffset");
        Popup::set_vertical_offset(&popup, 150.0).expect("VerticalOffset");
        support::append_child(&scene.page, &popup);
        Popup::set_is_open(&popup, true).expect("IsOpen");
        let pixels = scene.frame();
        let y = UIElement::transform_to_visual(&popup, None).offset_y as usize + 150 + 30;
        assert_eq!(pixel(&pixels, 230, y.min(299)), RED, "the popup");
    }
    assert_eq!(reports(), 0);
}

#[test]
fn runaway_beside_a_repeater() {
    within_a_minute(|| beside_a_repeater(Fault::SizeChanged, true));
    within_a_minute(|| beside_a_repeater(Fault::SizeChanged, false));
    within_a_minute(|| beside_a_repeater(Fault::ActualWidth, true));
    within_a_minute(|| beside_a_repeater(Fault::ActualWidth, false));
}

fn arrange_that_invalidates_the_layout(layout: &DependencyObject, _: &Strong<DependencyObject>, size: SizeF) -> SizeF {
    if may_change() {
        Layout::invalidate_measure(layout);
    }
    size
}

static RESTLESS_OVERRIDES: NonVirtualizingLayoutOverrides = NonVirtualizingLayoutOverrides {
    arrange_override: Some(arrange_that_invalidates_the_layout),
    ..NonVirtualizingLayoutOverrides::NONE
};

static RESTLESS_LAYOUT: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT),
    base: Some(NonVirtualizingLayout::class_vtable()),
    overrides: Some(&RESTLESS_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn runaway_layout_of_a_repeater_that_invalidates_itself_in_arrange() {
    within_a_minute(|| {
        let layout =
            NonVirtualizingLayout::create_derived(TypeIndex(TYPE_NONVIRTUALIZINGLAYOUT), &RESTLESS_LAYOUT, None);
        let list = ItemsRepeater::create();
        ItemsRepeater::set_layout(&list, Some(&layout)).expect("Layout");
        let scene = Scene::with(&list);
        scene.frame();
        let calls = CALLS.take();
        println!("{calls} calls in the first frame");
        assert!(calls < 1_000, "{calls} calls");
        assert_one_report();
        scene.click();
    });
}

// ---- a tree that is nested too deep ----

/// The stack of a main thread on Windows. A test thread has 2 MiB.
const MAIN_STACK: usize = 1024 * 1024;

fn on_main_stack(test: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().stack_size(MAIN_STACK).spawn(test).expect("thread");
    thread.join().expect("the test on the small stack");
}

/// The elements from `root` down to the innermost one, `root` first.
fn levels(root: &Strong<DependencyObject>) -> Vec<Strong<DependencyObject>> {
    let mut levels = vec![root.clone()];
    while let Some(child) = Border::child(levels.last().expect("one level")) {
        levels.push(child);
    }
    levels
}

fn is_left_out(element: &DependencyObject) -> bool {
    let zero = SizeF::default();
    UIElement::layout_slot(element).is_none()
        && (UIElement::render_size(element), UIElement::desired_size(element)) == (zero, zero)
}

/// Whether the innermost of `count` nested elements is laid out.
fn innermost_is_laid_out(count: u32) -> bool {
    Application::add_unhandled_exception(keep_report, null_mut());
    let root = TestRoot::new(WINDOW, 1.0);
    let innermost = block(20.0, 20.0, "#FF00FF00");
    root.set_content(&nested(count as usize - 1, innermost.clone()));
    root.layout().expect("layout");
    !is_left_out(&innermost)
}

#[test]
fn the_last_level_of_the_limit_is_laid_out() {
    on_main_stack(|| {
        assert!(innermost_is_laid_out(MAX_LAYOUT_DEPTH));
        assert_eq!(reports(), 0);
    });
}

#[test]
fn runaway_one_level_more_than_the_limit() {
    on_main_stack(|| {
        assert!(!innermost_is_laid_out(MAX_LAYOUT_DEPTH + 1));
        assert_one_report();
    });
}

#[test]
fn two_hundred_levels_with_a_text_are_laid_out() {
    on_main_stack(|| {
        support::install_committed_fonts();
        let text = TextBlock::create();
        text.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), Value::Str(Rc::from("deep"))).expect("Text");
        let scene = Scene::with(&nested(200, text.clone()));
        scene.frame();
        assert!(UIElement::render_size(&text).width > 10.0);
        assert_eq!(reports(), 0);
    });
}

/// 1000 elements inside each other, as `nest` makes them, beside the Button.
fn deep_tree(nest: fn(usize, Strong<DependencyObject>) -> Strong<DependencyObject>) {
    let innermost = block(20.0, 20.0, "#FF00FF00");
    let outer = nest(1_000, innermost.clone());
    set_width(&outer, 30.0);
    let scene = Scene::with(&outer);
    scene.frame();
    assert_one_report();
    scene.click();
    assert_eq!(UIElement::render_size(&outer).width, 30.0);
    assert!(is_left_out(&innermost));

    for frame in 0..20 {
        scene.frame();
        support::set_f64(&scene.button, PROP_FRAMEWORKELEMENT_WIDTH, 80.0 + f64::from(frame));
        set_width(&innermost, 20.0 + f64::from(frame));
    }
    scene.frame();
    assert_eq!(reports(), 0);
    assert!(!scene.wants_a_frame());
}

#[test]
fn runaway_deep_tree() {
    on_main_stack(|| deep_tree(nested));
}

#[test]
fn runaway_deep_tree_that_moves_up() {
    on_main_stack(|| {
        let innermost = block(20.0, 20.0, "#FF00FF00");
        let outer = nested(300, innermost.clone());
        let scene = Scene::with(&outer);
        scene.frame();
        assert_one_report();
        let levels = levels(&outer);
        assert!(!is_left_out(&levels[200]) && is_left_out(&levels[249]));

        // The lower part, as many levels as fit for sure.
        let (parent, lower) = (&levels[230], &levels[231]);
        Border::set_child(parent, None).expect("child");
        support::append_child(&scene.page, lower);
        scene.frame();
        let pixels = scene.frame();
        assert!(!is_left_out(&innermost));
        assert_eq!(pixel(&pixels, 10, 10), GREEN);
        assert_eq!(reports(), 0);
    });
}

static MEASURES_ITS_CHILD: ClassVTable =
    ClassVTable { measure_override: Some(measure_child), arrange_override: Some(arrange_child), ..PANEL };

fn measure_child(element: &DependencyObject, size: SizeF) -> SizeF {
    children(element).first().map_or(SizeF::default(), |child| {
        UIElement::measure(child, size);
        UIElement::desired_size(child)
    })
}

fn arrange_child(element: &DependencyObject, size: RectF) -> SizeF {
    children(element).iter().for_each(|child| UIElement::arrange(child, size));
    SizeF { width: size.width, height: size.height }
}

#[test]
fn runaway_deep_tree_of_panels_of_the_app() {
    on_main_stack(|| {
        deep_tree(|levels, content| {
            (0..levels).fold(content, |content, _| {
                let panel = panel(&MEASURES_ITS_CHILD);
                support::append_child(&panel, &content);
                panel
            })
        });
    });
}

#[test]
fn runaway_deep_tree_comes_and_goes() {
    on_main_stack(|| {
        let scene = Scene::with(&block(20.0, 20.0, "#FF00FF00"));
        scene.frame();
        let outer = nested(1_000, block(20.0, 20.0, "#FF00FF00"));
        support::append_child(&scene.page, &outer);
        scene.frame();
        assert_one_report();
        let children = Panel::children(&scene.page).expect("children");
        UIElementCollection::remove_at(&children, 1).expect("remove");
        scene.frame();
        scene.root.pump_at(scene.now());
        drop(outer);
        scene.frame();
        assert_eq!(reports(), 0);
    });
}

#[test]
fn runaway_laid_out_part_moves_into_the_deep_tree() {
    on_main_stack(|| {
        let green = block(40.0, 40.0, "#FF00FF00");
        let part = nested(3, green.clone());
        let scene = Scene::with(&part);
        assert_eq!(pixel(&scene.frame(), 20, 20), GREEN);

        let children = Panel::children(&scene.page).expect("children");
        UIElementCollection::remove_at(&children, 0).expect("remove");
        support::append_child(&scene.page, &nested(300, part));
        let pixels = scene.frame();
        assert_one_report();
        assert!(is_left_out(&green));
        assert_eq!(pixel(&pixels, 20, 20), [0; 4], "nothing is drawn at the old place");
    });
}

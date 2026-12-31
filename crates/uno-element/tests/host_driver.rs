//! The states of the `HostDriver` and what it answers (HOST-01, HOST-02), without a host: the test
//! brings the time, makes the frames and says what became of them.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_anim::{DoubleAnimation, Storyboard};
use uno_base::Strong;
use uno_composition::FrameSnapshot;
use uno_composition::frame_snapshot::replay;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority, DispatcherTimer};
use uno_element::host_driver::{DriverError, FrameOutcome, HostDriver, Next};
use uno_element::{
    Border, Button, Canvas, ContentPresenter, Control, ControlTemplate, EventIndex, FocusState, FrameworkElement,
    LayoutError, RoutedEventArgs, TemplateContext, TemplateFactory, TextBlock, UIElement,
    VisualTreeHelper, access_key_manager, composition_target,
};
use uno_element::text_editing::TextBox;
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, PROP_BORDER_BACKGROUND, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_TIMELINE_BEGINTIME,
    PROP_TEXTBLOCK_FOREGROUND, PROP_TIMELINE_DURATION, PROP_UIELEMENT_ACCESSKEY, PROP_UIELEMENT_OPACITY, TYPE_BUTTON, TYPE_TEXTBOX,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Duration, SizeF};

const MS: u64 = 1_000_000;
const SECOND: u64 = 1_000 * MS;
const AT_REST: Next = Next { draw: false, wake_at_ns: None };
const DRAW: Next = Next { draw: true, wake_at_ns: None };

extern "C" fn noop(_: *mut c_void) {}

fn pause_until(end: u64) -> Next {
    Next { draw: false, wake_at_ns: Some(end) }
}

/// A driver with a window of 200 by 100, and what draws for it.
struct Host {
    driver: Rc<HostDriver>,
    factory: SkiaDrawingFactory,
}

impl Host {
    fn empty() -> Host {
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let driver = Rc::new(HostDriver::new(queue));
        driver.content_root().set_size(SizeF { width: 200.0, height: 100.0 });
        Host { driver, factory: SkiaDrawingFactory::load_default().expect("load skia") }
    }

    /// Shows `content`, whose first frame was drawn at 0, and has nothing left to do.
    fn settled(content: &Strong<DependencyObject>) -> Host {
        let host = Host::empty();
        host.driver.content_root().set_root_visual(Some(content.clone())).expect("root visual");
        host.draw(0);
        assert_eq!(host.driver.drain(0), Ok(AT_REST));
        host
    }

    fn frame(&self, now: u64) -> Result<FrameSnapshot, DriverError> {
        self.driver.begin_frame();
        self.driver.frame(now, &self.factory, 0)
    }

    /// Draws one frame that reaches the surface. Returns its pixels.
    fn draw(&self, now: u64) -> Vec<u8> {
        let snapshot = self.frame(now).expect("frame");
        let mut target = self.factory.create_software_target(200, 100).expect("target");
        let session = target.session();
        session.clear(0);
        replay(&snapshot, session);
        self.driver.finished(FrameOutcome::Shown, now);
        target.read_pixels()
    }

    /// Begins a frame that ends with `outcome`, without a picture.
    fn failed(&self, outcome: FrameOutcome, now: u64) -> Next {
        self.driver.begin_frame();
        self.driver.finished(outcome, now)
    }
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("set");
}

fn solid(color: &str) -> Value {
    Value::Object(SolidColorBrush::from_string(color).expect("brush"))
}

/// A border of 50 by 20 in the corner of a canvas: the canvas and the border.
fn page() -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let (canvas, border) = (Canvas::create(), Border::create());
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    set(&border, PROP_BORDER_BACKGROUND, solid("#FFFF0000"));
    support::append_child(&canvas, &border);
    (canvas, border)
}

/// Begins an animation of `property` on `target`, from `from` to `to` in `duration_ms` after `begin_ms`.
fn begin(target: &Strong<DependencyObject>, property: &str, (from, to): (f64, f64), begin_ms: i64, duration_ms: i64) {
    let animation = DoubleAnimation::create();
    set(&animation, PROP_DOUBLEANIMATION_FROM, Value::F64(from));
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(to));
    set(&animation, PROP_TIMELINE_BEGINTIME, Value::Struct(StructValue::TimeSpan(begin_ms * 10_000)));
    let duration = Duration::TimeSpan(duration_ms * 10_000);
    set(&animation, PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(duration)));
    set(&animation, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, Value::Bool(true));
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, property).expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    Storyboard::begin(&storyboard).expect("begin");
}

fn key_down() -> InputEvent<'static> {
    InputEvent::new(InputKind::KeyDown, MS).with_key(65, 0x1E, 1)
}

#[test]
fn a_driver_without_content_owes_one_frame() {
    let host = Host::empty();
    assert_eq!(host.driver.next(0), DRAW);
    assert_eq!(host.driver.drain(0), Ok(DRAW));
    host.draw(0);
    assert_eq!(host.driver.next(5 * SECOND), AT_REST);
    assert_eq!((host.driver.frames(), host.driver.drains()), (1, 1));
}

#[test]
fn a_delayed_animation_gives_a_wake_and_no_draw() {
    let (canvas, border) = page();
    let host = Host::settled(&canvas);
    begin(&border, "Opacity", (1.0, 0.0), 2_000, 1_000);
    assert!(host.driver.next(16 * MS).draw, "a new animation starts its clock in a frame");
    host.draw(16 * MS);
    let start = 2_016 * MS;
    assert_eq!(host.driver.next(16 * MS), Next { draw: false, wake_at_ns: Some(start) });
    assert_eq!(host.driver.next(start - 1), Next { draw: false, wake_at_ns: Some(start) });
    assert_eq!(host.driver.next(start), DRAW);
}

#[test]
fn a_failed_first_frame_is_owed() {
    let host = Host::empty();
    assert_eq!(host.failed(FrameOutcome::Empty, SECOND), pause_until(SECOND + 16 * MS), "nothing was ever shown");
    assert_eq!(host.driver.next(SECOND + 16 * MS), DRAW);
    host.draw(SECOND + 16 * MS);
    assert_eq!(host.failed(FrameOutcome::Empty, 2 * SECOND), AT_REST, "the app says that nothing changed");
    assert_eq!(host.driver.failures(), 0);
}

/// Asks for another layout after each one, so that layout never settles.
extern "C" fn lay_out_again(_ctx: *mut c_void, sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    UIElement::invalidate_measure(sender);
}

#[test]
fn a_layout_that_fails_pauses() {
    let (canvas, _border) = page();
    let host = Host::settled(&canvas);
    let event = FrameworkElement::LAYOUT_UPDATED;
    UIElement::add_handler(&canvas, event, lay_out_again, std::ptr::null_mut(), None, false);

    let mut now = SECOND;
    for round in 1..=10 {
        // The budget of a pass can end on a layout that is clean by chance. The next pass then succeeds.
        UIElement::invalidate_measure(&canvas);
        assert!(host.driver.next(now).draw, "round {round}: the frame is due");
        assert_eq!(host.frame(now).err(), Some(DriverError::Layout(LayoutError::Cycle)));
        let next = host.driver.finished(FrameOutcome::Empty, now);
        assert!(!next.draw, "round {round}: a pause, not the next frame at once");
        let end = next.wake_at_ns.expect("the end of the pause");
        assert!(end > now, "round {round}");
        assert_eq!(host.driver.failures(), round);
        now = end;
    }
}

#[test]
fn the_pause_doubles_to_one_second() {
    let host = Host::empty();
    let mut now = SECOND;
    for pause_ms in [16, 32, 64, 128, 256, 512, 1_000, 1_000] {
        let end = now + pause_ms * MS;
        assert_eq!(host.failed(FrameOutcome::Later, now), pause_until(end));
        assert_eq!(host.driver.next(end - 1), pause_until(end), "one nanosecond before the end");
        assert_eq!(host.driver.next(end), DRAW, "at the end");
        now = end;
    }
    host.draw(now);
    assert_eq!((host.driver.failures(), host.driver.next(now)), (0, AT_REST));
    assert_eq!(host.failed(FrameOutcome::Later, now), pause_until(now + 16 * MS), "it starts again");
}

#[test]
fn a_surface_that_is_good_again_draws_without_a_pause() {
    let host = Host::empty();
    assert_eq!(host.failed(FrameOutcome::Again, SECOND), DRAW);
}

/// Times come from the system. One that is older than the latest drain changes nothing.
#[test]
fn a_time_that_goes_back_does_not_begin_the_pause_again() {
    let host = Host::empty();
    let end = SECOND + 16 * MS;
    host.failed(FrameOutcome::Later, SECOND);
    assert_eq!(host.driver.drain(end), Ok(DRAW));
    assert_eq!(host.driver.next(0), DRAW);
    assert_eq!(host.failed(FrameOutcome::Later, u64::MAX), DRAW, "no pause fits behind the last time");
}

#[test]
fn a_frame_in_flight_is_waited_for() {
    let (canvas, _border) = page();
    let host = Host::settled(&canvas);
    host.driver.owe_frame();
    host.driver.begin_frame();
    host.driver.owe_frame();
    host.driver.owe_frame();
    assert_eq!(host.driver.next(MS), AT_REST);
    assert_eq!(host.driver.drain(SECOND), Ok(AT_REST));
    assert_eq!(host.driver.finished(FrameOutcome::Shown, SECOND), DRAW);
    host.draw(SECOND);
    assert_eq!(host.driver.next(SECOND), AT_REST, "one frame for both requests");
}

#[test]
fn a_window_that_is_seen_again_owes_one_frame() {
    let (canvas, _border) = page();
    let host = Host::settled(&canvas);
    host.driver.set_visible(true);
    assert_eq!(host.driver.next(0), AT_REST, "it was visible");
    host.driver.set_visible(false);
    host.driver.owe_frame();
    assert_eq!((host.driver.next(0), host.driver.is_visible()), (AT_REST, false));
    host.driver.set_visible(true);
    assert_eq!((host.driver.next(0), host.driver.is_visible()), (DRAW, true));
}

#[test]
fn an_activation_owes_no_frame_and_a_key_does() {
    let (canvas, _border) = page();
    let host = Host::settled(&canvas);
    for kind in [InputKind::Activated, InputKind::Deactivated] {
        host.driver.input(&InputEvent::new(kind, MS), 0).expect("input");
        assert_eq!(host.driver.next(0), AT_REST, "{kind:?}");
    }
    host.driver.input(&key_down(), 0).expect("input");
    assert_eq!(host.driver.next(0), DRAW);
    host.draw(0);
    let refused = InputEvent::new(InputKind::PointerMove, MS).with_pointer(1, PointerDeviceKind::Mouse, f64::NAN, 0.0);
    assert!(host.driver.input(&refused, 0).is_err());
    assert_eq!(host.driver.next(0), AT_REST, "an event that is refused");
}

thread_local! {
    static DRIVER: RefCell<Option<Rc<HostDriver>>> = const { RefCell::new(None) };
    static LOG: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

fn log(entry: &'static str) {
    LOG.with_borrow_mut(|log| log.push(entry));
}

fn log_frame(_ctx: usize, _now_ns: u64) {
    log("frame");
}

extern "C" fn log_work(_ctx: *mut c_void) {
    log("work");
}

#[test]
fn a_frame_commits_before_the_settle_rounds() {
    let (canvas, _border) = page();
    let host = Host::settled(&canvas);
    let token = composition_target::add_rendering_handler(log_frame, 0);
    for (settle, expected) in [(0, vec!["frame"]), (8, vec!["frame", "work", "frame"])] {
        host.driver.queue().try_enqueue(DispatcherQueuePriority::Normal, log_work, std::ptr::null_mut());
        host.driver.begin_frame();
        host.driver.frame(MS, &host.factory, settle).expect("frame");
        host.driver.finished(FrameOutcome::Shown, MS);
        assert_eq!(LOG.take(), expected, "{settle} rounds");
        host.driver.drain(MS).expect("drain");
        LOG.take();
    }
    composition_target::remove_rendering_handler(token);
}

extern "C" fn show_key_tips(_ctx: *mut c_void) {
    let root = DRIVER.with_borrow(|driver| Rc::clone(driver.as_ref().expect("driver").content_root()));
    access_key_manager::enter_display_mode(&root.xaml_root());
}

/// The popup of a key tip is made in a frame, so showing one has to ask for it.
#[test]
fn key_tips_without_a_key_give_a_draw() {
    support::install_committed_fonts();
    for by_timer in [false, true] {
        let (canvas, border) = page();
        set(&border, PROP_UIELEMENT_ACCESSKEY, Value::Str("A".into()));
        let host = Host::settled(&canvas);
        DRIVER.set(Some(Rc::clone(&host.driver)));
        let timer = DispatcherTimer::new();
        if by_timer {
            timer.set_interval(1_000_000).expect("100 ms");
            timer.add_tick(show_key_tips, std::ptr::null_mut());
            timer.start().expect("start");
        } else {
            host.driver.queue().try_enqueue(DispatcherQueuePriority::Normal, show_key_tips, std::ptr::null_mut());
        }
        let next = host.driver.drain(100 * MS).expect("drain");
        timer.stop().expect("stop");
        assert!(next.draw, "by a timer: {by_timer}");
        assert!(VisualTreeHelper::get_open_popups(host.driver.content_root()).is_empty());
        host.draw(100 * MS);
        assert_eq!(VisualTreeHelper::get_open_popups(host.driver.content_root()).len(), 1, "by a timer: {by_timer}");
        access_key_manager::exit_display_mode();
        DRIVER.take();
    }
}

/// Calls the driver as an app or its host services may.
fn call_the_driver(entry: &'static str) {
    log(entry);
    let driver = DRIVER.with_borrow(Clone::clone).expect("driver");
    driver.owe_frame();
    driver.next(0);
    driver.set_visible(false);
    driver.set_visible(true);
}

extern "C" fn on_click(_ctx: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
    call_the_driver("click");
}

extern "C" fn on_work(_ctx: *mut c_void) {
    call_the_driver("work");
}

fn on_rendering(_ctx: usize, _now_ns: u64) {
    call_the_driver("frame");
}

fn button_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    set(&root, PROP_BORDER_BACKGROUND, solid("#FF0000FF"));
    root
}

#[test]
fn a_call_from_a_handler_finds_the_driver() {
    let button = Button::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template));
    Control::set_template(&button, Some(&template)).expect("template");
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), on_click, std::ptr::null_mut(), None, false);
    let host = Host::settled(&button);
    DRIVER.set(Some(Rc::clone(&host.driver)));

    let contact = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    for (kind, pressed) in [(InputKind::PointerDown, contact), (InputKind::PointerUp, 0)] {
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, 100.0, 50.0, MS)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | pressed);
        host.driver.input(&event, 0).expect("input");
    }
    host.driver.queue().try_enqueue(DispatcherQueuePriority::Normal, on_work, std::ptr::null_mut());
    host.driver.drain(MS).expect("drain");
    let token = composition_target::add_rendering_handler(on_rendering, 0);
    host.draw(MS);
    composition_target::remove_rendering_handler(token);
    DRIVER.take();
    assert_eq!(LOG.take(), ["click", "work", "frame"]);
    assert_eq!(host.driver.next(MS), DRAW, "the request from inside the frame is kept");
}

fn text_box_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let content = ContentPresenter::create();
    cx.register_name("ContentElement", &content).expect("ContentElement");
    content
}

/// D-07: the caret blinks as in WinUI, so a page with the focus in a text box is not idle.
#[test]
fn a_focused_text_box_keeps_the_timer_of_its_caret() {
    support::install_committed_fonts();
    let text_box = TextBox::create();
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_TEXTBOX), TemplateFactory::new(text_box_template));
    Control::set_template(&text_box, Some(&template)).expect("template");
    let host = Host::settled(&text_box);
    assert!(UIElement::focus(&text_box, FocusState::Programmatic));
    host.driver.drain(0).expect("drain");
    host.draw(0);
    for _ in 0..4 {
        let next = host.driver.next(host.driver.queue().now_ns().expect("time"));
        let wake = next.wake_at_ns.expect("the caret blinks");
        assert!(!next.draw);
        assert!(host.driver.drain(wake).expect("drain").draw, "it blinks in a frame");
        host.draw(wake);
    }
}

/// Given_CompositionTarget.When_Animation_Starts_After_Idle_Then_It_Starts_From_Now
#[test]
fn when_animation_starts_after_idle_then_it_starts_from_now() {
    let (canvas, border) = page();
    let host = Host::settled(&canvas);
    let start = 10 * SECOND;
    assert_eq!(host.driver.drain(start), Ok(AT_REST));
    begin(&border, "Width", (0.0, 1_000.0), 0, 1_000_000);
    assert!(host.driver.next(start).draw);
    host.draw(start);
    host.draw(start + 100 * MS);
    let width = UIElement::render_size(&border).width;
    assert!(width < 0.5, "it ran for 0.1 s and shows {width} s");
}

/// Given_CompositionTarget.When_Content_Changes_While_Minimized_Then_Restore_Presents_It
#[test]
fn when_content_changes_while_minimized_then_restore_presents_it() {
    support::install_committed_fonts();
    let text = TextBlock::create();
    TextBlock::set_text(&text, Value::Str("Before".into())).expect("text");
    set(&text, PROP_TEXTBLOCK_FOREGROUND, solid("#FF000000"));
    let host = Host::settled(&text);
    let before = host.draw(MS);

    host.driver.set_visible(false);
    TextBlock::set_text(&text, Value::Str("After".into())).expect("text");
    let now = SECOND;
    assert_eq!(host.driver.drain(now), Ok(AT_REST), "nothing is drawn while it is hidden");
    host.driver.set_visible(true);
    assert_eq!(host.driver.next(now), DRAW);
    let after = host.draw(now);
    assert!(before != after, "the new text is there");
    assert_eq!(host.driver.next(now), AT_REST);
}

thread_local! {
    static BORDER: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static WRITTEN: Cell<f64> = const { Cell::new(0.0) };
    static SEEN: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

fn border() -> Strong<DependencyObject> {
    BORDER.with_borrow(Clone::clone).expect("border")
}

fn f64_of(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("{other:?}"),
    }
}

extern "C" fn write_width(_ctx: *mut c_void) {
    let width = if WRITTEN.get() == 120.0 { 100.0 } else { 120.0 };
    WRITTEN.set(width);
    support::set_f64(&border(), PROP_FRAMEWORKELEMENT_WIDTH, width);
}

fn compare_width(_ctx: usize, _now_ns: u64) {
    let (frames, stale) = SEEN.get();
    let is_stale = f64_of(&border(), PROP_FRAMEWORKELEMENT_ACTUALWIDTH) != WRITTEN.get();
    SEEN.set((frames + 1, stale + u32::from(is_stale)));
}

/// Given_CompositionTarget.When_Rendering_Then_Layout_Of_The_Tick_Is_Current. The work before the
/// frame stands for Uno's `FrameStarting`.
#[test]
fn when_rendering_then_layout_of_the_tick_is_current() {
    let (canvas, target) = page();
    let host = Host::settled(&canvas);
    BORDER.set(Some(target));
    let token = composition_target::add_rendering_handler(compare_width, 0);
    for frame in 1..=5 {
        host.driver.queue().try_enqueue(DispatcherQueuePriority::Normal, write_width, std::ptr::null_mut());
        assert!(host.driver.drain(frame * 16 * MS).expect("drain").draw);
        host.draw(frame * 16 * MS);
    }
    composition_target::remove_rendering_handler(token);
    BORDER.take();
    assert_eq!(SEEN.get(), (5, 0), "frames, and frames that saw the layout before");
}

fn write_opacity(_ctx: usize, _now_ns: u64) {
    let opacity = if WRITTEN.get() == 0.4 { 0.6 } else { 0.4 };
    WRITTEN.set(opacity);
    support::set_f64(&border(), PROP_UIELEMENT_OPACITY, opacity);
}

/// Given_CompositionTarget.When_Rendering_Handler_Writes_Then_Recorded_In_Same_Tick
#[test]
fn when_rendering_handler_writes_then_recorded_in_same_tick() {
    let (canvas, target) = page();
    let host = Host::settled(&canvas);
    BORDER.set(Some(target));
    let token = composition_target::add_rendering_handler(write_opacity, 0);
    for frame in 1..=5 {
        assert!(host.driver.next(frame * 16 * MS).draw, "a handler keeps the frames coming");
        let alpha = host.draw(frame * 16 * MS)[3];
        let written = (WRITTEN.get() * 255.0).round();
        assert!((f64::from(alpha) - written).abs() <= 1.0, "frame {frame}: alpha {alpha}, written {written}");
    }
    composition_target::remove_rendering_handler(token);
    BORDER.take();
}

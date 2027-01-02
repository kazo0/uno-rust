//! The states of the `HostDriver` and what it answers (HOST-01, HOST-02), without a host: the test
//! brings the time, makes the frames and says what became of them.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use uno_anim::{DoubleAnimation, Storyboard, time_manager};
use uno_appmodel::{Clipboard, DataPackage, DisplayInformation};
use uno_base::{Strong, Weak};
use uno_binding::{
    BindableObject, Binding, BindingMode, ExternalObjectReference, PropertyChangeFn, SourceError, set_binding,
};
use uno_composition::FrameSnapshot;
use uno_composition::frame_snapshot::replay;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority, DispatcherTimer};
use uno_element::host_driver::{DriverError, FrameOutcome, HostDriver, Next};
use uno_element::automation::FrameworkElementAutomationPeer;
use uno_element::dialogs::content_dialog::ContentDialog;
use uno_element::dropdowns::{auto_suggest_box::AutoSuggestBox, combo_box::ComboBox};
use uno_element::repeater::{
    DataTemplateComponent, ElementFactory, ElementFactoryError, ElementFactoryOverrides, ItemsRepeater,
    PHASE_REACHED_END, RecyclePool, StackLayout, set_data_template_component,
};
use uno_element::selectors::{collection_view_source::CollectionViewSource, list_view::ListView, selector::Selector};
use uno_element::simple_transitions::{BrushTransition, ScalarTransition, has_active_brush_transitions};
use uno_element::text_editing::{CommandBarFlyout, TextBox};
use uno_element::window::install_window_factory;
use uno_element::xaml_root::{XamlRoot, XamlRootChangedEventArgs};
use uno_element::{
    Border, Button, Canvas, ContentPresenter, ContentRoot, Control, ControlTemplate, DataTemplate,
    DependencyObjectCollection, EventIndex, Flyout, FlyoutBase, FocusManager, FocusState, FontFamily, FrameworkElement,
    Grid, Image, ItemCollection, ItemsControl, LayoutError, Panel, Popup, RelativePanel, RoutedEventArgs, StackPanel, TemplateContext,
    TemplateFactory, TextBlock, ToolTip, UIElement, UIElementCollection, VisualTreeHelper, Window, access_key_manager,
    active_transition_count, composition_target, get_actual_tool_tip, pending_load_count, set_tool_tip, update_layout,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
    UNO_INPUT_FLAG_LEFT_BUTTON, UNO_INPUT_FLAG_PRIMARY,
};
use uno_imaging::{BitmapImage, pending_image_releases};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, type_by_name};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_FOCUSMANAGER_GETTINGFOCUS, EVENT_FOCUSMANAGER_GOTFOCUS,
    EVENT_FOCUSMANAGER_LOSINGFOCUS, EVENT_FOCUSMANAGER_LOSTFOCUS, EVENT_UIELEMENT_HOLDING,
    EVENT_UIELEMENT_POINTERENTERED, EVENT_UIELEMENT_POINTERPRESSED, PROP_BITMAPIMAGE_CREATEOPTIONS, PROP_BORDER_BACKGROUND,
    PROP_BORDER_BACKGROUNDTRANSITION, PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
    PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGE_SOURCE, PROP_RELATIVEPANEL_LEFTOF, PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FOREGROUND,
    PROP_TEXTBLOCK_TEXT, PROP_TEXTBOX_TEXT,
    PROP_TIMELINE_BEGINTIME, PROP_TIMELINE_DURATION, PROP_TIMELINE_REPEATBEHAVIOR, PROP_UIELEMENT_ACCESSKEY,
    PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_OPACITYTRANSITION, TYPE_AUTOSUGGESTBOX,
    TYPE_BUTTON, TYPE_COMBOBOX, TYPE_CONTENTCONTROL, TYPE_CONTENTDIALOG, TYPE_ELEMENTFACTORY, TYPE_TEXTBOX,
};
use uno_props::{
    ClassVTable, DependencyObject, SolidColorBrush, StructValue, Theme, UnhandledExceptionEventArgs, Value,
};
use uno_styling::{Application, ResourceDictionary, ResourceKey, Style};
use uno_types::{Duration, RepeatBehavior, SizeF};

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
fn runaway_layout_updated_draws_the_last_layout_without_a_retry() {
    let (canvas, _border) = page();
    let host = Host::settled(&canvas);
    let event = FrameworkElement::LAYOUT_UPDATED;
    UIElement::add_handler(&canvas, event, lay_out_again, std::ptr::null_mut(), None, false);

    // Plan 28-05 recovers from repeated invalidation inside a frame.
    let stops = uno_props::handler_nesting::stops();
    UIElement::invalidate_measure(&canvas);
    let pixels = host.draw(SECOND);
    assert_eq!(uno_props::handler_nesting::stops(), stops + 1);
    assert_eq!(host.driver.failures(), 0);
    assert_eq!(pixels, host.draw(2 * SECOND));
    assert_eq!(uno_props::handler_nesting::stops(), stops + 1);
}

#[test]
fn a_layout_that_fails_pauses() {
    // A broken constraint graph remains a layout error even with cycle recovery.
    let panel = RelativePanel::create();
    let child = Border::create();
    support::append_child(&panel, &child);
    let host = Host::settled(&panel);
    set(&child, PROP_RELATIVEPANEL_LEFTOF, Value::Str(Rc::from("nobody")));

    let mut now = SECOND;
    for round in 1..=10 {
        UIElement::invalidate_measure(&panel);
        assert!(host.driver.next(now).draw, "round {round}: the frame is due");
        assert_eq!(host.frame(now).err(), Some(DriverError::Layout(LayoutError::RelativePanelNameNotFound)));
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

/// An app that asks for the next frame in each one and never gives a picture.
#[test]
fn empty_frames_that_ask_for_the_next_are_faults_in_a_row() {
    let host = Host::settled(&Canvas::create());
    let mut now = SECOND;
    for (failures, pause_ms) in [(1, 16), (2, 32), (3, 64)] {
        host.driver.begin_frame();
        host.driver.owe_frame();
        let end = now + pause_ms * MS;
        assert_eq!(host.driver.finished(FrameOutcome::Empty, now), pause_until(end));
        assert_eq!(host.driver.failures(), failures);
        now = end;
    }
    assert_eq!(host.failed(FrameOutcome::Empty, now), AT_REST, "nothing changed, and nobody asked");
    assert_eq!(host.driver.failures(), 0);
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

// ---- The end (D-02, CO-161) -----------------------------------------------------------------------

type Element = Strong<DependencyObject>;

/// The context of a handler that writes `name` into the log. It is never freed.
fn named(name: &'static str) -> *mut c_void {
    Box::into_raw(Box::new(name)).cast()
}

fn log_ctx(ctx: *mut c_void) {
    // SAFETY: `named` made the pointer.
    log(unsafe { *ctx.cast::<&'static str>() });
}

extern "C" fn log_event(ctx: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    log_ctx(ctx);
}

fn on(element: &Element, event: EventIndex, name: &'static str) {
    UIElement::add_handler(element, event, log_event, named(name), None, false);
}

fn sorted_log() -> Vec<&'static str> {
    let mut entries = LOG.take();
    entries.sort_unstable();
    entries
}

struct Source;

impl BindableObject for Source {
    fn get(&self, _name: &str) -> Result<Option<Value>, SourceError> {
        Ok(Some(Value::Str("Bound".into())))
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        log("edit written");
        Ok(())
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

/// Starts an app that shows `page` in the window of `host`. Returns its window.
fn start_app(host: &Host, page: &Element) -> Element {
    install_window_factory();
    Application::start(|| Application::create_subclass(Application::class_vtable())).expect("start");
    let window = Application::window().expect("the window");
    Window::bind_content_root(&window, Rc::clone(host.driver.content_root())).expect("the root of the window");
    Window::set_content(&window, Some(page.clone())).expect("Content");
    Window::add_closed_handler(&window, log_event, named("window closed"), None);
    window
}

fn templated(control: Element, class: u32, template: fn(&mut TemplateContext) -> Element) -> Element {
    let template = ControlTemplate::create_for_target(TypeIndex(class), TemplateFactory::new(template));
    Control::set_template(&control, Some(&template)).expect("template");
    control
}

fn type_x(host: &Host) {
    host.driver.input(&InputEvent::new(InputKind::Character, MS).with_text("x"), 0).expect("input");
}

/// A click in the middle of the window.
fn click(host: &Host, now: u64) {
    let contact = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
    for (kind, pressed) in [(InputKind::PointerDown, contact), (InputKind::PointerUp, 0)] {
        let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, 100.0, 50.0, now)
            .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | pressed);
        host.driver.input(&event, now).expect("input");
    }
}

fn dialog_template(cx: &mut TemplateContext) -> Element {
    let (container, layout_root, background) = (Border::create(), Grid::create(), Border::create());
    for (name, part) in [("Container", &container), ("LayoutRoot", &layout_root), ("BackgroundElement", &background)] {
        cx.register_name(name, part).expect(name);
    }
    Border::set_child(&container, Some(&layout_root)).expect("child");
    support::append_child(&layout_root, &background);
    container
}

/// An app with everything open that an app can have open.
struct OldApp {
    page: Element,
    text: Element,
    text_box: Element,
    popup: Element,
    flyout: Element,
    dialog: Element,
    window: Element,
}

impl OldApp {
    fn start(host: &Host) -> OldApp {
        support::install_committed_fonts();
        let binding = Binding::with_path("Item");
        Binding::set_mode(&binding, BindingMode::TwoWay).expect("Mode");
        Binding::set_source(&binding, Value::Object(ExternalObjectReference::wrap(Rc::new(Source)))).expect("Source");
        let text = TextBlock::create();
        set_binding(&text, PropertyIndex(PROP_TEXTBLOCK_TEXT), &binding);
        let text_box = templated(TextBox::create(), TYPE_TEXTBOX, text_box_template);
        set_binding(&text_box, PropertyIndex(PROP_TEXTBOX_TEXT), &binding);
        let popup = Popup::create();
        Popup::set_child(&popup, Some(&Border::create())).expect("Child");
        let target = Border::create();
        let page = StackPanel::create();
        for child in [&text, &text_box, &popup, &target] {
            support::append_child(&page, child);
        }
        for (element, name) in [(&page, "page unloaded"), (&text, "text unloaded"), (&text_box, "text box unloaded")] {
            on(element, FrameworkElement::UNLOADED, name);
        }
        let window = start_app(host, &page);
        host.draw(0);
        host.driver.drain(0).expect("drain");

        let flyout = Flyout::create();
        Flyout::set_content(&flyout, Value::Object(Border::create())).expect("Content");
        FlyoutBase::add_closed_handler(&flyout, log_event, named("flyout closed"), None);
        let dialog = templated(ContentDialog::create(), TYPE_CONTENTDIALOG, dialog_template);
        ContentDialog::add_closed_handler(&dialog, log_event, named("dialog closed"), None);
        Popup::set_is_open(&popup, true).expect("IsOpen");
        FlyoutBase::show_at(&flyout, &target).expect("ShowAt");
        ContentDialog::show_async(&dialog).expect("ShowAsync");
        for _ in 0..3 {
            host.driver.drain(0).expect("drain");
            host.draw(0);
        }
        // The edit is written when the box loses the focus.
        assert!(UIElement::focus(&text_box, FocusState::Programmatic));
        host.driver.drain(0).expect("drain");
        type_x(host);
        let app = OldApp { page, text, text_box, popup, flyout, dialog, window };
        assert_eq!(app.open(), [true; 3], "popup, flyout, dialog");
        assert_eq!(LOG.take(), [""; 0], "the edit is pending");
        app
    }

    fn open(&self) -> [bool; 3] {
        [Popup::is_open(&self.popup), FlyoutBase::is_open(&self.flyout), ContentDialog::is_showing(&self.dialog)]
    }

    fn weak(self) -> Vec<(&'static str, Weak<DependencyObject>)> {
        let OldApp { page, text, text_box, popup, flyout, dialog, window } = self;
        [
            ("page", page),
            ("text", text),
            ("text box", text_box),
            ("popup", popup),
            ("flyout", flyout),
            ("dialog", dialog),
            ("window", window),
        ]
        .map(|(name, element)| (name, element.downgrade()))
        .into()
    }
}

#[test]
fn an_end_leaves_nothing_alive() {
    let host = Host::empty();
    let app = OldApp::start(&host);
    host.driver.end(SECOND);
    assert_eq!(app.open(), [false; 3], "popup, flyout, dialog");
    assert_eq!(
        sorted_log(),
        [
            "dialog closed",
            "edit written",
            "flyout closed",
            "page unloaded",
            "text box unloaded",
            "text unloaded",
            "window closed",
        ]
    );
    for now in [SECOND, 2 * SECOND, 6 * SECOND] {
        assert_eq!(host.driver.next(now), AT_REST);
    }
    assert!(VisualTreeHelper::get_open_popups(host.driver.content_root()).is_empty());
    let alive = |weak: &[(&'static str, Weak<DependencyObject>)]| -> Vec<&'static str> {
        weak.iter().filter(|(_, element)| element.upgrade().is_some()).map(|(name, _)| *name).collect()
    };
    assert_eq!(alive(&app.weak()), [""; 0], "still alive");
    assert_eq!(host.driver.queue().next_wake(), None, "no work and no timer is left");
    let root = Rc::downgrade(host.driver.content_root());
    drop(host);
    assert!(root.upgrade().is_none(), "the content root");
    assert_eq!(LOG.take(), [""; 0], "nothing comes twice");
}

#[test]
fn the_next_app_starts_clean() {
    let host = Host::empty();
    OldApp::start(&host);
    host.driver.end(SECOND);
    drop(host);
    LOG.take();

    let host = Host::empty();
    assert!(Application::existing().is_none() && Application::window().is_none());
    let button = templated(Button::create(), TYPE_BUTTON, button_template);
    on(&button, FrameworkElement::LOADED, "loaded");
    on(&button, EventIndex(EVENT_BUTTONBASE_CLICK), "click");
    start_app(&host, &button);
    assert!(host.driver.next(0).draw);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    assert_eq!(LOG.take(), ["loaded"]);
    click(&host, SECOND);
    assert_eq!(LOG.take(), ["click"]);
    host.draw(SECOND);
    assert_eq!(host.driver.drain(SECOND), Ok(AT_REST));
    assert_eq!(host.driver.next(6 * SECOND), AT_REST);

    // A flyout of the next app opens, at a target that had the one of the old app or not.
    let flyout = Flyout::create();
    FlyoutBase::show_at(&flyout, &button).expect("ShowAt");
    assert!(FlyoutBase::is_open(&flyout));
}

extern "C" fn refuse(_: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
    log("refused");
    args.set_handled(true);
}

/// The popup of a key tip belongs to the root and not to the page.
#[test]
fn an_end_closes_the_key_tips() {
    support::install_committed_fonts();
    let (canvas, border) = page();
    set(&border, PROP_UIELEMENT_ACCESSKEY, Value::Str("A".into()));
    let host = Host::empty();
    start_app(&host, &canvas);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    let root = host.driver.content_root();
    access_key_manager::enter_display_mode(&root.xaml_root());
    host.draw(0);
    let tips = VisualTreeHelper::get_open_popups(root);
    assert_eq!(tips.len(), 1);
    host.driver.end(SECOND);
    assert!(!Popup::is_open(&tips[0]));
    assert!(VisualTreeHelper::get_open_popups(root).is_empty());
}

#[test]
fn a_handler_that_refuses_to_close_does_not_stop_an_end() {
    let host = Host::empty();
    let (canvas, _border) = page();
    on(&canvas, FrameworkElement::UNLOADED, "unloaded");
    let window = start_app(&host, &canvas);
    Window::add_closed_handler(&window, refuse, std::ptr::null_mut(), None);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    host.driver.end(SECOND);
    assert_eq!(LOG.take(), ["window closed", "refused", "unloaded"], "the app is not asked twice");
    assert!(host.driver.content_root().root_visual().is_none());
    assert!(Application::existing().is_none() && Application::window().is_none());
    assert_eq!(host.driver.next(SECOND), AT_REST);
}

/// The close button asked the app already.
#[test]
fn a_window_that_was_closed_hears_nothing_of_the_end() {
    let host = Host::empty();
    let (canvas, _border) = page();
    let window = start_app(&host, &canvas);
    assert!(Window::close(&window));
    assert_eq!(LOG.take(), ["window closed"]);
    host.driver.end(SECOND);
    assert_eq!(LOG.take(), [""; 0]);
}

extern "C" fn end_again(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    call_the_driver("end again");
    DRIVER.with_borrow(Clone::clone).expect("driver").end(0);
}

#[test]
fn end_twice_and_calls_after_it_do_nothing() {
    let host = Host::empty();
    let button = templated(Button::create(), TYPE_BUTTON, button_template);
    on(&button, EventIndex(EVENT_BUTTONBASE_CLICK), "click");
    on(&button, FrameworkElement::UNLOADED, "unloaded");
    UIElement::add_handler(&button, FrameworkElement::UNLOADED, end_again, std::ptr::null_mut(), None, false);
    let window = start_app(&host, &button);
    Window::add_closed_handler(&window, end_again, std::ptr::null_mut(), None);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    DRIVER.set(Some(Rc::clone(&host.driver)));
    host.driver.end(SECOND);
    DRIVER.take();
    assert_eq!(LOG.take(), ["window closed", "end again", "unloaded", "end again"]);

    let token = composition_target::add_rendering_handler(log_frame, 0);
    host.driver.queue().try_enqueue(DispatcherQueuePriority::Normal, log_work, std::ptr::null_mut());
    // What an app that lives on would put there.
    host.driver.content_root().set_root_visual(Some(button)).expect("root visual");
    let counts = (host.driver.frames(), host.driver.drains());
    host.driver.end(2 * SECOND);
    host.driver.set_visible(true);
    host.driver.owe_frame();
    click(&host, 2 * SECOND);
    assert_eq!(host.driver.drain(2 * SECOND), Ok(AT_REST));
    host.driver.begin_frame();
    for settle in [0, 8] {
        let snapshot = host.driver.frame(2 * SECOND, &host.factory, settle).expect("frame");
        assert!(snapshot.items.is_empty() && snapshot.damage.is_empty());
    }
    for outcome in [FrameOutcome::Shown, FrameOutcome::Again, FrameOutcome::Later, FrameOutcome::Empty] {
        assert_eq!(host.driver.finished(outcome, 2 * SECOND), AT_REST, "{outcome:?}");
    }
    assert_eq!(host.driver.next(60 * SECOND), AT_REST);
    assert_eq!(LOG.take(), [""; 0]);
    assert_eq!((host.driver.frames(), host.driver.drains()), counts);
    composition_target::remove_rendering_handler(token);
}

#[test]
fn an_end_without_content_and_without_a_window() {
    let host = Host::empty();
    host.driver.end(SECOND);
    assert_eq!(host.driver.next(SECOND), AT_REST, "the first frame is not owed any more");
    drop(host);

    let (canvas, _border) = page();
    on(&canvas, FrameworkElement::UNLOADED, "unloaded");
    let host = Host::settled(&canvas);
    host.driver.end(SECOND);
    assert_eq!(LOG.take(), ["unloaded"]);
    assert!(host.driver.content_root().root_visual().is_none());
}

extern "C" fn work_again(_ctx: *mut c_void) {
    log("work");
    let queue = DispatcherQueue::get_for_current_thread().expect("queue");
    queue.try_enqueue(DispatcherQueuePriority::Normal, work_again, std::ptr::null_mut());
}

#[test]
fn work_that_posts_itself_does_not_hang_the_end() {
    let (canvas, _border) = page();
    on(&canvas, FrameworkElement::UNLOADED, "unloaded");
    let host = Host::settled(&canvas);
    host.driver.queue().try_enqueue(DispatcherQueuePriority::Normal, work_again, std::ptr::null_mut());
    host.driver.end(SECOND);
    let entries = LOG.take();
    assert_eq!(entries.iter().filter(|entry| **entry == "unloaded").count(), 1);
    assert!(entries.len() > 2 && entries.len() < 50, "{} work items", entries.len());
    assert_eq!(host.driver.next(SECOND), AT_REST);
}

// ---- The clock ------------------------------------------------------------------------------------

thread_local! {
    static TIMER: RefCell<Option<DispatcherTimer>> = const { RefCell::new(None) };
}

fn start_a_second() {
    let timer = DispatcherTimer::new();
    timer.set_interval(10_000_000).expect("1 s");
    timer.add_tick(log_work, std::ptr::null_mut());
    timer.start().expect("start");
    TIMER.set(Some(timer));
}

extern "C" fn start_timer_on_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    start_a_second();
}

fn start_timer_on_rendering(_ctx: usize, _now_ns: u64) {
    start_a_second();
}

#[test]
fn a_timer_after_ten_idle_minutes() {
    let button = templated(Button::create(), TYPE_BUTTON, button_template);
    let event = EventIndex(EVENT_BUTTONBASE_CLICK);
    UIElement::add_handler(&button, event, start_timer_on_click, std::ptr::null_mut(), None, false);
    let mut early = Vec::new();
    for from in ["input", "frame"] {
        let host = Host::settled(&button);
        host.driver.drain(SECOND).expect("drain");
        if from == "input" {
            click(&host, 601 * SECOND);
        } else {
            let token = composition_target::add_rendering_handler(start_timer_on_rendering, 0);
            host.draw(601 * SECOND);
            composition_target::remove_rendering_handler(token);
        }
        host.driver.drain(601 * SECOND + 500 * MS).expect("drain");
        if !LOG.take().is_empty() {
            early.push(from);
            continue;
        }
        host.driver.drain(602 * SECOND).expect("drain");
        assert_eq!(LOG.take(), ["work"], "a second after the {from}");
        TIMER.take();
        host.driver.content_root().set_root_visual(None).expect("root visual");
    }
    assert!(early.is_empty(), "half a second after the start the timer ran already, started by: {early:?}");
}

/// Its time is `u64::MAX`, which a host must not add to its clock.
#[test]
fn a_timer_that_never_fires_is_no_wake() {
    let (canvas, _border) = page();
    let host = Host::settled(&canvas);
    let timer = DispatcherTimer::new();
    timer.set_interval(i64::MAX).expect("the longest interval");
    timer.start().expect("start");
    assert_eq!(host.driver.queue().next_wake(), Some(u64::MAX));
    assert_eq!(host.driver.next(SECOND), AT_REST);
    assert_eq!(host.failed(FrameOutcome::Later, SECOND), pause_until(SECOND + 16 * MS));
}

// ---- What the next app must not get ---------------------------------------------------------------

thread_local! {
    /// The contexts whose release function did not run yet.
    static OPEN: Cell<i32> = const { Cell::new(0) };
}

fn counted(name: &'static str) -> *mut c_void {
    OPEN.set(OPEN.get() + 1);
    named(name)
}

extern "C" fn release(_ctx: *mut c_void) {
    OPEN.set(OPEN.get() - 1);
}

extern "C" fn log_call(ctx: *mut c_void) {
    log_ctx(ctx);
}

extern "C" fn log_exception(ctx: *mut c_void, _: &mut UnhandledExceptionEventArgs) {
    log_ctx(ctx);
}

extern "C" fn log_focus(ctx: *mut c_void, _: &mut RoutedEventArgs) {
    log_ctx(ctx);
}

extern "C" fn log_root(ctx: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {
    log_ctx(ctx);
}

fn log_rendering(ctx: usize, _now_ns: u64) {
    log_ctx(ctx as *mut c_void);
}

fn log_phased_work(ctx: usize, _now_ns: u64, _budget_ns: u64) -> bool {
    log_ctx(ctx as *mut c_void);
    false
}

/// In the order of the alphabet.
const KINDS: [&str; 12] = [
    "ContentChanged",
    "DpiChanged",
    "GettingFocus",
    "GotFocus",
    "IsDisplayModeEnabledChanged",
    "LosingFocus",
    "LostFocus",
    "OrientationChanged",
    "Rendering",
    "UnhandledException",
    "XamlRoot.Changed",
    "phased work",
];

fn add_one_of_each(root: &ContentRoot) {
    Clipboard::add_content_changed(log_call, named("ContentChanged"));
    DisplayInformation::add_dpi_changed(log_call, named("DpiChanged"));
    for (event, name) in [
        (EVENT_FOCUSMANAGER_GETTINGFOCUS, "GettingFocus"),
        (EVENT_FOCUSMANAGER_GOTFOCUS, "GotFocus"),
        (EVENT_FOCUSMANAGER_LOSINGFOCUS, "LosingFocus"),
        (EVENT_FOCUSMANAGER_LOSTFOCUS, "LostFocus"),
    ] {
        FocusManager::add_handler(EventIndex(event), log_focus, counted(name), Some(release));
    }
    access_key_manager::add_is_display_mode_enabled_changed(log_call, named("IsDisplayModeEnabledChanged"));
    DisplayInformation::add_orientation_changed(log_call, named("OrientationChanged"));
    composition_target::add_rendering_handler(log_rendering, named("Rendering") as usize);
    Application::add_unhandled_exception(log_exception, named("UnhandledException"));
    root.xaml_root().add_changed_handler(log_root, counted("XamlRoot.Changed"), Some(release));
    composition_target::register_phased_work(log_phased_work, named("phased work") as usize);
}

/// An app with two buttons, drawn at 0.
fn app_with_two_buttons() -> (Host, [Element; 2]) {
    let host = Host::empty();
    let buttons = [(); 2].map(|()| templated(Button::create(), TYPE_BUTTON, button_template));
    let page = StackPanel::create();
    for button in &buttons {
        support::set_f64(button, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
        support::append_child(&page, button);
    }
    start_app(&host, &page);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    (host, buttons)
}

/// Raises each event of `KINDS`; `root` is the one of the first app. Returns the handlers that ran.
fn raise_one_of_each(host: &Host, buttons: &[Element; 2], root: &ContentRoot) -> Vec<&'static str> {
    LOG.take();
    Clipboard::set_content(&DataPackage::new());
    DisplayInformation::notify_dpi_changed();
    DisplayInformation::notify_orientation_changed();
    Application::raise_recoverable_unhandled_exception("an error");
    for button in buttons {
        assert!(UIElement::focus(button, FocusState::Programmatic));
    }
    access_key_manager::enter_display_mode(&host.driver.content_root().xaml_root());
    access_key_manager::exit_display_mode();
    let size = root.size();
    root.set_size(SizeF { width: size.width + 1.0, ..size });
    host.driver.drain(0).expect("drain");
    host.draw(0);
    let mut ran = sorted_log();
    ran.dedup();
    ran
}

#[test]
fn handlers_of_the_old_app_get_nothing() {
    let (host, buttons) = app_with_two_buttons();
    let old_root = Rc::clone(host.driver.content_root());
    add_one_of_each(&old_root);
    assert_eq!(raise_one_of_each(&host, &buttons, &old_root), KINDS, "while the app lives");
    host.driver.end(SECOND);
    let not_released = OPEN.get();
    drop((host, buttons));

    let (host, buttons) = app_with_two_buttons();
    assert_eq!(raise_one_of_each(&host, &buttons, &old_root), [""; 0], "handlers of the app that ended");
    assert_eq!((not_released, OPEN.get()), (0, 0), "contexts that are not released: after the end, later");
}

/// Puts one handler of each kind back, as an app does that wants to hear an event for good.
extern "C" fn release_and_add_again(ctx: *mut c_void) {
    release(ctx);
    if let Some(driver) = DRIVER.with_borrow(Clone::clone) {
        add_one_of_each(driver.content_root());
    }
}

#[test]
fn a_handler_that_adds_a_handler_while_it_is_released() {
    let (host, buttons) = app_with_two_buttons();
    DRIVER.set(Some(Rc::clone(&host.driver)));
    let old_root = Rc::clone(host.driver.content_root());
    let event = EventIndex(EVENT_FOCUSMANAGER_GOTFOCUS);
    FocusManager::add_handler(event, log_focus, counted("GotFocus"), Some(release_and_add_again));
    old_root.xaml_root().add_changed_handler(log_root, counted("XamlRoot.Changed"), Some(release_and_add_again));
    host.driver.end(SECOND);
    DRIVER.take();
    assert_eq!(OPEN.get(), 0, "contexts that are not released");
    drop((host, buttons));
    let (host, buttons) = app_with_two_buttons();
    assert_eq!(raise_one_of_each(&host, &buttons, &old_root), [""; 0]);
}

/// Begins an animation of `property` on `target` that never ends.
fn begin_endless(target: &Element, property: &str) {
    let animation = DoubleAnimation::create();
    set(&animation, PROP_DOUBLEANIMATION_FROM, Value::F64(1.0));
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(0.0));
    let second = Duration::TimeSpan(10_000_000);
    set(&animation, PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(second)));
    let forever = Value::Struct(StructValue::RepeatBehavior(RepeatBehavior::Forever));
    set(&animation, PROP_TIMELINE_REPEATBEHAVIOR, forever);
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, property).expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    Storyboard::begin(&storyboard).expect("begin");
}

/// What an app with one page that was drawn once has still to do at 0 and at 5 s.
fn next_of_the_next_app() -> [Next; 2] {
    let host = Host::empty();
    let (canvas, _border) = page();
    start_app(&host, &canvas);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    [0, 5 * SECOND].map(|now| host.driver.next(now))
}

#[test]
fn an_endless_animation_ends_with_its_app() {
    let mut awake = Vec::new();
    for kind in ["storyboard", "brush transition", "implicit transition"] {
        // They live on after the end, so the animations keep their targets. The brush stands in no tree.
        let (canvas, border) = page();
        let brush = SolidColorBrush::from_string("#FF00FF00").expect("brush");
        let host = Host::empty();
        start_app(&host, &canvas);
        host.draw(0);
        host.driver.drain(0).expect("drain");
        let hour = 36_000_000_000;
        match kind {
            "storyboard" => {
                begin_endless(&border, "Opacity");
                begin_endless(&brush, "Opacity");
            }
            "brush transition" => {
                let transition = BrushTransition::create();
                BrushTransition::set_duration_ticks(&transition, hour).expect("duration");
                set(&border, PROP_BORDER_BACKGROUNDTRANSITION, Value::Object(transition));
                set(&border, PROP_BORDER_BACKGROUND, solid("#FF0000FF"));
            }
            _ => {
                let transition = ScalarTransition::create();
                ScalarTransition::set_duration_ticks(&transition, hour).expect("duration");
                set(&border, PROP_UIELEMENT_OPACITYTRANSITION, Value::Object(transition));
                support::set_f64(&border, PROP_UIELEMENT_OPACITY, 0.5);
            }
        }
        for frame in 1..=3 {
            assert!(host.driver.next(frame * 16 * MS).draw, "{kind}: it runs");
            host.draw(frame * 16 * MS);
        }
        host.driver.end(SECOND);
        let runs = time_manager::has_active_timelines() || has_active_brush_transitions();
        drop(host);
        if runs || next_of_the_next_app() != [AT_REST; 2] {
            awake.push(kind);
        }
    }
    assert!(awake.is_empty(), "the next app does not rest: {awake:?}");
}

/// Given_CompositionTarget.When_Window_Closed_Then_Its_Animations_Stop. Upstream waits for the
/// `Completed` of a composition batch and then asks the compositor whether it animates. The port has
/// no batches, and a storyboard that is stopped raises no `Completed`, as in WinUI, so the test asks
/// the time manager.
#[test]
fn when_window_closed_then_its_animations_stop() {
    let host = Host::empty();
    let (outer, inner) = (Border::create(), Border::create());
    for (border, size) in [(&outer, 100.0), (&inner, 50.0)] {
        support::set_f64(border, PROP_FRAMEWORKELEMENT_WIDTH, size);
        support::set_f64(border, PROP_FRAMEWORKELEMENT_HEIGHT, size);
    }
    set(&inner, PROP_BORDER_BACKGROUND, solid("#FF0000FF"));
    Border::set_child(&outer, Some(&inner)).expect("child");
    start_app(&host, &outer);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    begin(&inner, "Opacity", (0.0, 1.0), 0, 3_600_000);
    host.draw(16 * MS);
    host.draw(32 * MS);
    assert!(time_manager::has_active_timelines() && host.driver.next(32 * MS).draw, "the animation runs");

    host.driver.end(SECOND);

    assert!(!time_manager::has_active_timelines(), "the animations of a closed window must stop");
    assert_eq!(time_manager::next_tick_ns(), None);
    assert_eq!(host.driver.next(SECOND), AT_REST);
}

thread_local! {
    static LOADS: Cell<u32> = const { Cell::new(0) };
}

/// Answers at once, with a file of `tests/assets/package`.
extern "C" fn load_asset(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let path = uno_imaging::request_path(request_id).expect("path");
    let bytes = std::fs::read(support::repo_root().join("tests/assets/package").join(path.as_str()));
    LOADS.set(LOADS.get() + u32::from(bytes.is_ok()));
    // The names with a scale come first, and there is none.
    uno_imaging::complete_load(request_id, bytes.map(Into::into).map_err(|_| uno_imaging::LoadError::NotFound));
}

/// An app that shows an animated image, at rest at 0.
fn app_with_an_animated_image() -> Host {
    let host = Host::empty();
    uno_imaging::install_image_decoder(host.factory.create_image_decoder());
    uno_imaging::install_asset_loader(uno_imaging::AssetLoader::new(std::ptr::null_mut(), load_asset));
    let source = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&source, Some("ms-appx:///Assets/Formats/animated.gif"));
    let image = Image::create();
    set(&image, PROP_IMAGE_SOURCE, Value::Object(source));
    start_app(&host, &image);
    for _ in 0..3 {
        host.driver.drain(0).expect("drain");
        host.draw(0);
    }
    host
}

#[test]
fn the_next_app_is_not_hidden() {
    for hidden in [false, true] {
        let host = app_with_an_animated_image();
        let first = host.draw(0);
        let due = host.driver.next(0).wake_at_ns.expect("the time of the next picture");
        assert!(host.driver.drain(due).expect("drain").draw, "the last app was hidden: {}", !hidden);
        assert!(host.draw(due) != first, "the last app was hidden: {}", !hidden);
        host.driver.set_visible(!hidden);
        host.driver.end(due);
    }
}

#[test]
fn the_flags_of_the_old_app_are_back() {
    let host = Host::empty();
    let (canvas, _border) = page();
    start_app(&host, &canvas);
    host.draw(0);
    host.driver.drain(0).expect("drain");
    access_key_manager::set_are_key_tips_enabled(false);
    access_key_manager::enter_display_mode(&host.driver.content_root().xaml_root());
    Application::set_requested_theme(1).expect("Dark");
    let flags = || {
        (
            access_key_manager::is_display_mode_enabled(),
            access_key_manager::are_key_tips_enabled(),
            uno_props::theming::base_theme(),
        )
    };
    assert_eq!(flags(), (true, false, Theme::Dark));
    host.driver.end(SECOND);
    drop(host);

    let system = uno_styling::framework_theming::provider_base_theme();
    assert_eq!(flags(), (false, true, system), "display mode of the access keys, key tips, theme");
    let host = Host::empty();
    let (canvas, _border) = page();
    start_app(&host, &canvas);
    host.draw(0);
    assert_eq!(flags(), (false, true, system), "in the next app");
    assert_eq!(uno_props::theming::effective_theme(&canvas), system);
}

const PHASES: i32 = 6;

thread_local! {
    /// The last phase of each item.
    static PHASE: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

struct Phases;

impl DataTemplateComponent for Phases {
    fn process_bindings(&self, item: &Value, _index: i32, phase: i32) -> i32 {
        let Value::I32(item) = item else { panic!("{item:?}") };
        PHASE.with_borrow_mut(|phases| phases[*item as usize] = phase);
        if phase == PHASES - 1 { PHASE_REACHED_END } else { phase + 1 }
    }

    fn recycle(&self) {}
}

/// A repeater with five items that take six phases each.
fn repeater_with_phases() -> Element {
    fn get(
        _factory: &DependencyObject,
        _data: &Value,
        _parent: Option<&Element>,
    ) -> Result<Option<Element>, ElementFactoryError> {
        let border = Border::create();
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
        set_data_template_component(&border, Some(Rc::new(Phases)));
        Ok(Some(border))
    }
    fn recycle(
        _factory: &DependencyObject,
        _element: &Element,
        _parent: Option<&Element>,
    ) -> Result<(), ElementFactoryError> {
        Ok(())
    }
    static OVERRIDES: ElementFactoryOverrides =
        ElementFactoryOverrides { get_element_core: Some(get), recycle_element_core: Some(recycle) };
    static VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_ELEMENTFACTORY),
        base: Some(ElementFactory::class_vtable()),
        overrides: Some(&OVERRIDES),
        ..ClassVTable::EMPTY
    };
    PHASE.set(vec![-1; 5]);
    let items = ItemCollection::create();
    for index in 0..5 {
        ItemCollection::append(&items, Value::I32(index));
    }
    let factory = ElementFactory::create_derived(TypeIndex(TYPE_ELEMENTFACTORY), &VTABLE, None);
    let repeater = ItemsRepeater::create();
    ItemsRepeater::set_items_source(&repeater, Value::Object(items)).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(&factory)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    repeater
}

#[test]
fn the_repeater_gets_its_phases_in_the_next_app() {
    // The app ends after a layout, which asked for phased work that no frame did.
    let host = Host::empty();
    start_app(&host, &repeater_with_phases());
    update_layout(host.driver.content_root()).expect("layout");
    assert_eq!(PHASE.take(), [0; 5], "the rest of the phases waits");
    host.driver.end(SECOND);
    drop(host);

    let host = Host::empty();
    start_app(&host, &repeater_with_phases());
    for frame in 0..20 {
        host.driver.drain(frame * 16 * MS).expect("drain");
        host.draw(frame * 16 * MS);
    }
    assert_eq!(PHASE.take(), [PHASES - 1; 5], "the last phase of each item");
    assert_eq!(host.driver.next(SECOND), AT_REST);
}

/// Type tables, default styles, fonts, loaded images and the clipboard stay for the next app.
#[test]
fn themes_and_fonts_stay() {
    support::install_committed_fonts();
    let key = TypeIndex(TYPE_BUTTON);
    let theme = ResourceDictionary::create();
    ResourceDictionary::insert(&theme, ResourceKey::type_key(key), Value::Object(Style::create_for_target(key)));
    assert!(uno_styling::default_styles::register_library_generic("a library", &theme));
    let class = register_type("App.HostDriver.Control", TypeIndex(TYPE_CONTENTCONTROL)).expect("a new type");
    let seen = || {
        let host = app_with_an_animated_image();
        let text = TextBlock::create();
        TextBlock::set_text(&text, Value::Str("Text".into())).expect("text");
        Window::set_content(&Application::window().expect("window"), Some(text.clone())).expect("Content");
        host.draw(0);
        let style = uno_styling::default_styles::get_built_in_style(key, Theme::Light, false);
        let Some(Value::Object(style)) = style else { panic!("no style") };
        let size = UIElement::desired_size(&text);
        assert!(size.width > 10.0, "{size:?}");
        (host, style, size, type_by_name("App.HostDriver.Control"))
    };
    let (host, style, size, type_index) = seen();
    assert_eq!((LOADS.get(), type_index), (1, Some(class)));
    let mut copied = DataPackage::new();
    copied.set_text("copied");
    Clipboard::set_content(&copied);
    host.driver.end(SECOND);
    drop(host);

    let (_host, next_style, next_size, next_type) = seen();
    assert!(next_style.ptr_eq(&style), "the same style");
    assert_eq!((next_size, next_type), (size, Some(class)));
    assert_eq!(LOADS.get(), 1, "the image is not loaded again");
    assert_eq!(Clipboard::get_content().get_text().expect("text"), "copied");
}

// ---- What the tables of the thread keep (15-11) ------------------------------------------------

/// What the old app had, by name. It holds nothing.
type Watched = Vec<(&'static str, Weak<DependencyObject>)>;

fn alive(watched: &Watched) -> Vec<&'static str> {
    watched.iter().filter(|(_, object)| object.upgrade().is_some()).map(|(name, _)| *name).collect()
}

fn object(value: Value) -> Element {
    let Value::Object(object) = value else { panic!("{value:?}") };
    object
}

fn combo_box_template(cx: &mut TemplateContext) -> Element {
    let (root, presenter) = (Grid::create(), ContentPresenter::create());
    let (popup, popup_border) = (Popup::create(), Border::create());
    Popup::set_child(&popup, Some(&popup_border)).expect("Child");
    for (name, part) in [("ContentPresenter", &presenter), ("Popup", &popup), ("PopupBorder", &popup_border)] {
        cx.register_name(name, part).expect(name);
    }
    support::append_child(&root, &presenter);
    support::append_child(&root, &popup);
    root
}

fn auto_suggest_box_template(cx: &mut TemplateContext) -> Element {
    let (root, text_box) = (Grid::create(), templated(TextBox::create(), TYPE_TEXTBOX, text_box_template));
    let (popup, container) = (Popup::create(), Border::create());
    Popup::set_child(&popup, Some(&container)).expect("Child");
    for (name, part) in [("TextBox", &text_box), ("SuggestionsPopup", &popup), ("SuggestionsContainer", &container)] {
        cx.register_name(name, part).expect(name);
    }
    support::append_child(&root, &text_box);
    support::append_child(&root, &popup);
    root
}

fn row(_cx: &mut TemplateContext) -> Element {
    let row = Border::create();
    support::set_f64(&row, PROP_FRAMEWORKELEMENT_HEIGHT, 2.0);
    row
}

fn border_of_10() -> Element {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    set(&border, PROP_BORDER_BACKGROUND, solid("#FFFF0000"));
    border
}

fn items_of(objects: &[Element]) -> Element {
    let items = ItemCollection::create();
    for object in objects {
        ItemCollection::append(&items, Value::Object(object.clone()));
    }
    items
}

fn point_at(host: &Host, kind: InputKind, device: PointerDeviceKind, y: f64, now: u64) {
    let pressed = if kind == InputKind::PointerDown { UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON } else { 0 };
    let id = if device == PointerDeviceKind::Touch { 7 } else { 1 };
    let event = support::pointer_event(kind, id, device, 100.0, y, now)
        .with_flags(UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY | pressed);
    host.driver.input(&event, now).expect("input");
}

/// An app that has put something into each table of the thread. `rows` is a template that lives on
/// with its theme.
fn app_with_full_tables(host: &Host, rows: &Element) -> Watched {
    support::install_committed_fonts();
    let mut watched = Watched::new();
    let mut watch = |name, object: &Element| watched.push((name, object.downgrade()));

    let combo_box = templated(ComboBox::create(), TYPE_COMBOBOX, combo_box_template);
    let suggest_box = templated(AutoSuggestBox::create(), TYPE_AUTOSUGGESTBOX, auto_suggest_box_template);
    let source = CollectionViewSource::create();
    let item = Border::create();
    CollectionViewSource::set_source(&source, Value::Object(items_of(std::slice::from_ref(&item)))).expect("Source");
    let list_view = ListView::create();
    ItemsControl::set_items_source(&list_view, Value::Object(source.clone())).expect("ItemsSource");
    Selector::set_selected_index(&list_view, 0).expect("SelectedIndex");
    // The selected value holds a source, whose view holds a button with a peer.
    let (chooser, chosen, far_button) = (ListView::create(), CollectionViewSource::create(), Button::create());
    CollectionViewSource::set_source(&chosen, Value::Object(items_of(std::slice::from_ref(&far_button)))).expect("Source");
    ItemsControl::set_items_source(&chooser, Value::Object(items_of(&[chosen]))).expect("ItemsSource");
    Selector::set_selected_index(&chooser, 0).expect("SelectedIndex");
    let repeater = ItemsRepeater::create();
    let row_items = items_of(&[Border::create(), Border::create()]);
    ItemsRepeater::set_items_source(&repeater, Value::Object(row_items.clone())).expect("ItemsSource");
    ItemsRepeater::set_item_template(&repeater, Some(rows)).expect("ItemTemplate");
    ItemsRepeater::set_layout(&repeater, Some(&StackLayout::create())).expect("Layout");
    let text_box = templated(TextBox::create(), TYPE_TEXTBOX, text_box_template);
    set(&text_box, PROP_TEXTBOX_TEXT, Value::Str("text".into()));
    let (with_tip, held) = (border_of_10(), border_of_10());
    set_tool_tip(&with_tip, Value::Str("tip".into())).expect("ToolTip");
    UIElement::add_handler(&held, EventIndex(EVENT_UIELEMENT_HOLDING), log_event, named("holding"), None, false);

    let page = StackPanel::create();
    let controls = [
        ("element with a tooltip", &with_tip),
        ("element that is held", &held),
        ("combo box", &combo_box),
        ("suggest box", &suggest_box),
        ("list view", &list_view),
        ("chooser", &chooser),
        ("repeater", &repeater),
        ("text box", &text_box),
    ];
    for (name, control) in controls {
        support::append_child(&page, control);
        watch(name, control);
    }
    watch("page", &page);
    start_app(host, &page);
    for _ in 0..3 {
        host.driver.drain(0).expect("drain");
        host.draw(0);
    }

    for (name, control) in controls.into_iter().filter(|(name, _)| !name.starts_with("element")) {
        let peer = FrameworkElementAutomationPeer::create_peer_for_element(control).expect(name);
        watch("peer", &peer);
    }
    let far_peer = FrameworkElementAutomationPeer::create_peer_for_element(&far_button).expect("a peer");
    watch("peer behind two other tables", &far_peer);
    watch("collection view source", &source);
    watch("its view", &CollectionViewSource::view(&source));
    watch("selected item", &item);
    for (name, control, part) in [
        ("part of the combo box", &combo_box, "Popup"),
        ("part of the suggest box", &suggest_box, "SuggestionsPopup"),
    ] {
        watch(name, &Control::get_template_child(control, part).expect(name));
    }

    // The repeater puts its rows into the pool of the template, and the app one of its own.
    let shown = ItemsRepeater::try_get_element(&repeater, 0).expect("a row");
    watch("row in the pool of the template", &shown);
    ItemCollection::clear(&row_items);
    host.draw(0);
    let pool = RecyclePool::get_pool_instance(rows).expect("the pool of the template");
    watch("pool of the template", &pool);
    let own = DataTemplate::get_element(rows, None).expect("a row");
    watch("row that the app gave back", &own);
    DataTemplate::recycle_element(rows, &own, None);

    let flyout = object(text_box.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)));
    FlyoutBase::show_at(&flyout, &text_box).expect("ShowAt");
    host.driver.drain(0).expect("drain");
    let commands = CommandBarFlyout::secondary_commands(&flyout);
    watch("default flyout", &flyout);
    watch("button of the default flyout", &object(DependencyObjectCollection::get_at(&commands, 0).expect("a command")));
    FlyoutBase::hide(&flyout);

    point_at(host, InputKind::PointerDown, PointerDeviceKind::Touch, 15.0, SECOND);
    point_at(host, InputKind::PointerMove, PointerDeviceKind::Mouse, 5.0, SECOND);
    for _ in 0..3 {
        host.driver.drain(2 * SECOND).expect("drain");
        host.draw(2 * SECOND);
    }
    let tip = get_actual_tool_tip(&with_tip).expect("a tooltip");
    assert!(ToolTip::is_open(&tip), "the tooltip is open");
    watch("tooltip", &tip);
    assert_eq!(LOG.take(), ["holding"]);
    watched
}

#[test]
fn tables_with_dead_owners_are_empty() {
    let rows = DataTemplate::create(TemplateFactory::new(row));
    let host = Host::empty();
    let watched = app_with_full_tables(&host, &rows);
    assert_eq!(alive(&watched).len(), watched.len(), "all of it lives before the end");
    host.driver.end(3 * SECOND);
    assert_eq!(alive(&watched), [""; 0], "still alive");
    assert_eq!((active_transition_count(), pending_load_count()), (0, 0));
    assert_eq!(LOG.take(), ["window closed"]);
    assert_eq!(host.driver.queue().next_wake(), None);

    // The template works in the next app.
    let host = Host::empty();
    let next = app_with_full_tables(&host, &rows);
    assert_eq!(alive(&next).len(), next.len());
}

/// The selected item of a list that is gone. Only the table of the selections still has it.
fn leave_an_item() {
    let item = Border::create();
    UIElement::add_handler(&item, FrameworkElement::UNLOADED, log_event, named("item"), Some(leave_another), false);
    let list = ListView::create();
    ItemCollection::append(&ItemsControl::items(&list), Value::Object(item));
    Selector::set_selected_index(&list, 0).expect("SelectedIndex");
}

thread_local! {
    static LEFT: Cell<u32> = const { Cell::new(0) };
}

/// Leaves the next one. It stops in the end, or a driver that has no limit would hang the test.
extern "C" fn leave_another(_ctx: *mut c_void) {
    LEFT.set(LEFT.get() + 1);
    if LEFT.get() < 1_000 {
        leave_an_item();
    }
}

#[test]
fn a_release_that_leaves_a_dead_entry_does_not_hang_the_end() {
    let host = Host::empty();
    start_app(&host, &Canvas::create());
    leave_an_item();
    host.driver.end(0);
    assert!((1..100).contains(&LEFT.get()), "{} rounds", LEFT.get());
    assert_eq!(host.driver.next(0), AT_REST);
    LEFT.set(1_000); // the one that is still there goes with the next use of the table
}

/// A list that is made in the release function uses the table of the lists again.
#[test]
fn releases_that_leave_two_dead_entries_are_not_nested() {
    thread_local! {
        static RUNS: Cell<u32> = const { Cell::new(0) };
        static OPEN: Cell<u32> = const { Cell::new(0) };
        static DEEPEST: Cell<u32> = const { Cell::new(0) };
    }
    fn leave() {
        let item = Border::create();
        UIElement::add_handler(&item, FrameworkElement::UNLOADED, log_event, named("item"), Some(leave_two), false);
        let list = ListView::create();
        ItemCollection::append(&ItemsControl::items(&list), Value::Object(item));
        Selector::set_selected_index(&list, 0).expect("SelectedIndex");
    }
    extern "C" fn leave_two(_ctx: *mut c_void) {
        RUNS.set(RUNS.get() + 1);
        OPEN.set(OPEN.get() + 1);
        DEEPEST.set(DEEPEST.get().max(OPEN.get()));
        // Without a limit it would use up the stack, and the test could not say so.
        if RUNS.get() < 50 {
            leave();
            leave();
        }
        OPEN.set(OPEN.get() - 1);
    }
    leave();
    let list = ListView::create();
    for _ in 0..20 {
        Selector::set_selected_index(&list, -1).expect("SelectedIndex");
    }
    assert!(RUNS.get() >= 50, "each dead entry still goes: {} went", RUNS.get());
    assert_eq!(DEEPEST.get(), 1, "release functions inside of each other");
}

/// The brush that the theme of a subtree gave to an element of the old app.
#[test]
fn a_frozen_foreground_ends_with_its_element() {
    let host = Host::empty();
    let (gone, kept) = (Canvas::create(), Canvas::create());
    let [brush, kept_brush] = [0; 2].map(|_| SolidColorBrush::create());
    for (element, brush) in [(&gone, &brush), (&kept, &kept_brush)] {
        uno_props::text_formatting::freeze_foreground(element, Value::Object(brush.clone()));
    }
    start_app(&host, &gone);
    let weak = (gone.downgrade(), brush.downgrade());
    drop((gone, brush));
    let (gone, brush) = weak;
    host.driver.end(0);
    assert!(gone.upgrade().is_none(), "the app has ended");
    assert!(brush.upgrade().is_none(), "the brush of an element that is gone");
    let frozen = uno_props::text_formatting::frozen_foreground(&kept);
    assert_eq!(frozen, Some(Value::Object(kept_brush)), "an element that lives on keeps its own");
}

/// What an element starts after it left the tree, in a handler that took it out, is not left either.
#[test]
fn nothing_runs_for_an_element_that_went_in_its_handler() {
    extern "C" fn close_page(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        Window::set_content(&Application::window().expect("window"), None).expect("no content");
    }
    for (event, kind, device) in [
        (EVENT_UIELEMENT_POINTERPRESSED, InputKind::PointerDown, PointerDeviceKind::Touch),
        (EVENT_UIELEMENT_POINTERENTERED, InputKind::PointerMove, PointerDeviceKind::Mouse),
    ] {
        let host = Host::empty();
        let element = border_of_10();
        UIElement::add_handler(&element, EventIndex(event), close_page, std::ptr::null_mut(), None, false);
        UIElement::add_handler(&element, EventIndex(EVENT_UIELEMENT_HOLDING), log_event, named("holding"), None, false);
        set_tool_tip(&element, Value::Str("tip".into())).expect("ToolTip");
        let page = StackPanel::create();
        support::append_child(&page, &element);
        start_app(&host, &page);
        host.draw(0);
        point_at(&host, kind, device, 5.0, SECOND);
        host.driver.end(SECOND);
        assert_eq!(host.driver.queue().next_wake(), None, "{kind:?}");
    }
}

// ---- Images and tooltips in the next app (15-11) ---------------------------------------------------

const ASSET: &str = "ms-appx:///Assets/square100.png";

thread_local! {
    /// The requests that [`hold_asset`] did not answer, without those for a name with a scale.
    static HELD: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn asset_bytes(path: &str) -> std::sync::Arc<[u8]> {
    std::fs::read(support::repo_root().join("tests/assets/package").join(path)).expect("the file").into()
}

/// Says at once that there is no file for a scale, and never answers for the file itself.
extern "C" fn hold_asset(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let path = uno_imaging::request_path(request_id).expect("path");
    if path.as_str().contains("scale-") {
        uno_imaging::complete_load(request_id, Err(uno_imaging::LoadError::NotFound));
    } else {
        HELD.with_borrow_mut(|held| held.push(request_id));
    }
}

type Loader = extern "C" fn(*mut c_void, u64, *const u8, usize);

fn host_with_loader(load: Loader) -> Host {
    let host = Host::empty();
    uno_imaging::install_image_decoder(host.factory.create_image_decoder());
    uno_imaging::install_asset_loader(uno_imaging::AssetLoader::new(std::ptr::null_mut(), load));
    host
}

/// An image of [`ASSET`], which the cache of the thread keeps or not, and its source.
fn image_of_asset(cached: bool) -> (Element, Element) {
    const IGNORE_IMAGE_CACHE: i64 = 8;
    let source = BitmapImage::create();
    if !cached {
        set(&source, PROP_BITMAPIMAGE_CREATEOPTIONS, Value::Enum(IGNORE_IMAGE_CACHE));
    }
    BitmapImage::set_uri_source_from_string(&source, Some(ASSET));
    let image = Image::create();
    set(&image, PROP_IMAGE_SOURCE, Value::Object(source.clone()));
    (image, source)
}

extern "C" fn log_opened(ctx: *mut c_void, _: &DependencyObject) {
    log_ctx(ctx);
}

#[test]
fn an_image_at_rest_is_released_in_the_next_app() {
    let host = host_with_loader(load_asset);
    let (image, source) = image_of_asset(false);
    start_app(&host, &image);
    host.draw(0);
    assert!(BitmapImage::is_opened(&source));
    host.driver.end(0);
    assert!(!BitmapImage::is_opened(&source), "its wait ran at the end");
    assert_eq!(pending_image_releases::pending_bytes(), 0);
    drop(host);

    // The times of the next app are later than the release that the old timer was set for.
    let host = host_with_loader(load_asset);
    let (image, source) = image_of_asset(false);
    let page = StackPanel::create();
    support::append_child(&page, &image);
    start_app(&host, &page);
    host.draw(5 * SECOND);
    assert!(BitmapImage::is_opened(&source));
    UIElementCollection::clear(&Panel::children(&page).expect("children")).expect("no children");
    host.draw(5 * SECOND);
    assert!(pending_image_releases::pending_bytes() > 0, "it waits");
    for _ in 0..3 {
        let next = host.driver.next(5 * SECOND);
        host.driver.drain(next.wake_at_ns.unwrap_or(5 * SECOND)).expect("drain");
    }
    assert!(!BitmapImage::is_opened(&source), "released after its delay");
    assert_eq!(pending_image_releases::pending_bytes(), 0);
}

/// What an app drops after its end waits on a queue that never runs again.
#[test]
fn a_wait_after_the_end_does_not_stop_the_next_app() {
    fn released(_: usize) {
        log("released");
    }
    let over_the_limit = pending_image_releases::max_undisplayed_image_bytes() + 1;
    let host = Host::empty();
    host.driver.end(0);
    pending_image_releases::add_callback(1, released, 0);
    pending_image_releases::add_callback(over_the_limit, released, 0);
    drop(host);

    let host = Host::empty();
    pending_image_releases::add_callback(1, released, 0);
    host.driver.drain(0).expect("drain");
    assert_eq!(LOG.take(), ["released"; 2], "the oldest at once, until they are below the limit");
    let wake = host.driver.queue().next_wake().expect("the timer of the next app");
    assert_eq!(wake, pending_image_releases::release_delay_ns());
    for _ in 0..2 {
        host.driver.drain(wake).expect("drain");
    }
    assert_eq!(LOG.take(), ["released"]);
}

/// A release that starts another wait does not keep an end from ending.
#[test]
fn a_release_that_waits_again_runs_once_at_the_end() {
    fn again(_: usize) {
        log("released");
        pending_image_releases::add_callback(1, again, 0);
    }
    let host = Host::empty();
    pending_image_releases::add_callback(1, again, 0);
    host.driver.end(0);
    assert_eq!(LOG.take(), ["released"]);
}

#[test]
fn an_unanswered_load_does_not_reach_the_next_app() {
    for cached in [false, true] {
        let host = host_with_loader(hold_asset);
        let (image, source) = image_of_asset(cached);
        start_app(&host, &image);
        host.draw(0);
        let (_, kept) = image_of_asset(cached);
        BitmapImage::add_image_opened_handler(&kept, log_opened, named("old image opened"), None);
        let page = Image::create();
        set(&page, PROP_IMAGE_SOURCE, Value::Object(kept.clone()));
        Window::set_content(&Application::window().expect("window"), Some(page)).expect("Content");
        host.draw(0);
        let old = HELD.take();
        assert_eq!(old.len(), if cached { 1 } else { 2 }, "cached: {cached}");
        let source = vec![("source", { let weak = source.downgrade(); drop((image, source)); weak })];
        host.driver.end(SECOND);
        assert_eq!(alive(&source), [""; 0], "cached: {cached}");
        assert_eq!(LOG.take(), ["window closed"]);
        drop(host);

        let host = host_with_loader(hold_asset);
        let (image, source) = image_of_asset(cached);
        start_app(&host, &image);
        host.draw(0);
        let new = HELD.take();
        assert_eq!(new.len(), 1, "the loader is asked again, cached: {cached}");
        for request in old {
            assert!(!uno_imaging::complete_load(request, Ok(asset_bytes("Assets/square100.png"))));
        }
        assert!(!BitmapImage::is_opened(&source) && !BitmapImage::is_opened(&kept));
        assert!(uno_imaging::complete_load(new[0], Ok(asset_bytes("Assets/square100.png"))));
        assert!(BitmapImage::is_opened(&source), "cached: {cached}");
        assert_eq!(LOG.take(), [""; 0]);
        host.driver.end(SECOND);
        LOG.take();
    }
}

#[test]
fn a_finished_image_stays_in_the_cache() {
    for loads in [1, 1] {
        let host = host_with_loader(load_asset);
        let (image, source) = image_of_asset(true);
        start_app(&host, &image);
        host.draw(0);
        assert!(BitmapImage::is_opened(&source));
        assert_eq!(LOADS.get(), loads);
        host.driver.end(SECOND);
    }
}

/// Fonts are not of one app: their cache keeps the number of its request, and asks no second time.
#[test]
fn a_font_that_loads_at_the_end_comes_in_the_next_app() {
    support::install_committed_fonts();
    let text = || {
        let text = TextBlock::create();
        TextBlock::set_text(&text, Value::Str("\u{E700}".into())).expect("text");
        let family = FontFamily::create("ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf");
        set(&text, PROP_TEXTBLOCK_FONTFAMILY, Value::Object(family));
        text
    };
    let width = |host: &Host| {
        let text = text();
        Window::set_content(&Application::window().expect("window"), Some(text.clone())).expect("Content");
        host.draw(SECOND);
        UIElement::desired_size(&text).width
    };
    let host = host_with_loader(hold_asset);
    start_app(&host, &Border::create());
    let fallback = width(&host);
    let request = HELD.take();
    assert_eq!(request.len(), 1);
    host.driver.end(SECOND);
    drop(host);

    let host = host_with_loader(hold_asset);
    start_app(&host, &Border::create());
    assert_eq!(width(&host), fallback);
    for request in request.into_iter().chain(HELD.take()) {
        uno_imaging::complete_load(request, Ok(asset_bytes("Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf")));
    }
    assert!(width(&host) != fallback, "the font of the app");
}

#[test]
fn a_tooltip_opens_in_the_next_app() {
    support::install_committed_fonts();
    // One app ends while the tooltip is open, one while it waits to open.
    for end_at in [2 * SECOND, SECOND + 10 * MS, 2 * SECOND] {
        let host = Host::empty();
        let with_tip = border_of_10();
        set_tool_tip(&with_tip, Value::Str("tip".into())).expect("ToolTip");
        let page = StackPanel::create();
        support::append_child(&page, &with_tip);
        start_app(&host, &page);
        host.draw(0);
        point_at(&host, InputKind::PointerMove, PointerDeviceKind::Mouse, 5.0, SECOND);
        host.driver.drain(end_at).expect("drain");
        let tip = get_actual_tool_tip(&with_tip).expect("a tooltip");
        assert_eq!(ToolTip::is_open(&tip), end_at == 2 * SECOND);
        assert!(host.driver.queue().next_wake().is_some(), "a timer runs");
        let tip = vec![("tooltip", { let weak = tip.downgrade(); drop((tip, with_tip, page)); weak })];
        host.driver.end(end_at);
        assert_eq!(alive(&tip), [""; 0]);
        assert_eq!(host.driver.queue().next_wake(), None);
    }
}

//! A change of the size and the scale of a window (HOST-03, D-04, CO-54, CO-71): every element is
//! measured again, and the app hears of it once, in the order of Uno, with the new values.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp (the new layout after "zoom scaled is changed")
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp (`RecursiveInvalidateMeasure`)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Window/Native/NativeWindowWrapperBase.cs (`PublishChanges`)
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Window/Win32WindowWrapper.cs (`OnWmDpiChanged`)

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::rc::Rc;

use support::TestRoot;
use uno_appmodel::DisplayInformation;
use uno_base::Strong;
use uno_composition::frame_snapshot::replay;
use uno_element::composition_target::layout_is_clean;
use uno_element::host_driver::{FrameOutcome, HostDriver};
use uno_element::shapes::{Line, Rectangle};
use uno_element::window::create_window;
use uno_element::{
    AdaptiveTrigger, Border, Canvas, ContentControl, ContentRoot, Control, ControlTemplate, FrameworkElement,
    LayoutStorage, Popup, RoutedEventArgs, StackPanel, TemplateContext, TemplateFactory, UIElement,
    VisualState, VisualStateGroup, VisualStateManager, Window, XamlRoot, XamlRootChangedEventArgs,
    composition_target, window_input,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::input_event::{InputEvent, InputKind};
use uno_host::services::{DisplayInfo, HostServices};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_POPUP_CLOSED, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_LINE_X1,
    PROP_LINE_X2, PROP_LINE_Y1, PROP_LINE_Y2, PROP_SHAPE_STROKE, PROP_SHAPE_STROKETHICKNESS,
    PROP_SOLIDCOLORBRUSH_COLOR, TYPE_CONTENTCONTROL, TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, EventIndex, SolidColorBrush, StructValue, Value};
use uno_types::{Color, RectF, SizeF};

type Element = Strong<DependencyObject>;

const SMALL: SizeF = SizeF { width: 200.0, height: 100.0 };
const BLACK: Color = Color { a: 255, r: 0, g: 0, b: 0 };
const LARGE: SizeF = SizeF { width: 400.0, height: 300.0 };

thread_local! {
    static MEASURED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static ROOT: RefCell<Option<std::rc::Weak<ContentRoot>>> = const { RefCell::new(None) };
    static WINDOW: RefCell<Option<Element>> = const { RefCell::new(None) };
    /// What the next event with this name does to the root.
    static REACTION: Cell<Option<(&'static str, SizeF, f32)>> = const { Cell::new(None) };
}

// --- Every element again ----------------------------------------------------------------------

static COUNTING_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(counting_measure),
    ..ClassVTable::EMPTY
};

fn address(element: &DependencyObject) -> usize {
    std::ptr::from_ref(element) as usize
}

fn counting_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    MEASURED.with_borrow_mut(|measured| measured.push(address(element)));
    SizeF { width: 33.3, height: 17.7 }
}

fn counting() -> Element {
    DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &COUNTING_VTABLE)
}

/// `child` below `levels` borders of a fixed size, which hide a change of its size from their parents.
fn below(child: &Element, levels: usize) -> Element {
    let mut top = child.clone();
    for _ in 0..levels {
        let border = Border::create();
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
        Border::set_child(&border, Some(&top)).expect("child");
        top = border;
    }
    top
}

fn is_measure_dirty(element: &DependencyObject) -> bool {
    element.layout_storage::<LayoutStorage, _>(|state| state.measure_dirty).expect("layout storage")
}

#[test]
fn every_element_is_measured_again() {
    for depth in [1, 5, 50] {
        for in_popup in [false, true] {
            let root = TestRoot::new(SMALL, 1.0);
            let element = counting();
            let content = below(&element, depth);
            let popup = Popup::create();
            if in_popup {
                Popup::set_child(&popup, Some(&content)).expect("child");
                root.set_content(&popup);
                Popup::set_is_open(&popup, true).expect("IsOpen");
            } else {
                root.set_content(&content);
            }
            root.layout().expect("the first layout");
            MEASURED.take();
            root.layout().expect("a layout without a change");
            assert!(MEASURED.take().is_empty());

            root.content_root().set_rasterization_scale(1.5);
            root.layout().expect("the layout at the new scale");
            let count = MEASURED.take().iter().filter(|measured| **measured == address(&element)).count();
            assert!(count >= 1, "depth {depth}, in a popup: {in_popup}");
            assert!(layout_is_clean(&root.content_root()), "depth {depth}, in a popup: {in_popup}");
            // 33.3 at 1.5 is 50 pixels.
            assert_eq!(UIElement::desired_size(&element), SizeF { width: 50.0 / 1.5, height: 27.0 / 1.5 });
        }
    }
}

/// Two levels of sizes that the scale rounds, as (DesiredSize, slot) of the inner one.
fn inner_layout(page: &Element) -> (SizeF, RectF) {
    let inner = Border::child(page).expect("child");
    (UIElement::desired_size(&inner), UIElement::layout_slot(&inner).expect("arranged"))
}

#[test]
fn a_page_out_of_the_tree_comes_back_right() {
    let page_of = || below(&counting(), 2);
    let fresh = {
        let root = TestRoot::new(SMALL, 1.5);
        let page = page_of();
        root.set_content(&page);
        root.layout().expect("layout");
        inner_layout(&page)
    };
    let root = TestRoot::new(SMALL, 1.0);
    let page = page_of();
    root.set_content(&page);
    root.layout().expect("layout");
    root.set_content(&Border::create());
    root.content_root().set_rasterization_scale(1.5);
    root.layout().expect("layout");
    root.set_content(&page);
    root.layout().expect("layout");
    assert_eq!(inner_layout(&page), fresh);
}

/// A line and a rectangle with a line of 1 DIP, which is 2 pixels at 1.5 after the rounding.
fn page_of_shapes() -> Element {
    let page = Canvas::create();
    let line = Line::create();
    for (property, value) in [(PROP_LINE_X1, 4.0), (PROP_LINE_Y1, 4.0), (PROP_LINE_X2, 30.0), (PROP_LINE_Y2, 4.0)] {
        support::set_f64(&line, property, value);
    }
    for shape in [line, Rectangle::create()] {
        support::set_f64(&shape, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
        support::set_f64(&shape, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
        support::set_f64(&shape, PROP_SHAPE_STROKETHICKNESS, 1.0);
        let black = SolidColorBrush::create();
        black.set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(StructValue::Color(BLACK))).expect("Color");
        shape.set_value(PropertyIndex(PROP_SHAPE_STROKE), Value::Object(black)).expect("Stroke");
        support::append_child(&page, &shape);
    }
    page
}

/// The pixels of the next frame.
fn draw(root: &TestRoot, factory: &SkiaDrawingFactory) -> Vec<u8> {
    let snapshot = composition_target::frame(&root.content_root(), factory, 0).expect("frame");
    let mut target = factory.create_software_target(300, 150).expect("target");
    replay(&snapshot, target.session());
    target.read_pixels()
}

#[test]
fn a_shape_out_of_the_tree_comes_back_with_the_line_of_now() {
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let root = TestRoot::new(SMALL, 1.0);
    let page = page_of_shapes();
    root.set_content(&page);
    let small = draw(&root, &factory);
    root.set_content(&Border::create());
    root.content_root().set_rasterization_scale(1.5);
    draw(&root, &factory);
    root.set_content(&page);
    let back = draw(&root, &factory);
    root.set_content(&page_of_shapes());
    let fresh = draw(&root, &factory);
    assert!(small != fresh);
    let differ = back.chunks(4).zip(fresh.chunks(4)).filter(|(back, fresh)| back != fresh).count();
    assert_eq!(differ, 0, "pixels that differ from a fresh page");
}

/// Only the walk: a layout of this depth is not its business.
#[test]
fn a_tree_of_two_thousand_levels_is_walked() {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            let levels: Vec<Element> = (0..2000).map(|_| Border::create()).collect();
            for pair in levels.windows(2) {
                Border::set_child(&pair[0], Some(&pair[1])).expect("child");
            }
            for level in &levels {
                level.with_layout_storage::<LayoutStorage, _>(|state| {
                    state.measure_dirty = false;
                    state.measure_dirty_path = false;
                });
            }
            UIElement::recursive_invalidate_measure(&levels[0]);
            let dirty = levels.iter().filter(|level| is_measure_dirty(level)).count();
            // Apart, because a drop of the whole chain is a recursion.
            for level in &levels {
                Border::set_child(level, None).expect("no child");
            }
            assert_eq!(dirty, 2000);
        })
        .expect("thread")
        .join()
        .expect("the walk of a deep tree");
}

// --- What the app hears -----------------------------------------------------------------------

/// Writes the event with what its handler reads, and does what the test asks for.
fn hear(name: &'static str) {
    let root = ROOT.with_borrow(|root| root.as_ref().and_then(std::rc::Weak::upgrade)).expect("root");
    let (size, scale) = (root.size(), root.rasterization_scale());
    let bounds = WINDOW.with_borrow(Clone::clone).map(|window| Window::bounds(&window));
    let bounds = bounds.map_or(String::new(), |bounds| format!(" in {}x{}", bounds.width, bounds.height));
    LOG.with_borrow_mut(|log| log.push(format!("{name} {}x{} at {scale}{bounds}", size.width, size.height)));
    if REACTION.get().is_some_and(|(at, ..)| at == name) {
        let (_, size, scale) = REACTION.take().expect("checked");
        root.set_metrics(size, scale);
    }
}

extern "C" fn on_window_size(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    hear("window");
}

extern "C" fn on_root_changed(_: *mut c_void, _: &XamlRoot, _: &XamlRootChangedEventArgs) {
    hear("root");
}

extern "C" fn on_dpi(_: *mut c_void) {
    hear("dpi");
}

fn log() -> Vec<String> {
    LOG.take()
}

/// A root of 200 x 100 at 1 with content, in a window or without one, and handlers that log.
fn listen(with_window: bool) -> (TestRoot, Option<Element>) {
    let test_root = TestRoot::new(SMALL, 1.0);
    let root = test_root.content_root();
    test_root.set_content(&Border::create());
    let window = with_window.then(|| {
        let window = create_window();
        Window::set_content(&window, root.root_visual()).expect("content");
        Window::bind_content_root(&window, root.clone()).expect("bind");
        Window::add_size_changed_handler(&window, on_window_size, std::ptr::null_mut(), None);
        window
    });
    root.xaml_root().add_changed_handler(on_root_changed, std::ptr::null_mut(), None);
    DisplayInformation::add_dpi_changed(on_dpi, std::ptr::null_mut());
    ROOT.set(Some(Rc::downgrade(&root)));
    WINDOW.set(window.clone());
    log();
    (test_root, window)
}

/// Lets go of what the handlers use, while the queue of the test lives.
fn stop() {
    DisplayInformation::clear_handlers();
    WINDOW.take();
    ROOT.take();
}

#[test]
fn size_and_scale_together_raise_one_change() {
    let (test_root, _window) = listen(true);
    let root = test_root.content_root();
    root.set_metrics(LARGE, 1.5);
    assert_eq!(
        log(),
        ["window 400x300 at 1.5 in 400x300", "root 400x300 at 1.5 in 400x300", "dpi 400x300 at 1.5 in 400x300"]
    );
    root.set_metrics(SMALL, 1.5);
    assert_eq!(log(), ["window 200x100 at 1.5 in 200x100", "root 200x100 at 1.5 in 200x100"]);
    root.set_metrics(SMALL, 2.0);
    assert_eq!(log(), ["root 200x100 at 2 in 200x100", "dpi 200x100 at 2 in 200x100"]);
    stop();
}

thread_local! {
    /// What the display service of the host answers.
    static DISPLAY_SCALE: Cell<f64> = const { Cell::new(1.0) };
}

extern "C" fn display(_: *mut c_void, _: u64, out: *mut DisplayInfo) -> u32 {
    let scale = DISPLAY_SCALE.get();
    let info = DisplayInfo {
        screen_width_raw_pixels: 1920,
        screen_height_raw_pixels: 1080,
        raw_pixels_per_view_pixel: scale,
        logical_dpi: 96.0 * scale,
        current_orientation: DisplayInformation::ORIENTATION_LANDSCAPE,
    };
    // SAFETY: the core passes a valid pointer for one `DisplayInfo`.
    unsafe { *out = info };
    1
}

extern "C" fn on_state(_: *mut c_void, group: &DependencyObject, _: &mut RoutedEventArgs) {
    let state = VisualStateGroup::current_state(group).and_then(|state| VisualState::name(&state));
    LOG.with_borrow_mut(|log| log.push(format!("state {}", state.unwrap_or_default())));
}

extern "C" fn on_closed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    LOG.with_borrow_mut(|log| log.push("popup closed".to_owned()));
}

extern "C" fn on_dpi_values(_: *mut c_void) {
    let info = DisplayInformation::get_for_current_view();
    LOG.with_borrow_mut(|log| log.push(format!("dpi {} {}", info.raw_pixels_per_view_pixel(), info.logical_dpi())));
}

/// The order of Uno, with everything that a new size does besides the two events of it.
#[test]
fn dpi_changed_comes_once_and_last() {
    uno_host::services::install(HostServices { display_information: Some(display), ..HostServices::EMPTY })
        .expect("services");
    let (test_root, _window) = listen(true);
    let root = test_root.content_root();
    DisplayInformation::clear_handlers();
    DisplayInformation::add_dpi_changed(on_dpi_values, std::ptr::null_mut());

    // A template root with the states Narrow (from 0) and Wide (from 300).
    let control = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(|_: &mut TemplateContext| Border::create()),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    Control::apply_template(&control).expect("apply");
    let group = VisualStateGroup::create();
    for (name, from) in [("Narrow", 0.0), ("Wide", 300.0)] {
        let trigger = AdaptiveTrigger::create();
        AdaptiveTrigger::set_min_window_width(&trigger, from).expect("MinWindowWidth");
        let state = VisualState::create_named(name);
        VisualState::add_state_trigger(&state, &trigger);
        VisualStateGroup::add_state(&group, &state).expect("state");
    }
    VisualStateGroup::add_current_state_changed(&group, on_state, std::ptr::null_mut(), None);
    let part = Control::template_root(&control).expect("template root");
    VisualStateManager::set_visual_state_groups(&part, std::slice::from_ref(&group)).expect("groups");

    let popup = Popup::create();
    Popup::set_is_light_dismiss_enabled(&popup, true).expect("IsLightDismissEnabled");
    Popup::set_child(&popup, Some(&Border::create())).expect("Child");
    UIElement::add_handler(&popup, EventIndex(EVENT_POPUP_CLOSED), on_closed, std::ptr::null_mut(), None, false);
    let page = StackPanel::create();
    support::append_child(&page, &control);
    support::append_child(&page, &popup);
    test_root.set_content(&page);
    Popup::set_is_open(&popup, true).expect("IsOpen");
    test_root.pump();
    log();

    // As each host does it: first what the service answers, then the root.
    DISPLAY_SCALE.set(1.5);
    root.set_metrics(LARGE, 1.5);
    test_root.pump();
    assert_eq!(
        log(),
        ["window 400x300 at 1.5 in 400x300", "root 400x300 at 1.5 in 400x300", "state Wide", "popup closed", "dpi 1.5 144"]
    );
    stop();
}

#[test]
fn no_dpi_changed_without_a_new_scale() {
    let (test_root, _) = listen(false);
    let root = test_root.content_root();
    root.set_size(LARGE);
    assert_eq!(log(), ["root 400x300 at 1"]);
    for scale in [1.0, f32::NAN, f32::INFINITY, 0.0, -1.5] {
        root.set_metrics(LARGE, scale);
        assert_eq!(log(), Vec::<String>::new(), "{scale}");
    }
    // One value is not valid: the other one counts.
    root.set_metrics(SizeF { width: f32::NAN, height: 300.0 }, 1.5);
    assert_eq!(log(), ["root 400x300 at 1.5", "dpi 400x300 at 1.5"]);
    root.set_metrics(SMALL, f32::NAN);
    assert_eq!(log(), ["root 200x100 at 1.5"]);

    root.set_root_visual(None).expect("no content");
    root.set_rasterization_scale(2.0);
    assert_eq!(log(), ["root 200x100 at 2"], "an empty root raises no DpiChanged");
    assert_eq!(root.rasterization_scale(), 2.0);
    stop();
}

#[test]
fn the_same_scale_again_does_nothing() {
    let (test_root, _window) = listen(true);
    let root = test_root.content_root();
    let element = counting();
    test_root.set_content(&below(&element, 5));
    test_root.layout().expect("layout");
    MEASURED.take();
    root.set_rasterization_scale(1.0);
    root.set_metrics(SMALL, 1.0);
    assert!(!is_measure_dirty(&element));
    test_root.layout().expect("layout");
    assert!(MEASURED.take().is_empty());
    assert_eq!(log(), Vec::<String>::new());
    stop();
}

/// The inner change tells the app everything that it has not heard yet, so nothing comes twice and
/// nothing comes about a value that is gone.
#[test]
fn a_handler_that_changes_the_scale_again() {
    for (at, size, scale, expected) in [
        ("window", LARGE, 2.0, &["window 400x300 at 1.5", "root 400x300 at 2", "dpi 400x300 at 2"][..]),
        ("window", SMALL, 1.5, &["window 400x300 at 1.5", "window 200x100 at 1.5", "root 200x100 at 1.5", "dpi 200x100 at 1.5"]),
        ("root", LARGE, 2.0, &["window 400x300 at 1.5", "root 400x300 at 1.5", "root 400x300 at 2", "dpi 400x300 at 2"]),
        // The first one lasted until its own event.
        ("dpi", LARGE, 2.0, &["window 400x300 at 1.5", "root 400x300 at 1.5", "dpi 400x300 at 1.5", "root 400x300 at 2", "dpi 400x300 at 2"]),
    ] {
        let (test_root, _window) = listen(true);
        let root = test_root.content_root();
        REACTION.set(Some((at, size, scale)));
        root.set_metrics(LARGE, 1.5);
        assert_eq!((root.size(), root.rasterization_scale()), (size, scale));
        let heard: Vec<String> = log().iter().map(|line| line.split(" in ").next().expect("text").to_owned()).collect();
        assert_eq!(heard, expected, "a change in {at}");
        stop();
    }
}

/// The way of the C interface (D-94).
#[test]
fn the_event_scale_changed_does_the_same() {
    let (test_root, window) = listen(true);
    let root = test_root.content_root();
    let element = counting();
    test_root.set_content(&below(&element, 5));
    test_root.layout().expect("layout");
    window_input(&root, &InputEvent::new(InputKind::ScaleChanged, 1).with_scale(1.5)).expect("ScaleChanged");
    assert_eq!(log(), ["root 200x100 at 1.5 in 200x100", "dpi 200x100 at 1.5 in 200x100"]);
    assert!(is_measure_dirty(&element));
    window_input(&root, &InputEvent::new(InputKind::Resize, 2).with_size(400.0, 300.0)).expect("Resize");
    assert_eq!(log(), ["window 400x300 at 1.5 in 400x300", "root 400x300 at 1.5 in 400x300"]);
    assert_eq!(Window::bounds(&window.expect("window")).width, 400.0);
    stop();
}

/// The Windows host does both today.
#[test]
fn a_second_call_with_the_same_size_raises_nothing() {
    let (test_root, window) = listen(true);
    let root = test_root.content_root();
    window_input(&root, &InputEvent::new(InputKind::Resize, 1).with_size(400.0, 300.0)).expect("Resize");
    Window::on_host_size_changed(&window.expect("window"), root.size());
    assert_eq!(log(), ["window 400x300 at 1 in 400x300", "root 400x300 at 1 in 400x300"]);
    stop();
}

#[test]
fn a_root_without_a_window_and_a_window_without_a_root() {
    let (test_root, _) = listen(false);
    test_root.content_root().set_metrics(LARGE, 1.5);
    assert_eq!(log(), ["root 400x300 at 1.5", "dpi 400x300 at 1.5"]);

    let window = create_window();
    Window::add_size_changed_handler(&window, on_window_size, std::ptr::null_mut(), None);
    Window::on_host_size_changed(&window, SMALL);
    assert_eq!(log(), ["window 400x300 at 1.5"]);
    assert_eq!(Window::bounds(&window).width, 200.0);
    // Bound later, it has the bounds of the root at once.
    Window::bind_content_root(&window, test_root.content_root()).expect("bind");
    assert_eq!((Window::bounds(&window).width, log()), (400.0, Vec::new()));

    // A window that is bound to another root hears of that one only.
    let other = Rc::new(ContentRoot::new());
    Window::bind_content_root(&window, other.clone()).expect("bind");
    test_root.content_root().set_size(SMALL);
    assert_eq!(log(), ["root 200x100 at 1.5"]);
    other.set_size(SizeF { width: 50.0, height: 60.0 });
    assert_eq!((Window::bounds(&window).width, log().len()), (50.0, 1));
    drop(other);
    stop();
}

/// A timer that a handler starts counts from now, and a change owes a frame.
#[test]
fn the_driver_takes_the_time_and_owes_a_frame() {
    let queue = uno_dispatch::DispatcherQueue::create_on_current_thread(uno_host::HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let driver = HostDriver::new(queue);
    driver.begin_frame();
    driver.finished(FrameOutcome::Shown, 0);
    assert!(!driver.next(0).draw);
    driver.set_metrics(LARGE, 1.5, 7_000);
    assert_eq!(driver.queue().now_ns(), Some(7_000));
    assert_eq!((driver.content_root().size(), driver.content_root().rasterization_scale()), (LARGE, 1.5));
    assert!(driver.next(7_000).draw);
    driver.begin_frame();
    driver.set_metrics(LARGE, 1.5, 8_000);
    assert!(!driver.finished(FrameOutcome::Shown, 8_000).draw, "the same values again");
    driver.end(9_000);
    driver.set_metrics(SMALL, 2.0, 10_000);
    assert_eq!(driver.content_root().size(), LARGE, "after the end");
}

extern "C" fn noop(_: *mut c_void) {}

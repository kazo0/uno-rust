//! Elements that nest themselves deeper, and trees that are very deep (OBJM-10, plan 28-08).
//!
//! Two limits take part: the rounds of Loaded (`event_manager::raise_loaded_events`), whose slow state
//! leaves out elements with more than 250 ancestors, and the levels of the layout
//! (`layout_manager::enter`). Each has its own tests in `handler_loops.rs` and `layout_limits.rs`. Here
//! they run together over a hundred frames on the stack of a main thread.
//!
//! Every test that forces a stop begins with `runaway_`, so that the rest of the suite can run
//! without one.

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::null_mut;

use support::TestRoot;
use uno_base::{Strong, Weak, live_objects};
use uno_element::{
    Border, Button, Control, ControlTemplate, EventIndex, FrameworkElement, Grid, HandlerToken, Panel,
    RoutedEventArgs, RoutedEventHandlerFn, TemplateContext, TemplateFactory, UIElement, UIElementCollection,
    VisualTreeHelper, composition_target, window_input,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::input_event::{
    InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    EVENT_BUTTONBASE_CLICK, EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    TYPE_BUTTON, TYPE_PANEL,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, UnhandledExceptionEventArgs, Value, handler_nesting};
use uno_styling::application::Application;
use uno_types::{Point, SizeF};

type Element = Strong<DependencyObject>;

const WINDOW: SizeF = SizeF { width: 400.0, height: 300.0 };

/// The stack of a main thread on Windows. A test thread has 2 MiB.
const MAIN_STACK: usize = 1024 * 1024;

/// A handler that is called more often adds nothing more, so that a fault of the port is a red test.
const MOST_CALLS: u32 = 1_000;

const BLUE: [u8; 4] = [0, 0, 255, 255];

thread_local! {
    /// Calls of [`nest`].
    static CALLS: Cell<u32> = const { Cell::new(0) };
    /// Calls of [`count`].
    static COUNTED: Cell<u32> = const { Cell::new(0) };
    static REPORTS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Where [`nest`] is registered.
    /// Thread end: these weak references cannot keep elements alive or call app handlers.
    static NESTING: RefCell<Vec<(Weak<DependencyObject>, HandlerToken)>> = const { RefCell::new(Vec::new()) };
}

fn on_main_stack(test: impl FnOnce() + Send + 'static) {
    let thread = std::thread::Builder::new().stack_size(MAIN_STACK).spawn(test).expect("thread");
    thread.join().expect("the test on the small stack");
}

extern "C" fn keep_report(_: *mut c_void, args: &mut UnhandledExceptionEventArgs) {
    REPORTS.with_borrow_mut(|reports| reports.push(args.message.clone()));
}

extern "C" fn count(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    COUNTED.set(COUNTED.get() + 1);
}

fn on(element: &Element, event: EventIndex, handler: RoutedEventHandlerFn) -> HandlerToken {
    let ctx = std::ptr::without_provenance_mut(event.0 as usize);
    UIElement::add_handler(element, event, handler, ctx, None, false)
}

fn left_top(element: &DependencyObject) {
    support::set_enum(element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
}

fn block(width: f64, height: f64, color: &str) -> Element {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    left_top(&border);
    let brush = SolidColorBrush::from_string(color).expect("colour");
    border.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(brush)).expect("Background");
    border
}

fn button_template(_: &mut TemplateContext) -> Element {
    block(80.0, 60.0, "#FF0000FF")
}

/// Puts a Border with the same handler into the element that raised the event.
extern "C" fn nest(event: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    CALLS.set(CALLS.get() + 1);
    if CALLS.get() <= MOST_CALLS {
        let sender = Weak::from_ref(sender).upgrade().expect("a live sender");
        let next = nesting(EventIndex(u32::try_from(event.addr()).expect("event id")));
        Border::set_child(&sender, Some(&next)).expect("Child");
    }
}

/// A Border with [`nest`] on `event`.
fn nesting(event: EventIndex) -> Element {
    let border = Border::create();
    let token = on(&border, event, nest);
    NESTING.with_borrow_mut(|all| all.push((border.downgrade(), token)));
    border
}

/// How many Borders are inside each other.
fn depth(outermost: &Element) -> usize {
    std::iter::successors(Some(outermost.clone()), |border| Border::child(border)).count()
}

/// A page, and a blue Button of 80 by 60 in the right bottom corner of the window.
struct Scene {
    root: TestRoot,
    page: Element,
    factory: SkiaDrawingFactory,
    frames: Cell<u64>,
}

impl Scene {
    fn new() -> Scene {
        let root = TestRoot::new(WINDOW, 1.0);
        let (window, page, button) = (Grid::create(), Grid::create(), Button::create());
        let template =
            ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(button_template));
        Control::set_template(&button, Some(&template)).expect("Template");
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 2);
        support::set_enum(&button, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 2);
        on(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count);
        support::append_child(&window, &page);
        support::append_child(&window, &button);
        root.set_content(&window);
        let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
        Scene { root, page, factory, frames: Cell::new(0) }
    }

    fn now(&self) -> u64 {
        self.frames.get() * 16_666_667
    }

    /// Draws a frame, which has the Button in it, and runs the dispatcher.
    #[track_caller]
    fn frame(&self) {
        self.frames.set(self.frames.get() + 1);
        let root = self.root.content_root();
        let snapshot = composition_target::frame(&root, &self.factory, self.now()).expect("the frame is drawn");
        let (width, height) = (WINDOW.width as u32, WINDOW.height as u32);
        let mut target = self.factory.create_software_target(width, height).expect("software target");
        uno_composition::frame_snapshot::replay(&snapshot, target.session());
        let at = (270 * WINDOW.width as usize + 360) * 4;
        assert_eq!(target.read_pixels()[at..at + 4], BLUE, "the Button in frame {}", self.frames.get());
        self.root.pump_at(self.now());
    }

    fn click_at(&self, x: f64, y: f64) {
        for (kind, pressed) in [(InputKind::PointerDown, true), (InputKind::PointerUp, false)] {
            let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
            if pressed {
                flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
            }
            let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, x, y, self.now());
            window_input(&self.root.content_root(), &event.with_flags(flags)).expect("a pointer event");
        }
        self.root.pump_at(self.now());
    }

    #[track_caller]
    fn click_the_button(&self) {
        let before = COUNTED.get();
        self.click_at(360.0, 270.0);
        assert_eq!(COUNTED.get(), before + 1, "the click reaches the Button in frame {}", self.frames.get());
    }

    fn take_out_of_the_page(&self) {
        let children = Panel::children(&self.page).expect("children");
        UIElementCollection::remove_at(&children, 0).expect("remove");
    }
}

/// A window whose page gets an element that nests itself deeper, in a hundred frames. `reports` names
/// what the app hears.
fn nests_deeper(event: EventIndex, reports: &[&str]) {
    Application::add_unhandled_exception(keep_report, null_mut());
    // The first window fills the caches of the thread.
    let empty = Scene::new();
    empty.frame();
    empty.click_the_button();
    drop(empty);
    let objects = live_objects();

    let scene = Scene::new();
    let outermost = nesting(event);
    support::append_child(&scene.page, &outermost);
    let mut depths = Vec::new();
    for frame in 1..=100 {
        scene.frame();
        if [1, 50, 100].contains(&frame) {
            scene.click_the_button();
        }
        depths.push(depth(&outermost));
    }
    println!("depth in frame 1, 20 and 100: {:?}; {:?}", [0, 19, 99].map(|i| depths[i]), handler_nesting::deepest());
    assert!(depths[0] > 150, "only {} nested elements", depths[0]);
    assert_eq!(depths[99], depths[19], "the tree grew between frames 20 and 100");
    let heard = REPORTS.take();
    assert_eq!(heard.len(), reports.len(), "{heard:?}");
    for (heard, names) in heard.iter().zip(reports) {
        assert!(heard.contains(names), "{names} in {heard}");
    }

    // Without the handler, and out of the window.
    for (element, token) in NESTING.take() {
        assert!(UIElement::remove_handler(&element.upgrade().expect("the chain lives"), token));
    }
    scene.take_out_of_the_page();
    let new = Border::create();
    on(&new, FrameworkElement::LOADED, count);
    support::append_child(&scene.page, &new);
    let before = COUNTED.get();
    for _ in 0..3 {
        scene.frame();
    }
    assert_eq!(COUNTED.get(), before + 1, "a new element gets its Loaded");
    scene.click_the_button();
    assert!(REPORTS.take().is_empty());
    assert!(!scene.root.has_posted_work(), "nothing asks for another pass");

    drop((new, outermost, scene));
    assert_eq!(live_objects(), objects, "elements that are left");
}

#[test]
fn runaway_loaded_nests_deeper() {
    on_main_stack(|| nests_deeper(FrameworkElement::LOADED, &["Loaded", "nested too deep for the layout"]));
}

/// Loading comes inside the measure of its element, so each new element is measured, and raises it,
/// in the same pass. Only the levels of the layout end that.
#[test]
fn runaway_loading_nests_deeper() {
    on_main_stack(|| nests_deeper(FrameworkElement::LOADING, &["nested too deep for the layout"]));
}

// ---- trees that are deep from the beginning ----

/// The hit test goes down the tree by itself. What the layout left out has no place to be hit at.
#[test]
fn runaway_click_on_a_deep_tree() {
    on_main_stack(|| {
        Application::add_unhandled_exception(keep_report, null_mut());
        let scene = Scene::new();
        let innermost = block(200.0, 200.0, "#FF00FF00");
        let outermost = (1..5_000).fold(innermost.clone(), |content, _| {
            let border = block(200.0, 200.0, "#FF00FF00");
            Border::set_child(&border, Some(&content)).expect("Child");
            border
        });
        on(&outermost, EventIndex(EVENT_UIELEMENT_POINTERPRESSED), count);
        support::append_child(&scene.page, &outermost);
        scene.frame();
        assert_eq!(REPORTS.take().len(), 1, "the layout");

        scene.click_at(50.0, 50.0);
        assert_eq!(COUNTED.get(), 1, "the press reaches the outermost element");
        scene.click_the_button();
        for all in [false, true] {
            let hit = VisualTreeHelper::find_elements_in_host_coordinates_point(Point { x: 50.0, y: 50.0 }, &scene.page, all);
            println!("{} elements are hit", hit.len());
            assert!(hit.len() > 150, "{} elements", hit.len());
            assert!(hit.iter().any(|element| element.ptr_eq(&outermost)));
            assert!(!hit.iter().any(|element| element.ptr_eq(&innermost)));
        }
    });
}

static PLAIN_PANEL: ClassVTable =
    ClassVTable { type_index: TypeIndex(TYPE_PANEL), base: Some(Panel::class_vtable()), ..ClassVTable::EMPTY };

/// An app that derives from Panel does not have to know that a class can hand over what it owns when it
/// is dropped (`ClassVTable::drain_class_data`).
#[test]
fn nested_panels_of_an_app_are_dropped() {
    on_main_stack(|| {
        let new = || Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PLAIN_PANEL);
        drop(new());
        let objects = live_objects();
        let outermost = (1..5_000).fold(new(), |content, _| {
            let panel = new();
            support::append_child(&panel, &content);
            panel
        });
        assert!(live_objects() >= objects + 5_000);
        drop(outermost);
        assert_eq!(live_objects(), objects);
    });
}

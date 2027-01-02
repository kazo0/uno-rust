//! Windows tests sharing one event loop.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, mpsc};
use std::time::{Duration, Instant};

use super::*;
use uno_composition::FrameSnapshot;
use uno_element::text_editing::TextBox;
use uno_element::{FocusState, InputResult, UIElement};
use uno_host::input_event::InputKind;
use uno_host_winit::DesktopPlatform;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_TEXTBOX_ACCEPTSRETURN, TYPE_APPLICATION};
use uno_props::{ClassVTable, LaunchActivatedEventArgs, RoutedEventArgs};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayout, GetKeyboardState, SetKeyboardState, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, FindWindowW, IsWindow, MSG, PM_REMOVE, PeekMessageW, PostMessageW, SendMessageW, WM_CHAR,
    KillTimer, SetTimer, TranslateMessage, WM_CLOSE, WM_DISPLAYCHANGE, WM_KEYDOWN,
};

static BUILDERS: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static ROWS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn record(row: String) {
    ROWS.with_borrow_mut(|rows| rows.push(row));
}

static PLATFORM: DesktopPlatform = DesktopPlatform {
    // A unit test does not run on the main thread.
    event_loop: |builder| {
        BUILDERS.fetch_add(1, Ordering::Relaxed);
        (crate::PLATFORM.event_loop)(builder);
        winit::platform::windows::EventLoopBuilderExtWindows::with_any_thread(builder, true);
    },
    started: |el, name| {
        record(format!("started {name}"));
        (crate::PLATFORM.started)(el, name);
    },
    window_attributes: |attrs, id| {
        record(format!("attributes {id}"));
        (crate::PLATFORM.window_attributes)(attrs, id)
    },
    opened: |number, sink| {
        record("opened".into());
        // SAFETY: forward the live window and input sink supplied by the host on this thread.
        unsafe { (crate::PLATFORM.opened)(number, sink) }
    },
    ..crate::PLATFORM
};

fn run_application(
    create: fn() -> Strong<DependencyObject>,
    options: ElementHostOptions,
    config: HostConfig,
) -> Result<(), String> {
    host::run_application(&PLATFORM, create, options, config)
}

fn run<A: 'static>(
    make_app: impl FnOnce() -> Result<A, String>,
    frame: FrameCallback<A>,
    config: HostConfig,
) -> Result<(), String> {
    host::run(&PLATFORM, make_app, frame, config)
}

fn run_with_input<A: 'static>(
    make_app: impl FnOnce() -> Result<A, String>,
    frame: FrameCallback<A>,
    input: Option<InputCallback<A>>,
    config: HostConfig,
) -> Result<(), String> {
    host::run_with_input(&PLATFORM, make_app, frame, input, config)
}

fn apply_platform_system_settings() {
    let (provider, text_percent) = system_settings::read();
    let text_scale = text_percent
        .filter(|percent| (100..=225).contains(percent))
        .map_or(1.0, |percent| percent as f32 / 100.0);
    uno_host_common::apply_system_settings(Arc::new(provider), text_scale);
}

/// One key press: the modifiers that are down, the key and its scan code, and the unit that
/// Windows posts as WM_CHAR.
struct Press {
    name: &'static str,
    down: &'static [VIRTUAL_KEY],
    key: VIRTUAL_KEY,
    scan_code: u32,
    character: u16,
    /// The text and the selection after the press.
    expected: (&'static str, (i32, i32)),
}

const A: VIRTUAL_KEY = b'A' as VIRTUAL_KEY;
const PRESSES: [Press; 5] = [
    Press {
        name: "Ctrl+A",
        down: &[VK_CONTROL, VK_LCONTROL],
        key: A,
        scan_code: 0x1E,
        character: 0x01,
        expected: ("abc", (0, 3)),
    },
    Press {
        name: "Ctrl+left Alt+A",
        down: &[VK_CONTROL, VK_LCONTROL, VK_MENU, VK_LMENU],
        key: A,
        scan_code: 0x1E,
        character: 0x105,
        expected: ("abcą", (4, 0)),
    },
    Press {
        name: "Ctrl+right Alt+A",
        down: &[VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU],
        key: A,
        scan_code: 0x1E,
        character: 0x105,
        expected: ("abcą", (4, 0)),
    },
    Press { name: "B", down: &[], key: A + 1, scan_code: 0x30, character: b'b' as u16, expected: ("abcb", (4, 0)) },
    Press { name: "Enter", down: &[], key: VK_RETURN, scan_code: 0x1C, character: 0x0D, expected: ("abc\r", (4, 0)) },
];

/// Frames before the first press, and from one press to the next: winit delivers the events
/// of a press after the frame callback returns.
const FRAMES: usize = 4;

/// The key events that the core got: kind, key, modifiers and text.
type Events = Vec<(InputKind, u32, u32, String)>;
/// The text, the selection and the events after a press.
type Outcome = (String, (i32, i32), Events);

thread_local! {
    static EVENTS: RefCell<Events> = const { RefCell::new(Vec::new()) };
    static RESULTS: RefCell<Vec<Outcome>> = const { RefCell::new(Vec::new()) };
}

struct KeyApp {
    host: ElementHost,
    text_box: Strong<DependencyObject>,
    frame: usize,
}

/// Sends `press` to the window as the message loop does: WM_KEYDOWN with its WM_CHAR behind it
/// in the queue. Nothing goes through TranslateMessage, so the keyboard layout adds no
/// character. The keyboard state is that of this thread and is restored.
fn send_key(hwnd: HWND, press: &Press) {
    let lparam = (press.scan_code << 16 | 1) as LPARAM;
    let mut saved = [0u8; 256];
    // SAFETY: hwnd is a live window of this thread, the state buffers hold 256 bytes and `msg`
    // is only read after PeekMessageW has filled it.
    unsafe {
        GetKeyboardState(saved.as_mut_ptr());
        let mut state = saved;
        for key in [
            VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU,
            VK_LWIN, VK_RWIN, VK_CAPITAL,
        ] {
            state[usize::from(key)] = if press.down.contains(&key) { 0x80 } else { 0 };
        }
        SetKeyboardState(state.as_ptr());
        PostMessageW(hwnd, WM_CHAR, press.character.into(), lparam);
        SendMessageW(hwnd, WM_KEYDOWN, press.key.into(), lparam);
        let mut msg: MSG = std::mem::zeroed();
        if PeekMessageW(&mut msg, hwnd, WM_CHAR, WM_CHAR, PM_REMOVE) != 0 {
            DispatchMessageW(&msg);
        }
        SetKeyboardState(saved.as_ptr());
    }
}

fn key_frame(app: &mut KeyApp, info: FrameInfo) -> Option<FrameSnapshot> {
    let (index, step) = (app.frame / FRAMES, app.frame % FRAMES);
    app.frame += 1;
    if step == 0 && (2..PRESSES.len() + 2).contains(&index) {
        let selection = (TextBox::selection_start(&app.text_box), TextBox::selection_length(&app.text_box));
        RESULTS.with(|results| {
            results.borrow_mut().push((TextBox::text(&app.text_box), selection, EVENTS.take()));
        });
    }
    if step == 0 && let Some(press) = index.checked_sub(1).and_then(|index| PRESSES.get(index)) {
        assert!(UIElement::focus(&app.text_box, FocusState::Programmatic));
        TextBox::set_text(&app.text_box, "abc").expect("Text");
        TextBox::select(&app.text_box, 3, 0).expect("Select");
        EVENTS.take();
        send_key(native_window(), press);
    }
    Some(app.host.frame(info).expect("frame"))
}

fn key_input(app: &mut KeyApp, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
    if matches!(event.kind, InputKind::KeyDown | InputKind::Character) {
        let text = event.text.to_owned();
        EVENTS.with(|events| events.borrow_mut().push((event.kind, event.key, event.modifiers, text)));
    }
    app.host.set_host_window(window);
    app.host.input(event)
}

/// Ctrl+A comes with the character U+0001. winit's `KeyEvent::text` gives "a" for it, which
/// replaced the text that Ctrl+A had selected.
#[test]
fn a_real_window_types_no_letter_for_a_ctrl_key() {
    with_the_loop(types_no_letter_for_a_ctrl_key);
}

fn types_no_letter_for_a_ctrl_key() {
    let make = || {
        let host = ElementHost::new(&ElementHostOptions { committed_fonts: true, package_root: None })?;
        let text_box = TextBox::create();
        text_box
            .set_value(PropertyIndex(PROP_TEXTBOX_ACCEPTSRETURN), uno_props::Value::Bool(true))
            .map_err(|error| format!("{error:?}"))?;
        host.set_content(text_box.clone())?;
        Ok(KeyApp { host, text_box, frame: 0 })
    };
    let config = HostConfig {
        title: "Uno keyboard test".to_string(),
        width: 240,
        height: 120,
        max_frames: Some((FRAMES * (PRESSES.len() + 2)) as u64),
        continuous: true,
        activate: false,
        ..HostConfig::default()
    };
    if let Err(error) = run_with_input(make, key_frame, Some(key_input), config) {
        assert!(error.starts_with("create window") || error.starts_with("event loop"), "{error}");
        println!("SKIPPED: {error}");
        return;
    }
    // SAFETY: a query for this thread without pointers.
    println!("keyboard layout {:?}", unsafe { GetKeyboardLayout(0) });
    let results = RESULTS.take();
    for (press, result) in PRESSES.iter().zip(&results) {
        println!("{}: {result:?}", press.name);
    }
    assert_eq!(results.len(), PRESSES.len());
    for (press, (text, selection, events)) in PRESSES.iter().zip(&results) {
        assert_eq!((text.as_str(), *selection), press.expected, "{}", press.name);
        assert_eq!((events[0].0, events[0].1), (InputKind::KeyDown, press.key.into()), "{}", press.name);
    }
    assert_eq!(results[0].2.len(), 1, "no character for Ctrl+A");
    assert_eq!(results[0].2[0].2, key_map::MODIFIER_CONTROL);
    let both = key_map::MODIFIER_CONTROL | key_map::MODIFIER_MENU;
    assert_eq!(results[1].2[0].2, both);
    assert_eq!(results[1].2[1..], [(InputKind::Character, 0, both, "ą".to_owned())]);
}

/// Runs `test` on the one thread of this program that runs windows, and gives its panic on.
fn with_the_loop(test: fn()) {
    type Job = (fn(), mpsc::Sender<std::thread::Result<()>>);
    static JOBS: LazyLock<Mutex<mpsc::Sender<Job>>> = LazyLock::new(|| {
        let (sender, jobs) = mpsc::channel::<Job>();
        std::thread::spawn(move || {
            for (test, done) in jobs {
                let _ = done.send(std::panic::catch_unwind(test));
            }
        });
        Mutex::new(sender)
    });
    let (done, result) = mpsc::channel();
    JOBS.lock().expect("jobs").send((test, done)).expect("the thread of the loop");
    if let Err(panic) = result.recv().expect("the thread of the loop") {
        std::panic::resume_unwind(panic);
    }
}

thread_local! {
    static CLOSED: Cell<u32> = const { Cell::new(0) };
    /// The window that the display service asks Windows about.
    static ASKED: Cell<u64> = const { Cell::new(0) };
    /// The window in the last frame of a run.
    static LAST: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
}

fn native_window() -> HWND {
    let number = host::run_window();
    assert_ne!(number, 0, "window");
    number as HWND
}

fn exists(window: HWND) -> bool {
    // SAFETY: a question about a handle, which need not be one of a window.
    unsafe { IsWindow(window) != 0 }
}

fn small(title: &str) -> HostConfig {
    HostConfig {
        title: title.to_string(),
        width: 200,
        height: 100,
        max_frames: Some(1),
        activate: false,
        ..HostConfig::default()
    }
}

fn with_a_border() -> Result<ElementHost, String> {
    let host = ElementHost::new(&ElementHostOptions { committed_fonts: true, package_root: None })?;
    host.set_content(uno_element::Border::create())?;
    Ok(host)
}

fn border_frame(host: &mut ElementHost, info: FrameInfo) -> Option<FrameSnapshot> {
    LAST.set(native_window());
    Some(host.frame(info).expect("frame"))
}

fn create_app() -> Strong<DependencyObject> {
    static APP_VTABLE: ClassVTable = app_vtable(|_, _| {
        let window = uno_styling::Application::window().expect("window");
        uno_element::Window::set_title(&window, "Win32 app");
        uno_element::Window::set_content(&window, Some(uno_element::Border::create())).expect("content");
    });
    uno_styling::Application::create_subclass(&APP_VTABLE)
}

fn assert_nothing_is_left(run: &str) {
    let left = [
        ("services", uno_host::services::display_information(0).is_some()),
        ("timer", modal_timer::TIMER_ID.get() != 0),
        ("hook", wndproc_hook::is_installed(LAST.get())),
        ("native window", exists(LAST.get())),
    ];
    let mut left: Vec<_> = left.into_iter().filter_map(|(what, remains)| remains.then_some(what)).collect();
    left.extend(host::left_over());
    assert_eq!(left, [""; 0], "{run}");
}

fn second_run() -> Result<(), String> {
    run(with_a_border, border_frame, small("Uno second run"))
}

#[test]
fn the_rows_come_in_order() {
    with_the_loop(|| {
        ROWS.take();
        let named = HostConfig {
            app_name: Some("Menu name".into()),
            app_id: Some("org.example.desktop".into()),
            ..small("Window title")
        };
        let make = || {
            let app = with_a_border()?;
            record("app".into());
            assert!(second_run().is_err(), "the loop is already in use");
            Ok(app)
        };
        run(make, border_frame, named).expect("named run");
        assert_eq!(ROWS.take(), ["app", "started Menu name", "attributes org.example.desktop", "opened"]);
        run(with_a_border, border_frame, small("Next title")).expect("defaults");
        assert_eq!(ROWS.take(), ["started Next title", "attributes ", "opened"]);
        assert_eq!(BUILDERS.load(Ordering::Relaxed), 1);
    });
}

/// Stop at the app factory, before winit has a window to measure.
#[test]
fn the_app_starts_with_the_platform_scale_or_one() {
    with_the_loop(|| {
        static KNOWN: DesktopPlatform = DesktopPlatform { first_scale: || Some(1.75), ..PLATFORM };
        static UNKNOWN: DesktopPlatform = DesktopPlatform { first_scale: || None, ..PLATFORM };
        for (platform, expected) in [(&KNOWN, 1.75), (&UNKNOWN, 1.0)] {
            let mut scale = None;
            let make = || {
                assert_eq!(host::run_window(), 0);
                scale = Some(uno_imaging::display_scale());
                Err("stop before the window".to_string())
            };
            let result = host::run(platform, make, |_: &mut (), _| None, small("Uno initial scale"));
            assert_eq!(result, Err("stop before the window".to_string()));
            assert_eq!(scale, Some(expected));
        }
    });
}

/// There is one event loop. A run that cannot have it says why, and does nothing to the other one.
#[test]
fn a_run_on_another_thread_or_inside_of_a_run_is_an_error() {
    const WHY: &str = "event loop: a window runs only on the thread of the first run, and one at a time";
    with_the_loop(|| {
        let make = || {
            assert_eq!(second_run(), Err(WHY.to_string()));
            assert!(uno_host::services::display_information(0).is_some());
            with_a_border()
        };
        run(make, border_frame, small("Uno first run")).expect("run");
        second_run().expect("after the first");
    });
    assert_eq!(second_run(), Err(WHY.to_string()));
}

#[test]
fn a_rejected_run_during_cleanup_preserves_the_outer_result() {
    static NESTED: DesktopPlatform = DesktopPlatform {
        uninstall_services: || {
            assert!(second_run().is_err());
            (PLATFORM.uninstall_services)();
        },
        ..PLATFORM
    };
    with_the_loop(|| {
        host::run(&NESTED, with_a_border, border_frame, small("Uno cleanup")).expect("outer run");
        assert_eq!(last_run(), RunReport { presented: 1, error: None });
        let fail = || Err("factory failed".to_string());
        let result = host::run(&NESTED, fail, |_: &mut (), _| None, small("Uno failed launch"));
        assert_eq!(result, Err("factory failed".to_string()));
        assert_eq!(last_run(), RunReport { presented: 0, error: result.err() });
    });
}

/// The app cannot be made or gives no picture, or its window has no surface: the run ends with the
/// error, and nothing of it is in the way of the next one.
#[test]
fn a_run_that_fails_leaves_nothing() {
    with_the_loop(|| {
        let options = ElementHostOptions { committed_fonts: true, package_root: None };
        let no_app = || ApplicationHost::launch(create_app, &options).and_then(|_| Err("no app (injected)".to_string()));
        let result = run(no_app, |_: &mut (), _| None, small("Uno no app"));
        assert_eq!(result, Err("no app (injected)".to_string()));
        assert_eq!(last_run(), RunReport { presented: 0, error: result.err() });
        assert_nothing_is_left("no app");

        static NO_SURFACE: DesktopPlatform = DesktopPlatform {
            software_surface: |_| Err("no surface (injected)".to_string()),
            ..PLATFORM
        };
        let result = host::run(&NO_SURFACE, with_a_border, border_frame, small("Uno no surface"));
        assert_eq!(result, Err("no surface (injected)".to_string()));
        assert_eq!(last_run(), RunReport { presented: 0, error: result.err() });
        assert_nothing_is_left("no surface");
        let title = system_settings::wide("Uno no surface");
        // SAFETY: `title` ends with NUL; a null class name matches every class.
        assert!(unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) }.is_null());

        let no_picture = |_: &mut ElementHost, _| {
            LAST.set(native_window());
            None
        };
        let result = run(with_a_border, no_picture, small("Uno no picture"));
        assert!(result.is_err_and(|error| error.starts_with("the app gave no picture")));
        assert_nothing_is_left("no picture");

        let result = run(with_a_border, border_frame, small("Uno a good run"));
        assert_eq!(result, Ok(()));
        assert!(!LAST.get().is_null());
        assert_eq!(last_run(), RunReport { presented: 1, error: None });
        assert_nothing_is_left("a good run");
    });
}

/// "The current view" is the window also when the window has no pointer hook.
#[test]
fn the_display_service_knows_the_window_without_the_hook() {
    fn ask(window: u64) -> u32 {
        ASKED.set(window);
        96
    }
    with_the_loop(|| {
        let frame = |host: &mut ElementHost, info: FrameInfo| {
            assert!(!wndproc_hook::is_installed(native_window()));
            host_services::display_info(0, ask);
            border_frame(host, info)
        };
        static NO_HOOK: DesktopPlatform = DesktopPlatform {
            opened: |number, _| platform::open_with(number, |_| Err("no hook (injected)".to_string())),
            ..PLATFORM
        };
        let result = host::run(&NO_HOOK, with_a_border, frame, small("Uno no hook"));
        assert_eq!(result, Ok(()));
        assert_eq!(ASKED.get(), LAST.get() as u64);
        assert_nothing_is_left("no hook");
    });
}

/// With committed fonts a run ignores Windows, and its app sets values of its own. The next run
/// begins with those of Windows.
#[test]
fn the_settings_of_windows_come_back() {
    use uno_styling::framework_theming::{self, FixedSystemSettings};

    with_the_loop(|| {
        let current = || {
            (
                framework_theming::provider_base_theme(),
                framework_theming::high_contrast(),
                framework_theming::accent_color(),
                uno_text::text_scale_factor(),
            )
        };
        let own_settings = || {
            let host = with_a_border()?;
            let pink = uno_types::Color { a: 255, r: 255, g: 0, b: 128 };
            let own = FixedSystemSettings { accent_color: pink, ..FixedSystemSettings::dark() };
            uno_host_common::apply_system_settings(Arc::new(own), 2.0);
            Ok(host)
        };
        run(own_settings, border_frame, small("Uno own settings")).expect("run");

        apply_platform_system_settings();
        let of_windows = current();
        assert_ne!(of_windows.2, uno_types::Color { a: 255, r: 255, g: 0, b: 128 });
        run(own_settings, border_frame, small("Uno own settings")).expect("run");
        let next = move || {
            assert_eq!(current(), of_windows);
            with_a_border()
        };
        run(next, border_frame, small("Uno settings of Windows")).expect("run");
    });
}

extern "C" fn close_by_button(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    // SAFETY: a message without pointers to the live window of this thread.
    unsafe { PostMessageW(native_window(), WM_CLOSE, 0, 0) };
}

extern "C" fn on_closed(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    CLOSED.set(CLOSED.get() + 1);
}

fn launch_and_count(button: bool) {
    let window = uno_styling::Application::window().expect("window");
    let content = uno_element::Border::create();
    if button {
        let loaded = uno_element::FrameworkElement::LOADED;
        UIElement::add_handler(&content, loaded, close_by_button, std::ptr::null_mut(), None, false);
    }
    uno_element::Window::add_closed_handler(&window, on_closed, std::ptr::null_mut(), None);
    uno_element::Window::set_content(&window, Some(content)).expect("content");
}

const fn app_vtable(on_launched: fn(&DependencyObject, &mut LaunchActivatedEventArgs)) -> ClassVTable {
    ClassVTable {
        type_index: TypeIndex(TYPE_APPLICATION),
        base: Some(uno_styling::Application::class_vtable()),
        on_launched: Some(on_launched),
        ..ClassVTable::EMPTY
    }
}

static BUTTON_VTABLE: ClassVTable = app_vtable(|_, _| launch_and_count(true));
static NO_BUTTON_VTABLE: ClassVTable = app_vtable(|_, _| launch_and_count(false));

/// The close button and then the end of the run are one `Closed`; an end without the button too.
#[test]
fn closed_comes_once() {
    with_the_loop(|| {
        let options = ElementHostOptions { committed_fonts: true, package_root: None };
        let with_button = || uno_styling::Application::create_subclass(&BUTTON_VTABLE);
        let without = || uno_styling::Application::create_subclass(&NO_BUTTON_VTABLE);
        for (create, max_frames) in [(with_button as fn() -> _, None), (without, Some(1))] {
            CLOSED.set(0);
            let config = HostConfig { max_frames, ..small("Uno closed once") };
            run_application(create, options.clone(), config).expect("run");
            assert_eq!(CLOSED.get(), 1, "{max_frames:?}");
            assert_nothing_is_left("closed");
        }
    });
}

/// What happened at the end of a run, in order.
static ENDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Notes `what`, and what is still there.
fn note_end(what: &str) {
    let there = [
        ("window", exists(LAST.get())),
        ("hook", wndproc_hook::is_installed(LAST.get())),
        ("services", uno_host::services::display_information(0).is_some()),
    ];
    let there: String = there.iter().filter(|(_, there)| *there).map(|(name, _)| format!(" {name}")).collect();
    ENDED.lock().expect("notes").push(format!("{what}:{there}"));
}

struct NotedTarget;

impl RenderTarget for NotedTarget {
    fn resize(&mut self, _: u32, _: u32) -> Result<(), String> {
        Ok(())
    }
    fn replay(&mut self, _: &FrameSnapshot, _: u32) -> Result<(), String> {
        Ok(())
    }
    fn present(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn encode_png(&self) -> Result<Vec<u8>, String> {
        Err("no picture".to_string())
    }
}

impl Drop for NotedTarget {
    fn drop(&mut self) {
        ENDED.lock().expect("notes").push("target".to_string()); // on the render thread
    }
}

struct NotedApp(ElementHost);

impl Drop for NotedApp {
    fn drop(&mut self) {
        note_end("dropped");
        // SAFETY: a message without pointers to the live window of this thread.
        unsafe { SendMessageW(LAST.get(), WM_DISPLAYCHANGE, 32, 0) };
    }
}

extern "C" fn note_unloaded(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    note_end("Unloaded");
}

#[test]
fn a_run_ends_in_order() {
    with_the_loop(|| {
        let make = || {
            let host = with_a_border()?;
            let content = host.root().root_visual().expect("content");
            let unloaded = uno_element::FrameworkElement::UNLOADED;
            UIElement::add_handler(&content, unloaded, note_unloaded, std::ptr::null_mut(), None, false);
            Ok(NotedApp(host))
        };
        let config =
            HostConfig { gl: true, gl_target: Some(|_, _| Ok(Box::new(NotedTarget))), ..small("Uno order") };
        run(make, |app, info| border_frame(&mut app.0, info), config).expect("run");
        note_end("returned");
        assert!(!wndproc_hook::take_display_changed(), "the display of the run before");
        let all = "window hook services";
        let expected = ["target".to_string(), format!("Unloaded: {all}"), format!("dropped: {all}"), "returned:".to_string()];
        assert_eq!(*ENDED.lock().expect("notes"), expected);
    });
}

/// A modal loop dispatches messages without returning to winit's about_to_wait.
/// Count only dispatcher ticks that arrive inside the nested loop.
#[test]
fn a_nested_message_loop_pumps() {
    thread_local! {
        static TICKS: Cell<u32> = const { Cell::new(0) };
        static NESTED: Cell<Option<u32>> = const { Cell::new(None) };
    }

    extern "C" fn tick(_: *mut c_void) {
        TICKS.set(TICKS.get() + 1);
    }

    unsafe extern "system" fn nested(_: HWND, _: u32, id: usize, _: u32) {
        // SAFETY: this thread owns the thread timer and the window. Only dispatch
        // messages returned by PeekMessageW for this thread.
        unsafe {
            KillTimer(std::ptr::null_mut(), id);
            let before = TICKS.get();
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(500) {
                let mut msg: MSG = std::mem::zeroed();
                if PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                } else {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            NESTED.set(Some(TICKS.get() - before));
            PostMessageW(LAST.get(), WM_CLOSE, 0, 0);
        }
    }

    with_the_loop(|| {
        let make = || {
            let host = with_a_border()?;
            let timer = uno_dispatch::DispatcherTimer::new();
            timer.set_interval(200_000).expect("20 ms");
            timer.add_tick(tick, std::ptr::null_mut());
            timer.start().expect("start");
            Ok((host, timer))
        };
        let config = HostConfig { max_frames: None, ..small("Uno nested loop") };
        run(make, |(host, _), info| {
            let picture = border_frame(host, info);
            if info.frame == 1 {
                // SAFETY: create a timer on this thread with a static callback.
                let id = unsafe { SetTimer(std::ptr::null_mut(), 0, 50, Some(nested)) };
                assert_ne!(id, 0, "nested loop timer");
            }
            picture
        }, config).expect("run");
        let ticks = NESTED.take().expect("nested loop ran");
        println!("{ticks} dispatcher ticks inside the nested loop");
        assert!(ticks >= 3, "only {ticks} dispatcher ticks inside the nested loop");
        assert_nothing_is_left("nested loop");
    });
}

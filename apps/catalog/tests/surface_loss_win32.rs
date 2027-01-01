//! The drawing surface fails, and the window shows its page all the same (CO-68, D-07).
//!
//! `HostConfig::gl_target` injects the fault, and the pixels come from the real window: the PNG of
//! `capture_path` is written before the present, so it is right even when the window stays blank.
//!
//! One process has one event loop, which needs the main thread. So this target has no test
//! harness: without arguments `main` starts itself once per scenario, with `--scenario <name>`.
//!
//! `--scenario driver` and `--scenario driver-again` are for a person at a machine with a GPU; the
//! default run does not start them.
//!
//! `ten_empty_runs` and `ten_starts` start the app again and again in one process (D-02).
//!
//! A scenario with `watch` has no number of frames and does not draw continuously, as the catalog
//! itself: a helper thread looks at the host and closes the window at the end.

#[cfg(windows)]
#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
#[cfg(windows)]
#[path = "../src/settings.rs"]
// Without a harness the file's own `#[test]` functions are gone, and only they use its imports.
#[allow(dead_code, unused_imports)]
mod settings;
#[cfg(windows)]
#[path = "../src/shell.rs"]
#[allow(dead_code)]
mod shell;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    window::main()
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod window {
    use std::cell::{Cell, RefCell};
    use std::collections::HashSet;
    use std::io::Read;
    use std::path::PathBuf;
    use std::process::{Command, ExitCode, Stdio};
    use std::rc::Rc;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicIsize, AtomicU32, AtomicU64, AtomicUsize, Ordering};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant, SystemTime};

    use std::ffi::c_void;

    use uno_composition::FrameSnapshot;
    use uno_base::Strong;
    use uno_dispatch::{DispatcherQueue, DispatcherQueueHandle, DispatcherQueuePriority, DispatcherTimer};
    use uno_gfx::DrawingFactory;
    use uno_gfx_skia::SkiaDrawingFactory;
    use uno_element::{Border, FadeInThemeAnimation, FocusState, FrameworkElement, InputResult, Storyboard, UIElement};
    use uno_host_win32::{
        ElementHost, ElementHostOptions, FrameInfo, GlTargetHook, HostConfig, InputEvent, RasterTarget, RenderTarget,
        run_with_input,
    };
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_TIMELINE_BEGINTIME, PROP_TIMELINE_REPEATBEHAVIOR};
    use uno_props::{DependencyObject, StructValue, Value};
    use uno_types::RepeatBehavior;
    use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLR_INVALID, DIB_RGB_COLORS, GetDC, GetPixel, ReleaseDC,
        SetDIBitsToDevice,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First, Thread32Next,
    };
    use windows_sys::Win32::System::Threading::{
        GR_GDIOBJECTS, GetCurrentProcess, GetCurrentThreadId, GetGuiResources,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, FindWindowW, GWLP_WNDPROC, GetClientRect, GetWindowLongPtrW, IsIconic, IsWindow, IsWindowVisible, MSG,
        PM_NOREMOVE, PeekMessageW, PostMessageW, RegisterWindowMessageW, SHOW_WINDOW_CMD, SW_SHOWMINNOACTIVE,
        SW_SHOWNOACTIVATE, ShowWindowAsync, WM_CLOSE,
    };

    use crate::{settings, shell};

    /// A page without an animation and without a caret, so it is at rest in the late frames.
    const PAGE: &str = "Toggles";
    /// Fits on the 1024 x 768 screen of a CI runner; the host puts the window at (120, 120).
    const WINDOW: (u32, u32) = (640, 480);
    const MAX_FRAMES: u64 = 60;
    /// The window is read in the frame callbacks from this one on; the last reading counts.
    const READ_FROM: u64 = 50;
    /// The grid has `GRID * GRID` points.
    const GRID: u32 = 10;
    const TIME_LIMIT: Duration = Duration::from_secs(120);

    /// The present of an injected target that fails, counted from 1.
    const LOST_AT: u32 = 4;
    /// The calls of the frame callback without a picture: late, when the page is at rest, so no
    /// other code asks for a redraw.
    const EMPTY: std::ops::RangeInclusive<u64> = 20..=22;
    /// The host waits at least 16 ms after an empty frame.
    const MIN_PAUSE: Duration = Duration::from_millis(15);

    /// So many ms without a frame, and the page is at rest. In a session that nobody is connected to,
    /// the next frame can come 264 ms after the capture; with a caret it comes 530 ms after the last.
    static REST: AtomicU64 = AtomicU64::new(0);
    /// How long a helper thread waits for something that has to come.
    const PATIENCE: Duration = Duration::from_secs(10);
    /// The begin of the animation in `delayed_animation`.
    const DELAY: Duration = Duration::from_millis(500);

    type Target = Result<Box<dyn RenderTarget>, String>;
    /// What a helper thread does while the window is open. It posts work with the handle. It gives its
    /// reading of the window, which is compared with the last capture, or `None` when it has compared itself.
    type Watch = fn(&DispatcherQueueHandle) -> Result<Option<Reading>, String>;

    struct Scenario {
        name: &'static str,
        /// `None`: the run draws in software from the start.
        gl_target: Option<GlTargetHook>,
        /// The attempts the hook must have seen.
        attempts: &'static [u32],
        /// All lines on stderr that begin with "GL ", in this order.
        stderr: &'static [&'static str],
        /// The calls of the frame callback (from 1) that give no picture.
        empty: fn(u64) -> bool,
        continuous: bool,
        /// The window is only read, and compared with the capture, from [`READ_FROM`] frames on.
        max_frames: u64,
        /// The directory of the capture does not exist.
        bad_capture: bool,
        /// The run ends with an error that begins with this; empty: it ends well.
        error: &'static str,
        /// For a person: the window stays open until it is closed, and nothing reads its pixels.
        by_hand: bool,
        /// Runs on a helper thread from the first frame callback on, and then the window is closed. The
        /// run has no number of frames.
        watch: Option<Watch>,
        /// So often the process starts the app, one run after the other. Only the run [`GL_RUN`] of more
        /// than one uses `gl_target`.
        runs: usize,
        /// See [`REST`].
        rest: Duration,
        /// Looks at what the run left behind.
        check: fn() -> Result<(), String>,
        /// The scenario itself.
        body: fn(&Scenario) -> Result<(), String>,
    }

    const SCENARIO: Scenario = Scenario {
        name: "",
        gl_target: None,
        attempts: &[],
        stderr: &[],
        empty: |_| false,
        continuous: true,
        max_frames: MAX_FRAMES,
        bad_capture: false,
        error: "",
        by_hand: false,
        watch: None,
        runs: 1,
        rest: Duration::from_millis(500),
        check: || Ok(()),
        body: run_scenario,
    };

    /// The run of `ten_starts` that draws with an injected target.
    const GL_RUN: usize = 2;
    /// The run of `ten_starts` that goes on to a text box. The next one begins with the first page again.
    const TEXT_RUN: usize = 5;

    /// GL_INNOCENT_CONTEXT_RESET.
    const RESET: u32 = 0x8254;

    const LOST: &str = "GL surface lost (frame 4 refused (injected)); making it again";
    const LOST_BY_RESET: &str =
        "GL surface lost (the graphics driver reports a reset, status 0x8254); making it again";
    const SOFTWARE: &str =
        "GL context unavailable (surface refused (injected)); falling back to the software context";

    const SCENARIOS: &[Scenario] = &[
        Scenario {
            name: "creation_fails",
            gl_target: Some(creation_fails),
            attempts: &[1],
            stderr: &[SOFTWARE],
            ..SCENARIO
        },
        Scenario {
            name: "lost_then_software",
            gl_target: Some(lost_then_software),
            attempts: &[1, 2],
            stderr: &[LOST, SOFTWARE],
            ..SCENARIO
        },
        Scenario {
            name: "lost_then_again",
            gl_target: Some(lost_then_again),
            attempts: &[1, 2],
            stderr: &[LOST],
            check: check_frame_numbers,
            ..SCENARIO
        },
        // The present is good, and only the driver knows about the loss.
        Scenario {
            name: "reset_reported",
            gl_target: Some(reset_reported),
            attempts: &[1, 2],
            stderr: &[LOST_BY_RESET],
            check: check_frame_numbers,
            ..SCENARIO
        },
        Scenario { name: "empty_frames", empty: |call| EMPTY.contains(&call), check: check_pauses, ..SCENARIO },
        // Takes 14 s, the time that the host gives an app to start.
        Scenario { name: "no_picture", empty: |_| true, error: "the app gave no picture", ..SCENARIO },
        // The one picture went to the GL surface; the app does not give it again to the next one.
        Scenario {
            name: "nothing_changed",
            gl_target: Some(creation_fails),
            attempts: &[1],
            stderr: &[SOFTWARE],
            empty: |call| call > 1,
            continuous: false,
            max_frames: 1,
            ..SCENARIO
        },
        Scenario {
            name: "close_order",
            gl_target: Some(close_order),
            attempts: &[1],
            check: check_close_order,
            ..SCENARIO
        },
        // The target works, so there is no line on stderr that begins with "GL ".
        Scenario {
            name: "bad_capture",
            gl_target: Some(close_order),
            attempts: &[1],
            bad_capture: true,
            error: "write ",
            ..SCENARIO
        },
        Scenario { name: "ten_empty_runs", body: ten_empty_runs, ..SCENARIO },
        Scenario {
            name: "ten_starts",
            gl_target: Some(own_target),
            attempts: &[1],
            continuous: false,
            watch: Some(watch_start),
            runs: 10,
            rest: Duration::from_millis(350),
            check: check_start,
            ..SCENARIO
        },
    ];

    /// These wait most of their time, so they run at the same time.
    const WAITING: &[Scenario] = &[
        Scenario {
            name: "first_frame_fails",
            empty: |call| call == 1,
            continuous: false,
            watch: Some(watch_first_frame),
            ..SCENARIO
        },
        Scenario {
            name: "delayed_animation",
            continuous: false,
            watch: Some(watch_delayed_animation),
            ..SCENARIO
        },
        Scenario { name: "idle", continuous: false, watch: Some(watch_idle), ..SCENARIO },
        // With a target that has a display of its own: in a session that nobody is connected to,
        // Windows shows four pictures in a second, and the scenario needs five.
        Scenario {
            name: "idle_minimised",
            gl_target: Some(own_target),
            attempts: &[1],
            continuous: false,
            watch: Some(watch_minimised),
            ..SCENARIO
        },
    ];

    const BY_HAND: &[Scenario] = &[
        Scenario {
            name: "driver",
            gl_target: Some(driver),
            attempts: &[1, 2],
            by_hand: true,
            check: check_driver,
            ..SCENARIO
        },
        Scenario {
            name: "driver-again",
            gl_target: Some(driver_again),
            attempts: &[1, 2],
            by_hand: true,
            check: check_driver,
            ..SCENARIO
        },
    ];

    /// The attempt numbers the hook was called with, in this process.
    static ATTEMPTS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
    /// The window of this process; 0 before the first frame callback.
    static HWND_OF_RUN: AtomicIsize = AtomicIsize::new(0);
    /// Input events so far. The host draws at once after one, so it can shorten a pause.
    static INPUTS: AtomicU32 = AtomicU32::new(0);
    /// The time of each call of the frame callback, and the input events before it.
    static CALLS: Mutex<Vec<(Instant, u32)>> = Mutex::new(Vec::new());
    /// When the last call of the frame callback ended, and its number (from 1).
    static ENDED: Mutex<Option<(SystemTime, usize)>> = Mutex::new(None);
    /// The number of the frame in each call of the frame callback.
    static NUMBERS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    /// What `watch` found, with its reading of the window.
    static WATCHED: Mutex<Option<Result<Option<Reading>, String>>> = Mutex::new(None);
    /// The thread that runs `watch`.
    static WATCHER: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);
    /// The number of the run, from 1.
    static RUN: AtomicUsize = AtomicUsize::new(0);
    /// The capture of the first page, which `watch` of `ten_starts` has copied.
    static FIRST_PAGE: Mutex<Option<Vec<u8>>> = Mutex::new(None);

    fn creation_fails(attempt: u32, _real: Target) -> Target {
        ATTEMPTS.lock().unwrap().push(attempt);
        Err("surface refused (injected)".to_string())
    }

    fn lost_then_software(attempt: u32, real: Target) -> Target {
        if attempt == 1 { lost_then_again(attempt, real) } else { creation_fails(attempt, real) }
    }

    fn lost_then_again(attempt: u32, _real: Target) -> Target {
        fail_then_window(attempt, 0)
    }

    fn reset_reported(attempt: u32, _real: Target) -> Target {
        fail_then_window(attempt, RESET)
    }

    /// The first target does not touch the window, so a page in the window comes from the second.
    fn fail_then_window(attempt: u32, reset: u32) -> Target {
        ATTEMPTS.lock().unwrap().push(attempt);
        if attempt == 1 {
            Ok(Box::new(FailAt { inner: Box::new(RasterTarget::new()?), frame: 0, at: LOST_AT, reset }))
        } else {
            Ok(Box::new(WindowTarget { raster: RasterTarget::new()?, note: false, own_pace: false }))
        }
    }

    /// Shows the page and notes the window procedure, also in its drop.
    fn close_order(attempt: u32, _real: Target) -> Target {
        ATTEMPTS.lock().unwrap().push(attempt);
        Ok(Box::new(WindowTarget { raster: RasterTarget::new()?, note: true, own_pace: false }))
    }

    /// Shows the page at 60 Hz, whatever the display of Windows does.
    fn own_target(attempt: u32, _real: Target) -> Target {
        ATTEMPTS.lock().unwrap().push(attempt);
        Ok(Box::new(WindowTarget { raster: RasterTarget::new()?, note: false, own_pace: true }))
    }

    /// The window procedure during the last present, and in the drop of the target; 0 when there is
    /// no window any more. winit destroys the window later in any case, so a window that is still
    /// there proves nothing: the hook of the host shows whether the host has let go of it.
    static PROC_AT_PRESENT: AtomicIsize = AtomicIsize::new(0);
    static PROC_AT_DROP: AtomicIsize = AtomicIsize::new(0);

    fn window_procedure() -> isize {
        let hwnd = HWND_OF_RUN.load(Ordering::Relaxed) as HWND;
        // SAFETY: both only read, and give 0 for a window that does not exist.
        unsafe { if IsWindow(hwnd) == 0 { 0 } else { GetWindowLongPtrW(hwnd, GWLP_WNDPROC) } }
    }

    fn check_close_order() -> Result<(), String> {
        let [present, dropped] = [&PROC_AT_PRESENT, &PROC_AT_DROP].map(|it| it.load(Ordering::Relaxed));
        println!("window procedure at present {present:#x}, at drop {dropped:#x}");
        if present == 0 || present != dropped {
            return Err("the host let go of the window before the target was dropped".to_string());
        }
        Ok(())
    }

    /// The present of the real GL target that fails: about two seconds at 60 Hz.
    const DRIVER_LOST_AT: u32 = 120;
    /// Why the driver did not give the second GL target.
    static SECOND_ERROR: Mutex<Option<String>> = Mutex::new(None);

    /// GL of the driver, then software although the driver gave a second target.
    fn driver(attempt: u32, real: Target) -> Target {
        let target = driver_again(attempt, real)?;
        if attempt == 1 { Ok(target) } else { Err("surface refused (injected)".to_string()) }
    }

    /// GL of the driver, then GL of the driver once more.
    fn driver_again(attempt: u32, real: Target) -> Target {
        ATTEMPTS.lock().unwrap().push(attempt);
        match real {
            Ok(inner) if attempt == 1 => Ok(Box::new(FailAt { inner, frame: 0, at: DRIVER_LOST_AT, reset: 0 })),
            Ok(target) => Ok(target),
            Err(error) if attempt == 1 => {
                eprintln!("There is no GPU here ({error}). This run proves nothing.");
                std::process::exit(1);
            }
            Err(error) => {
                *SECOND_ERROR.lock().unwrap() = Some(error.clone());
                Err(error)
            }
        }
    }

    fn check_driver() -> Result<(), String> {
        match SECOND_ERROR.lock().unwrap().take() {
            Some(error) => Err(format!("the driver gave no second GL surface: {error}")),
            None => Ok(()),
        }
    }

    /// Hands everything to `inner`. The present number `at` fails, or with a `reset` other than 0 it
    /// is good and the driver answers `reset` from then on.
    struct FailAt {
        inner: Box<dyn RenderTarget>,
        frame: u32,
        at: u32,
        reset: u32,
    }

    impl RenderTarget for FailAt {
        fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
            self.inner.resize(width, height)
        }
        fn replay(&mut self, snapshot: &FrameSnapshot, background: u32) -> Result<(), String> {
            self.inner.replay(snapshot, background)
        }
        fn present(&mut self) -> Result<(), String> {
            self.frame += 1;
            if self.frame == self.at && self.reset == 0 {
                return Err(format!("frame {} refused (injected)", self.at));
            }
            self.inner.present()
        }
        fn after_present(&mut self) {
            self.inner.after_present();
        }
        fn reset_status(&mut self) -> u32 {
            if self.reset != 0 && self.frame >= self.at { self.reset } else { self.inner.reset_status() }
        }
        fn encode_png(&self) -> Result<Vec<u8>, String> {
            self.inner.encode_png()
        }
    }

    /// Stands in for GL, which CI does not have: draws with Skia raster and puts the pixels into
    /// the window itself, on the render thread.
    struct WindowTarget {
        raster: RasterTarget,
        /// Note the window procedure (see [`close_order`]).
        note: bool,
        /// Wait 16 ms after a present, and not for the display.
        own_pace: bool,
    }

    impl Drop for WindowTarget {
        fn drop(&mut self) {
            if self.note {
                PROC_AT_DROP.store(window_procedure(), Ordering::Relaxed);
            }
        }
    }

    impl RenderTarget for WindowTarget {
        fn resize(&mut self, width: u32, height: u32) -> Result<(), String> {
            self.raster.resize(width, height)
        }
        fn replay(&mut self, snapshot: &FrameSnapshot, background: u32) -> Result<(), String> {
            self.raster.replay(snapshot, background)
        }
        fn present(&mut self) -> Result<(), String> {
            if self.note {
                PROC_AT_PRESENT.store(window_procedure(), Ordering::Relaxed);
            }
            let mut pixels = self.raster.take_pixels().ok_or("no pixels")?;
            for pixel in pixels.rgba.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2); // A DIB is BGRA.
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: pixels.width as i32,
                    biHeight: -(pixels.height as i32), // The top row comes first.
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..BITMAPINFOHEADER::default()
                },
                ..BITMAPINFO::default()
            };
            let hwnd = HWND_OF_RUN.load(Ordering::Relaxed) as HWND;
            // SAFETY: the host keeps the window while a target lives; the buffer holds
            // width * height pixels of 32 bits, as `info` says.
            let lines = unsafe {
                let dc = GetDC(hwnd);
                let lines = SetDIBitsToDevice(
                    dc,
                    0,
                    0,
                    pixels.width,
                    pixels.height,
                    0,
                    0,
                    0,
                    pixels.height,
                    pixels.rgba.as_ptr().cast(),
                    &info,
                    DIB_RGB_COLORS,
                );
                ReleaseDC(hwnd, dc);
                lines
            };
            if lines == 0 { Err("SetDIBitsToDevice copied nothing".to_string()) } else { Ok(()) }
        }
        fn after_present(&mut self) {
            if self.own_pace {
                std::thread::sleep(Duration::from_millis(16));
            } else {
                self.raster.after_present();
            }
        }
        fn encode_png(&self) -> Result<Vec<u8>, String> {
            self.raster.encode_png()
        }
    }

    pub fn main() -> ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let Some(flag) = args.iter().position(|arg| arg == "--scenario") else {
            return run_all();
        };
        let name = args.get(flag + 1).map_or("", String::as_str);
        let result = SCENARIOS
            .iter()
            .chain(WAITING)
            .chain(BY_HAND)
            .find(|scenario| scenario.name == name)
            .ok_or_else(|| format!("unknown scenario {name:?}"))
            .and_then(|scenario| (scenario.body)(scenario));
        match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("surface_loss::{name}: {error}");
                ExitCode::FAILURE
            }
        }
    }

    /// Runs each scenario in a process of its own.
    fn run_all() -> ExitCode {
        let mut code = ExitCode::SUCCESS;
        let mut report = |scenario: &Scenario, result: Result<(), String>| match result {
            Ok(()) => println!("test surface_loss::{} ... ok", scenario.name),
            Err(error) => {
                println!("{error}");
                println!("test surface_loss::{} ... FAILED", scenario.name);
                code = ExitCode::FAILURE;
            }
        };
        for scenario in SCENARIOS {
            report(scenario, run_child(scenario));
        }
        let waiting: Vec<_> = WAITING.iter().map(|scenario| std::thread::spawn(|| run_child(scenario))).collect();
        for (scenario, child) in WAITING.iter().zip(waiting) {
            report(scenario, child.join().unwrap_or_else(|_| Err("the thread of the scenario panicked".to_string())));
        }
        code
    }

    fn run_child(scenario: &Scenario) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("own path: {e}"))?;
        let mut child = Command::new(exe)
            .args(["--scenario", scenario.name])
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("start the scenario: {e}"))?;
        // Read while the child runs, so that a full pipe cannot block it.
        let mut pipe = child.stderr.take().expect("piped stderr");
        let reader = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = pipe.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let deadline = Instant::now() + TIME_LIMIT;
        let status = loop {
            match child.try_wait().map_err(|e| format!("poll the scenario: {e}"))? {
                Some(status) => break Some(status),
                None if Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    let _ = std::fs::remove_file(capture_path(child.id()));
                    break None;
                }
                None => std::thread::sleep(Duration::from_millis(50)),
            }
        };
        let stderr = reader.join().unwrap_or_default();
        eprint!("{stderr}");
        let gl_lines: Vec<&str> = stderr.lines().filter(|line| line.starts_with("GL ")).collect();
        match status {
            None => Err(format!("no end after {} s", TIME_LIMIT.as_secs())),
            Some(status) if !status.success() => Err(format!("the scenario ended with {status}")),
            Some(_) if gl_lines != scenario.stderr => {
                Err(format!("GL lines on stderr {gl_lines:?}, expected {:?}", scenario.stderr))
            }
            Some(_) => Ok(()),
        }
    }

    fn capture_path(process: u32) -> PathBuf {
        std::env::temp_dir().join(format!("surface-loss-{process}.png"))
    }

    /// What the window shows: the client size and one colour (0x00BBGGRR) per grid point.
    struct Reading {
        size: (u32, u32),
        colours: Vec<u32>,
    }

    struct App {
        host: ElementHost,
        title: Vec<u16>,
        empty: fn(u64) -> bool,
        /// Taken in the first frame callback, when the window is there.
        watch: Option<(Watch, DispatcherQueueHandle)>,
        frame: u64,
        reading: Rc<RefCell<Option<Reading>>>,
    }

    /// The catalog as often as `scenario` says, with nothing of a run before in the notes of the next.
    fn run_scenario(scenario: &Scenario) -> Result<(), String> {
        REST.store(scenario.rest.as_millis() as u64, Ordering::Relaxed);
        for run in 1..=scenario.runs {
            RUN.store(run, Ordering::Relaxed);
            ATTEMPTS.lock().unwrap().clear();
            CALLS.lock().unwrap().clear();
            NUMBERS.lock().unwrap().clear();
            ENDED.lock().unwrap().take();
            HWND_OF_RUN.store(0, Ordering::Relaxed);
            let result = run_catalog(scenario, run);
            shell::shutdown();
            result.map_err(|error| if scenario.runs == 1 { error } else { format!("run {run}: {error}") })?;
        }
        Ok(())
    }

    /// One run: the catalog shell in a real window, then window against capture.
    fn run_catalog(scenario: &Scenario, run: usize) -> Result<(), String> {
        let mut capture = capture_path(std::process::id());
        if scenario.bad_capture {
            capture = capture.join("missing.png");
        }
        let title = format!("uno-rust surface loss {} {run}", std::process::id());
        let gl_target = scenario.gl_target.filter(|_| scenario.runs == 1 || run == GL_RUN);
        let reading = Rc::new(RefCell::new(None));
        let config = HostConfig {
            title: title.clone(),
            width: WINDOW.0,
            height: WINDOW.1,
            gl: gl_target.is_some(),
            gl_target,
            max_frames: (!scenario.by_hand && scenario.watch.is_none()).then_some(scenario.max_frames),
            capture_path: (!scenario.by_hand).then(|| capture.clone()),
            continuous: scenario.continuous,
            // Nobody has asked for the window of an automatic run, so it leaves the focus alone.
            activate: scenario.by_hand,
            ..HostConfig::default()
        };
        if scenario.by_hand {
            println!(
                "The driver draws the page. After {DRIVER_LOST_AT} frames the surface is lost and the page must \
                 stay, also when you change the size of the window. Close the window to end."
            );
        }
        let app_reading = Rc::clone(&reading);
        let (empty, watch) = (scenario.empty, scenario.watch);
        let result = run_with_input(
            move || {
                let host = ElementHost::new(&ElementHostOptions {
                    committed_fonts: true,
                    package_root: Some(uno_host_headless::default_package_root()),
                })?;
                host.set_content(shell::startup()?)?;
                shell::navigate(PAGE)?;
                settings::apply(&settings::CatalogSettings::DEFAULT);
                let queue = DispatcherQueue::get_for_current_thread().ok_or("no dispatcher queue")?;
                Ok(App {
                    host,
                    title: title.encode_utf16().chain(std::iter::once(0)).collect(),
                    empty,
                    watch: watch.map(|watch| (watch, queue.handle())),
                    frame: 0,
                    reading: app_reading,
                })
            },
            frame,
            Some(if scenario.by_hand { input } else { count_input }),
            config,
        );
        if let Some(watcher) = WATCHER.lock().unwrap().take() {
            let _ = watcher.join();
        }
        let png = std::fs::read(&capture);
        let _ = std::fs::remove_file(&capture);
        match result {
            Err(error) if !scenario.error.is_empty() && error.starts_with(scenario.error) => {
                println!("the run ended with: {error}");
                return Ok(());
            }
            Ok(()) if !scenario.error.is_empty() => {
                return Err(format!("the run ended well, expected the error {:?}", scenario.error));
            }
            result => result?,
        }
        // First, because the looks below say less about what went wrong.
        let watched = match scenario.watch {
            Some(_) => WATCHED.lock().unwrap().take().ok_or("the window was closed by somebody else")??,
            None => None,
        };
        let attempts = ATTEMPTS.lock().unwrap().clone();
        let expected = if gl_target.is_some() { scenario.attempts } else { &[] };
        if attempts != expected {
            return Err(format!("attempts {attempts:?}, expected {expected:?}"));
        }
        (scenario.check)()?;
        if scenario.by_hand {
            return Ok(());
        }
        let png = png.map_err(|e| format!("read the capture: {e}"));
        if scenario.watch.is_some() {
            return watched.map_or(Ok(()), |reading| compare(&reading, &png?));
        }
        let png = png?;
        if scenario.max_frames < READ_FROM {
            return Ok(());
        }
        let reading = reading.borrow_mut().take().ok_or("the window was not read")?;
        compare(&reading, &png)
    }

    /// The call after an empty frame comes, and not at once.
    fn check_pauses() -> Result<(), String> {
        let calls = CALLS.lock().unwrap();
        for call in EMPTY {
            let index = call as usize; // Of the call after it: calls count from 1.
            let [(empty, inputs), (next, inputs_then)] = calls[index - 1..=index] else {
                return Err(format!("no call after the empty frame {call}"));
            };
            let pause = next - empty;
            println!("{} us from call {call} to the next", pause.as_micros());
            if pause < MIN_PAUSE && inputs == inputs_then {
                return Err(format!("only {} us after the empty frame {call}", pause.as_micros()));
            }
        }
        Ok(())
    }

    fn calls() -> usize {
        CALLS.lock().unwrap().len()
    }

    fn wait_for(what: &str, condition: impl Fn() -> bool) -> Result<(), String> {
        let start = Instant::now();
        while !condition() {
            if start.elapsed() >= PATIENCE {
                return Err(format!("{what}: not within {} s, after {} frames", PATIENCE.as_secs(), calls()));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    /// Waits until no frame has come for the time [`REST`]. A frame counts until the render thread is done with
    /// it, which takes long in a debug build: it writes the capture before the frame is presented.
    fn wait_for_rest() -> Result<(), String> {
        let capture = capture_path(std::process::id());
        let rest = Duration::from_millis(REST.load(Ordering::Relaxed));
        wait_for("the page is at rest", || {
            let Some((ended, number)) = *ENDED.lock().unwrap() else { return false };
            let written = std::fs::metadata(&capture).and_then(|file| file.modified());
            number == calls()
                // The time of a file is a little behind the clock.
                && written.is_ok_and(|at| at + Duration::from_millis(50) >= ended && at.elapsed().is_ok_and(|it| it >= rest))
                && ended.elapsed().is_ok_and(|it| it >= rest)
        })
    }

    /// The window when the page is at rest: then it shows the last frame, which is in the capture.
    fn read_at_rest() -> Result<Reading, String> {
        wait_for_rest()?;
        let mut client = RECT::default();
        // SAFETY: client is a valid out pointer; a window that is gone leaves the size 0.
        unsafe { GetClientRect(window(), &mut client) };
        read_window((client.right as u32, client.bottom as u32)).ok_or_else(|| "the window was not read".to_string())
    }

    /// The app has no picture at its first call. Nobody else asks for a frame then.
    fn watch_first_frame(_: &DispatcherQueueHandle) -> Result<Option<Reading>, String> {
        wait_for("the frame after the empty one", || calls() >= 2)?;
        let pause = {
            let calls = CALLS.lock().unwrap();
            calls[1].0 - calls[0].0
        };
        println!("{} us from the empty frame to the next", pause.as_micros());
        if pause < MIN_PAUSE {
            return Err(format!("only {} us after the empty frame", pause.as_micros()));
        }
        read_at_rest().map(Some)
    }

    /// When the animation of `delayed_animation` was started.
    static STARTED: Mutex<Option<Instant>> = Mutex::new(None);

    extern "C" fn start_delayed(_: *mut c_void) {
        // 2 s, because a frame takes long in a debug build. At the end the page is opaque, as before.
        drop(fade_in(RepeatBehavior::Count(12.0), DELAY));
        *STARTED.lock().unwrap() = Some(Instant::now());
    }

    /// Fades the page in.
    fn fade_in(repeat: RepeatBehavior, delay: Duration) -> Strong<DependencyObject> {
        let page = shell::current_page().expect("page");
        let fade = FadeInThemeAnimation::create();
        Storyboard::set_target(&fade, &page).expect("target");
        let storyboard = Storyboard::create();
        Storyboard::add_child(&storyboard, &fade).expect("child");
        let delay = StructValue::TimeSpan(delay.as_nanos() as i64 / 100);
        for (property, value) in
            [(PROP_TIMELINE_REPEATBEHAVIOR, StructValue::RepeatBehavior(repeat)), (PROP_TIMELINE_BEGINTIME, delay)]
        {
            storyboard.set_value(PropertyIndex(property), Value::Struct(value)).expect("timeline");
        }
        Storyboard::begin(&storyboard).expect("begin");
        storyboard
    }

    /// An animation that begins later draws from its begin on, and only then.
    fn watch_delayed_animation(queue: &DispatcherQueueHandle) -> Result<Option<Reading>, String> {
        wait_for_rest()?;
        let before = calls();
        queue.try_enqueue(DispatcherQueuePriority::Normal, start_delayed, std::ptr::null_mut());
        // One frame starts the clock of the animation.
        wait_for("three frames of the animation", || calls() >= before + 4)?;
        wait_for_rest()?;
        let started = STARTED.lock().unwrap().ok_or("the animation was not started")?;
        let frames: Vec<u128> = CALLS.lock().unwrap()[before..]
            .iter()
            .map(|(at, _)| at.saturating_duration_since(started).as_millis())
            .collect();
        println!("frames in ms after the start of the animation: {frames:?}");
        let early = frames.iter().filter(|&&at| at < DELAY.as_millis()).count();
        if early > 1 {
            return Err(format!("{early} frames before the animation began: {frames:?}"));
        }
        read_at_rest().map(Some)
    }

    /// The client window of the run.
    fn window() -> HWND {
        HWND_OF_RUN.load(Ordering::Relaxed) as HWND
    }

    /// In 5 s the host draws no frame, and it does not wake itself once.
    fn sleeps(what: &str) -> Result<(), String> {
        let count = || (calls(), uno_host_win32::wakes());
        let before = count();
        std::thread::sleep(Duration::from_secs(5));
        let after = count();
        println!("{what}: (frames, wakes) {before:?}, 5 s later {after:?}");
        if before == after { Ok(()) } else { Err(format!("{what}: (frames, wakes) {before:?} became {after:?}")) }
    }

    /// Nobody uses the window, and the page has nothing that goes on.
    fn watch_idle(_: &DispatcherQueueHandle) -> Result<Option<Reading>, String> {
        wait_for_rest()?;
        // SAFETY: both only ask for the state of the window.
        if unsafe { IsWindowVisible(window()) == 0 || IsIconic(window()) != 0 } {
            return Err("nobody can see the window".to_string());
        }
        sleeps("idle")?;
        read_at_rest().map(Some)
    }

    thread_local! {
        static ENDLESS: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
        static TIMER: RefCell<Option<DispatcherTimer>> = const { RefCell::new(None) };
    }
    static TICKS: AtomicU32 = AtomicU32::new(0);

    extern "C" fn start_endless(_: *mut c_void) {
        ENDLESS.set(Some(fade_in(RepeatBehavior::Forever, Duration::ZERO)));
    }

    extern "C" fn stop_endless(_: *mut c_void) {
        Storyboard::stop(&ENDLESS.take().expect("storyboard")).expect("stop");
    }

    extern "C" fn tick(_: *mut c_void) {
        TICKS.fetch_add(1, Ordering::Relaxed);
    }

    extern "C" fn start_timer(_: *mut c_void) {
        let timer = DispatcherTimer::new();
        timer.set_interval(1_000_000).expect("100 ms");
        timer.add_tick(tick, std::ptr::null_mut());
        timer.start().expect("start");
        TIMER.set(Some(timer));
    }

    extern "C" fn stop_timer(_: *mut c_void) {
        TIMER.take().expect("timer").stop().expect("stop");
    }

    /// A minimised window sleeps also when its page has an animation without an end. Only the timers of
    /// the app go on (D-06).
    fn watch_minimised(queue: &DispatcherQueueHandle) -> Result<Option<Reading>, String> {
        let post = |work| queue.try_enqueue(DispatcherQueuePriority::Normal, work, std::ptr::null_mut());
        wait_for_rest()?;
        let before = calls();
        post(start_endless);
        wait_for("a frame of the animation", || calls() > before)?;
        let before = calls();
        std::thread::sleep(Duration::from_secs(1));
        let drawn = calls() - before;
        println!("{drawn} frames in 1 s while the window is open");
        if drawn < 5 {
            return Err(format!("only {drawn} frames in 1 s, so there is nothing to stop"));
        }

        show(SW_SHOWMINNOACTIVE);
        std::thread::sleep(Duration::from_secs(1));
        if !is_minimised() {
            return Err("the window is not minimised".to_string());
        }
        sleeps("minimised")?;

        let before = calls();
        post(start_timer);
        std::thread::sleep(Duration::from_millis(500));
        wait_for("three ticks of a timer of the app", || TICKS.load(Ordering::Relaxed) >= 3)?;
        post(stop_timer);
        println!("{} ticks, {} frames while minimised", TICKS.load(Ordering::Relaxed), calls() - before);
        if calls() != before {
            return Err(format!("{} frames while minimised", calls() - before));
        }

        show(SW_SHOWNOACTIVATE);
        wait_for("the window is back", || !is_minimised())?;
        wait_for("a frame after the window is back", || calls() > before)?;
        post(stop_endless);
        read_at_rest().map(Some)
    }

    fn show(command: SHOW_WINDOW_CMD) {
        // SAFETY: takes no pointers, and the thread of the window does the work.
        unsafe { ShowWindowAsync(window(), command) };
    }

    fn is_minimised() -> bool {
        // SAFETY: a question about a window.
        unsafe { IsIconic(window()) != 0 }
    }

    fn read_capture() -> Result<Vec<u8>, String> {
        std::fs::read(capture_path(std::process::id())).map_err(|e| format!("read the capture: {e}"))
    }

    extern "C" fn open_text_page(_: *mut c_void) {
        shell::navigate("TextInput").expect("navigate");
    }

    extern "C" fn focus_text_box(_: *mut c_void) {
        let page = shell::current_page().expect("page");
        let text_box = FrameworkElement::find_name(&page, "TextFilled").expect("text box");
        assert!(UIElement::focus(&text_box, FocusState::Programmatic));
    }

    /// One start of `ten_starts`: the first page comes to rest, and its picture is kept. Then the window is
    /// minimised and comes back.
    fn watch_start(queue: &DispatcherQueueHandle) -> Result<Option<Reading>, String> {
        let reading = read_at_rest()?;
        let picture = read_capture()?;
        compare(&reading, &picture)?;
        *FIRST_PAGE.lock().unwrap() = Some(picture.clone());

        let before = calls();
        show(SW_SHOWMINNOACTIVE);
        wait_for("the window is minimised", is_minimised)?;
        std::thread::sleep(Duration::from_millis(100));
        if calls() != before {
            return Err(format!("{} frames while minimised", calls() - before));
        }
        show(SW_SHOWNOACTIVATE);
        wait_for("the window is back", || !is_minimised())?;
        wait_for("a frame after the window is back", || calls() > before)?;

        if RUN.load(Ordering::Relaxed) == TEXT_RUN {
            for (what, work) in [("the page", open_text_page as extern "C" fn(*mut c_void)), ("the focus", focus_text_box)] {
                wait_for_rest()?;
                let before = calls();
                queue.try_enqueue(DispatcherQueuePriority::Normal, work, std::ptr::null_mut());
                wait_for(what, || calls() > before)?;
            }
            // The caret can come or go between the two; no point of the grid lies on it.
            let (reading, text_page) = (read_at_rest()?, read_capture()?);
            compare(&reading, &text_page)?;
            if text_page == picture {
                return Err("the page TextInput looks like the first page".to_string());
            }
        }
        Ok(None)
    }

    /// What the process has: threads, windows of this thread, objects of the GDI.
    fn counts() -> (usize, usize, u32) {
        extern "system" fn count(_: HWND, windows: LPARAM) -> BOOL {
            // SAFETY: the address of `windows` below, which lives during the call.
            unsafe { *(windows as *mut usize) += 1 };
            1
        }
        let mut windows = 0;
        let mut entry = THREADENTRY32 { dwSize: size_of::<THREADENTRY32>() as u32, ..THREADENTRY32::default() };
        let mut threads = 0;
        // SAFETY: `count` takes the address of `windows` for the time of the call; `entry` is a valid out
        // pointer with its size, and the snapshot is closed once.
        unsafe {
            EnumThreadWindows(GetCurrentThreadId(), Some(count), &raw mut windows as LPARAM);
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            let mut found = Thread32First(snapshot, &mut entry);
            while found != 0 {
                threads += usize::from(entry.th32OwnerProcessID == std::process::id());
                found = Thread32Next(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
            (threads, windows, GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS))
        }
    }

    /// Each start shows the same first page. The encoder is the same too, so the files are equal.
    fn check_start() -> Result<(), String> {
        static EXPECTED: Mutex<Option<Vec<u8>>> = Mutex::new(None);
        gone()?;
        let picture = FIRST_PAGE.lock().unwrap().take().ok_or("the first page was not copied")?;
        let mut expected = EXPECTED.lock().unwrap();
        if *expected.get_or_insert_with(|| picture.clone()) != picture {
            return Err("the first page has other pixels than that of the first run".to_string());
        }
        // The first runs make what the process keeps. Windows starts and ends threads of its own in every
        // process, one or two at a time; a thread left by each run would be seven more, or six with one of those gone.
        static KEPT: Mutex<(usize, usize, u32)> = Mutex::new((0, 0, 0));
        let (run, mut kept) = (RUN.load(Ordering::Relaxed), KEPT.lock().unwrap());
        if run == 3 {
            *kept = counts();
        } else if run == 10 {
            let now = counts();
            println!("(threads, windows, objects of the GDI) after run 3 {kept:?}, after run 10 {now:?}");
            if now.0 > kept.0 + 2 || (now.1, now.2) != (kept.1, kept.2) {
                return Err(format!("(threads, windows, objects of the GDI) {kept:?} became {now:?}"));
            }
        }
        Ok(())
    }

    /// The native window of the run that is over does not exist any more, and no message waits that
    /// would destroy it once more: winit posts one when its `Window` is dropped.
    fn gone() -> Result<(), String> {
        let name: Vec<u16> = "Winit::DestroyMsg\0".encode_utf16().collect();
        let mut message = MSG::default();
        // SAFETY: the name ends with NUL, `message` is a valid out pointer, and the handle is only asked about.
        let (exists, waits) = unsafe {
            let id = RegisterWindowMessageW(name.as_ptr());
            (IsWindow(window()), PeekMessageW(&mut message, std::ptr::null_mut(), id, id, PM_NOREMOVE))
        };
        match (window().is_null(), exists, waits) {
            (false, 0, 0) => Ok(()),
            state => Err(format!("(no window, it still exists, it will be destroyed again): {state:?}")),
        }
    }

    struct Empty {
        host: ElementHost,
        title: Vec<u16>,
        now_ns: Rc<Cell<u64>>,
    }

    /// Ten apps with one border, each in a window of its own. The clock goes on from one to the next.
    fn ten_empty_runs(_: &Scenario) -> Result<(), String> {
        let clock = Rc::new(Cell::new(0));
        for run in 1..=10 {
            let title = format!("uno-rust empty run {} {run}", std::process::id());
            let config = HostConfig {
                title: title.clone(),
                width: 200,
                height: 100,
                max_frames: Some(1),
                activate: false,
                ..HostConfig::default()
            };
            let now_ns = Rc::clone(&clock);
            HWND_OF_RUN.store(0, Ordering::Relaxed);
            let make = move || {
                let queue = DispatcherQueue::get_for_current_thread().ok_or("no dispatcher queue")?;
                let (start, last) = (queue.now_ns().unwrap_or(0), now_ns.get());
                if start < last {
                    return Err(format!("the clock went back from {last} to {start}"));
                }
                let package_root = Some(uno_host_headless::default_package_root());
                let options = ElementHostOptions { committed_fonts: true, package_root };
                let host = ElementHost::new(&options)?;
                host.set_content(Border::create())?;
                Ok(Empty { host, title: title.encode_utf16().chain(std::iter::once(0)).collect(), now_ns })
            };
            let frame = |app: &mut Empty, info: FrameInfo| {
                // SAFETY: `title` ends with NUL; a null class name matches every class.
                let hwnd = unsafe { FindWindowW(std::ptr::null(), app.title.as_ptr()) };
                HWND_OF_RUN.store(hwnd as isize, Ordering::Relaxed);
                app.now_ns.set(info.now_ns);
                app.host.frame(info).ok()
            };
            let end = run_with_input(make, frame, None, config).and_then(|()| gone());
            end.map_err(|error| format!("run {run}: {error}"))?;
        }
        Ok(())
    }

    /// The call after the lost frame has its number again.
    fn check_frame_numbers() -> Result<(), String> {
        let numbers = NUMBERS.lock().unwrap();
        let lost = u64::from(LOST_AT);
        let expected: Vec<u64> = (1..=lost).chain([lost]).collect();
        if !numbers.starts_with(&expected) {
            return Err(format!("frame numbers {numbers:?}, expected {expected:?} first"));
        }
        Ok(())
    }

    /// For a person: the page gets the events, as in the catalog itself.
    fn input(app: &mut App, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        app.host.set_host_window(window);
        app.host.input(event)
    }

    /// The page does not get the events, so that a mouse over the window cannot change the picture.
    fn count_input(_: &mut App, _: u64, _: &InputEvent<'_>) -> Result<InputResult, String> {
        INPUTS.fetch_add(1, Ordering::Relaxed);
        Ok(InputResult::default())
    }

    fn frame(app: &mut App, info: FrameInfo) -> Option<FrameSnapshot> {
        app.frame += 1;
        CALLS.lock().unwrap().push((Instant::now(), INPUTS.load(Ordering::Relaxed)));
        NUMBERS.lock().unwrap().push(info.frame);
        if app.frame == 1 {
            // SAFETY: `title` ends with NUL; a null class name matches every class.
            let hwnd = unsafe { FindWindowW(std::ptr::null(), app.title.as_ptr()) };
            HWND_OF_RUN.store(hwnd as isize, Ordering::Relaxed);
            if let Some((watch, queue)) = app.watch.take() {
                let watcher = std::thread::spawn(move || {
                    *WATCHED.lock().unwrap() = Some(watch(&queue));
                    // SAFETY: a message without pointers; a window that is gone is no fault.
                    unsafe { PostMessageW(window(), WM_CLOSE, 0, 0) };
                });
                *WATCHER.lock().unwrap() = Some(watcher);
            }
        }
        if app.frame >= READ_FROM {
            *app.reading.borrow_mut() = read_window(info.size_px);
        }
        if (app.empty)(app.frame) {
            return None;
        }
        let snapshot = app.host.frame(info).inspect_err(|error| eprintln!("frame: {error}")).ok();
        *ENDED.lock().unwrap() = Some((SystemTime::now(), calls()));
        snapshot
    }

    /// The grid points in a client area of `size` pixels, each in the middle of its cell.
    fn grid(size: (u32, u32)) -> impl Iterator<Item = (u32, u32)> {
        let middle = |cell: u32, length: u32| (2 * cell + 1) * length / (2 * GRID);
        (0..GRID).flat_map(move |row| (0..GRID).map(move |col| (middle(col, size.0), middle(row, size.1))))
    }

    /// Reads the grid from the window; `None` when there is none.
    fn read_window(size: (u32, u32)) -> Option<Reading> {
        let hwnd = HWND_OF_RUN.load(Ordering::Relaxed) as HWND;
        if hwnd.is_null() {
            return None;
        }
        // SAFETY: hwnd is the live window of this process, on its own thread.
        let dc = unsafe { GetDC(hwnd) };
        if dc.is_null() {
            return None;
        }
        // SAFETY: dc is the device context from GetDC; a point outside gives CLR_INVALID.
        let colours = grid(size).map(|(x, y)| unsafe { GetPixel(dc, x as i32, y as i32) }).collect();
        // SAFETY: hands back the device context of the same window.
        unsafe { ReleaseDC(hwnd, dc) };
        Some(Reading { size, colours })
    }

    /// The window shows what the render thread captured, and it is not a blank window.
    fn compare(reading: &Reading, png: &[u8]) -> Result<(), String> {
        let factory = SkiaDrawingFactory::load_default().map_err(|e| e.to_string())?;
        let frames =
            factory.create_image_decoder().decode(png).map_err(|e| format!("decode the capture: {e}"))?;
        let image = frames.first_picture().map_err(|e| format!("picture of the capture: {e}"))?;
        let size = (image.width(), image.height());
        if reading.size != size {
            return Err(format!("the window has {:?} pixels, the capture {size:?}", reading.size));
        }
        let pixels = image.read_pixels(); // BGRA
        let mut colours = HashSet::new();
        let mut differ = Vec::new();
        let mut read = 0;
        for ((x, y), &shown) in grid(size).zip(&reading.colours) {
            if shown == CLR_INVALID {
                continue; // Not readable; never a colour.
            }
            read += 1;
            colours.insert(shown);
            let offset = 4 * (y as usize * size.0 as usize + x as usize);
            let [b, g, r] = [0, 1, 2].map(|channel| u32::from(pixels[offset + channel]));
            let captured = b << 16 | g << 8 | r;
            if shown != captured {
                differ.push(format!("({x}, {y}): window {shown:06x}, capture {captured:06x}"));
            }
        }
        let points = reading.colours.len();
        println!("read {read} of {points} points, {} colours, {} differ", colours.len(), differ.len());
        if read * 100 < points * 90 {
            return Err(format!("only {read} of {points} points of the window were readable"));
        }
        if !differ.is_empty() {
            return Err(format!("the window does not show the captured page (BGR): {}", differ.join("; ")));
        }
        if colours.len() < 3 {
            return Err(format!("the window shows {} colours; a page has at least 3", colours.len()));
        }
        Ok(())
    }
}

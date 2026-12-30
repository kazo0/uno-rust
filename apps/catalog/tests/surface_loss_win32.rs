//! The drawing surface fails, and the window shows its page all the same (CO-68, D-07).
//!
//! `HostConfig::gl_target` injects the fault, and the pixels come from the real window: the PNG of
//! `capture_path` is written before the present, so it is right even when the window stays blank.
//!
//! One process has one event loop, which needs the main thread. So this target has no test
//! harness: without arguments `main` starts itself once per scenario, with `--scenario <name>`.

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
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::io::Read;
    use std::path::PathBuf;
    use std::process::{Command, ExitCode, Stdio};
    use std::rc::Rc;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use uno_composition::FrameSnapshot;
    use uno_gfx::DrawingFactory;
    use uno_gfx_skia::SkiaDrawingFactory;
    use uno_host_win32::{
        ElementHost, ElementHostOptions, FrameInfo, GlTargetHook, HostConfig, RenderTarget, run_with_input,
    };
    use windows_sys::Win32::Graphics::Gdi::{CLR_INVALID, GetDC, GetPixel, ReleaseDC};
    use windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW;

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

    struct Scenario {
        name: &'static str,
        gl_target: GlTargetHook,
        /// The attempts the hook must have seen.
        attempts: &'static [u32],
        /// A line that must be on stderr.
        stderr: &'static str,
    }

    const SCENARIOS: &[Scenario] = &[Scenario {
        name: "creation_fails",
        gl_target: creation_fails,
        attempts: &[1],
        stderr: "GL context unavailable (surface refused (injected)); falling back to the software context",
    }];

    /// The attempt numbers the hook was called with, in this process.
    static ATTEMPTS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

    fn creation_fails(
        attempt: u32,
        _real: Result<Box<dyn RenderTarget>, String>,
    ) -> Result<Box<dyn RenderTarget>, String> {
        ATTEMPTS.lock().unwrap().push(attempt);
        Err("surface refused (injected)".to_string())
    }

    pub fn main() -> ExitCode {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let Some(flag) = args.iter().position(|arg| arg == "--scenario") else {
            return run_all();
        };
        let name = args.get(flag + 1).map_or("", String::as_str);
        let result = SCENARIOS
            .iter()
            .find(|scenario| scenario.name == name)
            .ok_or_else(|| format!("unknown scenario {name:?}"))
            .and_then(run_scenario);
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
        for scenario in SCENARIOS {
            match run_child(scenario) {
                Ok(()) => println!("test surface_loss::{} ... ok", scenario.name),
                Err(error) => {
                    println!("{error}");
                    println!("test surface_loss::{} ... FAILED", scenario.name);
                    code = ExitCode::FAILURE;
                }
            }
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
        match status {
            None => Err(format!("no end after {} s", TIME_LIMIT.as_secs())),
            Some(status) if !status.success() => Err(format!("the scenario ended with {status}")),
            Some(_) if !stderr.lines().any(|line| line == scenario.stderr) => {
                Err(format!("stderr has no line {:?}", scenario.stderr))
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
        frame: u64,
        reading: Rc<RefCell<Option<Reading>>>,
    }

    /// The scenario itself: the catalog shell in a real window, then window against capture.
    fn run_scenario(scenario: &Scenario) -> Result<(), String> {
        let capture = capture_path(std::process::id());
        let title = format!("uno-rust surface loss {}", std::process::id());
        let reading = Rc::new(RefCell::new(None));
        let config = HostConfig {
            title: title.clone(),
            width: WINDOW.0,
            height: WINDOW.1,
            gl: true,
            gl_target: Some(scenario.gl_target),
            max_frames: Some(MAX_FRAMES),
            capture_path: Some(capture.clone()),
            continuous: true,
            ..HostConfig::default()
        };
        let app_reading = Rc::clone(&reading);
        let result = run_with_input(
            move || {
                let host = ElementHost::new(&ElementHostOptions {
                    committed_fonts: true,
                    package_root: Some(uno_host_headless::default_package_root()),
                })?;
                host.set_content(shell::startup()?)?;
                shell::navigate(PAGE)?;
                settings::apply(&settings::CatalogSettings::DEFAULT);
                Ok(App {
                    host,
                    title: title.encode_utf16().chain(std::iter::once(0)).collect(),
                    frame: 0,
                    reading: app_reading,
                })
            },
            frame,
            None,
            config,
        );
        let png = std::fs::read(&capture);
        let _ = std::fs::remove_file(&capture);
        result?;
        let attempts = ATTEMPTS.lock().unwrap().clone();
        if attempts != scenario.attempts {
            return Err(format!("attempts {attempts:?}, expected {:?}", scenario.attempts));
        }
        let png = png.map_err(|e| format!("read the capture: {e}"))?;
        let reading = reading.borrow_mut().take().ok_or("the window was not read")?;
        compare(&reading, &png)
    }

    fn frame(app: &mut App, info: FrameInfo) -> Option<FrameSnapshot> {
        app.frame += 1;
        if app.frame >= READ_FROM {
            *app.reading.borrow_mut() = read_window(&app.title, info.size_px);
        }
        match app.host.frame(info) {
            Ok(snapshot) => Some(snapshot),
            Err(error) => {
                eprintln!("frame: {error}");
                None
            }
        }
    }

    /// The grid points in a client area of `size` pixels, each in the middle of its cell.
    fn grid(size: (u32, u32)) -> impl Iterator<Item = (u32, u32)> {
        let middle = |cell: u32, length: u32| (2 * cell + 1) * length / (2 * GRID);
        (0..GRID).flat_map(move |row| (0..GRID).map(move |col| (middle(col, size.0), middle(row, size.1))))
    }

    /// Reads the grid from the window with this title; `None` when there is no such window.
    fn read_window(title: &[u16], size: (u32, u32)) -> Option<Reading> {
        // SAFETY: `title` ends with NUL; a null class name matches every class.
        let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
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
        let image = &frames.frames()[0];
        let size = (image.width() as u32, image.height() as u32);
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

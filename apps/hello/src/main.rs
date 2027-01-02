//! `hello`: draws the combined criterion-3 scene (plan 03-23), and is the size subject for
//! TOOL-05 (it grows only when the framework it links grows).
//!
//! - `hello --headless --out PATH [--scale S]`: render through the headless host, write a PNG.
//! - `hello [--frames N] [--capture PATH] [--capture-before PATH] [--recolor-at N]
//!   [--committed-fonts] [--gl] [--package-root DIR]`: open a window.
//!   The interactive run (no `--frames`, `--capture` or `--recolor-at`) adds an animated GIF in
//!   the bottom-left corner; deterministic runs draw only the golden scene.
//!   `--recolor-at N` changes the shared brush before frame N and exits non-zero unless that
//!   frame re-records exactly the two owners with no layout pass and unchanged identities;
//!   `--capture-before` writes frame N - 1.

// Windows and macOS always include the window code. Linux opts in for the size report.
#[cfg(any(windows, target_os = "macos", all(target_os = "linux", feature = "window")))]
mod live;
mod scene;

#[cfg(feature = "size-canary")]
#[allow(long_running_const_eval)] // bounded 512 Ki-iteration fill
static CANARY: [u8; 524288] = {
    let mut t = [0u8; 524288];
    let mut i = 0;
    while i < t.len() {
        // Non-uniform bytes so the table cannot be folded into .bss.
        t[i] = (i as u32).wrapping_mul(2654435761).rotate_right(13) as u8;
        i += 1;
    }
    t
};

/// Command-line options.
#[derive(Default)]
struct Options {
    headless: bool,
    out: Option<String>,
    scale: Option<f32>,
    frames: Option<u64>,
    capture: Option<String>,
    capture_before: Option<String>,
    recolor_at: Option<u64>,
    committed_fonts: bool,
    gl: bool,
    package_root: Option<String>,
}

fn parse(args: &[String]) -> Result<Options, String> {
    fn value<'a>(args: &mut impl Iterator<Item = &'a String>, flag: &str) -> Result<&'a String, String> {
        args.next().ok_or_else(|| format!("{flag} needs a value"))
    }
    fn number<T: std::str::FromStr>(text: &str, flag: &str) -> Result<T, String> {
        text.parse().map_err(|_| format!("bad {flag} value {text}"))
    }
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => options.headless = true,
            "--out" => options.out = Some(value(&mut args, arg)?.clone()),
            "--scale" => {
                let scale: f32 = number(value(&mut args, arg)?, arg)?;
                if !scale.is_finite() || scale <= 0.0 {
                    return Err(format!("bad --scale value {scale}"));
                }
                options.scale = Some(scale);
            }
            "--frames" => options.frames = Some(number(value(&mut args, arg)?, arg)?),
            "--capture" => options.capture = Some(value(&mut args, arg)?.clone()),
            "--capture-before" => options.capture_before = Some(value(&mut args, arg)?.clone()),
            "--recolor-at" => {
                let frame: u64 = number(value(&mut args, arg)?, arg)?;
                if frame < 2 {
                    return Err("--recolor-at needs a frame >= 2 (frame 1 draws the scene)".to_string());
                }
                options.recolor_at = Some(frame);
            }
            "--committed-fonts" => options.committed_fonts = true,
            "--gl" => options.gl = true,
            "--package-root" => options.package_root = Some(value(&mut args, arg)?.clone()),
            other => return Err(format!("unknown flag {other}")),
        }
    }
    Ok(options)
}

/// Renders the combined scene headlessly and writes the PNG to `out`.
fn run_headless(out: &str, scale: f32) -> Result<(), String> {
    let (width, height) = scene::WINDOW;
    let mut host = uno_host_headless::HeadlessHost::new(width, height, scale).map_err(|e| e.to_string())?;
    host.set_content(scene::combined_scene().0).map_err(|e| e.to_string())?;
    host.run_until_idle().map_err(|e| e.to_string())?;
    host.write_png(out).map_err(|e| e.to_string())
}

#[cfg(any(windows, target_os = "macos", all(target_os = "linux", feature = "window")))]
mod window {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;

    use uno_composition::FrameSnapshot;
    use uno_element::{InputResult, UIElement, composition_target};
    use uno_host_winit::{
        ElementHost, ElementHostOptions, FrameInfo, HostConfig, InputEvent, run_with_input,
    };

    use crate::Options;
    use crate::{live, scene};

    fn platform() -> &'static uno_host_winit::DesktopPlatform {
        #[cfg(windows)]
        { &uno_host_win32::PLATFORM }
        #[cfg(not(windows))]
        { &uno_host_winit::NO_WINDOW }
    }

    struct App {
        host: ElementHost,
        root: uno_base::Strong<uno_props::DependencyObject>,
        shared: uno_base::Strong<uno_props::DependencyObject>,
        owners: [uno_base::Strong<uno_props::DependencyObject>; 2],
        recolor_at: Option<u64>,
        failure: Rc<RefCell<Option<String>>>,
    }

    /// Visual identities and arranged sizes read before the recolor frame.
    struct Before {
        visuals: Vec<uno_composition::Visual>,
        sizes: Vec<uno_types::SizeF>,
    }

    fn elements(app: &App) -> Vec<uno_base::Strong<uno_props::DependencyObject>> {
        let mut elements = vec![app.root.clone()];
        elements.extend(app.owners.iter().cloned());
        elements
    }

    /// The recolor frame's checks (criterion 3): exactly the two owners re-record, no layout pass
    /// ran, and element visuals are the same objects.
    fn check_recolor(app: &App, before: &Before, layout_clean: bool) -> Result<(), String> {
        if !layout_clean {
            return Err("the brush colour change invalidated layout".to_string());
        }
        let recorded = app.host.root().recorded_element_count();
        if recorded != 2 {
            return Err(format!("the recolor frame re-recorded {recorded} elements, expected 2"));
        }
        for (index, element) in elements(app).iter().enumerate() {
            if !UIElement::visual(element).same_object(&before.visuals[index]) {
                return Err(format!("element {index} got a new visual"));
            }
            if UIElement::render_size(element) != before.sizes[index] {
                return Err(format!("element {index} was re-arranged"));
            }
        }
        Ok(())
    }

    fn frame(app: &mut App, info: FrameInfo) -> Option<FrameSnapshot> {
        // Once: when this frame is lost, the next call has its number again.
        let recolor = app.recolor_at.take_if(|at| *at == info.frame).is_some();
        let before = recolor.then(|| {
            let elements = elements(app);
            Before {
                visuals: elements.iter().map(|e| UIElement::visual(e)).collect(),
                sizes: elements.iter().map(|e| UIElement::render_size(e)).collect(),
            }
        });
        let mut layout_clean = true;
        if recolor {
            scene::set_solid_color(&app.shared, live::RECOLOR);
            layout_clean = composition_target::layout_is_clean(app.host.root());
        }
        let snapshot = match app.host.frame(info) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                *app.failure.borrow_mut() = Some(error);
                return None;
            }
        };
        if let Some(before) = before
            && let Err(error) = check_recolor(app, &before, layout_clean)
        {
            *app.failure.borrow_mut() = Some(error);
        }
        Some(snapshot)
    }

    /// Delivers a platform input event to the sample's element tree.
    fn app_input(
        app: &mut App,
        window: u64,
        event: &InputEvent<'_>,
    ) -> Result<InputResult, String> {
        app.host.set_host_window(window);
        app.host.input(event)
    }

    pub fn run_window(options: &Options) -> Result<(), String> {
        let element_options = ElementHostOptions {
            committed_fonts: options.committed_fonts,
            // The scene's assets live in the repository's test package.
            package_root: Some(options.package_root.as_ref().map_or_else(
                || PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/package")),
                PathBuf::from,
            )),
        };
        let (width, height) = scene::WINDOW;
        let interactive = options.frames.is_none() && options.capture.is_none() && options.recolor_at.is_none();
        let config = HostConfig {
            title: "uno-rust hello".to_string(),
            width: width as u32,
            // The interactive run is 80 DIPs taller so the IME sample edit sits below the
            // pointer inspector (plan 05-16); deterministic runs keep the golden size.
            height: if interactive { height as u32 + 80 } else { height as u32 },
            max_frames: options.frames,
            capture_path: options.capture.as_ref().map(PathBuf::from),
            capture_at: options
                .recolor_at
                .zip(options.capture_before.as_ref())
                .map(|(frame, path)| (frame - 1, PathBuf::from(path))),
            gl: options.gl,
            // The frames that `--frames` and `--recolor-at` name must come. Any other run draws when
            // something changes. One with a number of frames leaves the focus to the person at the PC.
            continuous: options.frames.is_some() || options.recolor_at.is_some(),
            activate: options.frames.is_none(),
            ..HostConfig::default()
        };
        let failure = Rc::new(RefCell::new(None));
        let app_failure = failure.clone();
        let recolor_at = options.recolor_at;
        let run = run_with_input(
            platform(),
            move || {
                let host = ElementHost::new(&element_options)?;
                let (root, shared, owners) = scene::combined_scene();
                if interactive {
                    live::add_animated_gif(&root);
                    live::add_pointer_inspector(&root);
                    live::add_ime_sample(&root);
                }
                host.set_content(root.clone())?;
                Ok(App {
                    host,
                    root,
                    shared,
                    owners,
                    recolor_at,
                    failure: app_failure,
                })
            },
            frame,
            Some(app_input),
            config,
        );
        outcome(run, failure.take())
    }

    /// The result of the program: an error that the frame callback stored is the reason why the run
    /// failed, so both are shown.
    fn outcome(run: Result<(), String>, stored: Option<String>) -> Result<(), String> {
        match (run, stored) {
            (Err(run), Some(stored)) => Err(format!("{run}: {stored}")),
            (Ok(()), Some(stored)) => Err(stored),
            (run, None) => run,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::{App, ElementHost, ElementHostOptions, FrameInfo, frame, live, outcome, scene};
        use uno_meta::metadata_api::PropertyIndex;
        use uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR;

        /// The colour changes with the frame that is presented as number N, and only once.
        #[test]
        fn the_colour_changes_with_the_frame_and_not_with_the_call() {
            // Its dispatcher queue finishes the images of the scene.
            let _queue = uno_host_headless::HeadlessHost::new(1.0, 1.0, 1.0).expect("queue");
            let options = ElementHostOptions {
                committed_fonts: true,
                package_root: Some(uno_host_headless::default_package_root()),
            };
            let host = ElementHost::new(&options).expect("host");
            let (root, shared, owners) = scene::combined_scene();
            host.set_content(root.clone()).expect("content");
            let failure = Default::default();
            let mut app = App { host, root, shared, owners, recolor_at: Some(2), failure };
            let colour = |brush: &uno_props::DependencyObject| {
                format!("{:?}", brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)))
            };
            let changed = colour(&scene::solid(live::RECOLOR));
            // Frame 1 fails once in the render thread, and so does frame 2.
            for (number, expected) in [(1, false), (1, false), (2, true), (2, true), (3, true)] {
                let info = FrameInfo { frame: number, now_ns: 0, size_px: (320, 240), scale: 1.0 };
                assert!(frame(&mut app, info).is_some());
                assert_eq!(*app.failure.borrow(), None, "frame {number}");
                assert_eq!(colour(&app.shared) == changed, expected, "frame {number}");
            }
        }

        #[test]
        fn an_error_of_the_frame_callback_is_shown_also_when_the_run_failed() {
            let (run, stored) = (|| Err("no picture".to_string()), || Some("layout cycle".to_string()));
            assert_eq!(outcome(run(), stored()), Err("no picture: layout cycle".to_string()));
            assert_eq!(outcome(Ok(()), stored()), Err("layout cycle".to_string()));
            assert_eq!(outcome(run(), None), run());
            assert_eq!(outcome(Ok(()), None), Ok(()));
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let options = parse(args)?;
    if options.capture_before.is_some() && options.recolor_at.is_none() {
        return Err("--capture-before needs --recolor-at".to_string());
    }
    if options.headless {
        let out = options.out.as_deref().ok_or("--headless needs --out PATH")?;
        return run_headless(out, options.scale.unwrap_or(1.0));
    }
    #[cfg(any(windows, target_os = "macos", all(target_os = "linux", feature = "window")))]
    {
        window::run_window(&options)
    }
    #[cfg(not(any(windows, target_os = "macos", all(target_os = "linux", feature = "window"))))]
    {
        Err("this build of hello has no window code: build it with --features window, or use --headless --out PATH".to_string())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "size-canary")]
    {
        // Runtime-derived index through black_box keeps the whole table alive past LTO and linker GC.
        let table = std::hint::black_box(&CANARY);
        let i = std::hint::black_box(args.len()) % table.len();
        println!("canary {}", table[i]);
    }
    if let Err(error) = run(&args) {
        eprintln!("hello: {error}");
        std::process::exit(1);
    }
}

//! `catalog`: the control catalog (D-01..D-04). The NavigationView/Frame shell uses
//! the loader by default, or generated pages and Fluent builders with `compiled`.
//!
//! - `catalog --headless PATH [--scale S] [--page NAME] [--theme T] [--text-scale X]`: render one
//!   page through the headless host and write a PNG.
//! - `catalog [--page NAME] [--theme T] [--text-scale X] [--committed-fonts] [--gl]`
//!   `[--capture PATH] [--max-frames N]`: open a window, optionally
//!   capture the last frame to PNG and exit after N presented frames.
//!
//! `--theme light|dark|highcontrast` and `--text-scale 100|150|200` go through the same
//! `settings::apply` as the Settings page (D-04).
//!
//! On `wasm32-unknown-emscripten` the same binary is the browser entry (`browser.rs`): it shows the
//! same shell, pages and settings in the retained `uno-host-wasm` host and returns to the page.
//! The desktop CLI and file output stay desktop-only.

mod pages;
mod settings;
// `frame`/`current_page` are read by the tests (and browser diagnostics) only.
#[allow(dead_code)]
mod shell;

/// Command-line options.
#[cfg(not(target_os = "emscripten"))]
#[derive(Default)]
struct Options {
    headless: Option<String>,
    capture: Option<std::path::PathBuf>,
    max_frames: Option<u64>,
    scale: Option<f32>,
    page: Option<String>,
    settings: Option<settings::CatalogSettings>,
    committed_fonts: bool,
    gl: bool,
}

#[cfg(not(target_os = "emscripten"))]
fn parse(args: &[String]) -> Result<Options, String> {
    fn value<'a>(args: &mut impl Iterator<Item = &'a String>, flag: &str) -> Result<&'a String, String> {
        args.next().ok_or_else(|| format!("{flag} needs a value"))
    }
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => options.headless = Some(value(&mut args, arg)?.clone()),
            "--capture" => options.capture = Some(value(&mut args, arg)?.into()),
            "--max-frames" => {
                let text = value(&mut args, arg)?;
                let count = text
                    .parse::<std::num::NonZeroU64>()
                    .map_err(|_| format!("bad --max-frames value {text}"))?;
                options.max_frames = Some(count.get());
            }
            "--scale" => {
                let text = value(&mut args, arg)?;
                let scale: f32 = text.parse().map_err(|_| format!("bad --scale value {text}"))?;
                if !scale.is_finite() || scale <= 0.0 {
                    return Err(format!("bad --scale value {scale}"));
                }
                options.scale = Some(scale);
            }
            "--page" => {
                let name = value(&mut args, arg)?;
                if !pages::all_pages().any(|page| page == name) {
                    return Err(format!("unknown page {name}"));
                }
                options.page = Some(name.clone());
            }
            "--theme" => {
                let theme = value(&mut args, arg)?;
                let base = options.settings.unwrap_or(settings::CatalogSettings::DEFAULT);
                options.settings = Some(base.with_theme(theme).ok_or_else(|| format!("bad --theme value {theme}"))?);
            }
            "--text-scale" => {
                let scale = value(&mut args, arg)?;
                let base = options.settings.unwrap_or(settings::CatalogSettings::DEFAULT);
                options.settings =
                    Some(base.with_text_scale(scale).ok_or_else(|| format!("bad --text-scale value {scale}"))?);
            }
            "--committed-fonts" => options.committed_fonts = true,
            "--gl" => options.gl = true,
            other => return Err(format!("unknown flag {other}")),
        }
    }
    if options.headless.is_some() && (options.capture.is_some() || options.max_frames.is_some()) {
        return Err("--capture and --max-frames require window mode".to_string());
    }
    Ok(options)
}

/// The page the catalog opens on.
#[cfg(not(target_os = "emscripten"))]
fn first_page(options: &Options) -> &str {
    options.page.as_deref().unwrap_or(pages::FAMILIES[0])
}

/// Renders `options`' page headlessly and writes the PNG to `out`.
#[cfg(not(target_os = "emscripten"))]
fn run_headless(out: &str, options: &Options) -> Result<(), String> {
    let (width, height) = shell::WINDOW;
    let mut host = uno_host_headless::HeadlessHost::new(width, height, options.scale.unwrap_or(1.0))
        .map_err(|e| e.to_string())?;
    host.set_content(shell::startup()?).map_err(|e| e.to_string())?;
    shell::navigate(first_page(options))?;
    if let Some(chosen) = &options.settings {
        settings::apply(chosen);
    }
    host.run_until_idle().map_err(|e| e.to_string())?;
    host.write_png(out).map_err(|e| e.to_string())
}

#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
mod window {
    use uno_composition::FrameSnapshot;
    use uno_element::InputResult;
    use uno_host_winit::{ElementHost, ElementHostOptions, FrameInfo, HostConfig, InputEvent, run_with_input};

    use crate::{Options, shell};

    fn platform() -> &'static uno_host_winit::DesktopPlatform {
        #[cfg(windows)]
        { &uno_host_win32::PLATFORM }
        #[cfg(not(windows))]
        { &uno_host_winit::NO_WINDOW }
    }

    struct App {
        host: ElementHost,
    }

    fn frame(app: &mut App, info: FrameInfo) -> Option<FrameSnapshot> {
        match app.host.frame(info) {
            Ok(snapshot) => Some(snapshot),
            Err(error) => {
                eprintln!("catalog: {error}");
                None
            }
        }
    }

    fn input(app: &mut App, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        app.host.set_host_window(window);
        app.host.input(event)
    }

    pub fn run_window(options: &Options) -> Result<(), String> {
        let element_options = ElementHostOptions {
            committed_fonts: options.committed_fonts,
            package_root: Some(uno_host_headless::default_package_root()),
        };
        let (width, height) = shell::WINDOW;
        let config = HostConfig {
            title: "uno-rust catalog".to_string(),
            width: width as u32,
            height: height as u32,
            gl: options.gl,
            capture_path: options.capture.clone(),
            max_frames: options.max_frames,
            // A run with a frame limit has to reach it. Any other draws when something changes.
            continuous: options.max_frames.is_some(),
            // A run with a frame limit is for its result: it leaves the focus to the person at the PC.
            activate: options.max_frames.is_none(),
            ..HostConfig::default()
        };
        let page = crate::first_page(options).to_string();
        let chosen = options.settings;
        let result = run_with_input(
            platform(),
            move || {
                let host = ElementHost::new(&element_options)?;
                host.set_content(shell::startup()?)?;
                shell::navigate(&page)?;
                if let Some(chosen) = &chosen {
                    crate::settings::apply(chosen);
                }
                Ok(App { host })
            },
            frame,
            Some(input),
            config,
        );
        shell::shutdown();
        result
    }
}

#[cfg(not(target_os = "emscripten"))]
fn run(args: &[String]) -> Result<(), String> {
    let options = parse(args)?;
    if let Some(out) = &options.headless {
        return run_headless(out, &options);
    }
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    {
        window::run_window(&options)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Err("there is no window host for this system yet; use --headless PATH".to_string())
    }
}

#[cfg(not(target_os = "emscripten"))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = run(&args) {
        eprintln!("catalog: {error}");
        std::process::exit(1);
    }
}

#[cfg(target_os = "emscripten")]
mod browser;
// The frozen golden cases (10-05-2), rendered by diagnostic browser packages only.
#[cfg(all(target_os = "emscripten", feature = "browser-diagnostic"))]
mod capture;

#[cfg(target_os = "emscripten")]
fn main() {
    browser::main();
}

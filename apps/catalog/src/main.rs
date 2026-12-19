//! `catalog`: the control catalog (D-01..D-04). XAML family pages embedded from `pages/`, loaded
//! through the Phase 6 loader under the embedded Fluent theme, in a NavigationView/Frame shell.
//!
//! - `catalog --headless PATH [--scale S] [--page NAME] [--theme T] [--text-scale X]`: render one
//!   page through the headless host and write a PNG.
//! - `catalog [--page NAME] [--theme T] [--text-scale X] [--committed-fonts] [--gl]` (Windows):
//!   open the Win32 window.
//!
//! `--theme light|dark|highcontrast` and `--text-scale 100|150|200` go through the same
//! `settings::apply` as the Settings page (D-04).

mod pages;
mod settings;
// `frame`/`current_page` are read by the tests only.
#[allow(dead_code)]
mod shell;

/// Command-line options.
#[derive(Default)]
struct Options {
    headless: Option<String>,
    scale: Option<f32>,
    page: Option<String>,
    settings: Option<settings::CatalogSettings>,
    committed_fonts: bool,
    gl: bool,
}

fn parse(args: &[String]) -> Result<Options, String> {
    fn value<'a>(args: &mut impl Iterator<Item = &'a String>, flag: &str) -> Result<&'a String, String> {
        args.next().ok_or_else(|| format!("{flag} needs a value"))
    }
    let mut options = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--headless" => options.headless = Some(value(&mut args, arg)?.clone()),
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
    Ok(options)
}

/// The page the catalog opens on.
fn first_page(options: &Options) -> &str {
    options.page.as_deref().unwrap_or(pages::FAMILIES[0])
}

/// Renders `options`' page headlessly and writes the PNG to `out`.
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

#[cfg(windows)]
mod window {
    use uno_composition::FrameSnapshot;
    use uno_element::InputResult;
    use uno_host_win32::{ElementHost, ElementHostOptions, FrameInfo, HostConfig, InputEvent, run_with_input};

    use crate::{Options, shell};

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
            package_root: None,
        };
        let (width, height) = shell::WINDOW;
        let config = HostConfig {
            title: "uno-rust catalog".to_string(),
            width: width as u32,
            height: height as u32,
            gl: options.gl,
            // ponytail: redraws every presented frame, as apps/hello does; switch to dirty-driven
            // frame requests when the core reports render invalidation to the host.
            continuous: true,
            ..HostConfig::default()
        };
        let page = crate::first_page(options).to_string();
        let chosen = options.settings;
        run_with_input(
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
        )
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let options = parse(args)?;
    if let Some(out) = &options.headless {
        return run_headless(out, &options);
    }
    #[cfg(windows)]
    {
        window::run_window(&options)
    }
    #[cfg(not(windows))]
    {
        Err("the window host is Windows-only; use --headless PATH".to_string())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = run(&args) {
        eprintln!("catalog: {error}");
        std::process::exit(1);
    }
}

//! A Phase 7 stress page in a live Win32 window (SC3, D-10): the same
//! `uno_host_headless::stress_page::build_stress_page` tree the headless runner measures, mounted
//! through `ElementHost::set_content`. Scroll it with the mouse wheel for the visual check.
//!
//! Flags: `--layout items-stack-panel|repeater-stack|repeater-uniform-grid|repeater-flow`
//! (default `items-stack-panel`), `--items N` (default 100,000), `--frames N` (exit after N
//! presented frames, for a bounded smoke run).

#[cfg(windows)]
mod app {
    use uno_composition::FrameSnapshot;
    use uno_element::InputResult;
    use uno_host_headless::stress_page::{StressLayout, StressPage, build_stress_page};
    use uno_host_win32::{ElementHost, ElementHostOptions, FrameInfo, HostConfig, InputEvent, run_with_input};

    struct App {
        host: ElementHost,
        // Keeps the page's handles alive with the window.
        _page: StressPage,
    }

    fn frame(app: &mut App, info: FrameInfo) -> Option<FrameSnapshot> {
        match app.host.frame(info) {
            Ok(snapshot) => Some(snapshot),
            Err(error) => {
                eprintln!("frame: {error}");
                None
            }
        }
    }

    fn input(app: &mut App, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        app.host.set_host_window(window);
        app.host.input(event)
    }

    pub fn main() -> Result<(), String> {
        let mut layout = StressLayout::ItemsStackPanel;
        let mut items = 100_000;
        let mut config = HostConfig {
            title: "uno-host-win32 stress page".to_string(),
            ..HostConfig::default()
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--layout" => {
                    let value = args.next().ok_or("--layout needs a name")?;
                    layout = StressLayout::from_name(&value).ok_or_else(|| format!("unknown layout {value}"))?;
                }
                "--items" => {
                    let value = args.next().ok_or("--items needs a count")?;
                    items = value.parse().map_err(|_| format!("bad --items value {value}"))?;
                }
                "--frames" => {
                    let value = args.next().ok_or("--frames needs a count")?;
                    config.max_frames = Some(value.parse().map_err(|_| format!("bad --frames value {value}"))?);
                    // A bounded run presents frames without waiting for input.
                    config.continuous = true;
                }
                other => return Err(format!("unknown flag {other}")),
            }
        }
        config.title = format!("uno-host-win32 stress page: {} ({items} items)", layout.name());
        run_with_input(
            move || {
                let host = ElementHost::new(&ElementHostOptions::default())?;
                let page = build_stress_page(layout, items);
                host.set_content(page.root.clone())?;
                Ok(App { host, _page: page })
            },
            frame,
            Some(input),
            config,
        )
    }
}

#[cfg(windows)]
fn main() {
    if let Err(error) = app::main() {
        eprintln!("stress_page: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("stress_page: uno-host-win32 is a Windows host");
    std::process::exit(1);
}

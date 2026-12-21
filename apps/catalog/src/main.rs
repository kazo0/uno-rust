//! `catalog`: the control catalog (D-01..D-04). The NavigationView/Frame shell uses
//! the loader by default, or generated pages and Fluent builders with `compiled`.
//!
//! - `catalog --headless PATH [--scale S] [--page NAME] [--theme T] [--text-scale X]`: render one
//!   page through the headless host and write a PNG.
//! - `catalog [--page NAME] [--theme T] [--text-scale X] [--committed-fonts] [--gl]`
//!   `[--capture PATH] [--max-frames N]` (Windows): open the Win32 window, optionally
//!   capture the last frame to PNG and exit after N presented frames.
//!
//! `--theme light|dark|highcontrast` and `--text-scale 100|150|200` go through the same
//! `settings::apply` as the Settings page (D-04).
//!
//! On `wasm32-unknown-emscripten` the same binary is the browser entry (module `web`): it builds the
//! retained `uno-host-wasm` host and returns to the page. The desktop CLI, file output and the
//! settings/shell modules stay desktop-only until their shared browser path (10-05).

#[cfg(not(target_os = "emscripten"))]
mod pages;
#[cfg(not(target_os = "emscripten"))]
mod settings;
// `frame`/`current_page` are read by the tests only.
#[cfg(not(target_os = "emscripten"))]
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

#[cfg(not(target_os = "emscripten"))]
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

#[cfg(not(target_os = "emscripten"))]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = run(&args) {
        eprintln!("catalog: {error}");
        std::process::exit(1);
    }
}

/// The browser entry (ADR 0002 path A): installs the bundled font, creates the retained
/// `uno-host-wasm` host over the statically linked Skia, sets a text and image scene and returns
/// to the page with the runtime alive. The page drives frames and wakes through the exported
/// contract v1 (`apps/catalog/web/index.html`).
#[cfg(target_os = "emscripten")]
mod web {
    use std::rc::Rc;

    use uno_base::Strong;
    use uno_element::{Canvas, FontFamily, Image, Panel, TextBlock, UIElementCollection};
    use uno_host_wasm::{BrowserHost, browser};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{
        PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
        PROP_IMAGE_SOURCE, PROP_PANEL_BACKGROUND, PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_FONTFAMILY,
        PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND,
    };
    use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
    use uno_types::Color;

    /// The bundled face (SIL OFL 1.1; the package's NOTICES.txt carries the license).
    const OPEN_SANS: &[u8] = include_bytes!("../../../spikes/s01-skia-capi/assets/OpenSans-Regular.ttf");
    /// A package image (`ms-appx:///Assets/Formats/uno-overalls.jpg`), decoded by the linked Skia.
    #[cfg_attr(feature = "browser-diagnostic", allow(dead_code))]
    const OVERALLS_JPG: &[u8] = include_bytes!("../../../tests/assets/package/Assets/Formats/uno-overalls.jpg");
    /// Set by `tools/wasm/build.ps1`; the runner pairs it with the package manifest.
    const BUILD_ID: &str = match option_env!("UNO_WASM_BUILD_ID") {
        Some(id) => id,
        None => "unset",
    };
    /// The catalog window in DIPs (the desktop shell's `WINDOW`).
    const WINDOW: (f64, f64) = (1024.0, 720.0);

    fn set(element: &DependencyObject, property: u32, value: Value) -> Result<(), String> {
        element.set_value(PropertyIndex(property), value).map_err(|e| format!("{e:?}"))
    }

    fn solid(argb: u32) -> Result<Strong<DependencyObject>, String> {
        let brush = SolidColorBrush::create();
        let color = Color { a: (argb >> 24) as u8, r: (argb >> 16) as u8, g: (argb >> 8) as u8, b: argb as u8 };
        set(&brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color)))?;
        Ok(brush)
    }

    fn place(canvas: &Strong<DependencyObject>, element: &Strong<DependencyObject>, left: f64, top: f64) -> Result<(), String> {
        set(element, PROP_CANVAS_LEFT, Value::F64(left))?;
        set(element, PROP_CANVAS_TOP, Value::F64(top))?;
        let children = Panel::children(canvas).ok_or("the canvas has no children collection")?;
        UIElementCollection::append(&children, Value::Object(element.clone())).map(|_| ()).map_err(|e| format!("{e:?}"))
    }

    fn text(content: &str, size: f64, argb: u32) -> Result<Strong<DependencyObject>, String> {
        let block = TextBlock::create();
        TextBlock::set_text(&block, Value::Str(Rc::from(content))).map_err(|e| format!("{e:?}"))?;
        set(&block, PROP_TEXTBLOCK_FONTFAMILY, Value::Object(FontFamily::create("Open Sans")))?;
        set(&block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(size))?;
        set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(argb)?))?;
        Ok(block)
    }

    /// The startup scene: a heading, a caption and the package JPEG on white.
    #[cfg_attr(feature = "browser-diagnostic", allow(dead_code))]
    fn scene() -> Result<Strong<DependencyObject>, String> {
        let canvas = Canvas::create();
        set(&canvas, PROP_PANEL_BACKGROUND, Value::Object(solid(0xFFFF_FFFF)?))?;
        place(&canvas, &text("Uno Platform catalog", 36.0, 0xFF1A_1A1A)?, 32.0, 24.0)?;
        place(&canvas, &text("Rust core, static Skia, WebAssembly", 18.0, 0xFF51_2BD4)?, 32.0, 80.0)?;
        let source = uno_imaging::BitmapImage::create();
        uno_imaging::BitmapImage::set_source(&source, OVERALLS_JPG);
        let image = Image::create();
        set(&image, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(400.0))?;
        set(&image, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(300.0))?;
        set(&image, PROP_IMAGE_SOURCE, Value::Object(source))?;
        place(&canvas, &image, 32.0, 128.0)?;
        Ok(canvas)
    }

    /// Diagnostic packages only: asymmetric quadrants for orientation checks, a 50% white square
    /// for alpha, text, the pump probe's indicator (10-03) and a white marker whose position is
    /// the test state (10-02 surface).
    #[cfg(feature = "browser-diagnostic")]
    fn diagnostic_scene() -> Result<Strong<DependencyObject>, String> {
        let canvas = Canvas::create();
        set(&canvas, PROP_PANEL_BACKGROUND, Value::Object(solid(0xFF00_00FF)?))?;
        for (left, top, size, argb) in [
            (0.0, 0.0, (512.0, 360.0), 0xFFFF_0000),
            (512.0, 360.0, (512.0, 360.0), 0xFF00_FF00),
            (800.0, 120.0, (96.0, 96.0), 0x80FF_FFFF),
        ] {
            let block = Canvas::create();
            set(&block, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(size.0))?;
            set(&block, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(size.1))?;
            set(&block, PROP_PANEL_BACKGROUND, Value::Object(solid(argb)?))?;
            place(&canvas, &block, left, top)?;
        }
        place(&canvas, &text("diagnostic", 24.0, 0xFFFF_FFFF)?, 540.0, 24.0)?;
        let indicator = Canvas::create();
        set(&indicator, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(48.0))?;
        place(&canvas, &indicator, 540.0, 80.0)?;
        probe::set_indicator(indicator)?;
        let marker = Canvas::create();
        set(&marker, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(diag::MARKER_SIZE))?;
        set(&marker, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(diag::MARKER_SIZE))?;
        set(&marker, PROP_PANEL_BACKGROUND, Value::Object(solid(0xFFFF_FFFF)?))?;
        place(&canvas, &marker, diag::marker_left(0), diag::MARKER_TOP)?;
        diag::MARKER.with(|slot| *slot.borrow_mut() = Some(marker));
        controls::install(&canvas)?;
        Ok(canvas)
    }

    /// Diagnostic packages only (10-04): real Fluent controls in the green quadrant, clear of the
    /// surface probes, for the `input-fonts` scenario. Exports report control outcomes, never
    /// text payloads to a log.
    #[cfg(feature = "browser-diagnostic")]
    mod controls {
        use std::cell::{Cell, RefCell};
        use std::ffi::c_void;

        use uno_base::Strong;
        use uno_element::{EventIndex, FocusManager, FrameworkElement, RoutedEventArgs, UIElement};
        use uno_host_wasm::browser::with_host;
        use uno_meta::metadata_api::PropertyIndex;
        use uno_meta::tables::{EVENT_BUTTONBASE_CLICK, PROP_SCROLLVIEWER_VERTICALOFFSET};
        use uno_props::{DependencyObject, Value};
        use uno_styling::{Application, ResourceDictionary};
        use uno_xaml::XamlReader;

        /// Control rectangles in window DIPs (`tools/wasm/scenarios/input-fonts.mjs` uses the same).
        const CONTROLS: &str = r##"<Canvas xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
                xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Width="1024" Height="720">
            <Button x:Name="DiagButton" Canvas.Left="560" Canvas.Top="380" Width="160" Height="40" Content="Press"/>
            <TextBox x:Name="DiagText" Canvas.Left="560" Canvas.Top="440" Width="300" Height="36"/>
            <ScrollViewer x:Name="DiagScroll" Canvas.Left="560" Canvas.Top="500" Width="300" Height="150">
                <Border Width="280" Height="900" Background="#FF404040"/>
            </ScrollViewer>
        </Canvas>"##;
        /// Focus ids `uno_diag_focus` reports, in tab order.
        const NAMES: [&str; 3] = ["DiagButton", "DiagText", "DiagScroll"];

        thread_local! {
            static ROOT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
            static CLICKS: Cell<u32> = const { Cell::new(0) };
        }

        extern "C" fn on_click(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
            CLICKS.with(|c| c.set(c.get() + 1));
        }

        /// Installs the Fluent theme once and adds the controls to `canvas`.
        pub fn install(canvas: &Strong<DependencyObject>) -> Result<(), String> {
            let dictionary = uno_theme_fluent::install().map_err(|e| format!("Fluent theme: {e}"))?;
            ResourceDictionary::merge(&Application::resources(), &dictionary).map_err(|e| format!("merge Fluent: {e:?}"))?;
            let controls = XamlReader::load(CONTROLS, None).map_err(|e| format!("controls: {e}"))?;
            let button = FrameworkElement::find_name(&controls, "DiagButton").ok_or("no DiagButton")?;
            UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), on_click, std::ptr::null_mut(), None, false);
            super::place(canvas, &controls, 0.0, 0.0)?;
            ROOT.with(|root| *root.borrow_mut() = Some(controls));
            Ok(())
        }

        fn named(name: &str) -> Option<Strong<DependencyObject>> {
            ROOT.with(|root| root.borrow().as_ref().and_then(|root| FrameworkElement::find_name(root, name)))
        }

        /// Click count of `DiagButton`.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_clicks() -> u32 {
            CLICKS.with(Cell::get)
        }

        /// The focused control: 1 DiagButton, 2 DiagText, 3 DiagScroll, 0 none, -1 another element.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_focus() -> i32 {
            let focused = with_host(|host| FocusManager::get_focused_element(&host.content_root().xaml_root())).flatten();
            let Some(focused) = focused else { return 0 };
            NAMES
                .iter()
                .position(|name| named(name).is_some_and(|control| control.ptr_eq(&focused)))
                .map_or(-1, |index| index as i32 + 1)
        }

        fn text() -> String {
            named("DiagText").map(|text| uno_element::text_editing::text_box::TextBox::text(&text)).unwrap_or_default()
        }

        /// `DiagText.Text` length in UTF-16 code units.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_text_len() -> u32 {
            text().encode_utf16().count() as u32
        }

        /// FNV-1a over `DiagText.Text`'s UTF-16 code units, so the runner compares values
        /// without the text crossing into logs.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_text_hash() -> u32 {
            text().encode_utf16().fold(0x811C_9DC5_u32, |hash, unit| (hash ^ u32::from(unit)).wrapping_mul(0x0100_0193))
        }

        /// `DiagText` selection: start * 65536 + length (both small in the scenario).
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_selection() -> u32 {
            use uno_element::text_editing::text_box::TextBox;
            named("DiagText").map_or(0, |text| {
                (TextBox::selection_start(&text).max(0) as u32) << 16 | TextBox::selection_length(&text).max(0) as u32
            })
        }

        /// `DiagScroll.VerticalOffset` in DIPs.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_scroll() -> f64 {
            match named("DiagScroll").map(|s| s.get_value(PropertyIndex(PROP_SCROLLVIEWER_VERTICALOFFSET))) {
                Some(Value::F64(offset)) => offset,
                _ => -1.0,
            }
        }
    }

    /// Diagnostic packages only (never public, 10-VALIDATION item 3): scripted posts and timers
    /// for the `pump` browser scenario. Work and tick callbacks record their id; the page takes
    /// the ids after each module call to rebuild which browser turn ran what. Ids travel as the
    /// callback `ctx` value and are never dereferenced.
    #[cfg(feature = "browser-diagnostic")]
    mod probe {
        use std::cell::RefCell;
        use std::collections::{HashMap, VecDeque};
        use std::ffi::c_void;

        use uno_base::Strong;
        use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority, DispatcherQueueTimer};
        use uno_meta::tables::{PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND};
        use uno_props::{DependencyObject, Value};

        use super::{set, solid};

        /// Largest burst one call may post.
        const MAX_BURST: u32 = 1024;
        /// Longest probe timer interval.
        const MAX_INTERVAL_MS: f64 = 60_000.0;
        /// Largest id, so ids cross to JS as positive `i32`.
        const MAX_ID: u32 = i32::MAX as u32;

        #[derive(Default)]
        struct Probe {
            /// Ids in execution order, taken one at a time by `uno_probe_take`.
            ran: VecDeque<u32>,
            /// `(parent, child)`: when `parent` runs it posts `child`; `child` toggles the indicator.
            nested: Option<(u32, u32)>,
            /// Running probe timers and whether they repeat.
            timers: HashMap<u32, (DispatcherQueueTimer, bool)>,
            indicator: Option<Strong<DependencyObject>>,
            toggled: bool,
        }

        thread_local! {
            static PROBE: RefCell<Probe> = RefCell::new(Probe::default());
        }

        pub(super) fn set_indicator(indicator: Strong<DependencyObject>) -> Result<(), String> {
            PROBE.with(|p| p.borrow_mut().indicator = Some(indicator));
            toggle()
        }

        /// Flips the indicator's width and colour: a layout change, so the drain reports dirty.
        fn toggle() -> Result<(), String> {
            let (indicator, on) = PROBE.with(|p| {
                let mut p = p.borrow_mut();
                p.toggled = !p.toggled;
                (p.indicator.clone(), p.toggled)
            });
            let Some(indicator) = indicator else { return Ok(()) };
            let (width, argb) = if on { (64.0, 0xFFFF_FF00) } else { (256.0, 0xFF00_FFFF) };
            set(&indicator, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width))?;
            set(&indicator, PROP_PANEL_BACKGROUND, Value::Object(solid(argb)?))
        }

        fn post(id: u32) -> bool {
            DispatcherQueue::get_for_current_thread()
                .is_some_and(|queue| queue.try_enqueue(DispatcherQueuePriority::Normal, work, id as usize as *mut c_void))
        }

        extern "C" fn work(ctx: *mut c_void) {
            let id = ctx as usize as u32;
            let (child, toggles) = PROBE.with(|p| {
                let mut p = p.borrow_mut();
                p.ran.push_back(id);
                let child = p.nested.filter(|(parent, _)| *parent == id).map(|(_, child)| child);
                (child, p.nested.is_some_and(|(_, child)| child == id))
            });
            if let Some(child) = child
                && !post(child)
            {
                eprintln!("catalog probe: nested post {child} refused");
            }
            if toggles && let Err(error) = toggle() {
                eprintln!("catalog probe: {error}");
            }
        }

        extern "C" fn tick(ctx: *mut c_void) {
            let id = ctx as usize as u32;
            // A one-shot timer is dropped (and so removed from the dispatcher) after its tick.
            let finished = PROBE.with(|p| {
                let mut p = p.borrow_mut();
                p.ran.push_back(id);
                if p.timers.get(&id).is_some_and(|(_, repeat)| !repeat) { p.timers.remove(&id) } else { None }
            });
            drop(finished);
        }

        /// Posts `count` work items with ids `first..first + count`. When `nested` is nonzero the
        /// first item posts `nested` from its callback and `nested` toggles the indicator.
        /// `0`, or `-1` for an invalid range or a refused post.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_probe_post(first: u32, count: u32, nested: u32) -> i32 {
            if first == 0 || nested > MAX_ID || count == 0 || count > MAX_BURST || first > MAX_ID - count {
                return -1;
            }
            PROBE.with(|p| p.borrow_mut().nested = (nested != 0).then_some((first, nested)));
            if (first..first + count).all(post) { 0 } else { -1 }
        }

        /// Starts timer `id` with `interval_ms`, repeating when `repeat` is nonzero. The interval
        /// counts from the dispatcher's last pump time. `0`, or `-1` on invalid input.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_probe_timer(id: u32, interval_ms: f64, repeat: u32) -> i32 {
            if id == 0 || id > MAX_ID || !interval_ms.is_finite() || interval_ms <= 0.0 || interval_ms > MAX_INTERVAL_MS {
                return -1;
            }
            let timer = DispatcherQueueTimer::new();
            // 100-ns TimeSpan ticks; the range check above keeps the product in i64.
            let started = timer.set_interval((interval_ms * 10_000.0).round() as i64).and_then(|()| {
                timer.add_tick(tick, id as usize as *mut c_void);
                timer.start()
            });
            if started.is_err() {
                return -1;
            }
            let previous = PROBE.with(|p| p.borrow_mut().timers.insert(id, (timer, repeat != 0)));
            drop(previous);
            0
        }

        /// Stops and drops timer `id`. `0`, or `-1` when no such timer runs.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_probe_stop(id: u32) -> i32 {
            match PROBE.with(|p| p.borrow_mut().timers.remove(&id)) {
                Some(_) => 0,
                None => -1,
            }
        }

        /// The next executed id in order, or `-1` when none is left.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_probe_take() -> i32 {
            // Ids are at most `MAX_ID`, so they fit.
            PROBE.with(|p| p.borrow_mut().ran.pop_front()).map_or(-1, |id| id as i32)
        }
    }

    /// The diagnostic test state: a counter the runner sets and reads back, rendered as the
    /// marker's position (`left = 32 + 8 * (state % 50)` DIPs at `top = 560`).
    #[cfg(feature = "browser-diagnostic")]
    mod diag {
        use std::cell::{Cell, RefCell};

        use uno_base::Strong;
        use uno_meta::tables::PROP_CANVAS_LEFT;
        use uno_props::{DependencyObject, Value};

        pub const MARKER_SIZE: f64 = 48.0;
        pub const MARKER_TOP: f64 = 560.0;

        thread_local! {
            pub static MARKER: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
            static STATE: Cell<u32> = const { Cell::new(0) };
        }

        pub fn marker_left(state: u32) -> f64 {
            32.0 + 8.0 * f64::from(state % 50)
        }

        /// Moves the marker to `state`; `0` on success, `-1` without a marker.
        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_set_state(state: u32) -> i32 {
            MARKER.with(|slot| match slot.borrow().as_ref() {
                Some(marker) => match super::set(marker, PROP_CANVAS_LEFT, Value::F64(marker_left(state))) {
                    Ok(()) => {
                        STATE.with(|s| s.set(state));
                        0
                    }
                    Err(_) => -1,
                },
                None => -1,
            })
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn uno_diag_state() -> u32 {
            STATE.with(Cell::get)
        }
    }

    /// `--scale S` from `Module.arguments` (the page passes devicePixelRatio).
    fn scale(args: &[String]) -> Result<f64, String> {
        match args {
            [] => Ok(1.0),
            [flag, value] if flag == "--scale" => {
                value.parse::<f64>().ok().filter(|s| s.is_finite() && *s > 0.0).ok_or_else(|| format!("bad --scale value {value}"))
            }
            other => Err(format!("unexpected arguments {other:?}")),
        }
    }

    fn start(args: &[String]) -> Result<(), String> {
        let scale = scale(args)?;
        uno_host_wasm::install_fonts(vec![OPEN_SANS.to_vec()]).map_err(|e| e.to_string())?;
        // The host installs the image decoder, so it exists before the scene sets its source.
        let mut host = BrowserHost::new(WINDOW.0, WINDOW.1, scale).map_err(|e| e.to_string())?;
        #[cfg(feature = "browser-diagnostic")]
        let content = diagnostic_scene()?;
        #[cfg(not(feature = "browser-diagnostic"))]
        let content = scene()?;
        host.set_content(content).map_err(|e| e.to_string())?;
        browser::retain(host);
        Ok(())
    }

    pub fn main() {
        println!("UNO_BUILD {BUILD_ID}");
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let Err(error) = start(&args) {
            eprintln!("catalog: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(target_os = "emscripten")]
fn main() {
    web::main();
}

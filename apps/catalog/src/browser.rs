//! The browser entry (ADR 0002 path A, 10-05): verifies and installs the committed package fonts,
//! creates the retained `uno-host-wasm` host over the statically linked Skia, sets the same Fluent
//! catalog shell the Desktop hosts show (`shell::startup`, then `shell::navigate(FIRST_PAGE)`)
//! and returns to the page with the runtime alive. The page drives frames, wakes and input
//! through the exported contract (`apps/catalog/web/index.html`). After `uno_teardown` it starts the
//! same app again with `uno_start`.
//!
//! Diagnostic packages (`browser-diagnostic`, never public) also accept:
//! - `--scene shell` — the same shell plus the `uno_shell_*` identity exports the `catalog live`
//!   scenario reads (otherwise the earlier diagnostic scene of the surface, pump and input-fonts
//!   scenarios);
//! - `--case <stem> --backend raster|webgl` — one frozen golden case (`capture.rs`) rendered on the
//!   case fake clock into a separate capture buffer (`uno_case_*`); `--case list` prints the keys.

use std::cell::RefCell;

use uno_host_wasm::{BrowserHost, page};

use crate::{pages, shell};
#[cfg(feature = "browser-diagnostic")]
use helpers::{place, set, solid, text};

/// Set by `tools/wasm/build.ps1`; the runner pairs it with the package manifest.
const BUILD_ID: &str = match option_env!("UNO_WASM_BUILD_ID") {
    Some(id) => id,
    None => "unset",
};

/// The page the shell opens on: a phone that gets the page "Touch" has no command line to ask for it.
const FIRST_PAGE: &str =
    if cfg!(all(feature = "touch-page", not(feature = "compiled"))) { "Touch" } else { pages::FAMILIES[0] };

thread_local! {
    /// What `main` was asked to show, for the starts after it.
    static MODE: RefCell<Option<Mode>> = const { RefCell::new(None) };
}

/// What the module shows.
#[derive(Clone, Debug, PartialEq)]
enum Mode {
    /// The production Fluent shell (the only Release mode).
    Shell,
    /// Diagnostic packages: the earlier test scene (surface, pump and input-fonts scenarios).
    #[cfg(feature = "browser-diagnostic")]
    Diagnostic,
    /// Diagnostic packages: one frozen golden case (or `list`) on raster or WebGL2 (`true`).
    #[cfg(feature = "browser-diagnostic")]
    Case(String, bool),
}

struct Args {
    scale: f64,
    mode: Mode,
}

/// `--scale S` from `Module.arguments` (the page passes devicePixelRatio); diagnostic packages
/// also take `--scene` and `--case`/`--backend`. Anything else is refused.
fn parse(args: &[String]) -> Result<Args, String> {
    #[cfg(feature = "browser-diagnostic")]
    let mut parsed = Args { scale: 1.0, mode: Mode::Diagnostic };
    #[cfg(not(feature = "browser-diagnostic"))]
    let mut parsed = Args { scale: 1.0, mode: Mode::Shell };
    #[cfg(feature = "browser-diagnostic")]
    let (mut case, mut backend) = (None::<String>, None::<bool>);
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--scale" => {
                parsed.scale = value
                    .parse::<f64>()
                    .ok()
                    .filter(|s| s.is_finite() && *s > 0.0)
                    .ok_or_else(|| format!("bad --scale value {value}"))?;
            }
            #[cfg(feature = "browser-diagnostic")]
            "--scene" => {
                parsed.mode = match value.as_str() {
                    "shell" => Mode::Shell,
                    "diagnostic" => Mode::Diagnostic,
                    other => return Err(format!("bad --scene value {other}")),
                }
            }
            #[cfg(feature = "browser-diagnostic")]
            "--case" => {
                // Exact matrix keys (or `list`) only: never a path.
                if value != "list" && crate::capture::find(value).is_none() {
                    return Err(format!("unknown case {value}"));
                }
                case = Some(value.clone());
            }
            #[cfg(feature = "browser-diagnostic")]
            "--backend" => {
                backend = Some(match value.as_str() {
                    "raster" => false,
                    "webgl" => true,
                    other => return Err(format!("bad --backend value {other}")),
                })
            }
            other => return Err(format!("unexpected argument {other}")),
        }
    }
    #[cfg(feature = "browser-diagnostic")]
    match (case, backend) {
        (Some(case), Some(gl)) => parsed.mode = Mode::Case(case, gl),
        (Some(case), None) if case == "list" => parsed.mode = Mode::Case(case, false),
        (None, None) => {}
        _ => return Err("--case and --backend go together".to_string()),
    }
    Ok(parsed)
}

/// Ends the app that runs, if any, and starts the one of `mode` at `scale`.
fn start(mode: &Mode, scale: f64) -> Result<(), String> {
    page::retain(
        || {
            // The host installs the image decoder and services before any content exists. It refuses a
            // bad scale before it makes anything.
            let mut host = BrowserHost::new(shell::WINDOW.0.into(), shell::WINDOW.1.into(), scale).map_err(|e| e.to_string())?;
            match show(&mut host, mode, scale) {
                Ok(()) => Ok(host),
                Err(error) => {
                    host.end();
                    ended();
                    Err(error)
                }
            }
        },
        ended,
    )
}

fn show(host: &mut BrowserHost, mode: &Mode, scale: f64) -> Result<(), String> {
    match mode {
        Mode::Shell => {
            host.set_content(shell::startup()?).map_err(|e| e.to_string())?;
            shell::navigate(FIRST_PAGE)
        }
        #[cfg(feature = "browser-diagnostic")]
        Mode::Diagnostic => host.set_content(diagnostic::scene()?).map_err(|e| e.to_string()),
        #[cfg(feature = "browser-diagnostic")]
        Mode::Case(key, gl) => cases::run(host, key, *gl, scale),
    }
}

/// Lets go of what the app itself keeps, after its end.
fn ended() {
    shell::shutdown();
    #[cfg(feature = "browser-diagnostic")]
    {
        drop(diag::MARKER.take());
        controls::shutdown();
        probe::shutdown();
        animation::shutdown();
    }
}

/// Starts the app again after `uno_teardown`, at the display scale of now. `0` when the module has a
/// host after the call, else `-1`, with the reason on the console.
#[unsafe(no_mangle)]
pub extern "C" fn uno_start(scale: f64) -> i32 {
    if page::with_host(|_| ()).is_some() {
        return 0;
    }
    let mode = MODE.with_borrow(Clone::clone).ok_or_else(|| "the first start failed".to_string());
    match mode.and_then(|mode| start(&mode, scale)) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("catalog: {error}");
            -1
        }
    }
}

/// The first start. The fonts and the package stay for all later ones.
fn first_start(args: &[String]) -> Result<(), String> {
    let args = parse(args)?;
    // The committed Desktop font set and package (10-04-3), verified before the first layout;
    // a missing or corrupt face stops startup here.
    uno_host_wasm::assets::install_from_fs(uno_host_wasm::assets::PACKAGE_ROOT).map_err(|e| e.to_string())?;
    start(&args.mode, args.scale)?;
    MODE.set(Some(args.mode));
    Ok(())
}

pub fn main() {
    println!("UNO_BUILD {BUILD_ID}");
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(error) = first_start(&args) {
        eprintln!("catalog: {error}");
        std::process::exit(1);
    }
}

/// Diagnostic packages only (`--scene shell`): identities the `catalog live` scenario checks after
/// real input. Points are window DIPs; ids 0..9 are the family menu items, 10 the settings item,
/// 11..16 the Settings page's radio buttons and 17 the TextInput page's empty TextBox.
#[cfg(feature = "browser-diagnostic")]
mod shell_probe {
    use uno_base::Strong;
    use uno_element::navigation::NavigationView;
    use uno_element::text_editing::text_box::TextBox;
    use uno_element::{FocusManager, FrameworkElement, ItemCollection};
    use uno_host_wasm::page::with_host;
    use uno_props::{DependencyObject, Value};
    use crate::{capture, pages, settings, shell};

    const NAMED: [&str; 7] = ["ThemeLight", "ThemeDark", "ThemeHighContrast", "TextScale100", "TextScale150", "TextScale200", "TextEmpty"];

    fn nav() -> Option<Strong<DependencyObject>> {
        with_host(|host| host.content_root().root_visual()).flatten()
    }

    fn item(nav: &DependencyObject, id: u32) -> Option<Strong<DependencyObject>> {
        let value = if id == 10 {
            NavigationView::settings_item(nav)
        } else {
            let items = NavigationView::menu_items(nav)?;
            ItemCollection::get_at(&items, id).ok()?
        };
        match value {
            Value::Object(item) => Some(item),
            _ => None,
        }
    }

    fn target(id: u32) -> Option<Strong<DependencyObject>> {
        match id {
            0..=10 => {
                let nav = nav()?;
                item(&nav, id)
            }
            11..=17 => {
                let page = shell::current_page()?;
                FrameworkElement::find_name(&page, NAMED[(id - 11) as usize])
            }
            _ => None,
        }
    }

    /// Target `id`'s centre, `axis` 0 = x, 1 = y, in window DIPs; `-1` when it does not exist.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_shell_point(id: u32, axis: u32) -> f64 {
        match (target(id).map(|element| capture::centre(&element)), axis) {
            (Some((x, _)), 0) => x,
            (Some((_, y)), 1) => y,
            _ => -1.0,
        }
    }

    /// The registry index of the page the shell's frame shows, matched by its registered type
    /// (`pages::page_type`); `-1` without a page, `-2` for an unregistered type.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_shell_page() -> i32 {
        let Some(page) = shell::current_page() else { return -1 };
        pages::all_pages()
            .position(|name| pages::page_type(name) == Some(page.type_index()))
            .map_or(-2, |index| index as i32)
    }

    /// The NavigationView's selected item as a target id (0..10); `-1` none, `-2` another item.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_shell_selected() -> i32 {
        let Some(nav) = nav() else { return -1 };
        let Value::Object(selected) = NavigationView::selected_item(&nav) else { return -1 };
        (0..=10).find(|&id| item(&nav, id).is_some_and(|i| i.ptr_eq(&selected))).map_or(-2, |id| id as i32)
    }

    /// The applied settings: theme (0 light, 1 dark, 2 high contrast) * 10 + text-scale index.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_shell_settings() -> i32 {
        let current = settings::current();
        let theme = match (current.base_theme, current.high_contrast) {
            (_, true) => 2,
            (uno_props::Theme::Dark, false) => 1,
            _ => 0,
        };
        let scale = settings::TEXT_SCALES.iter().position(|&s| s == current.text_scale).map_or(9, |i| i as i32);
        theme * 10 + scale
    }

    /// The focused element's identity (`0` none): equal values mean focus stayed on one element.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_shell_focus() -> u32 {
        with_host(|host| FocusManager::get_focused_element(&host.content_root().xaml_root()))
            .flatten()
            .map_or(0, |focused| &*focused as *const DependencyObject as usize as u32)
    }

    /// The TextInput page's `TextEmpty` length in UTF-16 units; `-1` off that page.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_shell_text_len() -> i32 {
        target(17).map_or(-1, |text| TextBox::text(&text).encode_utf16().count() as i32)
    }
}

/// Diagnostic packages only (10-05-2): one frozen golden case on the case fake clock, the same
/// driver and steps as the Desktop golden test (`capture::run_case`), presented on the requested
/// backend. The last frame's straight RGBA is copied into a capture buffer before anything else
/// runs; the page's live frames that follow never touch it.
#[cfg(feature = "browser-diagnostic")]
mod cases {
    use std::cell::{Cell, RefCell};

    use uno_host_wasm::{Backend, BrowserHost};

    use crate::capture;

    struct Capture {
        backend: Backend,
        width: u32,
        height: u32,
        pixels: Vec<u8>,
    }

    thread_local! {
        static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
        /// 0 not run, 1 captured, 2 keys listed, -1 failed.
        static STATUS: Cell<i32> = const { Cell::new(0) };
    }

    pub fn run(host: &mut BrowserHost, key: &str, gl: bool, scale: f64) -> Result<(), String> {
        let result = capture_case(host, key, gl, scale);
        STATUS.with(|s| s.set(match (&result, key) {
            (Err(_), _) => -1,
            (Ok(()), "list") => 2,
            (Ok(()), _) => 1,
        }));
        result
    }

    fn capture_case(host: &mut BrowserHost, key: &str, gl: bool, scale: f64) -> Result<(), String> {
        if key == "list" {
            let keys: Vec<String> = capture::matrix().iter().map(capture::Case::stem).collect();
            println!("UNO_CASE_KEYS {}", keys.join(","));
            return Ok(());
        }
        let case = capture::find(key).ok_or_else(|| format!("unknown case {key}"))?;
        if (f64::from(case.scale) / 100.0 - scale).abs() > f64::EPSILON {
            return Err(format!("case {key} needs scale {} (page DPR is {scale})", f64::from(case.scale) / 100.0));
        }
        if gl {
            // Read every WebGL frame back before the buffer is discarded.
            host.set_capture(true);
            if host.set_backend(true) != Backend::WebGl {
                return Err("WebGL2 is unavailable for a WebGL case".to_string());
            }
        }
        capture::run_case(host, case)?;
        let (width, height) = host.frame_size();
        let pixels = host.pixels().to_vec();
        if pixels.len() as u64 != u64::from(width) * u64::from(height) * 4 {
            return Err(format!("case {key}: {} bytes for {width} x {height}", pixels.len()));
        }
        let backend = host.backend();
        CAPTURE.with(|c| *c.borrow_mut() = Some(Capture { backend, width, height, pixels }));
        println!("UNO_CASE_DONE {key} backend={} {width}x{height}", backend as u32);
        Ok(())
    }

    fn with<R>(f: impl FnOnce(&Capture) -> R, none: R) -> R {
        CAPTURE.with(|c| c.borrow().as_ref().map_or(none, f))
    }

    /// 0 not run, 1 captured, 2 keys listed, -1 failed.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_case_status() -> i32 {
        STATUS.with(Cell::get)
    }

    /// The backend that rendered the capture (1 raster, 2 WebGL2), 0 without one.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_case_backend() -> u32 {
        with(|c| c.backend as u32, 0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_case_width() -> u32 {
        with(|c| c.width, 0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_case_height() -> u32 {
        with(|c| c.height, 0)
    }

    /// The capture: straight RGBA8, top row first, `width * height * 4` bytes.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_case_ptr() -> *const u8 {
        with(|c| c.pixels.as_ptr(), std::ptr::null())
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_case_len() -> u32 {
        // Capped at 128 MiB by the host's backing-size check.
        with(|c| c.pixels.len() as u32, 0)
    }
}

/// Scene-building helpers of the diagnostic scenes.
#[cfg(feature = "browser-diagnostic")]
mod helpers {
    use std::rc::Rc;

    use uno_base::Strong;
    use uno_element::{FontFamily, Panel, TextBlock, UIElementCollection};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{
        PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE,
        PROP_TEXTBLOCK_FOREGROUND,
    };
    use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
    use uno_types::Color;

    pub fn set(element: &DependencyObject, property: u32, value: Value) -> Result<(), String> {
        element.set_value(PropertyIndex(property), value).map_err(|e| format!("{e:?}"))
    }

    pub fn solid(argb: u32) -> Result<Strong<DependencyObject>, String> {
        let brush = SolidColorBrush::create();
        let color = Color { a: (argb >> 24) as u8, r: (argb >> 16) as u8, g: (argb >> 8) as u8, b: argb as u8 };
        set(&brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color)))?;
        Ok(brush)
    }

    pub fn place(canvas: &Strong<DependencyObject>, element: &Strong<DependencyObject>, left: f64, top: f64) -> Result<(), String> {
        set(element, PROP_CANVAS_LEFT, Value::F64(left))?;
        set(element, PROP_CANVAS_TOP, Value::F64(top))?;
        let children = Panel::children(canvas).ok_or("the canvas has no children collection")?;
        UIElementCollection::append(&children, Value::Object(element.clone())).map(|_| ()).map_err(|e| format!("{e:?}"))
    }

    pub fn text(content: &str, size: f64, argb: u32) -> Result<Strong<DependencyObject>, String> {
        let block = TextBlock::create();
        TextBlock::set_text(&block, Value::Str(Rc::from(content))).map_err(|e| format!("{e:?}"))?;
        set(&block, PROP_TEXTBLOCK_FONTFAMILY, Value::Object(FontFamily::create("Open Sans")))?;
        set(&block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(size))?;
        set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(argb)?))?;
        Ok(block)
    }
}

/// Diagnostic packages only: asymmetric quadrants for orientation checks, a 50% white square for
/// alpha, text, the pump probe's indicator (10-03), a white marker whose position is the test
/// state (10-02 surface) and the 10-04 Fluent controls.
#[cfg(feature = "browser-diagnostic")]
mod diagnostic {
    use uno_base::Strong;
    use uno_element::Canvas;
    use uno_meta::tables::{PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND};
    use uno_props::{DependencyObject, Value};

    use super::{place, set, solid, text};

    pub fn scene() -> Result<Strong<DependencyObject>, String> {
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
        super::probe::set_indicator(indicator)?;
        let marker = Canvas::create();
        set(&marker, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(super::diag::MARKER_SIZE))?;
        set(&marker, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(super::diag::MARKER_SIZE))?;
        set(&marker, PROP_PANEL_BACKGROUND, Value::Object(solid(0xFFFF_FFFF)?))?;
        place(&canvas, &marker, super::diag::marker_left(0), super::diag::MARKER_TOP)?;
        super::diag::MARKER.with(|slot| *slot.borrow_mut() = Some(marker));
        super::controls::install(&canvas)?;
        Ok(canvas)
    }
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
    use uno_host_wasm::page::with_host;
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
        // Thread end: the thread of a page does not end (`-sEXIT_RUNTIME=0`).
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

    pub fn shutdown() {
        drop(ROOT.take());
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
        // Thread end: the thread of a page does not end (`-sEXIT_RUNTIME=0`).
        static PROBE: RefCell<Probe> = RefCell::new(Probe::default());
    }

    pub(super) fn set_indicator(indicator: Strong<DependencyObject>) -> Result<(), String> {
        PROBE.with(|p| p.borrow_mut().indicator = Some(indicator));
        toggle()
    }

    pub(super) fn shutdown() {
        drop(PROBE.take()); // outside the borrow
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
        // Thread end: the thread of a page does not end (`-sEXIT_RUNTIME=0`).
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

/// Run one recursive pair on a fresh diagnostic page. The level high-water mark is per thread.
#[cfg(feature = "browser-diagnostic")]
mod nesting {
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::ptr::{null_mut, without_provenance_mut};

    use uno_element::commands::AppBar;
    use uno_element::{EventIndex, Panel, RoutedEventArgs, ToolTip, UIElement, UIElementCollection};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{
        EVENT_APPBAR_CLOSED, EVENT_APPBAR_OPENED, EVENT_TOOLTIP_CLOSED, EVENT_TOOLTIP_OPENED, PROP_APPBAR_ISOPEN,
        PROP_TOOLTIP_ISOPEN,
    };
    use uno_props::{DependencyObject, Value, handler_nesting};

    thread_local! {
        static EVENTS: Cell<u32> = const { Cell::new(0) };
    }

    extern "C" fn undo(ctx: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        let property = PropertyIndex(ctx.addr() as u32);
        let open = sender.get_value(property) == Value::Bool(true);
        let _ = sender.set_value(property, Value::Bool(!open));
    }

    extern "C" fn count(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        EVENTS.set(EVENTS.get() + 1);
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diag_nesting(which: u32) -> i32 {
        let (control, property, opened, closed) = match which {
            0 => (ToolTip::create(), PROP_TOOLTIP_ISOPEN, EVENT_TOOLTIP_OPENED, EVENT_TOOLTIP_CLOSED),
            1 => (AppBar::create(), PROP_APPBAR_ISOPEN, EVENT_APPBAR_OPENED, EVENT_APPBAR_CLOSED),
            _ => return -1,
        };
        // AppBar only raises Opened/Closed in a live tree. Attach it before its first
        // measure, so there is no template waiting for a visual state transition.
        let marker = super::diag::MARKER.with_borrow(Clone::clone);
        let Some(children) = marker.as_ref().and_then(|m| Panel::children(m)) else { return -2 };
        if which == 1 && UIElementCollection::append(&children, Value::Object(control.clone())).is_err() {
            return -2;
        }
        let result = exercise(&control, property, opened, closed);
        if which == 1 && !UIElementCollection::remove(&children, &Value::Object(control)) {
            return -2;
        }
        result
    }

    fn exercise(control: &uno_base::Strong<DependencyObject>, property: u32, opened: u32, closed: u32) -> i32 {
        let add = |event, handler, ctx| UIElement::add_handler(control, EventIndex(event), handler, ctx, None, false);
        let set = |open| control.set_value(PropertyIndex(property), Value::Bool(open)).is_ok();
        let ctx = without_provenance_mut(property as usize);
        let before = handler_nesting::stops();
        let pair = [add(opened, undo, ctx), add(closed, undo, ctx)];
        let started = set(true);
        for token in pair {
            if !UIElement::remove_handler(control, token) {
                return -2;
            }
        }
        if !started || handler_nesting::stops() != before + 1 || !set(false) {
            return -3;
        }
        EVENTS.set(0);
        add(opened, count, null_mut());
        add(closed, count, null_mut());
        if !set(true) || EVENTS.get() != 1 || !set(false) || EVENTS.get() != 2 || handler_nesting::stops() != before + 1 {
            return -4;
        }
        handler_nesting::deepest().0 as i32
    }
}

/// Diagnostic packages only (12.1-05): an animated image of the page's choice, for the cases `animated`
/// and `animated-view` of `tools/wasm/scenarios/measure.mjs`. The page is as before until `open`.
#[cfg(feature = "browser-diagnostic")]
mod animation {
    use std::cell::RefCell;

    use uno_base::Strong;
    use uno_element::Image;
    use uno_host_wasm::page::with_host;
    use uno_imaging::{BitmapImage, WicAnimatedGifDecoder};
    use uno_meta::tables::PROP_IMAGE_SOURCE;
    use uno_props::{DependencyObject, Value};

    /// The largest file the page may pass.
    const MAX_FILE: u32 = 64 * 1024 * 1024;
    /// The largest width and height to scale to.
    const MAX_SIDE: u32 = 4096;

    #[derive(Default)]
    struct Animation {
        file: Vec<u8>,
        source: Option<Strong<DependencyObject>>,
        /// The player that `step` times, beside the one of the `Image`, and the size it scales to.
        player: Option<((u32, u32), WicAnimatedGifDecoder)>,
    }

    thread_local! {
        // Thread end: the thread of a page does not end (`-sEXIT_RUNTIME=0`).
        static ANIMATION: RefCell<Animation> = RefCell::new(Animation::default());
    }

    pub fn shutdown() {
        drop(ANIMATION.take());
    }

    /// The address of a buffer of `len` bytes for the file, valid until the next call; null when `len`
    /// is 0 or above 64 MiB.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diag_animation_buffer(len: u32) -> *mut u8 {
        if len == 0 || len > MAX_FILE {
            return std::ptr::null_mut();
        }
        ANIMATION.with_borrow_mut(|animation| {
            animation.file = vec![0; len as usize];
            animation.file.as_mut_ptr()
        })
    }

    /// Shows the file of the buffer in an `Image` in place of the page's content. The file opens on the
    /// next pump. `0`, or `-1` without a file or a host.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diag_animation_open() -> i32 {
        let file = ANIMATION.with_borrow_mut(|animation| std::mem::take(&mut animation.file));
        if file.is_empty() {
            return -1;
        }
        let source = BitmapImage::create();
        BitmapImage::set_source(&source, &file);
        let image = Image::create();
        let shown = super::set(&image, PROP_IMAGE_SOURCE, Value::Object(source.clone()))
            .is_ok_and(|()| matches!(with_host(|host| host.set_content(image)), Some(Ok(()))));
        ANIMATION.with_borrow_mut(|animation| {
            animation.player = None;
            animation.source = shown.then_some(source);
        });
        if shown { 0 } else { -1 }
    }

    /// Decodes frame `index` with the player that `Image` uses, scaled to `width` x `height`; 0 and 0
    /// mean its own size. `0`, or `-1` when the file is not open yet, an argument is out of range or the
    /// frame cannot be decoded.
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diag_animation_step(index: u32, width: u32, height: u32) -> i32 {
        let size = (width, height);
        let scaled = size != (0, 0);
        if scaled && (width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE) {
            return -1;
        }
        ANIMATION.with_borrow_mut(|animation| {
            let Some(frames) = animation.source.as_ref().and_then(|source| BitmapImage::image_frames(source)) else {
                return -1;
            };
            if index as usize >= frames.len() {
                return -1;
            }
            if animation.player.as_ref().is_none_or(|(held, _)| *held != size) {
                animation.player = Some((size, WicAnimatedGifDecoder::new(scaled.then_some(size))));
            }
            let Some((_, player)) = &mut animation.player else { return -1 };
            if std::hint::black_box(player.decode_frame(&frames, index)).is_ok() { 0 } else { -1 }
        })
    }
}

/// Diagnostic packages only (14-02): the fixture page with a part for each platform.
#[cfg(feature = "browser-diagnostic")]
#[path = "../../../crates/uno-xamlc/tests/generated/platforms/mod.rs"]
mod platforms;

/// The platform parts that this build shows: bit 0 the loader has the `wasm:` part, bit 1 the
/// `desktop:` part, bits 2 and 3 the same for the compiled page. `-1` when the loader fails, `-2` when
/// the compiled page fails.
#[cfg(feature = "browser-diagnostic")]
#[unsafe(no_mangle)]
pub extern "C" fn uno_diag_platform() -> i32 {
    let parts = |page: &uno_props::DependencyObject| {
        let has = |name| i32::from(uno_element::FrameworkElement::find_name(page, name).is_some());
        has("Wasm") | has("Desktop") << 1
    };
    let xaml = include_str!("../../../crates/uno-xamlc/tests/fixtures/platforms/Platforms.xaml");
    let Ok(loaded) = uno_xaml::XamlReader::load(xaml, None) else { return -1 };
    platforms::register_all();
    let Ok(compiled) = uno_element::activate_type(platforms::platforms::register()) else { return -2 };
    parts(&loaded) | parts(&compiled) << 2
}

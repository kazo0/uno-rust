//! `HeadlessHost`: the deterministic single-threaded headless host (APP-04, D-07).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Runtime.Headless

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_composition::frame_snapshot::replay;
use uno_dispatch::{DispatchError, DispatcherQueue, DispatcherQueuePriority};
use uno_element::host_driver::{DriverError, FrameOutcome, HostDriver, Next};
use uno_element::{ContentRoot, InputError, InputResult, Window, composition_target};
use uno_gfx::{DrawingFactory, GfxError, SoftwareRenderTarget};
use uno_gfx_skia::{SkiaDrawingFactory, SkiaFontProvider};
use uno_host::HostCallbacks;
use uno_host::services::{BytesSink, DisplayInfo, HostServices, StrSink};
use uno_host::input_event::InputEvent;
use uno_imaging::{
    AssetLoader, LoadError, PackagePath, complete_load, install_asset_loader, install_image_decoder,
    install_package_bytes_provider,
};
use uno_props::DependencyObject;
use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};
use uno_types::SizeF;

/// Fake-clock step per frame: 60 Hz, in nanoseconds. The host supplies time; the core never
/// reads a clock (D-18).
const FRAME_STEP_NS: u64 = 16_666_667;

/// Fake-clock step per synthetic input event: 1 ms (Uno's injection `stepOffsetInMilliseconds`).
const INPUT_STEP_NS: u64 = 1_000_000;

/// The host window token the headless content root reports in `HostServices` calls.
const HOST_WINDOW_TOKEN: u64 = 1;

/// Frame budget for [`HeadlessHost::run_until_idle`] (T-03-28): a scene that never settles
/// (a perpetual timer or invalidation loop) returns [`HostError::NotIdle`] instead of hanging.
const MAX_FRAMES: u32 = 600;

/// The committed font files (D-08), in the oracle's registration order: Open Sans, then the
/// SPIKE-05 Noto set. The headless host reads them from the repository (a host crate may read
/// files; the core never does, D-18) and never consults system fonts (T-03-37).
const COMMITTED_FONTS: [&str; 7] = [
    "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf",
    "spikes/s05-text/fonts/NotoSans-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansArabic-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf",
    "spikes/s05-text/fonts/NotoSansSC-VF.ttf",
    "spikes/s05-text/fonts/NotoSansThai-Regular.ttf",
    "spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf",
];

/// Installs the committed font collection and the Skia font provider on the current UI thread
/// (D-08): the headless host's default font environment, shared with the Win32 host's
/// `--committed-fonts` captures.
pub fn install_committed_fonts() -> Result<(), HostError> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut fonts = Vec::with_capacity(COMMITTED_FONTS.len());
    for relative in COMMITTED_FONTS {
        fonts.push(std::fs::read(root.join(relative))?);
    }
    let provider = SkiaFontProvider::load_default()?;
    reset_font_cache();
    install_font_provider(Arc::new(provider));
    install_font_source(FontSource::committed(fonts));
    Ok(())
}

thread_local! {
    /// The fake OS clipboard's text (APP-05).
    static FAKE_CLIPBOARD: RefCell<Option<String>> = const { RefCell::new(None) };
    /// URIs passed to the fake launcher, in order (APP-05).
    static LAUNCHED_URIS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The application data root the fake services report (APP-05).
    static APP_DATA_ROOT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    /// The display the fake `display_information` slot reports (APP-05).
    static FAKE_DISPLAY: Cell<DisplayInfo> = const { Cell::new(DEFAULT_DISPLAY) };
    /// Set by the dispatcher's `request_frame` callback (the host records frame requests).
    static FRAME_REQUESTED: Cell<bool> = const { Cell::new(false) };
    /// The canonical package root the asset loader reads under (T-03-48).
    static PACKAGE_ROOT: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
    /// Package font files read inline (see [`package_font_bytes`]), by canonical path.
    static PACKAGE_FONTS: RefCell<HashMap<PathBuf, &'static [u8]>> = RefCell::new(HashMap::new());
    /// Whether [`package_font_bytes`] is registered on this thread (registration is append-only).
    static PACKAGE_FONTS_INSTALLED: Cell<bool> = const { Cell::new(false) };
    /// Loads read by the asset loader, completed on the next pump of this thread.
    static COMPLETIONS: RefCell<Vec<(u64, AssetResult)>> = const { RefCell::new(Vec::new()) };
}

type AssetResult = Result<Arc<[u8]>, LoadError>;

/// The headless display: 1920x1080 at 96 dpi, landscape (scaled by the host's scale).
const DEFAULT_DISPLAY: DisplayInfo = DisplayInfo {
    screen_width_raw_pixels: 1920,
    screen_height_raw_pixels: 1080,
    raw_pixels_per_view_pixel: 1.0,
    logical_dpi: 96.0,
    current_orientation: 1,
};

/// The APP-05 fake entries the headless `HostServices` table carries (D-07): every
/// `Windows.*` member is callable in tests without touching the OS.
pub(crate) const FAKE_APP_SERVICES: HostServices = HostServices {
    clipboard_get: Some(fake_clipboard_get),
    clipboard_set: Some(fake_clipboard_set),
    launcher_launch_uri: Some(fake_launch_uri),
    application_data_root: Some(fake_application_data_root),
    read_file: Some(fake_read_file),
    display_information: Some(fake_display_information),
    ..HostServices::EMPTY
};

/// The UTF-8 text of a core-passed buffer.
#[allow(unsafe_code)]
fn core_bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        return &[];
    }
    // SAFETY: only the core calls these entries, and it passes `ptr` valid for `len` bytes for
    // the duration of the call (uno_host::services wrappers pass `&str` buffers).
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

fn core_str(ptr: *const u8, len: usize) -> Option<String> {
    std::str::from_utf8(core_bytes(ptr, len)).ok().map(str::to_owned)
}

extern "C" fn fake_clipboard_get(_ctx: *mut std::ffi::c_void, sink_ctx: *mut std::ffi::c_void, sink: StrSink) -> u32 {
    match FAKE_CLIPBOARD.with(|clipboard| clipboard.borrow().clone()) {
        Some(text) => {
            sink(sink_ctx, text.as_ptr(), text.len());
            1
        }
        None => 0,
    }
}

extern "C" fn fake_clipboard_set(_ctx: *mut std::ffi::c_void, ptr: *const u8, len: usize) {
    let text = core_str(ptr, len).filter(|text| !text.is_empty());
    FAKE_CLIPBOARD.with(|clipboard| *clipboard.borrow_mut() = text);
}

extern "C" fn fake_launch_uri(_ctx: *mut std::ffi::c_void, ptr: *const u8, len: usize) -> u32 {
    match core_str(ptr, len) {
        Some(uri) => {
            LAUNCHED_URIS.with(|uris| uris.borrow_mut().push(uri));
            1
        }
        None => 0,
    }
}

/// The scratch application data root: a per-process directory under the temp dir unless a
/// test chose one (`HeadlessHost::with_application_data_root`).
fn application_data_root() -> PathBuf {
    APP_DATA_ROOT.with(|root| {
        root.borrow_mut()
            .get_or_insert_with(|| std::env::temp_dir().join(format!("uno-headless-appdata-{}", std::process::id())))
            .clone()
    })
}

extern "C" fn fake_application_data_root(
    _ctx: *mut std::ffi::c_void,
    sink_ctx: *mut std::ffi::c_void,
    sink: StrSink,
) -> u32 {
    let root = application_data_root().to_string_lossy().replace('\\', "/");
    sink(sink_ctx, root.as_ptr(), root.len());
    1
}

extern "C" fn fake_read_file(
    _ctx: *mut std::ffi::c_void,
    ptr: *const u8,
    len: usize,
    sink_ctx: *mut std::ffi::c_void,
    sink: BytesSink,
) -> u32 {
    let Some(path) = core_str(ptr, len) else {
        return 0;
    };
    // The core already refused paths outside the application data folders; the host checks
    // again on the canonical path (T-06-13).
    let Ok(root) = application_data_root().canonicalize() else {
        return 0;
    };
    match Path::new(&path).canonicalize() {
        Ok(canonical) if canonical.starts_with(&root) => match std::fs::read(&canonical) {
            Ok(bytes) => {
                sink(sink_ctx, bytes.as_ptr(), bytes.len());
                1
            }
            Err(_) => 0,
        },
        _ => 0,
    }
}

#[allow(unsafe_code)]
extern "C" fn fake_display_information(_ctx: *mut std::ffi::c_void, _window: u64, out: *mut DisplayInfo) -> u32 {
    if out.is_null() {
        return 0;
    }
    // SAFETY: non-null; the core passes a valid, aligned out pointer for one `DisplayInfo`.
    unsafe { *out = FAKE_DISPLAY.with(Cell::get) };
    1
}

/// The default package root for goldens: the repository's test package (`tests/assets/package`).
/// In-repo hosts, including the Win32 catalog, share this package and its symbol font.
pub fn default_package_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/assets/package")
}

/// Reads `relative` (a `PackagePath` from the `ms-appx` resolver, which never contains `..`)
/// under `root`, and refuses any path whose canonical form leaves the canonical root (T-03-48).
fn read_package_file(root: &Path, relative: &str) -> AssetResult {
    let joined = root.join(relative);
    let canonical = match joined.canonicalize() {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Err(LoadError::NotFound),
        Err(error) => return Err(LoadError::Io(error.to_string())),
    };
    if !canonical.starts_with(root) {
        return Err(LoadError::Io("path leaves the package root".to_string()));
    }
    match std::fs::read(&canonical) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    }
}

/// The asset loader callback: reads the requested package file now and completes the request on
/// the next pump of this (the pumping) thread, so an image opens asynchronously, as in Uno, yet
/// deterministically (D-07). The path comes from `uno_imaging::request_path`, never from the raw
/// pointer (this crate is `forbid(unsafe_code)`).
extern "C" fn load_package_asset(_ctx: *mut std::ffi::c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let Some(path) = uno_imaging::request_path(request_id) else {
        return;
    };
    let result = PACKAGE_ROOT.with(|root| match root.borrow().as_deref() {
        Some(root) => read_package_file(root, path.as_str()),
        None => Err(LoadError::NotFound),
    });
    COMPLETIONS.with(|completions| completions.borrow_mut().push((request_id, result)));
    if let Some(queue) = DispatcherQueue::get_for_current_thread() {
        queue.try_enqueue(DispatcherQueuePriority::Normal, complete_package_loads, std::ptr::null_mut());
    }
}

extern "C" fn complete_package_loads(_ctx: *mut std::ffi::c_void) {
    let completed = COMPLETIONS.with(|completions| std::mem::take(&mut *completions.borrow_mut()));
    for (request_id, result) in completed {
        complete_load(request_id, result);
    }
}

/// Applies OS-style system settings and the text scale through the one path every host and the
/// catalog settings page use (D-04, A11Y-02): installs `settings` as the thread's provider,
/// notifies the core (HighContrast dictionaries are updated in place, live `ThemeResource`
/// references re-resolve), then sets the text scale, which re-measures live text when it
/// changes. The Win32 host calls this on `WM_SETTINGCHANGE` with what it read from the OS.
pub fn apply_system_settings(
    settings: Arc<dyn uno_styling::SystemSettingsProvider>,
    text_scale: f32,
) {
    uno_styling::install_system_settings(settings);
    uno_styling::notify_system_settings_changed();
    uno_text::set_text_scale_factor(text_scale);
}

/// Installs the package-root asset loader on this thread, rooted at `root` (canonicalized). Loads
/// complete through the thread's `DispatcherQueue` on its next pump (shared with the Win32 host).
pub fn install_package_loader(root: &Path) -> Result<(), HostError> {
    let canonical = root.canonicalize()?;
    PACKAGE_ROOT.with(|slot| *slot.borrow_mut() = Some(canonical));
    COMPLETIONS.with(|completions| completions.borrow_mut().clear());
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), load_package_asset));
    if !PACKAGE_FONTS_INSTALLED.with(|installed| installed.replace(true)) {
        install_package_bytes_provider(std::ptr::null_mut(), package_font_bytes);
    }
    Ok(())
}

/// Serves font files under the package root synchronously, as Uno's
/// `FontDetailsCache.LoadFontFileAsync` reads `ms-appx:///` fonts "inline on purpose" so the
/// first layout already measures with them (Uno's symbols font,
/// `FeatureConfiguration.Font.SymbolsFont`, is one). Images keep the asynchronous loader.
fn package_font_bytes(_ctx: *mut std::ffi::c_void, path: &PackagePath) -> Option<&'static [u8]> {
    let extension = Path::new(path.as_str()).extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(extension.as_str(), "ttf" | "otf" | "ttc" | "otc" | "woff" | "woff2") {
        return None;
    }
    let root = PACKAGE_ROOT.with(|root| root.borrow().clone())?;
    let key = root.join(path.as_str());
    if let Some(bytes) = PACKAGE_FONTS.with(|fonts| fonts.borrow().get(&key).copied()) {
        return Some(bytes);
    }
    let bytes = read_package_file(&root, path.as_str()).ok()?;
    // ponytail: leaked once per font file per thread (the provider seam hands out `'static`
    // slices); a handful of test fonts, never per frame.
    let bytes: &'static [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
    PACKAGE_FONTS.with(|fonts| fonts.borrow_mut().insert(key, bytes));
    Some(bytes)
}

extern "C" fn noop_wake(_: *mut std::ffi::c_void) {}

extern "C" fn record_frame_request(_: *mut std::ffi::c_void) {
    FRAME_REQUESTED.with(|requested| requested.set(true));
}

/// Failure of a headless host operation.
#[derive(Debug)]
pub enum HostError {
    /// The Skia backend failed to load or draw.
    Skia(GfxError),
    /// The content could not be attached to the content root.
    LiveTree(uno_element::LiveTreeError),
    /// The dispatcher failed to pump.
    Dispatch(DispatchError),
    /// Layout did not settle within the iteration budget.
    Layout(uno_element::LayoutError),
    /// The scene did not become idle within the frame budget (T-03-28).
    NotIdle,
    /// The core rejected the input event at the boundary (`InputEvent::validate`).
    Input(InputError),
    /// No frame has been rendered yet, so there are no pixels to read or write.
    NoFrame,
    /// Writing the PNG failed.
    Io(std::io::Error),
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostError::Skia(error) => write!(f, "skia: {error}"),
            HostError::LiveTree(error) => write!(f, "live tree: {error}"),
            HostError::Dispatch(error) => write!(f, "dispatch: {error:?}"),
            HostError::Layout(error) => write!(f, "layout: {error}"),
            HostError::NotIdle => f.write_str("the scene did not become idle within the frame budget"),
            HostError::Input(error) => write!(f, "input: {error}"),
            HostError::NoFrame => f.write_str("no frame has been rendered yet"),
            HostError::Io(error) => write!(f, "i/o: {error}"),
        }
    }
}

impl std::error::Error for HostError {}

impl From<GfxError> for HostError {
    fn from(error: GfxError) -> Self {
        HostError::Skia(error)
    }
}

impl From<uno_element::LiveTreeError> for HostError {
    fn from(error: uno_element::LiveTreeError) -> Self {
        HostError::LiveTree(error)
    }
}

impl From<DispatchError> for HostError {
    fn from(error: DispatchError) -> Self {
        HostError::Dispatch(error)
    }
}

impl From<uno_element::LayoutError> for HostError {
    fn from(error: uno_element::LayoutError) -> Self {
        HostError::Layout(error)
    }
}

impl From<DriverError> for HostError {
    fn from(error: DriverError) -> Self {
        match error {
            DriverError::Dispatch(error) => HostError::Dispatch(error),
            DriverError::Layout(error) => HostError::Layout(error),
        }
    }
}

impl From<std::io::Error> for HostError {
    fn from(error: std::io::Error) -> Self {
        HostError::Io(error)
    }
}

impl From<InputError> for HostError {
    fn from(error: InputError) -> Self {
        HostError::Input(error)
    }
}

/// A deterministic headless host: fake clock, single-threaded pump, raster replay and PNG
/// output (APP-04, D-07).
pub struct HeadlessHost {
    driver: Rc<HostDriver>,
    factory: SkiaDrawingFactory,
    target: Option<Box<dyn SoftwareRenderTarget>>,
    size_px: (u32, u32),
    clock_ns: u64,
    /// The ids of the synthetic fingers that are pressed: only the first one is primary.
    pub(crate) fingers_down: Vec<u32>,
}

impl HeadlessHost {
    /// Creates a headless host for a `width_dip` x `height_dip` logical window at `scale`.
    /// Loads libSkiaSharp (`locate_library`), creates the dispatcher with no-op wake and a
    /// frame-request-recording callback, and a content root with that size and scale.
    pub fn new(width_dip: f32, height_dip: f32, scale: f32) -> Result<HeadlessHost, HostError> {
        install_committed_fonts()?;
        // D-02: a fixed light provider (the core reads no OS state).
        uno_styling::framework_theming::install_system_settings(Arc::new(
            uno_styling::framework_theming::FixedSystemSettings::light(),
        ));
        let factory = SkiaDrawingFactory::load_default()?;
        let dispatcher = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop_wake,
            request_frame: record_frame_request,
        });
        let driver = Rc::new(HostDriver::new(dispatcher));
        driver.content_root().set_host_window(HOST_WINDOW_TOKEN);
        crate::input::install_recording_services();
        // `Application::start` creates its window through this seam (D-06).
        uno_element::window::install_window_factory();
        install_image_decoder(factory.create_image_decoder());
        FAKE_CLIPBOARD.with(|clipboard| *clipboard.borrow_mut() = None);
        LAUNCHED_URIS.with(|uris| uris.borrow_mut().clear());
        install_package_loader(&default_package_root())?;
        let mut host = HeadlessHost {
            driver,
            factory,
            target: None,
            size_px: (1, 1),
            clock_ns: 0,
            fingers_down: Vec::new(),
        };
        host.set_metrics(SizeF { width: width_dip, height: height_dip }, scale);
        Ok(host)
    }

    /// The window gets another size in DIPs or another scale ([`HostDriver::set_metrics`]), as from
    /// a second display. The next frame has the new size in pixels. Until then there is no picture.
    pub fn set_metrics(&mut self, size: SizeF, scale: f32) {
        let pixels = |dip: f32| (f64::from(dip) * f64::from(scale)).round().max(1.0) as u32;
        let size_px = (pixels(size.width), pixels(size.height));
        if size_px != self.size_px {
            self.size_px = size_px;
            self.target = None;
        }
        // Before the app hears of it.
        uno_imaging::set_display_scale(f64::from(scale));
        FAKE_DISPLAY.set(DisplayInfo {
            raw_pixels_per_view_pixel: f64::from(scale),
            logical_dpi: 96.0 * f64::from(scale),
            ..DEFAULT_DISPLAY
        });
        self.driver.set_metrics(size, scale, self.clock_ns);
    }

    /// Serves `ms-appx:///` assets from `root` instead of the default test package
    /// (`tests/assets/package`). The loader reads only files whose canonical path stays under the
    /// canonical root and completes each load on the next pump (T-03-48, D-07).
    pub fn with_package_root(self, root: impl AsRef<Path>) -> Result<HeadlessHost, HostError> {
        install_package_loader(root.as_ref())?;
        Ok(self)
    }

    /// Uses `root` as the application data root the fake `HostServices` report (APP-05). The
    /// directory is created when missing.
    pub fn with_application_data_root(self, root: impl AsRef<Path>) -> Result<HeadlessHost, HostError> {
        std::fs::create_dir_all(root.as_ref())?;
        APP_DATA_ROOT.with(|slot| *slot.borrow_mut() = Some(root.as_ref().to_path_buf()));
        Ok(self)
    }

    /// The URIs the fake launcher received since the host was created (APP-05).
    pub fn launched_uris(&self) -> Vec<String> {
        LAUNCHED_URIS.with(|uris| uris.borrow().clone())
    }

    /// The hosted content root (tests read its recorded-element counter).
    pub fn content_root(&self) -> &ContentRoot {
        self.driver.content_root()
    }

    /// The driver that holds the queue and the content root and says when a frame is due.
    pub fn driver(&self) -> &Rc<HostDriver> {
        &self.driver
    }

    /// Hides or shows the window ([`HostDriver::set_visible`]).
    pub fn set_visible(&self, visible: bool) {
        self.driver.set_visible(visible);
    }

    /// Ends the app of this host ([`HostDriver::end`]); a new host can start the next one.
    pub fn end(&mut self) {
        self.driver.end(self.clock_ns);
    }

    /// The same backend used by the window, for offscreen element capture.
    pub fn drawing_factory(&self) -> &dyn DrawingFactory {
        &self.factory
    }

    /// Sends one host event to the host's content root through the same `window_input` entry
    /// the Win32 host uses (D-02).
    pub fn input(&mut self, event: &InputEvent<'_>) -> Result<InputResult, HostError> {
        // The time of the last pump: the input helpers move the clock of the host on by themselves.
        let now = self.driver.queue().now_ns().unwrap_or(0);
        Ok(self.driver.input(event, now)?)
    }

    /// The host-service calls (`request_frame`, `set_cursor`, `set_pointer_capture`,
    /// `set_ime_state`) recorded since the host was created.
    pub fn services_log(&self) -> Vec<crate::input::ServiceCall> {
        crate::input::recorded_services()
    }

    /// The next input timestamp from the host clock; advances the clock by one fixed step.
    pub(crate) fn next_input_timestamp(&mut self) -> u64 {
        let timestamp = self.clock_ns;
        self.clock_ns += INPUT_STEP_NS;
        timestamp
    }

    /// Binds a core `Window` (APP-01, D-06) to this host's content root on the fake clock: the
    /// root takes the window's content, and `Window::activate` asks for a frame that the next
    /// [`HeadlessHost::run_until_idle`] renders.
    pub fn bind_window(&mut self, window: &DependencyObject) -> Result<(), HostError> {
        Window::bind_content_root(window, Rc::clone(self.driver.content_root()))?;
        Ok(())
    }

    /// Sets the window content (the content root's root visual).
    pub fn set_content(&mut self, content: Strong<DependencyObject>) -> Result<(), HostError> {
        self.driver.content_root().set_root_visual(Some(content))?;
        Ok(())
    }

    /// Pumps and renders frames until the scene is idle: no posted work, no pending timers and
    /// clean layout. Each iteration advances the fake clock by 16_666_667 ns. Returns
    /// [`HostError::NotIdle`] after [`MAX_FRAMES`] frames (T-03-28).
    pub fn run_until_idle(&mut self) -> Result<(), HostError> {
        for _ in 0..MAX_FRAMES {
            self.driver.drain(self.clock_ns)?;
            self.draw()?;
            // A timer that never fires is due at `u64::MAX`: no work.
            let pending_work = self.driver.queue().next_wake().is_some_and(|at| at != u64::MAX);
            // Wait-for-idle also waits for brush transitions (WinUI's
            // m_brushTransitionsCompleteEvent), so a capture never lands mid-fade.
            if !pending_work
                && composition_target::layout_is_clean(self.driver.content_root())
                && !uno_element::simple_transitions::has_active_brush_transitions()
            {
                return Ok(());
            }
            self.clock_ns += FRAME_STEP_NS;
        }
        Err(HostError::NotIdle)
    }

    /// What a real host does when it is woken at `now_ns`: runs what is due and draws one frame, but
    /// only when the driver asks for it. The clock of the host moves on to `now_ns`. With this a test
    /// sees whether a change asked for its frame; [`HeadlessHost::run_until_idle`] draws anyway.
    pub fn run_due(&mut self, now_ns: u64) -> Result<Next, HostError> {
        self.clock_ns = self.clock_ns.max(now_ns);
        let next = self.driver.drain(self.clock_ns)?;
        if next.draw { self.draw() } else { Ok(next) }
    }

    /// Makes one frame and draws it.
    fn draw(&mut self) -> Result<Next, HostError> {
        self.driver.begin_frame();
        let drawn = self.commit_and_replay();
        let outcome = if drawn.is_ok() { FrameOutcome::Shown } else { FrameOutcome::Later };
        // The driver hears of an error first, or it would wait for this frame for good.
        let next = self.driver.finished(outcome, self.clock_ns);
        drawn.map(|()| next)
    }

    fn commit_and_replay(&mut self) -> Result<(), HostError> {
        let snapshot = self.driver.frame(self.clock_ns, &self.factory, 0)?;
        self.replay(&snapshot)
    }

    /// Replays `snapshot` into the raster target on the pumping thread (D-07). The target is
    /// cleared to transparent first so every frame is a complete, deterministic image.
    fn replay(&mut self, snapshot: &uno_composition::FrameSnapshot) -> Result<(), HostError> {
        if self.target.is_none() {
            self.target = Some(self.factory.create_software_target(self.size_px.0, self.size_px.1)?);
        }
        let target = self.target.as_mut().expect("target created above");
        let session = target.session();
        session.clear(0);
        replay(snapshot, session);
        Ok(())
    }

    /// Pumps and renders `frames` frames on the fake clock without requiring the scene to go
    /// idle. For transient visual states whose transition storyboards outlast the idle budget
    /// (e.g. the catalog golden state sheets after synthetic pointer input).
    pub fn pump_frames(&mut self, frames: u32) -> Result<(), HostError> {
        for _ in 0..frames {
            self.driver.drain(self.clock_ns)?;
            self.draw()?;
            self.clock_ns += FRAME_STEP_NS;
        }
        Ok(())
    }

    /// The last rendered frame as RGBA8, unpremultiplied, tightly packed.
    pub fn pixels(&self) -> Vec<u8> {
        self.target
            .as_ref()
            .map_or_else(Vec::new, |target| target.read_pixels())
    }

    /// Encodes the last rendered frame as PNG and writes it to `path`, creating parent
    /// directories.
    pub fn write_png(&self, path: impl AsRef<Path>) -> Result<(), HostError> {
        let target = self.target.as_ref().ok_or(HostError::NoFrame)?;
        let bytes = target.encode_png()?;
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uno_dispatch::DispatcherTimer;

    /// The queue answers `u64::MAX` for it, which is no work to wait for.
    #[test]
    fn a_timer_that_never_fires_keeps_no_scene_busy() {
        let mut host = HeadlessHost::new(20.0, 20.0, 1.0).expect("headless host");
        let timer = DispatcherTimer::new();
        timer.set_interval(i64::MAX).expect("the longest interval");
        timer.start().expect("start");
        host.run_until_idle().expect("idle");
        assert_eq!(host.driver().next(host.clock_ns), Next::default());
    }

    #[test]
    fn a_host_that_ended_has_nothing_to_do() {
        let mut host = HeadlessHost::new(20.0, 20.0, 1.0).expect("headless host");
        host.set_content(uno_element::Border::create()).expect("content");
        host.run_until_idle().expect("idle");
        host.end();
        assert!(host.content_root().root_visual().is_none());
        host.run_until_idle().expect("idle");
        assert_eq!(host.driver().next(u64::MAX), Next::default());
    }
}

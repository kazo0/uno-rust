//! `uno-host-wasm`: the Rust-owned Emscripten browser host (APP-06, ADR 0002 path A).
//!
//! One thread, one [`HostDriver`] with the queue, the [`ContentRoot`] and the frame schedule that
//! every host shares, and one raster target from the production graphics adapter
//! ([`SkiaDrawingFactory`]). The browser supplies time as monotonic milliseconds; the host turns
//! it into nanoseconds once ([`ms_to_ns`]) and never reads a clock (D-18).
//!
//! The dispatcher's `wake`/`request_frame` callbacks only set signal bits ([`take_signals`]).
//! The JS bridge reads them after every call into the module and schedules the wake or frame
//! itself, so the module links no JS import. This is sound because the build is single-threaded:
//! every post happens inside a call the browser made.
//!
//! Presentation (10-02): frames go to the production raster target, copied into the page's 2D
//! canvas, or through Ganesh into a separate WebGL2 canvas ([`Backend`]). Both replay the same
//! fresh snapshot. A WebGL failure before or after acquisition, or a context loss, abandons the
//! GPU state and presents raster with the same content root; restoration rebuilds GPU state.
//!
//! [`page`] holds the host of the page; the `browser` feature adds the frozen `uno_*` exports.

use std::cell::Cell;
use std::ffi::c_void;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_composition::frame_snapshot::replay;
use uno_dispatch::{DispatchError, DispatcherQueue};
use uno_element::host_driver::{DriverError, FrameOutcome, HostDriver, Next};
use uno_element::{ContentRoot, LayoutError, LiveTreeError, composition_target, window_input};
use uno_gfx::{DrawingFactory, GfxError, SoftwareRenderTarget};
use uno_gfx_skia::{SkiaDrawingFactory, SkiaFontProvider};
use uno_host::HostCallbacks;
use uno_host::input_event::{
    InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
    UNO_INPUT_FLAG_PRIMARY,
};
use uno_props::DependencyObject;
use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};
use uno_types::SizeF;

pub mod assets;
#[cfg(feature = "corpus")]
pub mod corpus;
pub mod input;

/// Largest backing side, in device pixels, the host allocates (T-10-03).
pub const MAX_SIDE_PX: u32 = 8192;
/// Largest RGBA backing store, in bytes (T-10-03).
pub const MAX_RGBA_BYTES: u64 = 128 * 1024 * 1024;
/// [`take_signals`] bit: posted work is waiting for a drain.
pub const SIGNAL_WAKE: u32 = 1;
/// [`take_signals`] bit: the content needs a frame.
pub const SIGNAL_FRAME: u32 = 2;
/// The host window token the content root reports in `HostServices` calls.
const HOST_WINDOW_TOKEN: u64 = 1;

thread_local! {
    /// Pending signals for the JS bridge.
    static SIGNALS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn signal_wake(_: *mut c_void) {
    raise_signals(SIGNAL_WAKE);
}

extern "C" fn signal_frame(_: *mut c_void) {
    raise_signals(SIGNAL_FRAME);
}

fn raise_signals(bits: u32) {
    SIGNALS.with(|signals| signals.set(signals.get() | bits));
}

/// Takes and clears the pending [`SIGNAL_WAKE`] / [`SIGNAL_FRAME`] bits.
pub fn take_signals() -> u32 {
    SIGNALS.with(|signals| signals.replace(0))
}

/// Converts a browser timestamp (monotonic milliseconds, `performance.now()` or a rAF time) to
/// nanoseconds. `None` for NaN, infinities, negative values and values past `u64` nanoseconds.
pub fn ms_to_ns(ms: f64) -> Option<u64> {
    if !ms.is_finite() || ms < 0.0 {
        return None;
    }
    let ns = (ms * 1_000_000.0).round();
    // `u64::MAX as f64` rounds up to 2^64, so `<` keeps the cast in range.
    (ns < u64::MAX as f64).then_some(ns as u64)
}

/// Maps the dispatcher's absolute next wake to the delay the browser schedules: `-1.0` idle,
/// `0.0` due now, otherwise the remaining milliseconds. No absolute nanosecond value reaches JS.
pub fn delay_ms(next_wake_ns: Option<u64>, now_ns: u64) -> f64 {
    match next_wake_ns {
        None => -1.0,
        Some(deadline) if deadline <= now_ns => 0.0,
        Some(deadline) => (deadline - now_ns) as f64 / 1_000_000.0,
    }
}

/// The device-pixel backing size for a logical size at `scale`, with the T-10-03 caps applied
/// before anything is allocated. Zero-sized results are rejected (the host suspends instead).
pub fn backing_size(width_dip: f64, height_dip: f64, scale: f64) -> Result<(u32, u32), HostError> {
    let valid = |v: f64| v.is_finite() && v > 0.0;
    if !valid(width_dip) || !valid(height_dip) || !valid(scale) {
        return Err(HostError::InvalidSize(format!("{width_dip} x {height_dip} at {scale}")));
    }
    let width = (width_dip * scale).round();
    let height = (height_dip * scale).round();
    let limit = f64::from(MAX_SIDE_PX);
    if width < 1.0 || height < 1.0 || width > limit || height > limit {
        return Err(HostError::InvalidSize(format!("{width} x {height} px")));
    }
    let (width, height) = (width as u32, height as u32);
    if u64::from(width) * u64::from(height) * 4 > MAX_RGBA_BYTES {
        return Err(HostError::InvalidSize(format!("{width} x {height} px exceeds the RGBA cap")));
    }
    Ok((width, height))
}

/// Installs `fonts` (in registration order) and the Skia font provider on the UI thread. The
/// browser has no system fonts; the package supplies every face it renders.
pub fn install_fonts(fonts: Vec<Vec<u8>>) -> Result<(), HostError> {
    let provider = SkiaFontProvider::load_default()?;
    reset_font_cache();
    install_font_provider(Arc::new(provider));
    install_font_source(FontSource::committed(fonts));
    Ok(())
}

/// Browser host failures.
#[derive(Debug)]
pub enum HostError {
    /// The Skia backend failed to load or draw.
    Skia(GfxError),
    /// The content could not be attached to the content root.
    LiveTree(LiveTreeError),
    /// The dispatcher failed to pump.
    Dispatch(DispatchError),
    /// Layout did not settle.
    Layout(LayoutError),
    /// A size or scale outside the T-10-03 limits.
    InvalidSize(String),
    /// A browser timestamp that is not a finite, nonnegative millisecond value.
    InvalidTime(f64),
    /// `window_input` refused an event.
    Input(String),
    /// A committed package asset is missing or does not match (10-04-3).
    Assets(String),
    /// A deterministic case did not settle within [`CASE_MAX_SETTLE_FRAMES`] frames.
    NotIdle,
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HostError::Skia(error) => write!(f, "skia: {error}"),
            HostError::LiveTree(error) => write!(f, "live tree: {error}"),
            HostError::Dispatch(error) => write!(f, "dispatch: {error:?}"),
            HostError::Layout(error) => write!(f, "layout: {error}"),
            HostError::InvalidSize(what) => write!(f, "invalid size: {what}"),
            HostError::InvalidTime(ms) => write!(f, "invalid browser time: {ms}"),
            HostError::Input(error) => write!(f, "input: {error}"),
            HostError::Assets(error) => write!(f, "assets: {error}"),
            HostError::NotIdle => write!(f, "the content did not settle within {CASE_MAX_SETTLE_FRAMES} frames"),
        }
    }
}

impl std::error::Error for HostError {}

impl From<GfxError> for HostError {
    fn from(error: GfxError) -> Self {
        HostError::Skia(error)
    }
}

impl From<LiveTreeError> for HostError {
    fn from(error: LiveTreeError) -> Self {
        HostError::LiveTree(error)
    }
}

impl From<DispatchError> for HostError {
    fn from(error: DispatchError) -> Self {
        HostError::Dispatch(error)
    }
}

impl From<LayoutError> for HostError {
    fn from(error: LayoutError) -> Self {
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

/// The renderer presenting frames. The values cross the export boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    /// The production raster target; the page copies its straight RGBA into the 2D canvas.
    Raster = 1,
    /// Ganesh over the page's WebGL2 canvas (`#uno-gl`).
    WebGl = 2,
}

/// What comes next, after a [`BrowserHost::drain`] or for a [`BrowserHost::next`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrainResult {
    /// The content needs a frame.
    pub dirty: bool,
    /// [`delay_ms`] of the next dispatcher or animation deadline. An animation that is due now is
    /// not in it, or the page would queue drain after drain: `dirty` asks for the frame that ticks it.
    pub delay_ms: f64,
}

/// The single-threaded browser host: the shared driver, graphics factory and the raster target the
/// frame is replayed into.
pub struct BrowserHost {
    driver: Rc<HostDriver>,
    factory: SkiaDrawingFactory,
    target: Option<Box<dyn SoftwareRenderTarget>>,
    size_px: (u32, u32),
    pixels: Vec<u8>,
    now_ns: u64,
    /// The time of the last [`BrowserHost::next`].
    asked_ns: u64,
    frames: u32,
    /// The page asked for WebGL; raster is used while it is unavailable or lost.
    prefer_gl: bool,
    gl: Option<webgl::GlSurface>,
    /// Bumped whenever the presenting surface changes; stale GPU work never crosses it.
    generation: u32,
    /// Also read WebGL frames back into `pixels` (evidence; raster always fills them).
    capture: bool,
    presented_size: (u32, u32),
}

impl BrowserHost {
    /// Creates the host for a `width_dip` x `height_dip` logical canvas at `scale` (the browser's
    /// devicePixelRatio). Validates the backing size before anything is allocated.
    pub fn new(width_dip: f64, height_dip: f64, scale: f64) -> Result<BrowserHost, HostError> {
        let size_px = backing_size(width_dip, height_dip, scale)?;
        // D-02: a fixed light provider before any content is built, like `HeadlessHost::new` and
        // the Win32 host's `apply_platform_system_settings` (before `make_app`). Without one,
        // `system_resource` resolves nothing, so the Fluent theme's `{ThemeResource
        // SystemAccentColor*}` accent brushes paint transparent on first launch (F1, 10-05 Task 1
        // human check); an app (the catalog's Settings page) can still replace the provider later.
        uno_styling::framework_theming::install_system_settings(Arc::new(
            uno_styling::framework_theming::FixedSystemSettings::light(),
        ));
        let factory = SkiaDrawingFactory::load_default()?;
        let dispatcher = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: signal_wake,
            request_frame: signal_frame,
        });
        let driver = Rc::new(HostDriver::new(dispatcher));
        driver.content_root().set_host_window(HOST_WINDOW_TOKEN);
        input::install_services();
        assets::forget_requests();
        uno_element::window::install_window_factory();
        uno_imaging::install_image_decoder(factory.create_image_decoder());
        let mut host = BrowserHost {
            driver,
            factory,
            target: None,
            size_px,
            pixels: Vec::new(),
            now_ns: 0,
            asked_ns: 0,
            frames: 0,
            prefer_gl: false,
            gl: None,
            generation: 0,
            capture: false,
            presented_size: (0, 0),
        };
        host.set_metrics(width_dip, height_dip, scale, size_px);
        Ok(host)
    }

    /// The hosted content root.
    pub fn content_root(&self) -> &ContentRoot {
        self.driver.content_root()
    }

    /// The production graphics factory the frames are drawn with.
    pub fn drawing_factory(&self) -> &SkiaDrawingFactory {
        &self.factory
    }

    /// Sets the window content (the content root's root visual) and asks for a frame.
    pub fn set_content(&mut self, content: Strong<DependencyObject>) -> Result<(), HostError> {
        self.driver.content_root().set_root_visual(Some(content))?;
        raise_signals(SIGNAL_FRAME);
        Ok(())
    }

    /// Advances the host clock to `now_ms`, clamping a stale browser timestamp to the last one.
    fn advance(&mut self, now_ms: f64) -> Result<u64, HostError> {
        let now = ms_to_ns(now_ms).ok_or(HostError::InvalidTime(now_ms))?;
        self.now_ns = self.now_ns.max(now);
        Ok(self.now_ns)
    }

    /// Runs posted work and due timers without drawing.
    pub fn drain(&mut self, now_ms: f64) -> Result<DrainResult, HostError> {
        let now = self.advance(now_ms)?;
        let next = self.driver.drain(now)?;
        Ok(self.answer(next, now))
    }

    /// What [`drain`](Self::drain) would answer at `now_ms`, without running anything. The page asks
    /// after each call that can have posted work or started or stopped a timer. The host clock stays
    /// where it is, because the time of the next animation frame can be a little earlier than
    /// `now_ms`; only a [`resize`](Self::resize) takes the time over.
    pub fn next(&mut self, now_ms: f64) -> Result<DrainResult, HostError> {
        let asked = ms_to_ns(now_ms).ok_or(HostError::InvalidTime(now_ms))?;
        self.asked_ns = self.asked_ns.max(asked);
        let now = self.now_ns.max(asked);
        Ok(self.answer(self.driver.next(now), now))
    }

    /// Asks the page for the frame that is due and gives it the delay until the next wake.
    fn answer(&self, next: Next, now: u64) -> DrainResult {
        if next.draw {
            raise_signals(SIGNAL_FRAME);
        }
        DrainResult { dirty: next.draw, delay_ms: delay_ms(next.wake_at_ns, now) }
    }

    /// Asks the page for what is due after a call that has no delay as its result.
    fn signal(&self, next: Next, now: u64) {
        if self.answer(next, now).delay_ms == 0.0 {
            raise_signals(SIGNAL_WAKE);
        }
    }

    /// One browser frame: pump, take the frame snapshot, replay it into the raster target and
    /// keep the straight-RGBA pixels for presentation. Rechecks deadlines afterwards and raises
    /// [`SIGNAL_WAKE`] for work that became due. Returns the presented frame number (from 1).
    pub fn frame(&mut self, now_ms: f64) -> Result<u32, HostError> {
        let now = self.advance(now_ms)?;
        // Live frames clear to the root visual background, as the Win32 host does, so content
        // without its own background never shows the page behind the canvas.
        let uno_types::Color { a, r, g, b } = uno_styling::framework_theming::root_visual_background();
        self.frame_at(now, u32::from_be_bytes([a, r, g, b]))
    }

    /// [`frame`](Self::frame) at host time `now` (nanoseconds, already on the host clock), cleared
    /// to `clear` (ARGB) before the snapshot is replayed.
    fn frame_at(&mut self, now: u64, clear: u32) -> Result<u32, HostError> {
        self.driver.drain(now)?;
        self.driver.begin_frame();
        let drawn = self.commit_and_replay(now, clear);
        let outcome = if drawn.is_ok() { FrameOutcome::Shown } else { FrameOutcome::Later };
        // The driver hears of an error first, or it would wait for this frame for good.
        let next = self.driver.finished(outcome, now);
        self.signal(next, now);
        drawn?;
        self.presented_size = self.size_px;
        self.frames = self.frames.saturating_add(1);
        Ok(self.frames)
    }

    fn commit_and_replay(&mut self, now: u64, clear: u32) -> Result<(), HostError> {
        let snapshot = self.driver.frame(now, &self.factory, 0)?;
        if let Some(gl) = self.gl.as_mut() {
            match gl.render(&snapshot, self.size_px, self.capture, clear) {
                Ok(pixels) => self.pixels = pixels,
                // Failure after acquisition: this same frame presents raster.
                Err(reason) => self.drop_gl(&format!("WebGL frame failed: {reason}")),
            }
        }
        if self.gl.is_none() {
            if self.target.is_none() {
                self.target =
                    Some(self.factory.create_software_target(self.size_px.0, self.size_px.1)?);
            }
            let target = self.target.as_mut().expect("target created above");
            let session = target.session();
            session.clear(clear);
            replay(&snapshot, session);
            self.pixels = target.read_pixels();
        }
        Ok(())
    }

    /// Resizes the canvas. The next frame allocates a target of the new backing size. It has no time
    /// of its own, so a timer that a handler of the app starts counts from the last
    /// [`next`](Self::next).
    pub fn resize(&mut self, width_dip: f64, height_dip: f64, scale: f64) -> Result<(), HostError> {
        let size_px = backing_size(width_dip, height_dip, scale)?;
        self.now_ns = self.now_ns.max(self.asked_ns);
        self.set_metrics(width_dip, height_dip, scale, size_px);
        raise_signals(SIGNAL_FRAME);
        Ok(())
    }

    /// Takes over a size and a scale that [`backing_size`] accepted.
    fn set_metrics(&mut self, width_dip: f64, height_dip: f64, scale: f64, size_px: (u32, u32)) {
        if size_px != self.size_px {
            self.size_px = size_px;
            self.target = None;
        }
        // Before the app hears of it.
        uno_imaging::set_display_scale(scale);
        input::set_display(size_px, scale);
        let size = SizeF { width: width_dip as f32, height: height_dip as f32 };
        self.driver.set_metrics(size, scale as f32, self.now_ns);
    }

    /// Records page visibility. Becoming visible asks for one fresh drain and frame.
    pub fn set_visible(&mut self, visible: bool) {
        if visible && !self.is_visible() {
            raise_signals(SIGNAL_WAKE | SIGNAL_FRAME);
        }
        self.driver.set_visible(visible);
    }

    /// Whether the page is visible.
    pub fn is_visible(&self) -> bool {
        self.driver.is_visible()
    }

    /// Ends the app ([`HostDriver::end`]) and lets go of the host. Another one can start after it on
    /// the same thread.
    pub fn end(self) {
        self.driver.end(self.now_ns.max(self.asked_ns));
    }

    /// The last presented frame: straight RGBA8, tightly packed, `frame_size()` pixels. Empty
    /// for a WebGL frame unless [`set_capture`](Self::set_capture) is on.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The backing size, in device pixels, of the last presented frame (zero before the first).
    pub fn frame_size(&self) -> (u32, u32) {
        self.presented_size
    }

    /// The renderer that presents the next frame.
    pub fn backend(&self) -> Backend {
        if self.gl.is_some() { Backend::WebGl } else { Backend::Raster }
    }

    /// The surface generation; it changes whenever the presenting surface does.
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// Reads WebGL frames back into [`pixels`](Self::pixels) before the buffer is discarded.
    pub fn set_capture(&mut self, capture: bool) {
        self.capture = capture;
    }

    /// Selects the renderer: raster, or WebGL2 when it can be acquired (raster otherwise, with
    /// a diagnostic). Returns the renderer actually in use and asks for a full frame.
    pub fn set_backend(&mut self, prefer_gl: bool) -> Backend {
        self.prefer_gl = prefer_gl;
        if !prefer_gl {
            // Deliberate switch: the context is live, so GPU resources are released normally.
            if self.gl.take().is_some() {
                self.generation = self.generation.wrapping_add(1);
            }
        } else if self.gl.is_none() {
            self.attach_gl();
        }
        raise_signals(SIGNAL_FRAME);
        self.backend()
    }

    /// The page reported `webglcontextlost`: abandon the GPU state without touching the lost
    /// context and present raster from the same content root.
    pub fn context_lost(&mut self) -> Backend {
        self.drop_gl("WebGL context lost");
        raise_signals(SIGNAL_FRAME);
        self.backend()
    }

    /// The page reported `webglcontextrestored`: rebuild the GPU state if WebGL is wanted and
    /// repaint everything. A failed rebuild keeps raster and reports why.
    pub fn context_restored(&mut self) -> Backend {
        if self.prefer_gl && self.gl.is_none() {
            self.attach_gl();
        }
        raise_signals(SIGNAL_FRAME);
        self.backend()
    }

    /// WebGL facts for evidence: 0 interface (1 native, 2 assembled), 1 FBO, 2 samples,
    /// 3 stencil bits, 4 width, 5 height. `-1` without WebGL.
    pub fn gl_info(&self, field: u32) -> i32 {
        self.gl.as_ref().map_or(-1, |gl| gl.info(field))
    }

    fn attach_gl(&mut self) {
        match webgl::GlSurface::create(&self.factory, self.size_px) {
            Ok(gl) => {
                self.gl = Some(gl);
                self.generation = self.generation.wrapping_add(1);
            }
            Err(reason) => surface_diagnostic(&format!("WebGL unavailable: {reason}")),
        }
    }

    /// Abandons the GPU state first (no call reaches a lost or failed context), then drops it.
    fn drop_gl(&mut self, reason: &str) {
        if let Some(mut gl) = self.gl.take() {
            gl.abandon();
            self.generation = self.generation.wrapping_add(1);
            surface_diagnostic(reason);
        } // the abandoned surface drops here
    }

    /// Frames presented so far.
    pub fn frames(&self) -> u32 {
        self.frames
    }
}

/// Deterministic case driving (10-05-2): the headless host's fake clock and transparent clear, so a
/// browser capture runs the same frames and input timestamps as the Desktop golden capture. Frames advance the clock
/// by [`CASE_FRAME_STEP_NS`]; each synthetic pointer event by [`CASE_INPUT_STEP_NS`].
pub const CASE_FRAME_STEP_NS: u64 = 16_666_667;
/// Fake-clock step per synthetic pointer event (Uno's injection step).
pub const CASE_INPUT_STEP_NS: u64 = 1_000_000;
/// Frame budget for [`BrowserHost::case_settle`].
pub const CASE_MAX_SETTLE_FRAMES: u32 = 600;

/// A synthetic mouse action for [`BrowserHost::case_pointer`] (pointer 1, left button).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CasePointer {
    /// Moves without contact (PointerOver).
    Move,
    /// Presses the left button.
    Down,
    /// Releases it.
    Up,
}

impl BrowserHost {
    /// The host clock in nanoseconds (the last browser time, or the case fake clock).
    pub fn clock_ns(&self) -> u64 {
        self.now_ns
    }

    /// Pumps and renders on the fake clock until the content is idle: no posted work or timers,
    /// clean layout and no brush transitions (the headless host's `run_until_idle`).
    pub fn case_settle(&mut self) -> Result<(), HostError> {
        for _ in 0..CASE_MAX_SETTLE_FRAMES {
            self.frame_at(self.now_ns, 0)?;
            if self.driver.queue().next_wake().is_none()
                && composition_target::layout_is_clean(self.driver.content_root())
                && !uno_element::simple_transitions::has_active_brush_transitions()
            {
                return Ok(());
            }
            self.now_ns += CASE_FRAME_STEP_NS;
        }
        Err(HostError::NotIdle)
    }

    /// Pumps and renders `frames` frames on the fake clock (the headless host's `pump_frames`).
    pub fn case_frames(&mut self, frames: u32) -> Result<(), HostError> {
        for _ in 0..frames {
            self.frame_at(self.now_ns, 0)?;
            self.now_ns += CASE_FRAME_STEP_NS;
        }
        Ok(())
    }

    /// The window `Activated` event at timestamp 0, routed without pumping.
    pub fn case_activate(&mut self) -> Result<(), HostError> {
        let event = InputEvent::new(InputKind::Activated, 0);
        window_input(self.driver.content_root(), &event).map(|_| ()).map_err(|e| HostError::Input(e.to_string()))
    }

    /// One synthetic mouse event at `(x, y)` window DIPs, stamped with the fake clock, which then
    /// advances by [`CASE_INPUT_STEP_NS`]; routed without pumping, as the headless helpers do.
    pub fn case_pointer(&mut self, action: CasePointer, x: f64, y: f64) -> Result<(), HostError> {
        let hover = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
        let (kind, flags) = match action {
            CasePointer::Move => (InputKind::PointerMove, hover),
            CasePointer::Down => (InputKind::PointerDown, hover | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON),
            CasePointer::Up => (InputKind::PointerUp, hover),
        };
        let event = InputEvent::new(kind, self.now_ns)
            .with_pointer(1, PointerDeviceKind::Mouse, x, y)
            .with_flags(flags)
            .with_wheel_delta(0);
        self.now_ns += CASE_INPUT_STEP_NS;
        window_input(self.driver.content_root(), &event).map(|_| ()).map_err(|e| HostError::Input(e.to_string()))
    }
}

/// Reports a surface fallback once on stderr (the page's console).
fn surface_diagnostic(reason: &str) {
    eprintln!("uno-host-wasm: surface: {reason}; presenting raster");
}

/// Desktop builds have no WebGL: acquisition always fails, so the host presents raster.
#[cfg(not(target_os = "emscripten"))]
mod webgl {
    use uno_composition::FrameSnapshot;
    use uno_gfx_skia::SkiaDrawingFactory;

    pub(crate) enum GlSurface {}

    impl GlSurface {
        pub(crate) fn create(_: &SkiaDrawingFactory, _: (u32, u32)) -> Result<GlSurface, String> {
            Err("WebGL is browser-only".to_string())
        }

        pub(crate) fn render(&mut self, _: &FrameSnapshot, _: (u32, u32), _: bool, _: u32) -> Result<Vec<u8>, String> {
            match *self {}
        }

        pub(crate) fn abandon(&mut self) {
            match *self {}
        }

        pub(crate) fn info(&self, _: u32) -> i32 {
            match *self {}
        }
    }
}

/// One Emscripten-registered WebGL2 context on `#uno-gl` (stencil, no MSAA) and the Ganesh
/// target over its default framebuffer.
#[cfg(target_os = "emscripten")]
mod webgl {
    use std::ffi::{CStr, c_char, c_void};

    use uno_composition::FrameSnapshot;
    use uno_composition::frame_snapshot::replay;
    use uno_gfx::GlRenderTarget;
    use uno_gfx_skia::{SkiaDrawingFactory, SkiaGlTarget};

    const CANVAS: &CStr = c"#uno-gl";
    const GL_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
    const GL_SAMPLES: u32 = 0x80A9;
    const GL_STENCIL_BITS: u32 = 0x0D57;

    /// `EmscriptenWebGLContextAttributes` (html5_webgl.h of the pinned pack).
    #[repr(C)]
    #[derive(Default)]
    struct Attributes {
        alpha: bool,
        depth: bool,
        stencil: bool,
        antialias: bool,
        premultiplied_alpha: bool,
        preserve_drawing_buffer: bool,
        power_preference: i32,
        fail_if_major_performance_caveat: bool,
        major_version: i32,
        minor_version: i32,
        enable_extensions_by_default: bool,
        explicit_swap_control: bool,
        proxy_context_to_main_thread: i32,
        render_via_offscreen_back_buffer: bool,
        desynchronized: bool,
    }

    unsafe extern "C" {
        fn emscripten_webgl_init_context_attributes(attributes: *mut Attributes);
        fn emscripten_webgl_create_context(target: *const c_char, attributes: *const Attributes) -> usize;
        fn emscripten_webgl_make_context_current(context: usize) -> i32;
        fn emscripten_webgl_enable_extension(context: usize, extension: *const c_char) -> bool;
        fn emscripten_webgl_destroy_context(context: usize) -> i32;
        fn emscripten_is_webgl_context_lost(context: usize) -> bool;
        fn emscripten_webgl_get_proc_address(name: *const c_char) -> *mut c_void;
        fn emscripten_set_canvas_element_size(target: *const c_char, width: i32, height: i32) -> i32;
        fn glGetIntegerv(name: u32, data: *mut i32);
    }

    /// The Emscripten resolver for the WebGL assembler fallback.
    extern "C" fn resolve(name: *const c_char, _: *mut c_void) -> *const c_void {
        // SAFETY: name is a NUL-terminated GL function name from Skia.
        unsafe { emscripten_webgl_get_proc_address(name) }.cast_const()
    }

    fn integer(name: u32) -> i32 {
        let mut value = 0;
        // SAFETY: a single-integer query on the current context.
        unsafe { glGetIntegerv(name, &mut value) };
        value
    }

    pub(crate) struct GlSurface {
        handle: usize,
        target: Option<SkiaGlTarget>,
        fbo: u32,
        samples: i32,
        stencil: i32,
        size: (u32, u32),
    }

    impl GlSurface {
        pub(crate) fn create(factory: &SkiaDrawingFactory, size: (u32, u32)) -> Result<GlSurface, String> {
            let mut attributes = Attributes::default();
            // SAFETY: fills the struct with Emscripten's defaults.
            unsafe { emscripten_webgl_init_context_attributes(&mut attributes) };
            attributes.alpha = true;
            attributes.depth = false;
            attributes.stencil = true;
            attributes.antialias = false;
            attributes.premultiplied_alpha = true;
            attributes.preserve_drawing_buffer = false;
            attributes.major_version = 2;
            attributes.minor_version = 0;
            // SAFETY: CANVAS is NUL-terminated and attributes is initialized.
            let handle = unsafe { emscripten_webgl_create_context(CANVAS.as_ptr(), &attributes) };
            if handle == 0 {
                return Err("no WebGL2 context on #uno-gl".to_string());
            }
            // From here on, dropping `surface` destroys the context handle.
            let mut surface = GlSurface { handle, target: None, fbo: 0, samples: 0, stencil: 0, size: (0, 0) };
            surface.make_current()?;
            // Emscripten lists WEBGL_debug_renderer_info in GL_EXTENSIONS without enabling it,
            // and Skia then queries UNMASKED_RENDERER_WEBGL; engines that follow the spec
            // (WebKit) reject that with INVALID_ENUM. Enable it before Skia reads the strings.
            // SAFETY: handle is the live, current context; the name is NUL-terminated.
            unsafe { emscripten_webgl_enable_extension(handle, c"WEBGL_debug_renderer_info".as_ptr()) };
            surface.resize(size)?;
            surface.fbo = u32::try_from(integer(GL_FRAMEBUFFER_BINDING)).unwrap_or(0);
            surface.samples = integer(GL_SAMPLES);
            surface.stencil = integer(GL_STENCIL_BITS);
            let target = factory
                .create_gl_target(resolve, std::ptr::null_mut())
                .map_err(|error| format!("Ganesh setup failed: {error}"))?;
            surface.target = Some(target);
            Ok(surface)
        }

        fn make_current(&self) -> Result<(), String> {
            // SAFETY: handle is a live Emscripten context handle.
            if unsafe { emscripten_webgl_make_context_current(self.handle) } != 0 {
                return Err("emscripten_webgl_make_context_current failed".to_string());
            }
            // SAFETY: as above.
            if unsafe { emscripten_is_webgl_context_lost(self.handle) } {
                return Err("the WebGL context is lost".to_string());
            }
            Ok(())
        }

        /// Sizes the canvas backing store (the drawing buffer) to the device-pixel size. The
        /// snapshot already carries the scale, so the surface is never scaled again.
        fn resize(&mut self, size: (u32, u32)) -> Result<(), String> {
            if size != self.size {
                // SAFETY: CANVAS is NUL-terminated; `backing_size` capped both sides.
                let result = unsafe { emscripten_set_canvas_element_size(CANVAS.as_ptr(), size.0 as i32, size.1 as i32) };
                if result != 0 {
                    return Err(format!("emscripten_set_canvas_element_size failed ({result})"));
                }
                self.size = size;
            }
            Ok(())
        }

        pub(crate) fn render(&mut self, snapshot: &FrameSnapshot, size: (u32, u32), capture: bool, clear: u32) -> Result<Vec<u8>, String> {
            self.make_current()?;
            self.resize(size)?;
            let (fbo, samples, stencil) = (self.fbo, self.samples, self.stencil);
            let target = self.target.as_mut().ok_or("no Ganesh target")?;
            let session = target.begin(size.0, size.1, fbo, samples, stencil).map_err(|e| e.to_string())?;
            session.clear(clear);
            replay(snapshot, session);
            target.flush();
            if capture { target.read_pixels().map_err(|e| e.to_string()) } else { Ok(Vec::new()) }
        }

        /// Abandons the Ganesh context so nothing after this touches GL.
        pub(crate) fn abandon(&mut self) {
            if let Some(target) = self.target.as_mut() {
                target.abandon();
            }
        }

        pub(crate) fn info(&self, field: u32) -> i32 {
            match field {
                0 => match self.target.as_ref().map(SkiaGlTarget::interface) {
                    Some("native-webgl") => 1,
                    Some(_) => 2,
                    None => 0,
                },
                1 => self.fbo as i32,
                2 => self.samples,
                3 => self.stencil,
                4 => self.size.0 as i32,
                5 => self.size.1 as i32,
                _ => -1,
            }
        }
    }

    impl Drop for GlSurface {
        fn drop(&mut self) {
            if let Some(target) = self.target.take() {
                // A live target releases its GPU resources on its own context first.
                if !target.is_abandoned() {
                    // SAFETY: handle is live.
                    unsafe { emscripten_webgl_make_context_current(self.handle) };
                }
                drop(target);
            }
            // SAFETY: handle is live and owned; no Ganesh state refers to it any more.
            unsafe { emscripten_webgl_destroy_context(self.handle) };
        }
    }
}

/// The one host of the page, which stays after `main` returned to the browser.
pub mod page {
    use std::cell::RefCell;

    use crate::BrowserHost;

    /// The host, and what runs after its end.
    type Slot = Option<(BrowserHost, fn())>;

    thread_local! {
        // Thread end: the thread of a page does not end (`-sEXIT_RUNTIME=0`).
        static HOST: RefCell<Slot> = const { RefCell::new(None) };
    }

    /// Makes a host with `make` and keeps it. A host that is there ends first: its end would take
    /// away what the app of the new one has made. `after_end` lets go of what the app itself keeps;
    /// it runs when the host is gone.
    pub fn retain<E>(make: impl FnOnce() -> Result<BrowserHost, E>, after_end: fn()) -> Result<(), E> {
        end();
        let host = make()?;
        HOST.set(Some((host, after_end)));
        Ok(())
    }

    /// Runs `f` with the host, or returns `None` before [`retain`] and after [`end`].
    pub fn with_host<R>(f: impl FnOnce(&mut BrowserHost) -> R) -> Option<R> {
        HOST.with_borrow_mut(|slot| slot.as_mut().map(|(host, _)| f(host)))
    }

    /// Ends the app and lets go of its host; without one it does nothing. The host leaves the slot
    /// first, so a handler of the app that comes back here finds no open borrow.
    pub fn end() {
        if let Some((host, after_end)) = HOST.take() {
            host.end();
            after_end();
        }
        crate::take_signals();
    }
}

/// The frozen JS-facing exports (contract v1).
///
/// | Export | Meaning |
/// |---|---|
/// | `uno_host_abi_version() -> u32` | `1` |
/// | `uno_frame(now_ms: f64) -> i32` | pump, snapshot, present; frame number, or `-1` on error |
/// | `uno_drain(now_ms: f64) -> f64` | run due work; `-1` idle, `0` due, else remaining ms; `-2` error |
/// | `uno_next(now_ms: f64) -> f64` | 15-06: the same answer as `uno_drain`, without running anything |
/// | `uno_signals() -> u32` | take [`SIGNAL_WAKE`] / [`SIGNAL_FRAME`] bits |
/// | `uno_visibility(visible: u32)` | page shown (nonzero) or hidden |
/// | `uno_resize(w_dip: f64, h_dip: f64, scale: f64) -> i32` | `0`, or `-1` on rejection |
/// | `uno_pixels_ptr() -> *const u8`, `uno_pixels_len() -> u32` | last frame, straight RGBA |
/// | `uno_frame_width() -> u32`, `uno_frame_height() -> u32` | last frame size in pixels |
/// | `uno_teardown()` | end the app, drop the host and clear its callbacks; the calls above then do nothing |
/// | `uno_start(scale: f64) -> i32` | 15-06, in the app (apps/catalog/src/browser.rs): start it again; `0` when there is a host |
/// | `uno_surface_set_backend(prefer_gl: u32) -> u32` | 10-02: request raster (0) or WebGL2 (1); returns the [`Backend`](crate::Backend) in use |
/// | `uno_surface_backend() -> u32`, `uno_surface_generation() -> u32` | renderer in use, surface generation |
/// | `uno_surface_lost() -> u32`, `uno_surface_restored() -> u32` | `webglcontextlost` / `webglcontextrestored`; renderer after |
/// | `uno_surface_capture(on: u32)` | also read WebGL frames back into the pixel buffer |
/// | `uno_surface_gl_info(field: u32) -> i32` | [`BrowserHost::gl_info`](crate::BrowserHost::gl_info) |
/// | `uno_diag_root() -> u32` | `diagnostic` only: identity of the content root's root visual |
/// | `uno_diagnostic_build() -> u32` | `diagnostic` feature only |
///
/// Times are monotonic milliseconds as `f64`; Rust converts them to nanoseconds once.
#[cfg(feature = "browser")]
pub mod browser {
    pub use crate::page::{end, retain, with_host};

    /// The contract version `uno_host_abi_version` reports.
    pub const ABI_VERSION: u32 = 1;

    fn report(what: &str, error: &dyn std::fmt::Display) {
        eprintln!("uno-host-wasm: {what}: {error}");
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_host_abi_version() -> u32 {
        ABI_VERSION
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_frame(now_ms: f64) -> i32 {
        match with_host(|host| host.frame(now_ms)) {
            Some(Ok(frame)) => i32::try_from(frame).unwrap_or(i32::MAX),
            Some(Err(error)) => {
                report("frame", &error);
                -1
            }
            None => -1,
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_drain(now_ms: f64) -> f64 {
        match with_host(|host| host.drain(now_ms)) {
            Some(Ok(result)) => result.delay_ms,
            Some(Err(error)) => {
                report("drain", &error);
                -2.0
            }
            None => -2.0,
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_next(now_ms: f64) -> f64 {
        match with_host(|host| host.next(now_ms)) {
            Some(Ok(result)) => result.delay_ms,
            Some(Err(error)) => {
                report("next", &error);
                -2.0
            }
            None => -2.0,
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_signals() -> u32 {
        crate::take_signals()
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_visibility(visible: u32) {
        with_host(|host| host.set_visible(visible != 0));
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_resize(width_dip: f64, height_dip: f64, scale: f64) -> i32 {
        match with_host(|host| host.resize(width_dip, height_dip, scale)) {
            Some(Ok(())) => 0,
            Some(Err(error)) => {
                report("resize", &error);
                -1
            }
            None => -1,
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_pixels_ptr() -> *const u8 {
        with_host(|host| host.pixels().as_ptr()).unwrap_or(std::ptr::null())
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_pixels_len() -> u32 {
        // `backing_size` caps the store at 128 MiB, so the length always fits.
        with_host(|host| host.pixels().len() as u32).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_frame_width() -> u32 {
        with_host(|host| host.frame_size().0).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_frame_height() -> u32 {
        with_host(|host| host.frame_size().1).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_surface_set_backend(prefer_gl: u32) -> u32 {
        with_host(|host| host.set_backend(prefer_gl != 0) as u32).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_surface_backend() -> u32 {
        with_host(|host| host.backend() as u32).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_surface_generation() -> u32 {
        with_host(|host| host.generation()).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_surface_lost() -> u32 {
        with_host(|host| host.context_lost() as u32).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_surface_restored() -> u32 {
        with_host(|host| host.context_restored() as u32).unwrap_or(0)
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_surface_capture(on: u32) {
        with_host(|host| host.set_capture(on != 0));
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_surface_gl_info(field: u32) -> i32 {
        with_host(|host| host.gl_info(field)).unwrap_or(-1)
    }

    /// Diagnostic packages only: the root visual's identity, so the runner can prove a surface
    /// change never replaced the tree. `0` without a root.
    #[cfg(feature = "diagnostic")]
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diag_root() -> u32 {
        with_host(|host| {
            host.content_root()
                .root_visual()
                .map_or(0, |root| &*root as *const uno_props::DependencyObject as usize as u32)
        })
        .unwrap_or(0)
    }

    /// `1` in diagnostic packages; public packages do not export it (the runner checks).
    #[cfg(feature = "diagnostic")]
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diagnostic_build() -> u32 {
        1
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_teardown() {
        end();
    }
}

#[cfg(test)]
mod tests {
    use uno_anim::{DoubleAnimation, Storyboard};
    use uno_element::{
        Border, Canvas, FrameworkElement, Panel, Popup, RectangleGeometry, RoutedEventArgs, UIElement,
        UIElementCollection,
    };
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{
        PROP_BORDER_BACKGROUND, PROP_BORDER_BACKGROUNDTRANSITION, PROP_DOUBLEANIMATION_FROM, PROP_DOUBLEANIMATION_TO,
        PROP_IMAGE_SOURCE, PROP_SOLIDCOLORBRUSH_COLOR, PROP_TIMELINE_BEGINTIME, PROP_TIMELINE_DURATION,
        PROP_TIMELINE_REPEATBEHAVIOR, PROP_UIELEMENT_CLIP, PROP_UIELEMENT_OPACITY,
    };
    use uno_props::{SolidColorBrush, StructValue, Value};
    use uno_types::{Color, Duration, RepeatBehavior};

    use super::*;

    #[test]
    fn browser_time_converts_once_and_rejects_bad_values() {
        assert_eq!(ms_to_ns(0.0), Some(0));
        assert_eq!(ms_to_ns(16.5), Some(16_500_000));
        assert_eq!(ms_to_ns(1_234.000_001), Some(1_234_000_001));
        assert_eq!(ms_to_ns(-1.0), None);
        assert_eq!(ms_to_ns(f64::NAN), None);
        assert_eq!(ms_to_ns(f64::INFINITY), None);
        assert_eq!(ms_to_ns(1e300), None);
    }

    #[test]
    fn deadlines_map_to_idle_due_or_remaining() {
        assert_eq!(delay_ms(None, 5), -1.0);
        assert_eq!(delay_ms(Some(5), 5), 0.0);
        assert_eq!(delay_ms(Some(4), 5), 0.0);
        assert_eq!(delay_ms(Some(2_500_000), 500_000), 2.0);
    }

    #[test]
    fn backing_size_applies_the_caps_before_allocation() {
        assert_eq!(backing_size(1024.0, 720.0, 1.0).unwrap(), (1024, 720));
        assert_eq!(backing_size(512.0, 360.0, 2.0).unwrap(), (1024, 720));
        assert!(backing_size(0.0, 720.0, 1.0).is_err());
        assert!(backing_size(1024.0, 720.0, f64::NAN).is_err());
        assert!(backing_size(8193.0, 1.0, 1.0).is_err());
        // 8192 x 8192 x 4 = 256 MiB > 128 MiB.
        assert!(backing_size(8192.0, 8192.0, 1.0).is_err());
        assert_eq!(backing_size(8192.0, 4096.0, 1.0).unwrap(), (8192, 4096));
    }

    #[test]
    fn signals_accumulate_until_taken() {
        take_signals();
        signal_wake(std::ptr::null_mut());
        signal_frame(std::ptr::null_mut());
        assert_eq!(take_signals(), SIGNAL_WAKE | SIGNAL_FRAME);
        assert_eq!(take_signals(), 0);
    }

    /// Desktop: the host pumps, replays an empty root into the production raster target and
    /// presents a transparent frame of the backing size; a stale timestamp is clamped.
    #[test]
    fn empty_root_presents_a_backing_size_frame() {
        let mut host = BrowserHost::new(64.0, 32.0, 2.0).expect("host");
        assert_eq!(host.frame_size(), (0, 0));
        assert_eq!(host.frame(16.0).expect("first frame"), 1);
        assert_eq!(host.frame_size(), (128, 64));
        assert_eq!(host.pixels().len(), 128 * 64 * 4);
        assert_eq!(host.frame(8.0).expect("stale timestamp is clamped"), 2);
        assert!(matches!(host.frame(f64::NAN), Err(HostError::InvalidTime(_))));
        let drained = host.drain(40.0).expect("drain");
        assert_eq!(drained.delay_ms, -1.0, "an empty root is idle");
    }

    /// Desktop has no WebGL: asking for it is an acquisition failure that keeps presenting
    /// raster from the same root; loss and restoration without GPU state change nothing.
    #[test]
    fn unavailable_webgl_presents_raster() {
        let mut host = BrowserHost::new(32.0, 16.0, 1.0).expect("host");
        assert_eq!(host.backend(), Backend::Raster);
        take_signals();
        assert_eq!(host.set_backend(true), Backend::Raster);
        assert_eq!(take_signals() & SIGNAL_FRAME, SIGNAL_FRAME, "a backend request asks for a full frame");
        assert_eq!(host.generation(), 0, "no surface was acquired");
        assert_eq!(host.gl_info(0), -1);
        assert_eq!(host.frame(1.0).expect("raster frame"), 1);
        assert_eq!(host.pixels().len(), 32 * 16 * 4);
        assert_eq!(host.context_lost(), Backend::Raster);
        assert_eq!(host.context_restored(), Backend::Raster);
        assert_eq!(host.frame(2.0).expect("raster frame"), 2);
        assert_eq!(host.frame_size(), (32, 16));
        assert_eq!(host.set_backend(false), Backend::Raster);
    }

    /// The case clock (10-05-2) follows the headless host's steps: a frame at the current time,
    /// then 16,666,667 ns per frame; 1 ms per synthetic pointer event; activation at time 0.
    #[test]
    fn case_clock_follows_the_headless_steps() {
        let mut host = BrowserHost::new(64.0, 32.0, 1.0).expect("host");
        host.set_content(uno_element::Canvas::create()).expect("content");
        host.case_settle().expect("an empty canvas settles");
        let settled = host.clock_ns();
        let frames = host.frames();
        assert!(frames >= 1, "settling renders");
        host.case_activate().expect("activation");
        assert_eq!(host.clock_ns(), settled, "activation carries timestamp 0 and does not advance");
        host.case_frames(3).expect("frames");
        assert_eq!((host.frames(), host.clock_ns()), (frames + 3, settled + 3 * CASE_FRAME_STEP_NS));
        host.case_pointer(CasePointer::Move, 8.0, 8.0).expect("move");
        host.case_pointer(CasePointer::Down, 8.0, 8.0).expect("press");
        host.case_pointer(CasePointer::Up, 8.0, 8.0).expect("release");
        assert_eq!(host.clock_ns(), settled + 3 * CASE_FRAME_STEP_NS + 3 * CASE_INPUT_STEP_NS);
        assert_eq!(host.frames(), frames + 3, "input renders nothing by itself");
        assert_eq!(host.pixels().len(), 64 * 32 * 4);
    }

    /// Live frames clear to the root visual background (WinUI `GetRootVisualBackground`), as the
    /// Win32 host does: white in Light, black in Dark, the window color in high contrast, so
    /// transparent content never shows the page behind the canvas. Case frames keep the headless
    /// host's transparent clear (the golden candidates are captured that way).
    #[test]
    fn live_frames_clear_to_the_root_visual_background() {
        use uno_styling::framework_theming::{FixedSystemSettings, install_system_settings};
        use uno_types::Color;
        let mut host = BrowserHost::new(8.0, 8.0, 1.0).expect("host");
        host.set_content(uno_element::Canvas::create()).expect("content");
        install_system_settings(Arc::new(FixedSystemSettings::dark()));
        host.frame(1.0).expect("dark frame");
        assert_eq!(&host.pixels()[..4], &[0, 0, 0, 255], "dark");
        install_system_settings(Arc::new(FixedSystemSettings::light()));
        host.frame(2.0).expect("light frame");
        assert_eq!(&host.pixels()[..4], &[255, 255, 255, 255], "light");
        let window = Color { a: 0x40, r: 0x12, g: 0x34, b: 0x56 };
        install_system_settings(Arc::new(FixedSystemSettings {
            high_contrast: true,
            palette: vec![("SystemColorWindowColor", window)],
            ..FixedSystemSettings::dark()
        }));
        host.frame(3.0).expect("high contrast frame");
        assert_eq!(&host.pixels()[..4], &[0x12, 0x34, 0x56, 255], "high contrast window color, opaque");
        host.case_frames(1).expect("case frame");
        assert_eq!(&host.pixels()[..4], &[0, 0, 0, 0], "case frames clear transparent");
    }

    /// F1 (10-05 Task 1 human check, reproduced in Edge 159 headless on the owner's build
    /// cfc0b5b8): `BrowserHost` used to create no system-settings provider, so the live shell's
    /// first launch resolved the Fluent Light accent brushes (`AccentFillColorDefaultBrush` ->
    /// `{ThemeResource SystemAccentColorDark1}`) to nothing — the accent fill and hyperlink text
    /// painted transparent (0 accent-fill pixels against 1819 in the committed reference). Like
    /// `HeadlessHost::new` (D-02) and the Win32 host (`apply_platform_system_settings` before
    /// `make_app`), the host installs a fixed light provider at creation, so accent resources
    /// resolve before any content is built.
    #[test]
    fn accent_theme_resources_resolve_before_the_first_frame() {
        let mut host = BrowserHost::new(8.0, 8.0, 1.0).expect("host");
        let brush = uno_props::SolidColorBrush::create();
        assert!(
            uno_styling::set_theme_resource(
                &brush,
                uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
                "SystemAccentColorDark1",
                uno_props::BaseSource::Local,
            ),
            "the accent key resolves before any content is built"
        );
        let border = uno_element::Border::create();
        border
            .set_value(
                uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_BORDER_BACKGROUND),
                uno_props::Value::Object(brush),
            )
            .expect("background");
        host.set_content(border).expect("content");
        host.frame(1.0).expect("first frame");
        // `SystemAccentColorDark1` of the default accent (0xFF0078D7): 0xFF005A9E.
        assert_eq!(&host.pixels()[..4], &[0x00, 0x5A, 0x9E, 0xFF], "the accent fill paints");
    }

    fn set(object: &DependencyObject, property: u32, value: Value) {
        object.set_value(PropertyIndex(property), value).expect("property");
    }

    fn opacity(element: &DependencyObject) -> f64 {
        match element.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) {
            Value::F64(value) => value,
            other => panic!("not a double: {other:?}"),
        }
    }

    /// A storyboard with one Opacity animation of `duration_ms` on `target`, and that animation.
    fn fade(target: &DependencyObject, from: f64, to: f64, duration_ms: i64) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
        let animation = DoubleAnimation::create();
        set(&animation, PROP_DOUBLEANIMATION_FROM, Value::F64(from));
        set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(to));
        set(&animation, PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(Duration::TimeSpan(duration_ms * 10_000))));
        Storyboard::set_target(&animation, target).expect("target");
        Storyboard::set_target_property(&animation, "Opacity").expect("target property");
        let storyboard = Storyboard::create();
        Storyboard::add_child(&storyboard, &animation).expect("child");
        (storyboard, animation)
    }

    fn repeat(timeline: &DependencyObject, behavior: RepeatBehavior) {
        set(timeline, PROP_TIMELINE_REPEATBEHAVIOR, Value::Struct(StructValue::RepeatBehavior(behavior)));
    }

    /// A host that shows a panel with one Border, after its first frame at time 0.
    fn host_with_border() -> (BrowserHost, Strong<DependencyObject>, Strong<DependencyObject>) {
        let mut host = BrowserHost::new(32.0, 32.0, 1.0).expect("host");
        let panel = Canvas::create();
        let children = Panel::children(&panel).expect("children");
        let border = Border::create();
        UIElementCollection::append(&children, Value::Object(border.clone())).expect("append");
        host.set_content(panel).expect("content");
        host.frame(0.0).expect("frame");
        take_signals();
        (host, children, border)
    }

    /// Renders at `now_ms` and returns whether the host then asks for another frame.
    fn frame_asks_again(host: &mut BrowserHost, now_ms: f64) -> bool {
        take_signals();
        host.frame(now_ms).expect("frame");
        take_signals() & SIGNAL_FRAME != 0
    }

    #[test]
    fn an_endless_storyboard_off_the_tree_leaves_the_host_idle_until_its_target_returns() {
        let (mut host, children, border) = host_with_border();
        let (storyboard, _) = fade(&border, 0.0, 1.0, 1000);
        repeat(&storyboard, RepeatBehavior::Forever);
        Storyboard::begin(&storyboard).expect("begin");
        assert!(frame_asks_again(&mut host, 16.0));
        assert!(frame_asks_again(&mut host, 116.0));
        assert!((opacity(&border) - 0.1).abs() < 0.001);

        UIElementCollection::clear(&children).expect("clear");
        for now_ms in [132.0, 148.0, 164.0] {
            host.frame(now_ms).expect("frame");
        }
        let parked = opacity(&border);
        assert!(!frame_asks_again(&mut host, 180.0), "nothing on the page moves");
        assert_eq!(host.drain(180.0).expect("drain").delay_ms, -1.0);
        assert_eq!(opacity(&border), parked);

        UIElementCollection::append(&children, Value::Object(border.clone())).expect("append");
        take_signals();
        host.drain(200.0).expect("drain");
        assert_ne!(take_signals() & SIGNAL_FRAME, 0, "the returned target asks for a frame");
        assert!(frame_asks_again(&mut host, 216.0));
        assert!((opacity(&border) - 0.2).abs() < 0.001, "it continues in phase");
        assert!(frame_asks_again(&mut host, 316.0));
        assert!((opacity(&border) - 0.3).abs() < 0.001);
    }

    thread_local! {
        static EVENTS: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    extern "C" fn on_loading(_: *mut std::ffi::c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        EVENTS.with(|events| events.borrow_mut().push("Loading"));
    }

    extern "C" fn on_loaded(_: *mut std::ffi::c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        EVENTS.with(|events| events.borrow_mut().push("Loaded"));
    }

    /// The page drains before its first frame. Loaded waits for that frame's layout (D-22).
    #[test]
    fn an_element_gets_loading_then_loaded_and_the_page_goes_idle() {
        let mut host = BrowserHost::new(32.0, 32.0, 1.0).expect("host");
        let border = Border::create();
        let null = std::ptr::null_mut();
        UIElement::add_handler(&border, FrameworkElement::LOADING, on_loading, null, None, false);
        UIElement::add_handler(&border, FrameworkElement::LOADED, on_loaded, null, None, false);
        host.set_content(border).expect("content");
        host.drain(0.0).expect("drain");
        assert!(EVENTS.take().is_empty(), "not laid out yet");
        host.frame(0.0).expect("frame");
        assert_eq!(EVENTS.take(), ["Loading", "Loaded"]);

        host.drain(16.0).expect("drain");
        assert!(!frame_asks_again(&mut host, 16.0), "settled");
        assert_eq!(host.drain(16.0).expect("drain").delay_ms, -1.0);
        assert!(EVENTS.take().is_empty(), "each once");
    }

    extern "C" fn begin_fade(_: *mut std::ffi::c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        Storyboard::begin(&fade(sender, 0.25, 1.0, 1000).0).expect("begin");
    }

    /// WinUI ticks the new timelines again after layout, so that a fade-in does not flash
    /// (xcpcore.cpp:6247-6270).
    #[test]
    fn a_storyboard_begun_by_a_loaded_handler_starts_in_that_frame() {
        let mut host = BrowserHost::new(32.0, 32.0, 1.0).expect("host");
        let border = Border::create();
        UIElement::add_handler(&border, FrameworkElement::LOADED, begin_fade, std::ptr::null_mut(), None, false);
        host.set_content(border.clone()).expect("content");
        assert!(frame_asks_again(&mut host, 16.0), "the fade is scheduled");
        assert_eq!(opacity(&border), 0.25);
        assert!(frame_asks_again(&mut host, 32.0));
        assert!((opacity(&border) - 0.262).abs() < 1e-6);
    }

    #[test]
    fn a_paused_storyboard_asks_for_no_frame() {
        let (mut host, _, border) = host_with_border();
        let (storyboard, _) = fade(&border, 0.0, 1.0, 1000);
        Storyboard::begin(&storyboard).expect("begin");
        assert!(frame_asks_again(&mut host, 16.0));
        Storyboard::pause(&storyboard).expect("pause");
        assert!(!frame_asks_again(&mut host, 116.0));
        assert_eq!(host.drain(116.0).expect("drain").delay_ms, -1.0);
    }

    #[test]
    fn a_running_storyboard_asks_for_every_frame_and_a_finished_one_holds_its_value_idle() {
        let (mut host, _, border) = host_with_border();
        let (storyboard, _) = fade(&border, 0.0, 0.5, 100);
        Storyboard::begin(&storyboard).expect("begin");
        for now_ms in [16.0, 32.0, 66.0, 110.0] {
            assert!(frame_asks_again(&mut host, now_ms), "{now_ms}");
        }
        assert!(!frame_asks_again(&mut host, 116.0), "it ended");
        assert_eq!(opacity(&border), 0.5);
        assert!(!frame_asks_again(&mut host, 132.0));
        assert_eq!(host.drain(132.0).expect("drain").delay_ms, -1.0);
        assert_eq!(opacity(&border), 0.5, "the end value holds");
    }

    /// Whether `drain` at `now_ms` asks for a frame, and the delay it returns.
    fn drain_asks(host: &mut BrowserHost, now_ms: f64) -> (bool, f64) {
        take_signals();
        let delay_ms = host.drain(now_ms).expect("drain").delay_ms;
        (take_signals() & SIGNAL_FRAME != 0, delay_ms)
    }

    /// Fades to 0.5 over 100 ms after a delay of 500 ms.
    fn delayed_fade(target: &DependencyObject) -> Strong<DependencyObject> {
        let (storyboard, _) = fade(target, 0.0, 0.5, 100);
        set(&storyboard, PROP_TIMELINE_BEGINTIME, Value::Struct(StructValue::TimeSpan(500 * 10_000)));
        storyboard
    }

    #[test]
    fn a_delayed_storyboard_waits_on_the_page_timer_and_starts_on_time() {
        let (mut host, _, border) = host_with_border();
        Storyboard::begin(&delayed_fade(&border)).expect("begin");
        assert!(drain_asks(&mut host, 0.0).0, "the tick that starts the clock");
        assert!(!frame_asks_again(&mut host, 16.0), "nothing moves during the delay");
        // The page passes 0 to reread the deadline after a frame; the host clock stays at 16.
        assert_eq!(drain_asks(&mut host, 0.0), (false, 500.0));
        assert_eq!(drain_asks(&mut host, 400.0), (false, 116.0));
        let (asks, delay_ms) = drain_asks(&mut host, 516.0);
        assert!(asks, "the animation is due");
        assert_ne!(delay_ms, 0.0, "0 would make the page drain in a loop until the frame");
        assert!(frame_asks_again(&mut host, 516.0));
        assert!(opacity(&border).abs() < 0.001);
        assert!(frame_asks_again(&mut host, 566.0));
        assert!((opacity(&border) - 0.25).abs() < 0.001);
        host.frame(616.0).expect("frame");
        assert_eq!(opacity(&border), 0.5);
        assert!(!frame_asks_again(&mut host, 632.0));
    }

    #[test]
    fn drain_returns_the_earlier_of_the_dispatcher_and_animation_deadlines() {
        let (mut host, _, border) = host_with_border();
        Storyboard::begin(&delayed_fade(&border)).expect("begin");
        host.frame(16.0).expect("frame");
        let timer = uno_dispatch::DispatcherQueueTimer::new();
        for (interval_ms, expected) in [(200, 200.0), (800, 500.0)] {
            timer.set_interval(interval_ms * 10_000).expect("interval");
            timer.start().expect("start");
            assert_eq!(drain_asks(&mut host, 16.0), (false, expected));
            timer.stop().expect("stop");
        }
    }

    #[test]
    fn beginning_and_resuming_a_storyboard_between_frames_asks_for_a_frame() {
        let (mut host, _, border) = host_with_border();
        assert_eq!(drain_asks(&mut host, 1.0), (false, -1.0), "idle");
        let (storyboard, _) = fade(&border, 0.0, 1.0, 1000);
        Storyboard::begin(&storyboard).expect("begin");
        assert_eq!(drain_asks(&mut host, 2.0), (true, -1.0));
        host.frame(16.0).expect("frame");
        Storyboard::pause(&storyboard).expect("pause");
        host.frame(32.0).expect("frame");
        assert_eq!(drain_asks(&mut host, 500.0), (false, -1.0), "paused");
        let paused = opacity(&border);
        Storyboard::resume(&storyboard).expect("resume");
        assert_eq!(drain_asks(&mut host, 501.0), (true, -1.0));
        assert!(frame_asks_again(&mut host, 516.0));
        assert!(frame_asks_again(&mut host, 616.0));
        assert!(opacity(&border) > paused);
    }

    #[test]
    fn a_brush_transition_asks_for_frames_until_it_ends() {
        let (mut host, _, border) = host_with_border();
        let brush = |color: Color| {
            let brush = SolidColorBrush::create();
            set(&brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color)));
            Value::Object(brush)
        };
        set(&border, PROP_BORDER_BACKGROUND, brush(Color { a: 255, r: 255, g: 0, b: 0 }));
        let transition = uno_element::BrushTransition::create();
        uno_element::BrushTransition::set_duration_ticks(&transition, 100 * 10_000).expect("duration");
        set(&border, PROP_BORDER_BACKGROUNDTRANSITION, Value::Object(transition));
        host.frame(16.0).expect("frame");
        set(&border, PROP_BORDER_BACKGROUND, brush(Color { a: 255, r: 0, g: 0, b: 255 }));
        for now_ms in [32.0, 64.0, 96.0] {
            assert!(frame_asks_again(&mut host, now_ms), "{now_ms}");
        }
        host.frame(148.0).expect("frame");
        assert!(!frame_asks_again(&mut host, 164.0));
        assert_eq!(host.drain(164.0).expect("drain").delay_ms, -1.0);
    }

    /// Runs frames until everything `host` shows is at rest, then returns the time.
    fn settle(host: &mut BrowserHost) -> f64 {
        for frame in 1..=5 {
            host.frame(f64::from(frame) * 16.0).expect("frame");
        }
        80.0
    }

    /// Shows `child` in an open popup of the panel that owns `children`.
    fn open_popup(children: &DependencyObject, child: &Strong<DependencyObject>, light_dismiss: bool) -> Strong<DependencyObject> {
        let popup = Popup::create();
        Popup::set_child(&popup, Some(child)).expect("popup child");
        Popup::set_is_light_dismiss_enabled(&popup, light_dismiss).expect("light dismiss");
        UIElementCollection::append(children, Value::Object(popup.clone())).expect("append");
        Popup::set_is_open(&popup, true).expect("open");
        popup
    }

    /// Has one timer tick apply `change` to `object` and nothing else. The tick must ask for
    /// exactly one frame, and the host must be idle again after it.
    fn assert_a_timer_change_draws_one_frame(host: &mut BrowserHost, object: &Strong<DependencyObject>, change: fn(&DependencyObject)) {
        type Change = (uno_dispatch::DispatcherQueueTimer, Strong<DependencyObject>, fn(&DependencyObject));
        thread_local! {
            static CHANGE: std::cell::RefCell<Option<Change>> = const { std::cell::RefCell::new(None) };
        }
        extern "C" fn tick(_: *mut c_void) {
            let (timer, object, change) = CHANGE.with(|slot| slot.borrow_mut().take()).expect("one tick");
            timer.stop().expect("stop");
            change(&object);
        }
        let now_ms = settle(host);
        let timer = uno_dispatch::DispatcherQueueTimer::new();
        timer.set_interval(100 * 10_000).expect("interval");
        timer.add_tick(tick, std::ptr::null_mut());
        timer.start().expect("start");
        CHANGE.with(|slot| *slot.borrow_mut() = Some((timer, object.clone(), change)));
        assert_eq!(drain_asks(host, now_ms), (false, 100.0), "only the timer is waiting");
        assert_eq!(drain_asks(host, now_ms + 100.0), (true, -1.0), "the tick changed what is on screen");
        assert!(!frame_asks_again(host, now_ms + 116.0), "one frame shows the change");
        assert_eq!(drain_asks(host, now_ms + 132.0), (false, -1.0), "idle again");
    }

    #[test]
    fn a_timer_that_changes_only_opacity_draws_one_frame() {
        let (mut host, _, border) = host_with_border();
        assert_a_timer_change_draws_one_frame(&mut host, &border, |border| set(border, PROP_UIELEMENT_OPACITY, Value::F64(0.5)));
    }

    #[test]
    fn a_timer_that_changes_a_brush_in_use_draws_one_frame() {
        let (mut host, _, border) = host_with_border();
        let brush = SolidColorBrush::create();
        set(&border, PROP_BORDER_BACKGROUND, Value::Object(brush.clone()));
        assert_a_timer_change_draws_one_frame(&mut host, &brush, |brush| {
            set(brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(Color { a: 255, r: 1, g: 2, b: 3 })));
        });
    }

    /// All an `ImageBrush` calls when its image arrives after the frame.
    #[test]
    fn a_timer_that_only_invalidates_rendering_draws_one_frame() {
        let (mut host, _, border) = host_with_border();
        assert_a_timer_change_draws_one_frame(&mut host, &border, UIElement::invalidate_render);
    }

    /// A clipped element is marked again after every sync, so it is never clean between frames.
    #[test]
    fn a_timer_that_changes_a_clipped_element_draws_one_frame() {
        let (mut host, children, border) = host_with_border();
        set(&border, PROP_UIELEMENT_CLIP, Value::Object(RectangleGeometry::create()));
        open_popup(&children, &Border::create(), false);
        assert_a_timer_change_draws_one_frame(&mut host, &border, |border| set(border, PROP_UIELEMENT_OPACITY, Value::F64(0.5)));
    }

    #[test]
    fn a_timer_that_changes_an_element_in_an_open_popup_draws_one_frame() {
        let (mut host, children, _) = host_with_border();
        let inside = Border::create();
        open_popup(&children, &inside, false);
        assert_a_timer_change_draws_one_frame(&mut host, &inside, |inside| set(inside, PROP_UIELEMENT_OPACITY, Value::F64(0.5)));
    }

    #[test]
    fn a_settled_tree_with_a_clip_and_an_open_popup_asks_for_no_frame() {
        let (mut host, children, border) = host_with_border();
        set(&border, PROP_UIELEMENT_CLIP, Value::Object(RectangleGeometry::create()));
        open_popup(&children, &Border::create(), false);
        let mut now_ms = settle(&mut host);
        for _ in 0..5 {
            now_ms += 16.0;
            assert_eq!(drain_asks(&mut host, now_ms), (false, -1.0), "{now_ms}");
            assert!(!frame_asks_again(&mut host, now_ms), "{now_ms}");
        }
    }

    #[test]
    fn a_rendering_handler_keeps_frames_coming_until_it_is_removed() {
        let (mut host, _, _) = host_with_border();
        let now_ms = settle(&mut host);
        let token = composition_target::add_rendering_handler(|_, _| {}, 0);
        assert!(drain_asks(&mut host, now_ms).0, "the first frame that raises Rendering");
        assert!(frame_asks_again(&mut host, now_ms + 16.0));
        assert!(frame_asks_again(&mut host, now_ms + 32.0));
        composition_target::remove_rendering_handler(token);
        assert!(!frame_asks_again(&mut host, now_ms + 48.0));
        assert_eq!(drain_asks(&mut host, now_ms + 64.0), (false, -1.0));
    }

    /// An animated GIF (`Image`): its frame timer changes only what is rendered.
    #[test]
    fn an_animated_gif_draws_its_next_frame_when_the_first_ends() {
        use uno_element::Image;
        let (mut host, children, _) = host_with_border();
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/assets/package/Assets/Formats/animated.gif");
        let gif: &'static [u8] = Box::leak(std::fs::read(file).expect("animated.gif").into_boxed_slice());
        assets::install_package(vec![("Assets/Formats/animated.gif", gif)]);
        let source = uno_imaging::BitmapImage::create();
        uno_imaging::BitmapImage::set_uri_source_from_string(&source, Some("ms-appx:///Assets/Formats/animated.gif"));
        let image = Image::create();
        set(&image, PROP_IMAGE_SOURCE, Value::Object(source));
        UIElementCollection::append(&children, Value::Object(image.clone())).expect("append");
        // The load probes one scale candidate per pump. The clock stands still, so the first GIF
        // frame starts at 16 ms.
        for _ in 0..64 {
            host.frame(16.0).expect("frame");
        }
        let frames = Image::frames(&image).expect("animated frames");
        let first_ms = uno_imaging::AnimatedFrames::from_image_frames(&frames).durations_ns()[0] as f64 / 1_000_000.0;
        assert!(!frame_asks_again(&mut host, 16.0), "settled");
        assert_eq!(drain_asks(&mut host, 16.0), (false, first_ms), "waiting for the frame's end");
        assert!(drain_asks(&mut host, 16.0 + first_ms).0, "the next GIF frame is due");
        assert_eq!(Image::frame_index(&image), 1);
        assert!(!frame_asks_again(&mut host, 16.0 + first_ms), "one frame shows it");
    }

    /// Only a storyboard that never ends is suspended off the tree: one that ends, by its length,
    /// by a RepeatBehavior duration around an endless child, or because it is empty, completes.
    #[test]
    fn storyboards_that_end_complete_off_the_tree() {
        thread_local! {
            static COMPLETED: Cell<u32> = const { Cell::new(0) };
        }
        extern "C" fn count(_: *mut c_void, _: &DependencyObject, _: &mut uno_props::RoutedEventArgs) {
            COMPLETED.with(|completed| completed.set(completed.get() + 1));
        }
        let mut host = BrowserHost::new(32.0, 32.0, 1.0).expect("host");
        let targets = [Border::create(), Border::create()];
        let (finite, _) = fade(&targets[0], 0.0, 0.5, 100);
        let (limited, endless_child) = fade(&targets[1], 0.0, 0.5, 10);
        repeat(&endless_child, RepeatBehavior::Forever);
        repeat(&limited, RepeatBehavior::Duration(100 * 10_000));
        let empty = Storyboard::create();
        repeat(&empty, RepeatBehavior::Forever);
        for storyboard in [&finite, &limited, &empty] {
            uno_anim::register_completed_callback(storyboard, count, std::ptr::null_mut(), None);
            Storyboard::begin(storyboard).expect("begin");
        }
        for now_ms in [16.0, 66.0, 116.0, 132.0] {
            host.frame(now_ms).expect("frame");
        }
        assert_eq!(COMPLETED.with(Cell::get), 3);
        assert_eq!(opacity(&targets[0]), 0.5);
        assert!(!frame_asks_again(&mut host, 148.0));
    }

    /// Zero, nonfinite and oversized resizes are rejected before allocation and leave the
    /// previous size presenting (T-10-04).
    #[test]
    fn bad_resizes_never_allocate() {
        let mut host = BrowserHost::new(32.0, 16.0, 2.0).expect("host");
        host.frame(1.0).expect("frame");
        for (w, h, s) in [(0.0, 16.0, 1.0), (32.0, 16.0, f64::NAN), (8192.0, 8192.0, 1.0), (32.0, f64::INFINITY, 1.0)] {
            assert!(host.resize(w, h, s).is_err(), "{w} x {h} at {s}");
        }
        host.frame(2.0).expect("frame");
        assert_eq!(host.frame_size(), (64, 32));
        host.resize(64.0, 16.0, 1.0).expect("growth");
        host.frame(3.0).expect("frame");
        assert_eq!((host.frame_size(), host.pixels().len()), ((64, 16), 64 * 16 * 4));
    }

    /// `Popup::OnXamlRootChanged`: a new window size closes open light-dismiss popups.
    #[test]
    fn a_new_size_closes_only_light_dismiss_popups() {
        let (mut host, children, _) = host_with_border();
        let plain = open_popup(&children, &Border::create(), false);
        let light_dismiss = open_popup(&children, &Border::create(), true);
        settle(&mut host);
        host.resize(32.0, 32.0, 1.0).expect("same size");
        assert!(Popup::is_open(&light_dismiss), "nothing changed");
        host.resize(48.0, 32.0, 1.0).expect("new size");
        assert!(!Popup::is_open(&light_dismiss));
        assert!(Popup::is_open(&plain));
    }
}

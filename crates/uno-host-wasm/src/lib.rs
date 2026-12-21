//! `uno-host-wasm`: the Rust-owned Emscripten browser host (APP-06, ADR 0002 path A).
//!
//! One thread, one [`ContentRoot`], one raster target from the production graphics adapter
//! ([`SkiaDrawingFactory`]). The browser supplies time as monotonic milliseconds; the host turns
//! it into nanoseconds once ([`ms_to_ns`]) and never reads a clock (D-18).
//!
//! The dispatcher's `wake`/`request_frame` callbacks only set signal bits ([`take_signals`]).
//! The JS bridge reads them after every call into the module and schedules the wake or frame
//! itself, so the module links no JS import. This is sound because the build is single-threaded:
//! every post happens inside a call the browser made.
//!
//! The `browser` feature adds the retained state and the frozen `uno_*` exports ([`browser`]).

use std::cell::Cell;
use std::ffi::c_void;
use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use uno_base::Strong;
use uno_composition::frame_snapshot::replay;
use uno_dispatch::{DispatchError, DispatcherQueue};
use uno_element::{ContentRoot, LayoutError, LiveTreeError, composition_target};
use uno_gfx::{DrawingFactory, GfxError, SoftwareRenderTarget};
use uno_gfx_skia::{SkiaDrawingFactory, SkiaFontProvider};
use uno_host::HostCallbacks;
use uno_props::DependencyObject;
use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};
use uno_types::SizeF;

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

/// What a [`BrowserHost::drain`] left behind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrainResult {
    /// The content needs a frame.
    pub dirty: bool,
    /// [`delay_ms`] of the next dispatcher deadline after the drain.
    pub delay_ms: f64,
}

/// The single-threaded browser host: dispatcher queue, content root, graphics factory and the
/// raster target the frame is replayed into.
pub struct BrowserHost {
    dispatcher: DispatcherQueue,
    root: Rc<ContentRoot>,
    factory: SkiaDrawingFactory,
    target: Option<Box<dyn SoftwareRenderTarget>>,
    size_px: (u32, u32),
    pixels: Vec<u8>,
    now_ns: u64,
    frames: u32,
    visible: bool,
}

impl BrowserHost {
    /// Creates the host for a `width_dip` x `height_dip` logical canvas at `scale` (the browser's
    /// devicePixelRatio). Validates the backing size before anything is allocated.
    pub fn new(width_dip: f64, height_dip: f64, scale: f64) -> Result<BrowserHost, HostError> {
        let size_px = backing_size(width_dip, height_dip, scale)?;
        let factory = SkiaDrawingFactory::load_default()?;
        let dispatcher = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: signal_wake,
            request_frame: signal_frame,
        });
        let root = Rc::new(ContentRoot::new());
        root.set_size(SizeF {
            width: width_dip as f32,
            height: height_dip as f32,
        });
        root.set_rasterization_scale(scale as f32);
        root.set_host_window(HOST_WINDOW_TOKEN);
        uno_element::window::install_window_factory();
        uno_imaging::install_image_decoder(factory.create_image_decoder());
        uno_imaging::set_display_scale(scale);
        Ok(BrowserHost {
            dispatcher,
            root,
            factory,
            target: None,
            size_px,
            pixels: Vec::new(),
            now_ns: 0,
            frames: 0,
            visible: true,
        })
    }

    /// The hosted content root.
    pub fn content_root(&self) -> &ContentRoot {
        &self.root
    }

    /// The production graphics factory the frames are drawn with.
    pub fn drawing_factory(&self) -> &SkiaDrawingFactory {
        &self.factory
    }

    /// Sets the window content (the content root's root visual) and asks for a frame.
    pub fn set_content(&mut self, content: Strong<DependencyObject>) -> Result<(), HostError> {
        self.root.set_root_visual(Some(content))?;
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
        let pump = self.dispatcher.pump(now)?;
        let dirty = pump.needs_frame || !composition_target::layout_is_clean(&self.root);
        if dirty {
            raise_signals(SIGNAL_FRAME);
        }
        Ok(DrainResult {
            dirty,
            delay_ms: delay_ms(pump.next_wake_ns, now),
        })
    }

    /// One browser frame: pump, take the frame snapshot, replay it into the raster target and
    /// keep the straight-RGBA pixels for presentation. Rechecks deadlines afterwards and raises
    /// [`SIGNAL_WAKE`] for work that became due. Returns the presented frame number (from 1).
    pub fn frame(&mut self, now_ms: f64) -> Result<u32, HostError> {
        let now = self.advance(now_ms)?;
        self.dispatcher.pump(now)?;
        let snapshot = composition_target::frame(&self.root, &self.factory, now)?;
        if self.target.is_none() {
            self.target = Some(self.factory.create_software_target(self.size_px.0, self.size_px.1)?);
        }
        let target = self.target.as_mut().expect("target created above");
        let session = target.session();
        session.clear(0);
        replay(&snapshot, session);
        self.pixels = target.read_pixels();
        self.frames = self.frames.saturating_add(1);
        if self.dispatcher.next_wake().is_some_and(|deadline| deadline <= now) {
            raise_signals(SIGNAL_WAKE);
        }
        if !composition_target::layout_is_clean(&self.root) {
            raise_signals(SIGNAL_FRAME);
        }
        Ok(self.frames)
    }

    /// Resizes the canvas. The next frame allocates a target of the new backing size.
    pub fn resize(&mut self, width_dip: f64, height_dip: f64, scale: f64) -> Result<(), HostError> {
        let size_px = backing_size(width_dip, height_dip, scale)?;
        self.root.set_size(SizeF {
            width: width_dip as f32,
            height: height_dip as f32,
        });
        self.root.set_rasterization_scale(scale as f32);
        uno_imaging::set_display_scale(scale);
        if size_px != self.size_px {
            self.size_px = size_px;
            self.target = None;
        }
        raise_signals(SIGNAL_FRAME);
        Ok(())
    }

    /// Records page visibility. Becoming visible asks for one fresh drain and frame.
    pub fn set_visible(&mut self, visible: bool) {
        if visible && !self.visible {
            raise_signals(SIGNAL_WAKE | SIGNAL_FRAME);
        }
        self.visible = visible;
    }

    /// Whether the page is visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// The last presented frame: straight RGBA8, tightly packed, `frame_size()` pixels.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// The backing size, in device pixels, of the last presented frame (zero before the first).
    pub fn frame_size(&self) -> (u32, u32) {
        if self.pixels.is_empty() { (0, 0) } else { self.size_px }
    }

    /// Frames presented so far.
    pub fn frames(&self) -> u32 {
        self.frames
    }
}

/// The retained browser state and the frozen JS-facing exports (contract v1).
///
/// | Export | Meaning |
/// |---|---|
/// | `uno_host_abi_version() -> u32` | `1` |
/// | `uno_frame(now_ms: f64) -> i32` | pump, snapshot, present; frame number, or `-1` on error |
/// | `uno_drain(now_ms: f64) -> f64` | run due work; `-1` idle, `0` due, else remaining ms; `-2` error |
/// | `uno_signals() -> u32` | take [`SIGNAL_WAKE`] / [`SIGNAL_FRAME`] bits |
/// | `uno_visibility(visible: u32)` | page shown (nonzero) or hidden |
/// | `uno_resize(w_dip: f64, h_dip: f64, scale: f64) -> i32` | `0`, or `-1` on rejection |
/// | `uno_pixels_ptr() -> *const u8`, `uno_pixels_len() -> u32` | last frame, straight RGBA |
/// | `uno_frame_width() -> u32`, `uno_frame_height() -> u32` | last frame size in pixels |
/// | `uno_teardown()` | drop the host and clear its callbacks |
/// | `uno_diagnostic_build() -> u32` | `diagnostic` feature only |
///
/// Times are monotonic milliseconds as `f64`; Rust converts them to nanoseconds once.
#[cfg(feature = "browser")]
pub mod browser {
    use std::cell::RefCell;

    use crate::BrowserHost;

    /// The contract version `uno_host_abi_version` reports.
    pub const ABI_VERSION: u32 = 1;

    thread_local! {
        /// App-lifetime host state, retained after `main` returns to the browser.
        static HOST: RefCell<Option<BrowserHost>> = const { RefCell::new(None) };
    }

    /// Retains `host` for the exports. Replaces (and drops) a previous host.
    pub fn retain(host: BrowserHost) {
        HOST.with(|slot| *slot.borrow_mut() = Some(host));
    }

    /// Runs `f` with the retained host, or returns `None` before [`retain`] / after teardown.
    pub fn with_host<R>(f: impl FnOnce(&mut BrowserHost) -> R) -> Option<R> {
        HOST.with(|slot| slot.borrow_mut().as_mut().map(f))
    }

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

    /// `1` in diagnostic packages; public packages do not export it (the runner checks).
    #[cfg(feature = "diagnostic")]
    #[unsafe(no_mangle)]
    pub extern "C" fn uno_diagnostic_build() -> u32 {
        1
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn uno_teardown() {
        HOST.with(|slot| slot.borrow_mut().take());
        crate::take_signals();
    }
}

#[cfg(test)]
mod tests {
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
}

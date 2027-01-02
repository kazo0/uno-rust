//! Reusable winit 0.30 Win32 host: pump integration, the SPIKE-04 `SetTimer` modal-loop
//! workaround and the UI-thread commit -> render-thread replay hand-off (D-04, D-06, APP-03).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/CompositionTarget.RenderScheduling.cs
//!   uno@2644c82a6f src/Uno.UI.Runtime.Win32/UI/Xaml/Window/Win32WindowWrapper.cs
//!     (core `Window` bound to the native window: title, activation, close, size)
//!
//! The `HostDriver` of uno-element decides when a frame is drawn and when the host wakes. This file
//! has the loop, the clock, the timer, the window and its surfaces, and [`Core::apply`] carries out
//! what the driver says.
//!
//! [`run_application`] is the D-05 launch path for a Win32 app: it installs the core `Window`
//! constructor, starts the `Application` subclass through `Application::start`, binds the
//! framework-owned core `Window` to an [`ElementHost`]'s content root, and connects the winit
//! window to it (title, `Activate` once the HWND exists, `SizeChanged` on resize, `Close` on a
//! close request; a `Closed` handler that sets `Handled` keeps the window open).
//!
//! The run functions can be called again after they returned, on the same thread (D-02). winit gives
//! one event loop to a process, so the first run makes it and the next ones use it again; [`end_run`]
//! takes everything else of a run along.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::mem::ManuallyDrop;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use uno_composition::FrameSnapshot;
use uno_dispatch::DispatcherQueue;
use uno_element::InputResult;
use uno_element::host_driver::{FrameOutcome, HostDriver, Next};
use uno_host::input_event::InputEvent;
use uno_host::HostCallbacks;
use glutin::config::Config;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_VSC, MapVirtualKeyW};
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyWindow, KillTimer, SetTimer};
use winit::application::ApplicationHandler;
use winit::error::EventLoopError;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{ModifiersState, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
use uno_base::Strong;
use uno_props::DependencyObject;
use winit::window::{Window, WindowId};

use crate::element_host::{ElementHost, ElementHostOptions};
use crate::host_services;
use crate::key_map::{self, PressedKeys};
use uno_host_winit::render_thread::{RenderEvent, RenderJob, RenderTarget, RenderThread};
use crate::surfaces::{GlSurface, RasterTarget, SoftwareSurface, create_gl_parts};
use crate::wndproc_hook;

/// Per-frame information the host passes to the embedder's frame callback.
#[derive(Clone, Copy, Debug)]
pub struct FrameInfo {
    /// The number that the frame gets when it is presented, from 1. The next call has the same
    /// number when this frame is not presented, because it was empty or its surface failed.
    pub frame: u64,
    /// Host clock in nanoseconds, since the first run of the process.
    pub now_ns: u64,
    /// Window client size in physical pixels.
    pub size_px: (u32, u32),
    /// Window DPI scale.
    pub scale: f32,
}

/// Embedder frame callback: build and commit a snapshot, or return `None` when nothing changed. The
/// host keeps the last snapshot, so `None` is right also when it has made the surface again.
pub type FrameCallback<A> = fn(&mut A, FrameInfo) -> Option<FrameSnapshot>;

/// Embedder input callback: deliver one host input event to the app's element tree. `window` is
/// the host window token (the `HWND` value).
pub type InputCallback<A> = fn(&mut A, u64, &InputEvent<'_>) -> Result<InputResult, String>;

trait FrameApp {
    fn frame(&mut self, info: FrameInfo) -> Option<FrameSnapshot>;
    fn input(&mut self, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String>;
}

struct AppAdapter<A> {
    state: A,
    frame: FrameCallback<A>,
    input: Option<InputCallback<A>>,
}

impl<A> FrameApp for AppAdapter<A> {
    fn frame(&mut self, info: FrameInfo) -> Option<FrameSnapshot> {
        (self.frame)(&mut self.state, info)
    }

    fn input(&mut self, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        match self.input {
            Some(input) => input(&mut self.state, window, event),
            None => Ok(InputResult::default()),
        }
    }
}

/// Injection point for the GL target, for tests and for the check on a real GPU: called on the
/// render thread with the attempt number (from 1) and the real result of the GL creation; what it
/// returns takes the place of that result.
pub type GlTargetHook =
    fn(u32, Result<Box<dyn RenderTarget>, String>) -> Result<Box<dyn RenderTarget>, String>;

/// Host configuration for [`run`].
#[derive(Clone, Debug)]
pub struct HostConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    /// Exit after this many presented frames.
    pub max_frames: Option<u64>,
    /// Write the last replayed frame as PNG from the render thread.
    pub capture_path: Option<PathBuf>,
    /// Also write the presented frame with this number ([`FrameInfo::frame`]) as PNG to the path.
    pub capture_at: Option<(u64, PathBuf)>,
    /// Use the GL context instead of the software softbuffer context.
    pub gl: bool,
    /// Replaces the result of the GL creation (see [`GlTargetHook`]). Only used with `gl`.
    pub gl_target: Option<GlTargetHook>,
    /// Print per-frame present timestamps (host clock) like SPIKE-04's pump log, and once with GL the
    /// function that tells about a reset of the graphics driver, or "none".
    pub log_presents: bool,
    /// Request the next frame as soon as one presents (the render target paces it), so the scene
    /// redraws continuously.
    pub continuous: bool,
    /// The new window takes the focus. `false` is for a window that nobody has asked for, as in a
    /// test: the person at the PC goes on typing where they were.
    pub activate: bool,
}

impl Default for HostConfig {
    fn default() -> Self {
        Self {
            title: "uno-host-win32".to_string(),
            width: 640,
            height: 400,
            max_frames: None,
            capture_path: None,
            capture_at: None,
            gl: false,
            gl_target: None,
            log_presents: false,
            continuous: false,
            activate: true,
        }
    }
}

#[derive(Clone, Debug)]
enum HostEvent {
    Wake,
    Rendered(RenderEvent),
}

extern "C" fn on_wake(ctx: *mut c_void) {
    // SAFETY: ctx is the leaked EventLoopProxy of `take_loop`; it lives for the process.
    let proxy = unsafe { &*(ctx as *const EventLoopProxy<HostEvent>) };
    let _ = proxy.send_event(HostEvent::Wake);
}

/// Notes that a frame has to be drawn. Not through `with_core`: a frame request raised from app code
/// that runs under the core borrow (input dispatch, dispatcher pump) would otherwise be dropped
/// (06-REVIEW WR-09).
fn owe_frame() {
    DRIVER.with(|driver| {
        if let Some(driver) = &*driver.borrow() {
            driver.owe_frame();
        }
    });
}

/// Asks for one frame, also while the core is borrowed.
fn request_frame() {
    owe_frame();
    REDRAW_WINDOW.with_borrow(|window| {
        if let Some(window) = window {
            window.request_redraw();
        }
    });
}

extern "C" fn on_request_frame(_: *mut c_void) {
    request_frame();
}

/// `HostServices::request_frame` entry: reuses the host's redraw path.
extern "C" fn on_services_frame(_: *mut c_void, _: u64) {
    request_frame();
}

/// Sink for the `WM_POINTER` hook (D-01): stamps the host clock and delivers the event to the app's
/// element tree.
extern "C" fn on_pointer(_: *mut c_void, event: &InputEvent<'_>) {
    with_core(|core| {
        let mut stamped = *event;
        stamped.timestamp_ns = core.now_ns();
        core.deliver_input(&stamped);
    });
}

fn notify_render(ctx: usize, event: RenderEvent) {
    // SAFETY: ctx is the leaked EventLoopProxy of `take_loop`; it lives for the process.
    let proxy = unsafe { &*(ctx as *const EventLoopProxy<HostEvent>) };
    let _ = proxy.send_event(HostEvent::Rendered(event));
}

/// The event loop of the process, and the way to it from other threads.
type Loop = (&'static mut EventLoop<HostEvent>, &'static EventLoopProxy<HostEvent>);

/// When the clock of all runs began. It goes on from one run to the next, so that no time which
/// something keeps lies in the future.
static CLOCK: OnceLock<Instant> = OnceLock::new();

thread_local! {
    /// The loop between two runs; a run has it for itself.
    static LOOP: Cell<Option<Loop>> = const { Cell::new(None) };
    /// The core `Window` `run_application` bound to this host (APP-01, D-06).
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static BOUND_WINDOW: ManuallyDrop<RefCell<Option<Strong<DependencyObject>>>> =
        const { ManuallyDrop::new(RefCell::new(None)) };
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`: a panic in the frame callback
    /// leaves [`run_with_input`] before it takes the core. The window stays then too, and the render thread
    /// waits for work until the process ends. Nobody waits for it: it has nothing of the app but pictures,
    /// and Windows ends the other threads of a process before the destructors of the last one run.
    static CORE: ManuallyDrop<RefCell<Option<Core>>> = const { ManuallyDrop::new(RefCell::new(None)) };
    /// The native window, outside `CORE`, so a frame request never needs the core borrow.
    /// Thread end: after a panic `CORE` has the window too, so it stays.
    static REDRAW_WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) };
    /// The driver of the run, outside `CORE` for the same reason.
    /// It is leaked when the thread ends, as `PENDING` in `event_manager.rs`.
    static DRIVER: ManuallyDrop<RefCell<Option<Rc<HostDriver>>>> = const { ManuallyDrop::new(RefCell::new(None)) };
    /// No [`ElementHost`] has taken the driver of the run yet.
    static DRIVER_IS_FREE: Cell<bool> = const { Cell::new(false) };
    static TIMER_ID: Cell<usize> = const { Cell::new(0) };
    /// See [`ignore_platform_settings`].
    static IGNORE_SETTINGS: Cell<bool> = const { Cell::new(false) };
}

/// Borrow the host core unless something up the stack already has it (re-entrancy from a
/// nested message loop): then skip, never panic.
fn with_core<R>(f: impl FnOnce(&mut Core) -> R) -> Option<R> {
    CORE.with(|cell| {
        cell.try_borrow_mut()
            .ok()
            .and_then(|mut guard| guard.as_mut().map(f))
    })
}

/// The driver of the run, once: the first [`ElementHost`] of a run is the content of its window.
pub(crate) fn take_driver() -> Option<Rc<HostDriver>> {
    if !DRIVER_IS_FREE.take() {
        return None;
    }
    DRIVER.with(|driver| driver.borrow().clone())
}

struct Core {
    /// Decides when a frame is drawn and when the host wakes.
    driver: Rc<HostDriver>,
    app: Box<dyn FrameApp>,
    config: HostConfig,
    proxy_ctx: usize,
    start: Instant,
    window: Option<Rc<Window>>,
    hwnd: Option<HWND>,
    /// `None`: software drawing failed and is made again at the end of the pause of the driver.
    surface: Option<SurfaceState>,
    /// The number of GL surfaces made for this window, also those that failed.
    gl_attempts: u32,
    /// The configuration of the first GL surface: a window takes one pixel format in its life.
    gl_config: Option<Config>,
    /// Frames presented on the present surface.
    surface_frames: u64,
    render: Option<RenderThread>,
    /// The render thread has a job and owes its event.
    rendering: bool,
    next_frame_id: u64,
    /// The last picture of the app, for a new surface when nothing changed.
    last_snapshot: Option<Arc<FrameSnapshot>>,
    presented: u64,
    last_present_ns: Option<u64>,
    /// Windows has given the window another scale, and the app has not got its `ScaleChanged` yet.
    scale_changed: bool,
    failed: Option<String>,
    /// The last error of a capture file, so that a run prints it once and not for each frame.
    capture_error: Option<String>,
    modifiers: ModifiersState,
    pressed_keys: PressedKeys,
}

enum SurfaceState {
    Software(SoftwareSurface),
    Gl,
}

/// What the host does with the surface: at the start, and after a fault (see [`next_step`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Make a GL surface.
    Gl,
    /// Draw in software.
    Software,
    /// Make the software surface again after a pause.
    Retry,
    /// End the run with the error.
    End,
}

/// Frames after which a GL surface that was made again counts as a first one.
const GOOD_FRAMES: u64 = 60;

/// The walk over the surfaces after a fault: GL, GL once more, software. `gl_attempt` is the number
/// of the GL surface that failed (from 1), `None` when it was software; `frames` were presented on
/// it; `bounded` is a run with `max_frames`, which must not hang.
fn next_step(gl_attempt: Option<u32>, frames: u64, bounded: bool) -> Step {
    match gl_attempt {
        Some(1) if frames > 0 => Step::Gl,
        Some(_) if frames >= GOOD_FRAMES => Step::Gl,
        Some(_) => Step::Software,
        None if bounded => Step::End,
        None => Step::Retry,
    }
}

/// Empty frames in a row that end a run with `max_frames`. With the pauses of the driver number
/// 20 comes 14 s after the first one: an app that starts slowly has its first picture by then.
const MAX_EMPTY_FRAMES: u32 = 20;

/// The last picture of the app for the window as it is now. The layout is that of the last picture:
/// where the window has grown it shows the background, until the app draws again.
fn repeated(last: &FrameSnapshot, info: FrameInfo) -> FrameSnapshot {
    FrameSnapshot { size_px: info.size_px, scale: info.scale, ..last.clone() }
}

impl Core {
    fn now_ns(&self) -> u64 {
        since(self.start)
    }

    /// Carries out what the driver says. In a modal loop of Windows (drag, resize) winit brings no
    /// `about_to_wait`, so each way that can change the answer calls this itself: a drain, an event
    /// and the end of a frame.
    fn apply(&self, next: Next) {
        if next.draw
            && let Some(window) = &self.window
        {
            window.request_redraw();
        }
        arm_timer(self.now_ns(), next.wake_at_ns);
    }

    /// The frame is done, or it cannot be made.
    fn finished(&self, outcome: FrameOutcome) {
        self.apply(self.driver.finished(outcome, self.now_ns()));
    }

    /// The window has this size in pixels and this scale now. The driver gets both at once, so the
    /// app hears of them once (`Window.SizeChanged`, `XamlRoot.Changed`, `DpiChanged`), and the
    /// display service and the images have the new scale before. Then the input callback gets the
    /// `ScaleChanged` that [`Core::scale_changed`] has kept: it finds nothing new.
    fn set_metrics(&mut self, size_px: (u32, u32), scale: f64, now: u64) {
        uno_imaging::set_display_scale(scale);
        let scale_px = scale as f32;
        self.driver.set_metrics(key_map::size_in_dips(size_px, scale_px), scale_px, now);
        if std::mem::take(&mut self.scale_changed)
            && let Some(event) = key_map::scale_event(scale, now)
        {
            self.deliver_input(&event);
        }
    }

    /// The window has a new size in pixels. The size 0 of a minimised window changes neither size nor
    /// scale.
    fn resize(&mut self, size_px: (u32, u32), scale: f64) {
        let now = self.now_ns();
        let event = key_map::resize_event(size_px.0, size_px.1, scale, now);
        self.driver.set_visible(event.is_some());
        if let Some(event) = event {
            self.set_metrics(size_px, scale, now);
            self.deliver_input(&event);
        }
    }

    /// Delivers one host input event to the app's element tree with the host window token.
    fn deliver_input(&mut self, event: &InputEvent<'_>) {
        let window = self.hwnd.map_or(0, |hwnd| hwnd as usize as u64);
        if let Err(error) = self.app.input(window, event) {
            eprintln!("input: {error}");
        }
        self.apply(self.driver.next(self.now_ns()));
    }

    /// Maps a winit key event to `KeyDown`/`KeyUp` and (on a press with text and no active IME
    /// composition) a following `Character` event (D-01, TREE-06).
    fn on_keyboard_input(&mut self, event: &KeyEvent) {
        let pressed = event.state == ElementState::Pressed;
        let state = self.modifiers;
        let modifiers = key_map::modifiers_bits(
            state.shift_key(),
            state.control_key(),
            state.alt_key(),
            state.super_key(),
        );
        let now = self.now_ns();
        let (key, scan_code, extended) = match event.physical_key {
            PhysicalKey::Code(code) => {
                let key = key_map::virtual_key(code);
                // SAFETY: MapVirtualKeyW is a pure translation of a virtual-key code; no pointers.
                let scan_code = if key == 0 {
                    0
                } else {
                    unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC) }
                };
                (key, scan_code, key_map::extended_key(code))
            }
            PhysicalKey::Unidentified(_) => (0, 0, false),
        };
        let key = if pressed { key_map::pressed_key(key, &event.logical_key) } else { key };
        let key_event =
            key_map::key_event_raw(key, pressed, event.repeat, scan_code, extended, modifiers, now);
        if pressed {
            self.pressed_keys.press(key, scan_code, extended);
        } else {
            self.pressed_keys.release(key);
        }
        self.deliver_input(&key_event);
        // What WM_CHAR carried. `event.text` leaves Ctrl out: "a" for Ctrl+A.
        if let Some(text) = event.text_with_all_modifiers().and_then(|text| {
            key_map::character_for_press(pressed, crate::ime::composition_open(), key, text)
        }) {
            let character = key_map::character_event(text, modifiers, now);
            self.deliver_input(&character);
        }
    }

    /// Runs what is due and gives the time now and the next wake time.
    fn pump(&mut self) -> (u64, Option<u64>) {
        let now = self.now_ns();
        let next = self.driver.drain(now).unwrap_or_else(|_| self.driver.next(now));
        self.apply(next);
        (now, next.wake_at_ns)
    }

    /// Creates the native window once; `Ok(true)` when this call created it.
    fn start(&mut self, el: &ActiveEventLoop) -> Result<bool, String> {
        if self.window.is_some() {
            return Ok(false);
        }
        let attrs = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(LogicalSize::new(self.config.width as f64, self.config.height as f64))
            .with_position(PhysicalPosition::new(POSITION.x, POSITION.y))
            .with_active(self.config.activate);
        let window = el.create_window(attrs).map_err(|e| format!("create window: {e}"))?;
        let window = Rc::new(window);
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(win32) = handle.as_raw()
        {
            self.hwnd = Some(win32.hwnd.get() as HWND);
        }
        REDRAW_WINDOW.with(|cell| *cell.borrow_mut() = Some(window.clone()));
        self.window = Some(window);
        self.render = Some(RenderThread::spawn(
            notify_render,
            self.proxy_ctx,
            self.config.capture_path.clone(),
        ));
        if self.change_surface(if self.config.gl { Step::Gl } else { Step::Software }) {
            return Err(self.failed.take().unwrap_or_default());
        }
        if let Some(hwnd) = self.hwnd {
            host_services::set_host_window(hwnd as usize as u64);
            // SAFETY: hwnd is the live window winit created on this UI thread.
            let hook = unsafe { wndproc_hook::install(hwnd, on_pointer, hwnd) };
            #[cfg(test)]
            let hook = if tests::REFUSE_HOOK.get() { Err("no hook (injected)".to_string()) } else { hook };
            if let Err(error) = hook {
                eprintln!("pointer hook: {error}");
            }
        }
        if let Some(core_window) = bound_window() {
            let title = uno_element::Window::title(&core_window);
            if !title.is_empty()
                && let Some(window) = &self.window
            {
                window.set_title(&title);
            }
        }
        Ok(true)
    }

    /// The surface failed with `message`. `true` when the run is over.
    fn surface_failed(&mut self, message: String) -> bool {
        let gl_attempt = matches!(self.surface, Some(SurfaceState::Gl)).then_some(self.gl_attempts);
        let step = next_step(gl_attempt, self.surface_frames, self.config.max_frames.is_some());
        match step {
            Step::Gl => eprintln!("GL surface lost ({message}); making it again"),
            Step::Software => {
                eprintln!("GL context unavailable ({message}); falling back to the software context");
            }
            Step::Retry | Step::End => eprintln!("render failed: {message}"),
        }
        if step == Step::End {
            self.failed = Some(message);
        }
        self.change_surface(step)
    }

    /// Carries out `step`, for the start and after a fault. `true` when the run is over. Call it
    /// with no job in flight.
    fn change_surface(&mut self, step: Step) -> bool {
        // The old surface goes first: two of them cannot share one window.
        if let Some(render) = &self.render {
            render.detach();
        }
        self.surface = None;
        self.surface_frames = 0;
        let attached = match step {
            Step::Gl => self.attach_gl(),
            Step::Software => self.attach_software(),
            Step::Retry => {
                self.finished(FrameOutcome::Later);
                return false;
            }
            Step::End => return true,
        };
        match attached {
            Ok(()) => {
                self.finished(FrameOutcome::Again);
                false
            }
            // Goes on with the next step, so this ends in software, a pause or the end.
            Err(message) => self.surface_failed(message),
        }
    }

    /// Draws with GL from now on: makes the parts here, the target on the render thread.
    fn attach_gl(&mut self) -> Result<(), String> {
        // First, so that an error below is the failure of this attempt.
        self.surface = Some(SurfaceState::Gl);
        self.gl_attempts += 1;
        let (Some(window), Some(render)) = (&self.window, &self.render) else {
            return Err("the host has no window".to_string());
        };
        let parts = match create_gl_parts(window, self.gl_config.as_ref()) {
            Ok((parts, config)) => {
                self.gl_config = Some(config);
                Ok(parts)
            }
            // The hook sees the real result, on the render thread.
            Err(error) if self.config.gl_target.is_some() => Err(error),
            Err(error) => return Err(error),
        };
        let (hook, attempt) = (self.config.gl_target, self.gl_attempts);
        let log = self.config.log_presents && attempt == 1;
        render.attach(Box::new(move || {
            let target = parts
                .and_then(GlSurface::new)
                .inspect(|target| {
                    if log {
                        println!("reset of the graphics driver: {}", target.reset_function());
                    }
                })
                .map(|target| Box::new(target) as Box<dyn RenderTarget>);
            match hook {
                Some(hook) => hook(attempt, target),
                None => target,
            }
        }));
        Ok(())
    }

    /// Draws in software from now on: Skia raster on the render thread, softbuffer here.
    fn attach_software(&mut self) -> Result<(), String> {
        #[cfg(test)]
        if tests::REFUSE_SOFTWARE.get() {
            return Err("no surface (injected)".to_string());
        }
        let (Some(window), Some(render)) = (&self.window, &self.render) else {
            return Err("the host has no window".to_string());
        };
        self.surface = Some(SurfaceState::Software(SoftwareSurface::new(window.clone())?));
        render.attach(Box::new(|| {
            RasterTarget::new().map(|target| Box::new(target) as Box<dyn RenderTarget>)
        }));
        Ok(())
    }

    /// `true` when the run is over.
    fn redraw(&mut self) -> bool {
        let metrics = self.window.as_ref().map(|window| (window.inner_size().into(), window.scale_factor()));
        self.draw(metrics)
    }

    /// Makes the frame when one is due, for a window of this size in pixels and this scale. After each
    /// way out that draws nothing the driver rests, or the loop would come back at once for good:
    /// `every_way_out_of_redraw_rests`. `true` when the run is over.
    fn draw(&mut self, metrics: Option<((u32, u32), f64)>) -> bool {
        if let Some(((width, height), _)) = metrics {
            // Minimized (zero size): nothing is drawn until a non-zero size returns.
            self.driver.set_visible(width != 0 && height != 0);
        }
        let now_ns = self.now_ns();
        // One frame in flight: the UI thread does not commit the next snapshot before Presented.
        // And nothing shortens a pause.
        if !self.driver.next(now_ns).draw {
            return false;
        }
        if self.surface.is_none() {
            // Software failed, and the pause is over.
            return self.change_surface(Step::Software);
        }
        let Some((size_px, scale)) = metrics else {
            self.finished(FrameOutcome::Later);
            return false;
        };
        // Nearly always the values of before: a new scale without a new size comes only here.
        self.set_metrics(size_px, scale, now_ns);
        let info = FrameInfo { frame: self.presented + 1, now_ns, size_px, scale: scale as f32 };
        self.driver.begin_frame();
        let snapshot = self.app.frame(info).filter(|s| s.size_px.0 != 0 && s.size_px.1 != 0);
        // A new surface is empty, also when nothing changed for the app.
        let last = self.last_snapshot.as_ref().filter(|_| self.surface_frames == 0);
        let snapshot = snapshot.or_else(|| last.map(|last| repeated(last, info))).map(Arc::new);
        let Some(snapshot) = snapshot else {
            return self.empty_frame();
        };
        self.last_snapshot = Some(Arc::clone(&snapshot));
        self.next_frame_id += 1;
        let Some(render) = &self.render else {
            self.finished(FrameOutcome::Later);
            return false;
        };
        if let Some((frame, path)) = &self.config.capture_at
            && *frame == info.frame
        {
            render.capture_next(path.clone());
        }
        let job = RenderJob {
            frame_id: self.next_frame_id,
            background: uno_styling::framework_theming::root_visual_background(),
            snapshot,
        };
        self.rendering = true;
        let _ = render.submit(job);
        false
    }

    /// The app gave no picture. `true` when the run is over.
    fn empty_frame(&mut self) -> bool {
        // No picture means "nothing changed". Only a run that wants the next frame anyway, or an app
        // that has asked for a frame in this one (the driver knows that), comes again, and not at once.
        self.finished(if self.config.continuous { FrameOutcome::Later } else { FrameOutcome::Empty });
        if self.config.max_frames.is_none() || self.driver.failures() < MAX_EMPTY_FRAMES {
            return false;
        }
        self.failed = Some(format!("the app gave no picture, {MAX_EMPTY_FRAMES} times in a row"));
        true
    }

    /// The render thread is done with the job. `true` when the run is over. An event without a job is the
    /// last one of the run before, which was not read there.
    fn on_render_event(&mut self, event: RenderEvent) -> bool {
        if !std::mem::take(&mut self.rendering) {
            return false;
        }
        let shown = match event {
            RenderEvent::Presented { frame_id } => self.show_pixels().map(|()| frame_id),
            RenderEvent::PresentedWithoutCapture { frame_id, message } => {
                let shown = self.show_pixels().map(|()| frame_id);
                let over = self.finish_frame(shown);
                return self.capture_failed(message) || over;
            }
            RenderEvent::Failed { message } => Err(message),
        };
        self.finish_frame(shown)
    }

    /// A capture file is not written: no fault of the surface, but a run with `max_frames` ends with
    /// it, because such a run is for its result. `true` when the run is over.
    fn capture_failed(&mut self, message: String) -> bool {
        if self.capture_error.as_ref() != Some(&message) {
            eprintln!("capture failed: {message}");
        }
        let over = self.config.max_frames.is_some();
        if over && self.failed.is_none() {
            self.failed = Some(message.clone());
        }
        self.capture_error = Some(message);
        over
    }

    /// Software: copies the pixels of the render thread to the window. GL has presented itself.
    fn show_pixels(&mut self) -> Result<(), String> {
        if let (Some(SurfaceState::Software(soft)), Some(render)) = (&mut self.surface, &self.render)
            && let Some(pixels) = render.take_pixels()
        {
            return soft.present_rgba(&pixels);
        }
        Ok(())
    }

    /// `shown` is the number of the frame, or why the window does not show it. `true` when the run
    /// is over.
    fn finish_frame(&mut self, shown: Result<u64, String>) -> bool {
        let frame_id = match shown {
            Ok(frame_id) => frame_id,
            Err(message) => return self.surface_failed(message),
        };
        self.surface_frames += 1;
        if self.config.continuous {
            self.driver.owe_frame();
        }
        self.finished(FrameOutcome::Shown);
        self.presented += 1;
        let now = self.now_ns();
        if self.config.log_presents {
            match self.last_present_ns {
                Some(last) => println!(
                    "present frame={frame_id} t_ms={:.2} interval_ms={:.2}",
                    now as f64 / 1e6,
                    (now - last) as f64 / 1e6
                ),
                None => println!("present frame={frame_id} t_ms={:.2}", now as f64 / 1e6),
            }
        }
        self.last_present_ns = Some(now);
        self.config.max_frames.is_some_and(|max| self.presented >= max)
    }
}

/// The time from `now` until the thread timer fires: rounded up, so that it does not come before the
/// work is due, and never 0. `None`: nothing is due, and there is no timer (CO-73).
fn timer_ms(now: u64, next_wake: Option<u64>) -> Option<u32> {
    next_wake.map(|due| due.saturating_sub(now).div_ceil(1_000_000).clamp(1, i32::MAX as u64) as u32)
}

/// SPIKE-04 deviation (D-04): a Win32 thread timer (`hwnd = NULL`) is dispatched by the
/// system modal loops too, so the core keeps pumping during a window drag/resize (winit #3272).
fn arm_timer(now: u64, next_wake: Option<u64>) {
    TIMER_ID.with(|id| {
        // SAFETY: a null hwnd is a thread timer; the id is 0 or that of the timer of this thread, and
        // the proc is a valid extern "system" fn.
        let new = unsafe {
            match timer_ms(now, next_wake) {
                Some(ms) => SetTimer(std::ptr::null_mut(), id.get(), ms, Some(timer_proc)),
                None if id.get() != 0 => {
                    KillTimer(std::ptr::null_mut(), id.get());
                    0
                }
                None => 0,
            }
        };
        id.set(new);
    });
}

/// How often the host has woken itself: its two timers, a wait that is over at once, and posted work.
static WAKES: AtomicU64 = AtomicU64::new(0);

/// See [`WAKES`]. Not counted: messages of Windows and events of the render thread. For the test that
/// an idle window sleeps, from any thread.
#[doc(hidden)]
pub fn wakes() -> u64 {
    WAKES.load(Ordering::Relaxed)
}

fn count_wake() {
    WAKES.fetch_add(1, Ordering::Relaxed);
}

unsafe extern "system" fn timer_proc(_: HWND, _: u32, _: usize, _: u32) {
    count_wake();
    with_core(|core| {
        core.pump();
    });
}

fn control_flow(start: Instant, now: u64, next_wake_ns: Option<u64>) -> ControlFlow {
    match next_wake_ns {
        Some(due) if due <= now => ControlFlow::Poll,
        // A time that the clock does not have is no wake: only an event ends the wait.
        Some(due) => start.checked_add(Duration::from_nanos(due)).map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        None => ControlFlow::Wait,
    }
}

#[derive(Default)]
struct Handler {
    /// The window of this run.
    window: Option<WindowId>,
    /// The event of the job in flight, until the core takes it. At most one job is in flight.
    rendered: Option<RenderEvent>,
}

impl Handler {
    /// Hands the event of the render thread to the core. A nested message loop can bring it while
    /// the core is borrowed; then it stays here until the next pump, because without it the core
    /// would wait for this job for good. `true` when the run is over.
    fn deliver(&mut self) -> bool {
        let rendered = &mut self.rendered;
        with_core(|core| rendered.take().is_some_and(|event| core.on_render_event(event)))
            .unwrap_or(false)
    }

    /// `true` when the run is over. winit keeps the last events of a window that is gone, and brings them
    /// in the next run: an old `CloseRequested` would close the new window.
    fn on_window_event(&mut self, window: WindowId, event: WindowEvent) -> bool {
        if self.window != Some(window) {
            return false;
        }
        match event {
            // A bound core `Window` raises `Closed` first; a handler may keep it open.
            WindowEvent::CloseRequested => return close_bound_window(),
            WindowEvent::Resized(_) => {
                with_core(|core| {
                    // Not the size of the event: while the window is made, winit keeps the events back
                    // and then tells of sizes that the window has no longer.
                    let Some(window) = &core.window else { return };
                    let (size, scale) = (window.inner_size(), window.scale_factor());
                    if let Some(SurfaceState::Software(soft)) = &mut core.surface {
                        let _ = soft.resize(size.width, size.height);
                    }
                    core.resize(size.into(), scale);
                });
            }
            // The window still has its old size, and nearly always a `Resized` follows. The app hears
            // of both together, or of the scale alone with the next frame.
            WindowEvent::ScaleFactorChanged { .. } => on_scale_changed(),
            WindowEvent::Focused(focused) => {
                with_core(|core| {
                    let now = core.now_ns();
                    if !focused {
                        for event in key_map::release_all(&mut core.pressed_keys, now) {
                            core.deliver_input(&event);
                        }
                    }
                    let event = key_map::activation_event(focused, now);
                    core.deliver_input(&event);
                });
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                with_core(|core| core.modifiers = modifiers.state());
            }
            WindowEvent::KeyboardInput { event, .. } => {
                with_core(|core| core.on_keyboard_input(&event));
            }
            WindowEvent::RedrawRequested => {
                // Windows wants the window painted, whatever the driver knows.
                owe_frame();
                return with_core(|core| core.redraw()).unwrap_or(false);
            }
            _ => {}
        }
        false
    }

    fn pump(&mut self, el: &ActiveEventLoop) {
        if self.deliver() {
            el.exit();
        }
        // `WM_SETTINGCHANGE` (theme, high contrast, colors, text scale): re-read the OS settings
        // and apply them outside the window procedure and any core borrow, then repaint.
        if wndproc_hook::take_settings_changed() {
            apply_platform_system_settings();
            request_frame();
        }
        // A graphics driver that starts again changes the display. A page at rest draws nothing, so
        // nobody would ask the driver about its context: one frame does (Uno: WM_DISPLAYCHANGE).
        if wndproc_hook::take_display_changed() {
            request_frame();
        }
        let outcome = with_core(|core| {
            let (now, next_wake) = core.pump();
            (core.start, now, next_wake)
        });
        if let Some((start, now, next_wake)) = outcome {
            el.set_control_flow(control_flow(start, now, next_wake));
        }
    }
}

impl ApplicationHandler<HostEvent> for Handler {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        let started = with_core(|core| core.start(el));
        self.window = with_core(|core| core.window.as_ref().map(|window| window.id())).flatten();
        match started {
            Some(Err(error)) => {
                with_core(|core| core.failed = Some(error));
                el.exit();
            }
            Some(Ok(true)) => {
                // `Window.Activate` once the native window exists, with the core borrow
                // released: `Activated` handlers run app code (06-REVIEW WR-09).
                if let Some(core_window) = bound_window() {
                    uno_element::Window::activate(&core_window);
                }
            }
            Some(Ok(false)) | None => {}
        }
    }

    fn new_events(&mut self, el: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. } | StartCause::Poll) {
            count_wake();
            self.pump(el);
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, event: HostEvent) {
        match event {
            HostEvent::Wake => {
                count_wake();
                self.pump(el);
            }
            HostEvent::Rendered(event) => {
                self.rendered = Some(event);
                if self.deliver() {
                    el.exit();
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, window: WindowId, event: WindowEvent) {
        if self.on_window_event(window, event) {
            el.exit();
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.pump(el);
    }
}

/// Reads the OS theme, high contrast, palette and text scale and applies them through the
/// shared host path (`uno_host_headless::apply_system_settings`, D-04): once at init and again
/// after every `WM_SETTINGCHANGE` (A11Y-02). The host crate may read OS state, the core never
/// does (D-02). Applies nothing while [`ignore_platform_settings`] holds.
fn apply_platform_system_settings() {
    apply_settings(read_platform_system_settings(), read_platform_text_percent());
}

/// [`apply_platform_system_settings`] with the values that were read, so a test can give its own.
fn apply_settings(
    settings: Arc<dyn uno_styling::framework_theming::SystemSettingsProvider>,
    text_percent: Option<u32>,
) {
    if IGNORE_SETTINGS.with(Cell::get) {
        return;
    }
    let text_scale = text_percent
        .filter(|percent| (100..=225).contains(percent))
        .map_or(1.0, |percent| percent as f32 / 100.0);
    uno_host_headless::apply_system_settings(settings, text_scale);
}

/// Whether this thread ignores the Windows theme, high contrast, accent colour and text size
/// (`ElementHostOptions::committed_fonts`). `true` also replaces what the start of the run applied
/// before the host was made, by what the headless host has: light, the default accent, 100 %.
/// After that only the app changes the settings. `false` changes nothing by itself: when the run
/// ignored Windows before, its values come back with the next `WM_SETTINGCHANGE`, or with the next run.
pub(crate) fn ignore_platform_settings(ignore: bool) {
    IGNORE_SETTINGS.with(|cell| cell.set(ignore));
    if ignore {
        let light = uno_styling::framework_theming::FixedSystemSettings::light();
        uno_host_headless::apply_system_settings(Arc::new(light), 1.0);
    }
}

/// The OS text scale (Settings > Accessibility > Text size): the `TextScaleFactor` DWORD under
/// `HKCU\Software\Microsoft\Accessibility`, a percentage from 100 to 225. Windows writes the
/// value only once the size has been changed from 100% (checked 2026-12-19: the key exists with
/// no value on a default machine), so a missing value means 100%.
fn read_platform_text_percent() -> Option<u32> {
    read_reg_dword("Software\\Microsoft\\Accessibility", "TextScaleFactor")
}

#[cfg(windows)]
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn read_reg_dword(subkey: &str, value: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    let subkey = wide(subkey);
    let value = wide(value);
    let mut data: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: valid NUL-terminated wide strings and a u32 out buffer whose size is passed.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&mut data as *mut u32).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(data)
}

#[cfg(windows)]
fn read_reg_string(subkey: &str, value: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let subkey = wide(subkey);
    let value = wide(value);
    let mut size: u32 = 0;
    // SAFETY: null data pointer queries the required byte size.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        )
    };
    if status != 0 || size == 0 {
        return None;
    }
    let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
    let mut actual = size;
    // SAFETY: buffer holds `size` bytes rounded up to a u16 count.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut actual,
        )
    };
    if status != 0 {
        return None;
    }
    let length = buffer.iter().position(|&unit| unit == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..length]))
}

#[cfg(windows)]
fn parse_color(text: &str) -> Option<uno_types::Color> {
    let mut parts = text.split_whitespace();
    let r = parts.next()?.parse::<u8>().ok()?;
    let g = parts.next()?.parse::<u8>().ok()?;
    let b = parts.next()?.parse::<u8>().ok()?;
    Some(uno_types::Color { a: 0xFF, r, g, b })
}

#[cfg(windows)]
#[repr(C)]
struct HighContrastInfo {
    cb_size: u32,
    flags: u32,
    default_scheme: *mut u16,
}

#[cfg(windows)]
fn system_high_contrast() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETHIGHCONTRAST, SystemParametersInfoW};
    let mut info = HighContrastInfo {
        cb_size: std::mem::size_of::<HighContrastInfo>() as u32,
        flags: 0,
        default_scheme: std::ptr::null_mut(),
    };
    // SAFETY: `info` is a correctly sized HIGHCONTRASTW-shaped buffer for SPI_GETHIGHCONTRAST.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            info.cb_size,
            (&mut info as *mut HighContrastInfo).cast(),
            0,
        )
    };
    ok != 0 && (info.flags & 1) != 0 // HCF_HIGHCONTRASTON
}

/// Registry color name -> WinUI system color key (`FrameworkTheming.cpp:139-152`).
#[cfg(windows)]
const HC_COLOR_KEYS: [(&str, &str); 12] = [
    ("ActiveCaption", "SystemColorActiveCaptionColor"),
    ("CaptionText", "SystemColorCaptionTextColor"),
    ("Window", "SystemColorWindowColor"),
    ("WindowText", "SystemColorWindowTextColor"),
    ("ButtonFace", "SystemColorButtonFaceColor"),
    ("ButtonText", "SystemColorButtonTextColor"),
    ("GrayText", "SystemColorGrayTextColor"),
    ("Highlight", "SystemColorHighlightColor"),
    ("HighlightText", "SystemColorHighlightTextColor"),
    ("InactiveCaption", "SystemColorInactiveCaptionColor"),
    ("InactiveCaptionText", "SystemColorInactiveCaptionTextColor"),
    ("HotTrackingColor", "SystemColorHotlightColor"),
];

#[cfg(windows)]
fn read_accent_palette() -> Option<[uno_types::Color; 8]> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW};
    let subkey = wide(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent");
    let value = wide("AccentPalette");
    let mut data = [[0u8; 4]; 8];
    let bytes = std::mem::size_of_val(&data) as u32;
    let mut size = bytes;
    // SAFETY: the strings are NUL-terminated and size bounds the writable binary buffer.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_BINARY,
            std::ptr::null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    // Explorer stores RGB and a reserved byte, from Light3 to Dark3 plus a final extra color.
    (status == 0 && size == bytes)
        .then(|| data.map(|[r, g, b, _]| uno_types::Color { a: 255, r, g, b }))
}

#[cfg(windows)]
fn read_platform_system_settings() -> Arc<dyn uno_styling::framework_theming::SystemSettingsProvider> {
    use uno_styling::framework_theming::FixedSystemSettings;
    use uno_props::Theme;

    // AppsUseLightTheme: 1 = light, 0 = dark; a missing value defaults to light.
    let base_theme = match read_reg_dword(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        "AppsUseLightTheme",
    ) {
        Some(0) => Theme::Dark,
        _ => Theme::Light,
    };
    let high_contrast = system_high_contrast();
    let mut settings = FixedSystemSettings {
        base_theme,
        high_contrast,
        ..FixedSystemSettings::light()
    };
    if let Some([light3, light2, light1, accent, dark1, dark2, dark3, _]) = read_accent_palette() {
        settings.accent_color = accent;
        settings.palette = vec![
            ("SystemAccentColorDark1", dark1),
            ("SystemAccentColorDark2", dark2),
            ("SystemAccentColorDark3", dark3),
            ("SystemAccentColorLight1", light1),
            ("SystemAccentColorLight2", light2),
            ("SystemAccentColorLight3", light3),
        ];
    }
    if high_contrast {
        for (name, key) in HC_COLOR_KEYS {
            if let Some(color) = read_reg_string("Control Panel\\Colors", name)
                .and_then(|text| parse_color(&text))
            {
                settings.palette.push((key, color));
            }
        }
    }
    Arc::new(settings)
}

#[cfg(not(windows))]
fn read_platform_system_settings() -> Arc<dyn uno_styling::framework_theming::SystemSettingsProvider> {
    Arc::new(uno_styling::framework_theming::FixedSystemSettings::light())
}

fn bound_window() -> Option<Strong<DependencyObject>> {
    BOUND_WINDOW.with(|window| window.borrow().clone())
}

/// Closes the bound core `Window` (raising `Closed`); `true` when the native window should close
/// (no bound window, or no handler set `Handled`).
fn close_bound_window() -> bool {
    match bound_window() {
        Some(window) => uno_element::Window::close(&window),
        None => true,
    }
}

/// The app state [`run_application`] hosts: an [`ElementHost`] and the framework-owned core
/// `Window` bound to its content root.
pub struct ApplicationHost {
    host: ElementHost,
    window: Strong<DependencyObject>,
}

impl ApplicationHost {
    /// The D-05 launch path: installs the core `Window` constructor, starts `create`'s
    /// `Application` subclass through `Application::start` (which runs `on_launched`), and
    /// binds the app's core `Window` to a new [`ElementHost`]'s content root. Call on the UI
    /// thread once its `DispatcherQueue` exists (inside `run`'s app factory, or in a test).
    pub fn launch(
        create: fn() -> Strong<DependencyObject>,
        options: &ElementHostOptions,
    ) -> Result<ApplicationHost, String> {
        let host = ElementHost::new(options)?;
        uno_element::window::install_window_factory();
        uno_styling::Application::start(create).map_err(|error| format!("Application::start: {error}"))?;
        let window = uno_styling::Application::window()
            .ok_or_else(|| "the application created no window".to_string())?;
        uno_element::Window::bind_content_root(&window, host.content_root())
            .map_err(|error| format!("bind window: {error}"))?;
        BOUND_WINDOW.with(|bound| *bound.borrow_mut() = Some(window.clone()));
        Ok(ApplicationHost { host, window })
    }

    /// The element host.
    pub fn host(&self) -> &ElementHost {
        &self.host
    }

    /// The bound core `Window`.
    pub fn window(&self) -> &Strong<DependencyObject> {
        &self.window
    }

    fn frame(app: &mut ApplicationHost, info: FrameInfo) -> Option<FrameSnapshot> {
        match app.host.frame(info) {
            Ok(snapshot) => Some(snapshot),
            Err(error) => {
                eprintln!("frame: {error}");
                None
            }
        }
    }

    fn input(app: &mut ApplicationHost, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        app.host.set_host_window(window);
        app.host.input(event)
    }
}

/// Runs an `Application` subclass in the Win32 host (APP-01, D-05/D-06): see
/// [`ApplicationHost::launch`]. Returns when the window closes.
pub fn run_application(
    create: fn() -> Strong<DependencyObject>,
    options: ElementHostOptions,
    config: HostConfig,
) -> Result<(), String> {
    run_with_input(
        move || ApplicationHost::launch(create, &options),
        ApplicationHost::frame,
        Some(ApplicationHost::input),
        config,
    )
}

/// Runs the Win32 host until the window closes or `config.max_frames` presented frames arrive.
/// `make_app` runs on the UI thread once the thread's `DispatcherQueue` exists, so the app may
/// build an element tree (which needs the queue) before the event loop starts.
///
/// When it returns, the app has heard `Window.Closed` and `Unloaded`, and its window is gone. Then it can
/// be called again, on the same thread; on another one, or from inside a run, it gives an error.
pub fn run<A: 'static>(
    make_app: impl FnOnce() -> Result<A, String>,
    frame: FrameCallback<A>,
    config: HostConfig,
) -> Result<(), String> {
    run_with_input(make_app, frame, None, config)
}

/// Like [`run`], with an input callback that receives every pointer event from the `WM_POINTER`
/// hook (D-01).
///
/// The host draws when its [`HostDriver`] says so, and the driver knows the changes of an
/// [`ElementHost`]. An app that makes its snapshot without one asks for each frame with
/// `HostServices::request_frame`, or runs with [`HostConfig::continuous`]: its input alone draws nothing.
pub fn run_with_input<A: 'static>(
    make_app: impl FnOnce() -> Result<A, String>,
    frame: FrameCallback<A>,
    input: Option<InputCallback<A>>,
    config: HostConfig,
) -> Result<(), String> {
    let (event_loop, proxy) = take_loop()?;
    let start = *CLOCK.get_or_init(Instant::now);
    let proxy_ctx = proxy as *const EventLoopProxy<HostEvent> as usize;
    let disp = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: proxy_ctx as *mut c_void,
        wake: on_wake,
        request_frame: on_request_frame,
    });
    apply_platform_system_settings();
    if let Err(error) = host_services::install(on_services_frame) {
        eprintln!("host services: {error}");
    }
    let driver = Rc::new(HostDriver::new(disp));
    DRIVER.with(|it| it.replace(Some(Rc::clone(&driver))));
    DRIVER_IS_FREE.set(true);
    first_metrics(&driver, (config.width, config.height), display_scale_at(POSITION), since(start));
    let app = match make_app() {
        Ok(app) => app,
        Err(error) => {
            end_run(driver, None);
            LOOP.set(Some((event_loop, proxy)));
            return Err(error);
        }
    };
    let core = Core {
        driver: Rc::clone(&driver),
        app: Box::new(AppAdapter {
            state: app,
            frame,
            input,
        }),
        config,
        proxy_ctx,
        start,
        window: None,
        hwnd: None,
        surface: None,
        gl_attempts: 0,
        gl_config: None,
        surface_frames: 0,
        render: None,
        rendering: false,
        next_frame_id: 0,
        last_snapshot: None,
        presented: 0,
        last_present_ns: None,
        scale_changed: false,
        failed: None,
        capture_error: None,
        modifiers: ModifiersState::empty(),
        pressed_keys: PressedKeys::new(),
    };
    CORE.with(|cell| *cell.borrow_mut() = Some(core));
    let mut handler = Handler::default();
    let run_result = event_loop
        .run_app_on_demand(&mut handler)
        .map_err(|e| format!("run app: {e}"));
    let mut core = CORE.with(|it| it.take());
    let failed = core.as_mut().and_then(|core| core.failed.take());
    end_run(driver, core);
    LOOP.set(Some((event_loop, proxy)));
    run_result?;
    failed.map_or(Ok(()), Err)
}

/// The event loop: the one of the run before, or for the first run a new one. Leaked, because winit
/// makes one for a process and the render thread and the dispatcher keep a pointer to the proxy.
fn take_loop() -> Result<Loop, String> {
    if let Some(kept) = LOOP.take() {
        return Ok(kept);
    }
    let mut builder = EventLoop::<HostEvent>::with_user_event();
    // A unit test does not run on the main thread.
    #[cfg(test)]
    winit::platform::windows::EventLoopBuilderExtWindows::with_any_thread(&mut builder, true);
    let event_loop = builder.build().map_err(|error| match error {
        EventLoopError::RecreationAttempt => {
            "event loop: a window runs only on the thread of the first run, and one at a time".to_string()
        }
        error => format!("event loop: {error}"),
    })?;
    let proxy = Box::leak(Box::new(event_loop.create_proxy()));
    Ok((Box::leak(Box::new(event_loop)), proxy))
}

/// The time on the host clock that began at `start`, in nanoseconds.
fn since(start: Instant) -> u64 {
    start.elapsed().as_nanos() as u64
}

/// Takes everything of a run away, in this order, also after an error of the loop or of the app; then
/// there is no `core`. Call it with [`CORE`] empty, because code of the app runs in here.
fn end_run(driver: Rc<HostDriver>, mut core: Option<Core>) {
    // This waits until the render thread has dropped its target, which draws into the window (Uno:
    // StopRenderThread before DestroyWindow).
    if let Some(core) = &mut core {
        drop(core.render.take());
    }
    driver.end(CLOCK.get().map_or(0, |start| since(*start)));
    let hwnd = core.as_ref().and_then(|core| core.hwnd);
    drop(BOUND_WINDOW.with(|it| it.take()));
    drop(core);
    release_driver();
    drop(driver);
    // The last one: the surface of the core had one too. winit destroys a window with a message, which
    // only the next run would read. So the window goes by hand below.
    drop(REDRAW_WINDOW.take());
    if let Some(hwnd) = hwnd {
        // SAFETY: this host made the window on this thread, and nothing uses it any more. Its message
        // from winit goes with it, and winit frees its own data once, in WM_NCDESTROY.
        unsafe {
            wndproc_hook::remove(hwnd);
            host_services::release_capture_at_exit();
            DestroyWindow(hwnd);
        }
    }
    // The next run reads the settings of Windows at its start.
    IGNORE_SETTINGS.set(false);
    wndproc_hook::take_settings_changed();
    wndproc_hook::take_display_changed();
    host_services::uninstall();
}

/// The window has another scale. See [`Core::set_metrics`] for what the app hears, and when.
fn on_scale_changed() {
    with_core(|core| core.scale_changed = true);
    request_frame();
}

/// Where the window opens, in pixels.
const POSITION: POINT = POINT { x: 120, y: 120 };

/// The scale of the display at `point`.
fn display_scale_at(point: POINT) -> f64 {
    let (mut dpi, mut dpi_y) = (0, 0);
    // SAFETY: both pointers are valid for the call; the nearest display always exists, and an error
    // leaves the 0.
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y);
    }
    if dpi == 0 { 1.0 } else { f64::from(dpi) / 96.0 }
}

/// Gives the driver the size in DIPs and the scale that the window will have, before the app puts its
/// content in. Else the first size would be a change for the app, and on a display that is not at 100 %
/// it would get a `DpiChanged` at its start. The queue takes over the time `now`, so that a timer which
/// the app starts there counts from it.
fn first_metrics(driver: &HostDriver, (width, height): (u32, u32), scale: f64, now: u64) {
    // As winit does it for the window.
    let pixels: PhysicalSize<u32> = LogicalSize::new(f64::from(width), f64::from(height)).to_physical(scale);
    uno_imaging::set_display_scale(scale);
    driver.set_metrics(key_map::size_in_dips(pixels.into(), scale as f32), scale as f32, now);
}

/// The run is over: no timer comes back, and the driver goes with the app.
fn release_driver() {
    arm_timer(0, None);
    DRIVER_IS_FREE.set(false);
    drop(DRIVER.with(|it| it.take()));
}

#[cfg(test)]
mod tests {
    //! The Win32 bind seam without a live window: `ApplicationHost::launch` starts the app through
    //! `Application::start` and binds the core `Window`; the close and resize paths the event loop
    //! calls are driven directly. The tests that run the event loop with a real window do it on one
    //! thread ([`with_the_loop`]): winit allows one loop per process.

    use std::sync::atomic::AtomicU32;
    use std::sync::{LazyLock, Mutex, mpsc};

    use super::*;
    use uno_composition::SnapshotItem;
    use uno_element::text_editing::TextBox;
    use uno_element::{DisplayInformation, FocusState, UIElement, XamlRoot, XamlRootChangedEventArgs};
    use uno_host::services::{DisplayInfo, HostServices};
    use uno_host::input_event::InputKind;
    use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
    use uno_meta::tables::{PROP_TEXTBOX_ACCEPTSRETURN, PROP_TIMELINE_BEGINTIME, TYPE_APPLICATION};
    use uno_props::{ClassVTable, LaunchActivatedEventArgs, RoutedEventArgs};
    use uno_types::SizeF;
    use windows_sys::Win32::Foundation::LPARAM;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardLayout, GetKeyboardState, SetKeyboardState, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL, VK_LCONTROL,
        VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, FindWindowW, IsWindow, MSG, PM_REMOVE, PeekMessageW, PostMessageW, SendMessageW, WM_CHAR,
        WM_CLOSE, WM_DISPLAYCHANGE, WM_KEYDOWN,
    };

    static APP_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_APPLICATION),
        base: Some(uno_styling::Application::class_vtable()),
        on_launched: Some(on_launched),
        ..ClassVTable::EMPTY
    };

    thread_local! {
        static CLOSED: Cell<u32> = const { Cell::new(0) };
        static KEEP_OPEN: Cell<bool> = const { Cell::new(false) };
    }

    fn on_launched(_app: &DependencyObject, _args: &mut LaunchActivatedEventArgs) {
        let window = uno_styling::Application::window().expect("window");
        uno_element::Window::set_title(&window, "Win32 app");
        uno_element::Window::set_content(&window, Some(uno_element::Border::create())).expect("content");
    }

    extern "C" fn on_closed(_ctx: *mut c_void, _sender: &DependencyObject, args: &mut RoutedEventArgs) {
        CLOSED.with(|closed| closed.set(closed.get() + 1));
        if KEEP_OPEN.with(Cell::get) {
            args.set_handled(true);
        }
    }

    extern "C" fn noop(_: *mut c_void) {}

    #[test]
    fn launch_binds_the_core_window_and_close_and_resize_reach_it() {
        let _queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let options = ElementHostOptions { committed_fonts: true, package_root: None };
        let mut app = ApplicationHost::launch(|| uno_styling::Application::create_subclass(&APP_VTABLE), &options)
            .expect("launch");

        let window = app.window().clone();
        assert_eq!(uno_element::Window::title(&window), "Win32 app");
        let content = uno_element::Window::content(&window).expect("content");
        assert!(app.host().root().root_visual().is_some_and(|root| root.ptr_eq(&content)));
        assert!(bound_window().is_some_and(|bound| bound.ptr_eq(&window)));

        // A Resize input reaches the core window's Bounds (SizeChanged).
        let resize = key_map::resize_event(800, 600, 2.0, 0).expect("resize event");
        ApplicationHost::input(&mut app, 0x10, &resize).expect("input");
        assert_eq!(uno_element::Window::bounds(&window).width, 400.0);

        // CloseRequested: a Closed handler that sets Handled keeps the native window open.
        uno_element::Window::add_closed_handler(&window, on_closed, std::ptr::null_mut(), None);
        KEEP_OPEN.with(|keep| keep.set(true));
        assert!(!close_bound_window());
        KEEP_OPEN.with(|keep| keep.set(false));
        assert!(close_bound_window());
        assert_eq!(CLOSED.with(Cell::get), 2);
        BOUND_WINDOW.with(|bound| bound.borrow_mut().take());
        assert!(close_bound_window(), "no bound window: close the native window");
    }

    /// The start of a run and each `WM_SETTINGCHANGE` apply what Windows has, here a dark
    /// high-contrast theme, an accent colour and 114 % text size.
    #[test]
    fn committed_fonts_ignore_the_windows_settings() {
        use uno_props::Theme;
        use uno_styling::framework_theming::{self, FixedSystemSettings};

        const PINK: uno_types::Color = uno_types::Color { a: 255, r: 255, g: 0, b: 128 };
        let _queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let settings_change = |percent| {
            let windows = FixedSystemSettings {
                base_theme: Theme::Dark,
                high_contrast: true,
                accent_color: PINK,
                palette: vec![("SystemAccentColorLight1", PINK), ("SystemColorWindowColor", PINK)],
            };
            apply_settings(Arc::new(windows), percent);
        };
        // Theme, high contrast, accent colour, one shade of it, a colour of the contrast theme, text scale.
        let current = || {
            (
                framework_theming::provider_base_theme(),
                framework_theming::high_contrast(),
                framework_theming::accent_color(),
                framework_theming::system_resource("SystemAccentColorLight1"),
                framework_theming::root_visual_background(),
                uno_text::text_scale_factor(),
            )
        };
        let applied = |settings: FixedSystemSettings, text_scale| {
            uno_host_headless::apply_system_settings(Arc::new(settings), text_scale);
            current()
        };
        let host = |committed_fonts| {
            ElementHost::new(&ElementHostOptions { committed_fonts, package_root: None }).expect("host")
        };
        let light = applied(FixedSystemSettings::light(), 1.0);
        let scales = [Some(114), Some(225), Some(226), None].map(|percent| {
            settings_change(percent);
            uno_text::text_scale_factor()
        });
        assert_eq!(scales, [1.14, 2.25, 1.0, 1.0], "before a host");

        settings_change(Some(114));
        let windows = current();
        assert_eq!((windows.0, windows.1, windows.2, windows.4), (Theme::Dark, true, PINK, PINK), "before a host");
        let committed = host(true);
        assert_eq!(current(), light, "a new host with committed fonts");
        settings_change(Some(114));
        assert_eq!(current(), light, "a later settings change");
        // `--theme dark --text-scale 150` of the catalog, after the host was made.
        let chosen = applied(FixedSystemSettings::dark(), 1.5);
        settings_change(Some(114));
        assert_eq!(current(), chosen, "what the app set stays");
        drop(committed);

        let _system = host(false);
        assert_eq!(current(), chosen, "system fonts follow Windows from the next settings change");
        settings_change(Some(114));
        assert_eq!(current(), windows, "system fonts follow Windows");
        settings_change(Some(150));
        assert_eq!(uno_text::text_scale_factor(), 1.5, "system fonts follow Windows live");
    }

    #[test]
    fn next_step_after_gl_that_never_presented_is_software() {
        assert_eq!(next_step(Some(1), 0, false), Step::Software);
        assert_eq!(next_step(Some(1), 0, true), Step::Software);
    }

    #[test]
    fn next_step_after_gl_that_presented_is_gl_once_more() {
        assert_eq!(next_step(Some(1), 1, false), Step::Gl);
        assert_eq!(next_step(Some(1), 500, true), Step::Gl);
    }

    #[test]
    fn next_step_after_a_second_gl_that_cannot_be_made_is_software() {
        assert_eq!(next_step(Some(2), 0, false), Step::Software);
    }

    #[test]
    fn next_step_after_a_second_gl_lost_before_60_frames_is_software() {
        assert_eq!(next_step(Some(2), 59, false), Step::Software);
    }

    #[test]
    fn next_step_after_a_second_gl_lost_after_60_frames_is_gl_once_more() {
        assert_eq!(next_step(Some(2), 60, false), Step::Gl);
        assert_eq!(next_step(Some(3), 59, false), Step::Software);
    }

    #[test]
    fn next_step_after_software_is_a_retry() {
        assert_eq!(next_step(None, 0, false), Step::Retry);
        assert_eq!(next_step(None, 500, false), Step::Retry);
    }

    #[test]
    fn next_step_after_software_in_a_bounded_run_is_the_end() {
        assert_eq!(next_step(None, 0, true), Step::End);
        assert_eq!(next_step(None, 500, true), Step::End);
    }

    const MS: u64 = 1_000_000;

    /// A core without a window and without a render thread: each surface fails to attach.
    /// Its first frame is in flight.
    fn core_without_window(max_frames: Option<u64>) -> Core {
        let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
            ctx: std::ptr::null_mut(),
            wake: noop,
            request_frame: noop,
        });
        let driver = Rc::new(HostDriver::new(queue));
        driver.begin_frame();
        Core {
            driver,
            app: Box::new(AppAdapter { state: (), frame: |_, _| None, input: None }),
            config: HostConfig { max_frames, ..HostConfig::default() },
            proxy_ctx: 0,
            start: Instant::now(),
            window: None,
            hwnd: None,
            surface: None,
            gl_attempts: 0,
            gl_config: None,
            surface_frames: 0,
            render: None,
            rendering: true,
            next_frame_id: 0,
            last_snapshot: None,
            presented: 0,
            last_present_ns: None,
            scale_changed: false,
            failed: None,
            capture_error: None,
            modifiers: ModifiersState::empty(),
            pressed_keys: PressedKeys::new(),
        }
    }

    /// The size of the window in pixels, and its scale.
    const WINDOW: ((u32, u32), f64) = ((640, 400), 1.0);

    /// The host clock of `core` stays at 0, and the time goes on only with [`end_pause`].
    fn stop_clock(core: &mut Core) {
        core.start = Instant::now() + Duration::from_secs(3_600);
    }

    /// A core that draws continuously, whose app never has a picture. No frame is in flight.
    fn core_with_empty_frames(max_frames: Option<u64>) -> Core {
        let mut core = core_without_window(max_frames);
        core.config.continuous = true;
        core.surface = Some(SurfaceState::Gl);
        core.driver.finished(FrameOutcome::Again, 0);
        stop_clock(&mut core);
        core
    }

    /// The time of the driver: the later one of the host clock and the clock of the queue.
    fn time(core: &Core) -> u64 {
        core.now_ns().max(core.driver.queue().now_ns().expect("queue"))
    }

    /// How long nothing is drawn because of a pause; 0 without one.
    fn pause(core: &Core) -> u64 {
        let (now, next) = (time(core), core.driver.next(core.now_ns()));
        if next.draw { 0 } else { next.wake_at_ns.map_or(0, |wake| wake - now) }
    }

    /// The time goes on to the end of the pause. Gives its length.
    fn end_pause(core: &Core) -> u64 {
        let pause = pause(core);
        core.driver.queue().advance(time(core) + pause).expect("queue");
        pause
    }

    /// Nobody can ask the driver, but one that waits for a frame has no draw and no pause.
    fn in_flight(core: &Core) -> bool {
        core.driver.owe_frame();
        !core.driver.next(core.now_ns()).draw && pause(core) == 0
    }

    #[test]
    fn a_repeated_picture_has_the_size_of_the_window() {
        let push = SnapshotItem::Push { matrix: uno_gfx::IDENTITY_4X4, clip: None, opacity: 1.0 };
        let items = vec![push, SnapshotItem::Pop];
        let last = FrameSnapshot { items, damage: Vec::new(), size_px: (640, 480), scale: 1.0 };
        let again = repeated(&last, FrameInfo { frame: 2, now_ns: 0, size_px: (1200, 900), scale: 1.5 });
        assert_eq!((again.size_px, again.scale), ((1200, 900), 1.5));
        assert_eq!(again.items.len(), 2);
    }

    /// `show_pixels` hands an error of `present_rgba` to `finish_frame`, like the message of a job.
    #[test]
    fn retry_delay_grows_when_the_pixels_do_not_reach_the_window() {
        let mut core = core_without_window(None);
        stop_clock(&mut core);
        assert!(!core.finish_frame(Err("softbuffer present: lost".to_string())));
        assert_eq!((core.presented, core.driver.failures(), in_flight(&core)), (0, 1, false));
        assert!(pause(&core) > 0);

        // Another request for a redraw does not shorten the pause.
        core.driver.owe_frame();
        core.draw(Some(WINDOW));
        assert_eq!(core.driver.failures(), 1);

        assert!(!core.finish_frame(Err("softbuffer present: lost".to_string())));
        assert_eq!((core.presented, core.driver.failures()), (0, 2));

        assert!(!core.finish_frame(Ok(1)));
        assert_eq!((core.presented, core.driver.failures()), (1, 0), "a presented frame ends the pauses");
    }

    #[test]
    fn empty_frames_in_a_row_end_only_a_bounded_run() {
        for bounded in [None, Some(3)] {
            let mut core = core_with_empty_frames(bounded);
            let mut waited = 0;
            for failures in 1..MAX_EMPTY_FRAMES {
                assert!(!core.draw(Some(WINDOW)));
                core.driver.owe_frame();
                assert!(!core.draw(Some(WINDOW)));
                assert_eq!(core.driver.failures(), failures, "another request in the pause does not count");
                waited += end_pause(&core);
            }
            assert_eq!(waited / MS, 14_008, "the time that the comment of the limit names");
            assert_eq!(core.draw(Some(WINDOW)), bounded.is_some());
            assert_eq!(core.failed.is_some(), bounded.is_some());
        }
    }

    /// The same for an app that asks for the next frame itself, after a picture that was shown.
    #[test]
    fn empty_frames_that_the_app_asks_for_end_a_bounded_run() {
        let mut core = core_at_rest(ignores(|_, _| {
            request_frame();
            None
        }));
        core.config.max_frames = Some(3);
        DRIVER.with(|it| it.replace(Some(Rc::clone(&core.driver))));
        core.driver.owe_frame();
        for failures in 1..MAX_EMPTY_FRAMES {
            assert!(!core.draw(Some(WINDOW)));
            assert_eq!(core.driver.failures(), failures);
            end_pause(&core);
        }
        assert!(core.draw(Some(WINDOW)), "the run is over");
        DRIVER.with(|it| it.take());
    }

    #[test]
    fn a_presented_frame_starts_the_count_of_empty_frames_again() {
        let mut core = core_with_empty_frames(Some(3));
        for _ in 1..MAX_EMPTY_FRAMES {
            assert!(!core.draw(Some(WINDOW)));
            end_pause(&core);
        }
        assert!(!core.finish_frame(Ok(1)));
        assert!(!core.draw(Some(WINDOW)));
        assert_eq!(core.driver.failures(), 1);
    }

    #[test]
    fn next_step_is_the_same_for_a_failed_copy_and_a_failed_job() {
        for bounded in [None, Some(60)] {
            let mut copy = core_without_window(bounded);
            let mut job = core_without_window(bounded);
            let message = "lost".to_string();
            let over = copy.finish_frame(Err(message.clone()));
            assert_eq!(over, bounded.is_some());
            assert_eq!(job.on_render_event(RenderEvent::Failed { message }), over);
            assert_eq!((copy.driver.failures(), &copy.failed), (job.driver.failures(), &job.failed));
            assert_eq!(copy.failed.is_some(), over);
        }
    }

    #[test]
    fn a_capture_that_fails_is_no_fault_of_the_surface() {
        for bounded in [None, Some(60)] {
            let mut core = core_without_window(bounded);
            core.surface = Some(SurfaceState::Gl);
            core.gl_attempts = 1;
            let event = RenderEvent::PresentedWithoutCapture { frame_id: 1, message: "write x.png".to_string() };
            assert_eq!(core.on_render_event(event), bounded.is_some());
            assert_eq!((core.presented, core.surface_frames, core.driver.failures(), core.gl_attempts), (1, 1, 0, 1));
            assert!(matches!(core.surface, Some(SurfaceState::Gl)));
            assert_eq!(core.failed.as_deref(), bounded.map(|_| "write x.png"));
        }
    }

    /// GL, GL once more, software, pause: the walk ends also when nothing can be made.
    #[test]
    fn next_step_ends_in_a_pause_when_no_surface_can_be_made() {
        let mut core = core_without_window(None);
        core.surface = Some(SurfaceState::Gl);
        core.gl_attempts = 1;
        core.surface_frames = 3;
        assert!(!core.surface_failed("lost".to_string()));
        assert_eq!((core.gl_attempts, core.driver.failures()), (2, 1));
        assert!(core.surface.is_none() && pause(&core) > 0);
    }

    #[test]
    fn an_event_of_the_render_thread_waits_while_the_core_is_borrowed() {
        CORE.with(|cell| *cell.borrow_mut() = Some(core_without_window(Some(1))));
        let mut handler = Handler { rendered: Some(RenderEvent::Presented { frame_id: 1 }), ..Handler::default() };
        CORE.with(|cell| {
            let _borrowed = cell.borrow_mut(); // As under a nested message loop.
            assert!(!handler.deliver());
        });
        assert!(handler.deliver(), "the one frame of the run is presented");
        assert!(!handler.deliver(), "delivered once");
        let core = CORE.with(|cell| cell.borrow_mut().take()).expect("core");
        assert_eq!((core.presented, in_flight(&core)), (1, false));
    }

    /// A core at rest that could draw: its one frame was presented. The clock stands still.
    fn core_at_rest(app: Box<dyn FrameApp>) -> Core {
        let mut core = core_without_window(None);
        core.app = app;
        core.surface = Some(SurfaceState::Gl);
        stop_clock(&mut core);
        core.rendering = false;
        assert!(!core.finish_frame(Ok(1)));
        assert_eq!(core.driver.next(0), Next::default());
        core
    }

    fn ignores(frame: FrameCallback<()>) -> Box<dyn FrameApp> {
        Box::new(AppAdapter { state: (), frame, input: None })
    }

    /// The loop draws while the driver says draw. So each way out of `draw` that draws nothing ends
    /// it, or the host would come back at once for good, on one processor core.
    #[test]
    fn every_way_out_of_redraw_rests() {
        let no_picture = || ignores(|_, _| None);
        type Row = (&'static str, Option<((u32, u32), f64)>, fn() -> Core);
        let rows: [Row; 9] = [
            ("a frame is in flight", Some(WINDOW), || {
                let core = core_at_rest(ignores(|_, _| panic!("no second frame")));
                core.driver.begin_frame();
                core
            }),
            ("the width is 0", Some(((0, 400), 1.0)), || core_at_rest(ignores(|_, _| panic!("hidden")))),
            ("the height is 0", Some(((640, 0), 1.0)), || core_at_rest(ignores(|_, _| panic!("hidden")))),
            ("no window", None, || core_at_rest(ignores(|_, _| panic!("no window")))),
            ("no surface", Some(WINDOW), || {
                let mut core = core_at_rest(ignores(|_, _| panic!("no surface")));
                core.surface = None;
                core
            }),
            ("no render thread", Some(WINDOW), || {
                core_at_rest(ignores(|_, info| {
                    let (items, damage) = (Vec::new(), Vec::new());
                    Some(FrameSnapshot { items, damage, size_px: info.size_px, scale: info.scale })
                }))
            }),
            ("no picture, in a run that wants the next frame", Some(WINDOW), || {
                let mut core = core_at_rest(ignores(|_, _| None));
                core.config.continuous = true;
                core
            }),
            ("no picture, and the app asked for a frame in this one", Some(WINDOW), || {
                core_at_rest(ignores(|_, _| {
                    request_frame();
                    None
                }))
            }),
            ("inside of a pause", Some(WINDOW), || {
                let core = core_at_rest(ignores(|_, _| panic!("in the pause")));
                core.driver.finished(FrameOutcome::Later, 0);
                core
            }),
        ];
        for (way, window, make) in rows {
            let mut core = make();
            DRIVER.with(|it| it.replace(Some(Rc::clone(&core.driver))));
            core.driver.owe_frame();
            assert!(!core.draw(window), "{way}");
            assert!(!core.driver.next(0).draw, "{way}: the driver goes on saying draw");
            DRIVER.with(|it| it.take());
        }

        // Nothing changed after a picture that was shown: no pause either.
        let mut core = core_at_rest(no_picture());
        core.driver.owe_frame();
        assert!(!core.draw(Some(WINDOW)));
        assert_eq!((core.driver.next(0), core.driver.failures()), (Next::default(), 0));
    }

    #[test]
    fn a_window_of_size_zero_draws_again_when_it_is_back() {
        let mut core = core_at_rest(ignores(|_, _| None));
        core.driver.owe_frame();
        core.draw(Some(((0, 0), 1.0)));
        assert_eq!((core.driver.next(0), core.driver.frames()), (Next::default(), 1), "hidden, and nothing was drawn");
        core.draw(Some(WINDOW));
        assert_eq!(core.driver.frames(), 2, "the frame stayed owed");
    }

    #[test]
    fn input_that_the_app_ignores_draws_nothing() {
        let mut core = core_at_rest(ignores(|_, _| None));
        let key = key_map::key_event_raw(0x41, true, false, 0x1E, false, 0, 0);
        core.deliver_input(&key);
        assert_eq!(core.driver.next(0), Next::default());
    }

    /// A core at rest with an empty [`ElementHost`] that has the driver of the run.
    fn core_with_elements() -> Core {
        let mut core = core_without_window(None);
        DRIVER.with(|it| it.replace(Some(Rc::clone(&core.driver))));
        DRIVER_IS_FREE.set(true);
        let host = ElementHost::new(&ElementHostOptions { committed_fonts: true, package_root: None }).expect("host");
        release_driver();
        host.frame(FrameInfo { frame: 1, now_ns: 0, size_px: WINDOW.0, scale: 1.0 }).expect("frame");
        core.app = Box::new(AppAdapter {
            state: host,
            frame: |_, _| None,
            input: Some(|host: &mut ElementHost, _, event: &InputEvent<'_>| host.input(event)),
        });
        stop_clock(&mut core);
        // The change of the size owes one more frame.
        core.finish_frame(Ok(1));
        core.driver.begin_frame();
        core.finish_frame(Ok(2));
        assert_eq!(core.driver.next(0), Next::default());
        core
    }

    #[test]
    fn a_key_asks_for_a_frame() {
        let mut core = core_with_elements();
        core.deliver_input(&key_map::key_event_raw(0x41, true, false, 0x1E, false, 0, 0));
        assert!(core.driver.next(0).draw);
    }

    #[test]
    fn a_text_of_the_input_method_asks_for_a_frame() {
        let core = core_with_elements();
        let driver = Rc::clone(&core.driver);
        CORE.with(|it| it.replace(Some(core)));
        let text = InputEvent::new(InputKind::CompositionUpdate, 0).with_text("にほん");
        on_pointer(std::ptr::null_mut(), &text); // the sink of the window hook, as for a pointer
        drop(CORE.with(|it| it.take()));
        assert!(driver.next(0).draw);
    }

    #[test]
    fn a_request_from_inside_the_core_is_kept() {
        let core = core_at_rest(Box::new(AppAdapter {
            state: (),
            frame: |_, _| None,
            input: Some(|_, _, _| {
                assert!(with_core(|_| ()).is_none(), "the core is borrowed here");
                on_request_frame(std::ptr::null_mut());
                Ok(InputResult::default())
            }),
        }));
        let driver = Rc::clone(&core.driver);
        DRIVER.with(|it| it.replace(Some(Rc::clone(&driver))));
        CORE.with(|it| it.replace(Some(core)));
        on_pointer(std::ptr::null_mut(), &InputEvent::new(InputKind::PointerMove, 0));
        drop(CORE.with(|it| it.take()));
        DRIVER.with(|it| it.take());
        assert!(driver.next(0).draw);
    }

    /// As after a panic in a run: the thread ends, and its driver still has the elements. A release
    /// function of the app could then use a thread-local that is gone, and the process would abort.
    #[test]
    fn a_thread_that_ends_with_a_driver_releases_nothing() {
        static RELEASED: AtomicU32 = AtomicU32::new(0);
        extern "C" fn release(_: *mut c_void) {
            RELEASED.fetch_add(1, Ordering::Relaxed);
        }
        let run = || {
            let core = core_without_window(None);
            DRIVER.with(|it| it.replace(Some(Rc::clone(&core.driver))));
            let content = uno_element::Border::create();
            let unloaded = uno_element::FrameworkElement::UNLOADED;
            UIElement::add_handler(&content, unloaded, on_closed, std::ptr::null_mut(), Some(release), false);
            core.driver.content_root().set_root_visual(Some(content)).expect("root visual");
        };
        std::thread::spawn(run).join().expect("the thread ends");
        assert_eq!(RELEASED.load(Ordering::Relaxed), 0);
    }

    /// As after a panic in the frame callback: `run_with_input` is left before it takes the core. The
    /// state of the app stays, and nobody waits for the render thread, which goes with the process.
    #[test]
    fn a_thread_that_ends_with_a_core_drops_nothing() {
        static DROPPED: AtomicU32 = AtomicU32::new(0);
        struct App;
        impl Drop for App {
            fn drop(&mut self) {
                DROPPED.fetch_add(1, Ordering::Relaxed);
            }
        }
        let run = || {
            let mut core = core_at_rest(Box::new(AppAdapter { state: App, frame: |_, _| None, input: None }));
            core.render = Some(RenderThread::spawn(|_, _| {}, 0, None));
            CORE.with(|it| it.replace(Some(core)));
        };
        std::thread::spawn(run).join().expect("the thread ends");
        assert_eq!(DROPPED.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn the_first_element_host_takes_the_driver_of_the_run() {
        let core = core_without_window(None);
        let host =
            || ElementHost::new(&ElementHostOptions { committed_fonts: true, package_root: None }).expect("host");
        DRIVER.with(|it| it.replace(Some(Rc::clone(&core.driver))));
        DRIVER_IS_FREE.set(true);
        let (first, second) = (host(), host());
        release_driver();
        let after = host();
        assert!(Rc::ptr_eq(&first.content_root(), core.driver.content_root()));
        for other in [second, after] {
            assert!(!Rc::ptr_eq(&other.content_root(), core.driver.content_root()));
            other.input(&key_map::key_event_raw(0x41, true, false, 0x1E, false, 0, 0)).expect("input");
        }
    }

    thread_local! {
        /// What the app heard, in order.
        static HEARD: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// Notes `what` with the size of the window that the app reads now.
    fn hear(what: &str) {
        let bounds = uno_element::Window::bounds(&bound_window().expect("window"));
        HEARD.with_borrow_mut(|heard| heard.push(format!("{what} {}x{}", bounds.width, bounds.height)));
    }

    extern "C" fn hear_size(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        hear("SizeChanged");
    }

    extern "C" fn hear_root(_: *mut c_void, root: &XamlRoot, _: &XamlRootChangedEventArgs) {
        hear(&format!("XamlRoot.Changed {}", root.rasterization_scale()));
    }

    extern "C" fn hear_dpi(_: *mut c_void) {
        hear("DpiChanged");
    }

    extern "C" fn hear_display(_: *mut c_void) {
        hear(&format!("DpiChanged {}", DisplayInformation::get_for_current_view().logical_dpi()));
    }

    fn hear_input(app: &mut ApplicationHost, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        hear(&format!("{:?}", event.kind));
        ApplicationHost::input(app, window, event)
    }

    /// The program of a window that opens with 640 x 400 DIPs at `scale`, before its first frame. All
    /// that it hears from here on goes to [`HEARD`]. [`end_app`] ends it.
    fn core_with_app(scale: f64) -> Core {
        let mut core = core_without_window(None);
        core.driver.finished(FrameOutcome::Again, 0);
        stop_clock(&mut core);
        DRIVER.with(|it| it.replace(Some(Rc::clone(&core.driver))));
        DRIVER_IS_FREE.set(true);
        DisplayInformation::add_dpi_changed(hear_dpi, std::ptr::null_mut());
        first_metrics(&core.driver, WINDOW.0, scale, 0);
        let options = ElementHostOptions { committed_fonts: true, package_root: None };
        let app = ApplicationHost::launch(|| uno_styling::Application::create_subclass(&APP_VTABLE), &options)
            .expect("launch");
        uno_element::Window::add_size_changed_handler(app.window(), hear_size, std::ptr::null_mut(), None);
        app.host().root().xaml_root().add_changed_handler(hear_root, std::ptr::null_mut(), None);
        core.app = Box::new(AppAdapter { state: app, frame: ApplicationHost::frame, input: Some(hear_input) });
        core.surface = Some(SurfaceState::Gl);
        core
    }

    fn end_app(core: Core) {
        release_driver();
        DisplayInformation::clear_handlers();
        drop(BOUND_WINDOW.with(|it| it.take()));
        drop(core);
    }

    /// Without a render thread a frame ends in a pause; what the app hears comes before that.
    fn draw(core: &mut Core, size_px: (u32, u32), scale: f64) {
        core.driver.owe_frame();
        end_pause(core);
        assert!(!core.draw(Some((size_px, scale))));
    }

    #[test]
    fn a_scale_change_alone_only_owes_a_frame() {
        let mut core = core_with_app(1.0);
        core.driver.begin_frame();
        core.finish_frame(Ok(1));
        let driver = Rc::clone(&core.driver);
        CORE.with(|it| it.replace(Some(core)));
        on_scale_changed();
        assert_eq!(HEARD.take(), [""; 0], "the window still has its old size");
        assert!(driver.next(0).draw);

        let mut core = CORE.with(|it| it.take()).expect("core");
        core.resize((1050, 750), 1.5);
        let mut heard = HEARD.take();
        heard.truncate(3);
        assert_eq!(heard, ["SizeChanged 700x500", "XamlRoot.Changed 1.5 700x500", "DpiChanged 700x500"]);
        end_app(core);
    }

    extern "C" fn a_display_of_264_dpi(_: *mut c_void, window: u64, out: *mut DisplayInfo) -> u32 {
        // SAFETY: the core passes a valid pointer for one `DisplayInfo`.
        unsafe { *out = host_services::display_info(window, |_| 264) };
        1
    }

    #[test]
    fn the_handler_of_dpi_changed_reads_the_window() {
        let services = HostServices { display_information: Some(a_display_of_264_dpi), ..HostServices::EMPTY };
        uno_host::services::install(services).expect("services");
        let mut core = core_with_app(1.0);
        assert_ne!(DisplayInformation::get_for_current_view().logical_dpi(), 264.0, "the system, without a window");
        host_services::set_host_window(0x10);
        DisplayInformation::clear_handlers();
        DisplayInformation::add_dpi_changed(hear_display, std::ptr::null_mut());
        core.resize((1760, 1100), 2.75);
        let heard = HEARD.take();
        assert!(heard.contains(&"DpiChanged 264 640x400".to_string()), "{heard:?}");
        host_services::uninstall();
        end_app(core);
    }

    #[test]
    fn the_bounds_are_new_in_the_handler() {
        let mut core = core_with_app(1.0);
        core.resize((1050, 750), 1.5);
        assert_eq!(
            HEARD.take(),
            ["SizeChanged 700x500", "XamlRoot.Changed 1.5 700x500", "DpiChanged 700x500", "Resize 700x500"]
        );
        end_app(core);
    }

    #[test]
    fn the_app_still_gets_resize_and_scale_changed() {
        // At 110 %, 790 pixels are the DIPs 715.47168 or 715.4717, one bit apart.
        for (size_px, scale) in [((1050, 750), 1.5), ((790, 750), 106.0 / 96.0)] {
            let mut core = core_with_app(1.0);
            core.scale_changed = true;
            core.resize(size_px, scale);
            draw(&mut core, size_px, scale);
            let size = key_map::size_in_dips(size_px, scale as f32);
            let size = format!("{}x{}", f64::from(size.width), f64::from(size.height));
            let scale = f64::from(scale as f32);
            assert_eq!(
                HEARD.take(),
                [
                    format!("SizeChanged {size}"),
                    format!("XamlRoot.Changed {scale} {size}"),
                    format!("DpiChanged {size}"),
                    format!("ScaleChanged {size}"),
                    format!("Resize {size}"),
                ]
            );
            end_app(core);
        }

        // No `Resized` follows: the next frame tells.
        let mut core = core_with_app(1.0);
        core.scale_changed = true;
        draw(&mut core, WINDOW.0, 1.25);
        draw(&mut core, WINDOW.0, 1.25);
        assert_eq!(
            HEARD.take(),
            ["SizeChanged 512x320", "XamlRoot.Changed 1.25 512x320", "DpiChanged 512x320", "ScaleChanged 512x320"]
        );
        end_app(core);
    }

    #[test]
    fn a_window_of_size_zero_keeps_size_and_scale() {
        let mut core = core_with_app(1.5);
        core.resize((960, 600), 1.5);
        draw(&mut core, (960, 600), 1.5);
        HEARD.take();
        core.resize((0, 0), 1.5);
        draw(&mut core, (0, 0), 1.5);
        assert!(!core.driver.is_visible());
        let root = Rc::clone(core.driver.content_root());
        assert_eq!((root.size(), root.rasterization_scale()), (SizeF { width: 640.0, height: 400.0 }, 1.5));
        core.resize((960, 600), 1.5);
        assert!(core.driver.is_visible());
        assert_eq!(HEARD.take(), ["Resize 640x400"], "the old size is no change");
        end_app(core);
    }

    /// The window opens on a display at 150 %. That is no change for the app.
    #[test]
    fn a_start_at_another_scale_raises_nothing() {
        let mut core = core_with_app(1.5);
        assert_eq!(uno_imaging::display_scale(), 1.5);
        core.resize((960, 600), 1.5);
        core.pump();
        draw(&mut core, (960, 600), 1.5);
        assert_eq!(HEARD.take(), ["Resize 640x400"]);
        end_app(core);
    }

    extern "C" fn hear_loaded(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
        hear(&format!("Loaded {}", UIElement::render_size(sender).width));
    }

    /// Also when the driver knows the size before the first frame, that frame lays out first.
    #[test]
    fn a_pump_before_the_first_frame_raises_no_loaded() {
        let mut core = core_with_app(1.0);
        let content = uno_element::Window::content(&bound_window().expect("window")).expect("content");
        UIElement::add_handler(
            &content,
            uno_element::FrameworkElement::LOADED,
            hear_loaded,
            std::ptr::null_mut(),
            None,
            false,
        );
        core.pump();
        assert_eq!(HEARD.take(), [""; 0]);
        draw(&mut core, WINDOW.0, 1.0);
        assert_eq!(HEARD.take(), ["Loaded 640 640x400"]);
        end_app(core);
    }

    #[test]
    fn the_timer_waits_as_long_as_nothing_is_due() {
        const NOW: u64 = 5_000 * MS;
        let day = 86_400_000 * MS;
        for (next_wake, expected) in [
            (None, None),
            (Some(0), Some(1)),
            (Some(NOW), Some(1)),
            (Some(NOW + 400_000), Some(1)),
            (Some(NOW + 1_400_000), Some(2)),
            (Some(NOW + 600_000 * MS), Some(600_000)),
            (Some(NOW + 60 * day), Some(i32::MAX as u32)),
            (Some(u64::MAX), Some(i32::MAX as u32)),
        ] {
            assert_eq!(timer_ms(NOW, next_wake), expected, "{next_wake:?}");
        }
    }

    #[test]
    fn the_loop_waits_until_the_work_is_due() {
        let start = Instant::now();
        assert_eq!(control_flow(start, 5, None), ControlFlow::Wait);
        assert_eq!(control_flow(start, 5, Some(5)), ControlFlow::Poll);
        assert_eq!(control_flow(start, 5, Some(6)), ControlFlow::WaitUntil(start + Duration::from_nanos(6)));
        // No panic, also where the clock cannot count so far.
        assert_ne!(control_flow(start, 5, Some(u64::MAX)), ControlFlow::Poll);
    }

    #[test]
    fn nothing_due_stops_the_timer() {
        let mut core = core_at_rest(ignores(|_, _| None));
        assert_eq!(TIMER_ID.get(), 0, "at rest");
        core.driver.finished(FrameOutcome::Later, 0);
        core.pump();
        assert_ne!(TIMER_ID.get(), 0, "in a pause");
        end_pause(&core);
        core.driver.begin_frame();
        core.finish_frame(Ok(2));
        assert_eq!(TIMER_ID.get(), 0, "at rest again");
    }

    /// The clock of the host runs for ten seconds already. A time counted from 0 would come after that.
    #[test]
    fn the_timer_counts_from_the_clock_of_the_host() {
        let mut core = core_at_rest(ignores(|_, _| None));
        core.start = Instant::now().checked_sub(Duration::from_secs(10)).expect("a PC that runs for 10 s");
        let driver = Rc::clone(&core.driver);
        core.finished(FrameOutcome::Later); // a pause of 16 ms
        CORE.with(|it| it.replace(Some(core)));
        let (drains, asked) = (driver.drains(), Instant::now());
        while driver.drains() == drains {
            assert!(asked.elapsed() < Duration::from_secs(5), "the timer has not come");
            // SAFETY: the messages of this thread; `msg` is only read after PeekMessageW has filled it.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                if PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        drop(CORE.with(|it| it.take()));
        arm_timer(0, None);
    }

    extern "C" fn nothing(_: *mut c_void) {}

    /// New content that fades in after `delay_ms`.
    fn begin_delayed(driver: &HostDriver, delay_ms: i64) {
        let content = uno_element::Border::create();
        driver.content_root().set_root_visual(Some(content.clone())).expect("content");
        let fade = uno_element::FadeInThemeAnimation::create();
        uno_element::Storyboard::set_target(&fade, &content).expect("target");
        let storyboard = uno_element::Storyboard::create();
        uno_element::Storyboard::add_child(&storyboard, &fade).expect("child");
        let delay = uno_props::Value::Struct(uno_props::StructValue::TimeSpan(delay_ms * 10_000));
        storyboard.set_value(PropertyIndex(PROP_TIMELINE_BEGINTIME), delay).expect("BeginTime");
        uno_element::Storyboard::begin(&storyboard).expect("begin");
    }

    /// While a person drags the window, only the thread timer comes. The wake of an animation that is
    /// due then asks for the redraw and sets the timer again, without the event loop.
    #[test]
    fn the_modal_loop_keeps_drawing() {
        let core = core_with_elements();
        let driver = Rc::clone(&core.driver);
        // The caret, a delayed animation and a timer of the app all are such a time of the driver.
        let timer = uno_dispatch::DispatcherTimer::new();
        timer.set_interval(5_000_000).expect("500 ms");
        timer.add_tick(nothing, std::ptr::null_mut());
        timer.start().expect("start");
        begin_delayed(&driver, 200);
        CORE.with(|it| it.replace(Some(core)));
        let tick = || {
            // SAFETY: as Windows calls it from a modal loop.
            unsafe { timer_proc(std::ptr::null_mut(), 0, TIMER_ID.get(), 0) };
        };
        tick();
        let clock_starts = driver.next(0);
        assert!(clock_starts.draw, "the first frame starts the clock of the animation");
        with_core(|core| {
            core.driver.begin_frame();
            core.driver.frame(0, &uno_gfx_skia::SkiaDrawingFactory::load_default().expect("factory"), 8).expect("frame");
            core.finish_frame(Ok(1));
        });
        let wake = driver.next(0);
        assert_eq!((wake.draw, wake.wake_at_ns), (false, Some(200 * MS)));
        assert_ne!(TIMER_ID.get(), 0);

        with_core(|core| core.driver.queue().advance(200 * MS).expect("queue"));
        let drains = driver.drains();
        tick();
        assert_eq!(driver.drains(), drains + 1);
        assert!(driver.next(0).draw, "the redraw that the timer asked for");
        assert_ne!(TIMER_ID.get(), 0, "the timer is set again, for the timer of the app");
        drop(CORE.with(|it| it.take()));
        release_driver();
        assert_eq!(TIMER_ID.get(), 0, "no timer stays after the run");
        timer.stop().expect("stop");
    }

    /// One key press: the modifiers that are down, the key and its scan code, and the unit that
    /// Windows posts as WM_CHAR.
    struct Press {
        name: &'static str,
        down: &'static [VIRTUAL_KEY],
        key: VIRTUAL_KEY,
        scan_code: u32,
        character: u16,
        /// The text and the selection after the press.
        expected: (&'static str, (i32, i32)),
    }

    const A: VIRTUAL_KEY = b'A' as VIRTUAL_KEY;
    const PRESSES: [Press; 5] = [
        Press {
            name: "Ctrl+A",
            down: &[VK_CONTROL, VK_LCONTROL],
            key: A,
            scan_code: 0x1E,
            character: 0x01,
            expected: ("abc", (0, 3)),
        },
        Press {
            name: "Ctrl+left Alt+A",
            down: &[VK_CONTROL, VK_LCONTROL, VK_MENU, VK_LMENU],
            key: A,
            scan_code: 0x1E,
            character: 0x105,
            expected: ("abcą", (4, 0)),
        },
        Press {
            name: "Ctrl+right Alt+A",
            down: &[VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU],
            key: A,
            scan_code: 0x1E,
            character: 0x105,
            expected: ("abcą", (4, 0)),
        },
        Press { name: "B", down: &[], key: A + 1, scan_code: 0x30, character: b'b' as u16, expected: ("abcb", (4, 0)) },
        Press { name: "Enter", down: &[], key: VK_RETURN, scan_code: 0x1C, character: 0x0D, expected: ("abc\r", (4, 0)) },
    ];

    /// Frames before the first press, and from one press to the next: winit delivers the events
    /// of a press after the frame callback returns.
    const FRAMES: usize = 4;

    /// The key events that the core got: kind, key, modifiers and text.
    type Events = Vec<(InputKind, u32, u32, String)>;
    /// The text, the selection and the events after a press.
    type Outcome = (String, (i32, i32), Events);

    thread_local! {
        static EVENTS: RefCell<Events> = const { RefCell::new(Vec::new()) };
        static RESULTS: RefCell<Vec<Outcome>> = const { RefCell::new(Vec::new()) };
    }

    struct KeyApp {
        host: ElementHost,
        text_box: Strong<DependencyObject>,
        frame: usize,
    }

    /// Sends `press` to the window as the message loop does: WM_KEYDOWN with its WM_CHAR behind it
    /// in the queue. Nothing goes through TranslateMessage, so the keyboard layout adds no
    /// character. The keyboard state is that of this thread and is restored.
    fn send_key(hwnd: HWND, press: &Press) {
        let lparam = (press.scan_code << 16 | 1) as LPARAM;
        let mut saved = [0u8; 256];
        // SAFETY: hwnd is a live window of this thread, the state buffers hold 256 bytes and `msg`
        // is only read after PeekMessageW has filled it.
        unsafe {
            GetKeyboardState(saved.as_mut_ptr());
            let mut state = saved;
            for key in [
                VK_SHIFT, VK_LSHIFT, VK_RSHIFT, VK_CONTROL, VK_LCONTROL, VK_RCONTROL, VK_MENU, VK_LMENU, VK_RMENU,
                VK_LWIN, VK_RWIN, VK_CAPITAL,
            ] {
                state[usize::from(key)] = if press.down.contains(&key) { 0x80 } else { 0 };
            }
            SetKeyboardState(state.as_ptr());
            PostMessageW(hwnd, WM_CHAR, press.character.into(), lparam);
            SendMessageW(hwnd, WM_KEYDOWN, press.key.into(), lparam);
            let mut msg: MSG = std::mem::zeroed();
            if PeekMessageW(&mut msg, hwnd, WM_CHAR, WM_CHAR, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            SetKeyboardState(saved.as_ptr());
        }
    }

    fn key_frame(app: &mut KeyApp, info: FrameInfo) -> Option<FrameSnapshot> {
        let (index, step) = (app.frame / FRAMES, app.frame % FRAMES);
        app.frame += 1;
        if step == 0 && (2..PRESSES.len() + 2).contains(&index) {
            let selection = (TextBox::selection_start(&app.text_box), TextBox::selection_length(&app.text_box));
            RESULTS.with(|results| {
                results.borrow_mut().push((TextBox::text(&app.text_box), selection, EVENTS.take()));
            });
        }
        if step == 0 && let Some(press) = index.checked_sub(1).and_then(|index| PRESSES.get(index)) {
            assert!(UIElement::focus(&app.text_box, FocusState::Programmatic));
            TextBox::set_text(&app.text_box, "abc").expect("Text");
            TextBox::select(&app.text_box, 3, 0).expect("Select");
            EVENTS.take();
            send_key(native_window(), press);
        }
        Some(app.host.frame(info).expect("frame"))
    }

    fn key_input(app: &mut KeyApp, window: u64, event: &InputEvent<'_>) -> Result<InputResult, String> {
        if matches!(event.kind, InputKind::KeyDown | InputKind::Character) {
            let text = event.text.to_owned();
            EVENTS.with(|events| events.borrow_mut().push((event.kind, event.key, event.modifiers, text)));
        }
        app.host.set_host_window(window);
        app.host.input(event)
    }

    /// Ctrl+A comes with the character U+0001. winit's `KeyEvent::text` gives "a" for it, which
    /// replaced the text that Ctrl+A had selected.
    #[test]
    fn a_real_window_types_no_letter_for_a_ctrl_key() {
        with_the_loop(types_no_letter_for_a_ctrl_key);
    }

    fn types_no_letter_for_a_ctrl_key() {
        let make = || {
            let host = ElementHost::new(&ElementHostOptions { committed_fonts: true, package_root: None })?;
            let text_box = TextBox::create();
            text_box
                .set_value(PropertyIndex(PROP_TEXTBOX_ACCEPTSRETURN), uno_props::Value::Bool(true))
                .map_err(|error| format!("{error:?}"))?;
            host.set_content(text_box.clone())?;
            Ok(KeyApp { host, text_box, frame: 0 })
        };
        let config = HostConfig {
            title: "Uno keyboard test".to_string(),
            width: 240,
            height: 120,
            max_frames: Some((FRAMES * (PRESSES.len() + 2)) as u64),
            continuous: true,
            activate: false,
            ..HostConfig::default()
        };
        if let Err(error) = run_with_input(make, key_frame, Some(key_input), config) {
            assert!(error.starts_with("create window") || error.starts_with("event loop"), "{error}");
            println!("SKIPPED: {error}");
            return;
        }
        // SAFETY: a query for this thread without pointers.
        println!("keyboard layout {:?}", unsafe { GetKeyboardLayout(0) });
        let results = RESULTS.take();
        for (press, result) in PRESSES.iter().zip(&results) {
            println!("{}: {result:?}", press.name);
        }
        assert_eq!(results.len(), PRESSES.len());
        for (press, (text, selection, events)) in PRESSES.iter().zip(&results) {
            assert_eq!((text.as_str(), *selection), press.expected, "{}", press.name);
            assert_eq!((events[0].0, events[0].1), (InputKind::KeyDown, press.key.into()), "{}", press.name);
        }
        assert_eq!(results[0].2.len(), 1, "no character for Ctrl+A");
        assert_eq!(results[0].2[0].2, key_map::MODIFIER_CONTROL);
        let both = key_map::MODIFIER_CONTROL | key_map::MODIFIER_MENU;
        assert_eq!(results[1].2[0].2, both);
        assert_eq!(results[1].2[1..], [(InputKind::Character, 0, both, "ą".to_owned())]);
    }

    /// Runs `test` on the one thread of this program that runs windows, and gives its panic on.
    fn with_the_loop(test: fn()) {
        type Job = (fn(), mpsc::Sender<std::thread::Result<()>>);
        static JOBS: LazyLock<Mutex<mpsc::Sender<Job>>> = LazyLock::new(|| {
            let (sender, jobs) = mpsc::channel::<Job>();
            std::thread::spawn(move || {
                for (test, done) in jobs {
                    let _ = done.send(std::panic::catch_unwind(test));
                }
            });
            Mutex::new(sender)
        });
        let (done, result) = mpsc::channel();
        JOBS.lock().expect("jobs").send((test, done)).expect("the thread of the loop");
        if let Err(panic) = result.recv().expect("the thread of the loop") {
            std::panic::resume_unwind(panic);
        }
    }

    thread_local! {
        /// The window does not get its pointer hook.
        pub(super) static REFUSE_HOOK: Cell<bool> = const { Cell::new(false) };
        /// The window that the display service asks Windows about.
        static ASKED: Cell<u64> = const { Cell::new(0) };
        /// Software drawing is refused, so that a run with a number of frames has no surface at all.
        pub(super) static REFUSE_SOFTWARE: Cell<bool> = const { Cell::new(false) };
        /// The window in the last frame of a run.
        static LAST: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
        static INPUTS: Cell<u32> = const { Cell::new(0) };
    }

    fn native_window() -> HWND {
        let handle = REDRAW_WINDOW
            .with_borrow(|window| window.as_ref().expect("window").window_handle().expect("handle").as_raw());
        let RawWindowHandle::Win32(win32) = handle else { panic!("{handle:?}") };
        win32.hwnd.get() as HWND
    }

    fn exists(window: HWND) -> bool {
        // SAFETY: a question about a handle, which need not be one of a window.
        unsafe { IsWindow(window) != 0 }
    }

    fn small(title: &str) -> HostConfig {
        HostConfig {
            title: title.to_string(),
            width: 200,
            height: 100,
            max_frames: Some(1),
            activate: false,
            ..HostConfig::default()
        }
    }

    fn with_a_border() -> Result<ElementHost, String> {
        let host = ElementHost::new(&ElementHostOptions { committed_fonts: true, package_root: None })?;
        host.set_content(uno_element::Border::create())?;
        Ok(host)
    }

    fn border_frame(host: &mut ElementHost, info: FrameInfo) -> Option<FrameSnapshot> {
        LAST.set(native_window());
        Some(host.frame(info).expect("frame"))
    }

    fn create_app() -> Strong<DependencyObject> {
        uno_styling::Application::create_subclass(&APP_VTABLE)
    }

    fn assert_nothing_is_left(run: &str) {
        let left = [
            ("services", uno_host::services::display_information(0).is_some()),
            ("timer", TIMER_ID.get() != 0),
            ("hook", wndproc_hook::is_installed(LAST.get())),
            ("native window", exists(LAST.get())),
            ("window", REDRAW_WINDOW.take().is_some()),
            ("bound window", BOUND_WINDOW.with(|it| it.take()).is_some()),
            ("core", CORE.with(|it| it.take()).is_some()),
            ("driver", DRIVER.with(|it| it.take()).is_some() || DRIVER_IS_FREE.get()),
            ("queue", DispatcherQueue::get_for_current_thread().is_some()),
            ("application", uno_styling::Application::existing().is_some()),
            ("ignored settings", IGNORE_SETTINGS.get()),
        ];
        let left: Vec<_> = left.iter().filter(|(_, is_left)| *is_left).map(|(what, _)| *what).collect();
        assert_eq!(left, [""; 0], "{run}");
    }

    fn second_run() -> Result<(), String> {
        run(with_a_border, border_frame, small("Uno second run"))
    }

    /// There is one event loop. A run that cannot have it says why, and does nothing to the other one.
    #[test]
    fn a_run_on_another_thread_or_inside_of_a_run_is_an_error() {
        const WHY: &str = "event loop: a window runs only on the thread of the first run, and one at a time";
        with_the_loop(|| {
            let make = || {
                assert_eq!(second_run(), Err(WHY.to_string()));
                assert!(uno_host::services::display_information(0).is_some());
                with_a_border()
            };
            run(make, border_frame, small("Uno first run")).expect("run");
            second_run().expect("after the first");
        });
        assert_eq!(second_run(), Err(WHY.to_string()));
    }

    /// The app cannot be made or gives no picture, or its window has no surface: the run ends with the
    /// error, and nothing of it is in the way of the next one.
    #[test]
    fn a_run_that_fails_leaves_nothing() {
        with_the_loop(|| {
            let options = ElementHostOptions { committed_fonts: true, package_root: None };
            let no_app = || ApplicationHost::launch(create_app, &options).and_then(|_| Err("no app (injected)".to_string()));
            let result = run(no_app, |_: &mut (), _| None, small("Uno no app"));
            assert_eq!(result, Err("no app (injected)".to_string()));
            assert_nothing_is_left("no app");

            REFUSE_SOFTWARE.set(true);
            let result = run(with_a_border, border_frame, small("Uno no surface"));
            REFUSE_SOFTWARE.set(false);
            assert_eq!(result, Err("no surface (injected)".to_string()));
            assert_nothing_is_left("no surface");
            let title = super::wide("Uno no surface");
            // SAFETY: `title` ends with NUL; a null class name matches every class.
            assert!(unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) }.is_null());

            let no_picture = |_: &mut ElementHost, _| {
                LAST.set(native_window());
                None
            };
            let result = run(with_a_border, no_picture, small("Uno no picture"));
            assert!(result.is_err_and(|error| error.starts_with("the app gave no picture")));
            assert_nothing_is_left("no picture");

            let result = run(with_a_border, border_frame, small("Uno a good run"));
            assert_eq!(result, Ok(()));
            assert!(!LAST.get().is_null());
            assert_nothing_is_left("a good run");
        });
    }

    /// "The current view" is the window also when the window has no pointer hook.
    #[test]
    fn the_display_service_knows_the_window_without_the_hook() {
        fn ask(window: u64) -> u32 {
            ASKED.set(window);
            96
        }
        with_the_loop(|| {
            let frame = |host: &mut ElementHost, info: FrameInfo| {
                host_services::display_info(0, ask);
                border_frame(host, info)
            };
            REFUSE_HOOK.set(true);
            let result = run(with_a_border, frame, small("Uno no hook"));
            REFUSE_HOOK.set(false);
            assert_eq!(result, Ok(()));
            assert_eq!(ASKED.get(), LAST.get() as u64);
            assert_nothing_is_left("no hook");
        });
    }

    /// With committed fonts a run ignores Windows, and its app sets values of its own. The next run
    /// begins with those of Windows.
    #[test]
    fn the_settings_of_windows_come_back() {
        use uno_styling::framework_theming::{self, FixedSystemSettings};

        with_the_loop(|| {
            let current = || {
                (
                    framework_theming::provider_base_theme(),
                    framework_theming::high_contrast(),
                    framework_theming::accent_color(),
                    uno_text::text_scale_factor(),
                )
            };
            let own_settings = || {
                let host = with_a_border()?;
                let pink = uno_types::Color { a: 255, r: 255, g: 0, b: 128 };
                let own = FixedSystemSettings { accent_color: pink, ..FixedSystemSettings::dark() };
                uno_host_headless::apply_system_settings(Arc::new(own), 2.0);
                Ok(host)
            };
            run(own_settings, border_frame, small("Uno own settings")).expect("run");

            apply_platform_system_settings();
            let of_windows = current();
            assert_ne!(of_windows.2, uno_types::Color { a: 255, r: 255, g: 0, b: 128 });
            run(own_settings, border_frame, small("Uno own settings")).expect("run");
            let next = move || {
                assert_eq!(current(), of_windows);
                with_a_border()
            };
            run(next, border_frame, small("Uno settings of Windows")).expect("run");
        });
    }

    extern "C" fn close_by_button(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        // SAFETY: a message without pointers to the live window of this thread.
        unsafe { PostMessageW(native_window(), WM_CLOSE, 0, 0) };
    }

    fn launch_and_count(button: bool) {
        let window = uno_styling::Application::window().expect("window");
        let content = uno_element::Border::create();
        if button {
            let loaded = uno_element::FrameworkElement::LOADED;
            UIElement::add_handler(&content, loaded, close_by_button, std::ptr::null_mut(), None, false);
        }
        uno_element::Window::add_closed_handler(&window, on_closed, std::ptr::null_mut(), None);
        uno_element::Window::set_content(&window, Some(content)).expect("content");
    }

    const fn app_vtable(on_launched: fn(&DependencyObject, &mut LaunchActivatedEventArgs)) -> ClassVTable {
        ClassVTable {
            type_index: TypeIndex(TYPE_APPLICATION),
            base: Some(uno_styling::Application::class_vtable()),
            on_launched: Some(on_launched),
            ..ClassVTable::EMPTY
        }
    }

    static BUTTON_VTABLE: ClassVTable = app_vtable(|_, _| launch_and_count(true));
    static NO_BUTTON_VTABLE: ClassVTable = app_vtable(|_, _| launch_and_count(false));

    /// The close button and then the end of the run are one `Closed`; an end without the button too.
    #[test]
    fn closed_comes_once() {
        with_the_loop(|| {
            let options = ElementHostOptions { committed_fonts: true, package_root: None };
            let with_button = || uno_styling::Application::create_subclass(&BUTTON_VTABLE);
            let without = || uno_styling::Application::create_subclass(&NO_BUTTON_VTABLE);
            for (create, max_frames) in [(with_button as fn() -> _, None), (without, Some(1))] {
                CLOSED.set(0);
                let config = HostConfig { max_frames, ..small("Uno closed once") };
                run_application(create, options.clone(), config).expect("run");
                assert_eq!(CLOSED.get(), 1, "{max_frames:?}");
                assert_nothing_is_left("closed");
            }
        });
    }

    /// What happened at the end of a run, in order.
    static ENDED: Mutex<Vec<String>> = Mutex::new(Vec::new());

    /// Notes `what`, and what is still there.
    fn note_end(what: &str) {
        let there = [
            ("window", exists(LAST.get())),
            ("hook", wndproc_hook::is_installed(LAST.get())),
            ("services", uno_host::services::display_information(0).is_some()),
        ];
        let there: String = there.iter().filter(|(_, there)| *there).map(|(name, _)| format!(" {name}")).collect();
        ENDED.lock().expect("notes").push(format!("{what}:{there}"));
    }

    struct NotedTarget;

    impl RenderTarget for NotedTarget {
        fn resize(&mut self, _: u32, _: u32) -> Result<(), String> {
            Ok(())
        }
        fn replay(&mut self, _: &FrameSnapshot, _: u32) -> Result<(), String> {
            Ok(())
        }
        fn present(&mut self) -> Result<(), String> {
            Ok(())
        }
        fn encode_png(&self) -> Result<Vec<u8>, String> {
            Err("no picture".to_string())
        }
    }

    impl Drop for NotedTarget {
        fn drop(&mut self) {
            ENDED.lock().expect("notes").push("target".to_string()); // on the render thread
        }
    }

    struct NotedApp(ElementHost);

    impl Drop for NotedApp {
        fn drop(&mut self) {
            note_end("dropped");
            // SAFETY: a message without pointers to the live window of this thread.
            unsafe { SendMessageW(LAST.get(), WM_DISPLAYCHANGE, 32, 0) };
        }
    }

    extern "C" fn note_unloaded(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        note_end("Unloaded");
    }

    #[test]
    fn a_run_ends_in_order() {
        with_the_loop(|| {
            let make = || {
                let host = with_a_border()?;
                let content = host.root().root_visual().expect("content");
                let unloaded = uno_element::FrameworkElement::UNLOADED;
                UIElement::add_handler(&content, unloaded, note_unloaded, std::ptr::null_mut(), None, false);
                Ok(NotedApp(host))
            };
            let config =
                HostConfig { gl: true, gl_target: Some(|_, _| Ok(Box::new(NotedTarget))), ..small("Uno order") };
            run(make, |app, info| border_frame(&mut app.0, info), config).expect("run");
            note_end("returned");
            assert!(!wndproc_hook::take_display_changed(), "the display of the run before");
            let all = "window hook services";
            let expected = ["target".to_string(), format!("Unloaded: {all}"), format!("dropped: {all}"), "returned:".to_string()];
            assert_eq!(*ENDED.lock().expect("notes"), expected);
        });
    }

    /// Events of an old window come to the next run. Without a native window `Resized` changes nothing,
    /// whose window it may be.
    #[test]
    fn an_event_of_another_window_is_dropped() {
        let [ours, other] = [1, 2].map(WindowId::from);
        let size = PhysicalSize::new(9, 9);
        for (event, name) in [
            (WindowEvent::CloseRequested, "CloseRequested"),
            (WindowEvent::Focused(true), "Focused"),
            (WindowEvent::Focused(false), "Focused, lost"),
            (WindowEvent::Resized(size), "Resized"),
            (WindowEvent::RedrawRequested, "RedrawRequested"),
        ] {
            for window in [other, ours] {
                let count: InputCallback<()> = |_, _, _| {
                    INPUTS.set(INPUTS.get() + 1);
                    Ok(InputResult::default())
                };
                let core = core_at_rest(Box::new(AppAdapter { state: (), frame: |_, _| None, input: Some(count) }));
                let driver = Rc::clone(&core.driver);
                DRIVER.with(|it| it.replace(Some(Rc::clone(&driver))));
                CORE.with(|it| it.replace(Some(core)));
                let mut handler = Handler { window: Some(ours), ..Handler::default() };
                let over = handler.on_window_event(window, event.clone());
                let changed = over || INPUTS.take() != 0 || driver.next(0) != Next::default();
                drop(CORE.with(|it| it.take()));
                release_driver();
                assert_eq!(changed, window == ours && name != "Resized", "{name}, {window:?}");
            }
        }
    }

    /// The render thread of the run before has ended, but its last event still comes. This run has shown
    /// one frame of two and has given its own render thread nothing to do.
    #[test]
    fn a_late_event_of_the_render_thread_is_dropped() {
        let message = "lost".to_string();
        for event in [
            RenderEvent::Presented { frame_id: 7 },
            RenderEvent::PresentedWithoutCapture { frame_id: 7, message: message.clone() },
            RenderEvent::Failed { message },
        ] {
            let mut core = core_at_rest(ignores(|_, _| None));
            core.config.max_frames = Some(2);
            CORE.with(|it| it.replace(Some(core)));
            let mut handler = Handler { rendered: Some(event.clone()), ..Handler::default() };
            let over = handler.deliver();
            let core = CORE.with(|it| it.take()).expect("core");
            let state = (over, core.presented, core.driver.failures(), core.failed.as_deref());
            assert_eq!(state, (false, 1, 0, None), "{event:?}");
        }
    }
}

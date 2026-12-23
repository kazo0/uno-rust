//! A NativeActivity host in raw NDK FFI. Everything runs on the activity's main (UI) thread:
//! lifecycle callbacks, the input queue (attached to the main looper) and Choreographer frames.
//! Draws with EGL/GLES (spike 003, needs `gles.patch`); `setprop debug.uno.cpu 1` before launch
//! asks for CPU drawing instead.
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int, c_long, c_void};
use std::time::Instant;

use uno_host::input_event::{UNO_INPUT_POINTER_CANCEL, UNO_INPUT_POINTER_DOWN, UNO_INPUT_POINTER_MOVE, UNO_INPUT_POINTER_UP};
use uno_host_wasm::input::{PointerPacket, STATE_PRIMARY, pointer_event};
use uno_host_wasm::{BrowserHost, SIGNAL_FRAME, assets, take_signals};

use crate::shell;

mod gl;

#[repr(C)]
struct Callbacks {
    on_start: Option<extern "C" fn(*mut Activity)>,
    on_resume: Option<extern "C" fn(*mut Activity)>,
    on_save_instance_state: Option<extern "C" fn(*mut Activity, *mut usize) -> *mut c_void>,
    on_pause: Option<extern "C" fn(*mut Activity)>,
    on_stop: Option<extern "C" fn(*mut Activity)>,
    on_destroy: Option<extern "C" fn(*mut Activity)>,
    on_window_focus_changed: Option<extern "C" fn(*mut Activity, c_int)>,
    on_window_created: Option<extern "C" fn(*mut Activity, *mut c_void)>,
    on_window_resized: Option<extern "C" fn(*mut Activity, *mut c_void)>,
    on_window_redraw_needed: Option<extern "C" fn(*mut Activity, *mut c_void)>,
    on_window_destroyed: Option<extern "C" fn(*mut Activity, *mut c_void)>,
    on_input_queue_created: Option<extern "C" fn(*mut Activity, *mut c_void)>,
    on_input_queue_destroyed: Option<extern "C" fn(*mut Activity, *mut c_void)>,
    on_content_rect_changed: Option<extern "C" fn(*mut Activity, *const [i32; 4])>,
    on_configuration_changed: Option<extern "C" fn(*mut Activity)>,
    on_low_memory: Option<extern "C" fn(*mut Activity)>,
}

#[repr(C)]
pub struct Activity {
    callbacks: *mut Callbacks,
    vm: *mut c_void,
    env: *mut c_void,
    clazz: *mut c_void,
    internal_data_path: *const c_char,
    external_data_path: *const c_char,
    sdk_version: i32,
    instance: *mut c_void,
    asset_manager: *mut c_void,
    obb_path: *const c_char,
}

#[repr(C)]
struct WindowBuffer {
    width: i32,
    height: i32,
    stride: i32,
    format: i32,
    bits: *mut u8,
    reserved: [u32; 6],
}

#[repr(C)]
struct DlInfo {
    file: *const c_char,
    base: *mut c_void,
    symbol: *const c_char,
    address: *mut c_void,
}

const WINDOW_FORMAT_RGBA_8888: i32 = 1;
const ALOOPER_POLL_CALLBACK: c_int = -2;
const AINPUT_EVENT_TYPE_MOTION: i32 = 2;

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

#[link(name = "android")]
unsafe extern "C" {
    fn ANativeWindow_setBuffersGeometry(window: *mut c_void, w: i32, h: i32, format: i32) -> i32;
    fn ANativeWindow_getWidth(window: *mut c_void) -> i32;
    fn ANativeWindow_getHeight(window: *mut c_void) -> i32;
    fn ANativeWindow_lock(window: *mut c_void, buffer: *mut WindowBuffer, dirty: *mut c_void) -> i32;
    fn ANativeWindow_unlockAndPost(window: *mut c_void) -> i32;
    fn AAssetManager_open(manager: *mut c_void, name: *const c_char, mode: c_int) -> *mut c_void;
    fn AAsset_getLength64(asset: *mut c_void) -> i64;
    fn AAsset_read(asset: *mut c_void, buffer: *mut c_void, count: usize) -> c_int;
    fn AAsset_close(asset: *mut c_void);
    fn AConfiguration_new() -> *mut c_void;
    fn AConfiguration_delete(config: *mut c_void);
    fn AConfiguration_fromAssetManager(config: *mut c_void, manager: *mut c_void);
    fn AConfiguration_getDensity(config: *mut c_void) -> i32;
    fn AChoreographer_getInstance() -> *mut c_void;
    fn AChoreographer_postFrameCallbackDelayed(c: *mut c_void, f: extern "C" fn(c_long, *mut c_void), data: *mut c_void, delay_ms: c_long);
    fn ALooper_forThread() -> *mut c_void;
    fn AInputQueue_attachLooper(queue: *mut c_void, looper: *mut c_void, ident: c_int, f: extern "C" fn(c_int, c_int, *mut c_void) -> c_int, data: *mut c_void);
    fn AInputQueue_detachLooper(queue: *mut c_void);
    fn AInputQueue_getEvent(queue: *mut c_void, event: *mut *mut c_void) -> i32;
    fn AInputQueue_preDispatchEvent(queue: *mut c_void, event: *mut c_void) -> i32;
    fn AInputQueue_finishEvent(queue: *mut c_void, event: *mut c_void, handled: c_int);
    fn AInputEvent_getType(event: *const c_void) -> i32;
    fn AMotionEvent_getAction(event: *const c_void) -> i32;
    fn AMotionEvent_getEventTime(event: *const c_void) -> i64;
    fn AMotionEvent_getPointerCount(event: *const c_void) -> usize;
    fn AMotionEvent_getPointerId(event: *const c_void, index: usize) -> i32;
    fn AMotionEvent_getX(event: *const c_void, index: usize) -> f32;
    fn AMotionEvent_getY(event: *const c_void, index: usize) -> f32;
}

unsafe extern "C" {
    fn dladdr(address: *const c_void, info: *mut DlInfo) -> c_int;
    fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
}

pub(crate) fn log(text: &str) {
    let text = CString::new(text.replace('\0', "?")).unwrap();
    // SAFETY: both strings are NUL-terminated.
    unsafe { __android_log_write(4, c"unospike".as_ptr(), text.as_ptr()) };
}

struct App {
    host: Option<BrowserHost>,
    window: *mut c_void,
    scale: f64,
    want_gl: bool,
    gl: Option<gl::Surface>,
    frame_pending: bool,
    presented: u32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|slot| {
        if let Some(app) = slot.borrow_mut().as_mut() {
            f(app)
        }
    });
}

fn read_asset(manager: *mut c_void, path: &str) -> Option<&'static [u8]> {
    let name = CString::new(format!("package/{path}")).unwrap();
    // SAFETY: the manager outlives the activity; the buffer has exactly the asset's length.
    unsafe {
        let asset = AAssetManager_open(manager, name.as_ptr(), 3);
        if asset.is_null() {
            return None;
        }
        let mut bytes = vec![0u8; AAsset_getLength64(asset) as usize];
        let mut done = 0;
        while done < bytes.len() {
            let n = AAsset_read(asset, bytes.as_mut_ptr().add(done).cast(), bytes.len() - done);
            if n <= 0 {
                AAsset_close(asset);
                return None;
            }
            done += n as usize;
        }
        AAsset_close(asset);
        Some(Box::leak(bytes.into_boxed_slice()))
    }
}

/// `load_default` wants an existing file: point UNO_SKIA_LIB at the copy next to this library.
/// (The Android phase should `dlopen("libSkiaSharp.so")` by name instead.)
fn point_at_skia() {
    let mut info = DlInfo { file: std::ptr::null(), base: std::ptr::null_mut(), symbol: std::ptr::null(), address: std::ptr::null_mut() };
    // SAFETY: the address is a function in this library; the file name is copied at once.
    let file = unsafe {
        assert!(dladdr(point_at_skia as *const c_void, &mut info) != 0, "dladdr");
        CStr::from_ptr(info.file).to_string_lossy().into_owned()
    };
    let skia = std::path::Path::new(&file).with_file_name("libSkiaSharp.so");
    log(&format!("skia {} exists={}", skia.display(), skia.is_file()));
    // SAFETY: no other thread of ours reads the environment yet.
    unsafe { std::env::set_var("UNO_SKIA_LIB", skia) };
}

/// NativeActivity's entry point.
#[unsafe(no_mangle)]
#[allow(non_snake_case)]
pub extern "C" fn ANativeActivity_onCreate(activity: *mut Activity, _state: *mut c_void, _size: usize) {
    std::panic::set_hook(Box::new(|info| log(&format!("PANIC {info}"))));
    let start = Instant::now();
    // SAFETY: Android passes a live activity whose callback table we may fill.
    let (activity, callbacks) = unsafe { (&mut *activity, &mut *(*activity).callbacks) };
    callbacks.on_window_created = Some(window_created);
    callbacks.on_window_resized = Some(window_resized);
    callbacks.on_window_redraw_needed = Some(window_resized);
    callbacks.on_window_destroyed = Some(window_destroyed);
    callbacks.on_input_queue_created = Some(input_created);
    callbacks.on_input_queue_destroyed = Some(input_destroyed);
    callbacks.on_destroy = Some(destroyed);
    callbacks.on_content_rect_changed = Some(content_rect);
    point_at_skia();
    let mut files = Vec::new();
    for path in assets::COMMITTED.iter().map(|f| f.path).chain(assets::IMAGES.iter().map(|(p, _)| *p)) {
        files.push((path, read_asset(activity.asset_manager, path).unwrap_or_else(|| panic!("asset {path}"))));
    }
    assets::install(files).expect("assets");
    // SAFETY: plain NDK getters; the property buffer is PROP_VALUE_MAX (92) bytes.
    let (density, want_gl) = unsafe {
        let config = AConfiguration_new();
        AConfiguration_fromAssetManager(config, activity.asset_manager);
        let density = AConfiguration_getDensity(config);
        AConfiguration_delete(config);
        let mut value = [0 as c_char; 92];
        (density, __system_property_get(c"debug.uno.cpu".as_ptr(), value.as_mut_ptr()) <= 0 || value[0] as u8 != b'1')
    };
    log(&format!("created sdk={} density={density} gl={want_gl} setup={:?}", activity.sdk_version, start.elapsed()));
    APP.with(|slot| {
        *slot.borrow_mut() = Some(App {
            host: None,
            window: std::ptr::null_mut(),
            scale: f64::from(density) / 160.0,
            want_gl,
            gl: None,
            frame_pending: false,
            presented: 0,
        })
    });
}

impl App {
    fn attach(&mut self, window: *mut c_void) {
        // SAFETY: the window is live until on_window_destroyed.
        let (w, h) = unsafe {
            if !self.want_gl {
                ANativeWindow_setBuffersGeometry(window, 0, 0, WINDOW_FORMAT_RGBA_8888);
            }
            (ANativeWindow_getWidth(window), ANativeWindow_getHeight(window))
        };
        let (wd, hd) = (f64::from(w) / self.scale, f64::from(h) / self.scale);
        log(&format!("window {w}x{h}px {wd:.1}x{hd:.1}dip scale {}", self.scale));
        self.window = window;
        match self.host.as_mut() {
            // Rotation or return from background: the same tree gets a new surface.
            Some(host) => host.resize(wd, hd, self.scale).expect("resize"),
            None => {
                let start = Instant::now();
                let mut host = BrowserHost::new(wd, hd, self.scale).expect("host");
                host.set_content(shell::startup().expect("shell")).expect("content");
                shell::navigate("Buttons").expect("page");
                log(&format!("tree built in {:?}", start.elapsed()));
                self.host = Some(host);
            }
        }
        if self.want_gl && self.gl.is_none() {
            match gl::Surface::create(window, self.host.as_ref().unwrap().drawing_factory()) {
                Ok(gl) => self.gl = Some(gl),
                Err(error) => {
                    log(&format!("GL FAILED {error}"));
                    self.want_gl = false;
                    // SAFETY: the window is live; CPU drawing needs this buffer format.
                    unsafe { ANativeWindow_setBuffersGeometry(window, 0, 0, WINDOW_FORMAT_RGBA_8888) };
                }
            }
        }
        self.schedule(0);
    }

    fn schedule(&mut self, delay_ms: c_long) {
        if !self.frame_pending {
            self.frame_pending = true;
            // SAFETY: the main thread has a looper, so it has a choreographer.
            unsafe { AChoreographer_postFrameCallbackDelayed(AChoreographer_getInstance(), frame, std::ptr::null_mut(), delay_ms) };
        }
    }

    fn draw(&mut self, now_ns: i64) {
        self.frame_pending = false;
        let (Some(host), false) = (self.host.as_mut(), self.window.is_null()) else { return };
        let now_ms = now_ns as f64 / 1e6;
        let start = Instant::now();
        take_signals();
        let drawn;
        if let Some(gl) = self.gl.as_mut() {
            host.drain(now_ms).expect("drain");
            gl.draw(host).expect("gl frame");
            drawn = start.elapsed();
        } else {
            host.frame(now_ms).expect("frame");
            drawn = start.elapsed();
            blit(self.window, host);
        }
        self.presented += 1;
        if self.presented <= 5 || self.presented % 60 == 0 {
            log(&format!("frame {} draw={drawn:?} total={:?}", self.presented, start.elapsed()));
        }
        let signals = take_signals();
        let delay = host.drain(now_ms).expect("drain").delay_ms;
        // The GL path bypasses `BrowserHost::frame`, which is what asks for the next animation frame.
        // `next_tick_ns` is `None` once an animation only holds its final value; the
        // `has_active_timelines` check inside `BrowserHost::frame` stays true for those, so the
        // CPU path never goes idle again after the first one.
        let animating = self.gl.is_some()
            && (uno_anim::time_manager::next_tick_ns().is_some()
                || uno_element::simple_transitions::has_active_brush_transitions());
        if animating || signals & SIGNAL_FRAME != 0 || take_signals() & SIGNAL_FRAME != 0 {
            self.schedule(0);
        } else if delay >= 0.0 {
            // ponytail: a pending long timer delays later input frames up to its deadline; the
            // input path below posts its own callback, so only this timer callback waits.
            // SAFETY: as in `schedule`.
            unsafe { AChoreographer_postFrameCallbackDelayed(AChoreographer_getInstance(), frame, std::ptr::null_mut(), delay.ceil() as c_long) };
        }
    }
}

/// Copies the opaque RGBA frame into the window's next buffer.
fn blit(window: *mut c_void, host: &BrowserHost) {
    let (w, h) = host.frame_size();
    let pixels = host.pixels();
    // SAFETY: the window is live; rows are bounded by both the frame and the locked buffer.
    unsafe {
        let mut buffer: WindowBuffer = std::mem::zeroed();
        if ANativeWindow_lock(window, &mut buffer, std::ptr::null_mut()) != 0 {
            return log("lock failed");
        }
        let row = (w as usize).min(buffer.width as usize) * 4;
        for y in 0..(h as usize).min(buffer.height as usize) {
            std::ptr::copy_nonoverlapping(pixels.as_ptr().add(y * w as usize * 4), buffer.bits.add(y * buffer.stride as usize * 4), row);
        }
        ANativeWindow_unlockAndPost(window);
    }
}

extern "C" fn frame(now_ns: c_long, _: *mut c_void) {
    with_app(|app| app.draw(now_ns));
}

extern "C" fn window_created(_: *mut Activity, window: *mut c_void) {
    with_app(|app| app.attach(window));
}

extern "C" fn window_resized(_: *mut Activity, window: *mut c_void) {
    with_app(|app| {
        if app.window == window {
            app.attach(window)
        }
    });
}

extern "C" fn window_destroyed(_: *mut Activity, _: *mut c_void) {
    log("window destroyed");
    with_app(|app| {
        app.gl = None;
        app.window = std::ptr::null_mut();
    });
}

extern "C" fn content_rect(_: *mut Activity, rect: *const [i32; 4]) {
    // SAFETY: Android passes a live ARect.
    log(&format!("content rect {:?}", unsafe { *rect }));
}

extern "C" fn destroyed(_: *mut Activity) {
    log("destroyed");
    APP.with(|slot| slot.borrow_mut().take());
}

extern "C" fn input_created(_: *mut Activity, queue: *mut c_void) {
    // SAFETY: called on the main thread, which owns a looper.
    unsafe { AInputQueue_attachLooper(queue, ALooper_forThread(), ALOOPER_POLL_CALLBACK, input_ready, queue) };
}

extern "C" fn input_destroyed(_: *mut Activity, queue: *mut c_void) {
    // SAFETY: the queue is live until this returns.
    unsafe { AInputQueue_detachLooper(queue) };
}

extern "C" fn input_ready(_: c_int, _: c_int, queue: *mut c_void) -> c_int {
    let mut event = std::ptr::null_mut();
    // SAFETY: standard AInputQueue drain; every event we keep is finished exactly once.
    unsafe {
        while AInputQueue_getEvent(queue, &mut event) >= 0 {
            if AInputQueue_preDispatchEvent(queue, event) != 0 {
                continue;
            }
            let motion = AInputEvent_getType(event) == AINPUT_EVENT_TYPE_MOTION;
            if motion {
                with_app(|app| app.motion(event));
            }
            AInputQueue_finishEvent(queue, event, motion as c_int);
        }
    }
    1
}

impl App {
    /// # Safety: `event` is a live motion event.
    unsafe fn motion(&mut self, event: *mut c_void) {
        let Some(host) = self.host.as_mut() else { return };
        // SAFETY: getters on a live event; indices are below the pointer count.
        unsafe {
            let action = AMotionEvent_getAction(event);
            let changed = ((action >> 8) & 0xff) as usize;
            let now_ms = AMotionEvent_getEventTime(event) as f64 / 1e6;
            let (kind, range) = match action & 0xff {
                0 | 5 => (UNO_INPUT_POINTER_DOWN, changed..changed + 1),
                1 | 6 => (UNO_INPUT_POINTER_UP, changed..changed + 1),
                2 => (UNO_INPUT_POINTER_MOVE, 0..AMotionEvent_getPointerCount(event)),
                3 => (UNO_INPUT_POINTER_CANCEL, 0..AMotionEvent_getPointerCount(event)),
                _ => return,
            };
            for index in range {
                let id = AMotionEvent_getPointerId(event, index);
                let contact = matches!(kind, UNO_INPUT_POINTER_DOWN | UNO_INPUT_POINTER_MOVE);
                let packet = PointerPacket {
                    kind,
                    pointer_id: id as u32 + 1,
                    device: 0,
                    x: f64::from(AMotionEvent_getX(event, index)) / self.scale,
                    y: f64::from(AMotionEvent_getY(event, index)) / self.scale,
                    state: contact as u32 | if id == 0 { STATE_PRIMARY } else { 0 },
                    button: if kind == UNO_INPUT_POINTER_MOVE { -1 } else { 0 },
                    pressure: if contact { 0.5 } else { 0.0 },
                    ..PointerPacket::default()
                };
                let routed = pointer_event(&packet, 0).map_err(|e| format!("{e:?}")).and_then(|e| host.input(&e, now_ms).map_err(|e| e.to_string()));
                if kind != UNO_INPUT_POINTER_MOVE {
                    log(&format!("touch kind={kind} id={id} at {:.0},{:.0} -> {routed:?}", packet.x, packet.y));
                }
            }
        }
        self.schedule(0);
    }
}

//! iOS spike: the real catalog shell behind a small C API that `main.m` (UIKit) drives.
//! Everything runs on the main thread. Two ways to draw: `raster` (core untouched, pixels copied
//! into a CGImage) and `metal` (Ganesh into a CAMetalLayer drawable, needs the core patch).

#[path = "../../../../../apps/catalog/src/pages.rs"]
mod pages;
#[allow(dead_code)]
#[path = "../../../../../apps/catalog/src/settings.rs"]
mod settings;
#[allow(dead_code)]
#[path = "../../../../../apps/catalog/src/shell.rs"]
mod shell;

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_void};
use std::rc::Rc;
use std::sync::Arc;

use uno_composition::frame_snapshot::replay;
use uno_dispatch::DispatcherQueue;
use uno_element::{ContentRoot, composition_target, window_input};
use uno_gfx::{DrawingFactory, DrawingSession, SoftwareRenderTarget};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_host::HostCallbacks;
use uno_host::input_event::{InputEvent, InputKind};
use uno_host_wasm::input::{PointerPacket, STATE_PRIMARY, pointer_event, services};
use uno_types::SizeF;

/// As the Win32 host: pump + layout passes allowed inside one frame.
const SETTLE_PASSES: u32 = 8;

struct Host {
    queue: DispatcherQueue,
    root: Rc<ContentRoot>,
    factory: SkiaDrawingFactory,
    raster: Option<Box<dyn SoftwareRenderTarget>>,
    pixels: Vec<u8>,
    #[cfg(feature = "metal")]
    metal: Option<uno_gfx_skia::SkiaMetalTarget>,
    size: (u32, u32),
    now_ns: u64,
}

thread_local! {
    static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    static DIRTY: Cell<bool> = const { Cell::new(true) };
    /// Ticks per reason: signal, dispatcher, layout, animation due, brush transition, any timeline.
    static WHY: Cell<[u32; 6]> = const { Cell::new([0; 6]) };
    /// Last Metal frame: pump + layout + snapshot, replay into Skia, flush (ms).
    static SPLIT: Cell<[f64; 3]> = const { Cell::new([0.0; 3]) };
}

extern "C" fn on_signal(_: *mut c_void) {
    DIRTY.with(|d| d.set(true));
}

fn with<R>(none: R, f: impl FnOnce(&mut Host) -> Result<R, String>) -> R {
    HOST.with(|h| match h.borrow_mut().as_mut().map(f) {
        Some(Ok(v)) => v,
        Some(Err(e)) => {
            eprintln!("SPIKE error {e}");
            none
        }
        None => none,
    })
}

impl Host {
    fn metrics(&mut self, w: f64, h: f64, scale: f64) -> Result<(), String> {
        self.size = uno_host_wasm::backing_size(w, h, scale).map_err(|e| e.to_string())?;
        self.root.set_rasterization_scale(scale as f32);
        self.root.set_size(SizeF { width: w as f32, height: h as f32 });
        uno_imaging::set_display_scale(scale);
        self.raster = None;
        DIRTY.with(|d| d.set(true));
        Ok(())
    }

    fn snapshot(&mut self) -> Result<uno_composition::FrameSnapshot, String> {
        let now = self.now_ns;
        let mut snap = composition_target::frame(&self.root, &self.factory, now).map_err(|e| e.to_string())?;
        for _ in 0..SETTLE_PASSES {
            if self.queue.next_wake() != Some(0) && composition_target::layout_is_clean(&self.root) {
                break;
            }
            self.queue.pump(now).map_err(|e| format!("{e:?}"))?;
            snap = composition_target::frame(&self.root, &self.factory, now).map_err(|e| e.to_string())?;
        }
        Ok(snap)
    }
}

fn paint(snap: &uno_composition::FrameSnapshot, session: &mut dyn DrawingSession) {
    let uno_types::Color { a, r, g, b } = uno_styling::framework_theming::root_visual_background();
    session.clear(u32::from_be_bytes([a, r, g, b]));
    replay(snap, session);
}

fn start(res: &str, w: f64, h: f64, scale: f64, device: *mut c_void, queue: *mut c_void) -> Result<(), String> {
    uno_host_wasm::assets::install_from_fs(&format!("{res}/package")).map_err(|e| e.to_string())?;
    uno_styling::framework_theming::install_system_settings(Arc::new(
        uno_styling::framework_theming::FixedSystemSettings::light(),
    ));
    let factory = SkiaDrawingFactory::load_default().map_err(|e| e.to_string())?;
    let dispatcher = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: on_signal,
        request_frame: on_signal,
    });
    let _ = uno_host::services::install(services());
    uno_element::window::install_window_factory();
    uno_imaging::install_image_decoder(factory.create_image_decoder());
    #[cfg(feature = "metal")]
    let metal = if device.is_null() {
        None
    } else {
        // SAFETY: main.m passes a live MTLDevice and MTLCommandQueue it keeps for the app's life.
        Some(unsafe { factory.create_metal_target(device, queue) }.map_err(|e| e.to_string())?)
    };
    #[cfg(not(feature = "metal"))]
    if !device.is_null() || !queue.is_null() {
        return Err("this build has no Metal target".into());
    }
    let root = Rc::new(ContentRoot::new());
    root.set_host_window(1);
    let mut host = Host {
        queue: dispatcher,
        root: Rc::clone(&root),
        factory,
        raster: None,
        pixels: Vec::new(),
        #[cfg(feature = "metal")]
        metal,
        size: (0, 0),
        now_ns: 0,
    };
    host.metrics(w, h, scale)?;
    HOST.with(|slot| *slot.borrow_mut() = Some(host));
    // Content is built outside the HOST borrow: handlers may call back.
    root.set_root_visual(Some(shell::startup()?)).map_err(|e| e.to_string())?;
    shell::navigate(pages::FAMILIES[0])
}

#[unsafe(no_mangle)]
pub extern "C" fn spike_start(res: *const c_char, w: f64, h: f64, scale: f64, device: *mut c_void, queue: *mut c_void) -> i32 {
    // SAFETY: a NUL-terminated path from main.m.
    let res = unsafe { CStr::from_ptr(res) }.to_string_lossy();
    match start(&res, w, h, scale, device, queue) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("SPIKE start failed: {e}");
            -1
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn spike_resize(w: f64, h: f64, scale: f64) -> i32 {
    with(-1, |host| host.metrics(w, h, scale).map(|()| 0))
}

/// Runs due work; 1 when a frame should be drawn.
#[unsafe(no_mangle)]
pub extern "C" fn spike_tick(now_s: f64) -> i32 {
    with(0, |host| {
        host.now_ns = host.now_ns.max((now_s * 1e9) as u64);
        let pump = host.queue.pump(host.now_ns).map_err(|e| format!("{e:?}"))?;
        // Not `has_active_timelines` (uno-host-wasm's check): a finished storyboard that holds its
        // end value stays in the time manager, so that check alone never goes idle again.
        let why = [
            DIRTY.with(|d| d.replace(false)) || uno_host_wasm::take_signals() != 0,
            pump.needs_frame,
            !composition_target::layout_is_clean(&host.root),
            uno_anim::time_manager::next_tick_ns().is_some_and(|due| due <= host.now_ns),
            uno_element::simple_transitions::has_active_brush_transitions(),
            uno_anim::time_manager::has_active_timelines(), // counted only
        ];
        WHY.with(|w| {
            let mut counts = w.get();
            for (count, on) in counts.iter_mut().zip(why) {
                *count += u32::from(on);
            }
            w.set(counts);
        });
        let dirty = why[..5].contains(&true);
        Ok(i32::from(dirty))
    })
}

/// Draws into the MTLTexture; `sync` waits for the GPU (benchmark only).
#[cfg(feature = "metal")]
#[unsafe(no_mangle)]
pub extern "C" fn spike_draw_metal(texture: *const c_void, w: u32, h: u32, sync: i32) -> i32 {
    with(-1, |host| {
        let started = std::time::Instant::now();
        let snap = host.snapshot()?;
        let built = started.elapsed();
        let target = host.metal.as_mut().ok_or("no Metal target")?;
        // SAFETY: a live BGRA8 render-target texture of w x h on the start device.
        let session = unsafe { target.begin(texture, w, h) }.map_err(|e| e.to_string())?;
        paint(&snap, session);
        let painted = started.elapsed();
        target.flush(sync != 0);
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
        SPLIT.with(|s| s.set([ms(built), ms(painted - built), ms(started.elapsed() - painted)]));
        Ok(0)
    })
}

/// Draws on the CPU; `out` receives straight RGBA owned by the host until the next call.
#[unsafe(no_mangle)]
pub extern "C" fn spike_draw_raster(out: *mut *const u8, w: *mut u32, h: *mut u32) -> i32 {
    with(-1, |host| {
        let snap = host.snapshot()?;
        if host.raster.is_none() {
            host.raster = Some(host.factory.create_software_target(host.size.0, host.size.1).map_err(|e| e.to_string())?);
        }
        let target = host.raster.as_mut().unwrap();
        paint(&snap, target.session());
        host.pixels = target.read_pixels();
        // SAFETY: valid out pointers from main.m.
        unsafe {
            *out = host.pixels.as_ptr();
            (*w, *h) = host.size;
        }
        Ok(0)
    })
}

/// `kind` is an `InputKind` value (3 move, 4 down, 5 up, 8 cancel); points are view points.
#[unsafe(no_mangle)]
pub extern "C" fn spike_touch(kind: u32, id: u32, x: f64, y: f64, radius: f64, primary: i32, now_s: f64) -> i32 {
    let Some((root, now)) = with(None, |host| {
        host.now_ns = host.now_ns.max((now_s * 1e9) as u64);
        host.queue.pump(host.now_ns).map_err(|e| format!("{e:?}"))?;
        Ok(Some((Rc::clone(&host.root), host.now_ns)))
    }) else {
        return -1;
    };
    let down = matches!(kind, 3 | 4);
    let packet = PointerPacket {
        kind,
        pointer_id: id,
        device: 0,
        x,
        y,
        state: u32::from(down) | if primary != 0 { STATE_PRIMARY } else { 0 },
        button: if matches!(kind, 4 | 5) { 0 } else { -1 },
        pressure: if down { 0.5 } else { 0.0 },
        contact_width: radius * 2.0,
        contact_height: radius * 2.0,
        ..PointerPacket::default()
    };
    DIRTY.with(|d| d.set(true));
    match pointer_event(&packet, now) {
        Ok(event) => window_input(&root, &event).map_or(-1, |r| i32::from(r.handled)),
        Err(e) => {
            eprintln!("SPIKE touch refused {e:?}");
            -1
        }
    }
}

/// App activation (1) and deactivation (0).
#[unsafe(no_mangle)]
pub extern "C" fn spike_active(active: i32) {
    let root = with(None, |host| Ok(Some((Rc::clone(&host.root), host.now_ns))));
    if let Some((root, now)) = root {
        let kind = if active != 0 { InputKind::Activated } else { InputKind::Deactivated };
        let _ = window_input(&root, &InputEvent::new(kind, now));
        DIRTY.with(|d| d.set(true));
    }
}

/// Before backgrounding: finish GPU work.
#[unsafe(no_mangle)]
pub extern "C" fn spike_gpu_finish() {
    #[cfg(feature = "metal")]
    with((), |host| {
        if let Some(metal) = host.metal.as_mut() {
            metal.flush(true);
        }
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn spike_page_count() -> u32 {
    pages::all_pages().count() as u32
}

/// Selects page `index` exactly as choosing the menu item does.
#[unsafe(no_mangle)]
pub extern "C" fn spike_navigate(index: u32) -> i32 {
    let Some(name) = pages::all_pages().nth(index as usize) else { return -1 };
    DIRTY.with(|d| d.set(true));
    match shell::navigate(name) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("SPIKE navigate {name}: {e}");
            -1
        }
    }
}

/// Index of the page the frame shows (the log uses it to prove what a tap did).
#[unsafe(no_mangle)]
pub extern "C" fn spike_page() -> i32 {
    let Some(page) = shell::current_page() else { return -1 };
    pages::all_pages().position(|n| pages::page_type(n) == Some(page.type_index())).map_or(-2, |i| i as i32)
}

#[unsafe(no_mangle)]
pub extern "C" fn spike_page_name(index: u32, out: *mut u8, cap: usize) -> usize {
    let name = pages::all_pages().nth(index as usize).unwrap_or("?").as_bytes();
    let n = name.len().min(cap);
    // SAFETY: out has cap writable bytes.
    unsafe { std::ptr::copy_nonoverlapping(name.as_ptr(), out, n) };
    n
}

#[unsafe(no_mangle)]
pub extern "C" fn spike_split(part: u32) -> f64 {
    SPLIT.with(|s| s.get()[part as usize % 3])
}

/// Vertical offset of the shown page's own ScrollViewer (its content), to prove a drag scrolled.
#[unsafe(no_mangle)]
pub extern "C" fn spike_scroll_offset() -> f64 {
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_SCROLLVIEWER_VERTICALOFFSET, PROP_USERCONTROL_CONTENT};
    let Some(page) = shell::current_page() else { return -1.0 };
    let uno_props::Value::Object(viewer) = page.get_value(PropertyIndex(PROP_USERCONTROL_CONTENT)) else { return -1.0 };
    match viewer.get_value(PropertyIndex(PROP_SCROLLVIEWER_VERTICALOFFSET)) {
        uno_props::Value::F64(v) => v,
        _ => -1.0,
    }
}

/// Takes the count of ticks that wanted a frame for reason `i` (see `WHY`).
#[unsafe(no_mangle)]
pub extern "C" fn spike_take_reason(i: u32) -> u32 {
    WHY.with(|w| {
        let mut counts = w.get();
        let n = std::mem::take(&mut counts[i as usize % 6]);
        w.set(counts);
        n
    })
}

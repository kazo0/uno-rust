//! SPIKE-03: a Rust-owned `wasm32-unknown-emscripten` module drawing a Skia frame per
//! requestAnimationFrame, linked with libSkiaSharp.a 4.159.0 by .NET's bundled emcc.
//!
//! The browser owns the loop; `main` returns immediately and JS calls `uno_frame(ts)` per frame.
//! `uno_pixels()` exposes the raster surface's RGBA pixels for `putImageData` on a 2D canvas.
#![allow(static_mut_refs, unsafe_op_in_unsafe_fn)]

use std::ffi::c_void;
use std::ptr::{null, null_mut};
use uno_skia_sys as sys;

const SIZE: i32 = 256;
const BYTES: usize = (SIZE * SIZE * 4) as usize;

struct Scene {
    surface: *mut sys::sk_surface_t,
    canvas: *mut sys::sk_canvas_t,
    paint: *mut sys::sk_paint_t,
}

static mut FRAMES: u32 = 0;
static mut SCENE: Option<Scene> = None;
static mut PIXELS: [u8; BYTES] = [0; BYTES];

unsafe fn init() -> Option<Scene> {
    let info = sys::sk_imageinfo_t {
        colorspace: null_mut(),
        width: SIZE,
        height: SIZE,
        colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
        alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
    };
    let surface = sys::sk_surface_new_raster(&info, 0, null());
    if surface.is_null() {
        return None;
    }
    let canvas = sys::sk_surface_get_canvas(surface);
    let paint = sys::sk_paint_new();
    if canvas.is_null() || paint.is_null() {
        return None;
    }
    sys::sk_paint_set_antialias(paint, true);
    sys::sk_paint_set_style(paint, sys::sk_paint_style_t_FILL_SK_PAINT_STYLE);
    Some(Scene { surface, canvas, paint })
}

/// Called once per requestAnimationFrame. Draws a Skia frame and returns the frame count.
#[unsafe(no_mangle)]
pub extern "C" fn uno_frame(ts: f64) -> u32 {
    // SAFETY: single-threaded wasm; the browser calls this on the one thread.
    unsafe {
        if SCENE.is_none() {
            SCENE = init();
        }
        let Some(s) = SCENE.as_mut() else { return 0 };
        FRAMES += 1;

        let t = ts as f32;
        let x = (t * 0.12) % (SIZE as f32 - 96.0);
        let phase = (ts * 0.25) as u32;
        let color = 0xFF00_0000 | ((phase & 0xFF) << 16) | (((phase * 3) & 0xFF) << 8) | ((phase * 7) & 0xFF);

        sys::sk_canvas_clear(s.canvas, 0xFF10_1010);
        sys::sk_paint_set_color(s.paint, color);
        let r = sys::sk_rect_t { left: x, top: 64.0, right: x + 96.0, bottom: 192.0 };
        sys::sk_canvas_draw_rect(s.canvas, &r, s.paint);

        let mut dst = sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: SIZE,
            height: SIZE,
            colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
            alphaType: sys::sk_alphatype_t_UNPREMUL_SK_ALPHATYPE,
        };
        sys::sk_surface_read_pixels(s.surface, &mut dst, (&raw mut PIXELS).cast::<c_void>(), (SIZE * 4) as usize, 0, 0);
        FRAMES
    }
}

/// Pointer to the last frame's RGBA pixels (BYTES long) in wasm memory.
#[unsafe(no_mangle)]
pub extern "C" fn uno_pixels() -> *const u8 {
    (&raw const PIXELS).cast()
}

fn main() {}

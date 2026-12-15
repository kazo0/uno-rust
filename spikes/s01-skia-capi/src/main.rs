//! SPIKE-01: draw through libSkiaSharp's C API from Rust and write a PNG.
//!
//! `s01-skia-capi --out PATH [--backend capi]`; the library path comes from `UNO_SKIA_LIB`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut out = None;
    let mut backend = "capi".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next(),
            "--backend" => backend = args.next().unwrap_or_default(),
            _ => return fail(&format!("unknown argument {a}")),
        }
    }
    let Some(out) = out else { return fail("--out PATH is required") };
    if backend != "capi" {
        return fail(&format!("unsupported backend {backend}"));
    }
    let Ok(lib) = std::env::var("UNO_SKIA_LIB") else {
        return fail("UNO_SKIA_LIB must point at libSkiaSharp");
    };
    let png = match capi::render(&lib) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    if let Err(e) = std::fs::write(&out, &png) {
        return fail(&format!("{out}: {e}"));
    }
    println!("wrote {out} ({} bytes)", png.len());
    ExitCode::SUCCESS
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("s01-skia-capi: {msg}");
    ExitCode::FAILURE
}

/// Every raw Skia call lives here.
mod capi {
    use std::ptr::{null, null_mut};
    use uno_skia_sys as sys;

    const W: i32 = 512;
    const H: i32 = 512;

    fn nn<T>(p: *mut T, what: &str) -> Result<*mut T, String> {
        if p.is_null() { Err(format!("{what} returned null")) } else { Ok(p) }
    }

    pub fn render(lib: &str) -> Result<Vec<u8>, String> {
        let sk = sys::load(lib).map_err(|e| format!("{lib}: {e}"))?;
        unsafe {
            let info = sys::sk_imageinfo_t {
                colorspace: null_mut(),
                width: W,
                height: H,
                colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
                alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
            };
            let surface = nn(sk.sk_surface_new_raster(&info, 0, null()), "sk_surface_new_raster")?;
            let canvas = nn(sk.sk_surface_get_canvas(surface), "sk_surface_get_canvas")?;
            sk.sk_canvas_clear(canvas, 0xFFFF_FFFF);
            let paint = nn(sk.sk_paint_new(), "sk_paint_new")?;
            sk.sk_paint_set_antialias(paint, true);
            sk.sk_paint_set_color(paint, 0xFF00_78D4);
            let r = sys::sk_rect_t { left: 64.0, top: 64.0, right: 448.0, bottom: 320.0 };
            sk.sk_canvas_draw_rect(canvas, &r, paint);
            sk.sk_paint_delete(paint);
            let png = encode_png(&sk, surface);
            sk.sk_surface_unref(surface);
            png
        }
    }

    unsafe fn encode_png(sk: &sys::SkiaSharp, surface: *mut sys::sk_surface_t) -> Result<Vec<u8>, String> {
        unsafe {
            let pixmap = nn(sk.sk_pixmap_new(), "sk_pixmap_new")?;
            let result = (|| {
                if !sk.sk_surface_peek_pixels(surface, pixmap) {
                    return Err("sk_surface_peek_pixels failed".to_string());
                }
                let stream = nn(sk.sk_dynamicmemorywstream_new(), "sk_dynamicmemorywstream_new")?;
                let opts = sys::sk_pngencoder_options_t {
                    fFilterFlags: sys::sk_pngencoder_filterflags_t_ALL_SK_PNGENCODER_FILTER_FLAGS,
                    fZLibLevel: 6,
                    fComments: null_mut(),
                    fGainmap: null(),
                    fGainmapInfo: null(),
                };
                let ok = sk.sk_pngencoder_encode(stream.cast(), pixmap, &opts);
                let data = sk.sk_dynamicmemorywstream_detach_as_data(stream);
                sk.sk_dynamicmemorywstream_destroy(stream);
                if !ok || data.is_null() {
                    return Err("sk_pngencoder_encode failed".to_string());
                }
                let bytes = std::slice::from_raw_parts(sk.sk_data_get_bytes(data), sk.sk_data_get_size(data)).to_vec();
                sk.sk_data_unref(data);
                Ok(bytes)
            })();
            sk.sk_pixmap_destructor(pixmap);
            result
        }
    }
}

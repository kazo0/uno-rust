//! Tracer: load the verified libSkiaSharp, draw into a 4x4 raster surface through the C API,
//! clear it opaque red and read pixel (0,0) back.

use std::ptr::{null, null_mut};

use uno_skia_sys as sys;

#[test]
fn raster_surface_clear_red_reads_back_red() {
    let path = sys::locate_library().expect("libSkiaSharp must be fetchable for the test");
    let sk = sys::load(&path).expect("libSkiaSharp loads");
    let info = sys::sk_imageinfo_t {
        colorspace: null_mut(),
        width: 4,
        height: 4,
        // Skia's N32 premul layout: BGRA_8888 on little-endian (SPIKE-01 PlatformColorType).
        colorType: sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE,
        alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
    };
    let surface = unsafe { sk.sk_surface_new_raster(&info, 0, null()) };
    assert!(!surface.is_null(), "sk_surface_new_raster returned null");
    let canvas = unsafe { sk.sk_surface_get_canvas(surface) };
    assert!(!canvas.is_null(), "sk_surface_get_canvas returned null");

    unsafe { sk.sk_canvas_clear(canvas, 0xFFFF_0000) }; // opaque red, sk_color_t = #AARRGGBB

    let mut dst = [0u32; 4 * 4];
    let mut dst_info = info;
    let ok = unsafe {
        sk.sk_surface_read_pixels(
            surface,
            &mut dst_info,
            dst.as_mut_ptr().cast(),
            4 * 4,
            0,
            0,
        )
    };
    assert!(ok, "sk_surface_read_pixels failed");

    unsafe { sk.sk_surface_unref(surface) };
    assert_eq!(dst[0], 0xFFFF_0000, "pixel (0,0) is opaque red in surface byte order");
}

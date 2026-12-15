//! SPIKE-01: draw Uno's paint vocabulary (SCENE.md) through libSkiaSharp's C API and write a PNG.
//!
//! `s01-skia-capi --out PATH [--backend capi]` renders; `s01-skia-capi --check PATH` decodes a PNG with
//! `sk_codec` and fails unless it is 1024x1024. The library path comes from `UNO_SKIA_LIB`.

use std::process::ExitCode;

const FONT: &[u8] = include_bytes!("../assets/OpenSans-Regular.ttf");
const TEXT: &str = "Uno Skia 123";
const SHAPE_SCALE: i32 = 512; // Uno's SkiaFontFace.ShapeScale
const FONT_SIZE: f32 = 14.0;

fn main() -> ExitCode {
    let mut out = None;
    let mut check = None;
    let mut backend = "capi".to_string();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next(),
            "--check" => check = args.next(),
            "--backend" => backend = args.next().unwrap_or_default(),
            _ => return fail(&format!("unknown argument {a}")),
        }
    }
    let Ok(lib) = std::env::var("UNO_SKIA_LIB") else {
        return fail("UNO_SKIA_LIB must point at libSkiaSharp");
    };
    if let Some(path) = check {
        return match capi::png_size(&lib, &path) {
            Ok((1024, 1024)) => {
                println!("{path}: 1024 x 1024");
                ExitCode::SUCCESS
            }
            Ok((w, h)) => fail(&format!("{path}: {w} x {h}, expected 1024 x 1024")),
            Err(e) => fail(&e),
        };
    }
    let Some(out) = out else { return fail("--out PATH or --check PATH is required") };
    if backend != "capi" {
        return fail(&format!("unsupported backend {backend}"));
    }
    let (glyphs, positions) = shape();
    let png = match capi::render(&lib, &glyphs, &positions) {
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

/// Glyph run G (SCENE.md): HarfBuzz-shaped at ShapeScale, converted to pixels for FONT_SIZE.
fn shape() -> (Vec<u16>, Vec<[f32; 2]>) {
    let font = harfrust::Font::new(FONT.to_vec(), 0).expect("OpenSans-Regular.ttf parses");
    let shaper = harfrust::ShaperFont::new(&font).with_scale(SHAPE_SCALE);
    let mut buf = harfrust::Buffer::new();
    buf.push_str(TEXT);
    buf.guess_segment_properties();
    harfrust::shape(&shaper, &mut buf, harfrust::ShapeOptions::new()).expect("shaping succeeds");
    let k = FONT_SIZE / SHAPE_SCALE as f32;
    let mut pen = 4.0;
    let mut glyphs = Vec::new();
    let mut positions = Vec::new();
    for (info, pos) in buf.glyph_infos().iter().zip(buf.glyph_positions()) {
        glyphs.push(info.glyph_id as u16);
        positions.push([pen + pos.x_offset as f32 * k, -(pos.y_offset as f32) * k]);
        pen += pos.x_advance as f32 * k;
    }
    println!("glyph run G: {} glyphs {:?}, width {pen:.2}", glyphs.len(), glyphs);
    (glyphs, positions)
}

/// Every raw Skia call lives here. Names mirror Uno's SkiaDrawingSession / SkiaDrawingFactory.
#[allow(unsafe_op_in_unsafe_fn, clippy::too_many_arguments)]
mod capi {
    use std::ptr::{null, null_mut};
    use uno_skia_sys as sys;
    use uno_skia_sys::SkiaSharp;

    const SIZE: i32 = 1024;
    type Color = u32; // #AARRGGBB, Skia's sk_color_t
    type M44 = [f32; 16]; // System.Numerics.Matrix4x4 memory order
    type M32 = [f32; 6]; // System.Numerics.Matrix3x2: M11 M12 M21 M22 M31 M32
    const IDENTITY32: M32 = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

    fn rect(l: f32, t: f32, r: f32, b: f32) -> sys::sk_rect_t {
        sys::sk_rect_t { left: l, top: t, right: r, bottom: b }
    }
    fn pt(x: f32, y: f32) -> sys::sk_point_t {
        sys::sk_point_t { x, y }
    }
    fn nn<T>(p: *mut T, what: &str) -> Result<*mut T, String> {
        if p.is_null() { Err(format!("{what} returned null")) } else { Ok(p) }
    }
    fn to_sk_matrix(m: &M32) -> sys::sk_matrix_t {
        sys::sk_matrix_t {
            scaleX: m[0], skewX: m[2], transX: m[4],
            skewY: m[1], scaleY: m[3], transY: m[5],
            persp0: 0.0, persp1: 0.0, persp2: 1.0,
        }
    }
    fn translate_matrix(dx: f32, dy: f32) -> sys::sk_matrix_t {
        to_sk_matrix(&[1.0, 0.0, 0.0, 1.0, dx, dy])
    }
    fn mul32(a: &M32, b: &M32) -> M32 {
        [
            a[0] * b[0] + a[1] * b[2],
            a[0] * b[1] + a[1] * b[3],
            a[2] * b[0] + a[3] * b[2],
            a[2] * b[1] + a[3] * b[3],
            a[4] * b[0] + a[5] * b[2] + b[4],
            a[4] * b[1] + a[5] * b[3] + b[5],
        ]
    }
    fn invert32(m: &M32) -> M32 {
        let det = m[0] * m[3] - m[2] * m[1];
        [
            m[3] / det,
            -m[1] / det,
            -m[2] / det,
            m[0] / det,
            (m[2] * m[5] - m[4] * m[3]) / det,
            (m[4] * m[1] - m[0] * m[5]) / det,
        ]
    }
    fn linear() -> sys::sk_sampling_options_t {
        sys::sk_sampling_options_t {
            fMaxAniso: 0,
            fUseCubic: false,
            fCubic: sys::sk_cubic_resampler_t { fB: 0.0, fC: 0.0 },
            fFilter: sys::sk_filter_mode_t_LINEAR_SK_FILTER_MODE,
            fMipmap: sys::sk_mipmap_mode_t_NONE_SK_MIPMAP_MODE,
        }
    }

    /// Uno's RoundRectangle: rect plus (x, y) radii TL, TR, BR, BL.
    #[derive(Clone, Copy)]
    pub struct RR(sys::sk_rect_t, [[f32; 2]; 4]);
    fn rr(r: sys::sk_rect_t, radii: [[f32; 2]; 4]) -> RR {
        RR(r, radii)
    }
    fn rr_all(r: sys::sk_rect_t, x: f32, y: f32) -> RR {
        RR(r, [[x, y]; 4])
    }

    /// IDrawingSession over one sk_canvas_t (SkiaDrawingSession).
    struct Session<'a> {
        sk: &'a SkiaSharp,
        c: *mut sys::sk_canvas_t,
        paint: *mut sys::sk_paint_t,
        rr: *mut sys::sk_rrect_t,
        rr_inner: *mut sys::sk_rrect_t,
    }

    impl<'a> Session<'a> {
        unsafe fn new(sk: &'a SkiaSharp, c: *mut sys::sk_canvas_t) -> Result<Self, String> {
            Ok(Session {
                sk,
                c,
                paint: nn(sk.sk_paint_new(), "sk_paint_new")?,
                rr: nn(sk.sk_rrect_new(), "sk_rrect_new")?,
                rr_inner: nn(sk.sk_rrect_new(), "sk_rrect_new")?,
            })
        }
        unsafe fn free(self) {
            self.sk.sk_paint_delete(self.paint);
            self.sk.sk_rrect_delete(self.rr);
            self.sk.sk_rrect_delete(self.rr_inner);
        }

        // --- paints (SkiaDrawingSession.Spare/FillPaint/...) ---
        unsafe fn spare(&self) -> *mut sys::sk_paint_t {
            self.sk.sk_paint_reset(self.paint);
            self.paint
        }
        unsafe fn fill(&self, color: Color) -> *mut sys::sk_paint_t {
            let p = self.spare();
            self.sk.sk_paint_set_style(p, sys::sk_paint_style_t_FILL_SK_PAINT_STYLE);
            self.sk.sk_paint_set_color(p, color);
            self.sk.sk_paint_set_antialias(p, true);
            p
        }
        unsafe fn shader_paint(&self, shader: *mut sys::sk_shader_t) -> *mut sys::sk_paint_t {
            let p = self.spare();
            self.sk.sk_paint_set_style(p, sys::sk_paint_style_t_FILL_SK_PAINT_STYLE);
            self.sk.sk_paint_set_color(p, 0xFFFF_FFFF);
            self.sk.sk_paint_set_antialias(p, true);
            self.sk.sk_paint_set_shader(p, shader);
            p
        }
        unsafe fn stroke(&self, color: Color, width: f32) -> *mut sys::sk_paint_t {
            let p = self.spare();
            self.sk.sk_paint_set_style(p, sys::sk_paint_style_t_STROKE_SK_PAINT_STYLE);
            self.sk.sk_paint_set_color(p, color);
            self.sk.sk_paint_set_stroke_width(p, width);
            self.sk.sk_paint_set_antialias(p, true);
            p
        }
        unsafe fn image_paint(&self, opacity: f32, cf: *mut sys::sk_colorfilter_t) -> *mut sys::sk_paint_t {
            let p = self.spare();
            self.sk.sk_paint_set_color(p, ((255.0 * opacity) as u8 as u32) << 24 | 0x00FF_FFFF);
            self.sk.sk_paint_set_antialias(p, true);
            self.sk.sk_paint_set_colorfilter(p, cf);
            p
        }
        unsafe fn layer_paint(&self, cf: *mut sys::sk_colorfilter_t, mode: sys::sk_blendmode_t) -> *mut sys::sk_paint_t {
            let p = self.spare();
            self.sk.sk_paint_set_antialias(p, true);
            self.sk.sk_paint_set_blendmode(p, mode);
            self.sk.sk_paint_set_colorfilter(p, cf);
            p
        }
        unsafe fn set_rr(&self, target: *mut sys::sk_rrect_t, r: &RR) -> *mut sys::sk_rrect_t {
            let radii = r.1.map(|[x, y]| sys::sk_vector_t { x, y });
            self.sk.sk_rrect_set_rect_radii(target, &r.0, radii.as_ptr());
            target
        }

        // --- transform and state ---
        unsafe fn set_matrix(&self, m: &M44) {
            self.sk.sk_canvas_set_matrix(self.c, m.as_ptr().cast());
        }
        unsafe fn total_matrix(&self) -> M44 {
            let mut m = [0f32; 16];
            self.sk.sk_canvas_get_matrix(self.c, m.as_mut_ptr().cast());
            m
        }
        unsafe fn concat(&self, m: &M44) {
            self.sk.sk_canvas_concat(self.c, m.as_ptr().cast());
        }
        unsafe fn translate(&self, dx: f32, dy: f32) {
            self.sk.sk_canvas_translate(self.c, dx, dy);
        }
        unsafe fn scale(&self, sx: f32, sy: f32) {
            self.sk.sk_canvas_scale(self.c, sx, sy);
        }
        unsafe fn save(&self) -> i32 {
            self.sk.sk_canvas_save(self.c)
        }
        unsafe fn save_count(&self) -> i32 {
            self.sk.sk_canvas_get_save_count(self.c)
        }
        unsafe fn restore(&self) {
            self.sk.sk_canvas_restore(self.c);
        }
        unsafe fn restore_to_count(&self, n: i32) {
            self.sk.sk_canvas_restore_to_count(self.c, n);
        }
        unsafe fn save_layer(&self) {
            self.sk.sk_canvas_save_layer(self.c, null(), null());
        }
        unsafe fn save_layer_cf(&self, cf: *mut sys::sk_colorfilter_t) {
            let p = self.layer_paint(cf, sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE);
            self.sk.sk_canvas_save_layer(self.c, null(), p);
        }
        unsafe fn save_layer_mask(&self) {
            let p = self.layer_paint(null_mut(), sys::sk_blendmode_t_DSTIN_SK_BLENDMODE);
            self.sk.sk_canvas_save_layer(self.c, null(), p);
        }
        unsafe fn save_layer_filter(&self, f: *mut sys::sk_imagefilter_t) {
            let p = self.sk.sk_paint_new();
            self.sk.sk_paint_set_imagefilter(p, f);
            self.sk.sk_canvas_save_layer(self.c, null(), p);
            self.sk.sk_paint_delete(p);
        }

        // --- clips ---
        unsafe fn clip_rect(&self, r: sys::sk_rect_t, op: sys::sk_clipop_t) {
            self.sk.sk_canvas_clip_rect_with_operation(self.c, &r, op, true);
        }
        unsafe fn clip_rrect(&self, r: &RR, op: sys::sk_clipop_t) {
            self.sk.sk_canvas_clip_rrect_with_operation(self.c, self.set_rr(self.rr, r), op, true);
        }
        unsafe fn clip_path(&self, path: *mut sys::sk_path_t, op: sys::sk_clipop_t) {
            self.sk.sk_canvas_clip_path_with_operation(self.c, path, op, true);
        }

        // --- draws ---
        unsafe fn clear(&self, color: Color) {
            self.sk.sk_canvas_clear(self.c, color);
        }
        unsafe fn draw_rect(&self, r: sys::sk_rect_t, color: Color) {
            self.sk.sk_canvas_draw_rect(self.c, &r, self.fill(color));
        }
        unsafe fn draw_rect_shader(&self, r: sys::sk_rect_t, shader: *mut sys::sk_shader_t) {
            self.sk.sk_canvas_draw_rect(self.c, &r, self.shader_paint(shader));
            self.sk.sk_paint_set_shader(self.paint, null_mut());
        }
        unsafe fn draw_rounded_rect(&self, r: &RR, color: Color) {
            self.sk.sk_canvas_draw_rrect(self.c, self.set_rr(self.rr, r), self.fill(color));
        }
        unsafe fn draw_rounded_rect_border(&self, outer: &RR, inner: &RR, color: Color) {
            self.sk.sk_canvas_save(self.c);
            self.sk.sk_canvas_clip_rrect_with_operation(
                self.c,
                self.set_rr(self.rr_inner, inner),
                sys::sk_clipop_t_DIFFERENCE_SK_CLIPOP,
                true,
            );
            self.sk.sk_canvas_draw_rrect(self.c, self.set_rr(self.rr, outer), self.fill(color));
            self.sk.sk_canvas_restore(self.c);
        }
        unsafe fn draw_path(&self, path: *mut sys::sk_path_t, color: Color) {
            self.sk.sk_canvas_draw_path(self.c, path, self.fill(color));
        }
        unsafe fn draw_paths(&self, instances: &[(*mut sys::sk_path_t, f32, f32)], color: Color) {
            match instances {
                [] => {}
                [(p, dx, dy)] => {
                    self.save();
                    self.translate(*dx, *dy);
                    self.draw_path(*p, color);
                    self.restore();
                }
                _ => {
                    // All instances here share the Winding rule, so Uno's merged branch applies.
                    let b = self.sk.sk_pathbuilder_new();
                    self.sk.sk_pathbuilder_set_filltype(b, sys::sk_path_filltype_t_WINDING_SK_PATH_FILLTYPE);
                    for (p, dx, dy) in instances {
                        let mut m = translate_matrix(*dx, *dy);
                        self.sk.sk_pathbuilder_add_path_matrix(b, *p, &mut m, sys::sk_path_add_mode_t_APPEND_SK_PATH_ADD_MODE);
                    }
                    let merged = self.sk.sk_pathbuilder_detach_path(b);
                    self.sk.sk_pathbuilder_delete(b);
                    self.draw_path(merged, color);
                    self.sk.sk_path_delete(merged);
                }
            }
        }
        unsafe fn text_blob(&self, font: *mut sys::sk_font_t, glyphs: &[u16], pos: &[[f32; 2]], baseline: f32, paint: *mut sys::sk_paint_t) {
            if glyphs.is_empty() {
                return; // Uno returns before building a blob
            }
            let b = self.sk.sk_textblob_builder_new();
            let mut run: sys::sk_textblob_builder_runbuffer_t = std::mem::zeroed();
            self.sk.sk_textblob_builder_alloc_run_pos(b, font, glyphs.len() as i32, null(), &mut run);
            if !run.glyphs.is_null() && !run.pos.is_null() {
                std::ptr::copy_nonoverlapping(glyphs.as_ptr(), run.glyphs.cast::<u16>(), glyphs.len());
                std::ptr::copy_nonoverlapping(pos.as_ptr().cast::<f32>(), run.pos.cast::<f32>(), pos.len() * 2);
            }
            let blob = self.sk.sk_textblob_builder_make(b);
            if !blob.is_null() {
                self.sk.sk_canvas_draw_text_blob(self.c, blob, 0.0, baseline, paint);
                self.sk.sk_textblob_unref(blob);
            }
            self.sk.sk_textblob_builder_delete(b);
        }
        unsafe fn draw_glyph_run(&self, font: *mut sys::sk_font_t, glyphs: &[u16], pos: &[[f32; 2]], baseline: f32, color: Color) {
            self.text_blob(font, glyphs, pos, baseline, self.fill(color));
        }
        unsafe fn stroke_glyph_run(&self, font: *mut sys::sk_font_t, glyphs: &[u16], pos: &[[f32; 2]], baseline: f32, color: Color, width: f32) {
            self.text_blob(font, glyphs, pos, baseline, self.stroke(color, width));
        }
        unsafe fn draw_shadow(&self, path: *mut sys::sk_path_t, color: Color, sx: f32, sy: f32, additive: bool) {
            let p = self.spare();
            self.sk.sk_paint_set_style(p, sys::sk_paint_style_t_FILL_SK_PAINT_STYLE);
            self.sk.sk_paint_set_color(p, color);
            self.sk.sk_paint_set_antialias(p, true);
            self.sk.sk_paint_set_blendmode(
                p,
                if additive { sys::sk_blendmode_t_PLUS_SK_BLENDMODE } else { sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE },
            );
            // SKMaskFilter.CreateBlur(style, sigma) -> sk_maskfilter_new_blur (audit, coverage.csv).
            let blur = |s: f32| self.sk.sk_maskfilter_new_blur(sys::sk_blurstyle_t_NORMAL_SK_BLUR_STYLE, s);
            if sx == sy || (sx <= 0.0 && sy <= 0.0) {
                let mf = if sx > 0.0 { blur(sx) } else { null_mut() };
                self.sk.sk_paint_set_maskfilter(p, mf);
                self.sk.sk_canvas_draw_path(self.c, path, p);
                if !mf.is_null() {
                    self.sk.sk_maskfilter_unref(mf);
                }
            } else if sx <= 0.0 || sy <= 0.0 {
                let f = self.sk.sk_imagefilter_new_blur(sx.max(0.0), sy.max(0.0), sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE, null(), null());
                self.sk.sk_paint_set_imagefilter(p, f);
                self.sk.sk_canvas_draw_path(self.c, path, p);
                self.sk.sk_paint_set_imagefilter(p, null_mut());
                self.sk.sk_imagefilter_unref(f);
            } else {
                let mf = blur(sx);
                self.sk.sk_paint_set_maskfilter(p, mf);
                let ratio = sy / sx;
                self.save();
                self.scale(1.0, ratio);
                let scaled = self.sk.sk_path_new();
                let m = to_sk_matrix(&[1.0, 0.0, 0.0, 1.0 / ratio, 0.0, 0.0]);
                self.sk.sk_path_transform_to_dest(path, &m, scaled);
                self.sk.sk_canvas_draw_path(self.c, scaled, p);
                self.sk.sk_path_delete(scaled);
                self.restore();
                self.sk.sk_maskfilter_unref(mf);
            }
        }
        unsafe fn stroke_path(&self, path: *mut sys::sk_path_t, color: Color, width: f32, join: sys::sk_stroke_join_t) {
            let p = self.stroke(color, width);
            self.sk.sk_paint_set_stroke_join(p, join);
            self.sk.sk_canvas_draw_path(self.c, path, p);
        }
        unsafe fn draw_line(&self, x0: f32, y0: f32, x1: f32, y1: f32, color: Color, width: f32) {
            self.sk.sk_canvas_draw_line(self.c, x0, y0, x1, y1, self.stroke(color, width));
        }
        unsafe fn draw_image(&self, img: *mut sys::sk_image_t, x: f32, y: f32, opacity: f32) {
            self.sk.sk_canvas_draw_image(self.c, img, x, y, &linear(), self.image_paint(opacity, null_mut()));
        }
        unsafe fn draw_image_cf(&self, img: *mut sys::sk_image_t, x: f32, y: f32, cf: *mut sys::sk_colorfilter_t) {
            self.sk.sk_canvas_draw_image(self.c, img, x, y, &linear(), self.image_paint(1.0, cf));
            self.sk.sk_paint_set_colorfilter(self.paint, null_mut());
        }
        unsafe fn draw_image_tiled(&self, img: *mut sys::sk_image_t, dst: sys::sk_rect_t, tx: sys::sk_shader_tilemode_t, ty: sys::sk_shader_tilemode_t, opacity: f32) {
            let local = translate_matrix(dst.left, dst.top);
            let shader = self.sk.sk_image_make_shader(img, tx, ty, &linear(), &local);
            let p = self.image_paint(opacity, null_mut());
            self.sk.sk_paint_set_shader(p, shader);
            self.sk.sk_canvas_draw_rect(self.c, &dst, p);
            self.sk.sk_paint_set_shader(p, null_mut());
            self.sk.sk_shader_unref(shader);
        }
        unsafe fn draw_image_nine_slice(&self, img: *mut sys::sk_image_t, center: sys::sk_rect_t, dst: sys::sk_rect_t, hollow: bool) {
            let ic = sys::sk_irect_t {
                left: center.left as i32,
                top: center.top as i32,
                right: center.right as i32,
                bottom: center.bottom as i32,
            };
            let p = self.image_paint(1.0, null_mut());
            // Assumed SKFilterMode.Nearest for SKCanvas.DrawImageNinePatch (the audit resolves functions, not
            // argument values); 01-11's pixel comparison against Uno's own render settles it.
            let nearest = sys::sk_filter_mode_t_NEAREST_SK_FILTER_MODE;
            if hollow {
                self.save();
                // Uno clips the SKRectI centre (image pixels) in canvas space, as written.
                let cr = rect(ic.left as f32, ic.top as f32, ic.right as f32, ic.bottom as f32);
                self.clip_rect(cr, sys::sk_clipop_t_DIFFERENCE_SK_CLIPOP);
                self.sk.sk_canvas_draw_image_nine(self.c, img, &ic, &dst, nearest, p);
                self.restore();
            } else {
                self.sk.sk_canvas_draw_image_nine(self.c, img, &ic, &dst, nearest, p);
            }
        }
        unsafe fn draw_effect_backdrop(&self, f: *mut sys::sk_imagefilter_t, opacity: f32) {
            let mut rec = sys::sk_canvas_savelayerrec_t { fBounds: null_mut(), fPaint: null_mut(), fBackdrop: f, fFlags: 0 };
            let mut paint = null_mut();
            if opacity < 1.0 {
                paint = self.sk.sk_paint_new();
                self.sk.sk_paint_set_color(paint, ((255.0 * opacity) as u8 as u32) << 24 | 0x00FF_FFFF);
                rec.fPaint = paint;
            }
            self.sk.sk_canvas_save_layer_rec(self.c, &rec);
            self.sk.sk_canvas_restore(self.c);
            if !paint.is_null() {
                self.sk.sk_paint_delete(paint);
            }
        }
        unsafe fn replay(&self, picture: *mut sys::sk_picture_t) {
            if !picture.is_null() {
                self.sk.sk_canvas_draw_picture(self.c, picture, null(), null());
            }
        }
    }

    // --- IDrawingFactory (SkiaDrawingFactory) ---

    unsafe fn texture(sk: &SkiaSharp, w: i32, h: i32, bgra_premul: &[u8]) -> Result<*mut sys::sk_image_t, String> {
        let info = sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: w,
            height: h,
            colorType: sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE,
            alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
        };
        nn(sk.sk_image_new_raster_copy(&info, bgra_premul.as_ptr().cast(), w as usize * 4), "sk_image_new_raster_copy")
    }

    unsafe fn render_offscreen(sk: &SkiaSharp, w: i32, h: i32, render: impl FnOnce(&Session)) -> Result<*mut sys::sk_image_t, String> {
        let info = sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: w,
            height: h,
            colorType: sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE, // SKImageInfo.PlatformColorType on Windows
            alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
        };
        let surface = nn(sk.sk_surface_new_raster(&info, 0, null()), "sk_surface_new_raster")?;
        let c = sk.sk_surface_get_canvas(surface);
        sk.sk_canvas_clear(c, 0);
        let s = Session::new(sk, c)?;
        render(&s);
        s.free();
        let img = sk.sk_surface_new_image_snapshot(surface);
        sk.sk_surface_unref(surface);
        nn(img, "sk_surface_new_image_snapshot")
    }

    unsafe fn linear_gradient(sk: &SkiaSharp, start: [f32; 2], end: [f32; 2], colors: &[Color], pos: &[f32], tile: sys::sk_shader_tilemode_t, local: &M32) -> *mut sys::sk_shader_t {
        let pts = [pt(start[0], start[1]), pt(end[0], end[1])];
        sk.sk_shader_new_linear_gradient(pts.as_ptr(), colors.as_ptr(), pos.as_ptr(), colors.len() as i32, tile, &to_sk_matrix(local))
    }

    unsafe fn radial_gradient(sk: &SkiaSharp, center: [f32; 2], origin: [f32; 2], rx: f32, ry: f32, colors: &[Color], pos: &[f32], tile: sys::sk_shader_tilemode_t, local: &M32) -> *mut sys::sk_shader_t {
        let last = *colors.last().unwrap_or(&0);
        // ComputeRadiusAndScale
        let (radius, squash) = if rx == 0.0 || ry == 0.0 {
            (0.0, IDENTITY32)
        } else if rx >= ry {
            let k = ry / rx;
            (rx, [1.0, 0.0, 0.0, k, 0.0, center[1] - k * center[1]])
        } else {
            let k = rx / ry;
            (ry, [k, 0.0, 0.0, 1.0, center[0] - k * center[0], 0.0])
        };
        if radius <= 0.0 {
            return sk.sk_shader_new_color(last);
        }
        let total = mul32(&squash, local);
        let sk_total = to_sk_matrix(&total);
        if center == origin {
            return sk.sk_shader_new_radial_gradient(&pt(center[0], center[1]), radius, colors.as_ptr(), pos.as_ptr(), colors.len() as i32, tile, &sk_total);
        }
        let rev_colors: Vec<Color> = colors.iter().rev().copied().collect();
        let rev_pos: Vec<f32> = pos.iter().map(|&p| if p > 0.0 && p < 1.0 { (1.0 - p).abs() } else { p }).collect();
        let inv = invert32(&total);
        let o = [origin[0] * inv[0] + origin[1] * inv[2] + inv[4], origin[0] * inv[1] + origin[1] * inv[3] + inv[5]];
        let conical = sk.sk_shader_new_two_point_conical_gradient(
            &pt(center[0], center[1]), radius, &pt(o[0], o[1]), 0.0,
            rev_colors.as_ptr(), rev_pos.as_ptr(), rev_colors.len() as i32, tile, &sk_total,
        );
        let fallback = sk.sk_shader_new_color(last);
        // SKShader.CreateCompose(a, b) == blend SrcOver(dst a, src b)
        let composed = sk.sk_shader_new_blend(sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE, fallback, conical);
        sk.sk_shader_unref(fallback);
        sk.sk_shader_unref(conical);
        composed
    }

    unsafe fn tint(sk: &SkiaSharp, color: Color) -> *mut sys::sk_colorfilter_t {
        sk.sk_colorfilter_new_mode(color, sys::sk_blendmode_t_SRCIN_SK_BLENDMODE)
    }

    unsafe fn color_matrix(sk: &SkiaSharp, m: &[f32; 20]) -> *mut sys::sk_colorfilter_t {
        sk.sk_colorfilter_new_color_matrix(m.as_ptr())
    }

    unsafe fn drop_shadow(sk: &SkiaSharp, dx: f32, dy: f32, sx: f32, sy: f32, color: Color) -> *mut sys::sk_imagefilter_t {
        let tint = sk.sk_colorfilter_new_mode(color, sys::sk_blendmode_t_MODULATE_SK_BLENDMODE);
        let tint_filter = sk.sk_imagefilter_new_color_filter(tint, null(), null());
        let blur = sk.sk_imagefilter_new_blur(sx, sy, sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE, null(), null());
        let composed = sk.sk_imagefilter_new_compose(blur, tint_filter);
        let root = sk.sk_imagefilter_new_offset(dx, dy, composed, null());
        sk.sk_colorfilter_unref(tint);
        sk.sk_imagefilter_unref(tint_filter);
        sk.sk_imagefilter_unref(blur);
        sk.sk_imagefilter_unref(composed);
        root
    }

    /// Uno's contrast SkSL, verbatim apart from whitespace (SkiaEffectFuser, clamp = true).
    const CONTRAST_SKSL_UNO: &str = "uniform shader input;
uniform half contrastValue;
CONTRAST_BODY
half4 main()
{
	return Contrast(clamp(sample(input), 0.0, 1.0), contrastValue);
}
";
    /// The same contrast as a current-SkSL colour-filter effect (cell 46 probe; not Uno's code).
    const CONTRAST_SKSL_M159: &str = "uniform half contrastValue;
CONTRAST_BODY
half4 main(half4 color)
{
	return Contrast(clamp(color, 0.0, 1.0), contrastValue);
}
";
    const CONTRAST_BODY: &str = "half4 Premultiply(half4 color) { color.rgb *= color.a; return color; }
half4 UnPremultiply(half4 color) { color.rgb = (color.a == 0) ? half3(0, 0, 0) : (color.rgb / color.a); return color; }
half4 Contrast(half4 color, half contrast)
{
	color = UnPremultiply(color);
	half s = 1 - (3.0 / 4.0) * contrast;
	half c2 = s - 1;
	half b2 = 4 - 3 * s;
	half a2 = 2 * c2;
	half b1 = s;
	half a1 = -a2;
	half3 lowResult = color.rgb * (color.rgb * a1 + b1);
	half3 highResult = color.rgb * (color.rgb * a2 + b2) + c2;
	half3 comparisonResult = half3(0.0);
	comparisonResult.r = (color.rgb.r < 0.5) ? 1.0 : 0.0;
	comparisonResult.g = (color.rgb.g < 0.5) ? 1.0 : 0.0;
	comparisonResult.b = (color.rgb.b < 0.5) ? 1.0 : 0.0;
	color.rgb = mix(lowResult, highResult, comparisonResult);
	return Premultiply(color);
}";

    /// CreateEffectFilter(Contrast(Blur(SourceInput, 2, false), 0.8, clamp: true), bounds).
    /// `uno = true` follows SkiaEffectFuser exactly (shader effect + one null child); `Ok(None)` is its
    /// "could not realize" result, which makes Uno paint nothing. `uno = false` is the cell 46 probe.
    unsafe fn effect_filter(sk: &SkiaSharp, bounds: sys::sk_rect_t, uno: bool) -> Result<Option<*mut sys::sk_imagefilter_t>, String> {
        let sksl = if uno { CONTRAST_SKSL_UNO } else { CONTRAST_SKSL_M159 }.replace("CONTRAST_BODY", CONTRAST_BODY);
        let src = sk.sk_string_new_with_copy(sksl.as_ptr().cast(), sksl.len());
        let err = sk.sk_string_new_empty();
        let effect = if uno { sk.sk_runtimeeffect_make_for_shader(src, err) } else { sk.sk_runtimeeffect_make_for_color_filter(src, err) };
        let message = std::ffi::CStr::from_ptr(sk.sk_string_get_c_str(err)).to_string_lossy().into_owned();
        sk.sk_string_destructor(src);
        sk.sk_string_destructor(err);
        if effect.is_null() {
            println!("contrast effect ({}): SkSL rejected, CreateEffectFilter -> null:\n{}", if uno { "Uno SkSL" } else { "m159 SkSL" }, message.trim_end());
            return Ok(None);
        }
        let contrast: f32 = 0.8;
        let uniforms = sk.sk_data_new_with_copy((&contrast as *const f32).cast(), 4);
        let mut children: [*mut sys::sk_flattenable_t; 1] = [null_mut()];
        let cf = sk.sk_runtimeeffect_make_color_filter(effect, uniforms, children.as_mut_ptr(), if uno { 1 } else { 0 });
        sk.sk_data_unref(uniforms);
        sk.sk_runtimeeffect_unref(effect);
        let cf = nn(cf, "sk_runtimeeffect_make_color_filter")?;
        let blur = sk.sk_imagefilter_new_blur(2.0, 2.0, sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE, null(), &bounds);
        let f = sk.sk_imagefilter_new_color_filter(cf, blur, &bounds);
        sk.sk_colorfilter_unref(cf);
        sk.sk_imagefilter_unref(blur);
        nn(f, "sk_imagefilter_new_color_filter").map(Some)
    }

    /// CreateRecording + Finish: an SKPicture recorded with Uno's cull bounds.
    unsafe fn record(sk: &SkiaSharp, draw: impl FnOnce(&Session)) -> Result<*mut sys::sk_picture_t, String> {
        const SAFE_EDGE: f32 = 2147483520.0 / 4.0 - 1.0;
        let recorder = nn(sk.sk_picture_recorder_new(), "sk_picture_recorder_new")?;
        let bounds = rect(-SAFE_EDGE, -SAFE_EDGE, SAFE_EDGE, SAFE_EDGE);
        let c = nn(sk.sk_picture_recorder_begin_recording(recorder, &bounds), "sk_picture_recorder_begin_recording")?;
        let s = Session::new(sk, c)?;
        draw(&s);
        s.free();
        let pic = sk.sk_picture_recorder_end_recording(recorder);
        sk.sk_picture_recorder_delete(recorder);
        Ok(pic)
    }

    unsafe fn path(sk: &SkiaSharp, build: impl FnOnce(*mut sys::sk_pathbuilder_t)) -> *mut sys::sk_path_t {
        let b = sk.sk_pathbuilder_new();
        build(b);
        let p = sk.sk_pathbuilder_detach_path(b);
        sk.sk_pathbuilder_delete(b);
        p
    }
    unsafe fn poly(sk: &SkiaSharp, pts: &[[f32; 2]], close: bool) -> *mut sys::sk_path_t {
        path(sk, |b| {
            sk.sk_pathbuilder_move_to(b, pts[0][0], pts[0][1]);
            for p in &pts[1..] {
                sk.sk_pathbuilder_line_to(b, p[0], p[1]);
            }
            if close {
                sk.sk_pathbuilder_close(b);
            }
        })
    }
    unsafe fn circle(sk: &SkiaSharp, x: f32, y: f32, r: f32) -> *mut sys::sk_path_t {
        path(sk, |b| sk.sk_pathbuilder_add_circle(b, x, y, r, sys::sk_path_direction_t_CW_SK_PATH_DIRECTION))
    }
    unsafe fn rect_path(sk: &SkiaSharp, r: sys::sk_rect_t) -> *mut sys::sk_path_t {
        path(sk, |b| sk.sk_pathbuilder_add_rect(b, &r, sys::sk_path_direction_t_CW_SK_PATH_DIRECTION))
    }

    fn quadrants() -> Vec<u8> {
        let mut px = Vec::with_capacity(32 * 32 * 4);
        for y in 0..32 {
            for x in 0..32 {
                let c: Color = match (x < 16, y < 16) {
                    (true, true) => 0xFFE81123,
                    (false, true) => 0xFF107C10,
                    (true, false) => 0xFF0078D4,
                    (false, false) => 0xFFFFB900,
                };
                px.extend_from_slice(&bgra(c));
            }
        }
        px
    }
    fn nine_source() -> Vec<u8> {
        let mut px = Vec::with_capacity(24 * 24 * 4);
        for y in 0..24 {
            for x in 0..24 {
                let inner = (8..16).contains(&x) && (8..16).contains(&y);
                px.extend_from_slice(&bgra(if inner { 0xFFFFB900 } else { 0xFF5C2D91 }));
            }
        }
        px
    }
    fn image_i() -> Vec<u8> {
        let mut px = Vec::with_capacity(32 * 32 * 4);
        for _y in 0..32 {
            for x in 0..32u32 {
                px.extend_from_slice(&[0, (x * 8) as u8, (255 - x * 8) as u8, 255]);
            }
        }
        px
    }
    fn bgra(c: Color) -> [u8; 4] {
        // Opaque colours only, so premultiplication is the identity.
        [c as u8, (c >> 8) as u8, (c >> 16) as u8, (c >> 24) as u8]
    }

    const GRAY: [f32; 20] = [
        0.2126, 0.7152, 0.0722, 0.0, 0.0,
        0.2126, 0.7152, 0.0722, 0.0, 0.0,
        0.2126, 0.7152, 0.0722, 0.0, 0.0,
        0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    const STAR: [[f32; 2]; 10] = [
        [56.0, 8.0], [68.0, 42.0], [104.0, 42.0], [75.0, 63.0], [86.0, 98.0],
        [56.0, 77.0], [26.0, 98.0], [37.0, 63.0], [8.0, 42.0], [44.0, 42.0],
    ];

    pub fn render(lib: &str, glyphs: &[u16], positions: &[[f32; 2]]) -> Result<Vec<u8>, String> {
        let sk = sys::load(lib).map_err(|e| format!("{lib}: {e}"))?;
        unsafe {
            let info = sys::sk_imageinfo_t {
                colorspace: null_mut(),
                width: SIZE,
                height: SIZE,
                colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
                alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
            };
            let surface = nn(sk.sk_surface_new_raster(&info, 0, null()), "sk_surface_new_raster")?;
            let canvas = nn(sk.sk_surface_get_canvas(surface), "sk_surface_get_canvas")?;
            let s = Session::new(&sk, canvas)?;
            let result = scene(&sk, &s, glyphs, positions);
            s.free();
            let png = result.and_then(|_| encode_png(&sk, surface));
            sk.sk_surface_unref(surface);
            png
        }
    }

    unsafe fn scene(sk: &SkiaSharp, s: &Session, glyphs: &[u16], positions: &[[f32; 2]]) -> Result<(), String> {
        use sys::sk_clipop_t_DIFFERENCE_SK_CLIPOP as DIFFERENCE;
        use sys::sk_clipop_t_INTERSECT_SK_CLIPOP as INTERSECT;
        s.clear(0xFFFF_FFFF);

        // Shared resources (SCENE.md).
        let data = nn(sk.sk_data_new_with_copy(super::FONT.as_ptr().cast(), super::FONT.len()), "sk_data_new_with_copy")?;
        let mgr = nn(sk.sk_fontmgr_create_default(), "sk_fontmgr_create_default")?;
        let typeface = nn(sk.sk_fontmgr_create_from_data(mgr, data, 0), "sk_fontmgr_create_from_data")?;
        let font = nn(sk.sk_font_new_with_values(typeface, super::FONT_SIZE, 1.0, 0.0), "sk_font_new_with_values")?;
        sk.sk_font_set_edging(font, sys::sk_font_edging_t_ANTIALIAS_SK_FONT_EDGING);
        sk.sk_font_set_subpixel(font, true);
        let t = texture(sk, 32, 32, &quadrants())?;
        let n = texture(sk, 24, 24, &nine_source())?;
        let d = nn(drop_shadow(sk, 4.0, 4.0, 3.0, 3.0, 0x99000000), "drop_shadow")?;
        let star = poly(sk, &STAR, true);
        let c12 = circle(sk, 0.0, 0.0, 12.0);
        let gray = nn(color_matrix(sk, &GRAY), "sk_colorfilter_new_color_matrix")?;
        let mut picture = null_mut();

        for cell in 1..=46 {
            let (col, row) = ((cell - 1) % 8, (cell - 1) / 8);
            let c = s.save();
            s.translate((col * 128 + 8) as f32, (row * 128 + 8) as f32);
            match cell {
                1 => {
                    let (cs, sn) = (30f32.to_radians().cos(), 30f32.to_radians().sin());
                    s.set_matrix(&[cs, sn, 0.0, 0.0, -sn, cs, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 64.0, 64.0, 0.0, 1.0]);
                    s.draw_rect(rect(-32.0, -32.0, 32.0, 32.0), 0xFF0078D4);
                }
                2 => {
                    s.concat(&[1.0, 0.0, 0.0, 0.0, 0.3, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
                    s.draw_rect(rect(16.0, 16.0, 72.0, 96.0), 0xFFD83B01);
                }
                3 => {
                    s.translate(24.0, 40.0);
                    s.draw_rect(rect(0.0, 0.0, 64.0, 32.0), 0xFF107C10);
                }
                4 => {
                    s.scale(2.0, 1.5);
                    s.draw_rect(rect(8.0, 8.0, 40.0, 48.0), 0xFF5C2D91);
                }
                5 => {
                    let before = s.save_count();
                    let ret = s.save();
                    let inside = s.save_count();
                    s.translate(48.0, 0.0);
                    let m = s.total_matrix();
                    s.draw_rect(rect(0.0, 16.0, 48.0, 64.0), 0xFFE81123);
                    s.restore();
                    s.draw_rect(rect(16.0, 64.0, 64.0, 96.0), 0xFF0078D4);
                    println!(
                        "cell 5: SaveCount before {before}, Save() returned {ret}, inside {inside}, after {}; TotalMatrix M41,M42 = {},{}",
                        s.save_count(), m[12], m[13]
                    );
                }
                6 => {
                    s.save();
                    s.scale(4.0, 4.0);
                    s.restore();
                    s.draw_rect(rect(16.0, 16.0, 96.0, 96.0), 0xFF008575);
                }
                7 => {
                    let k = s.save();
                    s.save();
                    s.translate(100.0, 100.0);
                    s.save();
                    s.restore_to_count(k);
                    s.draw_rect(rect(16.0, 16.0, 96.0, 96.0), 0xFFCA5010);
                }
                8 => {
                    s.save_layer();
                    s.draw_rect(rect(16.0, 16.0, 72.0, 72.0), 0x800078D4);
                    s.draw_rect(rect(40.0, 40.0, 96.0, 96.0), 0x80E81123);
                    s.restore();
                }
                9 => {
                    s.save_layer_cf(gray);
                    s.draw_rect(rect(16.0, 16.0, 72.0, 72.0), 0xFFE81123);
                    s.draw_rect(rect(40.0, 40.0, 96.0, 96.0), 0xFF0078D4);
                    s.restore();
                }
                10 => {
                    s.clip_rect(rect(0.0, 0.0, 112.0, 112.0), INTERSECT);
                    s.save_layer();
                    s.draw_rect(rect(16.0, 16.0, 96.0, 96.0), 0xFF0078D4);
                    s.save_layer_mask();
                    let mask = circle(sk, 56.0, 56.0, 36.0);
                    s.draw_path(mask, 0xFF000000);
                    sk.sk_path_delete(mask);
                    s.restore();
                    s.restore();
                }
                11 => {
                    s.save_layer_filter(d);
                    s.draw_rounded_rect(&rr_all(rect(16.0, 16.0, 88.0, 88.0), 12.0, 12.0), 0xFF0078D4);
                    s.restore();
                }
                12 => {
                    s.clip_rect(rect(16.0, 16.0, 96.0, 96.0), INTERSECT);
                    s.clip_rect(rect(40.0, 40.0, 72.0, 72.0), DIFFERENCE);
                    s.draw_rect(rect(0.0, 0.0, 112.0, 112.0), 0xFF0078D4);
                }
                13 => {
                    let r = rr(rect(16.0, 16.0, 96.0, 96.0), [[32.0, 16.0], [24.0, 24.0], [24.0, 24.0], [8.0, 8.0]]);
                    s.clip_rrect(&r, INTERSECT);
                    s.draw_rect(rect(0.0, 0.0, 112.0, 112.0), 0xFF107C10);
                }
                14 => {
                    s.clip_path(star, INTERSECT);
                    s.draw_rect(rect(0.0, 0.0, 112.0, 112.0), 0xFF5C2D91);
                }
                15 => {
                    s.clip_rect(rect(16.0, 16.0, 96.0, 96.0), INTERSECT);
                    s.clear(0xFFFFB900);
                }
                16 => s.draw_rect(rect(16.0, 16.0, 96.0, 96.0), 0xFF0078D4),
                17 => {
                    let g = linear_gradient(sk, [16.0, 16.0], [96.0, 16.0], &[0xFF0078D4, 0xFFFFFFFF], &[0.0, 1.0], sys::sk_shader_tilemode_t_CLAMP_SK_SHADER_TILEMODE, &IDENTITY32);
                    s.draw_rect_shader(rect(16.0, 16.0, 96.0, 96.0), nn(g, "linear gradient")?);
                    sk.sk_shader_unref(g);
                }
                18 => {
                    let r = rr(rect(16.0, 24.0, 96.0, 88.0), [[24.0, 24.0], [8.0, 8.0], [24.0, 12.0], [0.0, 0.0]]);
                    s.draw_rounded_rect(&r, 0xFFD83B01);
                }
                19 => s.draw_rounded_rect_border(
                    &rr_all(rect(16.0, 16.0, 96.0, 96.0), 16.0, 16.0),
                    &rr_all(rect(24.0, 24.0, 88.0, 88.0), 8.0, 8.0),
                    0xFF0078D4,
                ),
                20 => {
                    let p = path(sk, |b| {
                        sk.sk_pathbuilder_move_to(b, 16.0, 96.0);
                        sk.sk_pathbuilder_line_to(b, 56.0, 16.0);
                        sk.sk_pathbuilder_line_to(b, 96.0, 96.0);
                        sk.sk_pathbuilder_cubic_to(b, 76.0, 72.0, 36.0, 72.0, 16.0, 96.0);
                        sk.sk_pathbuilder_close(b);
                    });
                    s.draw_path(p, 0xFF008575);
                    sk.sk_path_delete(p);
                }
                21 => s.draw_paths(&[(c12, 28.0, 56.0), (c12, 56.0, 56.0), (c12, 84.0, 56.0)], 0xFFE81123),
                22 => s.draw_glyph_run(font, glyphs, positions, 60.0, 0xFF000000),
                23 => s.stroke_glyph_run(font, glyphs, positions, 60.0, 0xFF0078D4, 0.75),
                24 => {
                    // Dark backdrop so the additive (Plus) shadow shows; Plus over white stays white.
                    s.draw_rect(rect(8.0, 56.0, 104.0, 104.0), 0xFF202020);
                    for (r, color, sx, sy, add) in [
                        (rect(16.0, 16.0, 48.0, 48.0), 0x99000000, 3.0, 3.0, false),
                        (rect(64.0, 16.0, 96.0, 48.0), 0x99000000, 0.0, 4.0, false),
                        (rect(24.0, 64.0, 88.0, 96.0), 0x990078D4, 2.0, 5.0, true),
                    ] {
                        let p = rect_path(sk, r);
                        s.draw_shadow(p, color, sx, sy, add);
                        sk.sk_path_delete(p);
                    }
                }
                25 => {
                    let p = poly(sk, &[[16.0, 88.0], [40.0, 24.0], [64.0, 88.0], [88.0, 24.0]], false);
                    s.stroke_path(p, 0xFF5C2D91, 6.0, sys::sk_stroke_join_t_ROUND_SK_STROKE_JOIN);
                    sk.sk_path_delete(p);
                }
                26 => {
                    s.draw_line(16.0, 16.0, 96.0, 96.0, 0xFFE81123, 4.0);
                    s.draw_line(16.0, 96.0, 96.0, 16.0, 0xFF000000, 1.0);
                }
                27 => {
                    s.draw_image(t, 16.0, 16.0, 1.0);
                    s.draw_image(t, 56.0, 56.0, 0.5);
                }
                28 => {
                    let cf = tint(sk, 0xFF107C10);
                    s.draw_image_cf(t, 40.0, 40.0, cf);
                    sk.sk_colorfilter_unref(cf);
                }
                29 => s.draw_image_tiled(
                    t,
                    rect(8.0, 8.0, 104.0, 104.0),
                    sys::sk_shader_tilemode_t_REPEAT_SK_SHADER_TILEMODE,
                    sys::sk_shader_tilemode_t_MIRROR_SK_SHADER_TILEMODE,
                    1.0,
                ),
                30 => {
                    s.draw_image_nine_slice(n, rect(8.0, 8.0, 16.0, 16.0), rect(8.0, 8.0, 104.0, 56.0), false);
                    s.draw_image_nine_slice(n, rect(8.0, 8.0, 16.0, 16.0), rect(8.0, 64.0, 104.0, 104.0), true);
                }
                31 => {
                    bars(s);
                    s.clip_rect(rect(32.0, 32.0, 80.0, 80.0), INTERSECT);
                    let f = sk.sk_imagefilter_new_blur(3.0, 3.0, sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE, null(), null());
                    s.draw_effect_backdrop(f, 0.5);
                    sk.sk_imagefilter_unref(f);
                }
                32 => {
                    let img = render_offscreen(sk, 48, 48, |o| {
                        o.draw_rounded_rect(&rr_all(rect(0.0, 0.0, 48.0, 48.0), 12.0, 12.0), 0xFF0078D4);
                        o.draw_line(8.0, 8.0, 40.0, 40.0, 0xFFFFFFFF, 3.0);
                    })?;
                    s.draw_image(img, 32.0, 32.0, 1.0);
                    sk.sk_image_unref(img);
                }
                33 => {
                    let img = texture(sk, 32, 32, &image_i())?;
                    s.draw_image(img, 40.0, 40.0, 1.0);
                    sk.sk_image_unref(img);
                }
                34 => s.draw_image(t, 40.0, 40.0, 1.0),
                35 => {
                    let g = linear_gradient(
                        sk, [16.0, 16.0], [56.0, 56.0], &[0xFFE81123, 0xFFFFB900, 0xFF0078D4], &[0.0, 0.5, 1.0],
                        sys::sk_shader_tilemode_t_MIRROR_SK_SHADER_TILEMODE, &[1.0, 0.0, 0.0, 1.0, 8.0, 0.0],
                    );
                    s.draw_rect_shader(rect(16.0, 16.0, 96.0, 96.0), nn(g, "linear gradient")?);
                    sk.sk_shader_unref(g);
                }
                36 => {
                    let clamp = sys::sk_shader_tilemode_t_CLAMP_SK_SHADER_TILEMODE;
                    let a = radial_gradient(sk, [56.0, 30.0], [56.0, 30.0], 40.0, 20.0, &[0xFFFFFFFF, 0xFF0078D4], &[0.0, 1.0], clamp, &IDENTITY32);
                    s.draw_rect_shader(rect(8.0, 8.0, 104.0, 52.0), nn(a, "radial gradient")?);
                    sk.sk_shader_unref(a);
                    let b = radial_gradient(sk, [56.0, 82.0], [44.0, 76.0], 24.0, 24.0, &[0xFFFFB900, 0xFFE81123], &[0.0, 1.0], clamp, &IDENTITY32);
                    s.draw_rect_shader(rect(8.0, 60.0, 104.0, 104.0), nn(b, "conical gradient")?);
                    sk.sk_shader_unref(b);
                }
                37 => {
                    let cf = tint(sk, 0xFFCA5010);
                    s.save_layer_cf(cf);
                    s.draw_path(star, 0xFF000000);
                    s.restore();
                    sk.sk_colorfilter_unref(cf);
                }
                38 => s.draw_image_cf(t, 40.0, 40.0, gray),
                39 | 46 => {
                    bars(s);
                    // Uno's ContrastEffectNode SkSL (39) and the same effect in current SkSL (46).
                    if let Some(f) = effect_filter(sk, rect(16.0, 16.0, 96.0, 96.0), cell == 39)? {
                        s.clip_rect(rect(24.0, 24.0, 88.0, 88.0), INTERSECT);
                        s.draw_effect_backdrop(f, 1.0);
                        sk.sk_imagefilter_unref(f);
                    }
                }
                40 => {
                    let f = drop_shadow(sk, -3.0, 5.0, 2.0, 4.0, 0xCC107C10);
                    s.save_layer_filter(f);
                    s.draw_path(star, 0xFFFFB900);
                    s.restore();
                    sk.sk_imagefilter_unref(f);
                }
                41 => {
                    picture = record(sk, |r| {
                        r.draw_rect(rect(0.0, 0.0, 40.0, 40.0), 0xFF0078D4);
                        let p = circle(sk, 20.0, 20.0, 12.0);
                        r.draw_path(p, 0xFFFFB900);
                        sk.sk_path_delete(p);
                    })?;
                    s.translate(16.0, 16.0);
                    s.replay(picture);
                    s.translate(40.0, 40.0);
                    s.replay(picture);
                }
                42 => {
                    let mut target = vec![0u8; 96 * 96 * 4];
                    present(sk, &mut target, picture)?;
                    let img = texture(sk, 96, 96, &target)?;
                    s.draw_image(img, 8.0, 8.0, 1.0);
                    sk.sk_image_unref(img);
                }
                43 => {
                    let empty = path(sk, |_| {});
                    s.draw_path(empty, 0xFF000000);
                    s.stroke_path(empty, 0xFF000000, 4.0, sys::sk_stroke_join_t_MITER_SK_STROKE_JOIN);
                    s.draw_paths(&[], 0xFF000000);
                    sk.sk_path_delete(empty);
                    s.draw_rect(rect(40.0, 40.0, 72.0, 72.0), 0xFF107C10);
                }
                44 => {
                    s.draw_glyph_run(font, &[], &[], 60.0, 0xFF000000);
                    s.stroke_glyph_run(font, &[], &[], 60.0, 0xFF000000, 1.0);
                    // Probe the C API itself with an empty run.
                    let b = sk.sk_textblob_builder_new();
                    let mut run: sys::sk_textblob_builder_runbuffer_t = std::mem::zeroed();
                    sk.sk_textblob_builder_alloc_run_pos(b, font, 0, null(), &mut run);
                    let blob = sk.sk_textblob_builder_make(b);
                    println!("cell 44: alloc_run_pos(count 0) -> glyphs {:?}; builder_make -> {}", run.glyphs, if blob.is_null() { "null (not drawn)" } else { "blob (drawn)" });
                    if !blob.is_null() {
                        sk.sk_canvas_draw_text_blob(s.c, blob, 0.0, 60.0, s.fill(0xFF000000));
                        sk.sk_textblob_unref(blob);
                    }
                    sk.sk_textblob_builder_delete(b);
                    s.draw_rect(rect(40.0, 40.0, 72.0, 72.0), 0xFF107C10);
                }
                45 => {
                    s.save();
                    s.clip_rect(rect(56.0, 16.0, 56.0, 96.0), INTERSECT);
                    s.draw_rect(rect(0.0, 0.0, 112.0, 112.0), 0xFFE81123);
                    s.restore();
                    s.draw_rect(rect(40.0, 40.0, 72.0, 72.0), 0xFF107C10);
                }
                _ => unreachable!(),
            }
            s.restore_to_count(c);
        }

        if !picture.is_null() {
            sk.sk_refcnt_safe_unref(picture.cast());
        }
        sk.sk_colorfilter_unref(gray);
        sk.sk_path_delete(c12);
        sk.sk_path_delete(star);
        sk.sk_imagefilter_unref(d);
        sk.sk_image_unref(n);
        sk.sk_image_unref(t);
        sk.sk_font_delete(font);
        sk.sk_typeface_unref(typeface);
        sk.sk_data_unref(data);
        println!("scene: 46 cells drawn");
        Ok(())
    }

    /// Cells 31 and 39 backdrop: white square with six black bars.
    unsafe fn bars(s: &Session) {
        s.draw_rect(rect(16.0, 16.0, 96.0, 96.0), 0xFFFFFFFF);
        for k in 0..6 {
            let x = 16.0 + 12.0 * k as f32;
            s.draw_rect(rect(x, 16.0, x + 6.0, 96.0), 0xFF000000);
        }
    }

    /// BeginPresent(ISoftwareRenderTarget, damage) through SkiaPresentSession.ForSoftware, then Dispose.
    unsafe fn present(sk: &SkiaSharp, pixels: &mut [u8], picture: *mut sys::sk_picture_t) -> Result<(), String> {
        let info = sys::sk_imageinfo_t {
            colorspace: null_mut(),
            width: 96,
            height: 96,
            colorType: sys::sk_colortype_t_BGRA_8888_SK_COLORTYPE,
            alphaType: sys::sk_alphatype_t_PREMUL_SK_ALPHATYPE,
        };
        let surface = nn(
            sk.sk_surface_new_raster_direct(&info, pixels.as_mut_ptr().cast(), 96 * 4, None, null_mut(), null()),
            "sk_surface_new_raster_direct",
        )?;
        let c = sk.sk_surface_get_canvas(surface);
        let p = Session::new(sk, c)?;
        let count = p.save();
        // ClipToDamage with two regions: a path clip.
        let damage = path(sk, |b| {
            sk.sk_pathbuilder_add_rect(b, &rect(0.0, 0.0, 96.0, 40.0), sys::sk_path_direction_t_CW_SK_PATH_DIRECTION);
            sk.sk_pathbuilder_add_rect(b, &rect(0.0, 56.0, 96.0, 96.0), sys::sk_path_direction_t_CW_SK_PATH_DIRECTION);
        });
        p.clip_path(damage, sys::sk_clipop_t_INTERSECT_SK_CLIPOP);
        sk.sk_path_delete(damage);
        p.replay(picture);
        p.draw_line(0.0, 0.0, 96.0, 96.0, 0xFFE81123, 4.0);
        // Dispose: RestoreToCount, then Flush (raster: nothing to submit), then release the surface.
        p.restore_to_count(count);
        p.free();
        sk.sk_surface_unref(surface);
        Ok(())
    }

    unsafe fn encode_png(sk: &SkiaSharp, surface: *mut sys::sk_surface_t) -> Result<Vec<u8>, String> {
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

    /// Decodes `path` with sk_codec and returns its dimensions.
    pub fn png_size(lib: &str, path: &str) -> Result<(i32, i32), String> {
        let sk = sys::load(lib).map_err(|e| format!("{lib}: {e}"))?;
        let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        unsafe {
            let data = nn(sk.sk_data_new_with_copy(bytes.as_ptr().cast(), bytes.len()), "sk_data_new_with_copy")?;
            let codec = sk.sk_codec_new_from_data(data);
            if codec.is_null() {
                sk.sk_data_unref(data);
                return Err(format!("{path}: sk_codec_new_from_data returned null"));
            }
            let mut info: sys::sk_imageinfo_t = std::mem::zeroed();
            sk.sk_codec_get_info(codec, &mut info);
            sk.sk_codec_destroy(codec);
            sk.sk_data_unref(data);
            Ok((info.width, info.height))
        }
    }
}

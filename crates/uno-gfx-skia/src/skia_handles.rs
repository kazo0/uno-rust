//! RAII wrappers over libSkiaSharp's C handles and shared conversion helpers (T-03-05).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaDrawingSession.cs

use std::ffi::OsStr;
use std::sync::Arc;

use uno_gfx::{
    ClipOp, Color, GfxError, GeometryFillRule, GradientTileMode, Matrix3x2, RectF, RoundRect,
    StrokeCap, StrokeJoin,
};
use uno_skia_sys as sys;

/// The C-API dispatch shared by every handle, font and session. Desktop resolves the function
/// table from libSkiaSharp at runtime; Emscripten forwards the reached functions to the static
/// bindings that 10-01 links. Kept crate-private.
#[cfg(not(target_os = "emscripten"))]
pub(crate) type SkiaDispatch = uno_skia_sys::SkiaSharp;

#[cfg(target_os = "emscripten")]
pub(crate) use linked::SkiaDispatch;

/// Every C function this crate calls, once: the browser forwards them to the static bindings, and
/// the desktop checks at load that the library has them. The version functions come first, so that
/// a library without them is reported by them. `allow(dead_code)` marks what only the desktop calls.
macro_rules! skia_functions {
    ($apply:ident) => {
        $apply! {
        #[allow(dead_code)]
        fn sk_version_get_milestone() -> ::std::os::raw::c_int;
        #[allow(dead_code)]
        fn sk_version_get_increment() -> ::std::os::raw::c_int;
        #[allow(dead_code)]
        fn gr_glinterface_assemble_interface(ctx: *mut ::std::os::raw::c_void, get: sys::gr_gl_get_proc) -> *const sys::gr_glinterface_t;
        fn gr_backendrendertarget_delete(rendertarget: *mut sys::gr_backendrendertarget_t);
        fn gr_backendrendertarget_new_gl(width: ::std::os::raw::c_int, height: ::std::os::raw::c_int, samples: ::std::os::raw::c_int, stencils: ::std::os::raw::c_int, glInfo: *const sys::gr_gl_framebufferinfo_t) -> *mut sys::gr_backendrendertarget_t;
        fn gr_direct_context_abandon_context(context: *mut sys::gr_direct_context_t);
        fn gr_direct_context_flush_and_submit(context: *mut sys::gr_direct_context_t, syncCpu: bool);
        fn gr_direct_context_make_gl(glInterface: *const sys::gr_glinterface_t) -> *mut sys::gr_direct_context_t;
        fn gr_direct_context_release_resources_and_abandon_context(context: *mut sys::gr_direct_context_t);
        fn gr_glinterface_assemble_webgl_interface(ctx: *mut ::std::os::raw::c_void, get: sys::gr_gl_get_proc) -> *const sys::gr_glinterface_t;
        fn gr_glinterface_create_native_interface() -> *const sys::gr_glinterface_t;
        fn gr_glinterface_unref(glInterface: *const sys::gr_glinterface_t);
        fn gr_glinterface_validate(glInterface: *const sys::gr_glinterface_t) -> bool;
        fn gr_recording_context_get_max_surface_sample_count_for_color_type(context: *mut sys::gr_recording_context_t, colorType: sys::sk_colortype_t) -> ::std::os::raw::c_int;
        fn gr_recording_context_unref(context: *mut sys::gr_recording_context_t);
        fn sk_canvas_clear(ccanvas: *mut sys::sk_canvas_t, color: sys::sk_color_t);
        fn sk_canvas_clip_path_with_operation(ccanvas: *mut sys::sk_canvas_t, cpath: *const sys::sk_path_t, op: sys::sk_clipop_t, doAA: bool);
        fn sk_canvas_clip_rect_with_operation(ccanvas: *mut sys::sk_canvas_t, crect: *const sys::sk_rect_t, op: sys::sk_clipop_t, doAA: bool);
        fn sk_canvas_clip_rrect_with_operation(ccanvas: *mut sys::sk_canvas_t, crect: *const sys::sk_rrect_t, op: sys::sk_clipop_t, doAA: bool);
        fn sk_canvas_concat(ccanvas: *mut sys::sk_canvas_t, cmatrix: *const sys::sk_matrix44_t);
        fn sk_canvas_draw_image_nine(ccanvas: *mut sys::sk_canvas_t, image: *const sys::sk_image_t, center: *const sys::sk_irect_t, dst: *const sys::sk_rect_t, mode: sys::sk_filter_mode_t, paint: *const sys::sk_paint_t);
        fn sk_canvas_draw_image_rect(ccanvas: *mut sys::sk_canvas_t, cimage: *const sys::sk_image_t, csrcR: *const sys::sk_rect_t, cdstR: *const sys::sk_rect_t, sampling: *const sys::sk_sampling_options_t, cpaint: *const sys::sk_paint_t);
        fn sk_canvas_draw_line(ccanvas: *mut sys::sk_canvas_t, x0: f32, y0: f32, x1: f32, y1: f32, cpaint: *mut sys::sk_paint_t);
        fn sk_canvas_draw_path(ccanvas: *mut sys::sk_canvas_t, cpath: *const sys::sk_path_t, cpaint: *const sys::sk_paint_t);
        fn sk_canvas_draw_picture(ccanvas: *mut sys::sk_canvas_t, cpicture: *const sys::sk_picture_t, cmatrix: *const sys::sk_matrix_t, cpaint: *const sys::sk_paint_t);
        fn sk_canvas_draw_rect(ccanvas: *mut sys::sk_canvas_t, crect: *const sys::sk_rect_t, cpaint: *const sys::sk_paint_t);
        fn sk_canvas_draw_rrect(ccanvas: *mut sys::sk_canvas_t, crect: *const sys::sk_rrect_t, cpaint: *const sys::sk_paint_t);
        fn sk_canvas_draw_text_blob(ccanvas: *mut sys::sk_canvas_t, text: *mut sys::sk_textblob_t, x: f32, y: f32, cpaint: *const sys::sk_paint_t);
        fn sk_canvas_get_matrix(ccanvas: *mut sys::sk_canvas_t, cmatrix: *mut sys::sk_matrix44_t);
        fn sk_canvas_get_save_count(ccanvas: *mut sys::sk_canvas_t) -> ::std::os::raw::c_int;
        fn sk_canvas_restore(ccanvas: *mut sys::sk_canvas_t);
        fn sk_canvas_restore_to_count(ccanvas: *mut sys::sk_canvas_t, saveCount: ::std::os::raw::c_int);
        fn sk_canvas_save(ccanvas: *mut sys::sk_canvas_t) -> ::std::os::raw::c_int;
        fn sk_canvas_save_layer(ccanvas: *mut sys::sk_canvas_t, crect: *const sys::sk_rect_t, cpaint: *const sys::sk_paint_t) -> ::std::os::raw::c_int;
        fn sk_canvas_save_layer_rec(ccanvas: *mut sys::sk_canvas_t, crec: *const sys::sk_canvas_savelayerrec_t) -> ::std::os::raw::c_int;
        fn sk_canvas_scale(ccanvas: *mut sys::sk_canvas_t, sx: f32, sy: f32);
        fn sk_canvas_set_matrix(ccanvas: *mut sys::sk_canvas_t, cmatrix: *const sys::sk_matrix44_t);
        fn sk_canvas_translate(ccanvas: *mut sys::sk_canvas_t, dx: f32, dy: f32);
        fn sk_codec_destroy(codec: *mut sys::sk_codec_t);
        fn sk_codec_get_frame_count(codec: *mut sys::sk_codec_t) -> ::std::os::raw::c_int;
        fn sk_codec_get_frame_info_for_index(codec: *mut sys::sk_codec_t, index: ::std::os::raw::c_int, frameInfo: *mut sys::sk_codec_frameinfo_t) -> bool;
        fn sk_codec_get_info(codec: *mut sys::sk_codec_t, info: *mut sys::sk_imageinfo_t);
        fn sk_codec_get_pixels(codec: *mut sys::sk_codec_t, info: *const sys::sk_imageinfo_t, pixels: *mut ::std::os::raw::c_void, rowBytes: usize, options: *const sys::sk_codec_options_t) -> sys::sk_codec_result_t;
        fn sk_codec_get_repetition_count(codec: *mut sys::sk_codec_t) -> ::std::os::raw::c_int;
        fn sk_codec_new_from_data(data: *mut sys::sk_data_t) -> *mut sys::sk_codec_t;
        fn sk_colorfilter_new_color_matrix(array: *const f32) -> *mut sys::sk_colorfilter_t;
        fn sk_colorfilter_new_luma_color() -> *mut sys::sk_colorfilter_t;
        fn sk_colorfilter_new_mode(c: sys::sk_color_t, mode: sys::sk_blendmode_t) -> *mut sys::sk_colorfilter_t;
        fn sk_colorfilter_unref(filter: *mut sys::sk_colorfilter_t);
        fn sk_colortype_get_default_8888() -> sys::sk_colortype_t;
        fn sk_data_get_bytes(arg1: *const sys::sk_data_t) -> *const u8;
        fn sk_data_get_size(arg1: *const sys::sk_data_t) -> usize;
        fn sk_data_new_with_copy(src: *const ::std::os::raw::c_void, length: usize) -> *mut sys::sk_data_t;
        fn sk_data_unref(arg1: *const sys::sk_data_t);
        fn sk_dynamicmemorywstream_destroy(cstream: *mut sys::sk_wstream_dynamicmemorystream_t);
        fn sk_dynamicmemorywstream_detach_as_data(cstream: *mut sys::sk_wstream_dynamicmemorystream_t) -> *mut sys::sk_data_t;
        fn sk_dynamicmemorywstream_new() -> *mut sys::sk_wstream_dynamicmemorystream_t;
        fn sk_font_delete(font: *mut sys::sk_font_t);
        fn sk_font_get_metrics(font: *const sys::sk_font_t, metrics: *mut sys::sk_fontmetrics_t) -> f32;
        fn sk_font_get_widths_bounds(font: *const sys::sk_font_t, glyphs: *const u16, count: ::std::os::raw::c_int, widths: *mut f32, bounds: *mut sys::sk_rect_t, paint: *const sys::sk_paint_t);
        fn sk_font_new_with_values(typeface: *mut sys::sk_typeface_t, size: f32, scaleX: f32, skewX: f32) -> *mut sys::sk_font_t;
        fn sk_font_set_edging(font: *mut sys::sk_font_t, value: sys::sk_font_edging_t);
        fn sk_font_set_linear_metrics(font: *mut sys::sk_font_t, value: bool);
        fn sk_font_set_subpixel(font: *mut sys::sk_font_t, value: bool);
        fn sk_font_unichar_to_glyph(font: *const sys::sk_font_t, uni: i32) -> u16;
        fn sk_fontmgr_create_default() -> *mut sys::sk_fontmgr_t;
        fn sk_fontmgr_create_from_data(arg1: *mut sys::sk_fontmgr_t, data: *mut sys::sk_data_t, index: ::std::os::raw::c_int) -> *mut sys::sk_typeface_t;
        fn sk_fontmgr_unref(arg1: *mut sys::sk_fontmgr_t);
        fn sk_image_get_height(cimage: *const sys::sk_image_t) -> ::std::os::raw::c_int;
        fn sk_image_get_width(cimage: *const sys::sk_image_t) -> ::std::os::raw::c_int;
        fn sk_image_make_shader(image: *const sys::sk_image_t, tileX: sys::sk_shader_tilemode_t, tileY: sys::sk_shader_tilemode_t, sampling: *const sys::sk_sampling_options_t, cmatrix: *const sys::sk_matrix_t) -> *mut sys::sk_shader_t;
        fn sk_image_new_raster_copy(cinfo: *const sys::sk_imageinfo_t, pixels: *const ::std::os::raw::c_void, rowBytes: usize) -> *mut sys::sk_image_t;
        fn sk_image_peek_pixels(image: *const sys::sk_image_t, pixmap: *mut sys::sk_pixmap_t) -> bool;
        fn sk_image_read_pixels(image: *const sys::sk_image_t, dstInfo: *const sys::sk_imageinfo_t, dstPixels: *mut ::std::os::raw::c_void, dstRowBytes: usize, srcX: ::std::os::raw::c_int, srcY: ::std::os::raw::c_int, cachingHint: sys::sk_image_caching_hint_t) -> bool;
        fn sk_image_unref(cimage: *const sys::sk_image_t);
        fn sk_imagefilter_new_blend(mode: sys::sk_blendmode_t, background: *const sys::sk_imagefilter_t, foreground: *const sys::sk_imagefilter_t, cropRect: *const sys::sk_rect_t) -> *mut sys::sk_imagefilter_t;
        fn sk_imagefilter_new_blur(sigmaX: f32, sigmaY: f32, tileMode: sys::sk_shader_tilemode_t, input: *const sys::sk_imagefilter_t, cropRect: *const sys::sk_rect_t) -> *mut sys::sk_imagefilter_t;
        fn sk_imagefilter_new_color_filter(cf: *mut sys::sk_colorfilter_t, input: *const sys::sk_imagefilter_t, cropRect: *const sys::sk_rect_t) -> *mut sys::sk_imagefilter_t;
        fn sk_imagefilter_new_compose(outer: *const sys::sk_imagefilter_t, inner: *const sys::sk_imagefilter_t) -> *mut sys::sk_imagefilter_t;
        fn sk_imagefilter_new_matrix_transform(cmatrix: *const sys::sk_matrix_t, sampling: *const sys::sk_sampling_options_t, input: *const sys::sk_imagefilter_t) -> *mut sys::sk_imagefilter_t;
        fn sk_imagefilter_new_merge(cfilters: *mut *const sys::sk_imagefilter_t, count: ::std::os::raw::c_int, cropRect: *const sys::sk_rect_t) -> *mut sys::sk_imagefilter_t;
        fn sk_imagefilter_new_offset(dx: f32, dy: f32, input: *const sys::sk_imagefilter_t, cropRect: *const sys::sk_rect_t) -> *mut sys::sk_imagefilter_t;
        fn sk_imagefilter_unref(cfilter: *mut sys::sk_imagefilter_t);
        fn sk_maskfilter_new_blur(arg1: sys::sk_blurstyle_t, sigma: f32) -> *mut sys::sk_maskfilter_t;
        fn sk_maskfilter_unref(arg1: *mut sys::sk_maskfilter_t);
        fn sk_paint_delete(arg1: *mut sys::sk_paint_t);
        fn sk_paint_get_fill_path(cpaint: *const sys::sk_paint_t, src: *const sys::sk_path_t, dst: *mut sys::sk_pathbuilder_t, cullRect: *const sys::sk_rect_t, cmatrix: *const sys::sk_matrix_t) -> bool;
        fn sk_paint_new() -> *mut sys::sk_paint_t;
        fn sk_paint_reset(arg1: *mut sys::sk_paint_t);
        fn sk_paint_set_antialias(arg1: *mut sys::sk_paint_t, arg2: bool);
        fn sk_paint_set_blendmode(arg1: *mut sys::sk_paint_t, arg2: sys::sk_blendmode_t);
        fn sk_paint_set_color(arg1: *mut sys::sk_paint_t, arg2: sys::sk_color_t);
        fn sk_paint_set_colorfilter(arg1: *mut sys::sk_paint_t, arg2: *mut sys::sk_colorfilter_t);
        fn sk_paint_set_imagefilter(arg1: *mut sys::sk_paint_t, arg2: *mut sys::sk_imagefilter_t);
        fn sk_paint_set_maskfilter(arg1: *mut sys::sk_paint_t, arg2: *mut sys::sk_maskfilter_t);
        fn sk_paint_set_path_effect(cpaint: *mut sys::sk_paint_t, effect: *mut sys::sk_path_effect_t);
        fn sk_paint_set_shader(arg1: *mut sys::sk_paint_t, arg2: *mut sys::sk_shader_t);
        fn sk_paint_set_stroke_cap(arg1: *mut sys::sk_paint_t, arg2: sys::sk_stroke_cap_t);
        fn sk_paint_set_stroke_join(arg1: *mut sys::sk_paint_t, arg2: sys::sk_stroke_join_t);
        fn sk_paint_set_stroke_miter(arg1: *mut sys::sk_paint_t, miter: f32);
        fn sk_paint_set_stroke_width(arg1: *mut sys::sk_paint_t, width: f32);
        fn sk_paint_set_style(arg1: *mut sys::sk_paint_t, arg2: sys::sk_paint_style_t);
        fn sk_path_compute_tight_bounds(arg1: *const sys::sk_path_t, arg2: *mut sys::sk_rect_t);
        fn sk_path_contains(cpath: *const sys::sk_path_t, x: f32, y: f32) -> bool;
        fn sk_path_count_verbs(cpath: *const sys::sk_path_t) -> ::std::os::raw::c_int;
        fn sk_path_create_iter(cpath: *mut sys::sk_path_t, forceClose: ::std::os::raw::c_int) -> *mut sys::sk_path_iterator_t;
        fn sk_path_delete(arg1: *mut sys::sk_path_t);
        fn sk_path_effect_create_compose(outer: *mut sys::sk_path_effect_t, inner: *mut sys::sk_path_effect_t) -> *mut sys::sk_path_effect_t;
        fn sk_path_effect_create_dash(intervals: *const f32, count: ::std::os::raw::c_int, phase: f32) -> *mut sys::sk_path_effect_t;
        fn sk_path_effect_create_trim(start: f32, stop: f32, mode: sys::sk_path_effect_trim_mode_t) -> *mut sys::sk_path_effect_t;
        fn sk_path_effect_unref(t: *mut sys::sk_path_effect_t);
        fn sk_path_get_filltype(arg1: *mut sys::sk_path_t) -> sys::sk_path_filltype_t;
        fn sk_path_iter_destroy(iterator: *mut sys::sk_path_iterator_t);
        fn sk_path_iter_next(iterator: *mut sys::sk_path_iterator_t, points: *mut sys::sk_point_t) -> sys::sk_path_verb_t;
        fn sk_path_new() -> *mut sys::sk_path_t;
        fn sk_path_transform_to_dest(cpath: *const sys::sk_path_t, cmatrix: *const sys::sk_matrix_t, destination: *mut sys::sk_path_t);
        fn sk_pathbuilder_add_arc(builder: *mut sys::sk_pathbuilder_t, rect: *const sys::sk_rect_t, startAngle: f32, sweepAngle: f32);
        fn sk_pathbuilder_add_oval(builder: *mut sys::sk_pathbuilder_t, rect: *const sys::sk_rect_t, dir: sys::sk_path_direction_t);
        fn sk_pathbuilder_add_path(builder: *mut sys::sk_pathbuilder_t, other: *const sys::sk_path_t, add_mode: sys::sk_path_add_mode_t);
        fn sk_pathbuilder_add_path_matrix(builder: *mut sys::sk_pathbuilder_t, other: *const sys::sk_path_t, matrix: *mut sys::sk_matrix_t, add_mode: sys::sk_path_add_mode_t);
        fn sk_pathbuilder_add_poly(builder: *mut sys::sk_pathbuilder_t, points: *const sys::sk_point_t, count: ::std::os::raw::c_int, close: bool);
        fn sk_pathbuilder_add_rect(builder: *mut sys::sk_pathbuilder_t, rect: *const sys::sk_rect_t, dir: sys::sk_path_direction_t);
        fn sk_pathbuilder_add_rrect(builder: *mut sys::sk_pathbuilder_t, rect: *const sys::sk_rrect_t, dir: sys::sk_path_direction_t);
        fn sk_pathbuilder_arc_to(builder: *mut sys::sk_pathbuilder_t, rx: f32, ry: f32, xAxisRotate: f32, largeArc: sys::sk_path_arc_size_t, sweep: sys::sk_path_direction_t, x: f32, y: f32);
        fn sk_pathbuilder_close(builder: *mut sys::sk_pathbuilder_t);
        fn sk_pathbuilder_cubic_to(builder: *mut sys::sk_pathbuilder_t, x0: f32, y0: f32, x1: f32, y1: f32, x2: f32, y2: f32);
        fn sk_pathbuilder_delete(builder: *mut sys::sk_pathbuilder_t);
        fn sk_pathbuilder_detach_path(builder: *mut sys::sk_pathbuilder_t) -> *mut sys::sk_path_t;
        fn sk_pathbuilder_line_to(builder: *mut sys::sk_pathbuilder_t, x: f32, y: f32);
        fn sk_pathbuilder_move_to(builder: *mut sys::sk_pathbuilder_t, x: f32, y: f32);
        fn sk_pathbuilder_new() -> *mut sys::sk_pathbuilder_t;
        fn sk_pathbuilder_quad_to(builder: *mut sys::sk_pathbuilder_t, x0: f32, y0: f32, x1: f32, y1: f32);
        fn sk_pathbuilder_reset(builder: *mut sys::sk_pathbuilder_t);
        fn sk_pathbuilder_set_filltype(builder: *mut sys::sk_pathbuilder_t, filltype: sys::sk_path_filltype_t);
        fn sk_pathbuilder_snapshot_path(builder: *mut sys::sk_pathbuilder_t) -> *mut sys::sk_path_t;
        fn sk_pathmeasure_destroy(pathMeasure: *mut sys::sk_pathmeasure_t);
        fn sk_pathmeasure_get_length(pathMeasure: *mut sys::sk_pathmeasure_t) -> f32;
        fn sk_pathmeasure_get_pos_tan(pathMeasure: *mut sys::sk_pathmeasure_t, distance: f32, position: *mut sys::sk_point_t, tangent: *mut sys::sk_vector_t) -> bool;
        fn sk_pathmeasure_is_closed(pathMeasure: *mut sys::sk_pathmeasure_t) -> bool;
        fn sk_pathmeasure_new_with_path(path: *const sys::sk_path_t, forceClosed: bool, resScale: f32) -> *mut sys::sk_pathmeasure_t;
        fn sk_pathmeasure_next_contour(pathMeasure: *mut sys::sk_pathmeasure_t) -> bool;
        fn sk_pathop_op(one: *const sys::sk_path_t, two: *const sys::sk_path_t, op: sys::sk_pathop_t, result: *mut sys::sk_path_t) -> bool;
        fn sk_picture_recorder_begin_recording(arg1: *mut sys::sk_picture_recorder_t, arg2: *const sys::sk_rect_t) -> *mut sys::sk_canvas_t;
        fn sk_picture_recorder_delete(arg1: *mut sys::sk_picture_recorder_t);
        fn sk_picture_recorder_end_recording(arg1: *mut sys::sk_picture_recorder_t) -> *mut sys::sk_picture_t;
        fn sk_picture_recorder_new() -> *mut sys::sk_picture_recorder_t;
        fn sk_picture_unref(arg1: *mut sys::sk_picture_t);
        fn sk_pixmap_destructor(cpixmap: *mut sys::sk_pixmap_t);
        fn sk_pixmap_new() -> *mut sys::sk_pixmap_t;
        fn sk_pixmap_new_with_params(cinfo: *const sys::sk_imageinfo_t, addr: *const ::std::os::raw::c_void, rowBytes: usize) -> *mut sys::sk_pixmap_t;
        fn sk_pngencoder_encode(dst: *mut sys::sk_wstream_t, src: *const sys::sk_pixmap_t, options: *const sys::sk_pngencoder_options_t) -> bool;
        fn sk_rrect_delete(rrect: *const sys::sk_rrect_t);
        fn sk_rrect_new() -> *mut sys::sk_rrect_t;
        fn sk_rrect_set_rect_radii(rrect: *mut sys::sk_rrect_t, rect: *const sys::sk_rect_t, radii: *const sys::sk_vector_t);
        fn sk_runtimeeffect_get_uniform_byte_size(effect: *const sys::sk_runtimeeffect_t) -> usize;
        fn sk_runtimeeffect_make_color_filter(effect: *mut sys::sk_runtimeeffect_t, uniforms: *mut sys::sk_data_t, children: *mut *mut sys::sk_flattenable_t, childCount: usize) -> *mut sys::sk_colorfilter_t;
        fn sk_runtimeeffect_make_for_shader(sksl: *mut sys::sk_string_t, error: *mut sys::sk_string_t) -> *mut sys::sk_runtimeeffect_t;
        fn sk_runtimeeffect_unref(effect: *mut sys::sk_runtimeeffect_t);
        fn sk_shader_new_blend(mode: sys::sk_blendmode_t, dst: *const sys::sk_shader_t, src: *const sys::sk_shader_t) -> *mut sys::sk_shader_t;
        fn sk_shader_new_color(color: sys::sk_color_t) -> *mut sys::sk_shader_t;
        fn sk_shader_new_linear_gradient(points: *const sys::sk_point_t, colors: *const sys::sk_color_t, colorPos: *const f32, colorCount: ::std::os::raw::c_int, tileMode: sys::sk_shader_tilemode_t, localMatrix: *const sys::sk_matrix_t) -> *mut sys::sk_shader_t;
        fn sk_shader_new_radial_gradient(center: *const sys::sk_point_t, radius: f32, colors: *const sys::sk_color_t, colorPos: *const f32, colorCount: ::std::os::raw::c_int, tileMode: sys::sk_shader_tilemode_t, localMatrix: *const sys::sk_matrix_t) -> *mut sys::sk_shader_t;
        fn sk_shader_new_two_point_conical_gradient(start: *const sys::sk_point_t, startRadius: f32, end: *const sys::sk_point_t, endRadius: f32, colors: *const sys::sk_color_t, colorPos: *const f32, colorCount: ::std::os::raw::c_int, tileMode: sys::sk_shader_tilemode_t, localMatrix: *const sys::sk_matrix_t) -> *mut sys::sk_shader_t;
        fn sk_shader_unref(shader: *mut sys::sk_shader_t);
        fn sk_string_destructor(arg1: *const sys::sk_string_t);
        fn sk_string_get_c_str(arg1: *const sys::sk_string_t) -> *const ::std::os::raw::c_char;
        fn sk_string_get_size(arg1: *const sys::sk_string_t) -> usize;
        fn sk_string_new_empty() -> *mut sys::sk_string_t;
        fn sk_string_new_with_copy(src: *const ::std::os::raw::c_char, length: usize) -> *mut sys::sk_string_t;
        fn sk_surface_get_canvas(arg1: *mut sys::sk_surface_t) -> *mut sys::sk_canvas_t;
        fn sk_surface_new_backend_render_target(context: *mut sys::gr_recording_context_t, target: *const sys::gr_backendrendertarget_t, origin: sys::gr_surfaceorigin_t, colorType: sys::sk_colortype_t, colorspace: *mut sys::sk_colorspace_t, props: *const sys::sk_surfaceprops_t) -> *mut sys::sk_surface_t;
        fn sk_surface_new_raster(arg1: *const sys::sk_imageinfo_t, rowBytes: usize, arg2: *const sys::sk_surfaceprops_t) -> *mut sys::sk_surface_t;
        fn sk_surface_peek_pixels(surface: *mut sys::sk_surface_t, pixmap: *mut sys::sk_pixmap_t) -> bool;
        fn sk_surface_read_pixels(surface: *mut sys::sk_surface_t, dstInfo: *mut sys::sk_imageinfo_t, dstPixels: *mut ::std::os::raw::c_void, dstRowBytes: usize, srcX: ::std::os::raw::c_int, srcY: ::std::os::raw::c_int) -> bool;
        fn sk_surface_unref(arg1: *mut sys::sk_surface_t);
        fn sk_textblob_builder_alloc_run_pos(builder: *mut sys::sk_textblob_builder_t, font: *const sys::sk_font_t, count: ::std::os::raw::c_int, bounds: *const sys::sk_rect_t, runbuffer: *mut sys::sk_textblob_builder_runbuffer_t);
        fn sk_textblob_builder_delete(builder: *mut sys::sk_textblob_builder_t);
        fn sk_textblob_builder_make(builder: *mut sys::sk_textblob_builder_t) -> *mut sys::sk_textblob_t;
        fn sk_textblob_builder_new() -> *mut sys::sk_textblob_builder_t;
        fn sk_textblob_unref(blob: *const sys::sk_textblob_t);
        fn sk_typeface_clone_with_arguments(typeface: *const sys::sk_typeface_t, coordinates: *const sys::sk_fontarguments_variation_position_coordinate_t, coordinateCount: ::std::os::raw::c_int, collectionIndex: ::std::os::raw::c_int, paletteIndex: ::std::os::raw::c_int, paletteOverrides: *const sys::sk_fontarguments_palette_override_t, paletteOverrideCount: ::std::os::raw::c_int) -> *mut sys::sk_typeface_t;
        fn sk_typeface_get_family_name(typeface: *const sys::sk_typeface_t) -> *mut sys::sk_string_t;
        fn sk_typeface_get_font_slant(typeface: *const sys::sk_typeface_t) -> sys::sk_font_style_slant_t;
        fn sk_typeface_get_font_weight(typeface: *const sys::sk_typeface_t) -> ::std::os::raw::c_int;
        fn sk_typeface_get_font_width(typeface: *const sys::sk_typeface_t) -> ::std::os::raw::c_int;
        fn sk_typeface_get_post_script_name(typeface: *const sys::sk_typeface_t) -> *mut sys::sk_string_t;
        fn sk_typeface_get_units_per_em(typeface: *const sys::sk_typeface_t) -> ::std::os::raw::c_int;
        fn sk_typeface_get_variation_design_parameters(typeface: *const sys::sk_typeface_t, parameters: *mut sys::sk_fontarguments_variation_axis_t, parameterCount: ::std::os::raw::c_int) -> ::std::os::raw::c_int;
        fn sk_typeface_get_variation_design_position(typeface: *const sys::sk_typeface_t, coordinates: *mut sys::sk_fontarguments_variation_position_coordinate_t, coordinateCount: ::std::os::raw::c_int) -> ::std::os::raw::c_int;
        fn sk_typeface_unichar_to_glyph(typeface: *const sys::sk_typeface_t, unichar: i32) -> u16;
        fn sk_typeface_unref(typeface: *mut sys::sk_typeface_t);
        }
    };
}

/// Zero-sized adapter over the statically linked libSkiaSharp C API. Only the functions this
/// crate actually calls are forwarded (no symbol table), so the linker can strip the rest of the
/// archive.
#[cfg(target_os = "emscripten")]
mod linked {
    use uno_skia_sys as sys;

    pub(crate) struct SkiaDispatch;

    macro_rules! forward {
        ($($(#[$attr:meta])* fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {
            #[allow(non_snake_case)]
            impl SkiaDispatch {
                $(
                    #[inline]
                    $(#[$attr])*
                    #[allow(clippy::too_many_arguments)]
                    pub(crate) unsafe fn $name(&self $(, $arg: $ty)*) $(-> $ret)? {
                        // SAFETY: forwards to the statically linked libSkiaSharp C API.
                        unsafe { sys::$name($($arg),*) }
                    }
                )*
            }
        };
    }

    skia_functions!(forward);
}

/// Cull bounds for picture recording and fill-path conversion: large enough to encompass any
/// recorded content (matches Uno's `SafeEdge = SK_MaxS32FitsInFloat / 4 - 1`).
pub(crate) const SAFE_EDGE: f32 = 2147483520.0 / 4.0 - 1.0;

/// Milestone and increment of the libSkiaSharp that the bindings are for: package version 4.159.0.
/// Change it together with the version in `tools/fetch-skia.ps1` and `uno_skia_sys::locate_library`.
#[cfg(not(target_os = "emscripten"))]
const EXPECTED_VERSION: (i32, i32) = (159, 0);

/// The names in `skia_functions` that the library does not export. Calling one would panic.
#[cfg(not(target_os = "emscripten"))]
fn missing_functions(sk: &SkiaDispatch) -> Vec<&'static str> {
    macro_rules! missing {
        ($($(#[$attr:meta])* fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {
            [$((stringify!($name), sk.$name.is_err())),*]
        };
    }
    let functions = skia_functions!(missing);
    functions.iter().filter(|(_, missing)| *missing).map(|(name, _)| *name).collect()
}

/// Whether a library with this version (`None`: it cannot tell) and these missing functions is the
/// one the bindings are for; the error says what is wrong with it.
#[cfg(not(target_os = "emscripten"))]
fn check_library(version: Option<(i32, i32)>, missing: &[&str]) -> Result<(), String> {
    match version {
        Some((milestone, increment)) if (milestone, increment) != EXPECTED_VERSION => {
            let (expected, expected_increment) = EXPECTED_VERSION;
            Err(format!(
                "version {milestone}.{increment}, expected {expected}.{expected_increment}"
            ))
        }
        _ if missing.is_empty() => Ok(()),
        _ => Err(format!("missing {}", missing.join(", "))),
    }
}

/// The loaded libSkiaSharp C-API dispatch, shared by every handle and session.
pub(crate) struct SkiaLibrary {
    pub(crate) sk: SkiaDispatch,
}

impl SkiaLibrary {
    #[cfg(not(target_os = "emscripten"))]
    pub(crate) fn load(path: impl AsRef<OsStr>) -> Result<Arc<Self>, GfxError> {
        let path = path.as_ref();
        let error = |e: String| GfxError::LibraryLoad(format!("{}: {e}", path.to_string_lossy()));
        let sk = sys::load(path).map_err(|e| error(e.to_string()))?;
        let missing = missing_functions(&sk);
        let version = if sk.sk_version_get_milestone.is_ok() && sk.sk_version_get_increment.is_ok() {
            // SAFETY: both functions are in the table; they take nothing and return a constant.
            Some(unsafe { (sk.sk_version_get_milestone(), sk.sk_version_get_increment()) })
        } else {
            None
        };
        check_library(version, &missing).map_err(error)?;
        Ok(Arc::new(Self { sk }))
    }

    /// Emscripten: the empty path is the reserved selector for the statically linked library;
    /// any other path is rejected before touching the filesystem (no silent fallback).
    #[cfg(target_os = "emscripten")]
    pub(crate) fn load(path: impl AsRef<OsStr>) -> Result<Arc<Self>, GfxError> {
        let path = path.as_ref();
        if !path.is_empty() {
            return Err(GfxError::LibraryLoad(format!(
                "{}: Emscripten uses the linked libSkiaSharp; pass an empty path",
                path.to_string_lossy()
            )));
        }
        Ok(Arc::new(Self { sk: SkiaDispatch }))
    }

    /// The linked constructor for Emscripten defaults (factory and font provider).
    #[cfg(target_os = "emscripten")]
    pub(crate) fn load_linked() -> Result<Arc<Self>, GfxError> {
        Self::load(OsStr::new(""))
    }
}

pub(crate) fn nn<T>(ptr: *mut T, what: &'static str) -> Result<*mut T, GfxError> {
    if ptr.is_null() {
        Err(GfxError::NullHandle(what))
    } else {
        Ok(ptr)
    }
}

pub(crate) fn sk_rect(rect: &RectF) -> sys::sk_rect_t {
    sk_rect_ltrb(rect.x, rect.y, rect.x + rect.width, rect.y + rect.height)
}

pub(crate) fn sk_rect_ltrb(left: f32, top: f32, right: f32, bottom: f32) -> sys::sk_rect_t {
    sys::sk_rect_t {
        left,
        top,
        right,
        bottom,
    }
}

pub(crate) fn rect_from_sk(rect: sys::sk_rect_t) -> RectF {
    RectF {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
    }
}

pub(crate) fn sk_point(x: f32, y: f32) -> sys::sk_point_t {
    sys::sk_point_t { x, y }
}

pub(crate) fn sk_matrix(matrix: &Matrix3x2) -> sys::sk_matrix_t {
    sys::sk_matrix_t {
        scaleX: matrix[0],
        skewX: matrix[2],
        transX: matrix[4],
        skewY: matrix[1],
        scaleY: matrix[3],
        transY: matrix[5],
        persp0: 0.0,
        persp1: 0.0,
        persp2: 1.0,
    }
}

pub(crate) fn identity_matrix() -> sys::sk_matrix_t {
    sk_matrix(&uno_gfx::IDENTITY_3X2)
}

pub(crate) fn translate_matrix(dx: f32, dy: f32) -> sys::sk_matrix_t {
    sk_matrix(&[1.0, 0.0, 0.0, 1.0, dx, dy])
}

/// `a * b` in `System.Numerics.Matrix3x2` row-vector order.
pub(crate) fn mul_matrix3x2(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

pub(crate) fn invert_matrix3x2(m: &Matrix3x2) -> Matrix3x2 {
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

pub(crate) fn sk_clip_op(op: ClipOp) -> sys::sk_clipop_t {
    match op {
        ClipOp::Difference => sys::sk_clipop_t_DIFFERENCE_SK_CLIPOP,
        ClipOp::Intersect => sys::sk_clipop_t_INTERSECT_SK_CLIPOP,
    }
}

pub(crate) fn sk_tile_mode(mode: GradientTileMode) -> sys::sk_shader_tilemode_t {
    match mode {
        GradientTileMode::Clamp => sys::sk_shader_tilemode_t_CLAMP_SK_SHADER_TILEMODE,
        GradientTileMode::Repeat => sys::sk_shader_tilemode_t_REPEAT_SK_SHADER_TILEMODE,
        GradientTileMode::Mirror => sys::sk_shader_tilemode_t_MIRROR_SK_SHADER_TILEMODE,
    }
}

pub(crate) fn sk_stroke_cap(cap: StrokeCap) -> sys::sk_stroke_cap_t {
    match cap {
        StrokeCap::Round => sys::sk_stroke_cap_t_ROUND_SK_STROKE_CAP,
        StrokeCap::Square => sys::sk_stroke_cap_t_SQUARE_SK_STROKE_CAP,
        // Triangle caps are simulated with custom geometry in Uno; Skia strokes butt here.
        StrokeCap::Butt | StrokeCap::Triangle => sys::sk_stroke_cap_t_BUTT_SK_STROKE_CAP,
    }
}

pub(crate) fn sk_stroke_join(join: StrokeJoin) -> sys::sk_stroke_join_t {
    match join {
        StrokeJoin::Round => sys::sk_stroke_join_t_ROUND_SK_STROKE_JOIN,
        StrokeJoin::Bevel => sys::sk_stroke_join_t_BEVEL_SK_STROKE_JOIN,
        // MiterOrBevel falls back to bevel via Skia's miter limit, as in Uno.
        StrokeJoin::Miter | StrokeJoin::MiterOrBevel => sys::sk_stroke_join_t_MITER_SK_STROKE_JOIN,
    }
}

pub(crate) fn sk_fill_rule(rule: GeometryFillRule) -> sys::sk_path_filltype_t {
    match rule {
        GeometryFillRule::NonZero => sys::sk_path_filltype_t_WINDING_SK_PATH_FILLTYPE,
        GeometryFillRule::EvenOdd => sys::sk_path_filltype_t_EVENODD_SK_PATH_FILLTYPE,
    }
}

// --- RAII handles. Every handle owns one native reference and releases it exactly once. ---

pub(crate) struct SkPaint {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_paint_t,
}

impl SkPaint {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        // SAFETY: sk_paint_new allocates a fresh paint with no aliases.
        let raw = nn(unsafe { lib.sk.sk_paint_new() }, "sk_paint_new")?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_paint_t {
        self.raw
    }
}

impl Drop for SkPaint {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_paint_new and is not used after this drop.
        unsafe { self.lib.sk.sk_paint_delete(self.raw) };
    }
}

pub(crate) struct SkPictureRecorder {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_picture_recorder_t,
}

impl SkPictureRecorder {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        // SAFETY: allocates a fresh picture recorder.
        let raw = nn(
            unsafe { lib.sk.sk_picture_recorder_new() },
            "sk_picture_recorder_new",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn begin(&self, bounds: &sys::sk_rect_t) -> Result<*mut sys::sk_canvas_t, GfxError> {
        // SAFETY: recorder is live; bounds is a valid rect for the duration of the call.
        let canvas = unsafe {
            self.lib
                .sk
                .sk_picture_recorder_begin_recording(self.raw, bounds)
        };
        nn(canvas, "sk_picture_recorder_begin_recording")
    }

    pub(crate) fn end(&self) -> *mut sys::sk_picture_t {
        // SAFETY: recording has begun on this live recorder; ownership of the picture is returned.
        unsafe { self.lib.sk.sk_picture_recorder_end_recording(self.raw) }
    }
}

impl Drop for SkPictureRecorder {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_picture_recorder_new and is not used after this drop.
        unsafe { self.lib.sk.sk_picture_recorder_delete(self.raw) };
    }
}

pub(crate) struct SkPicture {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_picture_t,
}

impl SkPicture {
    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_picture_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_picture_t {
        self.raw
    }
}

impl Drop for SkPicture {
    fn drop(&mut self) {
        // SAFETY: raw is an owned picture reference; unref once on drop.
        unsafe { self.lib.sk.sk_picture_unref(self.raw) };
    }
}

pub(crate) struct SkSurface {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_surface_t,
}

impl SkSurface {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>, info: &sys::sk_imageinfo_t) -> Result<Self, GfxError> {
        // SAFETY: info is a valid image info; rowBytes 0 lets Skia compute the tight stride.
        let raw = nn(
            unsafe { lib.sk.sk_surface_new_raster(info, 0, std::ptr::null()) },
            "sk_surface_new_raster",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn canvas(&self) -> Result<*mut sys::sk_canvas_t, GfxError> {
        // SAFETY: surface is live and owns its canvas for its lifetime.
        let canvas = unsafe { self.lib.sk.sk_surface_get_canvas(self.raw) };
        nn(canvas, "sk_surface_get_canvas")
    }

    /// Takes ownership of a surface reference returned by a Skia constructor.
    pub(crate) fn from_raw(
        lib: &Arc<SkiaLibrary>,
        raw: *mut sys::sk_surface_t,
    ) -> Result<Self, GfxError> {
        let raw = nn(raw, "sk_surface_new_backend_render_target")?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_surface_t {
        self.raw
    }
}

impl Drop for SkSurface {
    fn drop(&mut self) {
        // SAFETY: raw is an owned surface reference; unref once on drop.
        unsafe { self.lib.sk.sk_surface_unref(self.raw) };
    }
}

pub(crate) struct SkShader {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_shader_t,
}

impl SkShader {
    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_shader_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_shader_t {
        self.raw
    }
}

impl Drop for SkShader {
    fn drop(&mut self) {
        // SAFETY: raw is an owned shader reference; unref once on drop.
        unsafe { self.lib.sk.sk_shader_unref(self.raw) };
    }
}

pub(crate) struct SkPath {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_path_t,
}

impl SkPath {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Self {
        // SAFETY: allocates an empty path. A null result is tolerated (treated as empty).
        let raw = unsafe { lib.sk.sk_path_new() };
        Self {
            lib: Arc::clone(lib),
            raw,
        }
    }

    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_path_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_path_t {
        self.raw
    }
}

impl Drop for SkPath {
    fn drop(&mut self) {
        if !self.raw.is_null() {
            // SAFETY: raw is an owned path reference; delete once on drop.
            unsafe { self.lib.sk.sk_path_delete(self.raw) };
        }
    }
}

pub(crate) struct SkPathBuilder {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_pathbuilder_t,
}

impl SkPathBuilder {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        // SAFETY: allocates a fresh path builder.
        let raw = nn(
            unsafe { lib.sk.sk_pathbuilder_new() },
            "sk_pathbuilder_new",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_pathbuilder_t {
        self.raw
    }

    pub(crate) fn reset(&self) {
        // SAFETY: builder is live.
        unsafe { self.lib.sk.sk_pathbuilder_reset(self.raw) };
    }

    pub(crate) fn detach(&self) -> *mut sys::sk_path_t {
        // SAFETY: builder is live; ownership of the detached path is returned.
        unsafe { self.lib.sk.sk_pathbuilder_detach_path(self.raw) }
    }
}

impl Drop for SkPathBuilder {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_pathbuilder_new and is not used after this drop.
        unsafe { self.lib.sk.sk_pathbuilder_delete(self.raw) };
    }
}

pub(crate) struct SkPathEffect {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_path_effect_t,
}

impl SkPathEffect {
    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_path_effect_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_path_effect_t {
        self.raw
    }
}

impl Drop for SkPathEffect {
    fn drop(&mut self) {
        // SAFETY: raw is an owned path-effect reference; unref once on drop.
        unsafe { self.lib.sk.sk_path_effect_unref(self.raw) };
    }
}

pub(crate) struct SkRRect {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_rrect_t,
}

impl SkRRect {
    pub(crate) fn from_round_rect(lib: &Arc<SkiaLibrary>, rr: &RoundRect) -> Result<Self, GfxError> {
        // SAFETY: allocates a fresh rrect.
        let raw = nn(unsafe { lib.sk.sk_rrect_new() }, "sk_rrect_new")?;
        let rect = sk_rect(&rr.rect);
        let radii = [
            sys::sk_vector_t {
                x: rr.top_left.x,
                y: rr.top_left.y,
            },
            sys::sk_vector_t {
                x: rr.top_right.x,
                y: rr.top_right.y,
            },
            sys::sk_vector_t {
                x: rr.bottom_right.x,
                y: rr.bottom_right.y,
            },
            sys::sk_vector_t {
                x: rr.bottom_left.x,
                y: rr.bottom_left.y,
            },
        ];
        // SAFETY: raw is valid; rect and radii outlive the call.
        unsafe {
            lib.sk
                .sk_rrect_set_rect_radii(raw, &rect, radii.as_ptr());
        }
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_rrect_t {
        self.raw
    }
}

impl Drop for SkRRect {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_rrect_new and is not used after this drop.
        unsafe { self.lib.sk.sk_rrect_delete(self.raw) };
    }
}

pub(crate) struct SkPixmap {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_pixmap_t,
}

impl SkPixmap {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        // SAFETY: allocates a fresh pixmap.
        let raw = nn(unsafe { lib.sk.sk_pixmap_new() }, "sk_pixmap_new")?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    /// Creates a pixmap that borrows `pixels` with the given image info (caller keeps the
    /// buffer alive for the pixmap's lifetime).
    pub(crate) fn from_pixels(
        lib: &Arc<SkiaLibrary>,
        info: &sys::sk_imageinfo_t,
        pixels: &[u8],
        row_bytes: usize,
    ) -> Result<Self, GfxError> {
        // SAFETY: info describes pixels; Skia borrows the buffer without taking ownership.
        let raw = nn(
            unsafe { lib.sk.sk_pixmap_new_with_params(info, pixels.as_ptr().cast(), row_bytes) },
            "sk_pixmap_new_with_params",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_pixmap_t {
        self.raw
    }
}

/// Encodes an unpremultiplied RGBA8 buffer as PNG.
pub(crate) fn encode_png_rgba(
    lib: &Arc<SkiaLibrary>,
    width: u32,
    height: u32,
    pixels: &[u8],
) -> Result<Vec<u8>, GfxError> {
    let info = sys::sk_imageinfo_t {
        colorspace: std::ptr::null_mut(),
        width: width as i32,
        height: height as i32,
        colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
        alphaType: sys::sk_alphatype_t_UNPREMUL_SK_ALPHATYPE,
    };
    let pixmap = SkPixmap::from_pixels(lib, &info, pixels, width as usize * 4)?;
    let stream = SkDynamicMemoryWStream::new(lib)?;
    let options = sys::sk_pngencoder_options_t {
        fFilterFlags: sys::sk_pngencoder_filterflags_t_ALL_SK_PNGENCODER_FILTER_FLAGS,
        fZLibLevel: 6,
        fComments: std::ptr::null_mut(),
        fGainmap: std::ptr::null(),
        fGainmapInfo: std::ptr::null(),
    };
    // SAFETY: stream and pixmap are live; options is a valid options struct.
    let ok = unsafe {
        lib.sk.sk_pngencoder_encode(stream.raw().cast(), pixmap.raw(), &options)
    };
    if !ok {
        return Err(GfxError::PngEncode);
    }
    // SAFETY: detach_as_data transfers ownership of the encoded bytes to the returned data.
    let data_raw = unsafe {
        lib.sk.sk_dynamicmemorywstream_detach_as_data(stream.raw())
    };
    let data = nn(data_raw, "sk_dynamicmemorywstream_detach_as_data")?;
    let data = SkData::from_raw(lib, data).ok_or(GfxError::PngEncode)?;
    Ok(data.bytes().to_vec())
}

impl Drop for SkPixmap {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_pixmap_new and is not used after this drop.
        unsafe { self.lib.sk.sk_pixmap_destructor(self.raw) };
    }
}

pub(crate) struct SkDynamicMemoryWStream {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_wstream_dynamicmemorystream_t,
}

impl SkDynamicMemoryWStream {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        // SAFETY: allocates a fresh in-memory write stream.
        let raw = nn(
            unsafe { lib.sk.sk_dynamicmemorywstream_new() },
            "sk_dynamicmemorywstream_new",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_wstream_dynamicmemorystream_t {
        self.raw
    }
}

impl Drop for SkDynamicMemoryWStream {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_dynamicmemorywstream_new and is not destroyed elsewhere.
        unsafe { self.lib.sk.sk_dynamicmemorywstream_destroy(self.raw) };
    }
}

pub(crate) struct SkData {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_data_t,
}

impl SkData {
    /// Copies `bytes` into a fresh `sk_data_t` (SkiaSharp's `SKData.CreateCopy`).
    pub(crate) fn new_with_copy(lib: &Arc<SkiaLibrary>, bytes: &[u8]) -> Result<Self, GfxError> {
        // SAFETY: bytes is a valid slice for the duration of the call; Skia copies it.
        let raw = nn(
            unsafe {
                lib.sk
                    .sk_data_new_with_copy(bytes.as_ptr().cast(), bytes.len())
            },
            "sk_data_new_with_copy",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_data_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_data_t {
        self.raw
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        // SAFETY: raw is a live immutable data block; the slice borrows it for self's lifetime.
        unsafe {
            let ptr = self.lib.sk.sk_data_get_bytes(self.raw);
            let len = self.lib.sk.sk_data_get_size(self.raw);
            std::slice::from_raw_parts(ptr, len)
        }
    }
}

impl Drop for SkData {
    fn drop(&mut self) {
        // SAFETY: raw is an owned data reference; unref once on drop.
        unsafe { self.lib.sk.sk_data_unref(self.raw) };
    }
}

/// Copies an `sk_string_t` into a Rust `String` and destroys the native string (SkiaSharp's
/// `SKString` wrapper disposes the native string it was handed).
pub(crate) fn take_sk_string(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_string_t) -> String {
    if raw.is_null() {
        return String::new();
    }
    // SAFETY: raw is a live owned sk_string_t; c_str/size are valid until destructor.
    unsafe {
        let sk = &lib.sk;
        let ptr = sk.sk_string_get_c_str(raw);
        let len = sk.sk_string_get_size(raw);
        let bytes = if ptr.is_null() {
            &[][..]
        } else {
            std::slice::from_raw_parts(ptr.cast::<u8>(), len)
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        sk.sk_string_destructor(raw);
        text
    }
}

pub(crate) struct SkTypeface {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_typeface_t,
}

impl SkTypeface {
    pub(crate) fn from_raw(lib: &Arc<SkiaLibrary>, raw: *mut sys::sk_typeface_t) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_typeface_t {
        self.raw
    }
}

impl Drop for SkTypeface {
    fn drop(&mut self) {
        // SAFETY: raw is an owned typeface reference; unref once on drop.
        unsafe { self.lib.sk.sk_typeface_unref(self.raw) };
    }
}

pub(crate) struct SkFontMgr {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_fontmgr_t,
}

impl SkFontMgr {
    /// The platform's default font manager (`SKFontManager.Default`).
    pub(crate) fn default_manager(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        // SAFETY: allocates the platform default font manager.
        let raw = nn(
            unsafe { lib.sk.sk_fontmgr_create_default() },
            "sk_fontmgr_create_default",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    /// Creates the typeface at `index` of the font `data` (`SKTypeface.FromData`).
    pub(crate) fn create_from_data(
        &self,
        data: *mut sys::sk_data_t,
        index: i32,
    ) -> Option<SkTypeface> {
        // SAFETY: manager and data are live; Skia takes its own reference to the data.
        let raw = unsafe {
            self.lib
                .sk
                .sk_fontmgr_create_from_data(self.raw, data, index)
        };
        SkTypeface::from_raw(&self.lib, raw)
    }
}

impl Drop for SkFontMgr {
    fn drop(&mut self) {
        // SAFETY: raw is an owned font manager reference; unref once on drop.
        unsafe { self.lib.sk.sk_fontmgr_unref(self.raw) };
    }
}

pub(crate) struct SkFont {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_font_t,
}

impl SkFont {
    pub(crate) fn new(
        lib: &Arc<SkiaLibrary>,
        typeface: *mut sys::sk_typeface_t,
        size: f32,
    ) -> Result<Self, GfxError> {
        // SAFETY: typeface is live; sk_font_new_with_values takes its own reference to it.
        let raw = nn(
            unsafe { lib.sk.sk_font_new_with_values(typeface, size, 1.0, 0.0) },
            "sk_font_new_with_values",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_font_t {
        self.raw
    }
}

impl Drop for SkFont {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_font_new_with_values and is not used after this drop.
        unsafe { self.lib.sk.sk_font_delete(self.raw) };
    }
}

pub(crate) struct SkTextBlobBuilder {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_textblob_builder_t,
}

impl SkTextBlobBuilder {
    pub(crate) fn new(lib: &Arc<SkiaLibrary>) -> Result<Self, GfxError> {
        // SAFETY: allocates a fresh text blob builder.
        let raw = nn(
            unsafe { lib.sk.sk_textblob_builder_new() },
            "sk_textblob_builder_new",
        )?;
        Ok(Self {
            lib: Arc::clone(lib),
            raw,
        })
    }

    /// Allocates a positioned run, copies `glyphs`/`positions` in, and returns the built blob
    /// (ownership of the blob passes to the caller, who must unref it).
    pub(crate) fn build_positioned_run(
        &self,
        font: *const sys::sk_font_t,
        glyphs: &[u16],
        positions: &[uno_gfx::PointF],
    ) -> *mut sys::sk_textblob_t {
        // SAFETY: builder, font and buffers are live for the call; the run buffers are owned by the
        // builder and valid until make()/delete.
        unsafe {
            let sk = &self.lib.sk;
            let mut run: sys::sk_textblob_builder_runbuffer_t = std::mem::zeroed();
            sk.sk_textblob_builder_alloc_run_pos(
                self.raw,
                font,
                glyphs.len() as i32,
                std::ptr::null(),
                &mut run,
            );
            if !run.glyphs.is_null() && !run.pos.is_null() {
                std::ptr::copy_nonoverlapping(
                    glyphs.as_ptr(),
                    run.glyphs.cast::<u16>(),
                    glyphs.len(),
                );
                for (i, p) in positions.iter().enumerate() {
                    let dst = run.pos.cast::<f32>().add(i * 2);
                    *dst = p.x;
                    *dst.add(1) = p.y;
                }
            }
            sk.sk_textblob_builder_make(self.raw)
        }
    }
}

impl Drop for SkTextBlobBuilder {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_textblob_builder_new and is not used after this drop.
        unsafe { self.lib.sk.sk_textblob_builder_delete(self.raw) };
    }
}

pub(crate) struct SkCodec {
    lib: Arc<SkiaLibrary>,
    raw: *mut sys::sk_codec_t,
}

impl SkCodec {
    /// Creates a codec from encoded image bytes (`SKCodec.Create`); `None` for undecodable bytes.
    pub(crate) fn from_bytes(lib: &Arc<SkiaLibrary>, bytes: &[u8]) -> Option<Self> {
        if bytes.is_empty() {
            return None;
        }
        let data = SkData::new_with_copy(lib, bytes).ok()?;
        // SAFETY: data is live; SkCodec::MakeFromData takes its own reference to it.
        let raw = unsafe { lib.sk.sk_codec_new_from_data(data.raw()) };
        if raw.is_null() {
            None
        } else {
            Some(Self {
                lib: Arc::clone(lib),
                raw,
            })
        }
    }

    pub(crate) fn raw(&self) -> *mut sys::sk_codec_t {
        self.raw
    }

    /// The encoded image's header size (`sk_codec_get_info`).
    pub(crate) fn info_size(&self) -> (i32, i32) {
        // SAFETY: codec is live; info is a valid output struct.
        unsafe {
            let mut info: sys::sk_imageinfo_t = std::mem::zeroed();
            self.lib.sk.sk_codec_get_info(self.raw, &mut info);
            (info.width, info.height)
        }
    }

    pub(crate) fn frame_count(&self) -> i32 {
        // SAFETY: codec is live.
        unsafe { self.lib.sk.sk_codec_get_frame_count(self.raw) }
    }

    pub(crate) fn frame_info(&self, index: i32) -> Option<sys::sk_codec_frameinfo_t> {
        // SAFETY: codec is live; info is a valid output struct.
        let mut info: sys::sk_codec_frameinfo_t = unsafe { std::mem::zeroed() };
        let ok = unsafe {
            self.lib
                .sk
                .sk_codec_get_frame_info_for_index(self.raw, index, &mut info)
        };
        ok.then_some(info)
    }

    pub(crate) fn repetition_count(&self) -> i32 {
        // SAFETY: codec is live.
        unsafe { self.lib.sk.sk_codec_get_repetition_count(self.raw) }
    }
}

impl Drop for SkCodec {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_codec_new_from_data and is not used after this drop.
        unsafe { self.lib.sk.sk_codec_destroy(self.raw) };
    }
}

/// Encodes a peeked pixmap as PNG (`SKBitmap.Encode` through `sk_pngencoder_encode`).
pub(crate) fn encode_pixmap_to_png(
    lib: &Arc<SkiaLibrary>,
    pixmap: &SkPixmap,
) -> Result<Vec<u8>, GfxError> {
    let stream = SkDynamicMemoryWStream::new(lib)?;
    let options = sys::sk_pngencoder_options_t {
        fFilterFlags: sys::sk_pngencoder_filterflags_t_ALL_SK_PNGENCODER_FILTER_FLAGS,
        fZLibLevel: 6,
        fComments: std::ptr::null_mut(),
        fGainmap: std::ptr::null(),
        fGainmapInfo: std::ptr::null(),
    };
    // SAFETY: stream and pixmap are live; options is a valid options struct.
    let ok = unsafe {
        lib.sk
            .sk_pngencoder_encode(stream.raw().cast(), pixmap.raw(), &options)
    };
    if !ok {
        return Err(GfxError::PngEncode);
    }
    // SAFETY: detach_as_data transfers ownership of the encoded bytes to the returned data.
    let data_raw = unsafe {
        lib.sk
            .sk_dynamicmemorywstream_detach_as_data(stream.raw())
    };
    let data = nn(data_raw, "sk_dynamicmemorywstream_detach_as_data")?;
    let data = SkData::from_raw(lib, data).ok_or(GfxError::PngEncode)?;
    Ok(data.bytes().to_vec())
}

// --- paint builders (SkiaDrawingSession.Spare/FillPaint/...) ---

pub(crate) fn fill_paint(lib: &Arc<SkiaLibrary>, color: Color) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    // SAFETY: paint is a fresh live paint; setters configure it.
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        sk.sk_paint_set_style(paint.raw(), sys::sk_paint_style_t_FILL_SK_PAINT_STYLE);
        sk.sk_paint_set_color(paint.raw(), color);
        sk.sk_paint_set_antialias(paint.raw(), true);
    }
    Ok(paint)
}

pub(crate) fn stroke_paint(
    lib: &Arc<SkiaLibrary>,
    color: Color,
    width: f32,
) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    // SAFETY: paint is a fresh live paint; setters configure it.
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        sk.sk_paint_set_style(paint.raw(), sys::sk_paint_style_t_STROKE_SK_PAINT_STYLE);
        sk.sk_paint_set_color(paint.raw(), color);
        sk.sk_paint_set_stroke_width(paint.raw(), width);
        sk.sk_paint_set_antialias(paint.raw(), true);
    }
    Ok(paint)
}

pub(crate) fn shader_paint(
    lib: &Arc<SkiaLibrary>,
    shader: *mut sys::sk_shader_t,
) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    // SAFETY: paint is a fresh live paint; shader is a live shader (refcounted by the paint).
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        sk.sk_paint_set_style(paint.raw(), sys::sk_paint_style_t_FILL_SK_PAINT_STYLE);
        sk.sk_paint_set_color(paint.raw(), 0xFFFF_FFFF);
        sk.sk_paint_set_antialias(paint.raw(), true);
        sk.sk_paint_set_shader(paint.raw(), shader);
    }
    Ok(paint)
}

/// Uno's `ImagePaint(opacity, colorFilter)`: the image is the source, so RGB is ignored and the
/// paint's alpha modulates it.
pub(crate) fn image_paint(lib: &Arc<SkiaLibrary>, opacity: f32) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    let a = (255.0 * opacity.clamp(0.0, 1.0)) as u8 as u32;
    // SAFETY: paint is a fresh live paint; setters configure it.
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        sk.sk_paint_set_color(paint.raw(), (a << 24) | 0x00FF_FFFF);
        sk.sk_paint_set_antialias(paint.raw(), true);
    }
    Ok(paint)
}

/// SkiaSharp's `SKSamplingOptions(SKFilterMode)` for the seam's sampling enum.
pub(crate) fn sk_sampling(sampling: uno_gfx::ImageSampling) -> sys::sk_sampling_options_t {
    sys::sk_sampling_options_t {
        fMaxAniso: 0,
        fUseCubic: false,
        fCubic: sys::sk_cubic_resampler_t { fB: 0.0, fC: 0.0 },
        fFilter: match sampling {
            uno_gfx::ImageSampling::Nearest => sys::sk_filter_mode_t_NEAREST_SK_FILTER_MODE,
            uno_gfx::ImageSampling::Linear => sys::sk_filter_mode_t_LINEAR_SK_FILTER_MODE,
        },
        fMipmap: sys::sk_mipmap_mode_t_NONE_SK_MIPMAP_MODE,
    }
}

/// `EdgeExtend` to Skia's shader tile mode (Uno `ToSK(EdgeExtend)`).
pub(crate) fn sk_edge_extend(extend: uno_gfx::EdgeExtend) -> sys::sk_shader_tilemode_t {
    match extend {
        uno_gfx::EdgeExtend::Clamp => sys::sk_shader_tilemode_t_CLAMP_SK_SHADER_TILEMODE,
        uno_gfx::EdgeExtend::Wrap => sys::sk_shader_tilemode_t_REPEAT_SK_SHADER_TILEMODE,
        uno_gfx::EdgeExtend::Mirror => sys::sk_shader_tilemode_t_MIRROR_SK_SHADER_TILEMODE,
        uno_gfx::EdgeExtend::None => sys::sk_shader_tilemode_t_DECAL_SK_SHADER_TILEMODE,
    }
}

/// Uno's `LayerPaint(colorFilter, SrcOver)` for `SaveLayer(IColorFilter)`.
pub(crate) fn layer_color_filter_paint(
    lib: &Arc<SkiaLibrary>,
    color_filter: *mut sys::sk_colorfilter_t,
) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    // SAFETY: paint is a fresh live paint; setters configure it.
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        sk.sk_paint_set_antialias(paint.raw(), true);
        sk.sk_paint_set_blendmode(paint.raw(), sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE);
        if !color_filter.is_null() {
            sk.sk_paint_set_colorfilter(paint.raw(), color_filter);
        }
    }
    Ok(paint)
}

/// Uno's `LayerPaint(null, DstIn)` for `SaveLayerMask`.
pub(crate) fn mask_layer_paint(lib: &Arc<SkiaLibrary>) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    // SAFETY: paint is a fresh live paint; setters configure it.
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        sk.sk_paint_set_antialias(paint.raw(), true);
        sk.sk_paint_set_blendmode(paint.raw(), sys::sk_blendmode_t_DSTIN_SK_BLENDMODE);
    }
    Ok(paint)
}

/// Uno's `SaveLayer(IEffectFilter)`: a default paint carrying the image filter.
pub(crate) fn layer_effect_paint(
    lib: &Arc<SkiaLibrary>,
    image_filter: *mut sys::sk_imagefilter_t,
) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    // SAFETY: paint is a fresh live paint; the paint refs the image filter.
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        if !image_filter.is_null() {
            sk.sk_paint_set_imagefilter(paint.raw(), image_filter);
        }
    }
    Ok(paint)
}

pub(crate) fn layer_alpha_paint(lib: &Arc<SkiaLibrary>, alpha: f32) -> Result<SkPaint, GfxError> {
    let paint = SkPaint::new(lib)?;
    let a = (255.0 * alpha.clamp(0.0, 1.0)) as u8 as u32;
    // SAFETY: paint is a fresh live paint; setters configure it.
    unsafe {
        let sk = &lib.sk;
        sk.sk_paint_reset(paint.raw());
        sk.sk_paint_set_antialias(paint.raw(), true);
        sk.sk_paint_set_color(paint.raw(), (a << 24) | 0x00FF_FFFF);
        sk.sk_paint_set_blendmode(paint.raw(), sys::sk_blendmode_t_SRCOVER_SK_BLENDMODE);
    }
    Ok(paint)
}

#[cfg(all(test, not(target_os = "emscripten")))]
mod tests {
    use uno_gfx::GfxError;

    use super::{SkiaLibrary, check_library};

    /// An explicit nonexistent path must fail with `LibraryLoad` even when a valid default
    /// library is available: no silent fallback to the default (T-10-22).
    #[test]
    fn desktop_missing_path() {
        let default = uno_skia_sys::locate_library()
            .expect("libSkiaSharp must be fetchable for the test");
        assert!(
            SkiaLibrary::load(&default).is_ok(),
            "a valid default library is available first"
        );

        // A never-created per-process directory (no clock: core crates stay clock-free, D-18).
        let missing = std::env::temp_dir()
            .join(format!("uno-skia-missing-{}", std::process::id()))
            .join("libSkiaSharp.dll");
        assert!(
            !missing.exists(),
            "the unique probe path must not exist: {}",
            missing.display()
        );

        match SkiaLibrary::load(&missing) {
            Ok(_) => panic!("an explicit nonexistent path fell back to the default library"),
            Err(GfxError::LibraryLoad(_)) => {}
            Err(other) => panic!("expected GfxError::LibraryLoad, got {other:?}"),
        }
        println!("DESKTOP_LIBRARY_LOAD_REJECTED");
    }

    /// A loadable library that is not Skia is refused when it loads, with its path and the
    /// missing functions, and not by a panic in a frame (CO-74).
    #[test]
    fn foreign_library_is_refused() {
        let foreign = if cfg!(windows) {
            "kernel32.dll"
        } else if cfg!(target_os = "macos") {
            "libSystem.dylib"
        } else {
            "libc.so.6"
        };
        match SkiaLibrary::load(foreign) {
            Ok(_) => panic!("{foreign} was accepted as libSkiaSharp"),
            Err(GfxError::LibraryLoad(message)) => {
                assert!(
                    message.contains(&format!(
                        "{foreign}: missing sk_version_get_milestone, sk_version_get_increment, "
                    )),
                    "{message}"
                );
                assert!(message.contains("sk_canvas_draw_path"), "{message}");
            }
            Err(other) => panic!("expected GfxError::LibraryLoad, got {other:?}"),
        }
    }

    #[test]
    fn library_check_names_the_fault() {
        assert_eq!(check_library(Some((159, 0)), &[]), Ok(()));
        assert_eq!(
            check_library(Some((158, 0)), &[]),
            Err("version 158.0, expected 159.0".into())
        );
        assert_eq!(
            check_library(Some((159, 1)), &[]),
            Err("version 159.1, expected 159.0".into())
        );
        assert_eq!(
            check_library(Some((159, 0)), &["sk_canvas_a", "sk_canvas_b"]),
            Err("missing sk_canvas_a, sk_canvas_b".into())
        );
        assert_eq!(
            check_library(None, &["sk_version_get_milestone", "sk_canvas_a"]),
            Err("missing sk_version_get_milestone, sk_canvas_a".into())
        );
    }
}

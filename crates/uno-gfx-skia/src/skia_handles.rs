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
use uno_skia_sys::SkiaSharp;

/// Cull bounds for picture recording and fill-path conversion: large enough to encompass any
/// recorded content (matches Uno's `SafeEdge = SK_MaxS32FitsInFloat / 4 - 1`).
pub(crate) const SAFE_EDGE: f32 = 2147483520.0 / 4.0 - 1.0;

/// The loaded libSkiaSharp C-API function table, shared by every handle and session.
pub(crate) struct SkiaLibrary {
    pub(crate) sk: SkiaSharp,
}

impl SkiaLibrary {
    pub(crate) fn load(path: impl AsRef<OsStr>) -> Result<Arc<Self>, GfxError> {
        let path = path.as_ref();
        let sk = sys::load(path)
            .map_err(|e| GfxError::LibraryLoad(format!("{}: {e}", path.to_string_lossy())))?;
        Ok(Arc::new(Self { sk }))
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

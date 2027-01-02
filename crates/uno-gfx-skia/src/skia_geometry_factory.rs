//! Skia-backed `Geometry` and `GeometryFactory` over `sk_path_t`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaGeometryFactory.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/SkiaGeometrySource2D.Stroke.cs

use std::any::Any;
use std::sync::Arc;

use uno_gfx::{
    Geometry, GeometryCombineMode, GeometryFactory, GeometryFillRule, GfxError, PathBuilder,
    PrimitiveGeometryBuilder, StrokeCap, StrokeStyle,
};
use uno_skia_sys as sys;
use uno_gfx::{PointF, RectF};

use crate::skia_handles::{
    fill_paint, identity_matrix, rect_from_sk, sk_matrix, sk_rect_ltrb, sk_stroke_cap,
    sk_stroke_join, stroke_paint, SkPath, SkPathBuilder, SkPathEffect, SkiaLibrary, SAFE_EDGE,
};
use crate::skia_path_builder::SkiaPathBuilder;

pub(crate) struct SkiaGeometry {
    lib: Arc<SkiaLibrary>,
    path: SkPath,
    /// The path is a stroke with dashes, so its contours may be many and lie over each other.
    dashed: bool,
}

impl SkiaGeometry {
    pub(crate) fn new(lib: Arc<SkiaLibrary>, path: SkPath) -> Self {
        Self { lib, path, dashed: false }
    }

    pub(crate) fn empty(lib: &Arc<SkiaLibrary>) -> Self {
        Self {
            lib: Arc::clone(lib),
            path: SkPath::new(lib),
            dashed: false,
        }
    }

    pub(crate) fn path(&self) -> &SkPath {
        &self.path
    }

    fn is_null(&self) -> bool {
        self.path.raw().is_null()
    }
}

/// Borrows the backend `SkiaGeometry` behind a neutral handle, if it is one.
pub(crate) fn skia_geometry(geometry: &dyn Geometry) -> Option<&SkiaGeometry> {
    geometry.as_any().downcast_ref::<SkiaGeometry>()
}

impl Geometry for SkiaGeometry {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn bounds(&self) -> RectF {
        if self.is_null() {
            return RectF::default();
        }
        let mut rect = sk_rect_ltrb(0.0, 0.0, 0.0, 0.0);
        // SAFETY: path is live; rect is a valid out-parameter.
        unsafe {
            self.lib
                .sk
                .sk_path_compute_tight_bounds(self.path.raw(), &mut rect)
        };
        rect_from_sk(rect)
    }

    fn fill_rule(&self) -> GeometryFillRule {
        if self.is_null() {
            return GeometryFillRule::NonZero;
        }
        // SAFETY: path is live.
        let fill_type = unsafe { self.lib.sk.sk_path_get_filltype(self.path.raw()) };
        if fill_type == sys::sk_path_filltype_t_EVENODD_SK_PATH_FILLTYPE {
            GeometryFillRule::EvenOdd
        } else {
            GeometryFillRule::NonZero
        }
    }

    fn is_empty(&self) -> bool {
        self.segment_count() == 0
    }

    fn segment_count(&self) -> i32 {
        if self.is_null() {
            return 0;
        }
        // SAFETY: path is live.
        unsafe { self.lib.sk.sk_path_count_verbs(self.path.raw()) }
    }

    fn fill_contains(&self, point: PointF) -> bool {
        if self.is_null() {
            return false;
        }
        // SAFETY: path is live.
        unsafe {
            self.lib
                .sk
                .sk_path_contains(self.path.raw(), point.x, point.y)
        }
    }

    fn transform(&self, matrix: &[f32; 6]) -> Arc<dyn Geometry> {
        if self.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        let dest = SkPath::new(&self.lib);
        if !dest.raw().is_null() {
            let sk_matrix = sk_matrix(matrix);
            // SAFETY: source, destination and matrix are live for the call.
            unsafe {
                self.lib
                    .sk
                    .sk_path_transform_to_dest(self.path.raw(), &sk_matrix, dest.raw());
            }
        }
        Arc::new(SkiaGeometry::new(Arc::clone(&self.lib), dest))
    }

    fn combine(&self, other: &dyn Geometry, mode: GeometryCombineMode) -> Arc<dyn Geometry> {
        let Some(other) = skia_geometry(other) else {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        };
        if self.is_null() || other.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        if mode == GeometryCombineMode::Union
            && self.dashed
            && other.dashed
            && let Some(both) = both_if_slow_to_unite(&self.lib, &self.path, &other.path)
        {
            return Arc::new(SkiaGeometry { dashed: true, ..SkiaGeometry::new(Arc::clone(&self.lib), both) });
        }
        let dest = SkPath::new(&self.lib);
        if !dest.raw().is_null() {
            let op = match mode {
                GeometryCombineMode::Union => sys::sk_pathop_t_UNION_SK_PATHOP,
                GeometryCombineMode::Intersect => sys::sk_pathop_t_INTERSECT_SK_PATHOP,
                GeometryCombineMode::Difference => sys::sk_pathop_t_DIFFERENCE_SK_PATHOP,
                GeometryCombineMode::Xor => sys::sk_pathop_t_XOR_SK_PATHOP,
            };
            // SAFETY: both source paths and the destination are live for the call.
            unsafe {
                self.lib
                    .sk
                    .sk_pathop_op(self.path.raw(), other.path.raw(), op, dest.raw());
            }
        }
        Arc::new(SkiaGeometry::new(Arc::clone(&self.lib), dest))
    }

    fn get_filled_geometry(&self, trim_start: f32, trim_end: f32) -> Arc<dyn Geometry> {
        if self.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        let Ok(paint) = fill_paint(&self.lib, 0xFFFF_FFFF) else {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        };
        let trim = if trim_start != 0.0 || trim_end != 0.0 {
            // SAFETY: creates a trim path effect.
            let raw = unsafe {
                self.lib.sk.sk_path_effect_create_trim(
                    trim_start,
                    trim_end,
                    sys::sk_path_effect_trim_mode_t_NORMAL_SK_PATH_EFFECT_TRIM_MODE,
                )
            };
            SkPathEffect::from_raw(&self.lib, raw)
        } else {
            None
        };
        if let Some(effect) = &trim {
            // SAFETY: paint and effect are live.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_path_effect(paint.raw(), effect.raw())
            };
        }
        fill_path(&self.lib, paint.raw(), self.path.raw())
    }

    fn get_stroke_fill_geometry(&self, style: &StrokeStyle) -> Arc<dyn Geometry> {
        if self.is_null() {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        }
        let Ok(paint) = stroke_paint(&self.lib, 0xFFFF_FFFF, style.thickness) else {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        };
        // SAFETY: paint is live; setters configure it.
        unsafe {
            let sk = &self.lib.sk;
            sk.sk_paint_set_stroke_join(paint.raw(), sk_stroke_join(style.line_join));
            sk.sk_paint_set_stroke_miter(paint.raw(), style.miter_limit);
        }

        // Different start/end caps, or Triangle caps, are added as geometry after stroking.
        let needs_custom_caps =
            style.start_cap != style.end_cap || style.start_cap == StrokeCap::Triangle;
        let mut dash: Option<SkPathEffect> = None;
        let mut dash_values: Vec<f32> = Vec::new();
        // Numbers that are not finite make no pattern: the line is solid. Test them before
        // `max(0.0)` below, which turns NaN into 0. So is a line whose dashes and gaps are on average
        // below a thousandth of its thickness: nobody sees them, and Skia can need minutes to fill them.
        let count = style.dash_array.len() as f32;
        let total: f32 = style.dash_array.iter().map(|v| v.max(0.0)).sum();
        if !style.dash_array.is_empty()
            && style.dash_offset.is_finite()
            && style.dash_array.iter().all(|v| v.is_finite())
            && (total == 0.0 || total >= style.thickness * 0.001 * count)
        {
            // SAFETY: paint is live; dash caps apply to each dash.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_stroke_cap(paint.raw(), sk_stroke_cap(style.dash_cap));
            }
            // Skia needs an even count; an odd list repeats, as in SVG.
            let mut intervals: Vec<f32> = style.dash_array.iter().map(|v| v.max(0.0)).collect();
            if intervals.len() % 2 == 1 {
                let original = intervals.clone();
                intervals.extend_from_slice(&original);
            }
            dash_values = intervals.clone();
            // SAFETY: intervals lives for the call; the effect copies the values.
            let raw = unsafe {
                self.lib.sk.sk_path_effect_create_dash(
                    intervals.as_ptr(),
                    intervals.len() as i32,
                    style.dash_offset,
                )
            };
            dash = SkPathEffect::from_raw(&self.lib, raw);
        } else if !needs_custom_caps {
            // SAFETY: paint is live.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_stroke_cap(paint.raw(), sk_stroke_cap(style.end_cap));
            }
        }

        let trim = if style.trim_start != 0.0 || style.trim_end != 0.0 {
            // SAFETY: creates a trim path effect.
            let raw = unsafe {
                self.lib.sk.sk_path_effect_create_trim(
                    style.trim_start,
                    style.trim_end,
                    sys::sk_path_effect_trim_mode_t_NORMAL_SK_PATH_EFFECT_TRIM_MODE,
                )
            };
            SkPathEffect::from_raw(&self.lib, raw)
        } else {
            None
        };

        // Trim first, then dash the trimmed path (Uno's compose order).
        let mut composed: Option<SkPathEffect> = None;
        if let (Some(dash), Some(trim)) = (&dash, &trim) {
            // SAFETY: both effects are live; the composed effect takes its own references.
            let raw = unsafe {
                self.lib
                    .sk
                    .sk_path_effect_create_compose(dash.raw(), trim.raw())
            };
            composed = SkPathEffect::from_raw(&self.lib, raw);
        }
        let active = composed
            .as_ref()
            .or(dash.as_ref())
            .or(trim.as_ref());
        if let Some(effect) = active {
            // SAFETY: paint and effect are live.
            unsafe {
                self.lib
                    .sk
                    .sk_paint_set_path_effect(paint.raw(), effect.raw())
            };
        }

        let Ok(builder) = SkPathBuilder::new(&self.lib) else {
            return Arc::new(SkiaGeometry::empty(&self.lib));
        };
        let cull = sk_rect_ltrb(-SAFE_EDGE, -SAFE_EDGE, SAFE_EDGE, SAFE_EDGE);
        let matrix = identity_matrix();
        // SAFETY: paint, source path, builder, cull rect and matrix are live for the call.
        unsafe {
            self.lib.sk.sk_paint_get_fill_path(
                paint.raw(),
                self.path.raw(),
                builder.raw(),
                &cull,
                &matrix,
            );
        }
        let src = self.path.raw();
        if needs_custom_caps && dash_values.is_empty() {
            add_custom_caps(&self.lib, &builder, src, style.thickness, style.start_cap, style.end_cap);
        }
        if !dash_values.is_empty()
            && (style.dash_cap != StrokeCap::Butt
                || style.start_cap != StrokeCap::Butt
                || style.end_cap != StrokeCap::Butt)
        {
            fix_dash_endpoint_caps(&self.lib, &builder, src, style, &dash_values);
        }
        let detached = builder.detach();
        match SkPath::from_raw(&self.lib, detached) {
            Some(path) => Arc::new(SkiaGeometry {
                dashed: !dash_values.is_empty(),
                ..SkiaGeometry::new(Arc::clone(&self.lib), path)
            }),
            None => Arc::new(SkiaGeometry::empty(&self.lib)),
        }
    }
}

/// An `SKPathMeasure` over one source path, destroyed on drop.
struct PathMeasure<'a> {
    lib: &'a Arc<SkiaLibrary>,
    raw: *mut sys::sk_pathmeasure_t,
}

impl<'a> PathMeasure<'a> {
    fn new(lib: &'a Arc<SkiaLibrary>, path: *const sys::sk_path_t) -> Option<Self> {
        // SAFETY: path is live for the measure's lifetime (the caller's source geometry).
        let raw = unsafe { lib.sk.sk_pathmeasure_new_with_path(path, false, 1.0) };
        (!raw.is_null()).then_some(Self { lib, raw })
    }

    fn length(&self) -> f32 {
        // SAFETY: measure is live.
        unsafe { self.lib.sk.sk_pathmeasure_get_length(self.raw) }
    }

    fn is_closed(&self) -> bool {
        // SAFETY: measure is live.
        unsafe { self.lib.sk.sk_pathmeasure_is_closed(self.raw) }
    }

    fn next_contour(&self) -> bool {
        // SAFETY: measure is live.
        unsafe { self.lib.sk.sk_pathmeasure_next_contour(self.raw) }
    }

    fn pos_tan(&self, distance: f32) -> Option<(PointF, PointF)> {
        let mut position = sys::sk_point_t { x: 0.0, y: 0.0 };
        let mut tangent = sys::sk_point_t { x: 0.0, y: 0.0 };
        // SAFETY: measure is live; both out-parameters are valid.
        let ok = unsafe {
            self.lib
                .sk
                .sk_pathmeasure_get_pos_tan(self.raw, distance, &mut position, &mut tangent)
        };
        ok.then_some((
            PointF {
                x: position.x,
                y: position.y,
            },
            PointF {
                x: tangent.x,
                y: tangent.y,
            },
        ))
    }
}

impl Drop for PathMeasure<'_> {
    fn drop(&mut self) {
        // SAFETY: raw came from sk_pathmeasure_new_with_path and is not used after this drop.
        unsafe { self.lib.sk.sk_pathmeasure_destroy(self.raw) };
    }
}

/// Appends `path` to `builder`.
fn append_path(lib: &Arc<SkiaLibrary>, builder: &SkPathBuilder, path: &SkPath) {
    // SAFETY: builder and path are live.
    unsafe {
        lib.sk.sk_pathbuilder_add_path(
            builder.raw(),
            path.raw(),
            sys::sk_path_add_mode_t_APPEND_SK_PATH_ADD_MODE,
        );
    }
}

/// `AddCustomCaps`: start and end caps on every open contour when Skia's single cap cannot express
/// them (different start/end caps, or Triangle).
fn add_custom_caps(
    lib: &Arc<SkiaLibrary>,
    builder: &SkPathBuilder,
    source: *const sys::sk_path_t,
    stroke_width: f32,
    start_cap: StrokeCap,
    end_cap: StrokeCap,
) {
    let Some(measure) = PathMeasure::new(lib, source) else {
        return;
    };
    loop {
        let length = measure.length();
        if !measure.is_closed() && length > 0.0 {
            if start_cap != StrokeCap::Butt
                && let Some((position, tangent)) = measure.pos_tan(0.0)
                && let Some(cap) = build_cap_path(lib, position, negate(tangent), stroke_width, start_cap, UPSTREAM_TURN)
            {
                append_path(lib, builder, &cap);
            }
            if end_cap != StrokeCap::Butt
                && let Some((position, tangent)) = measure.pos_tan(length)
                && let Some(cap) = build_cap_path(lib, position, tangent, stroke_width, end_cap, UPSTREAM_TURN)
            {
                append_path(lib, builder, &cap);
            }
        }
        if !measure.next_contour() {
            break;
        }
    }
}

fn negate(p: PointF) -> PointF {
    PointF { x: -p.x, y: -p.y }
}

/// Whether Skia can work on `path` with `sk_pathop_op` this many times without a pause that a
/// person sees. The call compares the edges of the whole path, and it is slowest for dashes that
/// lie over each other: 15 square dashes on one place take as long as 1,000 that stand apart. So
/// the path is taken as pieces of at most eight edges, a dash being one, and the cost of a call is
/// the larger of two numbers: the sum over the pieces of the cube of the number of pieces that each
/// one touches (itself too), and the square of the number of pieces, divided by 120. Of 23,000
/// measured calls with a cost below 5,000, seven took 0.1 to 0.22 seconds and all others less.
/// 5,000 is 774 dashes that stand apart, 185 that each touch the next, or 8 on one place. With more
/// figures in the path the calls share the limit: the worst is 100 figures, 0.2 seconds in all.
fn path_op_is_fast(lib: &SkiaLibrary, path: &SkPath, times: u64) -> bool {
    // The costs of all calls together: two at 5,000, because a line has two ends.
    const LIMIT: u64 = 10_000;
    const SEGMENTS_IN_A_PIECE: usize = 8;
    let budget = LIMIT / times.max(2);
    let most_pieces = (120 * budget).isqrt() as usize;
    let mut pieces: Vec<sys::sk_rect_t> = Vec::new();
    let mut segments = 0;
    // SAFETY: path outlives the iterator; `points` has room for the four points of a cubic.
    unsafe {
        let iterator = lib.sk.sk_path_create_iter(path.raw(), 1);
        if iterator.is_null() {
            return false;
        }
        while pieces.len() <= most_pieces {
            let mut points = [sys::sk_point_t { x: 0.0, y: 0.0 }; 4];
            let count = match lib.sk.sk_path_iter_next(iterator, points.as_mut_ptr()) {
                sys::sk_path_verb_t_MOVE_SK_PATH_VERB => {
                    segments = 0;
                    continue;
                }
                sys::sk_path_verb_t_LINE_SK_PATH_VERB => 2,
                sys::sk_path_verb_t_QUAD_SK_PATH_VERB | sys::sk_path_verb_t_CONIC_SK_PATH_VERB => 3,
                sys::sk_path_verb_t_CUBIC_SK_PATH_VERB => 4,
                sys::sk_path_verb_t_CLOSE_SK_PATH_VERB => continue,
                _ => break,
            };
            if segments % SEGMENTS_IN_A_PIECE == 0 {
                pieces.push(sk_rect_ltrb(points[0].x, points[0].y, points[0].x, points[0].y));
            }
            segments += 1;
            if let Some(piece) = pieces.last_mut() {
                for point in &points[..count] {
                    piece.left = piece.left.min(point.x);
                    piece.top = piece.top.min(point.y);
                    piece.right = piece.right.max(point.x);
                    piece.bottom = piece.bottom.max(point.y);
                }
            }
        }
        lib.sk.sk_path_iter_destroy(iterator);
    }
    if pieces.len() > most_pieces {
        return false;
    }
    let mut sum = 0;
    for a in &pieces {
        let touched = pieces
            .iter()
            .filter(|b| a.left <= b.right && b.left <= a.right && a.top <= b.bottom && b.top <= a.bottom)
            .count() as u64;
        sum += touched.pow(3);
        if sum > budget {
            return false;
        }
    }
    true
}

/// Two strokes in one path when Skia would need too long to unite them. Filled, it is their union,
/// because the outlines of dashes all turn the same way. Only the cap at the end of a line turns
/// the other way (`UPSTREAM_TURN`): where it lies over a dash of the other stroke, a hole stays.
fn both_if_slow_to_unite(lib: &Arc<SkiaLibrary>, one: &SkPath, two: &SkPath) -> Option<SkPath> {
    let builder = SkPathBuilder::new(lib).ok()?;
    append_path(lib, &builder, one);
    append_path(lib, &builder, two);
    let both = SkPath::from_raw(lib, builder.detach())?;
    (!path_op_is_fast(lib, &both, 1)).then_some(both)
}

/// Removes everything on the `direction` side of `position` (a half-plane cutter, as
/// `BuildHalfPlaneCutter` + `SKPathOp.Difference`).
fn cut_half_plane(lib: &Arc<SkiaLibrary>, builder: &SkPathBuilder, position: PointF, direction: PointF, stroke_width: f32) {
    let size = stroke_width * 2.0;
    let normal = PointF {
        x: -direction.y,
        y: direction.x,
    };
    let p1 = PointF {
        x: position.x + normal.x * size,
        y: position.y + normal.y * size,
    };
    let p2 = PointF {
        x: p1.x + direction.x * size,
        y: p1.y + direction.y * size,
    };
    let p3 = PointF {
        x: position.x - normal.x * size + direction.x * size,
        y: position.y - normal.y * size + direction.y * size,
    };
    let p4 = PointF {
        x: position.x - normal.x * size,
        y: position.y - normal.y * size,
    };
    let Some(cutter) = poly_path(lib, &[p1, p2, p3, p4]) else {
        return;
    };
    // SAFETY: builder is live; the snapshot is owned by `current`.
    let Some(current) = SkPath::from_raw(lib, unsafe { lib.sk.sk_pathbuilder_snapshot_path(builder.raw()) }) else {
        return;
    };
    let result = SkPath::new(lib);
    if result.raw().is_null() {
        return;
    }
    // SAFETY: all three paths are live for the call.
    let ok = unsafe {
        lib.sk.sk_pathop_op(
            current.raw(),
            cutter.raw(),
            sys::sk_pathop_t_DIFFERENCE_SK_PATHOP,
            result.raw(),
        )
    };
    if ok {
        builder.reset();
        append_path(lib, builder, &result);
    }
}

fn poly_path(lib: &Arc<SkiaLibrary>, points: &[PointF]) -> Option<SkPath> {
    let builder = SkPathBuilder::new(lib).ok()?;
    let points: Vec<sys::sk_point_t> = points.iter().map(|p| sys::sk_point_t { x: p.x, y: p.y }).collect();
    // SAFETY: builder is live; points outlive the call.
    unsafe {
        lib.sk
            .sk_pathbuilder_add_poly(builder.raw(), points.as_ptr(), points.len() as i32, true);
    }
    SkPath::from_raw(lib, builder.detach())
}

/// Which way the outline of a cap of `BuildCapPath` turns: against the outline that Skia makes of a
/// dash. So a cap over a dash makes a hole there, if it does not turn by `-UPSTREAM_TURN`.
const UPSTREAM_TURN: f32 = 1.0;

/// `BuildCapPath`: a cap of `cap` kind at `position` extending along `direction`.
fn build_cap_path(
    lib: &Arc<SkiaLibrary>,
    position: PointF,
    direction: PointF,
    stroke_width: f32,
    cap: StrokeCap,
    turn: f32,
) -> Option<SkPath> {
    let half = stroke_width / 2.0;
    let normal = PointF {
        x: -direction.y * turn,
        y: direction.x * turn,
    };
    match cap {
        StrokeCap::Round => {
            let builder = SkPathBuilder::new(lib).ok()?;
            let start_angle = normal.y.atan2(normal.x).to_degrees();
            let rect = sk_rect_ltrb(position.x - half, position.y - half, position.x + half, position.y + half);
            // SAFETY: builder and rect are live for the calls.
            unsafe {
                lib.sk.sk_pathbuilder_add_arc(builder.raw(), &rect, start_angle, -180.0 * turn);
                lib.sk.sk_pathbuilder_close(builder.raw());
            }
            SkPath::from_raw(lib, builder.detach())
        }
        StrokeCap::Square => {
            let p1 = PointF {
                x: position.x + normal.x * half,
                y: position.y + normal.y * half,
            };
            let p2 = PointF {
                x: p1.x + direction.x * half,
                y: p1.y + direction.y * half,
            };
            let p3 = PointF {
                x: p2.x - normal.x * stroke_width,
                y: p2.y - normal.y * stroke_width,
            };
            let p4 = PointF {
                x: position.x - normal.x * half,
                y: position.y - normal.y * half,
            };
            poly_path(lib, &[p1, p2, p3, p4])
        }
        StrokeCap::Triangle => {
            let base1 = PointF {
                x: position.x + normal.x * half,
                y: position.y + normal.y * half,
            };
            let apex = PointF {
                x: position.x + direction.x * half,
                y: position.y + direction.y * half,
            };
            let base2 = PointF {
                x: position.x - normal.x * half,
                y: position.y - normal.y * half,
            };
            poly_path(lib, &[base1, apex, base2])
        }
        StrokeCap::Butt => None,
    }
}

/// `IsPositionInDash` at the start of every open figure in this stroke.
fn starts_in_dash(dashes: &[f32], offset: f32, total: f32) -> bool {
    if total <= 0.0 {
        return true;
    }
    let mut pattern = offset % total;
    if pattern < 0.0 {
        pattern += total;
    }
    let mut accumulated = 0.0;
    for (index, dash) in dashes.iter().enumerate() {
        accumulated += dash;
        if pattern < accumulated {
            return index % 2 == 0;
        }
    }
    true
}

/// Skia makes no dashes when a path would have more than 1,000,000 of them (`kMaxDashCount` in
/// SkDashPath.cpp). A dash and its gap are two steps of `endpoint_dash_state`.
const MAX_DASH_STEPS: usize = 2_000_000;

#[derive(PartialEq)]
enum EndpointDashState {
    InRenderedDash,
    AtGapBoundary,
    InGap,
}

/// `GetEndpointDashState`: WinUI renders a zero-length dash at the endpoint only when it lands on
/// a gap/dash boundary (within `MIN_DASH_ARRAY_LENGTH` = 0.1 px). `steps` is what is left of
/// `MAX_DASH_STEPS` for all figures of the stroke, including zero-length entries.
fn endpoint_dash_state(path_length: f32, dashes: &[f32], offset: f32, total: f32, steps: &mut usize) -> EndpointDashState {
    const TOLERANCE: f32 = 0.1;
    if total <= 0.0 {
        return EndpointDashState::InRenderedDash;
    }
    let mut start = -(offset % total);
    if start > 0.0 {
        start -= total;
    }
    let mut position = start;
    let mut round_start = f32::NAN;
    let mut index = 0;
    while position < path_length {
        if index % dashes.len() == 0 {
            // Dashes smaller than the smallest step of `position` would never reach the end.
            if position == round_start {
                return EndpointDashState::InRenderedDash;
            }
            round_start = position;
        }
        let Some(left) = steps.checked_sub(1) else {
            return EndpointDashState::InRenderedDash;
        };
        *steps = left;
        let length = dashes[index % dashes.len()];
        if length <= 0.0 {
            index += 1;
            continue;
        }
        let end = position + length;
        let is_dash = index % 2 == 0;
        if end >= path_length - TOLERANCE {
            if is_dash && position < path_length {
                return EndpointDashState::InRenderedDash;
            }
            if !is_dash && (end - path_length).abs() < TOLERANCE {
                return EndpointDashState::AtGapBoundary;
            }
            return EndpointDashState::InGap;
        }
        position = end;
        index += 1;
    }
    EndpointDashState::InGap
}

/// The number of figures in `path` that have two ends.
fn open_figures(lib: &Arc<SkiaLibrary>, path: *const sys::sk_path_t) -> u64 {
    let Some(measure) = PathMeasure::new(lib, path) else {
        return 0;
    };
    let mut count = 0;
    loop {
        count += u64::from(!measure.is_closed() && measure.length() > 0.0);
        if !measure.next_contour() {
            return count;
        }
    }
}

/// `FixDashEndpointCaps`: Skia caps every dash with the dash cap, but WinUI uses the start/end
/// caps at the ends of an open figure. Swap them there. When Skia would need too long to cut the
/// dash caps away, the new caps are drawn over them.
fn fix_dash_endpoint_caps(
    lib: &Arc<SkiaLibrary>,
    builder: &SkPathBuilder,
    source: *const sys::sk_path_t,
    style: &StrokeStyle,
    dashes: &[f32],
) {
    let Some(measure) = PathMeasure::new(lib, source) else {
        return;
    };
    let width = style.thickness;
    let (dash_cap, start_cap, end_cap) = (style.dash_cap, style.start_cap, style.end_cap);
    let cuts = u64::from(dash_cap != start_cap) + u64::from(dash_cap != end_cap);
    let too_slow = dash_cap != StrokeCap::Butt
        && cuts > 0
        // SAFETY: builder is live; the snapshot is owned by `path`.
        && SkPath::from_raw(lib, unsafe { lib.sk.sk_pathbuilder_snapshot_path(builder.raw()) })
            .is_none_or(|path| !path_op_is_fast(lib, &path, cuts * open_figures(lib, source)));
    let cut = dash_cap != StrokeCap::Butt && !too_slow;
    let turn = if too_slow { -UPSTREAM_TURN } else { UPSTREAM_TURN };
    // Every figure starts at the same pattern offset. Even a short figure can
    // consume the entire pattern when it begins with many zero-length entries.
    let total = dashes.iter().sum();
    let replace_start = dash_cap != start_cap && starts_in_dash(dashes, style.dash_offset, total);
    let mut steps = MAX_DASH_STEPS;
    loop {
        let length = measure.length();
        if !measure.is_closed() && length > 0.0 {
            if replace_start
                && let Some((position, tangent)) = measure.pos_tan(0.0)
            {
                let back = negate(tangent);
                if cut {
                    cut_half_plane(lib, builder, position, back, width);
                }
                if let Some(cap) = build_cap_path(lib, position, back, width, start_cap, turn) {
                    append_path(lib, builder, &cap);
                }
            }
            if let Some((position, tangent)) = measure.pos_tan(length) {
                match endpoint_dash_state(length, dashes, style.dash_offset, total, &mut steps) {
                    EndpointDashState::InRenderedDash if dash_cap != end_cap => {
                        if cut {
                            cut_half_plane(lib, builder, position, tangent, width);
                        }
                        if let Some(cap) = build_cap_path(lib, position, tangent, width, end_cap, turn) {
                            append_path(lib, builder, &cap);
                        }
                    }
                    EndpointDashState::AtGapBoundary => {
                        if let Some(cap) = build_cap_path(lib, position, negate(tangent), width, dash_cap, turn) {
                            append_path(lib, builder, &cap);
                        }
                        if let Some(cap) = build_cap_path(lib, position, tangent, width, end_cap, turn) {
                            append_path(lib, builder, &cap);
                        }
                    }
                    _ => {}
                }
            }
        }
        if !measure.next_contour() {
            break;
        }
    }
}

fn fill_path(lib: &Arc<SkiaLibrary>, paint: *mut sys::sk_paint_t, src: *mut sys::sk_path_t) -> Arc<dyn Geometry> {
    let Ok(builder) = SkPathBuilder::new(lib) else {
        return Arc::new(SkiaGeometry::empty(lib));
    };
    let cull = sk_rect_ltrb(-SAFE_EDGE, -SAFE_EDGE, SAFE_EDGE, SAFE_EDGE);
    let matrix = identity_matrix();
    // SAFETY: paint, source path, builder, cull rect and matrix are live for the call.
    unsafe {
        lib.sk
            .sk_paint_get_fill_path(paint, src, builder.raw(), &cull, &matrix);
    }
    let detached = builder.detach();
    match SkPath::from_raw(lib, detached) {
        Some(path) => Arc::new(SkiaGeometry::new(Arc::clone(lib), path)),
        None => Arc::new(SkiaGeometry::empty(lib)),
    }
}

pub(crate) struct SkiaGeometryFactory {
    pub(crate) lib: Arc<SkiaLibrary>,
}

impl GeometryFactory for SkiaGeometryFactory {
    fn create_path_builder(&self) -> Result<Box<dyn PathBuilder>, GfxError> {
        Ok(Box::new(SkiaPathBuilder::new(&self.lib)?))
    }

    fn create_primitive_geometry_builder(
        &self,
    ) -> Result<Box<dyn PrimitiveGeometryBuilder>, GfxError> {
        Ok(Box::new(SkiaPathBuilder::new(&self.lib)?))
    }
}

#[cfg(test)]
mod tests {
    use super::{endpoint_dash_state, EndpointDashState, MAX_DASH_STEPS};

    /// `endpoint_dash_state` as it was before it got an end for tiny dashes.
    fn old_walk(path_length: f32, dashes: &[f32], offset: f32) -> EndpointDashState {
        const TOLERANCE: f32 = 0.1;
        let total: f32 = dashes.iter().sum();
        if total <= 0.0 {
            return EndpointDashState::InRenderedDash;
        }
        let mut start = -(offset % total);
        if start > 0.0 {
            start -= total;
        }
        let mut position = start;
        let mut index = 0;
        while position < path_length {
            let length = dashes[index % dashes.len()];
            if length <= 0.0 {
                index += 1;
                continue;
            }
            let end = position + length;
            let is_dash = index % 2 == 0;
            if end >= path_length - TOLERANCE {
                if is_dash && position < path_length {
                    return EndpointDashState::InRenderedDash;
                }
                if !is_dash && (end - path_length).abs() < TOLERANCE {
                    return EndpointDashState::AtGapBoundary;
                }
                return EndpointDashState::InGap;
            }
            position = end;
            index += 1;
        }
        EndpointDashState::InGap
    }

    #[test]
    fn short_figures_share_the_walk_budget_from_the_first_step() {
        let dashes = [0.0, 0.0, 0.0, 1000.0];
        let total = dashes.iter().sum();
        let mut steps = 9;
        for remaining in [5, 1] {
            let state = endpoint_dash_state(1.0, &dashes, 0.0, total, &mut steps);
            assert!(state == EndpointDashState::InGap);
            assert_eq!(steps, remaining);
        }
        for _ in 0..2 {
            let state = endpoint_dash_state(1.0, &dashes, 0.0, total, &mut steps);
            assert!(state == EndpointDashState::InRenderedDash);
            assert_eq!(steps, 0);
        }
    }

    /// The walk does not know the caps, so one comparison stands for all of them.
    #[test]
    fn the_walk_over_ordinary_dashes_gives_what_it_gave() {
        let mut seed: u64 = 0x1234_5678_9abc_def1;
        let mut random = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 40) as f32 / (1u32 << 24) as f32
        };
        let mut seen = [0; 3];
        for round in 0..1000 {
            let count = 2 * (1 + (random() * 3.0) as usize);
            let mut dashes: Vec<f32> = (0..count)
                .map(|_| match (random() * 10.0) as u32 {
                    0 => 0.0,
                    // A step that no longer moves the position, beside steps that do.
                    1 => 1e-12,
                    2..5 => (random() * 20.0).round(),
                    _ => 0.05 + random() * 20.0,
                })
                .collect();
            dashes[round % count] += 1.0;
            let offset = (random() - 0.5) * 200.0;
            // Some lines end at a dash or a gap, the others anywhere.
            let length = match round % 3 {
                0 => dashes.iter().sum::<f32>() * (1.0 + (random() * 9.0).floor()) - offset,
                1 => (random() * 2000.0).round(),
                _ => random() * 2000.0,
            };
            let state = endpoint_dash_state(length, &dashes, offset, dashes.iter().sum(), &mut { MAX_DASH_STEPS });
            assert!(
                state == old_walk(length, &dashes, offset),
                "{dashes:?} with offset {offset} on a line of {length}"
            );
            seen[state as usize] += 1;
        }
        assert!(seen.iter().all(|count| *count > 50), "the patterns reach each state: {seen:?}");
    }
}

//! Composition clips: `CompositionClip`, `InsetClip`, `RectangleClip` and
//! `CompositionGeometricClip`, and their plain-data snapshot form.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionClip.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionClip.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/InsetClip.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/InsetClip.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/RectangleClip.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/RectangleClip.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGeometricClip.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionGeometricClip.skia.cs
//! Implements: Microsoft.UI.Composition.CompositionClip, Microsoft.UI.Composition.InsetClip, Microsoft.UI.Composition.RectangleClip, Microsoft.UI.Composition.CompositionGeometricClip

use std::ops::Deref;

use uno_base::Strong;
use uno_gfx::{DrawingFactory, PathCommand, PathData, PointF, RectF, IDENTITY_3X2};

use crate::composition_object::{CompositionKind, CompositionObject, KindData};
use crate::composition_shape::{
    geometry_bounds, read_geometry_data, rounded_rectangle_path, CompositionGeometry,
};
use crate::frame_snapshot::SnapshotClip;
use crate::visual::{mat4x4_from_3x2, transform_rect};

pub(crate) enum ClipKindData {
    Inset {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
    },
    Rectangle {
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        top_left: [f32; 2],
        top_right: [f32; 2],
        bottom_right: [f32; 2],
        bottom_left: [f32; 2],
    },
    Geometric {
        geometry: Option<Strong<CompositionObject>>,
    },
}

pub(crate) struct ClipData {
    pub(crate) transform_matrix: [f32; 6],
    pub(crate) scale: [f32; 2],
    pub(crate) rotation_angle: f32,
    pub(crate) offset: [f32; 2],
    pub(crate) center_point: [f32; 2],
    pub(crate) anchor_point: [f32; 2],
    pub(crate) kind: ClipKindData,
}

impl ClipData {
    fn new(kind: ClipKindData) -> Self {
        Self {
            transform_matrix: IDENTITY_3X2,
            scale: [1.0, 1.0],
            rotation_angle: 0.0,
            offset: [0.0, 0.0],
            center_point: [0.0, 0.0],
            anchor_point: [0.0, 0.0],
            kind,
        }
    }

    pub(crate) fn drain_owned(&mut self, out: &mut Vec<Strong<CompositionObject>>) {
        if let ClipKindData::Geometric { geometry } = &mut self.kind
            && let Some(geometry) = geometry.take()
        {
            out.push(geometry);
        }
    }
}

/// `CompositionClip`: the shared base of composition clips.
#[derive(Clone)]
pub struct CompositionClip {
    pub(crate) object: Strong<CompositionObject>,
}

impl CompositionClip {
    pub(crate) fn new(kind: CompositionKind, kind_data: ClipKindData) -> Self {
        Self {
            object: CompositionObject::new(kind, KindData::Clip(ClipData::new(kind_data))),
        }
    }

    pub(crate) fn from_object(object: Strong<CompositionObject>) -> Self {
        Self { object }
    }

    /// Wraps an existing composition object when it is a composition clip.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        matches!(
            object.kind(),
            CompositionKind::InsetClip
                | CompositionKind::RectangleClip
                | CompositionKind::CompositionGeometricClip
        )
        .then(|| Self {
            object: object.clone(),
        })
    }

    /// The underlying composition object (the C ABI handle table owns one strong reference).
    pub fn composition_object(&self) -> Strong<CompositionObject> {
        self.object.clone()
    }

    pub(crate) fn with_clip<R>(&self, f: impl FnOnce(&ClipData) -> R) -> R {
        let data = self.object.data.borrow();
        match &*data {
            KindData::Clip(clip) => f(clip),
            _ => unreachable!("a CompositionClip wrapper holds a clip object"),
        }
    }

    fn with_clip_mut<R>(&self, f: impl FnOnce(&mut ClipData) -> R) -> R {
        let mut data = self.object.data.borrow_mut();
        match &mut *data {
            KindData::Clip(clip) => f(clip),
            _ => unreachable!("a CompositionClip wrapper holds a clip object"),
        }
    }

    fn changed(&self) {
        self.object.notify_transform_dependents();
    }

    pub fn as_object(&self) -> &CompositionObject {
        &self.object
    }

    pub fn transform_matrix(&self) -> [f32; 6] {
        self.with_clip(|c| c.transform_matrix)
    }

    pub fn set_transform_matrix(&self, matrix: &[f32; 6]) {
        let changed = self.with_clip_mut(|c| {
            if c.transform_matrix != *matrix {
                c.transform_matrix = *matrix;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn scale(&self) -> [f32; 2] {
        self.with_clip(|c| c.scale)
    }

    pub fn set_scale(&self, x: f32, y: f32) {
        let changed = self.with_clip_mut(|c| {
            if c.scale != [x, y] {
                c.scale = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn rotation_angle(&self) -> f32 {
        self.with_clip(|c| c.rotation_angle)
    }

    pub fn set_rotation_angle(&self, radians: f32) {
        let changed = self.with_clip_mut(|c| {
            if c.rotation_angle != radians {
                c.rotation_angle = radians;
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn set_rotation_angle_in_degrees(&self, degrees: f32) {
        self.set_rotation_angle(degrees.to_radians());
    }

    pub fn offset(&self) -> [f32; 2] {
        self.with_clip(|c| c.offset)
    }

    pub fn set_offset(&self, x: f32, y: f32) {
        let changed = self.with_clip_mut(|c| {
            if c.offset != [x, y] {
                c.offset = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn center_point(&self) -> [f32; 2] {
        self.with_clip(|c| c.center_point)
    }

    pub fn set_center_point(&self, x: f32, y: f32) {
        let changed = self.with_clip_mut(|c| {
            if c.center_point != [x, y] {
                c.center_point = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }

    pub fn anchor_point(&self) -> [f32; 2] {
        self.with_clip(|c| c.anchor_point)
    }

    pub fn set_anchor_point(&self, x: f32, y: f32) {
        let changed = self.with_clip_mut(|c| {
            if c.anchor_point != [x, y] {
                c.anchor_point = [x, y];
                true
            } else {
                false
            }
        });
        if changed {
            self.changed();
        }
    }
}

impl Deref for CompositionClip {
    type Target = CompositionObject;

    fn deref(&self) -> &CompositionObject {
        &self.object
    }
}

/// `InsetClip`: clips by insetting each side of the visual's size.
#[derive(Clone)]
pub struct InsetClip {
    pub(crate) clip: CompositionClip,
}

impl InsetClip {
    pub(crate) fn new() -> Self {
        Self {
            clip: CompositionClip::new(
                CompositionKind::InsetClip,
                ClipKindData::Inset {
                    left: 0.0,
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                },
            ),
        }
    }

    pub fn as_clip(&self) -> CompositionClip {
        self.clip.clone()
    }

    /// Wraps an existing composition object when it is an `InsetClip`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::InsetClip).then(|| Self {
            clip: CompositionClip::from_object(object.clone()),
        })
    }

    fn inset(&self) -> [f32; 4] {
        self.clip.with_clip(|c| match c.kind {
            ClipKindData::Inset {
                left,
                top,
                right,
                bottom,
            } => [left, top, right, bottom],
            _ => unreachable!(),
        })
    }

    pub fn left_inset(&self) -> f32 {
        self.inset()[0]
    }

    pub fn top_inset(&self) -> f32 {
        self.inset()[1]
    }

    pub fn right_inset(&self) -> f32 {
        self.inset()[2]
    }

    pub fn bottom_inset(&self) -> f32 {
        self.inset()[3]
    }

    fn update_inset(&self, which: usize, value: f32) {
        let changed = self.clip.with_clip_mut(|c| match &mut c.kind {
            ClipKindData::Inset {
                left,
                top,
                right,
                bottom,
            } => {
                let slot = match which {
                    0 => left,
                    1 => top,
                    2 => right,
                    _ => bottom,
                };
                if *slot != value {
                    *slot = value;
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.clip.changed();
        }
    }

    pub fn set_left_inset(&self, value: f32) {
        self.update_inset(0, value);
    }

    pub fn set_top_inset(&self, value: f32) {
        self.update_inset(1, value);
    }

    pub fn set_right_inset(&self, value: f32) {
        self.update_inset(2, value);
    }

    pub fn set_bottom_inset(&self, value: f32) {
        self.update_inset(3, value);
    }
}

impl Deref for InsetClip {
    type Target = CompositionClip;

    fn deref(&self) -> &CompositionClip {
        &self.clip
    }
}

/// `RectangleClip`: clips to a rectangle with optional per-corner radii.
#[derive(Clone)]
pub struct RectangleClip {
    pub(crate) clip: CompositionClip,
}

impl RectangleClip {
    pub(crate) fn new() -> Self {
        Self {
            clip: CompositionClip::new(
                CompositionKind::RectangleClip,
                ClipKindData::Rectangle {
                    left: 0.0,
                    top: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    top_left: [0.0, 0.0],
                    top_right: [0.0, 0.0],
                    bottom_right: [0.0, 0.0],
                    bottom_left: [0.0, 0.0],
                },
            ),
        }
    }

    pub fn as_clip(&self) -> CompositionClip {
        self.clip.clone()
    }

    /// Wraps an existing composition object when it is a `RectangleClip`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::RectangleClip).then(|| Self {
            clip: CompositionClip::from_object(object.clone()),
        })
    }

    fn fields(&self) -> [f32; 4] {
        self.clip.with_clip(|c| match c.kind {
            ClipKindData::Rectangle {
                left,
                top,
                right,
                bottom,
                ..
            } => [left, top, right, bottom],
            _ => unreachable!(),
        })
    }

    pub fn left(&self) -> f32 {
        self.fields()[0]
    }

    pub fn top(&self) -> f32 {
        self.fields()[1]
    }

    pub fn right(&self) -> f32 {
        self.fields()[2]
    }

    pub fn bottom(&self) -> f32 {
        self.fields()[3]
    }

    fn update_edge(&self, which: usize, value: f32) {
        let changed = self.clip.with_clip_mut(|c| match &mut c.kind {
            ClipKindData::Rectangle {
                left,
                top,
                right,
                bottom,
                ..
            } => {
                let slot = match which {
                    0 => left,
                    1 => top,
                    2 => right,
                    _ => bottom,
                };
                if *slot != value {
                    *slot = value;
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.clip.changed();
        }
    }

    pub fn set_left(&self, value: f32) {
        self.update_edge(0, value);
    }

    pub fn set_top(&self, value: f32) {
        self.update_edge(1, value);
    }

    pub fn set_right(&self, value: f32) {
        self.update_edge(2, value);
    }

    pub fn set_bottom(&self, value: f32) {
        self.update_edge(3, value);
    }

    fn radius(&self, which: usize) -> [f32; 2] {
        self.clip.with_clip(|c| match c.kind {
            ClipKindData::Rectangle {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
                ..
            } => match which {
                0 => top_left,
                1 => top_right,
                2 => bottom_right,
                _ => bottom_left,
            },
            _ => unreachable!(),
        })
    }

    fn update_radius(&self, which: usize, x: f32, y: f32) {
        let changed = self.clip.with_clip_mut(|c| match &mut c.kind {
            ClipKindData::Rectangle {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
                ..
            } => {
                let slot = match which {
                    0 => top_left,
                    1 => top_right,
                    2 => bottom_right,
                    _ => bottom_left,
                };
                if *slot != [x, y] {
                    *slot = [x, y];
                    true
                } else {
                    false
                }
            }
            _ => unreachable!(),
        });
        if changed {
            self.clip.changed();
        }
    }

    pub fn top_left_radius(&self) -> [f32; 2] {
        self.radius(0)
    }

    pub fn top_right_radius(&self) -> [f32; 2] {
        self.radius(1)
    }

    pub fn bottom_right_radius(&self) -> [f32; 2] {
        self.radius(2)
    }

    pub fn bottom_left_radius(&self) -> [f32; 2] {
        self.radius(3)
    }

    pub fn set_top_left_radius(&self, x: f32, y: f32) {
        self.update_radius(0, x, y);
    }

    pub fn set_top_right_radius(&self, x: f32, y: f32) {
        self.update_radius(1, x, y);
    }

    pub fn set_bottom_right_radius(&self, x: f32, y: f32) {
        self.update_radius(2, x, y);
    }

    pub fn set_bottom_left_radius(&self, x: f32, y: f32) {
        self.update_radius(3, x, y);
    }
}

impl Deref for RectangleClip {
    type Target = CompositionClip;

    fn deref(&self) -> &CompositionClip {
        &self.clip
    }
}

/// `CompositionGeometricClip`: clips to a `CompositionGeometry`.
#[derive(Clone)]
pub struct CompositionGeometricClip {
    pub(crate) clip: CompositionClip,
}

impl CompositionGeometricClip {
    pub(crate) fn new() -> Self {
        Self {
            clip: CompositionClip::new(
                CompositionKind::CompositionGeometricClip,
                ClipKindData::Geometric { geometry: None },
            ),
        }
    }

    pub fn as_clip(&self) -> CompositionClip {
        self.clip.clone()
    }

    /// Wraps an existing composition object when it is a `CompositionGeometricClip`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionGeometricClip).then(|| Self {
            clip: CompositionClip::from_object(object.clone()),
        })
    }

    pub fn geometry(&self) -> Option<CompositionGeometry> {
        self.clip.with_clip(|c| match &c.kind {
            ClipKindData::Geometric { geometry } => geometry
                .as_ref()
                .map(|object| CompositionGeometry::from_object(object.clone())),
            _ => None,
        })
    }

    pub fn set_geometry(&self, geometry: Option<&CompositionGeometry>) {
        let new_object = geometry.map(|g| g.object.clone());
        let (changed, old) = self.clip.with_clip_mut(|c| match &mut c.kind {
            ClipKindData::Geometric { geometry } => {
                let same = match (&*geometry, &new_object) {
                    (None, None) => true,
                    (Some(a), Some(b)) => a.ptr_eq(b),
                    _ => false,
                };
                if same {
                    return (false, None);
                }
                let old = std::mem::replace(geometry, new_object.clone());
                (true, Some(old))
            }
            _ => unreachable!(),
        });
        CompositionObject::release_dependent(old.flatten(), None, &self.clip.object);
        if changed {
            if let Some(geometry) = geometry {
                geometry.object.add_dependent(&self.clip.object);
            }
            self.clip.changed();
        }
    }
}

impl Deref for CompositionGeometricClip {
    type Target = CompositionClip;

    fn deref(&self) -> &CompositionClip {
        &self.clip
    }
}

fn rect_path_data(rect: RectF) -> PathData {
    PathData {
        commands: vec![
            PathCommand::MoveTo(PointF {
                x: rect.x,
                y: rect.y,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x + rect.width,
                y: rect.y,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x + rect.width,
                y: rect.y + rect.height,
            }),
            PathCommand::LineTo(PointF {
                x: rect.x,
                y: rect.y + rect.height,
            }),
            PathCommand::Close,
        ],
        fill_rule: uno_gfx::GeometryFillRule::NonZero,
    }
}

fn clip_local_rect(data: &ClipData, visual_size: [f32; 2]) -> Option<RectF> {
    match &data.kind {
        ClipKindData::Inset {
            left,
            top,
            right,
            bottom,
        } => Some(RectF {
            x: *left,
            y: *top,
            width: visual_size[0] - left - right,
            height: visual_size[1] - top - bottom,
        }),
        ClipKindData::Rectangle {
            left,
            top,
            right,
            bottom,
            ..
        } => Some(RectF {
            x: *left,
            y: *top,
            width: right - left,
            height: bottom - top,
        }),
        ClipKindData::Geometric { .. } => None,
    }
}

/// The clip as plain snapshot data, in the visual's local coordinates.
pub(crate) fn snapshot_clip(
    clip_object: &Strong<CompositionObject>,
    visual_size: [f32; 2],
) -> Option<SnapshotClip> {
    let (data, geometry) = {
        let borrowed = clip_object.data.borrow();
        let KindData::Clip(clip) = &*borrowed else {
            return None;
        };
        let geometry = match &clip.kind {
            ClipKindData::Geometric { geometry } => geometry.clone(),
            _ => None,
        };
        (
            ClipData {
                transform_matrix: clip.transform_matrix,
                scale: clip.scale,
                rotation_angle: clip.rotation_angle,
                offset: clip.offset,
                center_point: clip.center_point,
                anchor_point: clip.anchor_point,
                kind: match &clip.kind {
                    ClipKindData::Inset {
                        left,
                        top,
                        right,
                        bottom,
                    } => ClipKindData::Inset {
                        left: *left,
                        top: *top,
                        right: *right,
                        bottom: *bottom,
                    },
                    ClipKindData::Rectangle {
                        left,
                        top,
                        right,
                        bottom,
                        top_left,
                        top_right,
                        bottom_right,
                        bottom_left,
                    } => ClipKindData::Rectangle {
                        left: *left,
                        top: *top,
                        right: *right,
                        bottom: *bottom,
                        top_left: *top_left,
                        top_right: *top_right,
                        bottom_right: *bottom_right,
                        bottom_left: *bottom_left,
                    },
                    ClipKindData::Geometric { .. } => ClipKindData::Geometric { geometry: None },
                },
            },
            geometry,
        )
    };
    let identity_transform = data.transform_matrix == IDENTITY_3X2;

    match &data.kind {
        ClipKindData::Inset { .. } | ClipKindData::Rectangle { .. } => {
            let rect = clip_local_rect(&data, visual_size)?;
            if rect.width <= 0.0 || rect.height <= 0.0 {
                return Some(SnapshotClip::Rect(RectF::default()));
            }
            if let ClipKindData::Rectangle {
                top_left,
                top_right,
                bottom_right,
                bottom_left,
                ..
            } = &data.kind
            {
                let rounded = [*top_left, *top_right, *bottom_right, *bottom_left]
                    .iter()
                    .any(|r| r[0] != 0.0 || r[1] != 0.0);
                if rounded {
                    let round_rect = uno_gfx::RoundRect {
                        rect,
                        top_left: PointF {
                            x: top_left[0],
                            y: top_left[1],
                        },
                        top_right: PointF {
                            x: top_right[0],
                            y: top_right[1],
                        },
                        bottom_right: PointF {
                            x: bottom_right[0],
                            y: bottom_right[1],
                        },
                        bottom_left: PointF {
                            x: bottom_left[0],
                            y: bottom_left[1],
                        },
                    };
                    if identity_transform {
                        return Some(SnapshotClip::RoundRect(round_rect));
                    }
                    let corner_radius = [
                        (top_left[0].abs().max(top_right[0].abs()) + bottom_left[0].abs().max(bottom_right[0].abs())) * 0.5,
                        (top_left[1].abs().max(top_right[1].abs()) + bottom_left[1].abs().max(bottom_right[1].abs())) * 0.5,
                    ];
                    let path = rounded_rectangle_path(
                        [rect.x, rect.y],
                        [rect.width, rect.height],
                        corner_radius,
                    )
                    .transform(&data.transform_matrix);
                    return Some(SnapshotClip::Path(path));
                }
            }
            if identity_transform {
                Some(SnapshotClip::Rect(rect))
            } else {
                Some(SnapshotClip::Path(
                    rect_path_data(rect).transform(&data.transform_matrix),
                ))
            }
        }
        ClipKindData::Geometric { .. } => {
            let Some(geometry) = geometry else {
                // Uno CompositionClip.ApplyClip clips everything out when the clip has no shape.
                return Some(SnapshotClip::Rect(RectF::default()));
            };
            let Some(geometry_data) = read_geometry_data(&geometry) else {
                return Some(SnapshotClip::Rect(RectF::default()));
            };
            let Some(path) = geometry_data.to_path_data() else {
                return Some(SnapshotClip::Rect(RectF::default()));
            };
            let path = if identity_transform {
                path
            } else {
                path.transform(&data.transform_matrix)
            };
            if path.is_empty() {
                Some(SnapshotClip::Rect(RectF::default()))
            } else {
                Some(SnapshotClip::Path(path))
            }
        }
    }
}

/// The clip's local-space bounds (conservative for curves), in the visual's local coordinates.
/// Returns an empty rect when the clip clips everything out.
pub(crate) fn clip_local_bounds(
    clip_object: &Strong<CompositionObject>,
    visual_size: [f32; 2],
    factory: &dyn DrawingFactory,
) -> Option<RectF> {
    let borrowed = clip_object.data.borrow();
    let KindData::Clip(clip) = &*borrowed else {
        return None;
    };
    let local = match &clip.kind {
        ClipKindData::Inset { .. } | ClipKindData::Rectangle { .. } => {
            clip_local_rect(clip, visual_size)?
        }
        ClipKindData::Geometric { geometry } => {
            let Some(geometry) = geometry else {
                return Some(RectF::default());
            };
            let bounds = geometry_bounds(geometry, factory)?;
            if bounds.width <= 0.0 || bounds.height <= 0.0 {
                return Some(RectF::default());
            }
            bounds
        }
    };
    if local.width <= 0.0 || local.height <= 0.0 {
        return Some(RectF::default());
    }
    if clip.transform_matrix == IDENTITY_3X2 {
        Some(local)
    } else {
        Some(transform_rect(&mat4x4_from_3x2(&clip.transform_matrix), local).unwrap_or_default())
    }
}

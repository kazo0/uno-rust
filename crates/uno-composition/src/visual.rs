//! `Visual`: the composition visual tree node (offset, size, opacity, transform, clip, content).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Visual.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Visual.skia.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Visual.Damage.skia.cs
//! Implements: Microsoft.UI.Composition.Visual

use std::ops::Deref;
use std::sync::Arc;

use uno_base::{Strong, Weak};
use uno_gfx::{Matrix4x4, RectF, RenderRecord, IDENTITY_4X4};

use crate::composition_clip::CompositionClip;
use crate::composition_object::{CompositionKind, CompositionObject, KindData};

/// The layout clip the XAML layout pass pushes onto an element's visual (Uno
/// `ContainerVisual.LayoutClip`): a rect in the visual's local coordinate space, or in its
/// parent's when `is_ancestor_clip` is set (Panels, `ShouldApplyLayoutClipAsAncestorClip`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutClip {
    pub rect: RectF,
    pub is_ancestor_clip: bool,
}

/// `Visual` and its subclasses share this one data struct; `CompositionKind` distinguishes them.
pub(crate) struct VisualData {
    pub(crate) offset: [f32; 3],
    pub(crate) arrange_offset: [f32; 3],
    pub(crate) anchor_point: [f32; 2],
    pub(crate) size: [f32; 2],
    pub(crate) opacity: f32,
    pub(crate) is_visible: bool,
    pub(crate) transform_matrix: Matrix4x4,
    pub(crate) center_point: [f32; 3],
    pub(crate) rotation_angle: f32,
    pub(crate) scale: [f32; 3],
    pub(crate) clip: Option<Strong<CompositionObject>>,
    /// The layout clip pushed by the XAML layout pass (`ContainerVisual.LayoutClip`).
    pub(crate) layout_clip: Option<LayoutClip>,
    /// A clip that applies to this visual's children only (Uno's `BorderVisual`
    /// `_childClipCausedByCornerRadius`, applied post-painting so the border's own paint is
    /// not clipped). Applied in this visual's local coordinates.
    pub(crate) children_clip: Option<Strong<CompositionObject>>,
    /// Element-owned content record (plan 03-12): composition replays it without calling back
    /// into the element.
    pub(crate) content: Option<Arc<dyn RenderRecord>>,
    /// This visual's own recorded paint, produced by `Compositor::commit`.
    pub(crate) record: Option<Arc<dyn RenderRecord>>,
    pub(crate) children: Vec<Strong<CompositionObject>>,
    pub(crate) parent: Option<Weak<CompositionObject>>,
    pub(crate) brush: Option<Strong<CompositionObject>>,
    /// A `ShapeVisual`'s `CompositionViewBox`.
    pub(crate) view_box: Option<Strong<CompositionObject>>,
    pub(crate) shapes: Vec<Strong<CompositionObject>>,
    pub(crate) children_order_dirty: bool,
    pub(crate) dirty_content: bool,
    pub(crate) dirty_transform: bool,
    pub(crate) recorded: bool,
    pub(crate) has_committed: bool,
    /// Last committed subtree bounds in root coordinates (DIPs), used for damage.
    pub(crate) last_bounds: Option<RectF>,
    /// Last committed world matrix, used to detect moves that keep the same bounds.
    pub(crate) last_matrix: Option<Matrix4x4>,
}

impl VisualData {
    fn new() -> Self {
        Self {
            offset: [0.0; 3],
            arrange_offset: [0.0; 3],
            anchor_point: [0.0; 2],
            size: [0.0; 2],
            opacity: 1.0,
            is_visible: true,
            transform_matrix: IDENTITY_4X4,
            center_point: [0.0; 3],
            rotation_angle: 0.0,
            scale: [1.0; 3],
            clip: None,
            layout_clip: None,
            children_clip: None,
            content: None,
            record: None,
            children: Vec::new(),
            parent: None,
            brush: None,
            view_box: None,
            shapes: Vec::new(),
            children_order_dirty: false,
            dirty_content: true,
            dirty_transform: true,
            recorded: false,
            has_committed: false,
            last_bounds: None,
            last_matrix: None,
        }
    }

    pub(crate) fn drain_owned(&mut self, out: &mut Vec<Strong<CompositionObject>>) {
        out.append(&mut self.children);
        out.append(&mut self.shapes);
        if let Some(brush) = self.brush.take() {
            out.push(brush);
        }
        if let Some(view_box) = self.view_box.take() {
            out.push(view_box);
        }
        if let Some(clip) = self.clip.take() {
            out.push(clip);
        }
        if let Some(clip) = self.children_clip.take() {
            out.push(clip);
        }
    }
}

/// A composition visual. A newtype over the shared lean composition object (D-22).
#[derive(Clone)]
pub struct Visual {
    pub(crate) object: Strong<CompositionObject>,
}

impl Visual {
    pub(crate) fn new_visual(kind: CompositionKind) -> Self {
        Self {
            object: CompositionObject::new(kind, KindData::Visual(VisualData::new())),
        }
    }

    pub(crate) fn from_object(object: Strong<CompositionObject>) -> Self {
        Self { object }
    }

    /// Wraps an existing composition object when it is a visual; `None` for any other kind.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        object
            .kind()
            .is_visual()
            .then(|| Self { object: object.clone() })
    }

    /// The underlying composition object (the C ABI handle table owns one strong reference).
    pub fn composition_object(&self) -> Strong<CompositionObject> {
        self.object.clone()
    }

    pub(crate) fn with_data<R>(&self, f: impl FnOnce(&VisualData) -> R) -> R {
        let data = self.object.data.borrow();
        match &*data {
            KindData::Visual(visual) => f(visual),
            _ => unreachable!("a Visual wrapper always holds a visual object"),
        }
    }

    pub(crate) fn with_data_mut<R>(&self, f: impl FnOnce(&mut VisualData) -> R) -> R {
        let mut data = self.object.data.borrow_mut();
        match &mut *data {
            KindData::Visual(visual) => f(visual),
            _ => unreachable!("a Visual wrapper always holds a visual object"),
        }
    }

    /// True when both handles point at the same composition object.
    pub fn same_object(&self, other: &Visual) -> bool {
        self.object.ptr_eq(&other.object)
    }

    pub fn offset(&self) -> [f32; 3] {
        self.with_data(|v| v.offset)
    }

    pub fn set_offset(&self, x: f32, y: f32, z: f32) {
        self.with_data_mut(|v| {
            if v.offset != [x, y, z] {
                v.offset = [x, y, z];
                v.dirty_transform = true;
            }
        });
    }

    pub fn arrange_offset(&self) -> [f32; 3] {
        self.with_data(|v| v.arrange_offset)
    }

    pub fn set_arrange_offset(&self, x: f32, y: f32, z: f32) {
        self.with_data_mut(|v| {
            if v.arrange_offset != [x, y, z] {
                v.arrange_offset = [x, y, z];
                v.dirty_transform = true;
            }
        });
    }

    pub fn anchor_point(&self) -> [f32; 2] {
        self.with_data(|v| v.anchor_point)
    }

    pub fn set_anchor_point(&self, x: f32, y: f32) {
        self.with_data_mut(|v| {
            if v.anchor_point != [x, y] {
                v.anchor_point = [x, y];
                v.dirty_transform = true;
            }
        });
    }

    pub fn size(&self) -> [f32; 2] {
        self.with_data(|v| v.size)
    }

    pub fn set_size(&self, width: f32, height: f32) {
        self.with_data_mut(|v| {
            if v.size != [width, height] {
                v.size = [width, height];
                v.dirty_content = true;
                v.dirty_transform = true;
            }
        });
    }

    pub fn opacity(&self) -> f32 {
        self.with_data(|v| v.opacity)
    }

    pub fn set_opacity(&self, opacity: f32) {
        self.with_data_mut(|v| {
            if v.opacity != opacity {
                v.opacity = opacity;
                v.dirty_transform = true;
            }
        });
    }

    pub fn is_visible(&self) -> bool {
        self.with_data(|v| v.is_visible)
    }

    pub fn set_is_visible(&self, visible: bool) {
        self.with_data_mut(|v| {
            if v.is_visible != visible {
                v.is_visible = visible;
                v.dirty_transform = true;
            }
        });
    }

    pub fn transform_matrix(&self) -> Matrix4x4 {
        self.with_data(|v| v.transform_matrix)
    }

    pub fn set_transform_matrix(&self, matrix: &Matrix4x4) {
        self.with_data_mut(|v| {
            if v.transform_matrix != *matrix {
                v.transform_matrix = *matrix;
                v.dirty_transform = true;
            }
        });
    }

    pub fn center_point(&self) -> [f32; 3] {
        self.with_data(|v| v.center_point)
    }

    pub fn set_center_point(&self, x: f32, y: f32, z: f32) {
        self.with_data_mut(|v| {
            if v.center_point != [x, y, z] {
                v.center_point = [x, y, z];
                v.dirty_transform = true;
            }
        });
    }

    pub fn rotation_angle(&self) -> f32 {
        self.with_data(|v| v.rotation_angle)
    }

    pub fn set_rotation_angle(&self, radians: f32) {
        self.with_data_mut(|v| {
            if v.rotation_angle != radians {
                v.rotation_angle = radians;
                v.dirty_transform = true;
            }
        });
    }

    pub fn set_rotation_angle_in_degrees(&self, degrees: f32) {
        self.set_rotation_angle(degrees.to_radians());
    }

    pub fn scale(&self) -> [f32; 3] {
        self.with_data(|v| v.scale)
    }

    pub fn set_scale(&self, x: f32, y: f32, z: f32) {
        self.with_data_mut(|v| {
            if v.scale != [x, y, z] {
                v.scale = [x, y, z];
                v.dirty_transform = true;
            }
        });
    }

    /// Hands the visual an element-recorded content record (plan 03-12). `None` clears it.
    pub fn set_content(&self, content: Option<Arc<dyn RenderRecord>>) {
        self.with_data_mut(|v| {
            v.content = content;
            v.dirty_content = true;
        });
    }

    pub fn clip(&self) -> Option<CompositionClip> {
        self.with_data(|v| {
            v.clip
                .as_ref()
                .map(|clip| CompositionClip::from_object(clip.clone()))
        })
    }

    /// Sets (or clears) the visual's clip. A clip change alters what is visible without changing
    /// any recorded content, so it marks the visual transform-dirty only.
    pub fn set_clip(&self, clip: Option<&CompositionClip>) {
        let new_object = clip.map(|c| c.object.clone());
        let (changed, old) = self.with_data_mut(|v| {
            let same = match (&v.clip, &new_object) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(b),
                _ => false,
            };
            if same {
                return (false, None);
            }
            v.dirty_transform = true;
            let old = std::mem::replace(&mut v.clip, new_object.clone());
            (true, Some(old))
        });
        CompositionObject::release_dependent(old.flatten(), self.children_clip().map(|c| c.object), &self.object);
        if changed
            && let Some(clip) = clip
        {
            clip.object.add_dependent(&self.object);
        }
    }

    /// The layout clip pushed by the XAML layout pass, if any.
    pub fn layout_clip(&self) -> Option<LayoutClip> {
        self.with_data(|v| v.layout_clip)
    }

    /// Sets (or clears) the layout clip. Like `set_clip`, a clip change alters what is visible
    /// without changing any recorded content, so it marks the visual transform-dirty only.
    pub fn set_layout_clip(&self, clip: Option<LayoutClip>) {
        self.with_data_mut(|v| {
            if v.layout_clip != clip {
                v.layout_clip = clip;
                v.dirty_transform = true;
            }
        });
    }

    /// The clip applied to this visual's children only, if any.
    pub fn children_clip(&self) -> Option<CompositionClip> {
        self.with_data(|v| {
            v.children_clip
                .as_ref()
                .map(|clip| CompositionClip::from_object(clip.clone()))
        })
    }

    /// Sets (or clears) the clip applied to this visual's children only. Like `set_clip`, a
    /// change alters what is visible without changing recorded content, so it marks the visual
    /// transform-dirty only.
    pub fn set_children_clip(&self, clip: Option<&CompositionClip>) {
        let new_object = clip.map(|c| c.object.clone());
        let (changed, old) = self.with_data_mut(|v| {
            let same = match (&v.children_clip, &new_object) {
                (None, None) => true,
                (Some(a), Some(b)) => a.ptr_eq(b),
                _ => false,
            };
            if same {
                return (false, None);
            }
            v.dirty_transform = true;
            let old = std::mem::replace(&mut v.children_clip, new_object.clone());
            (true, Some(old))
        });
        CompositionObject::release_dependent(old.flatten(), self.clip().map(|c| c.object), &self.object);
        if changed
            && let Some(clip) = clip
        {
            clip.object.add_dependent(&self.object);
        }
    }

    /// The bounds in which the last commit of `root` drew this visual and what is below it, in the
    /// coordinates of `root`. `None` when it drew nothing: hidden, transparent, clipped away or not
    /// below `root`.
    pub fn drawn_bounds(&self, root: &Visual) -> Option<RectF> {
        // A visual that was taken out keeps its last bounds, and so does everything below it.
        let mut current = self.object.clone();
        while !current.ptr_eq(&root.object) {
            let parent = Visual::from_object(current).with_data(|v| v.parent.clone());
            current = parent?.upgrade()?;
        }
        self.with_data(|v| v.last_bounds)
    }

    /// This visual's world matrix: `local * parent_total` (Uno `Visual.TotalMatrix`).
    pub fn total_matrix(&self) -> Matrix4x4 {
        let mut chain = Vec::new();
        let mut current = Some(self.object.clone());
        while let Some(object) = current {
            let (local, parent) = {
                let data = object.data.borrow();
                match &*data {
                    KindData::Visual(visual) => (local_matrix(visual), visual.parent.clone()),
                    _ => unreachable!("a visual object always carries visual data"),
                }
            };
            chain.push(local);
            current = parent.and_then(|weak| weak.upgrade());
        }
        let mut world = IDENTITY_4X4;
        for local in chain.iter().rev() {
            world = mat_mul(local, &world);
        }
        world
    }
}

impl Deref for Visual {
    type Target = CompositionObject;

    fn deref(&self) -> &CompositionObject {
        &self.object
    }
}

/// `Visual.GetTransform`: `TransformMatrix * scale(about center) * rotate(about center)`, in the
/// row-vector convention Uno uses (`A * B` applies `A` then `B`).
pub(crate) fn visual_transform(v: &VisualData) -> Matrix4x4 {
    let mut transform = v.transform_matrix;
    if v.scale != [1.0, 1.0, 1.0] {
        transform = mat_mul(&transform, &scale_about(v.scale, v.center_point));
    }
    if v.rotation_angle != 0.0 {
        transform = mat_mul(&transform, &rotation_z_about(v.rotation_angle, v.center_point));
    }
    transform
}

/// `Visual.LocalMatrix`: the transform followed by the offset matrix (Uno `GetTransform() *
/// GetOffsetMatrix()`).
pub(crate) fn local_matrix(v: &VisualData) -> Matrix4x4 {
    let transform = visual_transform(v);
    let offset = translation(
        v.offset[0] + v.arrange_offset[0] + v.anchor_point[0],
        v.offset[1] + v.arrange_offset[1] + v.anchor_point[1],
        v.offset[2] + v.arrange_offset[2],
    );
    mat_mul(&transform, &offset)
}

/// Row-vector matrix product `a * b` (`System.Numerics.Matrix4x4` order).
pub(crate) fn mat_mul(a: &Matrix4x4, b: &Matrix4x4) -> Matrix4x4 {
    let mut out = [0.0f32; 16];
    for row in 0..4 {
        for col in 0..4 {
            out[row * 4 + col] = a[row * 4] * b[col]
                + a[row * 4 + 1] * b[4 + col]
                + a[row * 4 + 2] * b[8 + col]
                + a[row * 4 + 3] * b[12 + col];
        }
    }
    out
}

pub(crate) fn translation(x: f32, y: f32, z: f32) -> Matrix4x4 {
    let mut m = IDENTITY_4X4;
    m[12] = x;
    m[13] = y;
    m[14] = z;
    m
}

fn scale_about(scale: [f32; 3], center: [f32; 3]) -> Matrix4x4 {
    let mut m = IDENTITY_4X4;
    m[0] = scale[0];
    m[5] = scale[1];
    m[10] = scale[2];
    let to_origin = translation(-center[0], -center[1], -center[2]);
    let back = translation(center[0], center[1], center[2]);
    mat_mul(&mat_mul(&to_origin, &m), &back)
}

fn rotation_z(angle: f32) -> Matrix4x4 {
    let (sin, cos) = angle.sin_cos();
    let mut m = IDENTITY_4X4;
    m[0] = cos;
    m[1] = sin;
    m[4] = -sin;
    m[5] = cos;
    m
}

fn rotation_z_about(angle: f32, center: [f32; 3]) -> Matrix4x4 {
    let to_origin = translation(-center[0], -center[1], -center[2]);
    let back = translation(center[0], center[1], center[2]);
    mat_mul(&mat_mul(&to_origin, &rotation_z(angle)), &back)
}

/// Transforms a point through a row-vector `Matrix4x4`.
pub(crate) fn transform_point(matrix: &Matrix4x4, x: f32, y: f32) -> (f32, f32) {
    let x2 = x * matrix[0] + y * matrix[4] + matrix[12];
    let y2 = x * matrix[1] + y * matrix[5] + matrix[13];
    let w = x * matrix[3] + y * matrix[7] + matrix[15];
    if w != 0.0 && w != 1.0 {
        (x2 / w, y2 / w)
    } else {
        (x2, y2)
    }
}

/// Axis-aligned bounding box of a transformed rect (Uno's `TryTransformBounds`).
pub(crate) fn transform_rect(matrix: &Matrix4x4, rect: RectF) -> Option<RectF> {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return None;
    }
    let corners = [
        (rect.x, rect.y),
        (rect.x + rect.width, rect.y),
        (rect.x + rect.width, rect.y + rect.height),
        (rect.x, rect.y + rect.height),
    ];
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (x, y) in corners {
        let (tx, ty) = transform_point(matrix, x, y);
        if !tx.is_finite() || !ty.is_finite() {
            return None;
        }
        min_x = min_x.min(tx);
        min_y = min_y.min(ty);
        max_x = max_x.max(tx);
        max_y = max_y.max(ty);
    }
    if max_x <= min_x || max_y <= min_y {
        return None;
    }
    Some(RectF {
        x: min_x,
        y: min_y,
        width: max_x - min_x,
        height: max_y - min_y,
    })
}

/// Row-vector `Matrix3x2` product `a * b` (`System.Numerics.Matrix3x2` order).
pub(crate) fn mat3x2_mul(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

pub(crate) fn mat3x2_translation(x: f32, y: f32) -> [f32; 6] {
    [1.0, 0.0, 0.0, 1.0, x, y]
}

pub(crate) fn mat3x2_scale(sx: f32, sy: f32) -> [f32; 6] {
    [sx, 0.0, 0.0, sy, 0.0, 0.0]
}

pub(crate) fn mat3x2_rotation(angle: f32) -> [f32; 6] {
    let (sin, cos) = angle.sin_cos();
    [cos, sin, -sin, cos, 0.0, 0.0]
}

pub(crate) fn mat3x2_scale_about(scale: [f32; 2], center: [f32; 2]) -> [f32; 6] {
    if center == [0.0, 0.0] {
        return mat3x2_scale(scale[0], scale[1]);
    }
    mat3x2_mul(
        &mat3x2_mul(&mat3x2_translation(-center[0], -center[1]), &mat3x2_scale(scale[0], scale[1])),
        &mat3x2_translation(center[0], center[1]),
    )
}

pub(crate) fn mat3x2_rotation_about(angle: f32, center: [f32; 2]) -> [f32; 6] {
    if center == [0.0, 0.0] {
        return mat3x2_rotation(angle);
    }
    mat3x2_mul(
        &mat3x2_mul(&mat3x2_translation(-center[0], -center[1]), &mat3x2_rotation(angle)),
        &mat3x2_translation(center[0], center[1]),
    )
}

/// Widens a row-vector `Matrix3x2` into a `Matrix4x4`.
pub(crate) fn mat4x4_from_3x2(m: &[f32; 6]) -> Matrix4x4 {
    [
        m[0], m[1], 0.0, 0.0, //
        m[2], m[3], 0.0, 0.0, //
        0.0, 0.0, 1.0, 0.0, //
        m[4], m[5], 0.0, 1.0,
    ]
}

pub(crate) fn rect_union(a: RectF, b: RectF) -> RectF {
    let left = a.x.min(b.x);
    let top = a.y.min(b.y);
    let right = (a.x + a.width).max(b.x + b.width);
    let bottom = (a.y + a.height).max(b.y + b.height);
    RectF {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

pub(crate) fn rect_intersect(a: RectF, b: RectF) -> Option<RectF> {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    if right <= left || bottom <= top {
        None
    } else {
        Some(RectF {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
}

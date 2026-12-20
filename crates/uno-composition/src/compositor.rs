//! `Compositor`: creates composition objects and commits the visual tree into a `FrameSnapshot`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Compositor.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/Compositor.skia.cs
//!   winui@14364e6c src/dxaml/xcp/core/compositor/
//! Implements: Microsoft.UI.Composition.Compositor
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_Compositor.cs

use std::cell::Cell;
use std::sync::Arc;

use uno_base::Strong;
use uno_gfx::{DrawingFactory, Matrix4x4, RectF, RenderRecord, IDENTITY_4X4};

use crate::composition_brush::{
    brush_can_paint, paint_brush_over_rect, BrushData, CompositionBrush,
};
use crate::composition_clip::{
    clip_local_bounds, snapshot_clip, CompositionClip, CompositionGeometricClip, InsetClip,
    RectangleClip,
};
use crate::composition_color_brush::CompositionColorBrush;
use crate::composition_gradient_brush::{
    CompositionGradientBrush, CompositionLinearGradientBrush, CompositionRadialGradientBrush,
};
use crate::composition_object::{CompositionKind, CompositionObject, KindData};
use crate::composition_shape::{
    paint_shape, shape_bounds, CompositionEllipseGeometry, CompositionPathGeometry,
    CompositionRectangleGeometry, CompositionRoundedRectangleGeometry, CompositionSpriteShape,
};
use crate::container_visual::ContainerVisual;
use crate::damage_region::DamageRegion;
use crate::frame_snapshot::{FrameSnapshot, SnapshotClip, SnapshotItem};
use crate::shape_visual::ShapeVisual;
use crate::sprite_visual::SpriteVisual;
use crate::visual::{
    local_matrix, mat_mul, rect_intersect, rect_union, transform_rect, Visual,
};

/// Per-compositor state. The compositor is a lean composition object (D-22) so the C ABI's
/// one handle table can own it through `HandleObject::Composition`.
pub(crate) struct CompositorData {
    pub(crate) recorded_visual_count: Cell<u64>,
}

/// Creates composition objects and commits a visual tree.
///
/// Like Uno's `Compositor`, it holds no backend state; `commit` takes the `DrawingFactory` so
/// the core never owns a global renderer. The only state is the test-visible count of visuals
/// re-recorded by `commit`.
#[derive(Clone)]
pub struct Compositor {
    object: Strong<CompositionObject>,
}

impl Default for Compositor {
    fn default() -> Self {
        Self::new()
    }
}

impl Compositor {
    pub fn new() -> Self {
        Self {
            object: CompositionObject::new(
                CompositionKind::Compositor,
                KindData::Compositor(CompositorData {
                    recorded_visual_count: Cell::new(0),
                }),
            ),
        }
    }

    /// Wraps an existing composition object when it is a `Compositor`; `None` for any other kind.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::Compositor).then(|| Self {
            object: object.clone(),
        })
    }

    /// The underlying composition object (the C ABI handle table owns one strong reference).
    pub fn composition_object(&self) -> Strong<CompositionObject> {
        self.object.clone()
    }

    fn with_data<R>(&self, f: impl FnOnce(&CompositorData) -> R) -> R {
        let data = self.object.data.borrow();
        match &*data {
            KindData::Compositor(compositor) => f(compositor),
            _ => unreachable!("a Compositor wrapper always holds a compositor object"),
        }
    }

    pub fn create_container_visual(&self) -> ContainerVisual {
        ContainerVisual::new_visual(CompositionKind::ContainerVisual)
    }

    pub fn create_sprite_visual(&self) -> SpriteVisual {
        SpriteVisual::new()
    }

    pub fn create_shape_visual(&self) -> ShapeVisual {
        ShapeVisual::new()
    }

    pub fn create_color_brush(&self) -> CompositionColorBrush {
        CompositionColorBrush::new()
    }

    pub fn create_color_brush_with_color(&self, color: u32) -> CompositionColorBrush {
        let brush = CompositionColorBrush::new();
        brush.set_color(color);
        brush
    }

    pub fn create_linear_gradient_brush(&self) -> CompositionLinearGradientBrush {
        CompositionLinearGradientBrush::new()
    }

    pub fn create_radial_gradient_brush(&self) -> CompositionRadialGradientBrush {
        CompositionRadialGradientBrush::new()
    }

    pub fn create_nine_grid_brush(&self) -> crate::composition_brush::CompositionNineGridBrush {
        crate::composition_brush::CompositionNineGridBrush::new()
    }

    pub fn create_view_box(&self) -> crate::shape_visual::CompositionViewBox {
        crate::shape_visual::CompositionViewBox::new()
    }

    pub fn create_sprite_shape(&self) -> CompositionSpriteShape {
        CompositionSpriteShape::new()
    }

    pub fn create_path_geometry(&self) -> CompositionPathGeometry {
        CompositionPathGeometry::new()
    }

    pub fn create_rectangle_geometry(&self) -> CompositionRectangleGeometry {
        CompositionRectangleGeometry::new()
    }

    pub fn create_ellipse_geometry(&self) -> CompositionEllipseGeometry {
        CompositionEllipseGeometry::new()
    }

    pub fn create_rounded_rectangle_geometry(&self) -> CompositionRoundedRectangleGeometry {
        CompositionRoundedRectangleGeometry::new()
    }

    pub fn create_inset_clip(&self) -> InsetClip {
        InsetClip::new()
    }

    pub fn create_rectangle_clip(&self) -> RectangleClip {
        RectangleClip::new()
    }

    pub fn create_geometric_clip(&self) -> CompositionGeometricClip {
        CompositionGeometricClip::new()
    }

    /// How many visuals `commit` has recorded (created a recording for) so far.
    pub fn recorded_visual_count(&self) -> u64 {
        self.with_data(|data| data.recorded_visual_count.get())
    }

    /// Resets the recorded-visual counter (tests measure re-records per commit).
    pub fn reset_recorded_visual_count(&self) {
        self.with_data(|data| data.recorded_visual_count.set(0));
    }

    fn bump_recorded_visual_count(&self) {
        self.with_data(|data| {
            data.recorded_visual_count
                .set(data.recorded_visual_count.get() + 1);
        });
    }

    /// Records every visual that is dirty (or never recorded), flattens the tree into a `Send`
    /// snapshot and reports the device-pixel damage. Both traversals are iterative so a
    /// 10,000-deep tree cannot overflow the stack (T-03-16).
    pub fn commit(
        &self,
        root: &Visual,
        factory: &dyn DrawingFactory,
        size_px: (u32, u32),
        scale: f32,
    ) -> FrameSnapshot {
        self.snapshot(root, factory, size_px, scale, false)
    }

    /// RenderTargetBitmap draws in the root's local coordinates. It must not consume
    /// damage or replace the window's last committed bounds with offscreen bounds.
    pub fn snapshot_subtree(
        &self,
        root: &Visual,
        factory: &dyn DrawingFactory,
        size_px: (u32, u32),
    ) -> FrameSnapshot {
        self.snapshot(root, factory, size_px, 1.0, true)
    }

    fn snapshot(
        &self,
        root: &Visual,
        factory: &dyn DrawingFactory,
        size_px: (u32, u32),
        scale: f32,
        offscreen: bool,
    ) -> FrameSnapshot {
        let mut items = Vec::new();
        let mut nodes: Vec<NodeInfo> = Vec::new();
        let mut stack = vec![FrameAction::Enter {
            object: root.object.clone(),
            parent: None,
            parent_world: IDENTITY_4X4,
            parent_clip: None,
            parent_suppressed: false,
        }];

        // Pass A: top-down. Compute world matrices and clips, record dirty visuals, emit items
        // and collect per-node damage bookkeeping.
        while let Some(action) = stack.pop() {
            match action {
                FrameAction::Pop | FrameAction::PopClip => items.push(SnapshotItem::Pop),
                FrameAction::Enter {
                    object,
                    parent,
                    parent_world,
                    parent_clip,
                    parent_suppressed,
                } => {
                    if !object.kind.is_visual() {
                        continue;
                    }
                    let state = read_visual_state(&object, offscreen && parent.is_none());
                    let node_index = nodes.len();
                    let world = mat_mul(&state.local, &parent_world);
                    let suppressed = parent_suppressed || state.suppressed;

                    let clip_world = state.clip.as_ref().and_then(|clip_object| {
                        let local = clip_local_bounds(clip_object, state.size, factory)?;
                        Some(transform_rect(&world, local).unwrap_or_default())
                    });
                    // The layout clip: a local rect in the visual's space, or in its parent's
                    // space when it is an ancestor clip (Panels).
                    let layout_clip = state.layout_clip;
                    let layout_clip_world = layout_clip.map(|clip| {
                        let matrix = if clip.is_ancestor_clip {
                            &parent_world
                        } else {
                            &world
                        };
                        transform_rect(matrix, clip.rect).unwrap_or_default()
                    });
                    let effective_clip = intersect_clips(
                        intersect_clips(parent_clip, clip_world),
                        layout_clip_world,
                    );
                    let clip_is_empty =
                        effective_clip.is_some_and(|rect| rect.width <= 0.0 || rect.height <= 0.0);
                    // A children-only clip (a rounded Border's inner corner clip) applies to this
                    // visual's children, not its own paint: narrow the clip inherited by children
                    // and emit an extra snapshot clip layer around them.
                    let children_clip_world = state.children_clip.as_ref().and_then(|clip_object| {
                        let local = clip_local_bounds(clip_object, state.size, factory)?;
                        Some(transform_rect(&world, local).unwrap_or_default())
                    });
                    let children_inherited_clip = match (effective_clip, children_clip_world) {
                        (Some(a), Some(b)) => Some(rect_intersect(a, b).unwrap_or_default()),
                        (Some(a), None) => Some(a),
                        (None, Some(b)) => Some(b),
                        (None, None) => None,
                    };

                    let (old_bounds, old_matrix, dirty_content, dirty_transform, first_commit) = {
                        let data = object.data.borrow();
                        let KindData::Visual(visual) = &*data else {
                            unreachable!("a visual object always carries visual data");
                        };
                        (
                            visual.last_bounds,
                            visual.last_matrix,
                            visual.dirty_content,
                            visual.dirty_transform,
                            !visual.has_committed,
                        )
                    };

                    let mut record_for_snapshot: Option<Arc<dyn RenderRecord>> = None;
                    if !suppressed {
                        let needs_record = !state.recorded || state.dirty_content;
                        record_for_snapshot = if needs_record {
                            self.record_own_content(&object, &state, factory)
                        } else {
                            state.cached_record
                        };
                        if !offscreen {
                            let mut data = object.data.borrow_mut();
                            let KindData::Visual(visual) = &mut *data else {
                                unreachable!("a visual object always carries visual data");
                            };
                            let old = if needs_record {
                                visual.recorded = true;
                                std::mem::replace(&mut visual.record, record_for_snapshot.clone())
                            } else {
                                None
                            };
                            visual.dirty_content = false;
                            visual.dirty_transform = false;
                            visual.has_committed = true;
                            drop(data);
                            drop(old);
                        }
                    }

                    let own_bounds = if suppressed || clip_is_empty {
                        None
                    } else {
                        record_for_snapshot.as_ref().and_then(|record| {
                            let world_bounds = transform_rect(&world, record.bounds())?;
                            match effective_clip {
                                Some(clip) => rect_intersect(world_bounds, clip),
                                None => Some(world_bounds),
                            }
                        })
                    };

                    if !suppressed {
                        // An ancestor layout clip applies above this visual's own transform, in
                        // parent coordinates (`ContainerVisual.ApplyPrePaintingClipping`).
                        if let Some(clip) = layout_clip.filter(|clip| clip.is_ancestor_clip) {
                            items.push(SnapshotItem::Push {
                                matrix: IDENTITY_4X4,
                                clip: Some(SnapshotClip::Rect(clip.rect)),
                                opacity: 1.0,
                            });
                            stack.push(FrameAction::PopClip);
                        }
                        let own_snapshot_clip = state
                            .clip
                            .as_ref()
                            .and_then(|clip| snapshot_clip(clip, state.size));
                        items.push(SnapshotItem::Push {
                            matrix: state.local,
                            clip: own_snapshot_clip,
                            opacity: state.opacity,
                        });
                        let mut pops = 1;
                        // A local layout clip applies in this visual's own coordinate space, to
                        // its own paint and its descendants.
                        if let Some(clip) = layout_clip.filter(|clip| !clip.is_ancestor_clip) {
                            items.push(SnapshotItem::Push {
                                matrix: IDENTITY_4X4,
                                clip: Some(SnapshotClip::Rect(clip.rect)),
                                opacity: 1.0,
                            });
                            pops += 1;
                        }
                        if let Some(record) = record_for_snapshot.clone() {
                            items.push(SnapshotItem::Record(record));
                        }
                        for _ in 0..pops {
                            stack.push(FrameAction::Pop);
                        }
                        if !state.children.is_empty()
                            && let Some(clip) = state
                                .children_clip
                                .as_ref()
                                .and_then(|clip_object| snapshot_clip(clip_object, state.size))
                        {
                            items.push(SnapshotItem::Push {
                                matrix: IDENTITY_4X4,
                                clip: Some(clip),
                                opacity: 1.0,
                            });
                            stack.push(FrameAction::PopClip);
                        }
                    }
                    for child in state.children.iter().rev() {
                        stack.push(FrameAction::Enter {
                            object: child.clone(),
                            parent: Some(node_index),
                            parent_world: world,
                            parent_clip: children_inherited_clip,
                            parent_suppressed: suppressed,
                        });
                    }
                    nodes.push(NodeInfo {
                        object,
                        parent,
                        suppressed,
                        world_matrix: world,
                        subtree_bounds: own_bounds,
                        dirty_content,
                        dirty_transform,
                        first_commit,
                        old_bounds,
                        old_matrix,
                    });
                }
            }
        }

        if offscreen {
            return FrameSnapshot { items, damage: Vec::new(), size_px, scale };
        }

        // Pass B: bottom-up. Union subtree bounds into parents and accumulate damage from the
        // old and new bounds of every changed (or newly visible) visual.
        let mut damage = DamageRegion::new();
        for i in (0..nodes.len()).rev() {
            let (
                parent,
                subtree_bounds,
                suppressed,
                old_bounds,
                changed,
                world_matrix,
                object,
            ) = {
                let node = &nodes[i];
                (
                    node.parent,
                    node.subtree_bounds,
                    node.suppressed,
                    node.old_bounds,
                    node.dirty_content
                        || node.dirty_transform
                        || node.first_commit
                        || node.old_matrix != Some(node.world_matrix),
                    node.world_matrix,
                    node.object.clone(),
                )
            };
            if suppressed {
                if let Some(old) = old_bounds {
                    damage.union_rect(old);
                }
                let mut data = object.data.borrow_mut();
                if let KindData::Visual(visual) = &mut *data {
                    visual.last_bounds = None;
                    visual.last_matrix = None;
                }
            } else {
                if changed {
                    if let Some(old) = old_bounds {
                        damage.union_rect(old);
                    }
                    if let Some(new) = subtree_bounds {
                        damage.union_rect(new);
                    }
                }
                let mut data = object.data.borrow_mut();
                if let KindData::Visual(visual) = &mut *data {
                    visual.last_bounds = subtree_bounds;
                    visual.last_matrix = Some(world_matrix);
                }
            }
            if let Some(parent_index) = parent
                && let Some(bounds) = subtree_bounds
            {
                let parent_node = &mut nodes[parent_index];
                parent_node.subtree_bounds = Some(match parent_node.subtree_bounds {
                    Some(acc) => rect_union(acc, bounds),
                    None => bounds,
                });
            }
        }

        let damage = finalize_damage(&mut damage, size_px, scale);
        FrameSnapshot {
            items,
            damage,
            size_px,
            scale,
        }
    }

    fn record_own_content(
        &self,
        object: &Strong<CompositionObject>,
        state: &VisualState,
        factory: &dyn DrawingFactory,
    ) -> Option<Arc<dyn RenderRecord>> {
        if let Some(content) = &state.content {
            return Some(content.clone());
        }
        match object.kind {
            CompositionKind::SpriteVisual => {
                let brush = state.brush.as_ref()?;
                self.record_sprite(brush, state.size, factory)
            }
            CompositionKind::ShapeVisual => self.record_shape_visual(state, factory),
            _ => None,
        }
    }

    fn record_sprite(
        &self,
        brush_object: &Strong<CompositionObject>,
        size: [f32; 2],
        factory: &dyn DrawingFactory,
    ) -> Option<Arc<dyn RenderRecord>> {
        let bounds = RectF {
            x: 0.0,
            y: 0.0,
            width: size[0].max(0.0),
            height: size[1].max(0.0),
        };
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return None;
        }
        if !brush_can_paint(brush_object) {
            return None;
        }
        let mut recorder = factory.create_recording(&bounds).ok()?;
        if !paint_brush_over_rect(brush_object, factory, recorder.as_mut(), bounds, 1.0) {
            return None;
        }
        self.bump_recorded_visual_count();
        Some(recorder.finish())
    }

    fn record_shape_visual(
        &self,
        state: &VisualState,
        factory: &dyn DrawingFactory,
    ) -> Option<Arc<dyn RenderRecord>> {
        // Uno ShapeVisual.Paint returns early when the visual has no area.
        if state.size[0] <= 0.0 || state.size[1] <= 0.0 || state.shapes.is_empty() {
            return None;
        }
        // `ShapeVisual.skia.cs`: a ViewBox scales the shapes by `Size / ViewBox.Size` and
        // translates by `-ViewBox.Offset` (translate applied to points before the scale). It
        // applies to the shapes only; child visuals are unaffected.
        let view_box = state
            .view_box
            .as_ref()
            .and_then(read_view_box)
            .filter(|(_, size)| size[0] > 0.0 && size[1] > 0.0);
        let view_box_map = |rect: RectF| -> RectF {
            let Some((offset, vb_size)) = view_box else {
                return rect;
            };
            let sx = state.size[0] / vb_size[0];
            let sy = state.size[1] / vb_size[1];
            RectF {
                x: (rect.x - offset[0]) * sx,
                y: (rect.y - offset[1]) * sy,
                width: rect.width * sx,
                height: rect.height * sy,
            }
        };
        let mut bounds: Option<RectF> = None;
        for shape in &state.shapes {
            if let Some(shape_bounds) = shape_bounds(shape, factory) {
                let mapped = view_box_map(shape_bounds);
                bounds = Some(match bounds {
                    Some(acc) => rect_union(acc, mapped),
                    None => mapped,
                });
            }
        }
        let bounds = bounds.unwrap_or(RectF {
            x: 0.0,
            y: 0.0,
            width: state.size[0],
            height: state.size[1],
        });
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return None;
        }
        let mut recorder = factory.create_recording(&bounds).ok()?;
        if let Some((offset, vb_size)) = view_box {
            recorder.scale(state.size[0] / vb_size[0], state.size[1] / vb_size[1]);
            recorder.translate(-offset[0], -offset[1]);
        }
        for shape in &state.shapes {
            paint_shape(shape, factory, recorder.as_mut());
        }
        self.bump_recorded_visual_count();
        Some(recorder.finish())
    }
}

enum FrameAction {
    Enter {
        object: Strong<CompositionObject>,
        parent: Option<usize>,
        parent_world: Matrix4x4,
        parent_clip: Option<RectF>,
        parent_suppressed: bool,
    },
    Pop,
    /// Closes the children-only clip layer opened after this visual's own content.
    PopClip,
}

struct NodeInfo {
    object: Strong<CompositionObject>,
    parent: Option<usize>,
    suppressed: bool,
    world_matrix: Matrix4x4,
    subtree_bounds: Option<RectF>,
    dirty_content: bool,
    dirty_transform: bool,
    first_commit: bool,
    old_bounds: Option<RectF>,
    old_matrix: Option<Matrix4x4>,
}

struct VisualState {
    suppressed: bool,
    local: Matrix4x4,
    opacity: f32,
    size: [f32; 2],
    children: Vec<Strong<CompositionObject>>,
    content: Option<Arc<dyn RenderRecord>>,
    cached_record: Option<Arc<dyn RenderRecord>>,
    brush: Option<Strong<CompositionObject>>,
    view_box: Option<Strong<CompositionObject>>,
    shapes: Vec<Strong<CompositionObject>>,
    clip: Option<Strong<CompositionObject>>,
    layout_clip: Option<crate::visual::LayoutClip>,
    children_clip: Option<Strong<CompositionObject>>,
    recorded: bool,
    dirty_content: bool,
}

fn read_visual_state(object: &Strong<CompositionObject>, capture_root: bool) -> VisualState {
    let data = object.data.borrow();
    let KindData::Visual(visual) = &*data else {
        unreachable!("a visual object always carries visual data");
    };
    VisualState {
        suppressed: !visual.is_visible || visual.opacity <= 0.0,
        local: if capture_root {
            crate::visual::visual_transform(visual)
        } else {
            local_matrix(visual)
        },
        opacity: visual.opacity,
        size: visual.size,
        children: visual.children.clone(),
        content: visual.content.clone(),
        cached_record: visual.record.clone(),
        brush: visual.brush.clone(),
        view_box: visual.view_box.clone(),
        shapes: visual.shapes.clone(),
        clip: visual.clip.clone(),
        layout_clip: if capture_root { None } else { visual.layout_clip },
        children_clip: visual.children_clip.clone(),
        recorded: visual.recorded,
        dirty_content: visual.dirty_content,
    }
}

/// Reads a `CompositionViewBox`'s `(offset, size)`.
fn read_view_box(object: &Strong<CompositionObject>) -> Option<([f32; 2], [f32; 2])> {
    let data = object.data.borrow();
    match &*data {
        KindData::ViewBox(view_box) => Some((view_box.offset, view_box.size)),
        _ => None,
    }
}

fn intersect_clips(a: Option<RectF>, b: Option<RectF>) -> Option<RectF> {
    match (a, b) {
        (Some(a), Some(b)) => Some(rect_intersect(a, b).unwrap_or_default()),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

/// Converts the DIP damage region into clamped device-pixel rects.
fn finalize_damage(region: &mut DamageRegion, size_px: (u32, u32), scale: f32) -> Vec<RectF> {
    let scale = if scale > 0.0 && scale.is_finite() {
        scale
    } else {
        1.0
    };
    let Some(rects) = region.detach(scale) else {
        return Vec::new();
    };
    let frame = RectF {
        x: 0.0,
        y: 0.0,
        width: size_px.0 as f32,
        height: size_px.1 as f32,
    };
    let mut out = Vec::new();
    for rect in rects {
        let left = (rect.x * scale).round();
        let top = (rect.y * scale).round();
        let right = ((rect.x + rect.width) * scale).round();
        let bottom = ((rect.y + rect.height) * scale).round();
        let device = RectF {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        };
        if let Some(clamped) = rect_intersect(device, frame) {
            out.push(clamped);
        }
    }
    out
}

/// Public helper for plan 03-08/03-12 callers: an empty brush that paints nothing.
pub fn create_base_brush() -> CompositionBrush {
    CompositionBrush::from_object(CompositionObject::new(
        CompositionKind::CompositionBrush,
        KindData::Brush(BrushData::Base),
    ))
}

/// Exposed so callers can name the gradient base type without going through a submodule path.
pub type GradientBrush = CompositionGradientBrush;

/// Exposed so callers can name the clip base type without going through a submodule path.
pub type Clip = CompositionClip;

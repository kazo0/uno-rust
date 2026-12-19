//! `ContainerVisual`: a visual that owns an ordered `VisualCollection` of children.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/ContainerVisual.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/ContainerVisual.skia.cs
//! Implements: Microsoft.UI.Composition.ContainerVisual
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ContainerVisual.cs

use std::ops::Deref;

use uno_base::Strong;

use uno_gfx::RectF;

use crate::composition_object::{CompositionKind, CompositionObject};
use crate::visual::{Visual, VisualData, local_matrix};
use crate::visual_collection::VisualCollection;

/// A container visual; `SpriteVisual` and `ShapeVisual` derive from it.
#[derive(Clone)]
pub struct ContainerVisual {
    pub(crate) visual: Visual,
}

impl ContainerVisual {
    pub(crate) fn new_visual(kind: CompositionKind) -> Self {
        Self {
            visual: Visual::new_visual(kind),
        }
    }

    /// Wraps an existing composition object when it is a container visual.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        object.kind().is_container().then(|| Self {
            visual: Visual::from_object(object.clone()),
        })
    }

    pub fn as_visual(&self) -> &Visual {
        &self.visual
    }

    pub fn children(&self) -> VisualCollection {
        VisualCollection {
            owner: self.visual.object.clone(),
        }
    }

    /// Uno's `IsChildrenRenderOrderDirty`: set by a child insertion/removal, cleared when the
    /// render order is read.
    pub fn is_children_render_order_dirty(&self) -> bool {
        self.visual.with_data(|v| v.children_order_dirty)
    }

    /// Children in render order (bottom to top) and clears the dirty flag. No ZIndex exists on the
    /// public surface yet, so this is the collection order (Uno's default render order).
    pub fn children_in_render_order(&self) -> Vec<Visual> {
        self.visual.with_data_mut(|v| {
            v.children_order_dirty = false;
            v.children
                .iter()
                .map(|child| Visual::from_object(child.clone()))
                .collect()
        })
    }

    /// Uno `ContainerVisual.GetArrangeClipPathInElementCoordinateSpace`: the layout clip mapped
    /// into this visual's coordinate space. `None` when there is no layout clip, or when an
    /// ancestor clip cannot be mapped by a 2D affine transform (a projective or collapsing
    /// transform narrows nothing, `ContainerVisual.skia.cs` `GetChildToParentTransform`).
    pub fn get_arrange_clip_path_in_element_coordinate_space(&self) -> Option<RectF> {
        let clip = self.visual.layout_clip()?;
        if !clip.is_ancestor_clip {
            return Some(clip.rect);
        }
        let inverse = self.visual.with_data(child_to_parent_inverse)?;
        let rect = clip.rect;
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
            let tx = x * inverse[0] + y * inverse[2] + inverse[4];
            let ty = x * inverse[1] + y * inverse[3] + inverse[5];
            if !tx.is_finite() || !ty.is_finite() {
                return None;
            }
            min_x = min_x.min(tx);
            min_y = min_y.min(ty);
            max_x = max_x.max(tx);
            max_y = max_y.max(ty);
        }
        Some(RectF {
            x: min_x,
            y: min_y,
            width: (max_x - min_x).max(0.0),
            height: (max_y - min_y).max(0.0),
        })
    }

    /// The parent visual, if this visual is attached to one.
    pub fn parent(&self) -> Option<ContainerVisual> {
        let parent = self.visual.with_data(|v| v.parent.clone())?;
        let strong = parent.upgrade()?;
        if !strong.kind().is_container() {
            return None;
        }
        let object: Strong<CompositionObject> = strong;
        Some(ContainerVisual {
            visual: Visual::from_object(object),
        })
    }
}

/// The parent-to-local 2D affine inverse of a visual's own transform (`GetChildToParentTransform`
/// fallback): `None` when the local matrix is projective or collapses the plane onto a line.
fn child_to_parent_inverse(v: &VisualData) -> Option<[f32; 6]> {
    let m = local_matrix(v);
    if m[2] != 0.0
        || m[3] != 0.0
        || m[6] != 0.0
        || m[7] != 0.0
        || m[8] != 0.0
        || m[9] != 0.0
        || m[11] != 0.0
        || m[14] != 0.0
        || m[15] != 1.0
    {
        return None;
    }
    let (a, b, c, d, e, f) = (m[0], m[1], m[4], m[5], m[12], m[13]);
    let det = a * d - b * c;
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let ia = d / det;
    let ib = -b / det;
    let ic = -c / det;
    let id = a / det;
    let ie = -(e * ia + f * ic);
    let if_ = -(e * ib + f * id);
    Some([ia, ib, ic, id, ie, if_])
}

impl Deref for ContainerVisual {
    type Target = Visual;

    fn deref(&self) -> &Visual {
        &self.visual
    }
}

//! `ContainerVisual`: a visual that owns an ordered `VisualCollection` of children.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/ContainerVisual.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/ContainerVisual.skia.cs
//! Implements: Microsoft.UI.Composition.ContainerVisual
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ContainerVisual.cs

use std::ops::Deref;

use uno_base::Strong;

use crate::composition_object::{CompositionKind, CompositionObject};
use crate::visual::Visual;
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

impl Deref for ContainerVisual {
    type Target = Visual;

    fn deref(&self) -> &Visual {
        &self.visual
    }
}

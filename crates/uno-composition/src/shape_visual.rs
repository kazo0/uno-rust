//! `ShapeVisual`: a container visual that paints a collection of `CompositionShape`s.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/ShapeVisual.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/ShapeVisual.skia.cs
//! Implements: Microsoft.UI.Composition.ShapeVisual
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ShapeVisual.cs

use std::ops::Deref;

use uno_base::Strong;

use crate::composition_object::{CompositionKind, CompositionObject, KindData};
use crate::composition_shape::CompositionSpriteShape;
use crate::container_visual::ContainerVisual;
use crate::visual::Visual;

/// Handle onto a `ShapeVisual`'s shape list.
#[derive(Clone)]
pub struct ShapeCollection {
    pub(crate) owner: Strong<CompositionObject>,
}

impl ShapeCollection {
    fn with_owner<R>(&self, f: impl FnOnce(&crate::visual::VisualData) -> R) -> R {
        let data = self.owner.data.borrow();
        match &*data {
            KindData::Visual(visual) => f(visual),
            _ => unreachable!("a ShapeCollection always belongs to a visual"),
        }
    }

    fn with_owner_mut<R>(&self, f: impl FnOnce(&mut crate::visual::VisualData) -> R) -> R {
        let mut data = self.owner.data.borrow_mut();
        match &mut *data {
            KindData::Visual(visual) => f(visual),
            _ => unreachable!("a ShapeCollection always belongs to a visual"),
        }
    }

    pub fn count(&self) -> usize {
        self.with_owner(|v| v.shapes.len())
    }

    pub fn at(&self, index: usize) -> Option<CompositionSpriteShape> {
        self.with_owner(|v| {
            v.shapes.get(index).map(|object| {
                let shape = crate::composition_shape::CompositionShape {
                    object: object.clone(),
                };
                CompositionSpriteShape { shape }
            })
        })
    }

    pub fn add(&self, shape: &CompositionSpriteShape) {
        let already = self.with_owner(|v| {
            v.shapes
                .iter()
                .any(|existing| existing.ptr_eq(&shape.shape.object))
        });
        if already {
            return;
        }
        self.with_owner_mut(|v| {
            v.shapes.push(shape.shape.object.clone());
            v.dirty_content = true;
            v.dirty_transform = true;
        });
        // uno CompositionShapeCollection.Add: `item.AddContext(collection)`, so shape changes
        // (and, transitively, its geometry and brushes) mark this visual dirty.
        shape.shape.object.add_dependent(&self.owner);
    }

    pub fn remove(&self, shape: &CompositionSpriteShape) -> bool {
        let removed = self.with_owner_mut(|v| {
            if let Some(index) = v
                .shapes
                .iter()
                .position(|existing| existing.ptr_eq(&shape.shape.object))
            {
                let strong = v.shapes.remove(index);
                v.dirty_content = true;
                v.dirty_transform = true;
                Some(strong)
            } else {
                None
            }
        });
        let Some(removed) = removed else {
            return false;
        };
        // uno CompositionShapeCollection.Remove: `item.RemoveContext(collection)`.
        removed.remove_dependent(&self.owner);
        true
    }

    pub fn clear(&self) {
        let removed = self.with_owner_mut(|v| {
            if v.shapes.is_empty() {
                return Vec::new();
            }
            v.dirty_content = true;
            v.dirty_transform = true;
            std::mem::take(&mut v.shapes)
        });
        for shape in &removed {
            shape.remove_dependent(&self.owner);
        }
    }
}

/// `CompositionViewBox` state: the source rect (`Offset`, `Size`) that a `ShapeVisual` maps onto
/// its own size when painting its shapes (`ShapeVisual.skia.cs`).
pub(crate) struct ViewBoxData {
    pub(crate) offset: [f32; 2],
    pub(crate) size: [f32; 2],
}

/// A `CompositionViewBox`: the source rectangle a `ShapeVisual`'s shapes are mapped from
/// (`Microsoft.UI.Composition.CompositionViewBox`; Uno `ShapeVisual.ViewBox`).
#[derive(Clone)]
pub struct CompositionViewBox {
    pub(crate) object: Strong<CompositionObject>,
}

impl CompositionViewBox {
    pub(crate) fn new() -> Self {
        Self {
            object: CompositionObject::new(
                CompositionKind::CompositionViewBox,
                KindData::ViewBox(ViewBoxData {
                    offset: [0.0, 0.0],
                    size: [0.0, 0.0],
                }),
            ),
        }
    }

    /// Wraps an existing composition object when it is a `CompositionViewBox`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionViewBox).then(|| Self {
            object: object.clone(),
        })
    }

    /// The underlying composition object.
    pub fn composition_object(&self) -> Strong<CompositionObject> {
        self.object.clone()
    }

    fn with_data<R>(&self, f: impl FnOnce(&ViewBoxData) -> R) -> R {
        let data = self.object.data.borrow();
        match &*data {
            KindData::ViewBox(view_box) => f(view_box),
            _ => unreachable!("a CompositionViewBox always holds view-box data"),
        }
    }

    fn with_data_mut<R>(&self, f: impl FnOnce(&mut ViewBoxData) -> R) -> R {
        let mut data = self.object.data.borrow_mut();
        match &mut *data {
            KindData::ViewBox(view_box) => f(view_box),
            _ => unreachable!("a CompositionViewBox always holds view-box data"),
        }
    }

    pub fn offset(&self) -> [f32; 2] {
        self.with_data(|v| v.offset)
    }

    pub fn set_offset(&self, x: f32, y: f32) {
        self.with_data_mut(|v| v.offset = [x, y]);
    }

    pub fn size(&self) -> [f32; 2] {
        self.with_data(|v| v.size)
    }

    pub fn set_size(&self, width: f32, height: f32) {
        self.with_data_mut(|v| v.size = [width, height]);
    }
}

/// A shape-painting container visual.
#[derive(Clone)]
pub struct ShapeVisual {
    pub(crate) container: ContainerVisual,
}

impl ShapeVisual {
    pub(crate) fn new() -> Self {
        Self {
            container: ContainerVisual::new_visual(CompositionKind::ShapeVisual),
        }
    }

    /// Wraps an existing composition object when it is a `ShapeVisual`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::ShapeVisual).then(|| Self {
            container: ContainerVisual {
                visual: Visual::from_object(object.clone()),
            },
        })
    }

    pub fn as_container(&self) -> &ContainerVisual {
        &self.container
    }

    pub fn as_visual(&self) -> &Visual {
        self.container.as_visual()
    }

    pub fn shapes(&self) -> ShapeCollection {
        ShapeCollection {
            owner: self.container.visual.object.clone(),
        }
    }

    /// The visual's `ViewBox`, which scales and offsets its shapes (not its child visuals).
    pub fn view_box(&self) -> Option<CompositionViewBox> {
        self.container.visual.with_data(|v| {
            v.view_box
                .as_ref()
                .map(|object| CompositionViewBox { object: object.clone() })
        })
    }

    /// Sets (or clears) the visual's `ViewBox`; a change repaints the shapes.
    pub fn set_view_box(&self, view_box: Option<&CompositionViewBox>) {
        let new_object = view_box.map(|v| v.object.clone());
        let old = self.container.visual.with_data_mut(|v| {
            if v.view_box.as_ref().is_some_and(|existing| {
                new_object.as_ref().is_some_and(|new| existing.ptr_eq(new))
            }) || (v.view_box.is_none() && new_object.is_none())
            {
                return None;
            }
            v.dirty_content = true;
            let old = std::mem::replace(&mut v.view_box, new_object.clone());
            Some(old)
        });
        CompositionObject::release_dependent(old.flatten(), None, &self.container.visual.object);
        if let Some(view_box) = view_box {
            view_box.object.add_dependent(&self.container.visual.object);
        }
    }
}

impl Deref for ShapeVisual {
    type Target = ContainerVisual;

    fn deref(&self) -> &ContainerVisual {
        &self.container
    }
}

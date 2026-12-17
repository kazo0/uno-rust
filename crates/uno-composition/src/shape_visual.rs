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
}

impl Deref for ShapeVisual {
    type Target = ContainerVisual;

    fn deref(&self) -> &ContainerVisual {
        &self.container
    }
}

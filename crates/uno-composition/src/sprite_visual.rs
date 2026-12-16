//! `SpriteVisual`: a `ContainerVisual` that paints a `CompositionBrush` over its size.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/SpriteVisual.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/SpriteVisual.skia.cs

use std::ops::Deref;

use crate::composition_brush::CompositionBrush;
use crate::composition_object::CompositionKind;
use crate::container_visual::ContainerVisual;
use crate::visual::Visual;

/// A brush-painting visual.
#[derive(Clone)]
pub struct SpriteVisual {
    pub(crate) container: ContainerVisual,
}

impl SpriteVisual {
    pub(crate) fn new() -> Self {
        Self {
            container: ContainerVisual::new_visual(CompositionKind::SpriteVisual),
        }
    }

    pub fn as_container(&self) -> &ContainerVisual {
        &self.container
    }

    pub fn as_visual(&self) -> &Visual {
        self.container.as_visual()
    }

    pub fn brush(&self) -> Option<CompositionBrush> {
        self.container.visual.with_data(|v| {
            v.brush
                .as_ref()
                .map(|brush| CompositionBrush::from_object(brush.clone()))
        })
    }

    pub fn set_brush(&self, brush: Option<&CompositionBrush>) {
        let new_object = brush.map(|b| b.object.clone());
        let (changed, old_brush) = self.container.visual.with_data_mut(|v| {
            let same = match (&v.brush, &new_object) {
                (None, None) => true,
                (Some(existing), Some(new)) => existing.ptr_eq(new),
                _ => false,
            };
            if same {
                return (false, None);
            }
            v.dirty_content = true;
            let old = std::mem::replace(&mut v.brush, new_object.clone());
            (true, Some(old))
        });
        // Drop the replaced brush outside the visual borrow.
        drop(old_brush);
        if changed {
            if let Some(new) = brush {
                self.container.visual.object.add_dependent(&new.object);
            }
        }
    }
}

impl Deref for SpriteVisual {
    type Target = ContainerVisual;

    fn deref(&self) -> &ContainerVisual {
        &self.container
    }
}

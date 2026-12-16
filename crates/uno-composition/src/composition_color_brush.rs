//! `CompositionColorBrush`: a brush that fills its bounds with one `#AARRGGBB` colour.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionColorBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionColorBrush.skia.cs
//! Implements: Microsoft.UI.Composition.CompositionColorBrush

use std::ops::Deref;

use uno_base::Strong;

use crate::composition_brush::{BrushData, CompositionBrush};
use crate::composition_object::{CompositionKind, CompositionObject, KindData};

pub(crate) struct ColorBrushData {
    pub(crate) color: u32,
}

/// A solid colour brush.
#[derive(Clone)]
pub struct CompositionColorBrush {
    pub(crate) brush: CompositionBrush,
}

impl CompositionColorBrush {
    pub(crate) fn new() -> Self {
        Self {
            brush: CompositionBrush::from_object(CompositionObject::new(
                CompositionKind::CompositionColorBrush,
                KindData::Brush(BrushData::Color(ColorBrushData { color: 0 })),
            )),
        }
    }

    /// Wraps an existing composition object when it is a `CompositionColorBrush`.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionColorBrush).then(|| Self {
            brush: CompositionBrush::from_object(object.clone()),
        })
    }

    pub fn as_brush(&self) -> CompositionBrush {
        self.brush.clone()
    }

    pub fn color(&self) -> u32 {
        self.brush.with_data(|data| match data {
            BrushData::Color(color) => color.color,
            _ => unreachable!("a CompositionColorBrush holds colour brush data"),
        })
    }

    pub fn set_color(&self, color: u32) {
        let changed = {
            let mut data = self.brush.object.data.borrow_mut();
            match &mut *data {
                KindData::Brush(BrushData::Color(brush)) => {
                    if brush.color != color {
                        brush.color = color;
                        true
                    } else {
                        false
                    }
                }
                _ => unreachable!("a CompositionColorBrush holds colour brush data"),
            }
        };
        if changed {
            self.brush.object.notify_dependents();
        }
    }
}

impl Deref for CompositionColorBrush {
    type Target = CompositionBrush;

    fn deref(&self) -> &CompositionBrush {
        &self.brush
    }
}

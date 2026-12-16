//! `CompositionBrush`: the base type of every composition brush.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionBrush.skia.cs

use std::ops::Deref;

use uno_base::Strong;

use crate::composition_object::{CompositionKind, CompositionObject, KindData};

/// Per-kind brush state.
pub(crate) enum BrushData {
    /// Plain `CompositionBrush` paints nothing (Uno's `TryPaint` returns false).
    Base,
    Color(crate::composition_color_brush::ColorBrushData),
}

impl BrushData {
    pub(crate) fn drain_owned(&mut self, _out: &mut Vec<Strong<CompositionObject>>) {}
}

/// A composition brush. A newtype over the shared lean composition object (D-22).
#[derive(Clone)]
pub struct CompositionBrush {
    pub(crate) object: Strong<CompositionObject>,
}

impl CompositionBrush {
    pub(crate) fn from_object(object: Strong<CompositionObject>) -> Self {
        Self { object }
    }

    pub(crate) fn kind(&self) -> CompositionKind {
        self.object.kind
    }

    pub(crate) fn with_data<R>(&self, f: impl FnOnce(&BrushData) -> R) -> R {
        let data = self.object.data.borrow();
        match &*data {
            KindData::Brush(brush) => f(brush),
            _ => unreachable!("a CompositionBrush wrapper always holds a brush object"),
        }
    }

    pub fn as_object(&self) -> &CompositionObject {
        &self.object
    }
}

impl Deref for CompositionBrush {
    type Target = CompositionObject;

    fn deref(&self) -> &CompositionObject {
        &self.object
    }
}

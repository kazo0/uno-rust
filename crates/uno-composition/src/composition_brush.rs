//! `CompositionBrush`: the base type of every composition brush, plus the shared paint helpers
//! (`TryPaint` / `CanPaint` from Uno's Skia partial).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionBrush.cs
//!   uno@2644c82a6f src/Uno.UI.Composition/Composition/CompositionBrush.skia.cs
//! Implements: Microsoft.UI.Composition.CompositionBrush

use std::ops::Deref;

use uno_base::Strong;
use uno_gfx::{DrawingFactory, DrawingSession, RectF};

use crate::composition_gradient_brush::{build_gradient_shader, GradientBrushData};
use crate::composition_object::{CompositionKind, CompositionObject, KindData};

/// Per-kind brush state.
pub(crate) enum BrushData {
    /// Plain `CompositionBrush` paints nothing (Uno's `TryPaint` returns false).
    Base,
    Color(crate::composition_color_brush::ColorBrushData),
    Gradient(GradientBrushData),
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

    /// Wraps an existing composition object when it is a brush; `None` for any other kind.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        matches!(
            object.kind(),
            CompositionKind::CompositionBrush
                | CompositionKind::CompositionColorBrush
                | CompositionKind::CompositionLinearGradientBrush
                | CompositionKind::CompositionRadialGradientBrush
        )
        .then(|| Self {
            object: object.clone(),
        })
    }

    /// The underlying composition object (the C ABI handle table owns one strong reference).
    pub fn composition_object(&self) -> Strong<CompositionObject> {
        self.object.clone()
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

    /// The solid colour of a `CompositionColorBrush`, or `None` for any other brush kind.
    pub fn solid_color(&self) -> Option<u32> {
        color_brush_color(&self.object)
    }

    /// The gradient shader a linear or radial gradient brush paints over `bounds` with `opacity`
    /// folded into its stops (Uno `CompositionGradientBrush.TryBuildShader`); `None` for other
    /// kinds or an empty stop list. Used by XAML brushes that wrap a composition brush
    /// (`XamlCompositionBrushBase.CompositionBrush`).
    pub fn build_shader(
        &self,
        factory: &dyn DrawingFactory,
        bounds: RectF,
        opacity: f32,
    ) -> Option<std::sync::Arc<dyn uno_gfx::Shader>> {
        build_gradient_shader(&self.object, factory, bounds, opacity)
    }
}

impl Deref for CompositionBrush {
    type Target = CompositionObject;

    fn deref(&self) -> &CompositionObject {
        &self.object
    }
}

/// The colour of a `CompositionColorBrush`, or `None` for any other brush kind.
pub(crate) fn color_brush_color(brush_object: &Strong<CompositionObject>) -> Option<u32> {
    if brush_object.kind != CompositionKind::CompositionColorBrush {
        return None;
    }
    let data = brush_object.data.borrow();
    match &*data {
        KindData::Brush(BrushData::Color(color)) => Some(color.color),
        _ => None,
    }
}

/// Uno's `CompositionBrush.CanPaint`.
pub(crate) fn brush_can_paint(brush_object: &Strong<CompositionObject>) -> bool {
    match brush_object.kind {
        CompositionKind::CompositionColorBrush => {
            color_brush_color(brush_object).is_some_and(|color| (color >> 24) != 0)
        }
        CompositionKind::CompositionLinearGradientBrush
        | CompositionKind::CompositionRadialGradientBrush => {
            let data = brush_object.data.borrow();
            match &*data {
                KindData::Brush(BrushData::Gradient(gradient)) => !gradient.color_stops.is_empty(),
                _ => false,
            }
        }
        _ => false,
    }
}

/// Paints `brush_object` over `bounds` in `session` (Uno `CompositionBrush.TryPaint`). Returns
/// true when something was drawn. `opacity` is baked into solid colours and gradient stops; the
/// snapshot layer handles visual opacity, so callers recording content pass 1.0.
pub(crate) fn paint_brush_over_rect(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
    bounds: RectF,
    opacity: f32,
) -> bool {
    match brush_object.kind {
        CompositionKind::CompositionColorBrush => {
            let Some(color) = color_brush_color(brush_object) else {
                return false;
            };
            if (color >> 24) == 0 {
                return false;
            }
            let color = if opacity >= 1.0 {
                color
            } else {
                let alpha = ((color >> 24) as f32 * opacity.clamp(0.0, 1.0)) as u32;
                (alpha << 24) | (color & 0x00FF_FFFF)
            };
            session.draw_rect_color(&bounds, color);
            true
        }
        CompositionKind::CompositionLinearGradientBrush
        | CompositionKind::CompositionRadialGradientBrush => {
            let Some(shader) = build_gradient_shader(brush_object, factory, bounds, opacity) else {
                return false;
            };
            session.draw_rect_shader(&bounds, shader.as_ref());
            true
        }
        _ => false,
    }
}

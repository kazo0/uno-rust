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

/// `CompositionNineGridBrush` state: a source brush drawn in nine slices around the insets.
pub(crate) struct NineGridBrushData {
    pub(crate) source: Option<Strong<CompositionObject>>,
    pub(crate) left_inset: f32,
    pub(crate) top_inset: f32,
    pub(crate) right_inset: f32,
    pub(crate) bottom_inset: f32,
    pub(crate) left_inset_scale: f32,
    pub(crate) top_inset_scale: f32,
    pub(crate) right_inset_scale: f32,
    pub(crate) bottom_inset_scale: f32,
    pub(crate) is_center_hollow: bool,
}

impl NineGridBrushData {
    fn new() -> Self {
        Self {
            source: None,
            left_inset: 0.0,
            top_inset: 0.0,
            right_inset: 0.0,
            bottom_inset: 0.0,
            left_inset_scale: 1.0,
            top_inset_scale: 1.0,
            right_inset_scale: 1.0,
            bottom_inset_scale: 1.0,
            is_center_hollow: false,
        }
    }
}

/// Per-kind brush state.
pub(crate) enum BrushData {
    /// Plain `CompositionBrush` paints nothing (Uno's `TryPaint` returns false).
    Base,
    Color(crate::composition_color_brush::ColorBrushData),
    Gradient(GradientBrushData),
    NineGrid(NineGridBrushData),
    AcrylicMaterial(crate::acrylic_material_brush::AcrylicMaterialData),
}

impl BrushData {
    pub(crate) fn drain_owned(&mut self, out: &mut Vec<Strong<CompositionObject>>) {
        if let BrushData::NineGrid(nine_grid) = self
            && let Some(source) = nine_grid.source.take()
        {
            out.push(source);
        }
    }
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
                | CompositionKind::CompositionNineGridBrush
                | CompositionKind::AcrylicMaterialBrush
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

    pub(crate) fn with_data_mut<R>(&self, f: impl FnOnce(&mut BrushData) -> R) -> R {
        let mut data = self.object.data.borrow_mut();
        match &mut *data {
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
        CompositionKind::CompositionNineGridBrush => {
            let source = {
                let data = brush_object.data.borrow();
                match &*data {
                    KindData::Brush(BrushData::NineGrid(nine_grid)) => nine_grid.source.clone(),
                    _ => None,
                }
            };
            source.is_some_and(|source| brush_can_paint(&source))
        }
        CompositionKind::AcrylicMaterialBrush => true,
        _ => false,
    }
}

/// Paints `brush_object` over `bounds` in `session` (Uno `CompositionBrush.TryPaint`). Returns
/// true when something was drawn. `opacity` is baked into solid colours and gradient stops; the
/// snapshot layer handles visual opacity, so callers recording content pass 1.0.
pub fn paint_brush_over_rect(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
    bounds: RectF,
    opacity: f32,
) -> bool {
    paint_brush_over_rect_depth(brush_object, factory, session, bounds, opacity, 0)
}

fn paint_brush_over_rect_depth(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
    bounds: RectF,
    opacity: f32,
    depth: u32,
) -> bool {
    if depth > 8 {
        return false;
    }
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
        CompositionKind::CompositionNineGridBrush => {
            paint_nine_grid(brush_object, factory, session, bounds, opacity, depth)
        }
        CompositionKind::AcrylicMaterialBrush => crate::acrylic_material_brush::paint_acrylic(
            brush_object,
            factory,
            session,
            bounds,
            opacity,
        ),
        _ => false,
    }
}

/// `CompositionNineGridBrush.TryPaint` (`CompositionNineGridBrush.skia.cs`): the source brush is
/// drawn nine-sliced around the insets; a source brush with no intrinsic size (`SourceBounds =
/// bounds`) maps each slice 1:1 onto the destination bounds, so painting the source clipped to
/// each non-empty slice is exact. `IsCenterHollow` skips the centre slice.
fn paint_nine_grid(
    brush_object: &Strong<CompositionObject>,
    factory: &dyn DrawingFactory,
    session: &mut dyn DrawingSession,
    bounds: RectF,
    opacity: f32,
    depth: u32,
) -> bool {
    let (source, left, top, right, bottom, center_hollow) = {
        let data = brush_object.data.borrow();
        let KindData::Brush(BrushData::NineGrid(nine_grid)) = &*data else {
            return false;
        };
        (
            nine_grid.source.clone(),
            nine_grid.left_inset * nine_grid.left_inset_scale,
            nine_grid.top_inset * nine_grid.top_inset_scale,
            nine_grid.right_inset * nine_grid.right_inset_scale,
            nine_grid.bottom_inset * nine_grid.bottom_inset_scale,
            nine_grid.is_center_hollow,
        )
    };
    let Some(source) = source else {
        return true;
    };
    if !brush_can_paint(&source) {
        return true;
    }
    let w = bounds.width.max(0.0);
    let h = bounds.height.max(0.0);
    let left = left.clamp(0.0, w);
    let right = right.clamp(0.0, (w - left).max(0.0));
    let top = top.clamp(0.0, h);
    let bottom = bottom.clamp(0.0, (h - top).max(0.0));
    let xs = [0.0, left, w - right, w];
    let ys = [0.0, top, h - bottom, h];
    for (row, y_pair) in ys.windows(2).enumerate() {
        for (col, x_pair) in xs.windows(2).enumerate() {
            if row == 1 && col == 1 && center_hollow {
                continue;
            }
            let slice_w = x_pair[1] - x_pair[0];
            let slice_h = y_pair[1] - y_pair[0];
            if slice_w <= 0.0 || slice_h <= 0.0 {
                continue;
            }
            let slice = RectF {
                x: bounds.x + x_pair[0],
                y: bounds.y + y_pair[0],
                width: slice_w,
                height: slice_h,
            };
            session.save();
            session.clip_rect(&slice, uno_gfx::ClipOp::Intersect);
            paint_brush_over_rect_depth(&source, factory, session, bounds, opacity, depth + 1);
            session.restore();
        }
    }
    true
}

/// `CompositionNineGridBrush`: a brush that draws a source brush nine-sliced around its insets
/// (`Microsoft.UI.Composition.CompositionNineGridBrush`).
#[derive(Clone)]
pub struct CompositionNineGridBrush {
    pub(crate) brush: CompositionBrush,
}

impl CompositionNineGridBrush {
    pub(crate) fn new() -> Self {
        Self {
            brush: CompositionBrush::from_object(CompositionObject::new(
                CompositionKind::CompositionNineGridBrush,
                KindData::Brush(BrushData::NineGrid(NineGridBrushData::new())),
            )),
        }
    }

    /// Wraps an existing composition object when it is a nine-grid brush.
    pub fn try_from_object(object: &Strong<CompositionObject>) -> Option<Self> {
        (object.kind() == CompositionKind::CompositionNineGridBrush).then(|| Self {
            brush: CompositionBrush::from_object(object.clone()),
        })
    }

    pub fn as_brush(&self) -> CompositionBrush {
        self.brush.clone()
    }

    fn with_nine_grid<R>(&self, f: impl FnOnce(&NineGridBrushData) -> R) -> R {
        self.brush.with_data(|data| match data {
            BrushData::NineGrid(nine_grid) => f(nine_grid),
            _ => unreachable!("a CompositionNineGridBrush holds nine-grid brush data"),
        })
    }

    fn with_nine_grid_mut<R>(&self, f: impl FnOnce(&mut NineGridBrushData) -> R) -> R {
        self.brush.with_data_mut(|data| match data {
            BrushData::NineGrid(nine_grid) => f(nine_grid),
            _ => unreachable!("a CompositionNineGridBrush holds nine-grid brush data"),
        })
    }

    pub fn source(&self) -> Option<CompositionBrush> {
        self.with_nine_grid(|nine_grid| {
            nine_grid
                .source
                .as_ref()
                .map(|source| CompositionBrush::from_object(source.clone()))
        })
    }

    pub fn set_source(&self, source: Option<&CompositionBrush>) {
        let old = self.with_nine_grid_mut(|nine_grid| {
            std::mem::replace(
                &mut nine_grid.source,
                source.map(|source| source.object.clone()),
            )
        });
        drop(old);
        self.brush.notify_dependents();
    }

    pub fn is_center_hollow(&self) -> bool {
        self.with_nine_grid(|nine_grid| nine_grid.is_center_hollow)
    }

    pub fn set_is_center_hollow(&self, value: bool) {
        self.with_nine_grid_mut(|nine_grid| nine_grid.is_center_hollow = value);
        self.brush.notify_dependents();
    }

    pub fn left_inset(&self) -> f32 {
        self.with_nine_grid(|nine_grid| nine_grid.left_inset)
    }

    pub fn top_inset(&self) -> f32 {
        self.with_nine_grid(|nine_grid| nine_grid.top_inset)
    }

    pub fn right_inset(&self) -> f32 {
        self.with_nine_grid(|nine_grid| nine_grid.right_inset)
    }

    pub fn bottom_inset(&self) -> f32 {
        self.with_nine_grid(|nine_grid| nine_grid.bottom_inset)
    }

    /// `SetInsets(float)`: the same inset on every side.
    pub fn set_insets(&self, inset: f32) {
        self.set_insets_sides(inset, inset, inset, inset);
    }

    /// `SetInsets(left, top, right, bottom)`.
    pub fn set_insets_sides(&self, left: f32, top: f32, right: f32, bottom: f32) {
        self.with_nine_grid_mut(|nine_grid| {
            nine_grid.left_inset = left;
            nine_grid.top_inset = top;
            nine_grid.right_inset = right;
            nine_grid.bottom_inset = bottom;
        });
        self.brush.notify_dependents();
    }
}

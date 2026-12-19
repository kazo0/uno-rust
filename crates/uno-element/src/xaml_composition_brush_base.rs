//! `Microsoft.UI.Xaml.Media.XamlCompositionBrushBase`: a XAML brush that paints with a
//! composition brush its subclass supplies, or with `FallbackColor` (LAYT-08).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/brushes/XamlCompositionBrush.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/XamlCompositionBrushBase_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/XamlCompositionBrushBase.cs
//! Implements: Microsoft.UI.Xaml.Media.XamlCompositionBrushBase
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_XamlCompositionBrushBase.cs
//!
//! `OnConnected`/`OnDisconnected` are the `ClassVTable::on_connected`/`on_disconnected` slots
//! (`XamlCompositionBrushBase::OnConnectedFromCore` -> the app override): `brush_paint` calls them
//! when the brush gains its first live owner and loses its last one. A subclass typically sets
//! `CompositionBrush` from `OnConnected`. The protected `CompositionBrush` property is class data
//! (Uno backs it with an internal DP that WinUI does not expose); setting it repaints the brush's
//! owners. With no composition brush the brush paints `FallbackColor` with `Brush.Opacity`
//! (`GetOrCreateCompositionBrush`: `CreateColorBrush(FallbackColorWithOpacity)`).

use uno_base::Strong;
use uno_composition::CompositionBrush;
use uno_gfx::{DrawingFactory, RectF};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR, TYPE_XAMLCOMPOSITIONBRUSHBASE};
use uno_props::{Brush, ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::Color;

use crate::brush_paint::{
    BrushClassData, Paint, brush_property_changed, color_with_opacity, drain_brush_data,
    install_brush_data, notify_brush_changed,
};

pub(crate) static XAML_COMPOSITION_BRUSH_BASE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_XAMLCOMPOSITIONBRUSHBASE),
    base: Some(Brush::class_vtable()),
    create: Some(create_xaml_composition_brush_base),
    on_property_changed: Some(xaml_composition_brush_property_changed),
    drain_class_data: Some(drain_brush_data),
    ..ClassVTable::EMPTY
};

fn create_xaml_composition_brush_base(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &XAML_COMPOSITION_BRUSH_BASE_VTABLE);
    install_brush_data(&object);
    object
}

fn xaml_composition_brush_property_changed(object: &DependencyObject, change: &PropertyChange) {
    brush_property_changed(object, change);
}

/// What the brush paints: its composition brush (a colour brush's colour, or a gradient's
/// shader), else `FallbackColor` with `Brush.Opacity`.
pub(crate) fn paint(
    brush: &DependencyObject,
    bounds: RectF,
    factory: &dyn DrawingFactory,
) -> Option<Paint> {
    if let Some(composition) = XamlCompositionBrushBase::composition_brush(brush) {
        if let Some(color) = composition.solid_color() {
            return (color >> 24 != 0).then_some(Paint::Color(color));
        }
        if let Some(shader) = composition.build_shader(factory, bounds, 1.0) {
            return Some(Paint::Shader(shader));
        }
        // Any other composition brush (e.g. a nine-grid brush) paints through its own
        // `TryPaint`.
        return Some(Paint::Composition(composition));
    }
    let fallback = color_with_opacity(
        XamlCompositionBrushBase::fallback_color(brush),
        Brush::opacity(brush),
    );
    (fallback >> 24 != 0).then_some(Paint::Color(fallback))
}

/// Entry points for `Microsoft.UI.Xaml.Media.XamlCompositionBrushBase`.
pub struct XamlCompositionBrushBase;

impl XamlCompositionBrushBase {
    /// The class vtable, the base a subclass names (with its own `on_connected` override).
    pub const fn class_vtable() -> &'static ClassVTable {
        &XAML_COMPOSITION_BRUSH_BASE_VTABLE
    }

    /// Creates an instance of a subclass whose vtable chains to [`Self::class_vtable`]
    /// (the protected constructor: the base type is abstract).
    pub fn create_with_class(class: &'static ClassVTable) -> Strong<DependencyObject> {
        let object = DependencyObject::with_type(class.type_index, class);
        install_brush_data(&object);
        object
    }

    /// Whether `object` is a `XamlCompositionBrushBase` or a subclass.
    pub fn is_xaml_composition_brush(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_XAMLCOMPOSITIONBRUSHBASE), object.type_index())
    }

    /// The protected `CompositionBrush`, if one is set.
    pub fn composition_brush(brush: &DependencyObject) -> Option<CompositionBrush> {
        brush
            .class_data::<BrushClassData, _>(|data| data.composition_brush.clone())
            .flatten()
    }

    /// Sets the protected `CompositionBrush` (`put_CompositionBrushImpl`) and repaints the
    /// brush's owners. No borrow is held while they are notified (T-03-43).
    pub fn set_composition_brush(brush: &DependencyObject, composition: Option<&CompositionBrush>) {
        brush.class_data_mut::<BrushClassData, _>(|data| {
            data.composition_brush = composition.cloned();
        });
        notify_brush_changed(brush);
    }

    /// `OnConnected`: runs the class's nearest `on_connected` override (the base is a no-op,
    /// `XamlCompositionBrushBase::OnConnectedImpl`). Called when the brush gains its first live
    /// owner.
    pub fn on_connected(brush: &DependencyObject) {
        if let Some(hook) = brush.class().find_on_connected() {
            hook(brush);
        }
    }

    /// `OnDisconnected`: runs the class's nearest `on_disconnected` override. Called when the
    /// brush loses its last live owner.
    pub fn on_disconnected(brush: &DependencyObject) {
        if let Some(hook) = brush.class().find_on_disconnected() {
            hook(brush);
        }
    }

    /// `FallbackColor` (default transparent).
    pub fn fallback_color(brush: &DependencyObject) -> Color {
        match brush.get_value(PropertyIndex(PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR)) {
            Value::Struct(StructValue::Color(color)) => color,
            _ => Color::default(),
        }
    }

    /// Sets `FallbackColor`.
    pub fn set_fallback_color(brush: &DependencyObject, color: Color) -> Result<(), PropertyError> {
        brush.set_value(
            PropertyIndex(PROP_XAMLCOMPOSITIONBRUSHBASE_FALLBACKCOLOR),
            Value::Struct(StructValue::Color(color)),
        )
    }
}

//! The theme layer: the hidden opacity, transform and clip of an element that the generated
//! animations of the framework move, apart from `Opacity`, `RenderTransform` and `Clip` of the app.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/TransitionTarget.cpp
//!   winui@14364e6c src/dxaml/xcp/components/elements/UIElement.cpp (GetLocalTransformHelper, GetOpacityCombined)
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.TransitionTarget.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs
//!
//! WinUI hangs a `TransitionTarget` object on the element (`UIElement.TransitionTarget`, not a
//! public type). Here the layer is one box in the render state of the element, made when the
//! first generator needs it: an element that was never animated pays one empty pointer. The
//! opacity and the origin are two runtime properties on `UIElement`, so a storyboard targets the
//! element itself and the visual sync hears of a change; the two transforms are
//! `CompositeTransform`s that the layer owns (a timeline holds its target weakly).
//!
//! - The registry of runtime properties belongs to the thread and `with_compiler_registry` swaps
//!   it, so the number of a property is looked up by its name each time and never kept.
//! - Not API: the names hold a character that XML 1.0 does not allow, not even as `&#1;`, so no
//!   markup can write them. The dot does the same for a path in code: a path reads it as
//!   `Owner.Property`.

use uno_base::Strong;
use uno_meta::dynamic_metadata::{self, DYNAMIC_BASE};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name};
use uno_meta::tables::{
    PROP_COMPOSITETRANSFORM_CENTERX, PROP_COMPOSITETRANSFORM_CENTERY, PROP_COMPOSITETRANSFORM_SCALEX,
    PROP_COMPOSITETRANSFORM_SCALEY, TYPE_POINT, TYPE_UIELEMENT, VALUE_KIND_F64, VALUE_KIND_STRUCT,
};
use uno_props::{DependencyObject, StructValue, Value, visual_sync};
use uno_types::{Point, RectF};

use crate::composite_transform::CompositeTransform;
use crate::transform::Transform;
use crate::ui_element::{ElementRenderState, UIElement, transform_rect_bounds};

/// `TransitionTarget.Opacity`. Not usable from XAML, see the module note.
pub const OPACITY_NAME: &str = "ThemeLayer\u{1}.Opacity";
/// `TransitionTarget.TransformOrigin`. Not usable from XAML, see the module note.
pub const TRANSFORM_ORIGIN_NAME: &str = "ThemeLayer\u{1}.TransformOrigin";

/// What the render state of an element with a layer holds.
#[derive(Default)]
pub(crate) struct ThemeLayer {
    /// `TransitionTarget.CompositeTransform`, made when a generator moves or scales.
    transform: Option<Strong<DependencyObject>>,
    /// `TransitionTarget.ClipTransform`, made when a generator clips.
    clip: Option<Strong<DependencyObject>>,
    /// `TransitionTarget.ClipTransformOrigin`, a fraction of the render size.
    clip_origin: (f32, f32),
}

fn find(name: &str) -> Option<PropertyIndex> {
    property_by_name(TypeIndex(TYPE_UIELEMENT), name)
}

fn is_named(property: PropertyIndex, name: &str) -> bool {
    property.0 >= DYNAMIC_BASE && find(name) == Some(property)
}

/// Makes the layer of `element` and gives the number of the runtime property `name`, which it
/// registers when the registry of this thread does not have it.
fn ensure_property(
    element: &DependencyObject,
    name: &str,
    value_kind: i32,
    value_type: u32,
) -> Option<PropertyIndex> {
    with_layer_mut(element, |_| ());
    find(name).or_else(|| {
        let owner = TypeIndex(TYPE_UIELEMENT);
        dynamic_metadata::register_property(owner, name, value_kind, value_type, 0).ok()
    })
}

/// The hidden opacity of `element` as the target of an animation. `None` only when the registry
/// has no numbers left.
pub fn opacity_property(element: &DependencyObject) -> Option<PropertyIndex> {
    ensure_property(element, OPACITY_NAME, VALUE_KIND_F64, 0)
}

/// The origin of the hidden transform as a fraction of the render size, as the target of an
/// animation. `None` only when the registry has no numbers left.
pub fn transform_origin_property(element: &DependencyObject) -> Option<PropertyIndex> {
    ensure_property(element, TRANSFORM_ORIGIN_NAME, VALUE_KIND_STRUCT, TYPE_POINT)
}

/// The hidden `CompositeTransform` of `element`, made on the first call.
pub fn transform(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    existing_transform(element).unwrap_or_else(|| {
        let transform = owned_transform(element);
        with_layer_mut(element, |layer| layer.transform = Some(transform.clone()));
        transform
    })
}

/// The hidden clip transform of `element`, made on the first call.
pub fn clip_transform(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    with_layer(element, |layer| layer.clip.clone()).flatten().unwrap_or_else(|| {
        let transform = owned_transform(element);
        with_layer_mut(element, |layer| layer.clip = Some(transform.clone()));
        // The clip at the bounds of the element is new.
        visual_sync::mark_self(element);
        transform
    })
}

/// Takes the clip of an animation that is over away, when the element has another size since.
pub(crate) fn remove_clip(element: &DependencyObject) {
    if with_layer(element, |layer| layer.clip.is_some()) == Some(true) {
        with_layer_mut(element, |layer| layer.clip = None);
        visual_sync::mark_self(element);
    }
}

/// Sets the origin of the hidden clip transform as a fraction of the render size.
pub fn set_clip_origin(element: &DependencyObject, origin: (f32, f32)) {
    with_layer_mut(element, |layer| layer.clip_origin = origin);
    visual_sync::mark_self(element);
}

/// The origin of the hidden clip transform.
pub fn clip_origin(element: &DependencyObject) -> (f32, f32) {
    with_layer(element, |layer| layer.clip_origin).unwrap_or_default()
}

/// A `CompositeTransform` that tells `element` of every change, as `RenderTransform` does.
fn owned_transform(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let transform = CompositeTransform::create();
    crate::transform::register_transform_owner(&transform, element.downgrade());
    transform
}

fn with_layer_mut<R>(element: &DependencyObject, f: impl FnOnce(&mut ThemeLayer) -> R) -> R {
    element.with_render_state::<ElementRenderState, _>(|state| {
        f(state.theme_layer.get_or_insert_default())
    })
}

fn with_layer<R>(element: &DependencyObject, f: impl FnOnce(&ThemeLayer) -> R) -> Option<R> {
    element
        .render_state::<ElementRenderState, _>(|state| state.theme_layer.as_deref().map(f))
        .flatten()
}

fn existing_transform(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    with_layer(element, |layer| layer.transform.clone()).flatten()
}

/// The default of a hidden property: an opacity rests at 1 (the zero of the origin is right).
pub(crate) fn default_value(property: PropertyIndex) -> Option<Value> {
    if is_named(property, OPACITY_NAME) {
        Some(Value::F64(1.0))
    } else if is_named(property, TRANSFORM_ORIGIN_NAME) {
        Some(Value::Struct(StructValue::Point(Point { x: 0.0, y: 0.0 })))
    } else {
        None
    }
}

/// Whether `property` moves the matrix of the element.
pub(crate) fn is_transform_origin(property: PropertyIndex) -> bool {
    is_named(property, TRANSFORM_ORIGIN_NAME)
}

/// The hidden opacity between 0 and 1; 1 without a layer and for a value that is not a number.
pub(crate) fn opacity(element: &DependencyObject) -> f32 {
    if with_layer(element, |_| ()).is_none() {
        return 1.0;
    }
    match find(OPACITY_NAME).map(|property| element.get_value(property)) {
        Some(Value::F64(value)) if !value.is_nan() => value.clamp(0.0, 1.0) as f32,
        _ => 1.0,
    }
}

/// The matrix of the hidden transform about its origin. `None` when there is nothing to apply:
/// no transform, or a matrix with a value that is not finite.
pub(crate) fn matrix(element: &DependencyObject) -> Option<[f32; 6]> {
    let transform = existing_transform(element)?;
    let origin = match find(TRANSFORM_ORIGIN_NAME).map(|property| element.get_value(property)) {
        Some(Value::Struct(StructValue::Point(origin))) => origin,
        _ => Point { x: 0.0, y: 0.0 },
    };
    matrix_about(element, &transform, (origin.x as f32, origin.y as f32))
}

/// The matrix of `transform` about `origin`, a fraction of the render size. `None` when a value of
/// it is not finite. An origin takes the place of the centre that `PointerDownThemeAnimation` leaves in
/// the transform: added up, they would move the element about a point outside of its middle.
fn matrix_about(
    element: &DependencyObject,
    transform: &DependencyObject,
    origin: (f32, f32),
) -> Option<[f32; 6]> {
    let size = UIElement::render_size(element);
    let (mut x, mut y) = (origin.0 * size.width, origin.1 * size.height);
    if origin != (0.0, 0.0) {
        x -= crate::composite_transform::f64_property(transform, PROP_COMPOSITETRANSFORM_CENTERX);
        y -= crate::composite_transform::f64_property(transform, PROP_COMPOSITETRANSFORM_CENTERY);
    }
    let matrix = Transform::matrix_with_origin(transform, x, y);
    matrix.iter().all(|value| value.is_finite()).then_some(matrix)
}

/// `CTransitionTarget::ClipToTransitionTarget`: the bounds of the element moved by the hidden clip
/// transform, in the space of the element. `None` while no generator clipped the element; after
/// the first one the clip stays, also with the transform at rest (`m_hasClipAnimation`).
pub(crate) fn clip_rect(element: &DependencyObject) -> Option<RectF> {
    let (transform, origin) =
        with_layer(element, |layer| Some((layer.clip.clone()?, layer.clip_origin))).flatten()?;
    let size = UIElement::render_size(element);
    let bounds = RectF { x: 0.0, y: 0.0, width: size.width, height: size.height };
    Some(match matrix_about(element, &transform, origin) {
        Some(matrix) => transform_rect_bounds(&matrix, bounds),
        None => bounds,
    })
}

/// Whether the hidden transform scales the element: it is pressed (`PointerDownThemeAnimation`).
pub(crate) fn is_scaled(element: &DependencyObject) -> bool {
    existing_transform(element).is_some_and(|transform| {
        [PROP_COMPOSITETRANSFORM_SCALEX, PROP_COMPOSITETRANSFORM_SCALEY]
            .iter()
            .any(|scale| transform.get_value(PropertyIndex(*scale)) != Value::F64(1.0))
    })
}

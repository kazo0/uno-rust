//! `Microsoft.UI.Xaml.Media.GradientStop`: one colour stop of a gradient brush (LAYT-08).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/gradient.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/GradientStop.cs
//! Implements: Microsoft.UI.Xaml.Media.GradientStop
//!
//! `Color` (content property, default transparent) and `Offset` (default 0). Uno raises the stop's
//! `InvalidateRender` event from both properties' changed callbacks and the owning
//! `GradientBrush` forwards it to the brush's render handlers (`GradientBrush.OnInvalidateRender`).
//! Here the stop keeps weak links to the `GradientStopCollection`s holding it, and its one
//! `on_property_changed` hook repaints the owners of each collection's brush.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_GRADIENTSTOP_COLOR, PROP_GRADIENTSTOP_OFFSET, TYPE_GRADIENTSTOP};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value};
use uno_types::Color;

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static GRADIENT_STOP_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRADIENTSTOP),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_gradient_stop),
    on_property_changed: Some(gradient_stop_property_changed),
    ..ClassVTable::EMPTY
};

/// The collections holding this stop (weak: a stop never keeps its collection alive).
#[derive(Default)]
struct GradientStopData {
    collections: Vec<Weak<DependencyObject>>,
}

fn address(object: &DependencyObject) -> usize {
    object as *const DependencyObject as usize
}

fn create_gradient_stop(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &GRADIENT_STOP_VTABLE);
    object.set_class_data(GradientStopData::default());
    object
}

/// `GradientStop.InvalidateRender`: a Color or Offset change repaints the brushes using the stop.
fn gradient_stop_property_changed(object: &DependencyObject, _change: &PropertyChange) {
    let collections: Vec<Strong<DependencyObject>> = object
        .class_data::<GradientStopData, _>(|data| {
            data.collections.iter().filter_map(Weak::upgrade).collect()
        })
        .unwrap_or_default();
    for collection in collections {
        crate::gradient_stop_collection::notify_owner(&collection);
    }
}

/// Records that `collection` holds `stop` (once per collection).
pub(crate) fn attach(stop: &DependencyObject, collection: &Strong<DependencyObject>) {
    let ptr = address(collection);
    stop.class_data_mut::<GradientStopData, _>(|data| {
        data.collections.retain(|weak| weak.upgrade().is_some());
        if !data
            .collections
            .iter()
            .any(|weak| weak.upgrade().is_some_and(|current| address(&current) == ptr))
        {
            data.collections.push(collection.downgrade());
        }
    });
}

/// Records that `collection` no longer holds `stop`.
pub(crate) fn detach(stop: &DependencyObject, collection: &DependencyObject) {
    let ptr = address(collection);
    stop.class_data_mut::<GradientStopData, _>(|data| {
        data.collections
            .retain(|weak| weak.upgrade().is_some_and(|current| address(&current) != ptr));
    });
}

/// Entry points for `Microsoft.UI.Xaml.Media.GradientStop`.
pub struct GradientStop;

impl GradientStop {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GRADIENT_STOP_VTABLE
    }

    /// Creates a stop (Color transparent, Offset 0).
    pub fn create() -> Strong<DependencyObject> {
        create_gradient_stop(TypeIndex(TYPE_GRADIENTSTOP))
    }

    /// Creates a stop with `offset` and `color`.
    pub fn with(offset: f64, color: Color) -> Strong<DependencyObject> {
        let stop = Self::create();
        // A fresh stop accepts both values.
        let _ = Self::set_offset(&stop, offset);
        let _ = Self::set_color(&stop, color);
        stop
    }

    /// Whether `object` is a `GradientStop`.
    pub fn is_gradient_stop(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_GRADIENTSTOP), object.type_index())
    }

    /// `GradientStop.Color`.
    pub fn color(stop: &DependencyObject) -> Color {
        match stop.get_value(PropertyIndex(PROP_GRADIENTSTOP_COLOR)) {
            Value::Struct(StructValue::Color(color)) => color,
            _ => Color::default(),
        }
    }

    /// Sets `GradientStop.Color`.
    pub fn set_color(stop: &DependencyObject, color: Color) -> Result<(), PropertyError> {
        stop.set_value(
            PropertyIndex(PROP_GRADIENTSTOP_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
    }

    /// `GradientStop.Offset`.
    pub fn offset(stop: &DependencyObject) -> f64 {
        match stop.get_value(PropertyIndex(PROP_GRADIENTSTOP_OFFSET)) {
            Value::F64(offset) => offset,
            _ => 0.0,
        }
    }

    /// Sets `GradientStop.Offset`.
    pub fn set_offset(stop: &DependencyObject, offset: f64) -> Result<(), PropertyError> {
        stop.set_value(PropertyIndex(PROP_GRADIENTSTOP_OFFSET), Value::F64(offset))
    }
}

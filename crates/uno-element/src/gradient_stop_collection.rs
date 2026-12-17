//! `Microsoft.UI.Xaml.Media.GradientStopCollection`: the ordered stops of a gradient brush
//! (LAYT-08).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/gradient.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/GradientStopCollection.cs
//! Implements: Microsoft.UI.Xaml.Media.GradientStopCollection
//!
//! A `GradientStop`-only vector. Uno raises `Added`/`Removed` and the owning `GradientBrush`
//! subscribes to each stop's `InvalidateRender` (`GradientBrush.OnGradientStopsChanged`); here the
//! collection holds its brush weakly, attaches/detaches each stop's back link and repaints the
//! brush's owners on every mutation (`brush_paint::notify_brush_changed`).

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_GRADIENTSTOPCOLLECTION;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::gradient_stop::GradientStop;
use crate::observable_vector::{CollectionError, ObservableVector, as_collection_source};

struct GradientStopCollectionData {
    /// The brush using this collection (weak: a collection never keeps its brush alive).
    owner: Option<Weak<DependencyObject>>,
    /// Weak self reference, so a stop can link back to the collection.
    self_weak: Weak<DependencyObject>,
    vector: Rc<ObservableVector>,
}

pub(crate) static GRADIENT_STOP_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRADIENTSTOPCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_gradient_stop_collection),
    drain_class_data: Some(drain_gradient_stop_collection),
    collection: Some(collection_source),
    ..ClassVTable::EMPTY
};

fn collection_source(object: &DependencyObject) -> Option<Rc<dyn uno_props::CollectionSource>> {
    object.class_data::<GradientStopCollectionData, _>(|data| as_collection_source(&data.vector))
}

fn create_gradient_stop_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &GRADIENT_STOP_COLLECTION_VTABLE);
    object.set_class_data(GradientStopCollectionData {
        owner: None,
        self_weak: object.downgrade(),
        vector: Rc::new(ObservableVector::new()),
    });
    object
}

fn drain_gradient_stop_collection(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let Some(vector) =
        object.class_data::<GradientStopCollectionData, _>(|data| Rc::clone(&data.vector))
    else {
        return;
    };
    for value in vector.drain_items() {
        if let Value::Object(inner) = value {
            out.push(inner);
        }
    }
}

/// Sets (or clears) the brush that owns `collection` (`GradientBrush.GradientStops` changed).
pub(crate) fn set_owner(collection: &DependencyObject, owner: Option<Weak<DependencyObject>>) {
    collection.class_data_mut::<GradientStopCollectionData, _>(|data| data.owner = owner);
}

/// Repaints the owners of the brush using `collection`.
pub(crate) fn notify_owner(collection: &DependencyObject) {
    let owner = collection
        .class_data::<GradientStopCollectionData, _>(|data| {
            data.owner.as_ref().and_then(Weak::upgrade)
        })
        .flatten();
    if let Some(owner) = owner {
        crate::brush_paint::notify_brush_changed(&owner);
    }
}

fn check_stop(value: &Value) -> Result<(), CollectionError> {
    match value {
        Value::Object(object) if GradientStop::is_gradient_stop(object) => Ok(()),
        _ => Err(CollectionError::TypeMismatch),
    }
}

/// Links added stops back to the collection, unlinks removed ones, and repaints the brush.
fn after_change(collection: &DependencyObject, added: &[Value], removed: &[Value]) {
    let this = collection
        .class_data::<GradientStopCollectionData, _>(|data| data.self_weak.upgrade())
        .flatten();
    for value in removed {
        if let Value::Object(stop) = value {
            crate::gradient_stop::detach(stop, collection);
        }
    }
    if let Some(this) = &this {
        for value in added {
            if let Value::Object(stop) = value {
                crate::gradient_stop::attach(stop, this);
            }
        }
    }
    notify_owner(collection);
}

/// Entry points for `Microsoft.UI.Xaml.Media.GradientStopCollection`.
pub struct GradientStopCollection;

impl GradientStopCollection {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GRADIENT_STOP_COLLECTION_VTABLE
    }

    /// Creates an empty, unowned collection.
    pub fn create() -> Strong<DependencyObject> {
        create_gradient_stop_collection(TypeIndex(TYPE_GRADIENTSTOPCOLLECTION))
    }

    fn vector(collection: &DependencyObject) -> Rc<ObservableVector> {
        collection
            .class_data::<GradientStopCollectionData, _>(|data| Rc::clone(&data.vector))
            .expect("GradientStopCollection carries an ObservableVector")
    }

    /// Number of stops.
    pub fn size(collection: &DependencyObject) -> u32 {
        Self::vector(collection).size()
    }

    /// The stop at `index`.
    pub fn get_at(collection: &DependencyObject, index: u32) -> Result<Value, CollectionError> {
        Self::vector(collection).get_at(index)
    }

    /// Every stop, in order.
    pub fn items(collection: &DependencyObject) -> Vec<Strong<DependencyObject>> {
        let vector = Self::vector(collection);
        (0..vector.size())
            .filter_map(|index| match vector.get_at(index) {
                Ok(Value::Object(stop)) => Some(stop),
                _ => None,
            })
            .collect()
    }

    /// Appends a `GradientStop` and returns its index.
    pub fn append(collection: &DependencyObject, value: Value) -> Result<u32, CollectionError> {
        check_stop(&value)?;
        let index = Self::vector(collection).append(value.clone());
        after_change(collection, &[value], &[]);
        Ok(index)
    }

    /// Inserts a `GradientStop` at `index`.
    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        check_stop(&value)?;
        Self::vector(collection).insert_at(index, value.clone())?;
        after_change(collection, &[value], &[]);
        Ok(())
    }

    /// Replaces the stop at `index`.
    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        check_stop(&value)?;
        let old = Self::vector(collection).get_at(index)?;
        Self::vector(collection).set_at(index, value.clone())?;
        after_change(collection, &[value], &[old]);
        Ok(())
    }

    /// Removes the stop at `index`.
    pub fn remove_at(collection: &DependencyObject, index: u32) -> Result<(), CollectionError> {
        let old = Self::vector(collection).get_at(index)?;
        Self::vector(collection).remove_at(index)?;
        after_change(collection, &[], &[old]);
        Ok(())
    }

    /// Removes every stop.
    pub fn clear(collection: &DependencyObject) {
        let removed: Vec<Value> = Self::items(collection).into_iter().map(Value::Object).collect();
        Self::vector(collection).clear();
        after_change(collection, &[], &removed);
    }
}

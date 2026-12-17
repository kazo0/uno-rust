//! `Microsoft.UI.Xaml.Controls.RowDefinition`, `ColumnDefinition` and their collections
//! (LAYT-02): the per-definition layout state and the definition properties Grid reads.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/GridDefinitions.cpp
//!   winui@14364e6c src/dxaml/xcp/core/inc/GridDefinitions.h
//!   winui@14364e6c src/dxaml/xcp/components/Collection/GridDefinitionCollections.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/RowDefinition.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/ColumnDefinition.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/DefinitionBase.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/RowDefinitionCollection.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Grid/ColumnDefinitionCollection.cs
//! Implements: Microsoft.UI.Xaml.Controls.RowDefinition, Microsoft.UI.Xaml.Controls.ColumnDefinition, Microsoft.UI.Xaml.Controls.RowDefinitionCollection, Microsoft.UI.Xaml.Controls.ColumnDefinitionCollection
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid_Def_ActualSize.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid_And_Min_Max.cs
//!
//! `CDefinitionBase` keeps the layout state (`m_effectiveMinSize`, `m_measureArrangeSize`,
//! `m_sizeCache`, `m_finalOffset`, `m_effectiveUnitType`) and reads the user's `GridLength`,
//! `Min*`/`Max*` from the dependency properties. `ActualHeight`/`ActualWidth` is
//! `CDefinitionBase::ActualSize` (`GridDefinitions.cpp:17-27`): the measure/arrange size when
//! the definition's parent is a Grid, else 0. A definition property change invalidates the
//! parent Grid's definition structure (`CRowDefinition::OnPropertyChanged`,
//! `GridDefinitions.cpp:29-52`), and adding/removing/clearing definitions does the same
//! (`CDefinitionCollectionBase::OnCollectionChanged`, `GridDefinitionCollections.cpp:18-26`).
//!
//! T-03-35: `Height`/`Width` writes are validated with Phase 2's `GridLength::is_valid`
//! (finite, non-negative), so a NaN or negative star weight never reaches Grid's arithmetic.

use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_COLUMNDEFINITION_ACTUALWIDTH, PROP_COLUMNDEFINITION_MAXWIDTH,
    PROP_COLUMNDEFINITION_MINWIDTH, PROP_COLUMNDEFINITION_WIDTH, PROP_ROWDEFINITION_ACTUALHEIGHT,
    PROP_ROWDEFINITION_HEIGHT, PROP_ROWDEFINITION_MAXHEIGHT, PROP_ROWDEFINITION_MINHEIGHT,
    TYPE_COLUMNDEFINITION, TYPE_COLUMNDEFINITIONCOLLECTION, TYPE_GRID, TYPE_ROWDEFINITION,
    TYPE_ROWDEFINITIONCOLLECTION,
};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Value,
};
use uno_types::{GridLength, GridUnitType};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::observable_vector::{CollectionError, ObservableVector, as_collection_source};

/// Which kind of definition a `CDefinitionBase` is: selects the property ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DefinitionKind {
    Row,
    Column,
}

impl DefinitionKind {
    fn size_property(self) -> u32 {
        match self {
            DefinitionKind::Row => PROP_ROWDEFINITION_HEIGHT,
            DefinitionKind::Column => PROP_COLUMNDEFINITION_WIDTH,
        }
    }

    fn min_property(self) -> u32 {
        match self {
            DefinitionKind::Row => PROP_ROWDEFINITION_MINHEIGHT,
            DefinitionKind::Column => PROP_COLUMNDEFINITION_MINWIDTH,
        }
    }

    fn max_property(self) -> u32 {
        match self {
            DefinitionKind::Row => PROP_ROWDEFINITION_MAXHEIGHT,
            DefinitionKind::Column => PROP_COLUMNDEFINITION_MAXWIDTH,
        }
    }

    fn definition_type(self) -> TypeIndex {
        match self {
            DefinitionKind::Row => TypeIndex(TYPE_ROWDEFINITION),
            DefinitionKind::Column => TypeIndex(TYPE_COLUMNDEFINITION),
        }
    }

    fn is_size_property(self, property: PropertyIndex) -> bool {
        let p = property.0;
        p == self.size_property() || p == self.min_property() || p == self.max_property()
    }
}

/// `CDefinitionBase`'s layout backing fields (`GridDefinitions.h:118-122`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct DefinitionData {
    pub(crate) effective_min_size: f32,
    pub(crate) measure_arrange_size: f32,
    pub(crate) size_cache: f32,
    pub(crate) final_offset: f32,
    pub(crate) effective_unit_type: GridUnitType,
}

impl Default for DefinitionData {
    fn default() -> Self {
        DefinitionData {
            effective_min_size: 0.0,
            measure_arrange_size: 0.0,
            size_cache: 0.0,
            final_offset: 0.0,
            effective_unit_type: GridUnitType::Auto,
        }
    }
}

pub(crate) static ROW_DEFINITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ROWDEFINITION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_row_definition),
    validate_set: Some(definition_validate_set),
    on_property_changed: Some(definition_property_changed),
    default_value: Some(row_definition_default_value),
    ..ClassVTable::EMPTY
};

pub(crate) static COLUMN_DEFINITION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COLUMNDEFINITION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_column_definition),
    validate_set: Some(definition_validate_set),
    on_property_changed: Some(definition_property_changed),
    default_value: Some(column_definition_default_value),
    ..ClassVTable::EMPTY
};

fn create_row_definition(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ROW_DEFINITION_VTABLE);
    object.set_class_data(DefinitionData::default());
    object
}

fn create_column_definition(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &COLUMN_DEFINITION_VTABLE);
    object.set_class_data(DefinitionData::default());
    object
}

fn definition_kind(object: &DependencyObject) -> DefinitionKind {
    if is_assignable_from(TypeIndex(TYPE_ROWDEFINITION), object.type_index()) {
        DefinitionKind::Row
    } else {
        DefinitionKind::Column
    }
}

/// `CRowDefinition::OnPropertyChanged` / `CColumnDefinition::OnPropertyChanged`
/// (`GridDefinitions.cpp:29-76`): a size/min/max change invalidates the parent Grid's
/// definitions. `GridLength::is_valid` (T-03-35) refuses a NaN or negative size.
fn definition_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    let kind = definition_kind(object);
    if property == PropertyIndex(kind.size_property()) {
        match value {
            Value::Struct(StructValue::GridLength(length)) if length.is_valid() => Ok(()),
            _ => Err(PropertyError::InvalidValue),
        }
    } else {
        Ok(())
    }
}

fn definition_property_changed(object: &DependencyObject, change: &PropertyChange) {
    let kind = definition_kind(object);
    if kind.is_size_property(change.property)
        && let Some(parent) = object.parent()
        && is_assignable_from(TypeIndex(TYPE_GRID), parent.type_index())
    {
        crate::grid::invalidate_definitions(&parent);
    }
}

/// `CDefinitionBase::ActualSize` (`GridDefinitions.cpp:17-27`): the measure/arrange size when
/// the definition is parented to a Grid, else 0.
fn actual_size(object: &DependencyObject) -> f64 {
    let parent_is_grid = object
        .parent()
        .is_some_and(|parent| is_assignable_from(TypeIndex(TYPE_GRID), parent.type_index()));
    if parent_is_grid {
        f64::from(definition_state(object).measure_arrange_size)
    } else {
        0.0
    }
}

fn row_definition_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    if property == PropertyIndex(PROP_ROWDEFINITION_ACTUALHEIGHT) {
        return Some(Value::F64(actual_size(object)));
    }
    ROW_DEFINITION_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

fn column_definition_default_value(
    object: &DependencyObject,
    property: PropertyIndex,
) -> Option<Value> {
    if property == PropertyIndex(PROP_COLUMNDEFINITION_ACTUALWIDTH) {
        return Some(Value::F64(actual_size(object)));
    }
    COLUMN_DEFINITION_VTABLE
        .base
        .and_then(|base| base.default_value)
        .and_then(|hook| hook(object, property))
}

/// The definition's layout state (`CDefinitionBase`'s private fields).
pub(crate) fn definition_state(definition: &DependencyObject) -> DefinitionData {
    definition
        .class_data::<DefinitionData, _>(|data| *data)
        .unwrap_or_default()
}

/// Mutates the definition's layout state.
pub(crate) fn with_definition_state(
    definition: &DependencyObject,
    f: impl FnOnce(&mut DefinitionData),
) {
    definition.class_data_mut::<DefinitionData, _>(f);
}

/// The definition's user `GridLength` (`GetUserSizeValue`/`GetUserSizeType`).
pub(crate) fn user_size(definition: &DependencyObject, kind: DefinitionKind) -> GridLength {
    match definition.get_value(PropertyIndex(kind.size_property())) {
        Value::Struct(StructValue::GridLength(length)) => length,
        _ => GridLength {
            value: 1.0,
            unit: GridUnitType::Star,
        },
    }
}

/// `GetUserSizeValue` as the `f32` layout unit (D-01).
pub(crate) fn user_size_value(definition: &DependencyObject, kind: DefinitionKind) -> f32 {
    user_size(definition, kind).value as f32
}

/// `GetUserSizeType`.
pub(crate) fn user_size_type(definition: &DependencyObject, kind: DefinitionKind) -> GridUnitType {
    user_size(definition, kind).unit
}

/// `GetUserMinSize` as `f32`.
pub(crate) fn user_min_size(definition: &DependencyObject, kind: DefinitionKind) -> f32 {
    match definition.get_value(PropertyIndex(kind.min_property())) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

/// `GetUserMaxSize` as `f32`.
pub(crate) fn user_max_size(definition: &DependencyObject, kind: DefinitionKind) -> f32 {
    match definition.get_value(PropertyIndex(kind.max_property())) {
        Value::F64(value) => value as f32,
        _ => f32::INFINITY,
    }
}

/// `GetEffectiveMinSize`.
pub(crate) fn effective_min_size(definition: &DependencyObject) -> f32 {
    definition_state(definition).effective_min_size
}

/// `SetEffectiveMinSize`.
pub(crate) fn set_effective_min_size(definition: &DependencyObject, value: f32) {
    with_definition_state(definition, |state| state.effective_min_size = value);
}

/// `UpdateEffectiveMinSize`: `m_effectiveMinSize = max(m_effectiveMinSize, newValue)`.
pub(crate) fn update_effective_min_size(definition: &DependencyObject, value: f32) {
    with_definition_state(definition, |state| {
        state.effective_min_size = state.effective_min_size.max(value);
    });
}

/// `GetMeasureArrangeSize`.
pub(crate) fn measure_arrange_size(definition: &DependencyObject) -> f32 {
    definition_state(definition).measure_arrange_size
}

/// `SetMeasureArrangeSize`.
pub(crate) fn set_measure_arrange_size(definition: &DependencyObject, value: f32) {
    with_definition_state(definition, |state| state.measure_arrange_size = value);
}

/// `GetSizeCache`.
pub(crate) fn size_cache(definition: &DependencyObject) -> f32 {
    definition_state(definition).size_cache
}

/// `SetSizeCache`.
pub(crate) fn set_size_cache(definition: &DependencyObject, value: f32) {
    with_definition_state(definition, |state| state.size_cache = value);
}

/// `GetFinalOffset`.
pub(crate) fn final_offset(definition: &DependencyObject) -> f32 {
    definition_state(definition).final_offset
}

/// `SetFinalOffset`.
pub(crate) fn set_final_offset(definition: &DependencyObject, value: f32) {
    with_definition_state(definition, |state| state.final_offset = value);
}

/// `GetEffectiveUnitType`.
pub(crate) fn effective_unit_type(definition: &DependencyObject) -> GridUnitType {
    definition_state(definition).effective_unit_type
}

/// `SetEffectiveUnitType`.
pub(crate) fn set_effective_unit_type(definition: &DependencyObject, unit: GridUnitType) {
    with_definition_state(definition, |state| state.effective_unit_type = unit);
}

/// `GetPreferredSize` (`GridDefinitions.h:93-99`).
pub(crate) fn preferred_size(definition: &DependencyObject) -> f32 {
    let state = definition_state(definition);
    if state.effective_unit_type != GridUnitType::Auto
        && state.effective_min_size < state.measure_arrange_size
    {
        state.measure_arrange_size
    } else {
        state.effective_min_size
    }
}

// --- Definition collections -------------------------------------------------------------

struct DefinitionCollectionData {
    owner: Option<Weak<DependencyObject>>,
    vector: Rc<ObservableVector>,
}

pub(crate) static ROW_DEFINITION_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ROWDEFINITIONCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_row_definition_collection),
    drain_class_data: Some(drain_definition_collection),
    collection: Some(collection_source),
    ..ClassVTable::EMPTY
};

pub(crate) static COLUMN_DEFINITION_COLLECTION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COLUMNDEFINITIONCOLLECTION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_column_definition_collection),
    drain_class_data: Some(drain_definition_collection),
    collection: Some(collection_source),
    ..ClassVTable::EMPTY
};

fn collection_source(object: &DependencyObject) -> Option<Rc<dyn uno_props::CollectionSource>> {
    object.class_data::<DefinitionCollectionData, _>(|data| as_collection_source(&data.vector))
}

fn create_definition_collection(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
    owner: Option<&Strong<DependencyObject>>,
) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, vtable);
    object.set_class_data(DefinitionCollectionData {
        owner: owner.map(Strong::downgrade),
        vector: Rc::new(ObservableVector::new()),
    });
    object
}

fn create_row_definition_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_definition_collection(type_index, &ROW_DEFINITION_COLLECTION_VTABLE, None)
}

fn create_column_definition_collection(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_definition_collection(type_index, &COLUMN_DEFINITION_COLLECTION_VTABLE, None)
}

fn drain_definition_collection(
    object: &DependencyObject,
    out: &mut Vec<Strong<DependencyObject>>,
) {
    let Some(vector) =
        object.class_data::<DefinitionCollectionData, _>(|data| Rc::clone(&data.vector))
    else {
        return;
    };
    for value in vector.drain_items() {
        if let Value::Object(inner) = value {
            out.push(inner);
        }
    }
}

fn collection_data(collection: &DependencyObject) -> Option<(Option<Strong<DependencyObject>>, Rc<ObservableVector>)> {
    collection.class_data::<DefinitionCollectionData, _>(|data| {
        (data.owner.as_ref().and_then(Weak::upgrade), Rc::clone(&data.vector))
    })
}

fn collection_vector(collection: &DependencyObject) -> Rc<ObservableVector> {
    collection_data(collection)
        .map(|(_, vector)| vector)
        .expect("definition collection carries an ObservableVector")
}

fn invalidate_owner(owner: Option<&Strong<DependencyObject>>) {
    if let Some(owner) = owner
        && is_assignable_from(TypeIndex(TYPE_GRID), owner.type_index())
    {
        crate::grid::invalidate_definitions(owner);
    }
}

/// Validates a value as a definition of `kind` (T-03-34: typed collections refuse anything
/// else before mutating).
fn check_definition(
    kind: DefinitionKind,
    value: &Value,
) -> Result<Strong<DependencyObject>, CollectionError> {
    match value {
        Value::Object(object)
            if is_assignable_from(kind.definition_type(), object.type_index()) =>
        {
            Ok(object.clone())
        }
        _ => Err(CollectionError::TypeMismatch),
    }
}

fn detach_definition(owner: Option<&Strong<DependencyObject>>, value: &Value) {
    let Some(owner) = owner else {
        return;
    };
    if let Value::Object(definition) = value
        && definition.parent().is_some_and(|parent| parent.ptr_eq(owner))
    {
        definition.set_parent(None);
    }
}

fn definition_append(
    kind: DefinitionKind,
    collection: &DependencyObject,
    value: Value,
) -> Result<u32, CollectionError> {
    let definition = check_definition(kind, &value)?;
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    if let Some(owner) = owner.as_ref() {
        definition.set_parent(Some(owner));
    }
    let index = vector.append(value);
    invalidate_owner(owner.as_ref());
    Ok(index)
}

fn definition_insert_at(
    kind: DefinitionKind,
    collection: &DependencyObject,
    index: u32,
    value: Value,
) -> Result<(), CollectionError> {
    let definition = check_definition(kind, &value)?;
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    if index > vector.size() {
        return Err(CollectionError::OutOfRange);
    }
    if let Some(owner) = owner.as_ref() {
        definition.set_parent(Some(owner));
    }
    vector.insert_at(index, value)?;
    invalidate_owner(owner.as_ref());
    Ok(())
}

fn definition_set_at(
    kind: DefinitionKind,
    collection: &DependencyObject,
    index: u32,
    value: Value,
) -> Result<(), CollectionError> {
    let definition = check_definition(kind, &value)?;
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    let old = vector.get_at(index)?;
    if let Some(owner) = owner.as_ref() {
        definition.set_parent(Some(owner));
    }
    vector.set_at(index, value)?;
    detach_definition(owner.as_ref(), &old);
    invalidate_owner(owner.as_ref());
    Ok(())
}

fn definition_remove_at(
    collection: &DependencyObject,
    index: u32,
) -> Result<(), CollectionError> {
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    let value = vector.get_at(index)?;
    vector.remove_at(index)?;
    detach_definition(owner.as_ref(), &value);
    invalidate_owner(owner.as_ref());
    Ok(())
}

fn definition_remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    let size = vector.size();
    let Some(index) = size.checked_sub(1) else {
        return Err(CollectionError::OutOfRange);
    };
    let value = vector.get_at(index)?;
    vector.remove_at_end()?;
    detach_definition(owner.as_ref(), &value);
    invalidate_owner(owner.as_ref());
    Ok(())
}

fn definition_clear(collection: &DependencyObject) -> Result<(), CollectionError> {
    let (owner, vector) = collection_data(collection).ok_or(CollectionError::Detached)?;
    let size = vector.size();
    for index in 0..size {
        if let Ok(value) = vector.get_at(index) {
            detach_definition(owner.as_ref(), &value);
        }
    }
    vector.clear();
    invalidate_owner(owner.as_ref());
    Ok(())
}

/// Entry points for `Microsoft.UI.Xaml.Controls.RowDefinition`.
pub struct RowDefinition;

impl RowDefinition {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ROW_DEFINITION_VTABLE
    }

    /// Creates a default (`1*`) row definition.
    pub fn create() -> Strong<DependencyObject> {
        create_row_definition(TypeIndex(TYPE_ROWDEFINITION))
    }

    /// `RowDefinition.Height`.
    pub fn height(definition: &DependencyObject) -> GridLength {
        user_size(definition, DefinitionKind::Row)
    }

    /// `RowDefinition.ActualHeight` (`CDefinitionBase::ActualSize`).
    pub fn actual_height(definition: &DependencyObject) -> f64 {
        match definition.get_value(PropertyIndex(PROP_ROWDEFINITION_ACTUALHEIGHT)) {
            Value::F64(value) => value,
            _ => 0.0,
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ColumnDefinition`.
pub struct ColumnDefinition;

impl ColumnDefinition {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COLUMN_DEFINITION_VTABLE
    }

    /// Creates a default (`1*`) column definition.
    pub fn create() -> Strong<DependencyObject> {
        create_column_definition(TypeIndex(TYPE_COLUMNDEFINITION))
    }

    /// `ColumnDefinition.Width`.
    pub fn width(definition: &DependencyObject) -> GridLength {
        user_size(definition, DefinitionKind::Column)
    }

    /// `ColumnDefinition.ActualWidth` (`CDefinitionBase::ActualSize`).
    pub fn actual_width(definition: &DependencyObject) -> f64 {
        match definition.get_value(PropertyIndex(PROP_COLUMNDEFINITION_ACTUALWIDTH)) {
            Value::F64(value) => value,
            _ => 0.0,
        }
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.RowDefinitionCollection`.
pub struct RowDefinitionCollection;

impl RowDefinitionCollection {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ROW_DEFINITION_COLLECTION_VTABLE
    }

    /// Creates an empty, ownerless row definition collection.
    pub fn create() -> Strong<DependencyObject> {
        create_row_definition_collection(TypeIndex(TYPE_ROWDEFINITIONCOLLECTION))
    }

    /// Creates a row definition collection owned by `owner` (the Grid); added definitions are
    /// parented to the owner (`CDOCollection::GetParentForItems`).
    pub fn create_with_owner(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        create_definition_collection(
            TypeIndex(TYPE_ROWDEFINITIONCOLLECTION),
            &ROW_DEFINITION_COLLECTION_VTABLE,
            Some(owner),
        )
    }

    pub fn size(collection: &DependencyObject) -> u32 {
        collection_vector(collection).size()
    }

    pub fn get_at(
        collection: &DependencyObject,
        index: u32,
    ) -> Result<Value, CollectionError> {
        collection_vector(collection).get_at(index)
    }

    /// The row definition at `index`, or `None` when out of range.
    pub fn get(collection: &DependencyObject, index: u32) -> Option<Strong<DependencyObject>> {
        match Self::get_at(collection, index) {
            Ok(Value::Object(object)) => Some(object),
            _ => None,
        }
    }

    pub fn append(
        collection: &DependencyObject,
        value: Value,
    ) -> Result<u32, CollectionError> {
        definition_append(DefinitionKind::Row, collection, value)
    }

    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        definition_insert_at(DefinitionKind::Row, collection, index, value)
    }

    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        definition_set_at(DefinitionKind::Row, collection, index, value)
    }

    pub fn remove_at(
        collection: &DependencyObject,
        index: u32,
    ) -> Result<(), CollectionError> {
        definition_remove_at(collection, index)
    }

    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        definition_remove_at_end(collection)
    }

    pub fn remove(collection: &DependencyObject, value: &Value) -> bool {
        let vector = collection_vector(collection);
        let index = vector.index_of(value);
        if index < 0 {
            return false;
        }
        definition_remove_at(collection, index as u32).is_ok()
    }

    pub fn clear(collection: &DependencyObject) -> Result<(), CollectionError> {
        definition_clear(collection)
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ColumnDefinitionCollection`.
pub struct ColumnDefinitionCollection;

impl ColumnDefinitionCollection {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COLUMN_DEFINITION_COLLECTION_VTABLE
    }

    /// Creates an empty, ownerless column definition collection.
    pub fn create() -> Strong<DependencyObject> {
        create_column_definition_collection(TypeIndex(TYPE_COLUMNDEFINITIONCOLLECTION))
    }

    /// Creates a column definition collection owned by `owner` (the Grid).
    pub fn create_with_owner(owner: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        create_definition_collection(
            TypeIndex(TYPE_COLUMNDEFINITIONCOLLECTION),
            &COLUMN_DEFINITION_COLLECTION_VTABLE,
            Some(owner),
        )
    }

    pub fn size(collection: &DependencyObject) -> u32 {
        collection_vector(collection).size()
    }

    pub fn get_at(
        collection: &DependencyObject,
        index: u32,
    ) -> Result<Value, CollectionError> {
        collection_vector(collection).get_at(index)
    }

    /// The column definition at `index`, or `None` when out of range.
    pub fn get(collection: &DependencyObject, index: u32) -> Option<Strong<DependencyObject>> {
        match Self::get_at(collection, index) {
            Ok(Value::Object(object)) => Some(object),
            _ => None,
        }
    }

    pub fn append(
        collection: &DependencyObject,
        value: Value,
    ) -> Result<u32, CollectionError> {
        definition_append(DefinitionKind::Column, collection, value)
    }

    pub fn insert_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        definition_insert_at(DefinitionKind::Column, collection, index, value)
    }

    pub fn set_at(
        collection: &DependencyObject,
        index: u32,
        value: Value,
    ) -> Result<(), CollectionError> {
        definition_set_at(DefinitionKind::Column, collection, index, value)
    }

    pub fn remove_at(
        collection: &DependencyObject,
        index: u32,
    ) -> Result<(), CollectionError> {
        definition_remove_at(collection, index)
    }

    pub fn remove_at_end(collection: &DependencyObject) -> Result<(), CollectionError> {
        definition_remove_at_end(collection)
    }

    pub fn remove(collection: &DependencyObject, value: &Value) -> bool {
        let vector = collection_vector(collection);
        let index = vector.index_of(value);
        if index < 0 {
            return false;
        }
        definition_remove_at(collection, index as u32).is_ok()
    }

    pub fn clear(collection: &DependencyObject) -> Result<(), CollectionError> {
        definition_clear(collection)
    }
}

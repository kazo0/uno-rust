//! `Microsoft.UI.Xaml.Controls.ItemsRepeaterElementIndexChangedEventArgs`: the payload of
//! `ItemsRepeater.ElementIndexChanged` (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeaterElementIndexChangedEventArgs.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ItemsRepeaterElementIndexChangedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsRepeaterElementIndexChangedEventArgs
//!
//! The repeater creates one args object and reuses it for every raise through `Update`
//! (`ItemsRepeater.cpp:454-469`). `Element`, `OldIndex` and `NewIndex` live in the object's
//! class data; the `default_value` hook exposes them to `get_value`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS_ELEMENT,
    PROP_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS_NEWINDEX,
    PROP_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS_OLDINDEX,
    TYPE_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

#[derive(Default)]
struct IndexChangedData {
    element: Option<Strong<DependencyObject>>,
    old_index: i32,
    new_index: i32,
}

static ITEMS_REPEATER_ELEMENT_INDEX_CHANGED_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    default_value: Some(args_default_value),
    drain_class_data: Some(drain_args),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object =
        DependencyObject::with_type(type_index, &ITEMS_REPEATER_ELEMENT_INDEX_CHANGED_EVENT_ARGS_VTABLE);
    object.set_class_data(IndexChangedData::default());
    object
}

fn args_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    type Args = ItemsRepeaterElementIndexChangedEventArgs;
    match property.0 {
        PROP_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS_ELEMENT => {
            Some(Args::element(object).map_or(Value::Null, Value::Object))
        }
        PROP_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS_OLDINDEX => {
            Some(Value::I32(Args::old_index(object)))
        }
        PROP_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS_NEWINDEX => {
            Some(Value::I32(Args::new_index(object)))
        }
        _ => None,
    }
}

fn drain_args(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(element) =
        object.class_data_mut::<IndexChangedData, _>(|data| data.element.take()).flatten()
    {
        out.push(element);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsRepeaterElementIndexChangedEventArgs`.
pub struct ItemsRepeaterElementIndexChangedEventArgs;

impl ItemsRepeaterElementIndexChangedEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_REPEATER_ELEMENT_INDEX_CHANGED_EVENT_ARGS_VTABLE
    }

    /// `ItemsRepeaterElementIndexChangedEventArgs(element, oldIndex, newIndex)`.
    pub fn create(
        element: &Strong<DependencyObject>,
        old_index: i32,
        new_index: i32,
    ) -> Strong<DependencyObject> {
        let args = create_args(TypeIndex(TYPE_ITEMSREPEATERELEMENTINDEXCHANGEDEVENTARGS));
        Self::update(&args, element, old_index, new_index);
        args
    }

    /// `Update(element, oldIndex, newIndex)`: reuses the args for the next raise.
    pub(crate) fn update(
        args: &DependencyObject,
        element: &Strong<DependencyObject>,
        old_index: i32,
        new_index: i32,
    ) {
        let previous = args
            .class_data_mut::<IndexChangedData, _>(|data| {
                data.old_index = old_index;
                data.new_index = new_index;
                data.element.replace(element.clone())
            })
            .flatten();
        drop(previous);
    }

    /// `Element`: the element whose index changed.
    pub fn element(args: &DependencyObject) -> Option<Strong<DependencyObject>> {
        args.class_data::<IndexChangedData, _>(|data| data.element.clone()).flatten()
    }

    /// `OldIndex`.
    pub fn old_index(args: &DependencyObject) -> i32 {
        args.class_data::<IndexChangedData, _>(|data| data.old_index).unwrap_or(0)
    }

    /// `NewIndex`.
    pub fn new_index(args: &DependencyObject) -> i32 {
        args.class_data::<IndexChangedData, _>(|data| data.new_index).unwrap_or(0)
    }
}

//! `Microsoft.UI.Xaml.Controls.ItemsRepeaterElementPreparedEventArgs`: the payload of
//! `ItemsRepeater.ElementPrepared` (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeaterElementPreparedEventArgs.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ItemsRepeaterElementPreparedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsRepeaterElementPreparedEventArgs
//!
//! The repeater creates one args object and reuses it for every raise through `Update`
//! (`ItemsRepeater.cpp:419-435`), so a handler must not keep it past the call. `Element` and
//! `Index` live in the object's class data; the `default_value` hook exposes them to
//! `get_value` (the read-only properties of the API model).

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMSREPEATERELEMENTPREPAREDEVENTARGS_ELEMENT,
    PROP_ITEMSREPEATERELEMENTPREPAREDEVENTARGS_INDEX, TYPE_ITEMSREPEATERELEMENTPREPAREDEVENTARGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

#[derive(Default)]
struct PreparedData {
    element: Option<Strong<DependencyObject>>,
    index: i32,
}

static ITEMS_REPEATER_ELEMENT_PREPARED_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSREPEATERELEMENTPREPAREDEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    default_value: Some(args_default_value),
    drain_class_data: Some(drain_args),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ITEMS_REPEATER_ELEMENT_PREPARED_EVENT_ARGS_VTABLE);
    object.set_class_data(PreparedData::default());
    object
}

fn args_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_ITEMSREPEATERELEMENTPREPAREDEVENTARGS_ELEMENT => Some(
            ItemsRepeaterElementPreparedEventArgs::element(object).map_or(Value::Null, Value::Object),
        ),
        PROP_ITEMSREPEATERELEMENTPREPAREDEVENTARGS_INDEX => {
            Some(Value::I32(ItemsRepeaterElementPreparedEventArgs::index(object)))
        }
        _ => None,
    }
}

fn drain_args(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(element) = object.class_data_mut::<PreparedData, _>(|data| data.element.take()).flatten() {
        out.push(element);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsRepeaterElementPreparedEventArgs`.
pub struct ItemsRepeaterElementPreparedEventArgs;

impl ItemsRepeaterElementPreparedEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_REPEATER_ELEMENT_PREPARED_EVENT_ARGS_VTABLE
    }

    /// `ItemsRepeaterElementPreparedEventArgs(element, index)`.
    pub fn create(element: &Strong<DependencyObject>, index: i32) -> Strong<DependencyObject> {
        let args = create_args(TypeIndex(TYPE_ITEMSREPEATERELEMENTPREPAREDEVENTARGS));
        Self::update(&args, element, index);
        args
    }

    /// `Update(element, index)`: reuses the args for the next raise.
    pub(crate) fn update(args: &DependencyObject, element: &Strong<DependencyObject>, index: i32) {
        let previous = args
            .class_data_mut::<PreparedData, _>(|data| {
                data.index = index;
                data.element.replace(element.clone())
            })
            .flatten();
        drop(previous);
    }

    /// `Element`: the prepared element.
    pub fn element(args: &DependencyObject) -> Option<Strong<DependencyObject>> {
        args.class_data::<PreparedData, _>(|data| data.element.clone()).flatten()
    }

    /// `Index`: the data index of the prepared element.
    pub fn index(args: &DependencyObject) -> i32 {
        args.class_data::<PreparedData, _>(|data| data.index).unwrap_or(0)
    }
}

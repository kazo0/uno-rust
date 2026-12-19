//! `Microsoft.UI.Xaml.Controls.ItemsRepeaterElementClearingEventArgs`: the payload of
//! `ItemsRepeater.ElementClearing` (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/ItemsRepeaterElementClearingEventArgs.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/ItemsRepeaterElementClearingEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.ItemsRepeaterElementClearingEventArgs
//!
//! The repeater creates one args object and reuses it for every raise through `Update`
//! (`ItemsRepeater.cpp:437-452`). `Element` lives in the object's class data; the
//! `default_value` hook exposes it to `get_value`.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_ITEMSREPEATERELEMENTCLEARINGEVENTARGS_ELEMENT, TYPE_ITEMSREPEATERELEMENTCLEARINGEVENTARGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

#[derive(Default)]
struct ClearingData {
    element: Option<Strong<DependencyObject>>,
}

static ITEMS_REPEATER_ELEMENT_CLEARING_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSREPEATERELEMENTCLEARINGEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    default_value: Some(args_default_value),
    drain_class_data: Some(drain_args),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &ITEMS_REPEATER_ELEMENT_CLEARING_EVENT_ARGS_VTABLE);
    object.set_class_data(ClearingData::default());
    object
}

fn args_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property.0 == PROP_ITEMSREPEATERELEMENTCLEARINGEVENTARGS_ELEMENT).then(|| {
        ItemsRepeaterElementClearingEventArgs::element(object).map_or(Value::Null, Value::Object)
    })
}

fn drain_args(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    if let Some(element) = object.class_data_mut::<ClearingData, _>(|data| data.element.take()).flatten() {
        out.push(element);
    }
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ItemsRepeaterElementClearingEventArgs`.
pub struct ItemsRepeaterElementClearingEventArgs;

impl ItemsRepeaterElementClearingEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &ITEMS_REPEATER_ELEMENT_CLEARING_EVENT_ARGS_VTABLE
    }

    /// `ItemsRepeaterElementClearingEventArgs(element)`.
    pub fn create(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let args = create_args(TypeIndex(TYPE_ITEMSREPEATERELEMENTCLEARINGEVENTARGS));
        Self::update(&args, element);
        args
    }

    /// `Update(element)`: reuses the args for the next raise.
    pub(crate) fn update(args: &DependencyObject, element: &Strong<DependencyObject>) {
        let previous = args
            .class_data_mut::<ClearingData, _>(|data| data.element.replace(element.clone()))
            .flatten();
        drop(previous);
    }

    /// `Element`: the element being cleared.
    pub fn element(args: &DependencyObject) -> Option<Strong<DependencyObject>> {
        args.class_data::<ClearingData, _>(|data| data.element.clone()).flatten()
    }
}

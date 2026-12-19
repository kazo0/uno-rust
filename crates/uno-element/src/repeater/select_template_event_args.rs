//! `Microsoft.UI.Xaml.Controls.SelectTemplateEventArgs`: the payload of
//! `RecyclingElementFactory.SelectTemplateKey` (LAYT-04, D-08).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/SelectTemplateEventArgs.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/SelectTemplateEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.SelectTemplateEventArgs
//!
//! The factory creates one args object and reuses it for every raise
//! (`RecyclingElementFactory.cpp:49-58`). `TemplateKey` is the handler's answer; `DataContext`
//! and `Owner` are set by the factory. The fields live in the object's class data; the
//! `default_value` hook exposes them to `get_value`.

use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_SELECTTEMPLATEEVENTARGS_DATACONTEXT, PROP_SELECTTEMPLATEEVENTARGS_OWNER,
    PROP_SELECTTEMPLATEEVENTARGS_TEMPLATEKEY, TYPE_SELECTTEMPLATEEVENTARGS,
};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

struct SelectTemplateData {
    template_key: String,
    data_context: Value,
    owner: Option<Strong<DependencyObject>>,
}

static SELECT_TEMPLATE_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTTEMPLATEEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    default_value: Some(args_default_value),
    drain_class_data: Some(drain_args),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &SELECT_TEMPLATE_EVENT_ARGS_VTABLE);
    object.set_class_data(SelectTemplateData {
        template_key: String::new(),
        data_context: Value::Null,
        owner: None,
    });
    object
}

fn args_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_SELECTTEMPLATEEVENTARGS_TEMPLATEKEY => Some(Value::Str(Rc::from(
            SelectTemplateEventArgs::template_key(object).as_str(),
        ))),
        PROP_SELECTTEMPLATEEVENTARGS_DATACONTEXT => Some(SelectTemplateEventArgs::data_context(object)),
        PROP_SELECTTEMPLATEEVENTARGS_OWNER => {
            Some(SelectTemplateEventArgs::owner(object).map_or(Value::Null, Value::Object))
        }
        _ => None,
    }
}

fn drain_args(object: &DependencyObject, out: &mut Vec<Strong<DependencyObject>>) {
    object.class_data_mut::<SelectTemplateData, _>(|data| {
        if let Value::Object(context) = std::mem::replace(&mut data.data_context, Value::Null) {
            out.push(context);
        }
        out.extend(data.owner.take());
    });
}

/// Entry points for `Microsoft.UI.Xaml.Controls.SelectTemplateEventArgs`.
pub struct SelectTemplateEventArgs;

impl SelectTemplateEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECT_TEMPLATE_EVENT_ARGS_VTABLE
    }

    /// `SelectTemplateEventArgs()`.
    pub fn create() -> Strong<DependencyObject> {
        create_args(TypeIndex(TYPE_SELECTTEMPLATEEVENTARGS))
    }

    /// `TemplateKey`: the key the handler chose (`""` until set).
    pub fn template_key(args: &DependencyObject) -> String {
        args.class_data::<SelectTemplateData, _>(|data| data.template_key.clone())
            .unwrap_or_default()
    }

    /// `TemplateKey = value`.
    pub fn set_template_key(args: &DependencyObject, key: &str) {
        args.class_data_mut::<SelectTemplateData, _>(|data| key.clone_into(&mut data.template_key));
    }

    /// `DataContext`: the item a template is being selected for.
    pub fn data_context(args: &DependencyObject) -> Value {
        args.class_data::<SelectTemplateData, _>(|data| data.data_context.clone())
            .unwrap_or(Value::Null)
    }

    /// `Owner`: the element that will host the realised element.
    pub fn owner(args: &DependencyObject) -> Option<Strong<DependencyObject>> {
        args.class_data::<SelectTemplateData, _>(|data| data.owner.clone())
            .flatten()
    }

    /// Resets the args for the next raise (`RecyclingElementFactory.cpp:55-57`).
    pub(crate) fn update(
        args: &DependencyObject,
        data_context: &Value,
        owner: Option<&Strong<DependencyObject>>,
    ) {
        let previous = args.class_data_mut::<SelectTemplateData, _>(|data| {
            data.template_key.clear();
            (
                std::mem::replace(&mut data.data_context, data_context.clone()),
                std::mem::replace(&mut data.owner, owner.cloned()),
            )
        });
        drop(previous);
    }
}

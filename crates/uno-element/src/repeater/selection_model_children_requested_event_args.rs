//! `Microsoft.UI.Xaml.Controls.SelectionModelChildrenRequestedEventArgs`: the payload of
//! `SelectionModel.ChildrenRequested`, through which an app supplies the children of a data
//! item (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/SelectionModelChildrenRequestedEventArgs.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/SelectionModelChildrenRequestedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.SelectionModelChildrenRequestedEventArgs
//!
//! The model creates one instance and re-initialises it around every raise; after the handler
//! returns, `Source` and `SourceIndex` fail with [`SelectionError::AccessOutsideHandler`] as
//! WinUI throws `E_FAIL`. The state lives in the object's class data.

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_SELECTIONMODELCHILDRENREQUESTEDEVENTARGS;
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::repeater::selection_model::SelectionError;

struct ChildrenRequestedData {
    source: Value,
    source_index: Option<Strong<DependencyObject>>,
    throw_on_access: bool,
    children: Value,
}

static SELECTION_MODEL_CHILDREN_REQUESTED_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTIONMODELCHILDRENREQUESTEDEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(
        type_index,
        &SELECTION_MODEL_CHILDREN_REQUESTED_EVENT_ARGS_VTABLE,
    );
    object.set_class_data(ChildrenRequestedData {
        source: Value::Null,
        source_index: None,
        throw_on_access: true,
        children: Value::Null,
    });
    object
}

/// Entry points for `Microsoft.UI.Xaml.Controls.SelectionModelChildrenRequestedEventArgs`.
pub struct SelectionModelChildrenRequestedEventArgs;

impl SelectionModelChildrenRequestedEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECTION_MODEL_CHILDREN_REQUESTED_EVENT_ARGS_VTABLE
    }

    /// `SelectionModelChildrenRequestedEventArgs(source, sourceIndexPath, throwOnAccess)`.
    pub(crate) fn create(
        source: Value,
        source_index: Option<Strong<DependencyObject>>,
        throw_on_access: bool,
    ) -> Strong<DependencyObject> {
        let args = create_args(TypeIndex(TYPE_SELECTIONMODELCHILDRENREQUESTEDEVENTARGS));
        Self::initialize(&args, source, source_index, throw_on_access);
        args
    }

    /// `Initialize(source, sourceIndexPath, throwOnAccess)`: also clears `Children`.
    pub(crate) fn initialize(
        args: &DependencyObject,
        source: Value,
        source_index: Option<Strong<DependencyObject>>,
        throw_on_access: bool,
    ) {
        let previous = args.class_data_mut::<ChildrenRequestedData, _>(|data| {
            let source = std::mem::replace(&mut data.source, source);
            let index = std::mem::replace(&mut data.source_index, source_index);
            let children = std::mem::replace(&mut data.children, Value::Null);
            data.throw_on_access = throw_on_access;
            (source, index, children)
        });
        drop(previous);
    }

    /// `Source`: the data item whose children are requested.
    pub fn source(args: &DependencyObject) -> Result<Value, SelectionError> {
        args.class_data::<ChildrenRequestedData, _>(|data| {
            (!data.throw_on_access).then(|| data.source.clone())
        })
        .flatten()
        .ok_or(SelectionError::AccessOutsideHandler)
    }

    /// `SourceIndex`: the path of [`Self::source`].
    pub fn source_index(
        args: &DependencyObject,
    ) -> Result<Strong<DependencyObject>, SelectionError> {
        args.class_data::<ChildrenRequestedData, _>(|data| {
            (!data.throw_on_access)
                .then(|| data.source_index.clone())
                .flatten()
        })
        .flatten()
        .ok_or(SelectionError::AccessOutsideHandler)
    }

    /// `Children`.
    pub fn children(args: &DependencyObject) -> Value {
        args.class_data::<ChildrenRequestedData, _>(|data| data.children.clone())
            .unwrap_or(Value::Null)
    }

    /// Sets `Children`: the children of [`Self::source`], or null for a leaf.
    pub fn set_children(args: &DependencyObject, value: Value) {
        let previous = args.class_data_mut::<ChildrenRequestedData, _>(|data| {
            std::mem::replace(&mut data.children, value)
        });
        drop(previous);
    }
}

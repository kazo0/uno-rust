//! `Microsoft.UI.Xaml.Controls.SelectionModelSelectionChangedEventArgs`: the (empty) payload of
//! `SelectionModel.SelectionChanged` (LAYT-04, D-08a).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/Repeater/SelectionModelSelectionChangedEventArgs.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Repeater/SelectionModelSelectionChangedEventArgs.cs
//! Implements: Microsoft.UI.Xaml.Controls.SelectionModelSelectionChangedEventArgs
//!
//! The class has no members at the pin; the model creates one instance and reuses it for every
//! raise (`SelectionModel::OnSelectionChanged`).

use uno_base::Strong;
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::TYPE_SELECTIONMODELSELECTIONCHANGEDEVENTARGS;
use uno_props::{ClassVTable, DependencyObject};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

static SELECTION_MODEL_SELECTION_CHANGED_EVENT_ARGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SELECTIONMODELSELECTIONCHANGEDEVENTARGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_args),
    ..ClassVTable::EMPTY
};

fn create_args(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(
        type_index,
        &SELECTION_MODEL_SELECTION_CHANGED_EVENT_ARGS_VTABLE,
    )
}

/// Entry points for `Microsoft.UI.Xaml.Controls.SelectionModelSelectionChangedEventArgs`.
pub struct SelectionModelSelectionChangedEventArgs;

impl SelectionModelSelectionChangedEventArgs {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &SELECTION_MODEL_SELECTION_CHANGED_EVENT_ARGS_VTABLE
    }

    /// `SelectionModelSelectionChangedEventArgs()`.
    pub fn create() -> Strong<DependencyObject> {
        create_args(TypeIndex(TYPE_SELECTIONMODELSELECTIONCHANGEDEVENTARGS))
    }
}

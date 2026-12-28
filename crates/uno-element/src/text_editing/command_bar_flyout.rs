//! `Microsoft.UI.Xaml.Controls.CommandBarFlyout`: a `FlyoutBase` that carries
//! `PrimaryCommands` and `SecondaryCommands` (CTRL-02).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/CommandBarFlyout/CommandBarFlyout.cpp
//! Implements: Microsoft.UI.Xaml.Controls.CommandBarFlyout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBarFlyout.cs
//!
//! The open/close lifecycle, show modes, light dismiss and placement are the base's
//! (`flyout_base.rs`). `PrimaryCommands`/`SecondaryCommands` are created with the flyout as
//! `ICommandBarElement` vectors (`DependencyObjectCollection`s it owns, kept in the base state
//! like `MenuFlyout.Items`, as the model has no type for the vector). `CommandBarFlyout.cpp`
//! hosts them in a `CommandBarFlyoutCommandBar` inside a `FlyoutPresenter`. That control is not
//! ported: the presenter here is an empty `FlyoutPresenter`, so a plain CommandBarFlyout does not
//! show its commands (`tracking/deviations/08-06-text-command-bar-flyout.md`).
//! `TextCommandBarFlyout` fills the presenter itself.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_COMMANDBARFLYOUT_ALWAYSEXPANDED, TYPE_COMMANDBARFLYOUT};
use uno_props::{ClassVTable, DependencyObject, Value};

use crate::dependency_object_collection::DependencyObjectCollection;
use crate::flyout_base::{FLYOUT_BASE_VTABLE, create_flyout_base_with, flyout_base_drain_class_data};
use crate::flyout_presenter::FlyoutPresenter;

pub(crate) static COMMAND_BAR_FLYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_COMMANDBARFLYOUT),
    base: Some(&FLYOUT_BASE_VTABLE),
    create: Some(create_command_bar_flyout),
    default_value: Some(command_bar_flyout_default_value),
    drain_class_data: Some(flyout_base_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_command_bar_flyout(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_command_bar_flyout_with(type_index, &COMMAND_BAR_FLYOUT_VTABLE)
}

/// Allocates a CommandBarFlyout-shaped object with its two command collections (derived
/// flyouts chain their vtable here).
pub(crate) fn create_command_bar_flyout_with(
    type_index: TypeIndex,
    vtable: &'static ClassVTable,
) -> Strong<DependencyObject> {
    let flyout = create_flyout_base_with(type_index, vtable);
    crate::flyout_base::set_command_collections(
        &flyout,
        [DependencyObjectCollection::create(), DependencyObjectCollection::create()],
    );
    flyout
}

/// `CommandBarFlyout.AlwaysExpanded` defaults to false.
fn command_bar_flyout_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    (property == PropertyIndex(PROP_COMMANDBARFLYOUT_ALWAYSEXPANDED)).then_some(Value::Bool(false))
}

/// `CommandBarFlyout::CreatePresenter` (CommandBarFlyout.cpp): a `FlyoutPresenter` (the
/// `CommandBarFlyoutCommandBar` it would host is not ported).
pub(crate) fn create_presenter(_flyout: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    FlyoutPresenter::create()
}

fn collection(flyout: &DependencyObject, index: usize) -> Strong<DependencyObject> {
    crate::flyout_base::command_collection(flyout, index)
        .expect("a CommandBarFlyout is created with its command collections")
}

/// Entry points for `Microsoft.UI.Xaml.Controls.CommandBarFlyout`.
pub struct CommandBarFlyout;

impl CommandBarFlyout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &COMMAND_BAR_FLYOUT_VTABLE
    }

    /// Creates an empty CommandBarFlyout (`new CommandBarFlyout()`).
    pub fn create() -> Strong<DependencyObject> {
        create_command_bar_flyout(TypeIndex(TYPE_COMMANDBARFLYOUT))
    }

    /// Whether `object` is a `CommandBarFlyout` (or derived).
    pub fn is_command_bar_flyout(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_COMMANDBARFLYOUT), object.type_index())
    }

    /// `CommandBarFlyout.PrimaryCommands`.
    pub fn primary_commands(flyout: &DependencyObject) -> Strong<DependencyObject> {
        collection(flyout, 0)
    }

    /// `CommandBarFlyout.SecondaryCommands`.
    pub fn secondary_commands(flyout: &DependencyObject) -> Strong<DependencyObject> {
        collection(flyout, 1)
    }
}


//! `Microsoft.UI.Xaml.Controls.Flyout`: a flyout with `Content` shown in a code-built
//! `FlyoutPresenter` (TREE-08, D-09, D-11).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Flyout_partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Flyout.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/Flyout.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Flyout/Flyout.mux.cs
//! Implements: Microsoft.UI.Xaml.Controls.Flyout
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CommandBarFlyout.cs
//!
//! `Given_CommandBarFlyout.cs` is listed here because `CommandBarFlyout` is a `FlyoutBase`
//! subtype (its port lands with plan 08-06 in `text_editing/command_bar_flyout.rs`); the 08-11
//! rows are dispositioned in that inventory (CommandBar/AppBarButton are 08-13 work).
//!
//! `CreatePresenterImpl` (Flyout_partial.cpp) builds a `FlyoutPresenter` holding the flyout's
//! `Content` and applies `FlyoutPresenterStyle` to the presenter's `Style` property. No
//! `ControlTemplate` is involved (D-11): the presenter hosts `Content` directly. Content set
//! after the presenter exists is forwarded to it; changing `FlyoutPresenterStyle` updates the
//! presenter's `Style`.
//!
//! Keyboard accelerators: `CFlyout::EnterImpl` (core Flyout.cpp:9-30) dead-enters the content so
//! its accelerators join the content root's live list ([`keyboard_accelerator_content`], walked by
//! `keyboard_accelerator_utility`), and `Flyout::OnProcessKeyboardAcceleratorsImpl`
//! (Flyout_partial.cpp:102-112) forwards `TryInvokeKeyboardAccelerator` to the content.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FLYOUT_CONTENT, PROP_FLYOUT_FLYOUTPRESENTERSTYLE, PROP_FRAMEWORKELEMENT_STYLE,
    TYPE_FLYOUT,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::content_control::ContentControl;
use crate::flyout_base::{FLYOUT_BASE_VTABLE, create_flyout_base_with};
use crate::flyout_presenter::FlyoutPresenter;
use crate::ui_element::is_ui_element;

pub(crate) static FLYOUT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FLYOUT),
    base: Some(&FLYOUT_BASE_VTABLE),
    create: Some(create_flyout),
    validate_set: Some(flyout_validate_set),
    on_property_changed: Some(flyout_property_changed),
    drain_class_data: Some(crate::flyout_base::flyout_base_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_flyout(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_flyout_base_with(type_index, &FLYOUT_VTABLE)
}

fn flyout_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property == PropertyIndex(PROP_FLYOUT_CONTENT)
        && let Value::Object(child) = value
        && is_ui_element(child)
    {
        let presenter = crate::flyout_base::presenter(object);
        if let Some(parent) = child.parent()
            && !presenter.is_some_and(|presenter| presenter.ptr_eq(&parent))
        {
            return Err(PropertyError::AlreadyParented);
        }
    }
    Ok(())
}

fn flyout_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = FLYOUT_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    let Some(flyout) = Weak::from_ref(object).upgrade() else {
        return;
    };
    let Some(presenter) = crate::flyout_base::presenter(&flyout) else {
        return;
    };
    if change.property == PropertyIndex(PROP_FLYOUT_CONTENT) {
        let _ = ContentControl::set_content(&presenter, change.new_value.clone());
    } else if change.property == PropertyIndex(PROP_FLYOUT_FLYOUTPRESENTERSTYLE) {
        apply_presenter_style(&presenter, &change.new_value);
    }
}

pub(crate) fn apply_presenter_style(presenter: &Strong<DependencyObject>, style: &Value) {
    match style {
        Value::Object(style) if uno_styling::Style::is_style(style) => {
            let _ = presenter.set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE),
                Value::Object(style.clone()),
            );
        }
        Value::Null => {
            let _ = presenter.clear_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE));
        }
        _ => {}
    }
}

/// `CFlyout::EnterImpl` (core Flyout.cpp:9-30): the `Content` a flyout's Enter dead-enters for
/// keyboard accelerator registration, when `object` is a `Flyout` whose content is a UIElement.
pub(crate) fn keyboard_accelerator_content(object: &DependencyObject) -> Option<Strong<DependencyObject>> {
    if !uno_meta::metadata_api::is_assignable_from(TypeIndex(TYPE_FLYOUT), object.type_index()) {
        return None;
    }
    match object.get_value(PropertyIndex(PROP_FLYOUT_CONTENT)) {
        Value::Object(content) if is_ui_element(&content) => Some(content),
        _ => None,
    }
}

/// `Flyout::OnProcessKeyboardAcceleratorsImpl` (Flyout_partial.cpp:102-112): searches the
/// content's subtree (`UIElement.TryInvokeKeyboardAccelerator`).
pub(crate) fn on_process_keyboard_accelerators(
    flyout: &DependencyObject,
    args: &mut crate::keyboard_accelerator::ProcessKeyboardAcceleratorEventArgs,
) {
    if let Some(content) = keyboard_accelerator_content(flyout) {
        crate::keyboard_accelerator_utility::try_invoke_keyboard_accelerator(&content, args);
    }
}

/// `Flyout::CreatePresenterImpl` (Flyout_partial.cpp): a `FlyoutPresenter` holding the flyout's
/// `Content` with `FlyoutPresenterStyle` assigned to its `Style`.
pub(crate) fn create_presenter(flyout: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let presenter = FlyoutPresenter::create();
    let content = flyout.get_value(PropertyIndex(PROP_FLYOUT_CONTENT));
    if !matches!(content, Value::Null) {
        let _ = ContentControl::set_content(&presenter, content);
    }
    let style = flyout.get_value(PropertyIndex(PROP_FLYOUT_FLYOUTPRESENTERSTYLE));
    apply_presenter_style(&presenter, &style);
    presenter
}

/// Entry points for `Microsoft.UI.Xaml.Controls.Flyout`.
pub struct Flyout;

impl Flyout {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &FLYOUT_VTABLE
    }

    /// Creates an empty flyout.
    pub fn create() -> Strong<DependencyObject> {
        create_flyout(TypeIndex(TYPE_FLYOUT))
    }

    /// `Flyout.Content`.
    pub fn content(flyout: &DependencyObject) -> Value {
        flyout.get_value(PropertyIndex(PROP_FLYOUT_CONTENT))
    }

    /// Sets `Flyout.Content`.
    pub fn set_content(flyout: &DependencyObject, content: Value) -> Result<(), PropertyError> {
        flyout.set_value(PropertyIndex(PROP_FLYOUT_CONTENT), content)
    }

    /// `Flyout.FlyoutPresenterStyle`.
    pub fn flyout_presenter_style(flyout: &DependencyObject) -> Value {
        flyout.get_value(PropertyIndex(PROP_FLYOUT_FLYOUTPRESENTERSTYLE))
    }

    /// Sets `Flyout.FlyoutPresenterStyle`.
    pub fn set_flyout_presenter_style(
        flyout: &DependencyObject,
        style: Value,
    ) -> Result<(), PropertyError> {
        flyout.set_value(PropertyIndex(PROP_FLYOUT_FLYOUTPRESENTERSTYLE), style)
    }
}

//! `Microsoft.UI.Xaml.Controls.UserControl`: a Control whose `Content` is a `UIElement` child
//! (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/UserControl_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/UserControl/UserControl.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/UserControl/UserControl.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.UserControl
//!
//! Uno's `OnContentChanged` removes the old child and adds the new one; here the change is
//! handled in the vtable's `on_property_changed` hook, exactly as for `ContentControl`. The
//! property is typed `UIElement` in the API model, so a non-UIElement value is a
//! `PropertyError::TypeMismatch` (WinUI's `UserControl.Content` is `Microsoft.UI.Xaml.UIElement`).
//! `Content` is the UserControl's first and only visual child (`CUserControl::SetContent`,
//! Control.cpp:1215-1235: the storage for the property is the children collection), measured
//! and arranged by Control's single-child layout; there is no ContentPresenter layer. Setting
//! `Template` on a UserControl is refused (`CUserControl::SetValue`, Control.cpp:1269-1288).
//!
//! A `UserControl` is a standard namescope owner (WinUI's parser marks the root it parses
//! `IsStandardNameScopeOwner` and calls `EnsureNameScope`); here creating one ensures its
//! standard namescope table so `find_name` stops at it as a scope boundary.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_CONTROL_TEMPLATE, PROP_USERCONTROL_CONTENT, TYPE_USERCONTROL};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};

use crate::content_control::{
    content_for_each_child, sync_content_parent, validate_content,
};
use crate::control::{CONTROL_VTABLE, control_drain_class_data, create_control_with};
use crate::namescope::ensure_name_scope;

pub(crate) static USER_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_USERCONTROL),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_user_control),
    validate_set: Some(user_control_validate_set),
    on_property_changed: Some(user_control_property_changed),
    for_each_child: Some(user_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_user_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, &USER_CONTROL_VTABLE);
    ensure_name_scope(&object);
    object
}

fn user_control_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Some(child) = crate::control::template_child(object) {
        f(&child);
    } else {
        content_for_each_child(object, PropertyIndex(PROP_USERCONTROL_CONTENT), f);
    }
}

fn user_control_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    // `CUserControl::SetValue` (Control.cpp:1269-1288): a UserControl takes no Template
    // (`AG_E_USER_CONTROL_OP_UNSUPPORTED`).
    if property == PropertyIndex(PROP_CONTROL_TEMPLATE) {
        return Err(PropertyError::InvalidValue);
    }
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(
        object,
        property,
        PropertyIndex(PROP_USERCONTROL_CONTENT),
        value,
    )
}

fn user_control_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = USER_CONTROL_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    sync_content_parent(object, change, PropertyIndex(PROP_USERCONTROL_CONTENT));
}

/// Entry points for `Microsoft.UI.Xaml.Controls.UserControl`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct UserControl;

impl UserControl {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &USER_CONTROL_VTABLE
    }

    /// Creates an empty UserControl.
    pub fn create() -> Strong<DependencyObject> {
        create_user_control(TypeIndex(TYPE_USERCONTROL))
    }

    /// The current `Content` value (default null).
    pub fn content(control: &DependencyObject) -> Value {
        control.get_value(PropertyIndex(PROP_USERCONTROL_CONTENT))
    }

    /// Sets `Content` (`SetValue(ContentProperty, value)`).
    pub fn set_content(control: &DependencyObject, content: Value) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_USERCONTROL_CONTENT), content)
    }
}

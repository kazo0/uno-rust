//! `Microsoft.UI.Xaml.Controls.ContentControl`: a Control with a logical `Content` child
//! (TREE-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentControl.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentControl_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentControl/ContentControl.cs
//! Implements: Microsoft.UI.Xaml.Controls.ContentControl
//!
//! `CContentControl::Content` (:224-310) calls `AddLogicalChild` before committing `m_content`,
//! so an already-parented or cyclic content is refused before the store changes. Here the
//! refusal runs in the vtable's `validate_set` hook (before the 02-09 store mutation): a
//! UIElement content that already has a different parent fails with
//! `PropertyError::AlreadyParented` (WinUI `CFrameworkElement::AddLogicalChild`, framework.cpp
//! :3140, `AG_E_MANAGED_ELEMENT_ASSOCIATED`), and content that is the host or one of its
//! ancestors fails with `PropertyError::Cycle`. The after-mutation `on_property_changed` hook
//! keeps maintaining the parent links: a UIElement content gets its weak parent set to the
//! ContentControl, and replacing it clears the old child's parent. Non-UIElement content (a
//! string) is stored in the property store with no parent link.
//!
//! Content is a logical child, not a visual child: before templates (Phase 4) the
//! ContentControl has no visual children (`VisualTreeHelper::get_children_count` is 0), as
//! in WinUI. It is still walked by Enter/Leave (`for_each_child`): a live host's UIElement
//! content enters the live tree when set and leaves when replaced (WinUI gets the same through
//! the template's ContentPresenter, which Phase 4 brings).

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENT, TYPE_CONTENTCONTROL};
use uno_props::{
    ClassVTable, DependencyObject, PropertyChange, PropertyError, Value,
};

use crate::control::{CONTROL_VTABLE, control_drain_class_data, create_control_with};
use crate::event_manager::request_raise_loaded_on_next_tick;
use crate::live_tree::{self, is_live};
use crate::ui_element::{is_self_or_ancestor, is_ui_element};

pub(crate) static CONTENT_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTCONTROL),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_content_control),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(content_control_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_content_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_control_with(type_index, &CONTENT_CONTROL_VTABLE)
}

/// Shared Content/UserControl validation, called before any store mutation: refuses a UIElement
/// content that already has a different parent (`CFrameworkElement::AddLogicalChild`) or that is
/// the host itself or one of its ancestors. Non-UIElement values and other properties pass.
pub(crate) fn validate_content(
    object: &DependencyObject,
    property: PropertyIndex,
    content_property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    if property != content_property {
        return Ok(());
    }
    let Value::Object(child) = value else {
        return Ok(());
    };
    if !is_ui_element(child) {
        return Ok(());
    }
    let Some(host) = Weak::from_ref(object).upgrade() else {
        return Ok(());
    };
    // A template's ContentPresenter takes over the content its templated parent was hosting
    // (the content is the presenter's visual child, the control's logical child).
    if child.parent().is_some_and(|parent| {
        !parent.ptr_eq(&host)
            && !uno_props::namescope::templated_parent(&host).is_some_and(|tp| tp.ptr_eq(&parent))
    }) {
        return Err(PropertyError::AlreadyParented);
    }
    if is_self_or_ancestor(&host, child) {
        return Err(PropertyError::Cycle);
    }
    Ok(())
}

fn content_control_validate_set(
    object: &DependencyObject,
    property: PropertyIndex,
    value: &Value,
) -> Result<(), PropertyError> {
    crate::framework_element::framework_element_validate_set(object, property, value)?;
    validate_content(
        object,
        property,
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
        value,
    )
}

/// Shared Content/UserControl parent maintenance: clears the old UIElement child's parent
/// when it was this host, and sets the new UIElement child's parent to this host.
pub(crate) fn sync_content_parent(
    object: &DependencyObject,
    change: &PropertyChange,
    content_property: PropertyIndex,
) {
    if change.property != content_property {
        return;
    }
    let Some(host) = Weak::from_ref(object).upgrade() else {
        return;
    };
    if let Value::Object(old) = &change.old_value
        && is_ui_element(old)
        && old.parent().is_some_and(|parent| parent.ptr_eq(&host))
    {
        if is_live(old) {
            live_tree::leave(old);
        }
        old.set_parent(None);
    }
    // A content the host's template presenter already took (the base hook pushed the
    // TemplateBinding first) keeps the presenter as its parent.
    if let Value::Object(new) = &change.new_value
        && is_ui_element(new)
        && new.parent().is_none_or(|parent| parent.ptr_eq(&host))
    {
        new.set_parent(Some(&host));
        if is_live(&host) {
            live_tree::enter(new);
            // A property hook cannot fail the set; without a queue the raise waits for the
            // next successful request.
            let _ = request_raise_loaded_on_next_tick();
        }
    }
}

/// Enumerates a content host's UIElement `content_property` value.
pub(crate) fn content_for_each_child(
    object: &DependencyObject,
    content_property: PropertyIndex,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    if let Value::Object(content) = object.get_value(content_property)
        && is_ui_element(&content)
    {
        f(&content);
    }
}

fn content_control_for_each_child(
    object: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    content_for_each_child(object, PropertyIndex(PROP_CONTENTCONTROL_CONTENT), f);
}

fn content_control_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = CONTENT_CONTROL_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    sync_content_parent(
        object,
        change,
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
    );
}

/// Entry points for `Microsoft.UI.Xaml.Controls.ContentControl`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct ContentControl;

impl ContentControl {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &CONTENT_CONTROL_VTABLE
    }

    /// Creates an empty ContentControl.
    pub fn create() -> Strong<DependencyObject> {
        create_content_control(TypeIndex(TYPE_CONTENTCONTROL))
    }

    /// The current `Content` value (default null).
    pub fn content(control: &DependencyObject) -> Value {
        control.get_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT))
    }

    /// Sets `Content` (`SetValue(ContentProperty, value)`).
    pub fn set_content(control: &DependencyObject, content: Value) -> Result<(), PropertyError> {
        control.set_value(PropertyIndex(PROP_CONTENTCONTROL_CONTENT), content)
    }
}

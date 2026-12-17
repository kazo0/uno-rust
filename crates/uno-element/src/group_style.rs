//! `Microsoft.UI.Xaml.Controls.GroupStyle`: how an `ItemsControl` presents a group (TMPL-05,
//! storage only).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/GroupStyle_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/GroupStyle.cs
//! Implements: Microsoft.UI.Xaml.Controls.GroupStyle
//!
//! A plain DependencyObject with `HeaderTemplate`, `HeaderTemplateSelector`,
//! `HeaderContainerStyle`, `ContainerStyle`, `ContainerStyleSelector`, `HidesIfEmpty` and
//! `Panel`. An `ItemsControl` keeps a collection of them (`ItemsControl::group_style`) and picks
//! one per level (`ItemsControl::group_style_for_level`, WinUI `GetGroupStyle`). They apply to
//! group headers only while `IsGrouping` is true; grouped data (`CollectionViewSource`,
//! `ICollectionViewGroup`) is Phase 7, so Phase 4 never generates a group header. WinUI's
//! `INotifyPropertyChanged` relay (`OnPropertyChanged2`) feeds the grouped generator and comes
//! with it.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_GROUPSTYLE_CONTAINERSTYLE, PROP_GROUPSTYLE_CONTAINERSTYLESELECTOR,
    PROP_GROUPSTYLE_HEADERCONTAINERSTYLE, PROP_GROUPSTYLE_HEADERTEMPLATE,
    PROP_GROUPSTYLE_HEADERTEMPLATESELECTOR, PROP_GROUPSTYLE_HIDESIFEMPTY, PROP_GROUPSTYLE_PANEL,
    TYPE_GROUPSTYLE,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

pub(crate) static GROUP_STYLE_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GROUPSTYLE),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

fn object(group_style: &DependencyObject, property: u32) -> Option<Strong<DependencyObject>> {
    match group_style.get_value(PropertyIndex(property)) {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

fn set_object(
    group_style: &DependencyObject,
    property: u32,
    value: Option<&Strong<DependencyObject>>,
) -> Result<(), PropertyError> {
    group_style.set_value(
        PropertyIndex(property),
        value.map_or(Value::Null, |value| Value::Object(value.clone())),
    )
}

/// Entry points for `Microsoft.UI.Xaml.Controls.GroupStyle`.
pub struct GroupStyle;

impl GroupStyle {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &GROUP_STYLE_VTABLE
    }

    /// A GroupStyle with every member unset.
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::with_type(TypeIndex(TYPE_GROUPSTYLE), &GROUP_STYLE_VTABLE)
    }

    /// `HeaderTemplate`.
    pub fn header_template(group_style: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(group_style, PROP_GROUPSTYLE_HEADERTEMPLATE)
    }

    /// Sets `HeaderTemplate`.
    pub fn set_header_template(
        group_style: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        set_object(group_style, PROP_GROUPSTYLE_HEADERTEMPLATE, template)
    }

    /// `HeaderTemplateSelector`.
    pub fn header_template_selector(group_style: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(group_style, PROP_GROUPSTYLE_HEADERTEMPLATESELECTOR)
    }

    /// Sets `HeaderTemplateSelector`.
    pub fn set_header_template_selector(
        group_style: &DependencyObject,
        selector: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        set_object(group_style, PROP_GROUPSTYLE_HEADERTEMPLATESELECTOR, selector)
    }

    /// `HeaderContainerStyle`.
    pub fn header_container_style(group_style: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(group_style, PROP_GROUPSTYLE_HEADERCONTAINERSTYLE)
    }

    /// Sets `HeaderContainerStyle`.
    pub fn set_header_container_style(
        group_style: &DependencyObject,
        style: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        set_object(group_style, PROP_GROUPSTYLE_HEADERCONTAINERSTYLE, style)
    }

    /// `ContainerStyle`.
    pub fn container_style(group_style: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(group_style, PROP_GROUPSTYLE_CONTAINERSTYLE)
    }

    /// Sets `ContainerStyle`.
    pub fn set_container_style(
        group_style: &DependencyObject,
        style: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        set_object(group_style, PROP_GROUPSTYLE_CONTAINERSTYLE, style)
    }

    /// `ContainerStyleSelector`.
    pub fn container_style_selector(group_style: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(group_style, PROP_GROUPSTYLE_CONTAINERSTYLESELECTOR)
    }

    /// Sets `ContainerStyleSelector`.
    pub fn set_container_style_selector(
        group_style: &DependencyObject,
        selector: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        set_object(group_style, PROP_GROUPSTYLE_CONTAINERSTYLESELECTOR, selector)
    }

    /// `Panel` (an `ItemsPanelTemplate`).
    pub fn panel(group_style: &DependencyObject) -> Option<Strong<DependencyObject>> {
        object(group_style, PROP_GROUPSTYLE_PANEL)
    }

    /// Sets `Panel`.
    pub fn set_panel(
        group_style: &DependencyObject,
        template: Option<&Strong<DependencyObject>>,
    ) -> Result<(), PropertyError> {
        set_object(group_style, PROP_GROUPSTYLE_PANEL, template)
    }

    /// `HidesIfEmpty`.
    pub fn hides_if_empty(group_style: &DependencyObject) -> bool {
        group_style.get_value(PropertyIndex(PROP_GROUPSTYLE_HIDESIFEMPTY)) == Value::Bool(true)
    }

    /// Sets `HidesIfEmpty`.
    pub fn set_hides_if_empty(group_style: &DependencyObject, hides: bool) -> Result<(), PropertyError> {
        group_style.set_value(PropertyIndex(PROP_GROUPSTYLE_HIDESIFEMPTY), Value::Bool(hides))
    }

    /// Whether `object` is a `GroupStyle`.
    pub fn is_group_style(object: &DependencyObject) -> bool {
        object.type_index() == TypeIndex(TYPE_GROUPSTYLE)
    }
}

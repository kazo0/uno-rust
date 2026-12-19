//! `Microsoft.UI.Xaml.Controls.NavigationViewTemplateSettings`: the calculated values the
//! NavigationView's template binds to (`CTRL-03`).
//!
//! Port of:
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewTemplateSettings.cpp
//!   winui@14364e6c src/controls/dev/NavigationView/NavigationViewTemplateSettings.h
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/NavigationView/NavigationViewTemplateSettings.Properties.cs
//! Implements: Microsoft.UI.Xaml.Controls.NavigationViewTemplateSettings
//!
//! A `*TemplateSettings` object holds read-only values the NavigationView computes for its
//! template (`PaneToggleButtonVisibility`, `BackButtonVisibility`, `OpenPaneLength`, ...). App
//! code cannot set them (`PropertyError::ReadOnly`); the owning NavigationView writes them
//! through the internal read-only setter (`set_value_internal`), so change notifications and
//! bindings such as `{Binding RelativeSource={RelativeSource TemplatedParent},
//! Path=TemplateSettings.BackButtonVisibility}` follow. Defaults are Uno's
//! `NavigationViewTemplateSettings.Properties.cs` metadata values.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_BACKBUTTONVISIBILITY,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_LEFTPANEVISIBILITY,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OPENPANELENGTH,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OVERFLOWBUTTONVISIBILITY,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_PANETOGGLEBUTTONVISIBILITY,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_PANETOGGLEBUTTONWIDTH,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_SINGLESELECTIONFOLLOWSFOCUS,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_SMALLERPANETOGGLEBUTTONWIDTH,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_TOPPADDING,
    PROP_NAVIGATIONVIEWTEMPLATESETTINGS_TOPPANEVISIBILITY, TYPE_NAVIGATIONVIEWTEMPLATESETTINGS,
};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};

use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;

/// `Visibility.Visible` (API-model enum value 0).
pub const VISIBLE: i64 = 0;
/// `Visibility.Collapsed` (API-model enum value 1).
pub const COLLAPSED: i64 = 1;

pub(crate) static NAVIGATION_VIEW_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_NAVIGATIONVIEWTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    default_value: Some(default_value),
    ..ClassVTable::EMPTY
};

/// The per-property metadata defaults (`NavigationViewTemplateSettings.Properties.cs`):
/// visibilities default `Collapsed` except `LeftPaneVisibility`/`PaneToggleButtonVisibility`
/// (`Visible`), and `OpenPaneLength` is 320.
fn default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_NAVIGATIONVIEWTEMPLATESETTINGS_BACKBUTTONVISIBILITY
        | PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OVERFLOWBUTTONVISIBILITY
        | PROP_NAVIGATIONVIEWTEMPLATESETTINGS_TOPPANEVISIBILITY => Some(Value::Enum(COLLAPSED)),
        PROP_NAVIGATIONVIEWTEMPLATESETTINGS_LEFTPANEVISIBILITY
        | PROP_NAVIGATIONVIEWTEMPLATESETTINGS_PANETOGGLEBUTTONVISIBILITY => Some(Value::Enum(VISIBLE)),
        PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OPENPANELENGTH => Some(Value::F64(320.0)),
        _ => None,
    }
}

fn f64_value(settings: &DependencyObject, property: u32) -> f64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn visibility_value(settings: &DependencyObject, property: u32) -> i64 {
    match settings.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => COLLAPSED,
    }
}

fn bool_value(settings: &DependencyObject, property: u32) -> bool {
    matches!(settings.get_value(PropertyIndex(property)), Value::Bool(true))
}

/// Entry points for `Microsoft.UI.Xaml.Controls.NavigationViewTemplateSettings`; instances are
/// `Strong<DependencyObject>`.
pub struct NavigationViewTemplateSettings;

impl NavigationViewTemplateSettings {
    /// The class vtable, for activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &NAVIGATION_VIEW_TEMPLATE_SETTINGS_VTABLE
    }

    /// A settings object with Uno's default values.
    pub fn create() -> Strong<DependencyObject> {
        DependencyObject::new(&NAVIGATION_VIEW_TEMPLATE_SETTINGS_VTABLE)
    }

    /// `BackButtonVisibility`.
    pub fn back_button_visibility(settings: &DependencyObject) -> i64 {
        visibility_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_BACKBUTTONVISIBILITY)
    }

    /// `LeftPaneVisibility`.
    pub fn left_pane_visibility(settings: &DependencyObject) -> i64 {
        visibility_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_LEFTPANEVISIBILITY)
    }

    /// `OpenPaneLength`.
    pub fn open_pane_length(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OPENPANELENGTH)
    }

    /// `OverflowButtonVisibility`.
    pub fn overflow_button_visibility(settings: &DependencyObject) -> i64 {
        visibility_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OVERFLOWBUTTONVISIBILITY)
    }

    /// `PaneToggleButtonVisibility`.
    pub fn pane_toggle_button_visibility(settings: &DependencyObject) -> i64 {
        visibility_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_PANETOGGLEBUTTONVISIBILITY)
    }

    /// `PaneToggleButtonWidth`.
    pub fn pane_toggle_button_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_PANETOGGLEBUTTONWIDTH)
    }

    /// `SingleSelectionFollowsFocus`.
    pub fn single_selection_follows_focus(settings: &DependencyObject) -> bool {
        bool_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_SINGLESELECTIONFOLLOWSFOCUS)
    }

    /// `SmallerPaneToggleButtonWidth`.
    pub fn smaller_pane_toggle_button_width(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_SMALLERPANETOGGLEBUTTONWIDTH)
    }

    /// `TopPadding`.
    pub fn top_padding(settings: &DependencyObject) -> f64 {
        f64_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_TOPPADDING)
    }

    /// `TopPaneVisibility`.
    pub fn top_pane_visibility(settings: &DependencyObject) -> i64 {
        visibility_value(settings, PROP_NAVIGATIONVIEWTEMPLATESETTINGS_TOPPANEVISIBILITY)
    }

    /// The owning NavigationView's write of `BackButtonVisibility` (read-only for app code).
    pub fn set_back_button_visibility(
        settings: &DependencyObject,
        value: i64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_BACKBUTTONVISIBILITY),
            Value::Enum(value),
        )
    }

    /// The owning NavigationView's write of `LeftPaneVisibility` (read-only for app code).
    pub fn set_left_pane_visibility(
        settings: &DependencyObject,
        value: i64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_LEFTPANEVISIBILITY),
            Value::Enum(value),
        )
    }

    /// The owning NavigationView's write of `OpenPaneLength` (read-only for app code).
    pub fn set_open_pane_length(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OPENPANELENGTH),
            Value::F64(value),
        )
    }

    /// The owning NavigationView's write of `OverflowButtonVisibility` (read-only for app code).
    pub fn set_overflow_button_visibility(
        settings: &DependencyObject,
        value: i64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_OVERFLOWBUTTONVISIBILITY),
            Value::Enum(value),
        )
    }

    /// The owning NavigationView's write of `PaneToggleButtonVisibility` (read-only for app code).
    pub fn set_pane_toggle_button_visibility(
        settings: &DependencyObject,
        value: i64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_PANETOGGLEBUTTONVISIBILITY),
            Value::Enum(value),
        )
    }

    /// The owning NavigationView's write of `PaneToggleButtonWidth` (read-only for app code).
    pub fn set_pane_toggle_button_width(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_PANETOGGLEBUTTONWIDTH),
            Value::F64(value),
        )
    }

    /// The owning NavigationView's write of `SingleSelectionFollowsFocus` (read-only for app code).
    pub fn set_single_selection_follows_focus(
        settings: &DependencyObject,
        value: bool,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_SINGLESELECTIONFOLLOWSFOCUS),
            Value::Bool(value),
        )
    }

    /// The owning NavigationView's write of `SmallerPaneToggleButtonWidth` (read-only for app code).
    pub fn set_smaller_pane_toggle_button_width(
        settings: &DependencyObject,
        value: f64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_SMALLERPANETOGGLEBUTTONWIDTH),
            Value::F64(value),
        )
    }

    /// The owning NavigationView's write of `TopPadding` (read-only for app code).
    pub fn set_top_padding(settings: &DependencyObject, value: f64) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_TOPPADDING),
            Value::F64(value),
        )
    }

    /// The owning NavigationView's write of `TopPaneVisibility` (read-only for app code).
    pub fn set_top_pane_visibility(
        settings: &DependencyObject,
        value: i64,
    ) -> Result<(), PropertyError> {
        settings.set_value_internal(
            PropertyIndex(PROP_NAVIGATIONVIEWTEMPLATESETTINGS_TOPPANEVISIBILITY),
            Value::Enum(value),
        )
    }
}

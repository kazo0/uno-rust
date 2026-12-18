//! `Microsoft.UI.Xaml.Application` (RES-05, D-01a): the thread-local `Current`, `Resources`,
//! `RequestedTheme` and `DebugSettings` (D-04a).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkApplication_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Application.cs
//! Implements: Microsoft.UI.Xaml.Application
//!
//! D-01a: the public surface matches the WinUI IDL (`Current`, `Resources`, `RequestedTheme`,
//! `DebugSettings`, `FocusVisualKind`, `HighContrastAdjustment`). There is no public
//! `ActualTheme`, `ActualThemeChanged` or `HighContrast`: the application-level actual theme and
//! high-contrast state are internal (the provider's base theme plus `RequestedTheme`) and drive
//! each element's `ActualTheme`.
//!
//! D-13: setting `Application.RequestedTheme` at runtime is allowed (Uno behaviour; WinUI
//! returns `E_NOT_SUPPORTED` after app.xaml has loaded) and drives the theme walk. The
//! deviation is recorded in `tracking/deviations/04-05-application-requested-theme-runtime-set.md`.
//! `Application.Resources` is the application-level dictionary seam `resource_resolver` reads.

use std::cell::RefCell;
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_APPLICATION_DEBUGSETTINGS, PROP_APPLICATION_REQUESTEDTHEME, PROP_APPLICATION_RESOURCES,
    TYPE_APPLICATION, TYPE_DEPENDENCYOBJECT,
};
use uno_props::{ClassVTable, DependencyObject, LocalValue, PropertyChange, PropertyError, Theme, Value};

use crate::debug_settings::DebugSettings;
use crate::framework_theming;
use crate::resource_dictionary::{ResourceDictionary, XamlLoadError, load_xaml_uri};

/// `Microsoft.UI.Xaml.ApplicationTheme.Light` (0).
pub const APPLICATION_THEME_LIGHT: i64 = 0;
/// `Microsoft.UI.Xaml.ApplicationTheme.Dark` (1).
pub const APPLICATION_THEME_DARK: i64 = 1;

static DEPENDENCY_OBJECT_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    ..ClassVTable::EMPTY
};

pub(crate) static APPLICATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_application),
    ..ClassVTable::EMPTY
};

thread_local! {
    static CURRENT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn create_application(type_index: TypeIndex) -> Strong<DependencyObject> {
    let application = DependencyObject::with_type(type_index, &APPLICATION_VTABLE);
    // A runtime `RequestedTheme` set drives the theme walk (D-13). The observer runs after the
    // store mutation with no borrow held.
    application.register_property_changed_callback(
        PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME),
        application_requested_theme_changed,
        std::ptr::null_mut(),
    );
    application
}

extern "C" fn application_requested_theme_changed(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const PropertyChange,
) {
    uno_props::theming::set_base_theme(framework_theming::effective_base_theme());
    framework_theming::notify_theme_changed_roots();
}

fn application_theme_to_theme(theme: i64) -> Theme {
    match theme {
        APPLICATION_THEME_DARK => Theme::Dark,
        _ => Theme::Light,
    }
}

/// Entry points for `Microsoft.UI.Xaml.Application`; instances are `Strong<DependencyObject>`.
pub struct Application;

impl Application {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &APPLICATION_VTABLE
    }

    /// `Application.Current`: the thread's application, created lazily on first access.
    pub fn current() -> Strong<DependencyObject> {
        CURRENT.with(|cell| {
            if let Some(application) = cell.borrow().as_ref() {
                return application.clone();
            }
            let application = create_application(TypeIndex(TYPE_APPLICATION));
            *cell.borrow_mut() = Some(application.clone());
            application
        })
    }

    /// The thread's application when one already exists (`FrameworkApplication::GetCurrentNoRef`);
    /// never creates one.
    pub fn existing() -> Option<Strong<DependencyObject>> {
        CURRENT.with(|cell| cell.borrow().clone())
    }

    /// `Application.Resources`: the application resource dictionary, created on first access.
    /// This is the application-level seam `resource_resolver` reads.
    pub fn resources() -> Strong<DependencyObject> {
        let application = Self::current();
        match application.get_value(PropertyIndex(PROP_APPLICATION_RESOURCES)) {
            Value::Object(dictionary) if ResourceDictionary::is_resource_dictionary(&dictionary) => {
                dictionary
            }
            _ => {
                let dictionary = ResourceDictionary::create();
                let _ = application.set_value(
                    PropertyIndex(PROP_APPLICATION_RESOURCES),
                    Value::Object(dictionary.clone()),
                );
                dictionary
            }
        }
    }

    /// Replaces `Application.Resources` with `dictionary` (a `ResourceDictionary`).
    pub fn set_resources(dictionary: &Strong<DependencyObject>) -> Result<(), PropertyError> {
        let application = Self::current();
        application.set_value(
            PropertyIndex(PROP_APPLICATION_RESOURCES),
            Value::Object(dictionary.clone()),
        )
    }

    /// The application's `Resources` when an `Application` already exists and has a dictionary
    /// (the resolver's fallback; never creates an `Application`).
    pub fn existing_resources() -> Option<Strong<DependencyObject>> {
        CURRENT.with(|cell| {
            let borrow = cell.borrow();
            let application = borrow.as_ref()?;
            match application.get_value(PropertyIndex(PROP_APPLICATION_RESOURCES)) {
                Value::Object(dictionary)
                    if ResourceDictionary::is_resource_dictionary(&dictionary) =>
                {
                    Some(dictionary)
                }
                _ => None,
            }
        })
    }

    /// `Application.RequestedTheme` (`ApplicationTheme`: `Light` = 0, `Dark` = 1).
    pub fn requested_theme() -> i64 {
        match Self::current().get_value(PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME)) {
            Value::Enum(theme) => theme,
            _ => APPLICATION_THEME_LIGHT,
        }
    }

    /// Sets `Application.RequestedTheme` at runtime (allowed per D-13, Uno behaviour) and walks
    /// the theme roots with the new effective theme.
    pub fn set_requested_theme(theme: i64) -> Result<(), PropertyError> {
        Self::current().set_value(
            PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME),
            Value::Enum(theme),
        )
    }

    /// `Application.DebugSettings`: the application's `DebugSettings`, created on first access.
    pub fn debug_settings() -> Strong<DependencyObject> {
        let application = Self::current();
        match application.get_value(PropertyIndex(PROP_APPLICATION_DEBUGSETTINGS)) {
            Value::Object(settings) if DebugSettings::is_debug_settings(&settings) => settings,
            _ => {
                let settings = DebugSettings::create();
                // `DebugSettings` is read-only in the model: store it through the internal
                // setter (F-6) so later reads return the same instance.
                let _ = application.set_value_internal(
                    PropertyIndex(PROP_APPLICATION_DEBUGSETTINGS),
                    Value::Object(settings.clone()),
                );
                settings
            }
        }
    }

    /// `Application.LoadComponent(uri)`: loads the XAML file at `uri` and returns its new root
    /// object, through the installed XAML loader seam (`install_xaml_loader`).
    pub fn load_component(uri: &str) -> Result<Strong<DependencyObject>, XamlLoadError> {
        load_xaml_uri(uri, None)
    }

    /// `Application.LoadComponent(component, uri)`: loads `uri` into the existing `component`
    /// (the `x:Class` pattern): the document root's members and children are applied to
    /// `component`, whose type must be the root element's type or derive from it.
    pub fn load_component_into(
        component: &Strong<DependencyObject>,
        uri: &str,
    ) -> Result<(), XamlLoadError> {
        load_xaml_uri(uri, Some(component)).map(drop)
    }

    /// The application-level requested theme when `RequestedTheme` was explicitly set at
    /// runtime, else `None` (follow the provider's base theme).
    pub fn explicit_requested_theme() -> Option<Theme> {
        CURRENT.with(|cell| {
            let borrow = cell.borrow();
            let application = borrow.as_ref()?;
            match application.read_local_value(PropertyIndex(PROP_APPLICATION_REQUESTEDTHEME)) {
                LocalValue::Value(Value::Enum(theme)) => Some(application_theme_to_theme(theme)),
                _ => None,
            }
        })
    }
}

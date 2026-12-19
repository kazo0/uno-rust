//! Focus-visual brush defaults from the Fluent theme resources (CTRL-01, plan 07-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/DependencyProperty.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_FocusVisuals.cs
//!
//! `FrameworkElement.FocusVisualPrimaryBrush`/`FocusVisualSecondaryBrush` default to the
//! `SystemControlFocusVisualPrimaryBrush`/`SystemControlFocusVisualSecondaryBrush` theme
//! resources of the element's theme (`CDependencyProperty::GetDefaultFocusVisualBrush`,
//! DependencyProperty.cpp:278-352). The Fluent dictionary is merged into the application
//! resources, as `<XamlControlsResources/>` is in every WinUI 3 App.xaml.

use std::ffi::c_void;
use std::rc::Rc;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{Border, ContentRoot, update_layout};
use uno_host::HostCallbacks;
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_FRAMEWORKELEMENT_ACTUALTHEME, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_FRAMEWORKELEMENT,
};
use uno_props::{DependencyObject, SolidColorBrush, Theme, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::{Color, SizeF};

/// `ElementTheme.Light` / `ElementTheme.Dark`.
const ELEMENT_LIGHT: i64 = 1;
const ELEMENT_DARK: i64 = 2;
/// `ApplicationTheme.Light` / `ApplicationTheme.Dark`.
const APP_LIGHT: i64 = 0;
const APP_DARK: i64 = 1;

extern "C" fn noop(_: *mut c_void) {}

/// Merges the Fluent dictionary into the application resources (once per thread).
fn install_fluent() {
    let dictionary = uno_theme_fluent::install().expect("Fluent theme install");
    let resources = Application::resources();
    if !ResourceDictionary::merged_dictionaries(&resources)
        .iter()
        .any(|merged| merged.ptr_eq(&dictionary))
    {
        ResourceDictionary::merge(&resources, &dictionary).expect("merge XamlControlsResources");
    }
}

fn brush(element: &DependencyObject, property: u32) -> Strong<DependencyObject> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => brush,
        other => panic!("not a brush: {other:?}"),
    }
}

fn color(brush: &DependencyObject) -> Color {
    SolidColorBrush::color(brush).expect("a SolidColorBrush")
}

fn argb(a: u8, r: u8, g: u8, b: u8) -> Color {
    Color { a, r, g, b }
}

/// `Application.Current.Resources[key]` under the application's theme.
fn app_resource(key: &str) -> Strong<DependencyObject> {
    match ResourceDictionary::lookup(&Application::resources(), &ResourceKey::string(key), Theme::Light, false) {
        Some(Value::Object(object)) => object,
        other => panic!("{key}: {other:?}"),
    }
}

fn plain_framework_element() -> Strong<DependencyObject> {
    let type_index = register_type(
        "Uno.ThemeFluent.FocusVisualTests.PlainFrameworkElement",
        TypeIndex(TYPE_FRAMEWORKELEMENT),
    )
    .or_else(|_| {
        uno_meta::metadata_api::type_by_name("Uno.ThemeFluent.FocusVisualTests.PlainFrameworkElement")
            .ok_or(())
    })
    .expect("PlainFrameworkElement");
    uno_element::activate_type(type_index).expect("instance")
}

fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    border.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH), Value::F64(width)).expect("Width");
    border.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HEIGHT), Value::F64(height)).expect("Height");
    border
}

/// A live root holding `content` (`WindowHelper.WindowContent` + `WaitForLoaded`).
struct Window {
    queue: DispatcherQueue,
    _root: Rc<ContentRoot>,
}

fn load(content: &Strong<DependencyObject>) -> Window {
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let root = Rc::new(ContentRoot::new());
    root.set_size(SizeF { width: 400.0, height: 400.0 });
    root.set_rasterization_scale(1.0);
    root.set_root_visual(Some(content.clone())).expect("root visual");
    update_layout(&root).expect("layout");
    queue.pump(0).expect("pump");
    Window { queue, _root: root }
}

/// `ThemeHelper.UseApplicationDarkTheme` / `UseApplicationLightTheme`.
struct AppTheme;

impl AppTheme {
    fn use_theme(theme: i64) -> AppTheme {
        Application::set_requested_theme(theme).expect("Application.RequestedTheme");
        AppTheme
    }
}

impl Drop for AppTheme {
    fn drop(&mut self) {
        let _ = Application::set_requested_theme(APP_LIGHT);
    }
}

fn actual_theme(element: &DependencyObject) -> Value {
    element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_ACTUALTHEME))
}

#[test]
fn when_primary_brush_default() {
    install_fluent();
    let element = plain_framework_element();
    let expected = app_resource("SystemControlFocusVisualPrimaryBrush");
    assert!(brush(&element, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH).ptr_eq(&expected));
}

#[test]
fn when_secondary_brush_default() {
    install_fluent();
    let element = plain_framework_element();
    let expected = app_resource("SystemControlFocusVisualSecondaryBrush");
    assert!(brush(&element, PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH).ptr_eq(&expected));
}

/// A Border with `RequestedTheme = element_theme` loaded under the application theme
/// `app_theme`; returns the focus brush color for `property`.
fn themed_border_brush(app_theme: i64, element_theme: i64, property: u32) -> Color {
    install_fluent();
    let _theme = AppTheme::use_theme(app_theme);
    let element = sized_border(100.0, 100.0);
    element
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(element_theme))
        .expect("RequestedTheme");
    let window = load(&element);
    window.queue.pump(0).expect("pump");
    assert!(actual_theme(&element) == Value::Enum(element_theme), "ActualTheme follows RequestedTheme");
    color(&brush(&element, property))
}

#[test]
fn when_element_requested_theme_light_app_dark_primary_brush_is_light() {
    let color = themed_border_brush(APP_DARK, ELEMENT_LIGHT, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH);
    assert_eq!(color, argb(0xE4, 0x00, 0x00, 0x00));
}

#[test]
fn when_element_requested_theme_dark_app_light_primary_brush_is_dark() {
    let color = themed_border_brush(APP_LIGHT, ELEMENT_DARK, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH);
    assert_eq!(color, argb(0xFF, 0xFF, 0xFF, 0xFF));
}

#[test]
fn when_element_requested_theme_light_app_dark_secondary_brush_is_light() {
    let color = themed_border_brush(APP_DARK, ELEMENT_LIGHT, PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH);
    assert_eq!(color, argb(0xB3, 0xFF, 0xFF, 0xFF));
}

#[test]
fn when_element_requested_theme_dark_app_light_secondary_brush_is_dark() {
    let color = themed_border_brush(APP_LIGHT, ELEMENT_DARK, PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH);
    assert_eq!(color, argb(0xB3, 0x00, 0x00, 0x00));
}

#[test]
fn when_child_inherits_parent_requested_theme_light_primary_brush_is_light() {
    install_fluent();
    let _theme = AppTheme::use_theme(APP_DARK);
    let parent = sized_border(100.0, 100.0);
    parent
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(ELEMENT_LIGHT))
        .expect("RequestedTheme");
    let child = sized_border(50.0, 50.0);
    parent.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(child.clone())).expect("Child");
    let _window = load(&parent);

    assert!(actual_theme(&child) == Value::Enum(ELEMENT_LIGHT));
    let brush = brush(&child, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH);
    assert_eq!(color(&brush), argb(0xE4, 0x00, 0x00, 0x00));
}

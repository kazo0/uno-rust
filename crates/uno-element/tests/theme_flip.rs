//! The element + brush theme-flip suite (RES-02, RES-05): `ActualTheme` / `ActualThemeChanged`,
//! element- and app-level `RequestedTheme` flips, live `ThemeResource` re-resolution on element
//! properties and property-held brushes, and `StaticResource` values staying put. All trees are
//! built from code (D-08, D-12); Uno XAML-built rows are translated with citations.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//!   winui@14364e6c src/dxaml/xcp/components/theming/ThemeResource.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.Theming.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Theming/Given_Element_Theme.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResolution.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_MergedAppResources_ThemeResource.cs

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use support::TestRoot;
use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_CHILD, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME,
    PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_TAG, PROP_PANEL_BACKGROUND,
    PROP_OBJECTKEYFRAME_KEYTIME, PROP_OBJECTKEYFRAME_VALUE, PROP_SOLIDCOLORBRUSH_COLOR,
    PROP_TEXTBLOCK_FOREGROUND,
};
use uno_props::events::{
    add_handler_record, remove_handler_record, RoutedEventArgs, RoutedEventHandlerFn,
};
use uno_props::{BaseSource, DependencyObject, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::framework_theming::{
    self, FixedSystemSettings, install_system_settings, notify_system_settings_changed,
    register_theme_root,
};
use uno_styling::{
    Application, ResourceDictionary, ResourceKey, ResourceScope, set_theme_resource,
    static_resource,
};
use uno_types::{Color, SizeF};

use uno_element::{
    Border, Canvas, ContentControl, Control, ControlTemplate, FrameworkElement, StackPanel,
    TemplateContext, TemplateFactory, TextBlock, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_anim::{DiscreteObjectKeyFrame, ObjectAnimationUsingKeyFrames, Storyboard};
use uno_element::buttons::{CheckBox, ToggleButton};

thread_local! {
    static THEME_EVENTS: RefCell<Vec<(usize, i64)>> = const { RefCell::new(Vec::new()) };
    static TAG_EVENTS: RefCell<Vec<(usize, Value)>> = const { RefCell::new(Vec::new()) };
}

const LIGHT: Color = Color {
    a: 0xFF,
    r: 0xAD,
    g: 0xD8,
    b: 0xE6,
};
const DARK: Color = Color {
    a: 0xFF,
    r: 0x00,
    g: 0x00,
    b: 0x8B,
};
const SUB_LIGHT: Color = Color {
    a: 0xFF,
    r: 0xFF,
    g: 0x00,
    b: 0x00,
};
const SUB_DARK: Color = Color {
    a: 0xFF,
    r: 0x00,
    g: 0x80,
    b: 0x00,
};
const STATIC_COLOR: Color = Color {
    a: 0xFF,
    r: 0x11,
    g: 0x22,
    b: 0x33,
};

fn color_value(color: Color) -> Value {
    Value::Struct(StructValue::Color(color))
}

fn provider(theme: Theme) -> std::sync::Arc<dyn framework_theming::SystemSettingsProvider> {
    std::sync::Arc::new(match theme {
        Theme::Dark => FixedSystemSettings::dark(),
        _ => FixedSystemSettings::light(),
    })
}

fn install_theme(theme: Theme) {
    install_system_settings(provider(theme));
}

fn themed_dictionary(light: Color, dark: Color) -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    for (theme_dictionary, color) in [(&light_dictionary, light), (&dark_dictionary, dark)] {
        ResourceDictionary::insert(theme_dictionary, "ThemedBrushColor".into(), color_value(color));
        ResourceDictionary::insert(theme_dictionary, "ThemedColor".into(), color_value(color));
    }
    ResourceDictionary::insert(&dictionary, "StaticColor".into(), color_value(STATIC_COLOR));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary).unwrap();
    dictionary
}

fn attach_resources(element: &Strong<DependencyObject>, dictionary: &Strong<DependencyObject>) {
    element
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(dictionary.clone()),
        )
        .expect("FrameworkElement.Resources accepts a ResourceDictionary");
}

fn attach_brush(element: &Strong<DependencyObject>, brush: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(PROP_PANEL_BACKGROUND), Value::Object(brush.clone()))
        .expect("Background accepts a Brush");
}

fn brush_color(brush: &DependencyObject) -> Color {
    match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
        Value::Struct(StructValue::Color(color)) => color,
        other => panic!("brush Color is not a Color: {other:?}"),
    }
}

/// A `SolidColorBrush` whose `Color` is the live ThemeResource `key`, parented to `owner` so the
/// lookup walks `owner`'s resources, attached as `owner`'s Background.
fn themed_brush(owner: &Strong<DependencyObject>, key: &str) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush.set_parent(Some(owner));
    attach_brush(owner, &brush);
    assert!(set_theme_resource(
        &brush,
        PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
        key,
        BaseSource::Local,
    ));
    brush
}

fn set_requested(element: &DependencyObject, theme: i64) {
    element
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME), Value::Enum(theme))
        .expect("RequestedTheme accepts ElementTheme");
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

extern "C" fn record_actual_theme(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let theme = FrameworkElement::actual_theme(sender);
    THEME_EVENTS.with(|events| events.borrow_mut().push((address(sender), theme)));
}

extern "C" fn record_tag(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let value = sender.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG));
    TAG_EVENTS.with(|events| events.borrow_mut().push((address(sender), value)));
}

fn on_actual_theme_changed(element: &Strong<DependencyObject>) -> uno_props::HandlerToken {
    add_handler_record(
        element,
        FrameworkElement::ACTUAL_THEME_CHANGED,
        record_actual_theme as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    )
}

fn theme_events() -> Vec<(usize, i64)> {
    THEME_EVENTS.with(|events| events.borrow_mut().drain(..).collect())
}

fn clear_theme_events() {
    THEME_EVENTS.with(|events| events.borrow_mut().clear());
}

// --- acceptance suite --------------------------------------------------------------------

/// Element-level `RequestedTheme` flips recolor only the flipped subtree and fire
/// `ActualThemeChanged` on its FrameworkElements.
#[test]
fn subtree_override_recolors_only_the_subtree() {
    install_theme(Theme::Light);
    let root = Canvas::create();
    attach_resources(&root, &themed_dictionary(LIGHT, DARK));
    let subtree = Canvas::create();
    let sibling = Canvas::create();
    support::append_child(&root, &subtree);
    support::append_child(&root, &sibling);
    let subtree_brush = themed_brush(&subtree, "ThemedBrushColor");
    let sibling_brush = themed_brush(&sibling, "ThemedBrushColor");
    register_theme_root(&root);
    notify_system_settings_changed();

    set_requested(&subtree, 2); // ElementTheme.Dark
    assert_eq!(brush_color(&subtree_brush), DARK);
    assert_eq!(brush_color(&sibling_brush), LIGHT, "the sibling subtree is untouched");

    let _token = on_actual_theme_changed(&sibling);
    clear_theme_events();
    set_requested(&subtree, 1); // ElementTheme.Light
    assert_eq!(brush_color(&subtree_brush), LIGHT);
    assert_eq!(brush_color(&sibling_brush), LIGHT);
    assert!(
        theme_events().is_empty(),
        "a sibling whose effective theme did not change raises nothing"
    );
}

/// App-level flip through the provider with `Application.RequestedTheme` unset recolors every
/// consumer, while a child with its own `RequestedTheme` override keeps it.
#[test]
fn app_level_flip_recolors_everything_and_keeps_element_override() {
    install_theme(Theme::Light);
    let root = Canvas::create();
    attach_resources(&root, &themed_dictionary(LIGHT, DARK));
    let plain_child = Canvas::create();
    let overridden_child = Canvas::create();
    support::append_child(&root, &plain_child);
    support::append_child(&root, &overridden_child);
    let root_brush = themed_brush(&root, "ThemedBrushColor");
    let plain_brush = themed_brush(&plain_child, "ThemedBrushColor");
    let overridden_brush = themed_brush(&overridden_child, "ThemedBrushColor");
    register_theme_root(&root);
    set_requested(&overridden_child, 1); // ElementTheme.Light override
    notify_system_settings_changed();
    assert_eq!(brush_color(&root_brush), LIGHT);
    assert_eq!(brush_color(&plain_brush), LIGHT);
    assert_eq!(brush_color(&overridden_brush), LIGHT);

    install_theme(Theme::Dark);
    notify_system_settings_changed();
    assert_eq!(brush_color(&root_brush), DARK);
    assert_eq!(brush_color(&plain_brush), DARK);
    assert_eq!(
        brush_color(&overridden_brush),
        LIGHT,
        "an element-level RequestedTheme override survives an app-level flip"
    );
    assert_eq!(FrameworkElement::actual_theme(&overridden_child), 1);
}

/// StaticResource values stay put across element- and app-level flips.
#[test]
fn static_resource_unchanged_on_element_and_app_flips() {
    install_theme(Theme::Light);
    let root = Canvas::create();
    attach_resources(&root, &themed_dictionary(LIGHT, DARK));
    let value = static_resource(&root, "StaticColor").expect("static resource");
    root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), value.clone())
        .unwrap();
    register_theme_root(&root);
    notify_system_settings_changed();
    set_requested(&root, 2);
    assert_eq!(root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), value);
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    assert_eq!(root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), value);
    set_requested(&root, 0);
    assert_eq!(root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), value);
}

// --- ported Given_Element_Theme rows -----------------------------------------------------

#[test]
fn requested_theme_default() {
    let border = Border::create();
    assert_eq!(
        border.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME)),
        Value::Enum(0)
    );
}

#[test]
fn actual_theme_matching_app_theme() {
    install_theme(Theme::Light);
    let border = Border::create();
    register_theme_root(&border);
    assert_eq!(FrameworkElement::actual_theme(&border), 1); // Light
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    assert_eq!(FrameworkElement::actual_theme(&border), 2); // Dark
}

#[test]
fn actual_theme_with_explicit_requested_theme() {
    install_theme(Theme::Dark);
    let border = Border::create();
    register_theme_root(&border);
    notify_system_settings_changed();
    assert_eq!(FrameworkElement::actual_theme(&border), 2);
    set_requested(&border, 1);
    assert_eq!(FrameworkElement::actual_theme(&border), 1);
    set_requested(&border, 0);
    assert_eq!(FrameworkElement::actual_theme(&border), 2);
}

#[test]
fn actual_theme_changed_called_with_requested_theme() {
    install_theme(Theme::Dark);
    let border = Border::create();
    register_theme_root(&border);
    notify_system_settings_changed();
    let _token = on_actual_theme_changed(&border);
    clear_theme_events();
    set_requested(&border, 2);
    assert!(theme_events().is_empty(), "setting the same theme fires nothing");
    set_requested(&border, 1);
    assert_eq!(theme_events().len(), 1);
    set_requested(&border, 0);
    assert_eq!(theme_events().len(), 1, "returning to Default fires once more");
}

// --- ported Given_ThemeResolution rows ---------------------------------------------------

#[test]
fn when_owner_theme_none_returns_ambient_not_ancestor() {
    install_theme(Theme::Light);
    let parent = Canvas::create();
    attach_resources(&parent, &themed_dictionary(LIGHT, DARK));
    let owner = Canvas::create();
    owner.set_parent(Some(&parent));
    // The parent has an established theme, the owner has none.
    set_requested(&parent, 2);
    assert_eq!(uno_props::theming::effective_theme(&owner), Theme::None);
    // Resolution consults the owner's own theme (None -> ambient base Light), not the ancestor.
    assert!(set_theme_resource(
        &owner,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        "ThemedColor",
        BaseSource::Local,
    ));
    assert_eq!(
        owner.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        color_value(LIGHT)
    );
}

#[test]
fn when_no_theme_anywhere_returns_app_fallback() {
    install_theme(Theme::Light);
    let owner = Canvas::create();
    assert_eq!(FrameworkElement::actual_theme(&owner), 1);
    assert_ne!(FrameworkElement::actual_theme(&owner), 0);
}

// --- ported Given_ElementTheme rows ------------------------------------------------------

#[test]
fn when_parent_has_requested_theme_dark_child_gets_dark_actual_theme() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 2);
    let child = Canvas::create();
    support::append_child(&parent, &child);
    root.set_content(&parent);
    assert_eq!(FrameworkElement::actual_theme(&child), 2);
}

#[test]
fn when_parent_requested_theme_changes_children_update() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 1);
    let child = Canvas::create();
    support::append_child(&parent, &child);
    root.set_content(&parent);
    assert_eq!(FrameworkElement::actual_theme(&child), 1);
    set_requested(&parent, 2);
    assert_eq!(FrameworkElement::actual_theme(&child), 2);
}

#[test]
fn when_explicit_child_theme_not_overridden_by_parent_change() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 1);
    let child = Canvas::create();
    set_requested(&child, 2);
    let grandchild = Canvas::create();
    support::append_child(&parent, &child);
    support::append_child(&child, &grandchild);
    root.set_content(&parent);
    assert_eq!(FrameworkElement::actual_theme(&child), 2);
    assert_eq!(FrameworkElement::actual_theme(&grandchild), 2);
    set_requested(&parent, 2);
    assert_eq!(FrameworkElement::actual_theme(&child), 2);
    assert_eq!(FrameworkElement::actual_theme(&grandchild), 2);
}

#[test]
fn when_child_clears_requested_theme_inherits_from_parent() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 1);
    let child = Canvas::create();
    set_requested(&child, 2);
    support::append_child(&parent, &child);
    root.set_content(&parent);
    assert_eq!(FrameworkElement::actual_theme(&child), 2);
    set_requested(&child, 0); // Default
    assert_eq!(FrameworkElement::actual_theme(&child), 1);
}

#[test]
fn when_theme_changes_actual_theme_changed_fires() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 1);
    let child = Canvas::create();
    support::append_child(&parent, &child);
    root.set_content(&parent);
    let _token = on_actual_theme_changed(&child);
    clear_theme_events();
    set_requested(&parent, 2);
    assert!(!theme_events().is_empty());
}

#[test]
fn when_theme_same_actual_theme_changed_not_fired() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 2);
    let child = Canvas::create();
    support::append_child(&parent, &child);
    root.set_content(&parent);
    let _token = on_actual_theme_changed(&child);
    clear_theme_events();
    set_requested(&parent, 2);
    assert!(theme_events().is_empty());
}

#[test]
fn when_element_has_explicit_theme_actual_theme_changed_fires_on_direct_change() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let element = Canvas::create();
    set_requested(&element, 1);
    root.set_content(&element);
    let _token = on_actual_theme_changed(&element);
    clear_theme_events();
    set_requested(&element, 2);
    assert!(!theme_events().is_empty());
}

#[test]
fn when_actual_theme_changed_fires_actual_theme_returns_new_value() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 1);
    let child = Canvas::create();
    support::append_child(&parent, &child);
    root.set_content(&parent);
    assert_eq!(FrameworkElement::actual_theme(&child), 1);
    let _token = on_actual_theme_changed(&child);
    clear_theme_events();
    set_requested(&parent, 2);
    let events = theme_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1, 2, "ActualTheme already reflects the new theme when raised");
}

#[test]
fn when_app_theme_changes_actual_theme_returns_new_value_in_handler() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    let child = Canvas::create();
    support::append_child(&parent, &child);
    root.set_content(&parent);
    let _token = on_actual_theme_changed(&child);
    clear_theme_events();
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    let events = theme_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1, 2);
}

#[test]
fn when_theme_resource_resolved_during_actual_theme_changed_returns_new_value() {
    install_theme(Theme::Light);
    let element = Canvas::create();
    attach_resources(&element, &themed_dictionary(LIGHT, DARK));
    assert!(set_theme_resource(
        &element,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        "ThemedColor",
        BaseSource::Local,
    ));
    register_theme_root(&element);
    notify_system_settings_changed();
    assert_eq!(element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), color_value(LIGHT));
    let token = add_handler_record(
        &element,
        FrameworkElement::ACTUAL_THEME_CHANGED,
        record_tag as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    TAG_EVENTS.with(|events| events.borrow_mut().clear());
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    let observed = TAG_EVENTS.with(|events| events.borrow_mut().clone());
    remove_handler_record(&element, token);
    assert_eq!(observed.len(), 1);
    assert_eq!(observed[0].1, color_value(DARK));
}

#[test]
fn when_element_has_dark_theme_uses_dark_resources() {
    install_theme(Theme::Light);
    let element = Canvas::create();
    attach_resources(&element, &themed_dictionary(LIGHT, DARK));
    let brush = themed_brush(&element, "ThemedBrushColor");
    set_requested(&element, 2);
    assert_eq!(brush_color(&brush), DARK);
}

#[test]
fn when_nested_themes_each_uses_own_resources() {
    install_theme(Theme::Light);
    let root = Canvas::create();
    attach_resources(&root, &themed_dictionary(LIGHT, DARK));
    let root_brush = themed_brush(&root, "ThemedBrushColor");
    let child = Canvas::create();
    support::append_child(&root, &child);
    attach_resources(&child, &themed_dictionary(SUB_LIGHT, SUB_DARK));
    let child_brush = themed_brush(&child, "ThemedBrushColor");
    set_requested(&root, 1);
    set_requested(&child, 2);
    assert_eq!(brush_color(&root_brush), LIGHT);
    assert_eq!(brush_color(&child_brush), SUB_DARK);
    set_requested(&child, 1);
    assert_eq!(brush_color(&root_brush), LIGHT);
    assert_eq!(brush_color(&child_brush), SUB_LIGHT);
}

#[test]
fn when_no_requested_theme_uses_app_theme() {
    install_theme(Theme::Dark);
    let element = Canvas::create();
    register_theme_root(&element);
    notify_system_settings_changed();
    assert_eq!(FrameworkElement::actual_theme(&element), 2);
}

#[test]
fn when_requested_theme_default_actual_theme_not_default() {
    install_theme(Theme::Light);
    let element = Canvas::create();
    set_requested(&element, 0);
    assert_ne!(FrameworkElement::actual_theme(&element), 0);
    assert_eq!(FrameworkElement::actual_theme(&element), 1);
}

#[test]
fn when_theme_changes_resources_update() {
    install_theme(Theme::Light);
    let root = Canvas::create();
    attach_resources(&root, &themed_dictionary(LIGHT, DARK));
    let brush = themed_brush(&root, "ThemedBrushColor");
    register_theme_root(&root);
    notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT);
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    assert_eq!(brush_color(&brush), DARK);
}

#[test]
fn when_parent_theme_changes_child_resources_update() {
    install_theme(Theme::Light);
    let root = Canvas::create();
    attach_resources(&root, &themed_dictionary(LIGHT, DARK));
    let child = Canvas::create();
    support::append_child(&root, &child);
    let child_brush = themed_brush(&child, "ThemedBrushColor");
    set_requested(&root, 1);
    assert_eq!(brush_color(&child_brush), LIGHT);
    set_requested(&root, 2);
    assert_eq!(brush_color(&child_brush), DARK);
}

#[test]
fn when_element_added_to_themed_parent_inherits_theme() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Canvas::create();
    set_requested(&parent, 2);
    root.set_content(&parent);
    let child = Canvas::create();
    support::append_child(&parent, &child);
    assert_eq!(FrameworkElement::actual_theme(&child), 2);
}

// --- ported Given_MergedAppResources_ThemeResource row -----------------------------------

#[test]
fn when_merged_app_resource_theme_resource_tracks_theme_change() {
    install_theme(Theme::Light);
    let application_resources = Application::resources();
    let merged = themed_dictionary(LIGHT, DARK);
    ResourceDictionary::merge(&application_resources, &merged).expect("merge app resources");

    let root = Canvas::create();
    let brush = SolidColorBrush::create();
    attach_brush(&root, &brush);
    assert!(set_theme_resource(
        &brush,
        PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
        "ThemedBrushColor",
        BaseSource::Local,
    ));
    register_theme_root(&root);
    notify_system_settings_changed();
    assert_eq!(brush_color(&brush), LIGHT);

    install_theme(Theme::Dark);
    notify_system_settings_changed();
    assert_eq!(brush_color(&brush), DARK);
}

// --- Criterion 2 in full: consumers inside an instantiated template (04-14, Pitfall 2) -------

/// A dictionary with a themed brush, a themed colour and a static colour, captured as the
/// template's definition scope.
fn template_theme_dictionary() -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    for (theme_dictionary, color) in [(&light_dictionary, LIGHT), (&dark_dictionary, DARK)] {
        let brush = SolidColorBrush::create();
        brush
            .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(color))
            .expect("brush Color");
        ResourceDictionary::insert(theme_dictionary, "ThemedBrush".into(), Value::Object(brush));
        ResourceDictionary::insert(theme_dictionary, "ThemedColor".into(), color_value(color));
    }
    ResourceDictionary::insert(&dictionary, "StaticColor".into(), color_value(STATIC_COLOR));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary).unwrap();
    dictionary
}

/// A code-built template with three live `ThemeResource` consumers, all resolved through the
/// template's definition scope:
/// - `RootBorder.Background` = `{ThemeResource ThemedBrush}` (a brush value);
/// - `PART_Border.Tag` = `{ThemeResource ThemedColor}` (a template part property);
/// - `PART_BrushHost.Background` = a property-held `SolidColorBrush` whose `Color` is
///   `{ThemeResource ThemedColor}` (Pitfall 1/2);
///   plus a one-shot `StaticResource` value on `RootBorder.Tag` that must never change.
fn template_theme_consumers(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("RootBorder");
    assert!(cx.set_theme_resource(
        &root,
        PropertyIndex(PROP_BORDER_BACKGROUND),
        "ThemedBrush",
        BaseSource::Local,
    ));
    let static_value = cx
        .lookup_resource(&root, &ResourceKey::string("StaticColor"))
        .expect("StaticColor resolves in the definition scope");
    root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), static_value)
        .expect("RootBorder.Tag");

    let part = Border::create();
    cx.register_name("PART_Border", &part).expect("PART_Border");
    assert!(cx.set_theme_resource(
        &part,
        PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
        "ThemedColor",
        BaseSource::Local,
    ));

    let brush_host = Border::create();
    cx.register_name("PART_BrushHost", &brush_host)
        .expect("PART_BrushHost");
    let brush = SolidColorBrush::create();
    brush.set_parent(Some(&brush_host));
    assert!(cx.set_theme_resource(
        &brush,
        PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
        "ThemedColor",
        BaseSource::Local,
    ));
    brush_host
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(brush.clone()),
        )
        .expect("PART_BrushHost.Background");

    // Parent the parts into the template tree (the namescope holds them weakly and the theme
    // walk reaches them as live children).
    part.set_value(
        PropertyIndex(PROP_BORDER_CHILD),
        Value::Object(brush_host),
    )
    .expect("PART_Border.Child");
    root.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(part))
        .expect("RootBorder.Child");
    root
}

struct TemplateConsumers {
    root: TestRoot,
    control: Strong<DependencyObject>,
    root_border: Strong<DependencyObject>,
    part: Strong<DependencyObject>,
    brush_host: Strong<DependencyObject>,
}

/// Builds the templated control, hosts it in a live test root, materialises the template and
/// returns the parts.
fn template_consumers_fixture() -> TemplateConsumers {
    let control = ContentControl::create();
    let template = ControlTemplate::create_with_scope(
        None,
        TemplateFactory::new(template_theme_consumers),
        ResourceScope::from_dictionary(template_theme_dictionary()),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    let root = TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    root.set_content(&control);
    root.layout().expect("layout");
    let root_border = Control::get_template_child(&control, "RootBorder").expect("RootBorder");
    let part = Control::get_template_child(&control, "PART_Border").expect("PART_Border");
    let brush_host =
        Control::get_template_child(&control, "PART_BrushHost").expect("PART_BrushHost");
    TemplateConsumers {
        root,
        control,
        root_border,
        part,
        brush_host,
    }
}

fn background_color(element: &DependencyObject) -> Color {
    match element.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) {
        Value::Object(brush) => brush_color(&brush),
        other => panic!("Background is not a brush: {other:?}"),
    }
}

fn tag_color(element: &DependencyObject) -> Color {
    match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)) {
        Value::Struct(StructValue::Color(color)) => color,
        other => panic!("Tag is not a Color: {other:?}"),
    }
}

fn assert_template_consumers(consumers: &TemplateConsumers, expected: Color) {
    assert_eq!(
        background_color(&consumers.root_border),
        expected,
        "RootBorder.Background (ThemeResource brush) recolors"
    );
    assert_eq!(
        tag_color(&consumers.part),
        expected,
        "PART_Border.Tag (template part ThemeResource value) recolors"
    );
    assert_eq!(
        background_color(&consumers.brush_host),
        expected,
        "PART_BrushHost.Background (property-held brush Color ThemeResource) recolors"
    );
    assert_eq!(
        tag_color(&consumers.root_border),
        STATIC_COLOR,
        "StaticResource-valued property is unchanged"
    );
}

/// Criterion 2, app-level path: flipping the base theme through the provider recolors every
/// consumer inside the already-instantiated template (brush value, template part property and
/// property-held brush), leaves StaticResource untouched, fires ActualThemeChanged on the
/// templated control, and records nothing in strict mode (D-06).
#[test]
fn template_internal_theme_resources_recolor_on_app_flip() {
    support::strict::strict_clean(|| {
        install_theme(Theme::Light);
        let consumers = template_consumers_fixture();
        assert_template_consumers(&consumers, LIGHT);
        let _token = on_actual_theme_changed(&consumers.control);
        clear_theme_events();

        install_theme(Theme::Dark);
        notify_system_settings_changed();
        assert_template_consumers(&consumers, DARK);
        let events = theme_events();
        assert!(
            events
                .iter()
                .any(|(ptr, theme)| *ptr == address(&consumers.control) && *theme == 2),
            "ActualThemeChanged fired on the templated control with the new theme: {events:?}"
        );

        install_theme(Theme::Light);
        notify_system_settings_changed();
        assert_template_consumers(&consumers, LIGHT);
        let events = theme_events();
        assert!(
            events
                .iter()
                .any(|(ptr, theme)| *ptr == address(&consumers.control) && *theme == 1),
            "ActualThemeChanged fired again returning to Light: {events:?}"
        );
        let _ = &consumers.root;
    });
}

/// Criterion 2, element-level path: the templated control's own `RequestedTheme` recolors the
/// template-internal brush and template-part consumers, fires ActualThemeChanged, and keeps
/// StaticResource unchanged; a subsequent app-level flip respects the element override. Strict
/// mode records nothing (D-06).
#[test]
fn brush_and_template_consumers_recolor_on_element_flip() {
    support::strict::strict_clean(|| {
        install_theme(Theme::Light);
        let consumers = template_consumers_fixture();
        assert_template_consumers(&consumers, LIGHT);
        let _token = on_actual_theme_changed(&consumers.control);
        clear_theme_events();

        set_requested(&consumers.control, 2); // ElementTheme.Dark
        assert_template_consumers(&consumers, DARK);
        let events = theme_events();
        assert!(
            events
                .iter()
                .any(|(ptr, theme)| *ptr == address(&consumers.control) && *theme == 2),
            "ActualThemeChanged fired on the element-level flip: {events:?}"
        );

        set_requested(&consumers.control, 1); // ElementTheme.Light
        assert_template_consumers(&consumers, LIGHT);
        assert!(!theme_events().is_empty(), "ActualThemeChanged fired returning to Light");

        // Back to Default: the application base theme applies again, and an app flip then
        // recolors the template-internal consumers under the Default element.
        set_requested(&consumers.control, 0);
        assert_template_consumers(&consumers, LIGHT);
        install_theme(Theme::Dark);
        notify_system_settings_changed();
        assert_template_consumers(&consumers, DARK);
        let _ = &consumers.root;
    });
}

// --- Ported Given_ElementTheme rows (uno@2644c82a6f
// src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs) -------------------------
// XAML-built rows are translated to code-built trees (D-12); rows needing XamlReader, Fluent
// control styles, Popup/Flyout or later-phase controls are dispositioned in the inventory.

fn actual(element: &DependencyObject) -> i64 {
    FrameworkElement::actual_theme(element)
}

fn link(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    Border::set_child(parent, Some(child)).expect("Border.Child");
}

#[test]
fn when_parent_has_requested_theme_light_child_gets_light_actual_theme() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Border::create();
    set_requested(&parent, 1);
    let child = Border::create();
    link(&parent, &child);
    root.set_content(&parent);
    assert_eq!(actual(&child), 1);
}

#[test]
fn when_grandparent_has_requested_theme_grandchild_inherits() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let grandparent = Border::create();
    set_requested(&grandparent, 2);
    let parent = Border::create();
    let child = Border::create();
    link(&grandparent, &parent);
    link(&parent, &child);
    root.set_content(&grandparent);
    assert_eq!(actual(&parent), 2);
    assert_eq!(actual(&child), 2);
}

#[test]
fn when_parent_light_child_dark_grandchild_gets_dark() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Border::create();
    set_requested(&parent, 1);
    let child = Border::create();
    set_requested(&child, 2);
    let grandchild = Border::create();
    link(&parent, &child);
    link(&child, &grandchild);
    root.set_content(&parent);
    assert_eq!(actual(&parent), 1);
    assert_eq!(actual(&child), 2);
    assert_eq!(actual(&grandchild), 2);
}

#[test]
fn when_multiple_nested_theme_boundaries() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let root_border = Border::create();
    set_requested(&root_border, 2);
    let child1 = Border::create();
    set_requested(&child1, 1);
    let child2 = Border::create();
    set_requested(&child2, 2);
    let leaf = Border::create();
    link(&root_border, &child1);
    link(&child1, &child2);
    link(&child2, &leaf);
    root.set_content(&root_border);
    assert_eq!(actual(&root_border), 2);
    assert_eq!(actual(&child1), 1);
    assert_eq!(actual(&child2), 2);
    assert_eq!(actual(&leaf), 2);
}

#[test]
fn when_subtree_added_to_themed_parent_all_inherit() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Border::create();
    set_requested(&parent, 2);
    root.set_content(&parent);
    let child = Border::create();
    let grandchild = Border::create();
    link(&child, &grandchild);
    link(&parent, &child);
    root.pump();
    assert_eq!(actual(&child), 2);
    assert_eq!(actual(&grandchild), 2);
}

#[test]
fn when_panel_with_multiple_children_all_inherit_theme() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let panel = StackPanel::create();
    set_requested(&panel, 2);
    let child1 = Border::create();
    let child2 = Border::create();
    let child3 = Border::create();
    support::append_child(&panel, &child1);
    support::append_child(&panel, &child2);
    support::append_child(&panel, &child3);
    root.set_content(&panel);
    assert_eq!(actual(&child1), 2);
    assert_eq!(actual(&child2), 2);
    assert_eq!(actual(&child3), 2);
}

#[test]
fn when_only_some_children_have_explicit_theme() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let panel = StackPanel::create();
    set_requested(&panel, 1);
    let child1 = Border::create();
    let child2 = Border::create();
    set_requested(&child2, 2);
    let child3 = Border::create();
    support::append_child(&panel, &child1);
    support::append_child(&panel, &child2);
    support::append_child(&panel, &child3);
    root.set_content(&panel);
    assert_eq!(actual(&child1), 1);
    assert_eq!(actual(&child2), 2);
    assert_eq!(actual(&child3), 1);
}

#[test]
fn when_sibling_has_different_theme_no_interference() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = StackPanel::create();
    let light_sibling = Border::create();
    set_requested(&light_sibling, 1);
    let dark_sibling = Border::create();
    set_requested(&dark_sibling, 2);
    support::append_child(&parent, &light_sibling);
    support::append_child(&parent, &dark_sibling);
    root.set_content(&parent);
    assert_eq!(actual(&light_sibling), 1);
    assert_eq!(actual(&dark_sibling), 2);
}

#[test]
fn when_multiple_siblings_with_subtrees_each_uses_own_theme() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = StackPanel::create();
    let light_subtree = Border::create();
    set_requested(&light_subtree, 1);
    let light_child = Border::create();
    link(&light_subtree, &light_child);
    let dark_subtree = Border::create();
    set_requested(&dark_subtree, 2);
    let dark_child = Border::create();
    link(&dark_subtree, &dark_child);
    support::append_child(&parent, &light_subtree);
    support::append_child(&parent, &dark_subtree);
    root.set_content(&parent);
    assert_eq!(actual(&light_subtree), 1);
    assert_eq!(actual(&light_child), 1);
    assert_eq!(actual(&dark_subtree), 2);
    assert_eq!(actual(&dark_child), 2);
}

#[test]
fn when_deep_nesting_with_multiple_theme_boundaries() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let level1 = Border::create();
    set_requested(&level1, 1);
    let level2 = Border::create();
    set_requested(&level2, 2);
    let level3 = Border::create();
    set_requested(&level3, 1);
    let level4 = Border::create();
    set_requested(&level4, 2);
    let deep_child = Border::create();
    link(&level1, &level2);
    link(&level2, &level3);
    link(&level3, &level4);
    link(&level4, &deep_child);
    root.set_content(&level1);
    assert_eq!(actual(&level1), 1);
    assert_eq!(actual(&level2), 2);
    assert_eq!(actual(&level3), 1);
    assert_eq!(actual(&level4), 2);
    assert_eq!(actual(&deep_child), 2);
}

#[test]
fn when_theme_boundary_changes_dynamically() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let root_border = Border::create();
    set_requested(&root_border, 1);
    let middle = Border::create();
    let child = Border::create();
    link(&root_border, &middle);
    link(&middle, &child);
    root.set_content(&root_border);
    assert_eq!(actual(&middle), 1);
    assert_eq!(actual(&child), 1);

    set_requested(&middle, 2);
    assert_eq!(actual(&middle), 2);
    assert_eq!(actual(&child), 2);

    set_requested(&middle, 0);
    assert_eq!(actual(&middle), 1);
    assert_eq!(actual(&child), 1);
}

#[test]
fn when_parent_theme_changes_and_child_has_explicit_theme_grandchild_uses_child_theme() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let root_border = Border::create();
    set_requested(&root_border, 1);
    let child = Border::create();
    set_requested(&child, 2);
    let grandchild = Border::create();
    link(&root_border, &child);
    link(&child, &grandchild);
    root.set_content(&root_border);
    assert_eq!(actual(&grandchild), 2);

    set_requested(&root_border, 2);
    assert_eq!(actual(&grandchild), 2);

    set_requested(&child, 1);
    assert_eq!(actual(&grandchild), 1);
}

#[test]
fn when_subtree_with_theme_boundary_added_dynamically() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let root_border = Border::create();
    set_requested(&root_border, 1);
    root.set_content(&root_border);

    let subtree = Border::create();
    set_requested(&subtree, 2);
    let subtree_child = Border::create();
    link(&subtree, &subtree_child);
    link(&root_border, &subtree);
    root.pump();
    assert_eq!(actual(&root_border), 1);
    assert_eq!(actual(&subtree), 2);
    assert_eq!(actual(&subtree_child), 2);
}

#[test]
fn when_same_theme_notify_theme_changed_early_outs() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Border::create();
    set_requested(&parent, 2);
    let child = Border::create();
    link(&parent, &child);
    root.set_content(&parent);
    assert_eq!(actual(&child), 2);
    let _token = on_actual_theme_changed(&child);
    clear_theme_events();

    set_requested(&parent, 2); // same theme again
    assert!(theme_events().is_empty(), "a same-theme write raises nothing");
    assert_eq!(actual(&child), 2);
}

thread_local! {
    static OBSERVED_CHILD_THEME: RefCell<Option<i64>> = const { RefCell::new(None) };
    static WATCHED_CHILD: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static SENTINEL_OBSERVED: RefCell<Vec<(i64, Value)>> = const { RefCell::new(Vec::new()) };
}

extern "C" fn record_child_theme(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let theme = WATCHED_CHILD.with(|child| {
        child
            .borrow()
            .as_ref()
            .map(|child| FrameworkElement::actual_theme(child))
    });
    OBSERVED_CHILD_THEME.with(|observed| *observed.borrow_mut() = theme);
}

extern "C" fn record_sentinel(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    let theme = FrameworkElement::actual_theme(sender);
    let key = ResourceKey::string("SentinelColor");
    let resolved = uno_styling::lookup(
        sender,
        &key,
        if theme == 2 { Theme::Dark } else { Theme::Light },
        false,
    )
    .unwrap_or(Value::Null);
    SENTINEL_OBSERVED.with(|observed| observed.borrow_mut().push((theme, resolved)));
}

#[test]
fn when_actual_theme_changed_fires_after_children_updated() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Border::create();
    set_requested(&parent, 1);
    let child = Border::create();
    link(&parent, &child);
    root.set_content(&parent);
    WATCHED_CHILD.with(|watched| *watched.borrow_mut() = Some(child.clone()));
    OBSERVED_CHILD_THEME.with(|observed| *observed.borrow_mut() = None);
    add_handler_record(
        &parent,
        FrameworkElement::ACTUAL_THEME_CHANGED,
        record_child_theme as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );

    set_requested(&parent, 2);
    WATCHED_CHILD.with(|watched| *watched.borrow_mut() = None);
    let observed = OBSERVED_CHILD_THEME.with(|observed| *observed.borrow());
    assert_eq!(
        observed,
        Some(2),
        "the child already carries the new theme when the parent's event fires"
    );
}

#[test]
fn when_child_has_explicit_requested_theme_parent_theme_walk_still_reaches_it() {
    install_theme(Theme::Light);
    let root = TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let parent = Border::create();
    set_requested(&parent, 1);
    let child = Border::create();
    set_requested(&child, 2);
    let grandchild = uno_element::TextBlock::create();
    link(&parent, &child);
    link(&child, &grandchild);
    root.set_content(&parent);
    assert_eq!(actual(&parent), 1);
    assert_eq!(actual(&child), 2);
    assert_eq!(actual(&grandchild), 2);

    set_requested(&parent, 2);
    assert_eq!(actual(&child), 2);
    assert_eq!(actual(&grandchild), 2);

    set_requested(&parent, 1);
    assert_eq!(actual(&child), 2);
    assert_eq!(actual(&grandchild), 2);
}

#[test]
fn when_app_theme_changes_theme_resource_resolved_during_event_returns_new_value() {
    install_theme(Theme::Light);
    let element = Border::create();
    let dictionary = ResourceDictionary::create();
    let light_dictionary = ResourceDictionary::create();
    let dark_dictionary = ResourceDictionary::create();
    let white = Color {
        a: 0xFF,
        r: 0xFF,
        g: 0xFF,
        b: 0xFF,
    };
    let black = Color {
        a: 0xFF,
        r: 0x00,
        g: 0x00,
        b: 0x00,
    };
    ResourceDictionary::insert(&light_dictionary, "SentinelColor".into(), color_value(white));
    ResourceDictionary::insert(&dark_dictionary, "SentinelColor".into(), color_value(black));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light_dictionary).unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark_dictionary).unwrap();
    attach_resources(&element, &dictionary);
    register_theme_root(&element);
    notify_system_settings_changed();
    assert_eq!(actual(&element), 1, "starts Light");

    add_handler_record(
        &element,
        FrameworkElement::ACTUAL_THEME_CHANGED,
        record_sentinel as RoutedEventHandlerFn,
        std::ptr::null_mut(),
        None,
        false,
    );
    SENTINEL_OBSERVED.with(|observed| observed.borrow_mut().clear());
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    let observed = SENTINEL_OBSERVED.with(|observed| observed.borrow().clone());
    assert_eq!(
        observed,
        vec![(2, color_value(black))],
        "the handler sees ActualTheme Dark and resolves the Dark dictionary value"
    );
}

// --- 08-36: the default text brush refreeze on a theme change (A11Y-02, G4) ------------------

const HIGH_CONTRAST_TEXT: Color = Color {
    a: 0xFF,
    r: 0xFF,
    g: 0xFF,
    b: 0x00,
};

/// Application theme dictionaries with a distinct `DefaultTextForegroundThemeBrush` for Light,
/// Dark and HighContrast (the keys `CCoreServices::GetDefaultTextBrush` and
/// `NotifyThemeChangedForInheritedProperties` look up).
fn install_default_text_brushes(light: Color, dark: Color, high_contrast: Color) {
    let dictionary = ResourceDictionary::create();
    for (name, color) in [("Light", light), ("Dark", dark), ("HighContrast", high_contrast)] {
        let theme_dictionary = ResourceDictionary::create();
        let brush = SolidColorBrush::create();
        brush
            .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(color))
            .unwrap();
        ResourceDictionary::insert(
            &theme_dictionary,
            "DefaultTextForegroundThemeBrush".into(),
            Value::Object(brush),
        );
        ResourceDictionary::add_theme_dictionary(&dictionary, name, theme_dictionary).unwrap();
    }
    ResourceDictionary::merge(&Application::resources(), &dictionary).expect("merge app resources");
}

fn text_foreground(text: &DependencyObject) -> Color {
    match text.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)) {
        Value::Object(brush) => brush_color(&brush),
        other => panic!("TextBlock.Foreground is not a brush: {other:?}"),
    }
}

thread_local! {
    static FOREGROUND_CHANGES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

extern "C" fn count_foreground_change(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const uno_props::PropertyChange,
) {
    FOREGROUND_CHANGES.with(|count| count.set(count.get() + 1));
}

fn high_contrast_provider() -> std::sync::Arc<dyn framework_theming::SystemSettingsProvider> {
    std::sync::Arc::new(FixedSystemSettings {
        high_contrast: true,
        ..FixedSystemSettings::dark()
    })
}

/// A live Light -> HighContrast -> Light -> Dark switch through the host settings path re-freezes
/// the theme's `DefaultTextForegroundThemeBrush` at the theme root before the walk
/// (`CCoreServices::NotifyThemeChange`, xcpcore.cpp:7763-7774;
/// `CFrameworkElement::NotifyThemeChangedForInheritedProperties`, framework.cpp:3386-3452): a
/// TextBlock without its own Foreground re-inherits the new brush and is notified
/// (`MarkInheritedPropertyDirty`), so its text redraws in the HighContrast window text colour
/// instead of keeping the Light brush. A TextBlock with a local Foreground keeps it.
#[test]
fn live_high_contrast_switch_updates_default_text_foreground() {
    install_theme(Theme::Light);
    install_default_text_brushes(LIGHT, DARK, HIGH_CONTRAST_TEXT);
    let root = StackPanel::create();
    let text = TextBlock::create();
    let local = TextBlock::create();
    let local_brush = SolidColorBrush::create();
    local_brush
        .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(STATIC_COLOR))
        .unwrap();
    local
        .set_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND), Value::Object(local_brush))
        .unwrap();
    support::append_child(&root, &text);
    support::append_child(&root, &local);
    register_theme_root(&root);
    notify_system_settings_changed();
    assert_eq!(text_foreground(&text), LIGHT, "Light default text brush");

    text.register_property_changed_callback(
        PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
        count_foreground_change,
        std::ptr::null_mut(),
    );
    install_system_settings(high_contrast_provider());
    notify_system_settings_changed();
    assert_eq!(text_foreground(&text), HIGH_CONTRAST_TEXT, "HighContrast default text brush");
    assert!(
        FOREGROUND_CHANGES.with(std::cell::Cell::get) >= 1,
        "the TextBlock is notified that its inherited Foreground changed"
    );
    assert_eq!(text_foreground(&local), STATIC_COLOR, "a local Foreground is kept");

    install_theme(Theme::Light);
    notify_system_settings_changed();
    assert_eq!(text_foreground(&text), LIGHT, "back to the Light default text brush");
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    assert_eq!(text_foreground(&text), DARK, "Dark default text brush");
}

/// WinUI `TextSelectionManager::GetSelectionHighlightRegion` and
/// `CTextSelectionGripper::CheckAndAdjustStrokeColor` use system brushes in high contrast.
#[test]
fn live_high_contrast_selection_and_grippers_follow_system_colors() {
    use uno_element::{Popup, UIElement, VisualTreeHelper, text_editing::text_selection, window_input};
    use uno_gfx::DrawingFactory;
    use uno_gfx_skia::SkiaDrawingFactory;
    use uno_host::input_event::{
        InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE,
        UNO_INPUT_FLAG_PRIMARY,
    };
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_MARGIN, PROP_SHAPE_FILL, PROP_TEXTBLOCK_FONTSIZE,
        PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED, PROP_TEXTBLOCK_SELECTIONHIGHLIGHTCOLOR,
    };

    let white = Color { a: 255, r: 255, g: 255, b: 255 };
    let black = Color { a: 255, r: 0, g: 0, b: 0 };
    let palette = |highlight, text, window| {
        install_system_settings(std::sync::Arc::new(FixedSystemSettings {
            high_contrast: true,
            palette: vec![
                ("SystemColorHighlightColor", highlight),
                ("SystemColorHighlightTextColor", text),
                ("SystemColorWindowColor", window),
                ("SystemColorWindowTextColor", SUB_LIGHT),
            ],
            ..FixedSystemSettings::light()
        }));
        notify_system_settings_changed();
    };

    support::install_committed_fonts();
    palette(white, black, DARK);
    let root = TestRoot::new(SizeF { width: 200.0, height: 100.0 }, 1.0);
    let block = TextBlock::create();
    TextBlock::set_text(&block, Value::Str("HHHH".into())).unwrap();
    support::set_f64(&block, PROP_TEXTBLOCK_FONTSIZE, 32.0);
    support::set_thickness(&block, PROP_FRAMEWORKELEMENT_MARGIN, uno_types::Thickness {
        left: 20.0, top: 10.0, right: 0.0, bottom: 0.0,
    });
    block.set_value(PropertyIndex(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED), Value::Bool(true)).unwrap();
    let highlight = PropertyIndex(PROP_TEXTBLOCK_SELECTIONHIGHLIGHTCOLOR);
    block.set_value(highlight, solid_brush(white)).unwrap();
    root.set_content(&block);
    root.layout().unwrap();
    root.pump();

    let flags = UNO_INPUT_FLAG_PRIMARY | UNO_INPUT_FLAG_IN_RANGE;
    for (kind, ts, flags) in [
        (InputKind::PointerDown, 1_000_000, flags | UNO_INPUT_FLAG_IN_CONTACT),
        (InputKind::PointerUp, 21_000_000, flags),
    ] {
        let event = InputEvent::new(kind, ts)
            .with_pointer(7, PointerDeviceKind::Touch, 36.0, 26.0)
            .with_flags(flags);
        window_input(&root.content_root(), &event).unwrap();
    }
    root.pump();
    root.layout().unwrap();
    let handles = VisualTreeHelper::get_open_popups_for_xaml_root(&root.content_root().xaml_root());
    assert_eq!(handles.len(), 2);

    let factory = SkiaDrawingFactory::load_default().unwrap();
    let check = |background: Color, foreground: Color, stroke: Color, fill: Color| {
        assert_eq!(text_selection::selected_text(&block), "HHHH");
        assert!(text_selection::is_selection_rendered(&block));
        let snapshot = uno_element::composition_target::frame(&root.content_root(), &factory, 0).unwrap();
        let (width, height) = snapshot.size_px;
        let mut target = factory.create_software_target(width, height).unwrap();
        uno_composition::frame_snapshot::replay(&snapshot, target.session());
        let pixels = target.read_pixels();
        let pixel = |x: u32, y: u32| {
            let i = ((y * width + x) * 4) as usize;
            Color::from_argb(pixels[i + 3], pixels[i], pixels[i + 1], pixels[i + 2])
        };
        // Sample above the capitals, then inside them, clear of the handles and focus outline.
        assert_eq!(pixel(32, 15), background, "selection background");
        assert!(
            (15..40).any(|y| (25..95).any(|x| pixel(x, y) == foreground)),
            "missing selection foreground {foreground}"
        );
        for handle in &handles {
            assert!(Popup::is_open(handle));
            let grid = Popup::child(handle).unwrap();
            let matrix = UIElement::transform_to_visual(&grid, None);
            let size = UIElement::render_size(&grid);
            let x = matrix.offset_x as u32;
            let y = (matrix.offset_y + f64::from(size.height - size.width / 2.0)) as u32;
            assert_eq!(pixel(x + 2, y), stroke, "ring");
            assert_eq!(pixel(x + 8, y), fill, "thumb");
            // The stem is collapsed until the user starts a drag.
            let stem = VisualTreeHelper::get_child(&grid, 0).unwrap();
            let Value::Object(brush) = stem.get_value(PropertyIndex(PROP_SHAPE_FILL)) else {
                panic!("missing stem brush");
            };
            assert_eq!(brush_color(&brush), stroke, "stem");
        }
    };
    check(white, black, white, DARK);
    palette(DARK, LIGHT, STATIC_COLOR);
    check(DARK, LIGHT, DARK, STATIC_COLOR);
    block.clear_value(highlight).unwrap();
    check(DARK, LIGHT, DARK, STATIC_COLOR);
    block.set_value(highlight, solid_brush(SUB_DARK)).unwrap();
    install_theme(Theme::Light);
    notify_system_settings_changed();
    let blue = Color::from_argb(255, 0, 120, 215);
    check(SUB_DARK, white, blue, white);
    block.clear_value(highlight).unwrap();
    check(Color::from_argb(255, 0, 120, 212), white, blue, white);
}

/// An element with its own `RequestedTheme` freezes its theme's default text brush at its level
/// (`CFrameworkElement::NotifyThemeChangedCore`, framework.cpp:3299-3308), so its subtree does not
/// inherit the app theme's brush frozen at the root; clearing it unfreezes
/// (`OnRequestedThemeChanged`, framework.cpp:3517-3520).
#[test]
fn requested_theme_subtree_freezes_its_own_default_text_foreground() {
    install_theme(Theme::Light);
    install_default_text_brushes(LIGHT, DARK, HIGH_CONTRAST_TEXT);
    let root = StackPanel::create();
    let subtree = Border::create();
    let text = TextBlock::create();
    support::append_child(&root, &subtree);
    subtree
        .set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(text.clone()))
        .unwrap();
    register_theme_root(&root);
    notify_system_settings_changed();
    assert_eq!(text_foreground(&text), LIGHT);

    set_requested(&subtree, 2); // ElementTheme.Dark
    assert_eq!(text_foreground(&text), DARK, "the Dark subtree uses the Dark default text brush");
    install_theme(Theme::Dark);
    notify_system_settings_changed();
    install_theme(Theme::Light);
    notify_system_settings_changed();
    assert_eq!(text_foreground(&text), DARK, "the override survives app-level flips");

    set_requested(&subtree, 0); // ElementTheme.Default
    assert_eq!(text_foreground(&text), LIGHT, "cleared: inherits the app theme again");
}

// --- 08-36: theme walk re-resolution, visual-state re-application and miss fallback (G4) ---

const UNCHECKED_LIGHT: Color = Color { a: 0xFF, r: 0xF0, g: 0xF0, b: 0xF0 };
const UNCHECKED_DARK: Color = Color { a: 0xFF, r: 0x20, g: 0x20, b: 0x20 };
const CHECKED_LIGHT: Color = Color { a: 0xFF, r: 0x00, g: 0x5F, b: 0xB8 };
const CHECKED_DARK: Color = Color { a: 0xFF, r: 0x60, g: 0xCD, b: 0xFF };
const SETTER_COLOR: Color = Color { a: 0xFF, r: 0x80, g: 0x40, b: 0x20 };

/// The CheckBox template's theme dictionary (the Fluent `CheckBoxCheckBackgroundFill*` shape).
fn check_box_theme_dictionary() -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    for (name, unchecked, checked) in [
        ("Light", UNCHECKED_LIGHT, CHECKED_LIGHT),
        ("Dark", UNCHECKED_DARK, CHECKED_DARK),
    ] {
        let theme_dictionary = ResourceDictionary::create();
        for (key, color) in [("CheckFillUnchecked", unchecked), ("CheckFillChecked", checked)] {
            let brush = SolidColorBrush::create();
            brush
                .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(color))
                .unwrap();
            ResourceDictionary::insert(&theme_dictionary, key.into(), Value::Object(brush));
        }
        ResourceDictionary::add_theme_dictionary(&dictionary, name, theme_dictionary).unwrap();
    }
    dictionary
}

fn solid_brush(color: Color) -> Value {
    let brush = SolidColorBrush::create();
    brush
        .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), color_value(color))
        .unwrap();
    Value::Object(brush)
}

fn background_setter(value: Value) -> Strong<DependencyObject> {
    let setter = uno_styling::Setter::create();
    uno_styling::Setter::set_target(&setter, Some(Value::Str("NormalRectangle.Background".into())))
        .unwrap();
    uno_styling::Setter::set_value(&setter, value).unwrap();
    setter
}

/// The Fluent CheckBox template's shape, code-built (CheckBox_themeresources.xaml): the
/// `NormalRectangle` part's base `Background` is `{ThemeResource CheckFillUnchecked}`;
/// `CheckedNormal` animates it with a discrete key frame valued
/// `{ThemeResource CheckFillChecked}`; `IndeterminateNormal` sets it with a plain setter;
/// `ThemedSetter` sets it with a `{ThemeResource CheckFillChecked}` setter.
fn check_box_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).unwrap();
    let part = Border::create();
    cx.register_name("NormalRectangle", &part).unwrap();
    assert!(cx.set_theme_resource(
        &part,
        PropertyIndex(PROP_BORDER_BACKGROUND),
        "CheckFillUnchecked",
        BaseSource::Local,
    ));
    root.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(part)).unwrap();

    let group = VisualStateGroup::create_named("CombinedStates");
    let unchecked = VisualState::create_named("UncheckedNormal");
    let checked = VisualState::create_named("CheckedNormal");
    let animation = ObjectAnimationUsingKeyFrames::create();
    let frames = ObjectAnimationUsingKeyFrames::key_frames(&animation).unwrap();
    let frame = DiscreteObjectKeyFrame::create();
    frame
        .set_value(
            PropertyIndex(PROP_OBJECTKEYFRAME_KEYTIME),
            Value::Struct(StructValue::KeyTime(uno_types::KeyTime { time_span_ticks: 0 })),
        )
        .unwrap();
    assert!(cx.set_theme_resource(
        &frame,
        PropertyIndex(PROP_OBJECTKEYFRAME_VALUE),
        "CheckFillChecked",
        BaseSource::Local,
    ));
    uno_anim::key_frame_collection::add(&frames, &frame).unwrap();
    Storyboard::set_target_name(&animation, "NormalRectangle").unwrap();
    Storyboard::set_target_property(&animation, "Background").unwrap();
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).unwrap();
    VisualState::set_storyboard(&checked, Some(&storyboard)).unwrap();
    let indeterminate = VisualState::create_named("IndeterminateNormal");
    VisualState::add_setter(&indeterminate, &background_setter(solid_brush(SETTER_COLOR))).unwrap();
    let themed = VisualState::create_named("ThemedSetter");
    VisualState::add_setter(
        &themed,
        &background_setter(uno_styling::theme_resource_value("CheckFillChecked")),
    )
    .unwrap();
    for state in [&unchecked, &checked, &indeterminate, &themed] {
        VisualStateGroup::add_state(&group, state).unwrap();
    }
    VisualStateManager::set_visual_state_groups(&root, &[group]).unwrap();
    root
}

fn check_box_with_template(checked: Option<bool>) -> Strong<DependencyObject> {
    let check_box = CheckBox::create();
    let template = ControlTemplate::create_with_scope(
        None,
        TemplateFactory::new(check_box_template),
        ResourceScope::from_dictionary(check_box_theme_dictionary()),
    );
    Control::set_template(&check_box, Some(&template)).unwrap();
    ToggleButton::set_is_checked(&check_box, checked).unwrap();
    check_box
}

fn normal_rectangle(control: &DependencyObject) -> Color {
    background_color(&Control::get_template_child(control, "NormalRectangle").expect("part"))
}

thread_local! {
    static NOW_MS: std::cell::Cell<u64> = const { std::cell::Cell::new(1_000) };
}

/// Switches the provider theme through the host settings path, then runs one frame: the theme
/// walk requests a tick for the filling state storyboards (`RequestTickForPendingThemeChange`).
fn flip_and_tick(theme: Theme) {
    install_theme(theme);
    notify_system_settings_changed();
    let now = NOW_MS.with(|now| {
        now.set(now.get() + 16);
        now.get()
    });
    uno_anim::time_manager::tick(now * 1_000_000);
}

/// deferred-items 08-19: after Light -> Dark -> Light a checked CheckBox must still render
/// checked and an indeterminate one indeterminate. The theme walk re-resolves the part's
/// `ThemeResource` base value (a newer local base wins over the animated value), then the
/// filling `CheckedNormal` storyboard re-resolves its key frame and writes it again on the
/// requested tick (`CAnimation::NotifyThemeChangedCore` -> `RequestTickForPendingThemeChange`,
/// animation.cpp:1030-1050), and the applied `IndeterminateNormal` setters are re-applied
/// (`RefreshAllAppliedPropertySetters`, CVisualStateManager2.cpp:433-446).
#[test]
fn checked_check_box_survives_light_dark_light() {
    install_theme(Theme::Light);
    let panel = StackPanel::create();
    let checked = check_box_with_template(Some(true));
    let indeterminate = check_box_with_template(None);
    let unchecked = check_box_with_template(Some(false));
    for check_box in [&checked, &indeterminate, &unchecked] {
        support::append_child(&panel, check_box);
    }
    let root = TestRoot::new(SizeF { width: 300.0, height: 300.0 }, 1.0);
    root.set_content(&panel);
    root.layout().unwrap();
    flip_and_tick(Theme::Light);
    assert_eq!(normal_rectangle(&checked), CHECKED_LIGHT, "checked starts checked");
    assert_eq!(normal_rectangle(&indeterminate), SETTER_COLOR, "indeterminate starts indeterminate");
    assert_eq!(normal_rectangle(&unchecked), UNCHECKED_LIGHT);

    flip_and_tick(Theme::Dark);
    assert_eq!(normal_rectangle(&checked), CHECKED_DARK, "checked re-resolves to the Dark value");
    assert_eq!(normal_rectangle(&indeterminate), SETTER_COLOR, "the setter survives the walk");
    assert_eq!(normal_rectangle(&unchecked), UNCHECKED_DARK);

    flip_and_tick(Theme::Light);
    assert_eq!(normal_rectangle(&checked), CHECKED_LIGHT, "still checked after Light -> Dark -> Light");
    assert_eq!(normal_rectangle(&indeterminate), SETTER_COLOR, "still indeterminate");
    assert_eq!(normal_rectangle(&unchecked), UNCHECKED_LIGHT);
}

/// The parts of a template resolve their `ThemeResource` values again when they enter the tree. A
/// resource that did not change is no new local value, so it does not displace the value of the
/// current visual state. The commands in the menu of a CommandBar enter with every opening.
#[test]
fn a_visual_state_keeps_its_values_when_its_control_enters_the_tree_again() {
    install_theme(Theme::Light);
    let checked = check_box_with_template(Some(true));
    let indeterminate = check_box_with_template(None);
    let root = TestRoot::new(SizeF { width: 300.0, height: 300.0 }, 1.0);
    let panel = StackPanel::create();
    for check_box in [&checked, &indeterminate] {
        support::append_child(&panel, check_box);
    }
    for round in 0..3 {
        root.set_content(&panel);
        root.layout().unwrap();
        flip_and_tick(Theme::Light);
        assert_eq!(normal_rectangle(&checked), CHECKED_LIGHT, "round {round}");
        assert_eq!(normal_rectangle(&indeterminate), SETTER_COLOR, "round {round}");
        root.set_content(&StackPanel::create());
        root.layout().unwrap();
        root.set_content(&panel);
        assert_eq!(normal_rectangle(&checked), CHECKED_LIGHT, "round {round}, entered again");
        assert_eq!(normal_rectangle(&indeterminate), SETTER_COLOR, "round {round}, entered again");
    }
}

/// A `{ThemeResource}` set by the current VisualState's setter re-resolves to the new theme's
/// value while the state stays current (WinUI `ThemeResource_In_Visual_States`), and the part's
/// re-resolved base value does not displace it.
#[test]
fn visual_state_setter_theme_resource_reresolves() {
    install_theme(Theme::Light);
    let check_box = check_box_with_template(Some(false));
    let root = TestRoot::new(SizeF { width: 300.0, height: 300.0 }, 1.0);
    root.set_content(&check_box);
    root.layout().unwrap();
    notify_system_settings_changed();
    assert!(VisualStateManager::go_to_state(&check_box, "ThemedSetter", false));
    assert_eq!(normal_rectangle(&check_box), CHECKED_LIGHT);

    flip_and_tick(Theme::Dark);
    assert_eq!(normal_rectangle(&check_box), CHECKED_DARK, "the setter's ThemeResource re-resolves");
    flip_and_tick(Theme::Light);
    assert_eq!(normal_rectangle(&check_box), CHECKED_LIGHT);

    assert!(VisualStateManager::go_to_state(&check_box, "UncheckedNormal", false));
    assert_eq!(normal_rectangle(&check_box), UNCHECKED_LIGHT, "leaving the state restores the base");
}

/// A key the new theme does not define (`CThemeResource::RefreshValue` finds nothing,
/// ThemeResource.cpp:96-118) does not leave the previous theme's value on the property: the
/// re-resolution clears the value it wrote, the property falls back to its default, and the
/// reference stays attached, so returning to the theme that defines the key resolves it again.
#[test]
fn theme_walk_lookup_miss_clears_stale_value() {
    install_system_settings(high_contrast_provider());
    let dictionary = ResourceDictionary::create();
    let high_contrast = ResourceDictionary::create();
    ResourceDictionary::insert(
        &high_contrast,
        "OnlyInHighContrast".into(),
        solid_brush(HIGH_CONTRAST_TEXT),
    );
    ResourceDictionary::add_theme_dictionary(&dictionary, "HighContrast", high_contrast).unwrap();
    // The Light/Dark dictionaries exist but do not define the key (the Fluent
    // `NavigationViewDefaultPaneBackground` AcrylicBrush that is not ported).
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", ResourceDictionary::create())
        .unwrap();
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", ResourceDictionary::create())
        .unwrap();
    let root = Border::create();
    attach_resources(&root, &dictionary);
    register_theme_root(&root);
    notify_system_settings_changed();
    assert!(set_theme_resource(
        &root,
        PropertyIndex(PROP_BORDER_BACKGROUND),
        "OnlyInHighContrast",
        BaseSource::Local,
    ));
    assert_eq!(background_color(&root), HIGH_CONTRAST_TEXT);

    install_theme(Theme::Light);
    notify_system_settings_changed();
    assert_eq!(
        root.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)),
        Value::Null,
        "the HighContrast value does not stick after HighContrast -> Light"
    );

    install_system_settings(high_contrast_provider());
    notify_system_settings_changed();
    assert_eq!(background_color(&root), HIGH_CONTRAST_TEXT, "the reference resolves again");
}

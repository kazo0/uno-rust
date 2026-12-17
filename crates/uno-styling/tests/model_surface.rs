//! API-model surface for Phase 4's resource, markup and application types (RES-05, D-01a, D-10).
//!
//! Resolves `Microsoft.UI.Xaml.Application` and the resource markup types through the generated
//! metadata tables and asserts the D-01a member set.

use uno_meta::metadata_api::{property_by_name, type_by_name};

#[test]
fn application_resolves_with_winui_idl_surface() {
    let app = type_by_name("Microsoft.UI.Xaml.Application").expect("Application is in the model");
    for member in ["RequestedTheme", "Resources", "DebugSettings", "FocusVisualKind", "HighContrastAdjustment", "Current"] {
        assert!(
            property_by_name(app, member).is_some(),
            "Application.{member} should resolve"
        );
    }
}

#[test]
fn application_has_no_actual_theme_or_high_contrast_members() {
    let app = type_by_name("Microsoft.UI.Xaml.Application").expect("Application is in the model");
    for absent in ["ActualTheme", "ActualThemeChanged", "HighContrast"] {
        assert!(
            property_by_name(app, absent).is_none(),
            "Application.{absent} must not be public (D-01a)"
        );
    }
}

#[test]
fn markup_resource_types_and_template_binding_resolve() {
    for ty in [
        "Microsoft.UI.Xaml.StaticResource",
        "Microsoft.UI.Xaml.ThemeResource",
        "Microsoft.UI.Xaml.CustomResource",
    ] {
        let t = type_by_name(ty).unwrap_or_else(|| panic!("{ty} is in the model"));
        assert!(
            property_by_name(t, "ResourceKey").is_some(),
            "{ty}.ResourceKey should resolve"
        );
    }
    let template_binding =
        type_by_name("Microsoft.UI.Xaml.Data.TemplateBinding").expect("TemplateBinding is in the model");
    assert!(
        property_by_name(template_binding, "Property").is_some(),
        "TemplateBinding.Property should resolve"
    );
}

#[test]
fn control_has_default_style_key() {
    let control = type_by_name("Microsoft.UI.Xaml.Controls.Control").expect("Control is in the model");
    assert!(property_by_name(control, "DefaultStyleKey").is_some());
}

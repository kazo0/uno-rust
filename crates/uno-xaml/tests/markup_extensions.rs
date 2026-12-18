//! Markup-extension suite (XAML-02): the `{...}` parser and its dispatch onto uno-styling,
//! uno-binding and uno-element. Objects are code-built; the loader-driven versions arrive in
//! 06-04.

use std::sync::Arc;

use uno_base::Strong;
use uno_element::Border;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{PROP_BORDER_BACKGROUND, PROP_SOLIDCOLORBRUSH_COLOR};
use uno_props::{DependencyObject, MarkupExtensionError, SolidColorBrush, StructValue, Theme, Value};
use uno_styling::framework_theming::{self, FixedSystemSettings, register_theme_root};
use uno_styling::{ResourceDictionary, ResourceScope};
use uno_types::Color;
use uno_xaml::{
    MarkupArgument, MarkupContext, MarkupExtensionValue, SourcePos, apply_markup_extension,
    parse_markup_extension,
};

const LIGHT: Color = Color { a: 0xFF, r: 0xAD, g: 0xD8, b: 0xE6 };
const DARK: Color = Color { a: 0xFF, r: 0x00, g: 0x00, b: 0x8B };

fn at(line: u32, column: u32) -> SourcePos {
    SourcePos { file: 0, line, column }
}

fn parse(text: &str) -> MarkupExtensionValue {
    parse_markup_extension(text, at(1, 1))
        .expect("parses")
        .expect("is a markup extension")
}

fn text(value: &str) -> MarkupArgument {
    MarkupArgument::Text(value.to_owned())
}

fn set_theme(theme: Theme) {
    framework_theming::install_system_settings(Arc::new(FixedSystemSettings {
        base_theme: theme,
        high_contrast: false,
        accent_color: Color { a: 0xFF, r: 0x00, g: 0x78, b: 0xD4 },
        palette: Vec::new(),
    }));
    framework_theming::notify_system_settings_changed();
}

fn brush(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("Color accepts a Color");
    brush
}

fn color_of(value: &Value) -> Color {
    let Value::Object(brush) = value else {
        panic!("not a brush: {value:?}");
    };
    match brush.get_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR)) {
        Value::Struct(StructValue::Color(color)) => color,
        other => panic!("brush Color is not a Color: {other:?}"),
    }
}

/// A dictionary whose Light/Dark theme dictionaries map `AccentBrush` to different brushes.
fn themed_dictionary() -> Strong<DependencyObject> {
    let dictionary = ResourceDictionary::create();
    let light = ResourceDictionary::create();
    let dark = ResourceDictionary::create();
    ResourceDictionary::insert(&light, "AccentBrush".into(), Value::Object(brush(LIGHT)));
    ResourceDictionary::insert(&dark, "AccentBrush".into(), Value::Object(brush(DARK)));
    ResourceDictionary::add_theme_dictionary(&dictionary, "Light", light).expect("Light");
    ResourceDictionary::add_theme_dictionary(&dictionary, "Dark", dark).expect("Dark");
    dictionary
}

fn background() -> Option<PropertyIndex> {
    Some(PropertyIndex(PROP_BORDER_BACKGROUND))
}

// --- tracer ------------------------------------------------------------------------------

#[test]
fn tracer_parse_static_and_theme_resource() {
    let value = parse("{StaticResource AccentBrush}");
    assert_eq!(value.name, "StaticResource");
    assert_eq!(value.positional, vec![text("AccentBrush")]);
    assert!(value.named.is_empty());
    assert_eq!(value.pos, at(1, 1));
    assert_eq!(parse("{ThemeResource ResourceKey=AccentBrush}").named, vec![(
        "ResourceKey".to_owned(),
        text("AccentBrush")
    )]);
}

#[test]
fn tracer_static_resource_applies_one_shot_value() {
    set_theme(Theme::Light);
    let border = Border::create();
    let dictionary = themed_dictionary();
    let mut ctx = MarkupContext::new(border.clone(), background());
    ctx.resource_scope = Some(ResourceScope::from_dictionary(dictionary));
    apply_markup_extension(&parse("{StaticResource AccentBrush}"), &mut ctx).expect("resolves");
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), LIGHT);

    register_theme_root(&border);
    set_theme(Theme::Dark);
    assert_eq!(
        color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))),
        LIGHT,
        "a StaticResource keeps no reference, so a theme change does not touch it"
    );
}

#[test]
fn tracer_theme_resource_stays_live_across_theme_changes() {
    set_theme(Theme::Light);
    let border = Border::create();
    let mut ctx = MarkupContext::new(border.clone(), background());
    ctx.resource_scope = Some(ResourceScope::from_dictionary(themed_dictionary()));
    apply_markup_extension(&parse("{ThemeResource AccentBrush}"), &mut ctx).expect("resolves");
    register_theme_root(&border);
    set_theme(Theme::Light);
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), LIGHT);

    set_theme(Theme::Dark);
    assert_eq!(
        color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))),
        DARK,
        "the ThemeResource reference re-resolves on the theme walk (Pitfall 2)"
    );
    set_theme(Theme::Light);
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), LIGHT);
}

#[test]
fn tracer_theme_resource_resolves_through_the_target_resources() {
    set_theme(Theme::Light);
    let border = Border::create();
    border
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_FRAMEWORKELEMENT_RESOURCES),
            Value::Object(themed_dictionary()),
        )
        .expect("Resources");
    let mut ctx = MarkupContext::new(border.clone(), background());
    apply_markup_extension(&parse("{ThemeResource AccentBrush}"), &mut ctx).expect("resolves");
    register_theme_root(&border);
    set_theme(Theme::Dark);
    assert_eq!(color_of(&border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND))), DARK);
}

#[test]
fn tracer_unresolved_keys_are_typed_errors() {
    set_theme(Theme::Light);
    let border = Border::create();
    let mut ctx = MarkupContext::new(border.clone(), background());
    assert_eq!(
        apply_markup_extension(&parse("{StaticResource Missing}"), &mut ctx),
        Err(MarkupExtensionError::UnresolvedResource("Missing".to_owned()))
    );
    assert_eq!(
        apply_markup_extension(&parse("{ThemeResource Missing}"), &mut ctx),
        Err(MarkupExtensionError::UnresolvedResource("Missing".to_owned()))
    );
    assert_eq!(border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)), Value::Null);
}

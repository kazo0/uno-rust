//! Icon element and icon source tests (CTRL-01): the icon elements' internal children,
//! layout, foreground inheritance, mirroring, the no-peer rule and the ported Uno rows
//! (`Given_FontIcon.cs`, `Given_SymbolIcon.cs`, `Given_PathIcon.cs`, `Given_BitmapIcon.cs`,
//! `Given_IconSourceElement.cs`, `ImageIconTests.mux.cs`, `IconSourceApiTests.mux.cs`).
//!
//! Trees built from XAML in Uno are built in Rust code with the same asserts (D-12).

mod support;

use uno_base::Strong;
use uno_element::automation::FrameworkElementAutomationPeer;
use uno_element::{
    activate, composition_target, FontIcon, IconElement, StackPanel, TextBlock, UIElement,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FONTFAMILY_SOURCE, PROP_FONTICON_FONTFAMILY, PROP_FONTICON_FONTSIZE,
    PROP_FONTICON_FONTSTYLE, PROP_FONTICON_FONTWEIGHT, PROP_FONTICON_GLYPH,
    PROP_FONTICON_ISTEXTSCALEFACTORENABLED, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_ICONELEMENT_FOREGROUND, PROP_SOLIDCOLORBRUSH_COLOR,
    PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_TEXT,
    PROP_UIELEMENT_RENDERTRANSFORM, TYPE_FONTICON,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_styling::{Application, ResourceDictionary};
use uno_types::{Color, SizeF};

// --- shared helpers ------------------------------------------------------------------------

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(Color {
                a: (argb >> 24) as u8,
                r: (argb >> 16) as u8,
                g: (argb >> 8) as u8,
                b: argb as u8,
            })),
        )
        .expect("brush color");
    brush
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    element
        .set_value(PropertyIndex(property), Value::Bool(value))
        .expect("bool property");
}

fn set_object(element: &DependencyObject, property: u32, value: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(value.clone()))
        .expect("object property");
}

fn enum_value(element: &DependencyObject, property: u32) -> i64 {
    match element.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        other => panic!("property {property} is not an enum: {other:?}"),
    }
}

fn bool_value(element: &DependencyObject, property: u32) -> bool {
    match element.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        other => panic!("property {property} is not a bool: {other:?}"),
    }
}

fn f64_value(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("property {property} is not a number: {other:?}"),
    }
}

fn font_weight(element: &DependencyObject, property: u32) -> u16 {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::FontWeight(weight)) => weight.weight,
        other => panic!("property {property} is not a FontWeight: {other:?}"),
    }
}

fn font_family_source(element: &DependencyObject, property: u32) -> Option<String> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(family) => match family.get_value(PropertyIndex(PROP_FONTFAMILY_SOURCE)) {
            Value::Str(source) => Some(source.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn glyph_text(element: &DependencyObject) -> String {
    match element.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)) {
        Value::Str(text) => text.to_string(),
        Value::Null => String::new(),
        other => panic!("Text is not a string: {other:?}"),
    }
}

fn window(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, 1.0)
}

/// Installs a theme dictionary with distinct light and dark `DefaultTextForegroundThemeBrush`
/// values on this test thread's application resources.
fn install_default_text_brushes() {
    let brushes = ResourceDictionary::create();
    let light = ResourceDictionary::create();
    let dark = ResourceDictionary::create();
    ResourceDictionary::insert(
        &light,
        "DefaultTextForegroundThemeBrush".into(),
        Value::Object(solid(0xFF11_1111)),
    );
    ResourceDictionary::insert(
        &dark,
        "DefaultTextForegroundThemeBrush".into(),
        Value::Object(solid(0xFFEE_EEEE)),
    );
    ResourceDictionary::add_theme_dictionary(&brushes, "Light", light).expect("light theme");
    ResourceDictionary::add_theme_dictionary(&brushes, "Dark", dark).expect("dark theme");
    let app = Application::resources();
    ResourceDictionary::merge(&app, &brushes).expect("merge default text brushes");
}

/// Renders the root's current frame into a fresh software target and returns RGBA pixels.
fn render(root: &support::TestRoot, factory: &SkiaDrawingFactory, width: u32, height: u32) -> Vec<u8> {
    let snapshot = composition_target::frame(&root.content_root(), factory, 0).expect("frame");
    let mut target = factory
        .create_software_target(width, height)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

// --- Task 1: IconElement and FontIcon ------------------------------------------------------

/// Uno `Given_FontIcon.When_Defaults`.
#[test]
fn when_defaults() {
    let font_icon = FontIcon::create();
    assert_eq!(glyph_text(&font_icon), "");
    assert_eq!(f64_value(&font_icon, PROP_FONTICON_FONTSIZE), 20.0);
    assert_ne!(
        font_family_source(&font_icon, PROP_FONTICON_FONTFAMILY),
        font_family_source(&TextBlock::create(), PROP_TEXTBLOCK_FONTFAMILY)
    );
    assert_eq!(font_weight(&font_icon, PROP_FONTICON_FONTWEIGHT), 400);
    assert_eq!(enum_value(&font_icon, PROP_FONTICON_FONTSTYLE), 0);
    assert!(bool_value(&font_icon, PROP_FONTICON_ISTEXTSCALEFACTORENABLED));
}

/// The tracer: a `FontIcon` with a glyph builds its internal `TextBlock` on measure, measures
/// to the glyph and renders it.
#[test]
fn font_icon_measures_and_renders_glyph() {
    support::install_committed_fonts();
    let font_icon = FontIcon::create();
    font_icon
        .set_value(PropertyIndex(PROP_FONTICON_GLYPH), Value::Str("A".into()))
        .expect("Glyph");
    font_icon
        .set_value(PropertyIndex(PROP_FONTICON_FONTSIZE), Value::F64(24.0))
        .expect("FontSize");
    set_object(
        &font_icon,
        PROP_ICONELEMENT_FOREGROUND,
        &solid(0xFF00_0000),
    );
    let root = window(100.0, 100.0);
    root.set_content(&font_icon);
    root.pump();
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    let pixels = render(&root, &factory, 100, 100);

    let child = IconElement::child(&font_icon).expect("internal TextBlock child");
    assert_eq!(glyph_text(&child), "A", "glyph pushed to the TextBlock");
    assert_eq!(
        enum_value(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT),
        3,
        "HorizontalAlignment.Stretch"
    );
    let desired = UIElement::desired_size(&font_icon);
    assert!(
        desired.width > 0.0 && desired.height > 0.0,
        "a FontIcon with a glyph measures to the glyph: {desired:?}"
    );
    assert!(
        pixels
            .chunks(4)
            .any(|p| p[0] < 64 && p[1] < 64 && p[2] < 64 && p[3] > 128),
        "the glyph renders ink"
    );
}

/// The icon types register in `icons::vtables()` and activate by type name.
#[test]
fn icon_types_activate_by_name() {
    let font_icon = activate("Microsoft.UI.Xaml.Controls.FontIcon").expect("FontIcon activates");
    assert_eq!(font_icon.type_index(), TypeIndex(TYPE_FONTICON));
}

/// Icon elements carry no automation peer (WinUI has no `OnCreateAutomationPeer` override on
/// any icon class), so `CreatePeerForElement` returns `None`.
#[test]
fn font_icon_has_no_automation_peer() {
    let font_icon = FontIcon::create();
    assert!(FrameworkElementAutomationPeer::create_peer_for_element(&font_icon).is_none());
}

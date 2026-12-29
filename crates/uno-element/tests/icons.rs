//! Icon element and icon source tests (CTRL-01): the icon elements' internal children,
//! layout, foreground inheritance, mirroring, the no-peer rule and the ported Uno rows
//! (`Given_FontIcon.cs`, `Given_SymbolIcon.cs`, `Given_PathIcon.cs`, `Given_BitmapIcon.cs`,
//! `Given_IconSourceElement.cs`, `ImageIconTests.mux.cs`, `IconSourceApiTests.mux.cs`).
//!
//! Trees built from XAML in Uno are built in Rust code with the same asserts (D-12).

mod support;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::Arc;

use uno_base::Strong;
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_element::automation::FrameworkElementAutomationPeer;
use uno_element::{
    activate, composition_target, AnimatedIcon, BitmapIcon, BitmapIconSource, Border, ContentControl,
    EllipseGeometry, FontFamily, FontIcon, FontIconSource, GradientStop, GradientStopCollection,
    Grid, IconElement, IconSource, IconSourceElement, Image, ImageIcon, ImageIconSource,
    LinearGradientBrush, Panel, PathIcon, PathIconSource, RectangleGeometry, StackPanel,
    SymbolIcon, SymbolIconSource, TextBlock, UIElement, UIElementCollection,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_imaging::{
    AssetLoader, BitmapImage, LoadError, complete_load, install_asset_loader, install_image_decoder,
    set_display_scale,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    PROP_ANIMATEDICON_STATE, PROP_BITMAPICON_SHOWASMONOCHROME,
    PROP_BITMAPICONSOURCE_SHOWASMONOCHROME,
    PROP_BORDER_BACKGROUND, PROP_CONTROL_FONTWEIGHT, PROP_FONTFAMILY_SOURCE,
    PROP_FONTICON_FONTFAMILY, PROP_FONTICON_FONTSIZE, PROP_FONTICON_FONTSTYLE,
    PROP_FONTICON_FONTWEIGHT, PROP_FONTICON_GLYPH, PROP_FONTICON_ISTEXTSCALEFACTORENABLED,
    PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT, PROP_FONTICONSOURCE_FONTFAMILY,
    PROP_FONTICONSOURCE_FONTSIZE, PROP_FONTICONSOURCE_FONTSTYLE, PROP_FONTICONSOURCE_FONTWEIGHT,
    PROP_FONTICONSOURCE_GLYPH, PROP_FONTICONSOURCE_ISTEXTSCALEFACTORENABLED,
    PROP_FONTICONSOURCE_MIRROREDWHENRIGHTTOLEFT, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, PROP_FRAMEWORKELEMENT_STYLE,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRADIENTBRUSH_GRADIENTSTOPS, PROP_ICONELEMENT_FOREGROUND,
    PROP_IMAGE_SOURCE, PROP_IMAGEICON_SOURCE,
    PROP_IMAGEICONSOURCE_IMAGESOURCE, PROP_PATH_DATA, PROP_PATHICON_DATA, PROP_PATHICONSOURCE_DATA,
    PROP_SCALETRANSFORM_SCALEX, PROP_SHAPE_FILL, PROP_SOLIDCOLORBRUSH_COLOR,
    PROP_SYMBOLICON_SYMBOL, PROP_SYMBOLICONSOURCE_SYMBOL, PROP_TEXTBLOCK_FONTFAMILY,
    PROP_TEXTBLOCK_FONTWEIGHT, PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED,
    PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_RENDERTRANSFORM, TYPE_ANIMATEDICON, TYPE_BITMAPICON,
    TYPE_FONTICON, TYPE_ICONELEMENT, TYPE_IMAGEICON, TYPE_PATHICON, TYPE_SCALETRANSFORM,
    TYPE_SYMBOLICON,
};
use uno_props::{DependencyObject, LocalValue, SolidColorBrush, StructValue, Value};
use uno_styling::{
    Application, ResourceDictionary, Setter, SetterBaseCollection, Style,
};
use uno_types::{Color, FontWeight, SizeF};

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

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    support::set_enum(element, property, value);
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

fn string_value(element: &DependencyObject, property: u32) -> String {
    match element.get_value(PropertyIndex(property)) {
        Value::Str(text) => text.to_string(),
        Value::Null => String::new(),
        other => panic!("property {property} is not a string: {other:?}"),
    }
}

fn glyph_text(element: &DependencyObject) -> String {
    string_value(element, PROP_TEXTBLOCK_TEXT)
}

/// The colour of a `Value::Object` brush (a `SolidColorBrush`), for identity-free compares.
fn brush_color(value: &Value) -> Option<Color> {
    match value {
        Value::Object(brush) => SolidColorBrush::color(brush),
        _ => None,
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

mod given_font_icon {
    use super::*;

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
/// any icon class), so `CreatePeerForElement` returns `None` for every icon type.
#[test]
fn icon_types_have_no_automation_peer() {
    let icons = [
        FontIcon::create(),
        SymbolIcon::create(),
        PathIcon::create(),
        BitmapIcon::create(),
        ImageIcon::create(),
        IconSourceElement::create(),
        AnimatedIcon::create(),
    ];
    for icon in &icons {
        assert!(
            FrameworkElementAutomationPeer::create_peer_for_element(icon).is_none(),
            "icon type {} has no automation peer",
            icon.type_index().0
        );
    }
}

// --- Task 2: SymbolIcon, PathIcon, BitmapIcon, ImageIcon ----------------------------------

/// Uno `Given_FontIcon.When_Themed`: the FontIcon's inherited foreground tracks the theme's
/// `DefaultTextForegroundThemeBrush` like a TextBlock's.
#[test]
fn when_themed() {
    install_default_text_brushes();
    let text_block = TextBlock::create();
    let font_icon = FontIcon::create();
    font_icon
        .set_value(PropertyIndex(PROP_FONTICON_GLYPH), Value::Str("\u{E890}".into()))
        .expect("Glyph");
    let panel = StackPanel::create();
    support::append_child(&panel, &text_block);
    support::append_child(&panel, &font_icon);
    let root = window(100.0, 100.0);
    root.set_content(&panel);
    root.pump();
    root.layout().expect("layout");

    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        font_icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "light theme foreground matches TextBlock"
    );
    set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        font_icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "dark theme foreground matches TextBlock"
    );
}

/// Uno `Given_FontIcon.When_Themed_TextBlock`: the inner glyph TextBlock shares the foreground
/// with a TextBlock and follows a local Foreground change.
#[test]
fn when_themed_text_block() {
    install_default_text_brushes();
    let text_block = TextBlock::create();
    let font_icon = FontIcon::create();
    font_icon
        .set_value(PropertyIndex(PROP_FONTICON_GLYPH), Value::Str("\u{E890}".into()))
        .expect("Glyph");
    let panel = StackPanel::create();
    support::append_child(&panel, &text_block);
    support::append_child(&panel, &font_icon);
    let root = window(100.0, 100.0);
    root.set_content(&panel);
    root.pump();
    root.layout().expect("layout");

    let inner = IconElement::child(&font_icon).expect("glyph child");
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        inner.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        "light theme inner foreground matches TextBlock"
    );
    set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        inner.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        "dark theme inner foreground matches TextBlock"
    );
    set_object(&font_icon, PROP_ICONELEMENT_FOREGROUND, &solid(0xFFFF_0000));
    assert_eq!(
        brush_color(&inner.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 }),
        "inner TextBlock foreground is Red"
    );
}

/// Uno `Given_FontIcon.When_Inside_Bold_Parent_Then_Glyph_Not_Bold`: the glyph TextBlock keeps
/// the icon's normal weight inside a bold ContentControl.
#[test]
fn when_inside_bold_parent_then_glyph_not_bold() {
    let font_icon = FontIcon::create();
    font_icon
        .set_value(PropertyIndex(PROP_FONTICON_GLYPH), Value::Str("\u{E890}".into()))
        .expect("Glyph");
    let host = ContentControl::create();
    host.set_value(
        PropertyIndex(PROP_CONTROL_FONTWEIGHT),
        Value::Struct(StructValue::FontWeight(FontWeight { weight: 700 })),
    )
    .expect("FontWeight");
    ContentControl::set_content(&host, Value::Object(font_icon.clone())).expect("Content");
    let root = window(100.0, 100.0);
    root.set_content(&host);
    root.pump();
    root.layout().expect("layout");
    let child = IconElement::child(&font_icon).expect("glyph child");
    assert_eq!(font_weight(&child, PROP_TEXTBLOCK_FONTWEIGHT), 400);
}

/// Uno `Given_FontIcon.When_Loaded_Then_Glyph_TextBlock_Layout`: the inner TextBlock stretches
/// horizontally and disables text scaling.
#[test]
fn when_loaded_then_glyph_text_block_layout() {
    let font_icon = FontIcon::create();
    font_icon
        .set_value(PropertyIndex(PROP_FONTICON_GLYPH), Value::Str("\u{E890}".into()))
        .expect("Glyph");
    let root = window(100.0, 100.0);
    root.set_content(&font_icon);
    root.pump();
    root.layout().expect("layout");
    let child = IconElement::child(&font_icon).expect("glyph child");
    assert_eq!(
        enum_value(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT),
        3,
        "HorizontalAlignment.Stretch"
    );
    assert!(!bool_value(&child, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED));
}

fn scale_x(transform: &DependencyObject) -> f64 {
    match transform.get_value(PropertyIndex(PROP_SCALETRANSFORM_SCALEX)) {
        Value::F64(value) => value,
        other => panic!("ScaleX is not a number: {other:?}"),
    }
}

/// Uno `Given_FontIcon.When_MirroredWhenRightToLeft_In_RightToLeft_Parent`: a mirrored
/// right-to-left icon gets a -1 X scale transform that returns to 1 in left-to-right.
#[test]
fn when_mirrored_when_right_to_left_in_right_to_left_parent() {
    let font_icon = FontIcon::create();
    font_icon
        .set_value(PropertyIndex(PROP_FONTICON_GLYPH), Value::Str("\u{E72B}".into()))
        .expect("Glyph");
    set_bool(&font_icon, PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT, true);
    let host = StackPanel::create();
    set_enum(&host, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    support::append_child(&host, &font_icon);
    let root = window(100.0, 100.0);
    root.set_content(&host);
    root.pump();
    root.layout().expect("layout");

    let Value::Object(transform) = font_icon.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM))
    else {
        panic!("the icon has a ScaleTransform RenderTransform");
    };
    assert_eq!(transform.type_index(), TypeIndex(TYPE_SCALETRANSFORM));
    assert_eq!(scale_x(&transform), -1.0);
    set_enum(&host, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 0);
    assert_eq!(scale_x(&transform), 1.0);
}
}

// --- SymbolIcon ---------------------------------------------------------------------------

fn symbol_icon(symbol: i64) -> Strong<DependencyObject> {
    let icon = SymbolIcon::create();
    icon.set_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL), Value::Enum(symbol))
        .expect("Symbol");
    icon
}

mod given_symbol_icon {
    use super::*;

/// Uno `Given_SymbolIcon.When_Defaults`.
#[test]
fn when_defaults() {
    let icon = SymbolIcon::create();
    assert_eq!(enum_value(&icon, PROP_SYMBOLICON_SYMBOL), 57629, "Symbol.Emoji");
}

/// Uno `Given_SymbolIcon.When_Default_Constructor_Then_Symbol_Not_Set_Locally`.
#[test]
fn when_default_constructor_then_symbol_not_set_locally() {
    let icon = SymbolIcon::create();
    assert_eq!(
        icon.read_local_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL)),
        LocalValue::Unset
    );
    assert_eq!(enum_value(&icon, PROP_SYMBOLICON_SYMBOL), 57629);
}

/// Uno `Given_SymbolIcon.When_Themed`.
#[test]
fn when_themed() {
    install_default_text_brushes();
    let text_block = TextBlock::create();
    let icon = symbol_icon(57615);
    let panel = StackPanel::create();
    support::append_child(&panel, &text_block);
    support::append_child(&panel, &icon);
    let root = window(100.0, 100.0);
    root.set_content(&panel);
    root.pump();
    root.layout().expect("layout");
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "light theme foreground matches TextBlock"
    );
    set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "dark theme foreground matches TextBlock"
    );
}

/// Uno `Given_SymbolIcon.When_Themed_TextBlock`.
#[test]
fn when_themed_text_block() {
    install_default_text_brushes();
    let text_block = TextBlock::create();
    let icon = symbol_icon(57615);
    let panel = StackPanel::create();
    support::append_child(&panel, &text_block);
    support::append_child(&panel, &icon);
    let root = window(100.0, 100.0);
    root.set_content(&panel);
    root.pump();
    root.layout().expect("layout");
    let inner = IconElement::child(&icon).expect("glyph child");
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        inner.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        "light theme inner foreground matches TextBlock"
    );
    set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        inner.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        "dark theme inner foreground matches TextBlock"
    );
    set_object(&icon, PROP_ICONELEMENT_FOREGROUND, &solid(0xFFFF_0000));
    assert_eq!(
        brush_color(&inner.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 }),
        "inner TextBlock foreground is Red"
    );
}

/// Uno `Given_SymbolIcon.When_Style_Sets_Symbol`.
#[test]
fn when_style_sets_symbol() {
    let style = Style::create_for_target(TypeIndex(TYPE_SYMBOLICON));
    let setter = Setter::create_with(PropertyIndex(PROP_SYMBOLICON_SYMBOL), Value::Enum(57615));
    let setters = Style::setters(&style);
    SetterBaseCollection::add(&setters, &setter).expect("add setter");
    let icon = SymbolIcon::create();
    icon.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
        .expect("Style");
    let root = window(100.0, 100.0);
    root.set_content(&icon);
    root.pump();
    root.layout().expect("layout");
    assert_eq!(enum_value(&icon, PROP_SYMBOLICON_SYMBOL), 57615, "Symbol.Home");
}

/// Uno `Given_SymbolIcon.When_Inside_Bold_Parent_Then_Glyph_Not_Bold`.
#[test]
fn when_inside_bold_parent_then_glyph_not_bold() {
    let icon = symbol_icon(57615);
    let host = ContentControl::create();
    host.set_value(
        PropertyIndex(PROP_CONTROL_FONTWEIGHT),
        Value::Struct(StructValue::FontWeight(FontWeight { weight: 700 })),
    )
    .expect("FontWeight");
    ContentControl::set_content(&host, Value::Object(icon.clone())).expect("Content");
    let root = window(100.0, 100.0);
    root.set_content(&host);
    root.pump();
    root.layout().expect("layout");
    let child = IconElement::child(&icon).expect("glyph child");
    assert_eq!(font_weight(&child, PROP_TEXTBLOCK_FONTWEIGHT), 400);
}
}

// --- PathIcon -----------------------------------------------------------------------------

fn path_icon() -> Strong<DependencyObject> {
    let icon = PathIcon::create();
    PathIcon::set_data(&icon, Some(&EllipseGeometry::create())).expect("Data");
    icon
}

mod given_path_icon {
    use super::*;

/// Uno `Given_PathIcon.When_Themed`.
#[test]
fn when_themed() {
    install_default_text_brushes();
    let text_block = TextBlock::create();
    let icon = path_icon();
    let panel = StackPanel::create();
    support::append_child(&panel, &text_block);
    support::append_child(&panel, &icon);
    let root = window(100.0, 100.0);
    root.set_content(&panel);
    root.pump();
    root.layout().expect("layout");
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "light theme foreground matches TextBlock"
    );
    set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "dark theme foreground matches TextBlock"
    );
}

/// Uno `Given_PathIcon.When_Themed_Path`.
#[test]
fn when_themed_path() {
    install_default_text_brushes();
    let text_block = TextBlock::create();
    let icon = path_icon();
    let panel = StackPanel::create();
    support::append_child(&panel, &text_block);
    support::append_child(&panel, &icon);
    let root = window(100.0, 100.0);
    root.set_content(&panel);
    root.pump();
    root.layout().expect("layout");
    let inner = IconElement::child(&icon).expect("Path child");
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        inner.get_value(PropertyIndex(PROP_SHAPE_FILL)),
        "light theme Path.Fill matches TextBlock"
    );
    set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        inner.get_value(PropertyIndex(PROP_SHAPE_FILL)),
        "dark theme Path.Fill matches TextBlock"
    );
    set_object(&icon, PROP_ICONELEMENT_FOREGROUND, &solid(0xFFFF_0000));
    assert_eq!(
        brush_color(&inner.get_value(PropertyIndex(PROP_SHAPE_FILL))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 }),
        "Path.Fill is Red"
    );
}
}

// --- BitmapIcon ---------------------------------------------------------------------------

const ASSET_URI: &str = "ms-appx:///Assets/rect.png";
/// `rect.png`'s solid fill colour (255, 124, 102).
const ASSET_CORAL: u32 = 0xFFFF_7C66;
const RED: u32 = 0xFFFF_0000;
const GREEN: u32 = 0xFF00_8000;
const BLUE: u32 = 0xFF00_00FF;
const WHITE: u32 = 0xFFFF_FFFF;

type Completion = (u64, Result<Arc<[u8]>, LoadError>);

thread_local! {
    static SERVE_ROOT: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
    static COMPLETIONS: RefCell<Vec<Completion>> = const { RefCell::new(Vec::new()) };
    static IMAGE_OPENED_COUNT: Cell<u32> = const { Cell::new(0) };
}

/// A host loader like the headless one: reads the requested package file and completes the
/// request on the next pump of the test dispatcher (asynchronous, deterministic).
extern "C" fn deferred_loader(_ctx: *mut c_void, request_id: u64, _ptr: *const u8, _len: usize) {
    let Some(path) = uno_imaging::request_path(request_id) else {
        return;
    };
    let file = SERVE_ROOT.with(|root| root.borrow().join(path.as_str()));
    let result = match std::fs::read(&file) {
        Ok(bytes) => Ok(Arc::from(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(LoadError::NotFound),
        Err(error) => Err(LoadError::Io(error.to_string())),
    };
    COMPLETIONS.with(|completions| completions.borrow_mut().push((request_id, result)));
    let queue = DispatcherQueue::get_for_current_thread().expect("test dispatcher");
    queue.try_enqueue(
        DispatcherQueuePriority::Normal,
        complete_deferred,
        std::ptr::null_mut(),
    );
}

extern "C" fn complete_deferred(_ctx: *mut c_void) {
    let completed = COMPLETIONS.with(|completions| std::mem::take(&mut *completions.borrow_mut()));
    for (request_id, result) in completed {
        complete_load(request_id, result);
    }
}

fn install_image_host() -> SkiaDrawingFactory {
    SERVE_ROOT.with(|root| *root.borrow_mut() = support::repo_root().join("tests/assets/package"));
    COMPLETIONS.with(|completions| completions.borrow_mut().clear());
    let factory = SkiaDrawingFactory::load_default().expect("libSkiaSharp loads");
    install_image_decoder(factory.create_image_decoder());
    install_asset_loader(AssetLoader::new(std::ptr::null_mut(), deferred_loader));
    set_display_scale(1.0);
    factory
}

fn settle(root: &support::TestRoot) {
    root.layout().expect("layout");
    for _ in 0..256 {
        if !root.has_posted_work() {
            break;
        }
        root.pump();
        root.layout().expect("layout");
    }
}

struct Shot {
    pixels: Vec<u8>,
}

impl Shot {
    fn take(root: &support::TestRoot, factory: &SkiaDrawingFactory, width: u32, height: u32) -> Shot {
        Shot {
            pixels: render(root, factory, width, height),
        }
    }

    /// Whether any pixel in the frame is within `tolerance` of `argb`.
    fn has_color(&self, argb: u32, tolerance: i32) -> bool {
        let expected = [
            (argb >> 16) as u8,
            (argb >> 8) as u8,
            argb as u8,
            (argb >> 24) as u8,
        ];
        self.pixels.chunks(4).any(|p| {
            p.iter()
                .zip(expected)
                .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance)
        })
    }
}

extern "C" fn count_image_opened(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut uno_element::RoutedEventArgs,
) {
    IMAGE_OPENED_COUNT.with(|count| count.set(count.get() + 1));
}

fn bitmap_icon(show_as_monochrome: bool, foreground: u32) -> Strong<DependencyObject> {
    let icon = BitmapIcon::create();
    support::set_f64(&icon, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&icon, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    BitmapIcon::set_show_as_monochrome(&icon, show_as_monochrome);
    BitmapIcon::set_uri_source_from_string(&icon, Some(ASSET_URI));
    set_object(&icon, PROP_ICONELEMENT_FOREGROUND, &solid(foreground));
    icon
}

/// Loads `icon` in a 100x100 window, waits for its image to open and returns the frame and the
/// internal `Image` child.
fn load_opened_bitmap_icon(
    icon: &Strong<DependencyObject>,
    factory: &SkiaDrawingFactory,
) -> (support::TestRoot, Shot, Strong<DependencyObject>) {
    let root = window(100.0, 100.0);
    root.set_content(icon);
    settle(&root);
    let shot = Shot::take(&root, factory, 100, 100);
    let child = IconElement::child(icon).expect("Image child");
    (root, shot, child)
}

mod given_bitmap_icon {
    use super::*;

/// Uno `Given_BitmapIcon.When_Themed`.
#[test]
fn when_themed() {
    install_default_text_brushes();
    let text_block = TextBlock::create();
    let icon = BitmapIcon::create();
    BitmapIcon::set_uri_source_from_string(&icon, Some(ASSET_URI));
    let panel = StackPanel::create();
    support::append_child(&panel, &text_block);
    support::append_child(&panel, &icon);
    let root = window(100.0, 100.0);
    root.set_content(&panel);
    root.pump();
    root.layout().expect("layout");
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "light theme foreground matches TextBlock"
    );
    set_enum(&panel, PROP_FRAMEWORKELEMENT_REQUESTEDTHEME, 2);
    assert_eq!(
        text_block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
        icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
        "dark theme foreground matches TextBlock"
    );
}

/// Uno `Given_BitmapIcon.When_Foreground_Set_With_ShowAsMonochrome_False`: the foreground does
/// not tint the image.
#[test]
fn when_foreground_set_with_show_as_monochrome_false() {
    let factory = install_image_host();
    let icon = bitmap_icon(false, GREEN);
    let (_root, shot, _child) = load_opened_bitmap_icon(&icon, &factory);
    assert!(!shot.has_color(GREEN, 5), "no Green when ShowAsMonochrome is false");
    assert!(shot.has_color(ASSET_CORAL, 5), "the image draws its own colour");
}

/// Uno `Given_BitmapIcon.When_Foreground_Set_With_ShowAsMonochrome_True`: the image is tinted
/// with the foreground and its own colours are gone.
#[test]
fn when_foreground_set_with_show_as_monochrome_true() {
    let factory = install_image_host();
    let icon = bitmap_icon(true, GREEN);
    let (_root, shot, _child) = load_opened_bitmap_icon(&icon, &factory);
    assert!(shot.has_color(GREEN, 5), "the image is tinted Green");
    assert!(!shot.has_color(ASSET_CORAL, 5), "the asset colour is replaced");
    assert!(!shot.has_color(WHITE, 5), "no White");
}

/// Uno `Given_BitmapIcon.When_Foreground_Changed_With_ShowAsMonochrome_True`: the tint updates
/// without reloading the image.
#[test]
fn when_foreground_changed_with_show_as_monochrome_true() {
    let factory = install_image_host();
    let icon = bitmap_icon(true, RED);
    let (root, initial, child) = load_opened_bitmap_icon(&icon, &factory);
    assert!(initial.has_color(RED, 5), "the initial tint is Red");
    IMAGE_OPENED_COUNT.with(|count| count.set(0));
    UIElement::add_handler(
        &child,
        Image::IMAGE_OPENED,
        count_image_opened,
        std::ptr::null_mut(),
        None,
        false,
    );
    set_object(&icon, PROP_ICONELEMENT_FOREGROUND, &solid(BLUE));
    settle(&root);
    let after = Shot::take(&root, &factory, 100, 100);
    assert!(!after.has_color(RED, 5), "the old Red tint is gone");
    assert!(after.has_color(BLUE, 5), "the new Blue tint is drawn");
    assert_eq!(IMAGE_OPENED_COUNT.with(Cell::get), 0, "no image reload");
}

/// Uno `Given_BitmapIcon.When_ShowAsMonochrome_False_Foreground_Change_Does_Not_Reload_Image`.
#[test]
fn when_show_as_monochrome_false_foreground_change_does_not_reload_image() {
    let factory = install_image_host();
    let icon = bitmap_icon(false, RED);
    let (root, _initial, child) = load_opened_bitmap_icon(&icon, &factory);
    IMAGE_OPENED_COUNT.with(|count| count.set(0));
    UIElement::add_handler(
        &child,
        Image::IMAGE_OPENED,
        count_image_opened,
        std::ptr::null_mut(),
        None,
        false,
    );
    set_object(&icon, PROP_ICONELEMENT_FOREGROUND, &solid(BLUE));
    settle(&root);
    assert_eq!(IMAGE_OPENED_COUNT.with(Cell::get), 0, "no image reload");
}

/// Uno `Given_BitmapIcon.When_ShowAsMonochrome_Toggled_True_To_False_Image_Reflects_Change`.
#[test]
fn when_show_as_monochrome_toggled_true_to_false_image_reflects_change() {
    let factory = install_image_host();
    let icon = bitmap_icon(true, RED);
    let (root, initial, child) = load_opened_bitmap_icon(&icon, &factory);
    assert!(initial.has_color(RED, 5), "the initial tint is Red");
    IMAGE_OPENED_COUNT.with(|count| count.set(0));
    UIElement::add_handler(
        &child,
        Image::IMAGE_OPENED,
        count_image_opened,
        std::ptr::null_mut(),
        None,
        false,
    );
    BitmapIcon::set_show_as_monochrome(&icon, false);
    settle(&root);
    let after = Shot::take(&root, &factory, 100, 100);
    assert!(!after.has_color(RED, 5), "the Red tint is removed");
    assert!(after.has_color(ASSET_CORAL, 5), "the asset colour shows");
    assert_eq!(IMAGE_OPENED_COUNT.with(Cell::get), 0, "no image reload");
}

/// Uno `Given_BitmapIcon.When_ShowAsMonochrome_Toggled_False_To_True_Image_Picks_Up_Foreground`.
#[test]
fn when_show_as_monochrome_toggled_false_to_true_image_picks_up_foreground() {
    let factory = install_image_host();
    let icon = bitmap_icon(false, BLUE);
    let (root, initial, child) = load_opened_bitmap_icon(&icon, &factory);
    assert!(!initial.has_color(BLUE, 5), "the untinted image is not Blue");
    IMAGE_OPENED_COUNT.with(|count| count.set(0));
    UIElement::add_handler(
        &child,
        Image::IMAGE_OPENED,
        count_image_opened,
        std::ptr::null_mut(),
        None,
        false,
    );
    BitmapIcon::set_show_as_monochrome(&icon, true);
    settle(&root);
    let after = Shot::take(&root, &factory, 100, 100);
    assert!(after.has_color(BLUE, 5), "the Blue tint is applied");
    assert_eq!(IMAGE_OPENED_COUNT.with(Cell::get), 0, "no image reload");
}

/// Uno `Given_BitmapIcon.When_Foreground_Not_Solid_Then_Monochrome_White`: a non-solid
/// foreground tints the image white.
#[test]
fn when_foreground_not_solid_then_monochrome_white() {
    let factory = install_image_host();
    let stops = GradientStopCollection::create();
    GradientStopCollection::append(
        &stops,
        Value::Object(GradientStop::with(0.0, Color { a: 255, r: 255, g: 0, b: 0 })),
    )
    .expect("first stop");
    GradientStopCollection::append(
        &stops,
        Value::Object(GradientStop::with(1.0, Color { a: 255, r: 0, g: 0, b: 255 })),
    )
    .expect("second stop");
    let brush = LinearGradientBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_GRADIENTBRUSH_GRADIENTSTOPS),
            Value::Object(stops),
        )
        .expect("GradientStops");

    let icon = BitmapIcon::create();
    support::set_f64(&icon, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&icon, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    BitmapIcon::set_show_as_monochrome(&icon, true);
    BitmapIcon::set_uri_source_from_string(&icon, Some(ASSET_URI));
    set_object(&icon, PROP_ICONELEMENT_FOREGROUND, &brush);

    let host = Border::create();
    host.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFF00_0000)),
    )
    .expect("Background");
    Border::set_child(&host, Some(&icon)).expect("Child");
    let root = window(100.0, 100.0);
    root.set_content(&host);
    settle(&root);
    let shot = Shot::take(&root, &factory, 100, 100);
    assert!(shot.has_color(WHITE, 5), "the icon is tinted White");
    assert!(!shot.has_color(ASSET_CORAL, 5), "the asset colour is gone");
}
}

// --- ImageIcon ----------------------------------------------------------------------------

/// ImageIcon shows its `ImageSource` in an internal `Image` child (the upstream row needs
/// `SvgImageSource`, which is not ported; see the inventory).
#[test]
fn image_icon_shows_its_source() {
    let factory = install_image_host();
    let root = window(100.0, 100.0);
    let source = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&source, Some(ASSET_URI));
    let icon = ImageIcon::create();
    ImageIcon::set_source(&icon, Some(&source)).expect("Source");
    root.set_content(&icon);
    settle(&root);
    let child = IconElement::child(&icon).expect("Image child");
    let child_source = match child.get_value(PropertyIndex(PROP_IMAGE_SOURCE)) {
        Value::Object(source) => source,
        other => panic!("the Image child has a Source: {other:?}"),
    };
    assert!(child_source.ptr_eq(&source), "the child Image uses ImageIcon.Source");
    let shot = Shot::take(&root, &factory, 100, 100);
    assert!(shot.has_color(ASSET_CORAL, 5), "the source image is drawn");
}

// --- Task 3: IconSource family and IconSourceElement ---------------------------------------

fn object_of(element: &DependencyObject, property: u32) -> Option<Strong<DependencyObject>> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

mod given_icon_source_element {
    use super::*;

/// Uno `Given_IconSourceElement.When_Switch_Sources`: switching the source replaces the hosted
/// element, and changing a source property updates the live element.
#[test]
fn when_switch_sources() {
    let symbol_source = SymbolIconSource::create();
    symbol_source
        .set_value(PropertyIndex(PROP_SYMBOLICONSOURCE_SYMBOL), Value::Enum(57611))
        .expect("Symbol.Accept");
    let element = IconSourceElement::create();
    IconSourceElement::set_icon_source(&element, Some(&symbol_source)).expect("IconSource");
    let root = window(200.0, 200.0);
    root.set_content(&element);
    root.pump();
    root.layout().expect("layout");

    let symbol_icon = IconElement::child(&element).expect("SymbolIcon child");
    assert_eq!(symbol_icon.type_index(), TypeIndex(TYPE_SYMBOLICON));
    let symbol_text = IconElement::child(&symbol_icon).expect("TextBlock child");
    assert_eq!(glyph_text(&symbol_text), "\u{E8FB}");
    symbol_source
        .set_value(PropertyIndex(PROP_SYMBOLICONSOURCE_SYMBOL), Value::Enum(57610))
        .expect("Symbol.Cancel");
    assert_eq!(glyph_text(&symbol_text), "\u{E711}");

    // PathIconSource
    let ellipse = EllipseGeometry::create();
    let path_source = PathIconSource::create();
    path_source
        .set_value(PropertyIndex(PROP_PATHICONSOURCE_DATA), Value::Object(ellipse.clone()))
        .expect("Data");
    IconSourceElement::set_icon_source(&element, Some(&path_source)).expect("IconSource");
    root.layout().expect("layout");
    let path_icon = IconElement::child(&element).expect("PathIcon child");
    assert_eq!(path_icon.type_index(), TypeIndex(TYPE_PATHICON));
    let path_child = IconElement::child(&path_icon).expect("Path child");
    let data = object_of(&path_child, PROP_PATH_DATA).expect("Path.Data");
    assert!(data.ptr_eq(&ellipse));
    let rectangle = RectangleGeometry::create();
    path_source
        .set_value(PropertyIndex(PROP_PATHICONSOURCE_DATA), Value::Object(rectangle.clone()))
        .expect("Data");
    let data = object_of(&path_child, PROP_PATH_DATA).expect("Path.Data");
    assert!(data.ptr_eq(&rectangle));

    // FontIconSource
    let font_source = FontIconSource::create();
    font_source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_GLYPH), Value::Str("\u{E909}".into()))
        .expect("Glyph");
    IconSourceElement::set_icon_source(&element, Some(&font_source)).expect("IconSource");
    root.layout().expect("layout");
    let font_icon = IconElement::child(&element).expect("FontIcon child");
    let font_text = IconElement::child(&font_icon).expect("TextBlock child");
    assert_eq!(glyph_text(&font_text), "\u{E909}");
    font_source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_GLYPH), Value::Str("\u{E890}".into()))
        .expect("Glyph");
    assert_eq!(glyph_text(&font_text), "\u{E890}");

    // BitmapIconSource
    let bitmap_source = BitmapIconSource::create();
    BitmapIconSource::set_uri_source_from_string(&bitmap_source, Some(ASSET_URI));
    IconSourceElement::set_icon_source(&element, Some(&bitmap_source)).expect("IconSource");
    root.layout().expect("layout");
    let bitmap_icon = IconElement::child(&element).expect("BitmapIcon child");
    let image = IconElement::child(&bitmap_icon).expect("Image child");
    let previous = object_of(&image, PROP_IMAGE_SOURCE).expect("Image.Source");
    BitmapIconSource::set_uri_source_from_string(
        &bitmap_source,
        Some("ms-appx:///Assets/square100.png"),
    );
    let current = object_of(&image, PROP_IMAGE_SOURCE).expect("Image.Source");
    assert!(!previous.ptr_eq(&current), "a new UriSource creates a new BitmapImage");
}
}

mod icon_source_api_tests {
    use super::*;

/// Uno `IconSourceApiTests.ImageIconSourceTest`.
#[test]
fn image_icon_source_test() {
    install_default_text_brushes();
    let source = ImageIconSource::create();
    let icon = IconSource::create_icon_element(&source).expect("ImageIcon");
    assert_eq!(icon.type_index(), TypeIndex(TYPE_IMAGEICON));
    assert!(IconSource::foreground(&source).is_none());
    assert_eq!(
        source.get_value(PropertyIndex(PROP_IMAGEICONSOURCE_IMAGESOURCE)),
        icon.get_value(PropertyIndex(PROP_IMAGEICON_SOURCE)),
        "defaults match ImageIcon"
    );
    assert_eq!(
        ImageIcon::create().get_value(PropertyIndex(PROP_IMAGEICON_SOURCE)),
        source.get_value(PropertyIndex(PROP_IMAGEICONSOURCE_IMAGESOURCE))
    );
    IconSource::set_foreground(&source, Some(&solid(RED))).expect("Foreground");
    let bitmap = BitmapImage::create();
    BitmapImage::set_uri_source_from_string(&bitmap, Some(ASSET_URI));
    source
        .set_value(
            PropertyIndex(PROP_IMAGEICONSOURCE_IMAGESOURCE),
            Value::Object(bitmap.clone()),
        )
        .expect("ImageSource");
    assert_eq!(
        brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 }),
        "Foreground propagates to the created ImageIcon"
    );
    let icon_source = object_of(&icon, PROP_IMAGEICON_SOURCE).expect("ImageIcon.Source");
    assert!(icon_source.ptr_eq(&bitmap), "ImageSource propagates");
}

/// Uno `IconSourceApiTests.CreateIconElementReturnsCorrectTypeTest`.
#[test]
fn create_icon_element_returns_correct_type_test() {
    let cases = [
        (BitmapIconSource::create(), TYPE_BITMAPICON),
        (FontIconSource::create(), TYPE_FONTICON),
        (SymbolIconSource::create(), TYPE_SYMBOLICON),
        (PathIconSource::create(), TYPE_PATHICON),
        (ImageIconSource::create(), TYPE_IMAGEICON),
    ];
    for (source, expected) in cases {
        let icon = IconSource::create_icon_element(&source).expect("icon element");
        assert_eq!(icon.type_index(), TypeIndex(expected));
    }
}

/// Uno `IconSourceApiTests.CreateIconElementForegroundTest`.
#[test]
fn create_icon_element_foreground_test() {
    install_default_text_brushes();
    let source1 = FontIconSource::create();
    IconSource::set_foreground(&source1, Some(&solid(BLUE))).expect("Foreground");
    let icon1 = IconSource::create_icon_element(&source1).expect("icon 1");
    let source2 = FontIconSource::create();
    let icon2 = IconSource::create_icon_element(&source2).expect("icon 2");
    assert_eq!(
        brush_color(&icon1.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 0, g: 0, b: 255 })
    );
    assert!(
        matches!(
            icon2.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
            Value::Object(_)
        ),
        "an unset source foreground leaves the theme default brush on the element"
    );
}

/// Uno `IconSourceApiTests.PropertyChangePropagationToCreatedElements`.
#[test]
fn property_change_propagation_to_created_elements() {
    install_default_text_brushes();
    let source = FontIconSource::create();
    let icon = IconSource::create_icon_element(&source).expect("icon");
    assert!(
        matches!(
            icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND)),
            Value::Object(_)
        ),
        "the element has a default foreground before the source sets one"
    );
    IconSource::set_foreground(&source, Some(&solid(RED))).expect("Foreground");
    assert_eq!(
        brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 }),
        "Foreground propagates to the created element"
    );
}

/// Uno `IconSourceApiTests.CreateIconElementPreservesIconSourceProperties`.
#[test]
fn create_icon_element_preserves_icon_source_properties() {
    let source = FontIconSource::create();
    source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_GLYPH), Value::Str("\u{E001}".into()))
        .expect("Glyph");
    source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_FONTSIZE), Value::F64(24.0))
        .expect("FontSize");
    source
        .set_value(
            PropertyIndex(PROP_FONTICONSOURCE_FONTFAMILY),
            Value::Object(FontFamily::create("Segoe UI Symbol")),
        )
        .expect("FontFamily");
    IconSource::set_foreground(&source, Some(&solid(0xFF80_0080))).expect("Foreground");
    let icon = IconSource::create_icon_element(&source).expect("icon");
    assert_eq!(string_value(&icon, PROP_FONTICON_GLYPH), "\u{E001}");
    assert_eq!(f64_value(&icon, PROP_FONTICON_FONTSIZE), 24.0);
    assert_eq!(
        font_family_source(&icon, PROP_FONTICON_FONTFAMILY).as_deref(),
        Some("Segoe UI Symbol")
    );
    assert_eq!(
        brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 128, g: 0, b: 128 })
    );
}

/// Uno `IconSourceApiTests.SymbolIconSourceTest`.
#[test]
fn symbol_icon_source_test() {
    install_default_text_brushes();
    let source = SymbolIconSource::create();
    let icon = IconSource::create_icon_element(&source).expect("SymbolIcon");
    assert_eq!(icon.type_index(), TypeIndex(TYPE_SYMBOLICON));
    assert!(IconSource::foreground(&source).is_none());
    assert_eq!(enum_value(&icon, PROP_SYMBOLICON_SYMBOL), 57629);
    assert_eq!(enum_value(&source, PROP_SYMBOLICONSOURCE_SYMBOL), 57629);
    IconSource::set_foreground(&source, Some(&solid(RED))).expect("Foreground");
    source
        .set_value(PropertyIndex(PROP_SYMBOLICONSOURCE_SYMBOL), Value::Enum(57655))
        .expect("Symbol.HangUp");
    assert_eq!(
        brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 })
    );
    assert_eq!(enum_value(&source, PROP_SYMBOLICONSOURCE_SYMBOL), 57655);
    assert_eq!(enum_value(&icon, PROP_SYMBOLICON_SYMBOL), 57655);
}

/// Uno `IconSourceApiTests.FontIconSourceTest`.
#[test]
fn font_icon_source_test() {
    install_default_text_brushes();
    let source = FontIconSource::create();
    let icon = IconSource::create_icon_element(&source).expect("FontIcon");
    assert_eq_font_defaults(&source, &icon);
    IconSource::set_foreground(&source, Some(&solid(RED))).expect("Foreground");
    source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_GLYPH), Value::Str("&#xE114;".into()))
        .expect("Glyph");
    source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_FONTSIZE), Value::F64(25.0))
        .expect("FontSize");
    source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_FONTSTYLE), Value::Enum(1))
        .expect("FontStyle.Oblique");
    source
        .set_value(
            PropertyIndex(PROP_FONTICONSOURCE_FONTWEIGHT),
            Value::Struct(StructValue::FontWeight(FontWeight { weight: 250 })),
        )
        .expect("FontWeight");
    source
        .set_value(
            PropertyIndex(PROP_FONTICONSOURCE_FONTFAMILY),
            Value::Object(FontFamily::create("Segoe UI Symbol")),
        )
        .expect("FontFamily");
    source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_ISTEXTSCALEFACTORENABLED), Value::Bool(true))
        .expect("IsTextScaleFactorEnabled");
    source
        .set_value(PropertyIndex(PROP_FONTICONSOURCE_MIRROREDWHENRIGHTTOLEFT), Value::Bool(true))
        .expect("MirroredWhenRightToLeft");
    assert_eq!(
        brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 })
    );
    assert_eq!(string_value(&icon, PROP_FONTICON_GLYPH), "&#xE114;");
    assert_eq!(f64_value(&icon, PROP_FONTICON_FONTSIZE), 25.0);
    assert_eq!(enum_value(&icon, PROP_FONTICON_FONTSTYLE), 1);
    assert_eq!(font_weight(&icon, PROP_FONTICON_FONTWEIGHT), 250);
    assert_eq!(
        font_family_source(&icon, PROP_FONTICON_FONTFAMILY).as_deref(),
        Some("Segoe UI Symbol")
    );
    assert!(bool_value(&icon, PROP_FONTICON_ISTEXTSCALEFACTORENABLED));
    assert!(bool_value(&icon, PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT));
}

/// Compares the default font properties of a `FontIconSource` and its created `FontIcon`.
fn assert_eq_font_defaults(source: &DependencyObject, icon: &DependencyObject) {
    assert_eq!(
        string_value(icon, PROP_FONTICON_GLYPH),
        string_value(source, PROP_FONTICONSOURCE_GLYPH)
    );
    assert_eq!(
        f64_value(icon, PROP_FONTICON_FONTSIZE),
        f64_value(source, PROP_FONTICONSOURCE_FONTSIZE)
    );
    assert_eq!(
        enum_value(icon, PROP_FONTICON_FONTSTYLE),
        enum_value(source, PROP_FONTICONSOURCE_FONTSTYLE)
    );
    assert_eq!(
        font_weight(icon, PROP_FONTICON_FONTWEIGHT),
        font_weight(source, PROP_FONTICONSOURCE_FONTWEIGHT)
    );
    assert_eq!(
        font_family_source(icon, PROP_FONTICON_FONTFAMILY),
        font_family_source(source, PROP_FONTICONSOURCE_FONTFAMILY)
    );
    assert_eq!(
        bool_value(icon, PROP_FONTICON_ISTEXTSCALEFACTORENABLED),
        bool_value(source, PROP_FONTICONSOURCE_ISTEXTSCALEFACTORENABLED)
    );
    assert_eq!(
        bool_value(icon, PROP_FONTICON_MIRROREDWHENRIGHTTOLEFT),
        bool_value(source, PROP_FONTICONSOURCE_MIRROREDWHENRIGHTTOLEFT)
    );
}

/// Uno `IconSourceApiTests.BitmapIconSourceTest`.
#[test]
fn bitmap_icon_source_test() {
    install_default_text_brushes();
    let source = BitmapIconSource::create();
    let icon = IconSource::create_icon_element(&source).expect("BitmapIcon");
    assert_eq!(icon.type_index(), TypeIndex(TYPE_BITMAPICON));
    assert!(IconSource::foreground(&source).is_none());
    assert!(BitmapIconSource::uri_source(&source).is_none());
    assert!(BitmapIcon::uri_source(&icon).is_none());
    assert_eq!(
        bool_value(&icon, PROP_BITMAPICON_SHOWASMONOCHROME),
        bool_value(&source, PROP_BITMAPICONSOURCE_SHOWASMONOCHROME)
    );
    IconSource::set_foreground(&source, Some(&solid(RED))).expect("Foreground");
    let uri = uno_types::Uri::parse(ASSET_URI).expect("uri");
    BitmapIconSource::set_uri_source(&source, Some(uri.clone()));
    source
        .set_value(PropertyIndex(PROP_BITMAPICONSOURCE_SHOWASMONOCHROME), Value::Bool(false))
        .expect("ShowAsMonochrome");
    assert_eq!(
        brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 })
    );
    assert_eq!(BitmapIconSource::uri_source(&source), Some(uri.clone()));
    assert_eq!(BitmapIcon::uri_source(&icon), Some(uri));
    assert!(!bool_value(&source, PROP_BITMAPICONSOURCE_SHOWASMONOCHROME));
    assert!(!bool_value(&icon, PROP_BITMAPICON_SHOWASMONOCHROME));
}

/// Uno `IconSourceApiTests.PathIconSourceTest`.
#[test]
fn path_icon_source_test() {
    install_default_text_brushes();
    let source = PathIconSource::create();
    let icon = IconSource::create_icon_element(&source).expect("PathIcon");
    assert_eq!(icon.type_index(), TypeIndex(TYPE_PATHICON));
    assert!(IconSource::foreground(&source).is_none());
    assert_eq!(
        source.get_value(PropertyIndex(PROP_PATHICONSOURCE_DATA)),
        icon.get_value(PropertyIndex(PROP_PATHICON_DATA))
    );
    IconSource::set_foreground(&source, Some(&solid(RED))).expect("Foreground");
    let rectangle = RectangleGeometry::create();
    source
        .set_value(PropertyIndex(PROP_PATHICONSOURCE_DATA), Value::Object(rectangle.clone()))
        .expect("Data");
    assert_eq!(
        brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
        Some(Color { a: 255, r: 255, g: 0, b: 0 })
    );
    let source_data = object_of(&source, PROP_PATHICONSOURCE_DATA).expect("source Data");
    let icon_data = object_of(&icon, PROP_PATHICON_DATA).expect("icon Data");
    assert!(source_data.ptr_eq(&rectangle));
    assert!(icon_data.ptr_eq(&rectangle));
}
}

// --- Task 1: AnimatedIcon static v1 (quick task 261219-oaa) ---------------------------------

mod animated_icon_tests {
    use super::*;

    fn grid_with(child: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        let grid = Grid::create();
        let children = Panel::children(&grid).expect("Grid children");
        UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
        grid
    }

    fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
        let children = Panel::children(parent).expect("children");
        UIElementCollection::append(&children, Value::Object(child.clone())).expect("append");
    }

    fn clear_children(parent: &Strong<DependencyObject>) {
        let children = Panel::children(parent).expect("children");
        UIElementCollection::clear(&children).expect("clear");
    }

    /// Loaded follows layout (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6166-6177).
    fn load(root: &support::TestRoot, content: &Strong<DependencyObject>) {
        root.set_content(content);
        root.layout().expect("layout");
        root.pump();
        root.layout().expect("layout");
    }

    /// The static v1 type is an activatable `IconElement`.
    #[test]
    fn animated_icon_activates_by_name() {
        let icon = activate("Microsoft.UI.Xaml.Controls.AnimatedIcon").expect("activates");
        assert_eq!(icon.type_index(), TypeIndex(TYPE_ANIMATEDICON));
        assert!(is_assignable_from(TypeIndex(TYPE_ICONELEMENT), icon.type_index()));
        assert!(IconElement::child(&icon).is_none(), "no child until a fallback source is set");
    }

    /// Uno `AnimatedIconTests.SettingStateOnParentPropagatesToChildAnimatedIcon`.
    #[test]
    fn setting_state_on_parent_propagates_to_child_animated_icon() {
        let icon = AnimatedIcon::create();
        let parent = grid_with(&icon);
        AnimatedIcon::set_state(&parent, "Initial State").expect("State");
        let root = window(100.0, 100.0);
        load(&root, &parent);

        AnimatedIcon::set_state(&parent, "Test State").expect("State");
        assert_eq!(AnimatedIcon::get_state(&icon), "Test State");
    }

    /// Uno `AnimatedIconTests.SettingStateOnGrandParentPropagatesToGrandChildAnimatedIcon`.
    #[test]
    fn setting_state_on_grand_parent_propagates_to_grand_child_animated_icon() {
        let icon = AnimatedIcon::create();
        let parent = grid_with(&icon);
        let grand_parent = grid_with(&parent);
        AnimatedIcon::set_state(&grand_parent, "Initial State").expect("State");
        let root = window(100.0, 100.0);
        load(&root, &grand_parent);

        AnimatedIcon::set_state(&grand_parent, "Test State").expect("State");
        assert_eq!(AnimatedIcon::get_state(&icon), "Test State");
    }

    /// Uno `AnimatedIconTests.ChangingVisualTrees`: the icon follows the ancestor it is loaded
    /// under, not the one it left.
    #[test]
    fn changing_visual_trees() {
        let icon = AnimatedIcon::create();
        let parent = grid_with(&icon);
        let grand_parent = grid_with(&parent);
        let new_parent = Grid::create();
        AnimatedIcon::set_state(&parent, "Initial State").expect("State");
        let root = window(100.0, 100.0);
        load(&root, &grand_parent);

        AnimatedIcon::set_state(&parent, "Test State").expect("State");
        assert_eq!(AnimatedIcon::get_state(&icon), "Test State");

        clear_children(&parent);
        append_child(&new_parent, &icon);
        clear_children(&grand_parent);
        append_child(&grand_parent, &new_parent);
        AnimatedIcon::set_state(&new_parent, "Initial State").expect("State");
        root.layout().expect("layout");
        root.pump();

        AnimatedIcon::set_state(&new_parent, "Test State2").expect("State");
        assert_eq!(AnimatedIcon::get_state(&icon), "Test State2");

        AnimatedIcon::set_state(&parent, "Bad State").expect("State");
        assert_ne!(AnimatedIcon::get_state(&icon), "Bad State");
    }

    /// Uno `AnimatedIconTests.SettingStateOnParentDoesNotPropagateToChildNonAnimatedIcon`.
    #[test]
    fn setting_state_on_parent_does_not_propagate_to_child_non_animated_icon() {
        let icon = AnimatedIcon::create();
        let child_grid = grid_with(&icon);
        let parent = grid_with(&child_grid);
        AnimatedIcon::set_state(&parent, "Initial State").expect("State");
        let root = window(100.0, 100.0);
        load(&root, &parent);

        AnimatedIcon::set_state(&parent, "Test State").expect("State");
        assert_ne!(AnimatedIcon::get_state(&child_grid), "Test State");
        assert_eq!(AnimatedIcon::get_state(&icon), "Test State");
    }

    /// Uno `AnimatedIconTests.AddingAnimatedIconToGridWithoutAStateDoesNotPropogateState`.
    #[test]
    fn adding_animated_icon_to_grid_without_astate_does_not_propogate_state() {
        let icon = AnimatedIcon::create();
        let parent = grid_with(&icon);
        let root = window(100.0, 100.0);
        load(&root, &parent);

        AnimatedIcon::set_state(&parent, "Test State").expect("State");
        assert_ne!(AnimatedIcon::get_state(&icon), "Test State");
    }

    /// Uno `AnimatedIconTests.CanSetStateOnAnimatedIconDirectlyWithoutPropagationToChild`.
    #[test]
    fn can_set_state_on_animated_icon_directly_without_propagation_to_child() {
        let icon = AnimatedIcon::create();
        let source = SymbolIconSource::create();
        source
            .set_value(PropertyIndex(PROP_SYMBOLICONSOURCE_SYMBOL), Value::Enum(57615))
            .expect("Symbol.Home");
        AnimatedIcon::set_fallback_icon_source(&icon, Some(&source)).expect("FallbackIconSource");
        let root = window(100.0, 100.0);
        load(&root, &icon);

        AnimatedIcon::set_state(&icon, "Test State").expect("State");
        assert_eq!(AnimatedIcon::get_state(&icon), "Test State");
        let child = IconElement::child(&icon).expect("fallback child");
        assert_ne!(AnimatedIcon::get_state(&child), "Test State");
    }

    /// Uno `AnimatedIconTests.ForegroundInheritsFromParent`: the icon inherits its parent's
    /// foreground, and the fallback element inherits the icon's foreground.
    #[test]
    fn foreground_inherits_from_parent() {
        install_default_text_brushes();
        let icon = AnimatedIcon::create();
        let source = SymbolIconSource::create();
        source
            .set_value(PropertyIndex(PROP_SYMBOLICONSOURCE_SYMBOL), Value::Enum(57615))
            .expect("Symbol.Home");
        AnimatedIcon::set_fallback_icon_source(&icon, Some(&source)).expect("FallbackIconSource");
        let parent = ContentControl::create();
        ContentControl::set_content(&parent, Value::Object(icon.clone())).expect("Content");
        let root = window(100.0, 100.0);
        load(&root, &parent);

        let red = solid(0xFFFF_0000);
        set_object(&parent, uno_meta::tables::PROP_CONTROL_FOREGROUND, &red);
        assert_eq!(
            brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
            Some(Color { a: 255, r: 255, g: 0, b: 0 })
        );
        let fallback = IconElement::child(&icon).expect("fallback child");
        assert_eq!(
            brush_color(&fallback.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
            Some(Color { a: 255, r: 255, g: 0, b: 0 }),
            "the fallback icon inherits AnimatedIcon.Foreground"
        );

        let blue = solid(0xFF00_00FF);
        set_object(&icon, PROP_ICONELEMENT_FOREGROUND, &blue);
        assert_eq!(
            brush_color(&icon.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
            Some(Color { a: 255, r: 0, g: 0, b: 255 })
        );
        assert_eq!(
            brush_color(&fallback.get_value(PropertyIndex(PROP_ICONELEMENT_FOREGROUND))),
            Some(Color { a: 255, r: 0, g: 0, b: 255 }),
            "the fallback icon follows the icon's own Foreground"
        );
    }
}

mod given_animated_icon {
    use super::*;

    fn symbol_source(symbol: i64) -> Strong<DependencyObject> {
        let source = SymbolIconSource::create();
        source
            .set_value(PropertyIndex(PROP_SYMBOLICONSOURCE_SYMBOL), Value::Enum(symbol))
            .expect("Symbol");
        source
    }

    /// Uno `Given_AnimatedIcon.When_FallbackIconSource_Changes_Then_Single_Fallback_Shown`:
    /// replacing the fallback replaces the single child; clearing it removes the child.
    #[test]
    fn when_fallback_icon_source_changes_then_single_fallback_shown() {
        let icon = AnimatedIcon::create();
        assert!(IconElement::child(&icon).is_none());
        AnimatedIcon::set_fallback_icon_source(&icon, Some(&symbol_source(57615)))
            .expect("FallbackIconSource");
        let root = window(100.0, 100.0);
        root.set_content(&icon);
        root.pump();
        root.layout().expect("layout");

        let child = IconElement::child(&icon).expect("SymbolIcon fallback");
        assert_eq!(child.type_index(), TypeIndex(TYPE_SYMBOLICON));
        assert_eq!(enum_value(&child, PROP_SYMBOLICON_SYMBOL), 57615, "Symbol.Home");

        let font_source = FontIconSource::create();
        font_source
            .set_value(PropertyIndex(PROP_FONTICONSOURCE_GLYPH), Value::Str("\u{E909}".into()))
            .expect("Glyph");
        AnimatedIcon::set_fallback_icon_source(&icon, Some(&font_source)).expect("FallbackIconSource");
        root.layout().expect("layout");
        let child = IconElement::child(&icon).expect("FontIcon fallback");
        assert_eq!(child.type_index(), TypeIndex(TYPE_FONTICON));
        let text = IconElement::child(&child).expect("TextBlock child");
        assert_eq!(glyph_text(&text), "\u{E909}");

        AnimatedIcon::set_fallback_icon_source(&icon, None).expect("clear FallbackIconSource");
        assert!(IconElement::child(&icon).is_none(), "clearing removes the fallback child");
    }

    /// Uno `Given_AnimatedIcon.When_Ancestor_State_Changes_Then_Icon_State_Follows`.
    #[test]
    fn when_ancestor_state_changes_then_icon_state_follows() {
        let icon = AnimatedIcon::create();
        let host = Grid::create();
        support::append_child(&host, &icon);
        AnimatedIcon::set_state(&host, "Normal").expect("State");
        let root = window(100.0, 100.0);
        root.set_content(&host);
        // Loaded follows layout (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6166-6177).
        root.layout().expect("layout");
        root.pump();
        assert_eq!(AnimatedIcon::get_state(&icon), "Normal");

        AnimatedIcon::set_state(&host, "PointerOver").expect("State");
        assert_eq!(AnimatedIcon::get_state(&icon), "PointerOver");
    }

    /// Uno `Given_AnimatedIcon.When_Unloaded_From_Ancestor_With_State_Then_Not_Rooted_By_Ancestor`.
    #[test]
    fn when_unloaded_from_ancestor_with_state_then_not_rooted_by_ancestor() {
        let host = Grid::create();
        AnimatedIcon::set_state(&host, "Normal").expect("State");
        let icon = AnimatedIcon::create();
        support::append_child(&host, &icon);
        let root = window(100.0, 100.0);
        root.set_content(&host);
        // Loaded follows layout (winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6166-6177).
        root.layout().expect("layout");
        root.pump();
        assert_eq!(AnimatedIcon::get_state(&icon), "Normal");
        assert_eq!(
            host.property_changed_callback_count(PropertyIndex(PROP_ANIMATEDICON_STATE)),
            1
        );

        let weak = icon.downgrade();
        UIElementCollection::clear(&Panel::children(&host).expect("children")).expect("clear");
        root.pump();
        assert_eq!(
            host.property_changed_callback_count(PropertyIndex(PROP_ANIMATEDICON_STATE)),
            0,
            "unload revokes the ancestor State subscription"
        );
        drop(icon);
        assert!(weak.upgrade().is_none(), "the ancestor does not root the icon");
    }

    thread_local! {
        static MOVED: RefCell<Option<(Strong<DependencyObject>, Strong<DependencyObject>)>> = const { RefCell::new(None) };
    }

    /// Takes the icon out of its host and puts it back.
    extern "C" fn move_the_icon(_: *mut c_void, _: &DependencyObject, _: &mut uno_element::RoutedEventArgs) {
        let Some((host, icon)) = MOVED.with_borrow_mut(Option::take) else { return };
        UIElementCollection::clear(&Panel::children(&host).expect("children")).expect("clear");
        support::append_child(&host, &icon);
    }

    /// The first item of an `ItemsRepeater` leaves the tree and comes back while Loaded is raised.
    /// Its Unloaded is queued, so it arrives after the Loaded of the same pass.
    #[test]
    fn an_icon_that_left_and_came_back_in_one_loaded_pass_still_follows_its_ancestor() {
        let (panel, first, host, icon) = (StackPanel::create(), Border::create(), Grid::create(), AnimatedIcon::create());
        AnimatedIcon::set_state(&host, "Normal").expect("State");
        support::append_child(&host, &icon);
        support::append_child(&panel, &first);
        support::append_child(&panel, &host);
        MOVED.set(Some((host.clone(), icon.clone())));
        UIElement::add_handler(
            &first,
            uno_element::EventIndex(uno_meta::tables::EVENT_FRAMEWORKELEMENT_LOADED),
            move_the_icon,
            std::ptr::null_mut(),
            None,
            false,
        );
        let root = window(100.0, 100.0);
        root.set_content(&panel);
        for _ in 0..2 {
            root.layout().expect("layout");
            root.pump();
        }
        assert!(MOVED.with_borrow(Option::is_none), "the icon was moved");
        assert_eq!(AnimatedIcon::get_state(&icon), "Normal");

        AnimatedIcon::set_state(&host, "PointerOver").expect("State");
        assert_eq!(AnimatedIcon::get_state(&icon), "PointerOver");
    }
}

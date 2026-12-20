//! TextBlock high-contrast backplate (A11Y-02): under high contrast a `SystemColorWindowColor`
//! rectangle is drawn behind each text run (WinUI `CTextBlock::RenderBackplateIfRequired`, Uno
//! `UnicodeText.Draw`'s backplates) and the text takes `SystemColorWindowTextColor`; under Light
//! and Dark nothing is drawn behind the text.

use std::sync::Arc;

use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_ACTUALHEIGHT, PROP_FRAMEWORKELEMENT_ACTUALWIDTH, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_TEXT,
    PROP_UIELEMENT_HIGHCONTRASTADJUSTMENT,
};
use uno_props::{DependencyObject, Theme, Value};
use uno_styling::framework_theming::FixedSystemSettings;
use uno_types::Color;

/// A palette `SystemColorWindowColor` no other pixel of the scene can produce.
const WINDOW: Color = Color { a: 255, r: 0x10, g: 0x20, b: 0x30 };
/// The palette `SystemColorWindowTextColor`, which replaces the TextBlock's own foreground.
const TEXT: Color = Color { a: 255, r: 0xFF, g: 0xFF, b: 0x00 };

fn f64_of(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        other => panic!("not a double: {other:?}"),
    }
}

type RenderResult = (Vec<(usize, usize)>, Vec<(usize, usize)>, (f64, f64));

/// Renders a white 24px "Backplate text" TextBlock at the top-left of a 300x100 window under
/// `settings`, optionally with `HighContrastAdjustment` set; returns the pixels at the window
/// colour as `(x, y)` and the TextBlock's size.
/// Also returns the pixels at the high-contrast text colour.
fn render(settings: FixedSystemSettings, adjustment: Option<i64>) -> RenderResult {
    let mut host = uno_host_headless::HeadlessHost::new(300.0, 100.0, 1.0).expect("headless host");
    uno_host_headless::apply_system_settings(Arc::new(settings), 1.0);
    let block = uno_element::TextBlock::create();
    block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), Value::Str("Backplate text".into())).expect("Text");
    block.set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(24.0)).expect("FontSize");
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
            Value::Object(uno_props::SolidColorBrush::from_string("#FFFFFFFF").expect("brush")),
        )
        .expect("Foreground");
    block.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT), Value::Enum(0)).expect("Left");
    block.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT), Value::Enum(0)).expect("Top");
    if let Some(adjustment) = adjustment {
        block.set_value(PropertyIndex(PROP_UIELEMENT_HIGHCONTRASTADJUSTMENT), Value::Enum(adjustment)).expect("adjustment");
    }
    host.set_content(block.clone()).expect("content");
    host.run_until_idle().expect("idle");
    let pixels = host.pixels();
    let at = |color: Color| -> Vec<(usize, usize)> {
        pixels
            .chunks(4)
            .enumerate()
            .filter(|(_, px)| px == &[color.r, color.g, color.b, color.a])
            .map(|(index, _)| (index % 300, index / 300))
            .collect()
    };
    let (window, text) = (at(WINDOW), at(TEXT));
    let size = (f64_of(&block, PROP_FRAMEWORKELEMENT_ACTUALWIDTH), f64_of(&block, PROP_FRAMEWORKELEMENT_ACTUALHEIGHT));
    uno_styling::framework_theming::clear_system_settings();
    (window, text, size)
}

fn high_contrast() -> FixedSystemSettings {
    FixedSystemSettings {
        base_theme: Theme::Dark,
        high_contrast: true,
        palette: vec![("SystemColorWindowColor", WINDOW), ("SystemColorWindowTextColor", TEXT)],
        ..FixedSystemSettings::dark()
    }
}

#[test]
fn high_contrast_text_block_draws_window_color_backplate_behind_its_text() {
    let (backplate, text, (width, height)) = render(high_contrast(), None);
    // The glyphs take SystemColorWindowTextColor over the white Foreground.
    assert!(text.len() > 100, "high-contrast text pixels: {}", text.len());
    // The text run's line box (about 300 x 32 px) is mostly backplate between the glyphs.
    assert!(backplate.len() > 1000, "backplate pixels: {}", backplate.len());
    // It stays inside the TextBlock (the cluster rects' +1 px trailing overlap aside).
    for &(x, y) in &backplate {
        assert!(x as f64 <= width + 1.0 && y as f64 <= height + 1.0, "({x}, {y}) outside {width}x{height}");
    }
}

#[test]
fn light_and_dark_text_block_draw_no_backplate() {
    for settings in [FixedSystemSettings::light(), FixedSystemSettings::dark()] {
        let palette = FixedSystemSettings {
            palette: vec![("SystemColorWindowColor", WINDOW), ("SystemColorWindowTextColor", TEXT)],
            ..settings
        };
        let (backplate, text, _) = render(palette, None);
        assert!(text.is_empty(), "no high-contrast foreground outside high contrast");
        assert!(backplate.is_empty(), "no backplate outside high contrast: {} pixels", backplate.len());
    }
}

#[test]
fn high_contrast_adjustment_none_draws_no_backplate() {
    let (backplate, text, _) = render(high_contrast(), Some(0));
    assert!(text.is_empty(), "HighContrastAdjustment=None keeps the TextBlock foreground");
    assert!(backplate.is_empty(), "HighContrastAdjustment=None: {} pixels", backplate.len());
}

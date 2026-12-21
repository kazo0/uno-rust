//! Text-scale changes at runtime (A11Y-02, RESEARCH Pitfall 6): `set_text_scale_factor` walks
//! the live content roots and re-measures text, honouring `IsTextScaleFactorEnabled`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/RichTextServices/TextRunProperties.cs

mod support;

use uno_base::Strong;
use uno_element::{FontFamily, Popup, StackPanel, TextBlock, UIElement};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED,
    PROP_TEXTBLOCK_TEXT,
};
use uno_props::{DependencyObject, Value};
use uno_text::{set_text_scale_factor, text_scale_factor};
use uno_types::SizeF;

/// Restores the thread's text scale when a test ends.
struct ScaleGuard(f32);

impl Drop for ScaleGuard {
    fn drop(&mut self) {
        set_text_scale_factor(self.0);
    }
}

fn block(text: &str, scale_enabled: bool) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    for (property, value) in [
        (PROP_TEXTBLOCK_FONTFAMILY, Value::Object(FontFamily::create("Noto Sans"))),
        (PROP_TEXTBLOCK_FONTSIZE, Value::F64(14.0)),
        (PROP_TEXTBLOCK_TEXT, Value::Str(text.into())),
        (PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED, Value::Bool(scale_enabled)),
    ] {
        block.set_value(PropertyIndex(property), value).expect("TextBlock property");
    }
    block
}

/// A live root hosting `blocks` in a StackPanel, laid out once at scale 1.0.
fn live(blocks: &[&Strong<DependencyObject>]) -> support::TestRoot {
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    let panel = StackPanel::create();
    for block in blocks {
        support::append_child(&panel, block);
    }
    root.set_content(&panel);
    root.layout().expect("layout");
    root
}

#[test]
fn existing_text_re_lays_out_after_a_scale_change() {
    support::install_committed_fonts();
    let _guard = ScaleGuard(text_scale_factor());
    set_text_scale_factor(1.0);
    let text = block("Scaled text", true);
    let root = live(&[&text]);
    let before = UIElement::desired_size(&text);

    set_text_scale_factor(1.5);
    root.layout().expect("layout");

    let after = UIElement::desired_size(&text);
    assert!(after.width > before.width, "width grows: {before:?} -> {after:?}");
    assert!(after.height > before.height, "height grows: {before:?} -> {after:?}");

    set_text_scale_factor(1.0);
    root.layout().expect("layout");
    assert_eq!(UIElement::desired_size(&text), before, "scale 1.0 restores the layout");
}

#[test]
fn text_scale_factor_disabled_block_does_not_scale() {
    support::install_committed_fonts();
    let _guard = ScaleGuard(text_scale_factor());
    set_text_scale_factor(1.0);
    let fixed = block("Fixed text", false);
    let scaled = block("Fixed text", true);
    let root = live(&[&fixed, &scaled]);
    let fixed_before = UIElement::desired_size(&fixed);

    set_text_scale_factor(2.0);
    root.layout().expect("layout");

    assert_eq!(UIElement::desired_size(&fixed), fixed_before, "IsTextScaleFactorEnabled=false");
    assert!(UIElement::desired_size(&scaled).height > fixed_before.height);
}

/// WinUI `CPopup::RecursiveInvalidateFontSize` (Popup.cpp:3569-3578) forwards the scale walk
/// into an open popup's child; a popup child that was detached while the scale changed
/// re-resolves its text when it re-enters the tree (ContentDialog's LayoutRoot on reopen).
#[test]
fn popup_text_follows_live_scale_change_and_reopen() {
    support::install_committed_fonts();
    let _guard = ScaleGuard(text_scale_factor());
    set_text_scale_factor(1.0);
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    let panel = StackPanel::create();
    root.set_content(&panel);
    root.layout().expect("layout");

    let popup = Popup::create();
    let content = StackPanel::create();
    let scaled = block("Popup text", true);
    let fixed = block("Fixed popup text", false);
    support::append_child(&content, &scaled);
    support::append_child(&content, &fixed);
    Popup::set_child(&popup, Some(&content)).expect("popup child");
    Popup::set_is_open(&popup, true).expect("open");
    root.layout().expect("layout");
    let scaled_before = UIElement::desired_size(&scaled);
    let fixed_before = UIElement::desired_size(&fixed);

    set_text_scale_factor(1.5);
    root.layout().expect("layout");
    let open_scaled = UIElement::desired_size(&scaled);
    assert!(
        open_scaled.width > scaled_before.width && open_scaled.height > scaled_before.height,
        "open popup text scales: {scaled_before:?} -> {open_scaled:?}"
    );
    assert_eq!(UIElement::desired_size(&fixed), fixed_before, "IsTextScaleFactorEnabled=false in an open popup");

    Popup::set_is_open(&popup, false).expect("close");
    Popup::set_child(&popup, None).expect("detach");
    set_text_scale_factor(2.0);
    root.layout().expect("layout");
    Popup::set_child(&popup, Some(&content)).expect("reattach");
    Popup::set_is_open(&popup, true).expect("reopen");
    root.layout().expect("layout");
    let reopened = UIElement::desired_size(&scaled);
    assert!(
        reopened.width > open_scaled.width && reopened.height > open_scaled.height,
        "reopened popup text re-measures at 200%: {open_scaled:?} -> {reopened:?}"
    );
    assert_eq!(UIElement::desired_size(&fixed), fixed_before, "IsTextScaleFactorEnabled=false after reopen");
}

#[test]
fn invalid_or_unchanged_scale_is_ignored() {
    support::install_committed_fonts();
    let _guard = ScaleGuard(text_scale_factor());
    set_text_scale_factor(1.5);
    let text = block("Text", true);
    let root = live(&[&text]);
    let before = UIElement::desired_size(&text);

    for invalid in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
        set_text_scale_factor(invalid);
        assert_eq!(text_scale_factor(), 1.5, "{invalid} is ignored");
    }
    set_text_scale_factor(1.5);
    root.layout().expect("layout");
    assert_eq!(UIElement::desired_size(&text), before);
}

/// WinUI shapes every run of a TextBlock at `TextFormatting::GetScaledFontSize`
/// (TextBlock.cpp:1222 builds the DWrite text format at the scaled size, and DWrite font fallback
/// keeps the format's size), so a run drawn from a fallback font grows with the text scale exactly
/// as a primary-font run does. Uno passes the unscaled `InlineState.FontSize` to
/// `GetFallbackFont` (`UnicodeText.ShapedText.cs:293`) and keeps fallback runs at 100%; the port
/// follows WinUI (tracking/deviations/08-53-text-scale-fallback-runs.md).
#[test]
fn fallback_font_run_scales_like_primary_run() {
    support::install_committed_fonts();
    let _guard = ScaleGuard(text_scale_factor());
    set_text_scale_factor(1.0);
    // Noto Sans has no Devanagari: "नमस्ते" comes from the NotoSansDevanagari fallback.
    let primary = block("Latin text", true);
    let fallback = block("नमस्ते", true);
    let root = live(&[&primary, &fallback]);
    let primary_before = UIElement::desired_size(&primary);
    let fallback_before = UIElement::desired_size(&fallback);

    set_text_scale_factor(1.5);
    root.layout().expect("layout");
    let primary_after = UIElement::desired_size(&primary);
    let fallback_after = UIElement::desired_size(&fallback);

    let expected = uno_text::scale_font_size(14.0, 1.5, true) / 14.0;
    for (name, before, after) in [
        ("primary", primary_before, primary_after),
        ("fallback", fallback_before, fallback_after),
    ] {
        let ratio = after.width / before.width;
        assert!(
            (ratio - expected).abs() < 0.06,
            "{name} run width scales by {expected}: {before:?} -> {after:?} ({ratio})"
        );
        assert!(after.height > before.height, "{name} line grows: {before:?} -> {after:?}");
    }
}

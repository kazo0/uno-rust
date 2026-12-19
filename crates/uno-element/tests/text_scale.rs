//! Text-scale changes at runtime (A11Y-02, RESEARCH Pitfall 6): `set_text_scale_factor` walks
//! the live content roots and re-measures text, honouring `IsTextScaleFactorEnabled`.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/RichTextServices/TextRunProperties.cs

mod support;

use uno_base::Strong;
use uno_element::{FontFamily, StackPanel, TextBlock, UIElement};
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

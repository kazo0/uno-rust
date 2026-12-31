//! `Microsoft.UI.Xaml.Controls.TextBlock`: the text element (TREE-01, REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/TextBlock.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextBlock_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs
//! Implements: Microsoft.UI.Xaml.Controls.TextBlock
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ICU.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_TextScaling.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/TextBlockTests/Given_TextBlock.cs
//!
//! Layout and rendering go through `uno_text::UnicodeText` (port of Uno's `UnicodeText.cs`):
//! `MeasureOverride` parses the text at the available size without the padding, adds the
//! padding and ceiling-rounds to the rasterization grid when `UseLayoutRounding` is set
//! (`TextBlock.cs:1680-1708`); `ArrangeOverride` re-parses at the final size when it differs
//! from the measured size (`TextBlock.cs:1868-1917`); `record` translates by the padding and
//! replays the layout's glyph runs (`TextBlock.cs:1966-2000`). The font collection is the one
//! installed on the UI thread (D-09); no font file is opened here (D-18).
//!
//! `OnCreateAutomationPeer` returns a `TextBlockAutomationPeer` whose Text pattern is a
//! `TextAdapter` handing out `TextRangeAdapter` ranges over the flattened inline text
//! (`text_block_automation_peer`, `text_adapter`, `text_range_adapter`).

use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use uno_base::{Strong, Weak};
use uno_dispatch::{DispatcherQueue, DispatcherQueuePriority};
use uno_gfx::{Color, DrawingFactory, DrawingSession, FontStretch, FontStyle, FontWeight, PointF};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{
    EVENT_TEXTBLOCK_ISTEXTTRIMMEDCHANGED, PROP_FONTFAMILY_SOURCE,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_TEXTBLOCK_BASELINEOFFSET,
    PROP_TEXTBLOCK_CHARACTERSPACING, PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE,
    PROP_TEXTBLOCK_FONTSTRETCH, PROP_TEXTBLOCK_FONTSTYLE, PROP_TEXTBLOCK_FONTWEIGHT,
    PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_INLINES, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED,
    PROP_TEXTBLOCK_LINEHEIGHT, PROP_TEXTBLOCK_LINESTACKINGSTRATEGY, PROP_TEXTBLOCK_MAXLINES,
    PROP_TEXTBLOCK_PADDING, PROP_TEXTBLOCK_TEXT, PROP_TEXTBLOCK_TEXTALIGNMENT,
    PROP_TEXTBLOCK_TEXTDECORATIONS, PROP_TEXTBLOCK_TEXTHIGHLIGHTERS,
    PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED, PROP_TEXTBLOCK_ISTEXTTRIMMED,
    PROP_TEXTBLOCK_SELECTIONFLYOUT, PROP_TEXTBLOCK_SELECTIONHIGHLIGHTCOLOR,
    PROP_TEXTBLOCK_TEXTLINEBOUNDS, PROP_UIELEMENT_CONTEXTFLYOUT,
    PROP_TEXTBLOCK_TEXTTRIMMING, PROP_TEXTBLOCK_TEXTWRAPPING, PROP_RUN_FLOWDIRECTION,
    PROP_TEXTELEMENT_CHARACTERSPACING,
    PROP_TEXTELEMENT_FONTFAMILY,
    PROP_TEXTELEMENT_FONTSIZE, PROP_TEXTELEMENT_FONTSTRETCH, PROP_TEXTELEMENT_FONTSTYLE,
    PROP_TEXTELEMENT_FONTWEIGHT, PROP_TEXTELEMENT_FOREGROUND,
    PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED, PROP_TEXTELEMENT_TEXTDECORATIONS, TYPE_FONTFAMILY,
    TYPE_INLINECOLLECTION, TYPE_TEXTBLOCK,
};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, StructValue, Theme, Value};
use uno_text::{
    FlowDirection, LineStackingStrategy, ShapingCache, TextAlignment, TextHighlight, TextLineBounds,
    TextParagraphProperties, TextRunProperties, TextTrimming, TextWrapping, UnicodeText,
};
use uno_types::{RectF, SizeF};

use crate::content_root::rasterization_scale_for;
use crate::documents::text_highlighter::TextHighlighter;
use crate::documents::text_highlighter_collection::TextHighlighterCollection;
use crate::framework_element::FRAMEWORK_ELEMENT_VTABLE;
use crate::inline_collection::{InlineCollection, create_inline_collection_with_owner};
use crate::line_break::LineBreak;
use crate::run::Run;
use crate::span::Span;
use crate::ui_element::{UIElement, use_layout_rounding};

pub mod text_adapter;
mod text_block_automation_peer;
pub mod text_range_adapter;

pub(crate) static TEXT_BLOCK_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TEXTBLOCK),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_text_block),
    default_value: Some(text_block_default_value),
    on_property_changed: Some(text_block_property_changed),
    measure_override: Some(text_block_measure),
    arrange_override: Some(text_block_arrange),
    record: Some(text_block_record),
    hit_test_local: Some(text_block_hit_test_local),
    children_in_tab_focus_order: Some(text_block_focus_children),
    on_create_automation_peer: Some(text_block_automation_peer::on_create_automation_peer),
    ..ClassVTable::EMPTY
};

/// `GetDefaultInheritedPropertyValue` (xcpcore.cpp:1490-1499): an unset `Foreground` falls back
/// to the theme's `DefaultTextForegroundThemeBrush`.
fn text_block_default_value(object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    match property.0 {
        PROP_TEXTBLOCK_FOREGROUND => crate::framework_element::default_text_foreground(object),
        // `CTextBlock::GetDefaultValue2`: a `TextCommandBarFlyout` for both text flyouts.
        PROP_UIELEMENT_CONTEXTFLYOUT | PROP_TEXTBLOCK_SELECTIONFLYOUT => Some(
            crate::text_editing::text_command_bar_flyout::default_flyout(object, property.0),
        ),
        _ => None,
    }
}

/// `CTextBlock::HitTestLocalInternal` (TextBlock.cpp:2762-2774): the text block is hit inside
/// its arranged box.
fn text_block_hit_test_local(element: &DependencyObject, point: PointF) -> bool {
    let size = UIElement::render_size(element);
    size.width > 0.0
        && size.height > 0.0
        && point.x >= 0.0
        && point.y >= 0.0
        && point.x < size.width
        && point.y < size.height
}

/// Per-TextBlock layout state: the last parsed `UnicodeText` and its shaping cache
/// (`TextBlock.ParsedText` and the shaping it reuses across sizes).
#[derive(Default)]
struct TextBlockData {
    shaping_cache: ShapingCache,
    layout: Option<UnicodeText>,
    measured_available: Option<SizeF>,
    calculated: SizeF,
    /// Set while `Text` is being synchronized from the inline tree, so the `Text` property hook
    /// does not replace the inlines it was just derived from.
    syncing_text: bool,
    /// The foreground, highlighters or decorations changed since the layout baked its run style.
    /// The next record re-parses at the last available size to pick up the change (Uno's
    /// `UnicodeText.Draw` resolves the run brushes at draw time).
    foreground_stale: bool,
    /// The TextBlock's effective Foreground colour the layout's runs were baked with. Record
    /// re-bakes when the Foreground resolves differently now without a property change on the
    /// block (the default `DefaultTextForegroundThemeBrush` resolved after load or in another
    /// theme), so the drawn colour is the one the property reads at draw time.
    baked_foreground: Option<Color>,
    /// The high-contrast colours of the last recorded drawing.
    drawn_high_contrast: Option<(Color, Color)>,
    /// The text scale factor the current layout was shaped at (`TextFormatting` font size).
    /// A retained block that re-enters the tree at a different scale re-measures from this.
    baked_text_scale: Option<f32>,
    /// `TextBlock.CustomTextLayout` is set (Uno's internal `ICustomTextLayout`): the block's
    /// parsed text is not a `UnicodeText`, so its shaping cannot be reused.
    custom_text_layout: bool,
    /// The text selection (`TextSelectionManager`'s anchor and moving end in UTF-16 units, the
    /// pointer state and the default text flyouts), meaningful while `IsTextSelectionEnabled`
    /// is set.
    selection_state: crate::text_editing::text_selection::SelectionState,
    /// The Text pattern provider the peer created (`TextBlockAutomationPeer::m_tpTextPattern`),
    /// kept here because the peer's own state slot is `AutomationPeerData`.
    text_adapter: Option<Strong<DependencyObject>>,
}

/// Sets or clears `TextBlock.CustomTextLayout` (`TextBlock.CustomLayout.cs`). A custom
/// layout's result is not a `UnicodeText`, so the block's shaping cache is dropped and the
/// next layout of its own shapes the text again
/// (`Given_TextBlock_ShapingCache.When_A_Custom_Layout_Was_Set_Text_Is_Shaped_Again`).
#[allow(dead_code)] // set by the rich-text layout host (Uno's internal ICustomTextLayout seam)
pub(crate) fn set_custom_text_layout(block: &DependencyObject, active: bool) {
    let changed = block
        .class_data_mut::<TextBlockData, _>(|data| {
            if data.custom_text_layout == active {
                return false;
            }
            data.custom_text_layout = active;
            data.shaping_cache = ShapingCache::new();
            data.layout = None;
            true
        })
        .unwrap_or(false);
    if changed {
        UIElement::invalidate_measure(block);
        UIElement::invalidate_render(block);
    }
}

/// The text-scale change walk (`uno_text::notify_text_scale_changed`, WinUI
/// `CCoreServices::UpdateFontScale` dirtying text, xcpcore.cpp:11078-11103): every TextBlock in
/// the live content roots re-measures, so its runs re-shape at the new factor (the shaping cache
/// is keyed by the scaled size). A block whose own `IsTextScaleFactorEnabled` is false keeps its
/// layout. Iterative over the visual tree (template children included); no borrow is held while
/// invalidating.
pub(crate) fn on_text_scale_changed() {
    for root in uno_styling::framework_theming::live_theme_roots() {
        invalidate_text_scale_in(&root);
    }
    // Open popups live in the per-content-root `PopupRoot`, a sibling of the root visual, so the
    // theme-root walk does not reach them. WinUI's `CPopup::RecursiveInvalidateFontSize`
    // (Popup.cpp:3569-3578) forwards the root walk into an open popup's child.
    for state in crate::content_root::live_root_states() {
        if let Some(popup_root) = state.popup_root() {
            invalidate_text_scale_in(&popup_root);
        }
    }
}

/// Invalidates measure and render of every scale-enabled TextBlock in `root`'s subtree
/// (`CUIElement::RecursiveInvalidateFontSize` / `CTextBlock::InvalidateFontSize`,
/// uielement.cpp:3498-3522, TextBlock.cpp:2285-2293).
fn invalidate_text_scale_in(root: &Strong<DependencyObject>) {
    let mut stack = vec![root.clone()];
    while let Some(node) = stack.pop() {
        let is_text_block = node.class_data::<TextBlockData, _>(|_| ()).is_some();
        if is_text_block && bool_value(&node, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED, true) {
            UIElement::invalidate_measure(&node);
            UIElement::invalidate_render(&node);
        }
        let count = crate::VisualTreeHelper::get_children_count(&node);
        stack.extend(
            (0..count as i32).filter_map(|index| crate::VisualTreeHelper::get_child(&node, index)),
        );
    }
}

/// An element entering the live tree: a retained TextBlock laid out at a different text scale
/// (for example a closed ContentDialog's LayoutRoot reopened after a live scale change) is
/// stale and re-measures. A block with `IsTextScaleFactorEnabled` false keeps its layout.
pub(crate) fn on_element_entering(element: &DependencyObject) {
    let stale = element
        .class_data::<TextBlockData, _>(|data| {
            data.baked_text_scale
                .is_some_and(|baked| baked != uno_text::text_scale_factor())
        })
        .unwrap_or(false);
    if stale && bool_value(element, PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED, true) {
        UIElement::invalidate_measure(element);
        UIElement::invalidate_render(element);
    }
}

/// A foreground brush of `block` changed (`brush_paint` live invalidation).
pub(crate) fn mark_foreground_stale(block: &DependencyObject) {
    block.class_data_mut::<TextBlockData, _>(|data| data.foreground_stale = true);
}

/// `CTextBlock::NotifyThemeChangedCore` (TextBlock.cpp:2069-2091): a theme walk can change the
/// colours of the text without a change of `Foreground`: the default text brush, the colour of a
/// Hyperlink and the high-contrast backplate. A walk that changes none of them draws nothing again.
fn on_theme_changed(_ctx: *mut c_void, block: &DependencyObject, old: Theme, new: Theme) {
    let (baked, drawn) = block
        .class_data::<TextBlockData, _>(|data| (data.baked_foreground, data.drawn_high_contrast))
        .unwrap_or_default();
    if old != new
        || baked != Some(foreground_color(block, PROP_TEXTBLOCK_FOREGROUND))
        || drawn != high_contrast_text_colors(block)
    {
        mark_foreground_stale(block);
        UIElement::invalidate_render(block);
    }
}

fn create_text_block(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = DependencyObject::with_type(type_index, &TEXT_BLOCK_VTABLE);
    object.set_class_data(TextBlockData::default());
    uno_props::theming::register_theme_changed_listener(
        &object,
        on_theme_changed,
        std::ptr::null_mut(),
    );
    let inlines =
        create_inline_collection_with_owner(TypeIndex(TYPE_INLINECOLLECTION), Some(&object));
    object
        .set_value(PropertyIndex(PROP_TEXTBLOCK_INLINES), Value::Object(inlines))
        .expect("TextBlock.Inlines");
    let highlighters = TextHighlighterCollection::create_with_owner(&object);
    let _ = object.set_value_internal(
        PropertyIndex(PROP_TEXTBLOCK_TEXTHIGHLIGHTERS),
        Value::Object(highlighters),
    );
    object
}

/// `TextBlock` property hooks (`TextBlock.cs` `On*Changed`): text and formatting changes
/// invalidate measure (and render, since a same-size text change still repaints); `Foreground`
/// invalidates render only.
fn text_block_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = TEXT_BLOCK_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_TEXTBLOCK_TEXT) {
        let syncing = object
            .class_data::<TextBlockData, _>(|data| data.syncing_text)
            .unwrap_or(false);
        if !syncing {
            let text = match &change.new_value {
                Value::Str(text) => text.to_string(),
                _ => String::new(),
            };
            replace_inlines_with_run(object, &text);
        }
    }
    if change.property == PropertyIndex(PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED) {
        crate::text_editing::text_selection::on_is_text_selection_enabled_changed(object);
    }
    if change.property == PropertyIndex(PROP_TEXTBLOCK_TEXT)
        && crate::text_editing::text_selection::selection(object) != (0, 0)
    {
        // `TextBlock.OnTextChanged`: a new text resets the selection.
        crate::text_editing::text_selection::select(object, 0, 0);
    }
    match change.property.0 {
        PROP_TEXTBLOCK_SELECTIONHIGHLIGHTCOLOR => UIElement::invalidate_render(object),
        PROP_TEXTBLOCK_FOREGROUND | PROP_TEXTBLOCK_TEXTHIGHLIGHTERS | PROP_TEXTBLOCK_TEXTDECORATIONS => {
            mark_foreground_stale(object);
            UIElement::invalidate_render(object);
        }
        PROP_TEXTBLOCK_TEXT
        | PROP_TEXTBLOCK_INLINES
        | PROP_TEXTBLOCK_FONTFAMILY
        | PROP_TEXTBLOCK_FONTSIZE
        | PROP_TEXTBLOCK_FONTWEIGHT
        | PROP_TEXTBLOCK_FONTSTYLE
        | PROP_TEXTBLOCK_FONTSTRETCH
        | PROP_TEXTBLOCK_CHARACTERSPACING
        | PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED
        | PROP_TEXTBLOCK_TEXTWRAPPING
        | PROP_TEXTBLOCK_TEXTTRIMMING
        | PROP_TEXTBLOCK_MAXLINES
        | PROP_TEXTBLOCK_LINEHEIGHT
        | PROP_TEXTBLOCK_LINESTACKINGSTRATEGY
        | PROP_TEXTBLOCK_TEXTLINEBOUNDS
        | PROP_TEXTBLOCK_TEXTALIGNMENT
        | PROP_TEXTBLOCK_PADDING
        | PROP_FRAMEWORKELEMENT_FLOWDIRECTION => {
            UIElement::invalidate_measure(object);
            UIElement::invalidate_render(object);
        }
        _ => {}
    }
}

fn f64_value(element: &DependencyObject, property: u32) -> f32 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value as f32,
        _ => 0.0,
    }
}

fn i32_value(element: &DependencyObject, property: u32) -> i32 {
    match element.get_value(PropertyIndex(property)) {
        Value::I32(value) => value,
        _ => 0,
    }
}

fn bool_value(element: &DependencyObject, property: u32, default: bool) -> bool {
    match element.get_value(PropertyIndex(property)) {
        Value::Bool(value) => value,
        _ => default,
    }
}

fn enum_value(element: &DependencyObject, property: u32) -> i64 {
    match element.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    }
}

/// `TextBlock.Padding` as `(left, top, right, bottom)` in `f32` (D-01).
fn padding(element: &DependencyObject) -> (f32, f32, f32, f32) {
    match element.get_value(PropertyIndex(PROP_TEXTBLOCK_PADDING)) {
        Value::Struct(StructValue::Thickness(t)) => {
            (t.left as f32, t.top as f32, t.right as f32, t.bottom as f32)
        }
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

/// The family name of a `FontFamily` object property (`FontFamily.Source`), or `None`.
fn font_family(element: &DependencyObject, property: u32) -> Option<String> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(family)
            if is_assignable_from(TypeIndex(TYPE_FONTFAMILY), family.type_index()) =>
        {
            match family.get_value(PropertyIndex(PROP_FONTFAMILY_SOURCE)) {
                Value::Str(source) => Some(source.to_string()),
                _ => None,
            }
        }
        _ => None,
    }
}

fn font_weight(element: &DependencyObject, property: u32) -> FontWeight {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::FontWeight(weight)) => FontWeight(weight.weight),
        _ => FontWeight::NORMAL,
    }
}

fn font_stretch(element: &DependencyObject, property: u32) -> FontStretch {
    match enum_value(element, property) {
        1 => FontStretch::UltraCondensed,
        2 => FontStretch::ExtraCondensed,
        3 => FontStretch::Condensed,
        4 => FontStretch::SemiCondensed,
        5 => FontStretch::Normal,
        6 => FontStretch::SemiExpanded,
        7 => FontStretch::Expanded,
        8 => FontStretch::ExtraExpanded,
        9 => FontStretch::UltraExpanded,
        _ => FontStretch::Normal,
    }
}

fn font_style(element: &DependencyObject, property: u32) -> FontStyle {
    match enum_value(element, property) {
        1 => FontStyle::Oblique,
        2 => FontStyle::Italic,
        _ => FontStyle::Normal,
    }
}

/// The run's foreground color (`UnicodeText.BrushToColor`, UnicodeText.cs:2175-2206): a
/// `SolidColorBrush` color with its opacity, a gradient or composition brush's
/// `FallbackColorWithOpacity`, or black when unset.
fn foreground_color(element: &DependencyObject, property: u32) -> Color {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => crate::brush_paint::text_color(&brush),
        _ => 0xFF00_0000,
    }
}

/// `TextHighlightRenderer.GetDefaultHighlighterBrushes`: the application's
/// `TextControlHighlighterBackground` / `TextControlHighlighterForeground` resources, falling
/// back to WinUI's yellow and black.
fn default_highlighter_brushes(element: &DependencyObject) -> (Color, Color) {
    let theme = uno_props::theming::effective_theme(element);
    let resolve = |name: &str, fallback: Color| -> Color {
        match uno_styling::lookup(element, &uno_styling::ResourceKey::string(name), theme, false) {
            Some(Value::Object(brush)) => crate::brush_paint::text_color(&brush),
            _ => fallback,
        }
    };
    (
        resolve("TextControlHighlighterBackground", 0xFFFF_FF00),
        resolve("TextControlHighlighterForeground", 0xFF00_0000),
    )
}

/// The `TextBlock.TextHighlighters` ranges resolved to colors for the current text
/// (`UnicodeText.Draw`'s `RangeSlicer` input): out-of-range and empty ranges are ignored and
/// every range is clamped to the text length in UTF-16 units (T-07-30).
fn text_highlight_ranges(element: &DependencyObject) -> Vec<TextHighlight> {
    let collection = match element.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTHIGHLIGHTERS)) {
        Value::Object(collection) => collection,
        _ => return Vec::new(),
    };
    let count = TextHighlighterCollection::size(&collection);
    if count == 0 {
        return Vec::new();
    }
    let text_len = inlines_text(element).encode_utf16().count();
    if text_len == 0 {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    let mut defaults: Option<(Color, Color)> = None;
    for index in 0..count {
        let Some(highlighter) = TextHighlighterCollection::get_at(&collection, index) else {
            continue;
        };
        let background = TextHighlighter::background(&highlighter)
            .map(|brush| crate::brush_paint::text_color(&brush));
        let foreground = TextHighlighter::foreground(&highlighter)
            .map(|brush| crate::brush_paint::text_color(&brush));
        let (default_background, default_foreground) =
            *defaults.get_or_insert_with(|| default_highlighter_brushes(element));
        let background = background.unwrap_or(default_background);
        let foreground = foreground.unwrap_or(default_foreground);
        for range in TextHighlighter::ranges_of(&highlighter) {
            if range.length <= 0 || range.start_index < 0 {
                continue;
            }
            let start = (range.start_index as usize).min(text_len);
            let end = start.saturating_add(range.length as usize).min(text_len);
            if end <= start {
                continue;
            }
            ranges.push(TextHighlight {
                start,
                end,
                background,
                foreground,
            });
        }
    }
    ranges
}

fn text_alignment(element: &DependencyObject) -> TextAlignment {
    match enum_value(element, PROP_TEXTBLOCK_TEXTALIGNMENT) {
        0 => TextAlignment::Center,
        1 => TextAlignment::Left,
        2 => TextAlignment::Right,
        3 => TextAlignment::Justify,
        4 => TextAlignment::DetectFromContent,
        _ => TextAlignment::Left,
    }
}

fn text_wrapping(element: &DependencyObject) -> TextWrapping {
    match enum_value(element, PROP_TEXTBLOCK_TEXTWRAPPING) {
        2 => TextWrapping::Wrap,
        3 => TextWrapping::WrapWholeWords,
        _ => TextWrapping::NoWrap,
    }
}

fn text_trimming(element: &DependencyObject) -> TextTrimming {
    match enum_value(element, PROP_TEXTBLOCK_TEXTTRIMMING) {
        1 => TextTrimming::CharacterEllipsis,
        2 => TextTrimming::WordEllipsis,
        3 => TextTrimming::Clip,
        _ => TextTrimming::None,
    }
}

fn line_stacking_strategy(element: &DependencyObject) -> LineStackingStrategy {
    match enum_value(element, PROP_TEXTBLOCK_LINESTACKINGSTRATEGY) {
        1 => LineStackingStrategy::BlockLineHeight,
        2 => LineStackingStrategy::BaselineToBaseline,
        _ => LineStackingStrategy::MaxHeight,
    }
}

fn text_line_bounds(element: &DependencyObject) -> TextLineBounds {
    match enum_value(element, PROP_TEXTBLOCK_TEXTLINEBOUNDS) {
        1 => TextLineBounds::TrimToCapHeight,
        2 => TextLineBounds::TrimToBaseline,
        3 => TextLineBounds::Tight,
        _ => TextLineBounds::Full,
    }
}

fn flow_direction(element: &DependencyObject) -> FlowDirection {
    match enum_value(element, PROP_FRAMEWORKELEMENT_FLOWDIRECTION) {
        1 => FlowDirection::RightToLeft,
        _ => FlowDirection::LeftToRight,
    }
}

/// The TextBlock's `InlineCollection`.
pub(crate) fn inlines_collection(block: &DependencyObject) -> Strong<DependencyObject> {
    match block.get_value(PropertyIndex(PROP_TEXTBLOCK_INLINES)) {
        Value::Object(collection) => collection,
        _ => panic!("a TextBlock always carries its InlineCollection"),
    }
}

/// The text formatting of the TextBlock itself (the synthetic run for an empty inline tree, and
/// the fallback foreground of its runs).
fn block_run_properties(element: &DependencyObject) -> TextRunProperties {
    TextRunProperties {
        font_family: font_family(element, PROP_TEXTBLOCK_FONTFAMILY),
        font_size: f64_value(element, PROP_TEXTBLOCK_FONTSIZE),
        font_weight: font_weight(element, PROP_TEXTBLOCK_FONTWEIGHT),
        font_stretch: font_stretch(element, PROP_TEXTBLOCK_FONTSTRETCH),
        font_style: font_style(element, PROP_TEXTBLOCK_FONTSTYLE),
        foreground: foreground_color(element, PROP_TEXTBLOCK_FOREGROUND),
        character_spacing: i32_value(element, PROP_TEXTBLOCK_CHARACTERSPACING) as f32,
        features: Vec::new(),
        language: None,
        is_text_scale_factor_enabled: bool_value(
            element,
            PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED,
            true,
        ),
        text_decorations: enum_value(element, PROP_TEXTBLOCK_TEXTDECORATIONS) as u32,
    }
}

/// The text formatting of one leaf inline, resolved through the inherited text-formatting family
/// (`InlineState.Read` in `UnicodeText.ShapedText.cs`). An inline whose Foreground no ancestor
/// sets takes `block_foreground`, the owning TextBlock's effective Foreground: in WinUI the
/// inline's `TextFormatting` inherits the block's, whose root is `GetDefaultTextBrush`
/// (`TextFormatting::CreateDefault`), so an unset Foreground is the theme's
/// `DefaultTextForegroundThemeBrush`, never opaque black.
fn inline_run_properties(element: &DependencyObject, block_foreground: Color) -> TextRunProperties {
    let family = font_family(element, PROP_TEXTELEMENT_FONTFAMILY);
    TextRunProperties {
        font_family: family,
        font_size: f64_value(element, PROP_TEXTELEMENT_FONTSIZE),
        font_weight: font_weight(element, PROP_TEXTELEMENT_FONTWEIGHT),
        font_stretch: font_stretch(element, PROP_TEXTELEMENT_FONTSTRETCH),
        font_style: font_style(element, PROP_TEXTELEMENT_FONTSTYLE),
        foreground: match element.get_value(PropertyIndex(PROP_TEXTELEMENT_FOREGROUND)) {
            Value::Object(brush) => crate::brush_paint::text_color(&brush),
            _ => block_foreground,
        },
        character_spacing: i32_value(element, PROP_TEXTELEMENT_CHARACTERSPACING) as f32,
        features: Vec::new(),
        language: None,
        is_text_scale_factor_enabled: bool_value(
            element,
            PROP_TEXTELEMENT_ISTEXTSCALEFACTORENABLED,
            true,
        ),
        text_decorations: enum_value(element, PROP_TEXTELEMENT_TEXTDECORATIONS) as u32,
    }
}

/// Replaces the TextBlock's inlines with one `Run` holding `text` (`TextBlock.UpdateInlines`).
fn replace_inlines_with_run(block: &DependencyObject, text: &str) {
    let collection = inlines_collection(block);
    block.class_data_mut::<TextBlockData, _>(|data| data.syncing_text = true);
    InlineCollection::clear(&collection);
    let new_run = Run::create();
    let _ = Run::set_text(&new_run, text);
    let _ = InlineCollection::append(&collection, Value::Object(new_run));
    block.class_data_mut::<TextBlockData, _>(|data| data.syncing_text = false);
}

/// Synchronizes `Text` with the flattened inline tree (`TextBlock.InvalidateInlines`): Run text
/// concatenated with `\n` for each `LineBreak`. Skipped while the TextBlock is replacing its
/// inlines from `Text`.
pub(crate) fn sync_text_from_inlines(block: &DependencyObject) {
    let syncing = block
        .class_data::<TextBlockData, _>(|data| data.syncing_text)
        .unwrap_or(false);
    if syncing {
        return;
    }
    // `RecalculateSubscribeToPointerEvents`: a block with a hyperlink handles pointer input.
    if !crate::text_editing::parsed_text::hyperlink_ranges(block).is_empty() {
        crate::text_editing::text_selection::ensure_input_handlers(block);
    }
    let text = inlines_text(block);
    let unchanged = matches!(
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT)),
        Value::Str(current) if current.as_ref() == text
    );
    if unchanged {
        return;
    }
    block.class_data_mut::<TextBlockData, _>(|data| data.syncing_text = true);
    let _ = block.set_value(
        PropertyIndex(PROP_TEXTBLOCK_TEXT),
        Value::Str(Rc::from(text)),
    );
    block.class_data_mut::<TextBlockData, _>(|data| data.syncing_text = false);
}

/// The concatenated leaf text of the inline tree (`InlineExtensions.GetText`), iterative so a
/// 10,000-deep `Span` nesting cannot overflow the stack (T-03-36).
fn inlines_text(block: &DependencyObject) -> String {
    let collection = inlines_collection(block);
    let mut text = String::new();
    let mut stack: Vec<Strong<DependencyObject>> = Vec::new();
    push_inlines_reversed(&collection, &mut stack);
    while let Some(inline) = stack.pop() {
        if Run::is_run(&inline) {
            text.push_str(&Run::text(&inline));
        } else if LineBreak::is_line_break(&inline) {
            text.push('\n');
        } else if Span::is_span(&inline) {
            let span_inlines = Span::inlines(&inline);
            push_inlines_reversed(&span_inlines, &mut stack);
        }
    }
    text
}

/// The text container the Text pattern ranges index: the flattened inline text in UTF-16 units.
fn automation_text(block: &DependencyObject) -> Vec<u16> {
    inlines_text(block).encode_utf16().collect()
}

/// `CTextBlock::GetSelectionManager` is non-null while `IsTextSelectionEnabled` is set.
fn is_text_selection_enabled(block: &DependencyObject) -> bool {
    bool_value(block, PROP_TEXTBLOCK_ISTEXTSELECTIONENABLED, false)
}

/// `CTextBlock::GetSelectionStart`/`GetSelectionEnd`, clamped to a text of `len` units.
fn selection(block: &DependencyObject, len: usize) -> (usize, usize) {
    let (start, end) = crate::text_editing::text_selection::selection(block);
    ((start as usize).min(len), (end as usize).min(len))
}

/// `CTextBlock::Select(start, end)` (TextBlock.cpp): the selection manager stores the range and
/// publishes `SelectedText` (`text_editing/text_selection.rs`).
fn select(block: &DependencyObject, start: usize, end: usize) {
    let clamp = |offset: usize| u32::try_from(offset).unwrap_or(u32::MAX);
    crate::text_editing::text_selection::select(block, clamp(start), clamp(end));
}

/// Runs `f` on the block's selection state (`None` for a non-TextBlock).
pub(crate) fn with_selection_state<R>(
    block: &DependencyObject,
    f: impl FnOnce(&mut crate::text_editing::text_selection::SelectionState) -> R,
) -> Option<R> {
    block.class_data_mut::<TextBlockData, _>(|data| f(&mut data.selection_state))
}

/// `CTextBlock::GetFocusableChildren`: the block's tab-focus children are its hyperlinks, in
/// text order (a TextBlock has no visual children).
fn text_block_focus_children(block: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let mut hyperlinks: Vec<Strong<DependencyObject>> = Vec::new();
    for range in crate::text_editing::parsed_text::hyperlink_ranges(block) {
        if !hyperlinks.iter().any(|known| known.ptr_eq(&range.hyperlink)) {
            hyperlinks.push(range.hyperlink);
        }
    }
    hyperlinks
}

/// The flattened inline text in UTF-16 units: the index space of selection and hit-testing.
pub(crate) fn text_units(block: &DependencyObject) -> Vec<u16> {
    automation_text(block)
}

fn push_inlines_reversed(collection: &DependencyObject, stack: &mut Vec<Strong<DependencyObject>>) {
    for index in (0..InlineCollection::size(collection)).rev() {
        if let Ok(Value::Object(inline)) = InlineCollection::get_at(collection, index) {
            stack.push(inline);
        }
    }
}

/// An inline's flow direction (`InlineState.Read`: `Run.FlowDirection`, inherited from the
/// owning `TextBlock` when unset). Uno inherits the parent's `FlowDirection` by property name
/// (`DependencyObject.Store.cs` `GetLocalPropertyDetails`), so a `Run` with no local value
/// takes the owning `TextBlock`'s direction.
fn inline_flow_direction(inline: &DependencyObject, block_direction: FlowDirection) -> FlowDirection {
    match inline.read_local_value(PropertyIndex(PROP_RUN_FLOWDIRECTION)) {
        uno_props::LocalValue::Value(Value::Enum(1)) => FlowDirection::RightToLeft,
        uno_props::LocalValue::Value(Value::Enum(_)) => FlowDirection::LeftToRight,
        _ => block_direction,
    }
}

/// Flattens the inline tree into `UnicodeText` runs (leaf `Run`s and `LineBreak`s with their
/// inherited formatting and direction), iterative with an explicit stack (T-03-36).
fn collect_runs(
    block: &DependencyObject,
    block_foreground: Color,
) -> Vec<(Vec<u16>, TextRunProperties, FlowDirection)> {
    let collection = inlines_collection(block);
    let block_direction = flow_direction(block);
    let mut runs = Vec::new();
    let mut stack: Vec<Strong<DependencyObject>> = Vec::new();
    push_inlines_reversed(&collection, &mut stack);
    while let Some(inline) = stack.pop() {
        if Run::is_run(&inline) {
            let units: Vec<u16> = Run::text(&inline).encode_utf16().collect();
            runs.push((
                units,
                inline_run_properties(&inline, block_foreground),
                inline_flow_direction(&inline, block_direction),
            ));
        } else if LineBreak::is_line_break(&inline) {
            runs.push((
                vec![0x000A],
                inline_run_properties(&inline, block_foreground),
                inline_flow_direction(&inline, block_direction),
            ));
        } else if Span::is_span(&inline) {
            let span_inlines = Span::inlines(&inline);
            push_inlines_reversed(&span_inlines, &mut stack);
        }
    }
    if runs.is_empty() {
        // `UnicodeText` derives the empty block's line height from the default font; give it
        // the TextBlock's own formatting when there are no leaf inlines.
        runs.push((
            Vec::new(),
            block_run_properties(block),
            flow_direction(block),
        ));
    }
    runs
}

/// Builds the `UnicodeText` for the TextBlock's current inlines and formatting
/// (`TextBlock.GetDefaultFontDetails` + `UnicodeText` constructor inputs).
fn build_unicode_text(element: &DependencyObject, block_foreground: Color) -> UnicodeText {
    let runs = collect_runs(element, block_foreground);
    let paragraph = TextParagraphProperties {
        max_lines: i32_value(element, PROP_TEXTBLOCK_MAXLINES),
        line_height: f64_value(element, PROP_TEXTBLOCK_LINEHEIGHT),
        line_stacking_strategy: line_stacking_strategy(element),
        text_line_bounds: text_line_bounds(element),
        flow_direction: flow_direction(element),
        text_alignment: text_alignment(element),
        text_wrapping: text_wrapping(element),
        text_trimming: text_trimming(element),
        text_scale_factor: uno_text::text_scale_factor(),
        include_trailing_whitespace_in_measurement: false,
        default_tab_stop: 0.0,
        alignment_includes_trailing_whitespace: false,
        default_foreground: block_foreground,
    };
    UnicodeText::with_directed_runs(runs, paragraph)
}

/// Parses the text at `inner_available` (the available size without padding), stores the
/// layout and returns its calculated size (`TextBlock.ParseText`). Without an installed font
/// collection the layout is empty.
fn layout_text_block(element: &DependencyObject, inner_available: SizeF) -> SizeF {
    let custom_text_layout = element
        .class_data::<TextBlockData, _>(|data| data.custom_text_layout)
        .unwrap_or(false);
    if custom_text_layout {
        element.class_data_mut::<TextBlockData, _>(|data| {
            data.layout = None;
            data.measured_available = Some(inner_available);
            data.calculated = SizeF::default();
        });
        return SizeF::default();
    }
    let block_foreground = foreground_color(element, PROP_TEXTBLOCK_FOREGROUND);
    let mut layout = build_unicode_text(element, block_foreground);
    let (calculated, baseline) = element
        .class_data_mut::<TextBlockData, _>(|data| {
            data.baked_foreground = Some(block_foreground);
            data.baked_text_scale = Some(uno_text::text_scale_factor());
            let calculated = uno_text::with_font_source(|source| {
                layout.measure(source, inner_available, Some(&mut data.shaping_cache))
            })
            .unwrap_or_default();
            let baseline = layout.baseline_offset();
            data.layout = Some(layout);
            data.measured_available = Some(inner_available);
            data.calculated = calculated;
            (calculated, baseline)
        })
        .unwrap_or_default();
    // `CTextBlock::GetBaselineOffset`: the first line's font ascent from the content top; the
    // padding is not part of it.
    let _ = element.set_value_internal(
        PropertyIndex(PROP_TEXTBLOCK_BASELINEOFFSET),
        Value::F64(f64::from(baseline)),
    );
    calculated
}

/// `TextBlock.MeasureOverride` (`TextBlock.cs:1680-1708`): parses at the available size minus
/// padding, adds the padding and ceiling-rounds to the rasterization grid when layout rounding
/// is on.
fn text_block_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let (left, top, right, bottom) = padding(element);
    let inner_available = SizeF {
        width: if available.width.is_finite() {
            (available.width - left - right).max(0.0)
        } else {
            f32::INFINITY
        },
        height: if available.height.is_finite() {
            (available.height - top - bottom).max(0.0)
        } else {
            f32::INFINITY
        },
    };
    let baked_foreground =
        || element.class_data::<TextBlockData, _>(|data| data.baked_foreground).flatten();
    let old_foreground = baked_foreground();
    let calculated = layout_text_block(element, inner_available);
    // The new layout has the new colour, so `text_block_record` can no longer see that the drawing
    // has the old one (text without a Foreground in a popup that was closed when the theme changed).
    if old_foreground.is_some() && old_foreground != baked_foreground() {
        UIElement::invalidate_render(element);
    }
    let mut desired = SizeF {
        width: calculated.width + left + right,
        height: calculated.height + top + bottom,
    };
    if use_layout_rounding(element) {
        // Ceiling of the rescaled size, to prevent text clipping at scales other than 1.0x.
        let scale = f64::from(rasterization_scale_for(element));
        desired.width = ((f64::from(desired.width) * scale).ceil() / scale) as f32;
        desired.height = ((f64::from(desired.height) * scale).ceil() / scale) as f32;
    }
    desired
}

/// `TextBlock.ArrangeOverride` (`TextBlock.cs:1868-1917`): re-parses at the final size minus
/// padding when that differs from the measured size; returns the final size.
fn text_block_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let (left, top, right, bottom) = padding(element);
    let inner = SizeF {
        width: (final_size.width - left - right).max(0.0),
        height: (final_size.height - top - bottom).max(0.0),
    };
    let measured = element
        .class_data::<TextBlockData, _>(|data| data.measured_available)
        .flatten();
    // Even when the line breaks are reusable, center/right alignment uses the
    // arranged width (UnicodeText.cs:AlignmentDependsOnWidth). Reuse the shaping
    // cache while updating line offsets for painting and hit testing.
    let size_dependent = text_wrapping(element) != TextWrapping::NoWrap
        || text_trimming(element) != TextTrimming::None;
    let realign = measured.is_some_and(|size| size.width != inner.width)
        && matches!(text_alignment(element), TextAlignment::Center | TextAlignment::Right | TextAlignment::Justify);
    if (measured != Some(inner) && size_dependent) || realign {
        layout_text_block(element, inner);
        UIElement::invalidate_render(element);
    }
    let calculated = element
        .class_data::<TextBlockData, _>(|data| data.calculated)
        .unwrap_or_default();
    update_is_text_trimmed(element, calculated, (left, top, right, bottom), final_size);
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

thread_local! {
    /// Queued `IsTextTrimmedChanged` raises: WinUI delivers the event after the layout pass
    /// that changed the value, not during it (#26187).
    static PENDING_TRIMMED_CHANGED: RefCell<(Vec<Strong<DependencyObject>>, bool)> =
        const { RefCell::new((Vec::new(), false)) };
}

/// `TextBlock.UpdateIsTextTrimmed` (`TextBlock.cs:2126-2132`): `IsTextTrimmed` is true when
/// the text is trimmable (`TextTrimming != None || MaxLines != 0`) and the parsed content
/// (with padding) is larger than the arranged box.
fn update_is_text_trimmed(
    element: &DependencyObject,
    calculated: SizeF,
    padding: (f32, f32, f32, f32),
    final_size: RectF,
) {
    let trimmable = text_trimming(element) != TextTrimming::None
        || i32_value(element, PROP_TEXTBLOCK_MAXLINES) != 0;
    let (left, top, right, bottom) = padding;
    // The arranged box is the layout slot: an over-constrained TextBlock's ArrangeCore expands
    // the arrange size to its unclipped desired size, which would hide the trim.
    let slot = UIElement::layout_slot(element).unwrap_or(final_size);
    let trimmed = trimmable
        && (calculated.width + left + right > slot.width
            || calculated.height + top + bottom > slot.height);
    let current = bool_value(element, PROP_TEXTBLOCK_ISTEXTTRIMMED, false);
    if trimmed == current {
        return;
    }
    let _ = element.set_value_internal(
        PropertyIndex(PROP_TEXTBLOCK_ISTEXTTRIMMED),
        Value::Bool(trimmed),
    );
    queue_is_text_trimmed_changed(element);
}

/// Queues `IsTextTrimmedChanged` for the next dispatcher pump (`NativeDispatcher.Main.Enqueue`
/// in Uno's `OnIsTextTrimmedChanged`).
fn queue_is_text_trimmed_changed(element: &DependencyObject) {
    let Some(strong) = Weak::from_ref(element).upgrade() else {
        return;
    };
    let should_schedule = PENDING_TRIMMED_CHANGED.with(|pending| {
        let mut pending = pending.borrow_mut();
        pending.0.push(strong);
        if pending.1 {
            false
        } else {
            pending.1 = true;
            true
        }
    });
    if !should_schedule {
        return;
    }
    let queued = DispatcherQueue::get_for_current_thread().is_some_and(|queue| {
        queue.try_enqueue(
            DispatcherQueuePriority::Normal,
            raise_pending_trimmed_changed,
            std::ptr::null_mut(),
        )
    });
    if !queued {
        PENDING_TRIMMED_CHANGED.with(|pending| pending.borrow_mut().1 = false);
    }
}

extern "C" fn raise_pending_trimmed_changed(_ctx: *mut c_void) {
    let elements = PENDING_TRIMMED_CHANGED.with(|pending| {
        let mut pending = pending.borrow_mut();
        pending.1 = false;
        std::mem::take(&mut pending.0)
    });
    for element in elements {
        if crate::event_manager::has_handler(
            &element,
            crate::routed_event::EventIndex(EVENT_TEXTBLOCK_ISTEXTTRIMMEDCHANGED),
        ) {
            let mut args = uno_props::RoutedEventArgs::new();
            crate::event_manager::raise_direct_event(
                &element,
                crate::routed_event::EventIndex(EVENT_TEXTBLOCK_ISTEXTTRIMMEDCHANGED),
                &mut args,
            );
        }
    }
}

/// `TextBlock.Draw` (`TextBlock.cs:1966-2000`): translates by the padding and draws the
/// parsed text's glyph runs.
fn text_block_record(
    element: &DependencyObject,
    session: &mut dyn DrawingSession,
    _factory: &dyn DrawingFactory,
) {
    // One brush read per record (not per frame: record runs only for a dirty element).
    let current_foreground = foreground_color(element, PROP_TEXTBLOCK_FOREGROUND);
    let stale = element
        .class_data_mut::<TextBlockData, _>(|data| {
            let stale = data.foreground_stale
                || data.baked_foreground.is_some_and(|baked| baked != current_foreground);
            data.foreground_stale = false;
            stale.then_some(data.measured_available).flatten()
        })
        .flatten();
    if let Some(available) = stale {
        // Same layout, with refreshed run colours and decorations.
        layout_text_block(element, available);
    }
    let (left, top, _, _) = padding(element);
    let mut highlights = text_highlight_ranges(element);
    // `TextBlock.Draw`: the rendered selection is one more highlighter over the others.
    highlights.extend(crate::text_editing::text_selection::selection_highlight(element));
    let high_contrast = high_contrast_text_colors(element);
    element.class_data_mut::<TextBlockData, _>(|data| data.drawn_high_contrast = high_contrast);
    element.class_data::<TextBlockData, _>(|data| {
        if let Some(layout) = &data.layout {
            layout.draw_with_highlighters(
                session,
                PointF {
                    x: left,
                    y: top,
                },
                &highlights,
                high_contrast,
            );
        }
    });
}

/// `CTextBlock::RenderBackplateIfRequired` (TextBlock.cpp:3866): under high contrast with the
/// adjustment enabled (`UIElement.UseHighContrastAdjustment`, uno UIElement.HighContrast.cs), the
/// text draws in `SystemColorWindowTextColor` (`SystemColorDisabledTextColor` in a disabled
/// subtree) on a `SystemColorWindowColor` backplate (`GetHighContrastTextColors()`), as
/// `(foreground, backplate)`.
fn high_contrast_text_colors(element: &DependencyObject) -> Option<(Color, Color)> {
    use uno_meta::tables::{PROP_APPLICATION_HIGHCONTRASTADJUSTMENT, PROP_UIELEMENT_HIGHCONTRASTADJUSTMENT};
    use uno_props::LocalValue;
    const AUTO: i64 = -1;
    const APPLICATION: i64 = i32::MIN as i64;
    if !uno_styling::framework_theming::high_contrast() {
        return None;
    }
    // `IsHighContrastAdjustmentEnabled`: Auto, or Application while the application's
    // `HighContrastAdjustment` is Auto (its default).
    let enabled = match element.get_value(PropertyIndex(PROP_UIELEMENT_HIGHCONTRASTADJUSTMENT)) {
        Value::Enum(AUTO) => true,
        Value::Enum(APPLICATION) => uno_styling::Application::existing().is_none_or(|application| {
            matches!(
                application.read_local_value(PropertyIndex(PROP_APPLICATION_HIGHCONTRASTADJUSTMENT)),
                LocalValue::Unset | LocalValue::Value(Value::Enum(AUTO))
            )
        }),
        _ => false,
    };
    if !enabled {
        return None;
    }
    let theme = uno_props::effective_theme(element);
    let foreground = if is_in_disabled_subtree(element) {
        // FrameworkTheming.cpp publishes SystemColorDisabledTextColor from COLOR_GRAYTEXT, the
        // provider's SystemColorGrayTextColor.
        resolve_high_contrast_color("SystemColorDisabledTextColor", theme)
            .or_else(|| resolve_high_contrast_color("SystemColorGrayTextColor", theme))
    } else {
        resolve_high_contrast_color("SystemColorWindowTextColor", theme)
    };
    Some((
        foreground?,
        resolve_high_contrast_color("SystemColorWindowColor", theme)?,
    ))
}

/// `UIElement.ResolveHighContrastColor`: the top-level resource, then the provider's system palette.
pub(crate) fn resolve_high_contrast_color(key: &str, theme: uno_props::Theme) -> Option<Color> {
    let resolved = uno_styling::Application::existing_resources()
        .and_then(|resources| {
            uno_styling::ResourceDictionary::lookup_with_system(&resources, &uno_styling::ResourceKey::string(key), theme, true)
        })
        .or_else(|| uno_styling::framework_theming::system_resource(key));
    match resolved {
        Some(Value::Struct(StructValue::Color(c))) => Some(u32::from_be_bytes([c.a, c.r, c.g, c.b])),
        _ => None,
    }
}

/// `UIElement.IsInDisabledSubtree`: a `Control` with `IsEnabled = false` on the visual parent chain.
fn is_in_disabled_subtree(element: &DependencyObject) -> bool {
    use uno_meta::tables::{PROP_CONTROL_ISENABLED, TYPE_CONTROL};
    let disabled = |node: &DependencyObject| {
        is_assignable_from(TypeIndex(TYPE_CONTROL), node.type_index())
            && matches!(node.get_value(PropertyIndex(PROP_CONTROL_ISENABLED)), Value::Bool(false))
    };
    let mut current = crate::VisualTreeHelper::get_parent(element);
    while let Some(node) = current {
        if disabled(&node) {
            return true;
        }
        current = crate::VisualTreeHelper::get_parent(&node);
    }
    disabled(element)
}

/// The laid-out lines as UTF-16 `(start, end)` pairs (end includes the line break), or empty
/// before the first layout. Used by `TextBox` for caret/selection geometry and line navigation.
pub(crate) fn text_block_layout_lines(block: &DependencyObject) -> Vec<(u32, u32)> {
    block
        .class_data::<TextBlockData, _>(|data| {
            data.layout
                .as_ref()
                .map(|layout| {
                    layout
                        .lines()
                        .into_iter()
                        .map(|line| (line.start as u32, line.end as u32))
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

/// The caret position at UTF-16 `offset` in block-local coordinates: `(x, y, line height)`.
/// `None` before the block has laid out.
pub(crate) fn text_block_caret_position(
    block: &DependencyObject,
    offset: u32,
) -> Option<(f32, f32, f32)> {
    let (left, top, _, _) = padding(block);
    block
        .class_data::<TextBlockData, _>(|data| {
            let layout = data.layout.as_ref()?;
            let lines = layout.lines();
            if lines.is_empty() {
                return None;
            }
            let bounds = layout.line_bounds();
            let line_index = lines
                .iter()
                .enumerate()
                .rev()
                .find(|(_, line)| line.start as u32 <= offset)
                .map_or(0, |(index, _)| index);
            let line = &lines[line_index];
            let line_bound = bounds.get(line_index).copied();
            let line_height = line_bound.map_or(line.height, |rect| rect.height);
            let line_x = line_bound.map_or(0.0, |rect| rect.x);
            let line_y = line_bound.map_or(0.0, |rect| rect.y);
            let offset = offset.min(line.end as u32) as usize;
            if let Some(rect) = layout.range_bounds(offset, offset + 1).into_iter().next() {
                return Some((rect.x + left, rect.y + top, rect.height));
            }
            if offset > 0
                && let Some(rect) = layout.range_bounds(offset - 1, offset).last()
            {
                return Some((rect.x + rect.width + left, rect.y + top, rect.height));
            }
            Some((line_x + left, line_y + top, line_height))
        })
        .flatten()
}

/// `ITextView::TextRangeToTextBounds` over the block's last layout: one rect per line that the
/// UTF-16 range `[start, end)` covers, in block-local coordinates (padding applied).
pub(crate) fn text_block_range_bounds(block: &DependencyObject, start: u32, end: u32) -> Vec<RectF> {
    let (left, top, _, _) = padding(block);
    block
        .class_data::<TextBlockData, _>(|data| {
            data.layout
                .as_ref()
                .map(|layout| {
                    layout
                        .range_bounds(start as usize, end as usize)
                        .into_iter()
                        .map(|rect| RectF {
                            x: rect.x + left,
                            y: rect.y + top,
                            width: rect.width,
                            height: rect.height,
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

/// `UnicodeText.index_at` over the block's last layout: the caret offset nearest `(x, y)` in
/// block-local coordinates. `None` before the block has laid out.
pub(crate) fn text_block_index_at(block: &DependencyObject, x: f32, y: f32) -> Option<u32> {
    let (left, top, _, _) = padding(block);
    block
        .class_data::<TextBlockData, _>(|data| {
            data.layout
                .as_ref()
                .map(|layout| layout.index_at(PointF { x: x - left, y: y - top }) as u32)
        })
        .flatten()
}

/// Entry points for `Microsoft.UI.Xaml.Controls.TextBlock`; instances are
/// `Strong<DependencyObject>` like every other object.
pub struct TextBlock;

impl TextBlock {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &TEXT_BLOCK_VTABLE
    }

    /// Creates an empty TextBlock.
    pub fn create() -> Strong<DependencyObject> {
        create_text_block(TypeIndex(TYPE_TEXTBLOCK))
    }

    /// The TextBlock's `InlineCollection`.
    pub fn inlines(block: &DependencyObject) -> Strong<DependencyObject> {
        inlines_collection(block)
    }

    /// The TextBlock's `TextHighlighters` collection (`TextHighlighterCollection`).
    pub fn text_highlighters(block: &DependencyObject) -> Strong<DependencyObject> {
        match block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXTHIGHLIGHTERS)) {
            Value::Object(collection) => collection,
            _ => panic!("a TextBlock always carries its TextHighlighters collection"),
        }
    }

    /// `TextBlock.IsTextTrimmed` (read-only): the last layout found the text trimmed.
    pub fn is_text_trimmed(block: &DependencyObject) -> bool {
        bool_value(block, PROP_TEXTBLOCK_ISTEXTTRIMMED, false)
    }

    /// The `Text` property (default empty string).
    pub fn text(block: &DependencyObject) -> Value {
        block.get_value(PropertyIndex(PROP_TEXTBLOCK_TEXT))
    }

    /// Sets `Text` (`SetValue(TextProperty, value)`).
    pub fn set_text(block: &DependencyObject, text: Value) -> Result<(), PropertyError> {
        block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXT), text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;
    use uno_gfx_skia::SkiaFontProvider;
    use uno_text::{FontSource, install_font_provider, install_font_source, reset_font_cache};

    fn install_fonts() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let fonts: Vec<Vec<u8>> = [
            "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf",
            "spikes/s05-text/fonts/NotoSans-Regular.ttf",
            "spikes/s05-text/fonts/NotoSansArabic-Regular.ttf",
            "spikes/s05-text/fonts/NotoSansDevanagari-Regular.ttf",
            "spikes/s05-text/fonts/NotoSansSC-VF.ttf",
            "spikes/s05-text/fonts/NotoSansThai-Regular.ttf",
            "spikes/s05-text/fonts/NotoColorEmoji-Regular.ttf",
        ]
        .iter()
        .map(|relative| std::fs::read(root.join(relative)).expect("committed font"))
        .collect();
        let provider = SkiaFontProvider::load_default().expect("libSkiaSharp loads");
        reset_font_cache();
        install_font_provider(Arc::new(provider));
        install_font_source(FontSource::committed(fonts));
    }

    #[test]
    fn unwrapped_text_aligns_to_the_arranged_width() {
        install_fonts();
        for (alignment, shift) in [(0, 10.0), (2, 20.0)] {
            let block = TextBlock::create();
            TextBlock::set_text(&block, Value::Str("Find".into())).unwrap();
            block.set_value(PropertyIndex(PROP_TEXTBLOCK_TEXTALIGNMENT), Value::Enum(alignment)).unwrap();
            let desired = text_block_measure(&block, SizeF { width: 100.0, height: 30.0 });
            let start = text_block_caret_position(&block, 0).unwrap().0;
            assert!(desired.width < 80.0);
            text_block_arrange(&block, RectF { width: 80.0, height: 30.0, ..RectF::default() });
            let arranged = text_block_caret_position(&block, 0).unwrap().0;
            assert!((start - arranged - shift).abs() < 0.01, "start={start}, arranged={arranged}");
        }
    }

    /// Assumption A2 of the phase 14 research: behind a last line break the caret is on the next line.
    #[test]
    fn the_caret_behind_a_last_line_break_is_on_the_next_line() {
        install_fonts();
        let block = TextBlock::create();
        let caret = |text: &str, offset: u32| {
            TextBlock::set_text(&block, Value::Str(text.into())).unwrap();
            text_block_measure(&block, SizeF { width: 100.0, height: 200.0 });
            text_block_caret_position(&block, offset)
        };
        let (line_x, line_y, line_height) = caret("a", 0).unwrap();
        assert_eq!(caret("a\r", 2), Some((line_x, line_y + line_height, line_height)));
        assert_eq!(caret("a\r", 1).unwrap().1, line_y);
        assert_eq!(caret("", 0), Some((line_x, line_y, line_height)), "an empty text has a caret");
    }

    /// Uno `Given_TextBlock_ShapingCache.When_A_Custom_Layout_Was_Set_Text_Is_Shaped_Again`:
    /// setting a custom layout invalidates the shaping cache, so the block's next layout of its
    /// own shapes the text again instead of reusing the old shaping.
    #[test]
    fn when_a_custom_layout_was_set_text_is_shaped_again() {
        install_fonts();
        let block = TextBlock::create();
        block
            .set_value(
                PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
                Value::Object(crate::font_family::FontFamily::create("Noto Sans")),
            )
            .expect("FontFamily");
        block
            .set_value(PropertyIndex(PROP_TEXTBLOCK_FONTSIZE), Value::F64(16.0))
            .expect("FontSize");
        TextBlock::set_text(&block, Value::Str(Rc::from("The quick brown fox"))).expect("Text");
        let available = SizeF {
            width: 300.0,
            height: 100.0,
        };

        let _ = layout_text_block(&block, available);
        let shaped = block
            .class_data::<TextBlockData, _>(|data| data.shaping_cache.shape_operations())
            .unwrap();
        assert!(shaped > 0, "the first layout shaped the text");
        assert!(
            block
                .class_data::<TextBlockData, _>(|data| data.layout.is_some())
                .unwrap()
        );

        set_custom_text_layout(&block, true);
        let _ = layout_text_block(&block, available);
        assert!(
            block
                .class_data::<TextBlockData, _>(|data| data.layout.is_none())
                .unwrap(),
            "a custom layout's result is not UnicodeText"
        );

        set_custom_text_layout(&block, false);
        let _ = layout_text_block(&block, available);
        let reshaped = block
            .class_data::<TextBlockData, _>(|data| data.shaping_cache.shape_operations())
            .unwrap();
        assert!(
            block
                .class_data::<TextBlockData, _>(|data| data.layout.is_some())
                .unwrap()
        );
        assert_eq!(
            reshaped, shaped,
            "the block's next layout has no shaping to reuse"
        );
    }
}

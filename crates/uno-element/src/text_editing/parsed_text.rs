//! `ParsedText` hit-testing over a TextBlock's laid-out text: `GetIndexAt` (point to UTF-16
//! offset), `GetHyperlinkAt` and `GetWordAt`, shared by text selection and inline `Hyperlink`
//! (CTRL-02, RESEARCH Pitfall 4).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/ParsedText.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs
//!
//! Points are block-local (the TextBlock's padding is applied by `text_block`). The index space
//! is the flattened inline text in UTF-16 units, the same as `text_selection`'s.
//!
//! `GetIndexAt(point, ignoreEndingNewLine, extendedSelection)`: the extended form snaps any
//! point to the nearest caret position (`UnicodeText.index_at`); the plain form returns the
//! code point *under* the point, or `None` when the point is on no glyph cluster, which is what
//! `GetHyperlinkAt` uses. `GetHyperlinkAt` maps that index through the hyperlink ranges of the
//! inline tree (`UnicodeText._hyperlinkRanges`), so a point after the end of a line never hits
//! the hyperlink that ends it.
//!
//! **Hostile input (T-08-09).** Non-finite points return no index; every search is bounded by
//! the text length (a linear walk of the inline tree and at most three candidate code points);
//! empty text has no index and no hyperlink.

use uno_base::Strong;
use uno_props::{DependencyObject, Value};

use crate::inline_collection::InlineCollection;
use crate::line_break::LineBreak;
use crate::run::Run;
use crate::span::Span;
use crate::text_block;

/// One hyperlink's `[start, end)` UTF-16 range in the flattened text.
pub(crate) struct HyperlinkRange {
    pub(crate) start: u32,
    pub(crate) end: u32,
    pub(crate) hyperlink: Strong<DependencyObject>,
}

/// `UnicodeText._hyperlinkRanges`: the outermost hyperlink of each run, in text order. Iterative
/// over the inline tree (T-03-36).
pub(crate) fn hyperlink_ranges(block: &DependencyObject) -> Vec<HyperlinkRange> {
    let mut ranges: Vec<HyperlinkRange> = Vec::new();
    let mut offset = 0u32;
    // (inline, the hyperlink it is inside of)
    let mut stack: Vec<(Strong<DependencyObject>, Option<Strong<DependencyObject>>)> = Vec::new();
    push_reversed(&text_block::inlines_collection(block), None, &mut stack);
    while let Some((inline, hyperlink)) = stack.pop() {
        let length = if Run::is_run(&inline) {
            Run::text(&inline).encode_utf16().count() as u32
        } else if LineBreak::is_line_break(&inline) {
            1
        } else {
            if Span::is_span(&inline) {
                let inside = hyperlink.or_else(|| {
                    super::hyperlink::is_hyperlink(&inline).then(|| inline.clone())
                });
                push_reversed(&Span::inlines(&inline), inside, &mut stack);
            }
            continue;
        };
        if let Some(hyperlink) = hyperlink {
            match ranges.last_mut() {
                Some(last) if last.end == offset && last.hyperlink.ptr_eq(&hyperlink) => {
                    last.end += length;
                }
                _ => ranges.push(HyperlinkRange {
                    start: offset,
                    end: offset + length,
                    hyperlink,
                }),
            }
        }
        offset += length;
    }
    ranges
}

fn push_reversed(
    collection: &DependencyObject,
    hyperlink: Option<Strong<DependencyObject>>,
    stack: &mut Vec<(Strong<DependencyObject>, Option<Strong<DependencyObject>>)>,
) {
    for index in (0..InlineCollection::size(collection)).rev() {
        if let Ok(Value::Object(inline)) = InlineCollection::get_at(collection, index) {
            stack.push((inline, hyperlink.clone()));
        }
    }
}

/// `ParsedText.GetIndexAt(point, ignoreEndingNewLine: true, extendedSelection)` at block-local
/// `(x, y)`. `None` before the first layout, for a non-finite point, and (when not extended)
/// for a point on no glyph cluster.
pub fn get_index_at(block: &DependencyObject, x: f64, y: f64, extended: bool) -> Option<u32> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let (x, y) = (x as f32, y as f32);
    let caret = text_block::text_block_index_at(block, x, y)?;
    if extended {
        return Some(caret);
    }
    let units = text_block::text_units(block);
    let contains = |start: u32| {
        let start = super::text_selection::floor_units(&units, start);
        let high = units
            .get(start as usize)
            .is_some_and(|unit| (0xD800..=0xDBFF).contains(unit));
        let end = (start + if high { 2 } else { 1 }).min(units.len() as u32);
        (start < end
            && text_block::text_block_range_bounds(block, start, end)
                .iter()
                .any(|rect| x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height))
        .then_some(start)
    };
    [caret, caret.saturating_sub(1), caret.saturating_sub(2)]
        .into_iter()
        .find_map(contains)
}

/// `ParsedText.GetHyperlinkAt(point)`: the hyperlink whose text is under block-local `(x, y)`.
pub fn get_hyperlink_at(block: &DependencyObject, x: f64, y: f64) -> Option<Strong<DependencyObject>> {
    let index = get_index_at(block, x, y, false)?;
    hyperlink_ranges(block)
        .into_iter()
        .find(|range| index >= range.start && index < range.end)
        .map(|range| range.hyperlink)
}

/// `ParsedText.GetWordAt(index, right)`: the `(start, length)` of the word at `index`
/// (`text_selection`'s port of `UnicodeText.GetWords` boundaries).
pub fn get_word_at(block: &DependencyObject, index: u32, right: bool) -> (u32, u32) {
    super::text_selection::word_at(&text_block::text_units(block), index, right)
}

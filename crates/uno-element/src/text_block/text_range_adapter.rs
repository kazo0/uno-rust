//! `TextRangeAdapter`: the `ITextRangeProvider` ranges of a TextBlock's Text pattern (A11Y-01).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/common/textrangeadapter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/TextRangeAdapter_partial.cpp
//!   uno@2644c82a6f src/Uno.UI/DirectUI/TextRangeAdapter.cs
//! Implements: Microsoft.UI.Xaml.Automation.Provider.ITextRangeProvider
//!
//! A range is an internal object (it borrows `DependencyObject`'s type index) holding its
//! `TextAdapter`, its TextBlock (weakly) and two endpoints. WinUI's endpoints are
//! `CTextPointerWrapper`s into the TextBlock's text container; here they are UTF-16 code-unit
//! offsets into the flattened inline text (`Run` text, `\n` per `LineBreak`), the unit WinUI
//! reports at the pattern boundary. The text model elsewhere stays UTF-8; the conversion
//! happens when a range reads the text. The container has no reserved (element edge) positions,
//! so WinUI's "skip an empty position" retries never trigger and are not ported.
//!
//! Every call re-reads the text and clamps both endpoints to it, because the text can change
//! between calls (T-07-28); a call on a range whose TextBlock is gone fails with
//! `ElementNotAvailable`.

use uno_base::{Strong, Weak};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTELEMENT_FONTFAMILY, PROP_TEXTELEMENT_FONTSIZE,
    PROP_TEXTELEMENT_FONTSTYLE, PROP_TEXTELEMENT_FONTWEIGHT, PROP_TEXTELEMENT_FOREGROUND,
    PROP_TEXTELEMENT_LANGUAGE, PROP_TEXTELEMENT_TEXTDECORATIONS, PROP_TYPOGRAPHY_CAPITALS,
    PROP_TYPOGRAPHY_VARIANTS, TYPE_DEPENDENCYOBJECT,
};
use uno_props::{ClassVTable, DependencyObject, StructValue, Value};
use uno_text::{grapheme_breaks, word_breaks};

use super::text_adapter::{apply, text_bounds, visible_line_ranges};
use super::{
    LineBreak, Run, Span, automation_text, font_family, inlines_collection,
    is_text_selection_enabled, push_inlines_reversed,
};
use crate::automation::{
    AutomationError, AutomationResult, FrameworkElementAutomationPeer, PeerList,
};
use crate::dependency_object_collection::DEPENDENCY_OBJECT_VTABLE;
use crate::routed_event_args::BringIntoViewOptions;
use crate::ui_element::UIElement;

/// `TextUnit` values (`Microsoft.UI.Xaml.Automation.Text.TextUnit`).
pub const TEXT_UNIT_CHARACTER: i64 = 0;
pub const TEXT_UNIT_FORMAT: i64 = 1;
pub const TEXT_UNIT_WORD: i64 = 2;
pub const TEXT_UNIT_LINE: i64 = 3;
pub const TEXT_UNIT_PARAGRAPH: i64 = 4;
pub const TEXT_UNIT_PAGE: i64 = 5;
pub const TEXT_UNIT_DOCUMENT: i64 = 6;

/// `TextPatternRangeEndpoint` values.
pub const ENDPOINT_START: i64 = 0;
pub const ENDPOINT_END: i64 = 1;

/// `AutomationTextAttributesEnum` values (`Microsoft.UI.Xaml.AutomationTextAttributesEnum`).
pub const CAP_STYLE_ATTRIBUTE: i32 = 40003;
pub const CULTURE_ATTRIBUTE: i32 = 40004;
pub const FONT_NAME_ATTRIBUTE: i32 = 40005;
pub const FONT_SIZE_ATTRIBUTE: i32 = 40006;
pub const FONT_WEIGHT_ATTRIBUTE: i32 = 40007;
pub const FOREGROUND_COLOR_ATTRIBUTE: i32 = 40008;
pub const HORIZONTAL_TEXT_ALIGNMENT_ATTRIBUTE: i32 = 40009;
pub const INDENTATION_FIRST_LINE_ATTRIBUTE: i32 = 40010;
pub const IS_HIDDEN_ATTRIBUTE: i32 = 40013;
pub const IS_ITALIC_ATTRIBUTE: i32 = 40014;
pub const IS_READ_ONLY_ATTRIBUTE: i32 = 40015;
pub const IS_SUBSCRIPT_ATTRIBUTE: i32 = 40016;
pub const IS_SUPERSCRIPT_ATTRIBUTE: i32 = 40017;
pub const MARGIN_BOTTOM_ATTRIBUTE: i32 = 40018;
pub const MARGIN_LEADING_ATTRIBUTE: i32 = 40019;
pub const MARGIN_TOP_ATTRIBUTE: i32 = 40020;
pub const MARGIN_TRAILING_ATTRIBUTE: i32 = 40021;
pub const STRIKETHROUGH_COLOR_ATTRIBUTE: i32 = 40025;
pub const STRIKETHROUGH_STYLE_ATTRIBUTE: i32 = 40026;
pub const UNDERLINE_COLOR_ATTRIBUTE: i32 = 40029;
pub const UNDERLINE_STYLE_ATTRIBUTE: i32 = 40030;

/// `AttributeIdInfo` (TextRangeAdapter.h:27-44): the attributes a format boundary compares.
const ATTRIBUTE_ID_INFO: [i32; 17] = [
    CAP_STYLE_ATTRIBUTE,
    CULTURE_ATTRIBUTE,
    FONT_NAME_ATTRIBUTE,
    FONT_SIZE_ATTRIBUTE,
    FONT_WEIGHT_ATTRIBUTE,
    FOREGROUND_COLOR_ATTRIBUTE,
    HORIZONTAL_TEXT_ALIGNMENT_ATTRIBUTE,
    INDENTATION_FIRST_LINE_ATTRIBUTE,
    IS_HIDDEN_ATTRIBUTE,
    IS_ITALIC_ATTRIBUTE,
    IS_READ_ONLY_ATTRIBUTE,
    IS_SUBSCRIPT_ATTRIBUTE,
    IS_SUPERSCRIPT_ATTRIBUTE,
    MARGIN_BOTTOM_ATTRIBUTE,
    MARGIN_LEADING_ATTRIBUTE,
    MARGIN_TOP_ATTRIBUTE,
    MARGIN_TRAILING_ATTRIBUTE,
];

type Peer = Strong<DependencyObject>;
type R<T> = AutomationResult<T>;

static TEXT_RANGE_ADAPTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DEPENDENCYOBJECT),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};

/// A `GetAttributeValue` result.
#[derive(Clone, PartialEq)]
pub enum TextAttributeValue {
    /// The attribute has this value across the whole range.
    Value(Value),
    /// The range covers different values (UIA's `MixedAttributeValue`; WinUI returns the unset
    /// value to stand for it, TextRangeAdapter_partial.cpp:165-188).
    Mixed,
}

/// A range's state (`CTextRangeAdapter::m_pTextAdapter`, `m_pTextOwner`, the two pointers).
struct TextRangeData {
    adapter: Peer,
    owner: Weak<DependencyObject>,
    start: usize,
    end: usize,
}

/// One range read for a call: the live owner, its current text and the clamped endpoints.
struct Range {
    adapter: Peer,
    owner: Peer,
    text: Vec<u16>,
    start: usize,
    end: usize,
}

impl Range {
    fn load_checked(
        range: &DependencyObject,
        unit: Option<i64>,
        endpoint: Option<i64>,
    ) -> R<Range> {
        if unit.is_some_and(|unit| !(TEXT_UNIT_CHARACTER..=TEXT_UNIT_DOCUMENT).contains(&unit))
            || endpoint
                .is_some_and(|endpoint| endpoint != ENDPOINT_START && endpoint != ENDPOINT_END)
        {
            return Err(AutomationError::InvalidArgument);
        }
        Self::load(range)
    }

    fn load(range: &DependencyObject) -> R<Range> {
        let (adapter, owner, start, end) = range
            .class_data::<TextRangeData, _>(|data| {
                (
                    data.adapter.clone(),
                    data.owner.clone(),
                    data.start,
                    data.end,
                )
            })
            .ok_or(AutomationError::InvalidArgument)?;
        let owner = owner
            .upgrade()
            .ok_or(AutomationError::ElementNotAvailable)?;
        let text = automation_text(&owner);
        let end = end.min(text.len());
        let start = start.min(end);
        Ok(Range {
            adapter,
            owner,
            text,
            start,
            end,
        })
    }

    fn store(&self, range: &DependencyObject) {
        range.class_data_mut::<TextRangeData, _>(|data| {
            data.start = self.start;
            data.end = self.end;
        });
    }

    fn len(&self) -> usize {
        self.text.len()
    }

    fn endpoint(&self, endpoint: i64) -> usize {
        if endpoint == ENDPOINT_START {
            self.start
        } else {
            self.end
        }
    }

    /// `Normalize` (textrangeadapter.cpp:991-999): collapse to the start.
    fn normalize(&mut self) {
        self.end = self.start;
    }

    /// `ValidateAndAdjust` (textrangeadapter.cpp:1011-1146): moves `endpoint` to `next`, cut at
    /// the document range, dragging the other endpoint along when they cross.
    fn validate_and_adjust(&mut self, endpoint: i64, next: usize) {
        let content_end = self.len();
        if endpoint == ENDPOINT_START {
            if next > self.end {
                self.start = next.min(content_end);
                self.end = self.start;
            } else {
                self.start = next;
            }
        } else if self.start > next {
            self.end = next;
            self.start = self.end;
        } else {
            self.end = next.min(content_end);
        }
    }

    /// `ExpandToCharacter` + `MoveByCharacter` (textrangeadapter.cpp:1148-1244): moves
    /// `endpoint` by `count` insertion positions. Insertion positions are grapheme cluster
    /// boundaries, so a surrogate pair, a combining sequence or a ZWJ emoji is never split.
    fn expand_to_character(&mut self, endpoint: i64, count: i64) -> u32 {
        if count == 0 {
            return 0;
        }
        let (next, moved) = step(&grapheme_breaks(&self.text), self.endpoint(endpoint), count);
        self.validate_and_adjust(endpoint, next);
        moved
    }

    /// `ExpandToFormat` (textrangeadapter.cpp:1246-1352): moves `endpoint` by `count` format
    /// boundaries (`TraverseTextElementTreeForFormat`/`IsFormatBreaker`, :1772-1957).
    fn expand_to_format(&mut self, endpoint: i64, count: i64) -> u32 {
        if count == 0 {
            return 0;
        }
        let (next, moved) = step(
            &format_boundaries(&self.owner, self.len()),
            self.endpoint(endpoint),
            count,
        );
        if moved > 0 {
            self.validate_and_adjust(endpoint, next);
        }
        moved
    }

    /// `ExpandToWord` + `MoveByWord` (textrangeadapter.cpp:1354-1430): moves `endpoint` by
    /// `count` word navigation boundaries.
    fn expand_to_word(&mut self, endpoint: i64, count: i64) -> u32 {
        if count == 0 {
            return 0;
        }
        let (next, moved) = step(&word_stops(&self.text), self.endpoint(endpoint), count);
        self.validate_and_adjust(endpoint, next);
        moved
    }

    /// `ExpandToLine` (textrangeadapter.cpp:1434-1547) over the visible line ranges.
    fn expand_to_line(&mut self, endpoint: i64, count: i64, is_empty_line: &mut bool) -> u32 {
        *is_empty_line = false;
        if count == 0 {
            return 0;
        }
        let offset = self.endpoint(endpoint) as i64;
        let lines: Vec<(i64, i64)> = visible_line_ranges(&self.owner)
            .into_iter()
            .map(|(start, end)| (start as i64, end as i64))
            .collect();
        let n = lines.len() as i64;
        let (mut start_offset, mut end_offset) = (0i64, 0i64);
        let mut line_index = 0i64;
        while line_index < n {
            let (start, end) = lines[line_index as usize];
            let delta = start - end_offset;
            start_offset = start;
            end_offset = end;
            if offset >= start_offset - delta && (offset < end_offset || offset == start_offset) {
                break;
            }
            line_index += 1;
        }
        let (target, moved) = if count > 0 {
            if line_index >= n || (line_index == n - 1 && start_offset == end_offset) {
                if start_offset == end_offset {
                    *is_empty_line = true;
                }
                return 0;
            }
            let mut new_line_index = line_index.saturating_add(count);
            let target = if new_line_index < n {
                (start_offset, end_offset) = lines[new_line_index as usize];
                start_offset
            } else {
                (start_offset, end_offset) = lines[(n - 1) as usize];
                new_line_index = n;
                end_offset
            };
            if start_offset == end_offset {
                *is_empty_line = true;
            }
            (target, (new_line_index - line_index).max(0))
        } else {
            let adjuster = if offset <= start_offset || offset >= end_offset {
                -1
            } else {
                0
            };
            if line_index + adjuster == -1 {
                return 0;
            }
            let new_line_index = (line_index.saturating_add(count) + 1 + adjuster)
                .max(0)
                .min(n - 1);
            (
                lines[new_line_index as usize].0,
                (new_line_index - line_index).abs(),
            )
        };
        self.validate_and_adjust(endpoint, target as usize);
        u32::try_from(moved).unwrap_or(u32::MAX)
    }

    /// `IsAtEmptyLine` (textrangeadapter.cpp:2315-2354): the start is on a degenerate line.
    fn is_at_empty_line(&self) -> bool {
        let offset = self.start;
        let (mut start_offset, mut end_offset) = (0usize, 0usize);
        for (start, end) in visible_line_ranges(&self.owner) {
            let delta = start as i64 - end_offset as i64;
            start_offset = start;
            end_offset = end;
            if offset as i64 >= start_offset as i64 - delta
                && (offset < end_offset || offset == start_offset)
            {
                break;
            }
        }
        start_offset == end_offset
    }

    /// `ExpandToDocument` (textrangeadapter.cpp:1747-1759); `ExpandToPage` is the same
    /// (:1739-1745: "In XAML TextOM Document range is same as Page range").
    fn expand_to_document(&mut self) {
        self.start = 0;
        self.end = self.len();
    }

    /// `ExpandToEnclosingUnit` (textrangeadapter.cpp:395-455). A TextBlock has no block
    /// collection, so `ExpandToParagraph` defers to the next unit (`doExecuteForNextUnit`) and
    /// a paragraph is the document.
    fn expand_to_enclosing_unit(&mut self, unit: i64) {
        self.normalize();
        match unit {
            TEXT_UNIT_CHARACTER => {
                self.expand_to_character(ENDPOINT_END, 1);
            }
            TEXT_UNIT_FORMAT => {
                if self.expand_to_format(ENDPOINT_START, 1) > 0 {
                    self.expand_to_format(ENDPOINT_START, -1);
                }
            }
            TEXT_UNIT_WORD => {
                if self.expand_to_word(ENDPOINT_START, 1) > 0 {
                    self.expand_to_word(ENDPOINT_START, -1);
                }
            }
            TEXT_UNIT_LINE => {
                if !self.is_at_empty_line() {
                    let mut empty = false;
                    if self.expand_to_line(ENDPOINT_START, 1, &mut empty) > 0 {
                        self.expand_to_line(ENDPOINT_START, -1, &mut empty);
                    }
                }
            }
            _ => self.expand_to_document(),
        }
    }

    /// `MoveEndpointByUnit` (textrangeadapter.cpp:789-860): the signed count moved.
    fn move_endpoint_by_unit(
        &mut self,
        endpoint: i64,
        unit: i64,
        count: i64,
        is_empty_line: &mut bool,
    ) -> i32 {
        let moved = match unit {
            TEXT_UNIT_CHARACTER => self.expand_to_character(endpoint, count),
            TEXT_UNIT_FORMAT => self.expand_to_format(endpoint, count),
            TEXT_UNIT_WORD => self.expand_to_word(endpoint, count),
            TEXT_UNIT_LINE => self.expand_to_line(endpoint, count, is_empty_line),
            // Paragraph (no block collection), Page and Document.
            _ if count != 0 => {
                if endpoint == ENDPOINT_START {
                    if count > 0 {
                        self.expand_to_enclosing_unit(unit);
                        self.start = self.end;
                    } else {
                        self.start = 0;
                    }
                } else if count < 0 {
                    self.end = self.start;
                } else {
                    self.end = self.len();
                }
                1
            }
            _ => 0,
        };
        let moved = i32::try_from(moved).unwrap_or(i32::MAX);
        if count < 0 { -moved } else { moved }
    }

    /// `Move` (textrangeadapter.cpp:666-781): collapse to the start, expand to the unit, move the
    /// start by `count` units, expand again; a move that cannot reach another unit is discarded.
    fn move_by(&mut self, unit: i64, count: i64) -> i32 {
        if count == 0 || unit == TEXT_UNIT_PAGE || unit == TEXT_UNIT_DOCUMENT {
            return 0;
        }
        let saved = (self.start, self.end);
        self.expand_to_enclosing_unit(unit);
        let mut is_empty_line = false;
        let mut moved = if count < 0 {
            // Nothing to move over before the start of the document.
            if self.start == 0 {
                0
            } else {
                self.move_endpoint_by_unit(ENDPOINT_START, unit, count, &mut false)
            }
        } else {
            self.move_endpoint_by_unit(ENDPOINT_START, unit, count, &mut is_empty_line)
        };
        if count > 0 && moved > 0 {
            let rest = &self.text[self.start..];
            if rest.len() <= 2 && rest.first().is_none_or(|&unit| is_xaml_newline(unit)) {
                // We were already on the last unit and reached the degenerate end.
                if moved == 1 {
                    if unit != TEXT_UNIT_LINE || !is_empty_line {
                        moved = 0;
                    }
                } else if (unit == TEXT_UNIT_LINE && is_empty_line)
                    // We moved one unit too far: step back onto the last unit.
                    || self.move_endpoint_by_unit(ENDPOINT_START, unit, -1, &mut false) != 0
                {
                    moved -= 1;
                }
            }
        }
        if moved != 0 {
            self.expand_to_enclosing_unit(unit);
        } else {
            (self.start, self.end) = saved;
        }
        moved
    }
}

/// `IsXamlNewline`.
fn is_xaml_newline(unit: u16) -> bool {
    unit == 0x000A || unit == 0x000D
}

/// Moves `position` by `count` entries of the sorted `boundaries` (forward: the next boundary
/// after it, backward: the previous one before it), stopping at the ends. Returns the new
/// position and the number of boundaries crossed (bounded by `boundaries.len()`, T-07-28).
fn step(boundaries: &[usize], position: usize, count: i64) -> (usize, u32) {
    let mut position = position;
    let mut moved = 0u32;
    for _ in 0..count.unsigned_abs().min(boundaries.len() as u64) {
        let next = if count > 0 {
            boundaries.iter().copied().find(|&b| b > position)
        } else {
            boundaries.iter().rev().copied().find(|&b| b < position)
        };
        match next {
            Some(next) => {
                position = next;
                moved += 1;
            }
            None => break,
        }
    }
    (position, moved)
}

/// `CTextBoxHelpers::GetAdjacentWordNavigationBoundaryPosition` stops
/// (`ForwardIncludeTrailingWhitespace` / `Backward`): the start of the text, the start of each
/// word-break segment that is not whitespace, and the end of the text.
fn word_stops(text: &[u16]) -> Vec<usize> {
    let breaks = word_breaks(text);
    let mut stops = vec![0];
    for pair in breaks.windows(2) {
        let segment = String::from_utf16_lossy(&text[pair[0]..pair[1]]);
        if pair[0] > 0 && !segment.chars().all(char::is_whitespace) {
            stops.push(pair[0]);
        }
    }
    if !text.is_empty() {
        stops.push(text.len());
    }
    stops
}

/// The leaf text elements of `owner` with their UTF-16 spans (`ITextContainer::GetRun`'s
/// containing elements): each `Run` and `LineBreak`, `Span`s flattened, in document order.
fn text_elements(owner: &DependencyObject) -> Vec<(usize, usize, Strong<DependencyObject>)> {
    let mut elements = Vec::new();
    let mut offset = 0usize;
    let mut stack = Vec::new();
    push_inlines_reversed(&inlines_collection(owner), &mut stack);
    while let Some(inline) = stack.pop() {
        let length = if Run::is_run(&inline) {
            Run::text(&inline).encode_utf16().count()
        } else if LineBreak::is_line_break(&inline) {
            1
        } else {
            if Span::is_span(&inline) {
                push_inlines_reversed(&Span::inlines(&inline), &mut stack);
            }
            continue;
        };
        elements.push((offset, offset + length, inline));
        offset += length;
    }
    elements
}

/// The format boundaries of `owner`'s text: the ends of the runs after which the next run's
/// `AttributeIdInfo` values differ (`IsFormatBreaker`, textrangeadapter.cpp:1919-1957), plus the
/// document edges. Line breaks and empty runs never break a format
/// (`IsHiddenRunOrLineBreak`, :2238-2272).
fn format_boundaries(owner: &DependencyObject, len: usize) -> Vec<usize> {
    let mut boundaries = vec![0];
    let mut previous: Option<(usize, Vec<Value>)> = None;
    for (start, end, element) in text_elements(owner) {
        if end == start || LineBreak::is_line_break(&element) {
            continue;
        }
        let key: Vec<Value> = ATTRIBUTE_ID_INFO
            .iter()
            .map(|&id| format_value(owner, &element, id))
            .collect();
        if let Some((previous_end, previous_key)) = &previous
            && !key
                .iter()
                .zip(previous_key)
                .all(|(a, b)| attribute_values_equal(a, b))
            && *previous_end > 0
        {
            boundaries.push(*previous_end);
        }
        previous = Some((end, key));
    }
    if len > 0 {
        boundaries.push(len);
    }
    boundaries.dedup();
    boundaries
}

/// The value `IsFormatBreaker` compares for `id`: the attribute value, with the culture
/// compared as the element's `Language` tag.
fn format_value(owner: &DependencyObject, element: &DependencyObject, id: i32) -> Value {
    if id == CULTURE_ATTRIBUTE {
        return element.get_value(PropertyIndex(PROP_TEXTELEMENT_LANGUAGE));
    }
    attribute_from_element(owner, element, id).unwrap_or(Value::Null)
}

/// `GetAttributeValueFromTextElement` (textrangeadapter.cpp:1960-2174): `id`'s value for one
/// text element; `NotSupported` for an attribute WinUI does not report. The culture needs the
/// LCID conversion the Phase 8 host bridge brings (07-01 deviation), so it is not reported yet.
fn attribute_from_element(
    owner: &DependencyObject,
    element: &DependencyObject,
    id: i32,
) -> R<Value> {
    let margin = |pick: fn(&uno_types::Thickness) -> f64| match owner
        .get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN))
    {
        Value::Struct(StructValue::Thickness(thickness)) => Value::F64(pick(&thickness)),
        _ => Value::F64(0.0),
    };
    let decoration =
        |flag: i64| match element.get_value(PropertyIndex(PROP_TEXTELEMENT_TEXTDECORATIONS)) {
            // TextDecorationLineStyle_Single / _None.
            Value::Enum(decorations) if decorations & flag != 0 => Value::Enum(1),
            _ => Value::Enum(0),
        };
    let enum_of = |property: u32| match element.get_value(PropertyIndex(property)) {
        Value::Enum(value) => value,
        _ => 0,
    };
    Ok(match id {
        CAP_STYLE_ATTRIBUTE => element.get_value(PropertyIndex(PROP_TYPOGRAPHY_CAPITALS)),
        FONT_NAME_ATTRIBUTE => Value::Str(
            font_family(element, PROP_TEXTELEMENT_FONTFAMILY)
                .unwrap_or_default()
                .into(),
        ),
        FONT_SIZE_ATTRIBUTE => element.get_value(PropertyIndex(PROP_TEXTELEMENT_FONTSIZE)),
        FONT_WEIGHT_ATTRIBUTE => element.get_value(PropertyIndex(PROP_TEXTELEMENT_FONTWEIGHT)),
        // An unset run foreground is the TextBlock's (its theme default included).
        FOREGROUND_COLOR_ATTRIBUTE | UNDERLINE_COLOR_ATTRIBUTE | STRIKETHROUGH_COLOR_ATTRIBUTE => {
            match element.get_value(PropertyIndex(PROP_TEXTELEMENT_FOREGROUND)) {
                Value::Object(brush) => Value::Object(brush),
                _ => owner.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
            }
        }
        HORIZONTAL_TEXT_ALIGNMENT_ATTRIBUTE => {
            owner.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT))
        }
        // No paragraph in a TextBlock.
        INDENTATION_FIRST_LINE_ATTRIBUTE => Value::F64(0.0),
        IS_HIDDEN_ATTRIBUTE => Value::Bool(false),
        // FontStyle Oblique (1) or Italic (2).
        IS_ITALIC_ATTRIBUTE => Value::Bool(matches!(enum_of(PROP_TEXTELEMENT_FONTSTYLE), 1 | 2)),
        IS_READ_ONLY_ATTRIBUTE => Value::Bool(true),
        // FontVariants Superscript (1) and Subscript (2).
        IS_SUBSCRIPT_ATTRIBUTE => Value::Bool(enum_of(PROP_TYPOGRAPHY_VARIANTS) == 2),
        IS_SUPERSCRIPT_ATTRIBUTE => Value::Bool(enum_of(PROP_TYPOGRAPHY_VARIANTS) == 1),
        MARGIN_BOTTOM_ATTRIBUTE => margin(|t| t.bottom),
        MARGIN_LEADING_ATTRIBUTE => margin(|t| t.left),
        MARGIN_TOP_ATTRIBUTE => margin(|t| t.top),
        MARGIN_TRAILING_ATTRIBUTE => margin(|t| t.right),
        // TextDecorations Underline (1) and Strikethrough (2).
        UNDERLINE_STYLE_ATTRIBUTE => decoration(1),
        STRIKETHROUGH_STYLE_ATTRIBUTE => decoration(2),
        _ => return Err(AutomationError::NotSupported),
    })
}

/// `AttributeValueComparer` (textrangeadapter.cpp:2177-2209): brushes compare by color.
fn attribute_values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            crate::brush_paint::text_color(a) == crate::brush_paint::text_color(b)
        }
        _ => a == b,
    }
}

/// Entry points for TextBlock text ranges; ranges are `Strong<DependencyObject>`.
pub struct TextRangeAdapter;

impl TextRangeAdapter {
    /// `CTextRangeAdapter::Create` (textrangeadapter.cpp:19-39): a range of `owner`'s text
    /// from `start` to `end` (UTF-16 offsets), created by `adapter`.
    pub(super) fn create(adapter: &Peer, owner: &Peer, start: usize, end: usize) -> Peer {
        let range = DependencyObject::with_type(
            TEXT_RANGE_ADAPTER_VTABLE.type_index,
            &TEXT_RANGE_ADAPTER_VTABLE,
        );
        range.set_class_data(TextRangeData {
            adapter: adapter.clone(),
            owner: owner.downgrade(),
            start: start.min(end),
            end,
        });
        range
    }

    /// Whether `object` is a TextBlock text range (`ctl::is<ITextRangeAdapter>`).
    pub fn is_text_range_adapter(object: &DependencyObject) -> bool {
        std::ptr::eq(object.class(), &TEXT_RANGE_ADAPTER_VTABLE)
    }

    /// The range's endpoints as UTF-16 offsets, clamped to the current text.
    pub fn endpoints(range: &Peer) -> R<(usize, usize)> {
        let range = Range::load(range)?;
        Ok((range.start, range.end))
    }

    /// `Clone` (textrangeadapter.cpp:42-63): a new range with the same endpoints.
    pub fn clone(range: &Peer) -> R<Peer> {
        let this = Range::load(range)?;
        Ok(Self::create(
            &this.adapter,
            &this.owner,
            this.start,
            this.end,
        ))
    }

    /// `Compare` (textrangeadapter.cpp:65-92): both endpoints equal. A range of another
    /// TextBlock, or an object that is not a TextBlock range, is `InvalidArgument`.
    pub fn compare(range: &Peer, target: &Peer) -> R<bool> {
        let (this, target) = Self::pair(range, target)?;
        Ok(this.start == target.start && this.end == target.end)
    }

    /// `CompareEndpoints` (textrangeadapter.cpp:94-122): this range's `endpoint` minus the
    /// target's `target_endpoint`, in UTF-16 units.
    pub fn compare_endpoints(
        range: &Peer,
        endpoint: i64,
        target: &Peer,
        target_endpoint: i64,
    ) -> R<i32> {
        check_endpoint(endpoint)?;
        check_endpoint(target_endpoint)?;
        let (this, target) = Self::pair(range, target)?;
        let difference = this.endpoint(endpoint) as i64 - target.endpoint(target_endpoint) as i64;
        Ok(i32::try_from(difference).unwrap_or(if difference < 0 { i32::MIN } else { i32::MAX }))
    }

    /// `ExpandToEnclosingUnit(unit)` (textrangeadapter.cpp:395-455).
    pub fn expand_to_enclosing_unit(range: &Peer, unit: i64) -> R<()> {
        let mut this = Range::load_checked(range, Some(unit), None)?;
        this.expand_to_enclosing_unit(unit);
        this.store(range);
        Ok(())
    }

    /// `Move(unit, count)` (textrangeadapter.cpp:666-781): the number of units moved.
    pub fn r#move(range: &Peer, unit: i64, count: i32) -> R<i32> {
        let mut this = Range::load_checked(range, Some(unit), None)?;
        let moved = this.move_by(unit, i64::from(count));
        this.store(range);
        Ok(moved)
    }

    /// `MoveEndpointByUnit(endpoint, unit, count)` (textrangeadapter.cpp:789-860): the number
    /// of units the endpoint moved (negative backward).
    pub fn move_endpoint_by_unit(range: &Peer, endpoint: i64, unit: i64, count: i32) -> R<i32> {
        let mut this = Range::load_checked(range, Some(unit), Some(endpoint))?;
        let moved = this.move_endpoint_by_unit(endpoint, unit, i64::from(count), &mut false);
        this.store(range);
        Ok(moved)
    }

    /// `MoveEndpointByRange(endpoint, target, targetEndpoint)` (textrangeadapter.cpp:866-916):
    /// moves `endpoint` to the target's endpoint; crossing endpoints collapse the range.
    pub fn move_endpoint_by_range(
        range: &Peer,
        endpoint: i64,
        target: &Peer,
        target_endpoint: i64,
    ) -> R<()> {
        check_endpoint(endpoint)?;
        check_endpoint(target_endpoint)?;
        let (mut this, target) = Self::pair(range, target)?;
        let position = target.endpoint(target_endpoint);
        if endpoint == ENDPOINT_START {
            this.start = position;
            if this.start > this.end {
                this.end = this.start;
            }
        } else {
            this.end = position;
            if this.start > this.end {
                this.start = this.end;
            }
        }
        this.store(range);
        Ok(())
    }

    /// `FindAttribute` (TextRangeAdapter_partial.cpp:132-149): WinUI returns `E_NOTIMPL`.
    pub fn find_attribute(
        range: &Peer,
        _attribute: i32,
        _value: &Value,
        _backward: bool,
    ) -> R<Option<Peer>> {
        Range::load(range)?;
        Err(AutomationError::NotSupported)
    }

    /// `FindText` (TextRangeAdapter_partial.cpp:151-163): WinUI's TextBlock ranges do not search
    /// (`E_NOT_SUPPORTED`); UIA clients fall back to `GetText`.
    pub fn find_text(
        range: &Peer,
        _text: &str,
        _backward: bool,
        _ignore_case: bool,
    ) -> R<Option<Peer>> {
        Range::load(range)?;
        Err(AutomationError::NotSupported)
    }

    /// `GetAttributeValue(attributeId)` (textrangeadapter.cpp:457-565): the attribute's value
    /// over every text element the range covers (the element at the start for a degenerate
    /// range), `Mixed` when they differ. An attribute WinUI does not report, or a TextBlock with
    /// no text element, is `NotSupported`.
    pub fn get_attribute_value(range: &Peer, attribute: i32) -> R<TextAttributeValue> {
        let this = Range::load(range)?;
        let elements = text_elements(&this.owner);
        let covered: Vec<_> = if this.start == this.end {
            elements
                .iter()
                .find(|(_, end, _)| this.start < *end)
                .or(elements.last())
                .into_iter()
                .collect()
        } else {
            elements
                .iter()
                .filter(|(start, end, _)| *start < this.end && *end > this.start)
                .collect()
        };
        let mut result: Option<Value> = None;
        for (_, _, element) in covered {
            let value = attribute_from_element(&this.owner, element, attribute)?;
            match &result {
                Some(previous) if !attribute_values_equal(previous, &value) => {
                    return Ok(TextAttributeValue::Mixed);
                }
                Some(_) => {}
                None => result = Some(value),
            }
        }
        result
            .map(TextAttributeValue::Value)
            .ok_or(AutomationError::NotSupported)
    }

    /// `GetBoundingRectangles` (textrangeadapter.cpp:599-652): one rectangle per line the range
    /// covers, in window coordinates (`TransformToWorldSpace`), flattened as `[x, y, width,
    /// height, ...]`. A degenerate range, or a TextBlock without a text view, has none.
    /// Ancestor clips are not applied (as `FrameworkElementAutomationPeer`'s bounds).
    pub fn get_bounding_rectangles(range: &Peer) -> R<Vec<f64>> {
        let this = Range::load(range)?;
        let matrix = UIElement::transform_to_visual(&this.owner, None);
        let mut flat = Vec::new();
        for rect in text_bounds(&this.owner, this.start, this.end) {
            let (x0, y0) = (f64::from(rect.x), f64::from(rect.y));
            let (x1, y1) = (x0 + f64::from(rect.width), y0 + f64::from(rect.height));
            let corners = [
                apply(&matrix, x0, y0),
                apply(&matrix, x1, y0),
                apply(&matrix, x0, y1),
                apply(&matrix, x1, y1),
            ];
            let left = corners.iter().map(|c| c.0).fold(f64::INFINITY, f64::min);
            let top = corners.iter().map(|c| c.1).fold(f64::INFINITY, f64::min);
            let right = corners
                .iter()
                .map(|c| c.0)
                .fold(f64::NEG_INFINITY, f64::max);
            let bottom = corners
                .iter()
                .map(|c| c.1)
                .fold(f64::NEG_INFINITY, f64::max);
            flat.extend([left, top, right - left, bottom - top]);
        }
        Ok(flat)
    }

    /// `GetEnclosingElement` (textrangeadapter.cpp:132-156): the TextBlock's peer (the link
    /// branch needs `Hyperlink`, which is not ported).
    pub fn get_enclosing_element(range: &Peer) -> R<Option<Peer>> {
        let this = Range::load(range)?;
        Ok(FrameworkElementAutomationPeer::from_element(&this.owner))
    }

    /// `GetChildren` (textrangeadapter.cpp:211-290): the peers of the `InlineUIContainer`s
    /// (through a `PageNode`, RichTextBlock only) and hyperlinks inside the range. A TextBlock
    /// has no `PageNode` and `Hyperlink` is not ported, so a TextBlock range has no children.
    pub fn get_children(range: &Peer) -> R<PeerList> {
        Range::load(range)?;
        Ok(Vec::new())
    }

    /// `Select` (textrangeadapter.cpp:918-946): selects the range in the TextBlock;
    /// `NotSupported` without a selection manager (`IsTextSelectionEnabled` false).
    pub fn select(range: &Peer) -> R<()> {
        let this = Range::load(range)?;
        if !is_text_selection_enabled(&this.owner) {
            return Err(AutomationError::NotSupported);
        }
        super::select(&this.owner, this.start, this.end);
        Ok(())
    }

    /// `AddToSelection` (textrangeadapter.cpp:948-951): one selection only, `E_NOT_SUPPORTED`.
    pub fn add_to_selection(range: &Peer) -> R<()> {
        Range::load(range)?;
        Err(AutomationError::NotSupported)
    }

    /// `RemoveFromSelection` (textrangeadapter.cpp:953-956): `E_NOT_SUPPORTED`.
    pub fn remove_from_selection(range: &Peer) -> R<()> {
        Range::load(range)?;
        Err(AutomationError::NotSupported)
    }

    /// `ScrollIntoView(alignToTop)` (textrangeadapter.cpp:958-989): brings the range's text
    /// bounds into view with animation. `alignToTop` is ignored and the height is WinUI's
    /// `Y(first) + Y(last) + Height(last)`, both as in WinUI.
    pub fn scroll_into_view(range: &Peer, _align_to_top: bool) -> R<()> {
        let this = Range::load(range)?;
        let has_view = this
            .owner
            .class_data::<super::TextBlockData, _>(|data| data.layout.is_some())
            .unwrap_or(false);
        if !has_view {
            return Ok(());
        }
        let rects = text_bounds(&this.owner, this.start, this.end);
        let target = match (rects.first(), rects.last()) {
            (Some(first), Some(last)) => uno_types::Rect {
                x: f64::from(first.x),
                y: f64::from(first.y),
                width: f64::from(first.width),
                height: f64::from(first.y + last.y + last.height),
            },
            _ => uno_types::Rect::default(),
        };
        let options = BringIntoViewOptions {
            target_rect: Some(target),
            ..BringIntoViewOptions::default()
        };
        UIElement::start_bring_into_view_with_options(&this.owner, &options)
            .map_err(|_| AutomationError::InvalidArgument)
    }

    /// Two ranges of the same TextBlock (`m_pTextOwner == pTargetRange->m_pTextOwner`).
    fn pair(range: &Peer, target: &Peer) -> R<(Range, Range)> {
        if !Self::is_text_range_adapter(target) {
            return Err(AutomationError::InvalidArgument);
        }
        let this = Range::load(range)?;
        let target = Range::load(target)?;
        if !this.owner.ptr_eq(&target.owner) {
            return Err(AutomationError::InvalidArgument);
        }
        Ok((this, target))
    }

    /// `GetText(maxLength)` (textrangeadapter.cpp:567-597): the range's text. WinUI's core ignores
    /// `maxLength`; the UIA contract (and Uno's TextRangeAdapter.GetText) truncates to it, and a
    /// negative value means no limit.
    pub fn get_text(range: &Peer, max_length: i32) -> R<String> {
        let this = Range::load(range)?;
        let mut slice = &this.text[this.start..this.end];
        if let Ok(max) = usize::try_from(max_length)
            && slice.len() > max
        {
            slice = &slice[..max];
        }
        Ok(String::from_utf16_lossy(slice))
    }
}

fn check_endpoint(endpoint: i64) -> R<()> {
    if endpoint == ENDPOINT_START || endpoint == ENDPOINT_END {
        Ok(())
    } else {
        Err(AutomationError::InvalidArgument)
    }
}

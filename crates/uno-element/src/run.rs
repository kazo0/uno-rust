//! `Microsoft.UI.Xaml.Documents.Run`: a text run inline (REND-03).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/text/TextBlock/CRun.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/Run.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextFormatting/Segment.cs
//! Implements: Microsoft.UI.Xaml.Documents.Run
//!
//! `Run.Segments` (`Run.cs:382-517`, `GetSegments`/`GetSegmentStartingFrom`): the text split
//! at tabs (a tab is its own segment), line breaks (kept at the end of the segment) and word
//! break opportunities (ICU boundaries), each segment carrying the run's flow direction. The
//! shaping-side glyph and fallback-font fields of Uno's `Segment` belong to `uno-text`'s
//! layout and are not repeated here.

use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from};
use uno_meta::tables::{PROP_RUN_FLOWDIRECTION, PROP_RUN_TEXT, TYPE_RUN};
use uno_props::{ClassVTable, DependencyObject, PropertyChange, PropertyError, Value};
use uno_text::FlowDirection;

use crate::inline::{INLINE_VTABLE, notify_inline_tree_changed};

pub(crate) static RUN_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_RUN),
    base: Some(&INLINE_VTABLE),
    create: Some(create_run),
    on_property_changed: Some(run_property_changed),
    default_value: Some(run_default_value),
    ..ClassVTable::EMPTY
};

fn create_run(type_index: TypeIndex) -> Strong<DependencyObject> {
    DependencyObject::with_type(type_index, &RUN_VTABLE)
}

/// `Run.TextProperty` default is `string.Empty` (`Run.cs`).
fn run_default_value(_object: &DependencyObject, property: PropertyIndex) -> Option<Value> {
    if property == PropertyIndex(PROP_RUN_TEXT) {
        return Some(Value::Str(Rc::from("")));
    }
    None
}

fn run_property_changed(object: &DependencyObject, change: &PropertyChange) {
    if let Some(base) = RUN_VTABLE
        .base
        .and_then(|base| base.find_property_changed())
    {
        base(object, change);
    }
    if change.property == PropertyIndex(PROP_RUN_TEXT)
        || change.property == PropertyIndex(PROP_RUN_FLOWDIRECTION)
    {
        notify_inline_tree_changed(object, true);
    }
}

/// One segment of a `Run`'s text (`Microsoft.UI.Xaml.Documents.TextFormatting.Segment`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunSegment {
    start: usize,
    length: usize,
    direction: FlowDirection,
    line_break_length: usize,
    text: String,
}

impl RunSegment {
    /// Start offset in the run's text (UTF-16 code units).
    pub fn start(&self) -> usize {
        self.start
    }

    /// Length in UTF-16 code units, including a trailing line break.
    pub fn length(&self) -> usize {
        self.length
    }

    /// The segment's text (`Segment.Text`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The segment's flow direction (`Segment.Direction`).
    pub fn direction(&self) -> FlowDirection {
        self.direction
    }

    /// Whether a line break follows this segment (`Segment.LineBreakAfter`).
    pub fn line_break_after(&self) -> bool {
        self.line_break_length > 0
    }

    /// The number of characters of the line break at the segment end (`Segment.LineBreakLength`).
    pub fn line_break_length(&self) -> usize {
        self.line_break_length
    }

    /// Whether the segment is a lone tab (`Segment.IsTab`).
    pub fn is_tab(&self) -> bool {
        self.text.len() == 1 && self.text.starts_with('\t')
    }
}

fn is_line_break(unit: u16) -> bool {
    matches!(unit, 0x0A | 0x0B | 0x0C | 0x0D | 0x0085 | 0x2028 | 0x2029)
}

fn is_whitespace(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(char::is_whitespace)
}

/// `Run.GetSegments` (`Run.cs:382-461`): split the run's text into segments.
fn compute_segments(run: &DependencyObject) -> Vec<RunSegment> {
    let units: Vec<u16> = Run::text(run).encode_utf16().collect();
    let direction = match run.get_value(PropertyIndex(PROP_RUN_FLOWDIRECTION)) {
        Value::Enum(1) => FlowDirection::RightToLeft,
        _ => FlowDirection::LeftToRight,
    };
    let boundaries = uno_text::word_breaks(&units);
    let has_boundary = |offset: usize| boundaries.binary_search(&offset).is_ok();
    let mut segments = Vec::new();
    let mut i = 0usize;
    while i < units.len() {
        if units[i] == b'\t' as u16 {
            segments.push(RunSegment {
                start: i,
                length: 1,
                direction,
                line_break_length: 0,
                text: "\t".to_string(),
            });
            i += 1;
            continue;
        }
        let segment_start = i;
        let mut line_break_length = 0usize;

        // Leading spaces belong to the segment.
        while i < units.len()
            && is_whitespace(units[i])
            && !is_line_break(units[i])
            && units[i] != b'\t' as u16
        {
            i += 1;
        }

        // Keep the segment going until a word break opportunity, a line break or a tab.
        while i < units.len() {
            if is_line_break(units[i]) {
                if units[i] == 0x0D && i + 1 < units.len() && units[i + 1] == 0x0A {
                    line_break_length = 2;
                    i += 2;
                } else {
                    line_break_length = 1;
                    i += 1;
                }
                break;
            }
            if units[i] == b'\t' as u16 {
                break;
            }
            if has_boundary(i + 1) {
                i += 1;
                break;
            }
            i += 1;
        }

        // Tack on trailing spaces or a line break at the end of the segment.
        if line_break_length == 0 {
            while i < units.len() {
                if is_line_break(units[i]) {
                    if units[i] == 0x0D && i + 1 < units.len() && units[i + 1] == 0x0A {
                        line_break_length = 2;
                        i += 2;
                    } else {
                        line_break_length = 1;
                        i += 1;
                    }
                    break;
                }
                if is_whitespace(units[i]) && units[i] != b'\t' as u16 {
                    i += 1;
                } else {
                    break;
                }
            }
        }

        let length = i - segment_start;
        if length > 0 {
            segments.push(RunSegment {
                start: segment_start,
                length,
                direction,
                line_break_length,
                text: String::from_utf16_lossy(&units[segment_start..i]),
            });
        }
    }
    segments
}

/// Entry points for `Microsoft.UI.Xaml.Documents.Run`.
pub struct Run;

impl Run {
    /// The class vtable, for base chaining and activation by name.
    pub const fn class_vtable() -> &'static ClassVTable {
        &RUN_VTABLE
    }

    /// Creates an empty `Run`.
    pub fn create() -> Strong<DependencyObject> {
        create_run(TypeIndex(TYPE_RUN))
    }

    /// Whether `object` is a `Run`.
    pub fn is_run(object: &DependencyObject) -> bool {
        is_assignable_from(TypeIndex(TYPE_RUN), object.type_index())
    }

    /// `Run.Text` (the empty string when unset).
    pub fn text(run: &DependencyObject) -> String {
        match run.get_value(PropertyIndex(PROP_RUN_TEXT)) {
            Value::Str(text) => text.to_string(),
            _ => String::new(),
        }
    }

    /// Sets `Run.Text`.
    pub fn set_text(run: &DependencyObject, text: &str) -> Result<(), PropertyError> {
        run.set_value(PropertyIndex(PROP_RUN_TEXT), Value::Str(Rc::from(text)))
    }

    /// `Run.Segments`: the run's text split into tabs, line breaks and word-break segments.
    pub fn segments(run: &DependencyObject) -> Vec<RunSegment> {
        compute_segments(run)
    }
}

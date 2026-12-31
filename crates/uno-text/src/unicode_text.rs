//! Uno's `UnicodeText` layout engine: itemization, shaping, line breaking, wrapping, trimming,
//! MaxLines, line height, alignment, justification, bidi line reordering, text scaling and the
//! bounded shaped-run cache.
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.ShapedText.cs
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Internal/TextScaleHelper.cs
//!   uno@2644c82a6f src/Uno.UI/Microsoft/UI/Text/TextUnitNavigation.cs (hard line break helpers)
//!
//! The layout model mirrors Uno: the text is itemized into runs by script, font fallback and bidi
//! level, each run is shaped (through the cache when supplied), and clusters become glyph runs
//! broken into lines at ICU opportunities. `measure` is `UnicodeText`'s constructor (it lays out at
//! an available size and returns the calculated size); `draw` mirrors `UnicodeText.Draw`'s glyph
//! pass, emitting `DrawingSession::draw_glyph_run` with each run's foreground color. No Skia type
//! is named here.

use std::collections::HashMap;
use std::sync::Arc;

use icu_properties::CodePointMapData;
use icu_properties::props::{GeneralCategory, Script as IcuScript};
use uno_gfx::{Color, DrawingSession, FontFace, FontStretch, FontStyle, FontWeight, PointF, SizeF};

use crate::font_details::FontDetails;
use crate::font_details_cache::{get_font, get_font_for_codepoint};
use crate::font_source::FontSource;
use crate::text_run_properties::{
    CHARACTER_SPACING_SCALE, LineStackingStrategy, TextAlignment, TextParagraphProperties,
    TextRunProperties, TextTrimming, TextWrapping,
};
use crate::unicode_text_icu::{
    FlowDirection, bidi_paragraph_with_initial_levels, line_breaks, visual_order,
};
use crate::unicode_text_shaped_text::{
    ShapeRequest, ShapedRun, ShapingFeature, TextDirection, shape,
};

/// `FeatureConfiguration.Font.SymbolsFont` at the pin. In an app the symbols font wins a
/// fallback; with the committed-font provider it resolves to the default chain (Open Sans).
pub const SYMBOLS_FONT: &str = "ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf";

/// `UnicodeText.FallbackTabStopWidth` (measured from WinUI; independent of font size).
const FALLBACK_TAB_STOP_WIDTH: f32 = 48.0;

/// `UnicodeText.ShapingCache.MaxEntries`.
pub const SHAPING_CACHE_MAX_ENTRIES: usize = 512;
/// `UnicodeText.ShapingCache.MaxGlyphs`.
pub const SHAPING_CACHE_MAX_GLYPHS: usize = 64 * 1024;

const HORIZONTAL_ELLIPSIS: u16 = 0x2026;

/// A positioned glyph in pixel space (offsets/advance already scaled to the font size).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glyph {
    glyph_id: u16,
    x_advance: f32,
    x_offset: f32,
    y_offset: f32,
}

/// One shaped cluster: a run of UTF-16 units sharing a glyph sequence and formatting.
#[derive(Clone)]
struct Cluster {
    start: usize,
    end: usize,
    glyphs: Vec<Glyph>,
    font: FontDetails,
    width: f32,
    run_index: Option<usize>,
    contains_only_whitespace: bool,
    contains_tab: bool,
    rtl: bool,
}

/// Per-run formatting shared by every cluster of the run.
#[derive(Clone)]
struct RunBreak {
    end: usize,
    foreground: Color,
    /// Character spacing in pixels (`FontSize * CharacterSpacing / 1000`).
    character_spacing: f32,
    features: Vec<ShapingFeature>,
    language: Option<String>,
    /// `Windows.UI.Text.TextDecorations` flags (`1` underline, `2` strikethrough).
    decorations: u32,
}

/// One line of the layout (`UnicodeText.Line`).
#[derive(Clone)]
struct Line {
    start: usize,
    end: usize,
    cluster_first: usize,
    cluster_last: usize,
    ellipsis: Option<usize>,
    width: f32,
    width_without_trailing_spaces: f32,
    line_height: f32,
    baseline_offset: f32,
    has_ellipsis: bool,
}

/// The visual order and prefix widths of one line's clusters.
#[derive(Clone, Default)]
struct LineVisual {
    clusters: Vec<usize>,
    prefix_widths: Vec<f32>,
}

/// One `TextBlock.TextHighlighters` range resolved to concrete colors, in collection order
/// (`TextHighlighter.Ranges` clamped to the text length; later entries win on overlap, as
/// Uno's `RangeSlicer.Mark`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextHighlight {
    /// Start offset in UTF-16 code units.
    pub start: usize,
    /// End offset (exclusive) in UTF-16 code units.
    pub end: usize,
    /// Background color painted behind the range's clusters.
    pub background: Color,
    /// Foreground color used for the range's glyphs.
    pub foreground: Color,
}

/// Public per-line metrics of the last layout (for tests and callers).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextLineInfo {
    /// Start of the line in UTF-16 code units.
    pub start: usize,
    /// End of the line in UTF-16 code units.
    pub end: usize,
    /// Logical line width.
    pub width: f32,
    /// Line height after stacking.
    pub height: f32,
    /// Baseline offset from the line top.
    pub baseline: f32,
    /// Whether the line ends with an ellipsis cluster.
    pub has_ellipsis: bool,
    /// Text offset where the ellipsis replaced the rest of the line, when trimmed.
    pub ellipsis_start: Option<usize>,
    /// Number of clusters drawn on the line (ellipsis included).
    pub cluster_count: usize,
}

/// The result of one `measure`.
#[derive(Clone, Default)]
struct Layout {
    available: SizeF,
    clusters: Vec<Cluster>,
    lines: Vec<Line>,
    line_visuals: Vec<LineVisual>,
    line_tops: Vec<f32>,
    /// The height of the empty line at the end: of an empty text, or behind a last line break
    /// (`UnicodeText._endingNewLineLineHeight`). `None` when the text does not end in one.
    ending_line_height: Option<f32>,
    run_breaks: Vec<RunBreak>,
    text_len: usize,
    terminal_baseline: f32,
    size: SizeF,
    rtl: bool,
    resolved_alignment: TextAlignment,
    flow_right_to_left: bool,
    alignment_includes_trailing_whitespace: bool,
    text_trimming: TextTrimming,
    default_foreground: Color,
}

impl Layout {
    /// The bottom of the last line that holds text.
    fn lines_bottom(&self) -> f32 {
        self.line_tops.last().zip(self.lines.last()).map_or(0.0, |(top, line)| top + line.line_height)
    }
}

/// Key of the shaped-run cache: `(text, font face, size, direction, script, features, language)`.
#[derive(Clone, PartialEq, Eq, Hash)]
struct ShapingCacheKey {
    text: Vec<u16>,
    font_face: usize,
    font_size: u32,
    direction: TextDirection,
    script: Option<harfrust::Tag>,
    features: Vec<ShapingFeature>,
    language: Option<String>,
}

/// `UnicodeText.ShapingCache`: a bounded cache of shaped runs (512 entries, 64K glyphs).
///
/// Uno's cache stops adding entries once either bound is reached rather than evicting; the
/// counters (`hits`, `shape_operations`, `rejected`) expose that behaviour to tests (T-03-32).
#[derive(Default)]
pub struct ShapingCache {
    entries: HashMap<ShapingCacheKey, ShapedRun>,
    glyph_count: usize,
    hits: u64,
    shape_operations: u64,
    rejected: u64,
}

impl ShapingCache {
    /// An empty cache.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of cached entries (never above [`SHAPING_CACHE_MAX_ENTRIES`]).
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the cache holds no entries.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Number of glyphs held across all cached runs (never above [`SHAPING_CACHE_MAX_GLYPHS`]).
    pub fn glyph_count(&self) -> usize {
        self.glyph_count
    }

    /// Number of shape requests served from the cache.
    pub fn hits(&self) -> u64 {
        self.hits
    }

    /// Number of actual shaping operations performed (`ShapingCache.ShapeOperationCount`).
    pub fn shape_operations(&self) -> u64 {
        self.shape_operations
    }

    /// Number of runs refused because the cache was full.
    pub fn rejected(&self) -> u64 {
        self.rejected
    }

    fn shape_or_get(
        &mut self,
        face: &dyn FontFace,
        text: &[u16],
        request: &ShapeRequest<'_>,
        font_identity: usize,
    ) -> ShapedRun {
        let key = ShapingCacheKey {
            text: text[request.range.clone()].to_vec(),
            font_face: font_identity,
            font_size: request.font_size.to_bits(),
            direction: request.direction,
            script: request.script.map(|script| script.tag()),
            features: request.features.to_vec(),
            language: request.language.map(str::to_owned),
        };
        if let Some(run) = self.entries.get(&key) {
            self.hits += 1;
            return run.clone();
        }
        let run = shape(face, text, request);
        self.shape_operations += 1;
        let glyphs = run.glyphs.len();
        if self.entries.len() >= SHAPING_CACHE_MAX_ENTRIES
            || self.glyph_count + glyphs > SHAPING_CACHE_MAX_GLYPHS
        {
            self.rejected += 1;
        } else {
            self.glyph_count += glyphs;
            self.entries.insert(key, run.clone());
        }
        run
    }
}

/// The UnicodeText layout of one text with its run and paragraph properties.
///
/// Construct once, call [`UnicodeText::measure`] at an available size, then [`UnicodeText::draw`].
pub struct UnicodeText {
    runs: Vec<(Vec<u16>, TextRunProperties, FlowDirection)>,
    paragraph: TextParagraphProperties,
    layout: Option<Layout>,
}

impl UnicodeText {
    /// A single-run layout (`UnicodeText`'s constructor inputs for a plain text block).
    pub fn new(text_utf16: &[u16], run: TextRunProperties, paragraph: TextParagraphProperties) -> Self {
        Self::with_runs(vec![(text_utf16.to_vec(), run)], paragraph)
    }

    /// A multi-run layout: each entry is one inline's UTF-16 text and its formatting; every run
    /// takes the paragraph's flow direction.
    pub fn with_runs(
        runs: Vec<(Vec<u16>, TextRunProperties)>,
        paragraph: TextParagraphProperties,
    ) -> Self {
        let direction = paragraph.flow_direction;
        Self::with_directed_runs(
            runs.into_iter()
                .map(|(text, properties)| (text, properties, direction))
                .collect(),
            paragraph,
        )
    }

    /// A multi-run layout with a per-run flow direction (`InlineState.Read`:
    /// `Run.FlowDirection`, inherited from the owning `TextBlock` when unset).
    pub fn with_directed_runs(
        runs: Vec<(Vec<u16>, TextRunProperties, FlowDirection)>,
        paragraph: TextParagraphProperties,
    ) -> Self {
        Self {
            runs,
            paragraph,
            layout: None,
        }
    }

    /// Lays the text out at `available` and returns the calculated size.
    ///
    /// Mirrors `UnicodeText`'s constructor: shaping requests go through `cache` when supplied, so
    /// re-measuring at another width re-shapes zero runs (cache hits) and changing the font size
    /// misses.
    pub fn measure(
        &mut self,
        source: &mut FontSource,
        available: SizeF,
        cache: Option<&mut ShapingCache>,
    ) -> SizeF {
        let layout = self.build_layout(source, available, cache);
        let size = layout.size;
        self.layout = Some(layout);
        size
    }

    /// The size returned by the last [`UnicodeText::measure`].
    pub fn size(&self) -> SizeF {
        self.layout.as_ref().map_or(SizeF::default(), |layout| layout.size)
    }

    /// Per-line metrics of the last layout.
    pub fn lines(&self) -> Vec<TextLineInfo> {
        self.layout.as_ref().map_or_else(Vec::new, |layout| {
            layout
                .lines
                .iter()
                .zip(&layout.line_visuals)
                .map(|(line, visual)| TextLineInfo {
                    start: line.start,
                    end: line.end,
                    width: line.width,
                    height: line.line_height,
                    baseline: line.baseline_offset,
                    has_ellipsis: line.has_ellipsis,
                    ellipsis_start: line
                        .ellipsis
                        .map(|ellipsis| layout.clusters[ellipsis].start),
                    cluster_count: visual.clusters.len(),
                })
                .collect()
        })
    }

    /// The baseline offset of the first line from the content top, or the terminal line's
    /// baseline for empty text (`TextBlock.BaselineOffset`, `CTextBlock::GetBaselineOffset`).
    pub fn baseline_offset(&self) -> f32 {
        self.layout.as_ref().map_or(0.0, |layout| {
            layout
                .lines
                .first()
                .map_or(layout.terminal_baseline, |line| line.baseline_offset)
        })
    }

    /// Each laid-out line's box in layout coordinates: `x` is the line's alignment offset, `y`
    /// its top (`GetLineContentTop`), `width` the line width and `height` its stacked height.
    pub fn line_bounds(&self) -> Vec<uno_gfx::RectF> {
        let Some(layout) = &self.layout else {
            return Vec::new();
        };
        layout
            .lines
            .iter()
            .enumerate()
            .map(|(index, line)| uno_gfx::RectF {
                x: self.alignment_offset_for_line(layout, Some(index)),
                y: layout.line_tops[index],
                width: line.width,
                height: line.line_height,
            })
            .collect()
    }

    /// `UnicodeText.GetIndexAt(p, ignoreEndingNewLine: true, extendedSelection: true)`
    /// (UnicodeText.cs:2405-2502): the caret index (UTF-16 units) nearest to `point` in layout
    /// coordinates. A point outside the text snaps to the nearest line edge. Lines take the
    /// paragraph direction (`IsLineRightToLeft`).
    pub fn index_at(&self, point: PointF) -> usize {
        let Some(layout) = &self.layout else {
            return 0;
        };
        if layout.text_len == 0 || layout.lines.is_empty() {
            return 0;
        }
        let text = self.text_units();
        let crlf = |line: &Line| hard_line_break_length_ending_at(&text, line.end);
        let rtl = layout.rtl;
        let last = layout.lines.len() - 1;
        let lines_bottom = layout.lines_bottom();
        let content_bottom = lines_bottom + layout.ending_line_height.unwrap_or(0.0);
        if point.y >= lines_bottom && point.y < content_bottom {
            // The empty line behind a last line break has one caret stop, the end of the text.
            return layout.text_len;
        }
        if point.y >= content_bottom {
            let line = &layout.lines[last];
            let offset = self.alignment_offset_for_line(layout, Some(last));
            if (rtl && point.x > offset + line.width) || (!rtl && point.x < offset) {
                // Bottom-left (bottom-right in RTL) corner: WinUI goes to the beginning.
                return 0;
            }
            return match layout.ending_line_height {
                Some(_) => layout.text_len,
                None => layout.text_len - crlf(line),
            };
        }
        let line_index = if point.y < 0.0 {
            0
        } else {
            layout
                .lines
                .iter()
                .enumerate()
                .position(|(index, line)| point.y < layout.line_tops[index] + line.line_height)
                .unwrap_or(last)
        };
        let line = &layout.lines[line_index];
        let offset = self.alignment_offset_for_line(layout, Some(line_index));
        if point.x < offset {
            return if rtl { line.end - crlf(line) } else { line.start };
        }
        if point.x >= offset + line.width {
            return if rtl { line.start } else { line.end - crlf(line) };
        }
        let visual = &layout.line_visuals[line_index];
        let x = point.x - offset;
        let Some(position) = visual
            .prefix_widths
            .iter()
            .position(|&right| right >= x)
            .or_else(|| visual.prefix_widths.len().checked_sub(1))
        else {
            return line.start;
        };
        let cluster = &layout.clusters[visual.clusters[position]];
        let right = visual.prefix_widths[position];
        let left = right - cluster.width;
        let closer_to_left = x - left < right - x;
        let index = if cluster.rtl == closer_to_left {
            cluster.end
        } else {
            cluster.start
        };
        if line.end == index {
            index - crlf(line)
        } else {
            index
        }
    }

    /// The caret before UTF-16 `index` in layout coordinates, 0 wide and as tall as its line
    /// (`UnicodeText.GetRectForIndex`, UnicodeText.cs:2243-2272). The end of an empty text, and the
    /// end behind a last line break, is on an empty line of its own. On text that runs from right to
    /// left the caret stands at the right edge of its character, where Uno draws it
    /// (UnicodeText.cs:1770-1785). `None` before the first layout, and without fonts.
    pub fn caret_rect(&self, index: usize) -> Option<uno_gfx::RectF> {
        let layout = self.layout.as_ref()?;
        let caret = |x, y, height| Some(uno_gfx::RectF { x, y, width: 0.0, height });
        if index >= layout.text_len
            && let Some(height) = layout.ending_line_height
        {
            return caret(self.alignment_offset_for_line(layout, None), layout.lines_bottom(), height);
        }
        let line_index = layout.lines.iter().rposition(|line| line.start <= index)?;
        let line = &layout.lines[line_index];
        let visual = &layout.line_visuals[line_index];
        let cluster = |position: usize| &layout.clusters[visual.clusters[position]];
        let positions = 0..visual.clusters.len();
        let holder = positions.clone().find(|&position| (cluster(position).start..cluster(position).end).contains(&index));
        // Behind the last character of the line: the far edge of its cluster.
        let x = match holder.or_else(|| positions.max_by_key(|&position| cluster(position).end)) {
            Some(position) if cluster(position).rtl == holder.is_some() => visual.prefix_widths[position],
            Some(position) => position.checked_sub(1).map_or(0.0, |previous| visual.prefix_widths[previous]),
            None => 0.0,
        };
        caret(
            self.alignment_offset_for_line(layout, Some(line_index)) + x,
            layout.line_tops[line_index],
            line.line_height,
        )
    }

    /// The text length when the last layout ends in an empty line (see [`UnicodeText::caret_rect`]).
    pub fn ending_line(&self) -> Option<usize> {
        self.layout.as_ref().and_then(|layout| layout.ending_line_height.map(|_| layout.text_len))
    }

    /// `ITextView::TextRangeToTextBounds` over the layout: one box per line that `[start, end)`
    /// (UTF-16 units) covers, spanning the covered clusters in layout coordinates. A degenerate
    /// range has no bounds.
    // ponytail: one box per line (the union of its covered clusters); split per bidi run if a
    // client needs disjoint RTL/LTR pieces.
    pub fn range_bounds(&self, start: usize, end: usize) -> Vec<uno_gfx::RectF> {
        let Some(layout) = &self.layout else {
            return Vec::new();
        };
        let mut bounds = Vec::new();
        if start >= end {
            return bounds;
        }
        for (line_index, line) in layout.lines.iter().enumerate() {
            if line.end <= start || line.start >= end {
                continue;
            }
            let offset = self.alignment_offset_for_line(layout, Some(line_index));
            let visual = &layout.line_visuals[line_index];
            let mut covered: Option<(f32, f32)> = None;
            let mut left = 0.0f32;
            for (position, &cluster_index) in visual.clusters.iter().enumerate() {
                let cluster = &layout.clusters[cluster_index];
                let right = visual.prefix_widths[position];
                if cluster.start < end && cluster.end > start {
                    covered = Some(covered.map_or((left, right), |(l, r)| (l.min(left), r.max(right))));
                }
                left = right;
            }
            if let Some((l, r)) = covered {
                bounds.push(uno_gfx::RectF {
                    x: offset + l,
                    y: layout.line_tops[line_index],
                    width: r - l,
                    height: line.line_height,
                });
            }
        }
        bounds
    }

    fn text_units(&self) -> Vec<u16> {
        self.runs
            .iter()
            .flat_map(|(units, _, _)| units.iter().copied())
            .collect()
    }

    /// Draws the last layout's glyph runs into `session`, offset by `origin`.
    ///
    /// Underline/strikethrough decorations are filled rects at the font's decoration metrics,
    /// drawn before the glyphs (`UnicodeText.Draw`'s `textDecorationLines`).
    pub fn draw(&self, session: &mut dyn DrawingSession, origin: PointF) {
        self.draw_with_highlighters(session, origin, &[], None);
    }

    /// [`UnicodeText::draw`] with `TextBlock.TextHighlighters` ranges: each range's background
    /// rects are painted from the cluster geometry before the glyphs, and its foreground
    /// replaces the run's glyph color (`UnicodeText.Draw`'s highlighter slices).
    ///
    /// `high_contrast` is the owner's `(foreground, backplate)` high-contrast text colours when
    /// `UseHighContrastAdjustment` holds (WinUI `CTextBlock::RenderBackplateIfRequired` and the
    /// alternative foreground brush): a backplate rectangle is drawn behind every rendered cluster
    /// outside a highlighter, adjacent rectangles merged, before decorations and glyphs, and the
    /// glyphs and decorations take the high-contrast foreground.
    pub fn draw_with_highlighters(
        &self,
        session: &mut dyn DrawingSession,
        origin: PointF,
        highlights: &[TextHighlight],
        high_contrast: Option<(Color, Color)>,
    ) {
        let Some(layout) = &self.layout else {
            return;
        };
        let highlight_slices = build_highlight_slices(layout.text_len, highlights);
        if let Some((_, color)) = high_contrast {
            let mut pending: Option<uno_gfx::RectF> = None;
            for (line_index, line) in layout.lines.iter().enumerate() {
                let line_top = layout.line_tops[line_index];
                let alignment_offset = self.alignment_offset_for_line(layout, Some(line_index));
                let visual = &layout.line_visuals[line_index];
                let mut previous_prefix = 0.0f32;
                for (position, &cluster_index) in visual.clusters.iter().enumerate() {
                    let cluster = &layout.clusters[cluster_index];
                    let cluster_x = previous_prefix + alignment_offset;
                    previous_prefix = visual.prefix_widths[position];
                    // `shouldRenderCluster && highlighter.Value.background is null`.
                    if cluster.contains_tab
                        || cluster.contains_only_whitespace
                        || highlight_slice_at(&highlight_slices, cluster.start).is_some()
                    {
                        flush_backplate(session, &mut pending, color);
                        continue;
                    }
                    let rect = cluster_background_rect(
                        origin,
                        cluster_x,
                        cluster.width,
                        line_top,
                        line.line_height,
                    );
                    match &mut pending {
                        Some(current) if can_merge_backplates(current, &rect) => {
                            let left = current.x.min(rect.x);
                            let right = (current.x + current.width).max(rect.x + rect.width);
                            current.x = left;
                            current.width = right - left;
                        }
                        _ => {
                            flush_backplate(session, &mut pending, color);
                            pending = Some(rect);
                        }
                    }
                }
            }
            flush_backplate(session, &mut pending, color);
        }
        let mut decoration_lines: Vec<(f32, f32, f32, f32, Color)> = Vec::new();
        for (line_index, line) in layout.lines.iter().enumerate() {
            let line_top = layout.line_tops[line_index];
            let alignment_offset = self.alignment_offset_for_line(layout, Some(line_index));
            let visual = &layout.line_visuals[line_index];
            let mut previous_prefix = 0.0f32;
            for (position, &cluster_index) in visual.clusters.iter().enumerate() {
                let cluster = &layout.clusters[cluster_index];
                let cluster_x = previous_prefix + alignment_offset;
                let cluster_right = visual.prefix_widths[position] + alignment_offset;
                previous_prefix = visual.prefix_widths[position];
                let Some(run_break) = cluster
                    .run_index
                    .and_then(|index| layout.run_breaks.get(index))
                else {
                    continue;
                };
                let decorations = run_break.decorations;
                if decorations == 0 {
                    continue;
                }
                // WinUI/DWrite do not decorate collapsed line-trailing whitespace.
                let decoration_width = line.width_without_trailing_spaces;
                let (content_left, content_right) = if layout.rtl {
                    let right = alignment_offset + line.width;
                    (right - decoration_width, right)
                } else {
                    (alignment_offset, alignment_offset + decoration_width)
                };
                let left = cluster_x.max(content_left);
                let right = cluster_right.min(content_right);
                if right <= left {
                    continue;
                }
                let decoration_baseline = origin.y + line_top + line.baseline_offset;
                let font = cluster.font.font();
                let font_size = cluster.font.font_size();
                let fallback_thickness = (font_size / 20.0).max(1.0);
                let color = high_contrast.map_or(run_break.foreground, |(foreground, _)| foreground);
                if decorations & 1 != 0 {
                    let top = decoration_baseline
                        + font
                            .underline_position()
                            .unwrap_or(font_size / 10.0);
                    let thickness = font
                        .underline_thickness()
                        .unwrap_or(fallback_thickness);
                    add_decoration(
                        &mut decoration_lines,
                        origin.x + left,
                        origin.x + right,
                        top,
                        thickness,
                        color,
                    );
                }
                if decorations & 2 != 0 {
                    let top = decoration_baseline
                        + font
                            .strikeout_position()
                            .unwrap_or(-font_size / 4.0);
                    let thickness = font
                        .strikeout_thickness()
                        .unwrap_or(fallback_thickness);
                    add_decoration(
                        &mut decoration_lines,
                        origin.x + left,
                        origin.x + right,
                        top,
                        thickness,
                        color,
                    );
                }
            }
        }
        for (x1, x2, top, thickness, color) in decoration_lines {
            session.draw_rect_color(
                &uno_gfx::RectF {
                    x: x1,
                    y: top,
                    width: x2 - x1,
                    height: thickness,
                },
                color,
            );
        }

        for (line_index, line) in layout.lines.iter().enumerate() {
            let line_top = layout.line_tops[line_index];
            let alignment_offset = self.alignment_offset_for_line(layout, Some(line_index));
            let visual = &layout.line_visuals[line_index];
            let mut previous_prefix = 0.0f32;
            for (position, &cluster_index) in visual.clusters.iter().enumerate() {
                let cluster = &layout.clusters[cluster_index];
                let cluster_x = previous_prefix + alignment_offset;
                previous_prefix = visual.prefix_widths[position];
                let highlight = highlight_slice_at(&highlight_slices, cluster.start);
                if let Some((background, _)) = highlight {
                    session.draw_rect_color(
                        &cluster_background_rect(
                            origin,
                            cluster_x,
                            cluster.width,
                            line_top,
                            line.line_height,
                        ),
                        background,
                    );
                }
                if cluster.contains_tab || cluster.contains_only_whitespace {
                    // FeatureConfiguration.TextBlock.RenderWhiteSpace defaults to false.
                    continue;
                }
                if layout.text_trimming == TextTrimming::Clip
                    && layout.available.width.is_finite()
                    && cluster_x >= layout.available.width
                {
                    continue;
                }
                let run_foreground = cluster
                    .run_index
                    .and_then(|index| layout.run_breaks.get(index))
                    .map_or(layout.default_foreground, |run| run.foreground);
                let run_foreground = high_contrast.map_or(run_foreground, |(foreground, _)| foreground);
                let color = highlight.map_or(run_foreground, |(_, foreground)| foreground);
                let baseline_y = origin.y + line_top + line.baseline_offset;
                let mut glyphs = Vec::with_capacity(cluster.glyphs.len());
                let mut positions = Vec::with_capacity(cluster.glyphs.len());
                let mut pen_x = origin.x + cluster_x;
                for glyph in &cluster.glyphs {
                    glyphs.push(glyph.glyph_id);
                    positions.push(PointF {
                        x: pen_x + glyph.x_offset,
                        y: glyph.y_offset,
                    });
                    pen_x += glyph.x_advance;
                }
                if !glyphs.is_empty() {
                    session.draw_glyph_run(
                        cluster.font.font(),
                        &glyphs,
                        &positions,
                        baseline_y,
                        color,
                    );
                }
            }
        }
    }

    fn alignment_offset_for_line(&self, layout: &Layout, line_index: Option<usize>) -> f32 {
        let (line_width, line_width_without_trailing_spaces) = match line_index {
            Some(index) => {
                let line = &layout.lines[index];
                (line.width, line.width_without_trailing_spaces)
            }
            None => (0.0, 0.0),
        };
        let total_width = layout.available.width;
        let text_alignment = to_physical_alignment(layout.resolved_alignment, layout.flow_right_to_left);
        if !total_width.is_finite() {
            return 0.0;
        }
        let content_width = total_width.max(0.0);
        let alignment_width = if layout.alignment_includes_trailing_whitespace {
            line_width
        } else {
            line_width_without_trailing_spaces
        };
        let aligned_start = match text_alignment {
            TextAlignment::Center if alignment_width <= content_width => {
                (content_width - alignment_width) / 2.0
            }
            TextAlignment::Right if alignment_width <= content_width => {
                content_width - alignment_width
            }
            TextAlignment::Justify if alignment_width <= content_width && layout.rtl => {
                content_width - alignment_width
            }
            _ => 0.0,
        };
        let visual_trailing_offset = if !layout.alignment_includes_trailing_whitespace && layout.rtl {
            line_width - line_width_without_trailing_spaces
        } else {
            0.0
        };
        let alignment_offset = aligned_start - visual_trailing_offset;
        if layout.rtl {
            alignment_offset.min(total_width - line_width)
        } else {
            alignment_offset.max(0.0)
        }
    }

    fn build_layout(
        &self,
        source: &mut FontSource,
        available: SizeF,
        cache: Option<&mut ShapingCache>,
    ) -> Layout {
        let paragraph = &self.paragraph;
        let flow_right_to_left = paragraph.flow_direction == FlowDirection::RightToLeft;
        let Some(itemized) = itemize_and_shape(self, source, cache) else {
            return Layout::default();
        };

        let Itemized {
            text,
            mut clusters,
            run_breaks,
            default_font,
            all_ascii,
            trivial_ltr,
            rtl,
            para_level,
            bidi_levels,
            alignment_from_text,
        } = itemized;

        let resolved_alignment = match paragraph.text_alignment {
            TextAlignment::DetectFromContent => alignment_from_text,
            alignment => alignment,
        };

        if text.is_empty() {
            let (natural_height, natural_baseline) =
                line_height_and_baseline(paragraph, &default_font, false, true);
            return Layout {
                available,
                clusters,
                lines: Vec::new(),
                line_visuals: Vec::new(),
                line_tops: Vec::new(),
                ending_line_height: Some(natural_height),
                run_breaks,
                text_len: 0,
                terminal_baseline: natural_baseline,
                size: SizeF {
                    width: 0.0,
                    height: natural_height,
                },
                rtl,
                resolved_alignment,
                flow_right_to_left,
                alignment_includes_trailing_whitespace: paragraph
                    .alignment_includes_trailing_whitespace,
                text_trimming: paragraph.text_trimming,
                default_foreground: paragraph.default_foreground,
            };
        }

        let line_opportunity_breaks = line_opportunity_breaks(
            &text,
            paragraph,
            all_ascii,
        );

        let mut lines: Vec<Line> = Vec::new();
        let mut line_width = 0.0f32;
        let mut line_width_without_trailing = 0.0f32;
        let mut current_line_end: Option<usize> = None;
        let mut current_line_cluster_last: Option<usize> = None;
        let mut max_height_font_in_line: Option<FontDetails> = None;
        let mut chunk_width = 0.0f32;
        let mut chunk_trailing_space_width = 0.0f32;
        let mut chunk_only_whitespace = true;
        let mut max_height_font_in_chunk: Option<FontDetails> = None;
        let effective_available_width = available.width;
        let tab_stop_width = if paragraph.default_tab_stop > 0.0 {
            paragraph.default_tab_stop
        } else {
            FALLBACK_TAB_STOP_WIDTH
        };

        let mut current = 0usize;
        let mut break_index = 0usize;
        while break_index < line_opportunity_breaks.len() {
            let break_end = line_opportunity_breaks[break_index];
            let mut repeat = false;
            while current < clusters.len() && clusters[current].end <= break_end {
                let old_chunk_width = chunk_width;
                let old_chunk_trailing = chunk_trailing_space_width;
                let old_chunk_font = max_height_font_in_chunk.clone();

                let mut cluster_width = if clusters[current].contains_tab {
                    let current_x = line_width + chunk_width;
                    ((current_x / tab_stop_width).floor() + 1.0) * tab_stop_width - current_x
                } else {
                    clusters[current].width
                };
                chunk_width += cluster_width;
                if clusters[current].contains_only_whitespace && !clusters[current].contains_tab {
                    chunk_trailing_space_width += cluster_width;
                } else {
                    chunk_trailing_space_width = 0.0;
                }
                chunk_only_whitespace &=
                    clusters[current].contains_only_whitespace && !clusters[current].contains_tab;
                let cluster_font = clusters[current].font.clone();
                if max_height_font_in_chunk
                    .as_ref()
                    .is_none_or(|font| font.line_height() < cluster_font.line_height())
                {
                    max_height_font_in_chunk = Some(cluster_font);
                }

                if paragraph.text_wrapping == TextWrapping::Wrap
                    && (chunk_width - chunk_trailing_space_width) > effective_available_width
                {
                    if let Some(line_end) = current_line_end {
                        let (height, baseline) = line_height_and_baseline(
                            paragraph,
                            max_height_font_in_line.as_ref().expect("line has a font"),
                            lines.is_empty(),
                            false,
                        );
                        let line = make_line(
                            &lines,
                            line_end,
                            current_line_cluster_last.expect("line has a last cluster"),
                            line_width,
                            line_width_without_trailing,
                            height,
                            baseline,
                        );
                        lines.push(line);
                    }

                    let (width, width_without_trailing, font_details, end, cluster_last) =
                        if old_chunk_font.is_none() {
                            let font = max_height_font_in_chunk
                                .clone()
                                .expect("chunk has a font");
                            if clusters[current].contains_tab {
                                clusters[current].width = cluster_width;
                            }
                            (
                                chunk_width,
                                chunk_width - chunk_trailing_space_width,
                                font,
                                clusters[current].end,
                                current,
                            )
                        } else {
                            (
                                old_chunk_width,
                                old_chunk_width - old_chunk_trailing,
                                old_chunk_font.clone().expect("checked above"),
                                clusters[current].start,
                                current - 1,
                            )
                        };
                    let (height, baseline) = line_height_and_baseline(
                        paragraph,
                        &font_details,
                        lines.is_empty(),
                        false,
                    );
                    let line = make_line(
                        &lines,
                        end,
                        cluster_last,
                        width,
                        width_without_trailing,
                        height,
                        baseline,
                    );
                    lines.push(line);

                    line_width = 0.0;
                    line_width_without_trailing = 0.0;
                    current_line_end = None;
                    current_line_cluster_last = None;
                    max_height_font_in_line = None;
                    chunk_width = 0.0;
                    chunk_trailing_space_width = 0.0;
                    chunk_only_whitespace = true;
                    max_height_font_in_chunk = None;

                    if old_chunk_font.is_none() {
                        current += 1;
                        continue;
                    }
                    repeat = true;
                    break;
                }

                if clusters[current].end == break_end || clusters[current].contains_tab {
                    if paragraph.text_wrapping != TextWrapping::NoWrap
                        && let Some(line_end) = current_line_end
                        && (line_width + chunk_width - chunk_trailing_space_width)
                            > effective_available_width
                    {
                        let (height, baseline) = line_height_and_baseline(
                            paragraph,
                            max_height_font_in_line.as_ref().expect("line has a font"),
                            lines.is_empty(),
                            false,
                        );
                        let line = make_line(
                            &lines,
                            line_end,
                            current_line_cluster_last.expect("line has a last cluster"),
                            line_width,
                            line_width_without_trailing,
                            height,
                            baseline,
                        );
                        lines.push(line);
                        line_width = 0.0;
                        line_width_without_trailing = 0.0;
                        max_height_font_in_line = None;
                        if clusters[current].contains_tab {
                            chunk_width -= cluster_width;
                            let current_x = chunk_width;
                            cluster_width = ((current_x / tab_stop_width).floor() + 1.0)
                                * tab_stop_width
                                - current_x;
                            chunk_width += cluster_width;
                        }
                    }

                    current_line_end = Some(clusters[current].end);
                    current_line_cluster_last = Some(current);
                    line_width += chunk_width;
                    if !chunk_only_whitespace {
                        line_width_without_trailing = line_width - chunk_trailing_space_width;
                    }
                    if max_height_font_in_line.as_ref().is_none_or(|font| {
                        font.line_height()
                            < max_height_font_in_chunk
                                .as_ref()
                                .expect("chunk has a font")
                                .line_height()
                    }) {
                        max_height_font_in_line = max_height_font_in_chunk.clone();
                    }
                    chunk_width = 0.0;
                    chunk_trailing_space_width = 0.0;
                    chunk_only_whitespace = true;
                    max_height_font_in_chunk = None;

                    if clusters[current].contains_tab {
                        clusters[current].width = cluster_width;
                    }

                    if is_hard_line_break_at(&text, clusters[current].end) {
                        let (height, baseline) = line_height_and_baseline(
                            paragraph,
                            max_height_font_in_line.as_ref().expect("line has a font"),
                            lines.is_empty(),
                            false,
                        );
                        let line = make_line(
                            &lines,
                            current_line_end.expect("line ends here"),
                            current_line_cluster_last.expect("line has a last cluster"),
                            line_width,
                            line_width_without_trailing,
                            height,
                            baseline,
                        );
                        lines.push(line);
                        line_width = 0.0;
                        line_width_without_trailing = 0.0;
                        max_height_font_in_line = None;
                        current_line_end = None;
                        current_line_cluster_last = None;
                    }

                    if clusters[current].end == text.len()
                        && let Some(line_end) = current_line_end
                    {
                        let font = max_height_font_in_line
                            .clone()
                            .unwrap_or_else(|| default_font.clone());
                        let (height, baseline) =
                            line_height_and_baseline(paragraph, &font, lines.is_empty(), true);
                        let line = make_line(
                            &lines,
                            line_end,
                            current_line_cluster_last.expect("line has a last cluster"),
                            line_width,
                            line_width_without_trailing,
                            height,
                            baseline,
                        );
                        lines.push(line);
                    }
                }

                current += 1;
            }
            if !repeat {
                break_index += 1;
            }
        }

        apply_justification(
            &mut lines,
            &mut clusters,
            &text,
            available.width,
            resolved_alignment,
        );

        let text_ends_in_line_break = is_hard_line_break_at(&text, text.len());
        let (terminal_natural_height, terminal_natural_baseline) =
            line_height_and_baseline(paragraph, &default_font, false, true);
        let terminal_block_height = terminal_natural_height;
        let mut total_height = 0.0f32;
        let mut next_trim_lookup_start = 0usize;
        let mut ended_early = false;
        let mut line_index = 0usize;
        while line_index < lines.len() {
            let mut line = lines[line_index].clone();
            total_height += line.line_height;
            let next_line_height = if line_index < lines.len() - 1 {
                lines[line_index + 1].line_height
            } else if text_ends_in_line_break {
                terminal_block_height
            } else {
                0.0
            };
            let actual_line_count = lines.len() + usize::from(text_ends_in_line_break);
            let max_lines = paragraph.max_lines.max(0) as usize;
            let is_early_last_line = (max_lines > 0
                && max_lines < actual_line_count
                && line_index == max_lines - 1)
                || (line_index < actual_line_count - 1
                    && next_line_height + total_height > available.height);
            let trim_available_width = available.width;
            let mut current_line_width = line.width;
            let mut last_cluster_included = line.cluster_last;

            if matches!(
                paragraph.text_trimming,
                TextTrimming::CharacterEllipsis | TextTrimming::WordEllipsis
            ) && (is_early_last_line || line.width_without_trailing_spaces > trim_available_width)
            {
                let possible_trim_points = if paragraph.text_trimming == TextTrimming::WordEllipsis
                {
                    let (points, next) = enumerate_word_trimming_breaks(
                        &line,
                        &clusters,
                        &line_opportunity_breaks,
                        next_trim_lookup_start,
                    );
                    next_trim_lookup_start = next;
                    points
                } else {
                    enumerate_character_trimming_breaks(&line)
                };

                let mut point_index = 0usize;
                let mut has_more = point_index < possible_trim_points.len();
                while has_more {
                    let mut trim_point = possible_trim_points[point_index];
                    point_index += 1;
                    has_more = point_index < possible_trim_points.len();

                    while clusters[trim_point].contains_only_whitespace
                        && !clusters[trim_point].contains_tab
                        && clusters[trim_point].start > line.start
                    {
                        if trim_point == line.cluster_first {
                            break;
                        }
                        trim_point -= 1;
                        if has_more && possible_trim_points[point_index] == trim_point {
                            point_index += 1;
                            has_more = point_index < possible_trim_points.len();
                        }
                    }

                    while last_cluster_included != trim_point {
                        current_line_width -= clusters[last_cluster_included].width;
                        last_cluster_included -= 1;
                    }

                    let mut trim_font = clusters[trim_point].font.clone();
                    if !trim_font.font().contains_glyph(HORIZONTAL_ELLIPSIS as u32)
                        && let Some(fallback) = fallback_font(
                            source,
                            HORIZONTAL_ELLIPSIS as u32,
                            trim_font.font_size(),
                            FontWeight::NORMAL,
                            FontStretch::Normal,
                            FontStyle::Normal,
                        )
                    {
                        trim_font = fallback;
                    }
                    let ellipsis_run = shape(
                        trim_font.face(),
                        &[HORIZONTAL_ELLIPSIS],
                        &ShapeRequest::new(0..1, trim_font.font_size()),
                    );
                    let ellipsis_width: f32 = ellipsis_run.advances.iter().sum();
                    let fits = current_line_width + ellipsis_width <= trim_available_width;
                    if !has_more || fits {
                        let ellipsis_glyphs: Vec<Glyph> = ellipsis_run
                            .glyphs
                            .iter()
                            .enumerate()
                            .map(|(index, &glyph_id)| Glyph {
                                glyph_id,
                                x_advance: ellipsis_run.advances[index],
                                x_offset: ellipsis_run.offsets[index][0],
                                y_offset: ellipsis_run.offsets[index][1],
                            })
                            .collect();
                        let ellipsis_start = clusters[trim_point].end;
                        let ellipsis_end = if is_early_last_line {
                            text.len()
                        } else {
                            line.end
                        };
                        let ellipsis_index = clusters.len();
                        clusters.push(Cluster {
                            start: ellipsis_start,
                            end: ellipsis_end,
                            glyphs: ellipsis_glyphs,
                            font: trim_font,
                            width: ellipsis_width,
                            run_index: None,
                            contains_only_whitespace: false,
                            contains_tab: false,
                            rtl,
                        });
                        line.cluster_last = trim_point;
                        line.ellipsis = Some(ellipsis_index);
                        line.width_without_trailing_spaces = current_line_width + ellipsis_width;
                        line.width = current_line_width + ellipsis_width;
                        line.has_ellipsis = true;
                        line.end = ellipsis_end;
                        lines[line_index] = line.clone();
                        break;
                    }
                }
            }

            if is_early_last_line {
                lines.truncate(line_index + 1);
                ended_early = true;
                break;
            }
            line_index += 1;
        }

        let has_ending_paragraph_line = !ended_early
            && text_ends_in_line_break
            && lines
                .last()
                .is_some_and(|line| line.end == text.len());

        let mut max_line_width = 0.0f32;
        for line in &lines {
            let measured = if paragraph.include_trailing_whitespace_in_measurement {
                line.width
            } else {
                line.width_without_trailing_spaces
            };
            max_line_width = max_line_width.max(measured);
        }

        // Per-line bidi reordering and the prefix-width table (UnicodeText.cs:862-975).
        let mut line_visuals: Vec<LineVisual> = Vec::with_capacity(lines.len());
        if trivial_ltr {
            for line in &lines {
                let mut indices: Vec<usize> =
                    (line.cluster_first..=line.cluster_last).collect();
                if let Some(ellipsis) = line.ellipsis {
                    indices.push(ellipsis);
                }
                let mut prefix = 0.0f32;
                let mut prefix_widths = Vec::with_capacity(indices.len());
                for &index in &indices {
                    clusters[index].rtl = false;
                    prefix += clusters[index].width;
                    prefix_widths.push(prefix);
                }
                line_visuals.push(LineVisual {
                    clusters: indices,
                    prefix_widths,
                });
            }
        } else {
            for line in &lines {
                let line_rtl = rtl;
                let limit = if line.has_ellipsis {
                    line.ellipsis
                        .map_or(line.end, |ellipsis| clusters[ellipsis].start)
                } else {
                    line.end
                };
                let mut levels: Vec<u8> = bidi_levels
                    .get(line.start..limit.min(bidi_levels.len()))
                    .map(|slice| slice.to_vec())
                    .unwrap_or_default();
                // Rule L1: trailing whitespace resets to the paragraph level on each line.
                let mut trim = levels.len();
                while trim > 0 && is_whitespace_unit(text[line.start + trim - 1]) {
                    levels[trim - 1] = para_level;
                    trim -= 1;
                }
                let order = visual_order(&levels);
                let mut logical_to_visual = vec![0usize; levels.len()];
                for (visual_index, &logical_index) in order.iter().enumerate() {
                    if logical_index < logical_to_visual.len() {
                        logical_to_visual[logical_index] = visual_index;
                    }
                }
                let mut indices: Vec<usize> =
                    (line.cluster_first..=line.cluster_last).collect();
                for &index in &indices {
                    let offset = clusters[index].start - line.start;
                    let level = levels.get(offset).copied().unwrap_or(para_level);
                    clusters[index].rtl = level % 2 == 1;
                }
                indices.sort_by_key(|&index| {
                    logical_to_visual
                        .get(clusters[index].start - line.start)
                        .copied()
                        .unwrap_or(usize::MAX)
                });
                if let Some(ellipsis) = line.ellipsis {
                    clusters[ellipsis].rtl = line_rtl;
                    if line_rtl {
                        indices.insert(0, ellipsis);
                    } else {
                        indices.push(ellipsis);
                    }
                }
                let mut prefix = 0.0f32;
                let mut prefix_widths = Vec::with_capacity(indices.len());
                for &index in &indices {
                    prefix += clusters[index].width;
                    prefix_widths.push(prefix);
                }
                line_visuals.push(LineVisual {
                    clusters: indices,
                    prefix_widths,
                });
            }
        }

        let mut line_tops = Vec::with_capacity(lines.len());
        let mut prefix_summed_height = 0.0f32;
        for line in &lines {
            line_tops.push(prefix_summed_height);
            prefix_summed_height += line.line_height;
        }
        let mut final_height = if lines.is_empty() {
            0.0
        } else {
            prefix_summed_height
        };
        if has_ending_paragraph_line {
            final_height += terminal_natural_height;
        }

        Layout {
            available,
            clusters,
            lines,
            line_visuals,
            line_tops,
            ending_line_height: has_ending_paragraph_line.then_some(terminal_natural_height),
            run_breaks,
            text_len: text.len(),
            terminal_baseline: terminal_natural_baseline,
            size: SizeF {
                width: max_line_width,
                height: final_height,
            },
            rtl,
            resolved_alignment,
            flow_right_to_left,
            alignment_includes_trailing_whitespace: paragraph.alignment_includes_trailing_whitespace,
            text_trimming: paragraph.text_trimming,
            default_foreground: paragraph.default_foreground,
        }
    }
}

/// A highlighted slice: `(start, end, Some((background, foreground)))`, or `None` unmarked.
type HighlightSlice = (usize, usize, Option<(Color, Color)>);

/// `RangeSlicer.Mark`: overlays each highlight on the `[0, text_len)` segmentation; later
/// entries replace earlier ones on overlap. Segments are `(start, end, value)`.
fn build_highlight_slices(text_len: usize, highlights: &[TextHighlight]) -> Vec<HighlightSlice> {
    let mut segments: Vec<HighlightSlice> = vec![(0, text_len, None)];
    for highlight in highlights {
        let start = highlight.start.min(text_len);
        let end = highlight.end.min(text_len);
        if start >= end {
            continue;
        }
        let value = Some((highlight.background, highlight.foreground));
        let mut next = Vec::with_capacity(segments.len() + 2);
        let mut inserted = false;
        for &(segment_start, segment_end, segment_value) in &segments {
            if segment_end <= start {
                next.push((segment_start, segment_end, segment_value));
                continue;
            }
            if segment_start >= end {
                if !inserted {
                    next.push((start, end, value));
                    inserted = true;
                }
                next.push((segment_start, segment_end, segment_value));
                continue;
            }
            if segment_start < start {
                next.push((segment_start, start, segment_value));
            }
            if !inserted {
                next.push((start, end, value));
                inserted = true;
            }
            if segment_end > end {
                next.push((end, segment_end, segment_value));
            }
        }
        if !inserted {
            next.push((start, end, value));
        }
        segments = next;
    }
    segments
}

/// A cluster's background rect: Uno floors every edge and +1s the trailing edges so adjacent
/// background rects overlap by 1 px (no antialiased-edge seams).
fn cluster_background_rect(
    origin: PointF,
    cluster_x: f32,
    width: f32,
    line_top: f32,
    line_height: f32,
) -> uno_gfx::RectF {
    let left = (origin.x + cluster_x).floor();
    let right = (origin.x + cluster_x + width).floor() + 1.0;
    let top = (origin.y + line_top).floor();
    let bottom = (origin.y + line_top + line_height).floor() + 1.0;
    uno_gfx::RectF {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

/// `UnicodeText.CanMergeHighContrastBackplates`.
fn can_merge_backplates(current: &uno_gfx::RectF, next: &uno_gfx::RectF) -> bool {
    (current.y - next.y).abs() <= 1.0
        && ((current.y + current.height) - (next.y + next.height)).abs() <= 1.0
        && next.x <= current.x + current.width + 1.0
        && next.x + next.width >= current.x - 1.0
}

/// `UnicodeText.FlushHighContrastBackplate`.
fn flush_backplate(session: &mut dyn DrawingSession, pending: &mut Option<uno_gfx::RectF>, color: Color) {
    if let Some(backplate) = pending.take() {
        session.draw_rect_color(&backplate, color);
    }
}

fn highlight_slice_at(slices: &[HighlightSlice], offset: usize) -> Option<(Color, Color)> {
    slices
        .iter()
        .find(|(start, end, _)| *start <= offset && offset < *end)
        .and_then(|(_, _, value)| *value)
}

fn make_line(
    lines: &[Line],
    end: usize,
    cluster_last: usize,
    width: f32,
    width_without_trailing_spaces: f32,
    line_height: f32,
    baseline_offset: f32,
) -> Line {
    let start = lines.last().map_or(0, |line| line.end);
    let cluster_first = lines.last().map_or(0, |line| line.cluster_last + 1);
    Line {
        start,
        end,
        cluster_first,
        cluster_last,
        ellipsis: None,
        width,
        width_without_trailing_spaces,
        line_height,
        baseline_offset,
        has_ellipsis: false,
    }
}

fn line_opportunity_breaks(
    text: &[u16],
    paragraph: &TextParagraphProperties,
    all_ascii: bool,
) -> Vec<usize> {
    // NoWrap ASCII text without mandatory breaks never consults intermediate line-break
    // opportunities (UnicodeText.ShapedText.GetLineOpportunityBreaks).
    if all_ascii
        && paragraph.text_wrapping == TextWrapping::NoWrap
        && paragraph.text_trimming != TextTrimming::WordEllipsis
        && is_ascii_without_line_breaks(text)
    {
        return vec![text.len()];
    }
    // Uno's AppendBoundaries skips ICU's first boundary (0) and keeps the rest.
    let mut breaks = line_breaks(text);
    if breaks.first() == Some(&0) {
        breaks.remove(0);
    }
    breaks
}

fn is_ascii_without_line_breaks(text: &[u16]) -> bool {
    text.iter().all(|&unit| {
        let c = unit as u32;
        let printable = (0x20..0x7F).contains(&c);
        printable || unit == b'\t' as u16
    })
}

fn enumerate_character_trimming_breaks(line: &Line) -> Vec<usize> {
    if line.cluster_last <= line.cluster_first {
        return Vec::new();
    }
    (line.cluster_first + 1..=line.cluster_last).rev().collect()
}

fn enumerate_word_trimming_breaks(
    line: &Line,
    clusters: &[Cluster],
    opportunities: &[usize],
    mut lookup_start: usize,
) -> (Vec<usize>, usize) {
    let mut stack = Vec::new();
    let mut current_cluster = line.cluster_first;
    while lookup_start < opportunities.len() && opportunities[lookup_start] <= line.end {
        let opportunity = opportunities[lookup_start];
        while current_cluster <= line.cluster_last
            && clusters[current_cluster].end < opportunity
        {
            current_cluster += 1;
        }
        if current_cluster <= line.cluster_last && clusters[current_cluster].end == opportunity {
            stack.push(current_cluster);
        }
        lookup_start += 1;
    }
    stack.reverse();
    (stack, lookup_start)
}

fn apply_justification(
    lines: &mut [Line],
    clusters: &mut [Cluster],
    text: &[u16],
    total_width: f32,
    default_alignment: TextAlignment,
) {
    if !total_width.is_finite() {
        return;
    }
    for line_index in 0..lines.len() {
        let line = &lines[line_index];
        if default_alignment != TextAlignment::Justify
            || line_index == lines.len() - 1
            || is_hard_line_break_at(text, line.end)
        {
            continue;
        }
        let content_width = total_width.max(0.0);
        let extra_width = content_width - line.width_without_trailing_spaces;
        if extra_width <= 0.0 {
            continue;
        }
        let non_trailing_end = line.end - trailing_whitespace_length(text, line.start, line.end);
        let mut stretchable_characters = 0usize;
        for cluster in &clusters[line.cluster_first..=line.cluster_last] {
            if cluster.end <= line.end
                && cluster.contains_only_whitespace
                && !cluster.contains_tab
                && cluster.end <= non_trailing_end
            {
                stretchable_characters += cluster.end - cluster.start;
            }
        }
        if stretchable_characters == 0 {
            continue;
        }
        for cluster in &mut clusters[line.cluster_first..=line.cluster_last] {
            if cluster.contains_only_whitespace
                && !cluster.contains_tab
                && cluster.end <= non_trailing_end
            {
                let share = extra_width * ((cluster.end - cluster.start) as f32)
                    / (stretchable_characters as f32);
                cluster.width += share;
            }
        }
        let line = &mut lines[line_index];
        line.width += extra_width;
        line.width_without_trailing_spaces = content_width;
    }
}

fn trailing_whitespace_length(text: &[u16], line_start: usize, line_end: usize) -> usize {
    let mut position = line_end;
    while position > line_start
        && is_whitespace_unit(text[position - 1])
        && !is_hard_line_break_at(text, position)
    {
        position -= 1;
    }
    line_end - position
}

fn to_physical_alignment(alignment: TextAlignment, flow_right_to_left: bool) -> TextAlignment {
    if !flow_right_to_left {
        return alignment;
    }
    match alignment {
        TextAlignment::Left => TextAlignment::Right,
        TextAlignment::Right => TextAlignment::Left,
        other => other,
    }
}

/// `TextUnitNavigation.GetHardLineBreakLengthEndingAt`.
fn hard_line_break_length_ending_at(text: &[u16], end: usize) -> usize {
    if end == 0 || end > text.len() {
        return 0;
    }
    if end >= 2 && text[end - 2] == 0x0D && text[end - 1] == 0x0A {
        return 2;
    }
    let value = text[end - 1];
    if value == 0x0D && end < text.len() && text[end] == 0x0A {
        return 0;
    }
    if matches!(value, 0x0A | 0x0B | 0x0C | 0x0D | 0x0085 | 0x2028 | 0x2029) {
        1
    } else {
        0
    }
}

fn is_hard_line_break_at(text: &[u16], index_after_break: usize) -> bool {
    hard_line_break_length_ending_at(text, index_after_break) != 0
}

fn is_whitespace_unit(unit: u16) -> bool {
    char::from_u32(unit as u32).is_some_and(char::is_whitespace)
}

/// `UnicodeText.GetLineHeightAndBaselineOffset`.
fn line_height_and_baseline(
    paragraph: &TextParagraphProperties,
    font_details: &FontDetails,
    is_first_line: bool,
    is_last_line: bool,
) -> (f32, f32) {
    let (font_baseline, font_line_spacing) = font_details
        .get_text_line_bounds_metrics(paragraph.text_line_bounds);
    let font_descent = font_line_spacing - font_baseline;
    let line_height = paragraph.line_height;

    if paragraph.line_stacking_strategy == LineStackingStrategy::MaxHeight || line_height <= 0.0 {
        (line_height.max(font_line_spacing), font_baseline)
    } else if paragraph.line_stacking_strategy == LineStackingStrategy::BaselineToBaseline {
        if is_first_line {
            (font_line_spacing.min(font_baseline.max(line_height)), font_baseline)
        } else if is_last_line {
            (line_height + font_descent, line_height)
        } else {
            (line_height, line_height)
        }
    } else {
        // BlockLineHeight (and the default arm of Uno's switch).
        (line_height, line_height - font_descent)
    }
}

/// `UnicodeText.AddDecoration`: merges a decoration rect with an adjacent one (same top,
/// thickness and color, within `joinTolerance`).
fn add_decoration(
    decorations: &mut Vec<(f32, f32, f32, f32, Color)>,
    x1: f32,
    x2: f32,
    top: f32,
    thickness: f32,
    color: Color,
) {
    const JOIN_TOLERANCE: f32 = 0.01;
    let len = decorations.len();
    for offset in 0..2 {
        if offset >= len {
            break;
        }
        let index = len - 1 - offset;
        let previous = decorations[index];
        if previous.2 != top || previous.3 != thickness || previous.4 != color {
            continue;
        }
        if (previous.1 - x1).abs() <= JOIN_TOLERANCE {
            decorations[index].1 = previous.1.max(x2);
            return;
        }
        if (x2 - previous.0).abs() <= JOIN_TOLERANCE {
            decorations[index].0 = x1.min(previous.0);
            return;
        }
    }
    decorations.push((x1, x2, top, thickness, color));
}

/// `TextScaleHelper.GetScaledFontSize` / `TextFormatting.GetScaledFontSize`.
pub fn scale_font_size(input_font_size: f32, font_scale: f32, is_text_scale_factor_enabled: bool) -> f32 {
    if !is_text_scale_factor_enabled || input_font_size <= 0.0 {
        return input_font_size;
    }
    if font_scale <= 1.0 {
        return input_font_size;
    }
    let capped = f64::from(input_font_size).max(1.0);
    let scaled = capped
        + ((-std::f64::consts::E * capped.ln() + 18.0).max(0.0))
            * (f64::from(font_scale) - 1.0);
    scaled as f32
}

/// `UnicodeText.GetFallbackFont`: the symbols font wins codepoints it covers, then per-codepoint
/// fallback through `FontDetailsCache.GetFontForCodepoint`.
fn fallback_font(
    source: &mut FontSource,
    codepoint: u32,
    font_size: f32,
    weight: FontWeight,
    stretch: FontStretch,
    style: FontStyle,
) -> Option<FontDetails> {
    if let Some(symbols) = get_font(source, Some(SYMBOLS_FONT), font_size, weight, stretch, style)
        && symbols.font().contains_glyph(codepoint)
    {
        return Some(symbols);
    }
    get_font_for_codepoint(source, codepoint, font_size, weight, stretch, style)
}

/// `UnicodeText.ReadCodepoint`: a lone surrogate reads as U+FFFD.
fn read_codepoint(text: &[u16], index: usize) -> (u32, usize) {
    let unit = text[index];
    if (0xD800..=0xDBFF).contains(&unit)
        && index + 1 < text.len()
        && (0xDC00..=0xDFFF).contains(&text[index + 1])
    {
        let high = u32::from(unit) - 0xD800;
        let low = u32::from(text[index + 1]) - 0xDC00;
        (0x10000 + ((high << 10) | low), 2)
    } else if (0xD800..=0xDFFF).contains(&unit) {
        (0xFFFD, 1)
    } else {
        (u32::from(unit), 1)
    }
}

fn is_combining_mark(text: &[u16], index: usize) -> bool {
    if index >= text.len() {
        return false;
    }
    let (codepoint, _) = read_codepoint(text, index);
    let Some(ch) = char::from_u32(codepoint) else {
        return false;
    };
    let category = CodePointMapData::<GeneralCategory>::new().get(ch);
    matches!(
        category,
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

fn effective_character_spacing(
    character_spacing: f32,
    advance: f32,
    contains_tab: bool,
    text: &[u16],
    start: usize,
) -> f32 {
    if character_spacing == 0.0
        || contains_tab
        || advance <= 0.0
        || is_combining_mark(text, start)
    {
        0.0
    } else {
        character_spacing.max(-advance)
    }
}

fn same_font(left: &FontDetails, right: &FontDetails) -> bool {
    std::ptr::addr_eq(left.font(), right.font()) && left.font_size() == right.font_size()
}

fn font_identity(font: &FontDetails) -> usize {
    let handle = font.font_handle();
    Arc::as_ptr(&handle) as *const () as usize
}

struct Itemized {
    text: Vec<u16>,
    clusters: Vec<Cluster>,
    run_breaks: Vec<RunBreak>,
    default_font: FontDetails,
    all_ascii: bool,
    trivial_ltr: bool,
    rtl: bool,
    para_level: u8,
    bidi_levels: Vec<u8>,
    alignment_from_text: TextAlignment,
}

/// Port of `UnicodeText.ShapedText.Create`: itemize by script, font fallback and bidi, then shape
/// every run through `cache` (when supplied).
fn itemize_and_shape(
    unicode_text: &UnicodeText,
    source: &mut FontSource,
    mut cache: Option<&mut ShapingCache>,
) -> Option<Itemized> {
    let paragraph = &unicode_text.paragraph;
    let mut text: Vec<u16> = Vec::new();
    let mut run_breaks: Vec<RunBreak> = Vec::new();
    let mut script_breaks: Vec<usize> = Vec::new();
    let mut font_breaks: Vec<(usize, FontDetails)> = Vec::new();
    let mut all_ascii = true;
    let mut all_runs_ltr = true;
    let scripts = CodePointMapData::<IcuScript>::new();

    let mut default_font: Option<FontDetails> = None;
    let mut initial_levels: Vec<u8> = Vec::new();

    for (run_text, run, run_direction) in &unicode_text.runs {
        let scaled_size = scale_font_size(
            run.font_size,
            paragraph.text_scale_factor,
            run.is_text_scale_factor_enabled,
        );
        let base_font = get_font(
            source,
            run.font_family.as_deref(),
            scaled_size,
            run.font_weight,
            run.font_stretch,
            run.font_style,
        )?;
        if default_font.is_none() {
            default_font = Some(base_font.clone());
        }
        all_runs_ltr &= *run_direction == FlowDirection::LeftToRight;
        if run_text.is_empty() {
            continue;
        }
        let inline_start = text.len();
        let inline_end = inline_start + run_text.len();
        text.extend_from_slice(run_text);
        // Uno `ParagraphBiDi.Create` (`UnicodeText.ShapedText.cs:610-620`): the run direction
        // presets the run's embedding level relative to the element's flow direction.
        let initial_level = match paragraph.flow_direction {
            FlowDirection::LeftToRight => match run_direction {
                FlowDirection::LeftToRight => 0,
                FlowDirection::RightToLeft => 1,
            },
            FlowDirection::RightToLeft => match run_direction {
                FlowDirection::RightToLeft => 1,
                FlowDirection::LeftToRight => 2,
            },
        };
        initial_levels.extend(std::iter::repeat_n(initial_level, run_text.len()));

        let mut current_font = base_font.clone();
        let mut current_script = IcuScript::Common;
        let mut first_codepoint = true;
        let mut index = 0usize;
        while index < run_text.len() {
            let (codepoint, length) = read_codepoint(run_text, index);
            let new_script = if codepoint < 0x80 {
                if (codepoint as u8 as char).is_ascii_alphabetic() {
                    IcuScript::Latin
                } else {
                    IcuScript::Common
                }
            } else {
                all_ascii = false;
                char::from_u32(codepoint).map_or(IcuScript::Unknown, |ch| scripts.get(ch))
            };

            if new_script != current_script {
                current_script = new_script;
                if !first_codepoint {
                    script_breaks.push(inline_start + index);
                }
            }
            first_codepoint = false;

            let new_font = if !base_font.font().contains_glyph(codepoint) {
                if matches!(new_script, IcuScript::Common | IcuScript::Inherited)
                    && !same_font(&current_font, &base_font)
                    && current_font.font().contains_glyph(codepoint)
                {
                    current_font.clone()
                } else {
                    fallback_font(
                        source,
                        codepoint,
                        scaled_size,
                        run.font_weight,
                        run.font_stretch,
                        run.font_style,
                    )
                    .unwrap_or_else(|| base_font.clone())
                }
            } else {
                base_font.clone()
            };
            if !same_font(&new_font, &current_font) {
                if index != 0 {
                    font_breaks.push((inline_start + index, current_font.clone()));
                }
                current_font = new_font;
            }
            index += length;
        }

        script_breaks.push(inline_end);
        font_breaks.push((inline_end, current_font));
        run_breaks.push(RunBreak {
            end: inline_end,
            foreground: run.foreground,
            character_spacing: run.font_size * run.character_spacing / CHARACTER_SPACING_SCALE,
            features: run.features.clone(),
            language: run.language.clone(),
            decorations: run.text_decorations,
        });
    }

    let default_font = default_font?;
    let mut clusters: Vec<Cluster> = Vec::new();
    let trivial_ltr = all_ascii
        && all_runs_ltr
        && paragraph.flow_direction == FlowDirection::LeftToRight;
    let mut rtl = paragraph.flow_direction == FlowDirection::RightToLeft;
    let mut para_level = if rtl { 1 } else { 0 };
    let mut bidi_levels: Vec<u8> = Vec::new();
    let mut bidi_breaks: Vec<(usize, FlowDirection)> = Vec::new();

    if text.is_empty() {
        return Some(Itemized {
            text,
            clusters,
            run_breaks,
            default_font,
            all_ascii,
            trivial_ltr,
            rtl,
            para_level,
            bidi_levels,
            alignment_from_text: match paragraph.text_alignment {
                TextAlignment::DetectFromContent => TextAlignment::Left,
                alignment => alignment,
            },
        });
    }

    let alignment_from_text;
    if trivial_ltr {
        bidi_breaks.push((text.len(), FlowDirection::LeftToRight));
        alignment_from_text = TextAlignment::Left;
    } else {
        // Uno hands ICU the run directions as explicit embedding levels and opens the paragraph
        // with `UBIDI_DEFAULT_LTR`/`_RTL` (`ParagraphBiDi.Create`, UnicodeText.ShapedText.cs:598-621):
        // the paragraph level comes from P2-P3 (the flow direction only defaults it) and the
        // preset levels resolve through the implicit rules.
        let bidi = bidi_paragraph_with_initial_levels(
            &text,
            &initial_levels,
            paragraph.flow_direction,
        );
        rtl = bidi.para_level % 2 == 1;
        para_level = bidi.para_level;
        bidi_levels = bidi.levels;
        // Uno builds its shaping bidi breaks from `ubidi_getVisualRun`, which reports runs in
        // visual order (UnicodeText.ShapedText.cs:363-367); the shaping-run walker consumes that
        // list as-is, so keep the visual order exactly.
        bidi_breaks = bidi
            .runs
            .iter()
            .map(|run| {
                (
                    run.logical_start + run.length,
                    if run.level % 2 == 1 {
                        FlowDirection::RightToLeft
                    } else {
                        FlowDirection::LeftToRight
                    },
                )
            })
            .collect();
        if let Some(run) = bidi.runs.iter().find(|run| run.logical_start == 0) {
            let run_rtl = run.level % 2 == 1;
            let flow_rtl = paragraph.flow_direction == FlowDirection::RightToLeft;
            alignment_from_text = if run_rtl != flow_rtl {
                TextAlignment::Right
            } else {
                TextAlignment::Left
            };
        } else {
            let flow_rtl = paragraph.flow_direction == FlowDirection::RightToLeft;
            alignment_from_text = if rtl != flow_rtl {
                TextAlignment::Right
            } else {
                TextAlignment::Left
            };
        }
    }

    // ShapingRunEnumerator: walk the intersection of run, script, bidi and font breaks.
    let mut run_break_index = 0usize;
    let mut script_break_index = 0usize;
    let mut bidi_break_index = 0usize;
    let mut font_break_index = 0usize;
    let mut start = 0usize;
    let mut pending_glyphs: Vec<Glyph> = Vec::new();
    // C-CR-01: never index past the bidi breaks; fall back to a terminal break (deviation 03-24).
    let bidi_fallback = (
        text.len(),
        bidi_breaks
            .last()
            .map_or(FlowDirection::LeftToRight, |&(_, direction)| direction),
    );
    while run_break_index < run_breaks.len() {
        let run_index = run_break_index;
        let next_run_break = run_breaks[run_index].end;
        let next_script_break = script_breaks[script_break_index];
        debug_assert!(
            bidi_break_index < bidi_breaks.len(),
            "bidi breaks exhausted before the text end"
        );
        let (next_bidi_break, direction) = bidi_breaks
            .get(bidi_break_index)
            .copied()
            .unwrap_or(bidi_fallback);
        let next_font_break = font_breaks[font_break_index].0;
        let next_break = next_run_break
            .min(next_script_break)
            .min(next_bidi_break)
            .min(next_font_break);
        let font_details = font_breaks[font_break_index].1.clone();

        if next_break == next_run_break {
            run_break_index += 1;
        }
        if next_break == next_script_break {
            script_break_index += 1;
        }
        if next_break == next_bidi_break {
            bidi_break_index += 1;
        }
        if next_break == next_font_break {
            font_break_index += 1;
        }
        if next_break <= start {
            continue;
        }

        let text_direction = match direction {
            FlowDirection::RightToLeft => TextDirection::RightToLeft,
            FlowDirection::LeftToRight => TextDirection::LeftToRight,
        };
        let run = &run_breaks[run_index];
        let request = ShapeRequest {
            range: start..next_break,
            direction: text_direction,
            script: None,
            language: run.language.as_deref(),
            features: &run.features,
            font_size: font_details.font_size(),
        };
        let shaped = if let Some(cache) = cache.as_deref_mut() {
            cache.shape_or_get(
                font_details.face(),
                &text,
                &request,
                font_identity(&font_details),
            )
        } else {
            shape(font_details.face(), &text, &request)
        };
        let run_start = start;
        let run_end = next_break;
        start = next_break;

        let count = shaped.glyphs.len();
        if count == 0 {
            pending_glyphs.push(Glyph {
                glyph_id: 0,
                x_advance: 0.0,
                x_offset: 0.0,
                y_offset: 0.0,
            });
        } else {
            let mut cluster_glyphs: Vec<Glyph> = std::mem::take(&mut pending_glyphs);
            let close_cluster = |clusters: &mut Vec<Cluster>, end: usize, glyphs: Vec<Glyph>| {
                let start = clusters.last().map_or(0, |cluster| cluster.end);
                let cluster = make_cluster(
                    &text,
                    start,
                    end,
                    glyphs,
                    &font_details,
                    run_index,
                    run.character_spacing,
                );
                clusters.push(cluster);
            };
            if text_direction == TextDirection::LeftToRight {
                for index in 0..count {
                    if index > 0 && shaped.clusters[index] != shaped.clusters[index - 1] {
                        let end = run_start + shaped.clusters[index] as usize;
                        close_cluster(&mut clusters, end, std::mem::take(&mut cluster_glyphs));
                    }
                    cluster_glyphs.push(Glyph {
                        glyph_id: shaped.glyphs[index],
                        x_advance: shaped.advances[index],
                        x_offset: shaped.offsets[index][0],
                        y_offset: shaped.offsets[index][1],
                    });
                }
            } else {
                for index in (0..count).rev() {
                    if index < count - 1 && shaped.clusters[index] != shaped.clusters[index + 1] {
                        let end = run_start + shaped.clusters[index] as usize;
                        close_cluster(&mut clusters, end, std::mem::take(&mut cluster_glyphs));
                    }
                    cluster_glyphs.push(Glyph {
                        glyph_id: shaped.glyphs[index],
                        x_advance: shaped.advances[index],
                        x_offset: shaped.offsets[index][0],
                        y_offset: shaped.offsets[index][1],
                    });
                }
            }
            close_cluster(&mut clusters, run_end, cluster_glyphs);
        }
    }

    Some(Itemized {
        text,
        clusters,
        run_breaks,
        default_font,
        all_ascii,
        trivial_ltr,
        rtl,
        para_level,
        bidi_levels,
        alignment_from_text,
    })
}

fn make_cluster(
    text: &[u16],
    start: usize,
    end: usize,
    glyphs: Vec<Glyph>,
    font: &FontDetails,
    run_index: usize,
    character_spacing: f32,
) -> Cluster {
    let mut contains_tab = false;
    let mut contains_only_whitespace = true;
    for &unit in &text[start..end.min(text.len())] {
        if unit == b'\t' as u16 {
            contains_tab = true;
        }
        if !is_whitespace_unit(unit) {
            contains_only_whitespace = false;
        }
    }
    let advance: f32 = glyphs.iter().map(|glyph| glyph.x_advance).sum();
    let spacing =
        effective_character_spacing(character_spacing, advance, contains_tab, text, start);
    Cluster {
        start,
        end,
        glyphs,
        font: font.clone(),
        width: advance + spacing,
        run_index: Some(run_index),
        contains_only_whitespace,
        contains_tab,
        rtl: false,
    }
}


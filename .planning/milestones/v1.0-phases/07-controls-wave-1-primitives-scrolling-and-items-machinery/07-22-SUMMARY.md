---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 22
subsystem: automation
tags: [automation-peer, uia, text-pattern, textblock, a11y, uno-element, uno-text]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-15 TextProviderFns, PatternProviders, AutomationPeer::get_pattern and the uia_pattern_provider::text dispatch
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-24 TextBlock rewrite (inline flattening, UnicodeText layout, FlowDirection)
provides:
  - TextBlockAutomationPeer (TextBlock.OnCreateAutomationPeer; Text, "TextBlock", cached Text provider)
  - TextAdapter (ITextProvider) with DocumentRange, SupportedTextSelection, GetSelection, GetVisibleRanges, RangeFromChild, RangeFromPoint
  - TextRangeAdapter (ITextRangeProvider) with all 18 members over UTF-16 offsets
  - UnicodeText::line_bounds / index_at / range_bounds (the text view queries)
  - FrameworkElementAutomationPeer name falls back to TextBlock.Text (GetPlainText)
affects: [08-02, 08-07, phase-8 UIA host bridge]

tech-stack:
  added: []
  patterns:
    - "Internal provider objects (TextAdapter, TextRangeAdapter) borrow DependencyObject's type index; the adapter carries AutomationPeerData { owner } so the dispatch's alive() guard checks the TextBlock"
    - "Text ranges store UTF-16 offsets and reload + clamp against the current text on every call"
    - "Child modules of text_block.rs read the parent's private helpers (inlines walk, padding, font_family) instead of widening visibility"

key-files:
  created:
    - crates/uno-element/src/text_block/text_block_automation_peer.rs
    - crates/uno-element/src/text_block/text_adapter.rs
    - crates/uno-element/src/text_block/text_range_adapter.rs
    - crates/uno-element/tests/text_block_automation.rs
    - tracking/deviations/07-22-text-pattern-offset-model.md
    - tracking/deviations/07-22-text-range-get-text-max-length.md
  modified:
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-text/src/unicode_text.rs

key-decisions:
  - "FindText and FindAttribute return NotSupported: WinUI's TextRangeAdapter_partial.cpp:132-163 returns E_NOTIMPL / E_NOT_SUPPORTED for TextBlock ranges (source over plan text)"
  - "GetText honours maxLength (UIA contract, Uno's TextRangeAdapter.GetText); WinUI's core ignores it (deviation file)"
  - "Paragraph is the document for a TextBlock: no block collection, so ExpandToParagraph defers to Page/Document as WinUI does"
  - "Visible lines are the UnicodeText lines sampled at HORIZONTALADJUSTER as GetVisibleRanges does; not clipped by the effective viewport (WinUI does not clip either)"
  - "The TextAdapter is cached on TextBlockData (the peer's state slot is AutomationPeerData)"
  - "Selection is a minimal offset store on TextBlockData plus SelectedText; pointer-driven TextSelectionManager selection is not part of this plan"

coverage:
  - id: D1
    description: "TextBlock creates a TextBlockAutomationPeer (Text, name from the text) whose Text provider's DocumentRange.GetText returns the text"
    requirement: "CTRL-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#tracer_document_range_get_text_returns_the_text"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#text_block_peer_reports_text_control_type_and_name"
        status: pass
    human_judgment: false
  - id: D2
    description: "TextRangeAdapter units (Character grapheme-safe, Format, Word, Line, Paragraph, Page, Document), Move/MoveEndpointByUnit counts, MoveEndpointByRange, Compare/CompareEndpoints, Clone"
    requirement: "A11Y-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#character_unit_never_splits_a_surrogate_pair_or_grapheme"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#line_unit_uses_the_laid_out_lines"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#compare_clone_and_move_endpoint_by_range"
        status: pass
    human_judgment: false
  - id: D3
    description: "Bounding rectangles, RangeFromPoint, visible ranges, selection and attributes"
    requirement: "A11Y-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#bounding_rectangles_are_per_line_in_window_coordinates"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#visible_ranges_and_range_from_point"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/text_block_automation.rs#attribute_values_follow_the_runs"
        status: pass
    human_judgment: false

duration: 95 min
completed: 2026-12-19

actuals:
  tokens: 25300
  tasks: 3
  commits: 3
plan_head_before: 4e73e54d016deef15c358bd2a88cd0db75f82959
plan_head_after: 84a2f65ebe553241ae6d41434f7a03214714af96
---

# Phase 7 Plan 22: TextBlockAutomationPeer and the Text pattern Summary

**TextBlock now exposes a TextBlockAutomationPeer whose Text pattern (TextAdapter and TextRangeAdapter, ported from WinUI's core textadapter.cpp and textrangeadapter.cpp) moves, expands, compares, measures and selects ranges. Ranges are UTF-16 offsets into the flattened inline text, laid over the UnicodeText layout.**

## Accomplishments
- `TextBlockAutomationPeer` (Port of `TextBlockAutomationPeer_Partial.cpp` and core `TextBlockAutomationPeer.cpp`):
  - Control type `Text` (20), class name `"TextBlock"`.
  - `GetPatternCore(Text)` creates the TextAdapter once and caches it on the TextBlock.
  - `GetChildrenCore` walks the inline tree the way `Span::AppendAutomationPeerChildren` does.
  - `HasKeyboardFocus` and `IsKeyboardFocusable` require `IsTabStop`.
  - `TextBlock.OnCreateAutomationPeer` returns the peer.
  - The FE peer's `GetNameCore` falls back to `TextBlock.Text`, through the `GetPlainText` override.
- `TextAdapter`: all six `ITextProvider` members are wired into `TextProviderFns`, so `uia_pattern_provider::text` dispatches to them.
  - `GetVisibleRanges` samples each laid-out line at `HORIZONTALADJUSTER` (0.75) inside its edges, as WinUI does.
  - `RangeFromPoint` inverts the element-to-root transform, removes the padding and calls `UnicodeText::index_at`.
  - `GetSelection` applies WinUI's `GetSelectionEndPointers` clamping.
- `TextRangeAdapter`: all 18 `ITextRangeProvider` members.
  - `ExpandToEnclosingUnit`, `Move` and `MoveEndpointByUnit` follow the core algorithms, including Move's "discard a move past the last unit" rule and the empty-line rules of `ExpandToLine` / `IsAtEmptyLine`.
  - Character moves go by grapheme cluster, so surrogate pairs, combining sequences and ZWJ sequences are never split.
  - Format boundaries come from `AttributeIdInfo` comparisons between runs. Word moves stop at word-navigation boundaries.
  - `GetAttributeValue` reports WinUI's text attributes and returns `Mixed` when a range spans different values.
  - `GetBoundingRectangles` returns window-space rectangles, flattened.
  - `Select` stores the selection and sets `SelectedText`. `ScrollIntoView` raises `StartBringIntoView` with WinUI's target rect.
- `UnicodeText` gained three queries: `line_bounds`, `index_at` (port of Uno's `GetIndexAt` with extended selection) and `range_bounds` (`TextRangeToTextBounds`).
- `tests/text_block_automation.rs` has 17 tests.

## Task Commits
1. **Task 1 (tracer): TextBlockAutomationPeer and the Text pattern document range.** `e5f544b` (feat)
2. **Task 2: TextRangeAdapter units, moves and search.** `259be68` (feat)
3. **Task 3: Text pattern geometry, selection and attributes.** `84a2f65` (feat)

## Verification
- `cargo test -p uno-element --test text_block_automation`: 17 passed.
- `cargo test -p uno-element --test text_block`: 68 passed. `--test automation`: 70 passed.
- `cargo test -p uno-element -p uno-text`: 78 test runs (unit, integration, doc), all ok.
- `cargo clippy -p uno-element -p uno-text --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-22`: exit 0.
  - `text_adapter.rs` 6/6 members.
  - `text_range_adapter.rs` 17/18. The missing member is `Move`: the Rust function is `r#move` because `move` is a keyword, and port-status matches the plain name.
- The tracer gate re-ran end to end before Task 2 started (auto mode).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1: source over plan text] FindText is NotSupported**
- **Found during:** Task 2
- **Issue:** The plan asks for case-sensitive, case-insensitive and backward FindText "as textrangeadapter.cpp does". The core file has no FindText. WinUI's `TextRangeAdapter::FindTextImpl` (TextRangeAdapter_partial.cpp:151-163) returns `E_NOT_SUPPORTED`, and `FindAttributeImpl` (:132-149) returns `E_NOTIMPL`.
- **Fix:** `find_text` and `find_attribute` return `AutomationError::NotSupported` once the owner check passes. A test covers this.
- **Commit:** `259be68`

**2. [Rule 1: source over plan text] Visible ranges are not clipped by the effective viewport**
- **Found during:** Task 3
- **Issue:** The plan says GetVisibleRanges is "clipped by the effective viewport". WinUI's `CTextAdapter::GetVisibleRanges` (textadapter.cpp:102-222) builds one range per text-bounds rectangle of the whole document and does not clip.
- **Fix:** Ported as WinUI does it. Recorded in `07-22-text-pattern-offset-model.md`.

**3. [Rule 3: blocking] The text view had no geometry queries**
- **Found during:** Task 1
- **Issue:** `UnicodeText` exposed line offsets only. It had no line boxes, no hit test and no range-to-bounds query, and the adapter needs all three, as WinUI's `ITextView` provides.
- **Fix:** Added `line_bounds`, `index_at` (Uno `GetIndexAt`, UnicodeText.cs:2405-2502) and `range_bounds` to `crates/uno-text/src/unicode_text.rs`. That file is not in the plan's file list. `range_bounds` returns one box per line; the `ponytail:` comment explains how to split it per bidi run.
- **Commit:** `e5f544b`

**4. [Rule 2: correctness] GetText honours maxLength**
- WinUI's core `GetText` ignores `maxLength`. The tracer's `GetText(5) == "hello"` check and the UIA contract both need truncation, so the port truncates as Uno does. Recorded in `07-22-text-range-get-text-max-length.md`.

**5. [Rule 2: plan threat T-07-28] Argument checks**
- An out-of-range `TextUnit` or `TextPatternRangeEndpoint` returns `InvalidArgument`.
- Move counts are capped at the number of boundaries, so `i32::MAX` terminates.
- Endpoints are clamped to the current text on every call.
- A target that is not a range, or that belongs to another TextBlock, returns `InvalidArgument`.

**6. [Rule 1] Run foreground fallback**
- A Run with no foreground of its own reports the TextBlock's `Foreground` for `ForegroundColorAttribute`, the brush it inherits in WinUI.

### Behaviour differences recorded
- `tracking/deviations/07-22-text-pattern-offset-model.md` covers:
  - UTF-16 offsets instead of text pointers, so there are no reserved positions.
  - The grapheme, word and format boundary sources.
  - No viewport clipping.
  - No ancestor clips in the bounding rectangles.
  - `CultureAttribute` returns NotSupported until the Phase 8 LCID mapping exists (same cause as `07-01-automation-culture-lcid`).
- `tracking/deviations/07-22-text-range-get-text-max-length.md` covers the `maxLength` truncation.

## Known Stubs
None. Some results are empty because the inputs they depend on don't exist yet. They match WinUI's behaviour for those inputs and are not placeholders:
- `TextRangeAdapter::get_children` and the peer's children are empty: a TextBlock has no `PageNode`, and `Hyperlink` is not ported.
- `RangeFromChild` returns null for the same reason.

## Threat Flags
None beyond the plan's register. The assistive-technology inputs (counts, points, units, endpoints, foreign ranges) are validated as T-07-28 requires.

## Next Phase Readiness
- The Phase 8 UIA host bridge can wrap `TextAdapter` and `TextRangeAdapter` directly:
  - Bounding rectangles are flattened `[x, y, w, h]` in logical window coordinates.
  - `TextAttributeValue::Mixed` maps to UIA's mixed sentinel, and `NotSupported` errors map to UIA's not-supported value.
- When `Hyperlink` is ported, its peer needs to appear in `get_children_core` (the Span walk already asks each Span for its peer), in `GetEnclosingElement` and in `RangeFromChild`.

## Self-Check: PASSED
- Created files exist: `text_block_automation_peer.rs`, `text_adapter.rs`, `text_range_adapter.rs`, `tests/text_block_automation.rs` and both deviation files.
- Commits `e5f544b`, `259be68` and `84a2f65` are ancestors of HEAD.

---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 37
subsystem: repeater/lined-flow-layout
tags: [repeater, layout, virtualization, lined-flow-layout, items-info, fast-path]
requires:
  - "07-36 LinedFlowLayout regular path (state moved out of its cell during measure)"
  - "07-31 ItemsRepeater realization rect"
provides:
  - "LinedFlowLayoutItemsInfoRequestedEventArgs (registered in repeater::vtables(), 27 entries)"
  - "LinedFlowLayout.ItemsInfoRequested (add/remove_items_info_requested), InvalidateItemsInfo, RequestedRangeStartIndex/Length"
  - "Fast path (all items sized from app-supplied ratios) and the items-info branches of the regular path"
affects:
  - crates/uno-element/src/repeater/mod.rs
  - crates/uno-element/tests/items_repeater.rs
tech-stack:
  added: []
  patterns:
    - "handler-written arrays live in a RefCell beside the moved-out state, so the event runs with no state borrow"
    - "args hold a Weak to the layout (Weak::from_ref) and are disconnected after the raise"
key-files:
  created:
    - crates/uno-element/src/repeater/lined_flow_layout_items_info_requested_event_args.rs
  modified:
    - crates/uno-element/src/repeater/lined_flow_layout.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/tests/lined_flow_layout.rs
    - crates/uno-element/tests/items_repeater.rs
decisions:
  - "WinUI's hresult_invalid_argument throws are ItemsInfoError values returned before any state changes; ratios/widths <= 0 stay legal (placeholder / no limit), NaN or infinite ratios and NaN widths are rejected (port-only, T-07-48)."
  - "Every items-info vector index WinUI only MUX_ASSERTs is bounds-checked; out of range reads as 'no info' (ratio -1, arrange width absent)."
  - "GetMaxWidthFromItemsInfo keeps WinUI's std::min(m_itemsInfoMaxWidth, perItem): with the args MaxWidth unset (-1) a per-item maximum has no effect. Ported as-is."
  - "IsFastPathSupportedDbg (test hook) is not ported: the fast path is tried whenever a handler is attached."
metrics:
  duration: "approx. 1.5h"
  completed: 2026-12-19
status: complete
actuals:
  tokens: 25150   # chars/4 over the added lines of the realized diff (plan estimate: 95000)
  tasks: 2
  commits: 2
  plan_head_before: dc3817bc306c0298f628d0a981a3d68fb27b9cb2
  plan_head_after: 048627906098b30b6643d5582a5d2abd26a3238e
---

# Phase 07 Plan 37: LinedFlowLayout ItemsInfoRequested and fast path Summary

LinedFlowLayout now raises `ItemsInfoRequested`. The layout uses the aspect ratios and width
limits the app supplies. When they cover every item it takes WinUI's fast path: one pass over
the supplied widths that never touches an unrealised element. When they cover only part of the
collection, the regular path sizes from the info and realises only the visible lines.

## What was built

- `lined_flow_layout_items_info_requested_event_args.rs` (port of
  `LinedFlowLayoutItemsInfoRequestedEventArgs.cpp`). It covers the settable
  `ItemsRangeStartIndex` (it may only go down), `ItemsRangeRequestedLength`, `MinWidth`/`MaxWidth`
  (negative values clear them), and the three array setters with WinUI's length checks
  (`SetItemsRangeEstablishedLength`). The args are registered at `TypeIndex` 1031.
- `lined_flow_layout.rs` gained:
  - `RaiseItemsInfoRequested`, `RequestItemsInfo`, `UpdateItemsInfo`, `CopyItemsInfo` and
    `UpdateAspectRatiosWithItemsInfo`.
  - The items-info getters: `GetDesiredAspectRatio`/`GetMin`/`GetMaxWidth`/`GetArrangeWidthFromItemsInfo`
    and `GetArrangeWidth`.
  - The fast path: `MeasureConstrainedLinesFastPath`, `ComputeItemsLayoutFastPath`,
    `EnsureItemRangeFastPath`, `EnsureItemRange` and `MeasureItemRange`.
  - Supporting methods: `GetItemsInfoRequestedRange`, `GetRealizedItemsFromSizedItems`,
    `ExitRegularPath`, `ResetItemsInfoForFastPath` and the `UsesFastPathLayout` branches.
  - Every `m_itemsInfoFirstIndex != -1` / `UsesArrangeWidthInfo` branch that 07-36 left out, in
    `MeasureOverride`, `MeasureConstrainedLines(RegularPath)`, `ComputeFrozenItemsAndLayout`,
    `GetItemsLayout`, `ComputeItemsLayoutWithLockedItems`, `ComputeLineExpand`/`ShrinkFactor`,
    `ArrangeConstrainedLines`, `GetItemsRangeArrangeWidth`, `GetLinesDesiredWidth`,
    `EnsureAndMeasureItemRange` and `GetDesiredSizeForAvailableSize`.
  - The public API: `add_items_info_requested`/`remove_items_info_requested`,
    `invalidate_items_info`, and `requested_range_start_index`/`requested_range_length`. The last
    two are also exposed through `get_value` on their dependency properties.
  - The header's list of ported methods, updated.
- `tests/lined_flow_layout.rs` has 30 tests (10 new):
  - The tracer: 10,000 items with a handler that supplies ratio 2.0 for the whole collection.
    Only items 0..11 (four lines of three, 200 px each) are realised. The desired height is
    WinUI's fast-path extent of 3334 lines × 100 + 3333 × 10. Every request it received was
    inside the item count.
  - `MaxWidth` and `MinWidth` on the args, and per-item minimum widths.
  - `InvalidateItemsInfo` raises the request again and the new ratios are applied, while a clean
    layout pass does not ask again.
  - Info for the requested range only keeps the layout on the regular path: the requested range
    is reported and fewer items are realised than are sized.
  - Rejections: a short array (`ArrayShorterThanRequested`), a start index of -1 or 10,001
    (`StartIndexNegative`/`StartIndexIncreased`), and a NaN ratio (`NonFiniteValue`). In each
    case nothing is stored and the regular path still lays the items out.
  - Removing the handler goes back to laying out from the measured widths.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Security] Non-finite handler values rejected (T-07-48)**
- **Found during:** Task 1
- **Issue:** WinUI accepts any `double`. A NaN or infinite ratio fails the `<= 0` placeholder
  test and spreads NaN widths through the layout.
- **Fix:** The array setters return `ItemsInfoError::NonFiniteValue` for a NaN or infinite
  ratio or a NaN width. NaN `MinWidth`/`MaxWidth` values clear the limit. Values <= 0 keep
  WinUI's placeholder meaning.
- **Files modified:** lined_flow_layout_items_info_requested_event_args.rs
- **Commit:** 28a1c91

**2. [Rule 2 - Robustness] Defensive clamps where WinUI asserts**
- `GetItemsInfoRequestedRange` keeps the initial square-item estimate at one or more items per
  line, because `GetLineIndexFromAverageItemsPerLine` asserts that. An empty sized-line range
  requests every line.
- `EnsureItemRangeFastPath` treats an empty displayed range as line 0 and clamps the last
  realised index to the collection.
- The fast-path `GetLineIndex` stops at the last line instead of reading past it.
- **Commit:** 28a1c91

### Process note

The source changes for both tasks are in the Task 1 commit (28a1c91). The width-limit,
arrange-width, `InvalidateItemsInfo` and requested-range code sits inside the same methods as
the fast path, and the tracer could not run without it. The Task 2 commit (0486279) adds that
task's tests and the header update.

## Verification

- `cargo test -p uno-element --test lined_flow_layout`: 30 passed. `-- --list` lists 30 tests;
  at least 19 were required.
- `--test items_repeater` (37, including the vtable count of 27) and `--test repeater_layouts`
  (40) pass. The lib's `lined_flow` unit tests (2) pass.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean after one `int_plus_one` fix.
- `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-37`: no failures reported.
- Acceptance greps: the args file contains `LinedFlowLayoutItemsInfoRequestedEventArgs.cpp`.
  `fn compute_items_layout_fast_path` and `fn invalidate_items_info` each appear exactly once in
  `lined_flow_layout.rs`.

## Threat Flags

None. The only new surface is the app's handler. T-07-48 is covered by the WinUI length and
start checks plus the non-finite rejection, and every rejection has a test. T-07-49 holds:
estimation works over the supplied range only, and the 10,000-item test asserts that only the
12 visible items are realised.

## Self-Check: PASSED

- crates/uno-element/src/repeater/lined_flow_layout_items_info_requested_event_args.rs — FOUND
- Commit 28a1c91 is an ancestor of HEAD — FOUND
- Commit 0486279 is an ancestor of HEAD — FOUND

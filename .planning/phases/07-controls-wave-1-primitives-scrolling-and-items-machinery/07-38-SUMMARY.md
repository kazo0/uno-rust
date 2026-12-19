---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 38
subsystem: repeater/lined-flow-layout
tags: [repeater, layout, virtualization, lined-flow-layout, locking, frozen-items, upstream-tests]
requires:
  - "07-37 LinedFlowLayout ItemsInfoRequested and fast path"
  - "07-36 LinedFlowLayout regular path"
provides:
  - "LinedFlowLayout.LockItemToLine (public) with out-of-range error and pre-measure -1"
  - "LinedFlowLayout.ItemsUnlocked event (add/remove_items_unlocked) raised by UnlockItems"
  - "GetFrozenLineIndexFromFrozenItemIndex and GetItemLineIndex; every release-build LinedFlowLayout.cpp method ported"
  - "tracking/deviations/07-38-lined-flow-layout-test-hooks.md (DBG block and LayoutsTestHooks scope)"
  - "Given_LinedFlowLayout.cs inventory: 6 rows ported, 1 LayoutsTestHooks-only row n/a"
affects:
  - crates/uno-element/src/repeater/mod.rs
tech-stack:
  added: []
  patterns:
    - "LockItemToLine mirrors WinUI's locked-line selection: fast-path line, frozen-item line, or average-items-per-line estimate; out-of-range is a typed error, never a panic"
    - "UnlockItems clears the locks then raises ItemsUnlocked with null args (typed event, no payload)"
key-files:
  created:
    - tracking/deviations/07-38-lined-flow-layout-test-hooks.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LinedFlowLayout/Given_LinedFlowLayout.cs.json
  modified:
    - crates/uno-element/src/repeater/lined_flow_layout.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/tests/lined_flow_layout.rs
decisions:
  - "LockItemToLine returns Result<i32, LinedFlowLayoutError>; OutOfRange is WinUI's hresult_out_of_bounds (T-07-50) and -1 before the first measure pass is an Ok value, as WinUI documents."
  - "A resize that changes the snapped average items per line unlocks the items (WinUI SetAverageItemsPerLine defaults unlockItems=true), so the tracer keeps item 57 on its line across a 600->620 px resize and asserts ItemsUnlocked on the 500 px resize."
  - "GetItemLineIndex has no caller in WinUI either; it is ported with #[allow(dead_code)] so every release-build LinedFlowLayout.cpp method is present without a deviation entry."
  - "LayoutsTestHooks and #ifdef DBG members are not ported; the scope deviation names each method and call site with its upstream line."
metrics:
  duration: "9 min"
  completed: 2026-12-19
status: complete
actuals:
  tokens: 7406   # chars/4 over the realized diff (plan estimate: 95000)
  tasks: 2
  commits: 2
  plan_head_before: 0ffb5a6398d56588e63e96e14e4b09c525a6735c
  plan_head_after: 13dcaa0ef2695185f426957fa374f7684e18e42f
---

# Phase 07 Plan 38: LinedFlowLayout locked and frozen items Summary

LinedFlowLayout now locks items to lines: `LockItemToLine` resolves the item's line through the
fast path, frozen items or the average estimate, `UnlockItems` raises `ItemsUnlocked`, and the
upstream `Given_LinedFlowLayout` rows are ported (6 of 7; the LayoutsTestHooks-only row is n/a).
Every release-build `LinedFlowLayout.cpp` method is now ported (D-08a).

## What was built

- `lined_flow_layout.rs`:
  - `LockItemToLine` engine method and public `LinedFlowLayout::lock_item_to_line`: rejects
    indices outside `[0, ItemCount)` with `LinedFlowLayoutError::OutOfRange`, returns -1 while
    `AverageItemsPerLine` is 0 (before the first measure pass / `ActualLineHeight <= 0`), picks
    the fast-path line, the frozen item's line or the average estimate, locks any unlocked items
    squeezed between two locked items on the same line, and records item 0 / the last item via
    `is_first_or_last_item_locked` without adding them to the map.
  - `GetFrozenLineIndexFromFrozenItemIndex` (walking the sized line counts from the first frozen
    line; -1 for out-of-range inputs where WinUI asserts).
  - `GetItemLineIndex` (realised-element lookup; no caller in WinUI either).
  - `UnlockItems` now raises `EVENT_LINEDFLOWLAYOUT_ITEMSUNLOCKED` with null args after clearing
    the locks; `add_items_unlocked` / `remove_items_unlocked` subscribe/unsubscribe.
  - `LinedFlowLayoutError` exported from `repeater::mod`.
  - Header: `Tests:` reference to `Given_LinedFlowLayout.cs`, `LockItemToLine`,
    `GetFrozenLineIndexFromFrozenItemIndex` and `GetItemLineIndex` in the ported-method list, and
    the 07-38 paragraph updated.
- `tracking/deviations/07-38-lined-flow-layout-test-hooks.md`: scope deviation for the two
  `Notify*Dbg` LayoutsTestHooks methods (`:7042`, `:7056`), the `#ifdef DBG` block (`:7850-8114`),
  the header's `*Dbg` accessors, and every omitted call site in the port.
- `tracking/upstream-tests/.../Given_LinedFlowLayout.cs.json` (capture format, blob
  `0ecdfc0fd2bd6a3b1f95c912e9fa06ed0e3c887b`): 6 `ported`, 1 `n/a` (LayoutsTestHooks-only).
- `tests/lined_flow_layout.rs` (38 tests, 8 new):
  - Tracer `lock_item_to_line_pins_item_57_across_a_resize`: 200 items at 600 px, lock item 57 on
    line 12, resize to 620 px (same snapped average) — item 57 stays on line 12 while the
    surrounding line composition changes and no `ItemsUnlocked` fires; resize to 500 px (snapped
    average 4.18 -> 3.45) — `ItemsUnlocked` fires once and item 57 re-flows.
  - `lock_item_to_line_rejects_out_of_range_and_defers_before_measure` (T-07-50).
  - Ported rows: `when_hosted_in_items_repeater_then_realizes_expected_line_geometry`,
    `when_constructed_then_defaults_match_win_ui`, `when_properties_set_then_round_trip`,
    `when_items_info_requested_then_public_sizing_info_controls_geometry`,
    `when_invalidate_items_info_then_requests_and_applies_updated_sizing_info`,
    `when_lock_item_to_line_then_hook_reports_lock_and_collection_change_unlocks_items`.
  - `InfoHandler` gained per-item `max_widths`; `info_scene` takes width and line height.

## Deviations from Plan

### Auto-fixed Issues

**1. [Test calibration] Tracer lock-survival resize is 620 px, not 500 px**
- **Found during:** Task 1
- **Issue:** WinUI's `SetAverageItemsPerLine` defaults `unlockItems = true`, and
  `MeasureConstrainedLinesRegularPath` calls it when the snapped average items per line changes.
  Resizing 600 -> 500 px changes it (4.18 -> 3.45), so `UnlockItems` clears the lock and raises
  `ItemsUnlocked` — item 57 cannot stay on its line at 500 px without contradicting WinUI.
- **Fix:** The tracer keeps item 57 on its locked line across a 600 -> 620 px resize (same
  snapped average; surrounding lines still re-flow) and asserts the 500 px resize raises
  `ItemsUnlocked` once and lets the item re-flow.
- **Files modified:** crates/uno-element/tests/lined_flow_layout.rs
- **Verification:** `lock_item_to_line_pins_item_57_across_a_resize` passes.
- **Committed in:** a92f055

**2. [Rule 2 - Completeness] Ported GetItemLineIndex**
- **Found during:** Task 2 (method-map audit)
- **Issue:** `GetItemLineIndex` (`LinedFlowLayout.cpp:3901`) is a release-build method with no
  caller in WinUI either; leaving it out would violate the must-have that every release-build
  method is ported.
- **Fix:** Ported it (`#[allow(dead_code)]`, since no caller exists upstream either).
- **Files modified:** crates/uno-element/src/repeater/lined_flow_layout.rs
- **Verification:** method-map script over all 118 `LinedFlowLayout::*` definitions leaves only
  the DBG/test-hook members, which the deviation records.
- **Committed in:** 13dcaa0

**3. [Test calibration] Item widths read from the layout slot**
- **Found during:** Task 2
- **Issue:** `UIElement::render_size` of an items-info-measured item reflects its own desired
  width, not the layout's arranged width (WinUI's `ActualWidth`).
- **Fix:** The two sizing-info rows assert `slot(&sut, i).width` (the layout slot width).
- **Files modified:** crates/uno-element/tests/lined_flow_layout.rs
- **Committed in:** 13dcaa0

---

**Total deviations:** 3 auto-fixed (2 test calibration, 1 completeness).
**Impact on plan:** The tracer still proves lock survival across re-layout and the
`ItemsUnlocked` raise; the 500 px unlock follows WinUI exactly.

## Verification

- `cargo test -p uno-element --test lined_flow_layout`: 38 passed.
- `cargo xtask port-status --check --closed-phase 07-38`: exit 0;
  `lined_flow_layout.rs | 12/12 members | 6/7 tests ported | 6/6 passing`.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
- Acceptance greps: `fn lock_item_to_line` x3, `EVENT_LINEDFLOWLAYOUT_ITEMSUNLOCKED` x4;
  deviation file has `kind:`, `upstream:`, `reason:`; inventory JSON exists.

## Threat Flags

None. T-07-50 is covered: out-of-range lock indices return `LinedFlowLayoutError::OutOfRange`
(no panic), locking before measure returns -1, and both have tests. T-07-51 holds: the deviation
names every unported member with its upstream line. T-07-SC: no package installed.

## Self-Check: PASSED

- crates/uno-element/src/repeater/lined_flow_layout.rs — FOUND
- crates/uno-element/tests/lined_flow_layout.rs — FOUND
- tracking/deviations/07-38-lined-flow-layout-test-hooks.md — FOUND
- tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/LinedFlowLayout/Given_LinedFlowLayout.cs.json — FOUND
- Commit a92f055 is an ancestor of HEAD — FOUND
- Commit 13dcaa0 is an ancestor of HEAD — FOUND

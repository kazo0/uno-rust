---
phase: 03-layout-composition-text-and-first-pixels
plan: 06
subsystem: layout-manager
tags: [layout, update-layout, cycle-guard, size-changed, layout-updated, dirty-path, reentrancy, xaml-root, rasterization-scale, layt-01, layt-10]

requires:
  - phase: 03
    provides: 03-04 LayoutStorage, UIElement measure/arrange wrappers, FrameworkElement MeasureCore/ArrangeCore, ContentRoot scale/size, LayoutError::Cycle
  - phase: 02
    provides: per-element EventList handler machinery, live tree, ContentRoot

provides:
  - uno_element::layout_manager::{MAX_LAYOUT_ITERATIONS (250), WARNING_LAYOUT_ITERATIONS (8), update_layout loop, LayoutError::Cycle, size_changed_queue_len}
  - FrameworkElement::SIZE_CHANGED / LAYOUT_UPDATED events, SizeChangedEventArgs (f64 previous/new size) via RoutedEventArgs::size_changed
  - dirty-path invalidation with early-stop propagation; Measure/Arrange inner loops bounded by MAX_LAYOUT_ITERATIONS; re-entrancy guard
  - uno_element::xaml_root::{XamlRoot, XamlRootChangedEventArgs, XamlRootChangedHandlerFn}; ContentRoot::xaml_root, Changed on scale/size change; UIElement::xaml_root
  - tests/layout_manager.rs (8 tests) and tests/xaml_root.rs (7 tests)
  - tracking/upstream-tests inventories for Given_Layouter_MeasureException.cs and Given_XamlRoot.cs

affects: [03-09 panels, 03-12 headless host, 03-15, 03-23, all later layout/panel plans]

actuals:
  tokens: 23615
  tasks: 3
  commits: 6
  plan_head_before: ecd11be50682a1a7e66667f11b7f097bb7a803a3
  plan_head_after: 8a8226a043144a270e24ce90e4ef71a797f7f2bb

tech-stack:
  added: []
  patterns:
    - "Thread-local LayoutState holds in_update_layout, measures/arranges-on-stack counters, the SizeChanged queue and LayoutUpdated subscribers; every borrow is short-lived and none is held across a handler or override callout (ADR 0003)"
    - "SizeChanged is raised through the existing per-element EventList (RoutedEventArgs carries an optional SizeChangedEventArgs payload, matching WinUI's SizeChangedEventArgs : RoutedEventArgs)"
    - "WinUI raises the queued SizeChanged batch in reverse queue order (LayoutManager.cpp:583-590): parent before child for one resize"
    - "Dirty-path walks bypass an ancestor's MeasureOverride/ArrangeOverride and visit only descendants whose flags are set; a child desired-size change re-invalidates its parent"
    - "XamlRoot is a non-DependencyObject handle over the ContentRoot's Rc state; Changed handlers are fn pointers + ctx with a release hook"

key-files:
  created:
    - crates/uno-element/src/xaml_root.rs
    - crates/uno-element/tests/layout_manager.rs
    - crates/uno-element/tests/xaml_root.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_Layouter_MeasureException.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_XamlRoot.cs.json
  modified:
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/routed_event_args.rs
    - crates/uno-element/src/layout_storage.rs
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/support/mod.rs

key-decisions:
  - "UpdateLayout loop mirrors LayoutManager.cpp:226-488: measure if root requires measure (or window size changed), else arrange, else effective-viewport no-op slot (LAYT-05, Phase 7), else raise SizeChanged and continue if re-dirtied, raise LayoutUpdated, break when clean; 250 iterations then LayoutError::Cycle with the queue cleared"
  - "UIElement::measure/arrange take &Strong<DependencyObject> (was &DependencyObject) so the SizeChanged queue can hold the strong reference WinUI's SizeChangedQueueItem keeps"
  - "SizeChanged payload rides on RoutedEventArgs::size_changed() rather than a second handler type, reusing the existing token/release/snapshot machinery; WinUI's SizeChangedEventArgs derives from RoutedEventArgs"
  - "LayoutUpdated is a per-element event tracked by a weak subscriber list (Uno's EventManager.AddLayoutUpdatedEventHandler), matching the plan's 'existing event machinery' instruction; WinUI's is static"
  - "ContentRoot::set_rasterization_scale rejects non-finite or <= 0 scales and keeps the previous value (T-03-14, no upstream contract; recorded as the LAYT-10 edge-probe assumption)"
  - "set_rasterization_scale/set_size are no-ops on equal value; a change invalidates root measure then raises Changed once with the handler list copied out"
  - "UIElement::measure/arrange follow WinUI's Arrange loop structure (WinUI wins on sub-pixel/ordering disagreements, D-02); Uno's DoArrange force-re-arrange on child render-size change was not adopted"

patterns-established:
  - "Layout cycle guard test pattern: a SizeChanged/LayoutUpdated handler that calls invalidate_measure on every raise; 250 iterations = 83 full measure/arrange/event cycles + the final measure"
  - "Probe panels/leaves in tests count overrides and log call order via a thread-local table; custom Panel vtables must name for_each_child explicitly (not chained)"
  - "XamlRoot is obtained via ContentRoot::xaml_root() or UIElement::xaml_root(&Strong) (live elements only)"

requirements-completed: [LAYT-01, LAYT-10]

coverage:
  - id: D1
    description: "UpdateLayout loop with MAX_LAYOUT_ITERATIONS=250, SizeChanged queue and LayoutUpdated; a handler that re-dirties layout every pass ends in LayoutError::Cycle without hanging and the queue is cleared"
    requirement: LAYT-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/layout_manager.rs#layout_cycle_stops_at_250_iterations, #layout_cycle_layout_updated_stops_at_250_iterations"
        status: pass
    human_judgment: false
  - id: D2
    description: "Dirty-path invalidation with early-stop propagation, zero-remesh clean pass, single-leaf re-measure without siblings, re-entrant update_layout early return, event order measure -> arrange -> SizeChanged -> LayoutUpdated"
    requirement: LAYT-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/layout_manager.rs#invalidate_measure_sets_dirty_path_and_update_layout_clears_it, #second_update_layout_with_nothing_invalidated_runs_no_remeasure, #changing_one_leaf_remeasures_leaf_and_ancestors_not_siblings, #reentrant_update_layout_from_measure_override_returns_without_recursing, #event_order_for_one_resize_is_measure_arrange_size_changed_layout_updated, #measure_reinvalidate_recovers_after_override_changes"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; Given_Layouter_MeasureException.cs inventory has no undecided)"
        status: pass
    human_judgment: false
  - id: D3
    description: "XamlRoot rasterization_scale/size/content/is_host_visible/Changed, scale and size changes re-layout and round at the new scale (fe-fixed-measure@1.50 oracle), same-value no-op, invalid scale rejected, UIElement::xaml_root live-tree only"
    requirement: LAYT-10
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/xaml_root.rs#scale_change_raises_changed_once_and_rounds_at_new_scale, #size_change_raises_changed_once_and_rearranges_root, #same_value_scale_or_size_raises_nothing_and_does_not_dirty_layout, #invalid_scale_is_rejected_and_keeps_previous_value, #xaml_root_of_live_element_returns_root_xaml_root, #xaml_root_of_detached_element_is_none, #when_loaded_matches_window_root"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check, cargo xtask core-purity, cargo xtask stub-gate (all exit 0)"
        status: pass
    human_judgment: false

duration: 20 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [06]: Layout Manager Loop, Events and XamlRoot Summary

**WinUI's UpdateLayout loop with the 250-iteration cycle guard, dirty-path measure/arrange with a re-entrancy guard, SizeChanged/LayoutUpdated events, and a live XamlRoot whose scale and size changes re-lay out the tree**

## Performance

- **Duration:** 20 min (approximate; first task commit 21:27Z)
- **Tasks:** 3 (6 commits: tracer, RED + GREEN for Task 2, RED + GREEN for Task 3, test rename)
- **Files modified:** 15 files (2009 insertions, 106 deletions)

## Accomplishments

- `layout_manager.rs` ports `CLayoutManager::UpdateLayout` (LayoutManager.cpp:226-488): measure pass when the root requires measure or the window size changed, else arrange pass, else the effective-viewport slot (LAYT-05, Phase 7 — comment-only), else raise the SizeChanged queue and `continue` when re-dirtied, raise LayoutUpdated, break when clean. Exhausting `MAX_LAYOUT_ITERATIONS` (250, LayoutManager.h:151) returns `LayoutError::Cycle` after clearing the queue; `WARNING_LAYOUT_ITERATIONS` (8) is kept as WinUI's constant.
- `CLayoutManager::RaiseSizeChangedEvents` (LayoutManager.cpp:571-605) drains the queue in batches and raises each batch in reverse queue order; `enqueue_for_size_changed` queues only elements with a SizeChanged handler (`WantsSizeChanged`) and not already queued (`LF_SIZE_CHANGED`, new field on `LayoutStorage`).
- `FrameworkElement::SIZE_CHANGED` and `LAYOUT_UPDATED` ride the existing per-element handler machinery; `SizeChangedEventArgs { previous_size, new_size }` uses `f64` `Size` values converted at the boundary, carried on `RoutedEventArgs::size_changed()`.
- `UIElement::measure`/`arrange` port WinUI's loops: dirty-path walks bypass the ancestor's override and visit only dirty descendants; a changed desired size re-invalidates the parent; each inner loop is bounded by `MAX_LAYOUT_ITERATIONS`; `invalidate_measure`/`invalidate_arrange` stop propagating at the first ancestor already on the path and `invalidate_measure` is a no-op while the element is measuring itself.
- Re-entrancy guard: `in_update_layout` plus `measures_on_stack`/`arranges_on_stack` counters make a re-entrant `update_layout` from a measure/arrange override or handler return `Ok` immediately.
- `xaml_root.rs` adds `XamlRoot` (non-`DependencyObject`, owned by `ContentRoot`): `rasterization_scale()`, `size()`, `content()`, `is_host_visible()`, `add_changed_handler`/`remove_changed_handler`/`Changed`. `ContentRoot::set_rasterization_scale`/`set_size` are no-ops on equal values, invalidate the root's measure pass and raise `Changed` once; non-finite/<= 0 scales are rejected. `UIElement::xaml_root(&Strong)` returns the root's `XamlRoot` only for live elements.
- 15 new integration tests (8 layout manager, 7 XamlRoot); scale-change rounding verified against the committed `fe-fixed-measure@1.50` oracle after starting at 1.00. `Given_XamlRoot.When_Loaded_Matches_Window_Root` ported; both upstream inventories captured with no `undecided` entries.

## Task Commits

1. **Task 1 (tracer): UpdateLayout loop with the 250-iteration cycle guard** - `69e1d76` (feat)
2. **Task 2 RED: failing dirty-path, re-entrancy and event-order tests** - `f0c64ea` (test)
3. **Task 2 GREEN: dirty paths, re-entrancy guard and layout events** - `57fb11c` (feat)
4. **Task 3 RED: failing XamlRoot scale, size and live-tree tests** - `3113dd8` (test)
5. **Task 3 GREEN: XamlRoot with live rasterization scale and window size** - `8c10f9f` (feat)
6. **Test rename for the acceptance list (`no_remeasure`)** - `8a8226a` (test)

**Plan metadata:** committed separately as `docs(03-06): complete ... plan`

## Files Created/Modified

- `crates/uno-element/src/layout_manager.rs` - UpdateLayout loop, constants, LayoutState (re-entrancy, queue, subscribers), SizeChanged raise, LayoutUpdated raise
- `crates/uno-element/src/ui_element.rs` - Measure/Arrange inner loops with dirty-path walks, early-stop invalidation, re-entrancy enter/exit, SizeChanged enqueue, `requires_*`, `xaml_root`
- `crates/uno-element/src/framework_element.rs` - `SIZE_CHANGED` / `LAYOUT_UPDATED` event constants
- `crates/uno-element/src/routed_event_args.rs` - `SizeChangedEventArgs`, `RoutedEventArgs::size_changed`
- `crates/uno-element/src/layout_storage.rs` - `size_changed` (`LF_SIZE_CHANGED`)
- `crates/uno-element/src/event_manager.rs` - `has_handler` exposed, LayoutUpdated subscriber hooks
- `crates/uno-element/src/content_root.rs` - `previous_layout_size`, XamlRoot state/accessors, `set_rasterization_scale`/`set_size` Changed semantics, `xaml_root`, `root_state_for`
- `crates/uno-element/src/live_tree.rs` - `children_of` made `pub(crate)`
- `crates/uno-element/src/xaml_root.rs` - new: `XamlRoot`, `XamlRootChangedEventArgs`, handler list
- `crates/uno-element/src/lib.rs` - module and re-exports
- `crates/uno-element/tests/layout_manager.rs` - 8 tests (cycle guard, dirty path, no re-measure, siblings, re-entrancy, event order, MeasureException translation)
- `crates/uno-element/tests/xaml_root.rs` - 7 tests (scale/size change, same value, invalid scale, live-tree lookup, ported Loaded test)
- `crates/uno-element/tests/support/mod.rs` - `Rc<ContentRoot>`, `content_root()`, `pump()`, `#![allow(dead_code)]`
- `tracking/upstream-tests/.../Given_Layouter_MeasureException.cs.json`, `.../Given_XamlRoot.cs.json` - captured inventories, dispositions set

## Decisions Made

- **SizeChanged raise order follows WinUI's C++**, not the plan's parenthetical: arrange enqueues children first and the parent last, and `RaiseSizeChangedEvents` iterates the batch in reverse (LayoutManager.cpp:583-590), so the parent's SizeChanged is raised before the child's. The `event_order` test asserts the WinUI order and cites the lines.
- **`UIElement::measure`/`arrange` take `&Strong<DependencyObject>`**: the SizeChanged queue keeps a strong reference (WinUI `SizeChangedQueueItem` AddRefs the element), which cannot be minted from `&DependencyObject` without `unsafe`. All existing callers already pass `&Strong` children.
- **SizeChanged payload on `RoutedEventArgs`**: WinUI's `SizeChangedEventArgs` derives from `RoutedEventArgs`; carrying the optional payload lets SizeChanged use the existing handler list, tokens, release hooks and snapshot-without-borrow raise.
- **LayoutUpdated as a per-element event with a weak subscriber list** (Uno `EventManager.AddLayoutUpdatedEventHandler`) rather than WinUI's static event, since the plan asked for the existing per-element event machinery.
- **Scale rejection (T-03-14, LAYT-10 edge-probe assumption)**: `set_rasterization_scale` ignores non-finite and `<= 0` values, keeping the previous scale and raising nothing; no upstream contract exists for the case.
- **`size_changed_queue_len()`** is exposed as a test diagnostic (the plan requires asserting the queue is empty after a cycle; WinUI has no equivalent).

## Deviations from Plan

### Plan/upstream discrepancy (documented, not auto-fixed)

**1. SizeChanged event order**
- **Found during:** Task 2 (`event_order` test)
- **Issue:** The plan's `<behavior>` line said "SizeChanged (children before parents per WinUI queue order)", but WinUI's C++ enqueues children first during arrange and raises the batch in reverse queue order (`LayoutManager.cpp:571-605`, `rbegin/rend`), so the parent's SizeChanged is raised first.
- **Resolution:** Implemented WinUI's actual order (D-02: WinUI C++ wins) and asserted it with the citation in `event_order_for_one_resize_is_measure_arrange_size_changed_layout_updated`.

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Custom test Panel vtable needed `for_each_child`**
- **Found during:** Task 2 (dirty-path tests)
- **Issue:** `ClassVTable::for_each_child` is not chained automatically; a custom Panel vtable without it has no children for the dirty-path walks to visit, so `invalidate_measure` on a leaf never re-measured it.
- **Fix:** Added a `probe_panel_children` hook to the test panel vtable (documented in `patterns-established` for later panel plans).
- **Files modified:** `crates/uno-element/tests/layout_manager.rs`
- **Committed in:** `57fb11c`

### Other notes

- Two pre-existing skeleton-crate port headers still break `cargo xtask port-status --capture` (`crates/uno-imaging/src/lib.rs` cites the glob `Image*.cpp`; `crates/uno-types/src/float_types.rs` has a trailing annotation on `minxcptypes.h`). As in 03-04 they were temporarily normalized in the working tree for each capture run and restored immediately (no diff committed). Recommend a quick follow-up fix.
- `crates/uno-element/tests/layout_manager.rs` received a clippy fix (`is_multiple_of`) and a test rename (`no_remeasure`) after Task 2's GREEN commit; both are committed (`8c10f9f`, `8a8226a`).

---

**Total deviations:** 1 plan/upstream ordering discrepancy recorded; 1 auto-fixed test-harness issue.

## TDD Gate Compliance

The plan type is `execute` (`workflow.tdd_mode` not enabled), so the plan-level TDD gate is not active.

- **Task 2 (tdd="true"):** RED `f0c64ea` added the tests against the Task 1 implementation and failed on assertions (`reentrant` measure count 2 != 1; dirty-path tests returned `Err(Cycle)` because Task 1's measure never cleared/visited the dirty path). GREEN `57fb11c` implemented dirty-path walks, early-stop propagation, inner loops and the re-entrancy guard; all 8 tests pass.
- **Task 3 (tdd="true"):** RED `3113dd8` added `tests/xaml_root.rs`; against the committed Task 2 library it failed to compile because `XamlRoot`, `UIElement::xaml_root` and `ContentRoot::xaml_root` did not exist yet (new-API RED; no assertion failure was possible without the types). GREEN `8c10f9f` added the API; all 7 tests pass.

## Issues Encountered

- `cargo xtask port-status --capture`'s C# test parser missed two upstream tests: `Given_Layouter_MeasureException.When_ChildThrows_DuringResize_Then_Parent_Recovers` (signature `public async System.Threading.Tasks.Task`, which `parse_method_name` does not strip) and `Given_XamlRoot.When_Loaded_Matches_Window_Root` (the line after `[TestMethod]` is `#if HAS_UNO_WINUI`, which ends the attribute scan). Inventories were left as captured per `tracking/upstream-tests/README.md`; the Rust test `when_loaded_matches_window_root` exists and passes.
- `cargo test --workspace` requires libSkiaSharp for `uno-skia-sys` tests; ran with `UNO_SKIA_LIB` pointing at the main checkout's cached 4.159.0 `libSkiaSharp.dll` (no repo change).

## Edge-probe assumption recorded (LAYT-10)

- `ContentRoot::set_rasterization_scale` rejects scale `<= 0` or non-finite (keeps the previous value, raises no `Changed`). No upstream contract found; recorded here as the plan's edge-probe assumption.

## Known Stubs

None.

## Threat Flags

None — no new network, auth, file-access or schema surface. T-03-12 (layout cycle) is covered by the two `layout_cycle_*` tracer tests; T-03-13 (re-entrancy/borrow) by `reentrant_update_layout_from_measure_override_returns_without_recursing` and the snapshot-before-raise handlers; T-03-14 (invalid scale) by `invalid_scale_is_rejected_and_keeps_previous_value`.

## User Setup Required

None — tests need libSkiaSharp via `tools/fetch-skia.ps1` (`UNO_SKIA_LIB`) for the full workspace suite, same as plan 03-01.

## Next Phase Readiness

- Panel plans can rely on `invalidate_measure`/`invalidate_arrange` dirty-path propagation, the 250-iteration loop guard, SizeChanged/LayoutUpdated, and `UIElement::measure`/`arrange` taking `&Strong` children.
- Custom Panel vtables must name `for_each_child` explicitly for dirty-path walks and live-tree walks.
- `XamlRoot` is available from `ContentRoot::xaml_root()` and `UIElement::xaml_root(&Strong)` for host-facing scale/size changes.

## Self-Check: PASSED

- All created/modified files exist on disk (`crates/uno-element/src/xaml_root.rs`, `tests/layout_manager.rs`, `tests/xaml_root.rs`, both tracker JSONs).
- Commits `69e1d76`, `f0c64ea`, `57fb11c`, `3113dd8`, `8c10f9f`, `8a8226a` are ancestors of HEAD.
- Plan verification: `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask port-status --check`, `cargo xtask core-purity` all exit 0.
- Acceptance checks: `MAX_LAYOUT_ITERATIONS` = 250 in one line; test lists contain `layout_cycle` (2), `dirty_path`, `no_remeasure`, `sibling`, `reentrant`, `event_order`, `scale_change`, `size_change`, `same_value`, `xaml_root_of`; `Implements: Microsoft.UI.Xaml.XamlRoot` present; no `undecided` in either inventory.

---

*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

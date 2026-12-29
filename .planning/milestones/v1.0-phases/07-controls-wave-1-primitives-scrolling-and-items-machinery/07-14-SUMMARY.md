---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 14
subsystem: uno-element layout / uno-props class vtable
status: complete
tags: [layout, effective-viewport, bring-into-view, LAYT-05]
requires: []
provides:
  - FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED and EffectiveViewportChangedEventArgs
  - layout-manager effective-viewport pass (after arrange, before SizeChanged)
  - ClassVTable::scroller_viewport hook (ScrollerViewport, find_scroller_viewport)
  - ClassVTable::on_bring_into_view_requested overridable slot
  - UIElement::start_bring_into_view / start_bring_into_view_with_options, UIElement::BRING_INTO_VIEW_REQUESTED
  - BringIntoViewOptions, BringIntoViewRequestedEventArgs payloads
  - tests/support::scroller synthetic scroll container
affects: [07-08, 07-18, 07-26, 07-30]
tech-stack:
  added: []
  patterns: [weak listener set gating a layout pass, payload structs in RoutedEventArgs::payload]
key-files:
  created:
    - crates/uno-element/tests/effective_viewport.rs
    - crates/uno-element/tests/bring_into_view.rs
  modified:
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/lib.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/layout_storage.rs
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/routed_event_args.rs
    - crates/uno-element/tests/support/mod.rs
decisions:
  - "Effective-viewport walk goes up from each listener (same viewports and math as WinUI's down-walk); viewport-dirty flags not ported"
  - "BringIntoView option checks follow WinUI: non-finite offsets rejected, NaN ratios mean unset, other ratios clamp to [0,1]"
  - "Scrollers retarget BringIntoView TargetRect in the base route, so 07-18 ScrollViewer only has to scroll"
metrics:
  duration: ~45m
  completed: 2026-12-19
estimate:
  tokens: 110000
actuals:
  tokens: 15760
  tasks: 3
  commits: 3
plan_head_before: 603332a57fecdcda7d12c6fc314da31c7c8de3c0
plan_head_after: 50901304b17c45f99b6c7bba5fc91c7ab735db33
---

# Phase 07 Plan 14: Effective viewport and BringIntoView Summary

WinUI's effective-viewport pass and BringIntoView now live on the base types. The layout manager raises `EffectiveViewportChanged` after arrange and before SizeChanged, computing EffectiveViewport, MaxViewport and the BringIntoView distances with the math in UIElementLayout.cpp. `StartBringIntoView` bubbles `BringIntoViewRequested`. Scroll containers take part by filling one `ClassVTable::scroller_viewport` slot.

## Tasks

| Task | Name | Commit |
|------|------|--------|
| 1 | Tracer: effective-viewport pass in the layout manager | 7d2a5c1 |
| 2 | EffectiveViewportWalk, MaxViewport, distances, scroller hook | 1f4462e |
| 3 | StartBringIntoView, BringIntoViewRequested, OnBringIntoViewRequested | 5090130 |

Tracer gate: after Task 1, `<verify>` was re-run before Task 2 and passed (effective_viewport, layout_manager, stub-gate and core-purity all green).

## Verification

- `cargo test -p uno-element --test effective_viewport --test bring_into_view --test layout_manager --test routed`: 5 + 5 + 10 + 13 passed
- `cargo test -p uno-element -p uno-props`: 1533 passed, 0 failed. This needs `.cache/` copied into the worktree for libSkiaSharp; it is gitignored and was not committed.
- `cargo clippy -p uno-props -p uno-element --all-targets -- -D warnings`: clean
- `cargo check --workspace --all-targets`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0

## Deviations from Plan

**1. [Rule 1 - Correctness] Option validation follows WinUI, not the plan's wording.** The plan said to reject NaN or infinite ratios as well as offsets. In WinUI, NaN is the default ratio and means "unset", and `SetClampedAlignmentRatio` clamps other values to [0, 1]. Only non-finite offsets return `E_INVALIDARG` (`BringIntoViewOptions_Partial.cpp`). The port does the same. It also rejects a non-finite TargetRect. The error is `PropertyError::InvalidValue`, and the test checks NaN and infinite offsets. This change carries out T-07-19.

**2. [Rule 2] Added an `on_bring_into_view_requested` ClassVTable slot.** The truth says the request "calls the OnBringIntoViewRequested overridable". That needs a slot like `hit_test_local`. Scroll containers still take part through the single `scroller_viewport` hook.

**3. `ScrollerViewport` has only `visible`, not the scrollable extent.** WinUI's walk uses only the scroller's render bounds intersected with its clip, and scrolling happens because the scroller arranges its content at the negative offset. Nothing reads the extent, so the field was left out. 07-18 can add it if ScrollViewer needs it.

**4. The synthetic scroller lives in `tests/support/mod.rs`.** Both test files use it, so it was moved out of `effective_viewport.rs`.

**5. `LayoutStorage` gained an `effective_viewport` field.** It stores the last values reported for each element, so the pass raises only on change. This is WinUI's internal `EffectiveViewport`, `MaxViewport` and `BringIntoViewDistance*` properties, and it is not a public property, so the prohibition holds. `layout_storage.rs` was not in `files_modified`.

## Known limitations (ponytail)

- Every listener is recomputed on each clean layout iteration, O(listeners x depth), instead of using WinUI's `LF_VIEWPORT_DIRTY` paths. Events are raised in registration order, not tree order. Both points are marked in `effective_viewport_walk`.
- Changing a scroll offset needs an arrange invalidation to trigger the pass, which is what WinUI's ScrollContentPresenter does. There is no standalone `InvalidateViewport` yet.

## Flagged assumption

When an element's edge touches a viewport edge, the BringIntoView distance is 0. This follows the `<= / >=` comparisons in `ComputeUnidimensionalBringIntoViewDistance` and is covered by `element_touching_viewport_edge_has_zero_distance`.

## Self-Check: PASSED

- Files exist: crates/uno-element/tests/effective_viewport.rs, crates/uno-element/tests/bring_into_view.rs
- Commits 7d2a5c1, 1f4462e, 5090130 are ancestors of HEAD

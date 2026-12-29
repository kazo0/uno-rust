---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 18
subsystem: uno-element scrolling / automation / focus
tags: [scrolling, scroll-viewer, effective-viewport, bring-into-view, focus, xy-focus, scroll-pattern, automation-peer, layt-05, a11y-01, ctrl-04]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-14 effective-viewport walk, scroller_viewport hook, StartBringIntoView; 07-06/07-40 managed ScrollViewer; 07-15 UIA pattern dispatch and event sink; 07-01 automation peers
provides:
  - ScrollContentPresenter scroller_viewport hook feeding the effective-viewport walk and BringIntoView retargeting
  - ScrollViewer OnBringIntoViewRequested (alignment ratios, offsets, ChangeView, nested scrollers)
  - ScrollViewer focus-driven BringIntoView (BringIntoViewOnFocusChange, Keyboard focus) and scroll_viewer_focus.rs (ScrollViewer.focus.cs port)
  - XY focus scroll participation and clip-aware occlusion
  - ScrollViewerAutomationPeer with the Scroll pattern and property-changed events
  - Clip-aware global bounds for IsOffscreen/GetBoundingRectangle/GetClickablePoint
affects: [07-19, 07-25, 07-26, 07-30, 08-02, 08-04, 08-07, 08-15]

tech-stack:
  added: []
  patterns:
    - "ScrollViewer's OnBringIntoViewRequested runs after the presenter's scroller_viewport retarget, so TargetRect arrives in presenter space; content coordinates add the current offset"
    - "Focus-driven BringIntoView rides the normal route with a from_focus flag so each ScrollViewer can honour its own BringIntoViewOnFocusChange"
    - "Clip-aware bounds = element bounds intersected with own Clip, ancestor scroller viewports/Clips and window bounds"

key-files:
  created:
    - crates/uno-element/src/scrolling/scroll_viewer_focus.rs
    - crates/uno-element/src/scrolling/scroll_viewer_automation_peer.rs
    - crates/uno-element/tests/scroll_viewer_viewport.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_EffectiveViewport.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.BringIntoView.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AccessibleScrollViewer.cs.json
  modified:
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/routed_event_args.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/focus_rect.rs
    - crates/uno-element/src/xy_focus/tree_walker.rs
    - crates/uno-element/src/xy_focus/mod.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/src/automation/automation_peer.rs
    - crates/uno-element/src/direct_manipulation.rs

key-decisions:
  - "ScrollContentPresenter's scroller_viewport returns its local render bounds (0,0,viewport); the walk's transform of the child through the presenter's local matrix puts the visible content window at (offset, viewport) in content space, matching the plan's tracer numbers"
  - "ScrollViewer's BringIntoView handler follows Uno's ScrollContentPresenter.mux.cs math (ComputeZoomedOffsetWithMinimalChange, alignment ratios, applied offsets, nextTargetRect hand-off) rather than WinUI's DManip MakeVisible"
  - "Focus-driven scrolling is raised from FocusManager::UpdateFocus via InputManager.NotifyFocusChanged (Keyboard focus or ForceBringIntoView) with a from_focus payload flag; BringIntoViewOnFocusChange=false suppresses it in the ScrollViewer handler"
  - "Collapsed targets are not retargeted by a scroller (ui_element.rs), preserving the original element for the ScrollViewer's collapsed check"
  - "Scroll pattern Scroll uses 16 px lines and viewport pages, animated like the ScrollBar Scroll handler; SetScrollPercent validates [0,100]/NoScroll (T-07-24) and non-scrollable axes return AutomationError::InvalidOperation"
  - "EVP rows needing UIElement.Clip clipping, RenderTransform, constraint DataRows, nested-SV matrices or ItemsControl are re-dispositioned awaiting:phase8; host-bridge accessibility rows await 08-10"

requirements-completed: [LAYT-05, A11Y-01, CTRL-04]

estimate:
  tokens: 140000
actuals:
  tokens: 33000
  tasks: 3
  commits: 3
plan_head_before: dc3817bc306c0298f628d0a981a3d68fb27b9cb2
plan_head_after: 18d547a2b60a54512cd0a28ed622bfffcbd10e88

coverage:
  - id: D1
    description: "ScrollContentPresenter fills scroller_viewport so ScrollViewer descendants receive EffectiveViewportChanged with the scrolled viewport"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_viewport.rs#tracer_child_in_scrolled_scroll_viewer_gets_effective_viewport"
        status: pass
    human_judgment: false
  - id: D2
    description: "StartBringIntoView scrolls targets into view through nested ScrollViewers; keyboard focus brings offscreen elements into view unless BringIntoViewOnFocusChange is false"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_viewport.rs#when_nested_scroll_bring_into_view"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_viewport.rs#tab_to_an_offscreen_button_scrolls_it_into_view"
        status: pass
    human_judgment: false
  - id: D3
    description: "ScrollViewerAutomationPeer implements the Scroll pattern and raises property-changed events on extent/viewport/offset changes"
    requirement: A11Y-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/scroll_viewer_viewport.rs#scroll_viewer_automation_peer_exposes_scroll_pattern"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/scroll_viewer_viewport.rs#when_extent_changes_then_scroll_pattern_events_raised"
        status: pass
    human_judgment: false
  - id: D4
    description: "Every row owned by 07-18 is ported or re-dispositioned; clip-aware peer bounds and XY scroll participation hold"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-18 (exit 0)"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_viewport.rs (40 tests)"
        status: pass
    human_judgment: false

duration: ~2h
completed: 2026-12-19
---

# Phase 07 Plan 18: ScrollViewer EffectiveViewport, BringIntoView, Focus and Scroll Pattern Summary

**The ScrollContentPresenter now supplies the scroller viewport to 07-14's effective-viewport walk, ScrollViewer handles BringIntoView with alignment ratios, offsets and nested scrollers, keyboard focus brings offscreen elements into view, XY focus treats ScrollViewers as scroll participants with clip-aware occlusion, and ScrollViewerAutomationPeer implements the Scroll pattern with property-changed events. 40 tests in `tests/scroll_viewer_viewport.rs`; port-status `--closed-phase 07-18` exits 0.**

## Task Commits

1. **Task 1 (tracer): ScrollContentPresenter provides the effective viewport** - `8a9d683` (feat). Tracer gate: `<verify>` re-run after the commit and passed before expanding.
2. **Task 2: BringIntoView, focus-driven scrolling and XY focus participation** - `8c52f01` (feat)
3. **Task 3: ScrollViewerAutomationPeer and ported viewport/peer/focus rows** - `18d547a` (feat)

## Accomplishments

- **`scroll_content_presenter.rs`**: `SCROLL_CONTENT_PRESENTER_VTABLE.scroller_viewport` returns the presenter's local render bounds; the walk's transform puts the visible content window at `(offset, viewport)` in content space. Offset changes from 07-06/07-40 already invalidate arrange, which runs the effective-viewport pass after arrange.
- **`scroll_viewer.rs`**: `on_bring_into_view_requested` computes content-space target offsets (`offset_with_minimal_change` from Uno's `ScrollContentPresenter.mux.cs`), applies alignment ratios and offsets, calls `ChangeView` (animated when `AnimationDesired`), and re-targets an adjusted request upward for outer scrollers; a collapsed target or `BringIntoViewOnFocusChange=false` focus request is ignored.
- **`scroll_viewer_focus.rs`**: port of `ScrollViewer.focus.cs` (key/XY navigation routing moved out of `scroll_viewer.rs`) plus `bring_focused_element_into_view` (InputManager.NotifyFocusChanged path).
- **`focus_manager.rs`**: `FocusMovement` gained `force_bring_into_view`/`animate_if_bring_into_view`; `update_focus_locked` raises the focus-driven BringIntoView for Keyboard focus.
- **`xy_focus`**: `tree_walker::is_scroller`/`active_scroller`/`find_elements_in` implement Uno's scroll participation, ancestor-scroller and occlusion rules; `xy_focus/mod.rs` passes the active scroller.
- **`scroll_viewer_automation_peer.rs`**: `ScrollViewerAutomationPeer` (Pane, Scroll pattern: `Scroll` line/page increments, `SetScrollPercent` with `[0,100]`/NoScroll validation and non-scrollable-axis `InvalidOperation`, percents, view sizes, scrollable flags, `RaiseAutomationEvents`); wired through `ScrollViewer`'s `on_create_automation_peer`; `update_dimension_properties` and `update` raise property-changed events when a listener exists.
- **`focus_rect.rs`**: `global_bounds_with_clipping` (own Clip, ancestor scroller viewports/Clips, window bounds) used by IsOffscreen/GetBoundingRectangle/GetClickablePoint and XY occlusion.
- **Inventories**: captured `Given_FrameworkElement_EffectiveViewport` (21 rows), `Given_UIElement.BringIntoView` (1) and `Given_AccessibleScrollViewer` (22); ported 10 EVP, 1 BringIntoView, 6 TransformToVisual scroll, 3 XYFocusTreeWalker scroll and 5 Given_AutomationPeer clip rows; updated the 4 Given_ScrollViewer 07-18 rows and 2 InputManager ProtectedCursor rows.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Correctness] Viewport rect is the presenter's local bounds, not `(offset, viewport)`**
- **Found during:** Task 1
- **Issue:** The plan's wording puts the offset in `ScrollerViewport::visible`; the 07-14 walk transforms the scroller rect through the scroller's local matrix and the content is already arranged at the negative offset, so including the offset would double-count it.
- **Fix:** Return `(0, 0, viewport)`; the tracer confirms EVP Y = -200 for a child at content y=500 scrolled to 300.
- **Commit:** 8a9d683

**2. [Rule 2 - Missing Critical] `from_focus` payload flag and FocusMovement fields**
- **Found during:** Task 2
- **Issue:** `BringIntoViewOnFocusChange` must suppress focus-driven scrolling without suppressing app-issued `StartBringIntoView`; the public args carry no such distinction in this port.
- **Fix:** Added `from_focus` to `BringIntoViewRequestedEventArgs`, `UIElement::start_bring_into_view_from_focus`, and `FocusMovement::{force_bring_into_view, animate_if_bring_into_view}`. FocusManager raises the request for Keyboard focus; ScrollViewer skips `from_focus` requests when the property is false.
- **Commit:** 8c52f01

**3. [Rule 1 - Bug] Collapsed targets lost before the scroller hook**
- **Found during:** Task 2
- **Issue:** The presenter retarget replaces `TargetElement` with the presenter, hiding a collapsed original target from the ScrollViewer's collapsed check.
- **Fix:** `retarget_bring_into_view` skips retargeting when the target or an ancestor below the scroller is collapsed.
- **Commit:** 8c52f01

**4. [Rule 1 - Bug] Process abort when a ScrollViewer with a pending Loaded drops at thread exit**
- **Found during:** Task 3
- **Issue:** `event_manager::Pending` (a TLS) held a Strong ScrollViewer from a popup test; dropping it during TLS destruction called `unregister_handler` → `HANDLERS.with`, which panics once TLS teardown has begun.
- **Fix:** `direct_manipulation::unregister_handler` uses `try_with` and ignores teardown.
- **Commit:** 18d547a

**5. [Rule 2 - Missing Critical] `AutomationError::InvalidOperation`**
- **Found during:** Task 3
- **Issue:** T-07-24 requires a non-scrollable Scroll action to return `UIA_E_INVALIDOPERATION`, which the error enum lacked.
- **Fix:** Added the variant and returned it from Scroll/SetScrollPercent on a non-scrollable axis.
- **Commit:** 18d547a

**6. [Rule 2 - Test harness] Fluent template's `ScrollContentPresenter Margin="{TemplateBinding Padding}"`**
- **Found during:** Task 3
- **Issue:** The code-built test template does not template-bind Padding, which the TransformToVisual padding rows require.
- **Fix:** The ported tests emulate the binding by copying `ScrollViewer.Padding` to the presenter's Margin (`bind_presenter_padding`).
- **Commit:** 18d547a

### Re-dispositioned rows

- `Given_FrameworkElement_EffectiveViewport`: 10 ported; 1 `n/a` (native-only ignored test); 10 `awaiting:phase8` (Clip-aware EVP, RenderTransform, constraint DataRows, nested SV, ItemsControl).
- `Given_AccessibleScrollViewer`: 2 ported; 20 `awaiting:08-10` (WASM semantic DOM / host-bridge accessibility).
- `Given_ScrollViewer.When_ScrollViewer_Pressed`: `awaiting:08-04` (needs pointer-press focus of an ItemsControl focusable child).
- `Given_InputManager` ProtectedCursor scroll rows: `awaiting:phase8` (ProtectedCursor/InputSystemCursor not ported; upstream `[Ignore]`d).

**Total deviations:** 6 auto-fixed (2 bugs, 4 missing critical), plus the re-dispositions above.

## Threat Flags

T-07-24: `SetScrollPercent` accepts only `[0,100]` or `-1` NoScroll (`InvalidArgument` otherwise) and non-scrollable axes return `InvalidOperation` (`scroll_viewer_automation_peer_exposes_scroll_pattern`). T-07-SC: no packages installed.

## Verification

- `cargo test -p uno-element --test scroll_viewer_viewport`: 40 passed.
- `cargo test -p uno-element --test automation`: 70 passed; `effective_viewport` 5, `bring_into_view` 5, `focus_xy` 29, `focus_tab` 23, `scroll_viewer` 56.
- `cargo clippy -p uno-element --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-18`: exit 0 (workspace tests run inside passed).
- Acceptance: `scroller_viewport` in `scroll_content_presenter.rs` (1); `scroll_viewer_focus.rs` cites `ScrollViewer.focus.cs`; `ScrollProviderFns` in `scroll_viewer_automation_peer.rs`; `scroll_viewer_viewport.rs` lists 40 tests; `Given_FrameworkElement_EffectiveViewport.cs.json` exists.

## Known Stubs

None.

## Self-Check: PASSED

- Created files exist: scroll_viewer_focus.rs, scroll_viewer_automation_peer.rs, tests/scroll_viewer_viewport.rs, and the three captured inventories.
- Commits 8a9d683, 8c52f01 and 18d547a are ancestors of HEAD (`git rev-list --count dc3817b..HEAD` = 3 before this SUMMARY).

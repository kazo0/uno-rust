---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 06
subsystem: ui
tags: [scrolling, scroll-viewer, scroll-content-presenter, wheel, template-contract, layt-05, ctrl-01, ctrl-04]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-17 ScrollBar, 07-16 RangeBase, 07-11 CompositionTarget.Rendering (add_rendering_handler), 07-14 viewport hooks, 07-12 port-status --closed-phase, 07-02 template-contract suite
provides:
  - ScrollViewer (Uno ScrollViewer.cs): ScrollContentPresenter part, read-only HorizontalOffset/VerticalOffset/Extent*/Viewport*/Scrollable*/Computed*ScrollBarVisibility via set_value_internal, ViewChanged (deferred intermediate updates, immediate final)
  - Managed ScrollContentPresenter half (scroll_content_presenter_managed.rs): Set, Updated -> OnPresenterScrolled, PointerWheelScroll, AddWheelImpulse/StopWheelMotion/OnWheelMotionFrame
  - ScrollWheelSimulation (220 ms quadratic ease-out, 22% first frame) on CompositionTarget.Rendering pump time
  - ScrollViewer.json template contract and a real-Fluent wheel test
  - tracking/deviations/07-06-no-scroll-presenter.md and the LAYT-05 REQUIREMENTS note (D-19)
affects: [07-40 drag/inertia/keyboard/ChangeView, 07-19 snap/zoom, 07-25 anchoring/chaining, 07-18 viewport/BringIntoView/peer]

tech-stack:
  added: []
  patterns:
    - "Managed scroll state lives in the WinUI layout half's ScrollState (ScrollState::managed); offsets move the content through arrange at -offset"
    - "Frame-driven motions subscribe to CompositionTarget.Rendering only while running; the handler ctx is the element address looked up in a thread-local Weak registry"
    - "ScrollViewer subscribes its own PointerWheelChanged at creation and forwards to its presenter (the single wheel subscriber)"

key-files:
  created:
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/src/scrolling/scroll_wheel_simulation.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - crates/uno-theme-fluent/tests/contract/ScrollViewer.json
    - tracking/deviations/07-06-no-scroll-presenter.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json
  modified:
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/scrolling/range_base.rs
    - crates/uno-element/tests/shapes.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - .planning/REQUIREMENTS.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.Manipulations.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_ShapesMeasure_UITest.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Flyout.cs.json

key-decisions:
  - "ViewChanging is never raised: Uno's managed ScrollViewer does not raise it (recorded in the deviation)"
  - "The ScrollViewer's own PointerWheelChanged handler (registered at creation, not on Loaded as Uno's presenter does) forwards to the presenter's PointerWheelScroll; ScrollContentPresenter has no wheel handler of its own"
  - "Intermediate ViewChanged updates run on the dispatcher at Normal priority (Uno's default AsynchronousIdle UpdatesMode); UpdatesMode itself is Uno-only and not ported"
  - "The presenter's extent stays the WinUI layout half's (child desired size); the ScrollViewer computes its own extent with Uno's CalculateExtent"
  - "OnUnloaded's StopWheelMotionAndPublishFinalOffsets goes to 07-40 with the touch unload path; a dropped presenter ends its Rendering subscription on the next frame"
  - "RangeBase coercion now keeps a TemplateBinding, so the Fluent ScrollBar's Value follows VerticalOffset"

patterns-established:
  - "uno-element ScrollViewer tests use a code-built copy of the Fluent template's presenter layout; the real Fluent style is driven in uno-theme-fluent/tests/template_contract.rs"

requirements-completed: [LAYT-05, CTRL-01, CTRL-04]

estimate:
  tokens: 100000
actuals:
  tokens: 28250
  tasks: 2
  commits: 2
plan_head_before: 41e4a53c89a7a89a70509e0436b39eba1e0e790b
plan_head_after: 2b93b6f713221c3728893e2e4f6b28d884a0a096

coverage:
  - id: D1
    description: "A wheel notch over a templated ScrollViewer scrolls it 15% of the viewport through window_input and pump time, applies the offset through the layout half (content arranged at -offset), and ends with ViewChanged(IsIntermediate=false); the Rendering subscription ends"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer.rs#tracer_wheel_notch_scrolls_content_and_raises_final_view_changed"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#scroll_viewer_wheel_with_the_fluent_template_scrolls_by_a_share_of_the_viewport"
        status: pass
    human_judgment: false
  - id: D2
    description: "Read-only offset/extent/viewport/scrollable properties and ViewChanged follow Uno; wheel bubbling to an outer ScrollViewer when the inner has no room; Shift+wheel scrolls horizontally"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test scroll_viewer (18 tests)"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --lib scroll_wheel (4 ported simulation rows)"
        status: pass
    human_judgment: false
  - id: D3
    description: "ScrollViewer passes the template-contract suite (Root, ScrollContentPresenter, VerticalScrollBar, HorizontalScrollBar, ScrollBarSeparator; indicator and WithoutAnimation separator states)"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract; cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D4
    description: "No-ScrollPresenter deviation and LAYT-05 note; Given_ScrollViewer 21/71 ported (all asserting), every other row re-tagged with a reason; the three 07-06 rows in other inventories dispositioned"
    requirement: LAYT-05
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-06 (exit 0; scroll_viewer.rs 21/71 ported, 21/21 asserting)"
        status: pass
    human_judgment: false

duration: 95min
completed: 2026-12-19
---

# Phase 07 Plan 06: Managed ScrollViewer with wheel scrolling Summary

**I ported Uno's managed ScrollViewer and the managed half of ScrollContentPresenter. A mouse wheel notch now scrolls a templated ScrollViewer by 15% of its viewport. The input arrives through `window_input` as the ScrollViewer's `PointerWheelChanged`, and the 220 ms wheel curve advances on `CompositionTarget.Rendering` pump time. The offset reaches the content through the existing WinUI layout half, which arranges the content at `-offset`. The ScrollViewer's read-only properties are kept up to date, and `ViewChanged` reports the intermediate and final steps. The ScrollPresenter exclusion is recorded as a deviation and as a note on LAYT-05.**

## Performance

- **Duration:** about 95 min
- **Completed:** 2026-12-19
- **Tasks:** 2
- **Files:** 16 (7 created, 9 modified)

## Accomplishments

- **ScrollViewer** (`scrolling/scroll_viewer.rs`, from Uno's `ScrollViewer.cs`):
  - `OnApplyTemplate` resolves the `ScrollContentPresenter` part.
  - After each arrange, `UpdateDimensionProperties` writes `Viewport*`, `Extent*` (using `CalculateExtent`) and `Scrollable*` with `set_value_internal`.
  - `UpdateComputed*Scrollability` sets the presenter's `CanVerticallyScroll`/`CanHorizontallyScroll` and the `Computed*ScrollBarVisibility` properties.
  - `OnPresenterScrolled`/`RequestUpdate`/`Update` write the offsets and raise `ViewChanged`. Intermediate updates are deferred to the dispatcher.
- **Managed presenter half** (`scrolling/scroll_content_presenter_managed.rs`):
  - `Set` validates offsets against `ScrollableWidth`/`ScrollableHeight`.
  - `Updated` calls `OnPresenterScrolled`, but only when the (h, v, isIntermediate) triple changes.
  - `PointerWheelScroll` scrolls `0.15 * viewport * delta / 120`, or horizontally with Shift or a horizontal wheel. `Handled` is false when the presenter has no room left, so the notch bubbles to an outer ScrollViewer.
  - `AddWheelImpulse`/`StopWheelMotion`/`OnWheelMotionFrame` subscribe to Rendering only while the motion runs (T-07-09).
- **ScrollWheelSimulation** is ported exactly, with nanosecond pump time in place of ticks.
- **Contract and tests:**
  - `ScrollViewer.json` passes the suite.
  - A test in the uno-theme-fluent suite wheel-scrolls the real Fluent ScrollViewer and checks that the template-bound vertical ScrollBar follows.
  - 18 integration tests and 4 simulation unit tests cover the work.

## Task Commits

1. **Task 1: managed ScrollViewer with wheel scrolling:** `1240768` (feat)
2. **Task 2: wheel rows, row triage and no-ScrollPresenter deviation:** `2b93b6f` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] RangeBase coercion dropped TemplateBindings**
- **Found during:** Task 1 (the real Fluent template)
- **Issue:** `set_raw` in `range_base.rs` wrote coerced values with `set_value`, and an explicit local write stops a TemplateBinding. When the Fluent ScrollBar's `Maximum` binding went from 1 to 0 on the first layout, the coercion wrote `Value` and cut the `Value="{TemplateBinding VerticalOffset}"` binding. The vertical ScrollBar then never followed the offset.
- **Fix:** A template-bound value is now coerced with `set_template_bound`, which keeps the binding. Uno's coercion behaves the same way.
- **Files modified:** crates/uno-element/src/scrolling/range_base.rs
- **Verification:** `scroll_viewer_wheel_with_the_fluent_template_scrolls_by_a_share_of_the_viewport` asserts the bar's Value equals 30. The scroll_bar, uno-element and uno-theme-fluent suites pass.
- **Commit:** 1240768

### Plan text and scope notes

**2. [Plan text] ViewChanging**
- The plan says "ViewChanging/ViewChanged are raised as Uno's ScrollViewer does". Uno's managed ScrollViewer never raises ViewChanging, so the port does not raise it either. The deviation file records this.

**3. [Plan text] Wheel subscription site**
- Uno's presenter subscribes to `sv.PointerWheelChanged` on Loaded. Here the ScrollViewer subscribes its own handler at creation and forwards to its presenter. There is still only one wheel subscriber, and ScrollContentPresenter has no wheel handler.

**4. [Contract] Separator states**
- `ScrollBarSeparatorExpanded` animates after a 0.4 s BeginTime, and `ScrollBarSeparatorCollapsed` is empty. Neither changes a value at time zero, which is when the suite compares values. The contract therefore lists the two WithoutAnimation separator states and the three indicator states. The other two exist in the template, and 07-40 drives them. The `VerticalScrollBarVisibility=Visible` enum setter cannot be written as a `style_setters` value, so the Fluent wheel test checks it instead.

**5. [Scope] Unload during a wheel motion**
- Uno's `OnUnloaded` → `StopWheelMotionAndPublishFinalOffsets` is not ported yet; there is no element-unload hook on this path. It goes with the touch unload path in 07-40, and the `When_Unloaded_Mid_Wheel_Decay_Then_Final_Offset_Is_Published` row is tagged `awaiting:07-40`. A presenter unloaded mid-motion finishes its 220 ms curve, and a dropped one ends its subscription on the next frame.

**6. [Row triage] Other inventories**
- `When_Collapsed_Shape_In_Small_ScrollViewer` (ShapesMeasure) is ported in `tests/shapes.rs`.
- The Manipulations pinch row needs the presenter's touch direct-manipulation handoff, so it is re-tagged `awaiting:07-40`.
- The Flyout row needs the Fluent FlyoutPresenter template in a flyout test, plus ApplicationView bounds, so it is also re-tagged `awaiting:07-40`.

---

**Total deviations:** 6 (1 bug, 2 plan-text, 1 contract curation, 1 scope, 1 triage)
**Impact on plan:** No change to the plan's goal. The RangeBase fix applies to every template-bound RangeBase.

## Deferred

- To 07-40: `ChangeView`/`ScrollTo*`, the scroll bars' `Scroll` handling and materialization, the indicator and separator `GoToState` call sites, keyboard, touch/fling, `TrimOverscroll`, offset intents and unload.
- To 07-19: snap points and zoom (including Ctrl+wheel).
- To 07-25: anchoring.
- To 07-18: effective viewport updates on scroll, `BringIntoView`, the automation peer and focus.
- Not ported: the iOS/macOS immediate wheel path and the Uno-only `IsPointerWheelReversed`/`UpdatesMode`.

## Known Stubs

None.

## Threat Flags

None. T-07-09 is mitigated: the wheel motion settles on its 220 ms curve or at the extent clamp and unsubscribes from Rendering. The tracer asserts that `is_wheel_motion_running` is false after settling. T-07-SC: no packages were installed.

## Next Phase Readiness

- 07-40 can extend `scroll_content_presenter_managed::set` with `IsTouch` and animation options. It can also hook the presenter's DM handler, wire `ScrollBar.Scroll` into `ChangeView`, and add the unload stop.
- `ScrollViewer::presenter`, `ScrollViewer::is_wheel_motion_running` and `ScrollViewer::VIEW_CHANGED` are available to tests.

## Self-Check: PASSED

- Files: the 7 created files exist on disk.
- Commits: 1240768 and 2b93b6f are ancestors of HEAD.
- Gates (all pass):
  - `scroll_viewer` (18 tests), `flyout`, `shapes`, `panels_presenters` and `scroll_bar`.
  - The uno-element lib unit tests (93) and `template_contract` (5).
  - The full uno-element and uno-theme-fluent suites (1,883 passed, 0 failed) after Task 1.
  - Clippy `-D warnings` on uno-element and uno-theme-fluent, `stub-gate`, `core-purity` and `template-contract --check`.
  - `port-status --check --closed-phase 07-06`.

---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 17
subsystem: ui
tags: [scrolling, scroll-bar, automation-peer, template-contract, visual-states, ctrl-01, ctrl-04, layt-05]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-16 Thumb/RepeatButton/RangeBase and RangeBaseAutomationPeer, 07-02 data-driven template-contract suite, 07-12 port-status --closed-phase
provides:
  - ScrollBar (ScrollBar_Partial.cpp): every WinUI part, thumb drag, track/button clicks, indicator and conscious states, Scroll event with ScrollEventType
  - ScrollBarAutomationPeer (RangeBaseAutomationPeer base, control type ScrollBar)
  - Thumb's ScrollBar branch of OnPointerPressed (IsIgnoringUserInput, pen ManipulationMode cache)
  - VSM conversion of Setter.Target text values against the resolved property
  - ScrollBar.json template contract and a real-Fluent drag test; Given_ScrollBar inventory
affects: [07-06 ScrollViewer, 08 Slider]

tech-stack:
  added: []
  patterns:
    - "Template-part event handlers find their control through uno_props::namescope::templated_parent(sender); tokens kept to detach on re-template"
    - "RangeBase subclasses keep their own state in RangeBaseData::subclass (with_subclass_data), since ControlData::extra holds RangeBaseData"
    - "Host settings WinUI reads from DXamlCore (AutoHideScrollBars, IsAnimationEnabled) are thread-local switches on the control"

key-files:
  created:
    - crates/uno-element/src/scrolling/scroll_bar.rs
    - crates/uno-element/src/scrolling/scroll_bar_automation_peer.rs
    - crates/uno-element/tests/scroll_bar.rs
    - crates/uno-theme-fluent/tests/contract/ScrollBar.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/Given_ScrollBar.cs.json
  modified:
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/scrolling/range_base.rs
    - crates/uno-element/src/scrolling/thumb.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-theme-fluent/tests/template_contract.rs

key-decisions:
  - "ScrollBar has no timers of its own in WinUI: the Expanded/Collapsed delays are the template's BeginTime/transitions. ChangeVisualState is ported as is; the plan's 'WinUI timers on DispatcherQueueTimer' does not exist upstream. The only pump-driven repeat is RepeatButton's"
  - "ViewportSize has no OnPropertyChanged2 case in WinUI; a new size applies on the next UpdateTrackLayout. The port and its test keep that"
  - "DXamlCore::ShouldUseDynamicScrollbars / IsAnimationEnabled are ScrollBar::set_auto_hide_scroll_bars / set_animations_enabled (thread-local, default true)"
  - "A wrongly typed part counts as missing (strict TemplatePartMissing) instead of failing OnApplyTemplate as WinUI's CopyTo would (T-07-23)"
  - "ScrollBarAutomationPeer::ChildIsAcceptable is not overridden: rejecting a non-Visible root is the element peer's own collapsed check"
  - "The five Given_ScrollBar rows built on Uno's ScrollBarExtensions.IsTouchThumbDragEnabled are n/a (Uno-only opt-in); the WinUI-default touch row is ported"

patterns-established:
  - "Fluent templates whose VisualState setters carry text values (Value=\"True\") now apply: resolve_setters converts Str against the target property with uno_binding::default_value_converter"

requirements-completed: [CTRL-01, CTRL-04, LAYT-05]

estimate:
  tokens: 120000
actuals:
  tokens: 25771
  tasks: 3
  commits: 3
plan_head_before: c456ca5da3e7fc6ee6b43ee3befbcbf0933362a5
plan_head_after: 6c41714a3024d8e81f689e392de6e6a8d60b5121

coverage:
  - id: D1
    description: "ScrollBar resolves every WinUI part, drags the thumb (Value proportional to track minus buttons minus thumb, Scroll(ThumbTrack) then Scroll(EndScroll)), sizes thumbs from ViewportSize/MinHeight, swaps roots on Orientation, survives a template with no parts"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_bar.rs#tracer_dragging_the_vertical_thumb_changes_value_and_raises_thumb_track"
        status: pass
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/template_contract.rs#scroll_bar_thumb_drag_with_the_fluent_template_raises_thumb_track"
        status: pass
    human_judgment: false
  - id: D2
    description: "Small/Large Increment/Decrement through RepeatButton clicks and pump-time repeats, indicator modes (Mouse/Touch/NoIndicator, auto-hide off, Block/Reset), Expanded/Collapsed(-WithoutAnimation), Disabled"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test scroll_bar (14 tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "ScrollBarAutomationPeer: RangeBaseAutomationPeer subclass, ScrollBar control type, orientation, name fallback, UIA part names, walk skips the collapsed root"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_bar.rs#scroll_bar_automation_peer_reports_scroll_bar_and_orientation"
        status: pass
    human_judgment: false
  - id: D4
    description: "ScrollBar passes the template-contract suite (16 parts, 9 states, 3 style setters); Given_ScrollBar 4/9 ported (all asserting), 5 n/a"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-17 (scroll_bar.rs 4/9 ported, 4/4 asserting)"
        status: pass
    human_judgment: false

duration: 75min
completed: 2026-12-19
---

# Phase 07 Plan 17: ScrollBar Summary

**I ported ScrollBar from ScrollBar_Partial.cpp. It wires every template part and drags its thumb into `Scroll(ThumbTrack)` and `Scroll(EndScroll)`. Track clicks and the small-change buttons page and step `Value`, and the indicator and conscious states follow `ChangeVisualState`. It comes with ScrollBarAutomationPeer, a Fluent template contract, a drag test against the real Fluent template and the Given_ScrollBar rows.**

## Performance

- **Duration:** about 75 min
- **Completed:** 2026-12-19
- **Tasks:** 3
- **Files:** 10 (5 created, 5 modified)

## Accomplishments

- **Template parts.** `scrolling/scroll_bar.rs` resolves all 16 WinUI parts. A missing part, or one of the wrong type, turns its feature off and records a strict `TemplatePartMissing`. When a template is replaced, the handlers on the old parts are detached. Each part has `IgnoreTouchInput` set and gets the `UIA_SCROLLBAR_*` automation name.
- **Thumb drag and track layout.** The thumb drag, `UpdateTrackLayout`, `UpdateIndicatorLengths` (layout-rounded, at least `MinHeight`, every thumb collapsed when one does not fit) and `GetRepeatButtonsLength` are ported as written. So are `GetTrackLength`, including the actual-size-as-extent guard that 07-06 will use.
- **Buttons, input and states.** Small and Large Increment/Decrement run from the RepeatButton `Click` and repeat on the pump timer. The pointer and gesture overrides, the IsEnabled and Visibility handling, and `Block/ResetBlockIndicatorFromShowing` are ported. So is the three-group `ChangeVisualState`.
- **Thumb.** The ScrollBar branch of `OnPointerPressed` is ported: a ScrollBar that ignores user input blocks the drag, and the pen ManipulationMode cache is restored on release, capture loss and cancel.
- **Automation peer.** `ScrollBarAutomationPeer` covers the class name, control type, orientation, clickable point, `IsContentElement` and the name fallback. The RangeValue pattern is inherited.
- **Contract and tests.** `ScrollBar.json` passes the suite. A new test in the uno-theme-fluent contract suite drags the real Fluent ScrollBar.

## Task Commits

1. **Task 1: ScrollBar parts and thumb dragging:** `453270a` (feat)
2. **Task 2: track, buttons, indicators and states:** `4ecd517` (feat)
3. **Task 3: ScrollBarAutomationPeer and the Given_ScrollBar rows:** `6c41714` (feat)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] VisualState setters with text values were silently dropped**
- **Found during:** Task 1 (the real Fluent template)
- **Issue:** The XAML loader keeps a `Setter.Target` setter's value as text until the target resolves (object_writer.rs:846), but `resolve_setters` handed the text straight to `set_animated_value`. A text value such as `Value="True"` for `IsHitTestVisible`, or `Value="1"` for `Opacity`, then failed without any error. As a result the Fluent `MouseIndicator` state never made `VerticalRoot`/`HorizontalRoot` hit-testable, and the mouse could not reach the ScrollBar.
- **Fix:** `setter_value_for` converts text against the resolved property with `uno_binding::default_value_converter` (WinUI's `CSetter::ResolveValueUsingProperty`). It leaves the text alone for string properties and when the conversion fails.
- **Files modified:** crates/uno-element/src/visual_state_manager.rs
- **Verification:** The Fluent drag test asserts that `VerticalRoot.IsHitTestVisible` is true. The full uno-element and uno-theme-fluent suites pass (1,942 tests across uno-element, uno-theme-fluent and uno-props).
- **Commit:** 453270a

**2. [Rule 3 - Blocking] RangeBaseData gained a subclass slot**
- **Issue:** RangeBase stores its state in `ControlData::extra`, so there was nowhere to keep ScrollBar's own state.
- **Fix:** Added `RangeBaseData::subclass`, `with_subclass_data` and `RangeBase::create_with_subclass_data` (pub(crate)).
- **Commit:** 453270a

**3. [Plan text] No WinUI timers for Expanded/Collapsed**
- The plan describes "WinUI's timers on the pump-driven DispatcherQueueTimer". ScrollBar_Partial.cpp has no timer: the delays are storyboard BeginTimes in the template. I ported the state logic exactly. The only pump-driven repeat is RepeatButton's, and `small_change_buttons_step_value_and_repeat_on_pump_time` covers it.

**4. [Plan text] Fluent styling in uno-element tests**
- uno-element cannot depend on the Fluent corpus, because uno-theme-fluent depends on uno-element. The uno-element tests therefore use a code-built copy of the Fluent template (same part names, layout and state groups). The tracer drag also runs against the real Fluent style in `uno-theme-fluent/tests/template_contract.rs`.

**5. [Contract] State order in ScrollBar.json**
- The suite compares values at time zero with transitions off. ScrollBar's storyboards have delays, and in the Light theme several of its brushes resolve to the same colours. The listed state order therefore makes each `GoToState` change a value, and the reasons are written in `notes`. All 9 WinUI states are listed. Fluent has no PointerOver state, so it is not listed.

---

**Total deviations:** 5 (1 bug, 1 blocking, 2 plan-text, 1 contract curation)
**Impact on plan:** None on scope. The VSM fix applies to every Fluent template whose state setters carry text values.

## Deferred

- WinUI's internal `ThumbDragStarted`/`ThumbDragCompleted` events on ScrollBar are left to 07-06 ScrollViewer, their only consumer.
- `StoreLayoutCycleWarningContext` (layout-cycle debug logging) is not ported. It is diagnostics only.

## Known Stubs

None.

## Threat Flags

None. T-07-23 is mitigated: missing or wrongly typed parts are recorded in strict mode and disable their feature, and `a_template_without_parts_degrades_without_panicking` covers this. T-07-SC: no packages were installed.

## Next Phase Readiness

- 07-06 ScrollViewer can host two ScrollBars. Use `ScrollBar::set_is_ignoring_user_input`, `start_use_of_actual_size_as_extent`/`stop_use_of_actual_size_as_extent`, `adjust_drag_value`, `block_indicator_from_showing` and `element_*_template`, and listen for `Scroll` with `ScrollEventArgs`.

## Self-Check: PASSED

- Files: all 5 created files exist on disk.
- Commits: 453270a, 4ecd517 and 6c41714 are ancestors of HEAD.
- Gates: scroll_bar (14 tests), template_contract (4 tests, including the ScrollBar contract and the Fluent drag), the full uno-element, uno-theme-fluent and uno-props suites (1,942 passed, 0 failed), workspace clippy -D warnings, stub-gate, core-purity, template-contract --check, and port-status --check --closed-phase 07-17 all pass.

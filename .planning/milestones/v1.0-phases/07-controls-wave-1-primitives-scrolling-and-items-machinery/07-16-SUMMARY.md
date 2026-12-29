---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 16
subsystem: ui
tags: [scrolling, thumb, repeat-button, range-base, automation-peer, template-contract, ctrl-01, ctrl-04, a11y-01]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-02 data-driven template-contract suite, 07-10 scrolling family registry, 07-12 port-status --closed-phase, 07-15 pattern providers / event sink / ButtonBaseAutomationPeer
provides:
  - Thumb (drag events, capture, CancelDrag, CommonStates/FocusStates) and its generic.xaml default style registered in code
  - RepeatButton (pump-driven DispatcherQueueTimer repeats, ClickMode Press, PointerFocused focus state)
  - RangeBase (CRangeBase::SetValue coercion, NaN/inf rejection, ValueChanged, RangeBaseOverrides)
  - ThumbAutomationPeer, RepeatButtonAutomationPeer (Invoke), RangeBaseAutomationPeer (RangeValue + PropertyChanged events)
  - ClassVTable::coerce_value slot (uno-props) and ButtonBaseOverrides (OnClick / ChangeVisualState virtuals)
  - Thumb.json and RepeatButton.json template contracts; RangeBaseTests inventory (5/5 ported)
affects: [07-17 ScrollBar, 07-06 ScrollViewer, 08 Slider/ProgressBar, 08-02 Button]

tech-stack:
  added: []
  patterns:
    - "Value-rewriting class SetValue overrides go in ClassVTable::coerce_value (runs after validation, before the store mutates, nearest hook on the chain)"
    - "Virtual ButtonBase members (OnClick, ChangeVisualState) dispatch through ButtonBaseOverrides on the subclass overrides slot"
    - "A subclass reuses ButtonBase class handlers by registering its own wrappers that call button.rs's pub(crate) handlers first"
    - "Controls without a Fluent style register a code-built port of their generic.xaml style on first create (ContentControl precedent)"

key-files:
  created:
    - crates/uno-element/src/scrolling/thumb.rs
    - crates/uno-element/src/scrolling/thumb_automation_peer.rs
    - crates/uno-element/src/scrolling/repeat_button.rs
    - crates/uno-element/src/scrolling/repeat_button_automation_peer.rs
    - crates/uno-element/src/scrolling/range_base.rs
    - crates/uno-element/src/scrolling/range_base_automation_peer.rs
    - crates/uno-element/tests/scroll_primitives.rs
    - crates/uno-theme-fluent/tests/contract/Thumb.json
    - crates/uno-theme-fluent/tests/contract/RepeatButton.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Primitives/RangeBase/RangeBaseTests.cs.json
    - tracking/deviations/07-16-thumb-generic-style.md
    - tracking/deviations/07-16-repeat-button-delay-validation.md
  modified:
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/pointer.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/property_system.rs

key-decisions:
  - "CRangeBase::SetValue needs to store a different value than requested; validate_set cannot do that, so uno-props gained a ClassVTable::coerce_value slot (EMPTY-defaulted, applied on local, internal and style-level writes)"
  - "Dependent RangeBase writes (SetDoubleValueHelper) go to the property's current base source and bypass coercion through a thread-local depth guard"
  - "RepeatButton Delay default is 500 ms (WinUI metadata), not the 250 ms the plan text assumed; Interval 33 ms"
  - "Thumb default style is generic.xaml's, registered in code on first Thumb create; its Thumb* theme brushes are not vendored and stay unresolved"
  - "Thumb.json lists Normal/PointerOver/Pressed only: generic.xaml's Disabled state is empty, so the suite's state-change check cannot see it"
  - "RangeBaseTests' Slider/ProgressBar rows run against RangeBase directly (the coercion they exercise is RangeBase's); the markup row writes the three properties in each attribute order"

patterns-established:
  - "coerce_value for any control whose WinUI core SetValue clamps or rewrites (ScrollBar/Slider inherit RangeBase's)"
  - "ButtonBaseOverrides for the Phase 8 button family (ToggleButton/CheckBox ChangeVisualState, Button OnClick)"

requirements-completed: [CTRL-01, CTRL-04, LAYT-05]

actuals:
  tokens: 31516
  tasks: 3
  commits: 3
plan_head_before: 4e73e54d016deef15c358bd2a88cd0db75f82959
plan_head_after: f1ae5963f366b6cacfc88531f131d6914a23e221

coverage:
  - id: D1
    description: "Thumb drags through window_input: DragStarted/DragDelta/DragCompleted with WinUI args, capture, CancelDrag, disable mid-drag, IgnoreTouchInput; Normal/PointerOver/Pressed/Disabled and Focused/Unfocused"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_primitives.rs#tracer_dragging_a_templated_thumb_raises_drag_events_and_visits_pressed"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test scroll_primitives (thumb_*, cancel_drag_*, disabling_*, ignore_touch_*)"
        status: pass
    human_judgment: false
  - id: D2
    description: "RepeatButton clicks on press, after Delay and every Interval of pump time, stops on release or when the pointer leaves; ClickMode.Press local default; Delay/Interval validation; PointerFocused"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_primitives.rs#holding_a_repeat_button_clicks_on_press_then_after_delay_and_every_interval_of_pump_time"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test button"
        status: pass
    human_judgment: false
  - id: D3
    description: "RangeBase coercion as CRangeBase::SetValue (uncoerced value, contracting/expanding order), NaN/inf rejected, WinUI defaults, ValueChanged, overridables; Uno RangeBaseTests 5/5 ported"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_primitives.rs#is_range_value_kept_between_max_and_min"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-16 (range_base.rs 5/5 ported, 5/5 asserting)"
        status: pass
    human_judgment: false
  - id: D4
    description: "ThumbAutomationPeer, RepeatButtonAutomationPeer (Invoke -> Click + InvokePatternOnInvoked, ElementNotEnabled when disabled), RangeBaseAutomationPeer (RangeValue getters, validated SetValue, PropertyChanged events) via on_create_automation_peer"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_primitives.rs#repeat_button_peer_invoke_pattern_clicks_and_raises_invoked"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_primitives.rs#range_base_value_changes_raise_range_value_property_changed_events"
        status: pass
    human_judgment: false
  - id: D5
    description: "Thumb and RepeatButton pass the data-driven template-contract suite"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract"
        status: pass
      - kind: other
        ref: "cargo xtask template-contract --check"
        status: pass
    human_judgment: false

duration: 45min
completed: 2026-12-19
---

# Phase 07 Plan 16: Scroll primitives (Thumb, RepeatButton, RangeBase) Summary

**Thumb, RepeatButton and RangeBase ported from WinUI with their automation peers and template contracts. Thumb drags through `window_input`, RepeatButton repeats on the pump-driven dispatcher timer, and RangeBase coerces values exactly as `CRangeBase::SetValue` does, through a new `ClassVTable::coerce_value` slot.**

## Performance

- **Duration:** about 45 min
- **Completed:** 2026-12-19T09:21Z
- **Tasks:** 3
- **Files:** 17 (12 created, 5 modified)

## Accomplishments

- `scrolling/thumb.rs` ports Thumb_Partial.cpp. It raises DragStarted, DragDelta and DragCompleted with WinUI's args, mapping positions through the parent's inverse transform, which is fixed at the press. It captures the pointer and supports CancelDrag. Disabling the thumb mid-drag completes the drag. It also supports IgnoreTouchInput and drives the CommonStates and FocusStates. generic.xaml's default Thumb style is registered in code.
- `scrolling/repeat_button.rs` ports RepeatButton_Partial.cpp. A `DispatcherQueueTimer` on pump time fires first after `Delay` and then every `Interval`. ClickMode Press is set locally on Initialize. The focus states include PointerFocused, and `OnClick` raises `InvokePatternOnInvoked` before `Click`. Each pointer override calls the ButtonBase class handler first.
- `scrolling/range_base.rs` ports RangeBase_Partial.cpp and core RangeBase.cpp. NaN and infinity are rejected before anything is stored. Maximum/LargeChange default to 1 and SmallChange to 0.1. Coercion keeps the uncoerced value, and contracting and expanding ranges write in WinUI's order. It also has ValueChanged and the `RangeBaseOverrides` overridables.
- Three peers are created through `on_create_automation_peer` and dispatched through 07-15's pattern layer: ThumbAutomationPeer (control type Thumb), RepeatButtonAutomationPeer (Invoke) and RangeBaseAutomationPeer (RangeValue). RangeBase raises the RangeValue Value, Minimum and Maximum PropertyChanged events when a listener exists.
- Added `Thumb.json` and `RepeatButton.json` contracts. The Uno `RangeBaseTests` are ported: 5 of 5 rows, all asserting.

## Task Commits

1. **Task 1: Tracer, Thumb drag events and visual states:** `7806bfa` (feat)
2. **Task 2: RepeatButton repeat timing and RangeBase coercion:** `1592dd8` (feat)
3. **Task 3: Thumb, RepeatButton and RangeBase automation peers:** `f1ae596` (feat)

## Files Created/Modified

- `crates/uno-element/src/scrolling/{thumb,repeat_button,range_base}.rs`: the three controls
- `crates/uno-element/src/scrolling/{thumb,repeat_button,range_base}_automation_peer.rs`: their peers
- `crates/uno-element/src/scrolling/mod.rs`: registers RangeBase (394), RepeatButton (396) and Thumb (406) in the family slice
- `crates/uno-element/src/button.rs`: `ButtonBaseOverrides` (virtual OnClick and ChangeVisualState), `on_click_base`, and the pointer handlers exposed as `pub(crate)`. Button's behaviour is unchanged.
- `crates/uno-element/src/pointer.rs`: `invert_matrix` is now `pub(crate)`, for Thumb's fixed press transform
- `crates/uno-props/src/{class_vtable,property_system}.rs`: the `coerce_value` slot, applied on local, internal and style writes
- `crates/uno-element/tests/scroll_primitives.rs`: 20 tests
- `crates/uno-theme-fluent/tests/contract/{Thumb,RepeatButton}.json`
- `tracking/upstream-tests/.../RangeBase/RangeBaseTests.cs.json` and two deviation files

## Decisions Made

See `key-decisions` in the frontmatter. The main one is the `coerce_value` slot. WinUI's `CRangeBase::SetValue` stores a different value from the one requested, and the plan's `validate_set` hook can only accept or reject a write. The ClassVTable doc says a new slot belongs in that one file, so I added one there.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added `ClassVTable::coerce_value` to uno-props**
- **Found during:** Task 2
- **Issue:** RangeBase coercion needs the stored value replaced (Value clamped, contracting Maximum raised to Minimum). `validate_set` only accepts or rejects.
- **Fix:** Added a new EMPTY-defaulted slot that runs after validation and before the store mutates. It takes the nearest hook on the chain, and every ClassVTable literal already uses `..EMPTY`.
- **Files modified:** crates/uno-props/src/class_vtable.rs, crates/uno-props/src/property_system.rs
- **Verification:** uno-props tests, the full uno-element suite, workspace clippy and the RangeBase tests all pass.
- **Committed in:** 1592dd8

**2. [Rule 3 - Blocking] Thumb default style registered in code**
- **Found during:** Task 1
- **Issue:** The Fluent corpus has no Thumb style; WinUI's is in generic.xaml, which is not vendored. Without a template, neither the tracer test nor the contract suite can run.
- **Fix:** Ported generic.xaml:7401-7468 in code into the framework generic dictionary (the ContentControl precedent). The unresolved Thumb* theme brushes are recorded in `tracking/deviations/07-16-thumb-generic-style.md`.
- **Committed in:** 7806bfa

**3. [Rule 1 - Plan text] RepeatButton Delay default**
- The plan said 250 ms. WinUI's metadata (`DefaultValue::I32(500)`) is used, and the test computes the expected clicks from the configured Delay and Interval.

**4. [Rule 2 - Correctness] RepeatButton Delay/Interval rejected before store**
- WinUI fails the set after storing. The port rejects it in `validate_set` (`tracking/deviations/07-16-repeat-button-delay-validation.md`).

**5. Test template background**
- A default-styled Thumb has no brushes, because ThumbBackground is not vendored. That leaves it not hit-testable, so the uno-element tests set a local Background. The real brush would do the same job.

---

**Total deviations:** 5 (2 blocking, 1 plan-text, 1 correctness, 1 test setup)
**Impact on plan:** No scope change. The `coerce_value` slot is a shared uno-props addition that later range controls reuse.

## Deferred (documented in module headers)

- Thumb: the Slider branch of OnPointerPressed (Phase 8), the ScrollBar branch (`IsIgnoringUserInput`) and the pen ManipulationMode cache, which arrive with 07-17's ScrollBar.
- RepeatButton: keyboard-driven repeats need ButtonBase keyboard activation (Phase 8 Button). The Space flag is already ported.
- RangeBaseAutomationPeer: the MediaTransportControls value-event throttling (it needs a wall clock).

## Known Stubs

None.

## Threat Flags

None. T-07-22 is mitigated: NaN and infinity are rejected in `validate_set` and in RangeValue.SetValue (InvalidArgument), and coercion keeps Minimum <= Value <= Maximum. T-07-SC: no packages were installed.

## Next Phase Readiness

- 07-17 ScrollBar can derive from `RangeBase::create_with_vtable` and `RangeBaseAutomationPeer::class_vtable`. It can use `Thumb::set_ignore_touch_input` and `RepeatButton::set_ignore_touch_input`, then add its own `IsIgnoringUserInput` hook in Thumb's press handler.

## Self-Check: PASSED

- Files: all 12 created files exist on disk.
- Commits: 7806bfa, 1592dd8 and f1ae596 are ancestors of HEAD.
- Gates: scroll_primitives (20 tests), button, automation, the full uno-element suite, uno-props, template_contract, template-contract --check, stub-gate, core-purity, workspace clippy -D warnings, corpus-unknowns, and port-status --check --closed-phase 07-16 all pass.

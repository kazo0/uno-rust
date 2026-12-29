---
phase: 04-styling-templating-animation-and-binding
plan: 11
subsystem: ui-core
tags: [rust, uno-element, uno-props, uno-anim, visual-state-manager, visual-transition, state-trigger, adaptive-trigger, custom-vsm]
status: complete
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: set_animated_value/clear_animated_value + diagnostics sink + set_value_internal (04-01), storyboard engine + handoff registry (04-03), Setter/SetterBaseCollection (04-08), theme animations (04-09), ControlTemplate/TemplateContext/template namescope + Control enter hook (04-10)
provides:
  - uno_element::visual_state_manager::VisualStateManager (go_to_state, go_to_state_core, go_to_state_core_default, go_to_element_state_core_default, set/get visual_state_groups, set/get custom_visual_state_manager)
  - uno_element::visual_state::VisualState, visual_state_group::{VisualStateGroup, VisualStateChangedEventArgs}, visual_transition::VisualTransition
  - uno_element::dynamic_transition_storyboard_generator (generated transition storyboards)
  - uno_element::{state_trigger_base::StateTriggerBase, state_trigger::StateTrigger, adaptive_trigger::AdaptiveTrigger} and the trigger engine
  - ClassVTable::{go_to_state_core, go_to_element_state_core} slots + find_* helpers
  - uno_anim::{lookup_target, release_animation_on_property, has_animation_on_property}, Storyboard::{begin_with_first_frame, complete, duration_seconds}
  - content_root::window_size_for + window-size change re-evaluation
  - crates/uno-element/tests/visual_state_manager.rs (38 tests)
affects: [04-12, 04-13, 04-14]

estimate:
  tokens: 80000
  tasks: 3
actuals:
  tokens: 40564
  tasks: 3
  commits: 3
plan_head_before: a8dd91db90a8b38026b9d425d57b54074f53e239
plan_head_after: d42ca0ad88af3186302587628723f390cc3346bd

tech-stack:
  added: []
  patterns:
    - per-group VisualStateGroupContext in VisualStateGroup class data (current, active storyboards, active setters, pending transition, trigger selection)
    - VSM setters resolve Target "Name.Property" through namescope::find_name from the template root and write set_animated_value after releasing the property's animation
    - transition Completed callbacks carry a token context mapped to a weak group (no owned pointer), like the 04-09 PointerUp links
    - custom VSM and GoToElementStateCore are ClassVTable fn-pointer slots found through the base chain
    - trigger hosts are a thread-local weak list re-evaluated on trigger and window-size changes

key-files:
  created:
    - crates/uno-element/src/visual_state.rs
    - crates/uno-element/src/visual_state_group.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/visual_transition.rs
    - crates/uno-element/src/dynamic_transition_storyboard_generator.rs
    - crates/uno-element/src/state_trigger_base.rs
    - crates/uno-element/src/state_trigger.rs
    - crates/uno-element/src/adaptive_trigger.rs
    - crates/uno-element/tests/visual_state_manager.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/VisualStateManagerTests/Given_VisualStateGroup_FindTransition.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/VisualStateManagerTests/Given_GoToStateCoreOverride.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_AdaptiveTrigger.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.UnitTests.cs.json
  modified:
    - crates/uno-props/src/class_vtable.rs, crates/uno-props/src/lib.rs
    - crates/uno-anim/src/{animation,storyboard,lib}.rs
    - crates/uno-element/src/{control,content_root,activation,lib}.rs
    - api/sources/overrides.json, api/model/uno-api.json, crates/uno-meta/src/generated.rs, bindings/c/uno.h
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs.json

key-decisions:
  - "Transition choice follows WinUI CVisualStateManager::GetTransition (From match 1 point, To match 2, case-insensitive, a transition naming another state of the group is skipped, default transition as fallback). This contradicts Uno's FindTransition on one row (From-only vs To-only): the WinUI result is asserted (D-02, WinUI wins)"
  - "Event order follows the actuator: storyboards start and setters apply, then CurrentStateChanging (OnBeginTransitionToState), then CurrentState + CurrentStateChanged (OnCompleteTransitionToState) — immediately for a zero-duration change, after the transition storyboards complete otherwise"
  - "VisualStateGroups attached property patched to value_type object in the API model (IDL IVector<VisualStateGroup>; XamlOM's internal VisualStateGroupCollection could not hold a value). The groups are stored as a DependencyObjectCollection; States/Transitions/StateTriggers/Setters live in class data"
  - "CustomVisualStateManager intercepts every GoToState on its root (found or not) through ClassVTable::go_to_state_core; otherwise the template root's go_to_element_state_core runs (FrameworkElement.GoToElementStateCore, needed by Uno's Given_GoToStateCoreOverride)"
  - "State triggers follow WinUI's VariantMap: one item per trigger (a state with several triggers is selected when any qualifies), stable sort extensible > MinWindowWidth > MinWindowHeight, first qualified wins, nothing qualified resets the group to no state; initial evaluation without transitions"
  - "AdaptiveTrigger minimums default to -1 (unset, AdaptiveTrigger.h) through a default_value hook; an AdaptiveTrigger with neither minimum never qualifies (empty MultiQualifier)"
  - "VSM storyboards start with their first frame applied synchronously (AttemptStartStoryboard: BeginPrivate + ZeroSeekAlignedToLastTick) via the new Storyboard::begin_with_first_frame"

requirements-completed: [TMPL-04]

coverage:
  - id: D1
    description: "GoToState on template-root groups: ordinal names, missing state returns false with nothing raised (strict VisualStateMissing), setters at animation precedence applied/reverted, state storyboard with synchronous first frame, Changing then Changed"
    requirement: TMPL-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#go_to_state_setters_at_animation_precedence"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#go_to_state_missing_state_returns_false_and_raises_nothing"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#go_to_state_raises_changing_then_changed"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#go_to_state_starts_state_storyboard_with_first_frame_and_stops_it_on_leave"
        status: pass
    human_judgment: false
  - id: D2
    description: "VisualTransition choice, non-zero transitions deferring the destination, dynamic storyboard generation, current-state snap-to-end"
    requirement: TMPL-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs (5 Given_VisualStateGroup_FindTransition rows)"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#transition_without_storyboard_generates_one_from_the_setters"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#when_go_to_state_current_state_without_transitions_during_transition"
        status: pass
    human_judgment: false
  - id: D3
    description: "CustomVisualStateManager through the go_to_state_core slot; GoToElementStateCore override"
    requirement: TMPL-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#when_custom_manager_then_use_it"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#when_inner_go_to_state"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#go_to_state_core_override_on_template_root_intercepts"
        status: pass
    human_judgment: false
  - id: D4
    description: "StateTrigger/AdaptiveTrigger evaluation on Control enter, trigger property change and window-size change"
    requirement: TMPL-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs (8 Given_AdaptiveTrigger rows)"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#state_trigger_is_active_selects_state_on_enter_and_outranks_adaptive_triggers"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/visual_state_manager.rs#when_using_state_trigger"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask port-status --check --test-log target/test.log (visual_state_manager.rs 18/18, adaptive_trigger.rs 8/8 passing)"
        status: pass
    human_judgment: false

duration: ~2.5 h
completed: 2026-12-17
---

# Phase 4 Plan 11: VisualStateManager Summary

**TMPL-04 delivered: `VisualStateManager.GoToState` over code-built template groups with setters at animation precedence, state storyboards, WinUI-scored `VisualTransition`s (including generated transition storyboards), `CurrentStateChanging`/`CurrentStateChanged`, `CustomVisualStateManager` and `GoToElementStateCore` interception, and `StateTrigger`/`AdaptiveTrigger` evaluation on enter, trigger change and window resize. 38 tests, 26 of them ported Uno rows.**

## Performance

- **Duration:** about 2.5 h
- **Tasks:** 3
- **Files modified:** 28 (14 created, 14 modified)
- **Commits:** 3

## Accomplishments

- `visual_state.rs`, `visual_state_group.rs`: `VisualState` (Name, Setters, StateTriggers, Storyboard) and `VisualStateGroup` (States, Transitions, read-only `CurrentState`, both events through the direct-event raise, which snapshots handlers and re-checks each registration, T-04-32). The group carries WinUI's `VisualStateGroupContext`.
- `visual_state_manager.rs`: `go_to_state` (custom VSM, then `GoToElementStateCore`, then the standard flow), `go_to_state_private` (`GoToStateOptimizedImpl`: same state → snap to end + re-apply setters without transitions), `change_visual_state` (`ChangeVisualState`: transition choice, dynamic storyboard, deferred destination, smooth-handoff stop order, setter clearing except re-set or animation-owned properties), transition completion through tokenised Completed callbacks, and the trigger engine.
- `visual_transition.rs` + `dynamic_transition_storyboard_generator.rs`: `VisualTransition` members, `IsZeroDuration`, `GetTransition` scoring, and the generator (to/from animations for double/colour/point animations and setters; dependent properties get a zero duration).
- `state_trigger_base.rs`, `state_trigger.rs`, `adaptive_trigger.rs`: triggers with WinUI's qualifier semantics.
- `control.rs`: the enter hook ends with `InitializeStateTriggers(force)`; a template applied while live initialises triggers before its TemplateBindings refresh (framework.cpp:1211-1217). `content_root.rs`: `window_size_for` and re-evaluation on `set_size`.
- `class_vtable.rs`: `go_to_state_core` and `go_to_element_state_core` slots with `find_*` helpers.
- `uno-anim`: `lookup_target`, `release_animation_on_property` (a setter takes the property from its animation, VisualStateSetterHelper.cpp:134-143), `has_animation_on_property`, `Storyboard::{begin_with_first_frame, complete, duration_seconds}`.

## Task Commits

1. **Task 1: Tracer — GoToState applies setters at animation precedence and raises both events** - `233bfbc` (feat)
2. **Task 2: VisualTransitions, dynamic generation and CustomVisualStateManager** - `1429d4c` (feat)
3. **Task 3: StateTriggers, AdaptiveTrigger and enter-time initialisation** - `d42ca0a` (feat)

## Tracker

| Inventory | Rows | Disposition |
|---|---|---|
| Given_VisualStateGroup_FindTransition | 5 | ported (one adapted to the WinUI result, see deviation 1) |
| Given_GoToStateCoreOverride | 1 | ported |
| Given_VisualStateManager.UnitTests | 8 | ported (adapted: groups on the template root, setters target it as "control") |
| Given_VisualStateManager | 4 | ported (When_GoToState_Current_State.xaml translated to code) |
| Given_VisualStateManager | 6 | `awaiting:phase6:xaml` (XAML pages; 2 of them need bindings in setters/animation values) |
| Given_VisualStateManager | 3 | `awaiting:phase7:controls` (SelectorItem rows) |
| Given_VisualStateManager | 1 | `awaiting:04-13:content-template-realisation` (When_StateTriggers_Evaluated_Before_First_Layout: UserControl realised by a ContentTemplate) |
| Given_AdaptiveTrigger | 8 | ported (adapted: Uno's Border hosts become a control's template root) |
| Given_AdaptiveTrigger | 5 | `n/a:uno-internal-api` (`AdaptiveTrigger.SetWindowSizeOverride`) |
| Given_ThemeResource | 10 | `awaiting:04-11:vsm` → `awaiting:phase6:xaml` (all use XAML pages) |

`Given_VisualStatesHelper` (ListViewItem state-name helper) is Phase 7 control behaviour and is not cited.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - WinUI wins] Transition choice order**
- **Found during:** Task 2
- **Issue:** The plan (from Uno's FindTransition tests) says From-only beats To-only. WinUI `CVisualStateManager::GetTransition` scores From 1 and To 2, so To-only wins; it also compares case-insensitively, skips transitions naming other states and falls back to the default transition.
- **Fix:** Ported WinUI's scoring; `when_no_perfect_match_a_from_only_transition_takes_priority_over_a_to_only_transition` asserts the WinUI result with a comment. The other four Uno rows agree with WinUI.
- **Files modified:** `crates/uno-element/src/visual_transition.rs`, `crates/uno-element/tests/visual_state_manager.rs`
- **Commit:** `1429d4c`

**2. [Rule 1 - WinUI order] CurrentStateChanging after the state's storyboards/setters start**
- **Found during:** Task 1
- **Issue:** The plan's truth lists "raises CurrentStateChanging, applies the transition, applies setters ...". WinUI's actuator starts the storyboards and applies the setters first, then `BeginTransitionToState` raises Changing, then `CompleteTransitionToState` sets CurrentState and raises Changed.
- **Fix:** WinUI order; both events still fire in order, and Changed waits for a non-zero transition.
- **Commit:** `233bfbc`

**3. [Rule 3 - Blocking] VisualStateGroups could not hold a value**
- **Found during:** Task 1
- **Issue:** The model typed the attached property as `Microsoft.UI.Xaml.Internal.VisualStateGroupCollection` (VALUE_KIND_NAMED), so every write returned `TypeMismatch` (04-10's `TemplateContext::set_visual_state_groups` had the same latent problem).
- **Fix:** `set_member` patch in `overrides.json` (value_type `object`, citing the IDL's `IVector<VisualStateGroup>`); regenerated the model, `generated.rs` and `uno.h` (fingerprint only). `api-gen check` and `capi-header-check` pass.
- **Commit:** `233bfbc`

**4. [Rule 2 - Missing Critical] uno-anim seams**
- **Found during:** Task 1/2
- **Issue:** A VSM setter must take the property from the running animation (`ReleaseControlOfTarget`), VSM storyboards apply their first frame synchronously, `SnapToEnd` completes and stops infinite storyboards, `IsZeroDuration` needs a storyboard duration, and the generator needs an animation's target before Begin. None of these were public.
- **Fix:** `release_animation_on_property`, `has_animation_on_property`, `lookup_target`, `Storyboard::{begin_with_first_frame, complete, duration_seconds}`.
- **Files modified:** `crates/uno-anim/src/{animation,storyboard,lib}.rs`
- **Commit:** `233bfbc`

**5. [Rule 2 - Missing Critical] GoToElementStateCore slot**
- **Found during:** Task 2
- **Issue:** Uno's `Given_GoToStateCoreOverride` tests `FrameworkElement.GoToElementStateCore` (in the model as an overridable), not `VisualStateManager.GoToStateCore`.
- **Fix:** A second `ClassVTable` slot, `go_to_element_state_core`, dispatched in WinUI's `GoToStateImpl` order (custom VSM first). The override receives the control explicitly (WinUI passes it through `InvokeGoToElementStateWithControl`). `uno-props/src/lib.rs` re-exports the two slot types (the plan named only `class_vtable.rs`).
- **Commit:** `1429d4c`

**6. [Rule 3 - Port boundary] Trigger hosts and test adaptations**
- **Found during:** Task 3
- **Issue:** WinUI initialises triggers only for a Control's template-root groups. Uno's tests host groups on a bare Border or on the control itself, and use an Uno-only `CustomStateTrigger` subclass of the sealed `StateTrigger`.
- **Fix:** The ported rows put the groups on a control's template root, enter a `TestRoot` of the requested window size, and use `StateTrigger` directly. A state with several triggers is selected when any of them qualifies (WinUI VariantMap), not when all do as the plan's action text says.
- **Commit:** `d42ca0a`

**7. [Rule 3 - Blocking] awaiting:04-11 rows**
- **Found during:** Task 3
- **Issue:** `port-status --check` rejects `awaiting:04-11:*` once this SUMMARY exists; the 10 Given_ThemeResource VSM rows are cited from uno-styling and all load XAML pages.
- **Fix:** Re-dispositioned to `awaiting:phase6:xaml`.
- **Commit:** `d42ca0a`

**Total deviations:** 7 auto-fixed (2 WinUI-fidelity, 2 blocking, 2 missing critical, 1 port boundary)
**Impact on plan:** All within TMPL-04; no new dependencies (D-12).

## Known Limitations (flagged for verify-work)

- Setter values that are `Binding`, `ThemeResource` or `TemplateBinding` markup objects are applied as plain values (no expression attach); the Uno rows that need them are `awaiting:phase6:xaml`.
- The dynamic generator skips theme-animation (`DynamicTimeline`) expansion; theme animations here generate their storyboards when begun (04-09).
- Trigger re-evaluation sweeps every registered host on any trigger or window-size change (thread-local weak list; idempotent per group). Fine for app-sized trees; a per-visual-tree qualifier context would scope it.
- Edge-probe flag kept: two simultaneously trigger-active states pick the first declared (WinUI VariantMap stable order); covered by `when_using_state_trigger`.
- `VisualStateGroup.CurrentStateChanging/Changed` handler arguments are read through `VisualStateGroup::last_change` (the event args type has no DependencyObject base); `args.original_source()` is the new state.

## Known Stubs

None.

## Threat Flags

None — no new network, auth, file or schema surface beyond the attached-property type patch. Threat register: T-04-30 (setter target outside the template) — names resolve only through the template namescope, unresolved targets are skipped and recorded (`go_to_state_setter_target_outside_template_is_skipped`); T-04-31 (trigger ping-pong) — selection changes only on a different state (`adaptive_trigger_reevaluates_on_minimum_change_without_ping_pong`); T-04-32 (handler mutates mid-raise) — snapshot + re-check in `raise_direct_event`, and a Changed handler calling GoToState is covered by `when_go_to_state_current_state_without_transitions_completes_transition_into_another_state`.

## Verification

With `UNO_SKIA_LIB` set: `cargo test --workspace --no-fail-fast` (1508 passed, 0 failed), `cargo test -p uno-element --test visual_state_manager` (38 passed), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check --test-log target/test.log`, `cargo run -p api-gen -- check`, `cargo xtask capi-header-check` — all exit 0.

## Next Phase Readiness

- 04-12: VSM storyboards and transitions run on the same engine as layout transitions; `Storyboard::begin_with_first_frame` is available.
- 04-13: `When_StateTriggers_Evaluated_Before_First_Layout` awaits ContentTemplate realisation (`awaiting:04-13:content-template-realisation`).

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- All created source and test files exist on disk; task commits `233bfbc`, `1429d4c`, `d42ca0a` are ancestors of HEAD (`git rev-list --count a8dd91d..HEAD == 3` before this SUMMARY commit).
- `cargo xtask port-status --check --test-log target/test.log` exits 0 with this SUMMARY present (no `awaiting:04-11` rows remain).

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 26
subsystem: ui
tags: [is-enabled, coercion, suppress-is-enabled, can-execute, automation, raise-automatic-property-changes]
gap_closure: true
status: complete

requires:
  - phase: 08
    provides: ButtonBase Command/CanExecute (08-02), ButtonAutomationPeer (08-02), automation event sink (07)
provides:
  - CUIElement::CoerceIsEnabled / CoerceIsEnabledOnVisualChildren and the Enter/Leave coercion in ui_element.rs; Control.IsEnabled reads the coerced value
  - CControl::m_fSuppressIsEnabled in ControlData (control::suppress_is_enabled); ButtonBase UpdateCanExecute goes through it
  - uno-props store-level coerced value (DependencyObject::set_coerced_value / get_uncoerced_value)
  - AutomationPeer::raise_automatic_property_changes (IsEnabled, IsOffscreen, Name, ItemStatus); first pass on peer creation, re-run on a Control IsEnabled change
  - Given_Button When_Enabled_Inside_Disabled_Control, When_Moved_Then_CanExecute_False_Button_Stays_Disabled and Given_AutomationPeer_AutomaticProperties When_Peer_Created_While_Owner_Disabled_Then_Reenabling_Raises_IsEnabled ported
affects: [08-35, MenuFlyoutItem SuppressIsEnabled, any control reading IsEnabled]

actuals:
  tokens: 11000
  tasks: 2
  commits: 2
plan_head_before: a1186ebc035329bf8944e218e5c70b948a368f66
plan_head_after: e0a6580

tech-stack:
  added: []
  patterns:
    - "A WinUI value that IsEnabled-style reads a coerced value while SetValue writes the app's value: keep the app's value in the base levels and put the coerced value in the store's coerced level (set_coerced_value); change callouts fire only on effective changes"

key-files:
  created: []
  modified:
    - crates/uno-props/src/property_system.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/automation/automation_peer.rs
    - crates/uno-element/src/automation/automation_event_sink.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/tests/button.rs
    - crates/uno-element/tests/automation.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Button.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Automation/Given_AutomationPeer_AutomaticProperties.cs.json
    - tracking/deviations/08-02-button-is-enabled-coercion.md

key-decisions:
  - "IsEnabled coercion uses a store-level coerced value in uno-props (not a local-value rewrite), so bindings, TemplateBindings and style setters on IsEnabled survive coercion (Fluent templates TemplateBind IsEnabled)"
  - "Lifting SuppressIsEnabled re-enables only when the parent passes down an enabled value (Uno Control.CoerceIsEnabled), not WinUI's parent-blind CoerceIsEnabled(GetIsEnabled() && !fSuppress)"
  - "The IsEnabled automation raise ports CAutomationPeer::RaiseAutomaticPropertyChanges and runs it at peer creation (record only) and on Control IsEnabled change, like Uno; WinUI runs it from the layout pass"

requirements-completed: [CTRL-02]

duration: ~75min
completed: 2026-12-20
---

# Phase 8 Plan 26: IsEnabled coercion and the IsEnabled automation raise Summary

**WinUI's tree-wide `CUIElement::CoerceIsEnabled` with `CControl::SuppressIsEnabled`, built on a new store-level coerced value in uno-props, plus `CAutomationPeer::RaiseAutomaticPropertyChanges` so a re-enabled control's peer raises `IsEnabled`. Closes the first half of G5 and ports 3 rows.**

## Performance

- **Duration:** about 75 min (most of it waiting on full-workspace `port-status --check` runs)
- **Completed:** 2026-12-20
- **Tasks:** 2
- **Files modified:** 13

## Accomplishments

- `Control.IsEnabled` now reads the coerced value, as in WinUI. It is false while a parent control is disabled or the control's command cannot execute. It goes back to the app's value when the parent is enabled again, and the child's own writes do not affect the parent.
- Coercion runs on effective changes (`CoerceIsEnabledOnVisualChildren`, which stops at controls whose value does not change, T-08-33), on entering the live tree (`EnterImpl`) and on leaving it (`LeaveImpl`, where the leaving root is treated as having an enabled parent). A button with a `CanExecute=false` command that is moved between hosts stays disabled.
- Input, visual states (`Disabled`), the ButtonBase state-flag clearing, focus, access keys and pointer captures all read the coerced value through the existing `get_value(IsEnabled)` readers and change callouts. A test checks that a button disabled only by its parent ignores a click (T-08-32).
- `AutomationPeer::raise_automatic_property_changes` is ported for IsEnabled, IsOffscreen, Name and ItemStatus. Peer creation records the current values without raising, and a Control IsEnabled change re-runs it on the cached peer.

## Task Commits

1. **Task 1: Tracer — CoerceIsEnabled end-to-end** - `d0218cf` (feat)
2. **Task 2: IsEnabled automation property-changed raise** - `e0a6580` (feat)

## Verification

- `cargo test -p uno-element --test button --test buttons --test commands`: 9 / 68 / 21 passed
- `cargo test -p uno-element --test automation --test automation_tier2`: 72 / 4 passed
- `cargo xtask port-status --check`: exit 0, no violations
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0
- `cargo test --workspace --no-fail-fast`: rc=0, 240 test binaries ok, no FAILED
- Acceptance: `fn coerce_is_enabled` appears in ui_element.rs (1). Given_Button.cs.json has 1 "not ported at the Phase 8 close" left (When_BorderThickness_Zero, G2/08-35). Given_AutomationPeer_AutomaticProperties.cs.json has 0.
- Task 2 RED check: with the Control raise disabled, both new automation tests FAILED. They pass with it.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added a coerced-value level to uno-props (`crates/uno-props/src/property_system.rs`, not in files_modified)**
- **Found during:** Task 1
- **Issue:** The port had no way to make `IsEnabled` read a coerced value without overwriting the local value. Overwriting it would stop TemplateBindings and detach Bindings on IsEnabled, and several Fluent templates TemplateBind IsEnabled.
- **Fix:** `Entry.coerced` is effective over the animated and base levels. `set_coerced_value` writes it and fires the change callouts only on an effective change. `get_uncoerced_value` returns the value without it. This is the store form of WinUI's `m_fCoercedIsEnabled`.
- **Commit:** d0218cf

**2. [Rule 3 - Blocking] `live_tree.rs` edited (not in files_modified)**
- Enter and Leave coercion hooks live in the live-tree walk, where the other `EnterImpl`/`LeaveImpl` steps are.

**3. [Plan note] The Task 2 raise lives in `automation_peer.rs` and `framework_element_automation_peer.rs`, and the call site is in `control.rs`**
- WinUI's raise is `CAutomationPeer::RaiseAutomaticPropertyChanges`, not `Control_Partial.cpp` (`Control::OnIsEnabledChanged` is empty in WinUI). The call sites follow Uno: `Control.OnIsEnabledChanged` and `UIElement.GetOrCreateAutomationPeer`. `ITEM_STATUS` (8) was added to `automation_property`.

**4. [Plan note] Task 2 TDD order**
- The implementation was written before the test. RED was then shown by disabling the raise: both tests failed.

### Fidelity decisions (recorded in tracking/deviations/08-02-button-is-enabled-coercion.md)
- Lifting `SuppressIsEnabled` checks the parent, as Uno does. WinUI's `SuppressIsEnabled(false)` would re-enable a button inside a disabled parent.
- Elements that are not controls keep no coerced bit. They pass the nearest control ancestor's value through.
- The public `Control.IsEnabledChanged` event is still not raised (this port has no event-args type for it). Property-changed callouts carry the change.
- `MenuFlyoutItem` keeps its own `suppress_is_enabled` fold. It is not switched to `control::suppress_is_enabled`, because that is out of this plan's files. Behaviour is unchanged.

## Issues Encountered

- The first `port-status --check` run compiled half-written Task 2 code (E0451 private fields), because the full workspace test run took a long time while editing continued. The final run after both commits is clean.

## Next Phase Readiness

- The G5 IsEnabled-coercion half is closed. 08-35 (G2 BorderThickness) still owns When_BorderThickness_Zero.

## Self-Check: PASSED
- FOUND: crates/uno-element/src/ui_element.rs, crates/uno-props/src/property_system.rs, crates/uno-element/tests/button.rs, crates/uno-element/tests/automation.rs
- FOUND: d0218cf, e0a6580 (ancestors of HEAD)

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 37
subsystem: input
tags: [keyboard-accelerators, flyout, menu-flyout, button, automation, winui-port]

requires:
  - phase: 08-26
    provides: "button.rs with coerced IsEnabled (disabled owners skipped)"
  - phase: 08-32
    provides: "uno-theme-fluent tests/support load_page XAML harness"
provides:
  - "Button::OnProcessKeyboardAcceleratorsImplLocal and UIElement's base OnProcessKeyboardAccelerators (ContextFlyout, then Button.Flyout)"
  - "FlyoutBase.TryInvokeKeyboardAccelerator dispatching to Flyout (content) and MenuFlyout (every item), open or closed"
  - "Dead enter of flyout content / menu items / sub-items into the live accelerator list"
  - "UIElementOverrides.on_process_keyboard_accelerators, run before the ProcessKeyboardAccelerators event"
  - "KeyboardAutomationInvoker: unhandled Invoked runs the owner's Invoke/Toggle/Select/ExpandCollapse"
  - "Button::create_derived for Button subclasses"
affects: [access-keys, command-bar, menu-bar, content-dialog]

actuals:
  tokens: 18576
  tasks: 3
  commits: 4
plan_head_before: a3770ef165133b3134f39745c4cec306b50716fa
plan_head_after: 7ca6898c6d537faca742686e2ef6099470492fba

tech-stack:
  added: []
  patterns:
    - "UIElementOverrides on a subclass's overrides slot, looked up with overrides_chain (function pointers, no closures)"
    - "Live accelerator list entries carry the element whose visibility gates them (first live ancestor or dead-enter origin)"

key-files:
  created:
    - crates/uno-element/src/keyboard_automation_invoker.rs
    - crates/uno-theme-fluent/tests/keyboard_accelerator_pages.rs
    - tracking/deviations/08-37-flyout-accelerator-reentrancy-guard.md
  modified:
    - crates/uno-element/src/keyboard_accelerator_utility.rs
    - crates/uno-element/src/keyboard_accelerator.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/flyout.rs
    - crates/uno-element/src/menu_flyout.rs
    - crates/uno-element/src/menu_flyout_sub_item.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-element/tests/keyboard_accelerators.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json

key-decisions:
  - "Flyout accelerators reach the live list through WinUI's dead enter (core Flyout.cpp / MenuFlyout.cpp / MenuFlyoutSubItem.cpp), walked from ContextFlyout, Button.Flyout and AttachedFlyout; that is what makes Button.Flyout content and sub-menu accelerators fire from outside the Button"
  - "FlyoutBase.TryInvokeKeyboardAccelerator follows WinUI (no open check, content/items search) instead of the earlier open-presenter search"
  - "A per-thread re-entrancy guard on FlyoutBase.TryInvokeKeyboardAccelerator (not in WinUI) mitigates T-08-50 for a flyout shared into its own content; recorded in tracking/deviations"
  - "MenuFlyout's item loop overwrites Handled per item as WinUI and Uno do; the sub-menu row keeps upstream's at-least-once assertion"
  - "ValidateKeyboardAcceleratorsCanInvokeControlAutomationAction asserts WinUI's order (Click via the local accelerator, override not reached); upstream's waits assert nothing"

patterns-established:
  - "Subclass override test pattern: static ClassVTable with base Button and overrides: Some(&UIElementOverrides), created with Button::create_derived"

requirements-completed: [CTRL-02]

coverage:
  - id: D1
    description: "Accelerators in Button.Flyout content, MenuFlyout items and sub-items fire from the Button's scope; flyout-scoped accelerators are skipped; no stack overflow"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/keyboard_accelerator_pages.rs (4 rows)"
        status: pass
    human_judgment: false
  - id: D2
    description: "OnProcessKeyboardAccelerators overridable runs before the ProcessKeyboardAccelerators event; Handled stops processing; local, owned, virtual, event order"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/keyboard_accelerators.rs#validate_on_process_keyboard_accelerators_event_ordering, #validate_on_process_keyboard_accelerators_event_ordering_when_handling_args, #validate_order_of_accelerator_operations"
        status: pass
    human_judgment: false
  - id: D3
    description: "Unhandled accelerator runs the owner's automation action (Button click, ToggleButton toggle); Handled in Invoked prevents it"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/keyboard_accelerators.rs#validate_keyboard_accelerators_can_invoke_control_automation_action, #validate_handling_keyboard_accelerators_can_prevent_automation_action, #validate_keyboard_accelerator_event_invoked, #unhandled_accelerator_on_a_toggle_button_toggles_it"
        status: pass
    human_judgment: false
  - id: D4
    description: "Workspace stays green and port tracking consistent"
    verification:
      - kind: other
        ref: "cargo test --workspace --no-fail-fast (rc 0) + cargo xtask port-status --check --test-log (rc 0, 0 violations) + stub-gate (rc 0) + core-purity (rc 0)"
        status: pass
    human_judgment: false

duration: 88min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 37: Tier 2 keyboard accelerators (G9) Summary

**Button.Flyout/ContextFlyout/MenuFlyout accelerators reach their targets through WinUI's dead enter and `OnProcessKeyboardAcceleratorsImplLocal`, a `UIElementOverrides.on_process_keyboard_accelerators` virtual runs in WinUI's order, and an unhandled accelerator now clicks/toggles its owner through a ported `KeyboardAutomationInvoker`.**

## Performance

- **Duration:** 88 min
- **Started:** 2026-12-20T10:33:06Z
- **Completed:** 2026-12-20T12:01:00Z
- **Tasks:** 3
- **Files modified:** 15 (3 created)

## Accomplishments

- G9 closed: the 10 named `KeyboardAcceleratorTests` rows are ported and pass. The tracking JSON has 4 `not ported at the Phase 8 close` rows left (the tooltip and placement rows, still `awaiting:v2`).
- `keyboard_accelerator_utility.rs`: the live accelerator walk dead-enters flyout content, menu items and sub-items (WinUI `fIsForKeyboardAccelerator`). It checks visibility on the first live ancestor, as `ProcessAllLiveAccelerators` does. `TryInvokeKeyboardAccelerator` on a detached element falls back to the main content root. `RaiseKeyboardAcceleratorInvoked` now runs the automation action.
- `ui_element.rs`: `UIElementOverrides` and the base `OnProcessKeyboardAccelerators` (ContextFlyout, then the Button flyout). `RaiseProcessKeyboardAcceleratorsStatic` order: the virtual runs first, and the event is raised only if the virtual left the key unhandled.
- New `keyboard_automation_invoker.rs`, ported 1:1 from `KeyboardAutomationInvoker.h`. It tries Invoke, then Toggle, SelectionItem.Select and ExpandCollapse.

## Task Commits

1. **Task 1: Tracer, Button flyout accelerator descent:** `0d15b2b` (feat)
2. **Task 2: OnProcessKeyboardAccelerators overridable ordering:** `f6e2c04` (feat)
3. **Task 3: Accelerator invokes owner automation action:** `b5e52bc` (feat)
4. **Deviation record:** `7ca6898` (docs)

## Verification (exact results)

- `cargo test -p uno-theme-fluent --test keyboard_accelerator_pages`: 4 passed, 0 failed.
- `cargo test -p uno-element --test keyboard_accelerators`: 41 passed, 0 failed. `--test automation`: 72 passed. `--test automation_tier2`: 4 passed. `--test flyout`: 54 passed. `--test flyouts`: 40 passed.
- RED checks. With override dispatch disabled, the 3 ordering rows failed. With the automation call disabled, 3 automation tests failed. Both were restored before committing.
- `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set): rc 0. 244 `test result: ok` lines, 0 FAILED.
- `cargo xtask port-status --check --test-log target/plan-08-37-ws-test.log`: rc 0, 0 violations. `keyboard_accelerator_utility.rs` reports 33/54 tests ported, 33/33 passing.
- `cargo xtask stub-gate`: rc 0. `cargo xtask core-purity`: rc 0.
- Acceptance: `grep -c 'not ported at the Phase 8 close' ...KeyboardAcceleratorTests.cs.json` is 14, then 10 after Task 1, 7 after Task 2 and 4 after Task 3. The final count of 4 matches the target.

## Decisions Made

See `key-decisions`. In short, every behaviour follows WinUI, including two quirks. `MenuFlyout`'s per-item `Handled` overwrite is kept, so a match on the first menu item can be invoked a second time by the global pass. The non-virtual `Button::OnProcessKeyboardAcceleratorsImplLocal` call from `UIElement::OnProcessKeyboardAcceleratorsImpl` is also kept.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The XAML loader could not add to `UIElement.KeyboardAccelerators`**
- **Found during:** Task 1
- **Issue:** `<Button.KeyboardAccelerators>` failed with "the property has no collection to add to". The collection is created on first read (`GetDefaultValue2`), and the loader reads the raw property value.
- **Fix:** `object_writer::add_item` adds through `UIElement::keyboard_accelerators(object)`.
- **Files modified:** crates/uno-xaml/src/object_writer.rs (not in the plan's file list)
- **Commit:** 0d15b2b

**2. [Rule 3 - Blocking] Accelerators in flyout content and sub-menus were never in the live list**
- **Found during:** Task 1
- **Issue:** Two upstream rows focus a different button, or press keys for sub-menu items. Those rows pass in WinUI only because core `Flyout.cpp`, `MenuFlyout.cpp` and `MenuFlyoutSubItem.cpp` dead-enter the content and items. The Button descent alone does not reach them.
- **Fix:** I ported the dead enter into the live walk (`flyouts_of`, `dead_enter_targets`), plus `keyboard_accelerator_content` and `keyboard_accelerator_flyout_items` helpers in `flyout.rs` and `menu_flyout.rs`.
- **Files modified:** keyboard_accelerator_utility.rs, flyout.rs, menu_flyout.rs, menu_flyout_sub_item.rs
- **Commit:** 0d15b2b

**3. [Rule 1 - Bug] `FlyoutBase.TryInvokeKeyboardAccelerator` searched only an open flyout's presenter**
- **Found during:** Task 1
- **Issue:** WinUI runs the `OnProcessKeyboardAccelerators` virtual whether or not the flyout is open. `Flyout` searches its content and `MenuFlyout` searches every item.
- **Fix:** Rewrote it with type dispatch and a re-entrancy guard (T-08-50). The existing `try_invoke_keyboard_accelerator_searches_presenter_subtree` test still passes.
- **Commit:** 0d15b2b

**4. [Rule 3 - Blocking] Detached flyout content could not see the focused element**
- **Found during:** Task 1 (`VerifyButtonFlyoutDoesNotIntroduceStackOverflow`)
- **Issue:** `TryInvokeKeyboardAccelerator` on content that is not in a live tree had no focused element. The locally-scoped check therefore let a flyout-scoped accelerator fire.
- **Fix:** Fall back to `most_recent_root_state`, which is WinUI's `GetFocusManagerForElement` fallback.
- **Commit:** 0d15b2b

**5. [Rule 3 - Blocking] There was no public way to create a Button subclass**
- **Found during:** Task 2
- **Fix:** Added `Button::create_derived(vtable)`, which registers the ButtonBase class handlers.
- **Commit:** f6e2c04

**6. [Plan sequencing] `ValidateKeyboardAcceleratorEventInvoked` moved from Task 2 to Task 3**
- **Issue:** The row waits for the Button's Click, which only the Task 3 automation path produces. Task 2 therefore flipped 3 rows (count 7, plan said 6) and Task 3 flipped 3 (count 4, as planned). The final state is the same.

**7. [Process] The XAML page rows asserted at least one invocation in Task 1**
- **Issue:** Upstream's `EventTester.Wait()` asserts "at least once". Before the automation path existed, an unhandled `Invoked` let the global pass fire a second time.
- **Fix:** Task 3 tightened the flyout-content and menu-item rows to exactly one invocation. The sub-menu row keeps upstream's assertion, because of WinUI's `Handled` overwrite described above.

---

**Total deviations:** 7 (4 Rule 3 blocking, 1 Rule 1 bug, 2 sequencing or process).
**Impact on plan:** All of them were needed to reproduce WinUI's observable behaviour. Nothing was added beyond the plan's scope.

## Threat Model

- **T-08-50 (DoS, recursion):** mitigated. A guard on `FlyoutBase.TryInvokeKeyboardAccelerator` and a visited set in the live walk prevent endless recursion. `verify_button_flyout_does_not_introduce_stack_overflow` passes. Recorded in `tracking/deviations/08-37-flyout-accelerator-reentrancy-guard.md`.
- **T-08-51 (accelerator on a disabled control):** skipped as in WinUI. `process_local_accelerators` and `process_all_live_accelerators` read the coerced `is_enabled`, and the automation peer's `enabled` guard refuses actions on a disabled owner.
- **T-08-SC:** no package installed.

## Issues Encountered

- Another parallel agent wrote a workspace test log to the same file in the session scratchpad and overwrote it. I re-ran with the log under this worktree's `target/`, as `plan-08-37-ws-test.log`.
- One workspace re-run stopped partway (rc 101, output truncated) while free disk on X: was low. After clearing `target/debug/incremental`, a clean re-run passed (rc 0).

## Follow-ups (not in scope)

- `access_keys/owner.rs` still records D-09 ("no automation peers"). `KeyboardAutomationInvoker` now exists, so access-key invocation can switch to `keyboard_automation_invoker::invoke_automation_action` (AccessKeysOwner.h:57-60).
- `VerifyButtonContextFlyoutWithFlyoutCanInvokeAcceleratorDefinedOnFlyoutContent` and `VerifyButtonContextFlyoutWithMenuFlyoutCanInvokeAcceleratorDefinedOnMenuFlyout` are dispositioned `n/a` ("needs UIElement.ContextFlyout"). The ContextFlyout descent works now (see the stack-overflow row), so they can probably be ported.
- A class has one `overrides` slot. A subclass cannot override both a `ButtonBaseOverrides` member and `OnProcessKeyboardAccelerators` until the tables are merged or chained per type.

## User Setup Required

None.

## Next Phase Readiness

G9 is closed. All CTRL-02 accelerator behaviour on Tier 2 Button, Flyout and MenuFlyout is covered by ported rows.

## Self-Check: PASSED

- Created files exist: keyboard_automation_invoker.rs, keyboard_accelerator_pages.rs, 08-37-flyout-accelerator-reentrancy-guard.md.
- Commits 0d15b2b, f6e2c04, b5e52bc and 7ca6898 are ancestors of HEAD.
- No STATE.md or ROADMAP.md changes.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

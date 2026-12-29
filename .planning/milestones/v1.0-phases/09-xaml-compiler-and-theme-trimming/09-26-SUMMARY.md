---
phase: 09-xaml-compiler-and-theme-trimming
plan: "26"
subsystem: binding
tags: [binding, focus, lostfocus, textbox, tracking]
requires:
  - phase: "09-22"
    provides: The When_TwoWay_Text_Binding page and four of its six data rows
  - phase: "08-27"
    provides: LostFocus raised asynchronously by the dispatcher
provides:
  - The LostFocus update trigger for {Binding}, the default for TextBox.Text
  - A pending edit is written when its target leaves the live tree
  - A diagnostic for a LostFocus binding on a target that is not a UIElement
affects: ["09-23"]
actuals:
  tokens: 10039
  tasks: 2
  commits: 4
  plan_head_before: 73ae38ccc6b3953097c127f96f513da2506df08b
  plan_head_after: a1fca4e49f45bbba20b24a046bb7876fcfa2caea
tech-stack:
  added: []
  patterns: []
key-files:
  created:
    - tracking/deviations/09-26-binding-lost-focus.md
  modified:
    - crates/uno-binding/src/binding.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-binding/tests/binding_expression.rs
    - crates/uno-element/tests/binding.rs
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-xamlc/tests/ported_xbind.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.cs.json
key-decisions:
  - A pending edit is written in on_leave, because the port drops the LostFocus of an element that left the tree. focus_manager.rs is unchanged.
  - Follow WinUI, not Uno. PasswordBox.Password keeps the PropertyChanged default.
requirements-completed: []
coverage:
  - id: D1
    description: A TwoWay {Binding} on TextBox.Text sets its source once, when the focus is lost
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/ported_xbind.rs#when_two_way_text_binding"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/binding.rs#typed_text_reaches_the_source_once_after_the_focus_is_lost"
        status: pass
      - kind: integration
        ref: "crates/uno-xaml/tests/loader.rs#loaded_two_way_text_binding_writes_when_the_focus_is_lost"
        status: pass
    human_judgment: false
  - id: D2
    description: UpdateSourceTrigger=LostFocus works on any UIElement property and is refused on other targets
    requirement: BIND-03
    verification:
      - kind: unit
        ref: "crates/uno-binding/tests/binding_expression.rs#two_way_lost_focus_waits_while_the_target_has_focus"
        status: pass
      - kind: unit
        ref: "crates/uno-binding/tests/binding_expression.rs#two_way_lost_focus_needs_a_ui_element"
        status: pass
    human_judgment: false
  - id: D3
    description: An edit is not lost when its TextBox leaves the tree with the focus
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/binding.rs#an_edit_is_written_when_its_subtree_leaves_the_tree"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/binding.rs#an_edit_to_a_self_source_is_written_when_the_target_leaves_the_tree"
        status: pass
    human_judgment: false
duration: 18 min
completed: 2026-12-26
status: complete
---

# Phase 9 Plan 26: {Binding} LostFocus Trigger Summary

**A two-way `{Binding}` on `TextBox.Text` now writes to its source when the TextBox loses focus, as WinUI does, and no longer on every keystroke. An edit is also written when its page leaves the tree.**

## Open: x:Bind still loses an edit when the page leaves

An x:Bind edit is lost when its page leaves the tree while the TextBox has focus. I confirmed this with a temporary test on the `When_TwoWay_Text_Binding` page, which is not committed. The text was changed while the TextBox had focus:

| Binding | Focus moves to another control | Page leaves the tree |
|---|---|---|
| `{Binding}`, default trigger | 1 set | 1 set |
| x:Bind, default trigger | 1 set | **0 sets** |

- **Cause:** the generated code writes only in its LostFocus handler (`crates/uno-xamlc/src/bind/bindable.rs`), and the port drops a queued LostFocus once the element is no longer live.
- **WinUI** still delivers that event, so there the edit is written.
- **Not fixed here,** as planned. It needs a decision or a follow-up plan. It is also item 3 of the deviation record.

## Implementation

- **Trigger:** `connect_to_target` adds a LostFocus handler when the trigger is LostFocus, or Default on `TextBox.Text`. Detaching removes it.
- **Dirty mark:** a target change sets it. A target without focus is written at once; a focused one waits for the event. Every write attempt clears it, a failed one too.
- **Leaving the tree:** `on_leave` writes a dirty binding before it releases a Self or TemplatedParent source.
- **Target that is not a UIElement:** one `BindingSetterFailed` diagnostic with WinUI's message. The binding is detached and the target keeps its value.
- **`handled_events_too`:** the handler is added with it, because the port's event args have a `Handled` flag that WinUI's LostFocus args do not have.

## Test-first record

| Test | Failure before the change |
|---|---|
| `when_two_way_text_binding` | "Default, x:Bind false: focused", 2 sets instead of 1 |
| `two_way_lost_focus_waits_while_the_target_has_focus` | the source had "d" instead of "b" while the target had focus |
| `two_way_lost_focus_needs_a_ui_element` | 0 diagnostics instead of 1 |
| `an_edit_is_written_when_its_subtree_leaves_the_tree` | 0 sets instead of 1 |
| `an_edit_reaches_the_data_context_of_an_ancestor_that_stays` | 0 sets instead of 1 |
| `an_edit_to_a_self_source_is_written_when_the_target_leaves_the_tree` | the property stayed empty |
| `a_setter_may_change_the_subtree_that_is_leaving` | 0 sets instead of 1 |

- This table is the record of the red runs. No separate evidence files were written.
- `when_two_way_text_binding` stops at its first failing row, so the red run did not reach the `{Binding}` LostFocus row. 09-22 recorded the same failure for it.
- The last four, and the UIElement test, failed with Task 1 in place.
- These passed as soon as they were written, after Task 1: the other eight new tests in `uno-element/tests/binding.rs` and the loader test.
- `two_way_default_trigger_ignores_focus_unless_the_target_is_text_box_text` passed before any change. It guards the default of other properties.

## Existing tests changed

| Test | Change | Reason |
|---|---|---|
| `two_way_lost_focus_behaves_as_default_until_phase5` | Now `two_way_lost_focus_waits_while_the_target_has_focus`, with focus steps. Its assertion stays. | The target has no focus, so the write happens at once (BindingExpression_Partial.cpp:1596-1611). |
| `two_way_text_binding_without_the_binding_lost_focus_rows` | Now `when_two_way_text_binding`, with all six rows and the set count of each. | The trigger was missing. |

The plan names both. No other existing test changed or failed.

## Tracker

`When_TwoWay_Text_Binding` is `ported`.

## Commits

1. `140c4367` test: `{Binding}` LostFocus must wait while the target has focus
2. `c7fd77db` feat: the LostFocus update trigger (Task 1)
3. `e3f0228b` test: the trigger with real focus, typing and removal
4. `a1fca4e4` fix: write a pending edit when its target leaves the tree (Task 2)

## Deviations from Plan

None. One test was added beyond the plan: a TextBox removed on its own, whose DataContext comes from an ancestor that stays. It proves statement 1 of the deviation record.

## Verification

| Check | Result |
|---|---|
| Task 1 checks, run again after its commit | exit 0 |
| `cargo test -p uno-element --no-fail-fast` | exit 0: 3,015 passed, 1 ignored |
| `cargo test -p uno-binding -p uno-xaml -p uno-capi --no-fail-fast` | exit 0: 415 passed |
| `cargo test -p uno-xamlc -p uno-theme-fluent --no-fail-fast` | exit 0: 454 passed |
| `cargo test -p catalog --features compiled --no-fail-fast` | exit 0: 72 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask xaml-check`, `core-purity`, `stub-gate` | exit 0 |
| `git diff --stat` on lock file, manifests, goldens, policies, budget, generated code and `uno-element/src` | empty |
| Leftover Phase 5 focus markers in `crates` and `tracking` | 0 |

**Not run here:** the full workspace suite, `port-status`, which needs the log of that run, and `uno-theme-fluent` with `--features compiled`, which the plan does not ask for.

BIND-03 is left out of `requirements-completed`, because 09-23 also lists it and is not done.

No new threat surface. No stubs.

## Self-Check: PASSED

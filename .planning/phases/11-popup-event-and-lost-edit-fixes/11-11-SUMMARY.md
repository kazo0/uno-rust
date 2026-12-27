---
phase: 11-popup-event-and-lost-edit-fixes
plan: 11
status: complete
subsystem: ui
tags: [number-box, combobox, editable, live-tree, lost-focus, xbind, drop-down-overlay, pointer]
requires:
  - phase: 11-popup-event-and-lost-edit-fixes
    provides: "11-05: commit_revert_editable_search; 11-07: the order of enter and leave"
provides:
  - A NumberBox and an editable ComboBox commit a pending edit when they leave the live tree
  - The leave walk and UIElementCollection stay correct when a handler changes the tree during a removal
  - A mouse click on the arrow of an editable ComboBox opens and closes its list
  - A disabled or collapsed ComboBox closes its list (ClearStateFlags)
affects: [11-13, 11-14]
actuals:
  tokens: 30800
  tasks: 4
  commits: 7
  plan_head_before: 4ae208fcd60f59ba2377fb27a20239dfc9eabe61
  plan_head_after: 20802133a5020f38a60f803428bfe00916dc8f7c
tech-stack:
  added: []
  patterns: ["an edit is a text that differs from the last text the control wrote or committed", "after app code ran in a walk, check again whether the element is live"]
key-files:
  created:
    - crates/uno-element/tests/lost_edits.rs
    - crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/NumberPage.xaml.rs
    - crates/uno-xamlc/tests/generated/xbind/number_page.rs
  modified:
    - crates/uno-element/src/text_editing/number_box.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/tests/combo_box_editable.rs
    - crates/uno-theme-fluent/tests/text_input_fluent.rs
    - crates/uno-xamlc/tests/xbind.rs
    - tracking/deviations/08-09-combo-box-deviations.md
    - tracking/deviations/09-26-binding-lost-focus.md
key-decisions:
  - The commit runs in the leave walk after the live flag is cleared and before the bindings let go. The dropped LostFocus stays dropped.
  - An edit is found by comparing texts, not by the focus, so a rounded number or an unchanged text is not written.
  - The press on the arrow closes the open list and commits, because the popup is light dismiss. The release does not open it again.
  - Whether a press closes the list over the arrow or the text box is read from the pointer's over chain, not from the pointer-over flags.
requirements-completed: [CTRL-02, TREE-03]
completed: 2026-12-27
---

# Phase 11 Plan 11: Lost Edits and the ComboBox Arrow Summary

**A number typed into a NumberBox, or a text typed into an editable ComboBox, reaches its source when the page leaves. A mouse click on the arrow of an editable ComboBox opens and closes its list.**

## What changed

- **Task 1, `1aeea8c9`:** `NumberBox` validates and writes its text during the leave. `live_tree::leave` calls it before the bindings let go.
- **Task 2, `dfee7b53` (tests) and `1aeea8c9`:** the compiled page `NumberPage` binds `NumberBox.Value` with `x:Bind`. The typed number reaches the property once.
- **Task 3, `408dc281`:** the editable `ComboBox` commits the same way with `commit_revert_editable_search(control, false)`. Item (3) of the 09-26 record is rewritten. Unloading also sets `IsDropDownOpen` to false (`OnUnloaded`, `ComboBox_Partial.cpp:2145`), because a stuck open list made the next edit revert.
- **Task 4, `1649dff6`:** `IsDropDownOverlay` and the overlay's PointerEntered/PointerExited are ported. The deviation record is updated.

## Which controls can lose an edit

All controls of `uno-element` with a LostFocus handler:

| Control | Can it lose an edit when its page leaves? |
| --- | --- |
| NumberBox | Yes, fixed here |
| ComboBox | Editable: yes, fixed here. Not editable: no |
| TextBox | The handler is visual only. A pending `{Binding}` or `x:Bind` edit was handled by 09-26 and 09-28 |
| PasswordBox | No, every change is written at once |
| AutoSuggestBox | No, it only closes the suggestion list |
| ButtonBase, RepeatButton, ToggleSwitch, Thumb, Slider, FlipView, SelectorItem, ListViewBaseHeaderItem, MenuFlyoutItem, MenuFlyoutSubItem | No, visual state only |
| Text selection, ToolTipService, the repeater's view manager | No, they hold no edit |

## What later plans need

- `ValueChanged`, `TextSubmitted` and `SelectionChanged` can now be raised during a removal, on a control that is not live any more. This includes controls in a popup that closes.
- A handler may remove a sibling, put the page back or set another root visual during the leave. The walk checks the live flag again after app code ran.
- `ComboBox.Text` set by code is not submitted when the page leaves. WinUI submits it if the focus was inside.

## Tests that failed first

| Commit | Failed before the code | Passed from the start (guards) |
| --- | --- | --- |
| `dfee7b53`, `lost_edits.rs` | 13 of 15 (`[]` instead of `[7]`) | `an_edit_that_is_committed_already_is_not_written_again`, `a_number_that_was_not_edited_is_not_written` |
| `dfee7b53`, `xbind.rs` | 2 of 3 (0 instead of 7) | the test of a number without an edit |
| `ac61e046`, ComboBox | 6 of 9 (`"One"` instead of `"Six"`) | the 3 tests without a pending edit |
| `2345e58b`, arrow | 6 of 8 (the list did not open) | `a_click_beside_the_arrow_does_not_open_the_list`, `a_click_anywhere_opens_a_list_that_is_not_editable` |

These tests came with or after the fix `1649dff6`, so they were not run against the old code:

- `a_right_click_on_the_arrow_does_not_change_the_next_click`
- `a_press_in_the_text_box_without_a_move_keeps_the_typed_text`
- `a_combo_box_that_is_disabled_or_collapsed_with_the_open_list_commits`
- `a_release_in_the_text_box_does_not_change_the_next_click`
- `the_arrow_of_an_editable_combo_box_opens_and_closes_its_list` (Fluent)

For the first three I broke the matching line of the fix, and each test failed. The last two have no such check.

**An existing test did not test its subject.** `a_press_in_the_text_box_keeps_the_typed_text` (11-05) passed although the list never closed: the test's text box had no template, so the hit test did not find it. The test template now gives it one, and the test also asserts that the list is closed. No assertion was removed or weakened.

## Commands

| Command | Result |
| --- | --- |
| `cargo test -p uno-element` (all, with the lifetime tests) | 107 result lines, 3292 passed, 0 failed, 1 ignored |
| `cargo test -p uno-element --test combo_box_editable`, after the last commit | 60 passed |
| `cargo test -p uno-theme-fluent` | 26 result lines, 215 passed |
| `cargo test -p uno-binding` | 120 passed |
| `cargo test -p uno-xamlc --test xbind`, `xbind_templates`, `created_controls` | 63, 16 and 4 passed |
| `cargo test -p catalog --test catalog_pages`, `catalog_focus` | 26 and 7 passed |
| `cargo test -p catalog --test goldens_catalog`, `catalog_a11y` | 14 and 11 passed, no image changed |
| `cargo clippy -p uno-element -p uno-xamlc -p uno-theme-fluent --all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 each |

The full `uno-element` run was before the last commit, which adds one test and no source.

Not run: the full workspace suite, workspace-wide clippy (the plan asks for it, the orchestrator limited it to the touched crates) and `port-status`. Nothing was tried in a real window. `Cargo.lock` did not change.

## Deviations from Plan

**1. [Rule 1 - Bug] `crates/uno-element/src/ui_element_collection.rs` changed (not in the plan's files).** When a handler removed a sibling during the leave, `remove_at` then removed the wrong child. The collection now finds the child again by identity, and `clear` and `replace_all` work on a snapshot.

**2. `crates/uno-theme-fluent/tests/text_input_fluent.rs` changed (not in the plan's files).** The plan asks for one test with the Fluent template, and `uno-element` cannot use the theme.

**3. [Rule 2] Disabling or collapsing a ComboBox closes its open list and commits.** This is `ClearStateFlags` (`:1600-1610`). Such a control gets no PointerExited, so the arrow kept its pointer-over state. It also applies to a ComboBox that is not editable.

**4. [Rule 1 - Bug] A press in the text box with the mouse at rest since the last close reverted the text.** The pointer-over flag was reset by that close. The decision now reads the pointer's over chain.

**5. [Rule 1 - Bug] `OnUnloaded` of the ComboBox is ported**, see Task 3.

## Left open

- **An editable ComboBox with a Popup part is never freed.** This was so before and needs no edit to happen. The likely cause, not proven: the thread-local `COMBO_BOXES` holds the popup, and the popup's `PlacementTarget` holds the control.
- **Nested content changes.** If a handler sets yet another content while the old one leaves a ContentControl, ContentPresenter or `Popup.Child`, two contents may be live. The same holds for `UIElementCollection::clear` with a handler that adds the child again. Seen in the code, not tested.
- With the list open, a press over the ComboBox where no part can be hit leaves the list open. The Fluent template has no such place that I know of.
- The press on the arrow closes the list, where WinUI waits for the release. Any mouse button does it. Both are in the deviation record.
- STATE.md, ROADMAP.md and REQUIREMENTS.md are for the orchestrator.

## Self-Check: PASSED

The created files exist, and `dfee7b53`, `1aeea8c9`, `ac61e046`, `408dc281`, `2345e58b`, `1649dff6` and `20802133` are ancestors of HEAD.

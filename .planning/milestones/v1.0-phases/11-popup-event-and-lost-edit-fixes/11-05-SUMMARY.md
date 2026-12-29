---
phase: 11-popup-event-and-lost-edit-fixes
plan: 05
status: complete
subsystem: ui
tags: [combobox, editable, text-submitted, selector, popup, keyboard, gamepad]
requires: []
provides:
  - The commit and revert of an editable ComboBox, closed and open (CommitRevertEditableSearch)
  - Custom values, where SelectedItem is the typed string and SelectedIndex is -1
  - ComboBox.TextSubmitted with ComboBoxTextSubmittedEventArgs (text, handled)
  - DisplayMemberPath as the text of an item in the text box and the search
affects: [11-07, 11-09, 11-11, 11-13]
actuals:
  tokens: 30129
  tasks: 2
  commits: 8
  plan_head_before: 73649c37d809805e214ce4ccb3c1bf8227767ac6
  plan_head_after: a74d08f70061f581a00f5c99a0ea186aab230252
tech-stack:
  added: []
  patterns: ["one commit function that opens, closes and focuses nothing", "everything read again after an event"]
key-files:
  created:
    - crates/uno-element/src/dropdowns/combo_box_event_args.rs
    - crates/uno-element/tests/combo_box_editable.rs
  modified:
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/dropdowns/mod.rs
    - crates/uno-element/src/selectors/selector.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-theme-fluent/tests/text_input_fluent.rs
    - tracking/deviations/08-09-combo-box-deviations.md
key-decisions:
  - A press outside the open list and a loss of focus with the list open revert the text, as in WinUI; the plan's text said that a light dismiss commits.
  - A press in the text box while the list is open closes the list and keeps the typed text, because the port's popup is light dismiss.
  - An edit without a character event (Delete, Cut, Paste, IME) is searched at the commit, so it is not lost.
  - A second commit of the unchanged text of the selected item raises no TextSubmitted.
requirements-completed: [CTRL-02]
duration: 18min
completed: 2026-12-27
---

# Phase 11 Plan 05: Editable ComboBox Summary

**An editable ComboBox keeps the typed text. Enter, Tab and losing the focus select the matching item, or raise `TextSubmitted` and make the text the `SelectedItem`. Escape goes back.**

## What changed

- **Task 1, `932f48da`:** the closed box. `CommitRevertEditableSearch`, custom values in `Selector`, the event and its args.
- **Task 2, `bc20fac3`:** the open list. It commits or reverts once per close, whichever of Enter, the closing popup and the lost focus comes first. The gamepad keys, Home/End and `DisplayMemberPath` work in the text box.
- **Records, `62063c55` and `a74d08f7`:** the ComboBox deviation record had stale parts on the glyph, deferred parts and the editable mode. They are rewritten, and the remaining differences are listed. It also names the 12 methods of `ComboBoxIntegrationTests.cs` that have a test of the same name, since that file has no inventory.

## What later plans need

- **Event (11-13):** `EVENT_COMBOBOX_TEXTSUBMITTED` is a direct event raised on the ComboBox. Its payload is `ComboBoxTextSubmittedEventArgs` in `uno_element::dropdowns::combo_box_event_args`, also re-exported from `dropdowns::combo_box`. Read it with `args.payload_mut::<ComboBoxTextSubmittedEventArgs>()`. It has `text()`, `handled()` and `set_handled(bool)`. The XAML loader and compiled pages do not hand out these typed args yet.
- **Custom value (11-07, 11-09):** `SelectedItem` and `SelectedValue` are the string, and `SelectedIndex` is -1. Only an editable ComboBox with its text part accepts one; for any other selector an unknown item still selects nothing. The value survives item changes. A new `ItemsSource`, `IsEditable = false` or a new template drops it.
- **Commit on leaving the tree (11-11):** call `combo_box::commit_revert_editable_search(control, false)` (`pub(crate)`). It opens, closes and focuses nothing. It does raise `TextSubmitted`, and it holds no borrow over it.
- **Popup:** `popup::focus_state_after_closing(popup)` tells a `Closed` handler how the popup closed. The value now stays until the popup opens again.

## Context menu of the text box

The wave 1 note asked for this check. Opening the menu takes the focus, and that commits the typed text. WinUI does the same (`ComboBox_Partial.cpp:2203`, `:2393-2396`). The text is not lost, which a test covers.

## Tests that failed first

`tests/combo_box_editable.rs` is new and has 48 tests.

| Step | Failed before the code | Reason |
| --- | --- | --- |
| Task 1, `9b399f90` | 25 of 26 | The text was dropped, nothing was selected, or no event came. The other test guards that a selector that is not editable takes no custom value. |
| Task 2, `ab1fec62` | 16 of 17 new tests | `validate_restore_on_cancel_index_reset_on_close` passed from the start, although the plan listed it as red. With only Task 1's code in place, 12 of the 17 still failed. |
| Added during Task 2 | `the_display_member_path_gives_the_text_of_an_item` | The search matched nothing (`left: "bo", right: "Bob"`). |
| Fluent, `4078afb8` | `an_editable_combo_box_keeps_its_text` | Written after the code. Run against the old sources it fails (`left: Null, right: Str("Teal")`). |

Written after the code, so never seen red: `an_edit_without_a_character_is_not_lost`, `home_at_the_start_of_the_text_keeps_the_edit`, `an_enter_that_the_app_handles_in_the_preview_commits_nothing` and `a_committed_item_shows_its_own_content`.

Some of my own new tests changed after they were committed red, because they expected something WinUI does not do. No existing assertion was changed.

## Commands

| Command | Result |
| --- | --- |
| `cargo test -p uno-element` | 101 result lines, 3133 passed, 0 failed, 1 ignored |
| of which | combo_box_editable 48, dropdowns 74, popup 59, focus 45 |
| `cargo test -p uno-theme-fluent` | 24 result lines, 181 passed, 0 failed |
| `cargo test -p uno-xamlc --test created_controls --test xbind` | 64 passed |
| `cargo test -p catalog --test compiled_popups --test catalog_pages --test catalog_focus --test catalog_a11y` | 44 passed |
| `cargo clippy -p uno-element` and `-p uno-theme-fluent`, `--all-targets -- -D warnings` | exit 0 each |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 each |

Not run: the full workspace suite, workspace-wide clippy (the plan asks for it, the orchestrator limited it to the touched crates), the catalog goldens and `port-status`. Nothing was tried in a real window. `Cargo.lock` did not change. The duration in the header leaves out the reading before the first test.

## Deviations from Plan

**1. A press outside the open list reverts the text.** The plan says "a light dismiss commits as WinUI does". WinUI marks that close as a cancel and reverts (`:3738-3742`), and does the same when the focus leaves the open list (`:2192-2196`). A list closed by the app or by a window resize commits (`:3748-3764`). Each case has a test.

**2. [Rule 3 - Blocking] `crates/uno-element/src/popup.rs` changed (+8/-1 lines, not in the plan's files).** The ComboBox could not tell a light dismiss from a close by the app. 11-04 edits the same file, so expect a merge there.

**3. `crates/uno-theme-fluent/tests/text_input_fluent.rs` changed (not in the plan's files).** The plan asks for a Fluent test, and `uno-element` cannot use the theme. 11-09 adds to the same file.

**4. Home and End with the caret already at that end keep the edit.** This, the gamepad keys and `DisplayMemberPath` were not in the plan's tables in detail, but the typed text was lost or wrong without them.

## Left open

- **A mouse click on the arrow does not open the list of an editable ComboBox.** F4, Alt+Down and `IsDropDownOpen` do. This was so before this plan: `on_pointer_released` in `combo_box.rs` never reports that the pointer is over `DropDownOverlay`. Users will notice it. No plan of this phase mentions `DropDownOverlay`.
- Shift+Tab from the text box stops once on the ComboBox before it leaves. WinUI skips that stop.
- Touch does not open the list when it focuses the text box, and does not select the text on the next touch.
- In the text box, a commit changes the letter case of a matching text to that of the item ("tWO" becomes "Two"). WinUI leaves it.
- The smaller differences are in the deviation record.
- STATE.md, ROADMAP.md and REQUIREMENTS.md are for the orchestrator.

## Self-Check: PASSED

The two created files exist, and `9b399f90`, `ab1fec62`, `932f48da`, `bc20fac3`, `4078afb8`, `62063c55` and `a74d08f7` are ancestors of HEAD.

---
phase: 14-text-keys-and-theme-animations
plan: 04
subsystem: text-input
tags: [textbox, passwordbox, paste, selected-text, max-length, undo]

requires:
  - phase: 14-01
    provides: "super::caret_moved, the one step after a change of the text or the selection"
provides:
  - "replace_selection normalizes the new text before it is counted, cut and inserted; the text around it stays"
  - "SelectedText leaves the new text selected"
  - "The selection properties of a TextBox are written before the events of an edit"
  - "AcceptsReturn = false cuts the text to its first line, as in Uno"
affects: [14-07]

actuals:
  tokens: 6135
  tasks: 2
  commits: 5
  plan_head_before: fe0e9ac84c096f298b786ffe19cdb65b272af13a
  plan_head_after: 4ff498d202ff6bf63dd0769564dc8fcc69e7b723

tech-stack:
  added: []
  patterns:
    - "Inserted text gets its final form first; counts and places are taken from that"

key-files:
  created:
    - tracking/deviations/14-04-inserted-text.md
    - .planning/phases/14-text-keys-and-theme-animations/deferred-items.md
  modified:
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/tests/text_input.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json

key-decisions:
  - "A single-line box keeps the text behind the caret when several lines are inserted, as RichEdit does and Uno does not"
  - "MaxLength counts the characters that stay in the box; Uno counts before CR LF becomes CR"
  - "AcceptsReturn = false cuts the text to its first line, as Uno does"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "The caret stands directly behind pasted lines, also in the middle of a text, after undo and redo, and with MaxLength"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test text_input inserted_text"
        status: pass
    human_judgment: false
  - id: D2
    description: "SelectedText leaves the new text selected, for the box, its properties and the handlers of its events"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test text_input inserted_text::selected_text"
        status: pass
    human_judgment: false

duration: 40 min
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 04: Paste and SelectedText Summary

**Inserted text gets its line endings before it is counted, so the caret after a paste, MaxLength and the history are right. SelectedText leaves the new text selected, also for a handler that reads the properties.**

## Commits

| Commit | What |
| --- | --- |
| 314c5d7c | test: the caret and the text after a paste with line breaks (red) |
| 581806ed | fix: the caret stands behind pasted lines |
| 3f7eb811 | test: SelectedText leaves the new text selected (red) |
| 2361d72f | fix: SelectedText leaves the new text selected |
| 4ff498d2 | test: a type name that clippy asked for |

## What changed

- **`replace_selection`** has the four steps of the plan: cut to `MAX_PASTE_UTF16`, normalize the new text only, cut to what `MaxLength` leaves, insert. Paste, SelectedText, typed text, a finished composition and PasswordBox all pass there; none of them got a correction of its own.
- **`SelectedText`** selects from the old start to the caret after the insert. `inserted_units` is gone.
- **The selection properties** (`SelectionStart`, `SelectionLength`, `SelectedText`) are written before `TextChanging`, `TextChanged` and `SelectionChanged`. This holds for each edit.
- **`AcceptsReturn` that goes off** cuts the text to its first line.

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| The tests of the caret and of the lost `tail` were red | Table below, commit 314c5d7c |
| Only `replace_selection` changed for the caret (D-94) | Commit 581806ed: no caller changed. The other change there is the switch of `AcceptsReturn`, which inserts nothing |
| The first test of Task 2 was red | Table below, commit 3f7eb811 |
| No golden, browser picture or Cargo.lock changed | `git diff --stat 967c93ac -- tests/golden tests/golden-browser tests/golden-browser-linux Cargo.lock` is empty |

## Red runs

| Test | Before (`left`) | Wanted (`right`) |
| --- | --- | --- |
| `the_caret_stands_behind_pasted_lines` | `("a\rb\rctail", 7, 0)` | `("a\rb\rctail", 5, 0)` |
| `undo_and_redo_keep_the_place_of_pasted_lines`, after redo | `("a\rb\rctail", 7, 0)` | `("a\rb\rctail", 5, 0)` |
| `pasted_lines_keep_the_text_behind_the_caret_of_a_single_line_box` | `("a", 1, 0)` | `("atail", 1, 0)` |
| `max_length_counts_the_characters_that_stay` | `("a\rbtail", 4, 0)` | `("a\rb\rtail", 4, 0)` |
| `text_in_the_box_is_not_normalized_again` | `("a", 1)` | `("aone\rtwo", 1)` |
| `a_very_long_paste_is_cut_at_a_whole_character_and_line_break` | caret 500004 | caret 500000 |
| `a_box_that_no_longer_accepts_return_keeps_its_first_line` | `("one\rtwo", 0, 0)` | `("one", 0, 0)` |
| `when_text_with_line_endings_enters_then_it_is_normalized_as_before`, new expectation | `"ax"` | `"axb"` |
| `selected_text_leaves_the_new_text_selected` | `("one three", 9, 0)` | `("one three", 4, 5)` |
| `selected_text_selects_what_is_in_the_box` | `("a\rb\r two", 4, 4)` | `("a\rb\r two", 0, 4)` |
| `selected_text_that_changes_nothing_reads_the_selection` | `("one two", 7, 0)` | `("one two", 4, 3)` |
| `handlers_see_the_selection_of_selected_text` | the properties say `("three", 4, 3)` in both events | `("three", 4, 5)` |

`when_max_line_paste` was green at once: its text has no line break.

## Size

`cargo xtask size`: 6,958,592 bytes before, 6,959,104 after: 512 more, against the limit of 2 KB for this plan. `max_bytes` is 7,119,974, so 160,870 are left. The base is 4,096 bytes above the last number of plan 14-01, because plan 14-03 is merged as well.

## Checks

- `cargo clippy --workspace --all-targets -- -D warnings`: clean. The first run was red on a type in a new test; 4ff498d2 names that type.
- `cargo test --workspace`: 325 test binaries, 6101 passed, 0 failed, 1 ignored. This ran on 2361d72f. After 4ff498d2, which changes only that type name, the commands of Task 1 ran again: 54, 27, 271 and 11 passed.
- `cargo test -p catalog --test goldens_catalog`: 14 passed.
- `cargo xtask port-status` with the test log, for phases 1 to 9: exit 0. `stub-gate`, `core-purity`, `skia-gate`: exit 0.
- `cargo xtask image-diff --all`: 83 references, 0 failed, 1 more not rendered in this run, as before. The eight TextInput cases differ in 1, 39, 1, 0, 39, 1, 39 and 1 pixels, the same as after plan 14-01.
- The longest paste, 1,200,001 units with CR LF, took 75 ms in the model and 110 ms before (debug build, best of five, other builds were running). No test has a time limit.
- No browser scenario ran. The plan asks for none, and the change is in the core. The scenario input-fonts.mjs pastes only text without a line break and does not use `SelectedText`. The tests of uno-host-wasm passed in the workspace run.
- The port-status log is from the same workspace run on 2361d72f.

## Deviations from Plan

### Where the plan and the code did not agree

**1. A ported test expected the lost tail.** `when_text_with_line_endings_enters_then_it_is_normalized_as_before` comes from Uno, and Uno cuts the whole text of a single-line box at the first line break. The plan wants the text behind the caret to stay. The RichEdit control of Windows (msftedit.dll) decided it: `a\nb` at the start of `tail` gives `atail`, caret 1, and `x\r\ny` in the middle of `ab` gives `axb`, caret 2. So the test now expects `axb` for its paste, SelectedText and input method cases without `AcceptsReturn`. Written down in `tracking/deviations/14-04-inserted-text.md`.

**2. `MaxLength` differs from Uno.** The research says that Uno also removes LF before it cuts. For a paste it cuts first (TextBoxCore.cs:1026-1030). The port follows the plan. It is in the same file. What RichEdit does here was not measured.

**3. "The same text over itself is one undo step, as today" is not what happens today.** `SelectedText = "two"` over `two` does not change the property, so nothing runs, and the history leaves out an edit that does not change the text. The text stays selected and there is no step. This is unchanged and now has a test. The plain RichEdit control does make a step.

### Auto-fixed issues

**1. [Rule 1 - Bug] `Text` and the display could differ after `AcceptsReturn` went off**
- **Issue:** The box kept its second line, but the next edit wrote `Text` through a function that cuts it to the first line.
- **Fix:** Uno's `OnAcceptsReturnChanged` (TextBoxCore.cs:856-868): the text is cut when the property goes off. So no paste meets an old second line in such a box. The cut is a write of `Text`: it also clears the undo history and puts the caret at the start, as each write of `Text` does. The plan says to follow the reference here.
- **Commit:** 581806ed

**2. [Rule 1 - Bug] A handler read the old selection from the properties**
- **Issue:** They were written after the events of an edit.
- **Fix:** One call moved, for all edits, also undo and redo.
- **Commit:** 2361d72f

**3. [Rule 1 - Bug] The `SelectedText` property kept what the app wrote**
- **Issue:** When a handler refused the change, the property did not show the selection. With the rule of the plan ("changed, or the distance is not 0") the same would happen when nothing fits into the box.
- **Fix:** The branch writes the properties back after each set, so its closure only says whether the text changed.
- **Commit:** 2361d72f

## Known limits

- `TextCompositionEnded` still gives the length of the text that the input method sent: 4 for a commit of `x\r\ny`, where the box got 3 characters, or 1 without `AcceptsReturn`. It was so before, and it is in `deferred-items.md`.
- When a handler of `BeforeTextChanging` refuses the cut of `AcceptsReturn = false`, the box keeps two lines, and the next edit makes `Text` and the display differ, as before this plan.
- What WinUI does with two lines when `AcceptsReturn` goes off cannot be read: that code is not in the public sources.

## Prohibitions

- No half of a surrogate pair: `a_very_long_paste_is_cut_at_a_whole_character_and_line_break`, `max_length_counts_the_characters_that_stay`.
- No second normalizing of old text: `text_in_the_box_is_not_normalized_again`.
- No clipboard text or password in a log: text_editing/mod.rs, text_box.rs and password_box.rs hold no print, log or format call that takes text. This was a search, not a test.

## For the next plans

- **14-07:** the selection properties are now right inside `TextChanging`, `TextChanged` and `SelectionChanged` of an edit. An edit still ends with `super::caret_moved::<TextBox>`.
- **14-07:** PasswordBox pastes through the same `replace_selection` with `AcceptsReturn` off: only the first line goes in, and the text behind the caret stays. PasswordBox has its own `apply_model_op`; this plan did not touch it.

## Self-Check: PASSED

All files of the list exist, and the five commits are in the branch.

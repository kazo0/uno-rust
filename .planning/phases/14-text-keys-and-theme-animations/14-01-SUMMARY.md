---
phase: 14-text-keys-and-theme-animations
plan: 01
subsystem: text-input
tags: [ime, caret, text-layout, textbox, passwordbox, browser, win32]

requires: []
provides:
  - "UnicodeText::caret_rect(index): the caret for each index, also in an empty text and behind a last line break"
  - "text_input::update_caret: the one step of prepare_frame that scrolls to the caret, places the caret element and tells the host the IME state"
  - "One caret function for TextBox and PasswordBox (text_editing::update_caret)"
  - "Windows associates the input context only when the IME goes on or off; the browser moves its text field after each frame"
affects: [14-04, 14-07, phase-15, phase-17]

actuals:
  tokens: 21400
  tasks: 3
  commits: 6
  plan_head_before: aa91921de54b9326bca89751f64c891376a249cc
  plan_head_after: 9df42af860a39fd4c6077394aa727486a8f47942

tech-stack:
  added: []
  patterns:
    - "What a host needs from the layout is read in one step after the last layout of a frame and sent only when it differs from the last value"

key-files:
  created: []
  modified:
    - crates/uno-text/src/unicode_text.rs
    - crates/uno-text/tests/layout_rules.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/text_input.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/text_editing/text_box.rs
    - crates/uno-element/src/text_editing/password_box.rs
    - crates/uno-element/tests/text_input.rs
    - crates/uno-theme-fluent/tests/text_context_menu.rs
    - crates/uno-host-win32/src/ime.rs
    - crates/uno-host-wasm/tests/editing.rs
    - apps/catalog/web/input.js
    - tools/wasm/scenarios/input-fonts.mjs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json

key-decisions:
  - "The caret stands on the last pixel of the text block behind the widest line, and its margins take its size back, so it never changes the layout of the text"
  - "The view follows the caret after a change of the text or a collapsed selection, not after a change of a selection with a length"
  - "Windows always lets an 'off' through; only a repeated 'on' is held back"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "After an edit and one frame the host has the caret rectangle of the new text, also in an empty box, after a scroll, a move and another scale"
    requirement: TREE-15
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test text_input frame_caret"
        status: pass
    human_judgment: false
  - id: D2
    description: "The drawn caret is as tall as the line of the text at text scale 1, 1.5 and 2.25, in TextBox and PasswordBox, empty and filled"
    requirement: TREE-15
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/text_input.rs#the_caret_is_as_tall_as_the_text_at_each_text_scale"
        status: pass
    human_judgment: false
  - id: D3
    description: "In the browser the hidden text field stands at the caret after each frame, on both backends"
    requirement: TREE-15
    verification:
      - kind: e2e
        ref: "node tools/wasm/test.mjs input-fonts --case editing"
        status: pass
    human_judgment: false
  - id: D4
    description: "The candidate list of a real Japanese or Chinese input method opens at the first word, on Windows and in the browser"
    requirement: TREE-15
    verification:
      - kind: manual_procedural
        ref: "type with a real input method into an empty TextBox"
        status: unknown
    human_judgment: true
    rationale: "No test drives a real input method; the tests check the rectangle that the host gets"

duration: 64 min
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 01: The caret after the layout of a frame Summary

**The input method and the drawn caret now read the caret in one step after the last layout of a frame. An empty box has a caret, the caret is as tall as the text at each text scale, and Windows and the browser follow it.**

## Commits

| Commit | What |
| --- | --- |
| 910f341e | test: the caret after the layout of a frame (red) |
| bd057fbe | feat: send the caret to the IME after the layout of a frame |
| d114238d | test: the height of the caret in both boxes, and the password box (red) |
| e3749e0d | fix: one caret function for TextBox and PasswordBox |
| e48178ec | test: the hosts follow the caret of each frame (red) |
| 9df42af8 | fix: Windows and the browser follow the caret of each frame |

## What changed

- **Text layout.** `UnicodeText::caret_rect(index)` gives x, y and height for each index. The height of the empty last line is kept in the layout, where it was computed before.
- **The step.** `text_input::update_caret` runs in `prepare_frame` after the last layout and before the key tips. It scrolls to the caret after an edit, places the caret element, lays out once more if that made the layout dirty, and sends (rectangle, input scope, scale of the root) only when it differs from the last value of this root. It asks for no other frame. `notify_caret_changed` only asks for a frame. A focus change, an abandoned composition and a client that goes away still send at once.
- **Both boxes** share the functions that show, place and follow the caret. The copy in PasswordBox and the fixed height of 16 are gone.
- **Windows.** `ImmAssociateContextEx` runs when the IME goes on or off, not for each new place. A destroyed window loses its record.
- **Browser.** input.js wraps `host.frame` and calls `placeIme` after it; teardown puts the original back.

## Acceptance criteria

| Criterion | Evidence |
| --- | --- |
| The first letter and the empty box were red before | Red runs below, commit 910f341e |
| The step sits in `prepare_frame` and nowhere else; no edit calls a layout | One call of `update_caret` in composition_target.rs; `a_frame_sends_a_changed_place_once` checks that an edit alone sends nothing |
| The place at the start of a composition does not move (D-10) | `a_composition_keeps_the_place_where_it_began` |
| One function places the caret for both boxes | `text_editing::update_caret`; `(0.0, 0.0, 16.0)` is found 0 times in both files (4 before) |
| Expected heights come from the layout | The test divides the height of a TextBlock with 100 lines by 100 |
| A test counts that PasswordBox sends no enabled state | `a_password_box_only_ever_sends_off`: focus, 60 letters, Home, text scale 2.25 and root scale 1.5 |
| The browser check is red without the call after the frame | Red run below |
| Pictures before and after | Table below |
| No golden, browser picture or Cargo.lock changed | `git diff --stat 967c93ac -- tests/golden tests/golden-browser tests/golden-browser-linux Cargo.lock` is empty |

## Red runs

| Test | Message before the change |
| --- | --- |
| `an_empty_box_has_a_caret` | `ImeCall { window: 7, enabled: true, caret_x: 0.0, caret_y: 0.0, caret_width: 1.0, caret_height: 1.0, input_scope: 0 }` |
| `the_first_letter_sends_the_place_behind_it` | `left: (0.0, 0.0, 1.0, 1.0)`, `right: (7.79296875, 40.0, 1.0, 19.0654296875)` |
| `the_caret_behind_a_last_line_break_is_on_the_next_line` | `left: Some((11.4296875, 0.0, 19.06543))`, `right: Some((0.0, 19.06543, 19.06543))`. So assumption A2 of the research was right: the caret stayed on the first line |
| `a_moved_or_scrolled_box_sends_its_new_place`, `another_scale_sends_the_same_place_again` | `one call for the frame: []` |
| `the_caret_is_as_tall_as_the_text_at_each_text_scale` | `TypeIndex(451) with "" at 1: 16 for a line of 19.07` |
| `a_password_box_only_ever_sends_off` | `letter 11: the caret is at 154` in a view of 150 |
| `shift_f10_opens_the_menu_of_an_empty_box_at_its_caret` | `TextBox: (0.0, 37.0), (11.0, 25.0)` |
| `a_moved_caret_does_not_associate_the_context_again` | `left: [1, 1, 1]`, `right: [1, 0, 0]` |
| Browser, without the call after the frame | `FAIL editing.raster.ime.at_caret_after_the_frame {"ime":[1,587.3515625,446,1,19.0654296875,3],"sink":[571,446,19.0654],"before":[571,446,19.0654]}` |

In all, 13 tests of `frame_caret` and one unit test of `text_block` were red for Task 1. The heights and the menu were measured on the state before the plan, because Task 1 already gave an empty text its caret; at commit d114238d the PasswordBox test was red. The three `caret_rect` tests in layout_rules.rs could not compile before the function existed and came with it. The changed test in uno-host-wasm/tests/editing.rs was green at once, because Task 1 had already done the work. With "follow the caret in every frame" put in for one run, `a_view_that_a_person_scrolled_stays` and `a_drag_past_the_edge_does_not_jump_back` turned red.

## Size

`cargo xtask size`: 6,950,912 bytes before, 6,954,496 after: 3,584 more, against the limit of 6 KB for this plan. `max_bytes` is 7,119,974, so 165,478 are left.

## Pictures

Different pixels of each TextInput case, before and after:

| Case (`catalog-textinput-…-100`) | Windows before | Windows after | Browser raster before | after | Browser WebGL before | after |
|---|---|---|---|---|---|---|
| dark-ts100 | 4 | 1 | 0 | 3 | 0 | 3 |
| dark-ts100-focused | 39 | 39 | 0 | 0 | 0 | 0 |
| dark-ts200 | 18 | 1 | 0 | 18 | 0 | 18 |
| highcontrast-ts100 | 0 | 0 | 0 | 0 | 0 | 0 |
| highcontrast-ts100-focused | 39 | 39 | 0 | 0 | 0 | 0 |
| light-ts100 | 4 | 1 | 0 | 3 | 0 | 3 |
| light-ts100-focused | 39 | 39 | 0 | 0 | 0 | 0 |
| light-ts150 | 11 | 1 | 0 | 10 | 0 | 10 |

No other case changed: not one of the 84 on Windows, not one of the 65 stems on raster or WebGL (three repeats each gave the same number). The counts of the bounded comparison with the Windows pictures (`windows_bounded`) are the same as before for all 260 entries.

The two columns say the same thing from two sides. `tests/golden` is Uno's own picture; `tests/golden-browser` is a picture of this port with the old caret of 16 pixels. The 3, 18, 3 and 10 pixels that now differ in the browser are one column (x = 35) at the lower end of the caret, and there the new picture has the colour of Uno's picture, except for the last pixel at 200 % (255 here, 223 in Uno). All cases pass their limit (0.01 % of the pixels, about 73). No reference was written: `tests/golden-browser` and `tests/golden-browser-linux` keep the short caret, as D-07 says.

## Checks

- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo test --workspace`: 325 test binaries, 6069 passed, 0 failed, 1 ignored.
- The verify commands of the three tasks: green. Those of Task 1 ran again after its commit, before the next task.
- `cargo xtask port-status` with the test log, for phases 1 to 9: exit 0. `stub-gate`, `core-purity`, `skia-gate`: ok.
- `cargo xtask image-diff --all`: 83 references, 0 failed (1 more was not rendered in this run, as before).
- `cargo test -p catalog --test browser_metrics`: 3 passed. `node tools/wasm/test.mjs input-fonts`: `INPUT-FONTS_OK assertions=300`.
- `node tools/wasm/test.mjs catalog --case pairs`: `CATALOG_OK assertions=564`, before and after.
- `git diff --stat 967c93ac -- tests/golden tests/golden-browser tests/golden-browser-linux Cargo.lock`: empty.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 1 - Bug] The empty last line was no line for the arrow keys and the pointer**
- **Found during:** Task 1. As soon as the caret can stand behind a last line break, Up and Down did nothing there, and a click went to the first line.
- **Fix:** `index_at` has Uno's rule for that line (UnicodeText.cs:2412-2447), and `text_block_layout_lines` contains it. Both also serve the selection of a TextBlock and its automation.
- **Tests:** `the_empty_last_line_is_a_line`, `a_point_on_the_empty_last_line_is_the_end_of_the_text`
- **Commit:** bd057fbe

**2. [Rule 1 - Bug] A caret at the right edge pushed the edge away**
- **Issue:** The caret element took part in the measure of the text view. With right alignment each new caret made the view one pixel wider.
- **Fix:** Its right and bottom margins take its size back, and behind the widest line it stands on the last pixel of the block. Uno makes the block one pixel wider instead, which here would change the width of each box.
- **Test:** `a_right_aligned_caret_stays_inside_and_at_rest`
- **Commit:** bd057fbe

**3. [Rule 1 - Bug] `follow_pointer` rounds y up as well**
- **Issue:** Uno rounds only x up. Layout puts the scrolled text on whole pixels, so up to half a pixel of the caret was cut at the lower edge. This also applies to a drag with the pointer.
- **Commit:** bd057fbe

### Other differences

- **The view does not follow a selection that has a length.** The plan says "text or selection changed". The box does not know which end of a selection moves, and the drawn caret stands at its start, so Shift+Right after a drag would have jumped back to the start. Shift with an arrow key past the edge scrolls as little as before.
- **Windows: "off" always goes through.** The plan holds back each repeated state. Then an old record under a reused window handle could leave the IME on in a PasswordBox. "Off" comes only with a focus change, so nothing is lost.
- **On right-to-left text the caret stands at the right edge of its character.** That is where Uno draws it; it was the left edge.
- **Files outside the list of the plan:** crates/uno-element/src/input_manager.rs (one field for the last state) and crates/uno-theme-fluent/tests/text_context_menu.rs (one test).
- **Two old tests run a frame first**, as planned. The one for the password scope now checks that no "on" comes, because the frame no longer repeats "off".
- **Two tests of Task 2 changed together with the fix (e3749e0d).** The default font of the tests has no U+25CF, so a masked text gets the taller line of another font: the height test uses `*`, and the menu test allows 1.5 pixels, as its neighbours do.

## Known limits

- In a font without U+25CF the caret of a PasswordBox grows by about a pixel with the first letter, because the line does.
- No real input method was used. The tests check the rectangle that a host gets, not the list that the system opens.

## For the next plans

- **14-04:** a change of the text or the selection ends with `super::caret_moved::<TextBox>`; do not call `notify_caret_changed` or place the caret there. A test needs `prepare_frame` to see the new caret; `root.layout()` alone does not run the step.
- **14-07:** the PasswordBox calls `super::caret_moved::<PasswordBox>` in the same places. The new functions stand in text_editing/mod.rs before `context_menu_show_position`.
- **Phase 15:** the driver has nothing to do for the caret except to call `prepare_frame`; `set_ime_state` comes from inside it, at most once per frame, plus once for a focus change. In the browser `placeIme` must run after each frame, not only after input. On Windows a repeated "on" must not associate the context again.
- **Phase 17:** `When_IME_Text_Selection_And_Layout_Changes_Update_Session` is ported for the caret rectangle only. The text and the selection for the host are still open (D-06).

## Self-Check: PASSED

All 16 files of the list exist, and the six commits are in the branch.

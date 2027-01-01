---
phase: 14-text-keys-and-theme-animations
fixed_at: 2026-12-31
review_path: .planning/phases/14-text-keys-and-theme-animations/14-REVIEW.md
iteration: 1
findings_in_scope: 7
fixed: 6
skipped: 1
status: partial
---

# Phase 14: Code Review Fix Report

**Source review:** 14-REVIEW.md (WR-01, WR-02, IN-01) and 14-SECURITY.md (T-14-09, T-14-14, T-14-21, T-14-30)
**Summary:** 7 points in scope, 6 done. T-14-30 is a question for the owner and was only looked up.
**Where it was checked:** in the isolated worktree of the fix, on Windows, on `49dc3797`, the last commit that changes the program; the compiled pages and
the pictures as well. The base is `db64f0e0`.

| Finding | Commit | Status |
|---|---|---|
| WR-01 | `21172f21`, browser `49dc3797` | fixed: requires human verification (a real input method) |
| WR-02 | `5cc8e0c2` | fixed, in another place than planned: requires human verification (the picture of a pressed element) |
| IN-01 | `f9813c13` | fixed |
| T-14-14 | `900bea36`, `ecc75613` | fixed, with a recorded deviation: requires human verification (WinUI does not enter the state) |
| T-14-09 | `9add2e2c` | fixed for the name; a guessed number still works |
| T-14-21 | `993711f8` | comment and test only, as in WinUI and Uno |
| T-14-30 | none | open, for the owner |

## Fixed issues

### WR-01: On Windows, a composition goes on in the next text box

**The core** (`text_input.rs`, `on_focus_changed`) sends "off" and then "on" when a composition was open and the next element takes text. An element
without text and a password box get one "off", and without a composition nothing changed.

**The Windows host** (`ime.rs`, `apply_state`) ends the composition itself before it takes the context away:
`ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_CANCEL, 0)`. So `abandon_composition` does not rest on `ImmAssociateContextEx` any more either. The
function and the constants are in the feature of `windows-sys` that the crate has already.

- The state of the window is reset before the call and no borrow is held over it. What comes back for this window inside of the call gives no event, so
  the client hears of the cancel once, from the core.
- An empty composition string that comes later, when nothing is open, gives no event either. Before, it started a composition.
- A composition in another window and a moved caret do not call it.

**Uno completes the word** (`CPS_COMPLETE`, `Win32ImeTextBoxExtension.cs:65-88`), so it stays in the old box. The port drops an open word since plan
11-10, and it still does. Uno's comment there says that the messages come back inside of the call. **Record:** point 8 of
`tracking/deviations/11-10-text-composition-events.md`, brought up to date.

**Red before the change.** `a_composition_does_not_go_on_in_the_next_text_box`: left `["cancelled", "ime:on"]`, right `["cancelled", "ime:off", "ime:on"]`.
`off_ends_the_open_composition_of_the_window_once`: `off: once, before the context goes`, left `[]`, right `[(1, [])]`. With only the part for the messages
that come back switched off, left `[(1, [Update { text: "か", .. }, Commit { text: "か" }])]`; with only the part for the late string switched off, left
`[Update { text: "", .. }]`, right `[]`.

**The browser host had the same fault** and is fixed in `49dc3797`. It kept only the last state of a call, so an "off" with an "on" behind it changed nothing.

- `ImeState` counts the offs, and `uno_ime_state` gives the count as field 7. There is no new export.
- When `input.js` sees another count during a composition, it counts a cancel, sends nothing more of it, and ends it in the browser with a blur and a focus of
  the hidden text field. Chrome then sends `compositionend` with the whole text; that and a later one stay in the page.
- Inside of a composition event the blur waits for the end of the event. Chrome goes on with its update after the handler, so an earlier blur would come
  before the text, and the input method would not hear of the end after it.
- Each composition event looks at the count before it does anything. A timer of the app can have ended the composition since the page last looked; without
  this its next update would open one in the core that nobody ends, and an old "off" would end a new composition.

**Red before the change.** `an_off_shows_behind_the_on_that_follows_it`: the count stays 0. In the browser 12 checks of `input-fonts --case page`, among them
`page.boxes.next_box.ends_the_composition` (packets `[13,14,14,15]`, so an update and a commit went to the next box, want `[13,14]`) and
`page.boxes.next_box.next_one_commits_once` (3 characters, want 1). With parts of the change switched off: without the wait `page.composition.inside_start`
and `inside_update`; without the blur `page.composition.button`, `text_by_code` and the two of `page.boxes`; without the look before each event
`page.composition.text_by_a_timer` and `off_before_the_start`.

**What the browser checks do not show.** The blur and the wait are checked by order only: the last thing the browser does is to leave the text field. Without
them the packets, the text and the next composition in headless Chrome are the same; they are there for the input method behind the browser. "Other code" is
a paste through `uno_clipboard_command`, and inside of a composition event it comes right after the packet, not in a handler inside of the call. Only the Rust
test sets `Text`. A Button stands for "no text box"; a press on an empty spot and the Tab key in a composition were not run.

### WR-02: A pressed element scales about its corner in a later theme animation

**Not as planned.** The plan was to take `CenterX` and `CenterY` back with `clear_value` in `set_2d_transform_origin_values`, and to check that no
picture jumps while the element is still pressed. That was tried, and it does jump:

- **With a `BeginTime`.** The centre is gone when the animation is made, the origin comes when it runs. An element of 100 that is still pressed went from
  0 to 97 in place of 1.5 to 98.5 for the 300 ms in between.
- **The other way round.** A press while the origin is there writes the centre again, and the two add up: -5 to 100.

So the fix is where the two are added (`theme_layer.rs`, `matrix_about`): an origin takes the place of the centre. Nothing is written, so there is
nothing to put back when an animation stops, and the order does not matter. No timeline more, and no existing test changed.

`expected_point` in the older test still adds centre and origin. It is right as long as no case of that test has both.

**Red before the change:** `a_press_does_not_move_the_middle_of_another_animation` (DragItem, DropTargetItem, DrillIn, DrillOut; pressed before, still
pressed, still pressed with a `BeginTime`, pressed again after it): `DragItem after 0 ms, still pressed: false, at 20 ms: -2.6297302 to 100`.

### IN-01: The clip of a ComboBox list stays when `PopupBorder` is not the child of the popup

As the review says: the clip goes from the part `PopupBorder`, and from the child of the popup only when the template has no such part.

**Red before the change:** `an_open_list_inside_of_another_element_stays_whole`: `4 to 1: (0.0, -18.689545) of 46`.

### T-14-14: A transition whose own storyboard cannot begin never ends

A begin that fails counts as completed (`visual_state_manager.rs`). It is counted at the end of the state change, when the old storyboards are stopped
and nothing is borrowed. When a handler went on to another state in between, it does nothing. The failed storyboard loses its handler at once, so a
later run of it by the app is not counted a second time. A generated storyboard beside it runs to its end first.

**WinUI does something else.** `GoToState` fails with an error (`VisualStateManagerActuator.cpp:199`, `:214`) before `BeginTransitionToState` (`:219`):
the state is not entered and no event is raised. The port has no error to return there, and a state without a transition already goes on when its
storyboard cannot begin. **Record:** `tracking/deviations/14-failed-transition-begin.md`.

**The tooltip** (`tool_tip.rs`, `will_not_complete`) read the counter that changes now. It asks for a storyboard that does not run, which gives the same
answer as before, so such a tooltip still closes at once. One comment in its test said that the transition never ends and is corrected.

**Red before the change:** `a_transition_whose_storyboard_cannot_begin_still_ends`: `0 ms generated, animations: true: once`, left `[]`, right
`["Changed Normal->Faded"]`. `a_storyboard_that_could_not_begin_counts_once`, with the handler left in place: left `["Changing Normal->Faded",
"Changed Normal->Faded"]`, right `["Changing Normal->Faded"]`.

### T-14-09: The C interface reaches the hidden properties

`uno_property_by_name` answers `UNO_ERR_UNKNOWN_PROPERTY` for each name with the character U+0001, with the same message as for an unknown name. There is
no list of names.

**More than planned:** `uno_register_property` refuses such a name. A caller who came before the first theme animation got the number of the property that
the theme layer then uses, with a kind of their choice.

**A number can still be guessed.** The numbers of run-time properties count up from `0x40000000`. A probe set the hidden opacity of a `Border` with the
first of them through `uno_set_f64`, read it back, and `uno_property_value_kind` gave its kind. Before the first theme animation of the thread the answer
is "unknown property". The value is stored as it is, also NaN, and the drawing limits it to 0 to 1 (NaN is 1). So a caller can hide an element, or shift
one that is pressed or animated, which `Opacity` and `RenderTransform` allow too. From reading: `AutoSuggestBox.TextMemberPath` takes a name as it is, so it can read such a
value from an item that is an element. It cannot write it.

**Red before the change:** `the_hidden_properties_of_the_theme_layer_have_no_name_here`: for the name, left `(0, 1073741824)`, right `(-2, 7)`; for the
registration, left `(0, 1073741824)`, right `(-11, 7)`.

### T-14-21: An accelerator above a PasswordBox gets the letters

WinUI and Uno do the same, so the behaviour is as before.

- **WinUI at `14364e6c`:** each element on the way up runs its accelerators and does not ask whether the key is text: `uielement.cpp:11926-11970`, and
  for a control `Control_Partial.cpp:481-516`. Only the search in the whole window asks (`KeyboardInputProcessor.cpp:181-186`).
  `ContentDialog_Partial.cpp:1677-1691` counts on it: it marks the letters so that a text box in the dialog still gets them. The source of the text box
  itself is not public, so what it does with the key before is not checked.
- **Uno at `2644c82a6f`:** `UIElement.mux.cs:642-696`; `PasswordBox.cs:575-588` sets the mark that only the global search reads.

The comment of `letters_and_digits_of_a_password_run_no_accelerator` says now that it is about accelerators beside the box.
`an_accelerator_above_a_password_box_runs_for_a_letter` shows the case. **No red run:** nothing changed, and the test was green at once.

### T-14-30: An access key clicks a Button behind an open dialog

**Nothing was changed.** WinUI at `14364e6c` has no check for a dialog: the root scope holds all visible roots
(`components/AccessKeys/inc/TreeAnalyzer.h:37-45`, `:80-92`, with `core/dll/VisualTree.cpp:1243-1256`), an element only has to be visible and enabled
(`TreeAnalyzer.h:198-202`), and the action does not ask either (`AccessKeysOwner.h:44-63`). The access keys come before the key goes its way
(`KeyboardInputProcessor.cpp:142-152`), so the handler of the dialog does not see it. WinUI itself was not run.

## Checks

On `49dc3797`, all in the worktree of the fix; what comes after it is documents. The base was run with the same commands.

| Check | Result |
|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --no-fail-fast` | exit 0; 6232 passed, 0 failed, 1 ignored, 1 skipped. Base: 6222 passed, 0 failed, 1 ignored, 1 skipped. The 10 more are the 9 new tests, one of them with both themes |
| skipped in both | `synthetic_touch_and_pen_streams_arrive_as_input_events`: it takes the focus of the desktop, and is fixed on another branch |
| `cargo xtask port-status --check` with the log and phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate`, `xaml-check`, `template-contract --check` | exit 0 |
| `cargo xtask image-diff --all` | exit 0; 83 references, 0 failed; 1 more not rendered in this run, as before |
| picture candidates against the base, byte for byte | 84 of the workspace run and 65 of the compiled catalog are the same |
| `cargo xtask size` | 6,970,368 bytes, base 6,969,344 (+1,024), limit 7,119,974 |
| `cargo test -p uno-theme-fluent --features compiled` | exit 0; 540 passed |
| `cargo test -p catalog --features compiled` | exit 0; 110 passed |
| `tools/wasm/build.ps1 -Mode Adapter` | exit 0, `ADAPTER_SMOKE_OK groups=5` |
| `input-fonts --case editing`, `--case page` and `--case routing` (headless Chrome) | exit 0; 69, 50 and 175 checks. 23 of `page` are new and show the fix in the browser |
| `catalog --case live` (headless Chrome, Release and Diagnostic) | exit 0; 345 checks |

No golden, reference, tolerance, limit or size budget changed, no expectation of an existing test changed, and no crate was added.

## What is left

- **On Windows, only a real input method can show:**
  - that `CPS_CANCEL` ends the word in Microsoft's Japanese, Chinese and Korean input methods and that the next box starts empty;
  - that the candidate window closes, and that the input method is ready after off and on in one call;
  - what comes back, and when. Inside of the call everything is left out; the tests play it with messages of their own, and not through the window
    procedure. An end that comes only after the next composition began would cancel that one, and a result that comes late would go into the next box.
- **Only a real input method in a real browser can show:**
  - that the blur and the focus end the word in the input method too, and close its candidate window. In headless Chrome the scenario plays the input method;
  - what the input method sends after that. A late `compositionend` stays in the page, but text that comes as a plain insertion looks like typing and would
    go into the new box;
  - what a press with the mouse does. Chrome may commit the word itself before the page gets the press; then it stays in the old box;
  - that the keyboard of a phone stays open over the blur and the focus.
- **A composition that began on an element without text** (a Button has the focus) is unknown to the core, so no "off" comes, and in the browser it goes on in
  the text box that gets the focus. It was so before, and this is from reading, not from a test. Point 8 of `tracking/deviations/11-10-text-composition-events.md` says so.
- **A commit with a new composition in one message** gives two events. When a handler of the first moves the focus, the second still goes to the new
  element. It was so before, and there is no test.
- **A `CurrentStateChanging` handler that goes to another state** while the change takes no time: the outer state is the current one at the end. Seen
  while the test for T-14-14 was written, and not touched. It is in `deferred-items.md`.
- **T-14-30** waits for the owner.

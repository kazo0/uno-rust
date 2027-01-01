---
phase: "14"
slug: "text-keys-and-theme-animations"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-31"
---

# Phase 14 — Security

> Threat register, accepted risks and audit trail for the text input, the keys and the theme animations.

The gsd-security-auditor wrote this register on 2026-12-31. It holds 31 threats: 28 closed, 0 accepted, 2 pending and 1 open, T-14-30 (medium). None is open at the blocking severity (high). T-14-09, T-14-14 and T-14-21 were open in the audit; the fixes of 14-REVIEW-FIX.md closed them on the same day. The two pending ones belong to plan 14-09, the owner's checks, which has not run.

**T-14-30 needs an answer of the owner, and 14-09-PLAN.md does not ask for it.** That plan has not run, so the question can still go in.

## Scope and method

- The register covers all ten plans: T-14-01 to T-14-29, and T-14-SC, which repeats in every plan. The audit added T-14-30.
- The audit read `038a13a9`. The base of the phase is `6f9894a0`.
- **Checked by reading only.** The audit ran no build and no test, because other work used the PC. A named test exists and checks the named thing; that it passes is a claim of the summaries and of the orchestrator. No log was read. A claim in a summary was not taken as evidence.
- WinUI's source was read at `61382c07e`, not at the revision that the port names (`14364e6c`). Uno's was read at the named one (`2644c82a6f`). For T-14-14, T-14-21 and T-14-30 the fixes read WinUI again, at `14364e6c`.
- The line numbers are those of `038a13a9`. The rows that the fixes changed name tests in place of lines.
- A row is closed when the threat is stopped at the right place; the evidence names any missing clause. **A row is open when a way that the row itself names is not stopped,** also when the planned mitigation was built. This is stricter than in the register of phase 12.1.
- No summary has a `## Threat Flags` section. New surface without a threat ID is listed below.

**Paths:** `el` = `crates/uno-element`, `anim` = `crates/uno-anim`, `xaml` = `crates/uno-xaml`, `xamlc` = `crates/uno-xamlc`, `capi` = `crates/uno-capi`, `win32` = `crates/uno-host-win32`, `fluent` = `crates/uno-theme-fluent/tests/theme_animations_fluent.rs`, `browser.rs` = `apps/catalog/src/browser.rs`, `build.ps1` and `catalog.mjs` are in `tools/wasm` and `tools/wasm/scenarios`. All are relative to the repository.

## Trust Boundaries

| Boundary | Description | Data crossing |
|---|---|---|
| Input method to text box | The core tells the system where the caret is and whether an input method may work | Caret rectangle, input scope, composed text |
| Clipboard to text box | Text of any length and form comes in | Text |
| Key to action | A key runs an accelerator, an access key or an edit | Keys, also those of a password |
| XAML file to loader and compiler | Markup picks the parts of a platform and names targets of animations | Names, numbers, file names |
| App to core | Handlers run in the middle of a layout, a state change, a close or a key | Events |
| C interface to core | A caller sets properties by number | Names, numbers |
| Diagnostic package to public package | Test exports must stay out of the public one | Exports |
| Person to public repository | The notes of the owner's checks are public | Results, names |

## Threat Register

Category: S spoofing, T tampering, R repudiation, I information disclosure, D denial of service, E elevation of privilege.

| ID | Plan | Cat. | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|---|
| T-14-01 | 14-01 | I | PasswordBox in the new caret step | high | mitigate | `el/src/text_input.rs` 345-351: a password scope gives no state, and the rectangle is not asked for. This is the only call of `caret_rect`, and every message to the host goes through it or says "off" (183, 355, 389, 435). `el/src/text_editing/password_box.rs` 1049 always gives the password scope. Second guard: `win32/src/ime.rs` 607. `el/tests/text_input.rs` 6723 | closed |
| T-14-02 | 14-01 | D | caret and layout chase each other | medium | mitigate | `text_input.rs` 377-397: at most one more layout pass (385), no loop, no request for a frame; sent only when it changed (391). One call, in `el/src/composition_target.rs` 189. `tests/text_input.rs` 6343, 6502 | closed |
| T-14-03 | 14-01 | D | handler changes focus or tree while the caret is sent | medium | mitigate | `text_input.rs` 378-388: no borrow is open during the calls, and the focused element is looked up again after the layout. `tests/text_input.rs` 6602 | closed |
| T-14-04 | 14-01 | D | input context associated for each frame | medium | mitigate | `win32/src/ime.rs` 617: only when "enabled" changes to on, and for each "off". 1048 counts the calls | closed |
| T-14-27 | 14-01 | I | new window with the handle of an old one | medium | mitigate | `ime.rs` 518-525 forgets the record. It is called by `win32/src/wndproc_hook.rs` 135 in `remove`, which runs when the window is destroyed (187-192) and when the host drops it (`win32/src/host.rs` 1248). An "off" is never skipped, so it does not rest on the record at all. `ime.rs` 1048 | closed |
| T-14-05 | 14-02 | T | folder of a variant | low | mitigate | Names come from `xaml/src/namespace.rs` 101, 130. `xamlc/src/lib.rs` 201-253 removes only files with our header, looks only in the folders of the platforms and follows no link. `xamlc/tests/build_modes.rs` 1023 keeps files written by hand; 970: a page in a folder named `wasm` does not choose the output folder | closed |
| T-14-06 | 14-02 | I | `uno_diag_platform` in a public package | low | mitigate | `browser.rs` 804-812 is behind `browser-diagnostic`. `build.ps1` 325 exports it only there; 765 stops a Release package that has `uno_diag_`. `catalog.mjs` 228-230 looks again in the running public package | closed |
| T-14-07 | 14-02 | T | content for another platform is used without a sign | medium | mitigate | One rule, `xaml/src/namespace.rs` 141. `xaml/tests/conditional.rs` 539; `build_modes.rs` 939, 1118 (loader and compiler for four platforms), 1174; `xaml-check` in `.github/workflows/ci.yml` 152; in the browser `catalog.mjs` 234. Missing clause: what a real build for Android or iOS picks was never run | closed |
| T-14-08 | 14-03 | D | values that are not finite in the layer | medium | mitigate | `el/src/theme_layer.rs` 167 (clamped, NaN is 1), 198 (such a matrix is none), 211 (the clip falls back to the bounds). `el/tests/theme_animations.rs` 2102, 2244, 2412 | closed |
| T-14-09 | 14-03 | T | hidden property set from XAML or through the C interface | low | mitigate | XAML and property paths are stopped: `xaml/tests/loader.rs` 203, `el/tests/theme_animations.rs` 2478. The C interface knows no name with U+0001, for reading the number and for registering (`capi/src/exports.rs`, `is_hidden`): `capi/tests/capi.rs`, `the_hidden_properties_of_the_theme_layer_have_no_name_here`. Missing clause: a guessed number still works, see below | closed |
| T-14-10 | 14-03 | D | stale number of a runtime property | medium | mitigate | `theme_layer.rs` 53-74 looks the number up by name each time and keeps none. `el/tests/theme_animations.rs` 2438 | closed |
| T-14-11 | 14-03 | S | a part outside the clip takes a click | low | mitigate | One function, `el/src/framework_element.rs` 862, for drawing (`el/src/ui_element.rs` 1344) and hit test (`el/src/hit_test.rs` 254). `el/tests/theme_animations.rs` 2244, 2377 | closed |
| T-14-12 | 14-04 | D | very long paste | low | mitigate | `el/src/text_editing/mod.rs` 767 cuts to 1,000,000 units (437) before the line endings are changed. `tests/text_input.rs` 6903. Missing clause: `insert_str` (709) makes one copy of the whole text before the cut, as before the phase | closed |
| T-14-13 | 14-04 | T | half of a surrogate pair | low | mitigate | Both cuts use `whole_units` (`text_editing/mod.rs` 767, 778, 1151); CR and LF stay together (768-769). `tests/text_input.rs` 6868 (an emoji at `MaxLength`), 6903 | closed |
| T-14-14 | 14-05 | D | a begin that fails leaves a state half started | medium | mitigate | An unknown name costs one timeline (`el/src/visual_state_manager.rs` 860-878) and a failed begin stops its storyboard (`anim/src/storyboard.rs` 493-504). `anim/tests/dynamic_timeline.rs` 272, `el/tests/visual_state_manager.rs` 1485, `el/tests/theme_animations.rs` 2828. In a transition a failed begin counts as completed: `el/tests/visual_state_manager.rs`, `a_transition_whose_storyboard_cannot_begin_still_ends` and `a_storyboard_that_could_not_begin_counts_once` | closed |
| T-14-16 | 14-05 | D | generated objects pile up, or an open borrow | medium | mitigate | `anim/src/dynamic_timeline.rs` 115-123 takes the children out of the state first. `anim/tests/dynamic_timeline.rs` 228, 256, 388 | closed |
| T-14-17 | 14-06 | D | popup waits for a fade that never ends | medium | mitigate | `el/src/tool_tip.rs` 330-360, asked after the state change (813). `el/tests/tool_tip.rs` 3012 (no target, unknown name), 3076 (animations off), 3089 (hidden). An endless `Closed` storyboard never closes, as in WinUI | closed |
| T-14-18 | 14-06 | T | loader and compiler accept different markup | medium | mitigate | The guard that dropped theme animations is gone (`xamlc/src/emit/resources.rs` 66). Loader: `xaml/tests/loader.rs` 83. The Fluent tests run with the loaded and with the compiled theme (`fluent` 57-88); the compiled half needs the feature `compiled`, which `ci.yml` 214 sets. `xaml-check` in `ci.yml` 152 | closed |
| T-14-19 | 14-06 | D | objects of closed tooltips stay | low | mitigate | `el/tests/tool_tip.rs` 3101: 50 rounds, no object is left | closed |
| T-14-20 | 14-07 | E | key runs an action whose control is disabled or hidden | medium | mitigate | Access keys: `el/src/access_keys/tree_analyzer.rs` 170-189 (visible, enabled with its ancestors, in the tree), and again before the action in `owner.rs` 146-147. Accelerators: `el/src/keyboard_accelerator_utility.rs` 181 (visible), 273 (parent enabled). `el/tests/access_keys.rs` 1272, `tests/text_input.rs` 7221. Missing clauses: a handler of `AccessKeyInvoked` that removes the control does not stop the default action, as in WinUI; a control behind a dialog, see T-14-30 | closed |
| T-14-21 | 14-07 | I | letters of a PasswordBox reach accelerators of the app | low | mitigate | The rule of the TextBox is there (`password_box.rs` 444, `text_editing/mod.rs` 124) and stops the global accelerators (`el/src/keyboard.rs` 427). `tests/text_input.rs`, `letters_and_digits_of_a_password_run_no_accelerator`. An accelerator on an element above the box still runs, as in WinUI at `14364e6c` and in Uno: nothing was changed there, and no decision of the owner is recorded. `an_accelerator_above_a_password_box_runs_for_a_letter` shows it. See below | closed, as in WinUI |
| T-14-22 | 14-07 | D | handler changes the collection or removes the box | medium | mitigate | `keyboard_accelerator_utility.rs` 681-724: the route and the list of accelerators are collected before the handler runs, and the box does nothing afterwards. `tests/text_input.rs` 7396 (owner out, other out, focus moved, accelerator removed), `el/tests/access_keys.rs` 1318 | closed |
| T-14-23 | 14-08 | D | size zero or a value that is not finite | medium | mitigate | `el/src/dropdowns/combo_box.rs` 1185 leaves before the settings are written; offsets see T-14-15; the layer see T-14-08. `fluent` 409: ToggleSwitch, ProgressBar and ComboBox with size zero, ListViewItem with odd offsets. Missing clause: the plan wants a test for each control; the drag states of a tab are not in it | closed |
| T-14-24 | 14-08 | S | opening list takes a click in a part that is not visible | low | mitigate | The shared clip of T-14-11. `fluent` 623 | closed |
| T-14-29 | 14-08 | D | state change inside the layout of the popups | medium | mitigate | `combo_box.rs` 1166 asks whether the list is open, 1200 sets "placed" before the state changes (1201), no borrow is open. `el/src/popup_root.rs` 324-328 goes over a copy. The layout loop has a limit (`el/src/layout_manager.rs` 47). `fluent` 799, `el/tests/dropdowns.rs` 1066 | closed |
| T-14-25 | 14-09 | I | names, PC names or typed text in the notes | low | mitigate | Plan 14-09 has not run; there are no notes yet | pending |
| T-14-26 | 14-09 | R | an answer that nobody gave | medium | mitigate | Plan 14-09 has not run; no answer is recorded | pending |
| T-14-15 | 14-10 | D | offset that is not finite | medium | mitigate | `el/src/theme_animations.rs` 104-109 reads every offset and length, and gives 0 when the value is not finite as `f32`. `el/tests/templates.rs` 963 (NaN, both infinities, 1e300) | closed |
| T-14-28 | 14-10 | D | popup stays open, or a handler opens it again in a close | medium | mitigate | `tool_tip.rs` 314-325 (the app leaves the state), 330 (nothing will end it), 790-815 (looks last, because a handler may open it again). `el/tests/tool_tip.rs` 3012, 3133, 3157, 3190, 3220, 3238 | closed |
| T-14-SC | all ten | T | package installs | high | mitigate | `Cargo.lock`, every `Cargo.toml`, every `package.json` and `.github` are identical to `6f9894a0`. The lines added to the scripts load nothing. Look again after 14-09 | closed |
| T-14-30 | added by the audit | E | access key clicks a Button behind an open dialog | medium | mitigate | See new threats | **open (non-blocking)** |

## Open threats, and those that the fixes closed

**Critical, high:** none.

**Medium:**

- **T-14-14: a transition whose own storyboard cannot begin never ends. Closed by `900bea36`;** what follows is the finding.
  - **What happens.** `visual_state_manager.rs` 839 throws the error of the begin away. The state change waits for one `Completed` from each storyboard (427), and a storyboard whose begin failed raises none (`storyboard.rs` 498). The setters and the storyboard of the new state are never applied and `CurrentStateChanged` is not raised, until the control goes to another state. Going to the same state again with transitions does not help.
  - **When.** A theme animation without a target in the storyboard of a `VisualTransition` that also has a `GeneratedDuration`. An unknown name is no such case, it is dropped first.
  - **Why open.** The fault is older, for plain animations. But before the phase a theme animation was no timeline for the port (`anim/src/timeline.rs`, `is_timeline`, at `6f9894a0`) and got into no storyboard, so the phase added a new way to it. The row names just this result. 14-05-SUMMARY and 14-10-SUMMARY say the same under "Doubtful"; only the tooltip gets over it (`tool_tip.rs` 330).
  - **Why not more than medium.** It needs a mistake in the markup of the app, and the next state ends it.
  - **Now.** A begin that fails counts as completed, once. WinUI does not enter such a state at all (`VisualStateManagerActuator.cpp:195-219`); the difference is in `tracking/deviations/14-failed-transition-begin.md`.
- **T-14-30,** below. **Open.**

**Low:**

- **T-14-09: the C interface reaches the hidden properties. Closed by `9add2e2c`;** what follows is the finding.
  - **What happens.** `capi/src/exports.rs` 1283 finds every property by name, also one that is registered at run time. After the first theme animation ran on the thread, a caller that passes the exact name with the character U+0001 gets the number, and `uno_set_f64` (607) sets it. The row names the C interface, and no test covers it. 14-03-SUMMARY calls it a decision for the owner.
  - **Why low.** The caller is code in the same process and can set the real `Opacity` too. Values that are not finite are caught (T-14-08).
  - **Now.** `uno_property_by_name` answers as for an unknown name, and `uno_register_property` refuses such a name.
  - **What is left.** The numbers of run-time properties count up from `0x40000000`. A caller who guesses one can set the hidden opacity or origin with the setters of the C interface, after the first theme animation of the thread. The reasons under "Why low" hold for that too.
- **T-14-21: an accelerator above a PasswordBox gets the letters. Closed by `993711f8`, without a change of behaviour;** what follows is the finding.
  - **What happens.** The flag of the PasswordBox is read only before the global search (`keyboard.rs` 427). On the way up, each ancestor still runs its own accelerators (343). An accelerator without Ctrl or Alt on a panel or a page around the box therefore runs for a letter of the password.
  - **WinUI and Uno do the same** in the code that was read, so this is no fault of the port.
  - **Why open.** The test has its accelerators only on an element beside the box. Its comment (`tests/text_input.rs` 7419, "nothing that is typed into a PasswordBox reaches an accelerator of the app") and 14-07-SUMMARY say more than that, and `tracking/deviations/14-07-accelerator-before-text-box.md` is silent about it.
  - **Why low.** The app sets the accelerator itself, and it can read the password anyway.
  - **Now.** WinUI at `14364e6c` does the same (`uielement.cpp:11926-11970`, `Control_Partial.cpp:481-516`; only the global search asks, `KeyboardInputProcessor.cpp:181-186`). The comment is corrected and a test shows the case.

**Pending:** T-14-25 and T-14-26, until 14-09 has run. They are not counted as open.

**What the owner has decided and what not:**

| Point | State |
|---|---|
| Order of accelerators and the text box | Decided (D-03, D-11, and the list of keys on 2026-12-31), in `tracking/deviations/14-07-accelerator-before-text-box.md` |
| T-14-30, a Button behind a dialog | **Not decided.** `deferred-items.md` says "a question for the owner in 14-09"; 14-09-PLAN.md does not have it |
| T-14-09, T-14-14 and T-14-21 | Closed by the fixes, see 14-REVIEW-FIX.md. No decision of the owner is recorded |

The decisions are taken from these documents. The audit cannot prove who gave them.

## New threats (added by the audit)

**T-14-30, medium: an access key clicks a Button behind an open ContentDialog.**

- **What happens.** `tree_analyzer.rs` 193 collects the page and the popups, also while a dialog is open, and `owner.rs` 146 has no check for a dialog. A probe of 14-07 saw it: Alt+A, one click. So a person who sees "Delete?" can start an action of the page that the dialog should hold back.
- **New in this phase.** Before 14-07 an access key only raised `AccessKeyInvoked` or moved the focus. Now its default action clicks.
- **The port is not the same in both places.** In a text box in a dialog only the accelerators of the dialog run (`keyboard_accelerator_utility.rs` 703, `el/tests/flyouts.rs` 1707). Access keys have no such stop.
- **WinUI's code has no check either,** so blocking it would be a deviation. Looked up again at `14364e6c`: `components/AccessKeys/inc/TreeAnalyzer.h:37-45`, `:80-92` and `:198-202`, `core/dll/VisualTree.cpp:1243-1256`, `AccessKeysOwner.h:44-63`. WinUI itself was not measured.
- **Why medium.** It is the same kind as T-14-20, and it needs an app with access keys and a key with Alt that a person presses. The catalog sets no access key.
- **Missing.** An answer of the owner: keep it as in WinUI and write it down as accepted, or block it with a recorded deviation and a test.

## New surface without a threat ID (information, no open threat)

- **Ctrl+Alt (AltGr)** does not start the access keys, so typing with a keyboard that needs AltGr does not click.
- **XAML limits are as before:** no DTD, and the limits for size and depth hold. The depth limit also bounds the recursion over nested storyboards. A set of pages with platform parts is compiled several times, which costs time in the build only.
- **`input.js`** moves the hidden text field after each frame. It leaves at once when nothing changed, and the teardown puts the old function back.
- **Animations off** is a switch that only code sets; no host reads the setting of the system (`tracking/deviations/14-06-theme-animations-setting.md`).
- **New public Rust functions** (the theme layer, `DynamicTimeline`, `Storyboard::set_essential`): for code in the same process. The plans change nothing in `crates/uno-capi`; the fixes made it refuse the hidden names (T-14-09).
- **`unsafe`:** the phase moved the call of `ImmAssociateContextEx` and added the diagnostic export, nothing else in the libraries. The fix of WR-01 added `ImmNotifyIME` (`win32/src/ime.rs`, `cancel_in_ime`). It can send messages to the window procedure before it returns: no borrow is open there, and what comes back gives no event.
- **Personal data:** a search of the lines that the phase adds found no user folder, no PC name, no account name and no address of a person.
- **`deferred-items.md`:** the other items there are faults of behaviour, not threats.

## Accepted risks

None. No plan of this phase accepts a threat, and the audit accepts none for the owner.

## Doubtful

- **T-14-14, T-14-09 and T-14-21** were from reading the code. The fixes ran all three: each has a test now.
- **T-14-30** rests on the probe that 14-07 reports; no test in the repository shows it.
- **WinUI's key route** was read at a later revision than the one that the port names. The fixes read it at the named one, with the same result. What WinUI's text box does with a key before it goes up is not public.

## Security Audit Trail

| Audit date | Threats total | Closed | Accepted | Pending | Open | Run by |
|---|---|---|---|---|---|---|
| 2026-12-31, at `038a13a9` | 31 | 25 | 0 | 2 (T-14-25, T-14-26) | 4 (T-14-14 and T-14-30 medium, T-14-09 and T-14-21 low) | gsd-security-auditor |
| 2026-12-31, after the fixes, at `ecc75613` | 31 | 28 | 0 | 2 (T-14-25, T-14-26) | 1 (T-14-30, medium) | gsd-code-fixer, only the four open rows |

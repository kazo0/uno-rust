---
phase: "08"
slug: "controls-wave-2-interactive-controls-and-the-catalog"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-18"
revised: "2026-12-29"
---

# Phase 8 — Validation Strategy

> Which test proves which task and which requirement of phase 8, and what no test proves.

**Result:** every task has an automated check that exists and passed. No requirement is without tests, but none is covered in full: nine gaps are escalated below. All are gaps in the tests. V3, V5, V8 and V9 also stand for behaviour that differs from WinUI or Uno.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `#[test]` (Rust 1.100.1), xtask gates |
| **Config file** | Cargo.toml (workspace), image-diff-policy.toml. CI: `.github/workflows/ci.yml` |
| **Quick run command** | `cargo test -p <crate> --test <name>`, as listed per task |
| **Full suite command** | `cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log`, then `cargo xtask port-status --check --test-log target/test.log` with `--closed-phase phase1` to `phase9`; also `cargo test -p uno-theme-fluent --features compiled` and `cargo test -p catalog --features compiled` |
| **Gates** | clippy with `-D warnings`, stub-gate, core-purity, skia-gate, template-contract, corpus-unknowns, xaml-check, xaml-strict, api-gen, capi-header-check, image-diff --all |
| **Measured runtime** | 406 s for the 297 test binaries, four at a time, after an 80 s build. `catalog_a11y` alone takes 285 s, `lists_fluent` 156 s, `goldens_catalog` 78 s |

Shell setup for every command: `export PATH="$HOME/.cargo/bin:$PATH"` and `UNO_SKIA_LIB` set to the libSkiaSharp.dll of SkiaSharp 4.159.0.

### Evidence of this audit

Nothing was built or run for this audit. It reads the logs of the full gate of 2026-12-28, 19:01 to 19:15. The code is that of `25829921`; from there to `bfa54fb9` only files in `.planning/` changed.

| Check | Result |
|---|---|
| Workspace suite | 5914 passed, 0 failed, 1 ignored (a doctest in `control_template.rs`) |
| Compiled builds | all test targets of `uno-theme-fluent` and `catalog` passed with `--features compiled` |
| Image comparison with the Uno references | 84 of 84 passed, 65 of them catalog images |
| Compiled against loader renders of the catalog | 65 of 65 passed |
| Tracker | passed with that log and `--closed-phase phase1` to `phase9` |
| template-contract, corpus-unknowns, capi-header-check | passed |
| stub-gate, core-purity, skia-gate, xaml-check, xaml-strict, api-gen check | no failure output |

Read again for this audit, without a build: every test target named in a plan exists and passed; the tolerance file is the one of `238bbb3`; the sidecar guard has the blob hash that 08-57 records; all 65 catalog sidecars name the accent palette; all 77 rows of the golden hand-offs carry a closing commit; no row of the tracker waits for phase 8. Each of the 18 state sheets (hover, focus, checked) differs from its normal sheet by 242 pixels or more, and the comparison allows 73, so a state that is not drawn fails it.

---

## Sampling Rate

- **After every task commit:** the test targets of the task, `cargo xtask stub-gate` and clippy for the changed crate.
- **After every plan wave:** the full suite, port-status with its log, api-gen check, capi-header-check and image-diff --all.
- **Before `/gsd:verify-work`:** the full suite is green, no tracker row waits for phase 8, all catalog images pass.
- **Max feedback latency:** 300 s for one target. A command with `catalog_a11y` and `goldens_catalog` together takes longer.

---

## Requirement Coverage

COVERED: each clause of the requirement and of its success criteria has a test that exists, asserts the behaviour and passed. PARTIAL: at least one clause has none, or the test asserts something else. MISSING: no test at all. An open defect that no clause and no plan names is not a gap here; those are in `11-popup-event-and-lost-edit-fixes/deferred-items.md`.

08-VERIFICATION.md of the same day asks whether the behaviour is right, this record whether a test proves it. So it accepts SC2, CTRL-03 and A11Y-02, which are PARTIAL here. Its G15 and G16 are V8 and V9 here.

The traceability table of REQUIREMENTS.md now maps only CTRL-03 to phase 8, because the milestone audit moved CTRL-02, CTRL-04 and A11Y-02 on to phase 11. The plans of phase 8 built all four, so all four are judged here.

| Requirement | Coverage | What the tests prove | Gaps |
|---|---|---|---|
| CTRL-02 | PARTIAL | All controls of the list have behaviour tests (`buttons`, `button`, `range`, `text_input`, `selectors`, `dropdowns`, `combo_box_editable`, `flyouts`, `commands`, `layout_controls`), tests on the real Fluent templates (`*_fluent`, `command_bar_overflow`, `flyout_mouse`, `text_context_menu`), a catalog page (`catalog_pages`) and golden images | V1, V2, V3, V4, V8, V9 |
| CTRL-03 | PARTIAL | `navigation_view`, `navigation_tooltips`, `navigation_fluent`, `top_navigation`, `tab_view`, `tab_view_fluent`, contracts and golden images of both controls | V5 |
| A11Y-02 | PARTIAL | `catalog_a11y`, `catalog_focus`, `high_contrast`, `theme_flip`, `element_theme`, `element_theme_pages`, `text_scale`, `focus_visuals`, `popup_lifecycle`, golden images in three themes and three text scales | V6, V7 |
| CTRL-04 (method gate) | PARTIAL | 40 template contracts with both backends, `automation_tier2` and the peer tests of each family, the tracker gate | V2, V3, V4, V8 |

COVERED 0, PARTIAL 4, MISSING 0.

### Success criteria, clause by clause

| Criterion | Clause | Coverage | Tests |
|---|---|---|---|
| SC1 | The catalog runs on Skia Desktop with Fluent and has a page for each control | COVERED | `catalog_live_win32`, `catalog_pages` |
| SC1 | Hover, press, focus, disabled and checked differ visibly | COVERED | `template_contract` (every state changes a value), `button_chrome`, `deferred_parts`, `text_input_fluent`, `lists_fluent`, the state sheets |
| SC1 | The template-contract suite passes for every control | PARTIAL | `template_contract`; see V4 |
| SC1 | Ported upstream tests and the stub detector pass | PARTIAL | tracker gate, stub-gate; see V2 and V3 |
| SC2 | Every page works with the keyboard alone | COVERED | `tab_reaches_every_interactive_control_on_every_page`, `shift_tab_walks_the_focus_order_backwards`, the key tests of each family |
| SC2 | Visible focus visuals | PARTIAL | `keyboard_focus_shows_a_visible_focus_visual_on_every_page`, `focus_visuals`; see V7 |
| SC2 | Themes and larger text leave nothing clipped or invisible | PARTIAL | `themes_leave_no_invisible_text_on_any_page`, `text_scales_leave_no_clipped_text_on_any_page`, `popup_lifecycle`; see V6 |
| SC2 | Golden images within tolerance | COVERED | `goldens_catalog`, `golden_sidecars`, image-diff --all |
| SC3 | TextBox and PasswordBox: caret, selection, clipboard, IME | PARTIAL | `text_input`, `text_context_menu`, `catalog_focus`. A PasswordBox turns the IME off, as it must. See V3 and V9 |
| SC3 | NumberBox and AutoSuggestBox: the same | PARTIAL | caret, selection and typing in `catalog_focus`, a paste in `when_user_input_paste`; see V1 |
| SC3 | Selection indices are right for emoji and surrogate pairs | COVERED | `text_box_emoji_surrogate_selection_and_copy`, `text_edit_model_emoji_surrogate_pairs`, `drag_emoji_in_both_directions`, `password_box_masks_surrogate_pairs_per_utf16_unit` |
| SC4 | ComboBox, Flyout, MenuFlyout and ContentDialog open, place, select and dismiss as the upstream tests say | COVERED | `dropdowns`, `combo_box_editable`, `flyouts`, `flyout_pages`, `flyout_mouse`, `popup_lifecycle` |
| SC4 | ListView and GridView the same | PARTIAL | `selectors`, `lists_fluent`: own tests, few upstream ones; see V2 |
| SC4 | FlipView the same | PARTIAL | `selectors`, `lists_fluent`: buttons, keys, wheel and peer; touch: see V8 |
| SC4 | Each peer reports its patterns | COVERED | `automation_tier2`, and for TextBox, MenuFlyoutItem and SplitView `text_input`, `flyouts` and `layout_controls` |

---

## Escalated Gaps

No test was written and no code was changed. The owner decides on each one.

| Gap | Requirement | What no test proves | Suggested test and command |
|---|---|---|---|
| V1 | CTRL-02 (SC3) | No test composes text with an IME in a NumberBox or an AutoSuggestBox, and none copies, cuts or pastes in a NumberBox. Both use the TextBox, but nothing proves that the composition and the clipboard reach the value and the suggestions. | `number_box_composes_and_pastes` in `crates/uno-element/tests/text_input.rs`, `auto_suggest_box_composes` in `crates/uno-element/tests/dropdowns.rs`; `cargo test -p uno-element --test text_input --test dropdowns` |
| V2 | CTRL-02, CTRL-04 (SC1, SC4) | 148 upstream tests of ListView and GridView are marked `n/a` for reasons that look overtaken: 122 of 136 in Given_ListViewBase, 13 of 20 in Given_ListViewBaseItem, 10 of 10 in Given_ListViewBase.Measure, 3 of 3 in Given_GridView_Items. They wait for a XAML page harness (there since 08-32), grouping (08-47) or painted items (08-45). The tracker gate never fails on an `n/a` row. ListViewBase also has no callable ScrollIntoView and no LoadMoreItemsAsync: both are only names in the metadata, and the helper behind the first serves the keyboard. | New rows in `crates/uno-theme-fluent/tests/lists_fluent.rs`, and a true reason for each row that stays; `cargo test -p uno-theme-fluent --test lists_fluent && cargo xtask port-status --check` |
| V3 | CTRL-02, CTRL-04 (SC1, SC3) | 132 pointer and touch tests of Given_TextBox.skia are marked `n/a` with "TextBox pointer selection is deferred". 08-64 has ported the mouse selection since. Double click, triple click and Shift with a click in a TextBox have no test and no code; the touch grippers are left out by deviation 08-04. Many of the 132 are for iOS and Android and can stay `n/a`. | `when_chunk_double_tapped`, `when_chunk_triple_tapped` and `when_pointer_shift_tap` in module `editor_pointer` of `crates/uno-element/tests/text_input.rs`; `cargo test -p uno-element --test text_input editor_pointer` |
| V4 | CTRL-02, CTRL-04 (SC1) | No template contract for ListBox, ListView, GridView (only their items have one), FlyoutPresenter and MenuFlyoutSubItem. Tests of the pages use these types, but none checks all their Fluent parts and states; the state SubMenuOpened is asserted nowhere. | `ListBox.json`, `ListView.json`, `GridView.json`, `FlyoutPresenter.json` and `MenuFlyoutSubItem.json` in `crates/uno-theme-fluent/tests/contract/`; `cargo test -p uno-theme-fluent --test template_contract && cargo xtask template-contract --check` |
| V5 | CTRL-03 | `keyboard_left_right_home_end_select_tabs` passes, but it fixes behaviour that WinUI does not have: there these keys move the focus and not the selection (TabView.xaml 56 sets `SingleSelectionFollowsFocus` to False). Plan 08-17 chose it on purpose, but no deviation file records it. No test asserts where the focus goes. The deferred items of phase 11 list the defect; it counts here because a plan of this phase asks for it and a test holds it in place. | `arrow_home_and_end_move_the_focus_and_not_the_selection` in `crates/uno-element/tests/tab_view.rs`, in place of the present one, with the fix, or a deviation file; `cargo test -p uno-element --test tab_view` |
| V6 | A11Y-02 (SC2) | The theme and text scale walks of `catalog_a11y` skip each TextBlock that is not fully inside the 1024 x 720 window, and they never scroll. The TextInput page is longer than the window: in its eight golden images the second NumberBox is cut and both AutoSuggestBoxes are missing. Text that a larger scale pushes over the edge is skipped, not reported. | Scroll each page through its ScrollViewer in both walks and report text cut at the side, in `apps/catalog/tests/catalog_a11y.rs`; `cargo test -p catalog --test catalog_a11y` |
| V7 | A11Y-02 (SC2) | The focus visual is checked at one Tab stop per page, the first one, and the test does not ask that this stop is on the page and not in the shell. No test sees the focus visual of the other controls on their pages. `focus_visuals`, `catalog_focus` and the three focused sheets of the TextInput page prove the mechanism and single controls. | Check each stop of `tab_cycle` that lies in the page, in `apps/catalog/tests/catalog_a11y.rs`; `cargo test -p catalog --test catalog_a11y` |
| V8 | CTRL-02, CTRL-04 (SC4) | The three ported touch tests of the FlipView use a StackPanel. The Fluent style has a VirtualizingStackPanel, which counts its offset in pages, and no test swipes there. By reading the code, `dm_on_delta` adds pixels to that offset, so a short swipe goes to the last page (G15 of 08-VERIFICATION.md). | The three tests `when_touch_...` of `selectors` with the Fluent style, in `crates/uno-theme-fluent/tests/lists_fluent.rs`; `cargo test -p uno-theme-fluent --test lists_fluent` |
| V9 | CTRL-02 (SC3) | No test asserts the caret after a paste of several lines before other text, nor the selection after `SelectedText` is set. The present tests check the text, or paste at the end, where the caret is limited to the text. Both are wrong today: a paste with CR LF puts the caret one too far for each line, and `SelectedText` selects the text behind the new one (G16 of 08-VERIFICATION.md). | `paste_with_cr_lf_puts_the_caret_behind_the_new_text` and `selected_text_selects_the_new_text` in `crates/uno-element/tests/text_input.rs`; `cargo test -p uno-element --test text_input` |

---

## Per-Task Verification Map

164 tasks: 148 COVERED, 14 PARTIAL, 0 MISSING, 2 decisions without a behaviour. The number in a task ID counts the task elements of the plan, so in 08-04 and 08-18 the decision is task 1. Each `-p` entry stands for `cargo test -p`. The commands are those of the plans without shell setup, name filters and one-time checks. Plans 08-22 to 08-64 close gaps, and their waves start again at 1.

| Task ID | Wave | Requirement | Threat Ref | Test Type | Automated Command | File Exists | Status | Coverage |
|---|---|---|---|---|---|---|---|---|
| 08-01-1 | 1 | CTRL-02, CTRL-03 | T-08-01, T-08-02 | integration | `-p uno-element --test activation`; gates: stub, purity, api-gen, C header | yes | green | COVERED |
| 08-01-2 | 1 | CTRL-02, CTRL-03 | T-08-01, T-08-02 | integration | `-p uno-element --test activation`; `-p uno-meta`; gates: stub, purity, api-gen, C header | yes | green | COVERED |
| 08-01-3 | 1 | CTRL-02, CTRL-03 | T-08-01, T-08-02 | gate | gates: stub, tracker | yes | green | COVERED |
| 08-02-1 | 2 | CTRL-02, CTRL-04 | T-08-03 | integration | `-p uno-element --test buttons`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-02-2 | 2 | CTRL-02, CTRL-04 | T-08-03 | integration | `-p uno-element --test buttons`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, clippy | yes | green | COVERED |
| 08-02-3 | 2 | CTRL-02, CTRL-04 | T-08-03 | integration | `-p uno-element --test buttons`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape, tracker | yes | green | COVERED |
| 08-03-1 | 3 | CTRL-02, CTRL-04 | T-08-04 | integration | `-p uno-element --test range`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-03-2 | 3 | CTRL-02, CTRL-04 | T-08-04 | integration | `-p uno-element --test range`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, tracker, clippy | yes | green | COVERED: note 3 |
| 08-03-3 | 3 | CTRL-02, CTRL-04 | T-08-04 | integration | `-p uno-element --test range`; gates: stub, tracker | yes | green | COVERED |
| 08-04-1 | 4 | CTRL-02, CTRL-04 | - | decision | none: the owner chose, no behaviour | - | n/a | n/a |
| 08-04-2 | 4 | CTRL-02, CTRL-04 | T-08-05, T-08-06 | integration | `-p uno-element --test text_input`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | PARTIAL: V9 |
| 08-04-3 | 4 | CTRL-02, CTRL-04 | T-08-05, T-08-06 | integration | `-p uno-element --test text_input`; gates: stub, tracker, clippy | yes | green | PARTIAL: V3 |
| 08-05-1 | 5 | CTRL-02, CTRL-04 | T-08-07, T-08-08 | integration | `-p uno-element --test text_input`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-05-2 | 5 | CTRL-02, CTRL-04 | T-08-07, T-08-08 | integration | `-p uno-element --test text_input`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, tracker, clippy | yes | green | PARTIAL: V1 |
| 08-05-3 | 5 | CTRL-02, CTRL-04 | T-08-07, T-08-08 | integration | `-p uno-element --test text_input`; gates: stub, tracker | yes | green | COVERED |
| 08-06-1 | 6 | CTRL-02, CTRL-04 | T-08-09 | integration | `-p uno-element --test text_input`; gates: stub, purity | yes | green | COVERED |
| 08-06-2 | 6 | CTRL-02, CTRL-04 | T-08-09 | integration | `-p uno-element --test text_input`; gates: stub, clippy | yes | green | COVERED |
| 08-06-3 | 6 | CTRL-02, CTRL-04 | T-08-09 | integration | `-p uno-element --test text_input`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, tracker | yes | green | COVERED |
| 08-07-1 | 5 | CTRL-02, CTRL-04 | T-08-10 | integration | `-p uno-element --test selectors`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | PARTIAL: V4 |
| 08-07-2 | 5 | CTRL-02, CTRL-04 | T-08-10 | integration | `-p uno-element --test selectors`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, clippy | yes | green | PARTIAL: V4 |
| 08-07-3 | 5 | CTRL-02, CTRL-04 | T-08-10 | integration | `-p uno-element --test selectors`; gates: stub, tracker | yes | green | PARTIAL: V2 |
| 08-08-1 | 6 | CTRL-02, CTRL-04 | T-08-11 | integration | `-p uno-element --test selectors`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | PARTIAL: V8 |
| 08-08-2 | 6 | CTRL-02, CTRL-04 | T-08-11 | integration | `-p uno-element --test selectors`; gates: stub, purity, clippy | yes | green | PARTIAL (not in v1.0): note 1 |
| 08-08-3 | 6 | CTRL-02, CTRL-04 | T-08-11 | integration | `-p uno-element --test selectors`; gates: stub, tracker | yes | green | COVERED |
| 08-09-1 | 6 | CTRL-02, CTRL-04 | T-08-12 | integration | `-p uno-element --test dropdowns`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-09-2 | 6 | CTRL-02, CTRL-04 | T-08-12 | integration | `-p uno-element --test dropdowns`; gates: stub, tracker, clippy | yes | green | COVERED |
| 08-09-3 | 6 | CTRL-02, CTRL-04 | T-08-12 | integration | `-p uno-element --test dropdowns`; gates: stub, tracker | yes | green | COVERED |
| 08-10-1 | 7 | CTRL-02, CTRL-04 | T-08-13 | integration | `-p uno-element --test dropdowns`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | PARTIAL: V1 |
| 08-10-2 | 7 | CTRL-02, CTRL-04 | T-08-13 | integration | `-p uno-element --test dropdowns`; gates: stub, tracker | yes | green | COVERED |
| 08-11-1 | 7 | CTRL-02, CTRL-04 | T-08-14 | integration | `-p uno-element --test flyouts`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-11-2 | 7 | CTRL-02, CTRL-04 | T-08-14 | integration | `-p uno-element --test flyouts`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, clippy | yes | green | PARTIAL: V4 |
| 08-11-3 | 7 | CTRL-02, CTRL-04 | T-08-14 | integration | `-p uno-element --test flyouts`; gates: stub, tracker | yes | green | COVERED |
| 08-12-1 | 8 | CTRL-02, CTRL-04 | T-08-15 | integration | `-p uno-element --test flyouts`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-12-2 | 8 | CTRL-02, CTRL-04 | T-08-15 | integration | `-p uno-element --test flyouts`; gates: stub, tracker | yes | green | COVERED |
| 08-13-1 | 9 | CTRL-02, CTRL-04 | T-08-16 | integration | `-p uno-element --test commands`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-13-2 | 9 | CTRL-02, CTRL-04 | T-08-16 | integration | `-p uno-element --test commands`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, clippy | yes | green | COVERED |
| 08-13-3 | 9 | CTRL-02, CTRL-04 | T-08-16 | integration | `-p uno-element --test commands`; gates: stub, tracker | yes | green | PARTIAL (not in v1.0): note 2 |
| 08-14-1 | 2 | CTRL-02, CTRL-04 | T-08-17 | integration | `-p uno-element --test layout_controls`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-14-2 | 2 | CTRL-02, CTRL-04 | T-08-17 | integration | `-p uno-element --test layout_controls`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, clippy | yes | green | COVERED |
| 08-14-3 | 2 | CTRL-02, CTRL-04 | T-08-17 | integration | `-p uno-element --test layout_controls`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, tracker | yes | green | COVERED |
| 08-15-1 | 3 | CTRL-03, CTRL-04 | T-08-18 | integration | `-p uno-element --test navigation_view`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-15-2 | 3 | CTRL-03, CTRL-04 | T-08-18 | integration | `-p uno-element --test navigation_view`; `-p uno-theme-fluent --test template_contract`; gates: stub, contract shape, clippy | yes | green | COVERED |
| 08-15-3 | 3 | CTRL-03, CTRL-04 | T-08-18 | integration | `-p uno-element --test navigation_view`; gates: stub, tracker | yes | green | COVERED |
| 08-16-1 | 8 | CTRL-03, CTRL-04 | T-08-19 | integration | `-p uno-element --test navigation_view`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity | yes | green | COVERED |
| 08-16-2 | 8 | CTRL-03, CTRL-04 | T-08-19 | integration | `-p uno-element --test navigation_view`; gates: stub, clippy | yes | green | COVERED |
| 08-16-3 | 8 | CTRL-03, CTRL-04 | T-08-19 | integration | `-p uno-element --test navigation_view`; gates: stub, tracker | yes | green | COVERED |
| 08-17-1 | 2 | CTRL-03, CTRL-04 | T-08-20 | integration | `-p uno-element --test tab_view`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity, contract shape | yes | green | COVERED |
| 08-17-2 | 2 | CTRL-03, CTRL-04 | T-08-20 | integration | `-p uno-element --test tab_view`; gates: stub, clippy | yes | green | PARTIAL: V5 |
| 08-17-3 | 2 | CTRL-03, CTRL-04 | T-08-20 | integration | `-p uno-element --test tab_view`; gates: stub, tracker | yes | green | COVERED |
| 08-18-1 | 6 | A11Y-02 | - | decision | none: the owner chose, no behaviour | - | n/a | n/a |
| 08-18-2 | 6 | A11Y-02 | T-08-21 | integration | `-p uno-styling`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-18-3 | 6 | A11Y-02 | T-08-21 | integration | `-p uno-element --test text_scale`; `-p uno-text`; gates: stub, purity, clippy | yes | green | PARTIAL: manual 2 |
| 08-19-1 | 10 | A11Y-02 | T-08-23 | integration | `-p catalog --test catalog_pages`; gates: stub, purity | yes | green | COVERED |
| 08-19-2 | 10 | A11Y-02 | T-08-23 | integration | `-p catalog --test catalog_pages`; gates: stub, clippy | yes | green | COVERED |
| 08-19-3 | 10 | A11Y-02 | T-08-23 | integration | `-p catalog --test catalog_pages`; `-p uno-theme-fluent --test template_contract`; gates: stub, purity | yes | green | COVERED |
| 08-20-1 | 11 | A11Y-02 | T-08-24 | integration, golden | `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-20-2 | 11 | A11Y-02 | T-08-24 | integration, golden | `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-20-3 | 11 | A11Y-02 | T-08-24 | integration, golden | `-p catalog --test goldens_catalog`; gates: stub, image-diff | yes | green | COVERED |
| 08-21-1 | 12 | A11Y-02, CTRL-02, CTRL-03 | T-08-25, T-08-26 | integration | `-p catalog --test catalog_a11y`; `-p uno-element --test automation_tier2`; gates: stub, purity | yes | green | PARTIAL: V6, V7 |
| 08-21-2 | 12 | A11Y-02, CTRL-02, CTRL-03 | T-08-25, T-08-26 | integration | `-p catalog --test catalog_pages --test catalog_a11y`; gates: stub, image-diff | yes | green | COVERED |
| 08-21-3 | 12 | A11Y-02, CTRL-02, CTRL-03 | T-08-25, T-08-26 | integration | `--workspace`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-22-1 | 1 | CTRL-02, A11Y-02 | T-08-27 | integration, golden | `-p uno-element --test text_block`; `-p uno-theme-fluent --test text_fluent`; `-p catalog --test goldens_catalog`; gates: stub, purity, image-diff | yes | green | COVERED |
| 08-22-2 | 1 | CTRL-02, A11Y-02 | T-08-27 | integration | `-p uno-xaml --test templates`; `-p uno-theme-fluent --test range_fluent --test template_contract`; gates: stub | yes | green | COVERED |
| 08-22-3 | 1 | CTRL-02, A11Y-02 | T-08-27 | integration | `-p uno-theme-fluent --test text_fluent`; gates: stub, tracker | yes | green | COVERED |
| 08-23-1 | 1 | CTRL-02 | T-08-28 | integration, golden | `-p uno-element --test element_stub`; `-p uno-theme-fluent --test deferred_parts`; `-p catalog --test goldens_catalog`; gates: stub, purity, image-diff | yes | green | COVERED |
| 08-23-2 | 1 | CTRL-02 | T-08-28 | integration | `-p uno-element --test element_stub --test visual_state_manager`; `-p uno-theme-fluent --test deferred_parts --test template_contract`; gates: stub | yes | green | COVERED |
| 08-23-3 | 1 | CTRL-02 | T-08-28 | integration | `-p uno-element --test element_stub`; gates: tracker | yes | green | COVERED |
| 08-24-1 | 2 | CTRL-02, A11Y-02 | T-08-29 | integration, golden | `-p uno-element --test buttons`; `-p catalog --test goldens_catalog`; gates: stub, purity | yes | green | COVERED |
| 08-24-2 | 2 | CTRL-02, A11Y-02 | T-08-29 | integration | `-p uno-element --test input_rows`; gates: stub, tracker | yes | green | COVERED |
| 08-25-1 | 1 | CTRL-03 | T-08-30, T-08-31 | integration | `-p uno-element --test brushes`; gates: stub, purity, skia, api-gen, corpus | yes | green | COVERED |
| 08-25-2 | 1 | CTRL-03 | T-08-30, T-08-31 | integration, golden | `-p uno-element --test brushes`; `-p uno-host-headless --test goldens_brushes`; gates: tracker, image-diff | yes | green | COVERED |
| 08-25-3 | 1 | CTRL-03 | T-08-30, T-08-31 | gate | record check on the deviation file | yes | green | COVERED |
| 08-26-1 | 3 | CTRL-02 | T-08-32, T-08-33 | integration | `-p uno-element --test button --test buttons --test commands`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-26-2 | 3 | CTRL-02 | T-08-32, T-08-33 | integration | `-p uno-element --test automation --test automation_tier2`; gates: stub, tracker | yes | green | COVERED |
| 08-27-1 | 2 | A11Y-02 | T-08-34, T-08-35 | integration | `-p uno-element --test focus_async --test focus --test focus_tab`; gates: stub, purity | yes | green | COVERED |
| 08-27-2 | 2 | A11Y-02 | T-08-34, T-08-35 | integration | `-p uno-element --test focus_async --test focus`; gates: tracker | yes | green | COVERED |
| 08-27-3 | 2 | A11Y-02 | T-08-34, T-08-35 | integration | `-p uno-element --test focus_async --test bring_into_view`; gates: stub, tracker | yes | green | COVERED |
| 08-28-1 | 2 | CTRL-02 | T-08-36, T-08-37 | integration | `-p uno-xaml --test loader`; `-p catalog --test catalog_pages`; gates: stub, xaml-strict | yes | green | COVERED |
| 08-28-2 | 2 | CTRL-02 | T-08-36, T-08-37 | integration | `-p uno-xaml --test loader`; gates: api-gen, C header | yes | green | COVERED |
| 08-28-3 | 2 | CTRL-02 | T-08-36, T-08-37 | integration | `-p catalog --test catalog_pages` | yes | green | COVERED |
| 08-29-1 | 3 | A11Y-02 | T-08-38 | integration | `-p uno-element --test frame_navigation`; `-p catalog --test catalog_focus`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-29-2 | 3 | A11Y-02 | T-08-38 | integration | `-p uno-element --test focus_async --test pointer`; gates: tracker | yes | green | COVERED |
| 08-29-3 | 3 | A11Y-02 | T-08-38 | integration | `-p uno-element --test scroll_viewer`; gates: stub, tracker | yes | green | COVERED |
| 08-30-1 | 5 | CTRL-02 | T-08-39 | integration | `-p uno-element --test content_controls --test binding --test data_templates`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-30-2 | 5 | CTRL-02 | T-08-39 | integration | `-p uno-element --test layout`; `-p uno-theme-fluent`; gates: tracker | yes | green | COVERED |
| 08-31-1 | 3 | CTRL-02, CTRL-03, A11Y-02 | T-08-40, T-08-41 | integration | `-p uno-host-headless --test window`; `-p catalog --test catalog_a11y`; gates: stub, purity | yes | green | COVERED |
| 08-31-2 | 3 | CTRL-02, CTRL-03, A11Y-02 | T-08-40, T-08-41 | gate | record check on the deviation file | yes | green | COVERED: note 4 |
| 08-31-3 | 3 | CTRL-02, CTRL-03, A11Y-02 | T-08-40, T-08-41 | integration, golden | `-p catalog --test golden_sidecars --test goldens_catalog`; gates: image-diff | yes | green | COVERED: note 5 |
| 08-32-1 | 3 | CTRL-02 | T-08-42 | integration | `-p uno-theme-fluent --test xaml_pages`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-32-2 | 3 | CTRL-02 | T-08-42 | integration | `-p uno-theme-fluent --test xaml_pages`; gates: tracker | yes | green | COVERED |
| 08-33-1 | 3 | CTRL-02 | T-08-44 | integration | `-p uno-element --test collections`; gates: stub, purity, api-gen, C header | yes | green | COVERED |
| 08-33-2 | 3 | CTRL-02 | T-08-44 | integration | `-p uno-element --test collections --test selectors`; gates: stub | yes | green | COVERED |
| 08-34-1 | 4 | CTRL-03, A11Y-02 | T-08-45, T-08-46 | integration | `-p uno-element --test navigation_view`; `-p catalog --test catalog_focus`; gates: stub, purity | yes | green | COVERED |
| 08-34-2 | 4 | CTRL-03, A11Y-02 | T-08-45, T-08-46 | integration | `-p uno-element --test items_repeater --test items_repeater_scroll`; gates: tracker | yes | green | COVERED |
| 08-34-3 | 4 | CTRL-03, A11Y-02 | T-08-45, T-08-46 | integration | `-p uno-element --test scroll_viewer --test bring_into_view`; gates: stub, tracker | yes | green | COVERED |
| 08-35-1 | 4 | CTRL-02 | T-08-47 | integration | `-p uno-element --test panels_presenters --test rendering --test panels_border`; `-p uno-theme-fluent --test button_chrome`; gates: stub, purity | yes | green | COVERED |
| 08-35-2 | 4 | CTRL-02 | T-08-47 | integration, golden | `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-35-3 | 4 | CTRL-02 | T-08-47 | integration | `-p uno-theme-fluent --test button_chrome`; gates: tracker | yes | green | COVERED |
| 08-36-1 | 4 | A11Y-02 | T-08-48, T-08-49 | integration | `-p uno-element --test theme_flip`; `-p catalog --test catalog_a11y`; gates: stub, purity | yes | green | COVERED |
| 08-36-2 | 4 | A11Y-02 | T-08-48, T-08-49 | integration | `-p uno-element --test theme_flip --test visual_state_manager`; `-p uno-styling --test high_contrast --test theme_resource`; `-p uno-theme-fluent --test template_contract`; gates: stub | yes | green | COVERED |
| 08-36-3 | 4 | A11Y-02 | T-08-48, T-08-49 | integration, golden | `-p catalog --test catalog_pages --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-37-1 | 4 | CTRL-02 | T-08-50, T-08-51 | integration | `-p uno-theme-fluent --test keyboard_accelerator_pages`; `-p uno-element --test keyboard_accelerators`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-37-2 | 4 | CTRL-02 | T-08-50, T-08-51 | integration | `-p uno-element --test keyboard_accelerators`; `-p uno-theme-fluent --test keyboard_accelerator_pages`; gates: tracker | yes | green | COVERED |
| 08-37-3 | 4 | CTRL-02 | T-08-50, T-08-51 | integration | `-p uno-element --test keyboard_accelerators --test automation`; gates: stub, tracker | yes | green | COVERED |
| 08-38-1 | 5 | CTRL-02 | T-08-52 | integration | `-p uno-element --test range`; `-p uno-theme-fluent --test range_fluent`; gates: stub, purity | yes | green | COVERED |
| 08-38-2 | 5 | CTRL-02 | T-08-52 | integration, golden | `-p uno-theme-fluent --test range_fluent --test template_contract`; `-p catalog --test golden_sidecars --test progress_ring_bounds --test goldens_catalog`; gates: image-diff | yes | green | COVERED: note 3 |
| 08-39-1 | 5 | CTRL-02, A11Y-02 | T-08-53, T-08-54 | integration | `-p uno-element --test text_input`; `-p uno-theme-fluent --test text_input_fluent`; gates: stub, purity | yes | green | COVERED |
| 08-39-2 | 5 | CTRL-02, A11Y-02 | T-08-53, T-08-54 | integration, golden | `-p catalog --test goldens_catalog`; `-p uno-element --test dropdowns`; gates: image-diff | yes | green | COVERED |
| 08-39-3 | 5 | CTRL-02, A11Y-02 | T-08-53, T-08-54 | integration | `-p uno-theme-fluent --test text_input_fluent`; gates: tracker | yes | green | COVERED |
| 08-40-1 | 5 | CTRL-02 | T-08-55 | integration | `-p uno-element --test commands --test layout_controls`; `-p uno-theme-fluent --test commands_fluent`; `-p catalog --test catalog_a11y`; gates: stub, purity | yes | green | COVERED |
| 08-40-2 | 5 | CTRL-02 | T-08-55 | integration, golden | `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-41-1 | 5 | CTRL-03, A11Y-02 | T-08-56 | integration | `-p uno-element --test navigation_view`; `-p uno-theme-fluent --test navigation_fluent`; gates: stub, purity | yes | green | COVERED |
| 08-41-2 | 5 | CTRL-03, A11Y-02 | T-08-56 | integration | `-p uno-element --test tab_view`; `-p uno-theme-fluent --test navigation_fluent`; gates: tracker | yes | green | COVERED |
| 08-41-3 | 5 | CTRL-03, A11Y-02 | T-08-56 | integration, golden | `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-42-1 | 5 | CTRL-02, A11Y-02 | T-08-57 | integration | `-p uno-element --test buttons`; `-p uno-theme-fluent --test button_chrome`; gates: stub, purity | yes | green | COVERED |
| 08-42-2 | 5 | CTRL-02, A11Y-02 | T-08-57 | integration, golden | `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-43-1 | 5 | A11Y-02 | T-08-58 | integration | `-p uno-theme-fluent --test element_theme`; gates: stub, tracker | yes | green | COVERED |
| 08-43-2 | 5 | A11Y-02 | T-08-58 | integration | `-p uno-theme-fluent --test element_theme`; `-p uno-element --test theme_flip`; gates: tracker | yes | green | COVERED |
| 08-43-3 | 5 | A11Y-02 | T-08-58 | integration | `-p uno-element --test theme_flip`; `-p uno-theme-fluent --test element_theme`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-44-1 | 6 | A11Y-02 | T-08-59 | integration | `-p uno-theme-fluent --test theme_resource_pages`; `-p uno-styling`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-44-2 | 6 | A11Y-02 | T-08-59 | integration | `-p uno-theme-fluent --test theme_resource_pages`; `-p uno-styling`; gates: tracker | yes | green | COVERED |
| 08-45-1 | 6 | CTRL-02 | T-08-60 | integration | `-p uno-element --test items_wrap_grid --test selectors`; `-p uno-theme-fluent --test lists_fluent`; `-p catalog --test catalog_a11y`; gates: stub, purity | yes | green | COVERED |
| 08-45-2 | 6 | CTRL-02 | T-08-60 | integration, golden | `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-46-1 | 7 | A11Y-02 | T-08-61 | integration | `-p uno-theme-fluent --test element_theme_pages`; gates: tracker | yes | green | COVERED |
| 08-46-2 | 7 | A11Y-02 | T-08-61 | integration | `-p uno-theme-fluent --test element_theme_pages`; gates: stub, tracker | yes | green | COVERED |
| 08-47-1 | 7 | CTRL-02 | T-08-62, T-08-63 | integration | `-p uno-element --test collections --test virtualizing_panels --test items_wrap_grid --test virtualizing_stack_panel`; gates: stub, purity | yes | green | COVERED |
| 08-47-2 | 7 | CTRL-02 | T-08-62, T-08-63 | integration | `-p uno-element --test virtualizing_panels`; gates: stub | yes | green | COVERED |
| 08-47-3 | 7 | CTRL-02 | T-08-62, T-08-63 | integration, golden | `-p catalog --test catalog_pages --test catalog_a11y --test golden_sidecars --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-48-1 | 7 | CTRL-02 | T-08-64, T-08-65 | integration | `-p uno-element --test image`; gates: stub, purity, skia | yes | green | COVERED |
| 08-48-2 | 7 | CTRL-02 | T-08-64, T-08-65 | integration | `-p uno-theme-fluent --test lists_fluent`; gates: stub, tracker | yes | green | COVERED |
| 08-49-1 | 11 | CTRL-02, CTRL-03, A11Y-02 | T-08-66, T-08-67 | integration | `-p uno-element --test popup`; gates: tracker | yes | green | COVERED |
| 08-49-2 | 11 | CTRL-02, CTRL-03, A11Y-02 | T-08-66, T-08-67 | integration, golden | `--workspace`; `-p catalog --test golden_sidecars --test progress_ring_bounds --test goldens_catalog`; `-p uno-host-headless`; `-p hello --test combined`; gates: stub, purity, contract shape, api-gen, C header, corpus, tracker, image-diff, clippy | yes | green | COVERED |
| 08-49-3 | 11 | CTRL-02, CTRL-03, A11Y-02 | T-08-66, T-08-67 | integration | `-p catalog --test catalog_a11y --test catalog_focus` | yes | green | COVERED: note 6 |
| 08-50-1 | 8 | A11Y-02 | T-08-68 | integration | `-p uno-theme-fluent --test element_theme_pages`; gates: stub, purity, tracker | yes | green | COVERED |
| 08-51-1 | 4 | CTRL-02 | T-08-43 | integration | `-p uno-element --test virtualizing_panels --test items_wrap_grid --test virtualizing_stack_panel`; gates: stub, purity | yes | green | COVERED |
| 08-52-1 | 6 | CTRL-02 | T-08-69, T-08-70 | integration | `-p uno-props`; `-p uno-theme-fluent --test range_fluent`; gates: stub, purity | yes | green | COVERED |
| 08-52-2 | 6 | CTRL-02 | T-08-69, T-08-70 | integration | `-p uno-xaml --test loader`; `-p uno-anim`; `-p uno-theme-fluent --test range_fluent`; gates: stub, corpus | yes | green | COVERED |
| 08-52-3 | 6 | CTRL-02 | T-08-69, T-08-70 | integration, golden | `-p uno-xaml --test markup_extensions`; `-p uno-anim`; `-p uno-theme-fluent --test text_input_fluent`; `-p catalog --test goldens_catalog`; gates: clippy | yes | green | COVERED |
| 08-53-1 | 6 | CTRL-02, A11Y-02 | T-08-71 | integration, golden | `-p uno-element --test text_block`; `-p uno-theme-fluent --test text_fluent`; `-p catalog --test goldens_catalog`; gates: image-diff | yes | green | COVERED |
| 08-53-2 | 6 | CTRL-02, A11Y-02 | T-08-71 | integration, golden | `-p uno-text`; `-p uno-element --test text_scale --test text_block`; `-p catalog --test goldens_catalog`; gates: stub | yes | green | COVERED |
| 08-54-1 | 6 | CTRL-02, A11Y-02 | T-08-72 | integration | `-p uno-element --test hit_test --test scroll_viewer --test focus`; `-p uno-theme-fluent --test xaml_pages`; gates: stub, purity | yes | green | COVERED |
| 08-54-2 | 6 | CTRL-02, A11Y-02 | T-08-72 | integration, golden | `-p uno-element --test focus --test focus_tab`; `-p catalog --test goldens_catalog --test catalog_focus --test catalog_a11y`; gates: image-diff | yes | green | COVERED |
| 08-55-1 | 6 | CTRL-02, CTRL-03 | T-08-73 | integration | `-p uno-theme-fluent --test common_styles`; `-p uno-element`; gates: stub, purity, api-gen, C header, tracker | yes | green | COVERED |
| 08-55-2 | 6 | CTRL-02, CTRL-03 | T-08-73 | integration, golden | `-p uno-theme-fluent --test button_chrome --test tab_view_fluent --test navigation_fluent`; `-p catalog --test goldens_catalog`; gates: contract shape, corpus | yes | green | COVERED |
| 08-56-1 | 6 | CTRL-02 | T-08-74 | integration | `-p uno-element --test layout_controls`; `-p uno-theme-fluent --test commands_fluent`; gates: stub | yes | green | COVERED |
| 08-56-2 | 6 | CTRL-02 | T-08-74 | integration, golden | `-p uno-element --test shapes`; `-p catalog --test goldens_catalog`; gates: clippy | yes | green | COVERED |
| 08-57-1 | 8 | CTRL-02, CTRL-03, A11Y-02 | T-08-75, T-08-77 | gate | gates: image-diff | yes | green | COVERED: note 4 |
| 08-57-2 | 8 | CTRL-02, CTRL-03, A11Y-02 | T-08-75, T-08-77 | integration | `-p catalog --test golden_sidecars`; `-p uno-styling`; `-p uno-theme-fluent --test template_contract`; gates: image-diff | yes | green | COVERED: note 4 |
| 08-58-1 | 9 | CTRL-02, A11Y-02 | T-08-78, T-08-79 | integration, golden | `-p uno-styling`; `-p uno-theme-fluent`; `-p catalog --test goldens_catalog`; gates: stub | yes | green | COVERED |
| 08-58-2 | 9 | CTRL-02, A11Y-02 | T-08-78, T-08-79 | integration | `-p uno-theme-fluent --test generic_system_resources --test commands_fluent --test text_input_fluent`; `-p uno-element --test strict_diagnostics`; `-p catalog --test catalog_a11y`; gates: contract shape | yes | green | COVERED |
| 08-58-3 | 9 | CTRL-02, A11Y-02 | T-08-78, T-08-79 | integration, golden | `-p uno-styling`; `-p uno-theme-fluent`; `-p uno-element --test theme_flip`; `-p catalog --test goldens_catalog`; gates: clippy | yes | green | COVERED |
| 08-59-1 | 9 | CTRL-02, CTRL-03, A11Y-02 | T-08-76, T-08-80 | integration, golden | `-p catalog --test golden_sidecars --test progress_ring_bounds --test goldens_catalog`; gates: image-diff | yes | green | COVERED: note 5 |
| 08-59-2 | 9 | CTRL-02, CTRL-03, A11Y-02 | T-08-76, T-08-80 | integration | `-p catalog --test golden_sidecars` | yes | green | COVERED |
| 08-60-1 | 10 | CTRL-02, CTRL-03, A11Y-02 | T-08-81 | integration, golden | `-p catalog --test goldens_catalog` | yes | green | COVERED |
| 08-60-2 | 10 | CTRL-02, CTRL-03, A11Y-02 | T-08-81 | integration, golden | `-p catalog --test goldens_catalog --test golden_sidecars`; gates: image-diff | yes | green | COVERED |
| 08-61-1 | 10 | CTRL-03, A11Y-02 | T-08-82, T-08-83, T-08-84 | integration | `-p catalog --test catalog_live_win32`; `-p uno-host-win32 --test element_host`; `-p uno-host-headless`; gates: stub, clippy | yes | green | COVERED |
| 08-61-2 | 10 | CTRL-03, A11Y-02 | T-08-82, T-08-83, T-08-84 | integration, golden | `-p uno-host-win32`; `-p catalog --test catalog_live_win32 --test goldens_catalog --test catalog_a11y`; gates: stub, clippy | yes | green | COVERED |
| 08-62-1 | 12 | CTRL-02, CTRL-03, A11Y-02 | T-08-85 | integration | `-p catalog --test catalog_pages` | yes | green | COVERED |
| 08-62-2 | 12 | CTRL-02, CTRL-03, A11Y-02 | T-08-85 | integration, golden | `-p catalog --test catalog_pages --test catalog_a11y --test catalog_focus --test goldens_catalog`; `-p uno-element --test flyouts --test automation_tier2` | yes | green | COVERED |
| 08-63-1 | 12 | CTRL-02, A11Y-02 | T-08-86, T-08-87 | integration | `-p catalog --test catalog_a11y`; `-p uno-element --test text_input` | yes | green | COVERED |
| 08-63-2 | 12 | CTRL-02, A11Y-02 | T-08-86, T-08-87 | integration, golden | `-p catalog --test catalog_a11y --test goldens_catalog`; `-p uno-element --test text_input`; `-p uno-styling --test high_contrast` | yes | green | COVERED |
| 08-64-1 | 13 | CTRL-02, CTRL-04 | T-08-88, T-08-89 | integration | `-p catalog --test catalog_focus`; `-p uno-element --test text_input` | yes | green | COVERED |
| 08-64-2 | 13 | CTRL-02, CTRL-04 | T-08-88, T-08-89 | integration | `-p uno-element --test text_input`; gates: tracker | yes | green | COVERED |
| 08-64-3 | 13 | CTRL-02, CTRL-04 | T-08-88, T-08-89 | integration, golden | `-p uno-element --test text_input --test dropdowns`; `-p catalog --test catalog_focus --test catalog_a11y --test goldens_catalog`; gates: tracker | yes | green | COVERED |

*Status: pending, green, red or flaky. Green: the test targets and gates passed in the gate of 2026-12-28. Coverage says whether they prove what the task promised.*

Notes:

1. Reorder by dragging with the pointer needs drag and drop, planned after v1.0 (TREE-10). Reorder with the keyboard is tested.
2. Four rows of KeyboardAcceleratorTests on placement and tooltips are planned after v1.0, by the verifier's scope decision of phase 8. `validate_keyboard_accelerator_placement_mode` covers the hidden mode.
3. ProgressRing has no contract file, because its Fluent style needs AnimatedVisualPlayer (REND-05, after v1.0). `fluent_progress_ring_template_contract_without_player` checks the rest, and the images leave out the two rings (deviations 08-03 and 08-31).
4. The task also runs the Uno oracle, which is no part of the gate. `golden_sidecars` checks what it recorded; a new capture is manual.
5. The plan also compared the Git history of the images at that time. That cannot be repeated.
6. The plan expected 29 open close notes in the tracker. There are 28 now; one has been closed since.

Tests that have another name today: `template_contracts_hold` is `contracts_loader_backend` and `contracts_compiled_backend`; `catalog_sidecar_excludes_only_progress_rings` gave way to `catalog_exclusions_match_measured_bounds` and `exclusions_have_matching_deviation_sections`.

---

## Wave 0 Requirements

- [x] API-model batch, `crates/uno-element/src/text_editing/`, the tracker rows, and the host path for theme and text scale (08-01, 08-04, 08-18, 08-19)
- [x] `apps/catalog` as a workspace member, `build.rs` with the pages, shell, settings and first page
- [x] Test files of the plans: all exist and passed
- [ ] Contract JSON per control: missing for five types, see V4
- [x] Check for left-over `awaiting:phase8` rows: `port-status --closed-phase phase8`, in CI too
- [x] `uno-capture` catalog scene, `--theme`, `--text-scale` and `--state`, and their sidecar fields
- [x] Flat names in `tests/golden/`, compared by `image-diff --all`

`wave_0_complete` stays false because of the open item.

---

## Manual-Only Verifications

| # | Behavior | Requirement | Why Manual | Test Instructions |
|---|----------|-------------|------------|-------------------|
| 1 | The catalog in a live Win32 window: hover, press, focus, a walk with the keyboard | A11Y-02, CTRL-02, CTRL-03 | The tests use a headless host, and `catalog_live_win32` reads one captured frame of the real one | Run `cargo run -p catalog`. Go through every page with Tab, and flip the theme and the text scale (100, 150, 200 %) on the Settings page. Nothing is cut or invisible. |
| 2 | The window follows a change of theme, high contrast and text size in Windows (08-18) | A11Y-02 | Reads the registry and answers `WM_SETTINGCHANGE` (`uno-host-win32/src/host.rs`); no test sends that message or reads the text size | With the catalog open, change the Windows theme, turn on a contrast theme and change Settings > Accessibility > Text size. The open page follows each time. |
| 3 | Text input with a real IME | CTRL-02 | The tests feed the text input client and the Win32 message parser directly | Compose and commit Japanese text in the TextBox, NumberBox and AutoSuggestBox of the TextInput page, and cancel once. The PasswordBox must not open the IME. |
| 4 | A new capture of the references with the Uno oracle (08-31, 08-57, 08-59) | A11Y-02 | Needs the .NET build of Uno; not in the gate | `dotnet run --project tools/oracles/uno-capture -c Release -- --scene catalog --page Toggles --theme light --text-scale 1.0 --state normal --repo .`; the image and its JSON stay the same |
| 5 | The prohibitions of plans 08-01 to 08-21 (no borrow across a callback, no text in logs, no OS window for a popup) | CTRL-02, CTRL-03 | 47 statements flagged for a human, read so far only by the automatic 08-REVIEW.md; tests cover single cases, such as `number_box_value_changed_reentrancy` and `when_copy_cut_does_not_leak_password` | Read them against the code, and the seven open threats of 08-SECURITY.md, none of them high |

The draft asked whether the Uno oracle can render high contrast and larger text. It can: 17 high contrast sheets, 11 at 150 % and 3 at 200 % are compared.

---

## Validation Sign-Off

- [x] All tasks have an automated verify; the two exceptions are decisions
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all missing references: five contracts are missing (V4)
- [x] No watch-mode flags
- [ ] Feedback latency < 300s: not for the commands that run `catalog_a11y` together with other slow targets
- [ ] `nyquist_compliant: true` set in frontmatter: no, nine gaps are open

**Approval:** validated 2026-12-29 as partial; the nine gaps wait for the owner

## Validation Audit 2026-12-29

| Metric | Count |
|---|---|
| Gaps found | 9 |
| Resolved | 0 |
| Escalated | 9 |

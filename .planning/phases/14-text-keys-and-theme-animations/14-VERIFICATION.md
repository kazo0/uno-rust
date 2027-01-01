---
phase: 14-text-keys-and-theme-animations
verified: 2027-01-01T05:33:47Z
status: human_needed
score: 46/49 must-haves verified
covered_files: [".planning/phases/14-text-keys-and-theme-animations/14-01-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-01-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-02-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-02-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-03-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-03-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-04-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-04-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-05-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-05-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-06-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-06-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-07-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-07-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-08-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-08-SUMMARY.md",".planning/phases/14-text-keys-and-theme-animations/14-09-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-10-PLAN.md",".planning/phases/14-text-keys-and-theme-animations/14-10-SUMMARY.md","apps/catalog/src/browser.rs","apps/catalog/tests/goldens_catalog.rs","apps/catalog/web/input.js","crates/uno-anim/src/animation.rs","crates/uno-anim/src/color_animation.rs","crates/uno-anim/src/dynamic_timeline.rs","crates/uno-anim/src/lib.rs","crates/uno-anim/src/parallel_timeline.rs","crates/uno-anim/src/storyboard.rs","crates/uno-anim/src/time_manager.rs","crates/uno-anim/src/timeline.rs","crates/uno-anim/tests/dynamic_timeline.rs","crates/uno-anim/tests/storyboard.rs","crates/uno-capi/src/exports.rs","crates/uno-capi/tests/capi.rs","crates/uno-element/src/access_keys/mode_container.rs","crates/uno-element/src/access_keys/owner.rs","crates/uno-element/src/composite_transform.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/dropdowns/auto_suggest_box.rs","crates/uno-element/src/dropdowns/combo_box.rs","crates/uno-element/src/dynamic_transition_storyboard_generator.rs","crates/uno-element/src/focus_rect.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/framework_template.rs","crates/uno-element/src/input_manager.rs","crates/uno-element/src/keyboard.rs","crates/uno-element/src/keyboard_accelerator_utility.rs","crates/uno-element/src/layout_manager.rs","crates/uno-element/src/layout_transition.rs","crates/uno-element/src/lib.rs","crates/uno-element/src/popup_root.rs","crates/uno-element/src/scrolling/scroll_viewer.rs","crates/uno-element/src/simple_transitions.rs","crates/uno-element/src/tabs/tab_view.rs","crates/uno-element/src/text_block.rs","crates/uno-element/src/text_editing/mod.rs","crates/uno-element/src/text_editing/number_box.rs","crates/uno-element/src/text_editing/password_box.rs","crates/uno-element/src/text_editing/text_box.rs","crates/uno-element/src/text_input.rs","crates/uno-element/src/theme_animation_base.rs","crates/uno-element/src/theme_animations.rs","crates/uno-element/src/theme_generator.rs","crates/uno-element/src/theme_layer.rs","crates/uno-element/src/tool_tip.rs","crates/uno-element/src/transition_target.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/visual_state_manager.rs","crates/uno-element/tests/access_keys.rs","crates/uno-element/tests/dropdowns.rs","crates/uno-element/tests/flyouts.rs","crates/uno-element/tests/keyboard_accelerators.rs","crates/uno-element/tests/layout_transitions.rs","crates/uno-element/tests/state_change.rs","crates/uno-element/tests/templates.rs","crates/uno-element/tests/text_input.rs","crates/uno-element/tests/theme_animations.rs","crates/uno-element/tests/tool_tip.rs","crates/uno-element/tests/visual_state_manager.rs","crates/uno-host-wasm/src/input.rs","crates/uno-host-wasm/tests/editing.rs","crates/uno-host-win32/src/ime.rs","crates/uno-text/src/unicode_text.rs","crates/uno-text/tests/layout_rules.rs","crates/uno-theme-fluent/src/compiled/helpers.rs","crates/uno-theme-fluent/tests/brush_animations.rs","crates/uno-theme-fluent/tests/contract/ComboBox.json","crates/uno-theme-fluent/tests/contract/ToolTip.json","crates/uno-theme-fluent/tests/popup_theme_pages.rs","crates/uno-theme-fluent/tests/template_contract.rs","crates/uno-theme-fluent/tests/text_context_menu.rs","crates/uno-theme-fluent/tests/text_input_fluent.rs","crates/uno-theme-fluent/tests/theme_animations_fluent.rs","crates/uno-xaml/src/namespace.rs","crates/uno-xaml/src/parser.rs","crates/uno-xaml/tests/conditional.rs","crates/uno-xaml/tests/loader.rs","crates/uno-xamlc/src/coverage.rs","crates/uno-xamlc/src/emit/mod.rs","crates/uno-xamlc/src/emit/resources.rs","crates/uno-xamlc/src/lib.rs","crates/uno-xamlc/src/main.rs","crates/uno-xamlc/src/theme/graph.rs","crates/uno-xamlc/src/theme/mod.rs","crates/uno-xamlc/src/theme/reachable.rs","crates/uno-xamlc/tests/build_modes.rs","crates/uno-xamlc/tests/diagnostics.rs","crates/uno-xamlc/tests/emit_pages.rs","crates/uno-xamlc/tests/events.rs","crates/uno-xamlc/tests/fixtures/platforms/Platforms.xaml","crates/uno-xamlc/tests/fixtures/platforms/PlatformsOptOut.xaml","crates/uno-xamlc/tests/generated/platforms/android/helpers.rs","crates/uno-xamlc/tests/generated/platforms/android/mod.rs","crates/uno-xamlc/tests/generated/platforms/android/platforms.rs","crates/uno-xamlc/tests/generated/platforms/android/platforms_opt_out.rs","crates/uno-xamlc/tests/generated/platforms/android/xamlc-coverage.json","crates/uno-xamlc/tests/generated/platforms/desktop/helpers.rs","crates/uno-xamlc/tests/generated/platforms/desktop/mod.rs","crates/uno-xamlc/tests/generated/platforms/desktop/platforms.rs","crates/uno-xamlc/tests/generated/platforms/desktop/platforms_opt_out.rs","crates/uno-xamlc/tests/generated/platforms/desktop/xamlc-coverage.json","crates/uno-xamlc/tests/generated/platforms/ios/helpers.rs","crates/uno-xamlc/tests/generated/platforms/ios/mod.rs","crates/uno-xamlc/tests/generated/platforms/ios/platforms.rs","crates/uno-xamlc/tests/generated/platforms/ios/platforms_opt_out.rs","crates/uno-xamlc/tests/generated/platforms/ios/xamlc-coverage.json","crates/uno-xamlc/tests/generated/platforms/mod.rs","crates/uno-xamlc/tests/generated/platforms/wasm/helpers.rs","crates/uno-xamlc/tests/generated/platforms/wasm/mod.rs","crates/uno-xamlc/tests/generated/platforms/wasm/platforms.rs","crates/uno-xamlc/tests/generated/platforms/wasm/platforms_opt_out.rs","crates/uno-xamlc/tests/generated/platforms/wasm/xamlc-coverage.json","crates/uno-xamlc/tests/ir_equivalence.rs","crates/uno-xamlc/tests/markup.rs","crates/uno-xamlc/tests/templates.rs","crates/uno-xamlc/tests/xbind.rs","crates/uno-xamlc/tests/xbind_templates.rs","tools/wasm/build.ps1","tools/wasm/scenarios/catalog.mjs","tools/wasm/scenarios/input-fonts.mjs","tools/xtask/src/xaml_gen.rs","tracking/deviations/08-09-combo-box-deviations.md","tracking/deviations/11-10-text-composition-events.md","tracking/deviations/14-02-removed-prefix-warning.md","tracking/deviations/14-04-inserted-text.md","tracking/deviations/14-06-theme-animations-setting.md","tracking/deviations/14-06-theme-animations-winui.md","tracking/deviations/14-07-accelerator-before-text-box.md","tracking/deviations/14-07-access-key-in-hidden-panel.md","tracking/deviations/14-08-color-steps.md","tracking/deviations/14-08-combo-box-close.md","tracking/deviations/14-failed-transition-begin.md","tracking/upstream-tests/uno/src/SourceGenerators/Uno.UI.SourceGenerators.Tests/XamlCodeGeneratorTests/Given_Parser.RemovedPrefixes.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBox.skia.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratedTimeline.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs.json"]
covered_digest: "v4:sha256:52e954c56996e851496a22dc97226ebeed46d7db1c11bfc722810331880a3107"
behavior_unverified: 0
overrides_applied: 0
decision_coverage:
  honored: 15
  total: 16
  not_honored:
    - "D-92, in part: four differences from WinUI or Uno have no file in tracking/deviations/"
human_verification:
  - test: "Windows, page TextInput, the first, empty TextBox: three words in Japanese. Then begin a word, do not finish it, click into the second box and type a word there. Also cancel one word with Escape"
    expected: "The candidate window opens each time at the caret, never at the corner of the window. Each word is there once. The cancelled word leaves nothing. The unfinished word is gone, its candidate window closes, and nothing of it comes into the second box"
    why_human: "The tests check the rectangle that a host gets and play the input method themselves. Only a real one shows its window"
  - test: "Browser: the same three words; cancel one with Escape; Backspace and Enter right after a commit; Ctrl+Z; an unfinished word and a click into the second box"
    expected: "The candidate window opens at the caret. Each composition commits or cancels once. No text is doubled. Nothing of the unfinished word comes into the second box"
    why_human: "In headless Chrome the scenario plays the input method. It cannot show the candidate window, a late text or what the browser does at the click"
  - test: "Windows and browser: rest the pointer on the menu button at the top left for a second, then move it away"
    expected: "The tooltip fades in and fades out"
    why_human: "Criterion 5 asks for a person. The tests read the opacity of the visual, nobody has looked at a window"
  - test: "Windows, page TextInput, a box with text: Ctrl with A, C, X, V, Z, Y, Left, Backspace and Delete"
    expected: "Each key acts once; the last three work by words"
    why_human: "Point 4 of 14-09-PLAN.md: a real keyboard"
  - test: "Windows, pages Dropdowns, Toggles, RangeProgress and the one with the tabs: a ComboBox near the top and near the bottom, a ToggleSwitch dragged half way, the bars, a dragged tab"
    expected: "The list opens out of its box, its text is paler while it is open, and it closes at once. Knob and bars slide. The tab fades a little and comes back"
    why_human: "Point 5 of 14-09-PLAN.md: a short movement needs eyes"
  - test: "Each answer to the five points is in 14-OWNER-CHECKS.md, in the words of the owner"
    expected: "Date, device and commit for each point, or not done"
    why_human: "Only the owner can give these answers (D-93)"
  - test: "Decide: an access key clicks a Button behind an open ContentDialog (T-14-30)"
    expected: "Keep it, as WinUI's code does, or block it, as for accelerators"
    why_human: "An open threat of medium severity. deferred-items.md sends it to 14-09, but 14-09-PLAN.md does not ask it"
  - test: "Decide: with the focus in a TextBox, Ctrl+C, X, V and Insert act in the box, and a global accelerator of the app on the same key runs too"
    expected: "Keep it, as before the phase, or let only the box act, as it is for Ctrl+A, Y and Z"
    why_human: "The answer of 2026-12-31 was that these keys stay with the text box. It does not say what an accelerator of the app does then"
  - test: "Read the findings on the 17 rules 'must not' that have no test, and the two records of the review that need a person (WR-02, T-14-14)"
    expected: "Agreed, or the point that is wrong"
    why_human: "The plans marked these rules as flagged, or no test holds them. A finding of an agent is no approval"
  - test: "Decide: the bar of a determinate ProgressBar slides in for 200 ms each time its page opens (truth 31)"
    expected: "Accept it, because WinUI's code does the same (D-08), or have the bar stand still when a page is loaded, as plan 14-06 says"
    why_human: "The plan and D-08 say different things, and nobody has compared it with a running WinUI app"
---

# Phase 14: Text, Keys and Theme Animations Verification Report

**Phase Goal:** The open rests of text editing, accelerators, theme animations and XAML prefixes are closed, and an input method gets the right caret.
**Verified:** 2027-01-01T05:33:47Z, HEAD `9ec3c6fd` (code of `49dc3797`; only documents differ); base of the phase `6f9894a0`
**Status:** human_needed
**Re-verification:** No, this is the first verification

**In short:** the code does what criteria 1 to 4 ask for, and each has a test that reads the result, not only the presence of a function. Nothing is missing that
stops the phase. Criterion 5 is for the owner and has not run. Besides the five points of 14-09-PLAN.md there are three questions for the owner that no plan asks.
One decision is kept only in part: four differences from WinUI or Uno have no record (D-92).

This run built nothing and ran no test, because other builds used the PC. It read the code and the tests at HEAD. The results of the runs are those that the
orchestrator reported.

## Goal Achievement

### Observable Truths

Truths of the plans that only repeat a criterion are merged into it. Paths: `el` is `crates/uno-element`, `fl` is `crates/uno-theme-fluent`, `an` is
`crates/uno-anim`. Text tests without a file are in `el/tests/text_input.rs`.

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | **Criterion 1.** After pasting several lines the caret stands behind them, and setting `SelectedText` selects the new text | ✓ VERIFIED | `replace_selection` (`el/src/text_editing/mod.rs` 758) puts the caret at the start plus the length of what was inserted after normalising. `SelectedText` selects that range (`text_box.rs` 707). Ctrl+V and the menu use the same function. Tests: `the_caret_stands_behind_pasted_lines` 6857, with CR LF, LF and CR, `selected_text_leaves_the_new_text_selected` 6984. They read caret and selection of a real box with a clipboard |
| 2 | **Criterion 2.** The caret is as tall as the text at scale 100 and 150, and the input method gets the caret after the current edit, also in an empty TextBox | ✓ VERIFIED, as far as the host | `composition_target.rs` 189 calls `text_input::update_caret` after the last layout of the frame. `el/src/text_editing/mod.rs` 349 takes the height from the line of the text. Windows: `ime.rs` 725 and 726 place composition and candidate window. Browser: `input.js` 382 to 384 places the hidden field after each frame. Tests: `an_empty_box_has_a_caret` 6350, `the_first_letter_sends_the_place_behind_it` 6359, `the_caret_is_as_tall_as_the_text_at_each_text_scale` 6704 (1.0, 1.5 and 2.25; the old fixed height of 16 would fail). **That the window of the input method opens there is a point for the owner** |
| 3 | **Criterion 3.** An accelerator of the app on Ctrl+Left, Home, Back or Delete runs while a TextBox has the focus, and an access key clicks a Button | ✓ VERIFIED | Both boxes call `run_accelerator_before_text_input` first (`text_box.rs` 1752, `password_box.rs` 900; the function is `keyboard_accelerator_utility.rs` 681). Access key: `access_keys/owner.rs` 147 calls `invoke_automation_action`. Tests send real key events: `an_accelerator_of_the_app_runs_in_place_of_the_box` 7222 (nine keys, both boxes, accelerator beside, above and scoped), `el/tests/access_keys.rs` 1208 and 1226 (click, toggle, select, open), 1272 (not when nobody can press it). **Open question:** an access key also clicks behind an open dialog (T-14-30), human item 7 |
| 4 | **Criterion 4.** Tooltips and other Fluent parts fade, and a part with a platform prefix shows only there, with the loader and with the compiler | ✓ VERIFIED | **Fade:** `popup_theme_pages.rs` 687 (loader) and 693 (compiled) read the opacity of the drawn tooltip on its way in and out, and that the popup closes after it. The other controls: rows 37 to 43. **Prefix:** `namespace.rs` 125 takes the platform from the target of the build; the compiler writes one variant for each platform that differs (`uno-xamlc/src/lib.rs` 134). Tests: `conditional.rs` 539 (7 targets, 14 prefixes), `build_modes.rs` 1118 (loader against compiled, 4 platforms), browser case `live`, `platform_parts` |
| 5 | **Criterion 5.** A person types Japanese on Windows and in the browser and sees a tooltip fade | ? NEEDS HUMAN | Task 2 of plan 14-09 has not run. It contains the first two truths of that plan. See "Human Verification Required" |
| 6 | The place comes from one step after the last layout, so scrolling, a resize and a moved control count too (01) | ✓ VERIFIED | `el/src/text_input.rs` 377; `a_moved_or_scrolled_box_sends_its_new_place` 6392, `a_frame_sends_a_changed_place_once` 6373 |
| 7 | While a person types the caret stays in view; a view that they scrolled stays (01) | ✓ VERIFIED | `text_editing/mod.rs` 349 to 355; `the_caret_stays_in_view_while_a_person_types` 6484, `a_view_that_a_person_scrolled_stays` 6558. **Remark:** the view does not follow a selection that has a length; no record, see "Decision Coverage" |
| 8 | In the browser the hidden field stands at the caret after each frame (01) | ✓ VERIFIED | `input.js` 382 wraps the frame of the host and calls `placeIme`; `input-fonts.mjs` 301 and 309, case `editing` |
| 9 | During a composition the candidate window stays at its start (01, D-10) | ✓ VERIFIED | `a_composition_keeps_the_place_where_it_began` 6441 |
| 10 | No text contract for other systems is built (01, D-06) | ✓ VERIFIED | The host table has no new call. The browser only gets a count of the "off" calls (`uno-host-wasm/src/input.rs`) |
| 11 | The browser pictures of TextInput stay (01, D-07) | ✓ VERIFIED | `tests/golden`, `tests/golden-browser` and `tests/golden-browser-linux` have no change in the phase. The picture case `pairs` ran green on `c8ec48ba` by 14-08-SUMMARY.md, **not on the final code**; it was not repeated for this report |
| 12 | One table maps the Rust target to the platform, as in Uno (02) | ✓ VERIFIED | `crates/uno-xaml/src/namespace.rs` 101 |
| 13 | A page compiled on a desktop PC shows its wasm part in the browser; rustc picks the variant (02) | ✓ VERIFIED | `uno-xamlc/src/lib.rs` 164 writes `cfg_attr(target_os)`; `the_target_of_the_build_picks_the_checked_in_variant` and the browser check `platform_parts` |
| 14 | The generated files of pages without a platform prefix do not change (02) | ✓ VERIFIED | `git diff` for `apps/catalog/src/generated` is empty. In the theme only `helpers.rs` changed, by plan 06 and not by a prefix. `a_page_without_a_platform_prefix_has_the_files_of_desktop` 970 |
| 15 | A new host needs one row in the table (02) | ✓ VERIFIED | Loader, compiler and the folders of the output read `PLATFORMS`. **Remark:** Android and iOS are only a row and a variant that ran on desktop; nothing was built for them |
| 16 | A generated animation never writes Opacity, RenderTransform, its origin or Clip of an element (03) | ✓ VERIFIED | `theme_generator.rs` 504 gives each timeline a target in the hidden layer. `each_theme_animation_leaves_transform_and_opacity_of_the_app_alone` (`el/tests/theme_animations.rs` 2591), all 16 |
| 17 | The opacity of the layer is multiplied; its transform comes after the render transform and before the mirror (03) | ✓ VERIFIED | `ui_element.rs` 1286 and 1692; `when_opacity_multiplies_element_opacity`, `when_transform_composes_after_render_transform`, `when_right_to_left_transform_applies_before_flip` compare drawn pixels |
| 18 | Layout transitions use the same layer; saving the RenderTransform is gone (03) | ✓ VERIFIED | `previous_transform` is gone from `layout_transition.rs`. `each_layout_transition_leaves_the_transform_of_the_app_alone` in `layout_transitions.rs` |
| 19 | The clip of a split animation is drawn and respected by the hit test (03) | ✓ VERIFIED | `framework_element.rs` 864, used by `ui_element.rs` 1344 and `hit_test.rs` 254. `split_open_uncovers_the_element_from_its_middle`, `the_clip_of_the_layer_is_cut_with_the_clip_of_the_layout` |
| 20 | All pictures are compared and none changes (03) | ✓ VERIFIED | No picture, limit or policy in the diff; 83 references, 0 failed on `49dc3797` |
| 21 | Several lines pasted into a single-line box keep the text behind the caret (04) | ✓ VERIFIED | `pasted_lines_keep_the_text_behind_the_caret_of_a_single_line_box` 6883. The record says where this differs from Uno, with a measurement of RichEdit |
| 22 | `MaxLength` counts what ends up in the box (04) | ✓ VERIFIED | `max_length_counts_the_characters_that_stay` 6898 |
| 23 | Undo and redo put caret and selection back (04) | ✓ VERIFIED | `undo_and_redo_keep_the_place_of_pasted_lines` 6872 |
| 24 | The correction is in the one function that paste, `SelectedText`, typed text and a composition use (04) | ✓ VERIFIED | `insert_str` (`text_editing/mod.rs` 708) ends in `replace_selection`; no second place inserts text |
| 25 | A Storyboard can hold a timeline that makes its children at the begin and drops them at the end (05) | ✓ VERIFIED | `an/src/dynamic_timeline.rs` 91, 104, 115. 12 tests in `an/tests/dynamic_timeline.rs`, one counts the objects that stay |
| 26 | A state entered without transitions, or with animations off, has its end values at once (05) | ✓ VERIFIED | `visual_state_manager.rs` 387; `a_state_plays_its_theme_animations_or_is_at_their_end` 1265, five cases, `a_timed_transition_takes_no_time_when_animations_are_off` 1473 |
| 27 | A timed transition plays the theme animations of the state once, then the state holds their end (05) | ✓ VERIFIED | `a_timed_transition_takes_the_theme_animations_along` 1324: a value each 10 ms, never back |
| 28 | Until plan 06 Storyboards refuse the real theme animations; all pictures stay (05, 10) | ✓ VERIFIED, and over | `a_storyboard_still_refuses_a_theme_animation` was there at `1641e8fb`. Plan 06 turned it round on purpose |
| 29 | Theme animations obey the switch that exists; a record names phase 18 for the setting of the system (06) | ✓ VERIFIED | `14-06-theme-animations-setting.md`. No code reads a setting of the system |
| 30 | The parts that WinUI plays and Uno does not play here, with the same end picture (06) | ✓ VERIFIED | `14-06-theme-animations-winui.md`; rows 37 to 43; row 20 |
| 31 | Nothing fades when a page is loaded, and all pictures stay (06) | ? NEEDS HUMAN | The pictures stay, and no opacity moves. **But the bar of a determinate ProgressBar slides in for 200 ms when its page opens,** and 14-06-SUMMARY.md says itself that this is against the plan. WinUI's code does the same (`ProgressBar.cpp` 109-165), which is what D-08 asks for. The owner decides, human item 10 |
| 32 | The exception for the tooltip that was accepted for v1.0 is closed (06) | ✓ VERIFIED | The record `07-09-sc1-tooltip-override.md` is deleted, and `fl/tests/contract/ToolTip.json` lists both states |
| 33 | The box gives up Ctrl with a caret key, Back, Delete or Enter whenever an accelerator matches, also when the handler does nothing (07) | ✓ VERIFIED | `gives_up_key` (`text_editing/mod.rs` 118); test 7222 has handlers that do not handle the key. NumberBox, AutoSuggestBox and ComboBox: `an_accelerator_runs_in_place_of_a_control_with_a_text_box` |
| 34 | Ctrl+A, C, X, V, Y, Z and Insert work in a text box as before (07) | ✓ VERIFIED, with a question | `the_letters_stay_with_the_box` 7362. **The same test shows that for C, X, V and Insert the accelerator of the app runs too** ("Both act"). That is as before, but the record does not say it. Human item 8 |
| 35 | Without a matching accelerator each key works as before (07) | ✓ VERIFIED | `an_accelerator_that_does_not_apply_leaves_the_key_to_the_box` 7251, `keys_without_ctrl_keep_their_order` 7401 |
| 36 | The accelerator runs once, also inside a ScrollViewer (07) | ✓ VERIFIED, with a remark | `a_scroll_viewer_around_the_box_does_not_take_the_key` 7289, `an_accelerator_of_the_box_runs_once` 7318. **Remark:** an accelerator on the box that also has the box as its scope still runs twice when its handler does not handle it. It was so before; only 14-07-SUMMARY.md says it |
| 37 | Each Fluent control of the port with a theme animation moves and ends at the right place, loader and compiler (08) | ✓ VERIFIED, with a remark | `fl/tests/theme_animations_fluent.rs`, 19 tests, each with both themes; `assert_moves` checks every frame. In the corpus only BreadcrumbBar, SelectorBar, TreeViewItem and the Reveal styles are left out, and the port does not have or use them. **Remark:** the states of a list item are entered by the test, not by a real drag; for a tab there is a real drag |
| 38 | The knob of a ToggleSwitch moves without a jump and ends where it did (08) | ✓ VERIFIED | `the_knob_of_a_toggle_switch_slides`, by tap and by drag |
| 39 | The indicator of a ProgressBar moves as in WinUI (08) | ✓ VERIFIED | `the_indicator_of_a_progress_bar_grows`. A second test shows that from indeterminate to determinate nothing is seen to fade, and why |
| 40 | The list of a ComboBox grows out of the box; on close it goes at once (08) | ✓ VERIFIED | `layout_manager.rs` 473, `popup_root.rs` 324, `combo_box.rs` 1162 to 1201. `the_list_of_a_combo_box_grows_out_of_the_box`, `a_combo_box_closes_at_once` |
| 41 | A dragged and dropped tab goes to its states with transitions (08) | ✓ VERIFIED | `tab_view.rs`, `on_tab_drag_started` and `on_tab_drag_finished`; `a_tab_fades_while_it_is_dragged` |
| 42 | Dragging begins, and going back to NotDragging ends at the start values (08) | ✓ VERIFIED | `the_drag_states_of_a_tab_move`, `the_drag_states_of_a_list_item_move` |
| 43 | With animations off every control is at its end at once (08) | ✓ VERIFIED | `without_animations_everything_is_at_its_end_at_once`, `without_animations_a_combo_box_opens_and_closes_at_once` |
| 44 | The upstream test that waited for a binding in a storyboard is ported (08) | ✓ VERIFIED | `el/tests/visual_state_manager.rs` 960, values as upstream; the tracker says "ported" |
| 45 | A length or an offset bound to the templated parent has its value when the state starts (10) | ✓ VERIFIED | `framework_template.rs` 420; `timelines_of_a_template_have_the_values_of_their_control` (`el/tests/templates.rs` 929), two controls with different values |
| 46 | A tooltip whose Closed storyboard cannot start closes at once (10) | ✓ VERIFIED | `tool_tip.rs` 329 and 787; `a_close_that_nothing_would_end_ends_at_once`, ten cases |
| 47 | A tooltip with a transition to Closed plays the transition and then the storyboard before its popup goes (10) | ✓ VERIFIED | `a_close_ends_after_the_transition_and_the_storyboard`, seven cases with times |
| 48 | The assumption about the order of keys in WinUI is written down as an assumption (07) | ✓ VERIFIED | `14-07-accelerator-before-text-box.md` calls it one, and says what can be read in the source |
| 49 | Each answer of the owner has a date, a device and a commit (09) | ? NEEDS HUMAN | There are no answers yet |

**Score:** 46/49 truths verified (0 present, behavior-unverified). The other three, 5, 31 and 49, are for the owner.

**Truth 31 looks intentional.** If the owner accepts it, this goes into the frontmatter of this file:

```yaml
overrides:
  - must_have: "Nothing fades when a page is loaded, and all pictures stay (D-90)"
    reason: "The bar of a ProgressBar slides in when its page opens, as in WinUI (D-08)"
    accepted_by: "the owner"
    accepted_at: "{date}"
```

### Changes against the Plans

| Change | Judgment |
|---|---|
| The bar of a ProgressBar slides in when its page opens (06) | For the owner, truth 31 |
| On Windows a repeated "off" always goes through (01) | **Fits.** Without it an old record under a reused window could leave the input method on in a PasswordBox |
| The view does not follow a selection that has a length (01) | **Fits the criterion,** but has no record, see D-92 |
| Only timelines with a binding are members of a template (10) | **Fits.** The others get their parent when the state starts; the reason is the time of the walk |
| A ComboBox hears of its list when the layout is complete, not at the second arrange (08) | **Fits.** `a_handler_may_close_the_list_while_the_layout_opens_it` covers the risk. No record, see D-92 |
| `From` and `To` are read at each tick, for all animations (08) | **Fits.** The ported upstream test needs it, and WinUI reads the fields too |
| A step of a color animation is rounded once, not twice (08) | **Fits,** with the record `14-08-color-steps.md` |
| Three tests wait for more frames (06) | **Fits.** Expected values and limits are the same |

### Required Artifacts

`verify.artifacts` passed for plans 01 to 08 and 10: 17 of 17 are there and have content. Each was read and is in use.

| Artifact | Status | Details |
|---|---|---|
| `el/src/text_input.rs`, `el/src/text_editing/mod.rs` | ✓ VERIFIED | Caret of the frame, one insert function, keys that the box gives up |
| `crates/uno-xaml/src/namespace.rs`, `crates/uno-xamlc/src/lib.rs` | ✓ VERIFIED | The table and the variants |
| `el/src/theme_layer.rs`, `el/src/theme_generator.rs` | ✓ VERIFIED | The layer; drawing and hit test read it |
| `an/src/dynamic_timeline.rs`, `el/src/theme_animation_base.rs`, `el/src/visual_state_manager.rs` | ✓ VERIFIED | The 16 classes are timelines from their creation on |
| `el/src/keyboard_accelerator_utility.rs`, `el/src/access_keys/owner.rs` | ✓ VERIFIED | Called from both boxes and from the access key route |
| `el/src/dropdowns/combo_box.rs`, `el/src/tool_tip.rs`, `el/src/framework_template.rs` | ✓ VERIFIED | |
| `fl/tests/theme_animations_fluent.rs` and the records in `tracking/deviations/` | ✓ VERIFIED | Nine new records, two deleted, two changed |
| `14-OWNER-CHECKS.md` (plan 09) | Expected to be missing here | It is being written on another branch. It is the record of criterion 5, not code |

### Key Link Verification

`verify.key-links`: 19 of 19 for plans 01 to 08 and 10. The one of plan 09 goes to the missing list. Read by hand, because the tool only searches for a pattern:

| From | To | Via | Status |
|---|---|---|---|
| `composition_target.rs` 189 | `text_input.rs` 377 | each frame, after the last layout | ✓ WIRED |
| `text_input.rs` `send_state` | `ime.rs` 658, `uno-host-wasm/src/input.rs` `on_set_ime_state` | the host table | ✓ WIRED |
| `text_box.rs` 1752, `password_box.rs` 900 | `keyboard_accelerator_utility.rs` 681 | before the box acts | ✓ WIRED |
| `access_keys/owner.rs` 147 | `keyboard_automation_invoker.rs` 31 | when the event is not handled | ✓ WIRED |
| `uno-xaml` context | `PlatformProfile::current()` | the default of the loader | ✓ WIRED |
| `visual_state_manager.rs` | `DynamicTimeline::prepare` | `prepare_theme_animations` 888 | ✓ WIRED |
| `theme_generator.rs` 504 | `theme_layer.rs` | `assign_target` | ✓ WIRED |
| `layout_manager.rs` 412, 473 | `combo_box.rs` 1162 | `on_popups_placed` | ✓ WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|---|---|---|---|
| Candidate window | Rectangle of the caret | Layout of the text in this frame, scale of the window, `ImmSetCandidateWindow` | ✓ FLOWING, to the call |
| Tooltip | Opacity of the visual | `FadeInThemeAnimation` of the template, tick of the clock, hidden opacity, `element_opacity` | ✓ FLOWING |
| List of the ComboBox | Clip and `TemplateSettings` | Size and place of the list after the layout | ✓ FLOWING |

### Behavioral Spot-Checks

No test was run for this report. The verifier has not seen the logs of the runs; the last two rows are its own checks.

| Behavior | Result | Source | Status |
|---|---|---|---|
| Whole workspace | 6232 passed, 0 failed, 1 ignored, 1 skipped | Orchestrator, on `49dc3797` | ✓ PASS |
| Theme and catalog with `compiled` | 540 and 110 passed | Orchestrator, on `ecc75613`. Since then only the browser host, its tests and a record changed (`git diff --stat`) | ✓ PASS |
| Browser cases `editing`, `page`, `routing`, `live` | Green | Orchestrator, on `49dc3797`, headless Chrome | ✓ PASS |
| Pictures on Windows | 83 references, 0 failed | Orchestrator, on `49dc3797` | ✓ PASS |
| Size | 6,970,368 of 7,119,974 bytes, 19,456 more than before the phase | Orchestrator; the start is from 14-03-SUMMARY.md | ✓ PASS |
| Code at HEAD is that of `49dc3797` | Only `11-10-text-composition-events.md` and planning files differ | `git diff --stat`, run for this report | ✓ PASS |
| CI | **Has not run on this branch.** So nothing of the phase was tested on macOS or Linux, or with Miri | The remote has no branch with these commits, and `gh run list --branch` is empty; both run for this report | ? SKIP, for the pull request |

### Probe Execution

Not applicable: no plan names a probe script.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|---|---|---|---|
| TREE-15 caret height, place of the input method | 01, 09 | ✓ Covered by code and tests; ? the real input method needs the owner | Truths 2, 6 to 9; points 1 and 2 |
| CTRL-02 caret after a paste, `SelectedText` | 04, 09 | ✓ SATISFIED | Truths 1, 21 to 24 |
| TREE-06 accelerators before the box, access keys click | 07, 09 | ✓ SATISFIED | Truths 3, 33 to 36, 48 |
| ANIM-03 theme animations in a Storyboard | 03, 05, 06, 08, 09, 10 | ✓ Covered by code and tests; ? the look needs the owner | Truths 4, 16 to 20, 25 to 32, 37 to 47; points 3 and 5 |
| XAML-03 platform prefixes | 02, 09 | ✓ SATISFIED | Truths 4, 12 to 15 |

No other requirement is given to this phase. `REQUIREMENTS.md` still says "Pending" for all five; they can be ticked when the phase is closed.

### Prohibitions

16 rules are marked with a test in the plans. 14 of them have one:

| Plan | Must not | Test or check |
|---|---|---|
| 01 | Send a PasswordBox as enabled, or its place | `a_password_box_only_ever_sends_off` 6753 |
| 01 | Filter the "off" and "on" that restarts the input method | `an_off_shows_behind_the_on_that_follows_it` (`uno-host-wasm/tests/editing.rs`), `off_ends_the_open_composition_of_the_window_once` (`ime.rs` 1143) |
| 02 | Take the platform from the backend or the PC that builds | `the_profile_of_the_build_follows_its_target`, `the_target_of_the_build_picks_the_checked_in_variant` |
| 02 | Put a diagnostic export into the public package | `build.ps1` 765 stops such a package; `no_test_exports` in `catalog.mjs` 230 |
| 03, 05, 10 | Let a Storyboard take a theme animation in these plans | `a_storyboard_still_refuses_a_theme_animation`, there until plan 06 |
| 03 | Make the hidden properties usable from XAML | `the_hidden_properties_of_the_theme_layer_are_unknown_members`, and the C interface: `uno-capi/tests/capi.rs`. **Remark:** a caller of the C interface who guesses the number still reaches them |
| 04 | Split a surrogate pair at the cut | `a_very_long_paste_is_cut_at_a_whole_character_and_line_break` 6933 |
| 04 | Normalise text that is already in the box | `text_in_the_box_is_not_normalized_again` 6925 |
| 06 | Accept in the loader and refuse in the compiler, in any commit | At HEAD: `a_storyboard_takes_every_theme_animation` (`uno-xaml/tests/loader.rs`) and `a_tool_tip_of_the_compiled_theme_fades_in_and_out`. For the history: one commit, `1fabcdb6`, changes both |
| 07 | Run an accelerator that is disabled, hidden or outside its scope | `an_accelerator_that_does_not_apply_leaves_the_key_to_the_box` 7251 |
| 07 | Change what Ctrl with a letter or Insert does | `the_letters_stay_with_the_box` 7362 |
| 10 | Close the popup while a transition to Closed runs | `a_close_ends_after_the_transition_and_the_storyboard` |

The other 17 are for a person: 15 that the plans flagged, and two that are marked with a test but have none (the first two rows). **These findings are not an approval.** They wait for the owner, human item 9.

| Plan | Must not | Finding |
|---|---|---|
| 08 | Add markup to the catalog or a template | None found with `git diff`: the only new XAML files are two fixtures of the compiler tests |
| 09 | Put names, addresses or folders into the file | Cannot be checked here: the file is on another branch. Plan 14-09 has a command for it |
| 01 | Run a layout inside an edit to get the caret early | None found: the only layout call in the text code is in the step of the frame (`text_input.rs` 385) |
| 01 | Run more than one extra layout pass in a frame for the caret | None found: one call, no loop |
| 01, 06, 08 | Change a golden, a picture, a limit or a policy | None in the diff. **Remark:** three tests wait longer than before (`goldens_catalog.rs`, `brush_animations.rs`, `template_contract.rs`), because the animations now run. Their expected values are the same |
| 02 | Use a name from an input file as a folder | None found: the folders come from the table |
| 03 | Make an element without a layer larger by more than a pointer, or slower | One `Option<Box>` (`ui_element.rs` 333). The time was not measured |
| 03, 05, 10 | Raise the size budget | `size-budget.toml` has no change |
| 04 | Log the clipboard or a password | No new output in the code of the product |
| 05 | Add a second switch, or read a setting of the system | None found. **Remark:** ScrollViewer marks some storyboards as essential, and these play with animations off. WinUI does the same |
| 06 | Change what `run_until_idle` waits for | `uno-host-headless` has no change |
| 07 | Write that WinUI's order of keys is proven | The record calls it an assumption |
| 09 | Write an answer that the owner has not given | No answer is written here |

### Decision Coverage

15 of 16 decisions of 14-CONTEXT.md are carried out. D-01 to D-08, D-10 and D-11 are in the truths above, D-09 in truth 29.
D-90: no golden, limit, policy or budget in the diff. D-91: `Cargo.lock` has no change. D-93: nothing is recorded as done by a person. D-94: the commits have the
tests before the fixes, and the summaries give the red results; the verifier did not repeat them.

**D-92 is kept only in part** (warning, does not block). "Each deviation is written down in `tracking/deviations/`", but these are only in a summary or a comment:

| Difference | Where it is written now |
|---|---|
| The view does not follow a selection that has a length; Uno scrolls (01) | 14-01-SUMMARY.md, comment at `text_editing/mod.rs` 330 |
| A caret at the right edge does not make the text one pixel wider; Uno does that (01) | 14-01-SUMMARY.md, comment in `update_caret` |
| The clip of a split animation is taken away when an open list gets another height, and the ComboBox is told after the layout and not at the second arrange (08) | 14-08-SUMMARY.md, comments at `combo_box.rs` 1158 and 1202 |
| A tooltip that loses its template while it closes ends the close; WinUI has no such rule (10) | 14-10-SUMMARY.md. The comment at `tool_tip.rs` 460 does not say that it differs from WinUI |

The record of 14-07 should also say that C, X, V and Insert do both (truth 34).

### Put Off to a Later Phase

These are decisions, no gaps. The list of the later phase was read.

| Item | Where |
|---|---|
| Reading the setting "animation effects" of the system (D-09) | Phase 18, criterion 1 names animations |
| The text contract (D-06) | Phase 17, criterion 1, TREE-16 |
| The candidate window follows the caret inside a composition (D-10) | Phase 17 by the decision. **Its criteria do not name it**, so it can get lost; a line in `ROADMAP.md` would keep it |

`deferred-items.md` has eight more items. None is part of a criterion.

### Test Quality Audit

| Test File | Linked Req | Skipped | Circular | Assertion Level | Verdict |
|---|---|---|---|---|---|
| `el/tests/text_input.rs`, three new modules | TREE-15, CTRL-02, TREE-06 | 0 | No | Value, with real input events | Good |
| `el/tests/access_keys.rs` | TREE-06 | 0 | No | Behavioral | Good |
| `el/tests/theme_animations.rs` | ANIM-03 | 0 | Partly: `expected_point` reads the scale and the way from the layer itself. The values of the generators have tests of their own | Value, many with pixels | Good |
| `an/tests/dynamic_timeline.rs`, `el/tests/visual_state_manager.rs`, `el/tests/tool_tip.rs` | ANIM-03 | 0 | No | Behavioral, with times | Good |
| `fl/tests/theme_animations_fluent.rs` | ANIM-03 | 0 | No: the numbers are those of the templates | Value, frame by frame | Good |
| `uno-xaml/tests/conditional.rs`, `uno-xamlc/tests/build_modes.rs` | XAML-03 | 0 | No | Value | Good |

Tests that prove less than their name says:

- `letters_and_digits_of_a_password_run_no_accelerator` is only about an accelerator beside the box. One above the box does run, and the test below it says so.
- `the_compiled_variants_show_what_the_loader_shows` runs the variants of all four platforms on desktop. The one of the browser also ran in the browser; those of Android and iOS never ran on their own system.
- `the_caret_is_as_tall_as_the_text_at_each_text_scale` uses `*` for the password, because the font of the tests has no bullet. In such a font the caret of a
  PasswordBox grows by about a pixel with the first letter.

**Disabled tests on requirements:** 0. **Blocking circular tests:** 0. **Weak assertions:** 0.

### Consistency of the Documents

| Where | What it says | What is right |
|---|---|---|
| `14-09-PLAN.md`, point 1 | Three words, then an unfinished one | Check 3 (`v1.0-CARRYOVER.md`) also cancels a word with Escape on Windows |
| `14-VALIDATION.md` | `status: draft`, `nyquist_compliant: false`, all rows pending | Nine of ten plans are done; the file was never brought up to date |
| `deferred-items.md`, row about the Button behind a dialog | "A question for the owner in 14-09" | 14-09-PLAN.md does not ask it. The new list for the owner should |
| `14-07-accelerator-before-text-box.md` | C, X, V and Insert stay with the box | True, and the accelerator of the app runs as well |

None of them changes a result.

### Anti-Patterns Found

No `TBD`, `FIXME`, `XXX`, `TODO`, `HACK`, `todo!()` or `#[ignore]` in the added lines, except where the plans name `todo!()` as forbidden. No stub.
No name, address or folder of a user in the added lines.

| Where | Finding | Severity | Impact |
|---|---|---|---|
| `tracking/deviations/` | Four differences without a record, see D-92 | ⚠️ Warning | The next person who compares with WinUI takes them for faults |
| `el/src/access_keys/` | T-14-30: a click behind an open dialog | ⚠️ Warning | Open until the owner decides |
| `el/src/keyboard_accelerator_utility.rs` | An accelerator on a text box that also has the box as its scope runs twice when its handler does not handle it | ⚠️ Warning | Older than the phase and rare; it is not in `deferred-items.md` |
| `framework_element.rs` 873 | With a panel turned by 45 degrees a split animation shows a little more than its slot; marked in the code | ℹ️ Info | No such case in the port |
| `el/src/tabs/tab_view.rs` | A dropped tab stays at its old place on the screen | ℹ️ Info | Older than the phase; in `deferred-items.md` |

### Human Verification Required

Points 1 to 5 are those of 14-09-PLAN.md, Task 2, with its steps and expected results. Each answer needs a date, a device and a commit, or "not done".

1. **Japanese on Windows.** Page TextInput, the first, empty box: three words, **one more that is cancelled with Escape,** then an unfinished word and a click
   into the second box. Expected: the candidate window opens at the caret, never at the corner; each word is there once; the cancelled one leaves nothing; the unfinished word is gone, its window closes, nothing of it comes into the second box.
   **Why human:** the tests play the input method themselves. This also covers WR-01 of the review. **The cancel
   with Escape is part of check 3, which criterion 5 names, but point 1 of 14-09-PLAN.md leaves it out.** The list for the owner needs it.
2. **Japanese in the browser.** The same, with Escape, Backspace, Enter and Ctrl+Z. Expected: each composition commits or cancels once, nothing is doubled.
   **Why human:** a real browser sends events in another order than the scenario. This also covers the open check of phase 10.
3. **Tooltip, Windows and browser.** The menu button at the top left. Expected: it fades in and out. **Why human:** nobody has looked at a window yet.
4. **Keys on Windows.** Ctrl with A, C, X, V, Z, Y, Left, Backspace, Delete. Expected: each acts once. **Why human:** a real keyboard.
5. **Movement on Windows.** ComboBox, ToggleSwitch, RangeProgress, tabs. Expected: as in 14-09-PLAN.md. The bars slide each time the page opens (truth 31).
   **Why human:** a short movement needs eyes.
6. **The record.** All answers are in `14-OWNER-CHECKS.md`.
7. **Decision, T-14-30:** an access key clicks a Button behind an open dialog. WinUI's code does the same. Keep or block?
8. **Decision, Ctrl+C, X, V and Insert:** the box acts, and a global accelerator of the app on the same key runs too. Keep, or only the box?
9. **Agree with the findings** on the 17 rules above, and with two fixes of the review that no page of the catalog shows: WR-02 (a pressed element keeps its
   middle when another animation takes over) and T-14-14 (a transition whose storyboard cannot begin still ends; WinUI does not enter the state,
   `14-failed-transition-begin.md`).
10. **Decision, truth 31:** the bar of a ProgressBar slides in each time its page opens. Accept it as in WinUI, or let it stand still?

### Gaps Summary

No gap that stops the phase. Three things can be done without the owner and need no change of the program: the cancel with Escape on Windows and items 7, 8 and 10
in the list for the owner, the four missing records (D-92), and the line about the candidate window in phase 17. The rest waits for the owner.

---

_Verified: 2027-01-01T05:33:47Z_
_Verifier: Claude (gsd-verifier)_

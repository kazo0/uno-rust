---
phase: 13-touch-and-scrolling
verified: 2027-01-01T11:03:08Z
status: human_needed
score: 63/66 must-haves verified
covered_files: [".github/workflows/ci.yml",".planning/phases/13-touch-and-scrolling/13-01-PLAN.md",".planning/phases/13-touch-and-scrolling/13-01-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-02-PLAN.md",".planning/phases/13-touch-and-scrolling/13-02-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-03-PLAN.md",".planning/phases/13-touch-and-scrolling/13-03-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-04-PLAN.md",".planning/phases/13-touch-and-scrolling/13-04-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-05-PLAN.md",".planning/phases/13-touch-and-scrolling/13-05-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-06-PLAN.md",".planning/phases/13-touch-and-scrolling/13-06-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-07-PLAN.md",".planning/phases/13-touch-and-scrolling/13-07-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-08-PLAN.md",".planning/phases/13-touch-and-scrolling/13-08-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-09-PLAN.md",".planning/phases/13-touch-and-scrolling/13-09-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-10-PLAN.md",".planning/phases/13-touch-and-scrolling/13-10-SUMMARY.md",".planning/phases/13-touch-and-scrolling/13-11-PLAN.md",".planning/phases/13-touch-and-scrolling/13-11-SUMMARY.md","apps/catalog/Cargo.toml","apps/catalog/src/browser.rs","apps/catalog/src/pages.rs","apps/catalog/src/touch_page.rs","apps/catalog/tests/touch_page.rs","apps/catalog/touch/Touch.xaml","bindings/c/uno_generic.h","crates/uno-capi/src/host_contract.rs","crates/uno-element/src/button.rs","crates/uno-element/src/direct_manipulation.rs","crates/uno-element/src/direct_manipulation/direct_manipulation_collection.rs","crates/uno-element/src/hit_test.rs","crates/uno-element/src/input_manager.rs","crates/uno-element/src/pointer.rs","crates/uno-element/src/pointer_capture.rs","crates/uno-element/src/pointer_input.rs","crates/uno-element/src/scroll_content_presenter.rs","crates/uno-element/src/scrolling/mod.rs","crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs","crates/uno-element/src/scrolling/scroll_velocity_tracker.rs","crates/uno-element/src/scrolling/scroll_viewer.rs","crates/uno-element/src/scrolling/scroll_viewer_scroll_chaining.rs","crates/uno-element/src/scrolling/scroll_viewer_snap_points.rs","crates/uno-element/src/tabs/tab_view_item.rs","crates/uno-element/src/text_editing/password_box.rs","crates/uno-element/src/text_editing/text_box.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs","crates/uno-element/tests/button.rs","crates/uno-element/tests/buttons.rs","crates/uno-element/tests/context_requested.rs","crates/uno-element/tests/context_requested_input.rs","crates/uno-element/tests/context_requested_rows.rs","crates/uno-element/tests/direct_manipulation.rs","crates/uno-element/tests/hit_test.rs","crates/uno-element/tests/input_rows.rs","crates/uno-element/tests/items_repeater_scroll.rs","crates/uno-element/tests/manipulations.rs","crates/uno-element/tests/pinch_zoom.rs","crates/uno-element/tests/pointer.rs","crates/uno-element/tests/pointer_capture.rs","crates/uno-element/tests/scroll_primitives.rs","crates/uno-element/tests/scroll_viewer.rs","crates/uno-element/tests/scroll_viewer_anchoring.rs","crates/uno-element/tests/scroll_viewer_snap_zoom.rs","crates/uno-element/tests/support/mod.rs","crates/uno-element/tests/support/view_events.rs","crates/uno-element/tests/transforms.rs","crates/uno-element/tests/virtualizing_stack_panel.rs","crates/uno-host-headless/src/headless_host.rs","crates/uno-host-headless/src/input.rs","crates/uno-host-headless/tests/input_pointer.rs","crates/uno-host-wasm/tests/input.rs","crates/uno-host-win32/src/host_services.rs","crates/uno-host-win32/src/pointer_map.rs","crates/uno-host-win32/src/wndproc_hook.rs","crates/uno-host-win32/tests/pointer_injection.rs","crates/uno-host/src/input_event.rs","crates/uno-input/src/gesture_recognizer.rs","crates/uno-input/src/inertia_processor.rs","crates/uno-input/src/manipulation.rs","crates/uno-input/tests/manipulation.rs","crates/uno-theme-fluent/tests/lists_fluent.rs","crates/uno-xaml/tests/loader.rs","crates/uno-xamlc/tests/parity.rs","tools/wasm/build.ps1","tools/wasm/scenarios/input-fonts.mjs","tools/wasm/serve-lan.mjs","tracking/deviations/05-05-manipulation-inertia-follows-uno.md","tracking/deviations/05-10-no-system-direct-manipulation.md","tracking/deviations/06-09-minimal-button.md","tracking/deviations/07-06-no-scroll-presenter.md","tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md","tracking/deviations/13-01-pixel-translation.md","tracking/deviations/13-03-fling-steps.md","tracking/deviations/13-04-a-lost-finger-is-a-cancel.md","tracking/deviations/13-05-end-of-a-swipe.md","tracking/deviations/13-06-pinch-zoom.md","tracking/deviations/13-07-view-events.md","tracking/deviations/13-08-zoom-inertia.md","tracking/deviations/13-10-a-lost-end.md","tracking/deviations/13-10-a-taken-pointer.md","tracking/deviations/13-11-far-aligned-regular-snap-points.md","tracking/deviations/13-11-flip-view-sets-its-offset-again.md","tracking/deviations/13-11-last-movement-without-inertia.md","tracking/events-not-raised.txt","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_FlipView.StackPanelItemsPanel_13944.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/EffectiveViewportScrollViewerTests.mux.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.Manipulations.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Input/Given_ScrollVelocityTracker.cs.json"]
covered_digest: "v4:sha256:372c212454474c549473acb785da5fdb80a9332f237e8fc3f4d40715b0ccc38d"
behavior_unverified: 1
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 58/62
  gaps_closed:
    - "An element whose ManipulationMode has no System bit keeps its fingers from every scroll area above it, the movement of the release included (truth 32, plan 13-11)"
  gaps_remaining: []
  regressions: []
decision_coverage:
  honored: 14
  total: 14
  not_honored: []
behavior_unverified_items:
  - truth: "Two fingers with two ids reach the core on Windows and in the browser, and a pinch through the browser's packets zooms"
    test: "cargo test -p uno-host-win32 --test pointer_injection -- --nocapture, in a session with a connected desktop"
    expected: "No line SKIPPED. Two contacts give two ids, each with down, moves and up, and only the first one is primary"
    why_human: "Windows refuses injected input in a disconnected session. The test then prints SKIPPED and still counts as passed, so a green run shows nothing. The browser half is proven"
human_verification:
  - test: "Check 2, menu. Hold 'Hold me (plain page)' for about a second, lift, tap an item. The same on 'Hold me (inside a ScrollViewer)' for about two seconds"
    expected: "The menu opens during the hold and stays open. The item runs: the text at the top changes"
    why_human: "Criterion 5. The tests inject the finger themselves"
  - test: "List: drag it slowly, then flick it"
    expected: "The row stays under the finger, apart from the first 10 px. After the flick it glides and stops"
    why_human: "Criterion 5: how it feels, and what a real screen sends"
  - test: "List on Windows, with the mouse: click an arrow and the track of the scroll bar"
    expected: "The arrow moves the list by 16 px, which is less than half of a row; the track moves it by one page"
    why_human: "Criterion 5"
  - test: "Pages: five slow swipes over more than half of the page, five fast ones, and back"
    expected: "Always one page for one swipe"
    why_human: "Criterion 5"
  - test: "Button: press, slide off to the side, let go. Then press, slide off and back on, let go"
    expected: "Beside it the button looks at rest at once and the count stays. Back on it, it looks pressed again and counts one"
    why_human: "Criterion 5"
  - test: "Zoom: spread two fingers on a number, lift one, move the other. Spread fast and lift both at once. Tap a button in the zoomed picture"
    expected: "The number stays between the fingers, the last finger goes on moving the picture, a fast pinch goes on a little and slows down, and the text at the top names the button"
    why_human: "Criterion 5. Only a person can say whether the glide creeps near a limit"
  - test: "Windows touch screen: tap the button five times, then drag the thumb of a Slider to both ends"
    expected: "Each tap counts one. The thumb follows the finger until it lifts"
    why_human: "T-13-33 and WR-03: nobody has seen in which order Windows sends the message about our own capture. In the wrong order it cancels a finger that is still down"
  - test: "Points 1 to 5 above (13-10-PLAN.md, Task 3)"
    expected: "An answer of the owner for each point, with device and commit"
    why_human: "How it feels under a finger, and whether real hardware sends what the tests inject, needs a person"
  - test: "Decide: when a flicked list comes to its end, the page around it does not take over the rest of the glide"
    expected: "Keep it, as Uno's upstream test asks, or let the glide go on outside"
    why_human: "The plan first said the opposite and was corrected after the build. 13-03-SUMMARY.md says that the owner may want to decide"
  - test: "Confirm: plan 13-07 changed two source files outside its list without the stop that it demands"
    expected: "Agreed, or the change that should be taken back"
    why_human: "13-07-SUMMARY.md, deviation 2, asks the owner for it"
  - test: "Read the findings on the 27 rules 'must not' of plans 01 to 10, on the two of plan 11, and on WR-01, WR-02 and WR-03 of the review"
    expected: "Agreed, or the point that is wrong. The list of the owner names the 27; the two of plan 11 stand only in this report"
    why_human: "The plans marked these rules as flagged, and the review marked its fixes as 'requires human verification'. A finding of an agent is no approval"
  - test: "Look at the step 'Catalog touch page' in the CI run of the pull request, on each system"
    expected: "Green"
    why_human: "CI has never run on this branch, so truth 58 cannot be settled before. It needs no device and no decision of the owner"
---

# Phase 13: Touch and Scrolling Verification Report

**Phase Goal:** A finger scrolls every list by the right distance, a click can be taken back, and two fingers zoom.
**Verified:** 2027-01-01T11:03:08Z, HEAD `23f705ef` (code of `e46f5213`; after it only documents and records differ); compared with `origin/main` (`518a43cb`, with phase 14)
**Status:** human_needed
**Re-verification:** Yes, after plan 13-11 closed the gap. The first report, of 08:32Z on the same day, said `gaps_found`, 58/62

**In short:** the code does what criteria 1 to 4 ask for, and each has a test that sends real input events and reads where the content stands. The one gap of the first report is closed, see
"The Gap, and How It Was Closed". Nothing is open that the code could settle. **What is left:** criterion 5 and three decisions are for the owner, CI has never run on this branch, and two fingers
through the Windows host have not been seen by any test.

The verifier built nothing and ran no test. Each "✓" says that the code and its test were read and fit together. That the tests are green comes from the runs of the orchestrator and of plan 13-11;
the verifier read their logs, see "Behavioral Spot-Checks". In this round the changes of 13-11 were read in full. Of the other truths only 20 uses code that it changes, the way of the rest to an outer
ScrollViewer; that was read again, and its tests passed in both runs. The code of the rest is as it was.

## The Gap, and How It Was Closed

**What it was (truth 32, first report):** an element without the System bit in its ManipulationMode kept the start and the join of a finger to itself, but not the last movement, the one that comes with the
release. When an inner ScrollViewer coasted, `start_coast` gave what it could not use to every ScrollViewer above it, and nobody looked at the mode on the way. An app that said
`ManipulationMode="None"` could see the page around it move by one movement. 13-04-SUMMARY.md named the hole, but no record did, and the test had inertia turned off.

**What changed (`4f93e20e`, 3 files of the program):** one function, `keeps_its_fingers` (`dm` 1224), holds the rule. `handle_down` asks it for the start and the join (1276), and the walk of a release asks it too
(`scroll_viewer_scroll_chaining.rs` 75 to 90). The walk now begins at the presenter of the inner ScrollViewer, so a part of its template counts, and ends at the first element that keeps its fingers.
The mode of an outer ScrollViewer counts only for the areas above it, as for a press.

**What shows it:** `a_release_stops_at_an_element_without_system_mode` (`el/tests/manipulations.rs` 1224): five modes at three places (a template part, the inner ScrollViewer, an element between). The outer one stays
at 0, right after the release and after the glide. In the same test it still gets its 18 px with the default mode. The log of the red run before the change says 18 instead of 0.

**In the same round:** the nine active upstream tests of touch scrolling were ported, three differences got a record, and the list of the owner was corrected. See "Decision Coverage" and "Consistency of the Documents".

## Goal Achievement

### Observable Truths

Truths of the plans that only repeat a criterion are merged into it. Paths: `el` is `crates/uno-element`, `fl` is `crates/uno-theme-fluent`. In `el/src/scrolling`:
`managed` is `scroll_content_presenter_managed.rs`, `sv` is `scroll_viewer.rs`, `snap` is `scroll_viewer_snap_points.rs`. `dm` is `el/src/direct_manipulation.rs`, `ovp` is
`el/src/virtualization/oriented_virtualizing_panel.rs`. Tests in `el/tests`: `vsp` is `virtualizing_stack_panel.rs`, `t-sv` is `scroll_viewer.rs`, `t-zoom` is
`scroll_viewer_snap_zoom.rs`, `t-pinch` is `pinch_zoom.rs`, `t-dm` is `direct_manipulation.rs`. `t-lists` is `fl/tests/lists_fluent.rs`, `t-page` is
`apps/catalog/tests/touch_page.rs`.

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | **Criterion 1.** A long ListBox moves exactly as far as the finger, also when it scrolls by items, and an arrow or the track of a scroll bar moves it by the right distance | ✓ VERIFIED, with remarks | **Finger:** `dm_on_delta` (`managed` 1554) calls `scroll_by_window_pixels`, and one function, `scroll_axis_by_pixels` (592), turns pixels into items (`ovp` 1176, 1216). `a_finger_moves_a_long_list_by_its_own_distance` (`vsp` 817): 1000 items, start, middle and end, read on the screen, within 0.5 px. **Arrow and track:** the bar's Scroll event (`sv` 655) goes to `on_scroll_bar_scrolled` (1180) and for a list to `scroll_in_direction` (1201). `vsp` 1840 (16 px) and 1859 (one page) raise that event themselves. **The only real click is in `t-page` 77**, `the_mouse_clicks_the_scroll_bar`. **Remarks:** the first 10 px of a drag are not made up for, as in Uno. With `IsScrollInertiaEnabled` false the movement that comes with the release is lost, as in Uno; the record is `13-11-last-movement-without-inertia.md` |
| 2 | **Criterion 2.** One swipe moves a FlipView by one page | ✓ VERIFIED | `next_regular_snap_point` (`snap` 314, used at 409) goes to the next page from where the finger lifts. `one_swipe_flips_one_page` (`t-lists` 686): slow and fast, short and past half, with the StackPanel of the real style and with a VirtualizingStackPanel; it reads the index, the offset, the left edge of the page and the number of SelectionChanged. Three pages follow, so a swipe that goes too far is seen. Ten swipes in `t-page` 77 |
| 3 | **Criterion 3.** A Button does not click when the finger or the mouse is let go outside it | ✓ VERIFIED | `on_pointer_moved` (`el/src/button.rs` 564, registered at 231) sets `IsPressed` from the place of the pointer; the release reads `IsPressed`. `let_go_outside_does_not_click`, `_by_finger`, `_by_pen` (`el/tests/button.rs` 528 to 538), and in headless Chrome `capture.outside_release_does_not_click`. **Remark:** a release outside without any move before it still clicks, as in WinUI |
| 4 | **Criterion 4.** Two fingers zoom a ScrollViewer around the point between them, and the ported upstream tests for scrolling and zoom pass | ✓ VERIFIED | `pinch` (`managed` 629) zooms first, around the centre, and then pans. `the_point_between_the_fingers_stays` (`t-pinch` 713): in the corner, 200 px from it, scaled, right to left, and inside another zoomed one; within 0.1 px, and it compares the picture with the offsets. `a_slow_pinch_does_not_drift` 755. **Upstream:** `Given_ScrollViewer` 67, `_Zoom` 15, `_ScrollChaining` 13, `_Anchoring` 21, `EffectiveViewportScrollViewerTests` 5 are ported, and 4 files of the tracker changed in the phase. Since 13-11 also the nine active tests of touch scrolling in `Given_InputManager`, truth 64 |
| 5 | **Criterion 5.** A person does check 2 and tries points 1 to 4 on a Windows touch screen or a phone; only their words are in the table (also the first and the last truth of 10) | ? NEEDS HUMAN | Task 3 of plan 13-10 has not run. `13-OWNER-CHECKS.md` names `e46f5213`; all nine rows and the three decisions say TO FILL |
| 6 | The same holds for a horizontal panel, items of different height, and `IsVirtualizing` false (01) | ✓ VERIFIED | `vsp` 1142, 997, 1199. **Remark:** the panel virtualises in the last case too, as in WinUI, so the branch for "false" is never reached (13-01-SUMMARY.md) |
| 7 | At both ends the rest reaches an outer ScrollViewer as pixels, neither lost nor twice (01) | ✓ VERIFIED | `limit_pixel_delta` (`ovp` 1176) says how much there is room for. `the_rest_at_an_edge_moves_the_outer_area` (`vsp` 1034): 12 and 18 of 30 px |
| 8 | Pixel content moves as before; the tests of `scroll_viewer.rs` pass unchanged (01) | ✓ VERIFIED, with a remark | In the diff of that file only imports are gone. **Remark:** later plans changed how the events and snaps end, on purpose, see truths 46 to 50 |
| 9 | A number that is not finite moves nothing, a huge one ends at the edge (01) | ✓ VERIFIED | `managed` 593, guards in `ovp`; `vsp` 1221, unit tests in `ovp` |
| 10 | Movements before one layout add up, and the release keeps them (01) | ✓ VERIFIED | `requested_offsets` (`ovp` 554); `vsp` 888, 1007 |
| 11 | With mixed heights the finger reaches the true end before anything goes outside (01) | ✓ VERIFIED | `the_finger_reaches_the_true_end_of_mixed_items` (`vsp` 1049), a last item of 300 px; also 1076 |
| 12 | While the finger moves a list, every ViewChanged says intermediate (01) | ✓ VERIFIED | `vsp` 1251 |
| 13 | Held outside, a button is not pressed and looks at rest; back over it, a release clicks (02) | ✓ VERIFIED | `el/tests/button.rs` 543, three devices, with the visual state |
| 14 | ToggleButton, CheckBox, RadioButton, HyperlinkButton, AppBarButton and AppBarToggleButton do the same without own code (02) | ✓ VERIFIED | All six are made by `create_with_handlers`. `el/tests/buttons.rs` 1488: each by mouse, finger and pen |
| 15 | RepeatButton keeps WinUI's own rule (02) | ✓ VERIFIED | It has a list of handlers of its own (`el/src/scrolling/repeat_button.rs` 113 to 127), without the new one. `el/tests/scroll_primitives.rs` 347: it stays pressed outside and repeats again when the pointer comes back |
| 16 | ClickMode Press and Hover, and a held Space or Enter, work as before (02) | ✓ VERIFIED | `click_mode_press_...`, `click_mode_hover_...`, `a_held_key_keeps_the_button_pressed_when_the_pointer_leaves` in `el/tests/button.rs` |
| 17 | Items of ListBox, ListView, ComboBox and MenuFlyout are not chosen when let go outside (02) | ✓ VERIFIED | `el/tests/buttons.rs` 1603, 1608, 1618, 1638 |
| 18 | After a flick a long ListBox runs as many pixels as pixel content, and ends in its range (03) | ✓ VERIFIED | `on_fling_frame` (`managed` 1250) moves by steps in pixels. `vsp` 1386: within 1 px of pixel content, fast and slow; 1402 across; 1425 at the end |
| 19 | Thumb, wheel and keyboard give the same offsets as before (03) | ✓ VERIFIED | `vsp` 1925; the older tests for wheel and keys have no changed number |
| 20 | What an inner list cannot use up to the release reaches the outer one once; the glide stays with the list (03, corrected) | ✓ VERIFIED, with a question | `start_coast` 1695; `vsp` 1645; `when_touch_scroll_down_with_inertia_then_do_not_chain_inertia` (`el/tests/scroll_viewer_anchoring.rs` 267). The plan said the opposite first, human item 9. Into an outer one that is itself scaled, this one movement has the wrong length (`deferred-items.md`) |
| 21 | MandatorySingle ends at the next whole item, the optional kinds run their full way (03) | ✓ VERIFIED | `next_item` in `managed`; `vsp` 1535, 1552, 1564 |
| 22 | A press, wheel, key, arrow or programmatic scroll ends the flick at once (03) | ✓ VERIFIED | `vsp` 1689, 1717, 1753, 1767, 1941; `stop_a_flick` 1662 also checks that no frame comes after it |
| 23 | Two fingers over the same scroll area are one manipulation (04) | ✓ VERIFIED | `join` (`dm` 1192), `MAX_CONTACTS` 528; `two_fingers_are_one_manipulation` (`t-dm` 767) |
| 24 | Fingers on two lists of a page move each their own; a finger on a Slider or Thumb keeps it (04) | ✓ VERIFIED | `t-dm` 1582, 1686 |
| 25 | Two taps that overlap click both buttons (04) | ✓ VERIFIED | `t-dm` 1370 |
| 26 | A finger that comes or goes in a pan makes no jump (04) | ✓ VERIFIED | `restart` (`dm` 722); `t-dm` 1014, after 200 px |
| 27 | When one lifts, the pan goes on with the other, without a completion or a fling (04) | ✓ VERIFIED | `t-dm` 1047: either finger, by release and by cancel |
| 28 | No finger of a manipulation clicks (04) | ✓ VERIFIED | `steal_pointer` (`dm` 1063); `t-dm` 1472, `t-pinch` 1194 |
| 29 | A third finger changes nothing and clicks nothing (04) | ✓ VERIFIED | `t-dm` 1116 |
| 30 | After all fingers have left no id stays, and the next press works (04) | ✓ VERIFIED | `t-dm` 1153: six orders, release and cancel, before and after the start. Since the fixes also for a finger whose release got lost: `end_lost_contacts` (`el/src/input_manager.rs` 338), `t-dm` 1270 |
| 31 | Two fingers on one point give scale 1 (04) | ✓ VERIFIED | `SMALLEST_DISTANCE` in `uno-input/src/manipulation.rs`; `uno-input/tests/manipulation.rs` 2045 |
| 32 | An element whose ManipulationMode has no System bit keeps its fingers from every scroll area above it, as in WinUI, the movement of the release included (04, 11) | ✓ VERIFIED, **was the gap** | One rule, `keeps_its_fingers` (`dm` 1224). Start and join: `dm` 1276, `an_element_without_system_mode_keeps_its_finger` (`el/tests/manipulations.rs` 1121, eight modes). Release: `chain_release` (`scroll_viewer_scroll_chaining.rs` 110), `a_release_stops_at_an_element_without_system_mode` (1224), red before. The public `chain_scroll_from_descendant` (97) does not ask the rule, as in Uno, and 1241 holds that |
| 33 | The swipe works with the default style, loaded and compiled, and with a VirtualizingStackPanel (05) | ✓ VERIFIED | `FLIP_PANELS` in `t-lists`; the suite also runs with the feature `compiled` |
| 34 | A swipe back does the same; at the first and last page nothing moves on (05) | ✓ VERIFIED | `t-lists` 691, `a_swipe_beyond_the_first_or_the_last_page_turns_none` |
| 35 | The default style of FlipView keeps the StackPanel (05) | ✓ VERIFIED | `t-lists` 795; no file of the style or of FlipView is in the diff |
| 36 | A snap interval that is tiny, zero or not finite ends without a loop (05) | ✓ VERIFIED | One calculation in place of the loop (`snap` 301); `t-zoom` 986, unit tests `snap` 650, 662 |
| 37 | The text of CO-155 says what the fault was (05) | ✓ VERIFIED | `v1.0-CARRYOVER.md` 356 |
| 38 | When the fingers also move together, the content follows (06) | ✓ VERIFIED | The cases with a pan in `check_pinch`, `t-pinch` 713 |
| 39 | A tap in zoomed content hits what is seen, and `TransformToVisual` gives its place (06) | ✓ VERIFIED | `element_local_matrix` (`el/src/ui_element.rs` 1541) has the zoom, and the hit test uses it. `el/tests/hit_test.rs` 1277, `transforms.rs` 2151 |
| 40 | Zoomed content can be seen to its last pixel, by finger, `ChangeView` and scroll bar (06) | ✓ VERIFIED | `t-pinch` 227, 522 |
| 41 | Content smaller than the view can be pinched (06) | ✓ VERIFIED | `t-pinch` 903 |
| 42 | An outer ScrollViewer never moves by a shift that only came from the zoom (06) | ✓ VERIFIED | `t-pinch` 962, also beyond the largest zoom |
| 43 | A finger that is lifted after a pinch does not throw the content (06) | ✓ VERIFIED | `t-pinch` 1162, 1170 |
| 44 | One finger on a list in zoomed content moves the row by its own way on the screen (06) | ✓ VERIFIED | `t-pinch` 1056 |
| 45 | A list by items is laid out, scrolled, drawn and hit without a zoom, also when a factor is set (06) | ✓ VERIFIED | `drawn_zoom` (`ovp` 631); `t-pinch` 345, 370, 418, 1025 |
| 46 | Started, then ViewChanging and intermediate ViewChanged for each movement, one final ViewChanged, Completed (07) | ✓ VERIFIED | `updated_view` (`managed` 853) is the only way out. `a_pan_and_its_coast_are_one_gesture` (`t-sv` 2078) |
| 47 | No final ViewChanged in the middle of a pinch (07) | ✓ VERIFIED | `t-zoom` 1024 |
| 48 | ViewChanging names the next view and, in a glide, its end (07) | ✓ VERIFIED | `take` in `el/tests/support/view_events.rs` compares each pair of events; `t-sv` 2078, `a_coast_names_the_edge_where_it_stops`. For a list the end is not known, as in WinUI |
| 49 | Each Started has exactly one Completed (07) | ✓ VERIFIED | `every_end_of_a_gesture_comes_once` (`t-sv` 2145): 16 ways to end one |
| 50 | A snap that glides, and a release before the layout, add no second final event (07) | ✓ VERIFIED | `t-zoom` 1082, `t-sv` 1922 |
| 51 | A FlipView changes its page once for a swipe (07) | ✓ VERIFIED | `t-lists` 763 |
| 52 | With a mandatory type a zoom ends on the nearest zoom snap point inside the limits (08) | ✓ VERIFIED | `snap` 545, 561; `t-zoom` 1282 |
| 53 | A fast pinch goes on around the last centre (08) | ✓ VERIFIED | `start_zoom_inertia` (`managed` 1345); `t-zoom` 1456 checks the point in each frame, the first speed and that it slows down |
| 54 | With `IsZoomInertiaEnabled` false, or after a slow end, the zoom stands (08) | ✓ VERIFIED | `t-zoom` 1554 |
| 55 | One page has everything that the criteria name (09) | ✓ VERIFIED | `apps/catalog/touch/Touch.xaml`: two menus, list, pages, button, zoom |
| 56 | The normal build has no page Touch (09) | ✓ VERIFIED | `cfg(feature = "touch-page")` at each place in `apps/catalog/src/pages.rs` and for the first page in `browser.rs` 27; `the_normal_build_has_no_touch_page` (`t-page` 17) runs in the normal test run |
| 57 | Every check of the owner has run headless with injected fingers (09) | ✓ VERIFIED, with remarks | `every_check_of_the_owner_works_headless` (`t-page` 77), in two sizes of window. **Remark:** it needs `--features touch-page`, so **`cargo test --workspace` does not run it.** Not in it: a fast pinch that glides, and point 6 of the list (the Slider by touch) |
| 58 | CI builds and tests the page on each push (09) | ? UNCERTAIN | The step "Catalog touch page" is in `.github/workflows/ci.yml` 140. CI runs on a push to `main` and for a pull request, not on each push, and **never ran for this branch**. The pull request settles it, human item 12 |
| 59 | The normal browser package has no page Touch (10) | ✓ VERIFIED, with a remark | `tools/wasm/build.ps1` adds the feature in the mode Touch only. That the name is not in the built file was looked up by hand, in 13-10 and again in 13-11; no check in the script repeats it |
| 60 | A phone can open the page; only files of the package are given out, without paths of this PC (10) | ✓ VERIFIED, as far as the PC | `tools/wasm/serve-lan.mjs`: the list of the manifest, `overwrite`, and `refuseUserName`, which stops the server. Its 103 checks are by 13-10-SUMMARY.md and run only by hand. No phone has opened it yet, truth 5 |
| 61 | The server takes only loopback and private addresses and ends after 30 minutes (10) | ✓ VERIFIED | `isAllowed` is asked before the server listens, and for each connection; no option goes around it |
| 62 | Two fingers with two ids reach the core on Windows and in the browser, and a pinch through the browser's packets zooms (10) | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | **Browser, proven:** `two_touch_packets_zoom_a_scroll_viewer` (`uno-host-wasm/tests/input.rs` 248), and two touches in headless Chrome (`two_fingers.both_captured`). **Windows, not shown:** the injection prints SKIPPED and returns before its asserts (`uno-host-win32/tests/pointer_injection.rs` 479 to 494), and the run calls that "ok" |

| 63 | With the default ManipulationMode an outer ScrollViewer still gets what an inner one that coasts cannot use of the release (11) | ✓ VERIFIED | The second half of `a_release_stops_at_...` (1224): 18 px for the default mode, for System, and for System with another bit. For a list: `vsp` 1645 |
| 64 | The nine active upstream tests `When_DirectManipulation...` run in the port, and each changed expectation has a record (11) | ✓ VERIFIED | `el/tests/input_rows.rs` 956 to 1118, compared with the upstream file: the same drags and the same numbers. None needed a change of the program. Only two of the seven cases of `Disabled` expect something else, `TranslateX` and `TranslateRailsX`: upstream the page scrolls, here it does not, as in WinUI. Record 07-13, `update-13-04`. All nine stand as `ok` in the log on `e46f5213` |
| 65 | Every known difference of this phase from WinUI or Uno has a file in `tracking/deviations/` (D-92) (11) | ✓ VERIFIED | Three new records, each read against the upstream lines that it names. See "Decision Coverage" |
| 66 | The list of the owner names the right distance for an arrow, and the open decisions (11) | ✓ VERIFIED | `13-OWNER-CHECKS.md`: 16 pixels, twice; three decisions with a recommendation and an empty answer |

**Score:** 63/66 truths verified (1 present, behavior-unverified). The others: 5 is for the owner, 58 is uncertain until the pull request has run, 62 is the one not shown. Truths 63 to 66 are new, from plan 13-11;
of the 62 of the first report 59 are verified now.

### Advisory (New Scope, Unevidenced)

None.

### Changes against the Plans

| Change | Judgment |
|---|---|
| The glide of a list does not go on in the page around it (03) | **Fits** Uno's upstream test. The plan said the opposite, so the owner decides, human item 9 |
| `ChangeView` on zoomed content sees another range of snap points (05) | **Fits,** as in WinUI. It touches a rule of the plan, see "Prohibitions" |
| The view of a ScrollViewer clips the hit test, also at zoom 1 (06) | **Fits:** before, content outside the view took the tap of what stands beside it. Record 13-06, point 7. It is against the words of a rule, see "Prohibitions" |
| A pinch inside the slot of its content, not of the view (06) | **Fits,** the point would not stay otherwise. Record 13-06, point 6 |
| The flag of the gesture goes off before the final ViewChanged (07) | **Fits:** WinUI has this order |
| Two source files outside the list, changed without a stop (07) | The reason is good: without them an outer ScrollViewer moves without a Started. Human item 10 |
| Inside a ScrollViewer the menu comes after 1.3 s (09) | **Fits:** WinUI waits 500 ms more there. The plan was corrected |
| Four corrections of the review, three notes, the grey row and the lost finger, after the plans | **Fit.** Each has a test, and the reports show the red run. `13-10-a-lost-end.md` and `13-10-a-taken-pointer.md` are the records |

### Required Artifacts

`verify.artifacts` passed for all eleven plans: 24 of 24 are there and have content. Each was read and is in use.

| Artifact | Status | Details |
|---|---|---|
| `managed`, `ovp` | ✓ VERIFIED | One path by pixels, fling, zoom, end of a gesture |
| `sv`, `snap`, `scroll_viewer_scroll_chaining.rs` | ✓ VERIFIED | Events, scroll bar, snap points, chaining, and since 13-11 the rule for a release |
| `dm`, `direct_manipulation_collection.rs`, `uno-input/src/manipulation.rs` | ✓ VERIFIED | Up to two fingers, one recogniser |
| `el/src/button.rs` | ✓ VERIFIED | `on_pointer_moved` |
| `el/src/scroll_content_presenter.rs`, `ui_element.rs`, `hit_test.rs` | ✓ VERIFIED | The zoom in picture, matrix and hit test |
| `Touch.xaml`, `touch_page.rs`, `serve-lan.mjs`, `build.ps1` | ✓ VERIFIED | The page and its way to a phone |
| `13-OWNER-CHECKS.md` | ✓ VERIFIED, empty as it should be | Corrected by 13-11 |
| `el/tests/input_rows.rs`, `13-VALIDATION.md` | ✓ VERIFIED | The nine upstream tests; the state of each check, one row pending for the owner |

### Key Link Verification

`verify.key-links`: 15 of 15. Read by hand, because the tool only searches for a pattern:

| From | To | Via | Status |
|---|---|---|---|
| `managed` 1461 | `dm` | `register_direct_manipulation_handler` | ✓ WIRED |
| `managed` 1605, 1274, 1689 | `managed` 592 | finger, fling and release, all through `scroll_axis_by_pixels` | ✓ WIRED |
| `managed` 596 | `ovp` 1176 | `limit_pixel_delta` | ✓ WIRED |
| `sv` 655, 1201 | `sv` 1411 | the Scroll event of the bar, `scroll_in_direction` | ✓ WIRED |
| `managed` 1695 | `scroll_viewer_scroll_chaining.rs` 110 | the rest of the release, `chain_release` | ✓ WIRED |
| `scroll_viewer_scroll_chaining.rs` 77, `dm` 1276 | `dm` 1224 | `keeps_its_fingers`, the same rule for release, start and join | ✓ WIRED |
| `dm` 1214, 1380 | `pointer_capture.rs` 233 | `steal_pointer`, `end_taken_pointer` | ✓ WIRED |
| `ui_element.rs` 1545, `ovp` 633, `hit_test.rs` 234 | `scroll_content_presenter.rs` 106, 118 | `drawn_zoom`, `view_clip` | ✓ WIRED |
| `managed` 733, 894 and `updated_view` | `sv` 1513, 1570, 1576 | the four events | ✓ WIRED |
| `managed` 1338, 1373 | `snap` 545 | the end of a zoom | ✓ WIRED |
| `pages.rs` | `Touch.xaml` | `include_str`, only with the feature | ✓ WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|---|---|---|---|
| Place of a row | Offset in items | Position of the contact, recogniser, sizes of the real items, measure of the panel | ✓ FLOWING |
| Zoomed picture | Scale of the visual, offsets | Distance and centre of two contacts | ✓ FLOWING |
| `FinalView` of ViewChanging | End of the glide | The simulation that also moves the content, or the snap point | ✓ FLOWING; for a list it is the next view, as in WinUI |

### Behavioral Spot-Checks

No test was run for this report. The verifier read the logs of both runs and counted the results in them. Where no log was found, the source says so.

| Behavior | On `6271a6dd`, by the orchestrator | On the code of 13-11, by its executor | Status |
|---|---|---|---|
| Whole workspace | 6467 passed, 0 failed, 1 ignored, 1 left out | `e46f5213`: 6480 passed, 0 failed, 1 ignored, 1 left out. The 13 more are the new tests | ✓ PASS |
| The one left out: the injection test on Windows, alone | Not in the log | 1 "passed", **but it printed SKIPPED** (access denied) | ? SKIP, truth 62 |
| Clippy, for Windows and Linux | Clean | Clean | ✓ PASS |
| `port-status`, `stub-gate`, `core-purity`, `skia-gate` | Exit 0 (orchestrator) | `e46f5213`: exit 0 (log). `port-status` counts 34 ported tests in `input_rows.rs`, all passing. It was red once, for names and asserts of five new tests; `e46f5213` corrects that | ✓ PASS |
| `image-diff --all` | 83 pictures, 0 failed, 1 not rendered | The same | ✓ PASS |
| `uno-theme-fluent` and `catalog` with `compiled` | 552 and 112 passed | The same, before `e46f5213` | ✓ PASS |
| `cargo xtask size` | 7,011,840 bytes; the limit is 7,119,974 | The same, before `e46f5213` | ✓ PASS |
| `touch_page` with its feature. **It is not part of the workspace run** | 3 passed (orchestrator, no log found) | 3 passed | ✓ PASS |
| Adapter of the browser | `ADAPTER_SMOKE_OK groups=5` (orchestrator, no log found) | The same | ✓ PASS |
| `input-fonts` in the browser | `routing` 215, `editing` 69, `page` 50 checks | The same | ✓ PASS |

Two suites ran before `e46f5213`. That commit changes one test file only, and no file of the program has changed since `4f93e20e`; both read from the diff for this report.

| Also checked | Result | Status |
|---|---|---|
| Code at HEAD is that of `e46f5213` | `git diff --stat` without `.planning`, `tracking` and `.github` prints nothing | ✓ PASS |
| CI | Has not run on this branch: nothing of the phase was tested on macOS, and for Linux there is only clippy. The remote has no branch of this phase and `gh run list` is empty | ? SKIP, for the pull request |

### Probe Execution

Not applicable: no plan names a probe script.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|---|---|---|---|
| LAYT-05 any list by finger, arrow and track; FlipView one page (CO-15, CO-155) | 01, 03, 05, 09, 10, 11 | ✓ Covered by code and tests; ? a real finger needs the owner | Truths 1, 2, 6 to 12, 18 to 22, 33 to 37 |
| CTRL-01 the scroll primitives share one path by pixels, with the upstream tests ported (CO-15) | 01, 03, 07, 09, 10, 11 | ✓ Covered by code and tests | Truths 1, 7, 18, 46 to 50, 64 |
| TREE-13 no click outside (CO-62) | 02, 09, 10 | ✓ Covered by code and tests; ? a real finger needs the owner | Truths 3, 13 to 17 |
| TREE-14 zoom with two fingers (CO-110) | 04, 06, 07, 08, 09, 10, 11 | ✓ Covered by code and tests; ? real fingers need the owner | Truths 4, 23 to 32, 38 to 45, 52 to 54, 62 to 64 |

No other requirement is given to this phase. `REQUIREMENTS.md` says "Pending" for all four.

### Prohibitions

Plans 01 to 10 have 27 rules, all flagged, without a test that the plan names. 25 are kept. Two are touched on purpose, in bold. Plan 11 has three more: one with a test, two flagged; all three are kept.
**These findings are not an approval.** They wait for the owner, human item 11.

| Plan | Must not | Finding |
|---|---|---|
| 01 | Read the used way back from an offset in items | Kept: `limit_pixel_delta` gives it (`managed` 596) |
| 01 | Ask "is this an item panel" in each caller | Kept for a movement, one place (595). **Remark:** snapping, the scroll bar and the zoom ask it too, for other reasons |
| 01 | Use `ChangeView` for a finger | Kept: `managed` has no call of it |
| 02 | Give the handler to RepeatButton | Kept, truth 15 |
| 02 | Mark PointerMoved as handled | Kept: `a_move_of_a_held_pointer_reaches_the_app_unhandled` (`el/tests/button.rs` 667) |
| 02 | Test the place at the release instead | Kept: `on_pointer_released` reads `IsPressed` |
| 03 | Send arrow and track of pixel content through `scroll_in_direction` | Kept: only with an `IScrollInfo` provider (`sv` 1180) |
| 03 | Round a step of the fling | Kept (`managed` 1250) |
| 04 | Compute scale or centre outside the recogniser | Kept for the fingers. **Remark:** the glide of a zoom computes its factor itself, from the distance that the recogniser gives |
| 04 | Ask a handler again for a finger that joins | Kept: `join` calls no handler |
| 04 | Join a pen or a mouse to a finger | Kept: only touch (`handle_down`); `t-dm` 1317 |
| 05 | Change the style or the panel of FlipView | Kept: not in the diff |
| 05 | Limit the pages in FlipView | Kept: not in the diff |
| **05** | **Change what `ChangeView` does with snap points** | **Touched.** At zoom 1 nothing changes. With a zoom the range is another one, as in WinUI. The single rule, which the sentence is about, is not reached. 13-05-SUMMARY.md says so |
| 06 | Put the zoom into `element_transform_matrix` | Kept: it is in `element_local_matrix` |
| **06** | **Change anything at zoom 1: no picture, no layout, no hit** | **Touched: the view now clips the hit test.** WinUI and Uno clip there too. Record 13-06, point 7 |
| 06 | Give a shift of the zoom to the next handler | Kept, truth 42 |
| 06 | Store a zoom that is not finite | Kept: `managed` 481, unit test 1832 |
| 07 | Raise ViewChanging twice for one `set` | None found: `updated_view` raises it at most once, and the tests read the exact order |
| 07 | Build a limit for handlers that scroll again | Kept. It is the open part of T-13-21 |
| 08 | Leave a frame callback after an unload | Kept: `on_unloaded` (1782); `t-zoom` 1672 asks for it |
| 08 | Raise events in a second place | Kept: `updated_view` |
| 09 | Put `Touch.xaml` into `pages/` | Kept |
| 10 | Change the modes Release and Diagnostic | Kept: the diff only adds |
| 10 | Listen elsewhere, or give out the manifest or other files | Kept, truths 60 and 61 |
| 10 | Write an address, a name of a PC or a person | None found in the added lines. The addresses in the checks of the server are examples |
| 10 | Fill the table for the owner | Kept |
| 11 | Change what the public `chain_scroll_from_descendant` does | Kept, **with a test:** it walks as before, without the rule (`scroll_viewer_scroll_chaining.rs` 104); `el/tests/manipulations.rs` 1241, and the older tests in `scroll_viewer_anchoring.rs` are not in the diff |
| 11 | Bend the expectation of an upstream test to get green | Kept. Two cases of `Disabled` expect something else, see truth 64. That was decided in 13-04, before the test was ported, and is recorded |
| 11 | Mark a decision of the owner as answered, or fill the table | Kept: nine rows and three decisions say TO FILL |

### Decision Coverage

All 14 decisions of 13-CONTEXT.md are carried out. D-01 to D-04 and D-06 to D-09 are in the truths above, D-05 is prepared. D-90 and D-91: no golden, limit, policy, budget and no
`Cargo.lock` in the list of changed files. D-93: nothing is recorded as done by a person. D-94: the summaries show the red runs; the verifier did not repeat them.

**D-92, a record for each difference, was kept only in part in the first report and is kept now.** Two things were missing.

**1. Upstream tests that fit.** `Given_InputManager.cs` has 12 tests `When_DirectManipulation...`. They stood as `n/a:no-system-direct-manipulation-in-this-port`, which had not been true since plan 07-13.
Nine are `ported` now, truth 64. Three are switched off upstream as flaky (`Then_AllTreeSetOverAndPressedFalse`, `MultipleWithInertia`, `MultipleWithMultipleInertia`) and stay `n/a`, with that reason. It was compared with
the `[Ignore]` lines upstream. The record 05-10 says the same now.

**2. Differences without a record:**

| Difference | Now |
|---|---|
| The release went past an element without the System bit | Ended by the repair, truth 32. 07-13 says so |
| A release without a coast loses its last movement | `13-11-last-movement-without-inertia.md`. Wider than the first report said: it also happens when the finger lifts too slowly to coast. Uno loses it too; what WinUI does cannot be read. Test `t-sv` 3212 |
| Regular snap points with the alignment Far count from the start | `13-11-far-aligned-regular-snap-points.md`. WinUI counts from the end, Uno does not. Test `t-zoom` 961: 200, where WinUI gives 150 |
| FlipView sets its offset again after a final view | `13-11-flip-view-sets-its-offset-again.md`. **The first report was not exact:** WinUI sets it too, out of `OnSelectedIndexChanged` (`FlipView_Partial.cpp` 1719), when the index changes. The difference is only a final view with the same index. No test shows it, and the record says that |

### Put Off to a Later Phase

These are decisions, no gaps. The list of the later phase was read.

| Item | Where |
|---|---|
| Endless nesting of handlers of ViewChanging (T-13-21) | Phase 28, whose criterion 1 is about handlers that call each other without end. **It does not name ViewChanging**; a word in `ROADMAP.md` would keep it |
| Pressed and PointerOver of the items of ListView and GridView | Phase 25 |

`deferred-items.md` has more open rows, older or rare. The one to look at first: **a list whose ScrollViewer gets a new template after it was loaded does not scroll at all.** It is older
than the phase and its cause is not known.

### Test Quality Audit

| Test File | Linked Req | Skipped | Circular | Assertion Level | Verdict |
|---|---|---|---|---|---|
| `vsp`, new tests | LAYT-05, CTRL-01 | 0 | No: the place on the screen is read | Value | Good |
| `t-sv`, `t-zoom`, `view_events.rs` | CTRL-01, TREE-14 | 0 | No | Value and exact order of events | Good |
| `t-pinch` | TREE-14 | 0 | No: offsets and picture are compared | Value, 0.1 px | Good |
| `t-dm`, `manipulations.rs` | TREE-14 | 0 | No | Value, many orders | Good |
| `input_rows.rs`, the nine upstream tests | TREE-14, LAYT-05 | 0 | No: the numbers are those of upstream | Value, and the exact events | Good |
| `button.rs`, `buttons.rs` | TREE-13 | 0 | No | Behavioral, three devices | Good |
| `t-lists` | LAYT-05 | 0 | No, real style | Value | Good |
| `t-page` | all | 0, but not in the workspace run | No | Value, real input in the shell | Good |
| `pointer_injection.rs` | TREE-14 | **1, and it counts as passed** | No | None here | Shows nothing in this session |

Tests that prove less than their name says:

- `an_element_without_system_mode_keeps_its_finger`: not with inertia. `a_release_stops_at_an_element_without_system_mode` does that part since 13-11.
- `a_scroll_bar_arrow_moves_a_long_list_by_sixteen_pixels` and the one for the track raise the event of the bar. The click itself is only in `t-page`.
- `synthetic_touch_and_pen_streams_arrive_as_input_events` is "ok" when Windows refuses the injection.

**Disabled tests on requirements:** 0. **Blocking circular tests:** 0. **Weak assertions:** 0. In the older tests no expected value was changed; only imports, comments and the primary flag of a second finger.

### Consistency of the Documents

| Where | What the first report found | Now |
|---|---|---|
| `13-OWNER-CHECKS.md`, point 2 | An arrow moves the list "by a row". It moves it by 16 px, less than half a row | Corrected |
| `13-OWNER-CHECKS.md`, commit | Named `6271a6dd` | Names `e46f5213`, also in its commands. That only documents come after it is true |
| `05-10-no-system-direct-manipulation.md` | "therefore n/a" | Corrected |
| `13-VALIDATION.md` | `status: draft`, all rows pending | Brought up to date: all rows green, except the one for the owner. Two green rows name what was not done again: the injection test, and the size before the page Touch |
| `13-04-PLAN.md`, truth 10; `13-09-PLAN.md`, truth 4; `13-10-PLAN.md` 209 | "(upstream test)", "on each push", "by a row" | Not changed: they are plans that have been carried out. Right is: the port's own test; a push to `main` and a pull request; 16 px |

Nothing that the owner reads is wrong any more. One small thing: the list of the owner speaks of 27 rules; the two new ones of plan 11 are only in this report.

### Anti-Patterns Found

No `TBD`, `FIXME`, `XXX`, `TODO`, `HACK`, `todo!()` or `#[ignore]` in the added lines of the program, the tests and the tools. No stub. No name, address or folder of a user in the added lines. The same holds for the lines that 13-11 added. The gap and two
warnings of the first report are gone: the release past an element that keeps its finger, the 12 rows with an old reason, and the missing records.

| Where | Finding | Severity | Impact |
|---|---|---|---|
| `uno-host-win32/tests/pointer_injection.rs` | A skip counts as "ok" | ⚠️ Warning | Older than the phase, and it says so in its header. Nobody sees it in the number of passed tests |
| `tools/wasm/serve-lan.mjs --check` | Runs only by hand | ℹ️ Info | A later change of the server has no guard |

### Human Verification Required

Points 1 to 7 are those of `13-OWNER-CHECKS.md`, with its steps. Each answer needs a date, a device and a commit, or "not done".

1. **Menu, check 2.** Hold both fields, lift, tap an item. Expected: it opens during the hold, stays open, and the item runs.
2. **List with a finger.** Drag, then flick. Expected: the row stays under the finger, apart from the first 10 px; the flick glides and stops.
3. **List with the mouse, Windows.** Arrow and track. Expected: **16 px**, and one page.
4. **Pages.** Five slow swipes over more than half, five fast ones. Expected: one page each.
5. **Button.** Slide off to the side and let go; slide off and back. Expected: no count; one count.
6. **Zoom,** slowly and fast. Expected: the number stays between the fingers; the fast one goes on a little.
7. **Button and Slider by touch, Windows only, first of all.** Expected: each tap counts one, and the thumb follows until the finger lifts. **Why human:** if Windows sends the message about our own capture late,
   a finger that is down is cancelled (WR-03, T-13-33). No test can see that.
8. **The record.** An answer for each point in `13-OWNER-CHECKS.md`.
9. **Decision:** the glide of a list ends with the list and does not go on in the page. Keep it, as Uno?
10. **Confirm** the two files that plan 13-07 changed outside its list.
11. **Agree with the findings** on the 27 rules and the two of plan 11, and with WR-01 to WR-03.

12. **CI of the pull request:** the step "Catalog touch page" is green on each system. Not a task for the owner.

Needs a connected desktop, but not the owner's judgment: the injection test of truth 62.

Items 9 to 11 are the three decisions at the end of `13-OWNER-CHECKS.md`.

### Gaps Summary

**No gap is open.** The one of the first report is closed by plan 13-11, and no part that was right before got worse: the older tests pass unchanged, and the pictures and the size are the same.

What is left cannot be settled in the code: the checks and the three decisions of the owner (truth 5, human items 1 to 11), the first run of CI with the pull request (truth 58, item 12), and the injection test in a
Windows session with a connected desktop (truth 62).

---

_Verified: 2027-01-01T11:03:08Z_
_Verifier: Claude (gsd-verifier)_

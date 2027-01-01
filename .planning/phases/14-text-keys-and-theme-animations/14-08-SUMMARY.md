---
phase: 14-text-keys-and-theme-animations
plan: 08
subsystem: animation
tags: [theme-animation, combobox, tabview, toggleswitch, progressbar, visual-states]

requires:
  - phase: 14-06
    provides: "Every Storyboard takes the 16 theme animations, loaded or compiled"
  - phase: 14-10
    provides: "A bound value of a timeline in a template follows the control"
provides:
  - "The list of a ComboBox grows out of its box when it opens"
  - "A tab that is dragged goes to Dragging and back with transitions"
  - "Each Fluent control with a theme animation has a test that follows it frame by frame, loaded and compiled"
  - "A From or To that is set while an animation runs or fills counts from the next tick on, as in WinUI"
affects: [14-09, 28]

actuals:
  tokens: 17511
  tasks: 3
  commits: 8
  plan_head_before: 1eb833b78a0d6650e8cd2951f7ec35a6ffe493fb
  plan_head_after: c8ec48ba

tech-stack:
  added: []
  patterns: []

key-files:
  created:
    - crates/uno-theme-fluent/tests/theme_animations_fluent.rs
    - tracking/deviations/14-08-combo-box-close.md
    - tracking/deviations/14-08-color-steps.md
  modified:
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/popup_root.rs
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/tabs/tab_view.rs
    - crates/uno-element/src/theme_layer.rs
    - crates/uno-anim/src/animation.rs
    - crates/uno-anim/src/color_animation.rs
    - crates/uno-anim/tests/storyboard.rs
    - crates/uno-element/tests/dropdowns.rs
    - crates/uno-element/tests/visual_state_manager.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs.json
    - .planning/phases/14-text-keys-and-theme-animations/deferred-items.md

key-decisions:
  - "The list tells its place once, when the first layout is complete; WinUI does it in the second ArrangePopup"
  - "An open list that gets another height loses the clip of its animation, because the list stands beside the box here"
  - "An explicit From or To is read at each tick, also outside of the ComboBox"

patterns-established: []

requirements: [ANIM-03]
requirements-completed: []

duration: about 230min, with the checks run twice and a browser run on the base
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 08: The Fluent Controls Move As In WinUI Summary

**The list of a ComboBox opens out of its box in 250 ms and a dragged tab fades with transitions. A test follows every Fluent control of the port that has a theme animation, frame by frame, loaded and compiled. Only the seven pictures of the page RangeProgress changed, and all stay within their limits.**

ANIM-03 is not ticked; the orchestrator does that.

## The browser case `pairs` was red, and is repaired

The cause was found after the text below was written. It was neither the time of the pictures nor the references: each step of a color animation came out one level too low in every channel, the alpha too, because `interpolate_color` cut the low bits of both parts before it added them. The bar's animation goes from the error color to the same color, so the bar was (254, 152, 163, 254) for a second. WinUI's tick does the same, but there the compositor draws such an animation. c8ec48ba adds first and cuts once (`tracking/deviations/14-08-color-steps.md`).

- Red: `a_step_between_two_colors_stays_between_them`, `step 1: fefe98a3`, expected `ffff99a4`. Green after it.
- All checks ran again on c8ec48ba: workspace 6223 passed, 0 failed, 1 ignored; `uno-theme-fluent --features compiled` 538 and `catalog --features compiled` 110 passed; clippy and all gates exit 0; `image-diff` 83 pass, 0 failed; size 6,969,344, as before.
- Browser on c8ec48ba: adapter build exit 0, `live` CATALOG_OK assertions=345, `pairs` CATALOG_OK assertions=564, with 65 of 65 raster and 195 of 195 WebGL pictures inside the limits.
- No reference, limit or time of a picture was changed.

What follows is the finding as it was before the repair.

```
FAIL pairs.control.windows_residual_growth_rejected NON_TEXT_DIFF 1 px outside the measured residual (first at 24,298)
```

- **Not from this plan.** With the sources of the base (1eb833b7) the case stops at the same line with the same pixel; the source digest of the package was c1e1e8866f479d78 there and f017974e29b2d558 with this plan, so these were two builds. The 65 raster pictures and the 65 pictures of the first WebGL run are the same with and without this plan, byte for byte.
- **Where:** page RangeProgress, dark, left end of the red bar of the ProgressBar with an error. Browser raster has green 154, Windows has 149 in the same run. The limit is 4.
- **Why, as far as it was examined:** since plan 14-06 the transition of that bar takes one second (WinUI's default length for a generated color animation). The pictures are taken before it is over, so the bar is one level off everywhere: (254, 152, 163, 254), not (255, 153, 164, 255). At this pixel the two platforms round differently and the difference gets from under the limit to 5. Plan 14-06 ran only `surface` in the browser. That 14-06 is the plan that brought it follows from these colors; no build from before it was made.
- **What the stopped case did not reach** was computed from its pictures with the rules and limits of the tool, in a script outside of the repository: all 130 pictures pass against the browser references. Against Windows 128 of 130 pass; the two that fail are `catalog-rangeprogress-dark-ts100-100` and `catalog-rangeprogress-dark-ts100-pointerover-100`, raster, one pixel each.
- **Nothing was changed for it**, because references, limits and the time of the pictures are not for this plan to change. Ways out for the owner:
  1. Take the pictures of this page after the color animation is over. The indeterminate bar on the same page is taken at a fixed time, so the time cannot simply be longer for everything.
  2. Measure the browser references again (D-90 forbids it in this phase without the owner).
  3. Accept the one pixel until the next measurement; the case then stays red.

## Commits

| Commit | What |
|--------|------|
| 51ba1b37 | test: the theme animations of each Fluent control (Task 1) |
| 32c86d8d | test: the list of a ComboBox and the dragged tab (red) |
| 103a7f09 | feat: the list opens out of its box, tabs with transitions, the deviation (Task 2) |
| 48932d62 | fix: an animation follows a new From or To, with the ported test (Task 3) |
| 611e12f7 | fix: rounding does not cut the opening short (did not go far enough, see c59d4a93) |
| 99ad04ec | docs: a fault of the TabView in deferred-items.md |
| c59d4a93 | fix: a list that moves while it opens opens on |

## How it works

`on_open` keeps everything but `Opened`. When neither the page nor a popup needs more layout, `layout_pass` calls `popup_root::on_popups_placed`, and `combo_box::on_list_placed` writes the four `TemplateSettings` from the real places. The first time after an opening it then goes to `Opened` with transitions. The timelines start in the same frame, so the list is never drawn whole first. The list of open popups is not borrowed during the call.

Each later layout writes the settings again. When the open list got another height, the clip is taken away too. WinUI never takes it away (`m_hasClipAnimation` is only set). It can afford that because its list covers the box and the clip has room to spare; here a shorter list would vanish.

`change_visual_state` does not enter `Opened` before the list has a place, as in WinUI (ComboBox_Partial.cpp:933).

## Size

| State | Bytes | Difference |
|-------|-------|------------|
| Start of the phase | 6,950,912 | |
| Before this plan | 6,965,760 | +14,848 |
| After this plan | 6,969,344 | +3,584 |

The limits are +6 KB for this plan and +90 KB for the phase. The phase used 18,432 bytes. `max_bytes` is 7,119,974 and did not change, so **150,630 bytes are left for phases 13 and 28**.

## Checks

All ran on c59d4a93, the last commit with code.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast` | 6222 passed, 0 failed, 1 ignored. Before the plan: 6180 passed, 0 failed, 1 ignored |
| `cargo test -p uno-theme-fluent --features compiled` | 538 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 110 passed, 0 failed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the log, phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate`, `xaml-check`, `template-contract --check` | exit 0 |
| `image-diff --all` | 83 pictures pass, 0 failed; one more was not rendered in this run, as before the plan |
| The 84 files in `target/golden-candidates` against those of the base | all the same, byte for byte |
| Browser: `build.ps1 -Mode Adapter` | exit 0, ADAPTER_SMOKE_OK. The script reads the line ADAPTER_OK itself and does not print it (build.ps1:610-611) |
| Browser: `catalog --case live` | CATALOG_OK assertions=345 |
| Browser: `catalog --case pairs` | red on c59d4a93, CATALOG_OK assertions=564 on c8ec48ba |
| goldens, browser goldens, Cargo.lock, size-budget.toml, catalog pages against 967c93ac | no difference |

## Acceptance criteria

| Criterion | Evidence |
|-----------|----------|
| Each row of the table has a test or a sentence | table below |
| Each test of a movement has a point in between | `assert_moves` asks for a value on the way at 100 ms |
| The first frame is red with the old call | "Red runs", Task 2 |
| No ComboBox test changed what it expects | the diffs of the old test files have no removed line |
| The ported entry is `ported`, the two others unchanged | one changed line in the tracker |
| Goldens, lock file and budget unchanged | empty diff |

| Control | Test in `theme_animations_fluent.rs` |
|---------|------|
| ToolTip | `popup_theme_pages.rs`, from plan 14-06 |
| ComboBox | nine tests, from `the_list_of_a_combo_box_grows_out_of_the_box` on |
| ToggleSwitch | `the_knob_of_a_toggle_switch_slides`, `a_toggle_switch_that_is_loaded_on_has_its_knob_at_the_end` |
| ProgressBar | `the_indicator_of_a_progress_bar_grows`, `a_progress_bar_is_determinate_at_once_after_indeterminate` |
| ListViewItem | `the_drag_states_of_a_list_item_move`. The animations are only in the keyed style `ListViewItemExpanded`, so the test uses that |
| GridViewItem | none: its theme file has no theme animation |
| TabViewItem | `the_drag_states_of_a_tab_move`, and a real drag in `a_tab_fades_while_it_is_dragged` |
| Reveal styles | not used: their file is only in the older layer `Priority02` of the corpus, no page of the catalog names such a style. The files of `PriorityDefault` that have "RevealStyle" in a name are those of CalendarView and CommandBar |

## Red runs

**Task 1.** The behavior was there since 14-06, so the tests were green at once. To see them red, every theme animation was sent to its end at once for one run (not committed). Five of eight were red:

- "error false, to 80: not on the way at 100 ms: [160.0, 160.0, ...]"
- "Dragging: not on the way at 100 ms: [-0.48000002, ...]"
- "tap on: no jump", left 20.0, right 0.0
- "the transition: not on the way at 100 ms: [1.0, ...]"

**Task 2**, on the old code:

- first frame: "the first time: the list is whole in the first frame: [(0.0, 154.0, 0.5), ...]"
- `DropDownOffset` 0: "the first time", left (153.0, 32.0, 0.0, 0), right (154.0, 32.0, -93.0, 1)
- a click on the part that is not open yet: "nothing chosen", left 3, right -1
- tab: "dragged: not on the way at 100 ms: [0.52, ...]"
- dropdowns.rs: "round 0: not placed", left Some("Opened"); "only Closed", left [2, 2], right [2]; left [F64(62), F64(40), F64(0), Enum(0)], right [F64(82), F64(40), F64(-61), Enum(1)]
- without `remove_clip`: "at 20, 4 to 1 items after 30 frames: (0.0, -19.22078) of 46", so the list vanishes

**Task 3.** The ported test: "The filling animation should be completed again with its new To value.", left 30.0, right 60.0. The unit test in uno-anim: "a new To", left 50.0, right 100.0.

**The list that moves**, on 103a7f09 and also on 611e12f7: "frame 2: (0.0, 154.0) of 154".

No expectation of an upstream test was changed.

## Findings about the upstream code

- **ProgressBar, from Indeterminate to Determinate:** the plan says that three parts fade in. Nothing is seen of it, here or by WinUI's code. A change of `IsIndeterminate` goes by way of `Updating` (ProgressBar.cpp:63-68, :153-161), and `FadeInThemeAnimation` has no start value, so it runs from 1 to 1. The transition itself plays when the state is entered directly; the test shows both.
- **First frame of the list:** the plan says the clip starts at the height of the control. The template binds no `ClosedLength`, so WinUI's generator starts with about half of the list, on the side of the box. The generator counts.
- **`SelectedItemDirection`** was made as 0 (Left) while its comment said Top. It is 1 (Top) now, as in WinUI.
- **`From` and `To`** are the fields that WinUI interpolates (DoubleAnimation.cpp:36-46), so a new value counts at the next tick. The port read them only at the begin. The sum with `By` stays the one of the begin.
- **`SetClosingAnimationDirection`** (on close) is not ported: no template of the port reads it.

## Threats

| Threat | Evidence |
|--------|----------|
| T-14-23, sizes and values that are not finite | `odd_sizes_and_values_stay_finite`; `on_list_placed` leaves without a height or with an offset that is not finite |
| T-14-24, a click on a part that is not visible | `a_click_beside_the_open_part_of_the_list_misses` |
| T-14-29, a handler closes the list inside the layout | `a_handler_may_close_the_list_while_the_layout_opens_it`, `a_combo_box_is_opened_once_and_after_its_list_was_placed` |
| T-14-SC, packages | none added, Cargo.lock unchanged |

## Deviations from Plan

- **[Rule 1 - Bug] uno-anim reads From and To at each tick** (48932d62). The ported test was red without it. The fix is in the shared part, so it counts for Double, Color and Point animations.
- **More files than the plan lists:** `theme_layer.rs` (`remove_clip`), `uno-anim/src/animation.rs` and `uno-anim/tests/storyboard.rs`.
- **`layout_manager.rs` is changed.** The merge note of the plan says it is not, its file list and Task 2 say it is. Phase 28 changes the file too: whoever merges second runs the tests of this plan again.
- **One test name says the opposite of the plan's line** about the ProgressBar, see "Findings".
- **Told when the layout is complete, not at the second arrange.** The plan asks for this; it is written here because WinUI counts the calls.
- **[Rule 1 - Bug] The list opened at once when the box moved meanwhile** (611e12f7, c59d4a93). The list stands on whole pixels, the box need not, so the offset changes by less than a pixel in each frame. The first fix allowed only 0.01; a test showed that this is too little. Now only another height counts.

## Known Stubs

None.

## Doubtful

- **Nothing was looked at in a window or in a browser by a person.** The tests read the visuals frame by frame; the browser cases compare end pictures.
- **The numbers were compared with WinUI's source, not with a running WinUI app.**
- **A dropped tab stays at its old place on the screen** until the items change the next time, while `TabItems` has the new order. It was so before the plan; it is in deferred-items.md and not fixed here.
- Two taps on a ToggleSwitch within 500 ms count as a double tap, and the second does not switch it. Seen in a test, not examined.
- Everything ran on Windows x64 only.

## Notes for 14-09, what the owner should see

- **ComboBox near the top of the window:** the list comes out of the box downward in 250 ms, from about half of its length. **Near the bottom:** the same upward. The text of the box is at 50 % while the list is open.
- **ComboBox, close:** the list is gone at once, without an animation, and the text is at 100 % again. WinUI does the same, one frame later.
- **A click during the opening** on a part that is not open yet chooses nothing; it closes the list.
- **TabView, drag a tab:** the tab goes to about 52 % and gets a little larger in 240 ms. Let go: it is at about 80 % at once and back at 100 % after 200 ms (WinUI's code, see 14-05). Known fault: after a drop at another place the tabs on the screen keep the old order.
- **ToggleSwitch:** the knob slides in 200 ms, by a tap and after a drag, without a jump at the start.
- **ProgressBar:** the bar slides to its new length in 200 ms. From indeterminate to determinate nothing fades.
- **Tooltip:** fades in and out in 167 ms (14-06).
- When nothing moves, every page looks as before.

## Self-Check: PASSED

- All checks of the plan pass on c8ec48ba, `catalog --case pairs` included.

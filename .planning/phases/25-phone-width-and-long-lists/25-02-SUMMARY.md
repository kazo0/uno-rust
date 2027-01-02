---
phase: 25-phone-width-and-long-lists
plan: 02
subsystem: uno-element
status: complete
workspace-tests: failed
tags: [list-view, grid-view, interaction, fluent, touch]
requires: []
provides:
  - One common state per list or grid item, shared by templates and the rounded presenter
  - Device-specific press feedback and independent per-pointer tap eligibility
  - Thirteen additional ports from Given_ListViewBaseItem.cs
affects: [25-09]
actuals:
  tasks: 3
  commits: 3
  plan_head_before: 424ff851bfd0eef05d1a76ba7a26e5a3e91d66a3
  plan_head_after: 8893213e2c8312ec2e1fbd16edd7d1b98ec84f24
key-files:
  created:
    - crates/uno-element/tests/list_view_item_states.rs
    - tracking/deviations/25-02-list-item-press-movement.md
  modified:
    - crates/uno-element/src/selectors/selector_item.rs
    - crates/uno-element/src/selectors/list_view_item_presenter.rs
    - crates/uno-element/src/selectors/list_view_base.rs
    - crates/uno-theme-fluent/tests/lists_fluent.rs
requirements-completed: []
---

# Phase 25 plan 02

The item now picks one common state. The presenter reads the same decision for its backplate, text, mark and border. An item in selection mode None cannot look selected. With item clicks off too, it shows neither hover nor press. The list refreshes realized items on a change to the click or check box setting. The existing selector handles selection mode changes.

| Device or transition | Result | Evidence |
|---|---|---|
| Mouse | Hover, press, selection and their combinations, including disabled states | `an_item_has_one_common_state`, `when_mouse_hover_pointer_over` |
| Mouse or pen, right button | Shows the press and releases without a selection | `when_right_button_pressed`, `the_release_of_the_right_button_does_not_choose` |
| Pen | Hover and primary press, then selection | `a_pen_shows_over_and_pressed` |
| Finger down | No hover, pressed at 100 ms, cleared on release | `when_touch_press_pressed_after_delay` |
| Finger up early | Immediate click and selection, pressed for 125 ms | `a_tap_shorter_than_the_delay_chooses_at_once`, `when_touch_tap_holds_pressed` |
| Finger exits, pans or loses capture | Early exit shows brief feedback, a pan cancels it, the other finger can still tap | `a_quick_touch_exit_shows_feedback_without_choosing`, `a_pan_with_a_finger_shows_no_press`, `a_tap_that_ended_elsewhere_does_not_choose` |
| Mouse after touch | A move restores hover | `a_move_after_a_touch_brings_the_look_of_the_mouse_back` |
| Gamepad A and Enter | Only Gamepad A drives pressed, as in ListViewBaseItem_Partial.cpp lines 2057–2200 | `when_gamepad_a_pressed_but_not_enter` |
| Clear, prepare, disable or unload | Clear pending taps and stop the lazily allocated dispatcher timer. The callback holds a weak reference | `when_recycled_clears_interaction_state`, `when_container_prepared_clears_interaction_state`, `when_disabled_clears_touch_flags`, `the_timer_of_a_reused_or_dropped_item_does_nothing` |

## Red and green evidence

All logs below are local, under the ignored worktree `target/` directory.

- `25-02-red1.log` recorded `an_item_has_one_common_state ... FAILED` with `left: "Normal"` and `right: "PointerOver"`. Both `list_items_show_the_pointer_and_the_press` and `grid_items_show_the_pointer_and_the_press` failed with `left: [0, 0, 0, 0]` and `right: [0, 0, 0, 9]`. The sequence recorder saw Normal and Selected in a single update. In 722e8f77 the four new item tests, 74 selectors and 64 Fluent tests passed.
- `25-02-red2.log` showed a missing hover border, unchanged selected border and indicator, a retained local foreground and the incorrect disabled border inset. The headless palette originally supplied indistinguishable high contrast colors. Using distinct built-in theme resources exposed the missing foreground in `25-02-red2-contrast.log`. After the fix, 8 item, 74 selector, 29 visual sync and 66 Fluent tests passed. The 14 catalog tests and all five Lists comparisons passed, including high contrast. The differing pixel counts were 52 or 59 of 737,280, within the unchanged policy.
- `25-02-red3.log` showed 11 failures, including immediate Pressed on touch, Normal after a quick tap, and selection after reuse. Once the pan fixture exercised the ScrollViewer, `25-02-red3-pan.log` showed the unwanted Pressed transition. The quick tap already selected immediately. The right-button test already passed because the upstream release state required separating button feedback from selection in task 1.

## Decisions and boundaries

- D-10 keeps the item and its mark at their original size. See `tracking/deviations/25-02-list-item-press-movement.md`. Records 08-07 and 08-24 describe the remaining check box, drag, reorder and disabled-opacity gaps. The six drag rows were left alone.
- D-12 kept `selector.rs` and shared host files untouched. New class listeners use `crate::event_manager::add_handler_record`. Cancel goes through the existing capture-lost path. No existing test expectation changed.
- The template recorder follows the upstream rounded sequence, with DataAvailable before the seven WinUI helper states including NotDragging. The port has no drag implementation in this plan.
- Production changes were committed with their tests. The post-merge baseline hash is in `target/25-02-base.txt` to keep all logs under the requested prefix.

## Verification

| Check | Result |
|---|---|
| Post-merge `namescope_cost` and catalog `page_open` | 5 and 8 passed, respectively (`25-02-merge.log`) |
| Locked workspace build, strict all-target workspace Clippy | Passed (`25-02-build.log`, `25-02-clippy.log`, `25-02-clippy-final.log`) |
| Windows dist `hello` | 7,019,520 bytes before and after task 2, 7,020,032 bytes after task 3. Growth 512 bytes of 4,096 allowed, leaving 99,942 bytes under 7,119,974 (`25-02-size-before.log`, `25-02-size-chrome.log`, `25-02-size-after.log`) |
| Exact names | 32 passed, one per invocation, including the unchanged `a_row_hears_that_its_finger_was_taken` (`25-02-exact.log`) |
| Relevant workspace suites | 27 item states, 74 selectors, 29 visual sync, 36 direct manipulation, 66 Fluent lists and 14 catalog golden tests passed |
| Locked workspace tests | **Failed**, exit 101. 6,739 passed, 11 failed, 1 ignored, 1 filtered (`25-02-workspace.log`) |
| Port status with the unedited workspace log, closed phases 1–9 | Passed. ListViewItem has 14 passing ports out of 20 rows, including 13 new ports (`25-02-port-status.log`) |
| All images | 83 rendered, 0 failed. The existing `s01-scene.png` evidence also matched, without a new render (`25-02-image-diff.log`) |
| Stub gate, core purity, Skia gate | Passed (`25-02-stub-gate.log`, `25-02-core-purity.log`, `25-02-skia-gate.log`) |
| Size report | Passed, compiled 10,107,392 bytes and whole theme 10,457,088 bytes (`25-02-size-report.log`) |
| WebAssembly adapter | Passed, `ADAPTER_OK 5` (`25-02-adapter.log`, `25-02-adapter-node.log`) |
| Plan gate against main, 25-01 and 25-02 | Passed (`25-02-plan-gate.log`) |
| Goldens, sidecars, policies, budgets and lockfile | Unchanged from 424ff851 |

### Windows workspace failures

The Rust test summaries report 6,735 passes. The separate catalog `surface_loss_win32` runner printed another four passes and eleven failures. Every failing scenario could read 0 of 100 window points on the disconnected desktop. The failing scenarios were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. No other target failed.

The documentation example in `control_template.rs` line 13 was ignored. Only `synthetic_touch_and_pen_streams_arrive_as_input_events` was filtered to avoid injecting input on the desktop. No manual device checks, CI runs or non-Windows desktop runs were performed.

## Integration with Phase 28

After bringing in main at `d7ab2bc8`, I reran 197 tests. All passed, including 27 item states, 3 listener checks, 5 name scope tests, 74 selector tests, 66 Fluent list tests, 14 catalog image tests and 8 page opening tests. Each of the 13 new tracker entries matched a passing item test.

The catalog rerun regenerated 65 images. All five Lists image hashes matched the pre-merge captures. The full image comparison passed using those 65 and 19 existing candidates. See `target/25-02-integrated-*.log` and `target/25-02-premerge-lists.csv`. The earlier workspace and size measurements describe the branch before integration.

## Self-Check: PASSED

The implementation commits 722e8f77, 70a9ccb7 and 8893213e are in the branch. Both new files exist, all 13 new tracker rows have passing named tests, and all plan-specific checks passed. The full workspace remains red on the Windows scenarios above.

---
phase: 15-one-host-driver
plan: 04
subsystem: hosting
tags: [host-driver, restart, dispatcher, timers, headless]

requires:
  - phase: 15-01
    provides: "HostDriver, the queue and the content root of one window"
  - phase: 15-10
    provides: "Roots, queues and threads that end in any order"
provides:
  - "HostDriver::end and HeadlessHost::end: an app ends in a normal call and the next one starts on the thread (D-02, the first half of CO-161 part 2)"
  - "Application::reset, time_manager::reset and one short function beside each list of the thread that calls the old app"
  - "input and frame move the clock of the queue before code of the app runs"
  - "A timer ticks at most once in a millisecond; a timer that never fires is no wake"
affects: [15-05, 15-06, 15-07, 15-08, 15-11]

actuals:
  tokens: 17910
  tasks: 2
  commits: 4
  plan_head_before: bc1b7c64c4ed5ec20b6e71d4d86e2e64352fa177
  plan_head_after: d51be8fd3203242775cf4888d235a0bb8aa6ecd6

tech-stack:
  added: []
  patterns:
    - "A new thread-local that holds a pointer to the app, or a flag, gets a short function beside it and one line in HostDriver::clear_lists"

key-files:
  created: []
  modified:
    - crates/uno-anim/src/time_manager.rs
    - crates/uno-anim/src/timeline.rs
    - crates/uno-appmodel/src/clipboard.rs
    - crates/uno-appmodel/src/display_information.rs
    - crates/uno-dispatch/src/dispatcher_timer.rs
    - crates/uno-dispatch/tests/dispatch.rs
    - crates/uno-element/src/access_key_manager.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/host_driver.rs
    - crates/uno-element/src/image.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/repeater/build_tree_scheduler.rs
    - crates/uno-element/src/simple_transitions.rs
    - crates/uno-element/tests/host_driver.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-styling/src/application.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_CompositionTarget.cs.json

key-decisions:
  - "Flyouts and dialogs close with their events; a plain popup closes without Popup.Closed, as in WinUI when its window goes"
  - "The driver counts as ended before the app hears anything, so a handler that calls the host cannot begin a second end"
  - "The millisecond counts between two ticks and for the interval 0; a short first wait stays"

requirements-completed: []

duration: 120 min
completed: 2026-12-31
status: complete
---

# Phase 15 Plan 04: One app ends and the next one starts on its thread, Summary

**`HostDriver::end` ends an app in a normal call, and another one starts on the same thread and works. The code is done and every check is green. With the line of 15-08 the size is 4,608 bytes over BASE, and the plan allowed 3,500: the owner accepted the 4,608 on 2026-12-31.**

BASE is `bc1b7c64`. All numbers are of `d51be8fd`.

## The size is over the limit of this plan

| apps/hello | Bytes | Over BASE |
| --- | --- | --- |
| BASE | 6,968,832 | |
| as it is | 6,968,832 | 0 |
| with one call of `HeadlessHost::end` at the end of `run_headless` | 6,973,440 | **4,608** |
| limit of this plan | 6,972,332 | 3,500 |
| `max_bytes` | 7,119,974 | 151,142 |

**Waits for 15-08: 4,608 bytes.** The file grows in steps of 512 for each section: `.text` seven steps, `.rdata` one, `.pdata` one. Without the rounding it is 4,392 (`.text` 3,488, `.rdata` 656, `.pdata` 204, `.reloc` 44). `max_bytes` is not near.

**The cause is the work that the plan names, and not one big piece.** Variants, built with the line and not committed:

| Variant | File over BASE | Without rounding |
| --- | --- | --- |
| all | 4,608 | 4,392 |
| without the list of `XamlRoot.Changed` (not in the table of the plan) | 4,608 | 4,300 |
| without the three lists of uno-appmodel | 4,608 | 4,020 |
| only `TARGETS`, the time manager and `Application::reset` | 3,584 | 3,032 |
| no list at all | 2,560 | 1,704 |
| no list, and no popup or content taken out | 1,536 | 1,284 |

`hello` does not use most of these lists. Each costs about 150 to 200 bytes, because the linker keeps its thread-local, its destructor and its clear as soon as `end` names it. A registry that modules fill would avoid that, and the plan forbids it. `Application::exit` also brings in the type `Window`, about 500 bytes with its table.

The first version was 5,120 over. `d51be8fd` takes 512 off; more of the same gave less than 50 bytes each.

**Options** (the owner took the first one on 2026-12-31; `max_bytes` and the limit of the phase, 27,000, did not change)

1. Take the number as it is: 4,608 wait for 15-08. Nothing else changes. Recommended, because every byte is a clear that a test was red without.
2. Allow the registry. By the table it saves at most about 1,360 bytes before rounding, and the file would still be near 3,584, so it does not reach the limit by itself either.
3. Leave lists out. Even with nine of the eleven lines gone the file is 3,584 over, and then T-15-12 is open again.

## Commits

| Commit | What |
| --- | --- |
| eec1c8da | feat: `end`, `Application::reset`, the clock, the millisecond (Task 1) |
| f50bfa4c | fix: the millisecond counts between two ticks |
| dd5aa38e | feat: the lists and flags of the thread, the upstream test (Task 2) |
| d51be8fd | perf: less code to empty the lists |

## An expectation of an upstream test that changed

`When_Window_Closed_Then_Its_Animations_Stop`: upstream waits for `Completed` of a composition batch and asks `compositor.IsAnimating`. The port has no batches, and a stopped Storyboard raises no Completed, as in WinUI. The port of the test asks the time manager (no active timeline, no next tick) and `next`. What it proves is the same: nothing animates after the window closed.

## Red runs

Task 1, with the tests and an empty `end`:

| Test | Message |
| --- | --- |
| `a_timer_after_ten_idle_minutes` | `half a second after the start the timer ran already, started by: ["input", "frame"]` |
| `a_timer_that_never_fires_is_no_wake` | left `Some(18446744073709551615)`, right `None` |
| `an_end_leaves_nothing_alive` | popup, flyout and dialog still open: `[true, true, true]` |
| `the_next_app_starts_clean` | `Application::existing()` is not none |
| `end_twice_and_calls_after_it_do_nothing` | left `[]`, right `["window closed", "end again", "unloaded", "end again"]` |
| `work_that_posts_itself_does_not_hang_the_end` | 0 rounds, at least 1 expected |
| `a_timer_without_an_interval_waits_a_millisecond` | left `Some(1000000001)`, right `Some(1001000000)` |
| the two of headless_host.rs | `NotIdle`; the content is still there |

Task 2, on the code of Task 1:

| Test | Message |
| --- | --- |
| `handlers_of_the_old_app_get_nothing` | called: `["ContentChanged", "DpiChanged", "GettingFocus", "GotFocus", "IsDisplayModeEnabledChanged", "LosingFocus", "LostFocus", "OrientationChanged", "Rendering", "XamlRoot.Changed", "phased work"]`, and `"UnhandledException"` with its line out of `Application::reset` |
| `a_handler_that_adds_a_handler_while_it_is_released` | 2 contexts are not released |
| `an_endless_animation_ends_with_its_app` | `the next app does not rest: ["storyboard", "brush transition", "implicit transition"]` |
| `when_window_closed_then_its_animations_stop` | `the animations of a closed window must stop` |
| `the_flags_of_the_old_app_are_back` | left `(true, false, Light)`, right `(false, true, Light)`; with `set_base_theme` out, left `(false, true, Dark)` |
| `the_repeater_gets_its_phases_in_the_next_app` | left `[0, 0, 0, 0, 0]`, right `[5, 5, 5, 5, 5]`. Red when `PHASED_WORK` is cleared and `SCHEDULER` is not. With neither cleared it was green |

Found by the whole run and fixed: with every wait raised to 1 ms two tests of animated_image.rs were red, so f50bfa4c; `a_timer_that_lives_on_waits_for_no_time_of_the_old_queue` was red (a wait of an hour) because the time of the last tick came from the clock of the old queue.

Never red: `the_next_app_is_not_hidden` (the first frame that is drawn takes the flag back too), `themes_and_fonts_stay`, and `an_end_leaves_nothing_alive` in Task 2, as Task 1 had made it green. No table of 15-11 had to be cleared for it.

## Checks

| Check | Result |
| --- | --- |
| `cargo test --workspace --no-fail-fast` | 6261 passed, 0 failed, 1 ignored (BASE: 6238, 0, 1). The ignored one is a doc test, the same as at BASE. No "FAILED" and no "warning:" line |
| The test commands of both tasks | exit 0, 131 and 476 tests |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` |
| Candidates against a run of BASE | 84 of 84 byte for byte the same, all drawn in this run |
| `cargo xtask size` | 6,968,832, under `max_bytes` |
| Size with the line | **over the limit of this plan**, see above |
| `git diff --stat BASE` over hello, the golden folders, Cargo.lock, size-budget.toml, uno-appmodel/src/lib.rs | empty |
| `synthetic_touch_and_pen_streams_arrive_as_input_events` | passes, but prints `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied. (os error 5)`, also at BASE |

No existing test was edited, so none of hover, hold or double tap. dispatch.rs and host_driver.rs got new ones: 18 in host_driver.rs, 3 in dispatch.rs, 2 in headless_host.rs.

## What WinUI does when a window closes

- `DesktopWindowImpl::CloseImpl`: `Closed` comes first, and `Handled` refuses. Then the content goes. `end` raises the same `Closed` and does not heed the refusal. A window that was closed by its button hears nothing more.
- Popups close through `CPopupRoot::CloseAllPopupsForTreeReset`, without `Popup.Closed`.
- A flyout hides when its target leaves: `Closing`, then `Closed`.
- A ContentDialog whose popup is taken away raises `Closed` with the result None and no `Closing` (`OnPopupChildUnloaded`).
- The display mode of the access keys goes without an event.

## Deviations from Plan

**1. The size limit is not met**, see above.

**2. [Rule 1] The driver is marked as ended before `Application::exit`, not at the end.** A handler of `Closed` or `Unloaded` that calls `end`, `input` or `frame` finds a driver that does nothing. `end` itself goes on to work on the queue.

**3. [Rule 1] A nonzero first wait shorter than 1 ms stays.** An animated image that is seen again has one of 100 ns, and two existing tests check it. The minimum is for the interval 0 and between two ticks. Uno raises every interval under 1 ms.

**4. [Rule 2] `XamlRoot.Changed` is cleared too.** It is a list of the root, not of the thread, so the table does not have it. A root that the app keeps would still call it.

**5. The lists are cleared twice**, each time with the pump after it, because a release function can add a handler.

**6. Lists that run no code of the app when they drop are emptied in place** (Rendering, phased work, the three of uno-appmodel, UnhandledException, background transitions). The others are taken out first, as the plan says.

**7. The three lists of uno-appmodel start from a constant**, and `raise_pending_completed` of timeline.rs uses the new `take_pending_completed`. Both are changes of lines that were there.

**8. Six tests more than the plan lists:** `an_end_closes_the_key_tips` and `a_window_that_was_closed_hears_nothing_of_the_end`, two on timers in dispatch.rs, two in headless_host.rs.

## The statics that hold a reference, a `ctx` or a flag

`git grep` still finds 137 lines with `thread_local!`. Since 1df84e30 no static was added; `PENDING` of event_manager.rs lost its destructor (15-10). Paths without a crate are in uno-element.

| Static | Kind |
| --- | --- |
| uno-anim `TIMELINES`, `ANIMATIONS`, `NEXT_FRAME_NS`, `LAST_TICK_NS`, `PENDING_COMPLETED` | by hand |
| uno-styling `CURRENT`, `WINDOW`, `UNHANDLED_HANDLERS` | by hand |
| uno-props `BASE_THEME`, `FRAME_REQUESTED` | by hand |
| uno-appmodel `DPI_CHANGED`, `ORIENTATION_CHANGED`, `CONTENT_CHANGED` | by hand |
| focus_manager `STATIC_HANDLERS` | by hand |
| access_key_manager `STATE` | by hand |
| composition_target `RENDERING_HANDLERS`, `PHASED_WORK` | by hand |
| build_tree_scheduler `SCHEDULER` | by hand |
| simple_transitions `BACKGROUND_TRANSITIONS` | by hand |
| live_tree `DATA_CONTEXT_WAITING` | by hand |
| image `WINDOW_HIDDEN` | by hand |
| transition_target `TARGETS` | by hand |
| event_manager `PENDING` | pump |
| container_content_changing `PENDING`, `SCHEDULED` | pump |
| direct_manipulation `NOTIFY_QUEUED` | pump |
| text_block `PENDING_TRIMMED_CHANGED` | pump |
| focus_manager `QUEUED_FOCUS_EVENTS` | pump |
| render_target_bitmap `PENDING` | pump |
| uno-imaging `COMPLETIONS` of ms_appdata, `POSTED` of the browser assets, `STREAM_OPENS` | pump |
| tool_tip_service `SERVICE` | 15-11 |
| sample_edit `EDITS` | 15-11 |
| data_template `POOLS`, with `SELECTED` beside it | 15-11 |
| recycle_pool_factory `ATTACHED` | 15-11 |
| uno-imaging `PENDING`, `COMPLETED`, unfinished entries of `CACHE`, `STATE` of pending_image_releases | 15-11 |
| framework_element_automation_peer `PEERS` | 15-11 |
| `COMBO_BOXES`, `AUTO_SUGGEST_BOXES`, `SOURCES`, `SELECTORS` | 15-11 |
| text_command_bar_flyout `DEFAULT_FLYOUTS`, `MENUS` | 15-11 |
| gesture_input `REGISTRY` | 15-11 |
| layout_transition `ENGINE` | empties itself when its elements leave |
| context_menu_processor `DELAYED`, `ANSWERED` | empties itself |
| tool_tip_service `REGISTRATIONS`, tool_tip `CLOSED_HOOKS` | empties itself with the owner |
| text_input `CLIENTS` | empties itself when the focus goes |
| direct_manipulation `HANDLERS` | empties itself when the viewer leaves |
| item_collection_transition_provider `TIMER_CONTEXTS` | empties itself when its timer ends |
| layout_manager `LAYOUT`, `PENDING_LAYOUT_ERROR`, live_tree `ENTERING` | empty after each pass |
| uno-binding `BRIDGES` and its other tables, uno-styling `ANIMATED_BINDINGS`, uno-props `DATA_CONTEXT_CHANGES` | empties itself with the binding or the walk |
| uno-imaging `FORCE_LOADS` | empties itself with the load |
| uno-input `RECOGNIZERS`, `HOLD_TIMERS` | empties itself with the recognizer |
| automation_event_sink `SINKS` | may stay: belongs to the bridge of a host |
| package_provider `PROVIDERS`, `BYTE_PROVIDERS`, asset_loader `LOADER`, `DECODER` | may stay: belongs to the program |
| application `WINDOW_FACTORY`, framework_theming `PROVIDER`, `THEME_POPUPS`, resource_dictionary `XAML_LOADER`, resource_resolver `CUSTOM_LOADER`, the converter functions | may stay: functions of the program |
| default_styles `REGISTRY`, resource_resolver tables, the "styles registered" flags, uno-props `METADATA` | may stay: types and styles |
| font_icon `SYMBOL_FONT_FALLBACK`, items_repeater `DEFAULT_LAYOUT`, composition_target `SHARED_COMPOSITOR`, framework_theming `SYSTEM_BRUSHES`, `THEME_EVER_CHANGED` | may stay: shared objects, none holds an element |
| live_tree `OBSERVER`, scroll_bar `AUTO_HIDE_SCROLL_BARS`, `ANIMATIONS_ENABLED`, `ENABLE_BITMAP_IMAGE_CACHE`, uno-props `STRICT`, `RECORDS`, `POSITION` | may stay: switches and records for diagnostics and tests |
| clipboard `BUFFER`, the settings of application_data, application_languages `STATE`, resource_loader `TABLES`, `DEFAULT_LANGUAGE` | may stay: data of the app and the program |

## For later plans

**All hosts (15-05, 15-06, 15-07)**

- Call `end` from the loop of the host, not from a handler that runs inside `input`, `drain` or `frame`, and while the queue lives. Then drop the driver, then the queue.
- Pass the real time to `input`, `drain` and `frame`. A time that goes back does no harm.
- After `end`, `next` is empty for good, `input` answers the default, and `frame` gives an empty picture of 0 by 0. Do not present it.
- `wake_at_ns` is never `u64::MAX`.
- `next_wake` of the queue itself still can be. Ask the driver.

**15-08**

- hello grows by the bytes above when it calls `end`.

**15-11**

- Add the new lines to `clear_lists`; `end` runs it twice with the pump after each.
- A TextBox that the app itself still holds keeps the timer of its caret when it leaves the tree with the focus, so the queue wakes each 530 ms until it drops. In text_box.rs, not changed here.
- An element that the app keeps keeps the value an animation gave it last. An ItemsRepeater that the app keeps, and that had asked for a callback, does not ask again. Both from reading.
- A ContentDialog with an in-place popup still says that it shows when its window goes. From reading.

## Not checked

- macOS and Linux (only CI can), and a browser.
- A host with a real window: only the headless host uses the driver today.
- The three points from reading above.

## Threat model

- T-15-12: `handlers_of_the_old_app_get_nothing`, red once for each kind of handler.
- T-15-13: `work_that_posts_itself_does_not_hang_the_end`.
- T-15-15: `a_handler_that_adds_a_handler_while_it_is_released`.
- T-15-SC: Cargo.lock is unchanged.

## Known Stubs

None.

## Self-Check: PASSED

The files and the four commits exist and every check is green. The size with the line is over the limit of the plan; the owner accepted it on 2026-12-31.

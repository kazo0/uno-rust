---
phase: 15-one-host-driver
verified: 2027-01-02T11:23:48Z
tested_commit: 560e0c00780206af76659ce9f15ffa92780bc6b2
status: human_needed
score: 11/13 must-haves verified
roadmap_score: 4/6
covered_files: [".planning/phases/15-one-host-driver/15-01-PLAN.md",".planning/phases/15-one-host-driver/15-01-SUMMARY.md",".planning/phases/15-one-host-driver/15-02-PLAN.md",".planning/phases/15-one-host-driver/15-02-SUMMARY.md",".planning/phases/15-one-host-driver/15-03-PLAN.md",".planning/phases/15-one-host-driver/15-03-SUMMARY.md",".planning/phases/15-one-host-driver/15-04-PLAN.md",".planning/phases/15-one-host-driver/15-04-SUMMARY.md",".planning/phases/15-one-host-driver/15-05-PLAN.md",".planning/phases/15-one-host-driver/15-05-SUMMARY.md",".planning/phases/15-one-host-driver/15-06-PLAN.md",".planning/phases/15-one-host-driver/15-06-SUMMARY.md",".planning/phases/15-one-host-driver/15-07-PLAN.md",".planning/phases/15-one-host-driver/15-07-SUMMARY.md",".planning/phases/15-one-host-driver/15-08-PLAN.md",".planning/phases/15-one-host-driver/15-08-SUMMARY.md",".planning/phases/15-one-host-driver/15-09-PLAN.md",".planning/phases/15-one-host-driver/15-09-SUMMARY.md",".planning/phases/15-one-host-driver/15-10-PLAN.md",".planning/phases/15-one-host-driver/15-10-SUMMARY.md",".planning/phases/15-one-host-driver/15-11-PLAN.md",".planning/phases/15-one-host-driver/15-11-SUMMARY.md","apps/catalog/Cargo.toml","apps/catalog/src/browser.rs","apps/catalog/src/main.rs","apps/catalog/src/shell.rs","apps/catalog/tests/missed_frames.rs","apps/catalog/tests/restart.rs","apps/catalog/tests/surface_loss_win32.rs","apps/catalog/web/index.html","apps/catalog/web/input.js","apps/catalog/web/pump.js","apps/catalog/web/surface.js","apps/hello/src/main.rs","crates/uno-anim/src/time_manager.rs","crates/uno-anim/src/timeline.rs","crates/uno-appmodel/src/clipboard.rs","crates/uno-appmodel/src/display_information.rs","crates/uno-binding/src/binding_expression.rs","crates/uno-binding/src/property_path_step.rs","crates/uno-binding/tests/binding_expression.rs","crates/uno-capi/src/exports.rs","crates/uno-dispatch/src/dispatcher_queue.rs","crates/uno-dispatch/src/dispatcher_timer.rs","crates/uno-dispatch/tests/dispatch.rs","crates/uno-dispatch/tests/upstream_timers.rs","crates/uno-element/Cargo.toml","crates/uno-element/src/access_key_manager.rs","crates/uno-element/src/automation/framework_element_automation_peer.rs","crates/uno-element/src/brush_paint.rs","crates/uno-element/src/button.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/context_menu_processor.rs","crates/uno-element/src/data_template.rs","crates/uno-element/src/dropdowns/auto_suggest_box.rs","crates/uno-element/src/dropdowns/combo_box.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/flyout_base.rs","crates/uno-element/src/focus_manager.rs","crates/uno-element/src/gesture_input.rs","crates/uno-element/src/host_driver.rs","crates/uno-element/src/icons/font_icon.rs","crates/uno-element/src/image.rs","crates/uno-element/src/input_manager.rs","crates/uno-element/src/key_tip_manager.rs","crates/uno-element/src/layout_manager.rs","crates/uno-element/src/layout_transition.rs","crates/uno-element/src/lib.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/page.rs","crates/uno-element/src/popup.rs","crates/uno-element/src/repeater/build_tree_scheduler.rs","crates/uno-element/src/repeater/item_collection_transition_provider.rs","crates/uno-element/src/repeater/recycle_pool_factory.rs","crates/uno-element/src/sample_edit.rs","crates/uno-element/src/selectors/collection_view_source.rs","crates/uno-element/src/selectors/flip_view.rs","crates/uno-element/src/selectors/selector.rs","crates/uno-element/src/shapes/shape.rs","crates/uno-element/src/simple_transitions.rs","crates/uno-element/src/text_block.rs","crates/uno-element/src/text_editing/text_command_bar_flyout.rs","crates/uno-element/src/tool_tip_service.rs","crates/uno-element/src/transition_target.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/virtualization/modern_collection_base_panel_container_content_changing.rs","crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs","crates/uno-element/src/window.rs","crates/uno-element/tests/combo_box_editable.rs","crates/uno-element/tests/display_scale.rs","crates/uno-element/tests/ends.rs","crates/uno-element/tests/ends_main.rs","crates/uno-element/tests/frame_navigation.rs","crates/uno-element/tests/host_driver.rs","crates/uno-element/tests/state_change.rs","crates/uno-element/tests/strict_diagnostics.rs","crates/uno-element/tests/support/mod.rs","crates/uno-element/tests/templates.rs","crates/uno-element/tests/theme_flip.rs","crates/uno-host-headless/src/headless_host.rs","crates/uno-host-headless/src/lib.rs","crates/uno-host-headless/tests/display_scale.rs","crates/uno-host-headless/tests/idle.rs","crates/uno-host-headless/tests/text_input.rs","crates/uno-host-wasm/src/assets.rs","crates/uno-host-wasm/src/input.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-wasm/tests/driver.rs","crates/uno-host-win32/README.md","crates/uno-host-win32/src/element_host.rs","crates/uno-host-win32/src/host.rs","crates/uno-host-win32/src/host_services.rs","crates/uno-host-win32/src/ime.rs","crates/uno-host-win32/src/key_map.rs","crates/uno-host-win32/src/lib.rs","crates/uno-host-win32/src/render_thread.rs","crates/uno-host-win32/src/surfaces.rs","crates/uno-host-win32/src/wndproc_hook.rs","crates/uno-host-win32/tests/render_thread.rs","crates/uno-host/src/lib.rs","crates/uno-imaging/src/asset_loader.rs","crates/uno-imaging/src/bitmap_image.rs","crates/uno-imaging/src/image_source.rs","crates/uno-imaging/src/pending_image_releases.rs","crates/uno-input/src/gesture_recognizer.rs","crates/uno-meta/src/dynamic_metadata.rs","crates/uno-props/src/dependency_property.rs","crates/uno-props/src/inherited_properties.rs","crates/uno-props/src/namescope/mod.rs","crates/uno-props/src/property_system.rs","crates/uno-props/src/text_formatting.rs","crates/uno-styling/src/application.rs","crates/uno-styling/src/default_styles.rs","crates/uno-styling/src/framework_theming.rs","crates/uno-styling/src/scoped_resources.rs","crates/uno-text/src/font_details_cache.rs","crates/uno-text/src/font_source.rs","crates/uno-theme-fluent/src/lib.rs","crates/uno-theme-fluent/tests/control_release.rs","crates/uno-theme-fluent/tests/display_scale.rs","crates/uno-theme-fluent/tests/thread_end.rs","crates/uno-xaml/tests/markup_extensions.rs","crates/uno-xamlc/tests/fixtures/xbind/FramePage.xaml","crates/uno-xamlc/tests/generated/xbind/frame_page.rs","crates/uno-xamlc/tests/generated/xbind/helpers.rs","crates/uno-xamlc/tests/generated/xbind/mod.rs","crates/uno-xamlc/tests/generated/xbind/xamlc-coverage.json","crates/uno-xamlc/tests/xbind.rs","tools/wasm/build.ps1","tools/wasm/scenarios/catalog.mjs","tools/wasm/scenarios/pump.mjs","tools/wasm/test.mjs","tools/xtask/src/main.rs","tools/xtask/src/stub_gate.rs","tools/xtask/src/thread_locals.rs","tracking/deviations/15-02-timer-keeps-its-beat.md","tracking/deviations/15-02-timer-stays-on-its-thread.md","tracking/deviations/15-03-asks-for-a-reset.md","tracking/deviations/15-05-border-keeps-its-thickness.md","tracking/deviations/15-05-images-keep-their-file.md","tracking/deviations/15-06-browser-screen-is-the-canvas.md","tracking/deviations/15-36-skia-hears-no-lost-context.md","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DispatcherTimer.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_CompositionTarget.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueue.cs.json","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Windows/System/Given_DispatcherQueueTimer.cs.json"]
covered_digest: "v4:sha256:69cbea66d65289fce48e629d957eac368358ac60fc46c267b429bc3817b901cc"
behavior_unverified: 2
overrides_applied: 0
decision_coverage: {honored: 16, total: 16, not_honored: []}
gaps: []
human_verification:
  - test: "Use the catalog on Windows and in the browser, change display scale, minimise and restore."
    expected: "Usable pages and sharp, correctly positioned controls, with no regression from Phase 12."
    why_human: "Checklist points 1, 2 and 4 require real interaction and display changes."
  - test: "Run the graphics driver restart, hardware GL comparison and visible-window harness."
    expected: "Recovery and a responsive page, a passing hardware capture and 15 successful scenarios."
    why_human: "Checklist points 3, 5 and 6 require the owner's local Windows desktop and graphics hardware."
behavior_unverified_items:
  - truth: "The interactive Windows and browser experience matches Phase 12."
    test: "Checklist points 1, 2 and 4."
    expected: "No regression in responsiveness, scaling or restore."
    why_human: "No owner observations are available."
  - truth: "A real graphics driver restart leaves the catalog usable."
    test: "Perform checklist point 3 on physical OpenGL hardware."
    expected: "The page responds after the restart. Record the query name, messages or absence of messages and the outcome."
    why_human: "An injected status exercises the branch. This machine used software fallback."
deferred:
  - truth: "Guard against handlers changing scale indefinitely."
    addressed_in: "Phase 28"
    evidence: "28-09-PLAN.md on phase-28/planning explicitly assigns T-15-18 to handler nesting, with 28-10 as fallback."
  - truth: "Reload image variants after a display scale change."
    addressed_in: "Phase 24"
    evidence: "D-09 and CO-176 explicitly assign image reselection to Phase 24."
---

# Phase 15 — One Host Driver verification

**Goal** — Windows, browser and headless run on one host driver with one frame scheduler, which can pause, resume, end and start again.

**Owner verification pending** at `560e0c00`. The first local review found a Windows test gap. [Windows CI](https://github.com/kazo0/uno-rust/actions/runs/53285852509/job/165019021387) subsequently confirmed a successful unfiltered workspace run at that revision. All six [owner checks](15-OWNER-CHECKS.md) remain open under the [January 1 decision](../../OWNER-RETURN.md).

## Goal achievement

### Observable truths

The score covers six roadmap criteria and seven grouped plan obligations. Repeated expectations across plans count once. Four roadmap criteria and all seven supporting obligations have direct evidence.

| ID | Truth | Status | Evidence |
|---|---|---|---|
| 1 | The catalog runs on the shared driver on Windows, in the browser and headless, with the same pictures, limits and tests as before. | VERIFIED | All three paths use HostDriver. The unfiltered Windows suite, image comparisons, browser pairs and size check passed. Physical GL is a separate owner check. |
| 2 | Ten starts in one process each show a working page after hiding and resuming. | VERIFIED | Headless `ten_starts_in_one_process`, ten cycles on each browser backend and the Windows `ten_starts` scenario passed. On the local disconnected desktop the first screen read failed before minimisation. |
| 3 | A hidden or idle catalog draws no frame and does not wake up for five seconds. | VERIFIED | Windows idle counts stayed at (2 frames, 2 wakes), minimised at (22, 3), across five seconds. Both later failed pixel comparison. Browser foreground and hidden turns, frames and RAF calls stayed at zero. Headless `an_idle_page_asks_for_nothing_for_five_seconds` passed. D-06 preserves app timers outside the browser. D-07 excludes a blinking caret. |
| 4 | When the display scale changes, all elements are laid out again at the new scale, and the app gets `DisplayInformation.DpiChanged`. | VERIFIED | `every_element_is_measured_again` includes open popups. The 2,000-level walk, detached shape, fresh-page comparison, combined size/scale, unchanged scale, empty root and `dpi_changed_comes_once_and_last` passed. The Windows handler read its window and browser tests observed scales 2, 1.5 and 1. |
| 5 | A person uses the catalog on Windows and in the browser, minimises and restores it and changes the display scale, and finds nothing worse than in Phase 12. | UNCERTAIN · WARNING | No owner answers. The modal-loop and browser automation cover only part of this comparison. |
| 6 | The Windows host asks the graphics driver whether the GL context was reset. After a real reset the page comes back, also when neither Skia nor SwapBuffers reported an error. | PRESENT_BEHAVIOR_UNVERIFIED · WARNING | Before/after reset tests passed. Injected status `0x8254` entered recovery, then the local window comparison failed. The injected scenario passed in CI. Real reset and hardware presentation remain open under D-08. |
| 7 | Frame scheduling, input, commit order and retry boundaries (01, 07) | VERIFIED | `a_failed_first_frame_is_owed`, `the_pause_doubles_to_one_second`, `a_frame_commits_before_the_settle_rounds`, `every_way_out_of_redraw_rests` and `each_kind_of_change_is_drawn` passed. |
| 8 | Queue replacement, monotone time, priorities and timer isolation (02) | VERIFIED | `an_old_queue_that_goes_last_takes_nothing_away`, `an_old_timer_stops_no_new_one`, advance, longest interval, tick boundaries and priority tests passed. |
| 9 | Normal end releases app state and tolerates repeated calls (04, 11) | VERIFIED | `end_twice_and_calls_after_it_do_nothing`, `an_end_leaves_nothing_alive`, pending load, tooltip, repeater, key tip, font and next-app tests passed. |
| 10 | Queue-free roots and thread exit are safe for the tested lifetimes (10) | VERIFIED | `the_silent_walk_runs_no_code_of_the_app`, replacement queue, retained popup/root and child-process exit tests passed. See T-15-11 below. |
| 11 | Browser deadlines, cancellation, visibility and restart work (06) | VERIFIED | A 600,000 ms deadline became 60,000 after clock advance. Cancellation, hidden work, failed-start recovery, quiet ends, stable pictures and clicks passed on both restart paths. |
| 12 | Windows scheduling, teardown, event isolation and injected reset handling (03, 07, 08) | VERIFIED | `a_run_ends_in_order`, `a_run_that_fails_leaves_nothing`, `an_event_of_another_window_is_dropped`, `the_modal_loop_keeps_drawing`, robust-context fallback and reset unit tests passed. Visible results are assessed in 1, 2 and 6. |
| 13 | Carryovers and the pending owner record are explicit (09) | VERIFIED | CO-176 through CO-178 are in [carryover](../../research/v1.0-CARRYOVER.md). Point 3 links to the reset record. The answer fields are blank. |

### Required artifacts and key links

The plan queries found 22/22 artifact declarations and 21/21 link patterns after the checklist update. Recording the owner's actual result remains pending. Paths below are relative to the indicated crates or repository root.

| Plans | Artifacts and data flow | Result |
|---|---|---|
| 01, 04, 11 | `uno-element/src/host_driver.rs:232–479` combines queue deadlines with `composition_target::frame_status`. Input advances time, frame commits precede settling, failures pause for 16–1,000 ms. End calls `Application::exit`, detaches content, pumps bounded rounds, clears handlers and pools, then releases pending images. `uno-host-headless/src/headless_host.rs` replays its snapshots. | WIRED |
| 02, 10 | `uno-dispatch/src/dispatcher_queue.rs:92,196–221` delegates to `uno-host/src/lib.rs:248–298`. Queue identity controls removal. `content_root.rs` selects normal leave or `live_tree.rs:389` silent leave. | WIRED |
| 05 | `content_root.rs:330–384` stores metrics and window bounds, invalidates the visual tree and popup children, raises window and root changes, updates triggers and popups, then notifies DPI. `uno-capi/src/host_contract.rs:672` reaches the same setter. The image deviation is recorded in `tracking/deviations/15-05-images-keep-their-file.md`. | WIRED |
| 06 | `uno-host-wasm/src/lib.rs:315–437` maps driver answers to host delays, frames and visibility. `apps/catalog/web/pump.js:84–187` rechecks deadlines, cancels stale timers and resumes on visibility. | WIRED |
| 03, 07, 08 | `apps/catalog/src/main.rs:125–175` calls the Windows host then shell shutdown. `uno-host-win32/src/element_host.rs:121–163` uses the run's driver. `host.rs:602–666,890,1385` controls redraw, waits and teardown. `render_thread.rs:318–353` checks reset around replay/present. `surfaces.rs:474–480` calls the resolved function and abandons a lost context. | WIRED |
| 09 | [Owner checklist](15-OWNER-CHECKS.md) → [reset record](../../../tracking/deviations/15-03-asks-for-a-reset.md) | PARTIAL · owner result pending |

### Behavioral spot-checks and test quality

The local logs and test assertions were checked against `560e0c00`. In [Windows CI](https://github.com/kazo0/uno-rust/actions/runs/53285852509/job/165019021387), the Tests step runs `cargo test --workspace --no-fail-fast` under pipefail. The Windows harness calls `run_all` without a scenario argument and fails the process on any error in SCENARIOS or WAITING. This establishes the automated Windows result independently of the local failures. A physical trial remains pending.

| Check | Observed result |
|---|---|
| `cargo test --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` | Exit 101. Standard harnesses reported 6,691 passes, one ignored control-template doctest and one intentionally filtered desktop injection test. The separate `surface_loss_win32` harness passed four and failed eleven. |
| Windows build, Clippy, port, stub, core purity, Skia and plan gates | Passed. The compiled Fluent run passed 558 tests. See [15-09](15-09-SUMMARY.md) for the remaining build matrix. |
| `cargo xtask image-diff --all` and GL capture | 83 fresh and one stored comparison passed. The GL-policy capture differed at 0/70,236 pixels after fallback to software on OpenGL 1.1. Point 5 is required. |
| Browser package and scenarios | Release package 20,291,714 wasm bytes. Metrics 3 tests, measure 31 assertions, input-fonts 363, pump 249, surface 168, pairs 564. Raster 65/65 and WebGL 195/195 within bounds. |
| `cargo xtask size` | Windows 7,011,840 → 7,019,520 bytes, up 7,680 of 27,000 allowed. Fixed maximum 7,119,974 leaves 100,454 bytes. Plan 15-06 separately reported wasm growth of 13,292 against 10,000. The owner approved individual overages within the fixed total on January 1, item 5. The current package alone cannot reproduce that historical delta. |

| Test files | Requirements | Active | Skipped | Circular | Strongest assertion |
|---|---|---:|---:|---|---|
| Element `host_driver.rs`, `ends.rs`, dispatch `dispatch.rs`, `upstream_timers.rs` | HOST-02 | 49 + 31 + 24 + 14 | 0 | No | State transitions, event sequence and process exit |
| Element, headless and Fluent `display_scale.rs` | HOST-03 | 13 + 2 + 1 | 0 | No | Ordered events, values and changed vs fresh rendering |
| Headless `idle.rs`, wasm `driver.rs`, catalog `restart.rs`, `missed_frames.rs` | HOST-01, HOST-02 | 9 + 11 + 3 + 6 | 0 | No | Timed work, restarts and forced redraw comparison |
| Windows `render_thread.rs`, catalog `surface_loss_win32.rs` | HOST-01, HOST-02 | 18 + 15 | 0 | No | Failure ordering and client pixels. Eleven client checks failed locally. All passed in Windows CI. |

Repeated pictures measure consistency. Existing goldens supply the independent comparison. The diff from `18665065` leaves all three golden directories, GL policy, lockfile and size budget unchanged.

### Requirements coverage

| Requirement | Plans | Finding |
|---|---|---|
| HOST-01 | 01, 03, 05–07, 09 | Automated checks passed. The physical GL comparison and catalog walkthrough remain open. |
| HOST-02 | 01, 02, 04, 06–11 | Automated restart and idle tests passed across all three hosts. The owner will check restore behavior. |
| HOST-03 | 05–07, 09 | SATISFIED in automated layout and event tests. Physical scale comparison remains open under criterion 5. |

No orphaned Phase 15 requirements. HOST-04 belongs to Phase 16.

### Decision Coverage

All trackable CONTEXT.md decisions are honored by shipped artifacts. The query matched 16/16 decisions. This checks coverage only.

### Anti-patterns and open decisions

No unresolved debt markers, disabled sole proofs or user-visible stubs surfaced in the changed implementation. **Unverified-prohibition — human review recommended.** Twelve plan declarations are marked unverified. The review found no new loop or end registry in the driver, blocking reset wait, broader browser borrow, synthetic input in the loss tests, invented owner response or personal path in the checklist. The historical red run for CO-66 was not repeated. These observations are advisory.

Two test-tier constraints need explicit review. Plan 15-08 says to avoid screen dependence. `watch_start` compares the window's own device context via `GetDC(hwnd)` and `GetPixel` before keeping the first capture. That still requires readable pixels. Preserve the visible-window test and consider isolating the capture-only ten-cycle proof. The later timeout-only change to `catalog.mjs` in `2dfa5804` postdates plan 15-06, which reserved that file for concurrent work, and leaves comparison limits intact.

[Security review](15-SECURITY.md) and [review fixes](15-REVIEW-FIX.md) document T-15-11. Late thread teardown can retain the tree until process exit if framework tables have gone. Owner acceptance is pending. Phase 28 covers repeated handler recursion. Phase 24 covers image reselection. C API delayed frames and input timing remain CO-177 and CO-178 for the projection milestone.

### Human verification required

Use [15-OWNER-CHECKS.md](15-OWNER-CHECKS.md) at `560e0c00`. Record the owner's own result, date, device kind and commit for each point.

1. Use the Windows catalog, drag, resize and restore. Input should respond and the ring should continue during dragging.
2. Change physical display scale and back. Check sharpness, layout and restored positions.
3. Perform the owner's physical GL trial. Record the query and exact messages or silence. Under D-08, silence can count only after a real trial with a working page and the injected proof.
4. Use the browser, switch tabs, restore and zoom. Check responsiveness and layout against Phase 12.
5. Compare the hardware GL picture at the matching scale. Require `RESULT=PASS` without software fallback.
6. Rerun the Windows loss harness on an unlocked desktop. Require fifteen passes. Zero readable points leaves the check open.

**Plan 15-09 checkpoint** — Points 1 to 4 above, and point 5 when it is asked for

**Expected** — An answer of the owner for each point, with device and commit, and the "GL" lines of point 3 or the word that there was none

**Why human** — Dragging a window, a real display scale and a restart of the graphics driver need a person at the machine, and only the owner may give the result (D-93)

### Gaps summary

The successful unfiltered Windows run closes the automated gap identified during local verification. Roadmap criteria 5 and 6 still require the owner. Keep the six checklist entries open until the owner reports them.

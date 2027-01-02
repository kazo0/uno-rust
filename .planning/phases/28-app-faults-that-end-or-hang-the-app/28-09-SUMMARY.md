---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 09
subsystem: events
tags: [reentrancy, callbacks, display-scale, binding, unhandled-exception]
requires:
  - phase: 28-03
    provides: "The nesting guard and the distinction between app and framework listeners"
  - phase: 28-04
    provides: "The debug assertion on open DependencyObject accessors"
  - phase: 15
    provides: "ContentRoot.set_metrics and deferred display notifications"
provides:
  - "Direct callbacks share the same recursion limits and single report as routed events"
  - "Bounded regressions for both recursive display-scale notifications"
affects: [28-08, 28-10]
actuals:
  tasks: 3
  plan_head_before: 6d333b77c63bb38ddb613ac0ed1342d3f0b62a14
  plan_head_after: d516da5ea8bcf6bb8d511962c548171daebdefbf
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-element/tests/direct_handlers.rs
    - tracking/deviations/28-09-direct-handlers.md
  modified:
    - crates/uno-element/src/repeater/items_source_view.rs
    - crates/uno-element/src/repeater/layout.rs
    - crates/uno-element/src/repeater/selection_model.rs
    - crates/uno-element/src/virtualization/item_container_generator.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_container_content_changing.rs
    - crates/uno-element/src/access_key_manager.rs
    - crates/uno-element/src/automation/automation_event_sink.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/src/dialogs/content_dialog.rs
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/src/focus_async_operation.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/xaml_root.rs
    - crates/uno-props/src/theming.rs
    - crates/uno-binding/src/property_path_listener.rs
    - crates/uno-imaging/src/bitmap_image.rs
    - crates/uno-imaging/src/image_source.rs
    - crates/uno-appmodel/src/lib.rs
    - crates/uno-appmodel/src/clipboard.rs
    - crates/uno-appmodel/src/display_information.rs
requirements: [OBJM-10]
requirements-completed: []
status: checkpoint
---

# Phase 28 Plan 09 — Direct callbacks

A recursive callback now stops at the shared limit. Each callback keeps its place in the synchronous call order. A refused call leaves the next listener eligible to run. The app gets one report once the chain unwinds.

## Local commits

| Commit | Work |
| --- | --- |
| `37c0376c` | Selection, repeater, generator and phase callbacks, with collection recovery tests |
| `d516da5e` | The other direct calls, display-scale cases, registration audit additions and deviation record |

## Registration audit

The guard uses the function pointer, context and dependency object where available. The App limit is 250 levels or 512 KiB for a callback already running. Framework and shared lists use the hard limit of 300 levels or 640 KiB. They also run during the quiet final transfer.

| Calls | Registered listeners and disposition |
| --- | --- |
| SelectionModel.SelectionChanged, PropertyChanged, ChildrenRequested | App. All three guarded. The first two drive the selection and shared collection tests. |
| ItemsSourceView.CollectionChanged | Framework. ItemsRepeater and SelectionNode subscribe. Also tested with an observer during a quiet transfer. |
| Layout.MeasureInvalidated and ArrangeInvalidated | Framework. ItemsRepeater subscribes. Both tested recursively. |
| ItemContainerGenerator.ItemsChanged | Framework. VirtualizingPanel subscribes. Tested with a quiet refresh and actual ListView containers. |
| ContainerContentChanging phase | App. Guarded at the queued invocation. A newly registered phase normally waits for another tick. |
| ICommand.Execute and CanExecute | App. The ButtonBase listener on CanExecuteChanged stays Framework. Refused CanExecute returns Some(true) until the outer answer arrives. The tests check the outer answer before another change and an ordinary click after a stop. |
| FocusManager static events | App. Activation permits the focus change used to re-enter GettingFocus. |
| Focus and ContentDialog completion | App. A late registration and a stored handler use the same guarded call in each operation. Tests set Completed again after completion. |
| AccessKeyManager.IsDisplayModeEnabledChanged | App. Enter and exit alternate in the test. |
| XamlRoot.Changed | App. Guarded after copying the list. |
| Theme change, both passes | Framework. FrameworkElement, icons, text, Storyboard and ThemeResource listen. The post-walk listener can start another walk. |
| PropertyPathListener | Framework. BindingExpression subscribes. The test starts a new path through a BindableObject at each level. It checks the target before recovery and after another source change. |
| ImageSource delivery and invalidation | Framework. Image and ImageBrush subscribe to delivery. ImageBrush listens for invalidation. The invalidation test alternates the URI without loading an asset. |
| BitmapImage.ImageOpened and ImageFailed | App. Both snapshot loops are guarded. The normal decode runs on a later pump. |
| Clipboard.ContentChanged, DisplayInformation.DpiChanged and OrientationChanged | App. Each supplies its own diagnostic to ChangedHandlers.raise. The orientation test uses a quiet transfer. No clipboard operation was needed. |
| Automation event sink | Additional Framework callbacks. This is the host bridge. Its public listener query can immediately ask itself again. Guarded the query and the four synchronous notifications. |
| Direct manipulation | Additional Framework callbacks. ScrollContentPresenter registers the table. Guarded both delta paths, starting, interruption, inertia and completion. A skipped offer makes no claim and a skipped delta leaves the remainder intact. |
| x:Bind Changes.notify and ObservableVector | Existing guards from 28-07. No edits. |
| Rendering, timers, build-tree work, render-target completion and host services | Frame, dispatcher or host driven. Unchanged. |
| Application.UnhandledException | The reporter itself. The existing reporting and teardown protections stay in place. |

The extra files are `clipboard.rs` for a specific diagnostic and the two callback tables found by the search in `automation_event_sink.rs` and `direct_manipulation.rs`. Both scale tests go through `ContentRoot::set_metrics`. Its existing order and pending-change bookkeeping needed no changes.

## Evidence before and after

Each test callback stops itself at 310 calls or 700 KiB of stack even without a working guard. The failures below were ordinary test assertions. No fault probe needed an overflow.

- Task 1 had three failures. One was `MeasureInvalidated after 310 calls: []`. SelectionChanged and PropertyChanged also reached 310 with no report. After the guard the virtualized ListView and the ItemsRepeater displayed the last edit after one layout and pump.
- Task 2 had twelve failing probes. Both scale paths reached 310 without a report, including `DpiChanged after 310 calls: []`. The original CanExecute chain only stopped at the framework event, reported as `XamlUICommand.3283`. A pre-walk theme notification already skips a node in progress, so the test uses the post-walk notification, which reached 310 on the original code.
- With the changes, both scale cases stopped at 250 on Windows. Each then observed just XamlRoot.Changed followed by DpiChanged on a fresh scale change and no events on an unchanged scale. Both Completed cases and Execute exercise the exact 250 boundary. MeasureInvalidated reaches 300.
- The two existing checks of a chain of 100 bindings passed. The measured debug high-water mark was 200 handlers and 560,480 bytes on Windows, including the 1 MiB stack case.

## Upstream and deviation

Checked the pinned SelectionModel and Layout event invocations, ButtonBase command calls, Uno window publication and Win32 DPI notification order. The corresponding selection notification tests and window-root test are already ported. Uno's `When_Command_Never_Stops` concerns a pending asynchronous command and focus, and explicitly excludes NativeWinUI. It has no recursive command. The direct recursion limits are specific to this port. `tracking/deviations/28-09-direct-handlers.md` records the difference and the tests. No upstream expectation or disposition changed.

## Verification on Windows

- Task 1 ran the element suite with 4,056 passing tests and one ignored doctest. The final focused suite had 117 passes, including all 17 direct-handler cases, the teardown suite, both display paths, direct manipulation and the listener audit.
- Task 3 already had the debug panic and its unit test from 28-04. No open accessor needed repair. The expected panic passed in debug and was absent in release. The property suite passed 156 debug and 155 release tests. No unexpected open-borrow panic or stack overflow appeared in the logs.
- The workspace build and Clippy over all targets with warnings denied passed. The stub, core purity and Skia gates passed. The Windows size check measured 7,047,168 bytes against the unchanged 7,119,974 maximum. The WebAssembly adapter passed all five groups.
- The combined workspace run with `--no-fail-fast` reached its 40-minute limit in `navigation_fluent`. That suite finished in the separate run of the remaining crates. The only local filter was `--skip synthetic_touch_and_pen_streams_arrive_as_input_events`. An unfiltered CI run is still required.
- The package runs and the completed catalog portion cover the workspace. The table counts each package once. The two host assertions and the Windows screen reads failed in the combined run too. The closed-phase 1–9 port-status check passed with `--test-log target/28-09-test.log`, the concatenated output and error logs from all three runs.
- The diff from `6d333b77` is empty for the host and dispatcher crates, CompositionTarget, ToolTip, ScrollViewer, `tests`, the lockfile and the size budget. No central planning state changed.

| Coverage | Passed | Failed | Other |
| --- | ---: | ---: | --- |
| uno-element, uno-appmodel, uno-binding, uno-imaging, uno-props | 4,444 | 0 | One ignored ControlTemplate doctest |
| Other packages apart from catalog | 2,330 | 2 | One filtered desktop injection case |
| Catalog standard tests | 106 | 0 | Completed before the combined timeout |
| Catalog custom surface-loss harness | 4 | 11 | Each failure read 0 of 100 screen points |

## Integration checks before 28-10

The two host tests still request an error and retry after a layout invalidation loop. Both logs show the 28-05 recovery diagnostic followed by a successful frame. The tests, host driver and layout manager are unchanged from the plan base. The integrated `crates/uno-element/tests/host_driver.rs` already checks both behaviors with different inputs. Its repeated invalidation draws the last layout without a retry. A missing RelativePanel constraint target exercises the actual error and backoff path. Host changes belong to integration and were excluded by this plan.

| Test | Failure |
| --- | --- |
| `crates/uno-host-headless/tests/idle.rs:242`, `a_frame_with_an_error_does_not_stop_the_next` | `expect_err` received `()` |
| `crates/uno-host-wasm/tests/driver.rs:244`, `a_frame_that_fails_is_tried_again_after_a_pause` | `host.frame(now).is_err()` was false |

The Windows surface-loss harness reproduced the screen-read issue recorded by 15-09. No screen expectations, test filters in source or device settings changed.

## Integration with 28-08 and the Phase 15 hosts

At `46870f74` the two host tests above still failed. In `237d17f3` the tests distinguish a recovered layout loop from a missing RelativePanel constraint target. A loop draws the last layout, reports once and permits an immediate ordinary frame. An invalid target returns RelativePanelNameNotFound and backs off. Both hosts draw again after the constraint is repaired. The browser test checks 16 ms and 32 ms delays.

The combined workspace built and passed Clippy with warnings denied. All 194 tests across 14 focused binaries passed without filtering, including both display recursion paths for T-15-18, the 5,000-element hit test and panel teardown, C API recovery, listener audit and host suites. A separate scan of the three host suites excluding only intentional runaway cases passed 69 tests with no unexpected stop diagnostic. The full phase scan, unfiltered CI and manual verification remain open.

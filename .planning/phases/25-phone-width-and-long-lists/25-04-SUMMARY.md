---
phase: 25-phone-width-and-long-lists
plan: 04
subsystem: layout
status: complete
workspace-tests: failed
tags: [effective-viewport, navigation-view, virtualization, zoom, clip]
requires: [25-01, 25-03]
provides:
  - Effective viewport updates after a listener or its ancestor moves
  - Clipping of scroller viewports before projection into content coordinates
  - Phone menu and zoomed list coverage with ten more upstream cases
affects: [25-08, 25-09]
actuals:
  tasks: 2
  commits: 3
  plan_head_before: 5fae876aa3ca186b21489f831a1d209e64001875
  plan_head_after: dc541996e607fd0baae3f779e73c275cbd14e383
key-files:
  created:
    - crates/uno-theme-fluent/tests/navigation_phone.rs
    - tracking/deviations/25-04-viewport-after-transform.md
  modified:
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/geometry.rs
    - crates/uno-element/src/scroll_content_presenter.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_window_management.rs
    - crates/uno-element/tests/effective_viewport.rs
    - apps/catalog/tests/phone_width.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_EffectiveViewport.cs.json
requirements-completed: []
coverage:
  - id: D1
    description: The first phone opening realizes every menu item.
    requirement: CTRL-06
    verification:
      - {kind: integration, ref: "cargo test --locked -p uno-theme-fluent --test navigation_phone", status: pass}
      - {kind: integration, ref: "cargo test --locked -p catalog --test phone_width", status: pass}
      - {kind: integration, ref: "cargo test --locked -p catalog --features compiled --test phone_width", status: pass}
    human_judgment: false
  - id: D2
    description: Transform changes are bounded per frame and clipped and zoomed viewports follow the visible content.
    requirement: CTRL-07
    verification:
      - {kind: integration, ref: "cargo test --locked -p uno-element --test effective_viewport --test layout_limits", status: pass}
    human_judgment: false
completed: 2027-01-02
---

# Phase 25 plan 04

## First opening and frame scheduling

At 360 × 640 with animations on and no selection, the first opening made **1 of 3** Fluent items before the change and **3 of 3** afterward. All 24 combinations now realize and size all 3 or 10 rows at 360 × 640, 390 × 844 and 360 × 1500, with and without selection and animations. The catalog started without a selected page made **1 of 10** at 360 px. It now shows **10 of 10** and Settings at 360, 390 and 412 px in both builds. Navigating to Buttons before opening masked the catalog failure. See `25-04-red-nav2.log`, `25-04-red-catalog-startup.log` and `25-04-red-catalog.log`.

**ff911293** records changed matrices per content root. The layout manager uses weak references keyed by address, so a thousand writes to one transform leave one entry and removal can release the element. The first pass after the animation tick checks whether a listener or its ancestor moved. Only that pass takes the notes. UpdateLayout and later passes in the same frame leave new notes for the next frame. A callback that always moves can keep requesting frames. The existing layout budgets and error path still apply to callbacks that invalidate layout.

The headless driver originally delivered one callback and then stopped. Visual sync clears the thread's frame request, so frame status now also checks the window's pending notes. The test that draws only when requested receives four callbacks for the initial layout and three moves, then reaches idle. The other regressions cover a second window, a repeated matrix, a sibling moving over ten frames, and a continuously moving listener. Before the fix, moving the ancestor raised zero events instead of one. See `25-04-red-element.log`, `25-04-green1.log` and the deviation record.

## Scrollers and zoom

**7666533c** intersects the scroll port with the presenter's Clip and the ScrollViewer's Clip in presenter coordinates. In the failing test the child received (0, 0, 200, 100) instead of (20, 10, 180, 60). The test also covers replacing the presenter's clip, scrolling and editing the viewer's geometry in place. Reusing the geometry owner links lets these edits request a viewport update without invalidating layout. The changes in content_root.rs and geometry.rs support window ownership and in-place clip updates beyond the plan's initial file list.

All ten cases from Uno at `2644c82a6f` passed on the first run, before the scroller fix. These include the alignment and sizing matrix, non-scrollable axes, nested scroll edges, stacked items, two ordinary clip cases and three initial transform cases. No upstream expectation changed. Ordinary element clips leave the effective viewport alone. The tracker now lists 20 ports and the existing ignored native-only empty test. See `25-04-red-ports.log`.

The first zoom checks passed for both controls, so panel logic stayed unchanged. The final fixtures use 1,000 data records and generated rows. Without Fluent a ListViewItem had zero height with just a DataTemplate, so its container style sets the same 20 px row height as the repeater template. The tests verify each visible row's position, scale and height and fewer than 200 realized rows at zoom 0.5, 1, 2 and 4 and offsets 0, 400 and 3000. See `25-04-green-template.log` and `25-04-green-style.log`.

## Size and release timings

Windows dist hello measured **7,051,776 → 7,052,288 → 7,052,800 bytes** at the base, after the transform change and after clipping. Growth was 1,024 of 2,560 bytes. The unchanged total cap of 7,119,974 leaves 67,174 bytes. See `25-04-before-size.log`, `25-04-task1-size.log` and `25-04-size.log`.

The release loader's `page_open --check` ran before any edits and after all builds. No owner limit is set. The initial and final seven-run minima in milliseconds are below. An intermediate run during concurrent builds had substantially higher times across the board, including 17.3 ms for Buttons, so the D-05 comparison also used alternating processes under the same load. See `25-04-before-page.log`, `25-04-task1-page.log` and `25-04-after-page.log`.

| Page | Before | After |
|---|---:|---:|
| Buttons | 10.6 | 10.7 |
| Toggles | 23.7 | 23.4 |
| RangeProgress | 17.7 | 17.9 |
| TextInput | 42.2 | 41.7 |
| Lists | 25.1 | 24.5 |
| Dropdowns | 14.6 | 14.8 |
| FlyoutsDialogs | 9.6 | 9.9 |
| CommandsLayout | 27.2 | 27.6 |
| NavigationView | 28.3 | 28.4 |
| TabView | 15.2 | 15.4 |
| Settings | 13.0 | 13.2 |

**D-05 retained.** The largest increase in the paired minima was 0.99% for Buttons. Neither comparison exceeded 5% on any page. SplitView and NavigationView code stayed unchanged. The following measurements use the original executable saved at the base and the rebuilt executable. Each page ran in 21 pairs of fresh processes with alternating order, 462 starts in all, after the workspace tests. Before and After are minima in milliseconds. See `25-04-pairs.cjs`, `25-04-pairs.log` and `25-04-comparison.log`.

| Page | Before | After | Change | Median before | Median after |
|---|---:|---:|---:|---:|---:|
| Buttons | 10.507 | 10.611 | 0.99% | 11.091 | 11.044 |
| Toggles | 23.454 | 23.372 | -0.35% | 24.348 | 24.520 |
| RangeProgress | 17.558 | 17.486 | -0.41% | 18.210 | 18.090 |
| TextInput | 40.693 | 39.543 | -2.83% | 42.831 | 42.277 |
| Lists | 24.432 | 24.442 | 0.04% | 26.549 | 25.255 |
| Dropdowns | 14.781 | 14.675 | -0.72% | 15.590 | 15.617 |
| FlyoutsDialogs | 9.864 | 9.701 | -1.65% | 10.504 | 10.326 |
| CommandsLayout | 27.763 | 27.440 | -1.16% | 29.040 | 28.460 |
| NavigationView | 28.500 | 28.555 | 0.19% | 30.075 | 29.463 |
| TabView | 15.376 | 15.254 | -0.79% | 15.876 | 15.968 |
| Settings | 13.044 | 12.964 | -0.61% | 13.659 | 13.598 |

## Verification

Local logs are under the ignored worktree `target/` with the `25-04-` prefix. The starting revision is in `25-04-base.txt`. The branch already included main at `d7ab2bc8` with phases 15 and 28.

| Check | Result and logs |
|---|---|
| Locked workspace build and strict all-target Clippy | Passed. See `build.log`, `clippy-focused.log`, `clippy.log`, `build-final.log` and `clippy-final.log`. |
| Element tests | 25 effective viewport, 13 layout, 26 layout limits, 3 listener doors and 41 ScrollViewer viewport tests passed. See `element.log`. |
| Navigation and phone tests | 94 existing navigation tests and 2 new phone tests passed. All 7 catalog phone tests passed in each build. See `navigation.log`, `phone.log` and `compiled.log`. |
| Exact test names | 19 individual invocations each passed one test. See `exact.log`. |
| Locked workspace tests | **Failed**, exit 101. 7,002 passed, 11 failed, 1 ignored, 1 filtered. See `workspace.log` and details below. |
| Port status | Passed for closed phases 1 through 9 against the unedited workspace log after the test change below. See `port-status-final.log`. |
| Image comparison | 83 fresh comparisons passed. The existing s01-scene evidence passed without a fresh render. See `image-diff.log`. |
| Other gates | XAML check, stub gate, core purity and Skia gate passed. Plan gate against main with plans 25-01 through 25-04 found zero issues. See `xaml-check.log`, `stub-gate.log`, `core-purity.log`, `skia-gate.log` and `plan-gate.log`. |
| Size report | Passed. Compiled 10,149,888 bytes across 59 units and whole theme 10,499,584 bytes across 112 units. See `size-report.log`. |
| Wasm Adapter | Passed, 12,401,649 Wasm bytes, five groups and final Node line `ADAPTER_OK 5`. See `adapter-retry.log` and `adapter-node.log`. |

**dc541996** moves the expected before and after rectangles into the three ported tests that shared a helper. The first port-status check reported no assertions in their bodies. See `port-status.log`. After this test-only change, all 25 effective viewport cases passed with workspace features, and the three exact tests passed individually. See `element-final.log` and `exact-final.log`. The full workspace run preceded this assertion relocation.

The first Adapter attempt ran out of space on X: writing its disassembler control file. See `adapter.log`. The retry used temporary junctions to the dedicated C: target for Adapter output and evidence. After space recovered, both temporary junctions were removed, the original directories restored with fresh results and the link map copied back. The original Windows target junction and caches stayed in place.

### Workspace failures and checkpoints

The Rust harness reported 6,998 passes. The separate catalog `surface_loss_win32` runner passed four scenarios and failed eleven, each with 0 of 100 readable window points on the disconnected desktop. The failures were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. These match the prior run. No other target failed.

The existing control_template.rs doc example at line 13 was ignored. Only `synthetic_touch_and_pen_streams_arrive_as_input_events` was filtered to avoid desktop input. A connected Windows run remains open. No physical device, browser reference, macOS or Linux run was performed. The owner still sets the page budget and reviews the viewport deviation. Central planning updates and publication belong to the parent.

## Self-Check: PASSED

All three scoped commits are present, the tracker has zero waiting rows, and the deviation record has all five fields. The protected paths, Phase 28 guard tests and Cargo.lock are unchanged. See `25-04-static.log`. The workspace remains red on the eleven Windows scenarios above.

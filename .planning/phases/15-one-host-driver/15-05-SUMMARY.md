---
phase: 15-one-host-driver
plan: 05
subsystem: hosting
tags: [host-driver, display-scale, layout, window, display-information, images]

requires:
  - phase: 15-02
    provides: "HostDriver, with the queue, the content root and owe_frame"
provides:
  - "ContentRoot::set_metrics(size, scale) and HostDriver::set_metrics(size, scale, now_ns): one call for both values (HOST-03)"
  - "A new scale measures, arranges and draws every element again, also below elements of a fixed size and in open popups (D-04, CO-54)"
  - "DisplayInformation.DpiChanged once for each new scale, after all other events (CO-71)"
  - "Window.SizeChanged and Window.Bounds come out of the content root, so the C interface and the browser host raise them too"
  - "HeadlessHost::set_metrics, a window that moves to another display"
affects: [15-06, 15-07, 15-08, 24, 28]

actuals:
  tokens: 14321
  tasks: 2
  commits: 3
  plan_head_before: 7c33b4491021273b65c164dceb21ca5fdf1c07b1
  plan_head_after: 76afb243fde474c26ebb74bdec0b32987b085c83

tech-stack:
  added: []
  patterns:
    - "An event that waits is a bit in the content root, taken just before it is raised. A handler that changes the values again raises what is left, and nothing comes twice"

key-files:
  created:
    - crates/uno-element/tests/display_scale.rs
    - crates/uno-host-headless/tests/display_scale.rs
    - crates/uno-theme-fluent/tests/display_scale.rs
    - tracking/deviations/15-05-border-keeps-its-thickness.md
    - tracking/deviations/15-05-images-keep-their-file.md
  modified:
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/host_driver.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/window.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/tests/idle.rs

key-decisions:
  - "Every element is drawn again at a new scale, not only text blocks: the line of a shape changes without a change of its size. WinUI does the same"
  - "The waiting events are bits in the content root, like the staging of Uno, and not local variables of one call"
  - "HostDriver::set_metrics takes the time, because a timer that starts in a SizeChanged handler counts from it"

requirements-completed: []

duration: 100 min
completed: 2027-01-01
status: complete
---

# Phase 15 Plan 05: A new display scale lays out every element again, Summary

**A page that gets another display scale has the sizes, positions and pixels of a page that was made at that scale, apart from the two things named under "What still differs". The app hears of a new size and scale once: `Window.SizeChanged`, `XamlRoot.Changed`, adaptive triggers and light-dismiss popups, and `DpiChanged` last.**

No expectation of an upstream test changed.

## The start commit did not build

`7c33b449`, the merge of phase 14, did not compile. Both errors came from the merge: each side was right alone.

| Error | Cause | Repair in `2af8eaee` |
| --- | --- | --- |
| `PROP_POPUP_PLACEMENTTARGET` not found in combo_box.rs | 14-08 reads the target of the popup, 15-11 gave the popup a weak owner in its place | `popup::owner`, used there and in `placement_target` |
| `uno_element::ThemeAnimationBase` not found in tests/idle.rs of the headless host | 14-06 took the type away, 15-04 wrote a test with it | the test builds its animation with `Storyboard` |

All numbers named BASE below are of `2af8eaee`, because `7c33b449` has none.

## Commits

| Commit | What |
| --- | --- |
| 2af8eaee | fix: the merge of phase 14 builds again |
| 8f4b12d7 | feat: a page at a new scale is the page that was made at that scale (Task 1) |
| 76afb243 | feat: the app hears of a new size or scale once, and DpiChanged last (Task 2) |

## Red runs

| Test | Message before the repair |
| --- | --- |
| `every_element_is_measured_again` | depth 1, in a popup: false |
| `a_tree_of_two_thousand_levels_is_walked` | left 1, right 2000 |
| `a_changed_page_is_a_fresh_page` | 1.25: 64 of 74 elements, the first: Page DesiredSize 344x190.4 vs 344x188, 8791 pixels; 1.5: 64 of 74 elements, 17563 pixels; back at 1: not the page of the start |
| `dpi_changed_comes_once_and_last` | left `["root 400x300 at 1 in 200x100", "state Wide", "root 400x300 at 1.5 in 200x100"]`, right `["window 400x300 at 1.5 in 400x300", "root 400x300 at 1.5 in 400x300", "state Wide", "popup closed", "dpi 1.5 144"]` |
| `size_and_scale_together_raise_one_change` | left `["root 400x300 at 1 in 200x100", "root 400x300 at 1.5 in 200x100"]`, right one line each for window, root and dpi with the new bounds |
| `no_dpi_changed_without_a_new_scale` | left `["root 400x300 at 1.5"]`, right `["root 400x300 at 1.5", "dpi 400x300 at 1.5"]` |
| `a_handler_that_changes_the_scale_again` | the scale of the handler is lost: left (400x300, 1.5), right (400x300, 2.0) |
| `the_event_scale_changed_does_the_same` | no "dpi" line |
| `a_second_call_with_the_same_size_raises_nothing` | left: root with the old bounds, then window; right: window, then root with the new bounds |
| `a_root_without_a_window_and_a_window_without_a_root` | left `["root 400x300 at 1", "root 400x300 at 1.5"]`, right `["root 400x300 at 1.5", "dpi 400x300 at 1.5"]` |

Task 2 was tested against the sources of Task 1, where `set_metrics` was only the two old calls one after the other.

Never red, because they hold what must not change or test something new: `the_same_scale_again_does_nothing`, `a_page_out_of_the_tree_comes_back_right`, `the_driver_takes_the_time_and_owes_a_frame`, `images_keep_their_file`, `the_display_service_answers_the_new_scale_before_the_app_hears_of_it`.

## Checks

On `76afb243`.

| Check | Result |
| --- | --- |
| `cargo test --workspace --no-fail-fast` without the injection test | 6361 passed, 0 failed, 1 ignored (BASE: 6346, 0, 1). The 15 more are the new tests |
| the injection test alone | passes, but prints `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied.`: the session has no desktop |
| `host_driver.rs`, `restart.rs` | 45 passed, 3 passed |
| `application.rs`, `xaml_root.rs` | not edited, 4 passed, 7 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `--target x86_64-unknown-linux-gnu` | exit 0. Cargo itself warns about an unused dependency in crates/uno-host-win32/Cargo.toml, which is not new |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` |
| Candidates against those of BASE | 84 of 84 byte for byte the same |
| `cargo xtask size` | BASE 6,972,928, now 6,973,952: **+1,024**, limit 3,500. `max_bytes` is 7,119,974 |
| uno-theme-fluent and catalog with `--features compiled` | 544 and 113 passed, 0 failed |
| `git diff --stat 7c33b449` over the golden folders, Cargo.lock, size-budget.toml | empty |

**Time** (release, a page of 10,000 elements, four runs): `set_metrics` takes 8.3 to 8.8 ms and the frame after it 217 to 276 ms. The first frame of the same page takes 358 to 379 ms, a frame at rest 10 to 13 ms.

## What still differs from a fresh page

A temporary test changed the scale of all ten catalog pages to 1.25 and 1.5 and compared each with a fresh page. Everything else is the same; this differs:

- **The line of a `Border`** keeps the thickness that was rounded at the old scale, as in Uno. WinUI rounds it when it draws. Record: 15-05-border-keeps-its-thickness.md. It shows on TextInput, Dropdowns, CommandsLayout and RangeProgress.
- **A `Slider`** computes the width of its track and ticks when it is made and when its size changes, as WinUI does. So no repair and no record.

Parts below a collapsed element keep the old layout until they are shown, and then get the new one.

## Deviations from Plan

**1. The merge was repaired first**, see above. It touches popup.rs, combo_box.rs and idle.rs.

**2. Every element is drawn again, not only text blocks.** With text blocks alone the line of a `Rectangle` stayed old: 190 pixels at 1.25 and 352 at 1.5. WinUI draws all again (`m_zoomScaleChanged_ForceRerender`).

**3. A handler that changes the values again.** The plan lets the outer call skip what is out of date. Here each call marks its events as waiting and takes each mark just before it raises the event. So the inner call tells all that is left, with the last values, and the outer call finds nothing. The app then hears `XamlRoot.Changed` once and not twice when the change comes from `SizeChanged`.

**4. Two tests are in other crates than planned.** The headless crate has neither the theme nor uno-appmodel, and a dev-dependency would change Cargo.lock. `a_changed_page_is_a_fresh_page` is in uno-theme-fluent. `dpi_changed_comes_once_and_last` is in uno-element, with a display service of its own. That the headless host answers the new values before the first event is a test of its own in the headless crate.

**5. `HostDriver::set_metrics` takes `now_ns` too**, for timers that start in a handler. It owes a frame only when a value changed.

**6. One more record** than planned, for the line of `Border`.

**7. The popup root itself** is marked for a new sync, not for a new measure. The popups in it are walked one by one.

## Finding: DpiChanged at the start of a Windows app

Read in the source, not run. The Windows host makes the app and binds its content before the window exists, while the root still has the scale 1.0. So on a display that is not at 100 percent the first size and scale of the window are a change for the core, and a handler that was added in `OnLaunched` gets a `DpiChanged` at the start. Before this plan nobody raised that event. Uno raises it only for `WM_DPICHANGED`. The headless host, the browser host and the C interface set the scale before there is content, so they raise nothing.

It is not repaired here, because the host belongs to 15-07. That plan can give the root the scale of the display before it makes the app, or take the first call of `set_metrics` for a start and not for a change.

## For later plans

- **15-06, 15-07:** call `HostDriver::set_metrics` once for size and scale. Before it, update what the display service answers and `uno_imaging::set_display_scale`, as `HeadlessHost::set_metrics` does.
- **15-07:** the finding above. Until then a `DpiChanged` handler on Windows reads the scale of the system and not of its window, because `display_information(0)` is answered so. The image scale of `ElementHost::input` is set after the events, and `apply_window_metrics` sets scale and size in two calls, so its `DpiChanged` comes before its `SizeChanged`. `Window::on_host_size_changed` after a `Resize` event does nothing now and can go.
- **15-06:** until then the browser host sends size and scale as two events, so the app hears `XamlRoot.Changed` twice, and a `DpiChanged` handler reads 1.0, because the browser has no display service.
- **Phase 24:** images keep the file of the old scale (D-09), record 15-05-images-keep-their-file.md.
- **Phase 28:** an app that takes another scale in each `DpiChanged` does not end (T-15-18, accepted by the plan).
- In the headless host `pixels()` is empty between a change of the size in pixels and the next frame.

## Not checked

- A real window that moves between two displays: the session has no desktop.
- A browser. Its host was compiled and tested for the PC only, nothing was built for wasm32 and no page was opened.

## Self-Check: PASSED

The five new files and the three commits named above exist, and each check of the plan was run on `76afb243`.

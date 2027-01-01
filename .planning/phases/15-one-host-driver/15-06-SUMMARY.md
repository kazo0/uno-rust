---
phase: 15-one-host-driver
plan: 06
subsystem: hosting
tags: [host-driver, browser, wasm, idle, restart, display-information]

requires:
  - phase: 15-04
    provides: "HostDriver::end, and a second app on the same thread"
  - phase: 15-05
    provides: "HostDriver::set_metrics, one call for size and scale"
  - phase: 15-11
    provides: "shell::shutdown of the catalog"
provides:
  - "The browser host runs on the shared HostDriver (HOST-01)"
  - "uno_next(now_ms): what is due next, without running anything; the page asks it with the real time"
  - "uno_start(scale): the catalog starts again on the same page after uno_teardown (HOST-02)"
  - "The display service of the browser: scale, DPI, canvas size and orientation (HOST-03)"
  - "The cases restart and idle of the browser scenario pump"
affects: [15-07, 15-08, 15-09, 24, 28]

actuals:
  tokens: 11985
  tasks: 3
  commits: 6
  plan_head_before: 7e0ca8b09787fceb7a8dfe867deb0462f0c228f2
  plan_head_after: 33ee01bc8632382e91b2049355fee12aa678aa3e

tech-stack:
  added: []
  patterns:
    - "A call of the page that carries no time is preceded by a question that does: unoHost.resize asks uno_next first"
    - "The one host of the page lives in uno_host_wasm::page. It leaves its slot before its end runs, so no borrow is open while the app runs"
    - "start and teardown of each page script are a pair; the case restart counts the listeners"

key-files:
  created:
    - crates/uno-host-wasm/tests/driver.rs
    - tracking/deviations/15-06-browser-screen-is-the-canvas.md
  modified:
    - crates/uno-host-wasm/src/lib.rs
    - crates/uno-host-wasm/src/input.rs
    - crates/uno-host-wasm/src/assets.rs
    - apps/catalog/src/browser.rs
    - apps/catalog/src/shell.rs
    - apps/catalog/web/index.html
    - apps/catalog/web/pump.js
    - apps/catalog/web/surface.js
    - apps/catalog/web/input.js
    - tools/wasm/build.ps1
    - tools/wasm/test.mjs
    - tools/wasm/scenarios/pump.mjs

key-decisions:
  - "uno_next does not move the clock of the host, because the time of the next animation frame can be a little earlier; only a resize takes its time over"
  - "The fonts and the package are installed once in main and stay for all later starts, because their bytes are leaked on purpose"
  - "The host slot of the page is not behind the browser feature, so the PC tests the start and the end"

requirements-completed: []

duration: 210 min
completed: 2027-01-01
status: complete
---

# Phase 15 Plan 06: The browser on the shared driver, Summary

**The catalog in the browser draws, waits, hides, ends and starts again through the same `HostDriver` as the other hosts. Ten starts on one page give the same picture each time, with raster and with WebGL2. A page at rest and a hidden page with an endless animation do nothing for five seconds. All pictures are byte for byte those of BASE.**

BASE is `7e0ca8b0`. No expectation of an upstream test changed. `host_driver.rs` was not touched.

## The browser program is 3,292 bytes over the limit of this plan

| Program | BASE | Now | Change | Limit |
| --- | --- | --- | --- | --- |
| `catalog.wasm`, Release | 20,224,406 | 20,237,698 | **+13,292** | 10,000, set by this plan |
| `hello`, Windows (`cargo xtask size`) | 6,973,952 | 6,973,952 | 0 | 500, and `max_bytes` 7,119,974 |

The repo itself has no limit for the browser program. Where the bytes are:

| Build | Size | Over BASE |
| --- | --- | --- |
| after Task 1: the driver, `uno_next`, the display service | 20,227,427 | 3,021 |
| all of the plan, but without the call of `HostDriver::end` | 20,228,362 | 3,956 |
| all of the plan | 20,237,698 | 13,292 |

So 9,336 bytes are the end of the app, which the browser did not contain before, because nobody called it. It is the code of 15-04 and 15-11 that empties the lists of the thread, and criterion 2 needs it. All that is new in this plan costs 3,956 bytes. Tried: keeping the two functions `end` out of line saves 156 bytes, which is not worth two attributes. A smaller end would be a change of `host_driver.rs`.

## Commits

| Commit | What |
| --- | --- |
| 559686d3 | feat: the browser host draws and waits through the shared driver (Task 1) |
| ccc8cacc | feat: the browser page ends and starts again without a reload (Task 2) |
| 3fd09d79 | test: an idle page and a hidden page do nothing for five seconds (Task 3) |
| 17964cd8 | docs: the record of the display service |
| 402ce1c3 | docs: this summary |
| 33ee01bc | test: an animated image plays again when the page is shown again |

## Red runs

Task 1 ran against the old host with a stub: `uno_next` answered like the drain at time 0 that the page used before.

| Test | Message before the change |
| --- | --- |
| `a_timer_after_idle_minutes_keeps_its_time` | left 600000.0, right 60000.0 |
| `unit.recheck_uses_the_clock` | `FAIL unit.recheck_uses_the_clock armed=600000->600000` |
| `the_next_question_runs_nothing` | "the work is due": left (false, -1.0), right (false, 0.0) |
| `a_hidden_page_asks_for_nothing_of_its_own` | left 32.0, right -1.0: the animated image went on |
| `the_display_service_has_the_new_scale`, `a_refused_size_changes_nothing` | the host has no display |
| `a_frame_that_fails_is_tried_again_after_a_pause` | left -1.0, right 16.0: the page never tried again |

Task 2 ran against the old slot, which dropped the old host after the new one was made.

| Test | Message before the change |
| --- | --- |
| `ten_hosts_in_one_process` | left `["make"]`, right `["make", "unloaded", "ended"]` |
| `a_new_host_ends_the_old_one_first` | left `["make", "make"]`, right `["make", "unloaded", "ended", "make"]` |
| `a_start_that_fails_leaves_no_host` | the old host was still there |
| `an_unfinished_load_does_not_stop_the_next_host` | left 0, right 100: the image of the second app never came |
| `pump --case restart` with the nameless listener put back | `FAIL restart.raster.2.the_end_is_quiet {... "idle":true,"listeners":2} listeners at the first end: 1` |
| `pump --case idle` with a `setInterval(host.recheck, 2000)` put in | `FAIL idle.front.five_seconds_no_work`: rechecks 43 before, 46 after |

Both changes that were put in for a red run are out again. The idle page was quiet without a repair, so the last line shows only that the case can fail.

Never red: `a_timer_of_a_size_handler_counts_from_the_last_question` and `unit.resize_hears_the_clock`. They hold something that `uno_next` would have broken, see deviation 1.

## Ten starts on one page

`pump --case restart`, the shell of the diagnostic package, region 1100 x 760. Cycle 0 is the start with the page, the ten after it are an end and a start each. 22 starts in all:

| Start | Renderer | Frame | Hash of the settled picture |
| --- | --- | --- | --- |
| raster, 0 to 4 and 6 to 10 | 1 | 1100 x 760 | aff268d607c1, each time |
| raster, 5 at scale 2 | 1 | 2200 x 1520 | e9dcfa7f41b9 |
| WebGL2, 0 to 4 and 6 to 10 | 2 | 1100 x 760 | 6d4055cf86b6, each time |
| WebGL2, 5 at scale 2 | 2 | 2200 x 1520 | 0564b747308e |

In each cycle the page is hidden and shown, a click opens another page, and after the end ten calls of the module do nothing and print nothing. No listener is left after an end. The place of the input method in a text box is the same in cycle 10 as in cycle 0.

**Memory** of the module, the same with both renderers:

| After cycle | 0 | 1 | 3 | 4 | 5 | 10 |
| --- | --- | --- | --- | --- | --- | --- |
| Bytes | 150,929,408 | 217,382,912 | 217,382,912 | 217,382,912 | 260,898,816 | 260,898,816 |

It grows from 3 to 10, and the cause is cycle 5: a frame at scale 2 is four times as large. A temporary run of 50 cycles with raster, all at scale 1, stayed at 217,382,912 from cycle 1 to cycle 50. The memory only grows in steps of a fifth, so a leak of some hundred KB in a cycle would not show. The case checks that cycle 10 has the memory of cycle 5.

## The quiet window of `measure`

`frames_presented` in the four seconds after a click on TextInput, five runs each:

| | raster | WebGL2 |
| --- | --- | --- |
| BASE | 14, 24, 8, 17, 20 | 9, 15, 12, 17, 5 |
| Now | 25, 5, 25, 28, 19 | 11, 17, 15, 8, 9 |

The window opens with the first frame after the click, so the animation that brings the page in is inside it. The new case `idle` begins when that is over, and there it is 0.

## Checks

On `3fd09d79`. Later commits change only text files and a few lines of `driver.rs`; `port-status`, the tests of the crate and its clippy ran again with them.

| Check | Result |
| --- | --- |
| `cargo test -p uno-host-wasm`, also with `--features corpus` | 62 passed, 0 failed, each |
| `cargo test --workspace --no-fail-fast` without the injection test | 6372 passed, 0 failed, 1 ignored (BASE: 6361, 0, 1). The 11 more are `driver.rs` |
| the injection test alone | passes, but prints `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied.` |
| uno-theme-fluent and catalog with `--features compiled` | 544 and 113 passed, 0 failed |
| `pump`, all six cases | PUMP_OK, 239 checks, 383 s |
| `surface` | SURFACE_OK, 168 |
| `cargo test -p catalog --test browser_metrics`, then `input-fonts`, in one command with no commit between | 3 passed, INPUT-FONTS_OK, 323 |
| `catalog --case pairs` | CATALOG_OK, 564, as at BASE |
| `catalog --case live` | CATALOG_OK, 345, as at BASE |
| `measure --case catalog --package target/wasm/release` | MEASURE_OK, 31 |
| `build.ps1 -Mode Adapter` | exit 0, ADAPTER_SMOKE_OK with 5 groups |
| clippy for the workspace on Windows, and with `--target x86_64-unknown-linux-gnu` | exit 0 both. Cargo itself warns about an unused dependency of uno-host-win32, which is not new |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | 83 goldens, 0 failed; 1 more not rendered in this run, 0 failed |
| Candidates against those of BASE | 84 of 84 byte for byte the same |
| Browser pictures against BASE | all numbers in `pairs.json` are the same, and the 12 pictures of the evidence are byte for byte the same |
| `git diff --stat` over the golden folders, Cargo.lock, size-budget.toml, and the four files that stay | empty |

No picture of the command `--case references` was made, and no golden, tolerance or budget changed.

## Deviations from Plan

**1. [Rule 1] A change of the size hears the time first.** The plan gives the page `uno_next` with the real time in place of a drain at time 0. `uno_resize` has no time, so a timer that the app starts in `SizeChanged` after nine idle minutes would count from nine minutes ago, and the next question with the real time would find it due. So the host remembers the time of the last question, a resize takes it over, and the page asks before each resize (`unoHost.resize`). The meaning of `uno_resize` stays.

**2. [Rule 2] Loads that wait are forgotten when a host starts** (`assets.rs`, not in the list). An image that was loading at the end left the mark "a load is posted" behind, and the next app never loaded an image.

**3. `tools/wasm/test.mjs` is changed too.** `launchBrowser` can open a second tab with the same functions. The case `idle` needs to ask both tabs.

**4. The test for the display service** asks in `XamlRoot.Changed` and not in `DpiChanged`. The crate does not depend on uno-appmodel, and a dependency would change Cargo.lock. `XamlRoot.Changed` comes before `DpiChanged`, so the value is right there too. That `DpiChanged` comes once and last is tested in uno-element (15-05).

**5. One record more**: the size of the screen is that of the canvas, where Uno reads `window.screen`.

**6. The size**, see above.

**7. The case `restart` checks the caret** against the first start and not against the middle of the text box, because the box has a header.

## Findings

- A hidden page still gets one wake for an image that plays: the image stops at the time of its next frame, not at once (`window_hidden`). In the browser nobody sees it, because a hidden page does not pump.
- The check "one change of the visibility gives one call" cannot fail with the scripts in place: pump.js ignores a second call with the same value. What finds a listener too many is the count of the listeners.
- A program that is left with a host in the slot of the page aborts at the end of its thread. It is only seen on the PC when a test fails half-way, because the thread of the browser does not end.

## For later plans

- **15-07:** nothing here touches its files. `catalog::shell::shutdown` has no `cfg` any more.
- **15-09:** the cases `restart` and `idle` need about 3 and 1 minutes and one build of the diagnostic package. `pump` is not in CI yet.
- **Phase 24 (APP-13):** `input::set_display` is the one place that fills the display service of the browser. The size of the real screen has to come from the page.
- **Another app than the catalog** makes its own `uno_start`: call `page::retain` with a function that makes the host and one that lets go of what the app keeps. build.ps1 has the export in its list for all browser packages.

## Not checked

- Another browser than the one of the scenarios, and a real move between two displays: the scale is set through the debugging protocol.
- A start after the WebGL context was lost and not given back.
- CI and the other systems. Linux was checked with clippy only.

## Self-Check: PASSED

The two new files and the commits named above exist, and each check of the plan was run with the result shown. The one limit that is not held, the size of the browser program, is named first.

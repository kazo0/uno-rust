---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 10
status: checkpoint
date: 2027-01-02
requirements: [OBJM-10]
requirements-completed: []
subsystem: validation
depends_on: [28-02, 28-08, 28-09]
key-files:
  created:
    - apps/catalog/examples/app_faults.rs
    - .planning/phases/28-app-faults-that-end-or-hang-the-app/28-OWNER-CHECKS.md
  modified:
    - apps/catalog/src/browser.rs
    - tools/wasm/build.ps1
    - tools/wasm/scenarios/measure.mjs
    - crates/uno-element/tests/host_driver.rs
    - crates/uno-element/tests/app_faults.rs
    - crates/uno-host-headless/tests/idle.rs
    - crates/uno-host-wasm/tests/driver.rs
---

# Phase 28, plan 10 — recovery checks

**Checkpoint.** Chrome and the automated example passed. The mixed-scroll release failure was corrected in `37227b19`. Eleven Windows screen checks still need a readable desktop. Task 3 and all owner results remain open. No requirement is marked complete.

The host integration started at `46870f74`. This continuation started at `df02cc44`. The phase comparison uses `087226e2` from 28-01.

| Commit | Work |
| --- | --- |
| `237d17f3` | Earlier integration of the three host suites with Phase 15 |
| `21bee086` | Diagnostic export and optional Chrome measurement |
| `d0e6ce5d` | Fluent Win32 recovery example |
| `94d1fa1b` | Four-point owner checklist, including the open collection limit decision |
| `37227b19` | Separate repeated scroll targets from nested reversals in the mixed event test |

## 1. Browser stack

Windows 11 Enterprise 10.0.26300, Chrome 159.0.8154.113, headless raster. No other browser was measured. The Diagnostic and public Release packages at `d0e6ce5d` both report source digest `66a1a41ed3d75edaa50a260564bd1f5927cecf9b81b5ab0f05e79c20134ca40a`.

Diagnostic build `3bd7583534224c2ba65745dd1cbf95a1` passed `measure --case nesting` with 21 assertions. Each attempt navigated to a fresh page. Fractions refer to the recursion depth of the same JavaScript function on that page. They estimate engine stack use, separate from the 5 MiB Wasm linear-memory stack. Each cell gives JavaScript levels occupied / maximum before invoking the export.

| Pair | Highest handler level in every trial | 0% | 25% | 50% | 75% | Largest passing fraction |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ToolTip | 250 | 0 / 13,437 | 2,215 / 8,863 | 4,692 / 9,385 | 8,141 / 10,855 | 75% |
| AppBar | 250 | 0 / 8,858 | 2,252 / 9,008 | 5,327 / 10,654 | 6,643 / 8,858 | 75% |

Each pair stopped once. The same control then opened and closed with two callbacks, and the page answered a separate root query. The first prototype returned -3 on a detached AppBar. It now attaches the bar to the live marker before the first measure and removes it afterwards. Both pairs passed the 50% rule with the original limit. The ordinary 100-binding and 40-control tests reached levels 200 and 1 on Windows in both profiles.

**Negative control.** A temporary Wasm-only limit of 2,000 in build `8b4a54fccf4a4942955e9a3d40c7bd8d` reached 321 levels for ToolTip and 360 for AppBar. Both still recovered at 75%. The control failed the explicit 300-level ceiling from the native recovery tests, with `MEASURE_FAILED assertion failed: nesting.ToolTip.limit levels=321` (exit 1). This was a depth violation. No engine overflow occurred. The guard source was restored before the green builds, with an empty diff from the continuation base.

| Project check | Result |
| --- | --- |
| Diagnostic build and `measure --case nesting` | MEASURE_OK, 21 |
| Public build `9e0a0ef51c1542ed840514ce62ac1ae0` and `link` | LINK_OK, 32. The export occurs only in the Diagnostic manifest and glue |
| Adapter | ADAPTER_OK 5, build `5706290c78b54b0f9cafd80cee978bc5` |
| `surface`, `input-fonts`, `pump` | SURFACE_OK 168, INPUT-FONTS_OK 363, PUMP_OK 249. Desktop browser metrics refreshed for the same digest |

The first public link verification lost an intermediate Rust archive during overlapping builds. The isolated retry passed. Release WebAssembly compilation warns about the existing unused `scale` parameter of `show` in browser.rs. The default measurement cases are unchanged.

## 2. Windows example and host integration

The example runs through `cargo run --release -p catalog --example app_faults`. Timed runs use an inactive window, programmatic ButtonBase clicks, a timed close of their own window and an external process timeout. No desktop input was injected. The example sets Handled, displays the last three numbered messages and checks the counter after each automated press. It counts live Rust allocations across the process for Brush. Native Skia and OS memory are outside this count.

- With `--seconds 3` and no press, and separately with each `--press 1` through `--press 10`, all eleven runs exited 0. Buttons 1–6 each gave one report. Buttons 7–10 gave none. The template run checked the third realized item at width 180.
- The reverse-order run, ToolTip again and five further Brush presses recovered 16 times with seven reports. Brush kept one entry. The first run allocated 488 additional bytes. Each of the last five had zero net change within that press.
- The nine-press Size changed and Loaded toggle sequence recovered nine times with five reports. A further 24-press run tried every fault twice, stopping and restarting both loops. It recovered 24 times with twelve reports, including two ScrollViewer reports.
- These are automated observations only. Appearance, actual typing, moving the window, natural close and the owner's optional browser run are unverified. All 16 owner result fields in 28-OWNER-CHECKS.md remain unfilled.

The earlier integration reproduced both obsolete retry failures in `target/28-10-host-red.log`. A recurring viewport or LayoutUpdated change reports once, draws and allows the next frame immediately. A missing RelativePanel constraint target still fails, backs off and draws after repair. The Wasm driver checks delays of 16 and 32 ms. The earlier unfiltered focused set passed 194 tests in 14 binaries and the host-only ordinary scan passed 69. This continuation reran all 72 host tests and 51 focused tests across app_faults, listener_doors and handler_nesting in debug. Phase 13 ViewChanging coverage was already in 28-08. The recursive XamlRoot and DpiChanged tests are in 28-09.

## Verification and open failures

All local workspace commands filter `synthetic_touch_and_pen_streams_arrive_as_input_events` because the desktop is disconnected. Both ordinary scans use `cargo test --workspace --tests --no-fail-fast` with `-- --nocapture --skip runaway_` and the desktop exclusion. The second adds `--release`. The regular suite includes the intentional cases. It started at the continuation base before the example was added. The separate final build, Clippy and automated example runs cover that addition. The totals below count Rust harness summaries only.

| Run | Passed | Failed | Ignored | Filtered | Guard lines | Cargo exit |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Workspace debug, no fail fast | 6,903 | 0 | 1 | 1 | 210 | 101 |
| Ordinary debug | 6,788 | 0 | 0 | 116 | 0 | 101 |
| Ordinary release | 6,785 | 0 | 0 | 116 | 0 | 101 |

The ignored doctest is control_template.rs line 13. The separate `surface_loss_win32` harness passed four scenarios and failed eleven with “only 0 of 100 points of the window were readable” in each run. This matches the known baseline and accounts for the nonzero workspace exits. The failing scenarios are creation_fails, lost_then_software, lost_then_again, reset_reported, empty_frames, close_order, ten_starts, first_frame_fails, delayed_animation, idle and idle_minimised. A readable Windows session is still needed. The first debug scan overlapped the regular suite and hit LNK1104 on the running goldens_catalog executable. The complete retry followed the regular run. Each ordinary scan logs 32 missing Fluent symbol font warnings for host test executables. The example uses the catalog package root.

**Initial release failure.** The release library and focused test run including all intentional probes passed 718 and failed `uno-element::runaway_view_changing_and_view_changed`. Standalone `cargo test --release -p uno-element --test app_faults -- --nocapture` reproduced it with 24 passes and one failure. The test counts total calls to the two handlers and stops answering after 300. It reached 302 calls at 201 nested levels, using 475,528 bytes in the workspace and 520,552 standalone. Neither reached 250 nested levels or 524,288 bytes before the test cut off the loop. Debug stopped at 244 calls and 163 levels. The release example's two mixed-scroll runs each reported once and recovered. The retained executables reproduced both failures before the following correction.

**Mixed scroll rerun at `37227b19`.** A reversal to 100 raises another ViewChanging for the same offset. This confirmation returns before ViewChanged starts the next reversal. The test now records confirmations separately, still requests 100 on both paths and bounds each counter at 300. It checks the ratio of confirmations to reversals, peak depth, exactly one report, wheel recovery and event order. The production guard, stack limits and scrolling code are unchanged.

- The three workspace `app_faults` targets passed 32 tests in each profile. Standalone `uno-element` passed 25 in each. Workspace release reached 220 reversals and 110 confirmations. Standalone release reached 201 and 100. Both debug runs reached 163 and 81.
- The focused release rerun passed all 719 tests across 40 harnesses with zero failed, ignored or filtered. The host tests still logged 32 warnings for the missing Fluent symbol font.
- The locked workspace build and all-target Clippy with warnings denied passed again. The earlier full workspace and ordinary scans predate this test-only correction.

- Workspace build and Clippy over all targets with warnings denied passed. The closed-phase 1–9 `port-status --check --test-log target/28-10-test.log` passed.
- `image-diff --all` passed all 83 rendered goldens plus the stored s01-scene spike. The spike was not rendered again. XAML, stub, core purity and Skia gates passed. The plan gate against `d0e03073` had zero findings with the ten phase plan lines supplied.
- Windows x64 dist measured 7,048,704 bytes, up 78,336 from the 6,970,368 pre-guard measurement in 28-01. This includes intervening integrations. The example and diagnostic export are outside hello. The unchanged maximum of 7,119,974 leaves 71,270 bytes.
- Local logs in `target/28-10-*` include test, port, guard-debug, guard-release, release-focused, app-faults-standalone, control2, final-nesting, link, adapter, final-surface, final-input-fonts, final-pump and example runs. No local log was added to the repository. To recover shared disk space, 326 newly generated release test executables were removed after verification. The app_faults binaries and example were retained.
- Unfiltered CI, other operating systems, physical touch and pen, manual checks and all owner decisions remain open.

## Decision evidence

| Decision | Evidence |
| --- | --- |
| D-01 | `app_faults.rs` and the example check one report and subsequent use. The mixed-scroll test passed in both profiles after the correction above. |
| D-02 | `handler_borrows.rs` and the debug open-accessor panic test in `handler_nesting.rs`. |
| D-03 | `dashes.rs`, `effects.rs`, `number_checks.rs`, `layout.rs` and `panels_vswg.rs` cover invalid inputs. |
| D-04 | Composition `dependents.rs` and five repeated Brush runs check dead users of a shared brush. |
| D-05 | `listener_doors.rs`, the Fluent and element `app_faults.rs` suites and the Chrome nesting case cover the common guard and event delivery. |
| D-06 | `handler_loops.rs` checks one round per pass, the 250-ancestor exception and delivery after moving up. |
| D-07 | `handler_borrows.rs` covers deferred source, template and layout edits. Template in the example checks realized content. |
| D-08 | `apps/catalog/examples/app_faults.rs` provides ten faults and recovery controls in one window. |
| D-09 | `effects.rs` retains the four pre-m88 cases and checks the failure message and uniforms. |
| D-90 | No diff for tests, image policies or size budget from either base. No golden or tolerance changed. |
| D-91 | Cargo.lock unchanged from both bases, with no change to the workspace or catalog manifest in this plan. |
| D-92 | The 28-04 repeater port and `tracking/deviations/28-*` record upstream behavior and differences. This plan adds diagnostic and example code only, alongside the integration tests. |
| D-93 | Four blank owner rows in `28-OWNER-CHECKS.md`. Task 3 has no owner evidence. |
| D-94 | 28-01 through 28-09 record the failing probes at shared entry points. The host retry regressions and the browser depth control are recorded above. |

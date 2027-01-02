---
phase: 16-shared-desktop-loop
plan: 06
subsystem: hosting
tags: [desktop, winit, win32, linux, macos, size, ci]
requires:
  - phase: 16-05
    provides: "Shared desktop loop with platform callbacks"
provides:
  - "Common hello and catalog entry, with an early check for unavailable hosts"
  - "Linux window feature and size reporting with a linked-crate check"
affects: [16-07, 16-11, 16-13, 20, 22]
actuals:
  tasks: 3
  commits: 3
  plan_head_before: 177c67efa705440f0aa89d681da8ece8b6ce698b
  plan_head_after: 0cdb5a9a6c0da4287ec2157538400a6e583772f0
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-host-winit/src/no_window.rs
    - apps/hello/tests/entry.rs
    - apps/catalog/tests/entry.rs
  modified:
    - crates/uno-host-winit/src/platform.rs
    - crates/uno-host-winit/src/host.rs
    - crates/uno-host-winit/src/lib.rs
    - apps/hello/Cargo.toml
    - apps/hello/src/main.rs
    - apps/catalog/Cargo.toml
    - apps/catalog/src/main.rs
    - Cargo.lock
    - tools/xtask/src/main.rs
    - .github/workflows/ci.yml
requirements-completed: []
status: complete
---

# Phase 16 plan 06 — Desktop entry and Linux size measurement

Local implementation is committed. HOST-04 remains open. The implementation run used no interactive desktop input and did not regenerate browser references. The publication checkpoint follows the local evidence.

## Changes and red tests

- `5118ad92` adds the early check to the common body of all three entry points. Windows inherits success from `DesktopPlatform::EMPTY`. The test first failed to compile without `NO_WINDOW`, then failed with `started a loop` before the guard. It now passes for all three entry points. The check returns an opaque error so dist LTO retains the loop and real GL and software surface factories. Linux hello opts into them with `window`.
- `033c93da` routes the catalog through the same entry. The old Linux catalog dependency tree failed the winit check. Both programs previously printed `the window host is Windows-only`, which fails the new exact guidance assertions. These no-argument tests require Linux or macOS. Windows uses the headless cases only. The lockfile adds one workspace dependency on uno-host-winit to each app.
- `0cdb5a9a` adds `size_verdict`, the reporting flag and Linux CI steps. Before implementation the verdict tests could not import the function, the CLI rejected the flag and the workflow had zero of the four window commands. All six verdict tests pass, with 131 unrelated tests filtered. A deliberately invalid feature reaches Cargo and the command returns 3 in report mode. A target with no budget returns 2 normally and a nonexistent target fails to build with 3 in report mode.

## Local evidence

Logs are under `target/16-06-*`. The initial revision is in `target/base-16-06.txt`. The command log is `results.txt` with the same prefix. The API check entry is unreliable because the log writer failed on the full volume. Its log records a build failure.

| Check | Result |
| --- | --- |
| Locked workspace build and strict all-target Clippy on Windows | Passed (`build.log`, `clippy.log`) |
| Locked strict all-target Clippy for hello and catalog | Passed on x64 Linux and ARM64 macOS, including both Linux hello configurations. See `clippy-hello-*` and `clippy-catalog-*`. |
| Normal dependency trees | Linux default hello and Emscripten catalog exclude winit. Both apps include winit 0.30.13 on macOS and both Linux architectures with the hello feature. See `trees.log` and `tree-*.log`. |
| WebAssembly | Adapter passed all five smoke groups, 12,398,813 bytes. Diagnostic catalog strict Clippy passed. Extra default Emscripten Clippy failed on the existing unused `scale` at `apps/catalog/src/browser.rs:133`, used only with browser diagnostics. The browser file is unchanged. |
| Host and hello | One shared guard test passed, 76 filtered. All six hello tests, four-frame recoloring and three-frame capture passed. See `no-window.log`, `hello.log`, `recolor.log`, `capture.log`. |
| Catalog | Four live, one headless entry and three restart tests passed. The custom surface suite had four passes and eleven failures. Combined exit 101 in `catalog.log`. |
| Pictures | 313 tests passed in the selected locked workspace capture run with none ignored or filtered. All 84 new PNGs match `16-PICTURES.sha256`. The three-frame image and the one before recoloring match combined-basic-100. Image diff passed 83 current comparisons and one stored case with freshness checks enabled. See `captures.log`, `pictures.log`, `candidates.sha256`, `image.log`. Prior generated directories are under `target/16-06-before-*`. |
| Gates | Plan gate against main with 16-01, 02, 03, 04, 12, 05 and 06 passed. Stub, core purity, Skia, strict XAML, template contract, corpus and XAML drift passed. Four protected Windows suites, the three golden trees, budget, image policy and Phase 28 listener guard are unchanged. All three Phase 28 listener tests passed separately. See `plan.log`, `checks.log` and `listeners.log`. |
| Workflow | YAML and shell syntax checked locally. All jobs, names, matrices, actions, permissions and previous commands retained. Sample reports confirmed that omitting any one of winit, softbuffer or glutin fails even with similarly named crates. See `ci.log`. |

The disconnected desktop returned **0 readable points out of 100** for all eleven failures in the focused run. They were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts` (first run), `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. The passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. No additional failure appeared in that suite.

Windows default size was **7,055,872 → 7,055,872 bytes**, zero growth against 500 allowed, with **64,102 bytes free** under the unchanged 7,119,974 maximum. See `size-before.log`, `size-after.log` and `size-final.log`.

## Recovery and CI checkpoint

The first workspace test run exhausted the X drive while linking. It exited 101 before tests ran. The first Linux Clippy, API drift, Emscripten and window and canary builds also ran out of space. After moving generated debug symbols off that drive, the locked workspace run completed at `c8422a31` with **6,951 passed, 11 failed, one ignored and one filtered** (exit 101). The standard harness passed 6,947 tests, including both headless entry tests and the guard against starting a loop without a window host. Four custom surface scenarios passed. The same eleven scenarios as in 16-05 failed with zero of 100 readable points. No other target failed. The doctest in `control_template.rs` line 13 was ignored. The run filtered `synthetic_touch_and_pen_streams_arrive_as_input_events` to avoid desktop input.

The wrapper misread a PowerShell search pattern after the test run. Running `cargo xtask port-status --check` directly against the unedited workspace log passed for closed phases 1 through 9. See `target/16-06-parent-test.log` and `target/16-06-parent-port.log`.

The following retries passed. The logs use the `target/16-06-parent-` prefix.

- Strict Linux x64 Clippy for all workspace targets, API generator drift and the default Emscripten catalog check passed. The latter still warns about the unused `scale` parameter in the unchanged browser entry. The extra strict default browser Clippy run remains red.
- Windows `hello` measured 7,055,872 bytes in both the default build and the window feature build. The canary measured 7,580,160 bytes. The normal check rejected that 460,186-byte overrun with exit 1 and report mode printed the same size with exit 0. All six verdict tests passed, including rejection of a failed build.

## Four-platform verification

All 14 required checks on [#30](https://github.com/kazo0/uno-rust/pull/30) passed at `c8422a31`. The [manual CI run](https://github.com/kazo0/uno-rust/actions/runs/53338029612) tested the same revision. Strict Clippy, workspace tests, catalog build and compiled tests passed on [Windows](https://github.com/kazo0/uno-rust/actions/runs/53338029612/job/165183747957), [Linux x64](https://github.com/kazo0/uno-rust/actions/runs/53338029612/job/165183747861), [Linux ARM64](https://github.com/kazo0/uno-rust/actions/runs/53338029612/job/165183748057) and [macOS](https://github.com/kazo0/uno-rust/actions/runs/53338029612/job/165183747860). Both Linux runners also passed the separate hello window-feature Clippy and test step. Windows passed all 15 surface scenarios and the touch and pen test without a skip in both the manual run and [pull request job](https://github.com/kazo0/uno-rust/actions/runs/53338005245/job/165183746346).

On macOS both `catalog` and `hello` produced the following `tests/entry.rs` output. The no-argument invocation returned exit 1 with guidance to use headless mode. Headless rendering wrote a PNG.

```text
test without_a_window_host_the_program_explains_how_to_run ... ok
test headless_writes_a_png ... ok
```

## Size measurements

| Build | Bytes | Budget | Bytes remaining |
|---|---:|---:|---:|
| [Linux default](https://github.com/kazo0/uno-rust/actions/runs/53338029612/job/165183748094) | 7,561,672 | 7,621,622 | 59,950 |
| Linux with `window` | 9,226,096 | Report only | — |
| [Windows default](https://github.com/kazo0/uno-rust/actions/runs/53338029612/job/165183747831) | 7,055,360 | 7,119,974 | 64,614 |

The Linux window feature adds **1,664,424 bytes**. The unstripped `bloat-window.txt` report identified winit at 304.3 KiB, glutin at 19.9 KiB and softbuffer at 8.2 KiB. The size canary exceeded the enforced budget by 467,474 bytes on Linux and 459,674 bytes on Windows. Both jobs correctly rejected it. The local Windows build was 512 bytes larger than the CI build, with zero growth across this plan on the same machine.

## Self-Check: PASSED

The two window module tests ran on macOS and on both Linux architectures with `window`. The three implementation commits and both entry test files are present. All 84 candidate hashes matched. The existing CI job names, golden sets and size limits are unchanged. The six verdict tests and the canary cover both reporting and enforcement.

The automated desktop entry and size checkpoint passed. HOST-04 remains open for later plans and the owner's display checks.

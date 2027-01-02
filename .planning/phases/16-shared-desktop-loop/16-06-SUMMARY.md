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
status: checkpoint
---

# Phase 16 plan 06 — Desktop entry and Linux size measurement

Local implementation is committed. HOST-04 remains open. The parent handles publishing, CI and phase tracking. No push, workflow dispatch, interactive run, real pointer injection or browser reference scenario took place here.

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

## Local blockers and CI checkpoint

The X drive began with 4.13 GiB free and ran out during linking. No cache was removed. The locked workspace test command with `--no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` exited 101 before running tests. MSVC reported LNK1180 (insufficient space) on panels_canvas and LNK1140 (program database limit) on context_requested_input. No full-suite counts, ignores, filters or port-status result can be claimed. The skip was requested only for the real desktop input test. Re-run with enough space, then check port status for closed phases 1–9 against the full log. See `test.log`.

Strict Linux workspace Clippy failed twice writing uno-theme-fluent metadata (OS error 112). The extra default Emscripten check and API generator check also need retry. The Windows `cargo xtask size --features window --report` build failed with no space and returned 3. Both canary attempts also failed to build. Retry these with space. See `clippy-linux*.log`, `check-catalog-wasm.log`, `api-check.log`, `size-window.log`, `size-canary*.log`.

The parent still needs the dispatched CI run link and results for the four tests runners and both size runners, including Windows surface and pointer tests, macOS entry output and both Linux hello configurations. Record Linux default and window bytes, difference and default headroom under 7,621,622 bytes. Record the exact winit, softbuffer and glutin sizes from bloat-window.txt and investigate growth below 500,000 bytes. Only the default build enforces the budget.

---
phase: 16-shared-desktop-loop
plan: 05
subsystem: hosting
tags: [desktop, winit, win32, render-thread, system-fonts]
requires:
  - phase: 16-12
    provides: "Desktop platform callbacks for scale, surfaces, window metrics and redraw"
provides:
  - "The desktop loop, element host and windowless host tests in uno-host-winit"
  - "Windows entry points and re-exports for existing callers"
affects: [16-06, 17-08, 19-07, 20, 22, 28]
actuals:
  tasks: 2
  commits: 2
  plan_head_before: df09dd6e690d342dab664e7efa0035a5a424e6ef
  plan_head_after: 080ba3e347e3f877d60805d0ffae85fd1d975373
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-host-winit/src/host.rs
    - crates/uno-host-winit/src/element_host.rs
    - crates/uno-host-winit/src/host/tests/table.rs
  modified:
    - Cargo.toml
    - Cargo.lock
    - crates/uno-host-win32/Cargo.toml
    - crates/uno-host-win32/src/lib.rs
    - crates/uno-host-winit/Cargo.toml
    - crates/uno-host-winit/src/lib.rs
    - crates/uno-host-win32/README.md
    - crates/uno-host-winit/README.md
    - README.md
requirements-completed: []
duration: 18 min
status: complete
---

# Phase 16 plan 05 — Move the desktop loop

`79abcc0d` moved the host, element host and platform table tests together. Only three import paths changed in those files. The Windows crate imports `uno_host_winit as host`, so the run wrappers, modal timer and live tests keep their existing calls. The Windows wrappers supply `&PLATFORM`. Seven deviation records now refer to the shared implementation or the Windows live test. `080ba3e3` moved the loop documentation and linked the Windows and shared READMEs.

The existing system font feature now belongs to the shared host. Windows keeps direct dev-dependencies for its live tests, integration tests and examples, including `uno-meta`, which the shared tests also use. The lockfile changes only the dependency lists of the two host packages. Only the shared host retains the dev optimization override for the software copy.

## Old place, new place

Paths below are relative to `crates/`. The old column uses the phase base unless noted. All Windows root names remain accessible to callers through `uno_host_win32`.

| Names | Old place | New place |
| --- | --- | --- |
| `run`, `run_with_input`, `run_application` | `uno-host-win32/src/host.rs` | `uno-host-winit/src/host.rs`, with Windows wrappers in `uno-host-win32/src/lib.rs` |
| `ApplicationHost`, `FrameCallback`, `FrameInfo`, `GlTargetHook`, `HostConfig`, `InputCallback` | `uno-host-win32/src/host.rs` | `uno-host-winit/src/host.rs` |
| `ElementHost` (including `content_root`), `ElementHostOptions` | `uno-host-win32/src/element_host.rs` | `uno-host-winit/src/element_host.rs` |
| `wakes` | `uno-host-win32/src/host.rs` | `uno-host-winit/src/host.rs`, with Windows wrapper in `uno-host-win32/src/lib.rs` |
| `left_over`, `run_window`, `wake_from_system` (16-12) | `uno-host-win32/src/host.rs` | `uno-host-winit/src/host.rs`. Windows re-exports the first two and calls the third from its timer. |
| `Core` (including `start` and `pump`), `Handler`, `end_run`, `next_step` | `uno-host-win32/src/host.rs` | `uno-host-winit/src/host.rs` |
| `HostEvent` | `uno-host-win32/src/host.rs` | `uno-host-winit/src/event_loop.rs` |
| `PRESSES`, `KeyApp` | `uno-host-win32/src/host.rs` | `uno-host-win32/src/live_tests.rs` |
| `key_map` and its contents | `uno-host-win32/src/key_map.rs` | `uno-host-winit/src/key_map.rs` |
| `DWM_FLUSH_FAILURE_THRESHOLD`, `RenderPacer` | `uno-host-win32/src/render_pacer.rs` | `uno-host-winit/src/render_pacer.rs` |
| `CreateTarget`, `FramePixels`, `NotifyFn`, `RenderEvent`, `RenderJob`, `RenderTarget`, `RenderThread`, `SubmitOutcome` | `uno-host-win32/src/render_thread.rs` | `uno-host-winit/src/render_thread.rs` |
| `GlSurface`, `RasterTarget`, `SoftwareSurface` | `uno-host-win32/src/surfaces.rs` | `uno-host-winit/src/surfaces.rs` |
| `InputEvent` | `uno-host/src/input_event.rs` | Unchanged, re-exported by `uno-host-win32/src/lib.rs` |
| `host_services`, `ime`, `pointer_map`, `wndproc_hook` (including `hook_proc`) | Corresponding files in `uno-host-win32/src/` | Unchanged locations |
| `PLATFORM` (16-12) | `uno-host-win32/src/platform.rs` | Unchanged, re-exported by `uno-host-win32/src/lib.rs` |

The run signatures and repository callers are unchanged. One earlier phase-16 change matters to direct surface users outside this tree. `SoftwareSurface::new` has taken `Arc<Window>` since 16-04, where the phase base took `Rc<Window>`.

For 17-08, keep the real keyboard test under `-p uno-host-win32`. For 19-07, route platform operations through `DesktopPlatform`. The Phase 28 merge below updates the listener inventory for both desktop crates.

## Local verification

| Check | Result |
| --- | --- |
| Git rename detection | `host.rs` 99%, `element_host.rs` 100%, `host/tests/table.rs` 99% in the move. Against phase base `548c324a`, the first two score 64% and 96%. No old files remain. |
| Test names | All 137 base declarations retained. Both host crates together have the same 152 declarations, including duplicate counts, as at the start of 16-05. |
| Caller and reference checks | Windows integration tests, examples, apps, three golden trees, image policies and size budget match the phase base. No stale source paths found in tracking, crates, docs or the root README. |
| Locked Windows workspace build | Passed |
| Locked Clippy with all workspace targets and warnings denied | Passed on Windows and for `x86_64-unknown-linux-gnu`. The Linux feature tree contains `uno-text/system-fonts` and `fontique/fontconfig-dlopen`. |
| Focused locked tests | 76 shared, 54 Windows library and 4 live catalog tests passed. None ignored or filtered. The separate catalog run exited 101 due to the surface failures below. |
| Local gates | Plan gate against main, stub gate, core purity and Skia gate passed. |
| Port status | Passed for closed phases 1 through 9 using the full workspace log. |
| Images | All 84 new candidate PNGs matched `16-PICTURES.sha256`. Image diff passed 83 current comparisons and one stored scene. The final check used the workspace log creation time to check freshness. Earlier generated outputs are preserved under `target/*-before-16-05`. |

Windows `cargo xtask size` measured **7,024,128 → 7,024,128 bytes**. Growth was zero against a 500-byte allowance, with **95,846 bytes remaining** under the unchanged 7,119,974-byte maximum.

## Workspace and CI checkpoint

`cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` exited 101. The Windows log has **6,713 passes** (6,709 libtest and four custom), **11 failures**, one ignored `control_template` doctest and one filtered pointer-injection test. Comparing names, counts and outcomes with `target/16-12-test.log` found no changes.

Both runs of `surface_loss_win32` passed `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. The following cases failed in both runs because the disconnected desktop returned zero readable points out of 100.

- `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`
- `ten_starts` (first run), `first_frame_fails`, `delayed_animation`, `idle`, `idle_minimised`

The workspace idle frame and wake counts held at (2, 2) for five seconds and the minimised counts held at (26, 3). Five ticks produced zero frames while minimised. The screen checks still failed.

Local evidence is in `target/16-05-*`. See `results.txt`, `checks.log`, `tree-locked.log`, `build.log`, `clippy.log`, `clippy-linux.log`, `winit.log`, `win32.log`, `surface.log`, `test.log`, `counts.log`, `port-status.log`, `pictures.log`, `candidates.sha256`, `image-final.log`, `size-before.log` and `size-after.log`.

## Integration with Phase 28

After merging main at `d7ab2bc8`, the listener check failed on four references to the former host file and three unlisted calls in the Windows live tests. Commit `74966e0a` adds the shared crate to the scan and retains all eight listener registrations. Five are in the shared host and three in Windows live tests.

All three listener checks, 76 shared host tests, 54 Windows host tests and strict Clippy for the listener test passed. The integrated Windows executable measured 7,055,872 bytes, leaving 64,102 bytes under the unchanged cap. See `target/16-05-guard-*.log`. The earlier workspace and image comparison results describe the branch before this merge.

## Four-platform CI

Draft [#30](https://github.com/kazo0/uno-rust/pull/30) triggered [run 53327752931](https://github.com/kazo0/uno-rust/actions/runs/53327752931) at `87cea8c9`, the revision in `target/ci-16-05.txt`. Its pull request event supplied the four planned jobs. The Clippy, Tests and Catalog build steps passed in every job. The logs show 44 passing `host::tests::` cases on each runner, including `committed_fonts_ignore_the_windows_settings`.

| Runner | Clippy | Tests | Catalog build |
|---|---|---|---|
| [Windows](https://github.com/kazo0/uno-rust/actions/runs/53327752931/job/165151078623) | Passed | Passed | Passed |
| [Linux x64](https://github.com/kazo0/uno-rust/actions/runs/53327752931/job/165151078784) | Passed | Passed | Passed |
| [Linux ARM64](https://github.com/kazo0/uno-rust/actions/runs/53327752931/job/165151078929) | Passed | Passed | Passed |
| [macOS](https://github.com/kazo0/uno-rust/actions/runs/53327752931/job/165151078978) | Passed | Passed | Passed |

Windows passed all 15 `surface_loss_win32` scenarios and `synthetic_touch_and_pen_streams_arrive_as_input_events` without a skip. This verifies the integrated changes from 16-02, 16-03, 16-04, 16-12 and 16-05. The local runs on the disconnected desktop remain recorded above. All four compiled jobs, both image comparisons and wasm-browser passed. The size job was skipped on the pull request.

## Self-Check: PASSED

The automated checkpoint for 16-05 is complete. HOST-04 remains open. The owner still needs to measure 30-frame timing and check a window across two monitors with different scales.

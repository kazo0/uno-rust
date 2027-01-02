---
phase: 16-shared-desktop-loop
plan: 02
subsystem: hosting
tags: [desktop, headless, win32, package-loader]
requires:
  - phase: 16-01
    provides: "Shared desktop loop and the 84 phase baseline hashes"
provides:
  - "Shared settings, committed fonts and package loading in uno-host-common"
  - "Windows host with a development-only dependency on the headless host"
  - "Package file and containment tests"
affects: [16-05, 18]
actuals:
  tasks: 2
  commits: 3
  plan_head_before: df9958bf532b4f9c57da7b28e7110164e3cb9fce
  plan_head_after: c95119132708c000f30669806636aab613dceff4
tech-stack:
  added: []
key-files:
  created:
    - crates/uno-host-common/Cargo.toml
    - crates/uno-host-common/src/lib.rs
  modified:
    - Cargo.toml
    - Cargo.lock
    - crates/uno-host-headless/Cargo.toml
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/src/lib.rs
    - crates/uno-host-win32/Cargo.toml
    - crates/uno-host-win32/src/element_host.rs
    - crates/uno-host-win32/src/host.rs
    - tracking/deviations/08-31-catalog-oracle.md
requirements-completed: []
duration: 34 min
status: checkpoint
---

# Phase 16 plan 02 — Shared host setup

The Windows and headless hosts now use the same settings, committed fonts, package loader and per-thread package state. The headless crate re-exports all four setup functions at its root and through `headless_host`. The two fallible functions return `SetupError`. Conversion to `HostError` preserves the Skia and I/O cases and their messages. Windows still uses the headless host for the element-host integration test and the stress-page example.

## Local commits

| Commit | Change |
| --- | --- |
| 777a4bbd | Extract the shared setup and error type, retain the headless exports and update the icon-font deviation |
| d528422e | Use the common crate directly in Windows source and move the headless dependency to Windows dev-dependencies |
| c9511913 | Test a readable file, a missing file and a parent path outside the package |

All eight moved function bodies matched the originals. Only the new workspace crate entered the lockfile. The normal dependency trees show no headless host under Win32 and no winit or concrete host under the common crate. No `uno_host_headless` reference remains in Win32 source.

## Package boundary

The T-03-48 canonical path comparison is unchanged. Each T-16-04 test creates a fresh directory under the temporary directory, with separate files inside and outside its package, and removes the fixture before asserting. All three tests passed. A separate test executable compiled from an in-memory copy without the comparison failed exactly as expected. The sibling contained `outside`. The tracked source kept its guard throughout.

```text
test tests::refuses_file_outside_package_root ... FAILED
  left: Ok([111, 117, 116, 115, 105, 100, 101])
 right: Err(Io("path leaves the package root"))
```

A disposable smoke check against the locked build verified both error conversions, the headless exports, and the `package root ` prefix with an I/O error for a missing Windows package directory.

## Local verification

| Check | Result |
| --- | --- |
| `cargo build --locked --workspace` | Passed on Windows x64 |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` | Passed natively and with `--target x86_64-unknown-linux-gnu` |
| Focused tests | 3 common, 48 headless, 114 Win32 library and 3 element-host tests passed |
| Gates | `stub-gate`, `core-purity`, `skia-gate`, `xaml-strict`, `template-contract --check`, `corpus-unknowns --check` and `xaml-check` passed. No new purity exception. |
| Port tracker | `port-status --check --test-log target/16-02-test.log` with closed phases 1 through 9 passed |
| Plan gate | Passed against main with separate `Plan: 16-01` and `Plan: 16-02` lines |
| Rendering | Set the previous candidates aside before the workspace run. All 84 regenerated PNGs matched `16-PICTURES.sha256`. `image-diff --all` passed 83 current comparisons and the stored Skia scene. The three golden trees and size budget matched the phase base. |

## Workspace test limits

`cargo test --locked --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` exited 101. The saved log `target/16-02-test.log` has **6,698 passes** (6,694 libtest and 4 custom), **11 failures**, one ignored `control_template` doctest and one filtered pointer-injection test. The injection test was excluded to avoid desktop input. Comparing names and outcomes with the preserved 16-01 `target/test.log` found just the three new passes.

All 15 `surface_loss_win32` cases ran. The disconnected session returned `only 0 of 100 points of the window were readable` in each of the same 11 cases as 16-01.

- `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`
- `ten_starts` (run 1), `first_frame_fails`, `delayed_animation`, `idle`, `idle_minimised`

The four passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. No screen checks changed.

## Windows size

`cargo xtask size` measured **7,021,568 → 7,022,080 bytes** for `hello`. The 512-byte increase exceeds this plan's allowance by 12 bytes. The PE headers show that `.text` grew by 384 bytes from 2,628,814 to 2,629,198, crossing the 2,629,120-byte boundary. With 512-byte file alignment its on-disk size rose to 2,629,632. All other sections kept their on-disk sizes. D-02 allows this overrun with **97,894 bytes remaining** under the unchanged 7,119,974-byte maximum.

## Self-Check: CHECKPOINT

Both implementation tasks are committed. A readable Windows runner is still needed to verify the 11 screen checks and the filtered input test at this revision. The four-platform CI results for 16-01 cover an earlier revision. HOST-04 remains open.

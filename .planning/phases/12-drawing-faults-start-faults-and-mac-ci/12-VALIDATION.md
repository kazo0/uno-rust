---
phase: "12"
slug: "drawing-faults-start-faults-and-mac-ci"
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-29"
---

# Phase 12 — Validation Strategy

> From `12-RESEARCH.md`, "Validation Architecture". The planner fills the map per task.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1 |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p <crate> --test <file> <name>` of the task |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |

## Sampling Rate

- **After every task commit:** the quick command, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan wave:** the full suite; after the plan for CO-87 also the goldens of the CI job `image-diff`
- **Before `/gsd:verify-work`:** CI green on all systems, macOS as the owner decided (D-05)

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 12-01-01 | 01 | 1 | APP-15 | T-12-01, T-12-02 | A failed surface leads to a visible page; the fall back is named | window | `cargo test -p catalog --test surface_loss_win32`; `cargo test -p uno-host-win32 --no-fail-fast` | no, Task 1 makes it | pending |
| 12-01-02 | 01 | 1 | APP-15 | T-12-01 | A fault of a target never ends the thread; one event per job | unit | `cargo test -p uno-host-win32 --test render_thread`; `cargo clippy -p uno-host-win32 -p catalog -p hello --all-targets -- -D warnings` | yes, cases new | pending |
| 12-02-01 | 02 | 1 | APP-15, TOOL-07 | T-12-05, T-12-06 | Wrong version or missing function is an error at start | unit | `cargo test -p uno-gfx-skia --lib skia_handles`; `cargo test -p uno-gfx-skia -p uno-skia-sys --no-fail-fast` | yes, cases new | pending |
| 12-02-02 | 02 | 1 | APP-15, TOOL-07 | T-12-04 | A package is checked before it is opened | tool | `pwsh -NoProfile -File tools/fetch-skia.ps1`; `cargo clippy -p uno-skia-sys -p uno-gfx-skia --all-targets -- -D warnings` | yes | pending |
| 12-03-01 | 03 | 1 | APP-16 | T-12-07 | No list is read past its end | unit | `cargo test -p uno-gfx-skia --test draw_ops gradient` | yes, cases new | pending |
| 12-03-02 | 03 | 1 | APP-16 | T-12-08 | Limit on all frames before any allocation | unit | `cargo test -p uno-gfx-skia --test images too_large`; `cargo test -p uno-gfx -p uno-gfx-skia -p uno-imaging --no-fail-fast` | yes, cases new | pending |
| 12-04-01 | 04 | 1 | APP-15 | T-12-10 | Rest means no frame; later means a time | unit | `cargo test -p uno-element --test rendering frame_status`; `cargo test -p uno-host-wasm -p uno-capi --no-fail-fast` | yes, cases new | pending |
| 12-04-02 | 04 | 1 | APP-15 | T-12-09 | A structure can grow without a wrong read | unit | `cargo test -p uno-capi --test host_contract --test host_contract_preinit`; `cargo test -p uno-host --lib services` | yes, cases new | pending |
| 12-05-01 | 05 | 1 | TOOL-07 | — | Unknown argument refused; missing picture is a FAIL | unit | `cargo test -p xtask image_diff` | yes, cases new | pending |
| 12-05-02 | 05 | 1 | TOOL-07 | T-12-11 | An old picture or the reference itself does not pass | unit | `cargo test -p xtask image_diff`; `cargo clippy -p xtask --all-targets -- -D warnings` | yes, cases new | pending |
| 12-06-01 | 06 | 2 | APP-15 | T-12-12 | No configuration gives software, no abort | window | `cargo test -p uno-host-win32 --lib pick_config`; `cargo test -p catalog --test surface_loss_win32 --test catalog_live_win32` | yes, cases new | pending |
| 12-06-02 | 06 | 2 | APP-15 | T-12-12 | Paced retry; GL is tried twice at most | window | `cargo test -p catalog --test surface_loss_win32`; `cargo test -p uno-host-win32 --no-fail-fast` | from 12-01, cases new | pending |
| 12-06-03 | 06 | 2 | APP-15 | T-12-13, T-12-14 | Surface dropped before the window; no GPU is not a GPU check | window | `cargo test -p catalog --test surface_loss_win32`; `cargo clippy -p uno-host-win32 -p catalog -p hello --all-targets -- -D warnings` | from 12-01, cases new | pending |
| 12-07-01 | 07 | 2 | APP-16 | T-12-15 | Cycle and second parent refused, nothing changed | unit | `cargo test -p uno-composition --no-fail-fast`; `cargo clippy -p uno-composition --all-targets -- -D warnings` | yes, cases new | pending |
| 12-07-02 | 07 | 2 | APP-16 | T-12-16, T-12-17 | A moved element does not disappear | unit | `cargo test -p uno-element --no-fail-fast`; `cargo clippy -p uno-element --all-targets -- -D warnings` | yes, cases new | pending |
| 12-07-03 | 07 | 2 | APP-16 | T-12-15 | C status and last error; the frame ends | C ABI, goldens | `cargo test -p uno-capi --no-fail-fast`; `cargo clippy --workspace --all-targets -- -D warnings` | yes, cases new | pending |
| 12-08-01 | 08 | 2 | TOOL-07 | T-12-18, T-12-19 | GitHub runners only; no skip | static, then the CI run | see the plan | yes | pending |
| 12-08-02 | 08 | 2 | TOOL-07 | T-12-20 | Each check reports its own result | static, then the CI run | `node -e "const t=require('fs').readFileSync('.github/workflows/ci.yml','utf8'); const n=t.split('\n').filter(l=>l.trim()==='id: tests').length; console.log(n); if(n!==1\|\|t.includes(String.fromCharCode(9))) process.exit(1)"` | yes | pending |
| 12-09-01 | 09 | 4 | APP-15, APP-16, TOOL-07 | T-12-22 | Only assert messages are copied | static | see the plan | no, Task 1 makes them | pending |
| 12-09-02 | 09 | 4 | APP-15, APP-16, TOOL-07 | T-12-21 | Only a person records a check | by a person | none: needs a person | — | pending |
| 12-09-03 | 09 | 4 | APP-15, APP-16, TOOL-07 | T-12-21 | Nothing recorded that was not done | static | see the plan | no, Task 1 makes them | pending |
| 12-10-01 | 10 | 3 | TOOL-07 | T-12-23, T-12-24 | Every readout keeps its byte order; pictures on Windows are byte-identical | unit, goldens, browser | `cargo test -p uno-gfx-skia -p uno-skia-sys --no-fail-fast`; `node tools/wasm/test.mjs catalog --case pairs --timeout-ms 3600000`; the rest in the plan | yes, cases new | pending |
| 12-10-02 | 10 | 3 | TOOL-07 | T-12-25 | The underline is exact at both ends | unit | `cargo test -p uno-host-headless --test text_input` | yes, one case changed | pending |

## Wave 0 Requirements

- [ ] An injection point that makes a drawing surface fail or go away, and the window test that uses it (12-01, Task 1)
- [ ] A failing and a lost target in `crates/uno-host-win32/tests/render_thread.rs` (12-01, Task 2)

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Checks 1 and 5 on Windows | APP-15 | Needs eyes and a mouse | `12-RESEARCH.md`, "Short list for the owner" |
| Lost surface and software drawing on a real GPU | APP-15 | No hardware GL driver on the development machine or in CI | same list, points 3 and 4 |

**Approval:** pending

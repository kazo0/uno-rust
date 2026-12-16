---
phase: 03-layout-composition-text-and-first-pixels
plan: 01
subsystem: build-and-gates
tags: [skia, skia-gate, core-purity, xtask, workspace, ci, tdd, f32, d-01, d-15, rend-02]

requires:
  - phase: 01-spikes-baseline-and-tooling
    provides: SPIKE-01 libSkiaSharp C API bindings and spike fetch/verify script; size/image-diff tooling
  - phase: 02-object-model-and-api-model
    provides: workspace crate graph, stub-gate and port-status gates, f64 public value types

provides:
  - tools/fetch-skia.ps1 (verified libSkiaSharp 4.159.0 fetch, UNO_SKIA_LIB + GITHUB_ENV)
  - uno-skia-sys joined to the root workspace with locate_library() and a raster smoke test
  - seven Phase 3 crates with final dependency edges and pinned workspace dependencies
  - uno-types f32 PointF/SizeF/RectF with Size/Rect f64 boundary conversions (D-01)
  - cargo xtask skia-gate and cargo xtask core-purity gates wired into CI
  - CI size job fetches and verifies libSkiaSharp before tests

affects: [03-02..03-23, phase 04+, apps/hello size budget, WASM build]

actuals:
  tokens: 28570
  tasks: 3
  commits: 4
  plan_head_before: 60ea898e789e1b5f5baf99076ea02752facc3cd7
  plan_head_after: 267323bb6e330cfba64faee3e74f860caf0be8a1

tech-stack:
  added:
    - harfrust =0.16.2
    - icu_segmenter/icu_properties(unicode_bidi)/icu_locale =2.4.0
    - unicode-bidi =0.3.18
    - fontique =0.14.0 (default-features off, std; system behind uno-text/system-fonts)
    - winit =0.30.13, softbuffer =0.4.8, glutin =0.32.3, glutin-winit =0.5.0
    - raw-window-handle =0.6.2, windows-sys =0.101.0 (host crate only)
    - serde =1.0.230 (derive), serde_json =1.0.157 (dev-deps; already locked)
  patterns:
    - "One verified libSkiaSharp fetched by tools/fetch-skia.ps1 and resolved by uno_skia_sys::locate_library"
    - "Static gates as cargo xtask subcommands with pure helper functions carrying in-file unit tests"
    - "f32 layout value types at the DXaml-to-core boundary (D-01), f64 public property types"

key-files:
  created:
    - tools/fetch-skia.ps1
    - crates/uno-skia-sys/tests/raster_smoke.rs
    - crates/uno-gfx/Cargo.toml, crates/uno-gfx/src/lib.rs
    - crates/uno-gfx-skia/Cargo.toml, crates/uno-gfx-skia/src/lib.rs
    - crates/uno-composition/Cargo.toml, crates/uno-composition/src/lib.rs
    - crates/uno-text/Cargo.toml, crates/uno-text/src/lib.rs
    - crates/uno-imaging/Cargo.toml, crates/uno-imaging/src/lib.rs
    - crates/uno-host-headless/Cargo.toml, crates/uno-host-headless/src/lib.rs
    - crates/uno-host-win32/Cargo.toml, crates/uno-host-win32/src/lib.rs
    - crates/uno-types/src/float_types.rs
    - tools/xtask/src/skia_gate.rs
    - tools/xtask/src/core_purity.rs
  modified:
    - Cargo.toml, Cargo.lock
    - crates/uno-skia-sys/Cargo.toml, crates/uno-skia-sys/src/lib.rs (Cargo.lock removed)
    - spikes/s01-skia-capi/run.ps1
    - crates/uno-types/src/lib.rs
    - crates/uno-props/Cargo.toml, crates/uno-element/Cargo.toml, crates/uno-capi/Cargo.toml
    - tools/xtask/src/main.rs
    - .github/workflows/ci.yml

key-decisions:
  - "Phase 3 crate graph (D-15): uno-gfx -> uno-types; uno-gfx-skia -> uno-gfx + uno-skia-sys (only non-host dependent); uno-composition -> uno-base/uno-types/uno-gfx; uno-imaging -> uno-types/uno-gfx/uno-base/uno-meta/uno-props; uno-text -> uno-types/uno-gfx/uno-imaging + text stack; hosts above uno-element; uno-props gains uno-gfx, uno-capi gains uno-composition, uno-element gains composition/gfx/text/imaging"
  - "uno-skia-sys is a workspace member with default-features=false in [workspace.dependencies]; uno-gfx-skia enables its dynamic feature"
  - "uno-text system-fonts feature (fontique/system) is off by default; uno-host-win32 enables it and adds fontique/fontconfig-dlopen on Linux (RESEARCH Pitfall 5)"
  - "uno-host-win32 is #![cfg(windows)] and carries winit/glutin/softbuffer/raw-window-handle/windows-sys only under target cfg(windows)"
  - "Layout manager will live as a module in uno-element (no uno-layout crate), per RESEARCH Open Question 5"
  - "skia-gate allows only uno-gfx-skia normal/build edges to uno-skia-sys; dev edges are allowed; forbidden lock crates are skia-bindings, skia-safe, harfbuzz-sys, harfbuzz_rs, rustybuzz, swash"
  - "core-purity scans crates/*/src/**/*.rs except uno-host-headless, uno-host-win32, uno-skia-sys; ignores from the first #[cfg(test)] line to EOF"

patterns-established:
  - "Verified native fetch: dotnet nuget verify --all must pass before extraction; UNO_SKIA_LIB exported for tests and GITHUB_ENV for CI"
  - "Gate subcommands: run(args, root) -> Result<ExitCode, String>, pure helpers (check_lock/check_edges/scan) unit-tested in-file"
  - "TDD RED commit (test) then GREEN commit (feat/fix) for tdd=true tasks"

requirements-completed: [REND-02]

coverage:
  - id: D1
    description: "tools/fetch-skia.ps1 downloads, signature-verifies and extracts libSkiaSharp 4.159.0 and exports UNO_SKIA_LIB"
    requirement: REND-02
    verification:
      - kind: other
        ref: "pwsh -NoProfile -File tools/fetch-skia.ps1"
        status: pass
      - kind: integration
        ref: "crates/uno-skia-sys/tests/raster_smoke.rs#raster_surface_clear_red_reads_back_red"
        status: pass
    human_judgment: false
  - id: D2
    description: "uno-skia-sys is a root workspace member, exposes locate_library(), and draws a 4x4 raster pixel through libSkiaSharp"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "cargo test -p uno-skia-sys (1 passed)"
        status: pass
      - kind: other
        ref: "pwsh -NoProfile -File spikes/s01-skia-capi/run.ps1 -Out target/s01-check.png"
        status: pass
    human_judgment: false
  - id: D3
    description: "Phase 3 crate graph (seven crates) with final dependency edges, exact workspace pins, and uno-types f32 PointF/SizeF/RectF boundary conversions"
    requirement: REND-02
    verification:
      - kind: unit
        ref: "cargo test -p uno-types (6 float_types tests, 51 existing passed)"
        status: pass
      - kind: integration
        ref: "cargo build --workspace && cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D4
    description: "cargo xtask skia-gate and cargo xtask core-purity enforce one Skia/one shaper and no thread/clock/sleep in core crates"
    requirement: REND-02
    verification:
      - kind: unit
        ref: "cargo test -p xtask skia_gate (6 passed); cargo test -p xtask core_purity (4 passed)"
        status: pass
      - kind: other
        ref: "cargo xtask skia-gate && cargo xtask core-purity (both exit 0)"
        status: pass
    human_judgment: false
  - id: D5
    description: "CI size job verifies libSkiaSharp before tests and runs both gates"
    verification:
      - kind: other
        ref: "grep checks on .github/workflows/ci.yml: setup-dotnet pinned SHA, fetch-skia.ps1, cargo xtask skia-gate, cargo xtask core-purity"
        status: pass
    human_judgment: false

duration: 4 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [01]: Skia Fetch, Crate Graph and Static Gates Summary

**Verified libSkiaSharp fetch, uno-skia-sys in the workspace, the complete Phase 3 crate graph with pinned dependencies, f32 layout value types, and two CI gates enforcing one Skia/one shaper and core purity**

## Performance

- **Duration:** 4 min
- **Started:** 2026-12-16T19:52:02Z
- **Completed:** 2026-12-16T19:55:54Z
- **Tasks:** 3 (4 commits: 1 tracer, 1 crate graph, 1 TDD pair)
- **Files modified:** 31 files (3464 insertions, 204 deletions)

## Accomplishments

- `tools/fetch-skia.ps1` is the single verified way to obtain libSkiaSharp 4.159.0 (download, `dotnet nuget verify --all`, extract to `.cache/nuget`, set `UNO_SKIA_LIB`, append to `GITHUB_ENV`); `spikes/s01-skia-capi/run.ps1` now dot-sources it.
- `crates/uno-skia-sys` joined the root workspace (own `[workspace]` and `Cargo.lock` removed); `uno_skia_sys::locate_library()` plus `tests/raster_smoke.rs` clear a 4x4 BGRA_8888 raster surface opaque red and read `0xFFFF0000` back.
- Seven Phase 3 crates created with their final dependency edges and `#![forbid(unsafe_code)]` (`uno-gfx-skia` uses `#![deny(unsafe_op_in_unsafe_fn)]`; `uno-host-win32` is `#![cfg(windows)]`). All external pins are exact `=` versions; `uno-text` has `system-fonts` off by default.
- `uno-types` exposes `PointF`/`SizeF`/`RectF` (`f32`) with `Size::to_f32`/`SizeF::to_f64` and `Rect::to_f32`/`RectF::to_f64` (D-01 boundary) and round-trip unit tests.
- `cargo xtask skia-gate` checks Cargo.lock for forbidden Skia/shaper crates and `cargo metadata` edges into `uno-skia-sys`; `cargo xtask core-purity` flags `thread::spawn`, `thread::Builder`, `thread::sleep`, `Instant::now`, `SystemTime` in core crate sources outside `#[cfg(test)]`. CI size job wires setup-dotnet, the fetch step and both gates.

## Task Commits

1. **Task 1 (tracer): fetch script, uno-skia-sys in workspace, raster pixel** - `dffa087` (build)
2. **Task 2: Phase 3 crate graph with final dependency edges** - `61a27c2` (build)
3. **Task 3 RED: failing skia_gate and core_purity tests** - `cf1265f` (test)
4. **Task 3 GREEN: skia-gate and core-purity gates + CI wiring** - `267323b` (ci)

**Plan metadata:** `docs(03-01): complete ... plan` (this commit)

## Duplicate crates (`cargo tree -d -e normal --workspace`, RESEARCH Pitfall 5)

11 version entries across 5 duplicated crates (expected: host-only Windows bindings and proc-macro split):

| Crate | Versions |
|-------|----------|
| libloading | 0.8.9 (glutin), 0.9.1 (uno-skia-sys) |
| miniz_oxide | 0.8.9, 0.9.1 (png/xtask) |
| syn | 2.0.119 (windows-*), 3.0.10 (bytemuck/icu/harfrust derives) |
| windows-link | 0.2.1, 0.101.0 |
| windows-sys | 0.52.0, 0.61.2, 0.101.0 |

## Files Created/Modified

- `tools/fetch-skia.ps1` - shared verified libSkiaSharp 4.159.0 fetch (win-x64 / linux-x64)
- `crates/uno-skia-sys/{Cargo.toml,src/lib.rs,tests/raster_smoke.rs}` - workspace member, `locate_library`, raster smoke test; standalone `Cargo.lock` removed
- `spikes/s01-skia-capi/run.ps1` - dot-sources the shared fetch script
- `Cargo.toml`, `Cargo.lock` - workspace members, exact pins, path deps
- `crates/uno-gfx`, `crates/uno-gfx-skia`, `crates/uno-composition`, `crates/uno-text`, `crates/uno-imaging`, `crates/uno-host-headless`, `crates/uno-host-win32` - crate manifests and role doc-comment crate roots
- `crates/uno-types/src/float_types.rs`, `crates/uno-types/src/lib.rs` - f32 layout value types and boundary conversions
- `crates/uno-props/Cargo.toml`, `crates/uno-element/Cargo.toml`, `crates/uno-capi/Cargo.toml` - internal dependency edges
- `tools/xtask/src/{main.rs,skia_gate.rs,core_purity.rs}` - two new subcommands and pure helper unit tests
- `.github/workflows/ci.yml` - setup-dotnet (same pinned SHA as image-diff), fetch-skia step, skia-gate and core-purity steps in the size job

## Decisions Made

- Crate graph settled as recorded in PLAN context; no `uno-layout` crate (layout manager becomes a module in `uno-element`, RESEARCH Open Question 5).
- `uno-skia-sys` workspace dependency sets `default-features = false`; `uno-gfx-skia` enables `dynamic`.
- `uno-host-win32` adds `fontique = { features = ["fontconfig-dlopen"] }` under `cfg(target_os = "linux")` so `fontique/system` does not require a fontconfig link on ubuntu CI (RESEARCH Pitfall 5 / plan context note).
- `serde =1.0.230` and `serde_json =1.0.157` pinned in `[workspace.dependencies]` at the versions tools/api-gen already locks; no new crate entered Cargo.lock.

## Deviations from Plan

None - plan executed exactly as written.

## TDD Gate Compliance

Task 3 carried `tdd="true"` (plan type `execute`, `workflow.tdd_mode` false, so the plan-level TDD gate is not active).

- **RED:** `cf1265f` — tests for `skia_gate` and `core_purity` written against stubbed helpers; `cargo test -p xtask skia_gate` failed 4 tests and `cargo test -p xtask core_purity` failed 3 tests, all on assertion `left == right` failures of the planned behavior (not build/load errors).
- **GREEN:** `267323b` — implementations and CLI wiring; 6 + 4 tests pass; both gates exit 0 on the tree.
- **Classifier note:** `gsd_run check tdd-red-evidence` returns `INVALID_RED`/`invalid_record` with `Unsupported report format` because cargo's libtest output has no adapter in the classifier (known gap #4379). RED evidence is preserved under the gitignored `.gsd/tdd-evidence/03-01/` and semantic inspection confirms the target tests failed on the planned assertions.

## Issues Encountered

- Cargo emits `unused_dependencies` manifest warnings for the skeleton crates (and `unused_workspace_dependencies` for the two host crates until a consumer uses them). These are expected: the plan requires final dependency edges with no placeholder code; they are Cargo manifest warnings, not clippy lints, and `cargo clippy --workspace --all-targets -- -D warnings` exits 0.
- `crates/uno-skia-sys/tests/raster_smoke.rs` uses `sk_surface_read_pixels` (SPIKE-01 did not read pixels directly, it encoded PNG).

## User Setup Required

None - `tools/fetch-skia.ps1` downloads and verifies libSkiaSharp; CI runs it automatically.

## Next Phase Readiness

- `cargo build --workspace`, `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask skia-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check` all exit 0.
- The crate graph is final: later Phase 3 plans fill crates in without editing the root `Cargo.toml` or `Cargo.lock` for internal edges.
- Note for 03-03/03-04: `uno-gfx-skia` depends on `uno-skia-sys` with the `dynamic` feature; `uno-types::Size/Rect` convert via `to_f32()`/`to_f64()`.

## Self-Check: PASSED

- All created files exist on disk (verified with `[ -f ]`).
- All four commits (`dffa087`, `61a27c2`, `cf1265f`, `267323b`) are ancestors of HEAD.
- Plan-level `<verification>` commands all exit 0.

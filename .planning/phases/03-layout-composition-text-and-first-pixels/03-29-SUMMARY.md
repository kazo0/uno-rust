---
phase: 03-layout-composition-text-and-first-pixels
plan: 29
subsystem: infra
tags: [win32, cargo-profile, frame-pacing, dwmflush, rdp, app-03]

requires:
  - phase: 03-layout-composition-text-and-first-pixels
    provides: uno-host-win32 software surface and DwmFlush pacer (APP-03), diagnosis of G-03-3
provides:
  - "[profile.dev.package.uno-host-win32] opt-level = 3 in the workspace root Cargo.toml"
  - "README pacing note on the RDP ~32 Hz composition cap and how to measure present intervals"
affects: [03-verify, gsd-verify-work]

actuals:
  tokens: 390
  tasks: 2
  commits: 2
  plan_head_before: 01c540944d120a504ca4ae5f36e9a3a6ec1bc515
  plan_head_after: 44c8ec70ec50523c19e277442588197ba67317ee

tech-stack:
  added: []
  patterns:
    - "Root Cargo.toml dev-profile package override for a performance-sensitive host crate"

key-files:
  created: []
  modified:
    - Cargo.toml
    - crates/uno-host-win32/README.md

key-decisions:
  - "Optimise only uno-host-win32 in dev builds via [profile.dev.package.uno-host-win32] opt-level = 3; release/dist profiles and pacing code unchanged"
  - "G-03-3 load evidence recorded, not gated: debug scene under full-core load measures interval p50 31.23 / p90 31.62 / max 37.59 ms (pre-fix 68.8 / 109 / 152 ms; compositor floor 31.25 ms)"

patterns-established:
  - "Per-crate dev-profile optimisation in the workspace root Cargo.toml (only honoured there) instead of code changes"

requirements-completed: [APP-03]

coverage:
  - id: D1
    description: "Debug builds optimise uno-host-win32 (root Cargo.toml [profile.dev.package.uno-host-win32] opt-level = 3) so the UI-thread present_rgba loop survives CPU load"
    requirement: APP-03
    verification:
      - kind: integration
        ref: "cargo build -p uno-host-win32 --examples && cargo test -p uno-host-win32 && cargo run -p uno-host-win32 --example scene -- --frames 300"
        status: pass
      - kind: other
        ref: "grep -c 'profile.dev.package.uno-host-win32' Cargo.toml == 1; git diff --quiet -- Cargo.lock"
        status: pass
      - kind: manual_procedural
        ref: "loaded debug scene run (all cores busy): interval p50 31.23 / p90 31.62 / max 37.59 ms over last 250 intervals (was 68.8 / 109 / 152 ms; target p50 <= 40 ms)"
        status: pass
    human_judgment: false
  - id: D2
    description: "crates/uno-host-win32/README.md states the RDP composition cap (~32 Hz / 31.25 ms) and how to measure pacing from a local console session"
    requirement: APP-03
    verification:
      - kind: other
        ref: "grep -c 'Remote Desktop' crates/uno-host-win32/README.md >= 1; grep -c '31.25' crates/uno-host-win32/README.md >= 1"
        status: pass
    human_judgment: false
  - id: D3
    description: "Pacing confirmed at ~16.7 ms on a local console session (UAT test 3 re-run, release build)"
    requirement: APP-03
    verification: []
    human_judgment: true
    rationale: "Requires a physical 60 Hz console session; this machine's session is RDP (Remote Display Adapter at 32 Hz), so 16.7 ms is unreachable here"
  - id: D4
    description: "Pacing logic (RenderPacer, DwmFlush, swap interval) unchanged"
    requirement: APP-03
    verification:
      - kind: other
        ref: "git diff of plan commits touches only Cargo.toml and crates/uno-host-win32/README.md"
        status: pass
    human_judgment: false

duration: 2 min
completed: 2026-12-17
status: complete
---

# Phase 03 Plan 29: Optimise uno-host-win32 in dev builds and document RDP pacing Summary

**Dev-profile opt-level 3 override for uno-host-win32 plus README note on the RDP ~32 Hz composition cap, bringing loaded debug intervals from p50 68.8 ms to 31.23 ms**

## Performance

- **Duration:** 2 min
- **Started:** 2026-12-17T14:24:45Z
- **Completed:** 2026-12-17T14:26:43Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- Added `[profile.dev.package.uno-host-win32] opt-level = 3` (with a two-line rationale comment) after `[profile.dist]` in the workspace root `Cargo.toml`; release/dist profiles, `Cargo.lock` and all source (including the pacer and `surfaces.rs`) are untouched.
- Documented in `crates/uno-host-win32/README.md` ("Pacing choices" → **Measuring pacing**) that RDP caps DWM composition and `DwmFlush` at ~32 Hz / 31.25 ms, how to measure present intervals on a local console session, and the dev-profile override.
- Verified the fix under load: debug scene example with every core saturated exits 0 and measures **interval p50 31.23 ms / p90 31.62 ms / max 37.59 ms** over the last 250 intervals (pre-fix: 68.8 / 109 / 152 ms; target p50 <= 40 ms; RDP compositor floor 31.25 ms). Idle debug run: p50 31.27 / p90 31.54 / max 40.68 ms, exit 0.

## Task Commits

Each task was committed atomically:

1. **Task 1: Optimise uno-host-win32 in dev builds** - `168d492` (perf)
2. **Task 2: Document RDP composition rate and how to measure pacing** - `44c8ec7` (docs)

**Plan metadata:** committed with SUMMARY.md (docs: complete 03-29 plan)

_Note: Task 1 was `type="tracer"`; its automated verify chain was re-run and passed before expansion (`⚡ Tracer verified end-to-end — expanding`)._

## Files Created/Modified

- `Cargo.toml` - `[profile.dev.package.uno-host-win32]` `opt-level = 3` with G-03-3 rationale comment
- `crates/uno-host-win32/README.md` - **Measuring pacing** bullet under "Pacing choices"

## Load Evidence (G-03-3)

Command (per plan acceptance criteria):

```
bash -c 'trap "kill \$(jobs -p) 2>/dev/null" EXIT; for i in $(seq "$(nproc)"); do (while :; do :; done) & done; cargo run -p uno-host-win32 --example scene -- --frames 300 > target/scene-debug-load.log 2>&1'
```

Result: exit 0; last 250 `interval_ms=` values: n=250, min=25.08, **p50=31.23, p90=31.62, max=37.59 ms**.
Pre-fix comparison: 68.8 / 109 / 152 ms. Target p50 <= 40 ms: met. Compositor floor 31.25 ms: matched.
Idle debug run (`--frames 300`): exit 0; p50=31.27, p90=31.54, max=40.68 ms.
`present_ms`/`work_ms` were not re-measured (the debug session's temporary split was not in the tree).
Pacing is confirmed at ~16.7 ms only by the human UAT test 3 re-run on a local console session (pending).

## Decisions Made

- Only `uno-host-win32` is optimised in dev; no other package overrides and no code change to `surfaces.rs` or the pacer.
- Load evidence is recorded, not gated, per plan; README documents the measurement procedure.

## Deviations from Plan

None - plan executed exactly as written.

Environment note: in this worktree the Skia native library is not fetched into `.cache/`; commands were run with `UNO_SKIA_LIB` pointing at the main checkout's cached `libSkiaSharp.dll` (`X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`). No repository files were changed for this.

## Issues Encountered

None.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- G-03-3 code/documentation half complete. The console-session pacing confirmation remains for `/gsd-verify-work` UAT test 3 on a local (non-RDP) session: `cargo run --release -p uno-host-win32 --example scene -- --frames 300`, expecting ~16.7 ms at 60 Hz.
- `Cargo.lock` unchanged; release/dist size budget unaffected.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-17*

## Self-Check: PASSED

- `Cargo.toml` profile override present; `crates/uno-host-win32/README.md` RDP note present.
- Commits `168d492` and `44c8ec7` are ancestors of HEAD; SUMMARY.md exists on disk.

---
phase: 03-layout-composition-text-and-first-pixels
plan: 27
subsystem: rendering
tags: [skia, opengl, ganesh, msaa, glutin, wgl, g-03-1]

requires:
  - phase: 03-layout-composition-text-and-first-pixels
    provides: SkiaGlTarget / GlRenderTarget GL backend and the Win32 glutin surface host
provides:
  - SkiaGlTarget::begin clamps GL_SAMPLES to Skia's max surface sample count for RGBA8
  - create_gl_window picks the WGL config with the fewest MSAA samples (non-MSAA preferred)
affects: [03-28, 03-29, UAT test 1]

actuals:
  tokens: 819
  tasks: 2
  commits: 3

tech-stack:
  added: []
  patterns:
    - "Driver-sourced GL values clamped at the Skia wrap boundary (Uno SkiaDrawingFactory parity)"

key-files:
  created: []
  modified:
    - crates/uno-gfx-skia/src/skia_gl_target.rs
    - crates/uno-host-win32/src/surfaces.rs

key-decisions:
  - "Clamp samples with samples.min(max).max(0) rather than trusting the driver's GL_SAMPLES"
  - "Pick the fewest-samples WGL config without adding with_multisampling to the template"
  - "Compatibility profile request deferred per plan discretion; add only if UAT test 1 still fails"

patterns-established:
  - "Pure helper + inline #[cfg(test)] unit tests for GL-value clamping logic that needs no GL context"

requirements-completed: [APP-03]

coverage:
  - id: D1
    description: "SkiaGlTarget::begin clamps GL_SAMPLES to gr_recording_context_get_max_surface_sample_count_for_color_type(ctx, RGBA_8888) before gr_backendrendertarget_new_gl"
    requirement: "APP-03"
    verification:
      - kind: unit
        ref: "cargo test -p uno-gfx-skia --lib skia_gl_target (4 tests: non_msaa_framebuffer_stays_zero, sample_count_above_skia_max_is_clamped, supported_sample_count_passes_through, unrenderable_format_wraps_without_msaa)"
        status: pass
      - kind: integration
        ref: "cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png && cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png (software fallback on dev box, RESULT=PASS)"
        status: pass
    human_judgment: false
  - id: D2
    description: "create_gl_window picks the WGL config with the fewest MSAA samples (0 when offered)"
    requirement: "APP-03"
    verification:
      - kind: unit
        ref: "cargo test -p uno-host-win32 (element_host 1 passed; render_thread 5 passed); cargo clippy -p uno-host-win32 -p uno-gfx-skia --all-targets -- -D warnings"
        status: pass
      - kind: integration
        ref: "cargo run -p uno-host-win32 --example scene -- --gl --frames 5 --capture target/win32-scene-gl.png"
        status: pass
    human_judgment: false
  - id: D3
    description: "GL context works on a real GPU (UAT test 1 re-run) — hello --gl uses GL context without software fallback and capture matches combined-basic-100"
    requirement: "APP-03"
    verification: []
    human_judgment: true
    rationale: "Dev box only offers GDI Generic OpenGL 1.1 over RDP, so --gl always falls back to software; a physical-GPU machine is required to confirm the G-03-1 fix."

duration: 4 min
completed: 2026-12-17
status: complete
---

# Phase 03 Plan 27: Clamp GL sample count and prefer non-MSAA WGL config Summary

**Ported Uno's two G-03-1 safeguards: GL_SAMPLES clamped to Skia's RGBA8 max in SkiaGlTarget::begin and fewest-samples WGL config selection in create_gl_window**

## Performance

- **Duration:** 4 min
- **Started:** 2026-12-17T14:24:00Z
- **Completed:** 2026-12-17T14:27:00Z
- **Tasks:** 2 (Task 1 TDD: RED + GREEN; Task 2 auto)
- **Files modified:** 2

## Accomplishments
- `clamp_sample_count(samples, max)` pure function + 4 unit tests; `GlRenderTarget::begin` queries `gr_recording_context_get_max_surface_sample_count_for_color_type(ctx, RGBA_8888)` and passes the clamped count to `gr_backendrendertarget_new_gl` (Uno `SkiaDrawingFactory.cs:211-214` parity)
- `create_gl_window` now selects `configs.min_by_key(|c| c.num_samples())`, matching Uno's non-MSAA legacy `ChoosePixelFormat` (`Win32GraphicsContext.cs:91-131`)
- Dev-box regression guard holds: `hello --gl` falls back to software and its capture passes `combined-basic-100` (RESULT=PASS, 1/70236 differing)

## Task Commits

Each task was committed atomically (Task 1 was TDD):

1. **Task 1 RED: add failing tests for clamp_sample_count** - `207a98a` (test)
2. **Task 1 GREEN: clamp GL sample count in SkiaGlTarget::begin** - `ee09499` (fix)
3. **Task 2: prefer the non-MSAA WGL config in create_gl_window** - `0f2311e` (fix)

**Plan metadata:** this commit (docs: complete plan)

_Note: Task 1 carried `tdd="true"` and produced the RED test commit followed by the GREEN fix commit; no refactor was needed._

## Files Created/Modified
- `crates/uno-gfx-skia/src/skia_gl_target.rs` - `clamp_sample_count` + unit tests; `begin()` clamps samples via Skia's max surface sample count for RGBA_8888
- `crates/uno-host-win32/src/surfaces.rs` - `create_gl_window` config picker changed from max to `min_by_key(num_samples())`

## Decisions Made
- Clamp is `samples.min(max).max(0)` — Uno's `Math.Min` plus a floor at 0 so a negative driver value never reaches Skia.
- Kept the config template unchanged (no `with_multisampling`) per plan: filtering would drop configs on drivers that only list MSAA formats with the attribute set.
- Did not request a compatibility profile (plan discretion) — deferred until UAT test 1 is re-run on a real GPU.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Worktree lacked the gitignored `.cache/nuget/.../libSkiaSharp.dll`; ran the capture with `UNO_SKIA_LIB` pointed at the main checkout's existing asset (`X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`). No repo change.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- G-03-1 fix code-complete and unit-tested; **live confirmation on a real-GPU machine is NOT claimed by this plan** — re-run UAT test 1:
  `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` then `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`
  Expected: no software-fallback message, exit 0, diff passes.
- If UAT test 1 still fails, the optional compatibility-profile request is the next lever.

## TDD Gate Compliance

- RED: `207a98a` `test(03-27): add failing tests for clamp_sample_count` — 4 tests failed to compile (`clamp_sample_count` not found), the expected Rust RED for a new function.
- GREEN: `ee09499` `fix(03-27): clamp GL sample count...` — 4/4 tests pass.
- REFACTOR: none needed.

## Self-Check: PASSED

- `crates/uno-gfx-skia/src/skia_gl_target.rs` exists; `get_max_surface_sample_count_for_color_type` count=1, `fn clamp_sample_count` count=1
- `crates/uno-host-win32/src/surfaces.rs` exists; `min_by_key` count=1, `num_samples() >` count=0
- Commits `207a98a`, `ee09499`, `0f2311e` exist in history
- `cargo test -p uno-gfx-skia --lib skia_gl_target` 4 passed; `cargo test -p uno-host-win32` 6 passed; clippy clean; hello --gl image-diff PASS

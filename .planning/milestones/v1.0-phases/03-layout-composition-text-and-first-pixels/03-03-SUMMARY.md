---
phase: 03-layout-composition-text-and-first-pixels
plan: 03
subsystem: drawing-seam
tags: [uno-gfx, uno-gfx-skia, drawing-session, render-record, sk-picture, software-target, png, rend-02, d-16, d-18, adr-0001, t-03-05, t-03-06]

requires:
  - phase: 03
    provides: 03-01 crate graph, uno-skia-sys in workspace, skia-gate and core-purity gates, uno-types f32 PointF/SizeF/RectF
  - phase: 01
    provides: SPIKE-01 libSkiaSharp C-API scene and draw vocabulary, tools/fetch-skia.ps1

provides:
  - uno-gfx backend-neutral drawing seam (DrawingSession, CommandRecorder, RenderRecord, DrawingFactory, Geometry/PathBuilder, Shader, SoftwareRenderTarget, RoundRect, StrokeStyle, ClipOp, GfxError)
  - uno-gfx-skia libSkiaSharp C-API implementation (SkiaDrawingFactory, SkiaDrawingSession, SkiaCommandRecorder, SkiaRenderRecord, SkiaShader, SkiaGeometryFactory, SkiaPathBuilder, SkiaSoftwareTarget)
  - sk_picture-backed RenderRecord that is Send + Sync and replays deterministically
  - RGBA8 unpremultiplied pixel readback and PNG encoding on the software target
  - tests record_replay.rs (5) and draw_ops.rs (8)

affects: [03-04, 03-05, 03-07, 03-11, 03-12, 03-20]

actuals:
  tokens: 31490
  tasks: 3
  commits: 3
  plan_head_before: 910aa65132b055b8b7741b258eac4ecbabc349e6
  plan_head_after: ce22ba6cb727b2b7505849d1e4b77dac6afa4b36

tech-stack:
  added: []
  patterns:
    - "Object-safe uno-gfx traits with as_any() for backend downcasting; no generic fan-out"
    - "RAII wrapper per Skia handle in uno-gfx-skia, one Drop, // SAFETY: comment on every unsafe block"
    - "SkiaRenderRecord wraps an sk_picture_t and is Send + Sync (assumption A1)"
    - "Software target renders RGBA_8888 premul and reads back RGBA_8888 unpremul"

key-files:
  created:
    - crates/uno-gfx/src/drawing_session.rs
    - crates/uno-gfx/src/command_recorder.rs
    - crates/uno-gfx/src/render_record.rs
    - crates/uno-gfx/src/drawing_factory.rs
    - crates/uno-gfx/src/software_render_target.rs
    - crates/uno-gfx/src/drawing_enums.rs
    - crates/uno-gfx/src/round_rectangle.rs
    - crates/uno-gfx/src/stroke_style.rs
    - crates/uno-gfx/src/shader.rs
    - crates/uno-gfx/src/geometry.rs
    - crates/uno-gfx/src/path_builder.rs
    - crates/uno-gfx-skia/src/skia_handles.rs
    - crates/uno-gfx-skia/src/skia_drawing_session.rs
    - crates/uno-gfx-skia/src/skia_command_recorder.rs
    - crates/uno-gfx-skia/src/skia_render_record.rs
    - crates/uno-gfx-skia/src/skia_drawing_factory.rs
    - crates/uno-gfx-skia/src/skia_shader.rs
    - crates/uno-gfx-skia/src/skia_geometry_factory.rs
    - crates/uno-gfx-skia/src/skia_path_builder.rs
    - crates/uno-gfx-skia/src/skia_software_target.rs
    - crates/uno-gfx-skia/tests/record_replay.rs
    - crates/uno-gfx-skia/tests/draw_ops.rs
  modified:
    - crates/uno-gfx/src/lib.rs
    - crates/uno-gfx-skia/src/lib.rs

key-decisions:
  - "DrawingSession/Geometry/Shader traits are object-safe with an explicit as_any() for backend downcasting; RenderRecord is the only Send + Sync trait"
  - "uno-gfx re-exports PointF/RectF/SizeF from uno-types so uno-gfx-skia needs no new Cargo dependency edge"
  - "SkiaRenderRecord is unsafe impl Send + Sync justified by RESEARCH assumption A1 (sk_picture immutable, atomically refcounted); cross-thread replay test stays in plan 03-11"
  - "Software target rejects 0 or >16384 dimensions before Skia (T-03-06) and encodes PNG through sk_pngencoder_encode"
  - "stroke dash test uses butt dash caps because square dash caps at thickness 2 close a 2 px gap in Skia (Uno sets StrokeCap = DashCap for every dash)"
  - "added private skia_handles.rs for RAII FFI wrappers so all unsafe stays inside uno-gfx-skia and is not re-exported"

patterns-established:
  - "Record-then-replay: CommandRecorder::finish(self: Box<Self>) -> Arc<dyn RenderRecord>; replay takes &mut dyn DrawingSession"
  - "Skia FFI: every handle owns one reference and releases it in Drop; null results become GfxError::NullHandle"
  - "uno-gfx-skia lib.rs exposes only SkiaDrawingFactory and GfxError; tests enforce the Skia-free public surface"

requirements-completed: [REND-02]

coverage:
  - id: D1
    description: "uno-gfx backend-neutral drawing seam with forbid(unsafe_code) and no Skia dependency"
    requirement: REND-02
    verification:
      - kind: other
        ref: "grep -c 'skia' crates/uno-gfx/Cargo.toml == 0; grep -cE 'pub (fn|struct|type|use).*sk_' crates/uno-gfx-skia/src/lib.rs == 0"
        status: pass
      - kind: other
        ref: "cargo xtask skia-gate && cargo xtask core-purity (exit 0)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Recorded draw list replays into raster pixels; same RenderRecord into two targets is byte-identical"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/record_replay.rs#recorded_rect_replays_into_a_software_target"
        status: pass
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/record_replay.rs#identical_record_replays_identically_into_two_targets"
        status: pass
    human_judgment: false
  - id: D3
    description: "Clips, layers, gradients, paths, stroke styles and even-odd fill match pixel expectations"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/draw_ops.rs (8 passed)"
        status: pass
      - kind: other
        ref: "cargo clippy -p uno-gfx -p uno-gfx-skia --all-targets -- -D warnings (exit 0)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Full op scene replays deterministically and the crate root exposes no Skia identifiers"
    requirement: REND-02
    verification:
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/record_replay.rs#scene_render_is_deterministic"
        status: pass
      - kind: integration
        ref: "crates/uno-gfx-skia/tests/record_replay.rs#public_api_has_no_skia_types"
        status: pass
    human_judgment: false

duration: 7 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [03]: Drawing Seam and Skia Backend Summary

**Backend-neutral `uno-gfx` drawing seam and its libSkiaSharp C-API implementation in `uno-gfx-skia`: sk_picture record/replay, deterministic RGBA8 raster output and PNG encoding**

## Performance

- **Duration:** 7 min
- **Completed:** 2026-12-16T20:21:38Z
- **Tasks:** 3 (3 commits)
- **Files modified:** 24 files (3145 insertions, 4 deletions)

## Accomplishments

- `uno-gfx` ports Uno's `Uno.UI.Composition.Drawing` seam with `#![forbid(unsafe_code)]` and no Skia dependency: `DrawingSession`, `CommandRecorder`, `RenderRecord: Send + Sync`, `DrawingFactory`, `Geometry`/`PathBuilder`/`PrimitiveGeometryBuilder`, `Shader`, `SoftwareRenderTarget`, `RoundRect`, `StrokeStyle`, `ClipOp`, `GfxError`, plus `Color`/`Matrix3x2`/`Matrix4x4` neutral types and re-exported `uno-types` `PointF`/`RectF`/`SizeF`.
- `uno-gfx-skia` implements the seam over `uno-skia-sys` with one RAII handle type per Skia object (paint, picture recorder, picture, surface, shader, path, path builder, path effect, rrect, pixmap, dynamic-memory stream, data), every `unsafe` block carrying a `// SAFETY:` comment.
- `SkiaCommandRecorder::finish` ends the `sk_picture_recorder`, wraps the `sk_picture_t` in `SkiaRenderRecord`, and replay calls `sk_canvas_draw_picture`. The record is `Send + Sync` (assumption A1) and immutable after finish.
- `SkiaSoftwareTarget` creates an RGBA_8888 premul raster surface cleared transparent, reads pixels back as RGBA_8888 unpremultiplied, and encodes PNG through `sk_pngencoder_encode`. It rejects 0 or >16384 dimensions before touching Skia (T-03-06).
- `SkiaDrawingFactory` implements linear/radial gradient shaders (including Uno's squashed radial and offset-origin two-point conical fallback), a `SkiaGeometryFactory`, and `SkiaPathBuilder` for move/line/cubic/quadratic/arc/close plus primitive builders.
- Tests: 3 tracer/determinism/public-surface tests + 1 size-guard test in `record_replay.rs`, and 8 pixel tests in `draw_ops.rs` covering clip rect/round rect/path, `save_layer_alpha`, linear and radial gradients, dashed stroke with stroke style, and even-odd path fill.

## Task Commits

1. **Task 1 (tracer): record-then-replay seam over the Skia C API** - `550492f` (feat)
2. **Task 2: clips, layers, shaders, paths and stroke styles** - `11340b7` (feat)
3. **Task 3: deterministic replay and Skia-free public surface** - `ce22ba6` (test)

**Plan metadata:** `docs(03-03): complete ... plan` (this commit)

## Files Created/Modified

- `crates/uno-gfx/src/{lib,drawing_session,command_recorder,render_record,drawing_factory,software_render_target,drawing_enums,round_rectangle,stroke_style,shader,geometry,path_builder}.rs` - backend-neutral drawing seam
- `crates/uno-gfx-skia/src/{lib,skia_handles,skia_drawing_session,skia_command_recorder,skia_render_record,skia_drawing_factory,skia_shader,skia_geometry_factory,skia_path_builder,skia_software_target}.rs` - Skia C-API implementation
- `crates/uno-gfx-skia/tests/record_replay.rs` - tracer, identical-replay determinism, target-size guard, full-scene determinism, public-surface scan
- `crates/uno-gfx-skia/tests/draw_ops.rs` - 8 pixel tests for the geometric drawing ops

## Decisions Made

- `DrawingSession`/`Geometry`/`Shader` are object-safe traits with `as_any()` so the Skia session can downcast its own handles without exposing Skia types; `RenderRecord` is the only `Send + Sync` trait.
- `uno-gfx` re-exports `uno-types` `PointF`/`RectF`/`SizeF`, avoiding a new dependency edge from `uno-gfx-skia` to `uno-types`.
- `SkiaRenderRecord` is `unsafe impl Send + Sync` because the `sk_picture_t` raw pointer is not auto-`Send`; justified by RESEARCH assumption A1 (immutable after recording, atomically refcounted). **A1 note:** the cross-thread replay test is deferred to plan 03-11 as planned; this plan proves deterministic same-thread replay only.
- `save_layer_alpha` is added to the seam beyond Uno's `IDrawingSession` (which has no alpha overload) because the plan's behavior requires it.
- Dash alternation test uses `dash_cap: Butt` with square start/end caps: Skia's square dash caps at thickness 2 extend 1 px each side and close a 2 px gap, and Uno sets `StrokeCap = DashCap` for dashed strokes, so butt dash caps are the faithful way to get alternating 2 px dashes.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added private `skia_handles.rs` module**
- **Found during:** Task 1
- **Issue:** RAII wrappers and conversions are shared by every `uno-gfx-skia` module; the plan's file list had no helper file, and placing FFI helpers in `lib.rs` would risk the crate-boundary Skia-free check.
- **Fix:** Added private `crates/uno-gfx-skia/src/skia_handles.rs` holding `SkiaLibrary`, every RAII handle type, paint builders and enum mappings.
- **Files modified:** `crates/uno-gfx-skia/src/skia_handles.rs`, `crates/uno-gfx-skia/src/lib.rs`
- **Verification:** `cargo test -p uno-gfx-skia` (13 tests pass), `cargo xtask skia-gate`, `cargo xtask core-purity`.
- **Committed in:** `550492f`

**2. [Rule 3 - Blocking] Task 2 trait surface landed in the Task 1 commit**
- **Found during:** Task 1
- **Issue:** The tracer's `DrawingSession` trait methods take `RoundRect`/`Geometry`/`Shader` handles, so the Task 2 value types and trait surface had to exist for the Task 1 crate to compile.
- **Fix:** All seam modules were committed with Task 1; the Task 2 commit carries the `draw_ops.rs` pixel tests and the crate-level clippy allowance.
- **Files modified:** `crates/uno-gfx-skia/tests/draw_ops.rs`, `crates/uno-gfx-skia/src/lib.rs`
- **Verification:** `cargo test -p uno-gfx-skia --test draw_ops` (8 passed).
- **Committed in:** `11340b7`

**3. [Rule 2 - Missing Critical] Target size guard (T-03-06)**
- **Found during:** Task 1
- **Issue:** Threat register T-03-06 requires `create_software_target` to reject zero or >16384 dimensions before calling Skia.
- **Fix:** `SkiaDrawingFactory::create_software_target` validates dimensions and returns `GfxError::InvalidTargetSize`; covered by `software_target_rejects_zero_and_oversized_dimensions`.
- **Files modified:** `crates/uno-gfx-skia/src/skia_drawing_factory.rs`, `crates/uno-gfx-skia/tests/record_replay.rs`
- **Committed in:** `550492f`

**4. [Rule 1 - Bug/expectation] Square dash caps close a 2 px dash gap**
- **Found during:** Task 2
- **Issue:** The `<behavior>` line asked for "square cap, dash [2,2]" alternating every 2 px; in Skia (and Uno, which sets `StrokeCap = DashCap` whenever a dash array is present) square dash caps at thickness 2 extend 1 px each side and merge the 2 px gaps into a solid line.
- **Fix:** The test sets square start/end caps and a butt dash cap, so the 2 px alternation is asserted faithfully; the nuance is documented in the test and SUMMARY.
- **Files modified:** `crates/uno-gfx-skia/tests/draw_ops.rs`
- **Verification:** `dash_stroke_alternates_every_two_pixels` passes.
- **Committed in:** `11340b7`

---

**Total deviations:** 4 auto-fixed (2 blocking, 1 missing critical, 1 expectation correction)
**Impact on plan:** No scope creep; the seam matches the planned API and all pixel checks pass.

## TDD Gate Compliance

Task 2 carried `tdd="true"` (plan type `execute`, plan-level TDD gate inactive). The `draw_ops.rs` tests were authored before the Skia implementation was exercised; because the test file references the extended trait surface it could not compile before the seam existed, so no separate compiling RED commit was produced. GREEN is the `11340b7` commit with 8 passing pixel tests.

## Issues Encountered

- `libSkiaSharp` was not present in the fresh worktree; `pwsh -NoProfile -File tools/fetch-skia.ps1` downloaded and verified it into the gitignored `.cache/nuget`.
- `clippy::arc_with_non_send_sync` fires on `Arc<dyn Geometry>`/`Arc<dyn Shader>` because the trait objects are not `Send`; allowed at the `uno-gfx-skia` crate root with a comment (the shared-handle API uses `Arc` and backends may be `Send`).

## Known Stubs

None.

## Threat Flags

None - the two threat-register items were mitigated: T-03-05 (RAII handle per Skia type with one `Drop`, null checks returning `GfxError`, `unsafe` confined to `uno-gfx-skia` with `// SAFETY:` comments) and T-03-06 (target dimension guard).

## User Setup Required

None - `tools/fetch-skia.ps1` downloads and verifies libSkiaSharp; CI runs it automatically.

## Next Phase Readiness

- `cargo test -p uno-gfx -p uno-gfx-skia`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask skia-gate`, `cargo xtask core-purity`, `cargo xtask stub-gate` and `cargo xtask port-status --check` all exit 0.
- Plan 03-04/03-05 can build composition and fonts/images on the seam; glyph, image and effect members were intentionally not declared here.
- Plan 03-11 owns the cross-thread replay test for `Arc<dyn RenderRecord>` (assumption A1).

## Self-Check: PASSED

- All 24 created/modified files exist on disk.
- Commits `550492f`, `11340b7` and `ce22ba6` are ancestors of HEAD.
- Plan verification commands all exit 0; `record_replay` lists 5 tests and `draw_ops` lists 8 tests.

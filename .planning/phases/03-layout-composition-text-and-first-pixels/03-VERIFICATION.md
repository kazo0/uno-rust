---
phase: 03-layout-composition-text-and-first-pixels
verified: 2026-12-17T15:30:00Z
status: human_needed
score: 16/17 must-haves verified
covered_files:
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-01-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-01-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-02-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-02-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-03-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-03-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-04-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-04-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-05-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-05-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-06-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-06-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-07-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-07-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-08-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-08-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-09-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-09-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-10-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-10-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-11-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-11-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-12-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-12-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-13-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-13-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-14-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-14-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-15-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-15-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-16-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-16-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-17-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-17-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-18-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-18-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-19-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-19-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-20-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-20-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-21-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-21-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-22-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-22-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-23-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-23-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-24-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-24-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-25-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-25-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-26-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-26-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-27-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-27-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-28-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-28-SUMMARY.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-29-PLAN.md
  - .planning/phases/03-layout-composition-text-and-first-pixels/03-29-SUMMARY.md
  - Cargo.toml
  - apps/hello/src/main.rs
  - apps/hello/src/scene.rs
  - apps/hello/tests/combined.rs
  - crates/uno-gfx-skia/src/skia_gl_target.rs
  - crates/uno-host-win32/README.md
  - crates/uno-host-win32/src/surfaces.rs
covered_digest: "v4:sha256:eafc2180e38b49596ba582fcd790ae07101bece0dcb70a407cd08f5827b68859"
behavior_unverified: 1
overrides_applied: 0
re_verification:
  previous_status: human_needed
  previous_score: 8/9
  gaps_closed:
    - "G-03-1 (code half): SkiaGlTarget::begin clamps GL_SAMPLES to Skia's RGBA8 max and create_gl_window prefers the fewest-samples WGL config (plan 03-27)"
    - "G-03-2: the interactive hello window shows the 33-frame animated.gif, which animates (plan 03-28; live animation approved by the user in the UAT test 2 re-run)"
    - "G-03-3 (code/doc half): uno-host-win32 is optimised in dev builds and the README documents the RDP ~32 Hz composition cap (plan 03-29)"
  gaps_remaining: []
  regressions: []
advisory:
  - finding: "WR-01 (03-26 review, carried): multi-paragraph bidi runs are ordered per paragraph rather than across the whole text"
    category: other
    reason: "No direction-sensitive oracle check yet. Add one, then fix it or record a deviation."
    evidence_status: "none provided"
  - finding: "WR-01 (03-REVIEW): the fewest-samples WGL picker does not request a stencil buffer, so the chosen 0-sample config can have 0 stencil bits, unlike Uno's PIXELFORMATDESCRIPTOR (cStencilBits = 1)"
    category: other
    reason: "Fidelity risk on the --gl path only (stencil clipping). The old picker had the same gap. It cannot be observed on this dev box (software fallback). Worth fixing before or alongside the UAT test 1 re-run: add with_stencil_size(8) and rank by stencil presence."
    evidence_status: "none provided (no GPU machine run)"
  - finding: "WR-02 (03-REVIEW): animated_gif_animates_outside_the_golden_scene does not compare two frames, so a GIF frozen on frame 0 would still pass"
    category: other
    reason: "Frame advance is covered by uno-element's gif_advances_with_clock and by the user's live approval, so G-03-2 is closed. The hello test alone does not guard against a regression. Strengthen it by asserting that Image::frame_index advances or that two captures of the corner differ."
    evidence_status: "test gap, no failing behavior"
behavior_unverified_items:
  - truth: "The Win32 host paces frames from the display (DwmFlush after present; GL swap interval)"
    test: "On a local console session (not RDP), run `cargo run --release -p uno-host-win32 --example scene -- --frames 300`"
    expected: "Present intervals track the display refresh, about 16.7 ms at 60 Hz"
    why_human: "This session is RDP, so DWM composes at 32 Hz. I measured p50 31.25 / p90 31.60 / max 32.07 ms (idle, 120 intervals), which matches that cap. A single refresh rate cannot tell display pacing apart from a fixed ~31 ms cap, so a second display rate is needed to discriminate."
human_verification:
  - test: "UAT test 1 re-run on the physical GPU machine: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png`, then `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`"
    expected: "No software-fallback message, exit 0, and the diff passes. The previous run failed with 'sk_surface_new_backend_render_target returned null'"
    why_human: "This dev box exposes only GDI Generic OpenGL 1.1 over RDP, so --gl always falls back to software. The fix (sample clamp and non-MSAA config) was found by code comparison and is unit-tested only as a pure function."
  - test: "UAT test 3 re-run on a local console session: `cargo run --release -p uno-host-win32 --example scene -- --frames 300`"
    expected: "Present intervals of about 1000/refresh ms (16.7 ms at 60 Hz)"
    why_human: "An RDP session caps composition at 32 Hz. See behavior_unverified_items."
---

# Phase 3: Layout, Composition, Text and First Pixels Verification Report

**Phase Goal:** A tree of elements measures, arranges, records and paints real text and graphics through Skia into a headless raster target and a live Win32 window, driven only by the pump.
**Verified:** 2026-12-17
**Status:** human_needed
**Re-verification:** Yes, after UAT gap closure (plans 03-27, 03-28 and 03-29 for G-03-1, G-03-2 and G-03-3)

## Goal Achievement

All three UAT gaps are closed in code. Each fix is the root-cause change named in the diagnosis.

- **G-03-1:** the clamp and the config picker are in place. The dev-box `--gl` capture still matches the golden.
- **G-03-2:** the live GIF is in place, and the user approved it live.
- **G-03-3:** the dev-profile override and the README note are in place, and the pacer is untouched.

I ran the full suite, all gates and all 17 goldens on current main, and all of them pass.

Two checks are still open, and both need hardware this machine lacks:

- the real-GPU GL run (UAT test 1)
- console-session pacing (UAT test 3)

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: panels match the layout oracle at 100/125/150/175% with rounding; the cycle guard holds | VERIFIED (regression) | Full workspace run green |
| 2 | SC2: TextBlock measures to Uno's sizes on the SPIKE-05 corpus at two DPIs | VERIFIED (regression) | Full workspace run green |
| 3 | SC3: the combined scene renders within tolerance headless and in a live Win32 window; recolor repaints without a rebuild | VERIFIED (software context); GL on a real GPU needs a human | `image-diff --all`: 17 goldens, 0 failed. `hello --gl` capture on the dev box: software fallback, diff PASS (1/70236). `recolor_no_rebuild` passes. Real-GPU GL is human item 1 |
| 4 | SC4a: deterministic headless host; the core spawns no threads, never blocks and never reads the clock | VERIFIED (regression) | `cargo xtask core-purity` exit 0 |
| 5 | SC4b: the Win32 host paces frames from the display | PRESENT_BEHAVIOR_UNVERIFIED | Pacer unchanged (no commit since 01c5409 touches render_pacer.rs or render_thread.rs). My idle run measured p50 31.25 ms, which equals the RDP 32 Hz cap. A second display rate is needed to discriminate |
| 6 | SC5: one Skia, one shaper, no Skia type above the seam | VERIFIED (regression) | `cargo xtask skia-gate` exit 0 |
| 7 | Multi-paragraph non-ASCII TextBlock lays out and paints (REND-03, 03-24) | VERIFIED (regression) | Tests pass in the full run |
| 8 | Grid re-lays out after its definitions are cleared and re-added (LAYT-02, 03-25) | VERIFIED (regression) | Tests pass in the full run |
| 9 | ShapeVisual re-records and reports damage on shape, geometry or brush change (REND-01, 03-26) | VERIFIED (regression) | Tests pass in the full run |
| 10 | SkiaGlTarget::begin never hands Skia a sample count above `gr_recording_context_get_max_surface_sample_count_for_color_type(ctx, RGBA_8888)` (03-27) | VERIFIED | `skia_gl_target.rs:142-150` queries the max and clamps with `clamp_sample_count`, and the clamped value goes to `gr_backendrendertarget_new_gl` (line 162). Four unit tests pass (`cargo test -p uno-gfx-skia --lib skia_gl_target`) |
| 11 | create_gl_window picks the WGL config with the fewest MSAA samples (03-27) | VERIFIED | `surfaces.rs:187-189` is `configs.min_by_key(\|config\| config.num_samples())`, and the old max picker is gone. The stencil caveat is advisory WR-01 |
| 12 | On the dev box `hello --gl` still falls back to software and the capture passes combined-basic-100 (03-27) | VERIFIED | I ran it. It printed "GL context unavailable (OpenGL version '1.1.0'...) falling back", exited 0, and image-diff reported RESULT=PASS |
| 13 | The interactive hello window shows animated.gif and its frames advance (03-28, G-03-2) | VERIFIED (human-approved) | `main.rs:205-212` gates `scene::add_animated_gif(&root)` on a live run, and `scene.rs:252-258` loads `animated.gif` aligned Left/Bottom. The frame advance pipeline is covered by `gif_advances_with_clock` (uno-element). The user approved the live animation in the UAT test 2 re-run (03-28 SUMMARY D1, confirmed by the orchestrator). The hello test is weak (advisory WR-02) |
| 14 | combined_scene() is unchanged; goldens, the Win32 --frames captures and the recolor check render as before (03-28) | VERIFIED | `golden_combined_basic`, `recolor_no_rebuild` and `animated_gif_animates_outside_the_golden_scene` pass (3/3). The last asserts that no pixel outside the x<56, y>=200 corner changes. `image-diff --all` passes |
| 15 | Debug builds optimise uno-host-win32 and the debug scene run survives (03-29) | VERIFIED | `Cargo.toml:71-72` `[profile.dev.package.uno-host-win32] opt-level = 3`. My debug idle run of 150 frames exited 0 with intervals p50 31.25 / max 32.07 ms. The loaded-run numbers (p50 31.23 ms) come from the SUMMARY and I did not re-run them |
| 16 | The README documents the RDP ~32 Hz / 31.25 ms cap and how to measure pacing (03-29) | VERIFIED | `crates/uno-host-win32/README.md:43-44` |
| 17 | The pacing logic (RenderPacer, DwmFlush, swap interval) is unchanged (03-29) | VERIFIED | The non-planning diff 01c5409..HEAD touches only Cargo.toml, the hello app, skia_gl_target.rs, the win32 README and surfaces.rs (config picker only) |

**Score:** 16/17 truths verified (1 present but behavior-unverified, 0 failed)

### Advisory (New Scope, Unevidenced)

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | Per-paragraph bidi run order (03-26 WR-01, carried) | other | No direction-sensitive evidence |
| 2 | The fewest-samples WGL picker may choose a config with 0 stencil bits (03-REVIEW WR-01) | other | GL path only, and this box cannot observe it. Fixing it before the UAT test 1 re-run would make that run more meaningful |
| 3 | The hello animated-GIF test does not prove frames advance (03-REVIEW WR-02) | other | Covered by `gif_advances_with_clock` and the user's live approval. This is a test-strength issue, not a behavior gap |

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/uno-gfx-skia/src/skia_gl_target.rs` | `clamp_sample_count`, its tests, and the clamp in begin() | VERIFIED | Lines 43-45, 142-162 and 218-233 |
| `crates/uno-host-win32/src/surfaces.rs` | Fewest-samples config picker | VERIFIED | Lines 184-189 |
| `apps/hello/src/scene.rs` | `add_animated_gif` | VERIFIED | Lines 249-258. Not part of `combined_scene` |
| `apps/hello/src/main.rs` | Live-only call to `add_animated_gif` | VERIFIED | Lines 205-212 |
| `apps/hello/tests/combined.rs` | Corner-isolation test | VERIFIED | Lines 75-116. Passes |
| `Cargo.toml` | Dev-profile override | VERIFIED | Lines 71-72 |
| `crates/uno-host-win32/README.md` | RDP pacing note | VERIFIED | Lines 43-44 |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| skia_gl_target.rs | uno-skia-sys binding | `gr_recording_context_get_max_surface_sample_count_for_color_type` (compiles and links; the tests run) | WIRED |
| surfaces.rs GlSurface | `GlRenderTarget::begin(samples)` | the GL_SAMPLES value from `query_gl_state` is clamped inside begin | WIRED |
| main.rs run_window | scene::add_animated_gif | `if live { scene::add_animated_gif(&root) }` before `set_content` | WIRED |
| scene.rs | Image frame timer | `animated.gif` → `set_frames` (>1 frame) → timer. The headless test sees NotIdle and more than one frame | WIRED |
| Cargo.toml dev override | surfaces.rs present_rgba | Cargo per-package profile, honoured from the workspace root | WIRED |

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Real Data | Status |
|----------|------|--------|-----------|--------|
| hello live GIF | GIF frames | `ms-appx:///Assets/Formats/animated.gif` decoded by sk_codec | 33 frames (test asserts >1) | FLOWING |
| GL backend render target | sample count | driver GL_SAMPLES clamped by Skia's max | Unit-tested clamp; live driver value not observable here | FLOWING (GPU run pending) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Sample clamp | `cargo test -p uno-gfx-skia --lib skia_gl_target` | 4 passed | PASS |
| Hello scene tests | `cargo test -p hello --test combined` | 3 passed | PASS |
| Win32 host tests | `cargo test -p uno-host-win32` | 7 passed | PASS |
| Dev-box GL-path capture | `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` + image-diff | Software fallback, RESULT=PASS 1/70236 | PASS |
| Debug scene pacing (idle, RDP) | `cargo run -p uno-host-win32 --example scene -- --frames 150` | exit 0, p50 31.25 / p90 31.60 / max 32.07 ms | PASS (equals the RDP cap) |
| Full workspace (once) | `cargo test --workspace --no-fail-fast` | 102 suites, 1036 passed, 0 failed | PASS |
| Gates | `cargo xtask stub-gate / skia-gate / core-purity / port-status --check` | all exit 0 | PASS |
| Goldens | `cargo xtask image-diff --all` | 17 goldens, 0 failed | PASS |

### Probe Execution

Not applicable. The phase declares no `probe-*.sh` scripts, and its runnable checks are the xtask gates above.

### Requirements Coverage

All 12 phase IDs map to Phase 3 in REQUIREMENTS.md, and the union of the plans' `requirements:` fields claims exactly these 12. None is orphaned.

| Requirement | Source Plans | Status | Evidence |
|-------------|--------------|--------|----------|
| LAYT-01 | 03-02, 04, 06 | SATISFIED | Oracle at four scales |
| LAYT-02 | 03-09, 12, 15, 17, 18, 25 | SATISFIED | Truth 8 |
| LAYT-06 | 03-19 | SATISFIED | transforms-clips goldens |
| LAYT-07 | 03-21 | SATISFIED | shapes golden |
| LAYT-08 | 03-20, 22 | SATISFIED | brushes golden, recolor test |
| LAYT-09 | 03-05, 10, 22, 28 | SATISFIED | Images golden; GIF animates headless and live (truth 13) |
| LAYT-10 | 03-04, 06, 19 | SATISFIED | Four-scale oracle |
| REND-01 | 03-07, 08, 12, 26 | SATISFIED | Truth 9 |
| REND-02 | 03-01, 03, 05 | SATISFIED | skia-gate |
| REND-03 | 03-02, 13, 14, 16, 24 | SATISFIED | Truth 7 |
| APP-03 | 03-11, 23, 27, 28, 29 | SATISFIED (software) / NEEDS HUMAN (GL on a GPU, console pacing) | Truths 3, 5, 10-17 |
| APP-04 | 03-12, 23 | SATISFIED | Headless host drives all goldens |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| Gap-closure files (7) | - | TBD/FIXME/XXX/todo!() | - | None found |
| crates/uno-gfx-skia/src/skia_gl_target.rs | 142 | Max sample count queried over FFI every frame (review IN-02) | Info | Negligible cost |
| apps/hello/tests/combined.rs | 109 | Corner bounds are magic numbers (review IN-01) | Info | Test maintenance |
| Carried from earlier reports: D-CR-01, D-CR-02, D-CR-03, D-WR-07 | - | - | Warning | Unchanged and outside the gap-closure scope |

### Human Verification Required

1. **GL on a real GPU (UAT test 1 re-run).** On the GPU machine, run `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png`, then `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`.
   - Expected: no fallback message, exit 0, and the diff passes.
   - Why human: this box only has GDI GL 1.1 over RDP.
   - Suggestion: consider the stencil fix (advisory 2) first. If the run still fails, plan 03-27 names the next step: request a compatibility profile.
2. **Console pacing (UAT test 3 re-run).** From a local, non-RDP session, run `cargo run --release -p uno-host-win32 --example scene -- --frames 300`.
   - Expected: intervals of about 16.7 ms at 60 Hz.
   - Why human: RDP caps composition at 32 Hz.

### Gaps Summary

No code gaps remain.

- **G-03-2** is fully closed: it is implemented, tested headless, and approved live.
- **G-03-1** and **G-03-3** are closed as far as this machine can show:
  - G-03-1: Uno's two safeguards are ported, with a unit-tested clamp and no regression on the fallback path.
  - G-03-3: the debug build no longer starves the present, the RDP cap is documented, and pacing on this RDP session sits at the compositor floor.

Confirming G-03-1 and G-03-3 needs a GPU machine and a console session, so the phase is waiting on the two human checks above.

---

_Verified: 2026-12-17_
_Verifier: Claude (gsd-verifier)_

---
status: diagnosed
trigger: "gl-capture-diff-gpu: hello --gl capture on a real GPU passes image-diff against the Uno combined-basic golden"
created: 2026-12-17T00:00:00Z
updated: 2026-12-17T00:00:00Z
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: diagnosed
---

## Current Focus

hypothesis: 64 differing px are GPU (Ganesh GL) vs CPU-raster rasterization differences, not a port bug
bug_class: Bohrbug (deterministic; test-oracle/config category)
candidate_causes: [code: GL readback/format bug (eliminated, would hit thousands of px); code: 150% scale bug (eliminated, headless 150 passes); config: tolerance calibrated only for raster-vs-raster (confirmed); environment: GPU rasterizer differs from CPU raster (confirmed)]
and_gate: yes - needs both a GPU-rasterized candidate AND a raster-only golden/tolerance
blind_spots: the GPU machine's diff PNG (target/image-diff/combined-basic-150.diff.png) and --measure histogram were not seen; if differing pixels form a solid block or sit far from edges/images, the hypothesis is wrong
next_action: on the GPU machine run `cargo xtask image-diff target/w32-gl-150.png tests/golden/combined-basic-150.png --measure` and check the diff PNG shows only edge/image pixels

## Symptoms

expected: No software-fallback message, exit 0, and the diff passes.
actual: IMAGE-DIFF cand=target/w32-gl-150.png ref=tests/golden/combined-basic-150.png differing=64/157932 (0.0405%) T=4 F=0.0001 RESULT=FAIL. Physical GPU machine at 150%. GL path rendered (no null render target). At 175% SIZE MISMATCH (no 175 golden).
errors: image-diff exit 1; 64 of 157932 differing, tolerance 0.01%
reproduction: GPU machine: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-150.png` then `cargo xtask image-diff target/w32-gl-150.png tests/golden/combined-basic-150.png`
started: UAT re-run after 03-27 gap closure

## Eliminated

- hypothesis: capture includes the live-only animated GIF (03-28) and those pixels differ from the golden
  evidence: apps/hello/src/main.rs:205-211 adds the GIF only when frames, capture and recolor-at are all unset; --capture skips it
  timestamp: 2026-12-17
- hypothesis: the port renders combined-basic wrong at 150% (scale/layout bug, not backend)
  evidence: headless software render at 1.5 vs combined-basic-150.png gives 4/157932 (0.0025%) PASS; 0 px above T=8
  timestamp: 2026-12-17
- hypothesis: GL readback/format bug (vertical flip, premul/unpremul, sRGB, BGRA swap)
  evidence: any of these changes thousands of pixels; 64/157932 (0.04%) matching means 99.96% of the frame is identical, so the readback and format are right
  timestamp: 2026-12-17

## Evidence

- timestamp: 2026-12-17
  checked: crates/uno-host-win32/src/surfaces.rs:371 + crates/uno-gfx-skia/src/skia_gl_target.rs encode_png
  found: the GL capture reads back the Ganesh GPU surface (sk_surface_read_pixels on the wrapped GL FBO); it is not re-rendered on a raster surface
  implication: the compared pixels are GPU-rasterized
- timestamp: 2026-12-17
  checked: tests/golden/combined-basic-150.json
  found: golden host uno-headless, backend skia-software (Uno, SkiaSharp 4.158.1 CPU raster)
  implication: the golden is a CPU-raster oracle
- timestamp: 2026-12-17
  checked: image-diff-policy.toml header
  found: T=4/F=0.0001 FROZEN from a raster-vs-raster measurement (max channel delta 2); GPU backends never measured
  implication: the tolerance was never calibrated for Ganesh-vs-raster divergence
- timestamp: 2026-12-17
  checked: headless combined-basic-150 vs golden (--measure)
  found: 4 px at T=4, 1 px above T=5..8, 0 above T=9 -> PASS
  implication: same scene, same code, CPU raster passes; only the backend differs in the failing run
- timestamp: 2026-12-17
  checked: apps/hello/src/scene.rs content
  found: ellipse with RadialGradient 6px stroke, dashed Path, rounded Borders (one with ImageBrush), PNG/JPEG/WebP/GIF images scaled to 1.5x, text
  implication: Ganesh draws these with different algorithms than raster (analytic AA ops for ovals/rrects, tessellated/atlas path AA, GPU texture bilinear sampling, shader gradients), so edge and resampled pixels differ by more than 4/255 in a few dozen places
- timestamp: 2026-12-17
  checked: crates/uno-host-win32/README.md "GL vs headless"
  found: "Not yet measured (no GL display)"; the plan expected a GL figure to be recorded once a GPU machine ran it
  implication: a GL-specific tolerance was always an open item

## Resolution

root_cause: Not a rendering bug. The GL capture is rasterized by Skia Ganesh on the GPU (analytic AA for ovals/rrects, GPU path AA, shader gradients, GPU texture sampling for the scaled images), but it is compared with a golden made by Uno's CPU raster backend, using the T=4 / F=0.01% tolerance frozen from a raster-vs-raster measurement (max delta 2). GPU and CPU raster are not bit-compatible on edges and resampled pixels, so 64 px (0.04%) go over T=4. The same scene through the CPU raster path passes the same golden (4 px).
fix:
verification:
files_changed: []

---
status: complete
phase: 03-layout-composition-text-and-first-pixels
source: [03-VERIFICATION.md]
started: 2026-12-16T00:00:00Z
updated: 2026-12-17T04:35:22.070Z
---

## Current Test

[testing complete]

## Tests

### 1. GL context capture passes against the Uno golden
run: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` on a machine with an OpenGL 2.0+ driver, then `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`
expected: GL context is used (not the software fallback) and the capture passes against the Uno golden
result: issue
reported: "render failed: sk_surface_new_backend_render_target returned null / hello: sk_surface_new_backend_render_target returned null / error: process didn't exit successfully: `target\debug\hello.exe --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` (exit code: 1)"
severity: blocker
context: "Separate physical Windows machine with a GPU driver; GL context was created (no software-fallback message), then Skia surface creation over the GL framebuffer failed"

### 2. Live window interaction and multi-monitor DPI
run: Run hello in a window, drag/resize it, watch the GIF animate, and move the window between monitors with different DPI
expected: No blank or frozen window during the modal loop; GIF frames advance; XamlRoot scale changes and the scene relayouts sharply
result: issue
reported: "no gif is animating"
severity: major
context: "Software context, `cargo run -p hello` (no --frames), dev machine"

### 3. Display frame pacing
expected: Present interval tracks the display refresh
result: issue
reported: "present intervals over frames 279-300 range 37.30-74.19 ms (mostly 42-57 ms, ~20 fps, jittery) — e.g. interval_ms=63.79, 42.49, 49.81, 50.06, 56.67, 44.59, 74.19, 60.74, 51.72, 45.27, 57.73, 54.84, 46.52, 48.41, 55.25, 52.47, 48.56, 44.88, 41.88, 37.30, 42.11, 42.72"
severity: major
context: "`cargo run -p uno-host-win32 --example scene -- --frames 300`, software context, debug build, dev machine (whose session exposes only GDI Generic GL 1.1, possibly a remote session — diagnosis should rule out debug-build render cost and remote-desktop compositor rate before blaming DwmFlush pacing)"

## Summary

total: 3
passed: 0
issues: 3
pending: 0
skipped: 0
blocked: 0

## Gaps

- gap_id: G-03-1
  truth: "GL context is used (not the software fallback) and the capture passes against the Uno golden"
  status: failed
  reason: "User reported: render failed: sk_surface_new_backend_render_target returned null (hello --gl exits with code 1 on a real GPU machine)"
  severity: blocker
  test: 1
  artifacts: []
  missing: []

- gap_id: G-03-2
  truth: "GIF frames advance in the live Win32 window"
  status: failed
  reason: "User reported: no gif is animating"
  severity: major
  test: 2
  artifacts: []
  missing: []

- gap_id: G-03-3
  truth: "Present interval tracks the display refresh"
  status: failed
  reason: "User reported: present intervals ~37-74 ms (mostly 42-57 ms, ~20 fps, jittery) in the scene example"
  severity: major
  test: 3
  artifacts: []
  missing: []

---
status: testing
phase: 03-layout-composition-text-and-first-pixels
source: [03-VERIFICATION.md]
started: 2026-12-16T00:00:00Z
updated: 2026-12-16T00:00:00Z
---

## Current Test

number: 1
name: GL context capture passes against the Uno golden
expected: |
  GL context is used (not the software fallback) and the capture passes against the Uno golden
awaiting: user response

## Tests

### 1. GL context capture passes against the Uno golden
run: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` on a machine with an OpenGL 2.0+ driver, then `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`
expected: GL context is used (not the software fallback) and the capture passes against the Uno golden
result: [pending]

### 2. Live window interaction and multi-monitor DPI
run: Run hello in a window, drag/resize it, watch the GIF animate, and move the window between monitors with different DPI
expected: No blank or frozen window during the modal loop; GIF frames advance; XamlRoot scale changes and the scene relayouts sharply
result: [pending]

### 3. Display frame pacing
expected: Present interval tracks the display refresh
result: [pending]

## Summary

total: 3
passed: 0
issues: 0
pending: 3
skipped: 0
blocked: 0

## Gaps

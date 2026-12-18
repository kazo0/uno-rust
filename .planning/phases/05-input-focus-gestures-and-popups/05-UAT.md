---
status: testing
phase: 05-input-focus-gestures-and-popups
source: [05-VERIFICATION.md]
started: 2026-12-18T18:20:00Z
updated: 2026-12-18T18:20:00Z
---

## Current Test

number: 1
name: Real touch and pen hardware (D-03): cargo run -p hello on a touch/pen device
expected: |
  Touch and pen strokes produce Entered/Pressed/Moved/Released/Exited in WinUI order with real pressure/tilt/eraser/barrel; Tapped/Holding/manipulation behave as in the headless suites
awaiting: user response

## Tests

### 1. Real touch and pen hardware (D-03): cargo run -p hello on a touch/pen device
expected: Touch and pen strokes produce Entered/Pressed/Moved/Released/Exited in WinUI order with real pressure/tilt/eraser/barrel; Tapped/Holding/manipulation behave as in the headless suites
result: [pending]

### 2. Japanese IME typing in apps/hello (D-07, SC5, 05-16 must-have 7)
expected: Composition shows underlined in the SampleEdit at the caret, the candidate window sits at the caret, commit inserts once; Backspace deletes
result: [pending]

## Summary

total: 2
passed: 0
issues: 0
pending: 2
skipped: 0
blocked: 0

## Gaps

---
status: testing
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
source: [07-VERIFICATION.md]
started: 2026-12-19T18:00:00Z
updated: 2026-12-19T18:00:00Z
---

## Current Test

number: 1
name: Look at the Win32 stress page (cargo run -p uno-host-win32 --example stress_page -- --layout <name>)
expected: |
  Rows draw correctly, no blank gaps or duplicated rows while scrolling, the scroll bar tracks position, recycled containers show the right item text
awaiting: user response

## Tests

### 1. Look at the Win32 stress page (cargo run -p uno-host-win32 --example stress_page -- --layout <name>)
expected: Rows draw correctly, no blank gaps or duplicated rows while scrolling, the scroll bar tracks position, recycled containers show the right item text
result: [pending]

### 2. Decide whether SC1 holds for ToolTip: its contract lists no states because the XAML loader rejects a *ThemeAnimation as a Storyboard child
expected: Either accept the exception (add an override) or give the loader/uno-anim defect an owning plan in a later phase so the ToolTip contract can list Opened/Closed
result: [pending]

### 3. Decide on the 7 tracker rows dispositioned n/a for behaviour that is simply not ported (ViewManager focus pinning, 6 rows; FrameworkElement.DataContextChanged, 1 row)
expected: Re-tag to an owning plan (e.g. awaiting:phase8:<reason>) so port-status tracks them, or record an accepted override; also correct view_manager.rs:53-55
result: [pending]

## Summary

total: 3
passed: 0
issues: 0
pending: 3
skipped: 0
blocked: 0

## Gaps

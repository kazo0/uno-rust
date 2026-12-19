---
status: complete
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
source: [07-VERIFICATION.md]
started: 2026-12-19T18:00:00Z
updated: 2026-12-19T17:15:34.027Z
---

## Current Test

[testing complete]

## Tests

### 1. Look at the Win32 stress page (cargo run -p uno-host-win32 --example stress_page -- --layout <name>)
expected: Rows draw correctly, no blank gaps or duplicated rows while scrolling, the scroll bar tracks position, recycled containers show the right item text
result: pass

### 2. Decide whether SC1 holds for ToolTip: its contract lists no states because the XAML loader rejects a *ThemeAnimation as a Storyboard child
expected: Either accept the exception (add an override) or give the loader/uno-anim defect an owning plan in a later phase so the ToolTip contract can list Opened/Closed
result: pass
  note: Owner accepted the SC1 exception for ToolTip (tracking/deviations/07-09-sc1-tooltip-override.md); the loader defect remains open.

### 3. Decide on the 7 tracker rows dispositioned n/a for behaviour that is simply not ported (ViewManager focus pinning, 6 rows; FrameworkElement.DataContextChanged, 1 row)
expected: Re-tag to an owning plan (e.g. awaiting:phase8:<reason>) so port-status tracks them, or record an accepted override; also correct view_manager.rs:53-55
result: pass
  note: The 6 ViewManager focus-pinning rows and the DataContextChanged row were re-tagged awaiting:phase8; view_manager.rs:53-55 corrected.

## Summary

total: 3
passed: 3
issues: 0
pending: 0
skipped: 0
blocked: 0

## Gaps

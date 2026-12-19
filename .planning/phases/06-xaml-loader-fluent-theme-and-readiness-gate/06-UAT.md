---
status: testing
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
source: [06-VERIFICATION.md]
started: 2026-12-19T06:05:00Z
updated: 2026-12-19T06:05:00Z
---

## Current Test

number: 1
name: Review the APP-05 member table and the UNO_ERR_NOT_SUPPORTED list (tracking/deviations/06-08-app05-unsupported-members.md)
expected: |
  Owner accepts the table, including UISettings.GetDisplayRange not implemented (not a real WinRT member) and Launcher.LaunchFileAsync always returning NotSupported
awaiting: user response

## Tests

### 1. Review the APP-05 member table and the UNO_ERR_NOT_SUPPORTED list (tracking/deviations/06-08-app05-unsupported-members.md)
expected: Owner accepts the table, including UISettings.GetDisplayRange not implemented (not a real WinRT member) and Launcher.LaunchFileAsync always returning NotSupported
result: [pending]

### 2. Accept or reject the SC5 'live-object counters at zero' reading
expected: Live handles reach 0 (checked by live_handles_zero); live objects return to a post-launch, post-warm-up baseline (live_objects_back_to_start), which includes 7-8 unidentified thread-lifetime framework objects and the launched Application/Window
result: [pending]

### 3. Decide WR-08: should xaml-strict materialize the Fluent merged dictionary's lazy entries?
expected: Owner either accepts the current gate (SC3 met by four checked-in unresolved fixtures) or schedules the ~1,900 findings a materializing trial produced
result: [pending]

### 4. Schedule WR-05 (attribute-value prefixes resolve against the first document-wide xmlns, not the in-scope one)
expected: A planned node-model refactor is assigned to a phase, or the limitation is accepted
result: [pending]

## Summary

total: 4
passed: 0
issues: 0
pending: 4
skipped: 0
blocked: 0

## Gaps

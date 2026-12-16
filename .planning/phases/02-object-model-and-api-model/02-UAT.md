---
status: complete
phase: 02-object-model-and-api-model
source: [02-VERIFICATION.md]
started: 2026-12-16T16:05:00Z
updated: 2026-12-16T16:22:18.263Z
---

## Current Test

[testing complete]

## Tests

### 1. Resolve the flagged 02-09 prohibition (REVIEW WR-03): confirm whether dropping a removed or replaced Value while ObservableVector's items RefCell borrow is held can run a Foreign release callback that re-enters the collection and panics
expected: Either the release is shown to be deferred until after the borrow ends (e.g. displaced Values returned and dropped by the caller, as property_system.rs update() does), or the prohibition is accepted as a known deviation / scheduled for a fix
result: issue
reported: "fix it"
severity: major

## Summary

total: 1
passed: 0
issues: 1
pending: 0
skipped: 0
blocked: 0

## Gaps

- gap_id: G-02-1
  truth: "Dropping a removed or replaced Value while ObservableVector's items RefCell borrow is held must not run a Foreign release callback that re-enters the collection and panics; displaced Values are dropped after the borrow ends"
  status: failed
  reason: "User reported: fix it"
  severity: major
  test: 1
  artifacts: []
  missing: []

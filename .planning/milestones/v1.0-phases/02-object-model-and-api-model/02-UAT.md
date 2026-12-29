---
status: diagnosed
phase: 02-object-model-and-api-model
source: [02-VERIFICATION.md]
started: 2026-12-16T16:05:00Z
updated: 2026-12-16T16:22:18.263Z
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  gap_snapshot: "diagnosed::scenarios=0"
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
  status: resolved
  resolved_by: "02-21-PLAN.md"
  resolved_at: "2026-12-16"
  reason: "User reported: fix it"
  severity: major
  test: 1
  root_cause: "ObservableVector mutators (set_at, remove_at, remove_at_end, clear, replace_all in crates/uno-element/src/observable_vector.rs:137-235) drop displaced Values while the items RefCell borrow is held; dropping a Value::Foreign runs the host release callback synchronously (ForeignRef::drop), and dropping a last Value::Object runs release_box, which can drop a ForeignSlot callback — a callback that re-enters the collection panics with already borrowed"
  artifacts:
    - path: "crates/uno-element/src/observable_vector.rs"
      issue: "all five mutators drop displaced Values inside the items borrow scope"
  missing:
    - "Move displaced Values out of the borrow scope and drop them after the RefCell guard is released, matching property_system.rs::update (std::mem::replace/take for set_at/clear/replace_all; return removed item from remove_at/remove_at_end)"
    - "Regression tests with a Value::Foreign whose release callback re-enters the vector (size()/remove_at) for each mutator"
  debug_session: .planning/debug/observable-vector-borrow-across-drop.md

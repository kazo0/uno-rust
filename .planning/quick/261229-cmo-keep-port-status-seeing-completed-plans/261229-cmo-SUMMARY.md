---
phase: quick-261229-cmo
plan: 01
subsystem: xtask
tags: [port-status, plan-gate, milestone-archive, TOOL-02]
requires: []
provides:
  - "port-status --check finds completed plans under .planning/phases/ and .planning/milestones/<version>-phases/"
  - "The plan gate has no finding for a SUMMARY.md that only moves"
affects: [milestone close]
tech-stack:
  added: []
  patterns: []
key-files:
  created: []
  modified:
    - tools/xtask/src/port_status.rs
    - tools/xtask/src/plan_gate.rs
    - CONTRIBUTING.md
key-decisions:
  - "The plan gate leaves out exact renames from one summary path to another; edited and copied summaries are judged"
  - "A plan of a closed milestone does not resolve as the plan of a new code change"
requirements-completed: []
actuals:
  tokens: 2460
  tasks: 2
  commits: 2
plan_head_before: bfa54fb9d1471348ca75abcde3eae8c150a53b40
plan_head_after: b39cf89b780c2db5737bff3f8a566a3c949b73b7
completed: 2026-12-29
status: complete
---

# Quick task 261229-cmo: Tracking checks after a milestone is closed Summary

**`port-status --check` reads the completed plans of closed milestones too, and the plan gate no longer judges a summary that only moves to the archive.**

## What changed

| Commit | Change |
|---|---|
| ef7e6dfc | `completed_plan_ids` reads `.planning/phases` and each `.planning/milestones/*-phases` folder. A missing folder adds nothing. |
| b39cf89b | `collect` in the plan gate asks git for exact renames between summary paths and leaves them out. CONTRIBUTING.md states the rule. |

## Failing before, passing after

| Test | Before the change | After |
|---|---|---|
| `awaiting_a_plan_of_a_closed_milestone_is_a_violation` | 0 violations, 1 expected | passes |
| `moved_summary_is_judged_only_when_edited` | 3 findings (10-11, 10-12, 09-02), 2 expected | passes |
| Gate on a simulated archive commit of v1.0 | exit code 1, 3 findings | exit code 0, 1438 changed files, 0 findings |

The simulated commit was run with the new gate and, as a control, with the old `plan_gate.rs`.

## Checks

- `cargo test -p xtask`: 113 passed, 0 failed.
- `cargo clippy -p xtask --all-targets -- -D warnings`: no warnings.
- No change since 7945ad94 in a toml file, `Cargo.lock`, `crates`, `apps`, `tracking` or `.planning/phases`.
- `cargo xtask plan-gate --base 7945ad94 --head HEAD` on the two code commits: 0 findings.

## Deviations from Plan

None.

## For the person who closes the milestone

- Move the summaries without edits in the PR, and do not use `--archive-quick` in the PR that carries this change (see the plan).
- `tracking/README.md`, line 55, names only `.planning/phases/` as the place of a completed plan. The plan allows no change under `tracking`, so the sentence is not updated.
- After the real archive commit, run `cargo xtask plan-gate --base origin/main --head HEAD`. This was not possible here.

## Self-Check: PASSED

Both commits are in the branch, all three changed files exist, and every verify command of the plan passed.

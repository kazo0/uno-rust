---
phase: quick-261229-owo
plan: 01
subsystem: ci
tags: [ci, schedule, size, TOOL-05]
key-files:
  modified:
    - .github/workflows/ci.yml
    - CONTRIBUTING.md
    - README.md
status: complete
completed: 2026-12-29
---

# Quick task 261229-owo: Split the tests from the size job and run the size check each night

The old job `size` is now three jobs, and the whole `ci` workflow also runs each night at 05:23 UTC on `main`.
`CONTRIBUTING.md` and `README.md` say that the size check runs each night.

| Job | Steps | Runs on | Timeout |
|---|---|---|---|
| `tests` | 21 | every event | 130 |
| `tests-compiled` | 6 | every event | 60 |
| `size` | 7 | `schedule`, `workflow_dispatch` | 45 |

**Result in CI:** the manual run 52633914270 on the branch passed in all 14 jobs. In both `size` jobs the budget holds and the canary ends
with `OVER BUDGET`. In pull request 20 `size` is skipped, and the four new test jobs pass.

| Job | Windows | Linux |
|---|---|---|
| `tests` | 39 min | 49 min |
| `tests-compiled` | 29 min | 26 min |
| `size` | 13 min | 10 min |

**After the merge (orchestrator):** make the four test jobs required for `main`, and look at the first run at night.

**Deviations:** none.

Commits: `e1f576a8`, `d599c7b6`.

## Self-Check: PASSED

- The check of task 1 prints `OK {'size': 7, 'tests': 21, 'tests-compiled': 6}`, and fails on the old file.
- An extra check, because the check of the plan does not look at the order: in each job the steps are in the old order.
- `cargo xtask plan-gate --base origin/main --head HEAD` on `d599c7b6`: 0 findings.
- Both commits exist. No Rust code changed, so no tests were run locally.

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
status: checkpoint
---

# Quick task 261229-owo: Split the tests from the size job and run the size check each night

The old job `size` is now three jobs, and the whole `ci` workflow also runs each night at 05:23 UTC on `main`.
`CONTRIBUTING.md` and `README.md` say that the size check runs each night.

| Job | Steps | Runs on | Timeout |
|---|---|---|---|
| `tests` | 21 | every event | 130 |
| `tests-compiled` | 6 | every event | 60 |
| `size` | 7 | `schedule`, `workflow_dispatch` | 45 |

**Open: no CI run has used these jobs yet.** The timeouts are estimates from the old job. Still to do, from the section
"After the executor" of the plan: the push and the manual run, the run of the pull request, the required checks after the
merge, and the first run at night.

**Deviations:** none.

Commits: `e1f576a8`, `d599c7b6`.

## Self-Check (local only)

- The check of task 1 prints `OK {'size': 7, 'tests': 21, 'tests-compiled': 6}`, and fails on the old file.
- An extra check, because the check of the plan does not look at the order: in each job the steps are in the old order.
- `cargo xtask plan-gate --base origin/main --head HEAD` on `d599c7b6`: 0 findings.
- Both commits exist. No Rust code changed, so no tests were run.

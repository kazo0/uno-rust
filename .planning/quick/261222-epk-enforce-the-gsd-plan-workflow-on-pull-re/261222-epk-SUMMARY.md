---
phase: quick-261222-epk
plan: 01
subsystem: tooling
tags: [xtask, ci, contributing, plan-gate]
key-files:
  created:
    - tools/xtask/src/plan_gate.rs
    - .github/workflows/plan-gate.yml
    - .github/pull_request_template.md
    - .github/CODEOWNERS
    - AGENTS.md
  modified:
    - tools/xtask/src/main.rs
    - .github/workflows/ci.yml
    - CONTRIBUTING.md
    - .claude/CLAUDE.md
decisions:
  - The plan link is made at PR level; commit scopes or `Plan:` lines are the fallback
  - Exemption depends on the path only, never on a commit label
  - ci.yml groups runs by PR number, or by run id outside a PR
actuals:
  tasks: 3
  commits: 3
plan_head_before: ba1fefb940e3160ec94482b306a65ba7eab38b3f
plan_head_after: c18be37dabe4583d3096dbc560cfbe689ea7e94c
completed: 2026-12-22
status: complete
---

# Quick task 261222-epk: plan gate for pull requests Summary

`cargo xtask plan-gate` fails a PR that changes code without naming an existing plan, and a
`plan-gate` workflow runs it on every PR.

**Neither workflow change has run on GitHub yet.** `plan-gate.yml` and the `pull_request`
trigger and concurrency block in `ci.yml` were checked locally (YAML structure, and the same
gate command against real history). Their first run on a real PR is unverified.

## Commits

| Task | Commit | What |
|------|--------|------|
| 1 | `2782bcd0` | `plan-gate` command with 20 unit tests, workflow, PR template |
| 2 | `8822d076` | `pull_request` trigger and concurrency in ci.yml, CODEOWNERS |
| 3 | `c18be37d` | CONTRIBUTING.md "Working with plans", AGENTS.md, `gsd_run` line in .claude/CLAUDE.md |

## Verification

RED: with placeholder functions, 18 of the 20 new tests failed on their assertions. The other
two passed because of the placeholder values. GREEN: 20 of 20.

| Check | Result |
|-------|--------|
| `cargo test --locked -p xtask plan_gate` | 20 passed |
| `cargo clippy --locked -p xtask --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate` | exit 0 |
| plan-gate.yml structure check | ok |
| ci.yml and CODEOWNERS check, jobs equal to 68b5e1a3 | ok |
| Task 3 document checks (three commands) | exit 0 each |
| `cargo test --locked -p xtask` | 105 passed |
| `cargo xtask plan-gate --base 68b5e1a3 --head HEAD`, empty description | exit 0: 10 changed files, 6 not exempt, 4 commits, 0 findings |

Real history:

| Range | Description | Want | Got |
|-------|-------------|------|-----|
| 499224cf..83c0a022 | empty | 0 | 0 |
| 7e1c32e4^..7e1c32e4 | empty | 0 | 0 |
| 0840ecd5..991cb118 | empty | 1 | 1 (names bb3e2085 and 991cb118, not 547f075d) |
| 0840ecd5..991cb118 | `Plan: 261220-syz` | 0 | 0 |
| 0840ecd5..991cb118 | `Plan: 99-99` | 1 | 1 |
| 991cb118..c281410a | empty | 1 | 1 |
| no-such-rev..83c0a022 | empty | 3 | 3 |

Cargo.lock, ROADMAP.md, STATE.md and the phase files are unchanged. Nothing was pushed.

## Deviations from Plan

- The RED state was run but not committed: the plan asks for one commit per task.
- Added `--ignore-submodules=none` to the two git diff calls, so a `.gitmodules` setting cannot
  hide a changed submodule from the gate.
- CONTRIBUTING.md says that `/gsd-fast` writes no plan and is not enough for a code PR.
  `.claude/CLAUDE.md` still offers `/gsd-fast` for trivial work, and the plan limits that file to
  a one-line change.

## Behaviour to know

- A malformed `Plan:` value is a finding only when the PR changes code. `Plan: none` on a
  documentation PR passes.
- The shallow-repository error has no test of its own.

## Open for the owner

- CODEOWNERS and the `plan-gate` check only block a merge once the branch rules require code owner
  review and that check.

## Self-Check: PASSED

All created files exist, the three commits are on the branch, and every check in the plan passed
locally. This does not cover a run on GitHub, see above.

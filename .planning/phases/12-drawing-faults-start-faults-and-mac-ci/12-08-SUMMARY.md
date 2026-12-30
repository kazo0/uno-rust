---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 08
status: complete
subsystem: ci
tags: [ci, github-actions, macos, linux-arm64]
requires:
  - phase: 12
    provides: "tools/fetch-skia.ps1 and the library path for macOS and arm64 Linux (plan 12-02)"
provides:
  - "the CI jobs tests and tests-compiled on macos-26 and ubuntu-26.04-arm (not run yet)"
  - "a failing step Tests no longer hides the results of the six checks after it"
affects: [12-09, branch protection]
actuals:
  tokens: 980
  tasks: 2
  commits: 2
  plan_head_before: c32a4369c99925bac58783262be5bfa18ea7e80d
  plan_head_after: 2fefaf529609de676894b3755834a573ded24490
tech-stack:
  added: []
  patterns:
    - "A check after the tests has the condition `!cancelled() && steps.tests.outcome != 'skipped'`"
key-files:
  created: []
  modified:
    - .github/workflows/ci.yml
key-decisions:
  - "No choice was open: the plan names the runners, the limits and the condition"
requirements-completed: []
duration: 1 min (from the first edit to the first summary commit)
completed: 2026-12-29
---

# Phase 12 Plan 08: macOS and arm64 Linux in the test jobs Summary

**The jobs `tests` and `tests-compiled` now list four systems, and the six checks after the step `Tests` also run when a test failed. No CI job has run yet, so nothing here is proven on the two new systems.**

TOOL-07 stays open until CI has run and the owner has decided about the two known tests (plan 12-09).

## Commits

| Commit | What |
| --- | --- |
| `bccf1339` | Task 1: `macos-26` and `ubuntu-26.04-arm` in both jobs, comments on the time limits |
| `2fefaf52` | Task 2: `id: tests` and the condition on six steps |

## What changed

- **Task 1:** two lines in the `os` list of each job. The limits stay at 130 and 60 minutes. Their comments now say that the measured runs were on Windows and Linux x64.
- **Task 2:** the condition is on `Port status check`, `Catalog build`, `Catalog pages and accessibility suites`, `Automation peer patterns and high contrast`, `api-gen drift check` and `XAML compiler drift check`. They still do not run when an earlier step such as Clippy failed, because `Tests` is then skipped.
- **Windows and Linux x64:** the only change is the one of Task 2: after a failed test the six checks run too. The job stays red.

**GNU tools:** I read the shell commands of both jobs. They use `df -h`, `tee`, `set -o pipefail`, `rustup` and `cargo`, which macOS has. `sudo rm -rf` runs on Linux only. The xtask gates that these jobs call start only `cargo` and `git` (`rustc` is started only by the size commands, which are not in these jobs).

## The step `Port status check` on macOS

The plan expects that this step may be red on macOS for the two known tests. **The code says otherwise.** `port-status` looks up only the tests in `tracking/upstream-tests/` that have the disposition "ported". Neither `composition_underline_golden` nor `ellipse_stroke_edge_does_not_bleed_fill` is among the 3497 names there.

So these two failures should not make the step red. If it is red on macOS, look for another cause and do not count it as known. This comes from reading the code and searching the names; the step was not run with a macOS log.

## Verify commands

All four were run after Task 2, in the worktree:

| Command | Output | Exit |
| --- | --- | --- |
| Task 1, lines `- macos-26` | `2` | 0 |
| Task 1, lines `- ubuntu-26.04-arm` | `2` | 0 |
| Task 2, lines with the condition | `6` | 0 |
| Task 2, lines `id: tests`, and no tab in the file | `1` | 0 |

The two commands of Task 1 also gave `2` and `2` before its commit.

One more check, not in the plan: the file was parsed with PyYAML and compared with the version of `c32a4369`. Without the two new systems, the `id` and the six conditions, both are equal. So job names, permissions, pinned actions, time limits and all other jobs (also `size` and `image-diff`) are unchanged. This proves valid YAML, not a workflow that GitHub accepts; `actionlint` is not installed here.

No cargo command was run: the plan's verify commands need none.

## Deviations from Plan

None in the workflow file. The summary corrects the plan's expectation about `Port status check` (above).

## Open points for the first run

- Does GitHub accept the file, and do both runner names exist for this repository? If `ubuntu-26.04-arm` gives trouble, the plan names `ubuntu-24.04-arm`.
- Disk (14 GB) and time (130 and 60 minutes) on both systems. On macOS no step frees disk space.
- `tools/fetch-skia.ps1` on a real Mac, and `dotnet nuget verify` on arm64 Linux.
- Clippy, the gates and the tests were never run on arm64 Linux. If a step before `Tests` fails, `Tests` and the six checks are skipped, and the log has no test messages for plan 12-09.
- Does the ellipse test fail on arm64 Linux? `12-MAC-FINDINGS.md` puts the cause in the native colour order of the macOS build of Skia. The order of the arm64 Linux library was not measured, so only the run can tell.
- The two known tests ran on the Mac with SkiaSharp 4.158.1. CI uses 4.159.0.

## Known Stubs

None.

## Self-Check: PASSED

`ci.yml` and this file exist, both commits are ancestors of HEAD, and `git diff --name-only c32a4369..2fefaf52` lists only `.github/workflows/ci.yml`.

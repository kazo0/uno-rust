---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 09
status: complete
subsystem: verification
tags: [windows, opengl, macos, linux-arm64, owner-checks]
requires:
  - phase: 12
    provides: "the code of plans 12-01 to 12-08 and 12-10"
provides:
  - "12-MAC-TESTS.md: cause, decision and result of the two tests that failed on macOS"
  - "12-OWNER-CHECKS.md: five checks on Windows with result, date, device and commit"
  - "the scenarios driver and driver-again give the page the input, so that a person can click in them"
affects: [12-02, 12.1, 15, 16, branch protection]
actuals:
  tokens: 4625   # changed lines of the whole plan, chars/4
  tasks: 3
  commits: 1     # Task 3 only, from the two hashes below; two earlier commits are in the table
  plan_head_before: fdac4e3aafda985e480ff6b6de9b9fe07daba506
  plan_head_after: cfc1461872e281446bbf268c34cc597e1bbea40e
tech-stack:
  added: []
  patterns: []
key-files:
  created:
    - .planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-MAC-TESTS.md
    - .planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-OWNER-CHECKS.md
  modified:
    - apps/catalog/tests/surface_loss_win32.rs
key-decisions:
  - "The new GL interface function of plan 12-02 stays, because point 3 passed on a real graphics card"
  - "Points 1 and 2 are not done again, because only a test file changed after them"
requirements-completed: []
duration: not measured for the whole plan (it waited for a person)
completed: 2026-12-30
---

# Phase 12 Plan 09: Mac tests and the owner's checks Summary

**All five checks on Windows are ok, on a laptop with an Intel Iris Xe. Drawing with a real graphics card, and drawing after a surface that is lost on purpose, are now on record. A real loss by the driver has not been seen.**

## Commits

| Commit | What |
| --- | --- |
| `961a89f4` | Task 1: 12-MAC-TESTS.md and the list for the owner |
| `fdac4e3a` | Task 2: the test window of `driver` and `driver-again` gives the page the input |
| `cfc14618` | Task 3: the results in 12-OWNER-CHECKS.md |

This file has its own commit.

## Results of the owner's checks

Date 2026-12-30, device "Carbon" (Intel Iris Xe, driver 32.0.101.7088), at the machine itself. The details are in 12-OWNER-CHECKS.md.

| Point | Result | Commit |
| --- | --- | --- |
| 1. Window and mouse (check 1) | ok | `9c3fab9d` |
| 2. Look of the catalog (check 5) | ok | `9c3fab9d` |
| 3. Drawing with the graphics card | ok: `PASS`, 28 of 157,932 pixels differ (0.0177 %, limit 0.07 %) | `9c3fab9d` |
| 4. Software after the graphics card | ok, both scenarios, at the second try | `9c3fab9d` with the change of `fdac4e3a` |
| 5. A real loss | ok, surface not lost | `9c3fab9d` |

- **Who did what:** the owner judged points 1, 2, 4 and 5. Point 3 was run by an agent on the owner's machine and judged by the comparison tool.
- **Points 1 and 2:** the owner reported them as good, without details.
- **Point 3** failed twice before, because the Windows text size was 114 %. At 100 % it passed.
- **Points 1 and 2 are not done again.** `9c3fab9d` has the program of `bc44b1a0`, and `fdac4e3a` changes only a test file.

## What is not proven

**Nobody has seen the graphics driver take the surface away.** At point 5 the page stayed, and the program noticed no loss. Windows logged three
`LiveKernelEvent` reports that fit the key press, but they do not prove that the driver restarted. The way after a loss is proven only with the loss that
the test causes on purpose: point 4 on the real card, and the automatic scenarios without one.

## The two Mac tests

Both are repaired by plan 12-10 and pass on macOS and arm64 Linux. No decision is open. 12-MAC-TESTS.md needed no change in Task 3.

## CI

| Run | Commit | What it shows |
| --- | --- | --- |
| [52755869043](https://github.com/kazo0/uno-rust/actions/runs/52755869043), push to `main` | `1040d1ab`, the merge of [#21](https://github.com/kazo0/uno-rust/pull/21) | green: 16 jobs, among them the four on macOS and arm64 Linux. `size` is skipped on a push |
| [52754697742](https://github.com/kazo0/uno-rust/actions/runs/52754697742), nightly | `11b610e7`, `main` **before** the merge | green, but it says nothing about phase 12: that commit has neither its code nor the four new jobs |

`fdac4e3a` has not been through CI. The orchestrator ran the 8 automatic scenarios of `surface_loss_win32` with it on the other PC, and they pass. They
were not run again for this summary.

## Deviations from Plan

**1. [Rule 1 - Bug] The test window of point 4 threw the input away**

- **Found during:** Task 2. The owner: "page was visible but no clicks worked".
- **Cause:** the window counted the input events and never gave them to the page. The program itself is not at fault.
- **Fix:** in the two scenarios for a person the page now gets the events. The automatic scenarios are as before.
- **File:** `apps/catalog/tests/surface_loss_win32.rs`. The plan expected no code change.
- **Commit:** `fdac4e3a`

**2. Corrections in 12-OWNER-CHECKS.md:** the text size of 100 % for point 3; `fdac4e3a` or later for point 4, and what the `git diff` line prints from
that commit on; the outdated sentence that the theme script had not been run.

No golden, reference, tolerance, policy or size budget changed, and no package was added.

## Follow-ups (none carried out)

From the list in the plan:

| Follow-up | State |
| --- | --- |
| The four jobs on macOS and arm64 Linux become required checks (D-03) | Waits for the owner's answer. On 2026-12-30 they are not in the branch protection of `main` |
| Animated images, one frame at a time | Phase 12.1 |
| A plan for an open decision on the Mac tests | Not needed, none is open |
| Take the GL interface function of 12-02 back out | Not needed, point 3 passed |
| A new window for the software surface | Not needed, the page stayed at points 4 and 5 |
| A repair and new checks for points 1 and 2 | Not needed, both are ok |

New:

- **Question to the owner:** should captures with `--committed-fonts` ignore the Windows text size? Today they do not, and the comparison then fails for
  a reason that has nothing to do with drawing.
- **A real loss by the driver:** phase 15 can look at it. ROADMAP.md has a note "From phase 12" there: the host should ask the driver whether the GL
  context was reset.

## Verify command

The command of Task 3 ends with exit code 0: the list has a date, and no field in the two notes is open.

## Known Stubs

None.

## Self-Check: PASSED

- 12-MAC-TESTS.md, 12-OWNER-CHECKS.md and the three commits exist, and the commits are ancestors of HEAD.
- `git diff --name-only fdac4e3a..cfc14618` lists only 12-OWNER-CHECKS.md.
- The program is the same in `bc44b1a0` and `9c3fab9d`; up to `fdac4e3a` only the test file differs (`git diff --stat`, without `.planning` and `.github`).
- The commits and results of the two CI runs were read from GitHub.

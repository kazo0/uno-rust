---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 05
subsystem: testing
tags: [image-diff, goldens, ci, xtask, CO-140]
requires: []
provides:
  - "`image-diff --all` with a checked policy, start time and candidate file"
affects: [12-06, 12-07, nightly picture comparison]
actuals:
  tokens: 6963
  tasks: 2
  commits: 5
plan_head_before: d9234884531d8bf623e88c5d785edf1f420b852f
plan_head_after: 230346a8c412e76155a8fdd42e0cc0d67ff74107
tech-stack:
  added: []
  patterns:
    - "`run_with` takes the start time and a line sink, so tests read the result lines without an environment variable"
key-files:
  created: []
  modified:
    - tools/xtask/src/image_diff.rs
key-decisions:
  - "A sidecar that is not JSON ends with exit 3. A missing sidecar or a missing provenance key stays a FAIL line with exit 1, because an old test asserts it"
  - "`target/` is decided by canonical path, not by the text in the sidecar"
requirements-completed: []
coverage:
  - id: D1
    description: "`--all` honours `--policy`, names the policy in each result line, and refuses unknown arguments"
    requirement: TOOL-07
    verification:
      - kind: unit
        ref: "image_diff_all_uses_and_names_the_policy, image_diff_all_refuses_unknown_arguments"
        status: pass
    human_judgment: false
  - id: D2
    description: "A missing or broken candidate is one FAIL line and the run goes on; a broken reference ends with exit 3"
    requirement: TOOL-07
    verification:
      - kind: unit
        ref: "image_diff_all_goes_on_after_a_missing_picture, image_diff_all_stops_at_a_broken_reference_or_sidecar"
        status: pass
    human_judgment: false
  - id: D3
    description: "An old candidate under target/ and a candidate that is the reference itself fail"
    requirement: TOOL-07
    verification:
      - kind: unit
        ref: "image_diff_all_fails_on_a_picture_from_before_the_start, image_diff_all_checks_the_age_only_under_target, image_diff_all_says_once_that_the_age_was_not_checked, image_diff_all_refuses_a_start_time_that_is_not_a_number, image_diff_all_fails_when_the_candidate_is_the_reference"
        status: pass
    human_judgment: false
duration: 5min
completed: 2026-12-29
status: complete
---

# Phase 12 Plan 05: Checked `image-diff --all` Summary

**`image-diff --all` compares every reference with the policy it is given, and fails on missing, old and identical candidate files (CO-140).**

TOOL-07 is not complete: plans 02, 08 and 09 also carry it.

## Task Commits

| Task | Commit | What |
|---|---|---|
| 1 | `aa8e92c0` | refactor: the lines of a run go to the caller, so that tests can read them; no behaviour change |
| 1 | `caccf3f7` | failing tests |
| 1 | `9d368c91` | fix: arguments, policy name, missing pictures |
| 2 | `056ee64b` | failing tests, with the start time passed in but not used |
| 2 | `230346a8` | fix: old pictures, the reference as its own candidate |

## How the tests failed first

| Test (`image_diff_all_...`) | Failure before the fix |
|---|---|
| `uses_and_names_the_policy` | no `policy=` in the line |
| `refuses_unknown_arguments` | exit 0 for `--unknown` |
| `goes_on_after_a_missing_picture` | the run ended with an error at the first missing file |
| `stops_at_a_broken_reference_or_sidecar` | the error named the missing candidate, not the broken reference |
| `fails_on_a_picture_from_before_the_start` | exit 0, both pictures PASS |
| `says_once_that_the_age_was_not_checked` | no such line |
| `refuses_a_start_time_that_is_not_a_number` | exit 0 |
| `fails_when_the_candidate_is_the_reference` | exit 0, PASS |

`checks_the_age_only_under_target` passed before the fix. It guards the case of `s01-scene`.

One expected value in `uses_and_names_the_policy` was wrong (`differing=4/4` under the loose policy, where the right count is `0/4`).
It was corrected together with the fix of task 1.

## Verification

| Command | Result |
|---|---|
| `cargo test -p xtask image_diff` after task 1 | `test result: ok. 18 passed; 0 failed` (at least 17 needed) |
| `cargo test -p xtask image_diff` after task 2 | `test result: ok. 23 passed; 0 failed` (at least 20 needed) |
| `cargo clippy -p xtask --all-targets -- -D warnings` | exit 0, no warning |
| `cargo test -p xtask` | `test result: ok. 122 passed; 0 failed` |

Runs of the tool on this machine:

| Run | Result |
|---|---|
| `--all`, no start time | exit 1. First line `UNO_ORACLE_STARTED is not set, the age of the candidates was not checked`, last line `image-diff --all: 84 golden(s), 83 failed` |
| `--all`, start time is now | `s01-scene` is compared: `differing=0/1032192 ... policy=image-diff-policy.toml RESULT=PASS` |
| `--all --unknown` | exit 3, ``unknown argument `--unknown` `` |
| `--all`, `UNO_ORACLE_STARTED=today` | exit 3, ``UNO_ORACLE_STARTED `today` is not a number of milliseconds`` |
| `combined-basic-100` rendered here, start time one hour later | `is an old picture: written at 1798589120015, the run started at 1798592720383 ... RESULT=FAIL` |
| the same file, start time one hour earlier | `differing=1/70236 (0.0014%) ... RESULT=PASS` |

The 83 failures are pictures that were not rendered in this worktree, as the plan expects. No full set of candidates was rendered, so a
run in which all 84 pass was not seen here.

`git status` showed only `image_diff.rs` as changed. No policy, sidecar, reference or `Cargo.lock` changed.

## Deviations from Plan

1. **Sidecar and exit code.** The plan says that a broken sidecar ends with exit 3, and also that the old tests pass unchanged. One of
   them, `image_diff_all_fails_on_missing_provenance`, asserts exit 1 for a missing sidecar and for a missing key. So only a sidecar that
   is not JSON ends with exit 3. The other two print a FAIL line, as before.
2. **Two test helpers.** `all` and `diff_pair` have new signatures. Two helpers in the test module keep the old calls, so that the 14 old
   tests did not change.
3. **Directory mode.** `--compare-dirs` shares the function that compares a pair, so its compared pairs now name the policy too.

## Known Stubs

None.

## Open Points

- `tools/wasm/scenarios/catalog.mjs` (`windowsOracle`) runs `image-diff --all` without a start time, so its age check is off and the
  run says so. The file is outside this plan.
- The CI job `image-diff` has not run with the new checks. It already sets `UNO_ORACLE_STARTED` before the first render step.

## Self-Check: PASSED

Both files exist and the five commits are in the history of the branch.

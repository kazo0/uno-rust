---
phase: quick-261222-fwy
plan: 01
subsystem: ci
tags: [capi, readiness-gate, size-budget, clippy, hello]
status: complete
requires: []
provides:
  - C compiler candidate order per OS, with a unit test
  - Linux-clean apps/hello (live-window code in live.rs, Windows only)
  - Windows size budget of 7119974 bytes (measured plus 5%) and a 512 KiB canary
affects: [ci.yml jobs capi and size]
key-files:
  created:
    - apps/hello/src/live.rs
  modified:
    - tools/xtask/src/capi.rs
    - tools/xtask/src/main.rs
    - tests/c/capi_harness.c
    - tests/c/readiness_gate.c
    - apps/hello/src/main.rs
    - apps/hello/src/scene.rs
    - apps/hello/tests/combined.rs
    - apps/hello/Cargo.toml
    - size-budget.toml
key-decisions:
  - "Windows never tries cc as the C compiler; $CC still wins"
  - "Size budget is the measured size plus 5%, rounded down (owner, 2026-12-22)"
  - "The ICU4X Chinese/Japanese word dictionary stays linked (owner, 2026-12-22)"
requirements: [TOOL-05, ABI-01, ABI-02]
completed: 2026-12-22
actuals:
  tokens: 11937
  tasks: 3
  commits: 6
plan_head_before: e2a1b83f
plan_head_after: 1ab2aca4fbbf3c91e62b14395fbe60ed40e60a82
---

# Quick task 261222-fwy: Fix the capi and size CI jobs Summary

The known causes that kept `capi` and `size` red are fixed and checked on the Windows dev machine.
**Nothing has run on CI yet**, so neither job may be called green. **The Linux entry in
`size-budget.toml` is still to be set from a CI measurement**; until then the ubuntu `size` job is
expected to be red.

## Commits

| Commit | Change |
| --- | --- |
| 610cec68 | `fix`: Windows tries clang and the known LLVM paths, never `cc` |
| fb3c8af0 | `test`: the C harness uses CalendarView as the not-activatable type |
| f409da0a | `test`: the readiness gate's warm-up frame lays out text |
| 8cd4707d | `fix`: hello's live-window code moves to `live.rs`, compiled on Windows only |
| d13c2694 | `chore`: remove the unused `allow_growth_bytes` key |
| 1ab2aca4 | `build`: Windows budget 7119974, canary table 524288 bytes |

## Readiness gate: cache, not leak

Before the gate was changed, its whole measured scenario (steps 2 to 6, with a new control class
each time) was repeated in one process by a temporary loop, with the old warm-up. The loop was
reverted and is in no commit.

| Iterations | Live objects before | Live objects after |
| --- | --- | --- |
| 1 | 10 | 11 |
| 5 | 10 | 11 (11 after each iteration) |
| 20 | 10 | 11 (11 after each iteration) |

The count rises once and then stays constant, so it is a one-time cache: the shared
`DefaultTextForegroundThemeBrush` in the per-thread `SYSTEM_BRUSHES` list, added by 3ccb88a4. Only
the warm-up changed. The equality check is the same.

## Local verification (Windows)

| Check | Result |
| --- | --- |
| `cargo test -p xtask capi::` | exit 0, 1 test |
| `capi-header-check`, `capi-harness`, `capi-readiness-gate` | exit 0, no `FAIL` line |
| Readiness gate with an unusable `cc.exe` first on PATH | exit 0 |
| Workspace clippy, `-D warnings`, Linux target | exit 0; removing the `cfg` brings the errors back |
| Workspace clippy, `-D warnings`, Windows target | exit 0 |
| `cargo test -p hello` | exit 0, 3 tests |
| Window capture against the golden | exit 0, 1 of 70236 pixels differs, within tolerance |
| Window recolor check | exit 0 |
| `cargo xtask size` | exit 0, actual=6780928 max=7119974 delta=-339046 |
| `cargo xtask size --features size-canary` | exit 1 as intended, actual=7305216 delta=+185242 |
| `cargo test -p xtask` / `-p uno-capi` | exit 0, 106 / 64 passed |
| `cargo xtask stub-gate`, `cargo xtask plan-gate` | exit 0 |
| Diff of `.github`, `tests/golden`, `crates`, `Cargo.lock` since efa65ab5 | empty |

6780928 bytes is also what windows-latest measured (CI run 51076380508, before this task). The
breakdown figures in `size-budget.toml` (dictionary, Phase 7 to 9 growth, per-phase history) come
from the plan's measurements and were not repeated here.

## Deviations from Plan

**1. [Rule 1 - Bug] Corrected a sentence in the size budget header.** The plan's wording was
"Entries before that date used the exact measured size". The file's history shows that the Phase 1
and Phase 3 values, including the current Linux 347448, were the measured size plus 65536. The
header now says so. Commit 1ab2aca4.

**2. Extra check asked for by the orchestrator.** The live-object repetition above.

## What this machine cannot show

- windows-latest `capi`: that clang from the runner's LLVM links the static library. The fake `cc`
  run proves only that `cc` is no longer chosen.
- ubuntu-latest `capi`: that the harness and the readiness gate pass there. The gate has not run on
  ubuntu since the harness broke.
- ubuntu-latest `size`: no step after clippy has run since Phase 3, tests and port status included.
  More failures there are likely enough to plan for. Linux tests cannot be linked or run here; only
  the lint was checked.

## Follow-up, after the owner approves a push and CI has run

1. Expect the ubuntu `size` job to be red at `Size budget`, if it gets that far. Its log line
   `size: x86_64-unknown-linux-gnu actual=<n>` is the first measurement.
2. Set the Linux `max_bytes` to `<n> * 105 / 100`, rounded down, with the run id, date and reason in
   the comment and the commit body.
3. Run CI again. Only then do the ubuntu canary and bloat steps run for the first time. Check that
   the 524288-byte canary is still larger than 5% of the Linux size.
4. A failure in an earlier ubuntu step is a new cause and needs its own plan.

## Follow-up after the first CI run

CI run 51114976505 at 81616441 is the first one with these fixes. It replaces the "nothing has run
on CI yet" statement above.

| Job | Result |
| --- | --- |
| `capi`, both runners | pass |
| `size`, windows-latest | pass, including the budget (actual=6780928) and the canary (over by 185242) |
| `size`, ubuntu-latest | clippy and all tests pass (4911), then `Port status check` fails with 8 violations |

Cause: `crates/uno-host-win32/src/lib.rs` is `#![cfg(windows)]`, so its 8 ported tests do not exist
on Linux, and the tracker treated a test that is missing from the log as failed. Commit 116e81b2 fixes
the tracker. Off Windows, a ported test is reported as not run, and not as passing, when every citing
crate that defines it is wholly `#![cfg(windows)]` and the log does not mention it. A failed or
ignored test is still a violation, and the Windows leg still requires all 8.

| Check | Result |
| --- | --- |
| `cargo test -p xtask` | exit 0, 110 passed (4 new) |
| Workspace clippy, `-D warnings`, Windows and Linux targets | exit 0 on both |
| `cargo xtask stub-gate` | exit 0 |
| `port-status --check`, ubuntu log, host forced to non-Windows (temporary build) | exit 0, "8 ported test(s) not run on this host" |
| The same with a FAILED line added for one of the 8 | exit 1, 1 violation |
| `port-status --check`, ubuntu log, Windows host | exit 1, the same 8 violations as before |
| `port-status --check`, windows-latest log, Windows host | exit 0, 8 of 8 passing |

The two logs are the ones CI wrote in that run. There is no complete local log: the local workspace
run was stopped at its 30 minute limit after 1815 passing tests and no failure.

Still open: the tracker fix has not run on CI, the ubuntu steps after `Port status check` have still
never run with the current code, and the Linux entry in `size-budget.toml` is still to be set.

## Known Stubs

None.

## Self-Check: PASSED

All local checks above hold, and the six commits and `apps/hello/src/live.rs` exist. CI is not part
of this self-check.

## Linux size limit

Set from a local measurement, not from CI: 7258688 bytes under WSL (Ubuntu 26.04, rustc 1.100.1),
limit 7621622 (plus 5%). The remaining steps of the ubuntu `size` job were run the same way before
pushing: catalog build, api-gen, xaml-check, `size-report --check`, `size`, the canary (exit 1,
164586 bytes over) and cargo-bloat all gave the expected result, and `port-status --check` passes on
Linux with the test log of CI run 51114976505. The first CI measurement still has to be compared
with this number.

---
phase: 10-webassembly-host
plan: 13
status: checkpoint
subsystem: wasm-ci
tags: [wasm, ci, github-actions, gap-closure, upstream-measurement]
requires:
  - phase: 10-webassembly-host
    provides: "10-12: the owner-approved Linux browser reference set"
provides:
  - "Both pinned upstream apps publish and measure on linux-x64, shown in a short loop; the full ci.yml chain is still running"
  - "publish-baseline.ps1 exits 1 whenever an app did not publish, with an offline control"
affects: []
tech-stack:
  added: ["wasm-tools-net10 workload at set 11.0.100, wasm-upstream job only"]
  patterns: ["a temporary push-triggered workflow that runs copied ci.yml steps, for jobs at the end of a long chain"]
key-files:
  created: []
  modified:
    - .github/workflows/ci.yml
    - tools/wasm/publish-baseline.ps1
    - tools/wasm/scenarios/measure.mjs
key-decisions:
  - "The upstream apps are measured under an emulated dark colour scheme on every platform; the content markers are unchanged"
requirements-completed: []
actuals:
  tokens: 2650   # chars/4 over the diff since the base, before the docs commit
  tasks: 0       # Task 1 is open until the main run; Task 2 not started
  commits: 9     # measured before the docs commit
plan_head_before: 32d505d297af505556a06eb24dc89e0ec0d02ab6
plan_head_after: 1ec4049b5b9c1a99e189d27b0148a3218b59cc70
---

# Phase 10 Plan 13: Green wasm chain Summary (checkpoint)

**The upstream publish and measurement now pass on Linux in a short loop. The full branch run has been dispatched and has not finished. Task 1 stays open until a run on `main` is green, and Task 2 has not started.**

## Runs

| Run | Head | What | Result |
|---|---|---|---|
| [51216739001](https://github.com/kazo0/uno-rust/actions/runs/51216739001) | 32d505d2 | ci.yml on [PR 2](https://github.com/kazo0/uno-rust/pull/2), before this plan | wasm-upstream failed, the other nine jobs passed |
| [51233433667](https://github.com/kazo0/uno-rust/actions/runs/51233433667) | 75361bbc | short loop 1 | `ilstrip` and both artifact jobs passed; `upstream` failed on the Chefs content marker |
| [51237279143](https://github.com/kazo0/uno-rust/actions/runs/51237279143) | cdc516b2 | short loop 2 | success |
| [51240802435](https://github.com/kazo0/uno-rust/actions/runs/51240802435), [51240805722](https://github.com/kazo0/uno-rust/actions/runs/51240805722) | 7fde153e | full ci.yml and wasm-dotnet | cancelled by me after a few minutes, for 1ec4049b |
| [51240943727](https://github.com/kazo0/uno-rust/actions/runs/51240943727) | 1ec4049b | **full ci.yml on the branch** | in progress when this was written |
| [51240947486](https://github.com/kazo0/uno-rust/actions/runs/51240947486) | 1ec4049b | **wasm-dotnet on the branch** | success: production and s02 |

`gc/phase10-ci` was only fast-forwarded, from a21a6649 to 1ec4049b. Nothing else was pushed.

PR 2 was merged into `main` (75ba652f) while this plan ran. Its `main` run, [51239080387](https://github.com/kazo0/uno-rust/actions/runs/51239080387), does not have these fixes, so I expect its wasm-upstream job to fail the same way as in 51216739001. The branch merges cleanly with 75ba652f.

## Review path step 3 (10-12): passed

Run 51216739001 is the first separate run with the Linux set. From its `wasm-browser-evidence` artifact:

- `pairs.raster.browser_reference_all_pass`: 65/65. `pairs.webgl.browser_reference_all_pass`: 195/195.
- `pairs.webgl.windows_bounded_all_pass`: 195/195, where 10-11 had 162/195.
- 558 pairs assertions, none failed. All ten `ci.*` checks passed, including Firefox, WebKit and `ci.missing_engine_rejected`.
- The engine reports are in `reports/engines/`, not in `reports/` as the plan says.

## Causes found

| # | Cause | Evidence | Fix |
|---|---|---|---|
| 1 | The job installed only `wasm-tools`; the apps target net10.0-browserwasm | NETSDK1147 naming `wasm-tools-net10`, in both publish logs of 51216739001 | 57abcc81 |
| 2 | `$_.Message` on an ErrorRecord throws under StrictMode, so no failure was counted and the script printed `PUBLISH_BASELINE_OK` with exit 0 | `publish.log` of 51216739001; reproduced offline by the new control before the fix | 6c6e9aae |
| 3 | wasm-measure uploaded `report.json` and two PNGs, which the wasm-upstream allow-list refuses | the real artifact's entry list, run through the unchanged regex | ffa04282 |
| 4 | Both apps follow `prefers-color-scheme`, and the harness never set it. The markers describe the dark theme | Loop 1's capture is the complete Chefs welcome page in its light theme. The runner's Chrome defaults to `dark = false`; the 10-06 machine is set to dark mode | 3751d973, 1ec4049b |

- **Caller of the script:** `upstream.script_ran` only checks that the script ended, and blocked apps come from the per-app records. That is why the job still failed correctly under cause 2, and why exit 1 needs no change there.
- **Pins elsewhere:** only the wasm-measure and wasm-upstream jobs differ from the base in ci.yml, and wasm-dotnet.yml is unchanged. The WebAssembly Sdk and AOT packs for net10 are 10.0.15 on the runner, the version in the 10-06 deviation.
- **Cause 4 is a change to how both apps are measured.** The 10-06 numbers were taken in dark mode only because that machine uses it. No marker or minimum changed.

## Commits

| Commit | Purpose |
|---|---|
| 6c6e9aae | fix: publish-baseline.ps1 never reports a failed publish as OK, with two offline controls in `measure --case provenance` |
| 57abcc81 | ci: `wasm-tools-net10` at set 11.0.100 |
| ffa04282 | fix: `wasm-measure-catalog` holds only `catalog.json` and `raw/`; new `wasm-measure-diagnostics` |
| 347fc5da | feat: informational linux-x64 IL-strip probe step |
| 75361bbc, cdc516b2, 7fde153e | temporary probe workflow: added, narrowed, removed |
| 3751d973 | fix: fixed dark colour scheme for the upstream runs |
| 1ec4049b | fix: the scheme is logged on the content marker's line |

## Short-loop results

**IL strip.** The `ilstrip` job of 51233433667, with the step text from ci.yml:

    ILSTRIP_LINUX not-reproduced

- The log shows `AOT'ing 151 assemblies`, then `IL stripping assemblies`, and the publish succeeds without the override.
- The output is consistent with a strip that took effect. 110 of 151 assemblies differ by hash from an override build, against 58 between two override builds. The whole publish is 337,975,120 bytes, against 338,762,691 and 338,765,904 with the override.
- This is one Chefs publish in the short loop. Gallery was not probed. The acceptance criterion needs the line from the full run's wasm-upstream log.

**Artifact round trip.** The two-path upload, followed by the unchanged fetch step, extracted exactly `catalog.json` and `raw/*.json`.

**Upstream.** Run 51237279143: `MEASURE_OK assertions=25`, then the report step `MEASURE_OK assertions=4`, with `results.json` byte-identical to `baseline/results.json`. The markers measured 13,784/5,000 and 414,222/100,000 for Chefs, and 687,437/100,000 and 3,998/1,500 for Gallery. I looked at the first capture of each app; both show the expected page.

| Series (5 cold runs, Chrome 159.0.8154.58) | Gzip bytes, median | First content, median (range) |
|---|---|---|
| Chefs | 26,215,287 | 3,560 ms (3,466..7,439) |
| Gallery | 34,489,153 | 3,582 ms (3,503..7,927) |

These are loop numbers and make no claim. Task 2 records the ones from the `main` run. The loop's report used the catalog series of run 51216739001, not one from its own run.

**Publish time.** 565 to 585 s per app against the 1,200 s limit (Windows: 414 and 439 s). The probe step adds about 10 minutes to every ci.yml run.

## Local gate at 1ec4049b

| Check | Result |
|---|---|
| `catalog --case artifacts` / `--case reports` | 30 / 7 assertions |
| `measure --case provenance` | 13 assertions, 11 before this plan |
| `grep -c` in ci.yml: `ILSTRIP_LINUX`, `wasm-measure-diagnostics-`, the catalog.json path, the allow-list regex | 1, 1, 1, 1 |
| Policies, tests/golden and tests/golden-browser since f35fe550 | unchanged |
| tests/ and baseline/ since the base | unchanged |

## Deviations from Plan

1. **[Owner rule] No push to `main`.** The orchestrator opens a follow-up PR and the owner merges it.
2. **[Rule 3] `wasm-tools-net10`** in the wasm-upstream job, as the coordinator directed.
3. **[Rule 1] publish-baseline.ps1 and measure.mjs** are outside the plan's file list. Causes 2 and 4 are there.
4. **[Rule 1] The second `publish-summary.json` write is gone.** It replaced the complete per-app summary, with an empty list when both apps failed.

## Pending

- The result of ci.yml run 51240943727, and whatever it shows.
- The follow-up PR, its merge, and a green ci.yml and wasm-dotnet run on `main` (the plan's Task 1 `<verify>`).
- Task 2: the evidence record, the Linux section in the 10-06 deviation, the Chrome versions line and the gap table.

## Not proven

- The full chain in one run: wasm-measure's real artifact going into wasm-upstream, and the probe running after the measurement in the same job.
- The last commit, 1ec4049b, on Linux. Loop 2 ran the same query a few lines later in the function.
- The upstream measurement on Windows since the dark scheme was fixed. Chrome already reports dark there, so I expect no change, but it was not run.
- Why the strip fails on Windows and not on Linux.
- `dark_scheme=true` in a log. The full run is the first that can print it.
- The two new publisher controls in CI. No ci.yml job runs `measure --case provenance`; they ran on Linux only in the two loop runs.

The CI report header reads "Revision null", because the job never sets `UNO_MEASURE_REVISION`. That is older than this plan and is not fixed here.

## Known Stubs

None.

## Self-Check (checkpoint): PASSED

This covers the work so far, not the whole plan.

- The nine code commits are ancestors of HEAD, and `origin/gc/phase10-ci` is 1ec4049b, the head of both full runs.
- No `upstream-probe.yml` is tracked.
- `cargo xtask plan-gate --base origin/main --head HEAD` with `Plan: 10-13` reports 0 findings.

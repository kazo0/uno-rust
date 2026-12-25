---
phase: 10-webassembly-host
plan: 13
status: complete
subsystem: wasm-ci
tags: [wasm, ci, github-actions, gap-closure, upstream-measurement]
requires:
  - phase: 10-webassembly-host
    provides: "10-12: the owner-approved Linux browser reference set"
provides:
  - "One main revision (22b24bdb) with every ci.yml job and both wasm-dotnet jobs green"
  - "SC4 numbers recorded in CI beside the Phase 1 baseline, for the catalog and both pinned upstream apps"
  - "The linux-x64 IL-strip observation for Chefs"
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
    - tracking/deviations/10-06-upstream-wasm-il-strip.md
key-decisions:
  - "The upstream apps are measured under an emulated dark colour scheme on every platform; the content markers are unchanged"
requirements-completed: [APP-06, TOOL-03]
actuals:
  tokens: 3273   # chars/4 over the diff since the base, summary excluded
  tasks: 2
  commits: 12    # measured before the closing docs commit; two are docs commits of this summary
plan_head_before: 32d505d297af505556a06eb24dc89e0ec0d02ab6
plan_head_after: 0097133c085eb03315c90527835156a2e2054e9c
completed: 2026-12-23
---

# Phase 10 Plan 13: Green wasm chain Summary

**One `main` revision, 22b24bdb, has all ten ci.yml jobs and both wasm-dotnet jobs green. That run holds the browser-engine evidence for SC3 and the measurements for SC4. On linux-x64, Chefs publishes without the IL-strip override.**

## Runs

| Run | Head | What | Result |
|---|---|---|---|
| [51216739001](https://github.com/kazo0/uno-rust/actions/runs/51216739001) | 32d505d2 | ci.yml on [PR 2](https://github.com/kazo0/uno-rust/pull/2), before this plan | wasm-upstream failed, the other nine jobs passed |
| [51233433667](https://github.com/kazo0/uno-rust/actions/runs/51233433667) | 75361bbc | short loop 1 | `ilstrip` and both artifact jobs passed; `upstream` failed on the Chefs content marker |
| [51237279143](https://github.com/kazo0/uno-rust/actions/runs/51237279143) | cdc516b2 | short loop 2 | success |
| [51240802435](https://github.com/kazo0/uno-rust/actions/runs/51240802435), [51240805722](https://github.com/kazo0/uno-rust/actions/runs/51240805722) | 7fde153e | full ci.yml and wasm-dotnet | cancelled by me after a few minutes, for 1ec4049b |
| [51239080387](https://github.com/kazo0/uno-rust/actions/runs/51239080387) | 75ba652f | ci.yml on `main` after PR 2, without these fixes | wasm-upstream failed (`upstream.chefs.measured`, exit 1), the other nine jobs passed |
| [51240943727](https://github.com/kazo0/uno-rust/actions/runs/51240943727) | 1ec4049b | full ci.yml on the branch, finished 05:47Z, before the merge | success, 10 jobs |
| [51240947486](https://github.com/kazo0/uno-rust/actions/runs/51240947486) | 1ec4049b | wasm-dotnet on the branch | success: production and s02 |
| [51347495688](https://github.com/kazo0/uno-rust/actions/runs/51347495688) | 22b24bdb | **ci.yml on `main`, the evidence run** (push, attempt 1) | success, 10 jobs |
| [51347495682](https://github.com/kazo0/uno-rust/actions/runs/51347495682) | 22b24bdb | **wasm-dotnet on `main`** (push, attempt 1) | success: production and s02 |

`gc/phase10-ci` was only fast-forwarded, from a21a6649 to 1ec4049b. This plan pushed nothing else.

**How it reached `main`.** `main` is protected, so [PR 3](https://github.com/kazo0/uno-rust/pull/3) took the place of the plan's single push. It carried b2be5656, and the owner merged it on 2026-12-23T13:46:09Z.

- `origin/main` before: 75ba652f754fdcd116e48307ba520385cd30f8bf
- `origin/main` after: 22b24bdb59c13335719c937b14f3f818355dd723, with the same tree as b2be5656

[PR 2](https://github.com/kazo0/uno-rust/pull/2), which holds the earlier plans' work, was merged while this plan ran.

## Acceptance criteria

Task 1, checked against the `main` runs:

| Criterion | Result |
|---|---|
| `<verify>` exits 0; run IDs and SHA recorded | PASS: `true` and `success,success` for 22b24bdb |
| Engine reports, `ci.missing_engine_rejected`, both `browser_reference_all_pass` | PASS: chromium, firefox and webkit reports present; `REPORT_ENGINE_MISSING webkit`; raster 65/65 and WebGL 195/195. The reports are in `reports/engines/`, where 10-11 moved them, not in `reports/` |
| Exactly one `main` push, with SHAs and the prior green branch run | PASS as amended by the owner's rule: one PR merge, SHAs above, branch run 51240943727 |
| Exactly one `ILSTRIP_LINUX` line in the wasm-upstream log | PASS: `ILSTRIP_LINUX not-reproduced` |
| `ILSTRIP_LINUX` in ci.yml at least once | PASS: 1 |
| Diagnostics artifact, allow-list regex and catalog.json path, once each | PASS: 1, 1, 1 |
| The catalog fetch step succeeds without a refused entry | PASS: step `success`. The only `unsafe entry` text in the log is GitHub's echo of the script itself |
| Policies, tests/golden and tests/golden-browser unchanged since f35fe550 | PASS: exit 0 |

Task 2:

| Criterion | Result |
|---|---|
| One `Linux (CI run ...)` heading in the deviation | PASS: 1 |
| Deviation is append-only since f35fe550 | PASS: 0 removed lines |
| CI `results.json` equals `baseline/results.json` | PASS: `cmp` exit 0, both SHA-256 `75b397c2a4d87d40e713d78648f05c90fef6b5de80c2c81924d75dfcb56951e1` |
| Chrome versions line | PASS: below |
| Gap table with a run ID per `missing` item | PASS: below |
| `<verify>` | PASS: exactly one run directory under target/wasm/ci-evidence |

## Measurements from the main run (51347495688)

No performance claim is made. Median, with the range in brackets. Chrome 159.0.8154.58, gzip level 9, no-store.

| Series | n | Raw bytes | Gzip bytes | First content | Instantiate |
|---|---:|---:|---:|---|---|
| Catalog raster, cold | 5 | 65,429,478 | 27,240,835 | 1,976 ms (1,790..3,830) | 128 ms (113..1,929), streaming |
| Catalog WebGL, cold | 5 | 65,429,478 | 27,240,835 | 2,218 ms (2,213..3,981) | 120 ms (113..1,998), streaming |
| Catalog raster, isolated | 5 | same | same | n/a | 5.9 ms (5.1..6.8), precompiled |
| Catalog WebGL, isolated | 5 | same | same | n/a | 6.0 ms (4.9..7.3), precompiled |
| Catalog raster, warm | 1 | same | same | 601 ms | 105 ms |
| Catalog WebGL, warm | 1 | same | same | 860 ms | 119 ms |
| Chefs, cold | 5 | 80,811,262 (max 89,820,590) | 26,215,146 (max 32,635,291) | 3,814 ms (3,718..8,748) | 268 ms (264..277) |
| Gallery, cold | 5 | 111,281,603 | 34,488,924 | 3,727 ms (3,657..8,016) | 202 ms (189..236) |

Note (10-REVIEW WR-T4, fixed in quick 261224-q86): run 1 of each cold series also includes the test server's own gzip compression, so the upper end of the first-content ranges, and of the catalog's streaming instantiate ranges, is not app time.

- **Do not compare the catalog rows with the upstream rows.** The two jobs ran on different CPUs: AMD EPYC 9V45 for the catalog, 9V74 for Chefs and Gallery.
- **Overrides:** both upstream rows carry `["-p:WasmStripILAfterAOT=false"]`. The catalog rows have none. No cell is blocked.
- **Marker lines:** all ten show `dark_scheme=true`.
- **Same data in both jobs:** the catalog raw files in wasm-upstream are byte-identical to those wasm-measure uploaded.
- **Publish time:** Chefs 570 s, Gallery 569 s, probe 547 s, against the 1,200 s limit.

Phase 1 rows as the same report prints them (Windows Desktop publish size): chefs-default 560,760,543 B, chefs-aggressive 268,229,921 B, gallery-untrimmed 646,330,183 B. gallery-default was not completed and gallery-aggressive was not attempted.

Chrome versions: Linux reference set generated with Chrome/159.0.8154.58; final run's Chromium Chrome/159.0.8154.58. They do not differ.

The three measurement artifacts expire on 2026-12-30. The numbers above and the deviation file are the lasting record.

## Gap table (10-VERIFICATION)

| Gap | `missing` item | Run | Evidence |
|---|---|---|---|
| SC3 / TOOL-03 | Make ci.yml valid: no job-level runner context | [50963944999](https://github.com/kazo0/uno-rust/actions/runs/50963944999) (first `main` run with jobs), 51347495688 | Fixed in 10-09 (09794d1a). All ten jobs were created and passed |
| SC3 / TOOL-03 | The same item: lint with actionlint before pushing | none | **Not done.** 10-09 did not run actionlint, and neither did this plan. GitHub accepting and running the workflow is the evidence instead |
| SC3 / TOOL-03 | Green wasm-browser on `main` with three engine reports, same-run transfer, XOR and missing-engine controls, and references reproduced on Ubuntu Chrome | 51347495688 | Chromium 159.0.8154.58, Firefox 162.0.1 and WebKit 27.2, all bound to 22b24bdb and Windows run 51347495688-1. Four XOR copies exit 1, the transfer controls reject, the missing engine is rejected. 558 pairs assertions, 0 failed, against the reviewed Linux set. `image-diff --all` on Windows: 84 goldens, 0 failed |
| SC4 | Fix the Pins control so 11.0.1 is rejected without the pack installed | 51347495682 | Fixed in 10-09. `PINS_EVIDENCE_OK assertions=5`; 11.0.1 is rejected for `PACK_VERSION_MISMATCH` only |
| SC4 | Green wasm-dotnet production and s02 at the phase revision | 51347495682 | `CHECK_DOTNET_OK case=All` and `SPIKE_OK`, both at 22b24bdb |
| SC4 | Green wasm-measure and wasm-upstream with retained artifacts | 51347495688 | `wasm-measure-catalog`, `wasm-measure-diagnostics` and `wasm-upstream-evidence`, each `-51347495688-1` |
| SC4 | Linux IL-strip behaviour | 51347495688 | Not reproduced for Chefs; Gallery not tried. See the 10-06 deviation |

Note on the green wasm-browser row (10-REVIEW WR-T8, fixed in quick 261224-q86): hide and return is not covered on Firefox and WebKit. The page never became hidden there, so the `tab.same_page` pass in each backend tested nothing.

## Requirements

- **APP-06: covered.** The surface and pump scenarios (WebGL, software fallback, requestAnimationFrame) pass on Ubuntu in the evidence run. The .NET link leg passes at the same revision. The CI measurement leg, which blocked it in 10-VERIFICATION, is now green.
- **TOOL-03: covered.** The Desktop catalog matches its goldens, and the same revision's catalog runs in three browser engines. As in 10-05 and 10-12, "within tolerance" means the owner-approved references per runner plus a bounded comparison with the same-run Windows capture. It is not a pixel match with Desktop.
- The three human-only checks in 10-VERIFICATION (physical-GPU WebGL, real IME and clipboard, F3 resize) are still open. The plan excludes them.

## Review path step 3 (10-12): passed

Run 51216739001 was the first separate run with the Linux set, and the evidence run gives the same results. From the first run's `wasm-browser-evidence` artifact:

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
| dd4ccbf5, b2be5656 | docs: this summary at the checkpoint |
| 0097133c | docs: Linux section in the 10-06 deviation (not pushed) |

## Short-loop results

**IL strip.** The `ilstrip` job of 51233433667, with the step text from ci.yml:

    ILSTRIP_LINUX not-reproduced

- The log shows `AOT'ing 151 assemblies`, then `IL stripping assemblies`, and the publish succeeds without the override.
- The output is consistent with a strip that took effect. 110 of 151 assemblies differ by hash from an override build, against 58 between two override builds. The whole publish is 337,975,120 bytes, against 338,762,691 and 338,765,904 with the override.
- The branch run and the `main` run print the same line, so there are three Chefs publishes in all. Gallery was not probed.

**Artifact round trip.** The two-path upload, followed by the unchanged fetch step, extracted exactly `catalog.json` and `raw/*.json`.

**Upstream.** Run 51237279143: `MEASURE_OK assertions=25`, then the report step `MEASURE_OK assertions=4`, with `results.json` byte-identical to `baseline/results.json`. The markers measured 13,784/5,000 and 414,222/100,000 for Chefs, and 687,437/100,000 and 3,998/1,500 for Gallery. I looked at the first capture of each app; both show the expected page.

| Series (5 cold runs, Chrome 159.0.8154.58) | Gzip bytes, median | First content, median (range) |
|---|---|---|
| Chefs | 26,215,287 | 3,560 ms (3,466..7,439) |
| Gallery | 34,489,153 | 3,582 ms (3,503..7,927) |

Note (10-REVIEW WR-T4, fixed in quick 261224-q86): run 1 of each cold series also includes the test server's own gzip compression, so the upper end of the first-content ranges is not app time.

These are loop numbers, kept only to document the loop. The loop's report used the catalog series of run 51216739001, not one from its own run.

**Publish time.** 565 to 585 s per app in the loop (Windows: 414 and 439 s). The probe step adds about 10 minutes to every ci.yml run.

## Local gate at 1ec4049b

| Check | Result |
|---|---|
| `catalog --case artifacts` / `--case reports` | 30 / 7 assertions |
| `measure --case provenance` | 13 assertions, 11 before this plan |
| `grep -c` in ci.yml: `ILSTRIP_LINUX`, `wasm-measure-diagnostics-`, the catalog.json path, the allow-list regex | 1, 1, 1, 1 |
| Policies, tests/golden and tests/golden-browser since f35fe550 | unchanged |
| tests/ and baseline/ since the base | unchanged |

## Deviations from Plan

1. **[Owner rule] No push to `main`.** PR 3 and the owner's merge replaced it.
2. **[Rule 3] `wasm-tools-net10`** in the wasm-upstream job, as the coordinator directed.
3. **[Rule 1] publish-baseline.ps1 and measure.mjs** are outside the plan's file list. Causes 2 and 4 are there.
4. **[Rule 1] The second `publish-summary.json` write is gone.** It replaced the complete per-app summary, with an empty list when both apps failed.
5. **[Rule 4 question, settled without the owner] The dark colour scheme.** It changes a measurement condition, not a control. The owner should know that both upstream apps are now always measured in dark mode.

## Still open

- **Windows upstream measurement:** not re-run since the dark scheme was fixed. Chrome already reports dark on that machine, so I expect no change.
- **Publisher controls:** no ci.yml job runs `measure --case provenance`. Those controls ran on Linux only in the two loop runs.
- **IL strip:** the probe covers Chefs only, and nobody has looked into why the strip fails on Windows and not on Linux.
- **"Upper bound" label:** not confirmed for Chefs on Linux. Its raw `.wasm` files are 8,207 bytes smaller with the override, and the transfer size without it was not measured.
- **Report header:** it reads "Revision null", because the job never sets `UNO_MEASURE_REVISION`. That is older than this plan. The catalog rows themselves carry 22b24bdb.
- **actionlint:** never run on ci.yml.

## Known Stubs

None.

## Self-Check: PASSED

This covers the whole plan, run on 2026-12-23.

- Task 1 `<verify>` exits 0 for 22b24bdb, and Task 2 `<verify>` exits 0.
- Every acceptance criterion above passes, two of them with the difference noted in the table (the engine report path, and a PR merge in place of a push).
- All commits listed above are ancestors of HEAD, and no `upstream-probe.yml` is tracked.
- `cargo xtask plan-gate --base origin/main --head HEAD` with `Plan: 10-13` reports 0 findings.
- STATE.md, ROADMAP.md and REQUIREMENTS.md are unchanged by this plan.

---
phase: 10-webassembly-host
plan: 06
status: blocked-upstream
subsystem: wasm-measurement
tags: [wasm, measurement, browser, transfer, instantiation, ttff, ci, baseline, upstream]
requires:
  - phase: 10-webassembly-host
    provides: 10-05 verified Release package and CI browser matrix (wasm-release-package artifact, Pins link evidence)
provides:
  - tools/wasm/scenarios/measure.mjs (samples, catalog, provenance, upstream, completeness, report; the run validator and the report generator)
  - tools/wasm/publish-baseline.ps1 (pinned upstream net10.0-browserwasm publisher)
  - ci.yml wasm-measure and wasm-upstream jobs (read-only, bounded, no secrets)
  - recorded catalog measurements: transfer, instantiate, TTFF, idle CPU per backend
affects: [10-07, phase-10-verification, SC4]
tech-stack:
  added: []
  patterns: [one run validator over offline fixtures and real collected data, Resource Timing as the transfer evidence, precompiled-then-instantiate isolated measurement through a document-start harness hook, byte-identical Phase 1 copies beside the report]
key-files:
  created:
    - tools/wasm/scenarios/measure.mjs
    - tools/wasm/publish-baseline.ps1
  modified:
    - tools/wasm/test.mjs
    - .github/workflows/ci.yml
key-decisions:
  - "Transfer bytes are taken from Resource Timing (the browser's own accounting); the server's per-request gzip records back the retry and compression facts only."
  - "First meaningful frame: first presented frame whose pixel-buffer sample shows real content (16+ colors AND dark text pixels), so the shell's chrome-only loading frames never count; the following rAF is the presentation proxy."
  - "Isolated instantiation precompiles the same served bytes and times only WebAssembly.instantiate with the real imports through a harness hook installed before page code; compile is never subtracted from streaming time."
  - "The report's revision anchor is UNO_MEASURE_REVISION (CI, the measured commit) or the records' own consistent revision, so docs commits after a measurement do not invalidate rows; a substituted revision inside a series is still rejected."
  - "Both pinned upstream publications are recorded as BLOCKED pending owner disposition; no sample is invented and no toolchain override was applied (unauthorized)."
requirements-completed: []
completed: 2026-12-21
actuals:
  tokens: 60000
  tasks: 3
  commits: 6
plan_head_before: 26f8a187501ac57ebbe6c8e628f60876b6c825d1
plan_head_after: a739a3582d950fed4066be2f423bc7c8b5276787
---

# Phase 10 Plan 06: Release transfer, instantiation and first-frame measurement beside the Phase 1 baseline Summary

**The measurement scenario, the pinned upstream publisher and the CI measurement jobs exist and run. The catalog's release transfer, instantiation and time to first meaningful frame are recorded for real release content on both backends — with no performance claim published (SC4). Both pinned upstream publications are blocked at an intrinsic point of their own pinned wasm toolchain, recorded with logs; owner disposition is pending.**

- Catalog (revision `a7afdbea`, build `cc82779f`, Windows 11, Chrome 159 headless, loopback, gzip-9): 65,429,618 B raw → **27,238,476 B** transferred; cold TTFF raster **2,161 ms** median, WebGL2 **2,198 ms**; warm 762 / 582 ms; isolated instantiate-only **2–4 ms** (streaming instantiate incl. compile, overlapped with fetch: 80–95 ms median).
- Idle after one interaction (F2): **2.0–2.5 presented frames/s**, script CPU 186–376 ms per 4 s window — the 10-05 "very slow" behaviour did not reproduce as idle-state CPU in this quiet-window measurement.
- CI: `wasm-measure` and `wasm-upstream` jobs are written, bounded, read-only and no-secret; the workflow has not run (no push, none authorized).

This plan is `autonomous: true`. All tasks executed; the upstream cells and the final report are blocked per the plan's own designed failure path ("Record blocked cells with logs and return failure after both attempts pending owner disposition").

## Revision and commits

Base `26f8a187` (merged main), branch `worktree-agent-d6e60ff0fa495eec`. 6 commits; `git rev-list --count 26f8a187..a739a358` = 6.

| Commit | Task | Message |
|---|---|---|
| `6161a740` | 10-06-1 RED | test(10-06): add the measurement validator and its offline sample controls |
| `aa51cde6` | 10-06-1 GREEN | feat(10-06): measure cold, warm and isolated catalog profiles in the browser |
| `a4c24a18` | 10-06-2 RED | test(10-06): add the publish-record validator, provenance controls and the pinned upstream publisher |
| `8162ce5b` | 10-06-2 GREEN | feat(10-06): publish and measure both pinned upstream browser apps |
| `a7afdbea` | 10-06-3 | feat(10-06): keep the measurements next to the Phase 1 evidence in CI |
| `a739a358` | 10-06-3 fix | fix(10-06): surface blocked upstream cells with their reason in the report |

## Verification (final chain, Windows 11, Git Bash; PATH + `UNO_SKIA_LIB` as in 10-01/10-05)

| Row | Command | Exit | Elapsed | Result |
|---|---|---:|---:|---|
| 10-06-1 a | `node tools/wasm/test.mjs measure --case samples --timeout-ms 30000` | **0** | ~3 ms | `MEASURE_OK assertions=13` |
| 10-06-1 b | `node tools/wasm/test.mjs measure --case catalog --timeout-ms 900000` | **0** | 221,638 ms | `MEASURE_OK assertions=31` (Release reused, same-build digest) |
| 10-06-2 a | `node tools/wasm/test.mjs measure --case provenance --timeout-ms 30000` | **0** | ~4 ms | `MEASURE_OK assertions=8` |
| 10-06-2 b | `node tools/wasm/test.mjs measure --case upstream --timeout-ms 3600000` | **1** | ~8 min | both cells **blocked** with logs (designed; see below) |
| 10-06-3 a | `node tools/wasm/test.mjs measure --case completeness --timeout-ms 30000` | **0** | ~140 ms | `MEASURE_OK assertions=11` |
| 10-06-3 b | `node tools/wasm/test.mjs measure --case report --timeout-ms 60000` | **1** | <1 s | `REPORT_SERIES_BLOCKED upstream:chefs:-:cold exit 1` (designed; the blocked reason surfaces) |
| postcondition | 10-VALIDATION Windows oracle sequence, 5 steps | **0** | ~28 min | steps 1–5 `*_OK`; **`cargo xtask image-diff --all` exit 0 — Desktop goldens byte-identical** |
| syntax | `bash -n` on all three verify rows; `yaml.safe_load` on ci.yml | 0 | — | all pass |

RED evidence: `target/wasm/evidence/measure/red-samples.log`, `red-catalog.log` (scenario module missing), `red-upstream.log` (`unknown measure case upstream`), plus the committed un-dispatched cases. All final raw runs, controls and logs are in `target/wasm/evidence/measure/` (`raw/*.json` — 22 catalog records + blocked markers; `catalog.json` — per-series medians/ranges with units; first-content captures per backend).

## Measured numbers against the Phase 1 baseline (no claim published)

Environment: Windows 11, Chrome 159.0.8154.108 headless=new, loopback HTTP, gzip level 9 per asset, `Cache-Control: no-store`, 1100×800 @ DPR 1, Release build `cc82779f` (wasm 19,901,472 B), source digest-verified same-build.

| Series | Samples | Transfer (wire) | First meaningful frame (median, min..max) | Instantiate |
|---|---:|---:|---|---|
| catalog raster cold | 5 | 27,238,476 B (65,429,618 B raw) | **2,161 ms** (2,038..4,171) | streaming 95 ms; isolated-only 2–4 ms |
| catalog webgl cold | 5 | 27,238,476 B | **2,198 ms** (2,177..4,151) | streaming 80 ms; isolated-only 2 ms |
| catalog raster warm | 1 | 27,238,476 B | 762 ms | 184 ms |
| catalog webgl warm | 1 | 27,238,476 B | 582 ms | 78 ms |

- Per asset: `catalog.data` 45,187,959 → 20,337,655 B; `catalog.wasm` 19,901,472 → 6,855,993 B; HTML+JS+notices ~0.05 MB. Essentially the whole package arrives before first content (`through_first_content` 27,238,476 B).
- Isolated instantiation: the same served bytes precompiled (fetch 19.9 MB + `WebAssembly.compile`), then **only** `WebAssembly.instantiate` timed with the real imports through the harness hook: raster 2–4 ms, WebGL2 2 ms. Streaming compile is never subtracted from streaming time; the two series are kept separate.
- **Idle CPU after interaction (F2):** one real click on the navigation pane, then a 4 s quiet window: raster 2.5 presented frames/s (script 376 ms), WebGL2 2.0 f/s (script 186 ms). The 10-05 live finding (~200 frames/s presented during step transitions) did **not** reproduce as idle-state CPU in this quiet-window measurement; the owner's default-backend decision now has: raster and WebGL2 boot within ~40 ms of each other, both idle quietly, both transfer identically. Revisit F2 only if the transition-time behaviour matters.
- **Size vs Phase 1 (recorded, no gate change):** Release `catalog.wasm` 19,901,472 B (the 10-05 handoff recorded 19,901,333 B; the +139 B is the F3 follow-ups' page/script content). `catalog.data` unchanged at 45,187,959 B. Phase 1 desktop cells preserved byte-identically beside the report path: chefs-default publish 560,760,543 B / ZIP 286,657,096 B (warm, Windows); gallery-untrimmed 646,330,183 / 276,735,402 B — **labelled untrimmed size ceiling, not the D-10 default-trimmed figure**.

## Tasks

### 10-06-1 — Measure a real cold catalog navigation (tracer)

- `measure --case samples`: the run validator (`validateRun`, `validateSeries`) accepts a complete cold series with overlapping streaming stages (compile inside `instantiateStreaming` while the fetch streams) and rejects, each on its own copy: blank content (`CONTENT_BLANK`), zero bytes (`BYTES_ZERO`), a nonfinite timestamp (`TIMING_NONFINITE`), a reversed span (`TIMING_REVERSED`), a changed asset hash (`RUN_ASSET_HASH`), a mixed manifest (`SERIES_MIXED_MANIFEST`), a duplicate run and warm/cold mixing.
- `measure --case catalog`: for each backend, five fresh cold profiles (navigation + Resource Timing, network retries — none observed, bytes through first content, raw and gzip totals, the streaming fetch/compile/instantiate trace, runtime readiness, first nonblank catalog submission, following rAF), one labelled warm repeat (second navigation in the last cold browser; cache honestly recorded as no-store, i.e. process/JIT warm), five isolated instantiation samples. A 4 s quiet window after a real interaction records idle CPU. The same validator gates every collected record before it is saved.
- The harness hooks are CDP document-start injections only — nothing shipped: a passive `instantiateStreaming` wrap (streaming preserved), `unoHost.presented`/`started` traps for exact milestone times, pixel-buffer sampling (WebGL readback switched on for boot frames only, off at first content), and the isolated precompile/instantiate hook.

### 10-06-2 — Publish and sample both pinned upstream browser apps

- `tools/wasm/publish-baseline.ps1`: pins read from `baseline/results.json` and checked against the expected literals (Chefs `d3591606dae2e5f4892ab4872a8dd94c2fc9e211`, Gallery `e724bfda8d59ac72398d6bfb7865d0e298e21354`); disposable isolated checkouts of the fixed upstream URLs, anonymous transport (`credential.helper=` cleared, no prompt), fresh build ID and output per attempt, 20-minute bounded publishes with tree kill, both apps attempted, failed attempts recorded with logs and never merged; served entry and native module discovered from the output; actual SDK/workload/config recorded.
- `measure --case provenance` (offline, 8 assertions): both matching builds accepted; wrong SHA (`RECORD_SHA`), reused output (`RECORD_REUSED_OUTPUT`), incomplete attempts (`RECORD_INCOMPLETE`), a missing record and a partial failure (one app blocked, no samples invented) each handled for its own reason.
- `measure --case upstream`: invoked the publisher, verified the pins, read both records, measured what succeeded, recorded blocked cells with logs and failed after both attempts — as designed.

### 10-06-3 — Keep measurements next to the Phase 1 evidence in CI

- ci.yml gains two bounded (120 min) read-only Ubuntu jobs with the pinned uploader `if: always()`:
  - `wasm-measure` (needs `wasm-browser`): fetches this run's verified Release package artifact (digest + entry checks), `jq`-checks the manifest pins (SDK 11.0.101, workload set 11.0.100, `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64/11.0.0`, revision `6ea9c28c…`), runs `measure --case catalog` against the transferred package, uploads raw runs always.
  - `wasm-upstream` (needs `wasm-measure`, no secrets): job-local SDK + `wasm-tools 11.0.100`, `measure --case upstream` (both publications), fetches the catalog series artifact, then `measure --case report`, uploads logs, records and evidence always.
- `measure --case report`: validates every raw record, groups into the required series, recomputes totals/medians/min-max per metric with units, verifies cell identities and sample counts, writes `report.json` + `report.md` beside byte-identical copies of `baseline/results.json` and `BASELINE.md` (digest-checked), renders the Phase 1 rows with their warm-Windows-ZIP and untrimmed-ceiling labels, and states "No ranking, budget or comparative performance claim is made by this report (SC4)." A blocked or incomplete cell fails the case with its reason and no report document is written.
- `measure --case completeness` (offline, 11 assertions): a known five-sample fixture per required series; exact totals, medians and ranges asserted; removed run, duplicate run, substituted revision, absent upstream cell, missing metric, warm/cold mixing and a blocked upstream cell each rejected independently.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 1 - Tooling] Emscripten's glue passes a fetch *promise* to `instantiateStreaming`**
- **Found during:** 10-06-1's first isolated runs (`ISOLATED_MISSING fetch_ms`, then `receiveInstance: Cannot read properties of undefined`).
- **Fix:** the isolated hook awaits the argument before reading the body, and reshapes the `instantiate(Module)` result (`{module, instance}`) for the glue's `receiveInstantiationResult`.
- **Files:** `tools/wasm/scenarios/measure.mjs` (inside commits `8162ce5b`'s lineage).

**2. [Rule 1 - Tooling] Server-side byte accounting could disagree with the browser's**
- **Found during:** 10-06-1's first cold run (gzip totals ≈ raw).
- **Fix:** transfer bytes now come from Resource Timing; the server's per-request records back retries and the compression fact only.
- **Commit:** the catalog refinement in `aa51cde6`.

**3. [Rule 3 - Blocking] `publish-baseline.ps1` could skip the second app**
- **Found during:** the first upstream run (a `finally` cleanup error killed the loop; `wall_s` was negative — local-vs-UTC ticks).
- **Fix:** stopwatch wall time on UTC on both sides, hardened cleanup, per-app summary rewrite, and the case reads the per-app records directly.
- **Commit:** `8162ce5b`.

**4. [Rule 1 - Tooling] A docs commit after a measurement invalidated the report's revision check**
- **Found during:** the first `report` run (`REPORT_REVISION catalog:catalog:raster:cold`).
- **Fix:** the anchor is `UNO_MEASURE_REVISION` (CI, the measured commit) or the records' own consistent revision; substitution inside a series is still rejected by the cross-record check (proven by the completeness control).
- **Commit:** `a739a358`.

### Process notes

- Task 3's `generateReport`/`caseCompleteness`/`caseReport` functions were spliced into `measure.mjs` during Task 2 (un-dispatched, `unknown measure case` until the Task 3 commits). The task-boundary split otherwise follows the plan; the offline controls were the first thing each dispatch ran.
- The upstream publishes were attempted twice (once per app per attempt, two full attempts); both attempts failed at the same intrinsic point before any measurement was possible. This is the plan's designed blocked-cell path, not a suppressed failure.

## Blocked (owner disposition pending): both pinned upstream publications

Both Chefs (`d3591606…`) and Uno.Gallery (`e724bfda…`) fail `dotnet publish -c Release -f net10.0-browserwasm -p:TargetFrameworkOverride=net10.0-browserwasm` at the same intrinsic point: their own pinned `Microsoft.NET.Runtime.WebAssembly.Sdk` **10.0.15** reaches "IL stripping assemblies" after full AOT (151/151 assemblies) and errors with missing `<package>_dll_compiled_methods.txt` token files for the NuGet package assemblies (`WasmApp.Common.targets(697)`). Reproduced on two fresh isolated checkouts per app with the authorized SDK 11.0.101 + `wasm-tools` 11.0.100/11.0.100. Logs: `target/wasm/upstream/logs/{chefs,gallery}-*.log` (two per app), records in `target/wasm/upstream/records/`.

No publish-flag override or toolchain change was applied — the task precondition requires separate approval for exactly that. Options for the owner: (a) publish the upstream apps with their own pinned SDK band (new toolchain approval), (b) override the wasm Sdk version for these publishes (a documented deviation from the pinned command), or (c) accept the blocked cells and descope the upstream browser cells from SC4. Until then, `measure --case upstream` and `measure --case report` fail with explicit blocked reasons, and the CI `wasm-upstream` job will fail the same way.

## Known Stubs

None. All harness injections live in the scenario file and are CDP-injected at measure time; nothing diagnostic ships in a package (checked by 10-01/10-05 gates, unchanged).

## Only-demonstrable-in-CI (not run; no push was made or authorized)

- The `wasm-measure` and `wasm-upstream` jobs themselves, including the Ubuntu Chrome behaviour, the artifact fetch/digest chain and the report on a complete artifact set.
- `measure --case report` exit 0 (requires unblocked upstream cells or their owner-approved descope).
- Everything the 10-05 CI browser matrix still owns (Firefox/WebKit, same-run transfer) is unchanged and remains CI-only there.

## Self-Check: PASSED

- Files exist: `tools/wasm/scenarios/measure.mjs`, `tools/wasm/publish-baseline.ps1`; `tools/wasm/test.mjs` and `.github/workflows/ci.yml` modified.
- Commits `6161a740`, `aa51cde6`, `a4c24a18`, `8162ce5b`, `a7afdbea`, `a739a358` are ancestors of HEAD; `git rev-list --count 26f8a187..a739a358` = 6.
- Evidence exists: `target/wasm/evidence/measure/{catalog.json, raw/ (22 catalog records + blocked markers), catalog-raster-cold-1.png, catalog-webgl-cold-1.png, red-*.log, report-blocked.log}`; `target/wasm/upstream/{logs, records}`.
- Desktop postcondition: oracle steps 1–5 exit 0, `cargo xtask image-diff --all` byte-identical.

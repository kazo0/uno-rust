---
phase: 10-webassembly-host
plan: 06
status: complete
subsystem: wasm-measurement
tags: [wasm, measurement, browser, transfer, instantiation, ttff, ci, baseline, upstream]
requires:
  - phase: 10-webassembly-host
    provides: 10-05 verified Release package and CI browser matrix (wasm-release-package artifact, Pins link evidence)
provides:
  - tools/wasm/scenarios/measure.mjs (samples, catalog, provenance, upstream, completeness, report; the run validator and the report generator)
  - tools/wasm/publish-baseline.ps1 (pinned upstream net10.0-browserwasm publisher with the recorded measurement-only override)
  - ci.yml wasm-measure and wasm-upstream jobs (read-only, bounded, no secrets)
  - recorded measurements: catalog transfer, instantiate, TTFF and idle CPU per backend; Chefs and Gallery browser transfer, instantiate and TTFF
affects: [10-07, phase-10-verification, SC4]
tech-stack:
  added: []
  patterns: [one run validator over offline fixtures and real collected data, Resource Timing as the transfer evidence, precompiled-then-instantiate isolated measurement through a document-start harness hook, splash-aware first frame from screencast capture timestamps, byte-identical Phase 1 copies beside the report]
key-files:
  created:
    - tools/wasm/scenarios/measure.mjs
    - tools/wasm/publish-baseline.ps1
    - tracking/deviations/10-06-upstream-wasm-il-strip.md
  modified:
    - tools/wasm/test.mjs
    - .github/workflows/ci.yml
key-decisions:
  - "Transfer bytes for every series come from Resource Timing (the browser's own accounting), including the navigation entry; the server's per-request records back the retry and compression facts only."
  - "Catalog first meaningful frame: first presented frame whose pixel-buffer sample shows real content (16+ colors and dark text pixels); upstream first meaningful frame: first nonblank screencast frame captured after the Uno splash (.uno-loader) was removed, timed from the frame's own capture timestamp, with a per-app content marker checked against every retained capture."
  - "Isolated instantiation precompiles the same served bytes and times only WebAssembly.instantiate with the real imports; compile is never subtracted from streaming time."
  - "Owner disposition (option 2): the upstream publications pass -p:WasmStripILAfterAOT=false, a measurement-only deviation inside the validated toolchain (WebAssembly.Sdk 10.0.15 unchanged); a version pin was not possible within workload set 11.0.100. Upstream sizes are upper bounds against an IL-stripped publish."
  - "Measured default-backend input (F2): raster and WebGL2 cold TTFF are within about 90 ms of each other and both idle at 2-2.5 presented frames/s after an interaction; the data does not justify moving the default off raster."
requirements-completed: [APP-06]
completed: 2026-12-22
actuals:
  tokens: 95000
  tasks: 3
  commits: 12
plan_head_before: 26f8a187501ac57ebbe6c8e628f60876b6c825d1
plan_head_after: 7c202dea
---

# Phase 10 Plan 06: Release transfer, instantiation and first-frame measurement beside the Phase 1 baseline Summary

**CI and local tooling now record encoded and package bytes, isolated instantiation and time to first meaningful frame for the real release catalog on both renderers and for both pinned upstream browser apps. The Phase 1 Desktop rows sit beside them unchanged and labelled, and no ranking, budget or comparative performance claim is made (SC4).**

- **Catalog** (revision `ec8045a9`, Chrome 159 headless, loopback, gzip-9): 65,429,618 B raw → **27,240,296 B** on the wire. Cold TTFF: raster **2,226 ms**, WebGL2 **2,318 ms** (medians). Isolated instantiate-only: **3 ms**.
- **Chefs** (`d3591606`): 80.6 MB raw → **26.2 MB** on the wire, TTFF **2,214 ms**, native-module instantiate **80 ms**.
- **Gallery** (`e724bfda`): 111.1 MB raw → **34.5 MB** on the wire, TTFF **2,207 ms**, instantiate **63 ms**.
- Both upstream rows use a documented measurement-only override (`-p:WasmStripILAfterAOT=false`), so their sizes are upper bounds against an IL-stripped publish.
- **F2 idle CPU:** after an interaction, 2.5 (raster) and 2.0 (WebGL2) presented frames per second; script CPU 372 / 223 ms per 4 s window.
- **Postcondition:** Desktop goldens byte-identical (`image-diff --all`: 84 goldens, 0 failed). No golden, policy or threshold changed.

## Revision and commits

Base `26f8a187` (merged main), branch `worktree-agent-d6e60ff0fa495eec`. `git rev-list --count 26f8a187..7c202dea` = 12. A further docs commit carries this SUMMARY.

| Commit | Task | Message |
|---|---|---|
| `6161a740` | 10-06-1 RED | test(10-06): add the measurement validator and its offline sample controls |
| `aa51cde6` | 10-06-1 GREEN | feat(10-06): measure cold, warm and isolated catalog profiles in the browser |
| `a4c24a18` | 10-06-2 RED | test(10-06): add the publish-record validator, provenance controls and the pinned upstream publisher |
| `8162ce5b` | 10-06-2 GREEN | feat(10-06): publish and measure both pinned upstream browser apps |
| `a7afdbea` | 10-06-3 | feat(10-06): keep the measurements next to the Phase 1 evidence in CI |
| `a739a358` | 10-06-3 fix | fix(10-06): surface blocked upstream cells with their reason in the report |
| `c284bfd9` | docs | docs(10-06): complete [release measurement and baseline report] plan (first, blocked-state SUMMARY) |
| `16ed8bce` | option 2 | fix(10-06): disable the post-AOT IL strip for the measured upstream publications |
| `ec8045a9` | option 2 | fix(10-06): measure the published upstream apps' real first frame |
| `e3fed111` | option 2 | fix(10-06): label the Phase 1 cells that never produced runs |
| `b30bce8b` | option 2 | docs(10-06): record the upstream wasm IL-strip override as a measurement-only deviation |
| `7c202dea` | option 2 | fix(10-06): record the SDK and workload set as single strings |

## Verification (final chain, Windows 11, Git Bash; PATH + `UNO_SKIA_LIB` as in 10-01/10-05)

The chain ran at `ec8045a9` and covered all six rows. The Task 3 rows were rerun after `e3fed111` and `b30bce8b`, which touched only the report labels.

| Row | Command | Exit | Elapsed | Result |
|---|---|---:|---:|---|
| 10-06-1 a | `node tools/wasm/test.mjs measure --case samples --timeout-ms 30000` | **0** | 3 ms | `MEASURE_OK assertions=13` |
| 10-06-1 b | `node tools/wasm/test.mjs measure --case catalog --timeout-ms 900000` | **0** | 231 s | `MEASURE_OK assertions=31` (Release rebuilt for the same-build digest) |
| 10-06-2 a | `node tools/wasm/test.mjs measure --case provenance --timeout-ms 30000` | **0** | 4 ms | `MEASURE_OK assertions=11` |
| 10-06-2 b | `node tools/wasm/test.mjs measure --case upstream --timeout-ms 3600000` | **0** | 893 s | `MEASURE_OK assertions=25`: both fresh publishes, 5 + 5 valid cold runs, markers, `fresh_publish`, `no_blocked_cells` |
| 10-06-3 a | `node tools/wasm/test.mjs measure --case completeness --timeout-ms 30000` | **0** | 136 ms | `MEASURE_OK assertions=11` |
| 10-06-3 b | `node tools/wasm/test.mjs measure --case report --timeout-ms 60000` | **0** | 17 ms | `MEASURE_OK assertions=4`: history byte-identical, catalog pins, no claims, Phase 1 labels |
| postcondition | 10-VALIDATION Windows oracle sequence, 5 steps, after the last code change | **0** | ~35 min | steps 1–5 OK; **`cargo xtask image-diff --all`: 84 goldens, 0 failed**; `git status tests/ image-diff-policy*.toml` is empty |
| syntax | `bash -n` on the three verify rows; `yaml.safe_load` on ci.yml; the PowerShell parser on publish-baseline.ps1 | 0 | — | all pass |

**Evidence.** Everything is under `target/wasm/evidence/measure/`:
- `raw/`: 22 catalog and 10 upstream records;
- `catalog.json`;
- `report/{report.json, report.md, results.json, BASELINE.md}`;
- first-content captures `catalog-{raster,webgl}-cold-1.png` and `upstream-{chefs,gallery}-cold-{1..5}.png`;
- `oracle-{1..5}.log`;
- the RED logs `red-*.log` and `report-blocked.log`.

Publish records and logs for every attempt, failing and passing, are in `target/wasm/upstream/{records,logs}`.

## Measured numbers (no claim published)

Environment:
- Windows 11, AMD EPYC 4244P.
- Chrome 159.0.8154.113, headless=new, viewport 1100×800 at DPR 1.
- Loopback HTTP, gzip level 9 per asset, `Cache-Control: no-store`.

Each row below is a median, with the min..max range in brackets.

| Series | n | Raw → wire bytes | First meaningful frame | Instantiate |
|---|---:|---|---|---|
| catalog raster cold | 5 | 65,429,618 → 27,240,296 | **2,226 ms** (2,023..4,945) | streaming 152 ms (71..2,956) |
| catalog webgl cold | 5 | 65,429,618 → 27,240,296 | **2,318 ms** (2,202..4,722) | streaming 123 ms (78..2,616) |
| catalog raster isolated | 5 | same bytes | — | **instantiate only 3 ms** (2..3) |
| catalog webgl isolated | 5 | same bytes | — | **3 ms** (2..3) |
| catalog raster warm | 1 | same | 596 ms | 113 ms |
| catalog webgl warm | 1 | same | 742 ms | 174 ms |
| Chefs cold | 5 | 80,631,982 → **26,203,706** (run max 89.7 MB → 32.7 MB) | **2,214 ms** (2,085..4,985) | 80 ms (76..92) |
| Gallery cold | 5 | 111,119,764 → **34,465,063** | **2,207 ms** (2,198..5,501) | 63 ms (61..127) |

Note (10-REVIEW WR-T4, fixed in quick 261224-q86): run 1 of each cold series also includes the test server's own gzip compression, so the upper end of the first-content ranges, and of the catalog's streaming instantiate ranges, is not app time.

**Catalog**
- Per asset: `catalog.data` 45,187,959 B raw → 20,337,655 B gzip; `catalog.wasm` 19,901,472 → 6,855,993.
- Essentially the whole package arrives before first content.
- "Streaming" instantiate spans `instantiateStreaming`, including the compile that overlaps the fetch.
- "Isolated" is `WebAssembly.instantiate` of the precompiled module with the real imports; the two series are kept separate.
- The first cold run of each series is the slow outlier (max ≈ 4.7–4.9 s), consistent with a cold disk and process.
  - Superseded: the server compressed the files during that run (see the note under the table).

**Upstream (Chefs, Gallery)**
- Instantiate is the .NET runtime's `dotnet.native` module, entered through `compileStreaming` + `instantiate`. Native module size: Chefs 46,655,665 B, Gallery 61,184,671 B.
- First content comes after the Uno splash. Chefs shows its welcome page and Gallery its Overview page; each run's capture passed its per-app marker.
- Wall time of the final publishes: Chefs 439 s, Gallery 414 s.

**Idle CPU after interaction (F2)**
- Method: one real click on the navigation pane, then a 4 s quiet window.
- Raster: 2.5 presented frames/s, script 372 ms.
- WebGL2: 2.0 frames/s, script 223 ms.
- The ~200 frames/s seen during 10-05's step transitions does not persist into idle.

**Default-backend input:** raster and WebGL2 boot within ~90 ms of each other, transfer the same bytes and idle at a similar rate. Keeping raster as the default (the 10-05 carry-forward) is consistent with the data.

**Size against Phase 1 (recorded, no gate change)**
- Release `catalog.wasm` is 19,901,472 B, against 19,901,333 B in the 10-05 handoff: +139 B from the F3 follow-ups.
- The Phase 1 cells sit beside the report as byte-identical copies, and each is labelled:
  - Chefs and gallery-untrimmed: warm Windows ZIP runs.
  - gallery-untrimmed: also "untrimmed size ceiling, not the D-10 default-trimmed figure".
  - gallery-default: not completed (timeout).
  - gallery-aggressive: not attempted.

## Deviation: upstream wasm IL strip (owner disposition, option 2)

Recorded in `tracking/deviations/10-06-upstream-wasm-il-strip.md`. Measurement-only.

**What was overridden**
- The wasm Sdk property `WasmStripILAfterAOT`, from `true` to `false`.
- The default `true` comes from `Microsoft.NET.Runtime.WebAssembly.Sdk` 10.0.15 (BrowserWasmApp.targets:45, WasmApp.Common.targets:189).
- The Sdk itself stays at **10.0.15**, the version workload set 11.0.100 resolves.
- Toolchain is unchanged: SDK 11.0.101, workload set 11.0.100, wasm-tools 11.0.100/11.0.100, Emscripten 6.0.2 pack 11.0.0. No newer SDK band was installed.

**Why this override and not a version pin.** The coordinator suggested pinning the Sdk version. That was not possible within the constraint, for three reasons:
- Workload set 11.0.100 maps `Microsoft.NET.Runtime.WebAssembly.Sdk.net10` only to 10.0.15.
- The 10.0.16 pack on this machine belongs to manifest 11.0.101, a different workload set, which CI's `wasm-tools --version 11.0.100` would not provide.
- Its ILStrip and AOT targets are the same as 10.0.15. The only WasmApp.Common.targets change is a `ReadWasmProps` UsingTask, so a version pin would not have fixed the cause.

`WasmStripILAfterAOT=false` is the wasm Sdk's own switch, and it fixes the failure without leaving the validated toolchain.

**Cause.** With the strip on:
- The AOT compiler writes one trimming-eligible-methods token file per assembly, and ILStrip requires one for every assembly.
- Assemblies with no eligible methods get no file. For Chefs that is 8 of 151, all `*.Abstractions` and configuration-extension assemblies; Gallery has the same pattern with CommunityToolkit and logging assemblies.
- The publish then fails at WasmApp.Common.targets(697).
- This happened on two fresh isolated checkouts per app.

**Scope**
- Applied only on the publish command line of the disposable checkouts under `target/wasm/upstream/checkouts/`.
- Upstream sources are not edited. This repository's build (`build.ps1`, the catalog package) is untouched.
- Every publish record carries `measurement_overrides`. The validator rejects a missing or different override list (new provenance controls `override_missing` and `override_changed`).
- The report's Markdown labels both upstream rows with the override.

**Effect.** Managed assemblies keep their IL bodies after AOT, so the upstream sizes are upper bounds against an IL-stripped publish.

## Tasks

### 10-06-1 — Measure a real cold catalog navigation (tracer)

**`measure --case samples`** (offline). The run validator accepts a complete cold series whose streaming stages overlap. It rejects each of the following on its own copy:
- blank content;
- zero bytes;
- a nonfinite timestamp;
- a reversed span;
- a changed asset hash;
- a mixed manifest;
- a duplicate run;
- warm/cold mixing.

**`measure --case catalog`**, per backend:
- five fresh cold profiles;
- one labelled warm repeat: a second navigation in the same browser; HTTP cache stays no-store, so it is the process and JIT that are warm;
- five isolated instantiation samples;
- an idle-CPU quiet window.

Every record passes the validator before it is saved.

**Harness hooks.** All are CDP document-start injections, and none ships in a package:
- a passive `instantiateStreaming` wrap that preserves streaming; trace mode also wraps `compileStreaming`/`instantiate` for runtimes that use them;
- traps on `unoHost.presented` and `unoHost.started`;
- pixel-buffer sampling, with WebGL readback on for the boot frames only;
- the isolated precompile-then-instantiate hook.

### 10-06-2 — Publish and sample both pinned upstream browser apps

**`publish-baseline.ps1`**
- Pins are read from `baseline/results.json` and checked against the plan's literals.
- Each app gets a disposable isolated checkout over anonymous transport and a fresh build ID and output directory.
- Each publish is bounded at 20 minutes, with tree kill on timeout.
- Both apps are always attempted. Failed attempts are recorded with logs and never merged.
- The measurement-only override is recorded in each publish record.
- Supervision only: `--disable-build-servers -nodeReuse:false`. A reused MSBuild node holding another SkiaSharp had broken Uno.Resizetizer's in-process task.

**`measure --case provenance`** (11 assertions):
- matching builds are accepted;
- each of the following is rejected: wrong SHA, reused output, incomplete attempt, missing record, missing override, changed override;
- a partial failure keeps both outcomes and invents no samples;
- a splash-like frame fails both content markers.

**`measure --case upstream`**
- Serves each publish's `wwwroot` over loopback with gzip-9.
- Measures five cold runs per app, with first content taken after the splash.
- Checks the per-app content markers against each capture. Each marker fails on the other app's capture and on a splash.
- Development switch `UNO_UPSTREAM_REUSE_PUBLISH=1` measures existing publishes without republishing. Such a run always fails `upstream.fresh_publish`; it was used only while debugging, and the gate row above published fresh.

### 10-06-3 — Keep measurements next to the Phase 1 evidence in CI

ci.yml gains two jobs. Both run on Ubuntu, are read-only, bounded at 120 minutes and use no secrets, and both upload with the pinned uploader on every outcome.
- **`wasm-measure`:**
  1. Fetches this run's verified Release package; the digest and entry names are checked first.
  2. Checks the manifest pins with `jq`: SDK 11.0.101, workload set 11.0.100, `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64/11.0.0`, revision `6ea9c28c…`.
  3. Runs `measure --case catalog`.
- **`wasm-upstream`:**
  1. Sets up the job-local SDK and `wasm-tools 11.0.100`.
  2. Runs `measure --case upstream`.
  3. Fetches the catalog series.
  4. Runs `measure --case report`.

**`measure --case report`**
- Validates every raw record.
- Recomputes medians and min/max per metric, with units.
- Verifies each cell's identity and sample count.
- Writes JSON and Markdown beside byte-identical, digest-checked copies of `baseline/results.json` and `BASELINE.md`.
- Labels the Phase 1 conditions and the upstream override.
- States that it makes no claim.

**`measure --case completeness`** (offline, 11 assertions). It checks exact medians and ranges on a fixture, and rejects each of the following independently:
- a removed run;
- a duplicate run;
- a substituted revision;
- an absent upstream cell;
- a missing metric;
- warm/cold mixing;
- a blocked cell.

## Deviations from Plan

### Auto-fixed issues

1. **[Rule 1] Emscripten's isolated-instantiate shapes.** The glue passes a fetch promise, and `instantiate(Module)` resolves to the Instance itself. The hook awaits the promise and reshapes the result. Commit lineage `8162ce5b`.
2. **[Rule 1] Byte accounting.**
   - Transfer bytes come from Resource Timing, not from the server's request slices (`aa51cde6`).
   - The navigation entry carried no byte fields, so the catalog totals had left out `index.html` (+1,820 B). Fixed in `ec8045a9`, and the catalog was re-measured.
3. **[Rule 3] Publisher robustness.**
   - A `finally` cleanup could skip the second app (`8162ce5b`).
   - Wall time was computed local against UTC (`8162ce5b`).
   - A reused MSBuild node caused a SkiaSharp type conflict (`ec8045a9`).
   - `workload_set` was recorded as an array (`7c202dea`). The final records hold `['11.0.100','']`; the value is correct, and the field is a string from now on.
4. **[Rule 1] Upstream measurement.**
   - The server root must be the entry's directory, because references are root-absolute.
   - The module identity must be `dotnet.native`, not a webcil assembly.
   - The splash must not count.
   - A race at splash removal: accept frames after the last tick that still saw the loader.
   - `document.title` is empty for Chefs, so it was replaced by per-app visual markers.

   All in `ec8045a9`.
5. **[Rule 1] Report.**
   - The revision anchor no longer breaks on later docs commits (`a739a358`).
   - Phase 1 cells without runs (not completed, not attempted) are labelled as such instead of failing the label check (`e3fed111`).

### Owner-directed deviation

- `-p:WasmStripILAfterAOT=false` for the upstream publications only (option 2). See the section above and `tracking/deviations/10-06-upstream-wasm-il-strip.md`.

## Known Stubs

None. Harness injections are CDP-injected at measure time, and nothing diagnostic ships in a package.

## Only-demonstrable-in-CI (not run; no push was made or authorized)

- The `wasm-measure` and `wasm-upstream` jobs on Ubuntu, including the artifact fetch and digest chain, Linux Chrome numbers, and the upstream publishes on `linux-x64` with the override.
- Whether the IL-strip failure, and therefore the override's effect, reproduces identically on Linux.
- Everything the 10-05 CI browser matrix still owns: Firefox, WebKit and the same-run transfer.

## Self-Check: PASSED

- Files exist:
  - `tools/wasm/scenarios/measure.mjs`, `tools/wasm/publish-baseline.ps1`, `tracking/deviations/10-06-upstream-wasm-il-strip.md`;
  - modified: `tools/wasm/test.mjs` and `.github/workflows/ci.yml`.
- All 12 listed commits are ancestors of HEAD; `git rev-list --count 26f8a187..7c202dea` = 12.
- Evidence exists in `target/wasm/evidence/measure/` (raw, report, captures, oracle logs) and `target/wasm/upstream/{records,logs}`.
- Desktop postcondition: oracle steps 1–5 exit 0; `image-diff --all` reports 84 goldens with 0 failed.

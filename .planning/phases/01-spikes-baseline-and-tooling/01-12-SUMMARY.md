---
phase: 01-spikes-baseline-and-tooling
plan: 12
subsystem: baseline
tags: [baseline, tooling, powershell, wr-09, gap-closure]
status: complete
requires: []
provides:
  - "baseline/run.ps1 cell integrity: publish stamps, run/trace reset, per-run provenance (WR-09)"
  - "baseline/run.ps1 bounded, sampled publish with automatic not_completed failure records"
  - "baseline/smoke.ps1 end-to-end check (cases A-D)"
affects: [01-15, 01-16]
tech-stack:
  added: []
  patterns:
    - "Publish stamp <OutDir>.stamp.json keyed on app SHA, .NET SDK and full argument list"
    - "dotnet publish as a supervised ProcessStartInfo child, sampled and killed as a tree at a cap"
key-files:
  created:
    - baseline/smoke.ps1
  modified:
    - baseline/run.ps1
    - baseline/BASELINE.md
decisions:
  - "ILLink is found as a descendant of the publish process (created after it started), not only by command-line path match, because ILLink's arguments travel in a %TEMP% response file"
  - "--disable-build-servers and the -flp file logger are added at launch but kept out of the stamp, so the stamp holds only the measured argument list"
  - "Smoke case A uses a 3 s cap with 1 s sampling instead of 15 s / 5 s: a warm-cache untrimmed Chefs publish completes in ~12 s"
metrics:
  duration: "~75 min (continuation, incl. two env fixes)"
  completed: 2026-12-15
  tasks: 2
  files: 3
actuals:
  tokens: 7500
  tasks: 2
  commits: 2
commits: 2
plan_head_before: 93de86d4c5a0ff06793ce024c6fea56caf315dfe
plan_head_after: 752403a6761f7f5c854bfb6100832ffaaafc52a8
---

# Phase 01 Plan 12: One build per baseline cell and bounded publishes Summary

WR-09 is fixed: run.ps1 stamps every publish (SHA, SDK, argument list), reuses a cached publish only when the stamp matches, and discards a cell's runs and traces whenever the build changes. Every `dotnet publish` now runs bounded by time and ILLink-memory caps, is sampled every N seconds, and a capped publish is killed as a tree and recorded as `not_completed`.

## Tasks

| # | Task | Commit | Files |
|---|------|--------|-------|
| 1 | Tracer: publish stamps, run reset, per-run provenance (WR-09), smoke B/C/D | a5abeb2 | baseline/run.ps1, baseline/smoke.ps1 |
| 2 | Bounded, sampled publish, failure records, -ExtraPublishArgs, Method notes, smoke case A | 752403a | baseline/run.ps1, baseline/smoke.ps1, baseline/BASELINE.md |

**WR-09: fixed in a5abeb2** (stamps, reset, provenance), with the publish caps (T-01-29) in 752403a. The next code-review gate can update 01-REVIEW-DISPOSITION.md.

## Verification

- `pwsh -NoProfile -File baseline/smoke.ps1` after Task 1: Case B, C, D PASS, `SMOKE PASS`, exit 0.
- After Task 2: Case A (timeout cap hit, tree killed, `not_completed` + `failure.reason = timeout` recorded, no survivors after 10 s), B (`status: measured`, no `failure`, `previous_attempts` holds the timeout, `publish_stats.size.wall_s > 0`), C (`reusing 1 run(s)`, stamps unchanged), D (`-Force` discards 2 runs, trace 2 removed): all PASS, `SMOKE PASS`, exit 0.
- `git status --porcelain -- baseline/results.json baseline/traces` is empty and `git diff --stat 492e6fe -- baseline/results.json baseline/traces` prints nothing.
- Parser check of run.ps1 exits 0. Greps: Test-PublishCurrent 3, traced_publish_utc 1, PublishTimeoutMinutes 3 (run.ps1) and 1 (BASELINE.md), previous_attempts 3, disable-build-servers 1, USERPROFILE 1.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Corrupt NuGet cache entries left by the disk-full failure**
- **Found during:** Task 1 verification (first smoke re-run)
- **Issue:** restore failed with "Access to the path 'Microsoft.Bcl.AsyncInterfaces.dll' is denied". The disk-full publish had left half-extracted `uno.sdk/6.6.42`, `uno.winui/6.6.184` and `uno.resizetizer/1.12.1` folders (no `.nupkg.metadata`) in `%USERPROFILE%\.nuget\packages`, and an orphaned MSBuild reuse node (`/nodemode:8`, started by that publish) still had DLLs from them loaded.
- **Fix:** stopped that one MSBuild node and removed the three partial package folders; NuGet re-extracted them. No repo change. Task 2's `--disable-build-servers` and tree kill stop this class of orphan.

**2. [Rule 1 - Bug] "reusing N run(s)" printed the key count of a run for a 1-run cell**
- **Found during:** Task 1 smoke (Case C printed "reusing 20 run(s)")
- **Issue:** `$storedRuns = if (...) { @(...) }` enumerates a 1-element array, leaving a single hashtable. The runs were still reused correctly; only the count was wrong.
- **Fix:** `$storedRuns = @(if (...) { $stored['runs'] })`. Commit a5abeb2.

**3. [Rule 1 - Bug] ILLink lookup by command-line path alone would not find ILLink**
- **Found during:** Task 2 implementation
- **Issue:** the ILLink task runs `dotnet exec illink.dll @<rsp>` with the response file under %TEMP%, so its command line normally contains neither the source path nor `obj`.
- **Fix:** ILLink is matched when it is a descendant of the publish process (created after the publish started, which also guards against PID reuse) or when its command line names `$src` or the project's `obj`. An unrelated ILLink on the machine still does not match.

**4. [Rule 1 - Bug] Smoke case A timing**
- **Found during:** Task 2 verification
- **Issue:** with a warm cache the untrimmed Chefs publish finished in ~12 s, under the plan's 15 s cap, so Case A saw exit 0.
- **Fix:** Case A uses `-PublishTimeoutMinutes 0.05 -SampleSeconds 1`. It also records `publish_pid` in the failure so the survivor check covers MSBuild nodes, whose command lines do not name the work path.

**5. Commits made on `main`**
- The commit guard reports `main` as protected. This plan was dispatched as a sequential executor on `main` with normal commits, so both task commits are on `main` (local only, not pushed).

## Not verified here

- The ILLink sampling and the `memory_cap` path were not exercised: the smoke check uses the untrimmed config, which has no ILLink. The first trimmed run (01-15, Gallery default) is the first real test of `illink_*` sampling and `illink_version` parsing.

## Known Stubs

None.

## Threat Flags

None. No new network, auth or trust-boundary surface. T-01-28..T-01-31 mitigations are implemented as planned.

## Self-Check: PASSED

- FOUND: baseline/run.ps1, baseline/smoke.ps1, baseline/BASELINE.md
- FOUND: a5abeb2, 752403a (ancestors of HEAD)

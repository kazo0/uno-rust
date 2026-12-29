OUTCOME: ESCALATED - owner decision required (TOOL-04 gap 1)

---
phase: 01-spikes-baseline-and-tooling
plan: 15
subsystem: baseline
tags: [baseline, illink, trimming, uno-gallery, dotnet-trace, gap-closure, escalation]
status: complete
requires:
  - phase: 01-12
    provides: "run.ps1 bounded, sampled publish with not_completed failure records and -ExtraPublishArgs"
  - phase: 01-13
    provides: "ADR 0001 addendum and SPIKE-REPORT TOOL-04 note to append to"
provides:
  - "gallery-default not_completed cell holding the latest attempt (Uno.Sdk 7.1.0-dev.74, 60-min cap) and 5 previous_attempts (01-10 laptop, unmitigated, ILLink 11.0.1, ILLink 10.0.11, 7.1-dev NU1605 restore failure)"
  - "BaselinePublish.props BaselineILLinkPackVersion override of KnownILLinkPack (no-op when unset)"
  - "BASELINE.md attempts table, ILLink CPU-sample diagnosis, per-machine provenance, Owner escalation (5 options)"
affects: [01-16, size-budget, ADR-0001]
actuals:
  tokens: 23200
  tasks: 3
  commits: 3
plan_head_before: 51e03ef887d3ede051a609af02c9fae531f17735
plan_head_after: 5d097fbd312919584da7de93cda06b19ea9df556
tech-stack:
  added: []
  patterns:
    - "ILLink pack selection via KnownILLinkPack Update in an AfterTargetFrameworkInferenceTargets props file"
key-files:
  created: []
  modified:
    - baseline/frame-hook/BaselinePublish.props
    - baseline/results.json
    - baseline/BASELINE.md
    - docs/adr/0001-skia-binding.md
    - SPIKE-REPORT.md
key-decisions:
  - "Gallery trimmed publish stalls in ILLink marking (TypeMapInfo.FindAndAddDefaultInterfaceImplementations spinning in Monitor.Enter_Slowpath) across ILLink 10.0.11/10.0.16/11.0.1 and Uno.Sdk 7.0.0-dev.87/7.1.0-dev.74; matches dotnet/runtime #136766 (fix PR #136767 open)"
  - "M3 (--disable-opt) skipped: the hot frames are in marking, which no --disable-opt switch covers"
  - "No mitigation adopted; gallery-default stays not_completed and the TOOL-04 Gallery decision goes to the owner"
requirements-completed: []
coverage:
  - id: D1
    description: "Bounded Gallery default trimmed re-attempt on this machine with ILLink CPU-sample diagnosis recorded in results.json and BASELINE.md"
    requirement: TOOL-04
    verification:
      - kind: other
        ref: "Task 1 verify pwsh one-liner -> OUTCOME RECORDED; cpu equals Win32_Processor.Name; previous_attempts has illink_wall_clock 3h25m19s; no USERPROFILE in results.json"
        status: pass
    human_judgment: false
  - id: D2
    description: "Mitigation ladder: ILLink 11.0.1 and 10.0.11 via BaselineILLinkPackVersion, M3 skipped with reason, each recorded with illink_version"
    requirement: TOOL-04
    verification:
      - kind: other
        ref: "Task 2 verify -> LADDER EXHAUSTED: 4 earlier attempts (5 after the 7.1-dev run); grep BaselineILLinkPackVersion props = 3"
        status: pass
    human_judgment: false
  - id: D3
    description: "Stall evidence and Owner escalation in BASELINE.md, ADR 0001 and SPIKE-REPORT; owner must pick an option"
    requirement: TOOL-04
    verification:
      - kind: other
        ref: "Task 3 verify -> ESCALATED; grep '^## Owner escalation' = 1; i7-12800H and AMD EPYC 4244P tables present; results.json diff vs 492e6fe = gallery-default + _meta.generated_at only"
        status: pass
    human_judgment: true
    rationale: "The plan ends in an owner decision (accept override, longer run, trim-scope mitigation, re-pin, or wait for the upstream ILLink fix); D-09 sign-off is also human"
duration: 2h 54m
completed: 2026-12-15
---

# Phase 1 Plan 15: Gallery trimmed re-attempt Summary

**No configuration completed. Gallery's trimmed publish was re-attempted on a second machine with ILLink 10.0.16, 11.0.1 and 10.0.11, and (owner-authorized) with Uno.Sdk 7.1.0-dev.74. Every run that reached ILLink stalled in the same place: ILLink's marking step, in `TypeMapInfo.FindAndAddDefaultInterfaceImplementations`, spinning in `Monitor.Enter_Slowpath` (99%+ of CPU samples). That is the deep-interface-hierarchy blowup in dotnet/runtime #136766 (fix PR #136767 open). The evidence is committed and the decision is with the owner.**

## Performance

- **Duration:** 2 h 54 min (2026-12-15T21:04Z to 23:58Z); most of it was bounded publish wall clock.
- **Tasks:** 3 of 3 (branch B of Task 3).
- **Files modified:** 5.

## Attempts

| # | Machine | Configuration | ILLink | Wall clock | ILLink CPU (s) | Peak WS | End |
|---|---------|---------------|--------|-----------:|---------------:|--------:|-----|
| 1 | 01-10 laptop | unmitigated, Uno.Sdk 7.0.0-dev.87 | 10.0.16 | 3 h 25 min | 12,270 | 24.67 GB | 01-10 deadline |
| 2 | this machine | unmitigated | 10.0.16 | 52.7 min | 3,095 | 7.67 GB | owner stop (cap 90) |
| 3 | this machine | M1 `BaselineILLinkPackVersion=11.0.1` | 11.0.1 | 46.9 min | 2,745 | 7.62 GB | owner stop (cap 60) |
| 4 | this machine | M2 `BaselineILLinkPackVersion=10.0.11` | 10.0.11 | 8.2 min | 460 | 3.22 GB | owner stop (cap 60) |
| 5 | this machine | Uno.Sdk 7.1.0-dev.74 | - | 10 s | - | - | NU1605 restore error |
| 6 | this machine | Uno.Sdk 7.1.0-dev.74 + `NoWarn=NU1605` (Uno.WinUI 7.2.0-dev.280) | 10.0.16 | 60.1 min | 3,599 | 13.27 GB | 60-min cap |

This machine: AMD EPYC 4244P 6-Core, Windows 11 Enterprise 10.0.26300, 63.6 GB. ILLink inputs: 274 assemblies (1 `-a`, 273 `-reference`), `--trim-mode link`, `--keep-metadata all`, 24 `--feature`.

## Task Commits

1. **Task 1 (tracer): unmitigated bounded publish + diagnosis:** `216190c` chore(baseline): bounded Gallery default trimmed publish attempt
2. **Task 2: mitigation ladder:** `bcba6a8` chore(baseline): Gallery ILLink mitigation attempts
3. **Task 3 (branch B): record the stall and escalate:** `5d097fb` docs(baseline): record Gallery trimmed re-attempt stall and escalate

## Verification

- Task 1: `OUTCOME RECORDED`. The cell `cpu` matches this machine, `app_sha` is `e724bfda`, the 01-10 failure (`3h25m19s`) is in `previous_attempts`, `illink-a.topN.txt` and `diagnosis.md` are non-empty, and there is no USERPROFILE in results.json. Tracer gate: verify re-run passed before expansion.
- Task 2: `LADDER EXHAUSTED: 4 earlier attempts` (later 5). `BaselineILLinkPackVersion` appears in the props (3 matches). Each rung carries `illink_version` (11.0.1 and 10.0.11 confirmed from the running ILLink path). No `timeout_minutes` exceeds 60 for a rung.
- Task 3: `ESCALATED`. `^## Owner escalation` = 1, `i7-12800H` >= 1, and a separate AMD EPYC provenance table exists. results.json versus `492e6fe` changes only `gallery-default` and `_meta.generated_at`.
- No build or tests apply: this plan changes measurement records and docs. The only code change (the props) was exercised by attempts 3 and 4, which ran the overridden ILLink versions.

## Deviations from Plan

### Owner-directed (coordinator messages relaying owner instructions)

1. **Attempts 2, 3 and 4 were stopped before their caps.** After the two CPU samples showed the same stuck frames, the owner instructed early termination: unmitigated at 52.7 min (cap 90), M1 at 46.9 min, M2 at 8.2 min (caps 60). Each publish tree was killed with `taskkill /T /F`, and run.ps1 recorded it as `reason: exit 1` with its samples. A `failure.note` in results.json records the owner decision. No attempt was re-run.
2. **Extra attempt outside the plan's mitigation class: Uno.Sdk 7.1.0-dev.74**, set in the gitignored clone's `global.json`. The Gallery SHA and sources were unchanged, and the clone was restored to 7.0.0-dev.87 afterwards. The first try failed restore with NU1605: Gallery centrally pins `Uno.Core.Extensions.Disposables` 5.0.0-dev.34, and the 7.1 graph needs >= 5.0.0. The second try added `-p:NoWarn=NU1605`, a publish property chosen by me to keep the owner's attempt within "publish properties only", and recorded in `extra_publish_args`. **It suppresses a real package downgrade, so that run is less representative.** The results carry a D-09/D-10 comparability note.
3. **The instruction to stop the 7.1-dev attempt early arrived after it had already ended.** It ran to its 60-minute cap (3,608.8 s, `reason: timeout`), so it is recorded as capped, not as owner-terminated. No processes were left to kill.

### Auto-fixed issues

4. **[Rule 3 - Blocking] `-ExtraPublishArgs` binding.** `pwsh -File ... -ExtraPublishArgs '-p:...'` binds `-p` as an (ambiguous) script parameter, and `-ExtraPublishArgs=...` splits at the colon. Two M1 launches died at parameter binding before any publish started, so neither counts as an attempt. Fixed by invoking through `pwsh -Command "& run.ps1 ... -ExtraPublishArgs '-p:...'"`. No repo change; this is worth a line in BASELINE.md Method later.
5. **[Rule 1 - Bug] run.ps1 does not carry `extra_publish_args` or `uno_sdk` into `previous_attempts`.** When a later failure replaced the cell, the earlier rung's arguments were lost from the record. I added `extra_publish_args`, `uno_sdk` and `app_sha` to each `previous_attempts` entry in results.json, derived from each attempt's recorded `illink_version`. **run.ps1 itself was not changed**, so a follow-up should copy these fields into `failure` (Deferred).
6. **The 40-minute sample for attempt 6 was taken late (~48 min).** My scratch watcher only looked at samples files created after it started, so it missed the existing file. The sample was taken as soon as I noticed, still inside the cap, and is labelled late in BASELINE.md.

### Plan-specified skips

- **M3 skipped.** The hot frames are in marking (`MarkStep`/`TypeMapInfo`), not an ILLink optimisation step, so no `--disable-opt` switch applies.
- **Branch A not run.** No configuration completed: no traces, no gallery-aggressive.

**Total deviations:** 3 owner-directed, 3 auto-fixed or process notes. **Impact:** the caps were never exceeded and no attempt was repeated, so the evidence matches what the plan asked for. The early stops shorten wall clock without changing the conclusion: the CPU profile was identical in every sample.

## Deferred Issues

- run.ps1 should write `extra_publish_args`, `uno_sdk` and `app_sha` into each `failure` record, so they survive into `previous_attempts` without hand edits.
- run.ps1's `uno_sdk` and `uno_winui` at the top of the `gallery-default` cell now reflect the 7.1-dev attempt (7.1.0-dev.74; `uno_winui` was not written by the failure path). The per-attempt values are in `failure` and `previous_attempts`.

## Owner action required

Choose one option in `baseline/BASELINE.md` "Owner escalation (TOOL-04, gap 1)":
1. Accept the override (Chefs Uno 6.6 is the trimmed baseline; Gallery stays an untrimmed ceiling).
2. Authorise a longer run (no finish time can be projected; ~9-13 GB/h).
3. Authorise a trim-scope mitigation (`TrimMode=partial`, `TrimmerRootAssembly`, `UnoXamlResourcesTrimming=false`).
4. Re-pin Gallery to `1ee8365d` (Uno.Sdk 6.5.29).
5. Wait for the ILLink fix (dotnet/runtime #136766 / PR #136767), then re-run with `BaselineILLinkPackVersion`.

Also pending: D-09 sign-off of the two-machine provenance. Plan 01-16 halts on its precondition until this is decided.

## Known Stubs

None.

## Threat Flags

None. The NuGet restore of `Microsoft.NET.ILLink.Tasks` 10.0.11 (first-party Microsoft package, exact version) came from nuget.org; it was not in the cache as the plan assumed. Its version was confirmed from the running ILLink path (T-01-SC).

## Self-Check: PASSED

- FOUND: baseline/frame-hook/BaselinePublish.props, baseline/results.json, baseline/BASELINE.md, docs/adr/0001-skia-binding.md, SPIKE-REPORT.md
- FOUND: 216190c, bcba6a8, 5d097fb (ancestors of HEAD); `git rev-list --count 51e03ef..5d097fb` = 3

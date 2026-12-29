---
phase: 01-spikes-baseline-and-tooling
plan: 10
subsystem: infra
tags: [baseline, dotnet-trace, eventpipe, traceevent, illink, trimming, uno-chefs, uno-gallery, speedscope, git-lfs]

requires:
  - phase: 01-01
    provides: "uno-rust repo, global.json (.NET SDK 11.0.101), dotnet-trace 10.0.750501, LFS for *.nettrace, baseline/.work/ gitignored"
provides:
  - "baseline/run.ps1: pinned-SHA clone, clean publish (size + traced), size/zip/largest-20, EventPipe traces, SpeedScope, analysis into results.json"
  - "baseline/frame-hook: external DOTNET_STARTUP_HOOKS assembly emitting Uno-Baseline FirstFrame/Frame from CompositionTarget.Rendering"
  - "baseline/analyze.cs: TraceEvent 4.0.2 analyzer (first_frame_ms, frame p50/p95/max)"
  - "Measured Uno baseline: Chefs default + aggressive (5 runs each); Gallery untrimmed size ceiling (5 runs); Gallery trimmed NOT COMPLETED (ILLink 3h25m, 24.67 GB)"
affects: [01-11, size-budget, ADR-0001, phase-10-wasm-baseline]

actuals:
  tokens: 21400
  tasks: 2
  commits: 2
plan_head_before: 64003a19d7eeecfa46afc37b4354af92f17cfec0
plan_head_after: 6d61b76cf5ab200ee807e0dc68b52df32722a732

tech-stack:
  added: ["Microsoft.Diagnostics.Tracing.TraceEvent 4.0.2 (analyze.cs only, first-party, D-15)"]
  patterns:
    - "Measured build and traced build are separate publishes; traced adds StartupHookSupport, EventSourceSupport and Traced.targets (facade roots + ILLink descriptor)"
    - "Every publish deletes the project's bin/obj first: ILLink feature-switch substitution is incremental and silently reuses a previous trim"
    - "PublishTrimmed passed as an environment variable + AfterTargetFrameworkInferenceTargets props, so netstandard2.0 build-time references are not trimmed (NETSDK1124)"
    - "Uno-Baseline events matched by provider GUID + event ID (AllEvents does not resolve EventPipe names); string payloads via the Dynamic parser"

key-files:
  created:
    - X:/src/uno-rust-wt/01-10/baseline/run.ps1
    - X:/src/uno-rust-wt/01-10/baseline/analyze.cs
    - X:/src/uno-rust-wt/01-10/baseline/BASELINE.md
    - X:/src/uno-rust-wt/01-10/baseline/results.json
    - X:/src/uno-rust-wt/01-10/baseline/.gitattributes
    - X:/src/uno-rust-wt/01-10/baseline/frame-hook/FrameHook.csproj
    - X:/src/uno-rust-wt/01-10/baseline/frame-hook/StartupHook.cs
    - X:/src/uno-rust-wt/01-10/baseline/frame-hook/Traced.targets
    - X:/src/uno-rust-wt/01-10/baseline/frame-hook/Traced.Descriptor.xml
    - X:/src/uno-rust-wt/01-10/baseline/frame-hook/BaselinePublish.props
    - X:/src/uno-rust-wt/01-10/baseline/traces/ (15 .nettrace + 15 .speedscope.json, LFS)
  modified: []

key-decisions:
  - "Baseline SHAs = upstream HEAD on 2026-12-15: Chefs d3591606 (Uno.Sdk 6.6.42, SkiaSharp 3.119.2), Gallery e724bfda (Uno.Sdk 7.0.0-dev.87 prerelease, SkiaSharp 4.151.1); owner review pending"
  - "Gallery trimmed publish killed at the orchestrator's 12:00 deadline after 3h25m19s ILLink (12,270 CPU-s, 24.67 GB); not retried; gallery-aggressive not attempted"
  - "Gallery measured untrimmed as a size ceiling (646,330,183 B / zip 276,735,402 B), explicitly not the D-10 default-trimmed figure"
  - "A9 held: CompositionTarget.Rendering fires on Uno Skia Desktop; no CPU-sample fallback needed"
  - "FirstFrame = first Rendering raise after the hook subscribes (queued at High priority via NativeDispatcher.Main.Enqueue); subscribe timestamps recorded per run"
  - "All runs labelled warm (no reboot or standby flush); run 1 reported separately"
  - "dotnet-trace 10 profile 'cpu-sampling' is Linux-only now; the Windows CPU-sampling run uses dotnet-common,dotnet-sampled-thread-time"

patterns-established:
  - "Size numbers from the unmodified publish output only; the table names the traced binary each timing came from"

requirements-completed: [TOOL-04]

coverage:
  - id: D1
    description: "Chefs default and aggressive: publish bytes, zip bytes, largest 20, 5 warm traced runs each with first-frame and frame-interval stats, committed with traces (LFS) and provenance"
    requirement: TOOL-04
    verification:
      - kind: integration
        ref: "pwsh -File baseline/run.ps1 -App chefs -Config default -Runs 1 && test -s baseline/results.json (Task 1 verify; first_frame_ms 1708.735)"
        status: pass
      - kind: other
        ref: "results.json chefs-default/chefs-aggressive runs length 5; 10 chefs .nettrace + 10 .speedscope.json in git lfs ls-files; grep D-09 BASELINE.md"
        status: pass
    human_judgment: false
  - id: D2
    description: "Gallery baseline: trimmed default NOT COMPLETED (ILLink killed), aggressive not attempted, untrimmed fallback measured with 5 traced runs"
    requirement: TOOL-04
    verification:
      - kind: other
        ref: "Task 2 verify `run.ps1 -App gallery -Config aggressive -Runs 5` NOT RUN (it starts the trimmed publish the orchestrator prohibited retrying); results.json gallery-default status not_completed, gallery-aggressive not_attempted, gallery-untrimmed runs 5"
        status: fail
    human_judgment: true
    rationale: "Plan acceptance (4 cells x 5 runs, >=20 .nettrace) is not met for Gallery by design of the orchestrator's deadline; owner must accept the untrimmed ceiling + not-completed record or direct a different Gallery measurement"
  - id: D3
    description: "Trace plausibility, the published apps showing real UI, and acceptance of the pinned SHAs / Uno.Sdk versions as the baseline"
    requirement: TOOL-04
    verification: []
    human_judgment: true
    rationale: "Plan human-check: open a chefs and a gallery .speedscope.json in speedscope.app, launch a published exe, and accept the SHAs (Chefs on stable 6.6, Gallery on 7.0 prerelease); D-09 is costly to reverse"

duration: 11h0m
completed: 2026-12-15
status: complete
---

# Phase 1 Plan 10: Uno Baseline (TOOL-04) Summary

**The Chefs baseline is complete: Skia Desktop, Windows x64, at the pinned upstream HEAD, trimmed (561 MB / zip 287 MB) and aggressive single-file (268 MB / zip 150 MB), with a first-frame median of about 1.3 s and frame intervals around 31 ms. It has 10 EventPipe traces plus SpeedScope conversions, via an external startup hook on `CompositionTarget.Rendering`. The trimmed Gallery publish did not complete (ILLink killed after 3 h 25 min at 24.67 GB), so Gallery is recorded as an untrimmed size ceiling (646 MB / zip 277 MB, first-frame median 2.3 s) with 5 traces.**

## Performance

- **Duration:** about 11 h of wall clock, from 2026-12-15T06:07Z to 17:08Z. Most of it was waiting: 3 h 25 min on the stuck Gallery ILLink, and an idle gap of 5 h 38 min while the machine slept.
- **Tasks:** 2 of 2 executed. Task 2 is partial for Gallery; see Deviations.
- **Files created:** 11 source/doc files plus 30 trace files.

## Results (warm; full table and provenance in `baseline/BASELINE.md`)

| App | Config | Publish bytes | Zip bytes | First frame run 1 (ms) | Runs 2-5 median [min-max] (ms) | Frame p50/p95/max (ms) |
|-----|--------|--------------:|----------:|---------------------:|-------------------------------:|-----------------------:|
| chefs | default | 560,760,543 | 286,657,096 | 1,708.7 | 1,280.0 [1,230.4-1,559.6] | 31.0 / 32.9 / 345.3 |
| chefs | aggressive | 268,229,921 | 149,507,188 | 2,099.7 | 1,299.0 [1,286.9-1,327.7] | 31.0 / 32.8 / 299.5 |
| gallery | default | not completed | not completed | n/a | n/a | n/a |
| gallery | aggressive | not attempted | not attempted | n/a | n/a | n/a |
| gallery | untrimmed (ceiling) | 646,330,183 | 276,735,402 | 14,233.2 | 2,311.3 [2,214.3-2,595.8] | 31.2 / 31.9 / 156.1 |

## Accomplishments

- **A9 held.** `CompositionTarget.Rendering` fires on Uno Skia Desktop and an external startup hook can subscribe to it without modifying the app. Every one of the 15 runs recorded `event`/`enqueue-high` with no hook errors.
- **Startup hooks in trimmed apps.** Getting the hook to work in a trimmed publish took four separate fixes, and each is now encoded and documented:
  - `EventSourceSupport=true` (trimming makes user EventSources no-ops).
  - A clean `bin/`/`obj/` per publish (ILLink reuses an older trim even after feature switches change).
  - Rooting four reference facades (the trim sweeps them away).
  - An ILLink descriptor for the CoreLib members the hook calls.
- **Gallery's trimmed publish is pathological on this toolchain.** ILLink 10.0.16 ran for more than 3 h, used 12,270 CPU-s and grew to 24.67 GB without finishing. This is recorded as a finding for ADR 0001 and the size budget.

## Task Commits (code repo worktree `X:\src\uno-rust-wt\01-10`, branch `phase1/01-10`)

1. **Task 1 (tracer), Chefs default end to end:** `98d1f21` feat(baseline): Chefs default-trimmed publish, size and EventPipe trace
2. **Task 2, both apps and both configs:** `6d61b76` feat(baseline): Chefs and Gallery baseline, two configurations

## Decisions Made

See key-decisions in the frontmatter.

## Deviations from Plan

**Execution context:** I executed this in worktree `X:\src\uno-rust-wt\01-10` on branch `phase1/01-10`; the orchestrator merges it to main.

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `-f <tfm>` required.** `TargetFrameworkOverride` alone hit NETSDK1129 on Chefs because `TargetFrameworks` is plural. run.ps1 now passes both. Commit `98d1f21`.

**2. [Rule 1 - Bug] PowerShell case-insensitive variable collisions.** `$app` collided with `-App` and `$runs` with `-Runs`, causing validation and cast errors. Renamed to `$appInfo` and `$runList`. Commit `98d1f21`.

**3. [Rule 3 - Blocking] dotnet-trace 10 dropped `--profile cpu-sampling` for Windows `collect`.** It is Linux-only now. The CPU-sampling run uses `dotnet-common,dotnet-sampled-thread-time`. Also, `convert -o` appends `.speedscope.json` to whatever name it is given. Commit `98d1f21`.

**4. [Rule 1 - Bug] The startup hook did not run in a trimmed app.** There were four separate causes:
- Trimming disables EventSources, fixed with `-p:EventSourceSupport=true`.
- Incremental ILLink reused the size-build trim. Every publish now cleans `bin/`/`obj/`.
- A netstandard2.0 hook has no `netstandard` facade at runtime. The hook now targets net8.0, and `Traced.targets` roots `System.Runtime`, `System.Threading`, `System.Threading.Thread` and `System.Diagnostics.Tracing`.
- CoreLib members the hook calls had been trimmed (`Environment.get_NewLine`). `Traced.Descriptor.xml` keeps them.

All of this applies to the traced build only and is documented in BASELINE.md. **Files outside `files_modified`:** `baseline/frame-hook/Traced.targets`, `baseline/frame-hook/Traced.Descriptor.xml`, `baseline/.gitattributes` (LFS for `*.speedscope.json`). Commit `98d1f21`.

**5. [Rule 1 - Bug] First frame was missed at Normal priority.** The subscription is queued through `NativeDispatcher.Main.Enqueue(..., High)` instead of the SynchronizationContext. The queued and attached times are recorded per run (`subscribe_queued_ms`, `subscribed_ms`) so the bound is visible. Commit `98d1f21`.

**6. [Rule 1 - Bug] analyze.cs fixes.**
- File-based apps default to reflection-disabled JSON, fixed with `#:property JsonSerializerIsReflectionEnabledByDefault=true`.
- `AllEvents` does not resolve EventPipe provider names, so events are matched by GUID and ID, with string payloads read through `Dynamic.All`.

Commit `98d1f21`.

**7. [Rule 3 - Blocking] Gallery NETSDK1124.** A global `-p:PublishTrimmed=true` also hit `Uno.Gallery.SourceGenerators` (netstandard2.0). `PublishTrimmed` is now passed as an environment variable. `frame-hook/BaselinePublish.props` is injected through `AfterTargetFrameworkInferenceTargets` and turns trimming off for .NETStandard projects only. This file is also outside `files_modified`. Commit `6d61b76`.

### Orchestrator-directed deviation (deadline)

**8. Gallery trimmed publish killed; `untrimmed` fallback added.** The orchestrator set a 12:00 local deadline. ILLink was still running at 12:00:37 and I killed it: 3 h 25 min 19 s wall clock, 12,270 CPU-s, 24.67 GB working set (13.5 GB at 10:46). It was not retried, and `gallery-aggressive` was not attempted because it needs the same ILLink pass. I added `-Config untrimmed` (no trim, no single-file, no R2R) to run.ps1 and measured Gallery that way, with 5 traced runs against the untrimmed traced build. That is labelled throughout as a **size ceiling, not the D-10 figure**. Commit `6d61b76`.
- **Plan acceptance not met as a result:**
  - results.json has gallery-default and gallery-aggressive entries, but with `runs: []`.
  - `git lfs ls-files` lists 15 `.nettrace` files, not at least 20.
  - The Task 2 automated verify (`run.ps1 -App gallery -Config aggressive -Runs 5`) was **not run**, because it would start the prohibited trimmed publish.

### Other notes

- **`publish_command` corrected for Chefs.** results.json originally recorded the later env-var form for the Chefs cells, because they were re-aggregated by the newer script. They are patched to the actual `-p:PublishTrimmed=true` commands, with a note that the two forms are equivalent for Chefs.
- **Commit guard.** The task-commit guard's per-agent branch allow-list (`agent-*`) does not match `phase1/01-10`. The orchestrator's lane assigned this branch explicitly, and it is not a protected branch.

**Total deviations:** 7 auto-fixed (Rule 1: 4, Rule 3: 3), plus 1 directed by the orchestrator. **Impact:** Chefs is complete as planned. Gallery is complete only as an untrimmed ceiling, and the gap is recorded as a finding.

## Open Questions (for 01-11 / ADR 0001 / size budget)

1. **Why does the Gallery trim not finish?** ILLink 10.0.16 on Gallery `e724bfda` (Uno.Sdk 7.0.0-dev.87) ran for more than 3 h and over 24 GB. Is it the 7.0 prerelease Uno, a specific dependency (Lottie, Svg, WebView, DirectN, Cupertino), or an ILLink bug? Until this is answered, Gallery has no D-10 trimmed size. Budgets should derive from Chefs, or from the Gallery untrimmed ceiling clearly marked as an upper bound.
   - **Answered by gap closure (plan 01-15):** ILLink stalls in `TypeMapInfo.FindAndAddDefaultInterfaceImplementations` (dotnet/runtime #136766, open). The owner accepted the override (option 1, 2026-12-16): Chefs on Uno 6.6 is the trimmed baseline, Gallery untrimmed ceiling only.
2. **Is upstream HEAD the right baseline?** Chefs is on Uno 6.6 stable with SkiaSharp 3.119; Gallery is on a 7.0 prerelease with SkiaSharp 4.151. The owner needs to accept this or pick different SHAs (D-09, costly to reverse).
3. **Why ~31 ms frames?** Both apps settle at about 31 ms intervals (about 32 fps) with `Rendering` subscribed, not 16.7 ms. Frame pacing, display mode or power policy was not investigated.
4. **Publish contents.** Both publishes include `libSkiaSharp.pdb` (84-89 MB) and LibVLC plugins for x86 and arm64. These are counted as-is, but any size comparison should state whether they are excluded.

## Machine-specific and noisy measurements (flag)

- Every timing was taken on one laptop (i7-12800H, Windows 11 Pro 10.0.26300) and every run is warm. Run 1 is noisy: Gallery's run 1 is 14.2 s against a 2.3 s median, and Chefs aggressive's run 1 is 2.1 s against 1.3 s.
- Spread across runs 2-5 within each cell was 41-330 ms. No cross-session repeat was taken.
- Frame intervals depend on the display and power state of this machine.
- The ILLink wall-clock time and memory figures are specific to this machine as well.

## Known Stubs

None.

## User Setup Required

None.

## Next Phase Readiness

- 01-11 can cite `baseline/BASELINE.md` and `results.json`. The Chefs numbers are the usable D-10 baseline.
- The Gallery trimmed size is missing. Open Question 1 should go into ADR 0001 and the size-budget derivation.
- The human check is still outstanding: trace plausibility in SpeedScope, launching a published exe, and owner acceptance of the SHAs.

## Self-Check: PASSED

- Files exist in the worktree: run.ps1, analyze.cs, BASELINE.md, results.json, frame-hook/{FrameHook.csproj, StartupHook.cs, Traced.targets, Traced.Descriptor.xml, BaselinePublish.props}, and 30 trace files (15 `.nettrace` and 15 `.speedscope.json` in LFS).
- Commits `98d1f21` and `6d61b76` are on `phase1/01-10`. `git rev-list --count 64003a1..HEAD` = 2.
- Trace scan (T-01-24) found no user-profile paths; only paths inside the repo appear.
- Plan acceptance gaps for Gallery are recorded above. They follow from the deadline directive and are not hidden.

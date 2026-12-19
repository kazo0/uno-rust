# Uno baseline (TOOL-04)

Measured Uno, not the port. **No size or speed claim about the port is made from this table.**

Every later size and startup comparison, and the size-budget thresholds, derive from these
numbers (D-09, costly to reverse). Raw data: [`results.json`](results.json). Traces:
[`traces/`](traces/) (`.nettrace` and `.speedscope.json`, both in git LFS).

## Scope and deviation from the roadmap

- **D-09:** Skia Desktop on **Windows x64 only**. ROADMAP plan 01-08 says "Skia Desktop and
  WASM" and "download size"; per D-09 the WASM baseline, and with it download size, is
  deferred to Phase 10.
- **D-10:** two publish configurations, `default` (trimmed Release) and `aggressive`
  (trimmed, single-file, ReadyToRun off).
- **Gallery trimmed publish did not complete** (see [below](#gallery-trimmed-publish-attempts)).
  It was re-attempted in gap closure (plan 01-15) on a second machine, with two ILLink
  versions and with Uno.Sdk 7.1-dev, and stalled every time in the same ILLink function. The
  decision was the owner's, and the owner accepted option 1 on 2026-12-16 (see
  [Owner escalation](#owner-escalation-tool-04-gap-1)). Gallery is
  measured untrimmed instead, as a **size ceiling**. That row is not the D-10
  default-trimmed figure and must not be used as one.

## Results

All runs warm (see [Cold vs warm](#cold-vs-warm)). First frame and frame interval come from
the **traced** binary named in the last column, a separate publish of the same
configuration (see [Traced build](#traced-build-differs-from-the-measured-build)).

| App | Config | Publish bytes | Zip bytes | First frame, run 1 (ms) | First frame, runs 2-5: median [min-max] (ms) | Frame interval p50 / p95 / max (ms) | Traced binary |
|-----|--------|--------------:|----------:|------------------------:|---------------------------------------------:|------------------------------------:|---------------|
| chefs | default | 560,760,543 | 286,657,096 | 1,708.7 | 1,280.0 [1,230.4-1,559.6] | 31.0 / 32.9 / 345.3 | `chefs-default-traced/Chefs.exe` (trimmed) |
| chefs | aggressive | 268,229,921 | 149,507,188 | 2,099.7 | 1,299.0 [1,286.9-1,327.7] | 31.0 / 32.8 / 299.5 | `chefs-aggressive-traced/Chefs.exe` (trimmed, single-file) |
| gallery | default | **not completed** | **not completed** | n/a | n/a | n/a | none: ILLink stalls (6 attempts on 2 machines, see [attempts](#gallery-trimmed-publish-attempts)) |
| gallery | aggressive | **not attempted** (by owner override, 2026-12-16) | **not attempted** | n/a | n/a | n/a | none: needs the same ILLink pass |
| gallery | untrimmed (fallback, size ceiling) | 646,330,183 | 276,735,402 | 14,233.2 | 2,311.3 [2,214.3-2,595.8] | 31.2 / 31.9 / 156.1 | `gallery-untrimmed-traced/Uno.Gallery.exe` (untrimmed) |

Frame interval columns: p50 and p95 are the median across the 5 runs of each run's p50 and
p95; max is the largest single interval in any run. Per-run values are in `results.json`
(`runs[]`) and the traces are `traces/<app>-<config>-<n>.{nettrace,speedscope.json}`.

Readings worth flagging:

- The steady-state interval sits at **~31 ms (~32 fps)** for both apps and every run, not at
  the ~16.7 ms of a 60 Hz display. It is what Uno's render loop does on this machine with
  `Rendering` subscribed. Whether it is a frame-pacing cap, the display mode or power
  policy was not investigated. Do not read it as a per-frame cost.
- Run 1 (the first run after publish, also the CPU-sampling run) is consistently slower. For
  untrimmed Gallery it is 14.2 s against a 2.3 s median, because JIT and file-cache warmup
  land on that run.
- Uno's `CompositionTarget` rendered in every run; no hook errors were recorded.

### Size breakdown

`libSkiaSharp.pdb` (83.8 MB for Chefs, 89.1 MB for Gallery) ships in the publish output of
both apps, as do LibVLC plugins for win-x86 and win-arm64 next to win-x64. They are part of
what `dotnet publish` emits for these apps and are counted as-is.

<details><summary>chefs-default: 20 largest files</summary>

| File | Bytes |
|------|------:|
| `libSkiaSharp.pdb` | 83,832,832 |
| `libvlc/win-x64/plugins/codec/libavcodec_plugin.dll` | 17,332,632 |
| `libvlc/win-x86/plugins/codec/libavcodec_plugin.dll` | 16,906,136 |
| `libvlc/win-arm64/plugins/codec/libavcodec_plugin.dll` | 13,732,224 |
| `libSkiaSharp.dll` | 11,611,680 |
| `Uno.UI.dll` | 9,525,248 |
| `Assets/Fonts/MaterialIcons-Regular.ttf` | 8,317,080 |
| `Chefs.dll` | 6,959,104 |
| `coreclr.dll` | 4,614,440 |
| `libvlc/win-x64/plugins/access_output/libaccess_output_srt_plugin.dll` | 4,256,152 |
| `libvlc/win-x64/plugins/access/libaccess_srt_plugin.dll` | 4,255,128 |
| `libvlc/win-x86/plugins/access_output/libaccess_output_srt_plugin.dll` | 4,247,960 |
| `libvlc/win-x86/plugins/access/libaccess_srt_plugin.dll` | 4,246,936 |
| `Uno.UI.pdb` | 3,750,164 |
| `libvlc/win-arm64/plugins/access_output/libaccess_output_srt_plugin.dll` | 3,606,400 |
| `libvlc/win-arm64/plugins/access/libaccess_srt_plugin.dll` | 3,604,352 |
| `libvlc/win-x64/plugins/codec/liblibass_plugin.dll` | 3,495,832 |
| `libvlc/win-x86/plugins/codec/liblibass_plugin.dll` | 3,435,416 |
| `System.Private.CoreLib.dll` | 3,260,416 |
| `Uno.UI.FluentTheme.v2.dll` | 3,212,288 |

</details>

<details><summary>chefs-aggressive: 20 largest files</summary>

| File | Bytes |
|------|------:|
| `libSkiaSharp.pdb` | 83,832,832 |
| `Chefs.exe` | 50,329,637 |
| `libSkiaSharp.dll` | 11,611,680 |
| `Assets/Fonts/MaterialIcons-Regular.ttf` | 8,317,080 |
| `Uno.UI.pdb` | 3,750,164 |
| `icuuc77.dll` | 3,047,856 |
| `Assets/Recipes/chicken_ramen_bowl.png` | 2,956,394 |
| `Assets/Recipes/spicy_salmon_vegetables.png` | 2,835,043 |
| `Assets/Recipes/air_fryer_french_fries.png` | 2,702,122 |
| `Assets/Recipes/strawberry_cream_pie.png` | 2,646,896 |
| `Assets/Recipes/teriyaki_salmon.png` | 2,543,770 |
| `Assets/Recipes/grill_chicken.png` | 2,522,213 |
| `Assets/Videos/CookingVideo.mp4` | 2,518,195 |
| `Assets/Recipes/salmon_croquettes.png` | 2,465,949 |
| `Assets/Recipes/fresh_salad_thaid.png` | 2,456,903 |
| `Assets/Recipes/fresh_salad_pasta.png` | 2,448,211 |
| `Assets/Recipes/tomato_pasta.png` | 2,384,080 |
| `Assets/Recipes/banana_muffins.png` | 2,314,153 |
| `Assets/Recipes/hasselback_potatoes.png` | 2,292,666 |
| `Assets/Recipes/circle_cake.png` | 2,265,957 |

</details>

<details><summary>gallery-untrimmed: 20 largest files</summary>

| File | Bytes |
|------|------:|
| `libSkiaSharp.pdb` | 89,137,152 |
| `libHarfBuzzSharp.pdb` | 23,080,960 |
| `DirectN.dll` | 21,902,336 |
| `libvlc/win-x64/plugins/codec/libavcodec_plugin.dll` | 18,907,072 |
| `libvlc/win-x86/plugins/codec/libavcodec_plugin.dll` | 18,192,832 |
| `System.Private.CoreLib.dll` | 16,033,616 |
| `libvlc/win-arm64/plugins/codec/libavcodec_plugin.dll` | 15,486,888 |
| `libSkiaSharp.dll` | 12,272,440 |
| `Uno.UI.dll` | 12,082,640 |
| `Uno.Gallery.dll` | 10,477,056 |
| `System.Private.Xml.dll` | 7,788,328 |
| `coreclr.dll` | 4,614,440 |
| `Uno.WinRT.dll` | 4,430,288 |
| `libvlc/win-x86/plugins/access_output/libaccess_output_srt_plugin.dll` | 4,352,448 |
| `libvlc/win-x86/plugins/access/libaccess_srt_plugin.dll` | 4,352,448 |
| `libvlc/win-x64/plugins/access/libaccess_srt_plugin.dll` | 4,349,888 |
| `libvlc/win-x64/plugins/access_output/libaccess_output_srt_plugin.dll` | 4,348,864 |
| `Uno.UI.FluentTheme.dll` | 4,329,424 |
| `Assets/Videos/Getting_Started_with_Uno_Platform_for_Figma.mp4` | 3,887,290 |
| `libvlc/win-arm64/plugins/access_output/libaccess_output_srt_plugin.dll` | 3,806,120 |

</details>

## Gallery trimmed publish: attempts

Every attempt uses Gallery `e724bfda` and the `default` (D-10 trimmed Release) command:
`PublishTrimmed=true` (env) `dotnet publish Uno.Gallery/Uno.Gallery.csproj -c Release -f net10.0-desktop -p:TargetFrameworkOverride=net10.0-desktop -r win-x64 --self-contained -p:AfterTargetFrameworkInferenceTargets=baseline/frame-hook/BaselinePublish.props -o baseline/.work/out/gallery-default`,
plus the extra arguments in the table. Each one stopped in ILLink ("Optimizing assemblies for
size") of the **size** build, so the traced build was never reached. Records are in
`results.json` (`gallery-default.failure` and `previous_attempts`, which include every 60 s
sample); `.jsonl` samples are under `baseline/.work/attempts/` (not committed).

| # | Machine | Configuration (extra) | Uno.Sdk / Uno.WinUI | ILLink | Wall clock | ILLink CPU (s) | Peak working set | Outcome |
|---|---------|-----------------------|---------------------|--------|-----------:|---------------:|-----------------:|---------|
| 1 | 01-10 laptop | none | 7.0.0-dev.87 / 7.0.0-dev.2420 | 10.0.16 | 3 h 25 min 19 s | 12,270 | 24.67 GB | killed at the phase orchestrator's deadline |
| 2 | this machine | none (unmitigated) | 7.0.0-dev.87 / 7.0.0-dev.2420 | 10.0.16 | 52.7 min (3,162.5 s) | 3,095.4 | 7.67 GB | stalled; stopped early by owner decision after the diagnosis (cap was 90 min) |
| 3 | this machine | M1: `-p:BaselineILLinkPackVersion=11.0.1` | 7.0.0-dev.87 / 7.0.0-dev.2420 | 11.0.1 | 46.9 min (2,814 s) | 2,744.5 | 7.62 GB | stalled; stopped early by owner decision (cap 60 min) |
| 4 | this machine | M2: `-p:BaselineILLinkPackVersion=10.0.11` | 7.0.0-dev.87 / 7.0.0-dev.2420 | 10.0.11 | 8.2 min (493.9 s) | 459.9 | 3.22 GB | stalled; stopped early by owner decision (cap 60 min) |
| - | this machine | M3: `--disable-opt <step>` | - | - | - | - | - | skipped: the hot frames are in marking (`MarkStep`/`TypeMapInfo`), and no `--disable-opt` switch covers that step |
| 5 | this machine | Uno.Sdk 7.1.0-dev.74 (clone `global.json`; owner-authorized) | 7.1.0-dev.74 / (restore failed) | - | 10 s | - | - | restore error NU1605: package downgrade of `Uno.Core.Extensions.Disposables` 5.0.0-dev.34 (Gallery's central pin) vs >= 5.0.0 (`Uno.Material.WinUI` 9.1.0-dev.67) |
| 6 | this machine | Uno.Sdk 7.1.0-dev.74 + `-p:NoWarn=NU1605` (owner-authorized) | 7.1.0-dev.74 / 7.2.0-dev.280 | 10.0.16 | 60.1 min (3,608.8 s) | 3,599.1 | 13.27 GB | **60-min cap hit** (timeout) |

Attempts 5 and 6 run on a different Uno version and are **not directly comparable** to the
7.0.0-dev.87 rows (D-09/D-10). The only change is the global.json override and the NU1605
suppression; Gallery's sources are untouched. For comparison, each Chefs trimmed publish on
Uno 6.6 (ILLink 10.0.16, same SDK) finished within minutes. `gallery-aggressive` needs the
same ILLink pass, so it was not attempted.

### Diagnosis (ILLink CPU samples, this machine)

`dotnet-trace collect -p <illink pid> --profile dotnet-common,dotnet-sampled-thread-time --duration 00:03:00`, read with
`dotnet-trace report ... topN`. The traces stay in `baseline/.work/diag/` (not committed).

| Sample | Attempt | ILLink alive | Top exclusive frame | Hot path (inclusive) |
|--------|---------|-------------:|---------------------|----------------------|
| A | 2 (10.0.16) | ~600-780 s | `Monitor.Enter_Slowpath` **99.56%** | `MarkStep.MarkMethodBody` → `MarkType` → `MarkCustomAttributes` → `MarkGenericArguments` → `MarkMethodIfNeededByBaseMethod` → `TypeMapInfo.MapType` → `MapInterfaceMethodsInTypeHierarchy` → `FindAndAddDefaultInterfaceImplementations` |
| B | 2 (10.0.16) | ~2,400-2,580 s | `Monitor.Enter_Slowpath` **99.96%** | same frames |
| A | 6 (7.1-dev) | ~600-780 s | `Monitor.Enter_Slowpath` 49.92% (the other ~50% is the EventPipe callback of the trace session) | same frames |
| B | 6 (7.1-dev) | ~2,900-3,080 s (taken late; the 40-min trigger did not fire) | `Monitor.Enter_Slowpath` **99.15%** | same frames |

- **Stuck, not progressing.** Samples taken 25-40 minutes apart show the same frames, and
  the MSBuild stage never moves past "Optimizing assemblies for size". Effectively all CPU is
  in `Monitor.Enter_Slowpath`, called from
  `TypeMapInfo.FindAndAddDefaultInterfaceImplementations`: ILLink's default-interface-method
  mapping, inside the **marking** step. One core stays saturated (ILLink CPU seconds per wall
  second ≈ 1.0 in every attempt).
- **Known upstream:** [dotnet/runtime #136766](https://github.com/dotnet/runtime/issues/136766)
  "ILLink takes exponential time on deep interface hierarchies" (open), with fix
  [PR #136767](https://github.com/dotnet/runtime/pull/136767) "[ILLink] Avoid exponential
  walks over deep interface hierarchies" (open, unmerged as of 2026-12-15). The hot path here
  (`TypeMapInfo.MapInterfaceMethodsInTypeHierarchy` /
  `FindAndAddDefaultInterfaceImplementations`) is the walk that issue describes. The owner
  supplied the references; their state was checked with `gh api`.
- **Not an optimisation step**, so the `--disable-opt` rung (M3) does not apply.
- **Not ILLink-version specific:** 10.0.11, 10.0.16 and 11.0.1 behave the same.
- **Not Uno 7.0-dev specific:** Uno.Sdk 7.1.0-dev.74 (Uno.WinUI 7.2.0-dev.280) behaves the same.
  Chefs on Uno.Sdk 7.0.22 stalled the same way earlier (ADR 0001 addendum), while Chefs on
  Uno 6.6 trims in minutes.
- **Working set** grows in steps with long flat stretches between them: 1.7 → 3.2 → 4.7 →
  7.7 GB over 35 minutes in attempt 2 (about 9-11 GB/h on average), and 13.27 GB at 60 min in
  attempt 6. The 01-10 laptop reached 24.67 GB after 3 h 25 min. Growth is
  machine-dependent; the CPU profile is not.
- **Inputs:** 274 assemblies (`-a Uno.Gallery.dll EntryPoint` plus 273 `-reference`),
  `--trim-mode link`, `--action link`, `--keep-metadata all`, 24 `--feature` switches
  (including `Uno.UI.EnableDynamicDataTemplateUpdate false` and
  `System.Text.Json.JsonSerializer.IsReflectionEnabledByDefault false`).

### Earlier NETSDK1124 attempt (01-10)

An earlier attempt passed `PublishTrimmed=true` as a global `-p:` property and failed within
seconds with `NETSDK1124` ("Trimming assemblies requires .NET Core 3.0 or higher") on
`Uno.Gallery.SourceGenerators` (netstandard2.0). `run.ps1` now passes `PublishTrimmed` as an
environment variable and injects `frame-hook/BaselinePublish.props`, which turns it off for
.NETStandard projects only. The app is trimmed exactly as before.

## Owner escalation (TOOL-04, gap 1)

**Owner decision (2026-12-16):** option 1 accepted — Chefs on Uno 6.6 (`d3591606`) is the trimmed baseline; Gallery stays an untrimmed size ceiling only. Override recorded in `01-VERIFICATION.md`.

**What was tried:** the Gallery `default` trimmed publish ran 6 times on 2 machines (table
above): unmitigated, with ILLink 11.0.1 and 10.0.11 through `BaselineILLinkPackVersion`, and
(owner-authorized) with Uno.Sdk 7.1.0-dev.74. M3 (`--disable-opt`) does not apply.
**What stopped it:** every attempt that reached ILLink stalled in the same place: a
`Monitor.Enter_Slowpath` spin in `TypeMapInfo.FindAndAddDefaultInterfaceImplementations`
during marking. No configuration completed. Following the plan, nothing was retried,
gallery-aggressive was not started, and nothing was traced. The decision is the owner's:

1. **Accept the override** in `01-VERIFICATION.md`: Chefs on Uno 6.6 (`d3591606`) is the
   trimmed baseline, and Gallery stays an untrimmed ceiling only (the YAML override
   proposed in the verification report).
2. **Authorise one longer run.** Nothing in the evidence projects a finish time: the frames
   do not change and the 01-10 run went 3 h 25 min without output. On this machine
   (63.6 GB) the working set grows at about 9-13 GB/h, so a 4 h run would be expected to
   reach about 35-50 GB. A longer run tests whether it is merely slow, but it is the option
   least likely to complete.
3. **Authorise a trim-scope mitigation.** Each of these changes what "trimmed" means for
   Gallery. The diagnosis points at default-interface-method mapping over a large type
   graph, but it does not name one assembly. Candidates: `TrimMode=partial` (trims only
   assemblies that opt in), `TrimmerRootAssembly` for the assembly whose types are being
   mapped (finding it needs a deeper trace than `topN`), or
   `UnoXamlResourcesTrimming=false`.
4. **Re-pin Gallery** to its last commit before the Uno 7 migration: `1ee8365d`
   (2026-07-08, Uno.Sdk 6.5.29, the first parent of `4ac9bdf9` "Exploratory migration to
   Uno.Sdk 7.0.0-dev.37"). This also removes the Uno 6.6 vs 7.0 split with Chefs, but it
   changes the D-09 SHA and invalidates the gallery-untrimmed row, which would need to be
   re-measured.
5. **Track the upstream fix.** The issue is already reported:
   [dotnet/runtime #136766](https://github.com/dotnet/runtime/issues/136766), with fix
   [PR #136767](https://github.com/dotnet/runtime/pull/136767) open. Once an ILLink pack with
   the fix ships, run it through `-p:BaselineILLinkPackVersion=<ver>`, which keeps D-10
   semantics unchanged. This profile (the topN outputs and response file in
   `baseline/.work/diag/`) could be added to the issue as a second reproduction. This option
   can run alongside 1, 3 or 4.

Plan 01-16 (gallery-aggressive) is superseded by the owner decision above.

## Method

### Publish

`baseline/run.ps1 -App <chefs|gallery> -Config <default|aggressive|untrimmed> -Runs N [-Sha <sha>] [-Force]`
clones the app into `baseline/.work/<app>` (gitignored) at the pinned SHA. `-Sha` defaults
to the upstream HEAD from `git ls-remote`, resolved on first use and kept afterwards. The
script reads `Uno.Sdk` from the app's `global.json` and the `-desktop` TFM from its project.
It deletes the project's `bin/` and `obj/`, then publishes. Exact commands per cell are in
`results.json` (`publish_command`).

```
# Chefs (both cells were published this way)
dotnet publish Chefs/Chefs.csproj -c Release -f net10.0-desktop -p:TargetFrameworkOverride=net10.0-desktop -r win-x64 --self-contained -p:PublishTrimmed=true                                                     # default
dotnet publish Chefs/Chefs.csproj -c Release -f net10.0-desktop -p:TargetFrameworkOverride=net10.0-desktop -r win-x64 --self-contained -p:PublishTrimmed=true -p:PublishSingleFile=true -p:PublishReadyToRun=false  # aggressive

# run.ps1 as committed now (needed for Gallery, equivalent for Chefs, which has no .NETStandard references)
PublishTrimmed=true dotnet publish <project> -c Release -f <tfm> -p:TargetFrameworkOverride=<tfm> -r win-x64 --self-contained -p:AfterTargetFrameworkInferenceTargets=baseline/frame-hook/BaselinePublish.props [-p:PublishSingleFile=true -p:PublishReadyToRun=false]

# Gallery fallback (size ceiling)
dotnet publish Uno.Gallery/Uno.Gallery.csproj -c Release -f net10.0-desktop -p:TargetFrameworkOverride=net10.0-desktop -r win-x64 --self-contained -p:AfterTargetFrameworkInferenceTargets=baseline/frame-hook/BaselinePublish.props -p:PublishTrimmed=false -p:PublishSingleFile=false -p:PublishReadyToRun=false
```

**Sizes come from that unmodified publish output:** the byte total of every file under the
output directory, and a `Compress-Archive -CompressionLevel Optimal` zip of it. Nothing is
removed.

**One build per cell, bounded publishes.** After each successful publish `run.ps1` writes a
stamp next to the output directory (`baseline/.work/out/<app>-<config>[-traced].stamp.json`:
app SHA, .NET SDK, the full publish argument list, finish time and publish stats). A cached
publish is reused only when its stamp matches the current SHA, SDK and arguments. When either
publish is redone (`-Force`, a new SHA, a new SDK, changed arguments) or the stored cell was
measured at another SHA or SDK, the cell's earlier runs and its `traces/<app>-<config>-*`
files are discarded instead of appended to (WR-09); every run records `app_sha`,
`dotnet_sdk` and `traced_publish_utc`. Each `dotnet publish` runs with
`--disable-build-servers` and an MSBuild file log, and is sampled (elapsed, stage, ILLink CPU
and working set) into `baseline/.work/attempts/<app>-<config>-<size|traced>-<utc>.jsonl`.
When a cap is hit the whole process tree is killed (`taskkill /T /F`, plus any ILLink for this
app), and the cell is written with `status: not_completed` and a `failure` record holding
the reason (`timeout`, `memory_cap` or `exit <code>`), the last stage, ILLink CPU/memory and
every sample (`%USERPROFILE%` replaces the local profile path). A cell that already holds
measured runs is never overwritten by a failure; the samples stay in `baseline/.work` only.
A successful write sets `status: measured`, drops `failure`, and moves any earlier failure
into `previous_attempts`.

| Parameter | Default | Meaning |
|-----------|---------|---------|
| `-PublishTimeoutMinutes` | 120 | wall-clock cap per publish (reason `timeout`) |
| `-PublishMaxWorkingSetGB` | 32 | ILLink working-set cap (reason `memory_cap`) |
| `-SampleSeconds` | 60 | sampling interval |
| `-ExtraPublishArgs` | none | appended to the config flags; part of the stamp, `publish_flags`, `publish_command` and `extra_publish_args` |

`baseline/smoke.ps1` checks all of this end to end on `chefs-untrimmed` (timeout record,
publish, append, forced reset) and restores `results.json` afterwards.

### Traced build (differs from the measured build)

Traced runs use a **separate publish** into `baseline/.work/out/<app>-<config>-traced`, with
the same flags plus:

| Addition | Why |
|----------|-----|
| `-p:StartupHookSupport=true` | trimming disables `DOTNET_STARTUP_HOOKS` by default |
| `-p:EventSourceSupport=true` | trimming makes user `EventSource`s no-ops by default |
| `-p:CustomAfterMicrosoftCommonTargets=baseline/frame-hook/Traced.targets` | roots the four reference facades the external hook binds to (`System.Runtime`, `System.Threading`, `System.Threading.Thread`, `System.Diagnostics.Tracing`) and an ILLink descriptor (`Traced.Descriptor.xml`) that keeps the CoreLib types the hook calls. Trimming otherwise removes them (observed: `netstandard` facade missing, then `Environment.get_NewLine` missing). No effect on the untrimmed build |

The app source is never modified. Every publish starts from a clean `bin/`/`obj/`: feature
switches are substituted at ILLink time and ILLink is incremental, so a traced publish run
after a size publish otherwise reuses the old trim (observed: the EventSource stayed a no-op).

### Frame events (assumption A9 held)

`frame-hook/` is an external `DOTNET_STARTUP_HOOKS` assembly with no compile reference to Uno.
It polls (background thread) for `Microsoft.UI.Xaml.Application.Current`, then queues a
subscription to `CompositionTarget.Rendering` onto Uno's UI thread through
`NativeDispatcher.Main.Enqueue(..., High)`. The `Rendering` add accessor requires the UI
thread. Each raise emits an EventSource `Uno-Baseline` event: `FirstFrame` (ID 1) once, then
`Frame` (ID 2). `CompositionTarget.Rendering` **does fire on Uno Skia Desktop** (A9 held), so
no CPU-sample fallback was needed. Setting `UNO_BASELINE_HOOK_LOG=<file>` makes the hook log
its own progress to a file (diagnostics only; unset in all measured runs).

Consequences, stated so the numbers are read correctly:

- Subscribing to `Rendering` makes Uno render continuously (as in WinUI), so the frame
  interval is the steady-state render-loop cadence while the app sits on its first page, not
  the cadence of an idle app.
- `FirstFrame` is the first `Rendering` raise after the subscription is attached. Uno records
  frames on the UI thread, which is busy with the app's startup work item until the
  subscription runs (it is queued at High priority as soon as `Application.Current` is set).
  `subscribe_queued_ms` and `subscribed_ms` in `results.json` record both moments per run.
  The gap from `subscribed_ms` to `first_frame_ms` is 215-268 ms for Chefs runs 2-5 (both
  configs), and 930-1,125 ms for Gallery runs 2-5.

### Trace capture (D-17)

```
DOTNET_STARTUP_HOOKS=<hook dll> dotnet-trace collect <providers> --duration 00:00:20 -o baseline/traces/<app>-<config>-<n>.nettrace -- <traced exe>
dotnet-trace convert --format Speedscope -o baseline/traces/<app>-<config>-<n> <nettrace>
```

- Run 1 of each cell: `--profile dotnet-common,dotnet-sampled-thread-time --providers Uno-Baseline`
  (the CPU-sampling run). dotnet-trace 10 renamed `cpu-sampling` to `dotnet-sampled-thread-time`
  for EventPipe `collect` on Windows; `cpu-sampling` is now Linux `collect-linux` only.
- Runs 2..5: `--providers Microsoft-Windows-DotNETRuntime:0x10000:Informational,Uno-Baseline`.

`analyze.cs` (file-based app, `Microsoft.Diagnostics.Tracing.TraceEvent` 4.0.2, first-party
Microsoft package, recorded per D-15) reads each trace:

- **First frame (ms):** from the earliest event the process emitted in the trace to `FirstFrame`.
  dotnet-trace enables the session before the process resumes, so that earliest event is the
  first runtime event of the process, not the OS process-creation instant.
- **Frame interval:** nearest-rank p50/p95 and the max of the deltas between consecutive
  `Frame` events over the rest of the 20 s window.

### Cold vs warm

Every run here is **warm**: the machine was not rebooted and the standby list was not flushed
before any run. Run 1 (the first run after publish, also the CPU-sampling run) is reported
separately from runs 2..5. Runs were taken on one developer laptop with the machine otherwise
idle. Spread observed within a cell (runs 2-5): Chefs first frame 1,230-1,560 ms (default) and
1,287-1,328 ms (aggressive), Gallery 2,214-2,596 ms. No cross-session repeat was taken.

## Provenance

The cells were measured on two machines. **Sizes compare across machines; timings
(first frame, frame interval, ILLink wall clock and memory) do not.**

01-10 laptop (plan 01-10):

| Field | Value |
|-------|-------|
| CPU | 12th Gen Intel(R) Core(TM) i7-12800H |
| OS | Microsoft Windows 11 Pro 10.0.26300 |
| Cells | `chefs-default`, `chefs-aggressive`, `gallery-untrimmed` (measured); Gallery trimmed attempt 1 |
| .NET SDK | 11.0.101 (`global.json` of this repo; neither app's `global.json` pins an SDK) |
| ILLink | `microsoft.net.illink.tasks` 10.0.16 |
| dotnet-trace | 10.0.750501 |
| Measured | 2026-12-15 |

Gap-closure machine (plan 01-15):

| Field | Value |
|-------|-------|
| CPU | AMD EPYC 4244P 6-Core Processor |
| OS | Microsoft Windows 11 Enterprise 10.0.26300 |
| RAM | 63.6 GB |
| Cells | `gallery-default` (Gallery trimmed attempts 2-6, not completed); `gallery-aggressive` not attempted — plan 01-16 superseded by the owner decision (option 1, 2026-12-16) |
| .NET SDK | 11.0.101 |
| ILLink | 10.0.16 (default), 11.0.1 and 10.0.11 (overrides, attempts 3-4) |
| dotnet-trace | 10.0.750501 |
| Measured | 2026-12-15 |

### Chefs

| Field | Value |
|-------|-------|
| Repo | https://github.com/unoplatform/uno.chefs |
| SHA | `d3591606dae2e5f4892ab4872a8dd94c2fc9e211` (upstream HEAD on 2026-12-15; committed 2026-10-28) |
| Uno.Sdk | 6.6.42 (app `global.json`) |
| Uno.WinUI | 6.6.184 (resolved, `Chefs.deps.json`) |
| SkiaSharp | 3.119.2 (resolved) |
| HarfBuzzSharp | 8.3.1.2 (resolved) |
| TFM | `net10.0-desktop` |

The local clone `X:\src\uno.chefs` (`06f4f804`, Uno.Sdk 6.4.53, `net9.0-desktop`) was **not**
measured (Pitfall G).

### Gallery

| Field | Value |
|-------|-------|
| Repo | https://github.com/unoplatform/uno.gallery |
| SHA | `e724bfda8d59ac72398d6bfb7865d0e298e21354` (upstream HEAD on 2026-12-15; committed 2026-10-23) |
| Uno.Sdk | **7.0.0-dev.87** (app `global.json`; a prerelease SDK) |
| Uno.WinUI | 7.0.0-dev.2420 (resolved, `Uno.Gallery.deps.json`) |
| SkiaSharp | 4.151.1 (resolved) |
| HarfBuzzSharp | 14.2.1.1 (resolved) |
| TFM | `net10.0-desktop` |
| Measured configurations | `untrimmed` only (fallback, 01-10 laptop); `default` not completed (6 attempts on 2 machines, ILLink stall, owner override accepted 2026-12-16); `aggressive` not attempted (owner override: Gallery stays an untrimmed ceiling only) |

The local clone `X:\src\uno.gallery` (`54a08b15`, Uno.Sdk 6.5.29) was **not** measured.

**Owner sign-off (D-09, confirmed 2026-12-16):** the two apps sit on different Uno generations (Chefs on
stable 6.6, Gallery on a 7.0 prerelease) and different SkiaSharp majors (3.119 vs 4.151).
Accepting upstream HEAD as "the baseline" means accepting that split. The owner accepted the
Uno 6.6 vs 7.0-dev split by accepting option 1 on 2026-12-16, and confirmed the two-machine
provenance on 2026-12-16 (the 01-10 laptop for Chefs and gallery-untrimmed; the AMD EPYC
gap-closure machine for the Gallery trimmed attempts — see the tables above; sizes compare
across machines, timings do not). No ILLink mitigation was adopted, because none completed.
The owner-authorized Uno.Sdk 7.1.0-dev.74 attempts do not change the Gallery pin. The Gallery
trimmed decision is in [Owner escalation](#owner-escalation-tool-04-gap-1).

## Phase 7 stress record

`baseline/stress-07.json` is the SC3 stress record (D-11), written by
`cargo run -p uno-host-headless --release --bin stress -- --record baseline/stress-07.json`.
It is **informational only (D-12)**: no CI step reads it, no threshold gates it, and it makes no
speed or size claim.

**What was measured.** Four pages from one builder (`uno_host_headless::stress_page`): 100,000
strings in an `ItemsControl` with an `ItemsStackPanel`, and in an `ItemsRepeater` with
`StackLayout`, `UniformGridLayout` and `FlowLayout`, each item a 30 px Border with a bound
TextBlock, inside a vertical ScrollViewer in a 400 x 400 DIP headless host at scale 1. The
scripted scroll is 120 frames of `ChangeView` (no animation) that sweep the list top to bottom
(about 1/120 of the extent per frame, so every frame replaces the whole realized window), each
frame pumped, laid out and replayed into the software raster target on the fake clock. Per
layout the record holds:

- `frame_p50_median_ms`, `frame_p95_median_ms`, `frame_max_ms`: wall-clock time per scripted
  frame (`ChangeView` + `run_until_idle`), one run, so p50/p95 are over the 120 frames of that
  run rather than a median over runs; the key names match `baseline/results.json`.
- `peak_alloc_bytes`: the counting global allocator's peak while building and scrolling the page
  (the 100k item strings included).
- `live_containers`: children of the items host after the scroll (realized plus recycle pool).
- `live_objects`: `uno_base::live_objects()` after the scroll.

The record also carries `commit` (the `HEAD` the binary ran on), `profile`, `os` and `cpu`.

**No comparison exists yet.** Phase 1 recorded no list-scroll or memory scenario for Chefs or
Gallery (see [Results](#results)), so these numbers have no Uno counterpart and none is invented
here (D-21). Before any comparison, an Uno C# counterpart page (100,000 items in an
`ItemsStackPanel` and in an `ItemsRepeater` with the same three layouts, same viewport and item
template) must be built and measured with `baseline/run.ps1` on the same machine.

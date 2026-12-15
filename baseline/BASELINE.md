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

## Results

| App | Config | Publish bytes | Zip bytes | First frame, run 1 (ms) | First frame, runs 2-5 median [min-max] (ms) | Frame interval p50 / p95 / max (ms) | Runs |
|-----|--------|--------------:|----------:|------------------------:|--------------------------------------------:|------------------------------------:|-----:|
| chefs | default | 560,760,543 | 286,657,096 | 1,708.7 | n/a (1 run) | 31.4 / 32.8 / 345.3 | 1, warm |

## Method

### Publish

`baseline/run.ps1 -App <chefs|gallery> -Config <default|aggressive> -Runs N [-Sha <sha>] [-Force]`
clones the app into `baseline/.work/<app>` (gitignored) at the pinned SHA. `-Sha` defaults
to the upstream HEAD from `git ls-remote`, resolved on first use and kept afterwards. The
script reads `Uno.Sdk` from the app's `global.json` and the `-desktop` TFM from its project.
It deletes the project's `bin/` and `obj/`, then publishes:

```
dotnet publish <project> -c Release -f <tfm> -p:TargetFrameworkOverride=<tfm> -r win-x64 --self-contained -p:PublishTrimmed=true                                                     # default
dotnet publish <project> -c Release -f <tfm> -p:TargetFrameworkOverride=<tfm> -r win-x64 --self-contained -p:PublishTrimmed=true -p:PublishSingleFile=true -p:PublishReadyToRun=false  # aggressive
```

**Sizes come from that unmodified publish output:** the byte total of every file under the
output directory, and a `Compress-Archive -CompressionLevel Optimal` zip of it. Output
includes whatever the app's own publish emits; for Chefs that includes `libSkiaSharp.pdb`
(83.8 MB) and LibVLC plugins for x86 and arm64 next to x64. Nothing is removed.

### Traced build (differs from the measured build)

Traced runs use a **separate publish** into `baseline/.work/out/<app>-<config>-traced`, with
the same flags plus:

| Addition | Why |
|----------|-----|
| `-p:StartupHookSupport=true` | trimming disables `DOTNET_STARTUP_HOOKS` by default |
| `-p:EventSourceSupport=true` | trimming makes user `EventSource`s no-ops by default |
| `-p:CustomAfterMicrosoftCommonTargets=baseline/frame-hook/Traced.targets` | roots the four reference facades the external hook binds to (`System.Runtime`, `System.Threading`, `System.Threading.Thread`, `System.Diagnostics.Tracing`) and an ILLink descriptor (`Traced.Descriptor.xml`) that keeps the CoreLib types the hook calls. Trimming otherwise removes them (observed: `netstandard` facade missing, then `Environment.get_NewLine` missing) |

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
no CPU-sample fallback was needed.

Consequences, stated so the numbers are read correctly:

- Subscribing to `Rendering` makes Uno render continuously (as in WinUI), so the frame
  interval is the steady-state render-loop cadence while the app sits on its first page, not
  the cadence of an idle app.
- `FirstFrame` is the first `Rendering` raise after the subscription is attached. Uno records
  frames on the UI thread, which is busy with the app's startup work item until the
  subscription runs. `subscribe_queued_ms`/`subscribed_ms` in `results.json` record both
  moments, so the gap to `FirstFrame` is visible per run.

### Trace capture (D-17)

```
DOTNET_STARTUP_HOOKS=<hook dll> dotnet-trace collect <providers> --duration 00:00:20 -o baseline/traces/<app>-<config>-<n>.nettrace -- <traced exe>
dotnet-trace convert --format Speedscope -o baseline/traces/<app>-<config>-<n> <nettrace>
```

- Run 1 of each cell: `--profile dotnet-common,dotnet-sampled-thread-time --providers Uno-Baseline`
  (the CPU-sampling run). dotnet-trace 10 renamed `cpu-sampling` to `dotnet-sampled-thread-time`
  for EventPipe `collect` on Windows; `cpu-sampling` is now Linux `collect-linux` only.
- Runs 2..N: `--providers Microsoft-Windows-DotNETRuntime:0x10000:Informational,Uno-Baseline`.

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
separately from runs 2..N.

## Provenance

### Chefs

| Field | Value |
|-------|-------|
| Repo | https://github.com/unoplatform/uno.chefs |
| SHA | `d3591606dae2e5f4892ab4872a8dd94c2fc9e211` (upstream HEAD on 2026-12-15) |
| Uno.Sdk | 6.6.42 (app `global.json`) |
| Uno.WinUI | 6.6.184 (resolved, `Chefs.deps.json`) |
| SkiaSharp | 3.119.2 (resolved) |
| HarfBuzzSharp | 8.3.1.2 (resolved) |
| TFM | `net10.0-desktop` |
| .NET SDK | 11.0.101 (`global.json` of this repo; the app's `global.json` pins only Uno.Sdk) |
| OS | Microsoft Windows 11 Pro 10.0.26300 |
| CPU | 12th Gen Intel(R) Core(TM) i7-12800H |
| dotnet-trace | 10.0.750501 |

The local clone `X:\src\uno.chefs` (`06f4f804`, Uno.Sdk 6.4.53, `net9.0-desktop`) was **not**
measured (Pitfall G).

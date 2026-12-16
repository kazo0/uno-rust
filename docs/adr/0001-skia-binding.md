# ADR 0001: Skia binding — libSkiaSharp's C API through `uno-skia-sys`

## Status

Accepted, 2026-12-15 (Phase 1 gate, plan 01-11). Evidence: SPIKE-01 (GO) and TOOL-06.

## Context

The port renders with Skia. Two bindings were on the table (STACK.md): the C API that `libSkiaSharp`
already exports, called from Rust, or upstream `skia-safe`. Only the C API shares one Skia instance with
SkiaSharp in the same process, which milestone two (the C# projection) and app-level Skia drawing
(`SKCanvasElement`-style) need, and it avoids a second ~19 MB `libSkiaSharp.a` in WebAssembly. Its
coverage of Uno's paint code was unverified (HANDOFF section 14), so ROADMAP made it a gate: a no-go swaps
the binding to `skia-safe` (D-06).

## Decision

Use libSkiaSharp's C API (mono/skia `include/c` plus `include/xamarin`) through the raw bindings crate
`crates/uno-skia-sys` (bindgen 0.73.2 output checked in, dynamic `libloading` resolution on desktop, plain
`extern "C"` for static links on WASM/iOS). The Rust side tracks libSkiaSharp **4.159.0**; Uno's own pin
(4.158.1) remains the reference renderer for the image diff. All `unsafe` stays behind the future safe
wrapper (`uno-skia`). `skia-safe` stays the documented fallback but is not built.

## Consequences

- One Skia in the process with SkiaSharp: canvas interop and GPU-context sharing with C# code stay possible
  in milestone two, and WASM carries one Skia archive.
- The binding is pinned to SkiaSharp's native releases, not Skia's monthly milestones; a bump is a header
  regeneration plus an export diff (4.158.1 → 4.159.0 added 35 mesh exports and removed none).
- `sk_compatpaint_*` and `sk_managedstream_*` come from `include/xamarin`; the port's own paint uses
  `sk_paint` directly.
- Callbacks that the C API takes (GL/Vulkan proc loaders, stream procs, pixel release procs) are plain
  function pointers, which fits the `extern "C" fn(ctx, ...)` ABI rule.
- Uno's pre-m88 SkSL effects (Contrast, LinearTransfer, GammaTransfer, CrossFade) do not compile on m158/m159;
  this is an Uno bug both bindings share, not a reason to switch. Phase 3 must port those effects in current SkSL.
- The image diff (TOOL-06) shows the C-API scene within 2/255 per channel of Uno's own render on all 45
  Uno-drawable cells.
- Uno 7 trimmed publishes stall in ILLink 10.0.16, so the TOOL-04 size baseline has trimmed numbers for
  Uno 6.6 only; see the addendum below. This does not affect the binding.

## Addendum 2026-12-15: Uno 7 trimming stalls in ILLink 10.0.16 (TOOL-04)

All three runs used ILLink 10.0.16, .NET SDK 11.0.101 and `net10.0-desktop`.

| Run | App | Uno.Sdk | Outcome |
|-----|-----|---------|---------|
| Observation 1 | Gallery `e724bfda` | 7.0.0-dev.87 | Killed after 3 h 25 min 19 s, 12,270 CPU-s, 24.67 GB, one core saturated, no output after "Optimizing assemblies for size" ([`baseline/BASELINE.md`](../../baseline/BASELINE.md), "Gallery trimmed publish: not completed") |
| Observation 2 | Chefs `ff4a2a0f` (uno.chefs PR #1781) | 7.0.22 (stable) | Same stage after about 1 h, about 8 GB and growing; stopped ([`.planning/HANDOFF-MACHINE-MOVE.md`](../../.planning/HANDOFF-MACHINE-MOVE.md)) |
| Control | Chefs `d3591606` | 6.6.42 | Both trimmed publishes finished within minutes |

2026-12-15 (gap closure, plan 01-15): re-attempted Gallery `e724bfda` on a second machine (AMD EPYC
4244P, 63.6 GB) as bounded runs. ILLink 10.0.16 unmitigated stalled (52.7 min, 7.67 GB, stopped by the
owner), and so did ILLink 11.0.1 (46.9 min, 7.62 GB) and 10.0.11 (8.2 min, 3.22 GB). The owner-authorized
Uno.Sdk 7.1.0-dev.74 (Uno.WinUI 7.2.0-dev.280) run hit its 60-min cap at 13.27 GB. The hot ILLink step is
marking: `TypeMapInfo.FindAndAddDefaultInterfaceImplementations` spinning in `Monitor.Enter_Slowpath`
(99%+ of samples). That is [dotnet/runtime #136766](https://github.com/dotnet/runtime/issues/136766),
with fix PR #136767 open. Nothing completed; the owner accepted the override (option 1, 2026-12-16: Chefs on Uno 6.6
is the trimmed baseline, Gallery an untrimmed ceiling only; `baseline/BASELINE.md`, "Owner
escalation").

The stall follows Uno 7 with ILLink 10.0.16, not the prerelease SDK (this answers the prerelease
hypothesis in 01-10-SUMMARY Open Question 1); the cause inside Uno 7 is not identified yet. Until a Uno 7
trimmed publish completes, trimmed sizes exist only for Uno 6.6 (Chefs), and Gallery's untrimmed row is an
upper bound only; the gap-closure re-attempt is tracked in `baseline/BASELINE.md`.

This finding does not change the Decision above (it concerns trimming the measured .NET apps, not the Rust
Skia binding); it is recorded here because ADR 0001 is where the size-related findings of the gate live.

## Evidence

- [`spikes/s01-skia-capi/README.md`](../../spikes/s01-skia-capi/README.md) (verdict, counts, findings) and
  [`spikes/s01-skia-capi/evidence/`](../../spikes/s01-skia-capi/evidence/) (`coverage.md`: 372 members, 252 C
  functions, 0 missing exports in either version; `exports-4.158.1.txt`, `exports-4.159.0.txt`; `scene.png`).
- [`spikes/s01-skia-capi/SCENE.md`](../../spikes/s01-skia-capi/SCENE.md): 46 cells, 0 NOT-DRAWABLE.
- [`tests/golden/s01-scene.json`](../../tests/golden/s01-scene.json) and
  [`image-diff-policy.toml`](../../image-diff-policy.toml): pixel comparison against Uno.
- [`crates/uno-skia-sys/HEADERS.md`](../../crates/uno-skia-sys/HEADERS.md): binding provenance.
- [`SPIKE-REPORT.md`](../../SPIKE-REPORT.md), row SPIKE-01.

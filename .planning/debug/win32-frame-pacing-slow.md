---
status: diagnosed
trigger: "win32-frame-pacing-slow: Present interval tracks the display refresh (UAT test 3) — software context intervals 37-74 ms (~20 fps), jittery"
created: 2026-12-16
updated: 2026-12-16
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: diagnosed
---

## Current Focus

hypothesis: CONFIRMED — not a pacing-logic defect. Two environment factors: (1) the session is RDP, where DWM composes at ~32 Hz, so DwmFlush cadence is 31.25 ms and 16.7 ms cannot be reached; (2) the debug build's UI-thread present_rgba (~8 ms idle) is CPU-starved under machine load and stretches to 44-130 ms, giving the 42-74 ms jitter seen in UAT. Release under the same load holds 31.25 ms.
bug_class: Bohrbug (deterministic given environment: RDP + debug + CPU contention)
next_action: return ROOT CAUSE FOUND (diagnose-only)

reasoning_checkpoint:
  hypothesis: "Intervals = max(DWM composition period, serial per-frame work). On this RDP session the composition period is 31.25 ms; UAT's 42-74 ms came from the debug-build UI-thread pixel conversion/present being starved of CPU."
  confirming_evidence:
    - "Bare DwmFlush loop with zero work: p50 31.26 ms (idle) and 31.25 ms (12 cores saturated)"
    - "scene idle: debug and release both p50 31.2 ms, mean 31.25 ms, 4 runs each"
    - "scene debug under 12-core load: interval p50 68.8 / p90 109 ms, present_ms p50 44 ms (vs 8.2 idle); release under same load: interval p50 31.21, present_ms 1.2"
  falsification_test: "Release build under load also slow, or bare DwmFlush much faster than 31 ms, or idle debug run slow — none observed"
  fix_rationale: "n/a (diagnose-only); no pacing defect to fix"
  blind_spots: "UAT-time machine load not recorded; not tested on a physical console session at 60 Hz (expected ~16.7 ms since total work is ~10 ms debug / ~2.6 ms release)"
  candidate_causes:
    - "environment: RDP compositor 32 Hz (confirmed)"
    - "environment: CPU contention at UAT time (reproduced)"
    - "code: debug-unoptimized per-pixel RGBA->0RGB loop on UI thread (amplifier, ~8x slower than release)"
    - "code: pacing logic double wait / timer / round-trip (eliminated)"
  and_gate: "yes — 42-74 ms needs RDP 32 Hz cadence AND debug build AND CPU contention; any one alone gives 31.25 ms (RDP) or ~16.7 ms (console)"

## Symptoms

expected: `cargo run -p uno-host-win32 --example scene -- --frames 300` (software, continuous, log_presents) prints interval_ms close to 1000/refresh (~16.7 at 60 Hz) with only occasional outliers.
actual: frames 279-300 intervals 37.30-74.19 ms, mostly 42-57 ms (~20 fps), jittery.
errors: none
reproduction: UAT test 3; this dev machine, debug build. Session exposes only Microsoft GDI Generic OpenGL 1.1 (possible RDP).
started: discovered during UAT

## Eliminated

- hypothesis: pacing logic double-waits (DwmFlush plus timer/sleep) or waits on a coarse 15.6 ms timer
  evidence: RenderPacer sleeps only after DwmFlush failure (never failed: flush_ms is the remainder of the 31.25 ms period, no degradation); interval == bare DwmFlush cadence exactly (mean 31.25 both)
  timestamp: 2026-12-16
- hypothesis: UI-thread round-trip before requesting the next frame adds a vblank
  evidence: idle total serial work is 10 ms debug / 2.6 ms release, well inside one 31.25 ms period; intervals do not exceed the DwmFlush cadence when idle
  timestamp: 2026-12-16
- hypothesis: debug build alone causes the slowdown
  evidence: idle debug == idle release (p50 31.2 ms)
  timestamp: 2026-12-16

## Evidence

- timestamp: 2026-12-16
  checked: render_thread.rs run_job, surfaces.rs RasterTarget, host.rs on_presented/redraw
  found: serial pipeline: UI commit -> replay -> read_pixels -> DwmFlush -> notify -> UI request_redraw + per-pixel RGBA->0RGB + softbuffer present -> next commit. One frame in flight. Single DwmFlush per frame; sleep only on failure.
  implication: interval = max(composition period, total work rounded up to compositions).
- timestamp: 2026-12-16
  checked: SESSIONNAME, query session, GetSystemMetrics(SM_REMOTESESSION), Win32_VideoController
  found: SESSIONNAME=RDP-Tcp#0, SM_REMOTESESSION=1, active session rdp-tcp#1; "Microsoft Remote Display Adapter" CurrentRefreshRate=32
  implication: remote session; DWM composes at ~32 Hz
- timestamp: 2026-12-16
  checked: DwmGetCompositionTimingInfo + 120x bare DwmFlush loop (PowerShell/C#)
  found: DwmGetCompositionTimingInfo hr=0x88980090 (unavailable in session); bare DwmFlush intervals min 30.56 p50 31.26 max 32.11
  implication: floor for any DwmFlush-paced host here is 31.25 ms; 16.7 ms unreachable in this session
- timestamp: 2026-12-16
  checked: scene --frames 300, debug and release, 4 runs each, idle machine (last 250 intervals)
  found: all runs p50 31.2-31.3, mean 31.25, max <= 34.6
  implication: host tracks the compositor exactly; debug vs release makes no difference when idle
- timestamp: 2026-12-16
  checked: local (reverted, uncommitted) per-stage timing, idle, window 1120x700 px
  found: debug work_ms (resize+replay+readback) 1.5, present_ms (UI convert+softbuffer) 8.2, flush_ms 21.2; release work 1.5, present 1.0, flush 28.5; commit <0.05
  implication: no double wait; DwmFlush absorbs the remainder of the period
- timestamp: 2026-12-16
  checked: same, with 12 busy-loop processes saturating 12 cores
  found: bare DwmFlush p50 31.25 (unaffected). Debug scene interval p50 68.8 p90 109 max 152; present_ms p50 44 max 132. Release scene interval p50 31.21 max 34.6; present_ms 1.2
  implication: reproduces UAT's 42-74 ms jitter: debug UI-thread present starved under contention. Release immune.

## Resolution

root_cause: Not a pacing defect. Environment: RDP session (SM_REMOTESESSION=1, Remote Display Adapter at 32 Hz) caps DWM composition and DwmFlush cadence at 31.25 ms; AND the debug build's UI-thread present_rgba (unoptimized per-pixel RGBA->0RGB loop + softbuffer present, ~8 ms idle) stretches to 44-130 ms when the CPU is contended, adding whole composition periods and jitter (42-74 ms observed in UAT).
fix:
verification:
files_changed: []

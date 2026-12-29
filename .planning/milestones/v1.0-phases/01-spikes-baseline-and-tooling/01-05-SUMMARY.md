---
phase: 01-spikes-baseline-and-tooling
plan: 05
subsystem: host
tags: [rust, winit, softbuffer, windows-sys, pump-contract, modal-loop, spike]

requires:
  - phase: 01-01
    provides: "uno-rust repo, pinned toolchain, standalone-workspace rule for spikes/crates"
provides:
  - "crates/uno-host: HostCallbacks, Dispatcher (init/pump/next_wake/poster/add_timer), Poster::post, PumpResult, TimerCtx"
  - "spikes/s04-winit-pump: winit 0.30.13 host with --frames, --workaround none|paint|settimer, --auto-resize, --auto-caption-hold, --log"
  - "SPIKE-04 verdict PROVEN with SetTimer thread-timer workaround as the Windows host deviation"
affects: [phase-02, phase-03, uno-host, uno-host-winit]

tech-stack:
  added: [winit 0.30.13, softbuffer 0.4.8, windows-sys 0.101.0]
  patterns:
    - "Core takes time as an argument; host maps next_wake to Poll/WaitUntil/Wait"
    - "Cross-thread post = Mutex<VecDeque> + one wake per empty-to-non-empty transition"
    - "Windows host re-arms a NULL-hwnd SetTimer from next_wake after every pump (modal-loop survival)"

key-files:
  created:
    - X:/src/uno-rust/crates/uno-host/Cargo.toml
    - X:/src/uno-rust/crates/uno-host/Cargo.lock
    - X:/src/uno-rust/crates/uno-host/src/lib.rs
    - X:/src/uno-rust/spikes/s04-winit-pump/Cargo.toml
    - X:/src/uno-rust/spikes/s04-winit-pump/Cargo.lock
    - X:/src/uno-rust/spikes/s04-winit-pump/src/main.rs
    - X:/src/uno-rust/spikes/s04-winit-pump/run.ps1
    - X:/src/uno-rust/spikes/s04-winit-pump/README.md
    - X:/src/uno-rust/spikes/s04-winit-pump/evidence/pump.log
  modified: []

key-decisions:
  - "Windows modal-loop workaround is a thread timer (SetTimer hwnd=NULL) re-armed from next_wake; its TIMERPROC calls pump(now)"
  - "Workaround selection = cheapest passing (fewest pumps), not first passing: paint passes only by busy-painting (~33k pumps/run vs 1,088)"
  - "Modal bar excludes post-driven 'wake' pumps and requires >= half the 16 ms timer rate, because posted wakes alone made 'none' pass the plan's literal bar"
  - "winit 0.30.13 delivers EventLoopProxy user events, Resized and RedrawRequested inside the modal loop; only ControlFlow (new_events/about_to_wait) stalls"

requirements-completed: [SPIKE-04]

coverage:
  - id: D1
    description: "uno-host contract: timer due semantics, next_wake states, cross-thread post wakes once per transition, pump non-blocking"
    requirement: SPIKE-04
    verification:
      - kind: unit
        ref: "cargo test --manifest-path crates/uno-host/Cargo.toml (5 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "winit tracer animates purely through the contract"
    requirement: SPIKE-04
    verification:
      - kind: integration
        ref: "cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --frames 120 -> FRAMES=120 COUNTER=120 PUMPS=244"
        status: pass
    human_judgment: false
  - id: D3
    description: "pump survives 3 s drag-resize and 3 s title-bar hold with the settimer workaround"
    requirement: SPIKE-04
    verification:
      - kind: integration
        ref: "pwsh -File spikes/s04-winit-pump/run.ps1 -> exit 0, WINNER=settimer (evidence/pump.log)"
        status: pass
      - kind: manual
        ref: "human visual check of drag-resize/title-bar hold (plan human-check)"
        status: pass
        verified_by: "owner, 2026-12-15 — bar kept animating through 5 s drag-resize and 5 s title-bar hold"
    human_judgment: true

actuals:
  tokens: 23100
  tasks: 2
  commits: 2
plan_head_before: f753a0b878f6d8e2d960afd7dbdb98455a9575b0
plan_head_after: 065e0891f6ec64008918bc66b6f62502b707fff0

duration: 25min
completed: 2026-12-15
status: complete
---

# Phase 1 Plan 05: Tick-driven winit host (SPIKE-04) Summary

**A std-only `uno-host` pump contract drives a winit 0.30.13 + softbuffer host. Without a workaround, winit #3272 stalls the core timer during both drag-resize and title-bar hold (0 pumps per 100 ms). A Win32 thread `SetTimer` re-armed from `next_wake` keeps the counter at 91–95 % of its rate, with every post delivered. Verdict: PROVEN.**

## Performance

- **Duration:** about 25 min
- **Completed:** 2026-12-15T05:19Z
- **Tasks:** 2 of 2
- **Files:** 9 created in the code repo

## Accomplishments

- `crates/uno-host` (no dependencies) has 5 unit tests. Production code never spawns threads or reads a clock (the grep shows only test lines after `#[cfg(test)]`).
- Tracer: `--frames 120` printed `FRAMES=120 COUNTER=120 PUMPS=244`.
- Modal-loop measurement, automated with `SendInput` on the real desktop and recorded in `evidence/pump.log`:

| Workaround | resize min/100ms | resize counter (exp) | caption min/100ms | caption counter (exp) | posts delivered | Result |
|---|---|---|---|---|---|---|
| none | 0 | 56 (187) | 0 | 55 (188) | all | FAIL |
| paint | 154 | 188 | 156 | 187 | all | pass, ~33k pumps/run |
| settimer | 2 | 171 (188) | 3 | 179 (188) | all | pass, 1,088 pumps/run |

- `WINNER=settimer`, and `run.ps1` exits 0. The README records the verdict, the versions, the OS build (10.0.26300.10075), and the chosen deviation.

## Task Commits (worktree X:\src\uno-rust-wt\01-05, branch phase1/01-05)

1. **Task 1 (tracer): pump contract and winit tracer host:** `d887d74`. Tracer gate: verify re-run passed before expansion.
2. **Task 2: modal-loop measurement and workaround choice:** `065e089`

## Deviations from Plan

- **Executed in parallel lane:** code-repo worktree `X:\src\uno-rust-wt\01-05` on branch `phase1/01-05`; the orchestrator merges it to main.

**1. [Rule 1 - Bug] The plan's modal bar could not detect a stalled timer.**
- **Found during:** Task 2, on the first `none` run.
- **Issue:** the helper posts every 50 ms. Each post wakes the loop (proxy events are delivered inside the modal loop), so `none` showed 1 to 2 pumps per 100 ms and passed. Its timer was really at 30 % of its rate.
- **Fix:** per-100 ms buckets now exclude `wake`-source pumps, and the counter must advance at least half its expected tick count. The expected count is printed beside the measured one.
- **Commit:** `065e089`

**2. [Rule 1 - Correctness] Winner chosen as the cheapest passing workaround, not the first passing one.**
- RESEARCH order would pick `paint`, which passes only by re-requesting a paint whenever a timer exists. That means about 2,000 paints per second all the time, and 30 times the pumps of `settimer`. `run.ps1` sorts passing workarounds by total pumps. Both runs stay in the log.

**3. Resize automation route.** A real `SendInput` press on the bottom-right resize border enters the sizing loop directly, so `PostMessage(WM_SYSCOMMAND, SC_SIZE|WMSZ_BOTTOMRIGHT)` was not needed. The drag grows the window for 2 s and then holds still for 1 s, so pauses mid-drag are measured.

**4. Caption hold, "FRAMES_AT_NEW_SIZE".** A title-bar hold does not change the size, so for that interaction the value counts frames rendered during the hold. This is documented in the log header and the README.

**5. Files outside `files_modified`.** `crates/uno-host/Cargo.lock` and `spikes/s04-winit-pump/Cargo.lock` are committed, because threat T-01-SC requires committed lockfiles. Raw per-pump CSVs go to `spikes/s04-winit-pump/target/runs/`, which is gitignored and not committed.

---

**Total deviations:** 5 (2 auto-fixed under Rule 1, 3 documented choices). **Impact:** the bar is stricter than planned, and the verdict holds under the stricter bar.

## Findings Worth Carrying Forward

- winit 0.30.13 on Windows: `EventLoopProxy` user events, `Resized` and `RedrawRequested` all flow during the modal loop. Only `new_events` and `about_to_wait` stall, which means `ControlFlow` is ignored. RESEARCH expected posted events to stall too, and they did not.
- Assumption A8 holds: thread timers (`hwnd = NULL`) are dispatched inside the resize and move modal loops.
- `SetTimer` granularity (about 15.6 ms) costs 5–9 % of a 16 ms timer's ticks. A Phase 2/3 host that needs exact cadence should drive animation from `now_ns`, not from tick counts.

## Known Stubs

None.

## Issues Encountered

- **Human visual check: PASSED (2026-12-15, owner).** The owner ran `cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --workaround settimer`, drag-resized for 5 s and held the title bar for 5 s; the bar kept animating throughout. This closes the plan's human-check item. (The automated log independently shows frames presented at the new sizes, 640x400 → 880x560, during both interactions.)
- **Not measured:** window move with motion, the system menu, and holds on the caption buttons. These are the same modal-loop family.

## Next Phase Readiness

- `uno-host`'s contract is ready to fold into the workspace in Phase 2 (D-03).
- The Phase 3 winit host must carry the `SetTimer` deviation on Windows until winit fixes #3272 (0.32 milestone).

## Self-Check: PASSED

- Files exist: crates/uno-host/src/lib.rs, spikes/s04-winit-pump/{src/main.rs, run.ps1, README.md, evidence/pump.log}
- Commits on phase1/01-05: d887d74, 065e089 (both ancestors of HEAD 065e089)
- `grep -Eq "^Verdict: (PROVEN|REFUTED)" README.md` exits 0. The pump.log has sections for none, paint and settimer, plus `WINNER=settimer`, and every winner value is > 0.

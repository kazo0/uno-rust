---
phase: 10-webassembly-host
plan: 03
status: complete
subsystem: wasm-host
tags: [wasm, browser, dispatcher, pump, messagechannel, visibility, cdp]
requires:
  - phase: 10-webassembly-host
    provides: 10-01 frozen export contract v1, index.html slots, build.ps1 packages, test.mjs runner
provides:
  - apps/catalog/web/pump.js (coalesced MessageChannel turns, one replaceable deadline timeout, hidden-tab suspension and resume)
  - diagnostic-only pump probe exports in the catalog bridge (uno_probe_post/timer/stop/take)
  - tools/wasm/scenarios/pump.mjs (unit, post, deadline, visibility)
  - test.mjs scenario prepare() hook under the separate build bound
affects: [10-04, 10-05, 10-06]
tech-stack:
  added: []
  patterns: [deadline recheck after foreign module calls via a clamped drain(0), generation-checked timer and wake handles, window-capture visibility snapshots]
key-files:
  created:
    - apps/catalog/web/pump.js
    - tools/wasm/scenarios/pump.mjs
  modified:
    - apps/catalog/src/main.rs
    - apps/catalog/Cargo.toml
    - Cargo.lock
    - tools/wasm/build.ps1
    - tools/wasm/test.mjs
key-decisions:
  - pump.js never touches rAF; frame demand goes through unoHost.requestFrame (the surface's hook), so 10-02 keeps the only rAF owner.
  - The deadline is rechecked after every foreign module call (frame, resize, visibility, probe) with uno_drain(0); the host clamps the stale stamp to its last clock, so nothing becomes due inside that turn. No contract change was needed.
  - A hidden page cancels the timeout, invalidates any queued wake and drops signals; uno_visibility(1) on return raises wake and frame once, so late repeating timers fire once and one fresh frame is drawn.
  - Probe exports exist only in Diagnostic packages; build.ps1 rejects a Release glue that mentions uno_probe_.
requirements-completed: []
completed: 2026-12-21
duration: 27 min
actuals:
  tokens: 13700
  tasks: 2
  commits: 2
plan_head_before: 08c3c0b94ef42703d4851e98f698bc463e6c0559
plan_head_after: f4bfb00c
---

# Phase 10 Plan 03: Event-driven browser pump summary

**Posted work, timer deadlines and frame demand now reach the dispatcher as browser turns: one coalesced MessageChannel task, one replaceable generation-checked setTimeout and the surface's single rAF hook. An idle page does nothing, and a hidden tab resumes with one late tick and one fresh frame. This is proven in Chrome with a real second tab, plus a deterministic Node harness.**

Both task rows pass at `f4bfb00c`. APP-06 is not marked complete; 10-04 reruns this scenario after joining 10-02.

## Revision and commits

| Commit | Task | Message |
|---|---|---|
| `67ce094e` | 10-03-1 | feat(catalog): drive the dispatcher from browser turns with a coalesced pump |
| `f4bfb00c` | 10-03-2 | test(wasm): prove deadline replacement and real hidden-tab recovery in the pump scenario |

Base `08c3c0b9`. The final evidence below was rerun on a clean tree at `f4bfb00c`.

## Verification (final runs at f4bfb00c, Windows 11, Git Bash, Chrome headless=new)

Environment: `PATH="$HOME/.cargo/bin:$PATH"`. The worktree's `.cache/nuget` received the verified SkiaSharp WebAssembly 4.159.0 archive on the first build (owner-approved package, same SHA-256 as 10-01). The Desktop DLL for `uno-host-wasm`'s native test came from the main checkout's verified cache, as in 10-01.

| Row | Command | Exit | Elapsed | Result |
|---|---|---:|---:|---|
| 10-03-1 | `node tools/wasm/test.mjs pump --case post --timeout-ms 90000 && timeout -k 30s 1200s cargo test --locked -p uno-host -p uno-dispatch` | 0 | 162 s (post, incl. Diagnostic rebuild in `prepare`) + 8 s | `PUMP_OK assertions=20`; 36 tests passed |
| 10-03-2 | `node tools/wasm/test.mjs pump --timeout-ms 180000 && timeout -k 30s 1200s cargo xtask core-purity` | 0 | 5 s + 1 s | `PUMP_OK assertions=70`; core-purity clean |
| regression | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Release -TimeoutSec 1200 && node tools/wasm/test.mjs link --timeout-ms 90000` | 0 | 156 s + 2 s | `LINK_OK assertions=27`, with pump.js now staged in Release |
| quick | `UNO_SKIA_LIB=… timeout -k 30s 1200s cargo test --locked -p uno-host -p uno-dispatch -p uno-host-wasm` | 0 | <1 s (warm) | 41 passed |
| extra | `cargo clippy --locked -p catalog --all-targets -- -D warnings` (Desktop) | 0 | 26 s | clean |

- The quick row first failed with exit 101 because `UNO_SKIA_LIB` was unset and the worktree has no Desktop DLL (`LibraryLoad … libSkiaSharp not found`). That is an environment issue: it passed with the path set and no code changed.
- Release package: build `d40415a7…`, Wasm 10,964,743 bytes (identical size to 10-01, so no probe code). `optional_scripts: ["pump.js"]`, and `catalog.js` contains no `uno_probe`.
- Logs: `target/wasm/evidence/pump/` (`red-post.log`, `final-*.log`, `report.json`). Link evidence: `target/wasm/evidence/link/`.

Not run: the nightly clippy on the Emscripten target, because the `clippy` component is not installed for `nightly-2026-11-07` and no component was added. The probe code built without warnings in every Diagnostic link. Also not run: the full workspace test gate, Ubuntu, non-Chromium browsers and the `<human-check>` (see Outstanding).

### Task 10-03-1: post work and paint once

- **RED:** a Diagnostic build with the probe but without `pump.js` failed `package.pump_script`, because no pump slot was staged (`red-post.log`). This RED is shallow. It shows the scenario requires the slot, not a behavioural failure of the 10-01 defaults.
- **pump.js** replaces `wake`, `drain`, `schedule`, `dispatchSignals`, `onVisibility`, `start` and `teardown`. It leaves `requestFrame`, `frame` and `present` to the surface.
  - Every module call is followed by `dispatchSignals`. The FRAME bit goes to `requestFrame`. The WAKE bit queues one MessageChannel message, carrying a wake generation, and only when none is pending.
  - `wakeQueued` is cleared before the drain, so posts made by callbacks queue the next turn (a yield).
  - Without a WAKE bit, `recheck()` calls `uno_drain(0)`. The host clamps 0 to its last clock, so nothing new becomes due, and the call returns the current deadline.
  - Delay mapping: `0` means a turn. `>0` arms one `setTimeout(ceil(delay))`, capped at 2^31−1 and replacing the previous one. `-1` cancels. `-2` or any non-number cancels and logs.
  - The clock sample is validated (finite and ≥0) before the module is called.
- **Probe** (`apps/catalog/src/main.rs`, `browser-diagnostic` only). The exports are `uno_probe_post(first, count, nested)`, `uno_probe_timer(id, interval_ms, repeat)`, `uno_probe_stop(id)` and `uno_probe_take()`.
  - Ids travel as the `ctx` value and are never dereferenced. Inputs are range-checked: bursts are at most 1024, intervals are finite and at most 60 s, ids are at most `i32::MAX`.
  - The nested child toggles an indicator's width and colour in the diagnostic scene. That is a layout change, so the drain reports the content dirty.
- **Live post case** (build `061d0dc6…`):
  - `uno_probe_post(1, 32, 33)` runs nothing synchronously, and one wake is pending. Five extra `wake()` calls coalesce (queued +0, coalesced +5).
  - Turn #0 (a MessageChannel drain) runs exactly ids 1..32 in order. Turn #1 (the next drain) runs only 33.
  - Rechecks never run work. At most one rAF is ever outstanding.
  - A changed frame is presented: presented 1→2, readback hash `faf6b17e…`→`db289dab…`.
  - A 50 ms heartbeat timer keeps ticking throughout: 6 ticks before and 6 after, max gap 63 ms, at most once per call.
  - Control: the checker rejects a copy of the trace with id 5 duplicated (`DUPLICATE 5`).

### Task 10-03-2: deadlines and a real hidden tab

- **Unit case:** a Node `vm` runs the real `index.html` inline slots and `pump.js` against a scripted clock, setTimeout, MessageChannel and rAF, plus a JS model of the host drain contract. It makes 24 exact assertions:
  - start is idle (1 frame, 0 drains, nothing armed);
  - burst: queued 1, coalesced 5, two turns, one frame;
  - duplicate control;
  - at t0 a 100 ms timeout is armed, then replaced by 20 ms; the replaced generation is rejected;
  - the 20 ms timer runs at exactly t0+20 and re-arms 80;
  - cancel disarms; nothing runs at t0+100 or across the window to t0+500;
  - a stale sample clamps; NaN, −1 and ∞ are rejected before the module is called;
  - an early firing re-arms for the remaining 20 ms;
  - hide cancels everything; nothing runs while hidden, including posted work and signals;
  - resume gives one drain containing the posted item and exactly one late repeater tick, one frame, and a re-arm 100 ms ahead.
- **Live deadline case:**
  - A stale stamp (5 ms) returns idle with the clock clamped. NaN and −1 never reach the module.
  - A 30 ms timer armed afterwards is armed at 30 and fires after 31.3 ms (no regression).
  - The 100 ms timer is armed and then replaced by 20 ms (armed +1). The replaced generation is rejected with no drain.
  - The 20 ms tick runs once at 20.8 ms. A separate task cancels 100 at 20.8 ms, which disarms (`timer 0`, `timerMs −1`), and id 100 never runs.
  - A settled 515 ms window shows 0 module calls, 0 frames, 0 rAF requests, 0 pump turns, 0 drains and 0 rechecks.
- **Live visibility case:**
  - A 100 ms repeater runs. `Target.createTarget` foregrounds a real second tab, and the page receives `hidden`: timer cancelled, no pending wake.
  - While hidden, the device scale changes to 2. After 728 ms hidden (7 periods), `Page.bringToFront` delivers `visible`.
  - Between the edges there were 0 module calls, 0 frames, 0 rAF requests, 0 drains and 0 new timers.
  - The first resumed call (a drain) delivers exactly one late tick, with none replayed.
  - Exactly one resumed frame, `rafMax` 1, `resumes` 1.
  - The scale was rechecked: DPR 2 and frame width 2048.
  - Work posted after the return paints a changed frame.
- **Fix found while testing:** the first full run counted the resume's own rAF request as hidden-time work, because the snapshot listener ran after the page's handler. Edges are now snapshotted in a window capture listener (before the handler) as well as after it. The pump code did not change.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 3 - Blocking] The probe needs exports that only build.ps1 can list**
- **Issue:** the link's `-sEXPORTED_FUNCTIONS` comes from `build.ps1` and overrides rustc's list, so the catalog's diagnostic probe could not be called without a build-script change.
- **Fix:** add a `$DiagnosticExports` list (Diagnostic only). The Release check now also rejects `uno_probe_`.
- **Files:** `tools/wasm/build.ps1` (not in the plan's file list). **Commit:** `67ce094e`.

**2. [Rule 3 - Blocking] The catalog had no dispatcher dependency**
- **Fix:** an Emscripten-target `uno-dispatch.workspace = true` in `apps/catalog/Cargo.toml`. It is a workspace crate (D-10), not a new package. The Cargo.lock delta is one line (catalog's dependency list).
- **Commit:** `67ce094e`.

**3. [Rule 1 - Bug] test.mjs counted package builds against non-link scenario timeouts**
- **Issue:** the 10-01 runner added the build allowance only for `link`, so a stale Diagnostic package would have timed out a 90 s pump run, contrary to the runner contract ("`--timeout-ms` bounds the complete scenario after build").
- **Fix:** scenario modules may export `prepare(ctx)`, which runs before the scenario timer under the 1,200 s + 180 s build bound. The runner also passes `currentDigest`, `withTimeout` and `BUILD_S` to scenarios. The post run at `f4bfb00c` rebuilt the Diagnostic package inside `prepare` (162 s) and still passed under `--timeout-ms 90000`.
- **Files:** `tools/wasm/test.mjs`. **Commit:** `67ce094e`.

### Design choices within the plan's latitude

- **Commit split.** `pump.js` was written whole in task 1, including the hidden and resume logic task 2 names. Task 2's commit carries the scenario fix and the deadline and visibility evidence.
- **Deadline recheck.** Done with `uno_drain(0)` instead of a new export, so contract v1 is unchanged. That call is a no-op pump by construction, and the post case asserts that no recheck ever ran work.
- **Heartbeat.** The heartbeat is a dispatcher timer (50 ms repeating) running alongside the burst, not a JS interval, so it also proves timers and posts interleave.

## Findings for later plans

- **The dispatcher clock is stale between pumps (relevant to 10-04 input).** `add_timer` counts from the last pump time, so a timer started from an input handler after a long idle is already overdue. The probe and scenarios call `drain()` first. 10-04's input path should advance the clock (drain at the event's time) before routing, or accept that behaviour.
- **Hidden pages hold posted work until visible.** Posted work and timers wait while hidden. This matches "idle tabs do no work". If a later plan needs background progress (network completions), it must revisit this.
- **The surface must keep calling `unoHost.dispatchSignals()` after `uno_frame`.** The deadline recheck after frames depends on it (the 10-01 default does).

## Outstanding and not verified

- **`<human-check>`** (task 2): repeat hide/show while interacting with the final catalog and confirm focus, selection and one resumed animation stream. Not done; it needs 10-04 input and the 10-05 catalog. The automated visibility case covers the pump side only.
- **The 10-04 rerun of the full pump scenario** after joining 10-02's surface is required by the plan and not done here.
- **Linux/Ubuntu, Firefox and WebKit** were not run. Only Chrome headless=new on Windows (`Target.createTarget`/`Page.bringToFront` gave real `visibilitychange` events).
- **APP-06** is not marked complete.

## Known Stubs

None. The probe is feature-gated and absent from public packages by build-time check.

## Threat Flags

None beyond the plan's register. T-10-07 is mitigated by the coalesced wake flag, timer and wake generations, cancellation on hide and the 500 ms idle check. T-10-08 is mitigated by finite, nonnegative sample validation in JS before the module is called, Rust's clamp and the stale-sample and regression checks. T-10-SC: no package added.

## Self-Check: PASSED

- Created files exist: `apps/catalog/web/pump.js`, `tools/wasm/scenarios/pump.mjs`.
- Commits `67ce094e` and `f4bfb00c` are ancestors of HEAD (`git rev-list --count 08c3c0b9..f4bfb00c` = 2).

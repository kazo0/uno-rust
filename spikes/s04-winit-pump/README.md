# SPIKE-04: a tick-driven winit host survives resize and the Windows modal loop

## Question

Does a host driven only by `uno-host`'s `init` / `pump(now)` / `next_wake` /
`post` keep running during window drag-resize and a title-bar hold on Windows,
where the system modal loop is known to ignore winit's `ControlFlow`
([winit #3272](https://github.com/rust-windowing/winit/issues/3272))?

Verdict: PROVEN, with one documented host deviation: a Win32 thread timer
(`SetTimer(NULL, ...)`) that pumps the core.

## Commands

Run from the repo root on an unlocked interactive desktop. The automation moves
the real cursor, so do not touch the mouse while it runs, and never run it in CI.

```bash
cargo test --manifest-path crates/uno-host/Cargo.toml                          # 5 contract tests
cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --frames 120
#   -> FRAMES=120 COUNTER=120 PUMPS=244
pwsh -File spikes/s04-winit-pump/run.ps1                                        # -> WINNER=settimer, exit 0
```

`run.ps1` runs the host three times (`--workaround none|paint|settimer`, each
with `--auto-resize 3 --auto-caption-hold 3`). It writes `evidence/pump.log`
(per-100 ms pump counts per interaction, summary values, winner) and the raw
per-pump CSVs to `target/runs/<workaround>.csv`, which are not committed because
the `paint` run alone writes about 30,000 lines.

Versions: winit 0.30.13, softbuffer 0.4.8, windows-sys 0.101.0, Rust 1.100.1.
OS: Windows 11 Pro 10.0.26300.10075.

## How it is driven

- **Contract (`crates/uno-host`)**: std only, no dependencies, no threads, no
  clock reads. `HostCallbacks { ctx, wake, request_frame }` are `extern "C"` fn
  pointers. `Poster::post` is `Mutex<VecDeque>` and calls `wake` once per
  empty-to-non-empty transition.
- **Host**: `new_events` / `about_to_wait` / `user_event(Wake)` call `pump(now)`,
  and `next_wake` maps to `Poll`, `WaitUntil` or `Wait`. The `wake` callback
  sends `Wake` through the `EventLoopProxy`. A 16 ms core timer increments a
  counter and requests a frame. `RedrawRequested` draws a bar `counter % width`
  wide through softbuffer.
- **Automation (helper thread, `SendInput`)**:
  - Resize: press inside the bottom-right resize border, grow the window by
    240x160 px over 2 s, then hold still for 1 s. Real users pause mid-drag,
    and a pause is when the #3272 stall shows.
  - Caption: press on the title bar and hold for 3 s without moving.
  - During both, the helper posts work every 50 ms. The measured interval
    starts 100 ms after the press, so it covers the modal loop and not the
    entry into it.
  - The plan's `SC_SIZE` + `WM_SYSCOMMAND` route was not needed. A real
    `SendInput` press on the border enters the same sizing loop.

## Results (`evidence/pump.log`, 3 s per interaction)

Pumps per 100 ms exclude `wake` pumps; see "Bar tightened" below.

| Workaround | Interaction | Min pumps / 100 ms | Counter advance (expected) | Posts delivered / sent | Frames at new size | Result |
|---|---|---|---|---|---|---|
| none | resize | **0** | 56 (187) | 56 / 56 | 165 | FAIL |
| none | caption | **0** | 55 (188) | 55 / 55 | 55 | FAIL |
| paint | resize | 154 | 188 (188) | 50 / 50 | 6884 | pass |
| paint | caption | 156 | 187 (187) | 49 / 49 | 5800 | pass |
| settimer | resize | 2 | 171 (188) | 55 / 55 | 281 | pass |
| settimer | caption | 3 | 179 (188) | 51 / 51 | 179 | pass |

Total pumps per run (about 10 s): none 577, paint 33,061, settimer 1,088.
Three earlier runs gave the same picture: none always 0, settimer minimum 2 to 4.

For the caption hold, "frames at new size" is the number of frames rendered
during the hold, because the size does not change.

## Findings

1. **#3272 reproduces.** With no workaround, `new_events` and `about_to_wait`
   never run inside either modal loop: no `loop` pumps at all, so
   `ControlFlow::WaitUntil` is ignored. The 16 ms timer only advanced because
   the helper's posts woke the loop.
2. **Proxy user events are delivered during the modal loop on winit 0.30.13.**
   This contradicts RESEARCH, which expected posted events to arrive only after
   the interaction ends. Every post was delivered inside the interval in every
   run. `Resized` and `RedrawRequested` also keep flowing, so frames render at
   the new size even without a workaround.
3. **`paint` (WM_PAINT piggyback) passes, but only by spinning.** The core always
   has a timer, so a paint is always re-requested. That gives about 2,000
   paints per second inside and outside the modal loop, and 30 times the pumps
   of `settimer`. It is not acceptable as a host design.
4. **`settimer` passes at about the timer's own rate.** A thread timer
   (`hwnd = NULL`) is dispatched by any message loop, the system modal loops
   included, so assumption A8 holds. It is re-armed after every pump from
   `next_wake`. The counter keeps 89–95 % of its nominal rate; the loss comes
   from `SetTimer`'s roughly 15.6 ms granularity against a 16 ms interval.

## Chosen workaround (the host's documented deviation)

**`settimer`.** The Windows winit host arms a Win32 thread timer from
`next_wake` after every pump, and its `TIMERPROC` calls `pump(now)`. This is
the only Windows-specific code the host needs. The core contract is unchanged:
it still never owns a loop, a thread or a clock. Remove the workaround when
winit fixes #3272, planned for its 0.32 milestone.

### Selection rule deviates from RESEARCH

RESEARCH says "pick the first that passes", which in the order none, paint,
settimer would be `paint`. `run.ps1` instead picks the cheapest passing
workaround (fewest total pumps over the same run). The reason is finding 3:
`paint` passes the bar only by busy-painting.

### Bar tightened

The plan's bar was "pump calls per 100 ms > 0". With posts every 50 ms, `none`
met it through `wake` pumps alone while its timer ran at 30 % of its rate. The
first measured run did pass this way. The bar now:
- excludes `wake` pumps from the per-100 ms buckets;
- requires the counter to advance at least half its expected tick count.

## Not covered

- **Human visual check.** No one was at the machine. The automated log shows
  frames presented during both interactions at the measured sizes
  (640x400 → 880x560), but no human watched the bar animate. The
  `checkpoint:human-verify` in the plan is still open:
  run `cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --workaround settimer`,
  drag-resize for 5 s, then hold the title bar for 5 s.
- **Other platforms.** Only Windows was measured. macOS live-resize and
  X11/Wayland are later phases.
- **Not tested:** window move (dragging the title bar with motion), the system
  menu, and the minimise/maximise/close button press-and-hold loops. They are
  the same family of modal loop, but no measurement was taken.

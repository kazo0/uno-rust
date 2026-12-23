---
spike: 002
idea: ios-host
name: ios-uikit-host
type: comparison
validates: "Given a UIKit host, when touched, rotated and backgrounded in the simulator, then the catalog responds and survives"
verdict: VALIDATED
related: [001, 003]
tags: [ios, uikit, metal, input]
---

# Spike 002: UIKit host, CPU drawing and Metal

## What This Validates
A thin host is enough: `app/main.m` (window, display link, touches, rotation, lifecycle) over `app/src/lib.rs`, which runs the catalog's own `shell.rs`, `pages.rs` and `settings.rs`.

## Research
| Approach | Core change | Result |
|---|---|---|
| CPU raster copied to a layer | none | works; 13-23 ms per frame on an iPhone 14 |
| Metal through Ganesh | `uno-gfx-skia-metal.patch`, 101 added lines, one new file | works; 5-13 ms per frame. **Chosen** |
| OpenGL ES | not tried | deprecated by Apple |

## How to Run
```sh
app/build.sh sim|device raster|metal WORK_DIR SKIA_NUPKG_DIR   # metal patches a copy, never the checkout
app/sign-device.sh APP PROFILE IDENTITY_SHA1                  # device only
uitest/run.sh SIMULATOR_UDID WORK_DIR                          # real touches, rotation, Home
```
For the simulator, `codesign -f -s -` the framework and the app. Launch arguments are listed at the top of `app/main.m`.

## Observability
The app logs to stderr and `Documents/spike.log`: touches with the page before and after, resizes, lifecycle, and per 5 s the frames drawn, why, CPU time, on-screen intervals and memory.

## Investigation Trail
1. CPU build ran first time with the core untouched; all 11 pages opened.
2. Metal ran once `addPresentedHandler` was compiled out for the simulator, which lacks it.
3. `idb` cannot send touches under Xcode 27 (it looks for `SimulatorKit` at an old path), so a small XCUITest does it.
4. A drag on Lists did nothing in portrait because the page fits. In landscape it overflows and the drag scrolls.
5. The app did not go idle after a tour. Swapping `has_active_timelines()` for `next_tick_ns()` changed nothing: the two agree in every run. Counting the reason for each frame showed the cause. Still pages draw 0 frames; after visiting RangeProgress its progress animation keeps asking for frames on every later page.

## Results
In the simulator: menu, page changes, drag, both rotations, Home and return all work with real injected touches (`evidence/sim-touch-walk.log`).

Problems seen that do not come from the Metal or UIKit code. Only the title is known to happen on Windows; the rest were not compared with Windows or WinUI:
- The page title is cut off on the left at phone width (already known).
- The disabled back arrow is drawn over the menu button. It shows with CPU drawing and the untouched core too.
- In landscape the closed menu shows cut-off labels next to the page.
- Leaving RangeProgress leaves its animation running, so the app draws at full rate until restarted. Any host would keep drawing.

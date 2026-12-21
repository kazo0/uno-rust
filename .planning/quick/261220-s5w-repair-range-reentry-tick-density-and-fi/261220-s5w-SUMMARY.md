---
phase: quick-261220-s5w
plan: 01
subsystem: range
tags: [range-base, slider, tick-bar, progress-bar]
plan_head_before: 82a8314916f570410c4dee96cbedc68d322d696c
completed: 2026-12-20
status: complete
---

# Range reentry, tick density and finite geometry

Plan `22d674ab` preceded all implementation changes. The three fixes address CR-01, CR-02 and WR-01 in the phase 08 review.

## Source checks

Read the Git objects at WinUI `14364e6c301e881c5e2b6b9c39503343c66e53eb` and Uno `2644c82a6f5ab02a9693c756fb7183c38c9b3217` without modifying either checkout.

- WinUI `src/dxaml/xcp/core/core/elements/RangeBase.cpp` lines 18–184 scopes dependent writes to the base setter and updates Value before committing a contraction. Uno `src/Uno.UI/UI/Xaml/Controls/Primitives/RangeBase.cs` and `RangeBase.mux.cs` separate property coercion from change notifications and retain the requested value.
- WinUI `src/dxaml/xcp/dxaml/lib/TickBar_Partial.cpp` and Uno `Primitives/TickBar.mux.cs` place ticks from the thumb centre and retain multiples of the logical interval. Both floor initial spacing at one pixel, which breaks thinning for subpixel intervals.
- WinUI `src/dxaml/xcp/dxaml/lib/Slider_Partial.cpp` and `src/controls/dev/ProgressBar/ProgressBar.cpp`, with Uno `Slider/Slider.mux.cs` and `ProgressBar/ProgressBar.mux.cs`, size the decrease rectangle and determinate indicator from the range fraction. Direct subtraction can overflow.

## Reproductions and changes

Five focused tests failed against the original implementation. Only 10,000 intervals were used for the dense Fluent reproduction. The extreme Slider geometry test explicitly disabled ticks.

| Finding | Before | After |
| --- | --- | --- |
| CR-01 · `3c4aacf4` | Slider ended at (Minimum, Value, Maximum) = (200, 200, 10). A separate nested request stored 300 with Maximum 10. | Pending bounds apply to callbacks and the outer Maximum checks the live Minimum. Slider reads the current Value after dispatch. Slider and ProgressBar end at (200, 200, 200). The nested 300 request stays clamped until expansion. Reverse contraction and existing event-order tests pass. |
| CR-02 · `d112c010` | 501 marks occupied a 200 px track. | 11 marks fit the same track. The stride uses unfloored spacing and allocation respects the usable length. Real Fluent tests check direction, final offset, constrained layout and disabling ticks in both orientations. Arithmetic tests cover a billion intervals, opposite finite extremes and enormous layout lengths without allocating children. |
| WR-01 · `17d740d7` | At zero between opposite finite extremes, the 200 px bar measured 0 and the Slider measured 200. | A shared fraction halves operands when the span overflows. Both endpoints and the midpoint resolve to 0, 100 and 200 px in the bar and both Slider orientations. |

## Verification

Private Windows Cargo target `%TEMP%/uno-rust-261220-s5w`, two jobs, incremental compilation and dev/test debug info disabled, test opt-level 1, supplied SkiaSharp 4.159.0 DLL.

- `cargo build --locked -p uno-element -p uno-theme-fluent` passed.
- `cargo test --locked --no-fail-fast -p uno-element --test range --test scroll_primitives -p uno-theme-fluent --test range_fluent --quiet` passed 35 range, 23 scroll_primitives and 18 range_fluent tests.
- `cargo test --locked -p uno-element -p uno-theme-fluent --lib --quiet -- tick_layout_bounds` passed the allocation-free tick test. Total across the selected tests was 77 passed, zero failed and zero ignored.
- `cargo clippy --locked -p uno-element -p uno-theme-fluent --all-targets -- -D warnings` and `git diff --check 82a83149 HEAD` passed.

## Limits

The 20 px gap remains unchanged. A second ceiling of 4,096 visible intervals per TickBar limits allocation even if a finite layout slot itself exceeds 81,920 px. With an unrepresentable logical count the marks occupy the available physical slots. A constrained template may still reserve the thumb and show the starting tick. The changes cover public range writes and layout. Extreme drag and snapping arithmetic, native interaction and WebAssembly were outside this run. The parent owns the workspace suite, image comparisons and shared planning updates.

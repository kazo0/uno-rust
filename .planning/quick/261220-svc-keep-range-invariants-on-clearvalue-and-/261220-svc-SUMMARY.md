---
phase: quick-261220-svc
plan: 01
subsystem: range
tags: [range-base, slider, progress-bar, dependency-property]
plan_head_before: 0840ecd5
completed: 2026-12-20
status: complete
---

# RangeBase coercion on ClearValue

Plan `90e175be` preceded the failing tests in `351cc35e`. The reported Slider callback returned from ClearValue with (Minimum, Value, Maximum) = (0, 200, 100) and finished at (200, 200, 100). Clearing a local Minimum also exposed the new bound before adjusting Value. A hidden style could change a restored request from 30 to 10.

## Implementation

Read WinUI `14364e6c` at `src/dxaml/xcp/core/core/elements/RangeBase.cpp` and Uno `2644c82a6f` at `src/Uno.UI/UI/Xaml/Controls/Primitives/RangeBase.cs`, `RangeBase.mux.core.cs` and `RangeBase.mux.cs` from their Git objects. WinUI contracts by updating dependent properties before publishing a bound and retains the requested Value. Uno separates coercion and change handling.

- `1a92599e` and `21147ed5` add an opt-in effective-value hook in uno-props. A RangeBase-only change hook would run after an invalid bound became observable and would miss changes between equally clamped requests. The property store now stages the winning request under the previous effective value, releases the store borrow, runs coercion and publishes only if the request still matches. Hidden style changes leave the winner alone. Existing write hooks and unrelated properties keep their original behavior.
- `d9c0d322` opts in only Minimum, Maximum and Value. Dependent coercion uses the existing effective overlay, preserving local requests, template bindings, style levels and defaults. Value follows the winning request on expansion. If a nested clear supersedes a pending contraction, Value is reapplied when that pending constraint leaves scope, even when no bound notification is due. No retry loop or callback-spanning store borrow is needed.
- Both controls now remain at (0, 200, 200) during the reported callback and finish at (200, 200, 200) with no local Maximum. Lowering Minimum restores Value 50. As in WinUI, relaxing Minimum alone does not undo a raised Maximum.

## Verification

Windows private target `X:/src/uno-rust/target/quick-svc`, two jobs, incremental builds and dev/test debug info disabled, test opt-level 1, supplied SkiaSharp DLL.

- `cargo build --locked -p uno-props -p uno-element` passed.
- `cargo test --locked -p uno-props -p uno-element --no-fail-fast --quiet` passed 3,032 tests, zero failed, one existing ignored documentation example in `control_template.rs`. Includes 36 range and 27 scroll_primitives tests.
- `cargo test --locked -p uno-theme-fluent --test range_fluent --quiet` passed 18 tests with none ignored.
- A disposable probe assigned an outer operation and up to two nested ValueChanged operations on Slider and ProgressBar. It checked the invariant in handlers, after nested calls and after return, and compared final Value with the clamped winning request. A first run exposed 2,739 stale Values in 55,296 combinations. The permanent same-bound cancellation regression reproduced 0.8 instead of 0.5. After the fix all 55,296 combinations passed. An expanded run passed all 711,828 combinations (two controls, two style configurations, three starting ranges, 39 choices per operation including animation and style changes). Only actual value changes trigger nested operations.
- `cargo clippy --locked -p uno-props -p uno-element --all-targets -- -D warnings` and `git diff --check 0840ecd5 HEAD` passed.

The probe covered bounded reentry. No native interaction, WebAssembly or merged workspace run was performed here. The parent owns workspace verification and shared planning updates.

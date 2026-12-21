---
phase: quick-261220-svc
plan: 01
subsystem: range
type: execute
---

# Preserve RangeBase invariants across ClearValue

CR-01 follow-up to 261220-s5w on 0840ecd5. Raising Minimum to 200 on a 0..100 range with Value 50 must still finish at (200, 200, 200) when ValueChanged clears Maximum on Slider or ProgressBar. Preserve WinUI contraction order and requested Value restoration, using WinUI 14364e6c RangeBase.cpp and Uno 2644c82a6f RangeBase.cs and RangeBase.mux.cs as references.

1. Reproduce the callback failure in range tests. Exercise direct and nested clears of all three properties, including underlying styles, defaults, no-op clears, restoration and observable event order in range and scroll_primitives.
2. Test and implement a narrowly scoped property-system path if needed. A class must be able to coerce a revealed request before notification without losing its base source, holding a store borrow across callbacks or changing unrelated classes.
3. Apply RangeBase coercion consistently across sets and clears with pending contractions and live bounds. Preserve bindings, normal setter behavior and uncoerced Value requests. Avoid retries and post-notification repair.
4. Run locked builds and tests for affected packages with the supplied private Cargo settings, strict all-target Clippy and diff checks. Record evidence and limits in the task summary. Shared planning and merged workspace checks belong to the parent.

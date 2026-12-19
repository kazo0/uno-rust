# 07-30: BuildTreeScheduler budget measured on pump time

**Upstream:** winui@14364e6c `src/controls/dev/Repeater/BuildTreeScheduler.cpp` (`m_budgetInMs = 40.0`,
`thread_local QPCTimer m_timer`) and `QPCTimer.h` (`QueryPerformanceCounter`).

**Port:** `crates/uno-element/src/repeater/build_tree_scheduler.rs`.

**Difference.** WinUI's `BuildTreeScheduler::ShouldYield` reads a wall clock
(`QueryPerformanceCounter`) to measure how long the current frame's phased work has run, resetting
the timer at the end of `OnRendering`. The core reads no clock (D-18); 07-11's phased-work hook
(`composition_target::register_phased_work`) calls the scheduler once per frame with the host's
pump time `now_ns` and the 40 ms budget (`PHASED_WORK_BUDGET_NS`), and
`tracking/deviations/07-11` records that the budget is measured against pump time only.

Because a single `prepare_frame(now_ns)` call carries one pump timestamp, the scheduler cannot
observe elapsed time inside a frame. It therefore charges a fixed `WORK_QUANTUM_NS` (1 ms) against
the frame's budget on every `should_yield()` check, so at most `budget_ns / WORK_QUANTUM_NS` (40)
work items run per frame and the rest defer to the next frame (the callback returns "work
remains", which keeps `prepare_frame` asking for another frame). The frame budget is reset when
the pump time `now_ns` changes, i.e. at each frame boundary.

**Observable behaviour.** Work per frame is bounded (40 items) and remaining work is deferred to
the next frame; `prepare_frame` reports needs-frame while work remains. With more than 40 phase
steps the phasing spans several frames (`items_repeater_scroll.rs::
phased_elements_prepare_over_several_frames_within_the_budget`).

**Revisit when.** The host supplies sub-frame timing (a clock value per work check) or the core
gains an approved clock source; then `should_yield` can compare real elapsed time against
`budget_ns` and the fixed quantum can be removed.

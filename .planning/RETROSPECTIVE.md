# Project Retrospective

*A living document updated after each milestone. Lessons feed forward into future planning.*

## Milestone: v1.0 — Rust core on Windows and the web

**Shipped:** 2026-12-29
**Phases:** 11 | **Plans:** 293 | **Quick tasks:** 55

### What Was Built
- WinUI's object model, layout, styling, input and controls in Rust, with a C ABI
- A Windows host, a browser host and a headless host over one core
- The Fluent theme as XAML data, with a loader and a build-time compiler
- A control catalog compared with images made by Uno

### What Worked
- Spikes first. Eight risky assumptions were settled in two days, and none came back later.
- Porting upstream tests with the code. Most regressions were caught on the same day.
- One commit per task in separate worktrees, so several agents could work at once.
- Checks in CI that nobody has to remember: plan gate, port status, image diff, size.

### What Was Inefficient
- Phases were called "passed" too early. The audit and the re-checks found faults in phases that had passed long before.
- Ported tests sometimes used another setup than real apps, for example a FlipView with a StackPanel. They passed while the real control was wrong.
- A shared root cause was fixed once per symptom. The mix of pixels and items in scrolling was met three times.
- Long test runs. The full suite took most of an hour until its parts ran side by side.
- Open points were spread over about 60 files, and nobody could say how many there were.

### Patterns Established
- Goldens, policies and size limits change only with the owner's approval.
- Test a control with the unmodified Fluent style, not only with a test template.
- Check a new input path in a real window, not only with injected events.
- One list of open points per milestone (`v1.0-CARRYOVER.md`), not one per phase.

### Key Lessons
1. A verification is about one commit. Repeat it before a milestone closes.
2. Reading the code finds other faults than tests do. Do both before calling a phase done.
3. Try a new platform early. The phone trials found the slow frames that a desktop CPU had hidden.

---

## Cross-Milestone Trends

### Process Evolution

| Milestone | Phases | Plans | Key Change |
|-----------|--------|-------|------------|
| v1.0 | 11 | 293 | First milestone; plan gate for pull requests from Phase 10 on |

### Cumulative Quality

| Milestone | Tests | Size of the hello app on Windows |
|-----------|-------|----------------------------------|
| v1.0 | 5,914 | 6.9 MB |

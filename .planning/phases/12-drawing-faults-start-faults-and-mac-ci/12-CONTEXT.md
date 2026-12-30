# Phase 12: Drawing Faults, Start Faults and Mac CI - Context

**Gathered:** 2026-12-29
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0 and the owner's answers of 2026-12-29. No separate discussion was held.

<domain>
## Phase Boundary

The code that all hosts will share never leaves a blank window, and the core is tested on macOS and arm64 Linux. Items: CO-68, CO-69,
CO-70, CO-72, CO-74, CO-77, CO-78, CO-87, CO-140. Requirements: APP-15, APP-16, TOOL-07. The phase repairs faults in the present code. It
does not move host code (phases 15 and 16) and adds no host for a new system.
</domain>

<decisions>
## Implementation Decisions

### CI
- **D-01:** Build and core tests must pass on every system before a merge. The full picture comparison and the size check run each night.
- **D-02:** Quick task 261229-owo splits the CI job `size` into `tests`, `tests-compiled` and `size` (nightly) for Windows and Linux x64. This
  phase adds macOS and arm64 Linux to it. It does not split the jobs again.
- **D-03:** Branch protection is changed by the orchestrator after a merge, not by a plan.

### Limits
- **D-04:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one.
- **D-05:** The two tests that fail on the Mac: find the cause and write it down, on arm64 Linux as well as on macOS. What happens with them is the
  owner's decision at the end of the phase. No plan may assume the answer.
  - **Decided on 2026-12-29 by the owner:** both causes are repaired in plan 12-10, without a tolerance.
- **D-06:** No new crate. A plan that needs one stops and asks.
- **D-07:** WinUI's C++ and Uno's C# are the reference for behaviour. Upstream tests come with the code. Each deviation is written down.

### Checks by a person
- **D-08:** The owner does check 1 (window and mouse) and check 5 (look of the catalog) on Windows, with date, device and commit written down, before
  host code moves. The plan gives them a short list.

### Size of the phase
- **D-09:** If planning gives more than ten plans, the Mac and arm64 jobs, the two failing tests and CO-140 become a phase of their own.

### the agent's Discretion
- How a render thread reports and regains a lost surface, the shape of `FrameStatus`, and the wording of error messages.
</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` - phase 12, success criteria, conditions for every phase
- `.planning/REQUIREMENTS.md` - APP-15, APP-16, TOOL-07
- `.planning/research/SUMMARY.md` - "Phase 12", decisions 13 to 15
- `.planning/research/v1.0-CARRYOVER.md` - the CO items with their sources, checks 1 and 5
- `.planning/research/PITFALLS.md` - pitfalls 2 and 3, and the notes on CI runners
- `.planning/research/ARCHITECTURE.md` - `FrameStatus`, the render thread and the Skia loader
- `.planning/quick/261229-owo-split-tests-from-the-size-job-and-run-th/261229-owo-PLAN.md` - the CI jobs this phase extends
</canonical_refs>

<deferred>
## Deferred Ideas

- One host driver and one frame scheduler: phase 15. Shared desktop loop: phase 16.
- A queue for input that arrives while the core is busy: phase 16, which moves the window loop (HOST-04).
- The names of the Skia library on Android and iOS: phases 29 and 31.
</deferred>

# Phase 13: Touch and Scrolling - Context

**Gathered:** 2026-12-30
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0. No separate discussion was held; research named the open choices, and the owner decided them on 2026-12-30.

<domain>
## Phase Boundary

A finger scrolls every list by the right distance, a click can be taken back, and two fingers zoom.
Items: CO-15, CO-62, CO-110, CO-155. Requirements: LAYT-05, CTRL-01, TREE-13, TREE-14. The success criteria are in `.planning/ROADMAP.md`, phase 13.
</domain>

<decisions>
## Implementation Decisions

### From the roadmap
- **D-01:** All scrolling by finger, fling, scroll bar arrow and track goes through one path that counts in pixels, also for panels that scroll by items.
- **D-02:** FlipView is part of that path: one swipe moves one page.
- **D-03:** A pointer that is let go outside a button does not click, for finger, pen and mouse, and for every control built on the same base.
- **D-04:** Zoom with two fingers keeps the point between the fingers in place.
- **D-05:** The check by the owner uses a Windows touch screen or, if there is none, a phone in the browser build.

### Open choices of the research (recommended by the orchestrator, accepted by the owner on 2026-12-30)
- **D-06:** The owner checks touch and zoom on a page "Touch" that exists only with a cargo feature. The normal build, its menu, goldens and size stay as they are.
- **D-07:** `ViewChanging`, `DirectManipulationStarted` and `DirectManipulationCompleted` are raised, as WinUI does.
- **D-08:** Zoom inertia and zoom snap points are part of this phase.
- **D-09:** FlipView keeps the `StackPanel` of Uno in its default style.

### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so
  before the work starts and stops for the owner.
- **D-91:** No new crate. A plan that needs one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written
  down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.

### the agent's Discretion
- How the work is cut into plans, and the inner shape of the code.
</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` - phase 13, success criteria, conditions for every phase
- `.planning/REQUIREMENTS.md` - the requirements of the phase
- `.planning/research/v1.0-CARRYOVER.md` - the items, with file and line at the close of v1.0 (lines may have moved)
- `.planning/research/SUMMARY.md` - what the phase delivers in detail, and why
</canonical_refs>

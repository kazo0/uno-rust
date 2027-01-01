# Phase 22: macOS Window with Metal - Context

**Gathered:** 2027-01-01
**Status:** Research and decisions done; the plans come after those of phase 16
**Source:** The approved roadmap of v2.0, the owner's approvals of 2027-01-01 and 22-RESEARCH.md. No separate discussion was held. The owner is away until about 2027-01-22. The choices D-07 to D-15 were taken by the orchestrator as the research recommends them. The owner has not seen them and can change each one on return.

<domain>
## Phase Boundary

The catalog runs on the Mac with Metal, trackpad, full screen, an app menu and Cmd shortcuts.
Requirement: APP-14. Items: CO-108, CO-152. The success criteria are in `.planning/ROADMAP.md`, phase 22.
</domain>

<decisions>
## Implementation Decisions

### Of the owner
- **D-01:** The packages of `.planning/research/STACK.md`, as one set.
- **D-02:** macOS 12 is the oldest version. Apple silicon only.
- **D-03:** The app menu has Quit, Close and Hide. No Edit menu.
- **D-04:** The Mac gets pictures of its own, through the review that the browser pictures had.
- **D-05:** Size budgets: measure first, then the owner decides.
- **D-06:** On the owner's Mac the catalog may be built and run in its own folder. Nothing is installed there and no setting is changed.

### Choices (taken by the orchestrator, open for the owner)
- **D-07 (C-1):** A timer on the render thread at the rate of the screen paces the frames, as in Uno. Plan 22-06 measures it.
- **D-08 (C-2):** During a resize the picture is pinned to the top left and drawn inside the event. After that Apple's transaction way is tried and kept only if it holds.
- **D-09 (C-3):** 26 pictures, drawn in software by the headless run on `macos-26`. The Metal window is compared with them.
- **D-10 (C-4):** No size limit for macOS yet. CI measures and prints the size; the owner sets a number later.
- **D-11 (C-5):** No menu item for full screen. The green button does it.
- **D-12 (C-6):** No colour space on the layer, as in Uno. The owner looks at the colours.
- **D-13 (C-7):** Ctrl with a click is a right click. Recorded as a deviation.
- **D-14 (C-8):** Key names are Apple's signs without a plus, such as "⌘C" and "⌃1".
- **D-15 (C-9):** Quit uses `terminate:`, and the run ends in `exiting`.

### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one.
- **D-91:** New crates only from the set in `.planning/research/STACK.md`.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.
- **D-95:** The core never owns the loop.

### the agent's Discretion
- How the work is cut into plans, and the inner shape of the code.
</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` - phase 22, success criteria, conditions for every phase
- `22-RESEARCH.md` - section 9 lists what the shared loop of phase 16 has to offer beyond the list of phase 20
- `.planning/research/STACK.md`, `.planning/research/SUMMARY.md`
</canonical_refs>

<deferred>
## Deferred Ideas

- Typing with input methods, clipboard, settings while running and VoiceOver on the Mac (phase 23)
- The display links of macOS 14, if movement at 120 Hz looks uneven to the owner
</deferred>

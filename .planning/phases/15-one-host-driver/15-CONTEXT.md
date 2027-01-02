# Phase 15: One Host Driver - Context

**Gathered:** 2026-12-31
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0. No separate discussion was held; the owner answered the open choices of the research (D-06 to D-10).

<domain>
## Phase Boundary

Windows, browser and headless run on one host driver with one frame scheduler, which can pause, resume, end and start again. A new platform then needs only
a thin host. Items: CO-54, CO-63, CO-65, CO-66, CO-71, CO-73, CO-161, and two points that phase 12 left (see the roadmap).
Requirements: HOST-01, HOST-02, HOST-03. The success criteria are in `.planning/ROADMAP.md`, phase 15.

Not in this phase: any host for macOS, Linux, Android or iOS, and the C# projection. The driver must fit them, and it is tested on the three hosts of today.
</domain>

<decisions>
## Implementation Decisions

### From the roadmap
- **D-01:** The three hosts use one driver and one scheduler, with the same pictures, limits and tests as before.
- **D-02:** The app can be started, hidden, resumed and ended several times in one process.
- **D-03:** A hidden or idle app draws no frame and does not wake up.
- **D-04:** A change of the display scale lays out every element again, and the app gets `DisplayInformation.DpiChanged`.
- **D-05:** The Windows host asks the graphics driver whether the GL context was reset (owner, 2026-12-30).

### From the owner (2026-12-31, the five questions of the research)
- **D-06:** On Windows and headless the timers of the app go on while the window is hidden, as in WinUI; every wake that the framework makes itself stops.
  The browser stops all, as today.
- **D-07:** The caret in a focused text box goes on blinking, as in WinUI and Uno. "Idle" in D-03 and in the success criteria is a page without a focused
  text box.
- **D-08:** The proof for the GL reset (D-05, criterion 6) is a test with a status that is put in, plus one try by the owner with a restart of the graphics
  driver. If the driver reports nothing in that try, the record says so and the criterion counts as met by the test.
- **D-09:** Images are not loaded again after a change of the scale in this phase. That is a written deviation and an item for phase 24.
- **D-10:** The C interface goes on asking for frames during a delayed animation. That is written down for the C# milestone.

### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so
  before the work starts and stops for the owner.
- **D-91:** No new crate. A plan that needs one stops and asks.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for hosts and edge cases. Upstream tests come with the code. Each deviation is
  written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.
- **D-95:** The host contract in `.claude/CLAUDE.md` ("Hosting inside a .NET-owned loop") holds: the core never owns the loop, so a host of .NET can drive it.

### the agent's Discretion
- How the work is cut into plans, and the inner shape of the code.
</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` - phase 15, success criteria, conditions for every phase; phases 16 to 27 for what the driver has to carry
- `.planning/REQUIREMENTS.md` - HOST-01 to HOST-03
- `.planning/research/ARCHITECTURE.md`, `PITFALLS.md`, `SUMMARY.md` - the shape of the shared host code
- `.planning/research/v1.0-CARRYOVER.md` - the items, with file and line at the close of v1.0 (lines may have moved)
- `.planning/phases/12-drawing-faults-start-faults-and-mac-ci/` - lost surfaces, the fall back to software, 12-VERIFICATION.md
- `.planning/phases/14-text-keys-and-theme-animations/14-01-SUMMARY.md` - what a driver must do for the input method
- the branches `spike/android` and `spike/ios` - what the two trials learned about life cycle and frames
</canonical_refs>

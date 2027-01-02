# Phase 28: App Faults That End or Hang the App - Context

**Gathered:** 2026-12-30
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0. No separate discussion was held; research named the open choices, and the owner decided them on 2026-12-30.

<domain>
## Phase Boundary

Handlers of an app and bad numbers can no longer end, hang or fill up the app.
Items: CO-16, CO-30, CO-47, CO-48, CO-52, CO-55, CO-84, CO-85. Requirement: OBJM-10. The success criteria are in `.planning/ROADMAP.md`, phase 28.
</domain>

<decisions>
## Implementation Decisions

### From the roadmap
- **D-01:** Handlers that call each other without end are stopped with a clear error, and the app can still be used afterwards. Research says what WinUI
  does (for example its layout cycle error) and where one common guard can stand in place of one for each control.
- **D-02:** A handler may change its own control again. No borrow is held while a handler of the app runs.
- **D-03:** Numbers from the app (dashes, effects, sizes, item widths) are checked at the edge where they come in, as WinUI does it.
- **D-04:** The list of dependents of a shared brush or geometry does not grow with the number of elements that are gone.

### Open choices of the research (recommended by the orchestrator, accepted by the owner on 2026-12-30)
- **D-05:** One shared guard stops endless pairs of handlers. ToolTip, SplitView and NavigationView keep raising their events in the call; order and timing stay.
- **D-06:** `Loaded` handlers that add elements for ever: a limit of rounds, one report, then one round for each pass. Each element still gets its `Loaded`. The memory of such an app still grows slowly.
  - Answer of the owner, 2026-12-31: yes, an element with more than 250 ancestors gets no `Loaded` after the limit of rounds, as an exception to D-06. It gets it when it is moved higher up.
- **D-07:** A change of `ItemTemplate`, `ItemsSource` or `Layout` during the layout of an ItemsRepeater is applied right after the pass.
- **D-08:** The owner checks the phase with a small example program with one button for each fault, not with a catalog page.
- **D-09:** The four runtime effects that do not compile stay as they are. Only the sizes of the inputs and the error message are fixed.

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

- `.planning/ROADMAP.md` - phase 28, success criteria, conditions for every phase
- `.planning/REQUIREMENTS.md` - the requirements of the phase
- `.planning/research/v1.0-CARRYOVER.md` - the items, with file and line at the close of v1.0 (lines may have moved)
- `.planning/research/SUMMARY.md` - what the phase delivers in detail, and why
- `.planning/milestones/` and the security files of phases 8, 9 and 11 for T-11-39, T-11-40, T-08-95, T-9-72, T-9-73
</canonical_refs>

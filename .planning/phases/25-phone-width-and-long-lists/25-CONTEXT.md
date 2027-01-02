# Phase 25: Phone Width and Long Lists - Context

**Gathered:** 2027-01-01
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0 and 25-RESEARCH.md. No separate discussion was held. The owner is away until about 2027-01-22 and has approved to go on with the roadmap and with recommended answers ("measure first" for the time to open a page). The choices below are the recommended answers of the research, taken by the orchestrator. The owner can change each one on return; they are listed in `.planning/OWNER-RETURN.md`.

<domain>
## Phase Boundary

Every catalog page is usable at 360 px width, and long lists and pages open fast.
Items: CO-27, CO-35, CO-57, CO-76, CO-101, CO-106, CO-119, CO-169, and the pointer-over and pressed looks of ListView and GridView items (found in phase 13). Requirements: CTRL-06, CTRL-07. The success criteria are in `.planning/ROADMAP.md`, phase 25.
</domain>

<decisions>
## Implementation Decisions

### From the roadmap
- **D-01:** At 360, 390 and 412 px every catalog page shows its whole title and a menu button that nothing covers.
- **D-02:** CI measures the time to open each catalog page and fails when it is above the number of the owner. The number itself is the owner's; no temporary number is set.

### Choices of the research (recommended, taken by the orchestrator, open for the owner)
- **D-03:** ComboBox uses the `VirtualizingStackPanel` that exists where the template's `CarouselPanel` cannot be made. No new class. Selection, focus, End, Home and the opening position have to work with items that are not made yet.
- **D-04:** The name registry sweeps its dead entries rarely, in its one file. Nothing changes from outside.
- **D-05:** A moved transform above a listener makes the next frame compute the viewport again, so that the first opening of the menu shows all items. Only when a listener is below the moved element and at most once per frame; a test proves that a moving transform elsewhere causes no walk. If the cost is seen in the page times, SplitView asks for an arrange after its pane has opened instead. Recorded as a deviation.
- **D-06:** An inline UserControl has no name scope of its own, as in WinUI; the compiler makes one at the root of a component.
- **D-07:** Pages get narrow with `MaxWidth` columns and `AdaptiveTrigger`. At 1024 px no pixel changes. The two columns of Lists stand one below the other under 900 px.
- **D-08:** Tests check positions at phone width. New reference pictures at 390 px are offered to the owner, not made.
- **D-09:** The smallest time of seven fresh starts is compared with the owner's number each night; a ratio test that does not depend on the speed of the machine runs on each pull request. While there is no number, the job prints the table, says "no number set" and ends well. A test with a small made-up number proves that the check can fail.
- **D-10:** A pressed list item shows its brush and does not shrink. Recorded as a deviation.
- **D-11:** Nested items work in the pane, in the closed narrow pane and in the top pane.
- **D-12:** Plans that share files with phase 15 or phase 28 start after both are merged. The others can start at once.

### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one. A plan whose fix changes a picture says so before the work starts; the owner is away, so such a change is left out, or kept behind a last step that waits.
- **D-91:** No new crate. A plan that needs one stops and says so.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit. Nothing is recorded as done by a person who did not do it.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.

### the agent's Discretion
- How the work is cut into plans, and the inner shape of the code.
</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` - phase 25, success criteria, conditions for every phase
- `.planning/REQUIREMENTS.md` - CTRL-06, CTRL-07
- `25-RESEARCH.md` - causes, experiments, proposed cut, test map
- `.planning/research/v1.0-CARRYOVER.md` - the items, with file and line at the close of v1.0 (lines may have moved)
- `.planning/phases/13-touch-and-scrolling/deferred-items.md` - open rows about lists
</canonical_refs>

<deferred>
## Deferred Ideas

- A port of `CarouselPanel` with its going round on touch
- The shrinking of a pressed list item
- Reference pictures at phone width, unless the owner asks for them
</deferred>

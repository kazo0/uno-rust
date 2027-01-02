# Phase 19: Screen Reader Core and Windows Bridge - Context

**Gathered:** 2027-01-01
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0 and 19-RESEARCH.md. No separate discussion was held. The owner is away until about 2027-01-22 and has approved to go on with the roadmap. The choices D-06 to D-15 were taken by the orchestrator, mostly as the research recommends them; D-14 differs from it. The owner has not seen them and can change each one on return; they are listed in `.planning/OWNER-RETURN.md`.

<domain>
## Phase Boundary

One accessibility tree comes from the automation peers, and Narrator reads and operates every catalog page.
Requirements: A11Y-04, A11Y-05. Carried over: check 4 of v1.0 (flyout and menus with Narrator). The success criteria are in `.planning/ROADMAP.md`, phase 19.
</domain>

<decisions>
## Implementation Decisions

### From the roadmap and the owner
- **D-01:** AccessKit is the library. No own UI Automation provider in v2.0.
- **D-02:** One tree with stable ids from the automation peers, which takes actions back and costs nothing while no reader is on.
- **D-03:** With Narrator a user can read and operate every catalog page.
- **D-04:** The plain AccessKit adapters, not `accesskit_winit`. The tree is built again after a frame, only while a reader is on.
- **D-05:** The same core serves the other systems later. No trait with one implementation, and no code for hosts that do not exist.

### Choices (taken by the orchestrator, open for the owner)
- **D-06 (1):** An own crate `uno-accessibility` builds the tree, with one struct and no trait.
- **D-07 (2):** A feature `accessibility` of `uno-host-win32`, off by default, on for the catalog, never in `hello`. AccessKit adds about 165,000 bytes, and only the owner may raise the budget. The README of the host says it clearly.
- **D-08 (3):** The id of a list item comes from the list and its item, with the index for plain values, not from the recycled container.
- **D-09 (4):** Text comes through a small read function in a file of its own. If the contract of phase 17 is merged when that plan starts, it uses that one.
- **D-10 (5):** A password box gives the dots of its peer, one for each unit, and never the text.
- **D-11 (6):** An announcement is a live region node with a new id each time.
- **D-12 (7):** The tree is built at most every 100 ms, but at once for focus, caret, an announcement and after an action.
- **D-13 (8):** The window is made hidden and shown when the hook is in place.
- **D-14 (9, differs from the research):** The client in CI is PowerShell with the UI Automation of Windows, as `research/STACK.md` plans it ("without new dependencies"). `windows` and `accesskit_consumer` are not in the approved set as packages of our own, so they do not become dependencies, also not for tests. That other packages already bring them changes nothing: the owner decides on return. What PowerShell cannot show is shown in another way:
  - That no password leaves is a test inside the program: no string of any tree update, and no answer to an action, holds the text.
  - That AccessKit accepts each tree is tested through the adapter `accesskit_windows`, which is approved and checks the tree itself, and by a checker of our own that runs before each hand-over.
  - What neither can show is written down as not checked.
- **D-15 (10):** HelpText goes into the description; when there is a FullDescription, both, joined.

### Safety
- **D-16:** A wrong tree makes AccessKit panic, and the release build then ends. So a checker of our own runs before each hand-over, and a tree that fails is not handed over: the reader keeps the last good one, and one line goes to the log without text of the app. A client that sends broken text can have the same effect inside AccessKit; the plan looks for a guard at the window procedure and otherwise writes the risk down for the owner.
- **D-17:** Nothing is reported to the AccessKit project. The owner decides on return.

### Order
- **D-18:** The plan for the Windows bridge starts after phase 16, and the peer cache after phase 15. The others can start at once if they share no file with an open phase, or say what to do at the merge.

### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one.
- **D-91:** New crates only from the set in `.planning/research/STACK.md`, as named there.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Upstream tests come with the code. Each deviation is written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.

### the agent's Discretion
- How the work is cut into plans, and the inner shape of the code.
</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` - phase 19, success criteria, conditions for every phase
- `.planning/REQUIREMENTS.md` - A11Y-04, A11Y-05
- `19-RESEARCH.md` - roles, adapter, ids, probes, proposed cut, test map. Its table of packages calls `accesskit_consumer` approved; that is not so, see D-14.
- `.planning/research/STACK.md` - the approved packages and the plan for reader checks
</canonical_refs>

<deferred>
## Deferred Ideas

- An own UI Automation provider; the bridges of phases 21, 23, 24, 30 and 32
- Accessibility on by default in every app, which needs a higher size budget
- A client test in Rust with `windows`, if the owner approves the package
</deferred>

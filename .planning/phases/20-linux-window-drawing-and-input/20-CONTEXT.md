# Phase 20: Linux Window, Drawing and Input - Context

**Gathered:** 2027-01-01
**Status:** Research and decisions done; the plans come after those of phase 16
**Source:** The approved roadmap of v2.0, the owner's approvals of 2027-01-01 and 20-RESEARCH.md. No separate discussion was held. The owner is away until about 2027-01-22. The choices D-06 to D-14 were taken by the orchestrator, mostly as the research recommends them; D-10 differs from it. The owner has not seen them and can change each one on return.

<domain>
## Phase Boundary

The catalog runs on Linux under X11 and Wayland with mouse, touch and keyboard.
Requirement: APP-09. Items: CO-109, CO-136. The success criteria are in `.planning/ROADMAP.md`, phase 20.
</domain>

<decisions>
## Implementation Decisions

### Of the owner
- **D-01:** The packages of `.planning/research/STACK.md`, as one set.
- **D-02:** GNOME and KDE are the desktops.
- **D-03:** Linux gets pictures of its own, through the review that the browser pictures had. The Windows pictures and limits stay.
- **D-04:** A Wayland title bar without text is accepted.
- **D-05:** Size budgets: measure first, then the owner decides.

### Choices (taken by the orchestrator, open for the owner)
- **D-06 (C-1):** Animations stop while the window is hidden, as in phase 15, and the first frame after it shows them at the right place. Closing a hidden window works. Recorded as a deviation.
- **D-07 (C-2):** A finger on the title bar under GNOME does nothing, because winit does not pass it on. Recorded as a deviation.
- **D-08 (C-3):** A control sets its cursor as in WinUI, with a value beside `ProtectedCursor`, so the value of the app survives.
- **D-09 (C-4):** Pictures of GL on Linux are measured and uploaded, and block nothing. A policy is the owner's, with the numbers of about ten runs.
- **D-10 (C-5, differs from the research):** The Linux limit in `size-budget.toml` stays as it is, and the size job must not be red on `main` while the owner is away. So `hello` links the window code on Linux only with a feature, off by default, as long as the whole does not fit into the limit. CI measures and prints both sizes, with and without the window, in each run of the size job, so that the real number is open to see. When the owner has set a number, the feature goes away. This holds from phase 16 on.
- **D-11 (C-6):** The lanes with Xvfb and with sway are made to block a merge; the one with mutter reports until 20 runs in a row were green. Making a check required in the settings of the repository is the owner's.
- **D-12 (C-7):** 26 Linux pictures, in software, one set for X11 and Wayland.
- **D-13 (C-8):** The owner's check of X11 is the X11 session of Plasma, with a short look at XWayland.
- **D-14 (C-9):** New jobs name the runner `ubuntu-26.04`.
- **D-15:** CO-109 is described wrong in the list of carried items: `ProtectedCursor` is ported, but no control sets a cursor, and the catalog has no link inside a text. The phase fixes the real fault.
- **D-16:** From the plan on that makes the Linux host, tests run in CI. The branch of a plan may be pushed for that (owner, 2027-01-01).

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

- `.planning/ROADMAP.md` - phase 20, success criteria, conditions for every phase
- `20-RESEARCH.md` - section 5 lists what the shared loop of phase 16 has to offer
- `.planning/research/STACK.md`, `.planning/research/SUMMARY.md`
</canonical_refs>

<deferred>
## Deferred Ideas

- Input method, clipboard, settings while running and the reader bridge on Linux (phase 21)
- Vulkan, pen and tablet, drag and drop, more than one window
- A program that starts on older Linux systems (glibc), for the phase that makes packages
</deferred>

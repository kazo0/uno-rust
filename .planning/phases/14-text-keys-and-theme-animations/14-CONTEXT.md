# Phase 14: Text, Keys and Theme Animations - Context

**Gathered:** 2026-12-30
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0. No separate discussion was held; research named the open choices, and the owner decided them on 2026-12-30.

<domain>
## Phase Boundary

The open rests of text editing, accelerators, theme animations and XAML prefixes are closed, and an input method gets the right caret.
Items: CO-01, CO-02, CO-03, CO-04, CO-05, CO-41, CO-156, CO-158. Requirements: TREE-15, CTRL-02, TREE-06, ANIM-03, XAML-03. The success criteria are in `.planning/ROADMAP.md`, phase 14.
</domain>

<decisions>
## Implementation Decisions

### From the roadmap
- **D-01:** The input method gets the caret after the current edit. The frame status that phase 12 added is there now, so CO-01 has nothing to wait for.
- **D-02:** The caret is as tall as the text at every text scale.
- **D-03:** An accelerator of the app on Ctrl with a caret key comes before the text box, as in WinUI, and an access key clicks a Button.
- **D-04:** Theme animations run in a Storyboard, so the Fluent parts that use them fade.
- **D-05:** A XAML prefix of a platform is decided by the platform the app runs on, with the loader and with the compiler. The rule must also serve the
  hosts to come (Linux, macOS, Android, iOS).
- **D-06:** Phase 17 builds one text contract for all systems. This phase fixes the caret for Windows and the browser and builds no such contract.

### Open choices of the research (recommended by the orchestrator, accepted by the owner on 2026-12-30)
- **D-07:** The browser pictures of TextInput stay, with the slightly short caret, because the difference is inside the limit. If a check turns red, the plan stops for the owner.
- **D-08:** Parts that WinUI plays and Uno does not (knob of ToggleSwitch, ProgressBar, list of ComboBox) play as in WinUI. The end pictures stay the same.
  - Answer of the owner, 2026-12-31, about the text of a ComboBox while its list is open: 0.5 as in WinUI.
- **D-09:** The animations obey the switch that exists. Reading the setting "animation effects" of the system is left to phase 18, with a deviation.
- **D-10:** The candidate window stays at the start of a composition until phase 17. Its place after each finished edit is fixed here.
- **D-11:** The text box gives up its own Ctrl action whenever an accelerator of the app matches.
  - Answer of the owner, 2026-12-31, about the letters: Ctrl with A, C, X, V, Y, Z and Insert stay with the text box when it has the focus. This is an exception to D-11; the other keys follow it.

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

- `.planning/ROADMAP.md` - phase 14, success criteria, conditions for every phase
- `.planning/REQUIREMENTS.md` - the requirements of the phase
- `.planning/research/v1.0-CARRYOVER.md` - the items, with file and line at the close of v1.0 (lines may have moved)
- `.planning/research/SUMMARY.md` - what the phase delivers in detail, and why
</canonical_refs>

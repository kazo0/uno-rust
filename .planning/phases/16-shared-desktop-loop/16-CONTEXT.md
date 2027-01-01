# Phase 16: Shared Desktop Loop - Context

**Gathered:** 2027-01-01
**Status:** Ready for planning
**Source:** The approved roadmap of v2.0, the owner's approvals of 2027-01-01, `.planning/research/` and the two lists that the research of phases 20 and 22 made for this phase. The roadmap plans no own research. The owner is away until about 2027-01-22. The choices D-03 to D-11 were taken by the orchestrator. The owner has not seen them and can change each one on return.

<domain>
## Phase Boundary

The window loop of Windows works for any desktop, and Windows behaves as before.
Requirement: HOST-04. No carried item. The success criteria are in `.planning/ROADMAP.md`, phase 16.
</domain>

<decisions>
## Implementation Decisions

### Of the owner
- **D-01:** The packages of `.planning/research/STACK.md`, as one set. That covers the winit features for X11 and Wayland, which change `Cargo.lock`.
- **D-02:** One plan may go over its own small size limit if the total (`max_bytes` 7,119,974 on Windows) still holds. The total is never raised here.

### Choices (taken by the orchestrator, open for the owner)
- **D-03:** A new crate `uno-host-winit` holds the loop, the drawing order, the render thread and the surfaces. `uno-host-win32` keeps what only Windows has and fills a table of plain functions, `DesktopPlatform`. No trait with one implementation per system, no stored closures.
- **D-04:** What the Windows host takes from `uno-host-headless` today (settings, committed fonts, package loader) moves to where both can use it, and the new place does not pull the headless host in. That place is a second small crate, `uno-host-common`, as `.planning/research/SUMMARY.md` names it; it has no dependency from outside.
- **D-05:** Commits either move code or change behaviour, never both.
- **D-06:** The 29 items of the two lists (section 5 of `20-RESEARCH.md`, section 9 of `22-RESEARCH.md`) are the contract. Each one is either built here with a test, or has its place and name here and the phase that fills it. The plans have a table that says which. Where the two lists differ, the later one (phase 22) counts.
- **D-07:** Nothing is built here that only a real Linux or macOS window could prove, beyond what compiles and what a test platform can check. Windows is the only system with a real window in this phase. On Linux and macOS, CI builds and links the loop and the entry points and runs the tests that need no window.
- **D-08:** The entry point is the same function on every desktop. On a system without a platform table yet it ends with a clear error, and the headless options keep working there.
- **D-09 (phase 20, D-10):** `hello` links the window code on Linux only with a feature, off by default, as long as the whole does not fit into the Linux limit. The size job prints both sizes. The Linux limit in `size-budget.toml` stays as it is. macOS has no limit, so nothing is needed there.
- **D-10:** `--gl` stays as an option and means the GPU surface of the system. A new option `--software` asks for the other one. Windows keeps its default.
- **D-11:** A second run in one process, the reset of the graphics driver, the change of the display scale and the idle rules of phase 15 hold for the shared loop. Their tests run unchanged.

### Standing
- **D-90:** No golden, reference, tolerance, policy or size budget changes. Only the owner may approve one.
- **D-91:** New crates only from the set in `.planning/research/STACK.md`.
- **D-92:** WinUI's C++ is the reference for behaviour, Uno's C# the guide for edge cases. Each deviation is written down in `tracking/deviations/`.
- **D-93:** A check by a person is done only by the owner, with date, device and commit.
- **D-94:** Fix the cause where all callers pass, not the one path that the item names. A bug gets a test that is red before the fix.
- **D-95:** The core never owns the loop.

### the agent's Discretion
- How the work is cut into plans, the fields of the table, and the inner shape of the code.
</decisions>

<canonical_refs>
## Canonical References

- `.planning/ROADMAP.md` - phase 16, success criteria, conditions for every phase
- `.planning/research/ARCHITECTURE.md` - `DesktopPlatform`, near line 148
- `20-RESEARCH.md` section 5 (branch `phase-20/planning`) and `22-RESEARCH.md` section 9 (branch `phase-22/planning`)
- The summaries of phase 15
</canonical_refs>

<deferred>
## Deferred Ideas

- Real windows on Linux (phase 20) and macOS (phase 22)
- Settings, clipboard and links behind one shared path (phase 18)
</deferred>

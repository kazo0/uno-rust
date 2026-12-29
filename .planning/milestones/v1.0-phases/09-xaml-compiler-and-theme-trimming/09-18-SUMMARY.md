---
phase: 09-xaml-compiler-and-theme-trimming
plan: "18"
subsystem: element
tags: [loading, lifecycle, events, layout, live-tree]
requires:
  - phase: "02-13"
    provides: Live-tree Enter/Leave walks, the event manager and the Loaded list
  - phase: "03-04"
    provides: measure_core, the layout manager loop and the dirty path
provides:
  - FrameworkElement::LOADING, raised from the first measure of each stay in a live tree
  - An entering element is measure and arrange dirty, as in CUIElement::EnterImpl
affects: ["09-22"]
actuals:
  tokens: 5831
  tasks: 2
  commits: 6
  plan_head_before: adeb4861f3356c701e6b2b76fb7af0ec459d0320
  plan_head_after: 51c9e6d740d6b0b663dbf961b523263686233739
tech-stack:
  added: []
  patterns: [per-element fired flag kept in the event list]
key-files:
  created:
    - crates/uno-element/tests/loading_event.rs
    - tracking/deviations/09-18-loaded-before-first-layout.md
  modified:
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-props/src/events.rs
key-decisions:
  - Keep m_firedLoadingEvent in the event list, because WinUI only sets it once the element has one.
  - Set the flag before the raise (as REQUEST::m_bFired is) and again after it (framework.cpp:1722).
  - Leave the point where Loaded is raised unchanged and record its order against the first layout.
requirements-completed: []
coverage:
  - id: D1
    description: Loading is raised synchronously at the start of the first live measure, before the template, parent before child
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/loading_event.rs#loading_arrives_before_the_template_is_applied, #the_parent_raises_loading_before_its_children"
        status: pass
    human_judgment: false
  - id: D2
    description: Loading is raised once per stay and again after re-entry
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/loading_event.rs#a_second_measure_in_the_same_stay_raises_nothing, #a_subtree_that_leaves_and_re_enters_raises_loading_again"
        status: pass
    human_judgment: false
  - id: D3
    description: An element removed before it is measured raises no Loading
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/loading_event.rs#an_element_removed_before_it_is_measured_raises_neither_event"
        status: pass
    human_judgment: false
  - id: D4
    description: Loading precedes Loaded when layout runs before the pump; the hosts pump first, so there Loaded comes first on the first frame
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/loading_event.rs#an_element_added_to_a_live_panel_raises_loading_once_then_loaded_once"
        status: pass
    human_judgment: true
    rationale: The plan's "before Loaded" does not hold in the running hosts. Someone must decide whether Loaded moves behind layout before 09-22.
duration: 27 min
completed: 2026-12-25
status: complete
---

# Phase 9 Plan 18: FrameworkElement.Loading Summary

**`FrameworkElement.Loading` is raised synchronously from an element's first measure in a live tree, once per stay. In the hosts, `Loaded` still arrives before it on the first frame.**

## Open: Loaded precedes Loading in the hosts

The plan asks for Loading before Loaded. That holds when layout runs before the pump, which is WinUI's order (xcpcore.cpp:6121, 6166-6177). It does not hold in the hosts:

- The port raises Loaded from a dispatcher work item. The hosts pump the dispatcher before they lay out the first frame.
- A temporary probe on `HeadlessHost::run_until_idle` logged `Loaded`, then `Loading`. The probe is not committed. The WASM and Win32 hosts also pump before the first frame, but that was read from the code, not run.
- This ordering predates the plan. `navigation_view.rs` already works around it.

For 09-22 this means an app's Loaded handler can run before x:Bind has initialised. Fixing it means raising Loaded after layout and laying out again, which changes when every control's Loaded handler runs. That is outside this plan, so it is recorded in `tracking/deviations/09-18-loaded-before-first-layout.md` and needs a decision.

## Implementation

- `measure_core` calls `raise_loading_if_needed` first, ahead of the frozen-measure return and the template (framework.cpp:1493).
- An element with no event list costs one check. An element outside a live tree raises nothing.
- `EventList::loading_fired` is the per-element flag. The first live measure sets it whichever event the handlers are for (uielement.cpp:1188-1221). Entering the tree clears it. Loaded's per-handler state is unchanged.
- No borrow is held while handlers run.

## Test-first record

- **Task 1** (`6fd14252`): all three tests failed with a Loading count of 0.
- **Task 2** (`6af00a84`): five of the eleven new tests failed. The other six already passed on Task 1's per-handler state: second measure, removed before measure, child added from the parent's handler, late handler on an element with no handlers, collapsed element, and handler that removes its own element.

## Commits

1. `6fd14252` test: failing Loading tests
2. `a5f757d2` feat: raise Loading from the first live measure (Task 1)
3. `6af00a84` test: failing lifecycle tests
4. `fb5a99e6` feat: raise Loading once per stay in the tree (Task 2)
5. `d62d7e91` docs: this summary
6. `51c9e6d7` test: citation for a handler added during the raise

## Deviations from Plan

**1. [Rule 1 - Bug] An entering element was not measured again**
- **Found during:** Task 2. An element laid out before, then removed and re-added at the same size, raised no Loading.
- **Issue:** the port skipped the step in `CUIElement::EnterImpl` (uielement.cpp:1421-1473) that makes an entering element measure and arrange dirty, so its second measure returned early.
- **Fix:** `live_tree::enter` now invalidates both. Every re-entering element is therefore laid out again, which reaches beyond Loading.
- **Check:** the catalog and headless golden tests pass with no golden changed.
- **Commit:** `fb5a99e6`

**2. Added a deviation record** for the Loaded order above, as D-14 asks. The file is not in the plan's list.

## Not done

- `EnterImpl` also calls `ResetLayoutInformation` (uielement.cpp:1494), which zeroes the desired size, render size and offset. The port does not. One likely effect, not tested, is that `SizeChanged` does not fire again when an element re-enters at its old size. Loading does not need it.
- BIND-03 is left out of `requirements-completed` on purpose. 09-22 still has to move x:Bind to this event.
- The Loaded order is not in `.planning/WINDOWS.md`, because parallel plans share that file.

## Verification

| Check | Result |
|-------|--------|
| `cargo test -p uno-element -p uno-props --no-fail-fast` | exit 0: 3,106 passed, 0 failed, 1 ignored |
| `loading_event`, `loaded_order`, `layout`, `lifetime`, `templates`, `layout_transitions` | exit 0: 14, 14, 9, 5, 25 and 20 passed |
| `cargo clippy -p uno-element -p uno-props --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `cargo xtask stub-gate` | exit 0 |
| `EVENT_FRAMEWORKELEMENT_LOADING` in `crates/uno-element/src` | 2 lines |
| `git diff --stat -- Cargo.lock tests/golden` | empty |
| Extra: `cargo test -p catalog -p uno-host-headless` (default features) | exit 0, all goldens pass |

`cargo xtask port-status --check` has no usable result. Without `--test-log` it started the whole workspace suite, so it was stopped. With a log of only uno-element and uno-props it reported ported tests from other crates as not passing. The five of those in `uno-xamlc`'s `ported_events` were then run and pass. The compiled catalog build was not run.

No threat surface beyond the plan's model. No stubs.

## Self-Check: PASSED

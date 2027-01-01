---
phase: 13-touch-and-scrolling
plan: 11
subsystem: uno-element
tags: [touch, scrolling, chaining, manipulation-mode, upstream-tests, deviations]

requires:
  - phase: 13-04
    provides: "An element without the System bit keeps its fingers, for the start and the join"
  - phase: 13-10
    provides: "13-OWNER-CHECKS.md, with an empty table"
provides:
  - "The movement of a release stops at an element that keeps its fingers (truth 32)"
  - "The nine active upstream tests When_DirectManipulation... of Given_InputManager.cs"
  - "Records for the last movement without a coast, regular snap points with Far, and the offset of FlipView"
  - "The open decisions of the owner, each with a recommendation; 13-VALIDATION.md up to date"
affects: [14, 28]

actuals:
  tokens: 24497
  tasks: 4
  commits: 9
  plan_head_before: 724fb8ce502f7dab0abca86f3b0b36980ac6c9f6
  plan_head_after: cba312d9615505bda1daac0f87701721fd4ef3e4

tech-stack:
  added: []
  patterns:
    - "One function, keeps_its_fingers, answers who keeps a finger, for the start, the join and the release"

key-files:
  created:
    - tracking/deviations/13-11-last-movement-without-inertia.md
    - tracking/deviations/13-11-far-aligned-regular-snap-points.md
    - tracking/deviations/13-11-flip-view-sets-its-offset-again.md
  modified:
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/src/scrolling/scroll_viewer_scroll_chaining.rs
    - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
    - crates/uno-element/tests/manipulations.rs
    - crates/uno-element/tests/input_rows.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - crates/uno-element/tests/scroll_viewer_snap_zoom.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json
    - tracking/deviations/05-10-no-system-direct-manipulation.md
    - tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md
    - .planning/phases/13-touch-and-scrolling/13-OWNER-CHECKS.md
    - .planning/phases/13-touch-and-scrolling/13-VALIDATION.md
    - .planning/phases/13-touch-and-scrolling/deferred-items.md

key-decisions:
  - "The walk of a release starts at the presenter, so an element of the template that keeps its fingers counts too"
  - "The lost last movement of a release without a coast stays, as in Uno, and has a record"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "The movement of a release stops at an element without the System bit; with the default mode the outer area still gets it"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#a_release_stops_at_an_element_without_system_mode"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#a_movement_of_a_descendant_goes_past_an_element_without_system_mode"
        status: pass
    human_judgment: false
  - id: D2
    description: "The nine active upstream tests of the direct manipulation run in the port"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/input_rows.rs#when_direct_manipulation_* (9)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Three differences have a record"
    requirement: CTRL-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer.rs#a_release_without_a_coast_leaves_its_own_movement_out"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/scroll_viewer_snap_zoom.rs#regular_far_snap_points_count_from_the_near_edge"
        status: pass
    human_judgment: false
  - id: D4
    description: "The owner answers the points and the three decisions"
    requirement: LAYT-05
    verification: []
    human_judgment: true
    rationale: "Only the owner's own answer counts; nothing is filled in"

duration: about 2 h 15 min
completed: 2027-01-01
status: complete
---

# Phase 13 Plan 11: The gap of the verification Summary

**An element whose ManipulationMode has no System bit now keeps the whole finger from every scroll area above it, the movement of the release included. The nine active upstream tests of the direct manipulation run in the port, and three differences that had no record have one.**

## One expectation is not the one of upstream

`When_DirectManipulationDisabled` has seven cases. For **TranslateX** and **TranslateRailsX** upstream expects that the page scrolls. Here it stays at 0, because the port follows WinUI, where the
System bit alone decides (`SystemManipulationModes`, InputServices.cpp). That was decided in 13-04 and stands in the record 07-13, `update-13-04`, which now names the two cases. No other expectation differs.

## The gap (truth 32)

`keeps_its_fingers` in `direct_manipulation.rs` is the one rule. `handle_down` asks it for the start and the join, and now the walk of a release asks it too.

- The walk stops at the first element that keeps its fingers, the inner ScrollViewer itself, its template parts, and everything between it and the outer one. The outer one's own mode does not shield it from a movement that reaches it.
- `chain_release` starts at the presenter of the inner ScrollViewer. Before, the walk started above it.
- The public `chain_scroll_from_descendant` does not ask the rule, as in Uno. A test holds that.

Red before, for a place in the inner area, between the two, and a template part:

```text
assertion `left == right` failed: the inner area keeps it, mode 0
  left: [(800.0, 18.0), (800.0, 18.0)]
 right: [(800.0, 0.0), (800.0, 0.0)]
```

The pairs are the offsets of the inner and the outer area, right after the release and after the glide. The test has five modes at three places. The counterpart is in the same test: with the default mode and with the System bit the outer one gets its 18 px.

## The nine upstream tests

None of them needed a change of the program.

| Upstream test `When_DirectManipulation...` | Result |
| --- | --- |
| `Inertial_Then_AllSubsequentEventsIgnored` | passes |
| `Inertial_Then_SubsequentManipulationStillPassingThrough` | passes |
| `Inertial_Then_ReverseScrollWorks` | passes: it ends at 313 px, the limit of the test is 200 |
| `Multiple_Then_RunsIndependently` | passes |
| `Multiple_Then_RunsIndependently_2` | passes |
| `MixedWithUIElementManipulation_Then_TopMostWins` | passes |
| `MixedWithUIElementManipulationInDifferentDirection_Then_TopMostWins` | passes |
| `MixedWithUIElementManipulation_Then_TopMostWinsAndChainingWorks` | passes: 620 and 1620 px |
| `Disabled`, seven cases | passes, two cases with the other expectation above |

The three that upstream has switched off stay `n/a`, now with that reason.

The two tests with two fingers were red at first: `each finger scrolls its own ScrollViewer: 0, expected 190`. The fault was in the helper of the test. It marked both fingers as primary, and a new primary press tells the port
that the earlier finger is gone. The injector of Uno marks none. Now only the first finger is primary, as Windows does it.

## The records

Each claim was read in the sources. Two were not quite right:

- **The last movement.** It is lost not only with `IsScrollInertiaEnabled` false, but also when the finger lifts too slowly to coast, at no more than 15 px per second, which is rare. Uno loses it in both cases, and WinUI cannot be read there. So it is no small fix that matches one of them, and it has a record and a test.
- **FlipView.** WinUI sets the offset too, out of `OnSelectedIndexChanged`, when the index changes. The difference is only a view with an unchanged index. No test shows it. In a trial with the call left out altogether, `lists_fluent`, `control_release`, `selectors` and `automation_tier2` stayed green, and each of the more than 130 final views stood exactly on a page. So the call could go, and the port would be as WinUI and Uno; that was not asked and is not done.
- **Regular snap points with Far** are as the report says: over 850 px with 100 px between the points, WinUI goes from 170 to 150, the port to 200.

## Commits

| Commit | What |
| --- | --- |
| `d4f01b47` | The plan |
| `4f93e20e` | Task 1: the gap |
| `a1bf81d7` | Task 2: the nine tests, the tracker, two records |
| `635194c1` | Task 3: three records and two tests |
| `e46f5213` | Task 2: names and asserts that `port-status` looks for |
| `5f8f9a94` | Task 4: the list for the owner and 13-VALIDATION.md |
| `4533835e` | Task 4: one sentence of 13-VALIDATION.md |
| `7f5188d8` | The first version of this summary |
| `cba312d9` | Two records and one row said more exactly |

The commit with the last version of this summary comes after these.

## Checks

| Check | Result |
| --- | --- |
| Workspace tests, on `e46f5213` | 6480 passed, 0 failed, 1 ignored, 1 left out (the injection test) |
| `cargo clippy` of the workspace, with `touch-page`, and for Linux | clean |
| `port-status`, `stub-gate`, `core-purity`, `skia-gate`, `xaml-check`, `size-report --check` | pass |
| `uno-theme-fluent` and `catalog` with `compiled` | 552 and 112 passed |
| `image-diff --all` | 83 pass; all 84 drawn files are byte for byte those in the folder of the earlier full run, which was for `6271a6dd` |
| `cargo xtask size` | 7,011,840 bytes, as in the log of that earlier run; the limit is 7,119,974 |
| `touch_page` with its feature | 3 passed |
| `build.ps1 -Mode Adapter`, then `input-fonts` | `routing` 215, `editing` 69, `page` 50 checks, all pass |
| `build.ps1 -Mode Touch` and `-Mode Release`, `serve-lan.mjs --check` | pass, 103 cases; `TouchPageRoot` is only in the package Touch |
| Injection test on Windows | **SKIPPED**: `InjectSyntheticPointerInput failed: Access is denied`. It counts as passed and shows nothing |

`port-status` was red once, with 30 lines for five tests: three had a name that the gate does not derive from the upstream name, and two had their asserts only in a helper. `e46f5213` corrects that, and the workspace
tests, clippy, the gates and the pictures ran again after it. `compiled` and `size` ran before it; it changes only names and asserts in one test file.

## Deviations from Plan

**1. [Rule 1 - Bug] The walk of a release starts at the presenter.** The plan names elements between the two areas and the inner area. A template part around the presenter can keep a finger too, and the start of a manipulation already stops there. Without this, the release would have gone past it. Commit `4f93e20e`.

**2. [Rule 3 - Blocking] Test files outside the list of the plan:** `scroll_viewer.rs` and `scroll_viewer_snap_zoom.rs` got one test each, as evidence for two records. The three new records are not in the list by name either, only in its truths. And `port-status` wanted other names, see above.

## For the merge

- `13-OWNER-CHECKS.md` still names `6271a6dd` as the commit to check, as asked. **The sentence after it, "What comes after it in phase 13 is documents", is not true any more:** `4f93e20e` changes the program. It has to change together with the hash.
- 13-VERIFICATION.md is not touched.

## Not checked

- A real finger, and macOS. CI has not run. For Linux there is only clippy.
- What WinUI does with the last movement of a release without a coast.

## Self-Check: PASSED

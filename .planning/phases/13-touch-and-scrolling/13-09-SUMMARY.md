---
phase: 13-touch-and-scrolling
plan: 09
subsystem: catalog
tags: [touch, catalog, feature, pinch, flip-view, context-flyout, ci]

requires:
  - phase: 13-02
    provides: "A button that is let go outside does not click"
  - phase: 13-04
    provides: "finger_with_id: two fingers at once in the headless host"
  - phase: 13-07
    provides: "One end for each gesture, so that a test can wait for the rest"
provides:
  - "The feature touch-page of the catalog and its page Touch"
  - "The checks of the owner with injected fingers, in a PC window and in one of the size of a phone"
  - "The browser entry opens Touch when the feature is on"
affects: [13-10]

actuals:
  tokens: 9420
  tasks: 2
  commits: 6
  plan_head_before: 1ad588bbde27f3a3178185389067edfac06e41c7
  plan_head_after: cb2a773a6dc822878a0bf8a125399f79a605e0b6

tech-stack:
  added: []
  patterns:
    - "A page for one purpose stands outside of pages/ and comes in with include_str behind a feature"

key-files:
  created:
    - apps/catalog/touch/Touch.xaml
    - apps/catalog/src/touch_page.rs
    - apps/catalog/tests/touch_page.rs
  modified:
    - apps/catalog/Cargo.toml
    - apps/catalog/src/pages.rs
    - apps/catalog/src/browser.rs
    - .github/workflows/ci.yml
    - .planning/phases/13-touch-and-scrolling/13-09-PLAN.md

key-decisions:
  - "Inside a ScrollViewer the check wants no menu after 1 s and one after 1.4 s, as in WinUI (decided after a stop)"
  - "The content of the page is at most 480 px wide, so the picture is always larger than its area"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "One page has everything that the five success criteria name, and it loads at 1024 x 720 and 360 x 640"
    requirement: LAYT-05
    verification:
      - kind: integration
        ref: "apps/catalog/tests/touch_page.rs#the_page_loads_at_both_sizes"
        status: pass
    human_judgment: false
  - id: D2
    description: "Each check of the owner works with injected fingers"
    requirement: TREE-14
    verification:
      - kind: integration
        ref: "apps/catalog/tests/touch_page.rs#every_check_of_the_owner_works_headless"
        status: pass
    human_judgment: false
  - id: D3
    description: "The normal build has no page Touch"
    verification:
      - kind: integration
        ref: "apps/catalog/tests/touch_page.rs#the_normal_build_has_no_touch_page"
        status: pass
      - kind: other
        ref: "size and marker of the release build, see the table"
        status: pass
    human_judgment: false
  - id: D4
    description: "The page under a real finger"
    verification: []
    human_judgment: true
    rationale: "Plan 13-10: the owner does it"

duration: 80min
completed: 2026-12-31
status: complete
---

# Phase 13 Plan 09: The page for the check with a finger Summary

**The catalog has a page "Touch" behind the cargo feature `touch-page`: a list of 1000 rows, a FlipView, a button, a picture to zoom and two elements with a context menu. A test does every check of the owner on it with injected fingers, in two window sizes. The normal build has the same size as before and nothing of the page in it.**

## Commits

| Commit | What |
| --- | --- |
| `f1e6f8a8` | Task 1, red: the feature and the two tests |
| `89ba8589` | Task 1, green: the page, its module, the browser entry |
| `08d0dba8` | Task 2, red: the checks of the owner |
| `0b9a344e` | Task 2, green: the time of the menu inside a ScrollViewer, and the sentence in the plan |
| `123a8fc2` | The line in ci.yml |
| `cb2a773a` | The arrow and the track are checked by their exact way |

## The normal build does not know the page

Release build of the catalog, in the same folder:

| File | Size in bytes | `TouchPageRoot` | `GroupedListView`, a word that every build has |
| --- | --- | --- | --- |
| before the plan | 20,895,744 | not found | found |
| after, normal | 20,895,744 | not found | found |
| after, with `touch-page` | 20,914,688 | found | found |

`--page Touch` with the normal file ends with `unknown page Touch` and exit 1; with the other file it draws the page.

`hello` (`cargo xtask size`): 6,965,760 bytes before and after; the limit is 7,119,974.

## Red runs

| Task | Test | Message |
| --- | --- | --- |
| 1 | `the_page_loads_at_both_sizes` | `the page Touch: "unknown page Touch"` |
| 2 | `every_check_of_the_owner_works_headless` | `TouchHoldInside: open after one second, before the release`, left 0, right 1 |

Two tests were not red on their own, because what they check was right already. `the_normal_build_has_no_touch_page` is a guard. The other checks of the owner were green as soon as the test itself was right. Their red side is the next table.

## Each check can fail

Each line is one fault that was put into a copy of the test, or into the page while it ran. The copy is not in the repository.

| Check | What was broken | Message |
| --- | --- | --- |
| Menu, plain page | the finger lifts after half a second | `open before the release`, 0 instead of 1 |
| | no ContextFlyout | `open before the release`, 0 instead of 1 |
| | the tap goes beside the item | the status is still `Nothing yet` |
| | the menu goes away after the lift | `still open after the release`, 0 instead of 1 |
| Menu, inside | the page cannot pan, so WinUI's extra wait is gone | `not open yet after one second`, 1 instead of 0 |
| | the finger lifts after one second | `open before the release`, 0 instead of 1 |
| | the tap goes beside the item | the status is still `Nothing yet` |
| | the menu goes away after the lift | `still open after the release`, 0 instead of 1 |
| List | the finger goes 5 % further than the test says | `the finger moved -100 px, the row -106` |
| | the list cannot scroll, the page moves instead | `the page stands still`, 78 instead of 28 |
| Flick | the finger rests before it lifts | `it glides on from 2.195 to 2.195` |
| Scroll bar | the click goes beside the arrow | `VerticalSmallIncrease: moved by 6` |
| | the click goes beside the track | `VerticalLargeIncrease: moved by 0` |
| FlipView | a slow swipe that ends before the middle | page 0 instead of 1 |
| | a fast swipe upwards | page 1 instead of 2 |
| Button | the slide stays on the button | `at rest as soon as the finger is beside it` |
| | the finger is back on the button when it lifts | `let go beside it`: `Clicked 1 times` instead of 0 |
| | the slide goes up and down instead of sideways | `no pan has taken the finger`, 0 captures instead of 1 |
| | the finger does not come back | `pressed again` |
| Zoom | one finger only | `zoom from 1 to 1` |
| | `ZoomMode` is Disabled | `zoom from 1 to 1` |
| | the centre of the fingers moves by 5 px | `the number is at 169.07 instead of 172.88` |
| | the finger that is left rests | `one finger goes on`: the number did not move |
| | the tap goes beside button A | the status is still `Nothing yet` |
| Normal build | `"Touch"` in the list without its condition | the list has eleven names instead of ten |

The click beside the arrow showed that the first limits for it, 10 to 60 px, were loose. The test now wants 16 px for the arrow and the height of the list for the track, each within 1 px (`cb2a773a`).

## Checks

All on `cb2a773a`, the last commit that changes the program or a test:

| Check | Result |
| --- | --- |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| The same for the catalog with `touch-page`, and with `compiled,touch-page` | exit 0 each |
| `cargo test --workspace --no-fail-fast`, without the test below | exit 0; 327 results, 6240 passed, 0 failed, 1 ignored, 1 skipped |
| `cargo test -p catalog --features touch-page --test touch_page` | 3 passed, about 70 s |
| `cargo test -p uno-theme-fluent --features compiled` | 506 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 112 passed, 0 failed |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| The golden tests of uno-host-headless, hello and the catalog, `image-diff --all` | exit 0 |
| Compiled catalog pictures against those of the loader | pass |
| Pictures byte for byte against those of `1ad588bb` | 84 and 65 (compiled) files, all the same |
| `xaml-check`, `size-report --check`, `stub-gate`, `core-purity`, `skia-gate` | exit 0 each |
| `cargo check -p catalog --target wasm32-unknown-emscripten`, with and without the feature | exit 0 |
| `Cargo.lock`, `apps/catalog/pages`, `build.rs`, `src/generated`, goldens, size budget | no change against `1ad588bb` |

Skipped: `synthetic_touch_and_pen_streams_arrive_as_input_events` in crates/uno-host-win32. It takes the focus of the desktop here and is fixed on another branch.

The page was also drawn at both sizes, light and dark, at three places of its scroll area, and all twelve pictures were looked at: nothing is cut off, nothing overlaps. In the dark ones the window has no background of its own and the shell shows light text on white; the build of `1ad588bb` draws the page Lists in the same way.

## Deviations from Plan

**1. The plan asked for a menu after one second on both elements.** Inside a ScrollViewer it comes after 1.3 s, and that is right: WinUI waits 500 ms more in something that can pan (ContextMenuProcessor.cpp:21, 78-113, at 14364e6c). The work stopped there and the coordinator chose: no menu after 1 s, one after 1.4 s. The sentence in `13-09-PLAN.md` was corrected in the same commit, `0b9a344e`. No product code changed.

**2. The picture has 24 numbered cells with lines between them, not numbered lines.** The number of a line at the edge would leave the view at once when somebody zooms.

**3. More than the behaviour list asks for:** the flick, the arrow and the track of the list by mouse, the slide back onto the button, the finger that is left after a pinch, and the tap in the zoomed picture. They are points of the owner's list in 13-10, and the plan wants every check to have run before.

**4. The text at the top counts too** (`2: Button A`), so that the same item twice still changes it.

**5. The two windows run on two threads of one test,** which halves its time.

## For 13-10

- Inside the ScrollViewer the menu comes after 1.3 s. "About a second" is too short there.
- A slow swipe turns the page only past the middle, a fast one always.
- The first 10 px of a pinch are not made up for. So the number can stand a few pixels beside the middle of the fingers, and this way grows with the zoom. The point between the fingers stays.
- The browser entry opens the page by itself with `--features touch-page`; build.ps1 needs no argument for it.
- At the merge with 13-08: after the second finger lifts, `two_fingers_zoom` wants the same zoom factor and a number that follows the last finger. By the plan of 13-08 no zoom goes on there, because the last finger moves on for more than 100 ms. If that test fails after the merge, look there first.
- `tools/wasm/scenarios/catalog.mjs` counts the pages of the shell, with Settings as number 10. With the feature Settings is number 11, so that scenario does not fit the package with the page.
- No text on the page names a time.
- The feature has no effect together with `compiled`.

## Findings outside this plan

- In the menu of the catalog "Buttons" stands further to the right than the other entries. The build of `1ad588bb` shows the same.

## Not proven here

- A real finger, and the page in a browser: only its compilation was checked.
- The other test files of the catalog with the feature on. CI runs only `touch_page` with it.
- macOS, Linux and arm64: only CI can show it. How long the new test takes there is not known.
- High contrast and a larger text on this page.

## Self-Check: PASSED

The files are there, the six commits are in the branch, no stub is left in them, and every command of both tasks passed on `cb2a773a`, the workspace run with the one test left out as said above. `port-status --check` passed again with this summary in place.

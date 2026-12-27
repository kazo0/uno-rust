---
phase: 11-popup-event-and-lost-edit-fixes
plan: 01
subsystem: ui
tags: [flyout, menu-flyout, popup, placement, size-changed]

requires:
  - phase: 05-elements
    provides: FlyoutBase, Popup and the layout manager's SizeChanged queue
  - phase: 09-xaml-compiler-and-theme-trimming
    provides: the compiled catalog and compiled_popups.rs
provides:
  - A flyout, menu and sub-menu are placed with the presenter's live size on every open
  - Placement again on the presenter's SizeChanged while open
  - apps/catalog/tests/popup_lifecycle.rs, first open and reopen of the catalog's own popups
affects: [11-04, 11-14, flyouts, popups]

actuals:
  tokens: 15300
  tasks: 2
  commits: 5
  plan_head_before: 9c615651031894620db5977c30dd0cd8d6eea689
  plan_head_after: b1529c692800eb7476779645d6716004a62b9664

tech-stack:
  added: []
  patterns:
    - "Measure a popup's presenter after the popup opened: style and template only apply to a live element"

key-files:
  created:
    - apps/catalog/tests/popup_lifecycle.rs
  modified:
    - crates/uno-element/src/flyout_base.rs
    - crates/uno-element/src/menu_flyout_sub_item.rs
    - crates/uno-element/src/menu_flyout_presenter.rs
    - crates/uno-element/tests/flyout.rs
    - crates/uno-element/tests/flyouts.rs

key-decisions:
  - "The placement at open runs once the presenter is live, instead of before Popup::set_is_open"
  - "A forced Width or Height is cleared at open, as in Uno, not set to NaN as in WinUI"

patterns-established:
  - "The effective side of a placement is local; the state keeps the side the app asked for"

requirements-completed: [TREE-08, CTRL-02]

coverage:
  - id: D1
    description: "The first open of the catalog's Flyout, MenuFlyout and sub-menu has the bounds of the second, in the first drawn frame, inside the window and beside its target"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/popup_lifecycle.rs (loader and --features compiled)"
        status: pass
    human_judgment: false
  - id: D2
    description: "A flyout or sub-menu whose presenter changes size while open is placed again; an oversized flyout is reduced, does not loop, and gets its size back"
    requirement: TREE-08
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#content_that_grows_while_open_places_the_flyout_again"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#a_flyout_larger_than_the_window_is_reduced_and_gets_its_size_back"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/flyouts.rs#an_item_added_to_an_open_sub_menu_places_it_again"
        status: pass
    human_judgment: false
  - id: D3
    description: "Opened and the focus move come once per open, and a handler may hide the flyout during placement"
    requirement: TREE-08
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#opened_and_focus_come_once_however_often_the_flyout_is_placed"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/flyout.rs#hiding_from_size_changed_or_opened_is_safe"
        status: pass
    human_judgment: false

duration: 24min
completed: 2026-12-27
status: complete
---

# Phase 11 Plan 01: Flyout Placement Summary

**Flyouts, menus and sub-menus are measured and placed once their presenter is live, and placed again on its SizeChanged, so the first open has the place of every later open.**

## Performance

- **Duration:** 24 min
- **Started:** 2026-12-27T05:08:53Z
- **Completed:** 2026-12-27T05:32Z
- **Tasks:** 2
- **Files:** 6 (1 created, 5 modified)

## Accomplishments

- The presenter was measured before it entered the tree, without its style and template. `on_popup_opened` now measures the live presenter and places it before the focus move and `Opened`.
- `on_presenter_size_changed` places an open flyout again. The `presenter_resized` mark stops a placement that the placement itself caused (T-11-01). The handler finds the flyout through the popup's weak reference, and no borrow of the state is held across a call (T-11-02).
- Each placement reads a live target's bounds again and starts from the side the app asked for. A flipped side is no longer written back.
- A size forced by an earlier placement is undone at the start of every open.
- Sub-menus use the same measuring and the same target bounds; the copy of the bounds function in `menu_flyout_sub_item.rs` is gone.
- When only the size of a presenter is reduced, the content is invalidated, so the layout pass that raised SizeChanged arranges it again. Without this the first frame would show the old size.

## Task Commits

1. **Task 1: the catalog's own flyouts** - `9a74ebf4` (test), `28c1a4a3` (fix), `b1529c69` (fix, found in review of the diff)
2. **Task 2: sub-menus** - `58adf028` (test), `dc692646` (fix)

## Red tests (D-04)

Run against the code before each fix:

| Test | How it failed |
|------|---------------|
| popup_lifecycle `first_open_matches_the_second` | Flyout at (18, 32), then (1, 0) |
| popup_lifecycle `an_open_flyout_does_not_cover_its_button` | flyout y 32-86 over the button at y 56-89 |
| popup_lifecycle `first_sub_menu_open_matches_the_second` | in the window's corner, x 1023 (outside), then 794 |
| flyout `first_open_is_placed_with_the_size_the_template_gives` | (160, 156), expected (140, 116) |
| flyout `first_full_open_is_centred_with_the_maximum_size_of_the_style` | at (0, 0), expected (100, 100) |
| flyout `reopen_with_new_content_of_the_same_size_is_placed_beside_the_target` | (200, 196), expected (140, 116) |
| flyout `first_open_at_every_edge_and_corner_stays_inside_the_window` | placement Left covers the target |
| flyout `content_that_grows_while_open_places_the_flyout_again` | y stayed 56 |
| flyout `a_size_change_follows_a_target_that_moved_but_keeps_a_point` | stayed at the old target |
| flyout `a_flyout_larger_than_the_window_is_reduced_and_gets_its_size_back` | 400x200 kept in a 1000x1000 window |
| flyout `a_flyout_that_outgrows_the_window_is_reduced_in_the_same_layout` | height 400, expected 220 |
| flyout `opened_and_focus_come_once_however_often_the_flyout_is_placed` | failed on the place, not on the counts |
| flyouts `first_sub_menu_open_near_an_edge_lies_inside_the_window_beside_its_item` | x 390-480 in a 400 px window |
| flyouts `an_item_added_to_an_open_sub_menu_places_it_again` | first open outside the window |

These passed before the change too and guard it: `reopen_at_the_same_size_uses_the_present_target_and_window`, `hiding_from_size_changed_or_opened_is_safe`. `a_full_flyout_shown_at_a_point_keeps_its_own_size` was written with its fix; with the fix taken out it fails with a size of 1x1 instead of 80x40.

No existing test was changed.

## Verification

| Command | Result |
|---------|--------|
| `cargo test -p uno-element` (all targets) | 3029 passed, 0 failed, 1 ignored |
| `cargo test -p catalog --test popup_lifecycle` | 4 passed |
| `cargo test -p catalog --features compiled --test compiled_popups --test popup_lifecycle` | 4 and 4 passed; `compiled_popups.rs` unchanged |
| `cargo test -p catalog` (all targets, goldens included) | all passed, no image changed; run before the last commit |
| `cargo test -p uno-theme-fluent --test keyboard_accelerator_pages --test template_contract` | 4 and 12 passed; run before the last commit |
| `cargo test -p uno-xaml --test loader` | 24 passed; run before the last commit |
| `cargo clippy -p uno-element -p catalog --all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |

After the last test run only the line breaks of one doc comment changed. `Cargo.lock` is unchanged. The repository has no `cargo fmt` check, and its files are not in rustfmt's layout, so none was run.

## Deviations from Plan

**1. [Rule 1 - Bug avoided] Width and Height are cleared at open, not set to NaN**
- **Issue:** a local NaN hides a Width or Height from `FlyoutPresenterStyle`, which existing tests rely on (`menu_flyout_with_presenter_size`).
- **Fix:** `clear_value`, as Uno does for the same reason (`FlyoutBase.cs:1114`). WinUI sets NaN (`FlyoutBase_partial.cpp:1298-1300`), so a style's Width has no effect there. Full still starts at 1x1.

**2. [Rule 1 - Bug avoided] The placement at open moved to just after the popup opens**
- **Issue:** a placement before the open cannot know the size. If new content has the size of the old one, no SizeChanged corrects it.
- **Fix:** place in `on_popup_opened`, before focus and `Opened`.

**3. Full at a point does not start at 1x1 (differs from WinUI, see Left open)**
- **Issue:** WinUI sets 1x1 for Full (`FlyoutBase_partial.cpp:1288-1296`), and a placement at a point gives back the size it was given (:3616-3621). Read literally, the flyout stays 1x1.
- **Choice:** Full at a point keeps its own size, as before this plan and as in Uno, whose `PopupPanel.PlacementArrangeOverride` passes the desired size to `UpdateTargetPosition` and never forces a size at a point (`FlyoutBase.cs:996`).

**4. [Rule 3 - Blocking] One file outside the plan: `menu_flyout_presenter.rs`**
- **Issue:** the size handler needs the presenter's owner item, and there was a setter but no getter.
- **Fix:** `owner_sub_item`, taken out of `close_sub_menu`. No plan of this wave lists the file.

**5. Clippy ran on the two touched crates**, not on the workspace, as the orchestrator asked.

## Differences from WinUI that remain

- **SizeChanged on a reopen:** WinUI clears an element's layout information when it enters the tree (`uielement.cpp:1494`), so every open raises SizeChanged. The port raises it only for a new size. The placement at open makes up for it for flyouts and sub-menus; app handlers on a presenter still see fewer events.
- **Sub-menus:** WinUI overlaps the item by 4 px, limits the presenter's MaxWidth and MaxHeight to the window, and aligns the bottom edges when there is no room below (`CascadingMenuHelper.cpp:962-1110`). The port does none of this, so a sub-menu taller than the window still runs over its bottom edge.
- **Right-to-left targets and placement by default:** WinUI swaps Left and Right for a right-to-left target and calls `AutoAdjustPlacement` when Placement is not set (`FlyoutBase_partial.cpp:1803-1818`). `perform_placement` did neither before and does not now.

## Left open

- **For the owner:** whether Full shown at a point follows Uno (its own size, what the port does) or a literal reading of WinUI (1x1). D-02 names Uno for edge cases, so Uno was taken.
- The differences from WinUI above: the sub-menu limits, right-to-left placement and `AutoAdjustPlacement`.

## Issues Encountered

None.

## User Setup Required

None.

## Next Phase Readiness

11-04 and 11-14 can extend `popup_lifecycle.rs`. The orchestrator still has to run the full workspace suite and `port-status --check`.

## Self-Check: PASSED

The six files exist, and the five task commits are ancestors of HEAD.

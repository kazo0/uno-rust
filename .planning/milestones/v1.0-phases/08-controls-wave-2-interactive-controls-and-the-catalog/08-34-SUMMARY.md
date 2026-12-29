---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 34
subsystem: input
tags: [focus, navigation-view, items-repeater, scroll-viewer, keyboard, a11y, gap-closure]

requires:
  - phase: 08-29
    provides: catalog_focus.rs, Frame focus moves, ScrollViewer pointer focus
  - phase: 08-27
    provides: asynchronous GotFocus/LostFocus, support::drain_posted_work
provides:
  - NavigationView OnRepeaterGettingFocus (Tab entry lands on the selected item; Tab inside a root repeater leaves it)
  - InputDeviceCache last-input-device tracking; GettingFocus/LosingFocus report the real FocusInputDeviceKind
  - ItemsRepeater ViewManager focus pinning (UpdateFocusedElement, MoveFocusFromClearedIndex, FindFocusCandidate)
  - 8 ported rows (5 ViewManagerTests, RepeaterTests VerifyFocusedItemIsRecycledOnCollectionReset, Given_ScrollViewer When_Key_Press_Can_Scroll/Must_Scroll)
  - exact shell Shift+Tab check (catalog_focus.rs shell_shift_tab_enters_menu_on_selected_item)
affects: [08-49 (catalog_a11y Shift+Tab count-only compromise can now be tightened), G7 verification]

actuals:
  tokens: 17753
  tasks: 3
  commits: 3
plan_head_before: a3770ef165133b3134f39745c4cec306b50716fa
plan_head_after: 4899b2d183a7b7b4a114a4724f35613317c1886d

tech-stack:
  added: []
  patterns:
    - "Changing-focus args take InputDevice from the root's last input device (RootInputState.last_input_device), set from keyboard and pointer input before dispatch"
    - "Fluent-template rows that uno-element cannot load live in crates/uno-theme-fluent/tests with a Port of / Tests header"

key-files:
  created:
    - crates/uno-theme-fluent/tests/navigation_fluent.rs
    - tracking/deviations/08-34-repeater-focus.md
  modified:
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/tests/navigation_view.rs
    - crates/uno-element/tests/items_repeater.rs
    - apps/catalog/tests/catalog_focus.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewManagerTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/RepeaterTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json

key-decisions:
  - "OnRepeaterGettingFocus needs args.InputDevice() == Keyboard. The port always reported None, so InputDeviceCache's last-input-device tracking is ported (keyboard, gamepad keys, pointer by device; a pointer replay does not overwrite it) and raise_changing_focus_event reads it as WinUI's GetLastFocusInputDeviceKind does"
  - "ViewManager keeps WinUI's and Uno's cleared-index quirk: ClearElementToElementFactory reads virtInfo.Index after MoveOwnershipToElementFactory reset it to -1, so focus goes to the first realised element. Two upstream expectations that are [Ignore]d for Issue 1018 assert WinUI's result instead (tracking/deviations/08-34-repeater-focus.md)"
  - "The Given_ScrollViewer key rows and focused_pane_item_scrolls_into_view run against the real Fluent NavigationView in crates/uno-theme-fluent/tests/navigation_fluent.rs, because uno-element's suite cannot load the theme. No ScrollViewer engine change was needed: focus-driven BringIntoView already existed and only lacked a test on the Fluent pane"
  - "catalog_a11y.rs was left alone, as the plan says (08-49 tightens it)"

patterns-established:
  - "A NavigationView menu repeater's GettingFocus handler is registered with the other part handlers and removed on re-template"

requirements-completed: [CTRL-03, A11Y-02]

coverage:
  - id: D1
    description: "Tab/Shift+Tab entering a NavigationView menu repeater from outside lands on the selected item; arrow keys are not redirected; Tab from inside the repeater leaves it; a selection in another root repeater is not redirected"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/navigation_view.rs#getting_focus_from_outside_redirects_to_selected_item"
        status: pass
    human_judgment: false
  - id: D2
    description: "Catalog shell: Shift+Tab from the page into the menu lands exactly on the selected item (RangeProgress), and Tab from it leaves the menu. Without the port it lands on TabView (the last item)"
    requirement: A11Y-02
    verification:
      - kind: e2e
        ref: "apps/catalog/tests/catalog_focus.rs#shell_shift_tab_enters_menu_on_selected_item"
        status: pass
    human_judgment: false
  - id: D3
    description: "ItemsRepeater pins the focused realised element in every ancestor repeater, releases the pin when focus moves, moves focus to FindFocusCandidate when the focused element is cleared, and leaves no pin behind on a source reset (5 ViewManagerTests rows + RepeaterTests row)"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/items_repeater.rs (can_pin_focused_elements, can_reuse_elements_during_unique_id_reset, can_change_focus_after_unique_id_reset, validate_focus_move_on_element_cleared, validate_focus_move_on_element_cleared_with_unique_ids, verify_focused_item_is_recycled_on_collection_reset)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Down in the Fluent NavigationView pane focuses the next item without scrolling while it is in view, and scrolls the pane to keep the 21st item in view; a keyboard-focused item below the pane viewport is scrolled fully into view"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs (when_key_press_can_scroll, when_key_press_must_scroll, focused_pane_item_scrolls_into_view)"
        status: pass
    human_judgment: false

duration: 74min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 34: NavigationView keyboard focus entry, repeater focus pinning and pane scroll-into-view Summary

**Shift+Tab into the catalog shell menu now lands on the selected item (ported NavigationView::OnRepeaterGettingFocus, backed by a ported last-input-device cache). ItemsRepeater pins the focused element so it is not recycled. Eight upstream rows are ported, and focused items in the Fluent pane scroll into view.**

## Performance

- **Duration:** 74 min
- **Started:** 2026-12-20T10:32:54Z
- **Completed:** 2026-12-20T11:46:57Z
- **Tasks:** 3
- **Files modified:** 12

## Accomplishments

- `NavigationView::OnRepeaterGettingFocus` (NavigationView.cpp:2854-2955) with `OnPreviewKeyDown`/`OnKeyDown`'s `m_TabKeyPrecedesFocusChange`, `GetParentRootItemsRepeaterForContainer` and `GetContainerForIndexPath(lastVisible)`. The handler is registered on the left/top menu and footer repeaters.
- `InputDeviceCache` last-input-device tracking in `RootInputState`. `GettingFocusEventArgs`/`LosingFocusEventArgs.InputDevice` now report Keyboard, Mouse, Touch, Pen or GameController instead of always None.
- ViewManager focus pinning: `UpdateFocusedElement`, `OnFocusChanged`/`EnsureEventSubscriptions`, `MoveFocusFromClearedIndex` and `FindFocusCandidate`, hooked into the element-factory and animator clear paths.
- Ported 8 rows and flipped them to `ported`. The ViewManagerTests, RepeaterTests and Given_ScrollViewer trackers have no `not ported at the Phase 8 close` rows left.

## Task Commits

1. **Task 1 (tracer): Shift+Tab into the catalog shell menu lands on the selected item** - `80951eb` (feat)
2. **Task 2: ViewManager focus pinning and the 6 repeater rows** - `b63102b` (feat)
3. **Task 3: focused pane item scrolls into view; ScrollViewer key-press rows** - `4899b2d` (feat)

## Verification

- Task 1: `cargo test -p uno-element --test navigation_view` 47 passed; `cargo test -p catalog --test catalog_focus` 2 passed (5 including the later tests before they moved); `cargo xtask stub-gate` exit 0; `cargo xtask core-purity` exit 0. Tracer gate: the verify passed end to end before expansion. RED evidence: with the redirect disabled, `shell_shift_tab_enters_menu_on_selected_item` fails with `got Some("TabView")`.
- Task 2: `cargo test -p uno-element --test items_repeater --test items_repeater_scroll` 43 + 58 passed. RED evidence: with the focus subscriptions disabled, all 6 rows fail.
- Task 3: `cargo test -p uno-theme-fluent --test navigation_fluent` 3 passed; `cargo test -p uno-element --test scroll_viewer --test bring_into_view` 58 + 5 passed; stub-gate exit 0. RED evidence: with focus-driven BringIntoView disabled, `when_key_press_must_scroll` and `focused_pane_item_scrolls_into_view` fail.
- Other targets touched by the input-device change: focus 41, focus_async 12, focus_tab 23, focus_visuals 19, focus_xy 29, frame_navigation 39, keyboard 15, keyboard_accelerators 34, all passing.
- Full `cargo test --workspace --no-fail-fast` (CARGO_BUILD_JOBS=4): 244 test result lines. Two targets failed only with `StorageFull` (OS error 112, the X: disk filled up during the run): `catalog --test goldens_catalog` and `hello --test combined`. Both pass on rerun (5/5 and 3/3). `cargo xtask port-status --check --test-log <workspace log>`: exit 0. `cargo xtask core-purity`: exit 0.
- Acceptance: `grep -c 'fn on_repeater_getting_focus'` = 2 (≥1). `catalog_focus -- --list | grep -c shell_shift_tab_enters_menu_on_selected_item` = 1. The `not ported at the Phase 8 close` count is 0 in ViewManagerTests, RepeaterTests and Given_ScrollViewer.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Changing-focus args always reported InputDevice = None**
- **Found during:** Task 1
- **Issue:** `raise_changing_focus_event` hard-coded `FocusInputDeviceKind::None`, so the WinUI condition `args.InputDevice() == Keyboard` in OnRepeaterGettingFocus could never hold.
- **Fix:** Ported `InputDeviceCache::SetLastInputDeviceType` from KeyboardInputProcessor.cpp:97-105 and PointerInputProcessor.cpp:217-246 into `input_manager.rs`, and `GetLastFocusInputDeviceKind` (focusmgr.cpp:2908) into `focus_manager.rs`.
- **Files modified:** crates/uno-element/src/input_manager.rs, crates/uno-element/src/focus_manager.rs
- **Commit:** 80951eb

**2. [Rule 1 - Test fixture] The test NavigationViewItem template's presenter was a tab stop**
- **Found during:** Task 1
- **Issue:** The uno-element test item template's `NavigationViewItemPresenter` was focusable, so Tab walked into the presenter. The Fluent template sets `IsTabStop="false"` on it.
- **Fix:** The test template now sets `IsTabStop = false` on the presenter, as Fluent does.
- **Files modified:** crates/uno-element/tests/navigation_view.rs
- **Commit:** 80951eb

**3. [Fidelity decision] Two repeater-row expectations follow WinUI's behaviour, not upstream's [Ignore]d assertions**
- **Found during:** Task 2
- **Issue:** WinUI's (and Uno's) `ClearElementToElementFactory` passes the index after `MoveOwnershipToElementFactory` has reset it to -1. Focus therefore goes to the first realised element, not the neighbour of the cleared item. Uno `[Ignore]`s the rows (Issue 1018).
- **Fix:** The port keeps upstream behaviour. The "last element deleted" step of both ValidateFocusMove rows and the final focus check of CanReuseElementsDuringUniqueIdReset assert WinUI's result. Every other step asserts the upstream values. The details are in tracking/deviations/08-34-repeater-focus.md.
- **Commit:** b63102b

**4. [Rule 3 - Blocking] The Fluent rows cannot run in uno-element's test suite**
- **Found during:** Task 3
- **Issue:** The plan put When_Key_Press_Can_Scroll/Must_Scroll and `focused_pane_item_scrolls_into_view` in `crates/uno-element/tests/scroll_viewer.rs` with a Fluent NavigationView. uno-element's tests cannot load the theme, because uno-theme-fluent depends on uno-element.
- **Fix:** They live in `crates/uno-theme-fluent/tests/navigation_fluent.rs`, which has a `Tests:` header citing Given_ScrollViewer.cs, so port-status maps the rows. No engine change was needed in scroll_viewer.rs or navigation_view.rs for Task 3: the focus-driven BringIntoView (focus_manager.rs to scroll_viewer_focus.rs) already scrolled the pane, and the rows had only lacked a Fluent-template test.
- **Commit:** 4899b2d

**Total deviations:** 4 (2 blocking fixes, 1 test-fixture fix, 1 fidelity decision). **Impact:** all plan truths hold. The input-device change makes `InputDevice` correct for every GettingFocus/LosingFocus consumer, and no existing test changed.

## Threat Model

- T-08-45 (redirect loop): redirection happens only when focus enters the root repeater from outside, or when Tab/Shift+Tab leaves it. The search that skips the repeater's items stops if it sees the same candidate twice. Both directions are tested (navigation_view and catalog_focus tests).
- T-08-46 (pin leak): pins are released when focus moves (`UpdateFocusedElement`) and cleared when an element goes to the element factory. `can_change_focus_after_unique_id_reset`, `can_pin_focused_elements` and `verify_focused_item_is_recycled_on_collection_reset` assert that the pin count returns to 0.
- T-08-SC: no package was installed.

## Issues Encountered

- The X: disk filled up during the full workspace run (other parallel worktrees), so two golden-writing targets failed with OS error 112. Both pass on rerun.

## Next Phase Readiness

- 08-49 can tighten catalog_a11y's Shift+Tab check from count-only to exact. catalog_focus already compares the shell stop exactly.

## Self-Check: PASSED

- Files: crates/uno-theme-fluent/tests/navigation_fluent.rs, tracking/deviations/08-34-repeater-focus.md exist.
- Commits 80951eb, b63102b, 4899b2d are ancestors of HEAD.

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 29
subsystem: input
tags: [focus, frame, navigation, pointer, scroll-viewer, catalog, a11y]

requires:
  - phase: 08-27
    provides: asynchronous LostFocus/GotFocus, FocusAsyncOperation, support::drain_posted_work
  - phase: 07
    provides: Frame navigation, Page.OnLoaded default focus, ScrollViewer
provides:
  - Frame.SetContent focus move (Uno MoveFocusFromCurrentContent) on Navigate, GoBack/GoForward and SetNavigationState
  - IsLeavingFrame exclusion in focus_properties::are_all_ancestors_visible
  - Uno's empty-space pointer unfocus (PointerManager ProcessPointerDown/CompletePointerUp)
  - ScrollViewer OnPointerPressed/OnPointerReleased pointer focus (ScrollViewer.MuxInternal.cs)
  - apps/catalog/tests/catalog_focus.rs shell_navigation_keeps_keyboard_focus
affects: [08-34 (ScrollViewer key rows), catalog keyboard path, G6/G7 verification]

actuals:
  tokens: 11700
  tasks: 3
  commits: 3
plan_head_before: a1186ebc035329bf8944e218e5c70b948a368f66
plan_head_after: 003ae14b72f5578e1d7596e6a6afcf288d42d636

tech-stack:
  added: []
  patterns:
    - "Frame content swaps go through frame::set_content, which moves focus out of the outgoing page first"
    - "Empty-space unfocus is keyed on PointerUpdateKind; tests that want it send update kinds 1/2 like a real host"

key-files:
  created:
    - apps/catalog/tests/catalog_focus.rs
    - tracking/deviations/08-29-frame-and-pointer-focus.md
  modified:
    - crates/uno-element/src/navigation/frame.rs
    - crates/uno-element/src/focus_properties.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/scrolling/scroll_viewer_mux_internal.rs
    - crates/uno-element/tests/frame_navigation.rs
    - crates/uno-element/tests/focus_async.rs
    - crates/uno-element/tests/scroll_viewer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ScrollViewer.cs.json

key-decisions:
  - "Frame focus follows Uno's Frame.MoveFocusFromCurrentContent (before the content swap, page marked IsLeavingFrame). WinUI's Frame has no focus code and relies on its leaving-tree focus handling; the results the rows assert are the same"
  - "The catalog check asserts WinUI/Uno behaviour, not the plan's 'focus lands inside the new page': focus outside the Frame stays put, and focus inside the old page moves to the next stop outside the frame. Focus is never null, and Tab from where it lands reaches the new page"
  - "Empty-space unfocus is Uno-only (WinUI focuses the root ScrollViewer). It is keyed on PointerUpdateKind LeftButtonPressed/Released as in Uno, so events with no update kind are unaffected"
  - "ScrollViewer press focus is in scroll_viewer_mux_internal.rs, because each upstream file maps to one Rust file. m_templatedParentHandlesMouseButton and m_isFocusableOnFlyoutScrollViewer have no setter, because this port has no CalendarView and no FlyoutPresenter template ScrollViewer"

patterns-established:
  - "Uno IsLeavingFrame is a thread-local address checked by are_all_ancestors_visible, set only for the duration of the focus move"

requirements-completed: [A11Y-02]

coverage:
  - id: D1
    description: "Frame.Navigate/GoBack move focus held inside the outgoing page to the next focus stop outside it, or clear it and let the new page take default focus; focus outside the frame is left alone (5 When_Page_Navigates_* rows plus the 2 existing Without_Outer_Wrapper rows)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "cargo test -p uno-element --test frame_navigation (39 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Catalog shell keyboard navigation (Tab into the menu, Down, Enter) keeps focus, Tab then reaches the new page, and navigating with focus inside a page hands focus to a live element outside it"
    requirement: A11Y-02
    verification:
      - kind: e2e
        ref: "apps/catalog/tests/catalog_focus.rs#shell_navigation_keeps_keyboard_focus"
        status: pass
    human_judgment: false
  - id: D3
    description: "Tapping empty space clears focus (When_Tapped_Empty_Space)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/focus_async.rs#when_tapped_empty_space"
        status: pass
    human_judgment: false
  - id: D4
    description: "Pressing a ScrollViewer focuses the ItemsControl in its content (When_ScrollViewer_Pressed)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/scroll_viewer.rs#when_scroll_viewer_pressed"
        status: pass
      - kind: other
        ref: "cargo test --workspace --no-fail-fast (exit 0) + cargo xtask port-status --check --test-log (exit 0)"
        status: pass
    human_judgment: false

duration: 84min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 29: Frame Navigation Focus and Pointer Focus Rules Summary

**Frame navigation now moves keyboard focus out of the outgoing page before it swaps content, as Uno's `Frame.MoveFocusFromCurrentContent` does. A tap on empty space clears focus, as Uno's `PointerManager` does. A press on a ScrollViewer focuses its content, as WinUI's and Uno's `ScrollViewer.OnPointerReleased` do. Seven upstream rows are ported, and a catalog test checks that keyboard-only shell navigation never loses focus.**

## Performance

- **Duration:** 84 min
- **Started:** 2026-12-20T08:50:47Z
- **Completed:** 2026-12-20T10:15:09Z
- **Tasks:** 3
- **Files modified:** 13

## Accomplishments

- `frame.rs`: every content change (`ChangeContent` and both `SetNavigationState` paths) goes through `set_content`. When the focused element is inside the frame's current page, `set_content` calls `SetFocusOnNextFocusableElement` with that page marked as leaving. Focus moves forward to the next stop outside the frame, wraps to the window's first stop, or is cleared when there is none. In the last case `Page.OnLoaded` then focuses the new page.
- `focus_properties.rs`: `are_all_ancestors_visible` rejects descendants of the content that is leaving its frame, which is Uno's `IsLeavingFrame`.
- `input_manager.rs`: an unhandled left press arms the unfocus. An unhandled, uncaptured left release then clears focus. Any focus change in between disarms it (`focus_manager.rs`).
- `scroll_viewer_mux_internal.rs`: `OnPointerPressed` records whether the left button went down. `OnPointerReleased` focuses the ScrollViewer with `FocusState.Pointer`, which reaches its first focusable descendant when it is not a tab stop. If focus is already inside a non-tab-stop ScrollViewer, the release is handled and focus stays where it is.
- Rows ported and flipped: When_Page_Navigates_Focus_With_Outer_Before, _Focus_Outside_Frame, _Focus_With_Outer_After, _Back_With_Outer_Before (upstream marks it `[Ignore]` as flaky; it is deterministic here), _Back_With_Outer_After, When_Tapped_Empty_Space and When_ScrollViewer_Pressed.

## Task Commits

1. **Task 1: Tracer, catalog shell navigation keeps keyboard focus** - `b2ede19` (feat)
2. **Task 2: Pointer focus on empty space** - `cfee447` (feat)
3. **Task 3: ScrollViewer press focuses the inner ItemsControl** - `003ae14` (feat)

## Verification (exact results)

- RED (Task 1): with only the new rows added, `cargo test -p uno-element --test frame_navigation when_page_navigates` passed 5 and failed 2. The two `*_With_Outer_After` rows got `[Some("OuterButton")]` where `[Some("OuterButtonAfter")]` was expected.
- `cargo test -p uno-element --test frame_navigation`: 39 passed.
- `cargo test -p catalog --test catalog_focus`: 1 passed. `-- --list` lists `shell_navigation_keeps_keyboard_focus` once.
- `cargo test -p uno-element --test focus_async --test pointer`: 12 + 20 passed.
- `cargo test -p uno-element --test scroll_viewer`: 58 passed.
- Full `cargo test --workspace --no-fail-fast` (`CARGO_BUILD_JOBS=2`): exit 0, 241 test binaries passed, no failures. This includes catalog_a11y 8/8, focus 41, focus_tab 23 and catalog_focus 1. `cargo xtask port-status --check --test-log <that log>`: exit 0.
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
- Acceptance: `grep -c 'not ported at the Phase 8 close'` returns 0 for Given_FocusManager.cs.json (it was 6 at the base; the plan header says 8 because it predates 08-27) and 2 for Given_ScrollViewer.cs.json (it was 3).

## Decisions Made

See the `key-decisions` list in the frontmatter. All of them are recorded in `tracking/deviations/08-29-frame-and-pointer-focus.md`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `focus_properties.rs` was edited but is not in the plan's file list**
- **Found during:** Task 1
- **Issue:** Uno excludes the leaving page through `UIElement.IsLeavingFrame` inside `AreAllAncestorsVisible`. Without that exclusion, the next focus stop after the focused button is the page's own second button.
- **Fix:** A thread-local leaving-content address, checked in `are_all_ancestors_visible` and set by `with_leaving_frame_content`.
- **Committed in:** b2ede19

**2. [CLAUDE.md one-upstream-file rule] ScrollViewer press focus is in `scroll_viewer_mux_internal.rs`**
- **Found during:** Task 3
- **Issue:** The plan lists `scroll_viewer.rs`, but the upstream code is `ScrollViewer.MuxInternal.cs`, which `scroll_viewer_mux_internal.rs` ports. `scroll_viewer.rs` only registers the two handlers.
- **Committed in:** 003ae14

**3. [Fidelity] The catalog truth "focus lands inside the new page"**
- WinUI and Uno do not do this when stops exist outside the frame, and the catalog shell always has some. The test asserts the upstream behaviour: focus is never null, and Tab reaches the new page. The shell menu is a single tab stop, so the test uses Tab, then Down, then Enter, as WinUI's NavigationView expects.

**4. [Verification process] port-status ran once over all three tasks**
- The per-task `port-status --check` runs could not be used. The first one picked up Task 2/3 edits halfway through its build. A second one hit `LNK1318` PDB limits while parallel agents were linking. One combined workspace run with `CARGO_BUILD_JOBS=2` passed, and `port-status --check --test-log` over that run passed too. The targeted suites passed for each task.

---

**Total deviations:** 1 auto-fixed (Rule 3), 1 placed by a CLAUDE.md rule, 2 documentation or process deviations.
**Impact on plan:** All must-have truths hold. Truth 4 is met in its WinUI-faithful form (see deviation 3).

## Issues Encountered

- A full workspace test run takes about 25 to 40 minutes with the other worktree agents running. Linking with full parallelism hit `LNK1318`. With `CARGO_BUILD_JOBS=2` the run passed.
- My extra test `tap_on_the_focused_button_keeps_focus` was dropped. In uno-element a Button has no template, so it has no hit-testable surface and the test could not mean what it claimed.

## Known Stubs

None.

## Threat Flags

None. T-08-38: nothing is stored across the page swap. Focus moves before the swap, while the element is still live, so no reference to a removed element is ever restored. T-08-SC: no packages were added.

## User Setup Required

None.

## Next Phase Readiness

- 08-34 can port When_Key_Press_Can_Scroll/Must_Scroll on top of the ScrollViewer press focus.
- G7 (NavigationView OnRepeaterGettingFocus, ViewManager focus pinning) is still open.

## Self-Check: PASSED

- Files: apps/catalog/tests/catalog_focus.rs, tracking/deviations/08-29-frame-and-pointer-focus.md and this SUMMARY exist.
- Commits: b2ede19, cfee447 and 003ae14 are ancestors of HEAD.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

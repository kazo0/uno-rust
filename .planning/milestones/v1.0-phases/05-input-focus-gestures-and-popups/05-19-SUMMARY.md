---
phase: 05-input-focus-gestures-and-popups
plan: 19
subsystem: input
tags: [popup, popup-root, light-dismiss, escape, focus-restore, tab-stop, tree-08, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-18 keyboard routing (KeyDown bubble, Escape default-processing slot), 05-15 FocusManager tab-stop engine and root-owned focus overlay, 05-13 keyboard routing, 05-12 FocusManager, 05-01 hit testing, 03-12 ContentRoot composition root"
provides:
  - "popup.rs: Popup element (IsOpen, Child, HorizontalOffset/VerticalOffset, IsLightDismissEnabled, LightDismissOverlayMode; Opened/Closed), registered in the activation table (type 392)"
  - "popup_root.rs: internal PopupRoot per ContentRoot (open-popup list, child layout at popup position + offsets, light-dismiss layer, Escape/pointer/window-event close, silent tree-reset close)"
  - "Popup-first root hit testing (topmost open popup before main content, light-dismiss layer takes the press)"
  - "keyboard.rs Escape default-processing step; input_manager.rs window Deactivated/Resize handling; focus_manager.rs popup tab-stop cycling and focus save/restore"
  - "tests/popup.rs (24 tests: tracer, 18 behaviour tests, 5 ported Uno Given_Popup_LightDismiss_UITest cases) and its 7-row inventory"
  - "tracking/deviations/05-19-light-dismiss-overlay-fill.md (D-11 overlay fill)"
affects: [05-25 popup target placement and get_open_popups, 05-20 FlyoutBase (popup OnClosing cancel hook, flyout focus), 05-26 MenuFlyout, phase8 ComboBox]

actuals:
  tokens: 23744
  tasks: 2
  commits: 2
  plan_head_before: 324d97e914466acd158e6a3c0a3fc8b08a6e5525
  plan_head_after: 1092a625453f3620242a30fc9972e2323fee9b7e

tech-stack:
  added: []
  patterns:
    - "PopupRoot is an internal element (typed UIElement, custom vtable, marked live with no parent) owned by ContentRootState; its visual sits between the main content/transition targets and the focus overlay"
    - "Open popups are held strongly by the PopupRoot open list (WinUI's AddRef on open) while the popup holds only a weak reference to its content root, so a dropped root frees its popups"
    - "The popup's Child keeps the popup as its parent for DataContext/XamlRoot/theme; while open it is a tree child for theme/focus walks, while layout and visual walks skip popup elements so the child's visual attaches under the PopupRoot"
    - "Popup children are arranged in root coordinates (popup transform applied to its offsets) and the transform-to-visual ancestor chain stops at the popup boundary so offsets are not double-counted"
    - "Popup IsOpen open/close runs synchronously in the property-changed hook (CPopup::SetValue); events raised after state changes with no borrow held (re-entrancy safe)"
    - "Tree leave and root teardown close popups silently (no Closed event on dead elements) through a suppress flag on the popup state"
    - "TDD RED evidence captured as a TAP translation under .gsd/tdd-evidence/05-19/ (gitignored), validated with gsd_run check tdd-red-evidence"

key-files:
  created:
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/popup_root.rs
    - crates/uno-element/tests/popup.rs
    - tracking/deviations/05-19-light-dismiss-overlay-fill.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_LightDismiss_UITest.cs.json
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/focus_properties.rs
    - crates/uno-element/src/live_tree.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager_DetachedElements.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_VisualTreeHelper.cs.json

key-decisions:
  - "PopupRoot is an internal UIElement-typed element created lazily per ContentRootState; its open list holds strong references to open popups and the popup holds a weak reference to the content root (no cycle; dropping the root frees the popups)"
  - "Popup children are arranged in root coordinates (the popup's transform to the root applied to HorizontalOffset/VerticalOffset) and the transform-to-visual ancestor chain stops before the Popup element, so popup offsets are counted once; parentless popups open at (offset, offset) against the root origin"
  - "The Child's parent is the Popup (DataContext/XamlRoot/theme), and it is a tree child only while the popup is open; layout and visual walks skip Popup elements because the child's visual attaches under the PopupRoot"
  - "Opened/Closed are raised synchronously from the IsOpen property hook after open/close state changes (CPopup::SetValue, Popup.cpp:176-207); nested IsOpen writes from handlers run recursively and end at the last write"
  - "Light dismiss closes through IsOpen=false (raising Closed) for pointer press, Escape and window Deactivated/Resize; tree leave and content-root teardown close silently (no Closed on a dead element, WinUI ForceCloseForTreeReset has no event)"
  - "A light-dismiss popup takes focus itself on open (CPopup::IsFocusable, Popup.h:229-239) and restores focus to the saved element with the dismissing FocusState on close; a non-light-dismiss popup takes and restores no focus (CPopup::Open :525, Close :782)"
  - "Tab under a popup cycles within the popup's child subtree (focusmgr.cpp:871-891, 1140-1160); parent_element treats a Popup as WinUI's parentless PopupRoot boundary, and a focused light-dismiss popup hands Tab to its child's first/last focusable element (Popup_Partial.cpp:503-579)"
  - "The popup-root light-dismiss layer is hit across the root while any open popup has m_fIsLightDismiss (Popup.cpp:4958-4985) and a press on it closes the topmost popup and is marked handled when one closed (Popup.cpp:5139-5152); a non-light-dismiss popup lets the press fall through"
  - "Window deactivation closes open light-dismiss-enabled popups that have a child; a size change closes open light-dismiss-enabled popups (Popup_Partial.cpp:424-469, 622-655)"
  - "LightDismissOverlayMode is stored and its input behaviour applies; the themed overlay fill is not drawn (deviation 05-19-light-dismiss-overlay-fill; Phase 6 owns the Fluent theme XAML)"
  - "Popup.OnClosing's flyout cancel hook is deferred to 05-20 (FlyoutBase); the Uno Flyout/ComboBox light-dismiss cases are dispositioned awaiting:05-20 and awaiting:phase8"

patterns-established:
  - "Popup-root-owned visual layer: ContentRootState owns the PopupRoot element, prepare_frame attaches its visual between content/transitions and the focus overlay, and frame() records the open popup children"
  - "Root-state resolution through an open popup: content_root::root_state_for walks parent chains and resolves an open popup's registered content root, so parentless popup children still get a XamlRoot"
  - "Silent close path: suppress flag on the element's class data makes the IsOpen property hook close without events or focus restore"

requirements-completed: [TREE-08]

coverage:
  - id: D1
    description: "Setting Popup.IsOpen shows the Child in the root's PopupRoot above main content at the popup position plus offsets (or the root origin for a parentless popup), raises Opened, removes it and raises Closed on close; open popups are hit-tested topmost-first before main content so pointer input over a popup child never reaches the content beneath"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/popup.rs#tracer_open_popup_shows_child_above_content_and_receives_pointer_first, parentless_popup_opens_at_xaml_root_origin_plus_offsets, opening_order_defines_z_order_and_reopening_moves_to_top"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test popup && --test hit_test && --test pointer && --test focus_visuals"
        status: pass
    human_judgment: false
  - id: D2
    description: "Light dismiss by pointer, Escape and window events with topmost-only closing, nesting and z-order, focus save/restore and popup tab cycling, re-entrancy safety and silent close on tree removal/root teardown"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/popup.rs (light_dismiss_pointer_outside_closes_and_swallows_press, non_light_dismiss_popup_stays_open_and_content_beneath_receives_press, light_dismiss_pointer_inside_child_keeps_popup_open, escape_closes_topmost_light_dismiss_popup_and_handles_key, escape_is_unhandled_with_no_popup_open, nested_light_dismiss_popups_close_topmost_only_then_next, popup_opened_from_inside_another_popup_closes_only_topmost, window_deactivated_closes_light_dismiss_popups_with_child, window_resize_closes_light_dismiss_popups, focus_restores_to_saved_element_when_light_dismiss_popup_closes, tab_with_focus_inside_popup_cycles_within_popup, reentrant_*, removed_popup_from_tree_closes_without_events_on_dead_elements, content_root_dropped_with_open_popups_closes_without_leak, light_dismiss_overlay_mode_on_covers_root_and_takes_press)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test popup && --test focus_tab && --test keyboard; cargo clippy -p uno-element --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D3
    description: "5 Uno Given_Popup_LightDismiss_UITest cases ported under their mapped names (Buttons replaced by Borders with PointerPressed handlers per D-17); Flyout and ComboBox cases dispositioned to 05-20 and phase8; all inherited awaiting:05-19 rows re-dispositioned; light-dismiss overlay fill deviation recorded"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/popup.rs (when_multiple_popups_dismissed_forward_order, when_multiple_popups_dismissed_reverse_order, when_multiple_popups_with_one_non_dismissable_popup, when_dismissible_popup_outside_tap_dismisses_without_click_through, when_undismissible_popup_outside_tap_clicks_through_without_dismissing)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0, popup_root.rs 5/7 ported passing); grep -rho awaiting:05-19 tracking/upstream-tests | wc -l == 0; cargo xtask stub-gate; cargo xtask core-purity; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 15min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 19: Popup and PopupRoot with Light Dismiss Summary

**WinUI's in-window Popup and internal PopupRoot: open/close with Opened/Closed, popup-first hit testing, layout at offsets, light dismiss by pointer/Escape/window events with topmost-only nesting, focus save/restore, popup tab cycling, re-entrancy and tree-lifetime safety — 24 tests including 5 ported Uno light-dismiss cases.**

## Performance

- **Duration:** 15 min
- **Started:** 2026-12-18T05:33:00Z
- **Completed:** 2026-12-18T05:48:51Z
- **Tasks:** 2
- **Files modified:** 21 (5 created, 16 modified)

## Accomplishments
- `crates/uno-element/src/popup.rs`: `Popup` (`IsOpen`, `Child`, `HorizontalOffset`/`VerticalOffset`, `IsLightDismissEnabled`, `LightDismissOverlayMode`; `Opened`/`Closed` direct events; light-dismiss focus save/restore; silent tree-leave/root-reset close), registered in `activation.rs` at type 392.
- `crates/uno-element/src/popup_root.rs`: internal `PopupRoot` per content root — open-popup list (opening order, re-open moves to top), child measure/arrange at the popup's root position plus offsets, light-dismiss layer hit and pointer/Escape/window-event close, visual sync and render recording, silent tree-reset close.
- `crates/uno-element/src/hit_test.rs`: root hit test visits open popups most-recent-first before main content; the light-dismiss layer returns the popup root and consumes the hit.
- `crates/uno-element/src/layout_manager.rs` + `composition_target.rs` + `content_root.rs`: popup layout in the layout loop, PopupRoot visual between content/transition targets and the focus overlay, popup children recorded in `frame`, popup root resolved for `XamlRoot`/scale through `root_state_for`.
- `crates/uno-element/src/pointer_input.rs`, `keyboard.rs`, `input_manager.rs`, `focus_manager.rs`, `focus_properties.rs`, `live_tree.rs`: light-dismiss press handling, Escape default step, window Deactivated/Resize close, popup tab-stop cycling, popup focusability, close-on-leave.
- `crates/uno-element/tests/popup.rs`: 24 tests — the tracer, 18 Task-2 behaviour tests, and 5 ported Uno `Given_Popup_LightDismiss_UITest` cases.
- Tracking: `Given_Popup_LightDismiss_UITest.cs.json` (7 rows: 5 ported, 1 awaiting:05-20 Flyout, 1 awaiting:phase8 ComboBox); 4 `Given_VisualTreeHelper` rows and 1 `KeyboardAcceleratorTests` row re-dispositioned; no `awaiting:05-19` remains; `tracking/deviations/05-19-light-dismiss-overlay-fill.md`.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — an open Popup shows its child above the content and receives pointer input first** - `202a595` (feat)
2. **Task 2: Light dismiss, z-order and nesting, Escape, focus and tab handling, popup lifetime** - `1092a62` (feat)

**Plan metadata:** (this commit) (docs: complete 05-19 plan)

## TDD (Task 2)

- **RED:** the Task 2 tests (22 tests added to `tests/popup.rs` after the Task 1 commit, with the Task 2 integration hooks absent) were run with `cargo test -p uno-element --test popup --no-fail-fast`: exit 101 with **14 failed, 10 passed**. The target test `light_dismiss_pointer_outside_closes_and_swallows_press` failed at `assert!(handled)` / `assert!(!Popup::is_open(&popup))`; also failing on their planned assertions were Escape, window Deactivated/Resize, focus restore, popup tab cycling, tree-removal, overlay-mode, nested popups and the 3 ported multi-popup Uno cases. Raw output at `.gsd/tdd-evidence/05-19/red-raw.txt`, TAP translation at `red.tap`, record at `red.json`; `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-19/red.json --raw` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101, format tap, 24 tests / 14 failed, no report errors). Semantic assessment: the test binary compiled and all 24 tests ran; the 14 failures were on the planned assertions because the Task 2 pointer-dismiss/Escape/window/focus/tab/tree hooks were not yet present — no compile, load or fixture failure.
- **GREEN:** implemented the Task 2 hooks (pointer-root press handling, Escape step, window events, focus save/restore, popup tab cycling, close-on-leave, popup focusability); all 24 tests passed.
- **REFACTOR:** clippy `collapsible_match` in `popup.rs` and `collapsible_if` in `keyboard.rs` fixed; no behaviour change.
- **Commit shape:** one `feat(element)` commit for Task 2 (same as plans 05-13/05-15/05-17/05-18); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## TDD Gate Compliance

`workflow.tdd_mode` is not enabled for this project, so the RED/GREEN commit gate does not apply; the Task 2 RED evidence was validated with `gsd_run check tdd-red-evidence` (`RED_EVIDENCE_OK`) before the implementation was restored, and Task 2 carries the single `feat(element)` commit shape used by the earlier Phase 5 plans.

## Files Created/Modified
- `crates/uno-element/src/popup.rs` - `Popup` element: properties, class vtable, open/close, Opened/Closed, light-dismiss focus, popup tab stop, silent close
- `crates/uno-element/src/popup_root.rs` - internal `PopupRoot`: open list, layout, light-dismiss layer, pointer/Escape/window-event close, silent reset, overlay visibility state
- `crates/uno-element/src/hit_test.rs` - popup-first hit testing and light-dismiss layer hit
- `crates/uno-element/src/layout_manager.rs` - popup layout inside the `update_layout` loop and dirty check
- `crates/uno-element/src/composition_target.rs` - PopupRoot visual layer, popup child recording, popup layout cleanliness
- `crates/uno-element/src/content_root.rs` - PopupRoot ownership, Drop teardown, popup-aware root-state resolution
- `crates/uno-element/src/ui_element.rs` - transform chain stops at the popup boundary; layout dirty-path walks skip popup children
- `crates/uno-element/src/pointer_input.rs` - press on the popup root closes the topmost light-dismiss popup
- `crates/uno-element/src/keyboard.rs` - Escape default-processing step
- `crates/uno-element/src/input_manager.rs` - window Deactivated/Resize close popups
- `crates/uno-element/src/focus_manager.rs` - popup tab-stop cycling, parent-element popup boundary, `real_focus_state` accessor
- `crates/uno-element/src/focus_properties.rs` - `CPopup::IsFocusable` override
- `crates/uno-element/src/live_tree.rs` - close popup on tree leave
- `crates/uno-element/src/lib.rs`, `activation.rs` - module registration and Popup vtable (type 392)
- `crates/uno-element/tests/popup.rs` - 24 tests
- `tracking/deviations/05-19-light-dismiss-overlay-fill.md` - D-11 overlay fill deviation
- `tracking/upstream-tests/uno/.../Given_Popup_LightDismiss_UITest.cs.json` - 7-row inventory (5 ported, 2 awaiting)
- `tracking/upstream-tests/uno/.../KeyboardAcceleratorTests.cs.json`, `Given_FocusManager_DetachedElements.cs.json`, `Given_VisualTreeHelper.cs.json` - `awaiting:05-19` rows re-dispositioned

## Decisions Made
- PopupRoot is an internal element owned by `ContentRootState`; its open list holds strong references to open popups while each popup holds only a weak reference to its content root, so a dropped root frees its popups.
- Popup children are arranged in root coordinates (popup transform applied to `HorizontalOffset`/`VerticalOffset`); `transform_to_visual` stops its ancestor chain before the Popup element so offsets are counted once. Parentless popups open at their offsets from the root origin.
- `Child` keeps the Popup as parent for DataContext/XamlRoot/theme and is a tree child only while open; layout and visual walks skip Popup elements because the child's visual attaches under the PopupRoot.
- `Opened`/`Closed` are raised synchronously from the `IsOpen` property hook after the open/close work (CPopup::SetValue); nested writes from handlers run recursively and settle on the last write.
- Light dismiss closes through `IsOpen = false` (raising `Closed`) for pointer, Escape and window events; tree leave and content-root teardown close silently (no `Closed` on a dead element).
- A light-dismiss popup takes focus itself on open (`CPopup::IsFocusable`) and restores the saved element with the dismissing `FocusState` on close; a non-light-dismiss popup takes/restores no focus.
- Tab inside a popup cycles within the popup's child subtree; `parent_element` treats a Popup as WinUI's parentless PopupRoot boundary; a focused light-dismiss popup hands Tab to its child's first/last focusable element.
- The popup-root light-dismiss layer is hit across the root while a light-dismiss popup is open; a press on it closes the topmost popup and is handled when one closed; a non-light-dismiss popup lets the press fall through.
- Window deactivation closes open light-dismiss-enabled popups that have a child; a root size change closes open light-dismiss-enabled popups.
- `LightDismissOverlayMode` is stored and its input behaviour applies; the themed fill is not drawn (deviation file; Phase 6 owns the Fluent theme XAML).
- `Popup.OnClosing`'s flyout cancel hook is deferred to plan 05-20; the Uno Flyout and ComboBox light-dismiss cases are dispositioned `awaiting:05-20` and `awaiting:phase8`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `real_focus_state` accessor added in Task 1**
- **Found during:** Task 1
- **Issue:** `popup.rs` reads the saved focus state (`CFocusManager::GetRealFocusStateForFocusedElement`), which `FocusRootState` kept private.
- **Fix:** added the `pub(crate) fn real_focus_state(&self) -> FocusState` accessor on `FocusRootState`.
- **Files modified:** `crates/uno-element/src/focus_manager.rs`
- **Committed in:** `202a595` (Task 1)

**2. [Rule 3 - Blocking] Uno `Given_Popup_LightDismiss_UITest.cs.json` inventory written in the capture schema**
- **Found during:** Task 2
- **Issue:** pre-existing uncited WinUI path in `crates/uno-binding/src/property_path_listener.rs` makes `cargo xtask port-status --capture` exit 3 repo-wide (recorded in 05-03 through 05-18).
- **Fix:** generated the 7-row inventory from the pinned Uno blob (`2644c82a6f`, blob `317c1cb3ecb1de0db95a4eda6183333d45ef9a4e`) in the tracker's schema with dispositions.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_LightDismiss_UITest.cs.json`
- **Verification:** `cargo xtask port-status --check` exits 0 (`popup_root.rs | - | 5/7 | 5/5`).
- **Committed in:** `1092a62` (Task 2)

---

**Total deviations:** 2 auto-fixed (2 blocking)
**Impact on plan:** No scope creep; deviation 1 is a required accessor, deviation 2 is the known tracker tooling gap handled as in earlier plans.

## Prohibitions Check

- **No separate OS window for any popup (D-10):** every popup is an in-window visual child of the per-root PopupRoot; no window creation exists.
- **PopupRoot not in the API model or public API:** `popup_root.rs` is an internal module with no `Implements:` type and is not registered for activation; only `Popup` is re-exported.
- **No ControlTemplate, theme resources or theme transitions for open/position/dismiss (D-11):** the popup opens, lays out and dismisses in code; `tests/popup.rs` builds every tree in code; the overlay fill is not drawn (deviation file).
- **Pointer input never reaches content underneath an open popup's child:** popup-first hit testing with topmost ordering and the light-dismiss layer consuming the press; covered by the tracer, `light_dismiss_pointer_outside_closes_and_swallows_press`, `non_light_dismiss_popup_stays_open_and_content_beneath_receives_press` and the ported click-through cases.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; implements the planned T-05-42 click-through and T-05-43 re-entrancy/lifetime mitigations with popup-first hit testing, topmost ordering, re-entrancy-safe state changes and weak root links |

## Known Stubs
None - no stub patterns in the created/modified files. Documented ceilings: the light-dismiss overlay fill is not drawn (deviation `05-19-light-dismiss-overlay-fill`); `Popup.OnClosing`'s flyout cancel hook awaits plan 05-20; popup target placement, `ActualPlacement` and `GetOpenPopups` await plan 05-25; popup automation peers await the Phase 7-8 control pass.

## Issues Encountered
- `cargo xtask port-status --capture` fails repo-wide (pre-existing, Deviation 2); `port-status --check` and Skia-backed tests need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree.
- Tree-leave/root-teardown closes are silent (no `Closed`) because `live_tree::leave` clears the live flag before the popup hook runs and the plan requires no event on dead elements; WinUI's `LeaveImpl` closes through `SetValue` (raising `Closed`), while its `ForceCloseForTreeReset` does not raise — recorded as a decision.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plans 05-25 (target placement, constraint properties, `GetOpenPopups`, `get_open_popups_for_xaml_root`) and 05-20 (FlyoutBase open/close lifecycle, `OnClosing` cancel hook, flyout focus) build on `Popup`, `PopupRoot`, `popup_child`, `open_popups` and `close_topmost_light_dismiss`.
- `Given_VisualTreeHelper`'s four `GetOpenPopupsForXamlRoot` rows are now `awaiting:05-25`; the Flyout light-dismiss cases are `awaiting:05-20`; `ValidateContentDialogPreventsBackgroundAcceleratorInvoke` is `awaiting:phase8`.
- Open for verify-work: the pointer-dismiss press is consumed (handled when a popup closed) per Popup.cpp:5139-5152; silent close on tree leave/root teardown vs WinUI's `LeaveImpl` raising `Closed`; popup `RenderTransform` handling in placement (plan 05-25).

## Verification Results
- `cargo test -p uno-element --test popup` - 24 passed
- `cargo test -p uno-element --test hit_test` - 22 passed
- `cargo test -p uno-element --test pointer` - 20 passed
- `cargo test -p uno-element --test focus_visuals` - 16 passed
- `cargo test -p uno-element --test focus_tab` - 23 passed
- `cargo test -p uno-element --test keyboard` - 15 passed
- `cargo test -p uno-element` (all test binaries) - pass
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` - exit 0, 0 violations (`popup_root.rs | - | 5/7 | 5/5`)
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/popup.rs`, `crates/uno-element/src/popup_root.rs`, `crates/uno-element/tests/popup.rs`, `tracking/deviations/05-19-light-dismiss-overlay-fill.md`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Popup_LightDismiss_UITest.cs.json`, `05-19-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `202a595`, `1092a62`.
- Gates: popup (24 passed), hit_test (22), pointer (20), focus_visuals (16), focus_tab (23), keyboard (15), full `cargo test -p uno-element` pass, stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean).

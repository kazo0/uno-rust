---
phase: 05-input-focus-gestures-and-popups
plan: 15
subsystem: input
tags: [tab-navigation, focus-manager, focus-visuals, focus-rect, tabindex, keyboard-navigation-mode, tree-06, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-12 FocusManager core (focus state, focus_properties, per-root FocusRootState), 05-13 keyboard routing (process_key_down default steps, FocusState), 05-02 routed events, 03-12 ContentRoot composition root"
provides:
  - "focus_manager: tab-stop engine (GetNextTabStop/GetPreviousTabStop port with TabIndex, Local/Cycle/Once, visited bound), FocusManager::{try_move_focus, try_move_focus_with_options, find_next_element, find_first_focusable_element_in, find_last_focusable_element_in}, FindNextElementOptions, NoFocusCandidateFoundEventArgs, last_search_visit_count"
  - "keyboard: Tab/Shift+Tab default-processing step calling try_move_focus with FocusState Keyboard"
  - "focus_properties: tab_navigation (UIElement.TabFocusNavigation / Control.TabNavigation alias), KEYBOARD_NAVIGATION_* constants, first/last_focusable_element_from, is_tab_navigation_set, is_valid_tab_stop_search_candidate"
  - "focus_rect: FocusRectOptions, default_options, options_for, should_show, update_overlay; ContentRoot::focus_overlay() root-owned overlay rebuilt in prepare_frame"
  - "tests/focus_tab.rs (23 tests, 7 ported Uno FocusTests) and tests/focus_visuals.rs (16 tests, 6 ported Uno focus-visual tests); two Uno focus-visual inventories"
affects: [05-17 XY focus (directional TryMoveFocus/find_next_element, FindNextElementOptions XY fields), 05-19/05-26 popups (popup-root tab cycling), 07/08 control pass (templated focus visuals, AppBar/ComboBox ProcessTabStop overrides)]

actuals:
  tokens: 28067
  tasks: 3
  commits: 3
  plan_head_before: 7ccfb64134d08449ee3307aab7749ebf25856951
  plan_head_after: 9d8e46c9b57e6bd9cbd2acde04bee29221277335

tech-stack:
  added: []
  patterns:
    - "Tab-stop search is the literal focusmgr.cpp port: next/previous internal walks over children in tab order with shared current_compare/current_passed, outer loop walks focus-parent chain with Cycle/Once/Local branches, wrap at the search root"
    - "Every tab search runs under a visited bound (element_count * 8 + 64) and exposes last_search_visit_count() for the T-05-34 bounded-search test"
    - "FocusManager static navigation APIs resolve their content root from SearchRoot, else the focused element's root, else the most recent registered root (WinUI CoreWindow fallback)"
    - "NoFocusCandidateFound raised as a bubbling routed event from the focused element with NoFocusCandidateFoundEventArgs in the RoutedEventArgs payload slot"
    - "Focus visuals as root-owned composition overlay: ContainerVisual holding outer and inner ShapeVisuals, each four solid-colour rectangle bars (top/bottom/left/right) so per-side thickness is honoured; rebuilt only when the applied options change"
    - "TDD RED evidence recorded under .gsd/tdd-evidence/05-15/ (gitignored) as TAP translations of the genuine cargo test output, validated with gsd_run check tdd-red-evidence"

key-files:
  created:
    - crates/uno-element/src/focus_rect.rs
    - crates/uno-element/tests/focus_tab.rs
    - crates/uno-element/tests/focus_visuals.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_FocusVisuals.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Controls/Given_SystemFocusVisual.cs.json
  modified:
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/focus_properties.rs
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/lib.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json

key-decisions:
  - "canTabOutOfPlugin is false in this port (no host island to depart focus to): tab navigation always wraps at the root, and when no candidate exists NoFocusCandidateFound is raised from the focused element while focus stays put (plan truth; replaces WinUI's DepartFocus path)"
  - "FindNextElementOptions.SearchRoot confines the Next/Previous search to that subtree (focused outside the scope starts at the scope's first/last focusable); WinUI's FindNextFocus ignores SearchRoot for Next/Previous, so this is the plan-specified behaviour"
  - "TabFocusNavigation and Control.TabNavigation stay separate model DPs read as one setting by focus_properties::tab_navigation (locally set TabFocusNavigation wins); the model's default sentinel 3 reads as Local"
  - "Once semantics follow focusmgr.cpp literally: a direct child of a Once scope leaves the scope on the next Tab; the Uno VerifyShiftTabWhenOnceTabFocusNavigationSet port with its inner StackPanel matches the documented alternation"
  - "Visited bound element_count * 8 + 64 derived from the search root's live element count; last_search_visit_count() exposes the visits for the T-05-34 test"
  - "Focus visuals are a root-owned composition overlay (no ControlTemplate, theme resource or Phase 4 code, D-11): outer and inner ShapeVisuals of four solid-colour bars; inner bounds follow ConfigureFocusElement literally (height subtracts left+right)"
  - "Only solid-colour focus brushes are read; gradient/image brushes fall back to the WinUI C++ default colours (ponytail comment naming the ceiling)"
  - "should_show requires Keyboard focus, UseSystemFocusVisuals, live, visible, ancestors visible and not a disabled AllowFocusWhenDisabled element; the overlay is rebuilt each frame from the live focused element (T-05-35)"
  - "Ported When_Focused_Element_Transformed adapted to TranslateTransform (axis-aligned rectangle at the transformed bounds); rotated focus-rectangle host, theme-resource brushes and ScrollViewer cases dispositioned to later phases"

patterns-established:
  - "Tab navigation: one candidate search shared by Tab processing, TryMoveFocus and FindNextElement (queryOnly)"
  - "Root-owned overlay containers are owned by ContentRootState and attached by prepare_frame after the content visual"

requirements-completed: [TREE-06]

coverage:
  - id: D1
    description: "Tab/Shift+Tab navigation in WinUI order with TabIndex, Local/Cycle/Once modes, FocusManager find/move API (find_next_element, try_move_focus, find_first/last_focusable_element_in), SearchRoot scoping, NoFocusCandidateFound on dead ends and a bounded search"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/focus_tab.rs (23 tests: tracer, tab_index_orders_siblings_by_index, equal_tab_index_falls_back_to_tree_order, cycle/once/local modes, is_tab_stop_false container, collapsed/disabled, find/move API, SearchRoot, single element, NoFocusCandidateFound, bounded nested-Cycle search, 7 ported Uno FocusTests)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test focus_tab && --test focus && --test keyboard; cargo xtask port-status --check (0 violations)"
        status: pass
    human_judgment: false
  - id: D2
    description: "System focus visuals from the WinUI fallback drawn as root-owned composition visuals without templates: outer/inner rectangles with default black/white colours, solid brushes, margin, per-side thicknesses, hidden for Pointer/Programmatic and UseSystemFocusVisuals=false, following focus moves, layout and RenderTransform, cleared on collapse/removal, not hit-testable"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/focus_visuals.rs (16 tests: keyboard_focus_shows_outer_and_inner_rectangles, unset_brushes..., focus_visual_margin..., pointer_and_programmatic..., use_system_focus_visuals_false..., focus_moving..., layout_move_and_resize..., render_transform..., removed_or_collapsed..., overlay_is_not_hit_testable..., 3 ported Given_FrameworkElement_FocusVisuals defaults and 3 ported Given_SystemFocusVisual cases)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test focus_visuals && --test hit_test; cargo test -p uno-host-headless --test deterministic; cargo xtask port-status --check (focus_rect.rs 6/6 ported passing)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Tracker hygiene: all inherited awaiting:05-15 rows resolved (7 FocusTests ported, 6 TryMoveFocusAsync rows to 05-17 for Down/XY focus, When_ScrollViewer_TryMoveFocus to phase8); two Uno focus-visual inventories written with every row dispositioned"
    requirement: TREE-06
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0, 0 violations); grep -rho awaiting:05-15 tracking/upstream-tests | wc -l == 0"
        status: pass
      - kind: other
        ref: "cargo xtask stub-gate; cargo xtask core-purity; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

metrics:
  duration: 20 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 15: Tab Navigation and System Focus Visuals Summary

**WinUI tab navigation (TabIndex, Local/Cycle/Once, FocusManager find/move API, NoFocusCandidateFound, bounded search) plus the WinUI fallback focus rectangle drawn as root-owned composition visuals with no template, verified by 23 tab tests and 16 focus-visual tests including 13 ported Uno cases.**

## Performance

- **Duration:** 20 min
- **Started:** 2026-12-18T04:48:00Z (approx.)
- **Completed:** 2026-12-18T05:04:00Z
- **Tasks:** 3
- **Files modified:** 13 (5 created, 8 modified)

## Accomplishments
- `focus_manager.rs`: literal port of `GetNextTabStop`/`GetNextTabStopInternal`/`GetPreviousTabStop`/`GetPreviousTabStopInternal`/`GetTabStopCandidateElement`/`ProcessTabStopInternal` with `TabIndex` comparison, `Local`/`Cycle`/`Once` navigation modes, root wrap, and a visited bound derived from the live element count (T-05-34). Public `FocusManager::{try_move_focus, try_move_focus_with_options, find_next_element, find_first_focusable_element_in, find_last_focusable_element_in}`, `FindNextElementOptions` (`SearchRoot`), `NoFocusCandidateFoundEventArgs` and `RaiseNoFocusCandidateFoundEvent`.
- `keyboard.rs`: the Tab default-processing step moves focus with `FocusState::Keyboard` (Shift selects Previous), only when KeyDown is unhandled and Ctrl/Alt are not held; the key is reported handled when focus moved.
- `focus_properties.rs`: `tab_navigation` reads `UIElement.TabFocusNavigation` and `Control.TabNavigation` as one setting (default sentinel 3 → Local); tab-stop search-candidate helpers and first/last-focusable search with an initial candidate.
- `focus_rect.rs`: `FocusRectOptions`, `default_options` (black outer `0xFF000000`, white inner `0xFFFFFFFF`, thicknesses 2/1, margin 0), `options_for` reading the six focus-visual properties and root-coordinate bounds, `should_show`, and `update_overlay` building an outer and inner `ShapeVisual` of four solid-colour bars each (per-side thickness, margin, solid brushes with C++ fallback colours).
- `content_root.rs`/`composition_target.rs`: the content root owns the focus overlay container; `prepare_frame` rebuilds it from the live focused element after layout and attaches it above the content visual (T-05-35).
- `tests/focus_tab.rs` (23 tests, 7 ported Uno `FocusTests`) and `tests/focus_visuals.rs` (16 tests, 3 ported `Given_FrameworkElement_FocusVisuals` defaults + 3 ported `Given_SystemFocusVisual` cases); two new Uno inventories.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — Tab and Shift+Tab move keyboard focus through three controls in order** - `e50add0` (feat)
2. **Task 2: TabIndex, navigation modes, the find/move API and NoFocusCandidateFound; port the tab tests** - `9bb7e0a` (feat)
3. **Task 3: System focus visuals from the WinUI fallback, drawn as root-owned composition visuals** - `9d8e46c` (feat)

**Plan metadata:** (this commit) (docs: complete 05-15 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end after the Task 1 commit and passed — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Tasks 2 and 3)

- **Task 2 RED:** 21 new tests (14 behaviours + 7 ported FocusTests) were written against minimal API skeletons (`find_next_element`/`find_first_focusable_element_in`/`find_last_focusable_element_in` returning `None`, `try_move_focus_with_options` returning false, `last_search_visit_count` returning 0) so the suite compiled. `cargo test -p uno-element --test focus_tab` exited 101 with **12 failed, 11 passed** on assertions (e.g. `cycle_navigation_mode_wraps_within_panel`: focus after Tab was the following sibling instead of the panel's first child). Evidence at `.gsd/tdd-evidence/05-15/task2-red.json` (raw output in `task2-red-output.txt`); `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`). The passing tests were the Task 1 tracer plus Local-order/TabIndex/single-element/collapse-disable behaviours the tracer engine already implemented as planned.
- **Task 2 GREEN:** full mode-aware port, visited bound, SearchRoot scoping, find/move API and NoFocusCandidateFound; all 23 tests pass.
- **Task 3 RED:** 16 tests written against a skeleton `focus_rect.rs` (real `default_options`, stub `options_for`/`should_show`/`update_overlay`) so the suite compiled. `cargo test -p uno-element --test focus_visuals` exited 101 with **12 failed, 4 passed** on assertions (e.g. `keyboard_focus_shows_outer_and_inner_rectangles`: overlay rectangle count 0 instead of 2). Evidence at `.gsd/tdd-evidence/05-15/task3-red.json`; `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`). The 3 FrameworkElement default tests and the `UseSystemFocusVisuals=false` empty-overlay test passed because the model metadata defaults and the empty overlay already held.
- **Task 3 GREEN:** full `focus_rect.rs`, overlay ownership and `prepare_frame` wiring; all 16 tests pass, including the ported scaled-Viewbox case.
- **Commit shape:** one `feat(element)` commit per task (same as plans 05-12/05-13/05-14); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence records and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/focus_rect.rs` - FocusRectOptions, default_options, options_for, should_show, update_overlay, overlay builders
- `crates/uno-element/src/focus_manager.rs` - tab-stop engine, navigation modes, find/move API, FindNextElementOptions, NoFocusCandidateFoundEventArgs
- `crates/uno-element/src/focus_properties.rs` - tab_navigation alias, KEYBOARD_NAVIGATION_* constants, candidate helpers, is_enabled pub(crate)
- `crates/uno-element/src/keyboard.rs` - Tab/Shift+Tab default-processing step
- `crates/uno-element/src/content_root.rs` - focus overlay ownership, most_recent_root_state fallback
- `crates/uno-element/src/composition_target.rs` - prepare_frame rebuilds and attaches the focus overlay
- `crates/uno-element/src/lib.rs` - focus_rect module and re-exports, new focus manager/properties exports
- `crates/uno-element/tests/focus_tab.rs` - 23 tab navigation tests
- `crates/uno-element/tests/focus_visuals.rs` - 16 focus visual tests
- `tracking/upstream-tests/uno/.../MUX/Input/Focus/FocusTests.cs.json` - 7 rows ported, 6 TryMoveFocusAsync rows to 05-17
- `tracking/upstream-tests/uno/.../Microsoft/UI/Xaml/Input/Given_FocusManager.cs.json` - When_ScrollViewer_TryMoveFocus to phase8
- `tracking/upstream-tests/uno/.../Microsoft/UI/Xaml/Given_FrameworkElement_FocusVisuals.cs.json` - new inventory (3 ported, 7 theme rows to phase7)
- `tracking/upstream-tests/uno/.../Uno/UI/Xaml/Controls/Given_SystemFocusVisual.cs.json` - new inventory (3 ported, Scrolled to phase8, rotated transforms to phase7)

## Decisions Made
- `canTabOutOfPlugin` is false in this port: there is no host island to depart focus to, so tab navigation always wraps at the root and `NoFocusCandidateFound` is raised from the focused element when no candidate exists (focus unchanged), replacing WinUI's `DepartFocus` path.
- `FindNextElementOptions.SearchRoot` confines the Next/Previous search to that subtree (a focused element outside the scope starts at the scope's first/last focusable). WinUI's `FindNextFocus` ignores `SearchRoot` for Next/Previous; this is the plan-specified behaviour.
- `TabFocusNavigation` and `Control.TabNavigation` remain separate model DPs read as one setting by `focus_properties::tab_navigation` (locally set `TabFocusNavigation` wins); the model's default sentinel `3` reads as `Local`.
- `Once` follows focusmgr.cpp literally: a direct child of a Once scope leaves the scope on the next Tab; the ported Uno `VerifyShiftTabWhenOnceTabFocusNavigationSet` (nested inner StackPanel) reproduces `[btn][btnD][btn][btnD][btn][btnD]`.
- Visited bound `element_count * 8 + 64` derived from the search root's live element count; `last_search_visit_count()` exposes the visits for the bounded-search test.
- Focus visuals are a root-owned composition overlay (no template/theme/Phase 4 code, D-11): outer and inner `ShapeVisual`s of four solid-colour bars so per-side thickness is honoured; inner bounds follow `ConfigureFocusElement` literally (height subtracts `left + right`).
- Only solid-colour focus brushes are read; gradient/image brushes fall back to the WinUI C++ default colours (ponytail comment).
- `When_Focused_Element_Transformed` adapted to `TranslateTransform` (the port places the axis-aligned rectangle at the transformed bounds); rotated focus-rectangle host, theme-resource brushes and ScrollViewer rows are dispositioned to later phases.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Reversed ancestor check in the removed-current tab-stop guard**
- **Found during:** Task 1 (tracer test B -> C failed: focus returned to A)
- **Issue:** the 21H2 bug 32260809 guard called `is_self_or_ancestor(&child, &current_parent)` (tests whether the parent is an ancestor of the child) instead of `is_self_or_ancestor(&current_parent, &child)`, so every visible child after the focused one marked `current_passed` and the first sibling won.
- **Fix:** swapped the arguments; `is_self_or_ancestor` from `ui_element` reused instead of a local duplicate.
- **Files modified:** `crates/uno-element/src/focus_manager.rs`
- **Verification:** tracer and all 23 tab tests pass.
- **Committed in:** `e50add0` (Task 1)

**2. [Rule 2 - Missing Critical] Content-root fallback for the FocusManager static APIs**
- **Found during:** Task 1 (`FocusManager::try_move_focus` needs a content root without a root argument)
- **Issue:** WinUI's static APIs fall back to the CoreWindow content root; this port had no such lookup.
- **Fix:** added `content_root::most_recent_root_state()` (most recently registered live root) and `focused_root_state()` (focused element's root, else the most recent root).
- **Files modified:** `crates/uno-element/src/content_root.rs`, `crates/uno-element/src/focus_manager.rs`
- **Verification:** all tab navigation tests and ported FocusTests pass.
- **Committed in:** `e50add0` (Task 1), extended in `9bb7e0a` (Task 2)

**3. [Rule 3 - Blocking] Ported test name mapped to `uielement` by the tracker**
- **Found during:** Task 2 `cargo xtask port-status --check` (violation: no Rust test `verify_focus_behavior_with_tab_on_focus_disabled_uielement`)
- **Issue:** the tracker's CamelCase→snake_case mapping does not split `UIElement`, so the Rust fn needed the same name.
- **Fix:** renamed the test fn to `verify_focus_behavior_with_tab_on_focus_disabled_uielement`.
- **Files modified:** `crates/uno-element/tests/focus_tab.rs`
- **Verification:** `port-status --check` exits 0 with 0 violations.
- **Committed in:** `9bb7e0a` (Task 2)

**4. [Rule 3 - Blocking] `port-status --capture` cannot run repo-wide**
- **Found during:** Task 3 (focus-visual inventories)
- **Issue:** pre-existing uncited WinUI path in `crates/uno-binding/src/property_path_listener.rs` (recorded in 05-03/05-10/05-12/05-13/05-14) makes `--capture` fail.
- **Fix:** wrote the two inventories from the pinned Uno blobs (`1f9d5ace...` and `ae146a6d...`) in the capture schema with dispositions hand-set.
- **Files modified:** two new `tracking/upstream-tests/uno/...` JSON files
- **Verification:** `port-status --check` reports `focus_rect.rs | 55/230 | 6/15 | 6/6`, exit 0.
- **Committed in:** `9d8e46c` (Task 3)

**5. [Rule 2 - Missing Critical] Focus-visual `should_show` needs enabled state**
- **Found during:** Task 3 (`should_show` / `GetFocusTarget`)
- **Issue:** `focus_properties::is_enabled` was private; WinUI skips the focus rect for a disabled `AllowFocusWhenDisabled` element.
- **Fix:** made `is_enabled` `pub(crate)` and used it in `should_show`.
- **Files modified:** `crates/uno-element/src/focus_properties.rs`, `crates/uno-element/src/focus_rect.rs`
- **Verification:** focus_visuals suite passes.
- **Committed in:** `9d8e46c` (Task 3)

---
**Total deviations:** 5 auto-fixed (2 bugs, 2 missing critical, 1 blocking... see list: 1 bug, 2 missing critical, 2 blocking)
**Impact on plan:** No scope creep; all fixes are internal plumbing required for correctness and the tracker/T-05-34/T-05-35 gates.

## Prohibitions Check (D-11, T-05-34, T-05-35)

- **No template/theme/Phase 4 dependency for focus visuals (D-11):** `focus_rect.rs` builds composition visuals directly; no ControlTemplate, visual state, default style or theme resource is consulted; tests run with code-built trees only.
- **Bounded search (T-05-34):** every search runs under `element_count * 8 + 64` visits; `bounded_search_on_nested_cycle_scopes_terminates` runs 400 searches over a 204-element tree with three nested Cycle scopes and asserts every search returns a candidate within the bound.
- **No stale focus rectangle (T-05-35):** the overlay is rebuilt each frame from the live focused element and its FocusState; `removed_or_collapsed_focused_element_clears_the_overlay` and `focus_moving_moves_the_rectangle_and_removes_the_old_one` assert the old rectangle is gone.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; implements the planned T-05-34 and T-05-35 mitigations |

## Known Stubs
None - no stub patterns in the created/modified files. (The solid-brush-only focus colour reader is a documented ceiling with a `ponytail:` comment and a default-colour fallback, not a stub.)

## Issues Encountered
- `cargo xtask port-status --check` and Skia-backed tests need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree (same environment gap as earlier plans).
- `cargo xtask port-status --capture` fails repo-wide (pre-existing, Deviation 4); `port-status --check` passes (exit 0, 0 violations) and the whole workspace test run inside it reported no failures.
- The bounded-search test takes ~4 s in debug (400 searches over 204 elements, each counting the subtree for its bound); acceptable for the T-05-34 coverage.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 05-17 (XY focus) can extend `try_move_focus`/`find_next_element` for Up/Down/Left/Right and add the XY fields to `FindNextElementOptions`; the 6 `VerifyTryMoveFocusAsync*` rows are waiting on it.
- Plan 05-19/05-26 (popups) can add popup-subtree tab cycling where `get_tab_stop_candidate_element` currently falls back to the root when no `parent_element` exists.
- Phase 7-8 control pass: `UIElement.ProcessTabStop` override callbacks (AppBar/ComboBox), templated focus visuals with theme brushes (7 `Given_FrameworkElement_FocusVisuals` rows), rotated focus-rectangle host and ScrollViewer focus-visual rows.
- Open for verify-work: the plan-specified `SearchRoot` confinement for Next/Previous (WinUI ignores it), the `Once` direct-child semantics (follows focusmgr.cpp literally), and the inner-rect height using `left + right` (upstream C++ line 449).

## Verification Results
- `cargo test -p uno-element --test focus_tab` - 23 passed
- `cargo test -p uno-element --test focus_visuals` - 16 passed
- `cargo test -p uno-element --test focus` - 41 passed
- `cargo test -p uno-element --test keyboard` - 15 passed
- `cargo test -p uno-element --test hit_test` - 22 passed
- `cargo test -p uno-host-headless --test deterministic` - 1 passed
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` - exit 0, 0 violations (`focus_manager.rs 29/29`, `focus_rect.rs 6/6` ported passing)
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/focus_rect.rs`, `crates/uno-element/tests/focus_tab.rs`, `crates/uno-element/tests/focus_visuals.rs`, the two Uno focus-visual inventories, `05-15-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `e50add0`, `9bb7e0a`, `9d8e46c`.
- Gates: focus_tab (23 passed), focus_visuals (16 passed), focus (41 passed), keyboard (15 passed), hit_test (22 passed), headless deterministic (1 passed), stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean).

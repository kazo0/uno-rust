---
phase: 05-input-focus-gestures-and-popups
plan: 17
subsystem: input
tags: [xy-focus, focus-manager, keyboard-navigation, projection-algorithm, proximity-strategy, bubbling, tree-06, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-15 FocusManager tab navigation, FindNextElementOptions.SearchRoot, NoFocusCandidateFound; 05-13 keyboard default-processing steps; 05-02 routed events; 03-12 ContentRoot composition root"
provides:
  - "xy_focus: XyFocus, XyFocusParams, XyFocusOptions, Manifolds, algorithms (XYFocusAlgorithms.cpp projection heuristic + vision cone), algorithm_helper (distances/shadow/rect+polygon tests), proximity_strategy (NavigationDirectionDistance/RectilinearDistance), tree_walker (candidate walk, root-coordinate bounds), bubbling (XYFocus* overrides, strategy resolution, TryXYFocusBubble)"
  - "focus_manager: directional FindNextElement/TryMoveFocus (Up/Down/Left/Right), per-root XyFocus state, FindNextElementOptions ExclusionRect/HintRect/XYFocusNavigationStrategyOverride, try_directional_focus_in_root"
  - "keyboard: unhandled arrow KeyDown drives XY focus when XYFocusKeyboardNavigation resolves to Enabled"
  - "tests/focus_xy.rs (29 tests: tracer, strategies, overrides, bubbling, options, degenerate rectangles, 19 ported Uno runtime tests) and 28 xy_focus unit tests (27 ported Uno unit tests + strategy bubbling)"
  - "six Uno test inventories (3 unit, 3 runtime); 7 inherited FocusTests awaiting:05-17 rows re-dispositioned to phase8"
affects: [07/08 control pass (templated Button/TextBlock TryMoveFocusAsync rows, ScrollViewer tree-walker rows), 05-19/05-26 popups (search scope over popup roots), verify-work (override focusability validation vs XYFocus.cpp:77)]

actuals:
  tokens: 37482
  tasks: 3
  commits: 3
  plan_head_before: 7081a6a0a97e223320befacd2b5a14ff9c6a9774
  plan_head_after: 2486a20da6ece80491761cb70257217838fa2458

tech-stack:
  added: []
  patterns:
    - "XY ranking is a literal port: every weight, threshold, cone angle, tie-break and manifold update carries a XYFocusAlgorithms.cpp / ProximityStrategy.cpp / AlgorithmHelper.cpp line citation; geometry in f64 on uno_types::Rect"
    - "Per-focus-manager XY state: XyFocus (heuristic + h/v manifolds) lives on FocusRootState; manifold updates happen only after a successful focus move (FindAndSetNextFocus), never in FindNextElement queries"
    - "Arrow keys resolve an XYFocusKeyboardNavigation scope by walking up from the focused element (Enabled = search root, Disabled = stop, Auto = keep walking), then search with should_consider_xy_focus_keyboard_navigation"
    - "Candidate bounds are root coordinates from focus_rect::global_bounds (TransformToVisual(null)); non-finite bounds are filtered before scoring (T-05-39)"
    - "TDD RED evidence recorded under .gsd/tdd-evidence/05-17/ (gitignored) as a TAP translation of the genuine cargo test output, validated with gsd_run check tdd-red-evidence"

key-files:
  created:
    - crates/uno-element/src/xy_focus/mod.rs
    - crates/uno-element/src/xy_focus/algorithms.rs
    - crates/uno-element/src/xy_focus/algorithm_helper.rs
    - crates/uno-element/src/xy_focus/proximity_strategy.rs
    - crates/uno-element/src/xy_focus/tree_walker.rs
    - crates/uno-element/src/xy_focus/bubbling.rs
    - crates/uno-element/tests/focus_xy.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Input/Focus/Given_XYFocusAlgorithms.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Input/Focus/Given_XYFocusBasicAlgorithm.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Input/Focus/Given_XYFocusProximityStrategy.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_XYFocusTreeWalker.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_XYFocusBubbling.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FocusManagerDirection_UITest.cs.json
  modified:
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/focus_rect.rs
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/lib.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json

key-decisions:
  - "Top-level explicit XYFocus* override is validated as focusable before it wins (get_direction_override(..., ignore_focusability=false)), as the plan's must-haves require; WinUI XYFocus.cpp:77 passes ignoreFocusability=true and relies on SetFocusedElement to reject it, which would skip the algorithm fallback the plan specifies"
  - "Explored-list cache (m_exploredList) is not ported: its key includes raw element pointers and a reused address would hit a stale entry; it is a pure optimisation and results are identical"
  - "Occlusivity testing and active-scroller participation are not modelled in this phase (no ScrollViewer): every focusable candidate is treated as visible; the three ScrollViewer tree-walker rows await phase7"
  - "Focus engagement (engagedControl) is not passed: engagement needs gamepad input, which this phase does not deliver; the engaged-control candidate branch is omitted"
  - "Directional arrow handling starts at the focused element itself (Uno's UnoFocusInputHandler.TryHandleDirectionalFocus) rather than WinUI eventmgr's pSource != pVisual skip, matching the plan wording 'resolves to enabled for the focused element'"
  - "GetMaxRootBoundsDistance mirrors std::max_element with XYFocus.cpp:321-332's comparator (largest left / smallest right / largest top / smallest bottom), not the intuitive furthest-edge pick"
  - "FindNextElementOptions stays a plain Rust struct (from 05-15) extended with exclusion_rect, hint_rect and xy_focus_navigation_strategy_override rather than a DependencyObject model instance"
  - "The 7 inherited FocusTests rows awaiting 05-17 were re-dispositioned to phase8: their bodies need templated Button/StackPanel/TextBlock controls, XAML trees and the TryMoveFocusAsync event-order harness, none of which this phase provides"

patterns-established:
  - "One Rust file per upstream file under a module directory; module header carries Port of / Tests lines for the port tracker"
  - "XY options are built once in focus_manager (xy_focus_options) from the public FindNextElementOptions plus the focused element's root bounds"
  - "Non-finite candidate bounds are filtered in tree_walker before scoring; is_empty_rect treats NaN as empty (T-05-39)"

requirements-completed: [TREE-06]

coverage:
  - id: D1
    description: "Arrow keys move keyboard focus by WinUI's projection algorithm when XYFocusKeyboardNavigation resolves to Enabled; disabled/default moves nothing and NoFocusCandidateFound is raised on a dead end"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/focus_xy.rs#tracer_right_arrow_moves_keyboard_focus_to_the_control_on_the_right, #tracer_arrow_keys_move_nothing_when_xy_keyboard_navigation_is_not_enabled"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --lib xy_focus (28 passed); cargo test -p uno-element --test focus_xy (29 passed); --test focus_tab (23 passed); --test keyboard (15 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Proximity strategies (NavigationDirectionDistance, RectilinearDistance), strategy bubbling and inheritance, explicit XYFocus* overrides (ignored when not focusable), ancestor override bubbling, SearchRoot/ExclusionRect/HintRect/strategy-override options, deterministic degenerate rectangles"
    requirement: TREE-06
    verification:
      - kind: unit
        ref: "crates/uno-element/src/xy_focus/proximity_strategy.rs (4 ported Given_XYFocusProximityStrategy tests); crates/uno-element/src/xy_focus/algorithms.rs (23 ported Given_XYFocusAlgorithms + Given_XYFocusBasicAlgorithm tests); bubbling.rs strategy test"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/focus_xy.rs#proximity_strategies_rank_candidates_like_winui, #strategy_on_ancestor_is_inherited_and_explicit_descendant_wins, #explicit_xy_focus_override_wins_when_focusable_and_is_ignored_when_not, #xy_focus_override_on_ancestor_is_honoured_as_bubbling_specifies, #options_search_root_exclusion_rect_and_hint_rect_are_honoured, #options_strategy_override_replaces_element_strategy_and_auto_uses_parent, #degenerate_rectangles_are_deterministic, #no_candidate_returns_none_and_try_move_focus_raises_event"
        status: pass
    human_judgment: false
  - id: D3
    description: "Ported Uno XY runtime tests (tree walker, bubbling, FocusManager direction) pass under their mapped names and no tracker row awaits 05-17"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/focus_xy.rs (5 Given_XYFocusTreeWalker, 8 Given_XYFocusBubbling, 6 Given_FocusManagerDirection_UITest cases)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; xy_focus rows: algorithms 23/23, proximity_strategy 4/4, bubbling 8/8, mod 6/6, tree_walker 5/8); grep -rho awaiting:05-17 tracking/upstream-tests | wc -l == 0"
        status: pass
      - kind: other
        ref: "cargo xtask stub-gate; cargo xtask core-purity; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

metrics:
  duration: 12 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 17: XY Focus Navigation Summary

**WinUI's directional XY focus navigation: the projection and proximity ranking algorithms, explicit XYFocus* overrides with bubbling, strategy inheritance, SearchRoot/ExclusionRect/HintRect options, arrow-key handling and the directional FocusManager API, proven by 28 unit tests and 29 integration tests including 19 ported Uno runtime cases.**

## Performance

- **Duration:** 12 min
- **Started:** 2026-12-18T05:06:00Z (approx.)
- **Completed:** 2026-12-18T05:18:41Z
- **Tasks:** 3
- **Files modified:** 18 (13 created, 5 modified)

## Accomplishments
- `crates/uno-element/src/xy_focus/` — six files mirroring upstream: `mod.rs` (`XyFocus`, `XyFocusParams`, `XyFocusOptions`, `Manifolds`, `get_next_focusable_element`, ranking, best-candidate tie-breaks, max-root-bounds distance), `algorithms.rs` (`XYFocusAlgorithms` weights, `GetScore`, vision cone, `UpdateManifolds`), `algorithm_helper.rs` (primary/secondary distances, shadow percentage, rect/polygon helpers), `proximity_strategy.rs` (`NavigationDirectionDistance` / `RectilinearDistance`), `tree_walker.rs` (candidate walk, directional-region check, root-coordinate bounds, finite-bounds filter), `bubbling.rs` (`GetDirectionOverride`, `TryXYFocusBubble`, `GetStrategy`, RTL property swap).
- `focus_manager.rs`: `FocusRootState` owns a per-root `XyFocus`; `find_next_element` and `try_move_focus` handle Up/Down/Left/Right; `FindNextElementOptions` gained `exclusion_rect`, `hint_rect` and `xy_focus_navigation_strategy_override`; directional moves update manifolds only after focus actually moved; `NoFocusCandidateFound` is raised on a dead end; `try_directional_focus_in_root` serves the keyboard path.
- `keyboard.rs`: the arrow default-processing step resolves the `XYFocusKeyboardNavigation` scope (Enabled search root, Disabled stop, Auto walk up) and calls the directional move with `FocusState::Keyboard`, reporting the key handled only when focus moved.
- `tests/focus_xy.rs` (29 tests): the Task 1 tracer, strategy/proximity differences, ancestor strategy inheritance, explicit override (focusable wins; collapsed/disabled ignored), ancestor override bubbling, SearchRoot/ExclusionRect/HintRect/strategy-override options, degenerate rectangles (zero-size focused element, identical bounds, zero-size candidate), NoFocusCandidateFound, and the 19 ported Uno runtime tests.
- `xy_focus` unit tests (28): the 27 ported Uno unit-test cases (Given_XYFocusAlgorithms 8, Given_XYFocusBasicAlgorithm 15, Given_XYFocusProximityStrategy 4) plus a strategy-bubbling test.
- Tracking: six new Uno inventories (3 unit, 3 runtime); the 7 inherited `FocusTests` `awaiting:05-17` rows re-dispositioned to phase8; the 3 ScrollViewer tree-walker rows to phase7.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — the Right arrow moves keyboard focus to the control on the right** - `890e7a0` (feat)
2. **Task 2: Proximity strategies, bubbling, explicit overrides and options; port the XY unit tests** - `076a34d` (feat)
3. **Task 3: Port the XY runtime tests and settle the rows waiting on XY navigation** - `2486a20` (test)

**Plan metadata:** (this commit) (docs: complete 05-17 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end after the Task 1 commit and passed — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Task 2)

- **RED:** the 28 xy_focus unit tests were written beside the modules against a skeleton `proximity_strategy::get_score` returning `0.0` and ignored `ExclusionRect`/`HintRect` fields. `cargo test -p uno-element --lib xy_focus` exited 101 with **12 failed, 16 passed** on assertions (e.g. `xy_focus::proximity_strategy::tests::verify_proximity_strategy_closest_to_axis`: `score_a > score_b` failed with both scores 0; `verify_left`/`verify_right`/`verify_up`/`verify_down` returned the default `Rect` instead of the expected element). Evidence at `.gsd/tdd-evidence/05-17/task2-red.json` (TAP translation in `task2-red.tap`, raw output in `task2-red-raw.txt`); `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`). Semantic assessment: the target test compiled and executed, failed on the planned score assertion because the proximity scorer was a skeleton, with no build/setup/import faults; the 16 passing tests were the projection-algorithm, helper, shadow and strategy-bubbling cases the Task 1 tracer already implemented as planned.
- **GREEN:** full `ProximityStrategy::GetScore`, `ExclusionRect`/`HintRect` handling in `get_next_focusable_element`, hint-aware manifold update, and the Task 2 integration tests; all 28 unit tests and 29 integration tests pass.
- **Commit shape:** one `feat(element)` commit for Task 2 (same as plans 05-12/05-13/05-14/05-15); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/xy_focus/mod.rs` - `XyFocus`, `XyFocusParams`, `XyFocusOptions`, `Manifolds`/`Manifolds`, `get_next_focusable_element`, ranking, best-candidate tie-breaks, max-root-bounds distance, strategy enum constants
- `crates/uno-element/src/xy_focus/algorithms.rs` - projection heuristic (`GetScore`, vision cone, `UpdateManifolds`) + 23 ported unit tests
- `crates/uno-element/src/xy_focus/algorithm_helper.rs` - axis distances, shadow percentage, rect/polygon helpers
- `crates/uno-element/src/xy_focus/proximity_strategy.rs` - proximity scores + 4 ported unit tests
- `crates/uno-element/src/xy_focus/tree_walker.rs` - candidate walk, directional regions, bounds, finite filter
- `crates/uno-element/src/xy_focus/bubbling.rs` - direction overrides, bubbling, strategy resolution + strategy unit test
- `crates/uno-element/src/focus_manager.rs` - directional navigation, per-root `XyFocus`, options fields, `try_directional_focus_in_root`
- `crates/uno-element/src/keyboard.rs` - arrow default-processing step
- `crates/uno-element/src/focus_rect.rs` - `global_bounds` made `pub(crate)` for the tree walker
- `crates/uno-element/src/lib.rs` - `pub mod xy_focus`
- `crates/uno-element/tests/focus_xy.rs` - 29 tests (tracer, Task 2 behaviours, 19 ported Uno runtime cases)
- `tracking/upstream-tests/uno/.../Input/Focus/Given_XYFocus{Algorithms,BasicAlgorithm,ProximityStrategy}.cs.json` - new unit inventories
- `tracking/upstream-tests/uno/.../Input/Given_XYFocus{TreeWalker,Bubbling}.cs.json`, `.../Given_FocusManagerDirection_UITest.cs.json` - new runtime inventories
- `tracking/upstream-tests/uno/.../MUX/Input/Focus/FocusTests.cs.json` - 7 `awaiting:05-17` rows → `awaiting:phase8`

## Decisions Made
- The top-level explicit `XYFocus*` override is validated as focusable (`get_direction_override(..., ignore_focusability=false)`) so a collapsed/disabled override falls back to the algorithm, as the plan's must-haves require; WinUI `XYFocus.cpp:77` passes `ignoreFocusability=true` and relies on `SetFocusedElement` to reject the target, which would not fall back to the algorithm.
- The explored-list cache is not ported: its key hashes raw element pointers, so a reused address could hit a stale "no candidate" entry; it is a pure optimisation and the search result is identical.
- Occlusion testing, active-scroller participation and focus engagement are not modelled in this phase (no ScrollViewer, no gamepad input); the ScrollViewer tree-walker rows await phase7.
- Arrow directional handling walks up from the focused element itself (Uno's `UnoFocusInputHandler`) rather than skipping the source as WinUI's eventmgr does, matching the plan's "resolves to enabled for the focused element".
- `GetMaxRootBoundsDistance` mirrors `std::max_element` with `XYFocus.cpp:321-332`'s comparator exactly (largest left / smallest right / largest top / smallest bottom).
- `FindNextElementOptions` stays the plain Rust struct introduced in 05-15, extended with the XY fields rather than becoming a `DependencyObject` model instance.
- The 7 inherited `FocusTests` rows were re-dispositioned to phase8 because their bodies need templated Button/StackPanel/TextBlock controls, XAML trees and the `TryMoveFocusAsync` event-order harness.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Explicit override validated for focusability before it wins**
- **Found during:** Task 1 (plan must-have: an explicit XYFocus target "wins ... when that target is focusable, and is ignored when it is not")
- **Issue:** WinUI's top-level `GetDirectionOverride` call passes `ignoreFocusability=true`; returning a collapsed/disabled target would fail in `SetFocusedElement` instead of falling back to the algorithm, contradicting the plan's behaviour bullet.
- **Fix:** the top-level lookup uses `ignore_focusability=false`; `TryXYFocusBubble` and the bubbling tests keep the upstream validation rules.
- **Files modified:** `crates/uno-element/src/xy_focus/mod.rs`
- **Verification:** `explicit_xy_focus_override_wins_when_focusable_and_is_ignored_when_not` passes.
- **Committed in:** `890e7a0` (Task 1)

**2. [Rule 1 - Bug] Max-root-bounds comparator matched to upstream `max_element` semantics**
- **Found during:** Task 1 (implementation review against XYFocus.cpp:315-342)
- **Issue:** the first draft picked the furthest edge; WinUI/Uno pick the largest left / smallest right / largest top / smallest bottom under their comparators.
- **Fix:** replaced the comparator with the literal upstream ordering.
- **Files modified:** `crates/uno-element/src/xy_focus/mod.rs`
- **Verification:** projection unit tests and integration tests pass; distance values only scale the cone/maxDistance.
- **Committed in:** `890e7a0` (Task 1)

**3. [Rule 3 - Blocking] `port-status --capture` fails repo-wide; inventories hand-written**
- **Found during:** Task 2 (unit inventories) and Task 3 (runtime inventories)
- **Issue:** pre-existing uncited WinUI path in `crates/uno-binding/src/property_path_listener.rs` (recorded in 05-03/05-10/05-12/05-13/05-14/05-15) makes `--capture` exit 3.
- **Fix:** wrote the six inventories from the pinned Uno blobs (`2644c82a6f`) in the capture schema (sorted keys/tests, blob hashes from `git rev-parse`), with dispositions set by hand.
- **Files modified:** six new `tracking/upstream-tests/uno/...` JSON files
- **Verification:** `cargo xtask port-status --check` exits 0; rows report algorithms 23/23, proximity_strategy 4/4, bubbling 8/8, mod 6/6, tree_walker 5/8.
- **Committed in:** `076a34d` (Task 2), `2486a20` (Task 3)

---

**Total deviations:** 3 auto-fixed (1 missing critical, 1 bug, 1 blocking)
**Impact on plan:** No scope creep; deviation 1 implements the plan's explicit must-have, deviation 2 is a fidelity fix, deviation 3 is the known tracker tooling gap handled as in 05-15.

## Prohibitions Check

- **No invented ranking heuristic:** every weight (15/1/10000/50), threshold (0.25/0.02), cone angle (pi/4), score formula, tie-break and manifold update is copied from `XYFocusAlgorithms.cpp` / `ProximityStrategy.cpp` / `AlgorithmHelper.cpp` / `XYFocus.cpp` with line citations in the code.
- **No focus move on arrows without XY keyboard navigation:** `keyboard.rs` only runs the directional step when `directional_focus_scope` finds an `Enabled` ancestor; `tracer_arrow_keys_move_nothing_when_xy_keyboard_navigation_is_not_enabled` asserts both no move and no `NoFocusCandidateFound`.
- **No NaN or panic on degenerate rectangles (T-05-39):** `is_empty_rect` rejects NaN, `tree_walker` filters non-finite candidate bounds before scoring, override targets are re-validated as live and focusable, and `degenerate_rectangles_are_deterministic` covers zero-size focused/candidate bounds and identical bounds.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; implements the planned T-05-39 finite-bounds and override-validation mitigations |

## Known Stubs
None - no stub patterns in the created/modified files. Documented ceilings (with code comments): occlusivity/scroll participation and focus engagement are not modelled in this phase; the explored-list cache is omitted; `IFocusable` (Hyperlink) override property mapping is not ported.

## Issues Encountered
- Skia-backed tests and `port-status --check` need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree (same environment gap as earlier plans).
- `cargo xtask port-status --capture` fails repo-wide (Deviation 3); `port-status --check` exits 0 with 0 violations.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plans 05-18/05-19/05-26 can layer accelerators and popups on the directional API; popup-root search scopes will need the search-root/tree-walker path to include popup roots when those land.
- Phase 7 (07-06 ScrollViewer): the three ScrollViewer tree-walker rows (scroll participation, occlusion) are waiting.
- Phase 8 (08-01 Buttons, 08-03 text input): the 7 re-dispositioned `FocusTests` rows need templated controls and the `TryMoveFocusAsync` event-order harness.
- Open for verify-work: the plan-specified focusability validation of the top-level override (vs XYFocus.cpp:77), the per-root manifold persistence and reset rules (upstream-flagged), and the omitted explored-list cache.

## Verification Results
- `cargo test -p uno-element --test focus_xy` - 29 passed
- `cargo test -p uno-element --lib xy_focus` - 28 passed
- `cargo test -p uno-element --test focus_tab` - 23 passed
- `cargo test -p uno-element --test keyboard` - 15 passed
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` - exit 0, 0 violations (`algorithms.rs 23/23`, `proximity_strategy.rs 4/4`, `bubbling.rs 8/8`, `mod.rs 6/6`, `tree_walker.rs 5/8` ported passing)
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/xy_focus/{mod,algorithms,algorithm_helper,proximity_strategy,tree_walker,bubbling}.rs`, `crates/uno-element/tests/focus_xy.rs`, the six Uno XY inventories, `05-17-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `890e7a0`, `076a34d`, `2486a20`.
- Gates: focus_xy (29 passed), xy_focus unit (28 passed), focus_tab (23 passed), keyboard (15 passed), stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean), awaiting:05-17 count 0.

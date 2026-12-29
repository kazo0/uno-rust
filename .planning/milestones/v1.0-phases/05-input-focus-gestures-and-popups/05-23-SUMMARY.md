---
phase: 05-input-focus-gestures-and-popups
plan: 23
subsystem: input
tags: [key-tips, keytipmanager, keytip-automatic-placement, access-keys, tree-06, d-11, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-22 access keys (AccessKeyDisplayRequested/Dismissed raise points in owner.rs, AccessKeyManager::are_key_tips_enabled/set_are_key_tips_enabled, scope tree show/hide events), 05-19 Popup and PopupRoot (in-window popup, IsHitTestVisible false, popup-first hit testing), 05-15 focus overlay and prepare_frame post-layout update, 05-02 API-model KeyTip properties and KeyTipPlacementMode"
provides:
  - "crates/uno-element/src/key_tip_manager.rs: per-root KeyTipManager on ContentRootState (show/hide by weak owner, internal Popup holding Border + TextBlock, theme constants LIGHT/DEFAULT_VISUAL_PROPERTIES, post-layout update_key_tips, reset on mode change and AreKeyTipsEnabled=false, cleanup on owner removal/root drop)"
  - "crates/uno-element/src/key_tip_automatic_placement_algorithm.rs: public pure placement (RectBounds, KeyTipPlacement, AUTO..HIDDEN, get_key_tip_position, position_key_tips) — port of KeytipAutomaticPlacementAlgorithm.cpp/.h"
  - "Call sites: access_keys/owner.rs (KeyTip show/hide before the event raise, uielement.cpp:15030/15051), scope_tree.rs and input_interceptor.rs (on_access_key_mode_changed at AKOnIsActiveChanged), access_key_manager.rs (set_are_key_tips_enabled(false) resets live roots), content_root.rs (key_tip_manager field/accessor), composition_target.rs (update_key_tips after layout in prepare_frame)"
  - "tracking/deviations/05-23-key-tip-theme-values.md (D-11 theme-value constants, closed by Phase 6 resource lookup)"
  - "crates/uno-element/tests/key_tips.rs: 16 integration tests (tracer + 15 Task 2 behaviours); 8 algorithm unit tests in key_tip_automatic_placement_algorithm.rs"
affects: [verify-work (live WinUI comparison; no upstream KeyTip tests exist), Phase 6 resource lookup replacing theme constants, Phase 7-8 controls with AccessKey rows, 05-26 MenuFlyout scopes]
actuals:
  tokens: 24630
  tasks: 2
  commits: 2
  plan_head_before: b8cb82ed3452092da0fd03b3100c0e7e1074696c
  plan_head_after: 3440353

tech-stack:
  added: []
  patterns:
    - "Per-root manager state lives on ContentRootState::key_tip_manager (RefCell<KeyTipManager>); no thread-local strong state, so a dropped content root frees its entries and popups"
    - "KeyTip entries hold only a Weak<DependencyObject> to the owner; hide/show requests mutate the entry list under a short borrow, and popup creation/close/offset changes run outside the borrow (ADR 0003)"
    - "Show/hide are recorded synchronously (no WinUI 1 ms timer / finite-animation wait state) and applied in composition_target::prepare_frame after layout; hide and mode changes close popups immediately so no KeyTip outlives display mode"
    - "Theme values held as Light/Default constants selected by FrameworkElement::actual_theme (D-11); each constant cites its generic.xaml line"
    - "Pure placement algorithm over RectBounds/KeyTipPlacement structs; upstream's Cost quirk (KeyTip overlap scored with elementsOnScreen[i].cost) ported as written"
    - "TDD RED evidence recorded as a TAP translation under .gsd/tdd-evidence/05-23/ (gitignored) and validated with gsd_run check tdd-red-evidence"

key-files:
  created:
    - crates/uno-element/src/key_tip_manager.rs
    - crates/uno-element/src/key_tip_automatic_placement_algorithm.rs
    - crates/uno-element/tests/key_tips.rs
    - tracking/deviations/05-23-key-tip-theme-values.md
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/access_keys/owner.rs
    - crates/uno-element/src/access_keys/scope_tree.rs
    - crates/uno-element/src/access_keys/input_interceptor.rs
    - crates/uno-element/src/access_key_manager.rs

key-decisions:
  - "No upstream KeyTip test file exists at the pinned commits (WinUI's component tests are not in the open repository; Uno has no KeyTip implementation), so tests/key_tips.rs and the algorithm unit tests are written from the cited C++ and say so"
  - "WinUI's KeyTipManager 1 ms state timer, UpdatingKeyTips/ForciblyUpdatingKeyTips states and finite-animation wait (GoToState, KeyTipManager.cpp:708-783) are not ported: Phase 5 has no KeyTip transitions or finite animations (D-11). Show/hide requests are recorded synchronously and update_key_tips creates and places popups in prepare_frame after layout"
  - "hide_auto_key_tip_for_element and on_access_key_mode_changed close already-open KeyTip popups immediately (while keeping a hidden entry's placement mode for filtering inheritance) so the T-05-50 prohibition holds even before the next prepare_frame"
  - "KeyTip popups set IsHitTestVisible=false and IsTabStop=false and are not light-dismiss; popup-first hit testing skips them, so a press over a KeyTip exits display mode and reaches the element underneath"
  - "Theme values are the seven generic.xaml Light/Default resolutions held as constants chosen by the owner's ActualTheme (D-11); HighContrast and app overrides are not honoured until Phase 6's resource lookup (tracking/deviations/05-23-key-tip-theme-values.md)"
  - "KeyTipTarget is read from UIElement.KeyTipTarget; Control.TemplateKeyTipTarget is not consulted because Phase 5 has no templates (D-11)"
  - "Each shown entry's owner bounds are recomputed from the current layout before placement so a KeyTip follows its owner when layout moves it (plan behaviour); upstream only stores ObjectBounds at CreatePopup"
  - "focusable_element_bounds walks the root visual's live tree for focusable UIElements; TextElement bounds are not collected because Phase 5 has no text-element owners"
  - "The algorithm's Cost function uses elementsOnScreen[i].cost for a KeyTip overlap (KeytipAutomaticPlacementAlgorithm.cpp:383), not the KeyTip's own 10000 cost; ported as written and noted in code"
  - "Owner removal closes its KeyTip via the Hide event raised by the access-key scope; a dead weak owner is also removed on the next update, and ContentRootState::Drop's PopupRoot teardown closes remaining KeyTip popups silently"

patterns-established:
  - "Per-root visual manager pattern: internal popups owned by a manager on ContentRootState, updated from prepare_frame after layout, with weak owner links and immediate cleanup on mode/flag changes"
  - "Pure geometry/placement algorithms exposed as pub modules with table-driven unit tests beside the ported code"

requirements-completed: [TREE-06]

coverage:
  - id: D1
    description: "While display mode is on and AreKeyTipsEnabled is true, each access-key owner gets an internal KeyTip popup (Border containing a TextBlock with the key) placed beside it; exit display mode leaves zero open popups; Hidden shows none while events still fire; disabled flag shows none and events are unchanged"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/key_tips.rs#tracer_display_mode_shows_key_tip_popup_beside_each_owner_and_exit_removes_them"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/key_tips.rs (hidden_placement_mode_shows_no_popup_and_events_still_fire, disabled_key_tips_show_none_and_events_unchanged)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test key_tips && --test access_keys && --test popup"
        status: pass
    human_judgment: false
  - id: D2
    description: "Placement by KeyTipPlacementMode (Top, Bottom, Left, Right, Center, Auto, Hidden), KeyTipHorizontalOffset/KeyTipVerticalOffset, KeyTipTarget, right-to-left mirroring, root-edge clamping, and the pure automatic placement algorithm avoiding focusable elements, owners and other KeyTips; owner moves are followed on the next layout pass"
    requirement: TREE-06
    verification:
      - kind: unit
        ref: "crates/uno-element/src/key_tip_automatic_placement_algorithm.rs (8 tests: explicit_modes_place_keytip_around_owner, offsets_shift_each_mode_and_right_to_left_mirrors_horizontal_offset, clamping_keeps_keytip_inside_screen_bounds, zero_size_or_oversized_keytip_is_empty, automatic_placement_chooses_a_non_occluding_side, automatic_placement_keeps_keytips_from_overlapping, automatic_placement_hides_when_no_position_fits, manual_placement_breaks_ties_for_nearby_auto_keytips)"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/key_tips.rs (explicit_modes_place_keytip_top_bottom_left_right_center, offsets_shift_keytip_for_each_mode, key_tip_target_places_keytip_relative_to_target, keytip_stays_inside_root_near_each_edge, right_to_left_mirrors_left_right_and_horizontal_offset, owner_moved_by_layout_moves_keytip_on_next_pass, auto_placement_avoids_focusable_and_keytip_occlusion)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --lib key_tip_automatic_placement_algorithm && cargo test -p uno-element --test key_tips"
        status: pass
    human_judgment: false
  - id: D3
    description: "Multi-character narrowing trims the pressed prefix and hides non-matching KeyTips; entering a scope closes the old scope's KeyTips and shows the new ones; a press over a KeyTip exits display mode and reaches the element underneath; owner removal and content-root drop close KeyTips without leaks; KeyTips are never hit-testable or focusable"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/key_tips.rs (multi_char_keys_narrow_and_trim_pressed_prefix, entering_scope_closes_old_keytips_and_shows_new, press_over_keytip_exits_display_mode_and_reaches_element_under, owner_removed_from_tree_closes_keytip_without_leak, content_root_dropped_during_display_mode_closes_keytip_without_leak)"
        status: pass
    human_judgment: false
  - id: D4
    description: "KeyTip colours, padding, border thickness, font and size use the generic.xaml Light/Default dictionary constants selected by ActualTheme; the D-11 theme-value deviation is recorded with citations; port-status/stub-gate/core-purity/clippy clean"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/key_tips.rs (tracer_... Light background #FF767676, dark_theme_owner_uses_default_dictionary_constants)"
        status: pass
      - kind: other
        ref: "tracking/deviations/05-23-key-tip-theme-values.md; cargo xtask stub-gate; cargo xtask core-purity; cargo xtask port-status --check (exit 0, key_tip_manager.rs and key_tip_automatic_placement_algorithm.rs rows); cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 14min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 23: KeyTip Visuals for Access Keys Summary

**WinUI's default KeyTip visuals for access keys in `uno-element`: a per-root `KeyTipManager` that opens an internal non-hit-testable Popup (Border + TextBlock) per access-key owner, WinUI's placement modes with offsets, RTL, clamping and `KeyTipTarget`, the pure `KeytipAutomaticPlacementAlgorithm` automatic placement, complete cleanup on every exit path, the D-11 theme-value deviation record, 8 algorithm unit tests and 16 integration tests written from the cited C++ — clean gates.**

## Performance

- **Duration:** 14 min
- **Started:** 2026-12-18T07:07:00Z (approx.)
- **Completed:** 2026-12-18T07:20:30Z
- **Tasks:** 2
- **Files modified:** 11 (4 created, 7 modified)

## Accomplishments
- `crates/uno-element/src/key_tip_manager.rs`: `KeyTipManager` per content root (`ContentRootState::key_tip_manager`) with `show_auto_key_tip_for_element` / `hide_auto_key_tip_for_element` (weak owner entries, placement-mode inheritance during filtering), `create_key_tip` (Border with Background/BorderBrush/BorderThickness/Padding, TextBlock with Foreground/FontFamily/FontSize/Text, internal Popup with `IsHitTestVisible=false` and `IsTabStop=false`, Border measured at `(inf, inf)` for its KeyTip size), `update_key_tips` (hide/remove, create popups, refresh owner bounds, run placement, set popup offsets), `on_access_key_mode_changed`, `reset_all_live_roots` and the Light/Default `KeyTip*` constants with generic.xaml line citations.
- `crates/uno-element/src/key_tip_automatic_placement_algorithm.rs`: pure port of `KeytipAutomaticPlacementAlgorithm.cpp/.h` — `RectBounds` (`is_uniform`, `intersects`), `KeyTipPlacement`, `get_key_tip_position` (all explicit modes, offsets, RTL, clamping, empty-rect failure), `are_close`, `choose_placement`, `cost` (upstream quirk preserved), `position_keytip_iteration`, `position_key_tips` (explicit first, then 15 iterations), plus 8 table-driven unit tests.
- Call sites at upstream's points: `access_keys/owner.rs` calls the KeyTip manager before raising `AccessKeyDisplayRequested`/`Dismissed` (uielement.cpp:15030/15051); `scope_tree::set_container_active` and `input_interceptor::try_process_key_impl` reset KeyTips on a mode change (`AKOnIsActiveChanged`, AccessKeyManager_partial.cpp:64-88); `AccessKeyManager::set_are_key_tips_enabled(false)` resets every live root (`KeyTipManager::SetAreKeyTipsEnabled`, KeyTipManager.cpp:659-671); `composition_target::prepare_frame` calls `update_key_tips` after layout and requests another frame when popups changed.
- `tracking/deviations/05-23-key-tip-theme-values.md`: records the seven theme values held as constants (D-11), with upstream citations and Phase 6 (06-09 Fluent theme as XAML data) named as the phase whose resource lookup replaces them.
- `crates/uno-element/tests/key_tips.rs`: 16 integration tests — the tracer, explicit modes, offsets, `KeyTipTarget`, Hidden, edge clamping, multi-character narrowing, scope transition, disabled flag, press-through, owner removal, content-root drop, owner move, Dark theme constants, Auto placement and RTL.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — entering display mode shows a KeyTip popup beside each owner, leaving removes them** - `9c8bfa9` (feat)
2. **Task 2: Placement modes, offsets, KeyTipTarget, automatic placement, narrowing and cleanup** - `3440353` (feat)

**Plan metadata:** (this commit) (docs: complete 05-23 plan)

## TDD (Task 2)

- **RED:** Task 2 tests were written first — the 8 algorithm unit tests (with stubbed `get_key_tip_position`/`position_key_tips`) and 15 new integration tests in `tests/key_tips.rs` — and run against the Task 1 manager. `cargo test -p uno-element --test key_tips` exited 101 with **10 passed, 6 failed** on planned assertions: `auto_placement_avoids_focusable_and_keytip_occlusion` (target; Auto entry left at the origin), `offsets_shift_keytip_for_each_mode`, `key_tip_target_places_keytip_relative_to_target`, `keytip_stays_inside_root_near_each_edge`, `owner_moved_by_layout_moves_keytip_on_next_pass` and `right_to_left_mirrors_left_right_and_horizontal_offset`. `cargo test -p uno-element --lib key_tip_automatic_placement_algorithm` exited 101 with **1 passed, 7 failed** (the zero-size/oversized case passes trivially against the zero stub). Raw output at `.gsd/tdd-evidence/05-23/red-raw-int.txt` and `red-raw-lib.txt` (gitignored), TAP translation at `red.tap`, record at `red.json`; `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-23/red.json --raw` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101, format tap, 16 tests / 6 failed, no report errors). Semantic assessment: the test binary compiled and all 16 tests ran; each failure was the assertion for placement behaviour absent from the Task 1 manager, not a compile, load, setup or fixture fault. The other 7 integration tests passed because Task 1 already implemented popup creation, Hidden mode, text trimming, scope transitions, cleanup and disabled behaviour.
- **GREEN:** implemented `get_key_tip_position`, `are_close`, `choose_placement`, `cost`, `position_keytip_iteration` and `position_key_tips` in `key_tip_automatic_placement_algorithm.rs`; wired the manager to read `KeyTipTarget`, horizontal/vertical offsets and RTL, refresh owner bounds each pass, call the algorithm and apply popup offsets. All 8 unit tests and 16 integration tests pass.
- **REFACTOR:** none needed — clippy workspace (`-D warnings`) clean; no behaviour change commits.
- **Commit shape:** one `feat(element)` commit per task (same as plans 05-13/05-15/05-17/05-18/05-21/05-22); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/key_tip_manager.rs` - per-root KeyTip manager, popup creation, theme constants, update/reset/cleanup
- `crates/uno-element/src/key_tip_automatic_placement_algorithm.rs` - pure explicit + automatic placement with 8 unit tests
- `crates/uno-element/tests/key_tips.rs` - 16 integration tests
- `tracking/deviations/05-23-key-tip-theme-values.md` - D-11 theme-value constants deviation
- `crates/uno-element/src/lib.rs` - `pub mod key_tip_automatic_placement_algorithm`, `pub(crate) mod key_tip_manager`
- `crates/uno-element/src/content_root.rs` - `key_tip_manager` field, accessor and initialisation
- `crates/uno-element/src/composition_target.rs` - `update_key_tips` after layout in `prepare_frame`; frame-needed flag
- `crates/uno-element/src/access_keys/owner.rs` - KeyTip show/hide calls before raising the access-key events
- `crates/uno-element/src/access_keys/scope_tree.rs` - `on_access_key_mode_changed` on root active change
- `crates/uno-element/src/access_keys/input_interceptor.rs` - `on_access_key_mode_changed` on mode-container active change
- `crates/uno-element/src/access_key_manager.rs` - `set_are_key_tips_enabled(false)` resets live roots

## Decisions Made
- No upstream KeyTip test file exists at the pinned commits, so the suites are written from WinUI's C++ (`KeyTipManager.cpp`, `KeyTip.cpp`, `KeytipAutomaticPlacementAlgorithm.cpp`, `generic.xaml`) and state so in their module docs.
- WinUI's 1 ms state timer and finite-animation wait state (`GoToState`) are not ported: Phase 5 has no KeyTip transitions or finite animations (D-11). Show/hide are recorded synchronously and `prepare_frame` applies them after layout.
- `hide_auto_key_tip_for_element` and mode changes close open popups immediately (no deferred hide) so no KeyTip popup survives display mode end or owner removal even before the next frame; the hidden entry is retained until the next update only to inherit its placement mode during narrowing.
- KeyTip popups are internal non-light-dismiss popups with `IsHitTestVisible=false` and `IsTabStop=false`; popup-first hit testing skips them, so a press over a KeyTip exits display mode and reaches the element beneath.
- Theme values are the seven Light/Default `generic.xaml` resolutions as constants chosen by the owner's `ActualTheme` (D-11); HighContrast and app overrides await Phase 6's resource lookup (`tracking/deviations/05-23-key-tip-theme-values.md`).
- `KeyTipTarget` comes from `UIElement.KeyTipTarget`; `Control.TemplateKeyTipTarget` is not consulted (no templates in Phase 5, D-11).
- Owner bounds are refreshed from the current layout on every placement pass so KeyTips follow a moved owner; upstream only stores them at popup creation.
- Focusable-element bounds walk the root visual's live tree; TextElement bounds are not collected (no text-element owners in Phase 5).
- Upstream's `Cost` quirk (KeyTip overlap scored with `elementsOnScreen[i].cost`, KeytipAutomaticPlacementAlgorithm.cpp:383) is ported as written and noted in code.

## Deviations from Plan

None - plan executed exactly as written.

## Prohibitions Check

- **No ControlTemplate, default style or theme-dictionary lookup for a KeyTip (D-11):** `create_key_tip` builds Border/TextBlock/Popup directly in code with the cited constants; no template, style or dictionary lookup is called; the deviation file records the constants.
- **No KeyTip popup or strong owner reference left behind (T-05-50):** entries hold `Weak<DependencyObject>` owners; hide/mode change/flag-off close popups immediately; `ContentRootState::Drop`'s PopupRoot teardown closes remaining popups; `owner_removed_from_tree_closes_keytip_without_leak` and `content_root_dropped_during_display_mode_closes_keytip_without_leak` assert weak-reference release and zero open popups after every exit path.
- **No KeyTip takes pointer input or focus (T-05-50):** every KeyTip popup sets `IsHitTestVisible=false` and `IsTabStop=false` and is not light-dismiss; `press_over_keytip_exits_display_mode_and_reaches_element_under` asserts the press exits display mode and reaches the element beneath.
- **No unbounded/NaN automatic placement (T-05-51):** algorithm ported as written with 15 bounded iterations; empty/zero-size/oversized cases covered by unit tests (`zero_size_or_oversized_keytip_is_empty`, `automatic_placement_hides_when_no_position_fits`); non-finite or empty owner bounds skip popup creation.
- **No package installs (T-05-SC):** none.
- **No stubs:** `cargo xtask stub-gate` exit 0; `core-purity` exit 0; no `todo!()`/`unimplemented!()`.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; T-05-50 mitigated by non-hit-testable/non-focusable popups, immediate close on hide/mode/flag changes and popup-root teardown, with open-popup and weak-reference assertions; T-05-51 mitigated by the bounded ported algorithm and empty/degenerate-bounds guards |

## Known Stubs
None - no stub patterns in the created/modified files. Documented ceilings: KeyTip theme values are Light/Default constants (deviation `05-23-key-tip-theme-values.md`; HighContrast and app overrides await Phase 6 resource lookup); WinUI's 1 ms timer / finite-animation wait state is not ported (D-11, no KeyTip transitions); `Control.TemplateKeyTipTarget` and TextElement owners are not applicable in Phase 5 (D-11).

## Issues Encountered
- The KeyTip tests measure text through `TextBlock`, so they install the committed fonts via `support::install_committed_fonts()` and need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree (as with the other font-backed tests and `port-status --check`).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Phase 6 (06-09 Fluent theme as XAML data) can replace the `LIGHT_VISUAL_PROPERTIES`/`DEFAULT_VISUAL_PROPERTIES` constants with theme-resource lookups once the resource system is reachable from core code; this closes `tracking/deviations/05-23-key-tip-theme-values.md`.
- Open for verify-work: no upstream KeyTip tests exist at the pinned commits, so the suite is written from the C++ and should be checked against a live WinUI run (edge-probe assumption flagged in the plan); theme values are asserted against generic.xaml, not a live WinUI lookup; the synchronous show/hide (no 1 ms timer/animation wait) is a D-11 simplification.

## Verification Results
- `cargo test -p uno-element --lib key_tip_automatic_placement_algorithm` - 8 passed
- `cargo test -p uno-element --test key_tips` - 16 passed
- `cargo test -p uno-element --test access_keys` - 24 passed
- `cargo test -p uno-element --test popup` - 53 passed
- `cargo test -p uno-element` (all targets) - all suites passed, 0 failed
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` (with `UNO_SKIA_LIB`) - exit 0, 0 violations; `key_tip_manager.rs | - | - | -`, `key_tip_automatic_placement_algorithm.rs | - | - | -`
- `cargo clippy --workspace --all-targets -- -D warnings` - clean
- `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-23/red.json --raw` - `RED_EVIDENCE_OK`

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/key_tip_manager.rs`, `crates/uno-element/src/key_tip_automatic_placement_algorithm.rs`, `crates/uno-element/tests/key_tips.rs`, `tracking/deviations/05-23-key-tip-theme-values.md`, `05-23-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `9c8bfa9`, `3440353`.
- Gates: key_tip_automatic_placement_algorithm lib (8 passed), key_tips (16 passed), access_keys (24 passed), popup (53 passed), full `cargo test -p uno-element` pass, stub-gate, core-purity, port-status --check (exit 0, 0 violations), clippy workspace (clean), RED evidence `RED_EVIDENCE_OK`.

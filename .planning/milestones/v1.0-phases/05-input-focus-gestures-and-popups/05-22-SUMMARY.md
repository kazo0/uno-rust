---
phase: 05-input-focus-gestures-and-popups
plan: 22
subsystem: input
tags: [access-keys, accesskeymanager, alt-display-mode, scopes, key-tips-flag, d-09, tree-06, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-13 keyboard routing (process_key_down/up/character, KeyRoutedEventArgs, modifier bits, key status), 05-12/05-15 FocusManager and focus change path, 05-18 keyboard accelerators, 05-19 popup roots, 05-02 API-model AccessKey/AccessKeyManager types and event constants"
provides:
  - "crates/uno-element/src/access_keys/: AkExport per content root (try_process_input_for_access_key, process_pointer_input, update_scope, add/remove element, on_is_enabled_changed, on_visibility_changed, cleanup_and_exit_current_scope, exit/enter_access_key_mode) in ten files — mod (AKExport), access_key (AccessKey), mode_container (ModeContainer), input_interceptor (InputInterceptor), owner (AccessKeyOwner + three event args + event raising), scope (Scope), scope_tree (ScopeTree), scope_builder (ScopeBuilder), tree_analyzer (TreeAnalyzer + folded VisualTreeAdapter/AKCommon), parser (AccessKeysParser)"
  - "crates/uno-element/src/access_key_manager.rs: AccessKeyManager static surface (is_display_mode_enabled, enter_display_mode, exit_display_mode, are_key_tips_enabled, set_are_key_tips_enabled, IsDisplayModeEnabledChanged handler list) with thread-wide any-root semantics"
  - "Call sites: keyboard.rs (key down/up before routing; character before CharacterReceived), pointer_input.rs (down/up/wheel exit), input_manager.rs (window deactivation exit), focus_manager.rs (update_scope after a focus change), ui_element.rs (AccessKey/Visibility/IsEnabled/IsAccessKeyScope/AccessKeyScopeOwner hooks and AccessKeyScopeOwner set validation), live_tree.rs (Enter/Leave scope updates), content_root.rs (per-root ak_export and live root iteration)"
  - "AccessKeyDisplayRequestedEventArgs, AccessKeyDisplayDismissedEventArgs, AccessKeyInvokedEventArgs exported from uno_element"
  - "tracking/deviations/05-22-access-key-default-invoke.md (D-09 automation-peer default invoke gap, closed by Phase 7)"
  - "crates/uno-element/tests/access_keys.rs: 24 integration tests (tracer, 17 Task 2 behaviours, 6 Task 3 API/default-invoke behaviours) plus 12 access_keys unit tests in the modules"
affects: [05-23 KeyTip visuals (AreKeyTipsEnabled flag and the show/hide event points), 05-26 MenuFlyout scopes, Phase 7 automation peers (KeyboardAutomationInvoker default invoke), Phase 8 controls with AccessKey rows, verify-work]

actuals:
  tokens: 40415
  tasks: 3
  commits: 4
  plan_head_before: 2e42d221779bf94c2ec50893b4dcabc585260a33
  plan_head_after: 0940f8c48668aa8d1fca6215cc13b7db841ecf76

tech-stack:
  added: []
  patterns:
    - "One Rust file per upstream AccessKeys file with its //! Port of: header; header-only helpers (VisualTreeAdapter.h, AKCommon.h) are folded into tree_analyzer.rs and named in its header"
    - "Per-root AkExport lives in ContentRootState::ak_export; the static AccessKeyManager keeps thread-wide state in a thread_local and iterates live_root_states() for any-root queries and ExitDisplayMode"
    - "Scope state updates happen in short RefCell borrows; every access-key event is snapshotted as an OwnerEvent list and raised only after the borrow is released (ADR 0003), so a handler may remove its element or exit display mode without a borrow panic"
    - "InputMessage is reconstructed from the host InputEvent with platform KEY_MODIFIER_* bits (Alt=0x1, Ctrl=0x2), not VirtualKeyModifiers bits; access-key characters are UTF-16 code units so surrogate pairs match upstream's wchar_t logic"
    - "AccessKeyManager.IsDisplayModeEnabledChanged uses a static handler list (extern \"C\" fn(ctx)) because the event is static"
    - "TDD RED evidence recorded as a TAP translation under .gsd/tdd-evidence/05-22/ (gitignored) and validated with gsd_run check tdd-red-evidence"

key-files:
  created:
    - crates/uno-element/src/access_keys/mod.rs
    - crates/uno-element/src/access_keys/access_key.rs
    - crates/uno-element/src/access_keys/mode_container.rs
    - crates/uno-element/src/access_keys/input_interceptor.rs
    - crates/uno-element/src/access_keys/owner.rs
    - crates/uno-element/src/access_keys/scope.rs
    - crates/uno-element/src/access_keys/scope_tree.rs
    - crates/uno-element/src/access_keys/scope_builder.rs
    - crates/uno-element/src/access_keys/tree_analyzer.rs
    - crates/uno-element/src/access_keys/parser.rs
    - crates/uno-element/src/access_key_manager.rs
    - crates/uno-element/tests/access_keys.rs
    - tracking/deviations/05-22-access-key-default-invoke.md
  modified:
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/lib.rs

key-decisions:
  - "No upstream access-key test file exists at the pinned commits (Uno has only the event-args types and an unimplemented AccessKeyExport; WinUI's component tests are not in the open repository), so tests/access_keys.rs is written from the cited C++ and says so in its module doc"
  - "AccessKeyDisplayRequested/Dismissed are raised synchronously here; upstream raises them with fRaiseSync=FALSE (queued). Tests and KeyTip visuals (05-23) observe them immediately; the event payloads match upstream"
  - "The scope tree is re-entrancy safe by construction: Scope methods mutate the accumulator/owners and return OwnerEvent lists, and ScopeTree raises them after dropping the export borrow; an unhandled invoke's focus fallback and DismissOnInvoked/ShowAccessKeys refresh run on re-read state"
  - "IsValidAKElement requires the element to be live and every ancestor Control to be enabled (WinUI's IsEnabled is coerced; this port coerces nothing), satisfying the disabled/collapsed/detached prohibition"
  - "AccessKeyScopeOwner writes are validated in UIElement's validate_set (UIElement_Partial.cpp:3099-3124): the owner must be FlyoutBase/UIElement/TextElement and a UIElement owner must have IsAccessKeyScope set, else PropertyError::InvalidValue"
  - "Window deactivation exits display mode per the plan's must-have; the pinned upstream has no deactivation call site for GetAKExport (nearest: InputServices.cpp:3050 ProcessWindowMove and UWPWindowImpl.cpp:708 size change)"
  - "Task 3's AccessKeyManager API (enter/exit display mode, key-tips flag, changed event) was already complete from Task 1; Task 3's tests ran green once the test helper registered the changed handler once per thread, so Task 3 has no separate RED record"
  - "The only gap recorded is the automation-peer default invoke (D-09), in tracking/deviations/05-22-access-key-default-invoke.md, closed by the Phase 7 automation peer tree"
  - "MenuFlyoutPresenter scope-owner special case and MenuFlyoutSubItem/RichTextBlock/Paragraph child arms are not instantiated in this phase (MenuFlyout content is 05-26) and are noted in tree_analyzer.rs"

patterns-established:
  - "Event-raising scope state: mutate under a short borrow, snapshot OwnerEvent, raise after release — reusable for KeyTip visuals (05-23) and MenuFlyout scopes (05-26)"
  - "Platform KEY_MODIFIER_* conversion from host VirtualKeyModifiers bits at the access-key boundary"
  - "Static thread-level manager state with extern \"C\" fn(ctx) handler lists (AccessKeyManager.IsDisplayModeEnabledChanged)"

requirements-completed: [TREE-06]

coverage:
  - id: D1
    description: "Alt press-and-release enters display mode for the root: AccessKeyDisplayRequested raised on every element with an AccessKey, IsDisplayModeEnabledChanged fired once; a typed key matching an access key raises AccessKeyInvoked on that element, exits display mode on ExitDisplayModeOnAccessKeyInvoked, raises no CharacterReceived, and dismisses each shown element once"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/access_keys.rs#tracer_alt_shows_access_keys_and_typing_b_invokes_the_second_control"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test access_keys --test keyboard --test keyboard_accelerators --test text_input"
        status: pass
    human_judgment: false
  - id: D2
    description: "Scopes (IsAccessKeyScope / AccessKeyScopeOwner), multi-character narrowing and no-match pop, case-insensitive matching, hot-key Alt+key, Escape scope pop and exit, pointer/deactivation/Alt exits, ExitDisplayModeOnAccessKeyInvoked=false, collapsed/disabled/detached exclusion, live add/remove scope updates, invalid AccessKey rejection, focus-change scope update, re-entrant handlers"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/access_keys.rs (17 behaviour tests: scope_owner_enters_scope_and_shows_children, scope_owner_outside_panel_belongs_to_panel_scope, escape_inside_scope_returns_to_root_and_at_root_exits, multi_char_keys_narrow_and_invoke, matching_is_case_insensitive_and_shift_matches, hotkey_alt_held_with_character_invokes_without_display_mode, pointer_exit_press_dismisses_display_mode, window_deactivated_exits_display_mode, alt_again_exits_display_mode, exit_display_mode_on_access_key_invoked_false_keeps_mode_on, collapsed_disabled_and_detached_elements_are_not_shown_or_invoked, scope_updates_when_element_added_or_removed_in_display_mode, invalid_key_string_is_rejected, focus_change_during_display_mode_updates_scope, invoked_handler_removing_element_is_safe, invoked_handler_exiting_display_mode_is_safe, typing_without_display_mode_reaches_character_received)"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --lib access_keys (12 tests: AccessKey uppercase/partial match/surrogates, parser validity, ModeContainer Alt state machine)"
        status: pass
    human_judgment: false
  - id: D3
    description: "AccessKeyManager::enter_display_mode(xaml_root) / exit_display_mode() / is_display_mode_enabled() / are_key_tips_enabled() / set_are_key_tips_enabled(); thread-wide any-root display-mode reporting and changed-event rules; two content roots independent; handled AccessKeyInvoked stops default processing; unhandled invoke focuses a focusable element without consulting a peer"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/access_keys.rs (6 tests: enter_display_mode_api_enters_and_second_call_is_noop, exit_display_mode_api_dismisses_once_and_noop_when_off, two_content_roots_are_independent_and_display_mode_reports_any, are_key_tips_enabled_defaults_true_and_stores_false, handled_invoked_stops_further_default_processing, unhandled_invoked_focuses_focusable_element_without_peer)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Default-invoke deviation recorded with AccessKeysOwner.h citations; port-status --check accepts the new modules and the AccessKeyManager implementation (5/5 members); stub-gate and core-purity clean"
    requirement: TREE-06
    verification:
      - kind: other
        ref: "tracking/deviations/05-22-access-key-default-invoke.md; cargo xtask port-status --check (exit 0, access_key_manager.rs 5/5); cargo xtask stub-gate; cargo xtask core-purity; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 32min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 22: Access Keys Summary

**WinUI access keys in `uno-element`: Alt-toggled display mode, scoped key matching and narrowing, the three `UIElement` access-key events, the `AccessKeyManager` static API with thread-wide any-root semantics, call sites in keyboard/pointer/focus/tree/property paths, the D-09 default-invoke deviation record and 24 integration tests written from the cited C++ — clean gates.**

## Performance

- **Duration:** 32 min
- **Started:** 2026-12-18T06:35:00Z (approx.)
- **Completed:** 2026-12-18T07:06:56Z
- **Tasks:** 3
- **Files modified:** 21 (13 created, 8 modified)

## Accomplishments
- `crates/uno-element/src/access_keys/`: ten files, one per upstream `AccessKeys` file — `mod.rs` (`AkExport`), `access_key.rs` (`AccessKey`, uppercase + NUL-wildcard partial match + surrogate helpers), `mode_container.rs` (`ModeContainer`, platform `KEY_MODIFIER_*` conversion, Alt lockout state machine), `input_interceptor.rs` (`try_process_input_for_access_key`, `process_pointer_input`, `ShouldMarkHandled`), `owner.rs` (`AccessKeyOwner`, the three event-args types and direct-event raising), `scope.rs` (`Scope` accumulator, direct/partial match, add/remove owner, Escape back-off), `scope_tree.rs` (`ScopeTree` process_character, UpdateScope, Enter/Exit, Add/Remove element, enabled/visibility updates, back-out-to-parent), `scope_builder.rs` (`ConstructScope`), `tree_analyzer.rs` (`FindElementsForAK`, `DoesTreeContainAKElement`, `GetScope`, folded `VisualTreeAdapter`/`AKCommon` helpers), `parser.rs` (validity and parsing).
- `crates/uno-element/src/access_key_manager.rs`: `is_display_mode_enabled`, `enter_display_mode(xaml_root)`, `exit_display_mode`, `are_key_tips_enabled` (default true), `set_are_key_tips_enabled`, `add/remove_is_display_mode_enabled_changed`; `on_root_active_changed` recomputes the thread-wide any-root value and raises the changed event only on a transition.
- Call sites wired at upstream's places: `keyboard.rs` (`try_process_input_for_access_key` at the top of `process_key_down`/`process_key_up`, and per character before `CharacterReceived`; consumed or display-mode characters are suppressed); `pointer_input.rs` (down/up/wheel exit); `input_manager.rs` (Deactivated exits); `focus_manager.rs` (`update_scope` after the focus change completes); `ui_element.rs` (AccessKey, Visibility, IsEnabled, IsAccessKeyScope/AccessKeyScopeOwner hooks; `AccessKeyScopeOwner` validation in `validate_set`); `live_tree.rs` (Enter/Leave scope updates); `content_root.rs` (per-root `ak_export`, `live_root_states`).
- `tracking/deviations/05-22-access-key-default-invoke.md`: records that an unhandled `AccessKeyInvoked` raises only the event and consults no automation peer until Phase 7 (D-09), while the peer-independent focus fallback runs as upstream.
- `crates/uno-element/tests/access_keys.rs`: 24 integration tests plus 12 module unit tests. **No upstream access-key test file exists at the pinned commits** (Uno has only the event-args types and an unimplemented `AccessKeyExport`; WinUI's component tests are not in the open repository), so the suite is written from the cited WinUI C++ and states so.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — Alt enters display mode and typing an access key invokes its element** - `91240bb` (feat)
2. **Task 2: Scopes, multi-character keys, Escape, exit conditions and element validity** - `1d697fb` (feat)
3. **Task 3: AccessKeyManager API and the default-invoke record** - `9a79ed3` (feat)
4. **Test fix: overlong surrogate parser case** - `0940f8c` (test)

**Plan metadata:** (this commit) (docs: complete 05-22 plan)

## TDD

- **Task 2 (tdd="true"):** the 17 behaviour tests were written after Task 1 (which already implemented the root-scope path and the scope tree) and before the Task 2 call-site hooks. `cargo test -p uno-element --test access_keys` exited 101 with **14 passed, 4 failed** on planned assertions: `pointer_exit_press_dismisses_display_mode` (display mode still on after a press), `window_deactivated_exits_display_mode`, `focus_change_during_display_mode_updates_scope` (no scope rebuild), `scope_updates_when_element_added_or_removed_in_display_mode` (new element not requested). Raw output at `.gsd/tdd-evidence/05-22/red-raw.txt` (gitignored), TAP translation at `red.tap`, record at `red.json`; `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-22/red.json --raw` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101, format tap, 18 tests / 4 failed). Semantic assessment: the test binary compiled and all 18 tests ran; each failure was the assertion for the unwired hook, not a compile/load/setup fault.
- **GREEN:** wired `focus_manager.rs` (`update_scope`), `pointer_input.rs` (`process_pointer_input` on down/up/wheel), `input_manager.rs` (`exit_access_key_mode` on Deactivated), `live_tree.rs` (`on_element_entering`/`on_element_leaving`), `ui_element.rs` (property hooks + `AccessKeyScopeOwner` validation); all 18 tests passed.
- **REFACTOR:** clippy fixes only — renamed `AccessKey::from_str` to `from_string` (avoid `FromStr` confusion), `e.parent()?` in `scope_owner_of`, removed an unused test helper; no behaviour change.
- **Task 3 (tdd="true"):** the six Task 3 tests were written first; the API (`enter_display_mode`, `exit_display_mode`, key-tips flag, changed event) was already complete from Task 1, so after fixing a test helper that registered the changed handler twice on a two-root test thread, the tests passed on first execution (**unexpected green — the feature already existed**). No separate RED record exists for Task 3; the tests and deviation record are committed in `9a79ed3`.
- **Commit shape:** one `feat(element)` commit per task (same as plans 05-13/05-15/05-17/05-18/05-21); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/access_keys/mod.rs` - `AkExport` per root and the export entry points; call-site map and borrow-discipline notes
- `crates/uno-element/src/access_keys/access_key.rs` - `AccessKey` value, uppercase mapping, NUL-wildcard partial match, surrogate helpers, 4 unit tests
- `crates/uno-element/src/access_keys/mode_container.rs` - `ModeContainer` Alt state machine, `AkInputMessage`, platform `KEY_MODIFIER_*` conversion, 4 unit tests
- `crates/uno-element/src/access_keys/input_interceptor.rs` - `try_process_input_for_access_key`, `process_pointer_input`, `should_mark_handled`
- `crates/uno-element/src/access_keys/owner.rs` - `AccessKeyOwner`, `AccessKeyDisplayRequestedEventArgs`, `AccessKeyDisplayDismissedEventArgs`, `AccessKeyInvokedEventArgs`, event raising
- `crates/uno-element/src/access_keys/scope.rs` - `Scope`, `InvokeOutcome`, partial-match visibility, Escape back-off
- `crates/uno-element/src/access_keys/scope_tree.rs` - `ScopeTree` and the re-entrancy-safe event snapshot/raise flow
- `crates/uno-element/src/access_keys/scope_builder.rs` - `construct_scope`
- `crates/uno-element/src/access_keys/tree_analyzer.rs` - tree walking, scope-owner map, validity, folded `VisualTreeAdapter`/`AKCommon` helpers
- `crates/uno-element/src/access_keys/parser.rs` - `is_valid_access_key`, `try_parse_access_key`, 4 unit tests
- `crates/uno-element/src/access_key_manager.rs` - `AccessKeyManager` static surface and changed-event handler list
- `crates/uno-element/tests/access_keys.rs` - 24 integration tests
- `crates/uno-element/src/keyboard.rs` - access-key calls before key routing and before CharacterReceived
- `crates/uno-element/src/pointer_input.rs` - pointer down/up/wheel exit
- `crates/uno-element/src/input_manager.rs` - window deactivation exit
- `crates/uno-element/src/focus_manager.rs` - `update_scope` after a focus change
- `crates/uno-element/src/ui_element.rs` - `validate_set` for `AccessKeyScopeOwner`; AccessKey/Visibility/IsEnabled/scope property hooks
- `crates/uno-element/src/live_tree.rs` - Enter/Leave scope updates
- `crates/uno-element/src/content_root.rs` - `ak_export` field, `ak_export()` accessor, `live_root_states()`
- `crates/uno-element/src/lib.rs` - `access_keys` / `access_key_manager` modules and event-args re-exports
- `tracking/deviations/05-22-access-key-default-invoke.md` - D-09 default-invoke deviation

## Decisions Made
- No upstream access-key test file exists at the pinned commits; the suite is written from WinUI's C++ (`AccessKeys/*`, `KeyboardInputProcessor.cpp:146, :674-681`, `PointerInputProcessor.cpp`, `focusmgr.cpp:2138`, `uielement.cpp:799, :1014, :1487, :6230`, `depends.cpp:1304`, `AccessKeyManager_partial.cpp`).
- `AccessKeyDisplayRequested`/`Dismissed` are raised synchronously in this port; upstream queues them (`fRaiseSync=FALSE`). KeyTip visuals (05-23) hook the same `show_event`/`hide_event` points.
- Scope state changes and event raising are split (`OwnerEvent` lists) so no export `RefCell` borrow is held across a handler; `ProcessNormalKey` re-reads state after an invoke (handles a handler that removes its element or exits display mode).
- Validity requires the element to be live and every ancestor `Control` to be enabled (no coercion in this port), plus visible/ancestors-visible and a parseable `AccessKey`.
- `AccessKeyScopeOwner` writes are validated (`FlyoutBase`/`UIElement`/`TextElement`, and a `UIElement` owner must be an `IsAccessKeyScope`); `AccessKey` itself accepts any string and the parser rejects invalid ones during scope build, as upstream.
- Window deactivation exits display mode per the plan's must-have; the pinned upstream `GetAKExport()` call sites have no deactivation call (nearest `ProcessWindowMove`).
- `Task 3`'s API was already present from Task 1; its tests are green without a separate RED record.
- `MenuFlyoutPresenter` scope-owner handling and the `MenuFlyoutSubItem`/`RichTextBlock`/`Paragraph` child arms are not instantiated in this phase (MenuFlyout content is plan 05-26).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Per-root `AkExport` stored on `ContentRootState`**
- **Found during:** Task 1
- **Issue:** The plan's file list omitted `content_root.rs`, but WinUI keeps one `AccessKeyExport` per `CContentRoot` (`ContentRoot.h:101`), and the static `AccessKeyManager` needs to enumerate live roots.
- **Fix:** added `ak_export: RefCell<AkExport>`, `ak_export()` and `live_root_states()` to `content_root.rs`.
- **Files modified:** `crates/uno-element/src/content_root.rs`
- **Verification:** tracer and `two_content_roots_are_independent_and_display_mode_reports_any` pass.
- **Committed in:** `91240bb` (Task 1)

**2. [Rule 2 - Missing Critical] Tree enter/leave access-key hooks live in `live_tree.rs`, not `ui_element.rs`**
- **Found during:** Task 2
- **Issue:** The plan assigned tree enter/leave hooks to `ui_element.rs`, but this port's Enter/Leave walks are in `live_tree.rs` (`uielement.cpp:1487`, `depends.cpp:1304` are the upstream sites).
- **Fix:** `on_element_entering` at the post-children step of `enter`, `on_element_leaving` before the live flag is cleared in `leave`.
- **Files modified:** `crates/uno-element/src/live_tree.rs`
- **Verification:** `scope_updates_when_element_added_or_removed_in_display_mode` passes.
- **Committed in:** `1d697fb` (Task 2)

**3. [Rule 2 - Missing Critical] `AccessKeyScopeOwner` setter validation and scope-property hooks**
- **Found during:** Task 2
- **Issue:** The plan's Task 2 asks for `IsAccessKeyScope`/`AccessKeyScopeOwner` property-change hooks; upstream has no hook for these, and the `AccessKeyScopeOwner` setter validates its value (`UIElement_Partial.cpp:3099-3124`).
- **Fix:** added `UIElement`'s `validate_set` hook (owner type and `IsAccessKeyScope` check -> `PropertyError::InvalidValue`) and an `on_scope_property_changed` hook that rebuilds the scope while display mode is on.
- **Files modified:** `crates/uno-element/src/ui_element.rs`, `crates/uno-element/src/access_keys/mod.rs`
- **Verification:** `scope_owner_outside_panel_belongs_to_panel_scope` and the full `access_keys` suite pass.
- **Committed in:** `1d697fb` (Task 2)

**4. [Rule 2 - Missing Critical] Window deactivation exit implemented although upstream has no call site**
- **Found during:** Task 2
- **Issue:** The plan's must-have lists window deactivation as an exit condition; the pinned upstream `GetAKExport()` call sites do not include deactivation (nearest: `InputServices.cpp:3050` ProcessWindowMove, `UWPWindowImpl.cpp:708` size change).
- **Fix:** `input_manager.rs` `InputKind::Deactivated` arm calls `access_keys::exit_access_key_mode(root)`.
- **Files modified:** `crates/uno-element/src/input_manager.rs`
- **Verification:** `window_deactivated_exits_display_mode` passes.
- **Committed in:** `1d697fb` (Task 2)

**5. [Rule 1 - Bug] Parser unit test overlong surrogate case used 6 units instead of 7**
- **Found during:** final `cargo test -p uno-element` run
- **Issue:** the "rejects overlong" assertion used three emoji (6 UTF-16 units, which is valid) instead of 7 units.
- **Fix:** changed the case to three emoji plus `A` (7 units).
- **Files modified:** `crates/uno-element/src/access_keys/parser.rs`
- **Verification:** `cargo test -p uno-element --lib access_keys` 12 passed.
- **Committed in:** `0940f8c` (test fix)

**6. [Rule 1 - Bug] Test-only ordering/registration issues**
- **Found during:** Task 2/Task 3 test runs
- **Issue:** event assertions sorted by raw element address depended on address order; `new_root()` registered the changed-event handler twice on the two-root test thread, doubling the counter.
- **Fix:** expected requests built with `sorted_pairs`; the changed handler is registered once per test thread.
- **Files modified:** `crates/uno-element/tests/access_keys.rs`
- **Verification:** 8 consecutive `cargo test -p uno-element --test access_keys` runs pass (24/24).
- **Committed in:** `1d697fb`, `9a79ed3`

---

**Total deviations:** 6 auto-fixed (4 missing critical, 2 bugs)
**Impact on plan:** No scope creep; the added state/hook files are the port's equivalents of upstream call sites, and the plan-mandated deactivation exit is documented against upstream.

## Prohibitions Check

- **No access-key invocation on a collapsed, disabled or detached element (T-05-48):** `tree_analyzer::is_valid_ak_element` requires an access key, visibility, all ancestors visible, every ancestor `Control` enabled, and liveness; `collapsed_disabled_and_detached_elements_are_not_shown_or_invoked` and `scope_updates_when_element_added_or_removed_in_display_mode` cover it.
- **No characters consumed by display mode reaching `CharacterReceived` or a text-input client (T-05-48):** `keyboard::process_character` skips `CharacterReceived` when the access-key layer consumes the character or display mode is active; the tracer, `multi_char_keys_narrow_and_invoke`, `hotkey_alt_held_with_character_invokes_without_display_mode` and `collapsed_disabled_and_detached_elements_are_not_shown_or_invoked` assert no `CharacterReceived`, and `typing_without_display_mode_reaches_character_received` plus the `text_input` suite assert normal delivery is untouched.
- **No `RefCell` borrow of the scope tree held across an access-key event handler (ADR 0003, T-05-48):** state updates happen in short borrows and events are raised from `OwnerEvent` snapshots after release; `invoked_handler_removing_element_is_safe` and `invoked_handler_exiting_display_mode_is_safe` exercise re-entrant mutation.
- **No stubs:** `cargo xtask stub-gate` exit 0; the one deliberate ceiling (automation-peer default invoke) is recorded in `tracking/deviations/05-22-access-key-default-invoke.md`.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; T-05-48 mitigated by validity/scope checks, consumed-input suppression and snapshot-before-raise; T-05-49 mitigated by parser validation, bounded tree/scope walks (MAX_DEPTH 200, back-out tries 100, scope-owner map built from the live tree) and weak owner references |

## Known Stubs
None - no stub patterns in the created/modified files. Documented ceiling: the automation-peer default invoke (`KeyboardAutomationInvoker::InvokeAutomationAction`) is not ported until the Phase 7 automation peer tree (D-09); `KeyTipManager` visuals are plan 05-23 (`AreKeyTipsEnabled` is stored and readable); `MenuFlyoutPresenter` scope-owner handling and the `MenuFlyoutSubItem`/`RichTextBlock`/`Paragraph` child arms await the element types of plan 05-26 / later phases (noted in `tree_analyzer.rs`).

## Issues Encountered
- `cargo xtask port-status --check` runs the workspace tests and needs `UNO_SKIA_LIB` pointing at the cached `libSkiaSharp.dll` in a fresh worktree (as in earlier plans); with it set the check exits 0 with 0 violations.
- The hot-key path is reached by a key down with the `IsMenuKeyDown` physical-status bit (`ModeContainer.cpp:37-43`); a Character event's code collides with the numpad virtual-key range in upstream's `IsNumpadInput`, so the hot-key test sends `VK_B` key down with the menu flag.
- Task 3's API was already complete from Task 1 (unexpected green, documented above).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 05-23 (KeyTip visuals) can hook `owner::raise_access_key_shown` / `raise_access_key_hidden` (the KeyTipManager calls omitted at `uielement.cpp:15030/15051`) and read `AccessKeyManager::are_key_tips_enabled()`.
- Plan 05-26 (MenuFlyout) can add the `MenuFlyoutPresenter` scope-owner arm and `MenuFlyoutSubItem.Items` children in `tree_analyzer.rs`.
- Phase 7 (automation peer tree) closes `tracking/deviations/05-22-access-key-default-invoke.md` by porting `KeyboardAutomationInvoker::InvokeAutomationAction` behind `AccessKeyOwner::invoke`.
- Open for verify-work: the test suite is written from the C++ because no upstream access-key tests exist at the pinned commits; synchronous vs queued DisplayRequested/Dismissed; window-deactivation exit (plan must-have, no upstream call site); the `IsEnabled` ancestor walk stands in for WinUI's coerced value.

## Verification Results
- `cargo test -p uno-element --test access_keys` - 24 passed
- `cargo test -p uno-element --lib access_keys` - 12 passed
- `cargo test -p uno-element --test keyboard` - 15 passed; `--test keyboard_accelerators` - 34 passed; `--test text_input` - 14 passed; `--test pointer` - 20 passed; `--test focus` - 41 passed
- `cargo test -p uno-element` (all targets) - all suites passed (77 lib + 24 access_keys integration + every other suite, 0 failed)
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` (with `UNO_SKIA_LIB`) - exit 0, 0 violations; `access_key_manager.rs | 5/5 | - | -`
- `cargo clippy --workspace --all-targets -- -D warnings` - clean
- `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-22/red.json --raw` - `RED_EVIDENCE_OK`

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/access_keys/` (10 files), `crates/uno-element/src/access_key_manager.rs`, `crates/uno-element/tests/access_keys.rs`, `tracking/deviations/05-22-access-key-default-invoke.md`, `05-22-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `91240bb`, `1d697fb`, `9a79ed3`, `0940f8c`.
- Gates: access_keys (24 passed), lib access_keys (12 passed), keyboard (15), keyboard_accelerators (34), text_input (14), pointer (20), focus (41), stub-gate, core-purity, port-status --check (exit 0, 0 violations), clippy workspace (clean).

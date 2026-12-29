---
phase: 05-input-focus-gestures-and-popups
plan: 13
subsystem: input
tags: [keyboard, key-routing, character-received, key-state, tree-06, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-02 routed events + payload slot, 05-04 hit testing/window_input, 05-06 input_manager/pointer_input, 05-12 FocusManager + RootInputState::keyboard_target"
provides:
  - "event_manager::raise_tunneling_event (root-to-target route, same snapshot and Handled rules as bubbling)"
  - "keyboard.rs: KeyRoutedEventArgs, CorePhysicalKeyStatus, CharacterReceivedRoutedEventArgs, process_key_down/process_key_up/process_character in WinUI KeyboardInputProcessor order"
  - "key_state.rs: per-root KeyboardStateTracker (down/locked bits, Caps Lock toggle, aggregate/side modifier keys, sync_modifier_bits, modifiers, reset)"
  - "input_manager: KeyDown/KeyUp/Character dispatch; key state updated for every event and reset on Deactivated; ContentRoot::get_key_state/keyboard_modifiers"
  - "tests/keyboard.rs (15 tests) and Given_KeyboardStateTracker.cs.json (13/13 ported)"
affects: [05-15 tab navigation, 05-17 XY focus, 05-18 accelerators/access keys, 05-19 popups, 05-14 IME text input]

actuals:
  tokens: 14321
  tasks: 3
  commits: 3
  plan_head_before: c3b79b2b858e07301d17a22d6bb27f9556f899f5
  plan_head_after: 506dcff7f4f66baf13860205b756c39b81aa4cac

tech-stack:
  added: []
  patterns:
    - "One shared RoutedEventArgs across PreviewKeyDown and KeyDown (and PreviewKeyUp/KeyUp), mirroring WinUI's reused CKeyEventArgs: a handled preview leaves Handled set so ordinary handlers on the bubble pass are skipped and handledEventsToo handlers still run"
    - "Keyboard target resolved from FocusManager::get_focused_element with is_live liveness check, else root visual; re-resolved after the preview raise so a focus move in a preview handler routes KeyDown from the new element (KeyboardInputProcessor.cpp:518-527)"
    - "Per-root KeyboardStateTracker in RootInputState (not process-wide static): key down/up + Caps Lock locked toggle, aggregate modifier keys (Shift/Control/Menu) and side-key release clearing, modifier bits synced from every input event before dispatch"
    - "Ported upstream key-state tests live as unit tests beside key_state.rs; behaviour tests drive window_input with code-built trees"

key-files:
  created:
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/key_state.rs
    - crates/uno-element/tests/keyboard.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Uno_UI_Core/Given_KeyboardStateTracker.cs.json
  modified:
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/lib.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json

key-decisions:
  - "A handled PreviewKeyDown leaves Handled set on the shared args, so ordinary KeyDown handlers on the bubble pass are skipped and handledEventsToo handlers still run (KeyboardInputProcessor.cpp:507-540, eventmgr.cpp:1309-1395); flagged as the plan's edge-probe assumption for verify-work"
  - "The keyboard target is the focused element only while live (is_live), else the root visual; it is re-resolved after the preview raise so a preview handler that moves focus routes KeyDown from the new focused element"
  - "KeyRoutedEventArgs.DeviceId is empty: WinUI passes no device id to key events (ProcessKeyEvent passes nullptr) and the platform-neutral InputEvent carries none"
  - "KeyboardStateTracker is per content root; Caps Lock locked toggles on key down, and modifier bits are repaired from every InputEvent before dispatch (InputManager.Keyboard.cs SyncModifierStates)"
  - "Given_KeyboardStateTracker.cs.json was generated from the pinned Uno blob (capture schema) because repo-wide `port-status --capture` fails on a pre-existing uncited WinUI path in uno-binding"
  - "FocusTests VerifyAsyncTaskCompletesSynchronouslyOnSameThread re-dispositioned to 05-17: its body navigates via FocusManager.FindNextElement and needs synchronous TryFocusAsync completion, not keyboard routing"
  - "Given_DependencyProperty When_IsTabStop re-dispositioned from the completed 05-12 token to phase7: it asserts per-class GetMetadata(TypeName) defaults, which 05-12 applies in focusability checks rather than the metadata table"

patterns-established:
  - "Key events: PreviewKeyDown/Up tunnelling raise then KeyDown/Up bubbling raise sharing one RoutedEventArgs payload"
  - "Key state: sync modifier bits from every event first, then apply the event's own key down/up; reset on Deactivated"

requirements-completed: [TREE-06]

coverage:
  - id: D1
    description: "Key events route to the focused element (or root visual) with PreviewKeyDown tunnelling then KeyDown bubbling, PreviewKeyUp/KeyUp likewise, and Handled propagation as WinUI KeyboardInputProcessor.cpp specifies"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/keyboard.rs (tracer_key_down_reaches_focused_element_and_bubbles_to_root, key_down_with_nothing_focused_routes_to_the_root_visual, key_up_tunnels_preview_then_bubbles, preview_key_down_handled_at_root_suppresses_key_down, key_down_handled_at_target_skips_ancestor_handlers, repeat_press_reports_was_key_down_and_repeat_count, alt_held_sets_menu_key_down_and_extended_flag_carried)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test keyboard && --test routed && --test focus"
        status: pass
    human_judgment: false
  - id: D2
    description: "CharacterReceived raised once per UTF-16 code unit of Character text in order, bubbling from the target; empty text raises nothing"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/keyboard.rs (character_event_raises_character_received_on_focused_element_bubbling, supplementary_plane_character_raises_two_character_received_surrogates, character_event_with_empty_text_raises_nothing, character_received_handled_reports_handled)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test keyboard (15 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Key state tracks Shift/Control/Menu/Windows and any key, Caps Lock locked toggles, modifiers() reports held bits, and Deactivated clears state; removed focused element falls back to root"
    requirement: TREE-06
    verification:
      - kind: unit
        ref: "crates/uno-element/src/key_state.rs (13 ported Given_KeyboardStateTracker tests) and crates/uno-element/tests/keyboard.rs (key_state_tracks_shift_and_a_down_until_released, caps_lock_toggles_locked_state, deactivation_clears_key_state, removed_focused_element_falls_back_to_root)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --lib key_state && cargo test -p uno-element --test keyboard"
        status: pass
    human_judgment: false
  - id: D4
    description: "Key-state inventory created with all 13 cases ported and no tracker row left carrying awaiting:05-13; port-status --check exits 0"
    requirement: TREE-06
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; key_state.rs 13/13 ported, 13/13 passing); cargo xtask stub-gate; cargo xtask core-purity; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 16min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 13: Keyboard Routing, CharacterReceived and Key State Summary

**WinUI keyboard routing in `uno-element`: tunnelling PreviewKeyDown/PreviewKeyUp, bubbling KeyDown/KeyUp with Handled propagation, one CharacterReceived per UTF-16 code unit, and a per-root KeyboardStateTracker — 15 keyboard tests plus 13 ported key-state cases.**

## Performance

- **Duration:** 16 min
- **Started:** 2026-12-18T04:21:00Z (approx.)
- **Completed:** 2026-12-18T04:37:14Z
- **Tasks:** 3
- **Files modified:** 10 (4 created, 6 modified)

## Accomplishments
- `event_manager::raise_tunneling_event`: collects the ancestor chain root→target inclusive and runs each element's handler snapshot in that order with the bubbling raise's `Handled` rules (ordinary handlers skipped once handled, `handledEventsToo` still run).
- `keyboard.rs`: `CorePhysicalKeyStatus`, `KeyRoutedEventArgs` (Key, OriginalKey, KeyStatus, DeviceId, modifiers, Ctrl/Shift), `CharacterReceivedRoutedEventArgs`; `process_key_down`/`process_key_up` resolve the target from `FocusManager` with an `is_live` check (root-visual fallback), raise Preview tunnelling, re-resolve on a preview focus move, raise main bubbling, then the empty default-processing step list in `KeyboardInputProcessor.cpp` order with a comment per later plan (Tab 05-15, arrows 05-17, accelerators 05-18, Escape 05-19). `process_character` iterates `text.encode_utf16()` and raises one `CharacterReceived` per code unit from the same target; empty text raises nothing.
- `key_state.rs`: per-root `KeyboardStateTracker` — down/locked `KeyState`, Caps Lock locked toggle, aggregate Shift/Control/Menu state with side-key release clearing, `sync_modifier_state`/`sync_modifier_bits`, `modifiers()`, `reset()`; the 13 `Given_KeyboardStateTracker` cases ported as unit tests under their mapped names.
- `input_manager.rs`: dispatches `KeyDown`/`KeyUp`/`Character` and returns the handled result; `update_key_state` syncs modifier bits from every event before dispatch, applies key down/up, and resets on `Deactivated`.
- `content_root.rs`: `ContentRoot::get_key_state` and `keyboard_modifiers` accessors for handlers, hosts and tests.
- `tests/keyboard.rs`: 15 tests covering the tracer route sequence, root fallback, KeyUp, Handled propagation (preview and target), repeat/Alt/extended status, CharacterReceived bubbling, surrogate pairs, empty text, handled reporting, key-state tracking, Caps Lock, deactivation and removed-element fallback.
- Tracking: `Given_KeyboardStateTracker.cs.json` (13/13 ported); `VerifyAsyncTaskCompletesSynchronouslyOnSameThread` re-dispositioned to 05-17; no `awaiting:05-13` tokens remain.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — a KeyDown through window_input reaches the focused element and bubbles to the root** - `77fe1d9` (feat)
2. **Task 2: KeyUp, Handled semantics, CharacterReceived, key state and target fallback** - `3ff7402` (feat)
3. **Task 3: Inventory the key-state tests and settle the rows waiting on keyboard focus** - `506dcff` (test)

**Plan metadata:** (this commit) (docs: complete 05-13 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end after the Task 1 commit and passed — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Task 2)

- **RED:** the Task 2 behaviour tests were written first (9 new keyboard tests, plus the 13 ported key-state unit tests) against minimal API skeletons (a no-op `KeyboardStateTracker` returning `KeyState::NONE`, a no-op `process_character`). `cargo test -p uno-element --test keyboard` exited 101 with **6 failed, 9 passed** on assertions (e.g. `character_event_raises_character_received_on_focused_element_bubbling`: char log was empty; `key_state_tracks_shift_and_a_down_until_released`: `is_down()` false), and `cargo test -p uno-element --lib key_state` exited 101 with **10 failed, 3 passed**. Evidence recorded at `.gsd/tdd-evidence/05-13/red.json` (gitignored) with the raw cargo output and TAP translation; `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101). Semantic assessment: every failing test compiled and failed on its planned assertion; none failed to compile or load.
- **GREEN:** implemented the tracker, `process_character`, `ContentRoot` accessors and the `update_key_state` wiring; all 15 keyboard tests and 13 key-state tests pass. One test expectation was corrected during GREEN: `CharacterReceived` bubbles from the focused element to the root (two log entries for one code unit), matching the plan's "bubbling" wording.
- **REFACTOR:** clippy flagged `manual_dangling_ptr` on literal handler-context labels; replaced with a `label()` helper as other test files do. No behaviour change.
- **Commit shape:** one `feat(element)` commit per plan (same as plans 05-04/05-05/05-11/05-12); `workflow.tdd_mode` is not enabled in the project config, so the RED run is recorded as evidence and in this section rather than a separate `test(...)` commit.

## Files Created/Modified
- `crates/uno-element/src/keyboard.rs` - key args structs, `process_key_down`/`process_key_up`/`process_character`
- `crates/uno-element/src/key_state.rs` - `KeyState`, `KeyboardStateTracker`, `VirtualKey` constants, 13 ported unit tests
- `crates/uno-element/src/event_manager.rs` - `raise_tunneling_event`
- `crates/uno-element/src/input_manager.rs` - key/character dispatch and key-state updates
- `crates/uno-element/src/content_root.rs` - `get_key_state`, `keyboard_modifiers`
- `crates/uno-element/src/lib.rs` - keyboard/key_state modules and re-exports, `raise_tunneling_event`
- `crates/uno-element/tests/keyboard.rs` - 15 keyboard tests
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Uno_UI_Core/Given_KeyboardStateTracker.cs.json` - 13/13 ported inventory
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/Focus/FocusTests.cs.json` - `VerifyAsyncTaskCompletesSynchronouslyOnSameThread` → 05-17
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json` - `When_IsTabStop` → phase7

## Decisions Made
- A handled `PreviewKeyDown` leaves `Handled` set on the shared args, so ordinary `KeyDown` handlers on the bubble pass are skipped and `handledEventsToo` handlers still run (WinUI's reused `CKeyEventArgs`, `KeyboardInputProcessor.cpp:507-540`, `eventmgr.cpp:1309-1395`); flagged as the plan's edge-probe assumption for verify-work.
- The keyboard target is the focused element only while live, else the root visual, and is re-resolved after the preview raise so a preview handler that moves focus routes `KeyDown` from the new focused element.
- `DeviceId` is an empty string: WinUI passes no device id to key events and the platform-neutral `InputEvent` carries none.
- The key-state tracker is per content root; Caps Lock `locked` toggles on key down; modifier bits are repaired from every input event before dispatch.
- The key-state inventory was generated from the pinned Uno blob in the capture schema because repo-wide `port-status --capture` fails on a pre-existing uncited WinUI path in `uno-binding`.
- `VerifyAsyncTaskCompletesSynchronouslyOnSameThread` re-dispositioned to 05-17: its body navigates with `FocusManager.FindNextElement` (XY focus) and needs synchronous `TryFocusAsync` completion.
- `When_IsTabStop` re-dispositioned from the completed 05-12 token to phase7: it asserts per-class `GetMetadata(TypeName)` defaults, which 05-12 applies in the focusability check rather than the metadata table.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `ContentRoot` key-state accessors added**
- **Found during:** Task 2
- **Issue:** `RootInputState` is `pub(crate)`, so the integration tests could not read the root's tracked key state to assert the plan's key-state behaviours.
- **Fix:** added `ContentRoot::get_key_state(virtual_key)` and `ContentRoot::keyboard_modifiers()` (the `CoreWindow.GetKeyState` counterpart).
- **Files modified:** `crates/uno-element/src/content_root.rs`
- **Verification:** `key_state_tracks_shift_and_a_down_until_released`, `caps_lock_toggles_locked_state`, `deactivation_clears_key_state` pass.
- **Committed in:** `3ff7402` (Task 2)

**2. [Rule 3 - Blocking] Pre-existing `awaiting:05-12` row failed `port-status --check`**
- **Found during:** Task 3
- **Issue:** `Given_DependencyProperty.cs.json` `When_IsTabStop` still carried `awaiting:05-12`, and `05-12-SUMMARY.md` now exists, so the required `port-status --check` verify exited 1.
- **Fix:** re-dispositioned to `awaiting:phase7` with a reason grounded in the upstream body (per-class `DependencyProperty.GetMetadata(TypeName)` defaults; 05-12 applies the Control/UserControl defaults in focusability checks).
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json`
- **Verification:** `cargo xtask port-status --check` exits 0 with 0 violations.
- **Committed in:** `506dcff` (Task 3)

**3. [Rule 3 - Blocking] `port-status --capture` cannot run repo-wide**
- **Found during:** Task 3
- **Issue:** `cargo xtask port-status --capture` fails on the pre-existing uncited WinUI path in `crates/uno-binding/src/property_path_listener.rs` (recorded in 05-03/05-10/05-12).
- **Fix:** generated `Given_KeyboardStateTracker.cs.json` from the pinned Uno blob (`git show 2644c82a6f:...`, blob `704a2eade7517dce3e2587541b8ddb2e860e0bb2`) in the capture schema with sorted keys and test names, dispositions hand-set.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Uno_UI_Core/Given_KeyboardStateTracker.cs.json`
- **Verification:** `cargo xtask port-status --check` reports `key_state.rs | - | 13/13 | 13/13`.
- **Committed in:** `506dcff` (Task 3)

---

**Total deviations:** 3 auto-fixed (3 blocking)
**Impact on plan:** No scope creep; the accessors expose existing per-root state, and the two tracker edits are required for the plan's verify gate to pass.

## Prohibitions Check (T-05-30, T-05-31)

- **No keystroke or text logging/storage:** `keyboard.rs` and `key_state.rs` contain no logging, tracing or text buffer; the tracker keeps only down/locked bits per key, and `KeyRoutedEventArgs` holds only the current event's key/status/modifiers. `CharacterReceivedRoutedEventArgs` is per-code-unit and not retained.
- **No routing to a non-live element:** the target is resolved through `is_live` with root-visual fallback and re-resolved after the preview raise; covered by `removed_focused_element_falls_back_to_root`.
- **No borrow across handlers:** the `input_state` borrow in `update_key_state` ends before dispatch; `raise_tunneling_event`/`raise_routed_event` snapshot handlers with no borrow held.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; keyboard input path implements the planned T-05-30/T-05-31 mitigations |

## Known Stubs
None - no stub patterns in the created/modified files.

## Issues Encountered
- `cargo xtask port-status --capture` fails repo-wide (pre-existing, see Deviation 3); `port-status --check` and Skia-backed tests need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree.
- `VerifyAsyncTaskCompletesSynchronouslyOnSameThread` (the only FocusTests row tagged `awaiting:05-13`) needed `FindNextElement`/XY focus and synchronous `TryFocusAsync`, not keyboard routing, so it was re-dispositioned rather than ported.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plans 05-15 (Tab), 05-17 (arrows/XY), 05-18 (accelerators/access keys) and 05-19 (Escape popups) fill the commented default-processing steps in `process_key_down`.
- Plan 05-14 (IME/text input) can dispatch composition kinds in `input_manager.rs` and read `ContentRoot::get_key_state` / `keyboard_modifiers` for text input state.
- Open for verify-work: the PreviewKeyDown Handled → KeyDown suppression semantics (edge-probe assumption), and the `When_IsTabStop` disposition move from 05-12 to phase7.

## Verification Results
- `cargo test -p uno-element --test keyboard` - 15 passed
- `cargo test -p uno-element --lib key_state` - 13 passed
- `cargo test -p uno-element --test input_rows` - 5 passed
- `cargo test -p uno-element --test focus` - 41 passed
- `cargo test -p uno-element --test routed` - 13 passed
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` - exit 0, 0 violations (`key_state.rs 13/13 ported, 13/13 passing`)
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/keyboard.rs`, `key_state.rs`, `tests/keyboard.rs`, `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Uno_UI_Core/Given_KeyboardStateTracker.cs.json`, `05-13-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `77fe1d9`, `3ff7402`, `506dcff`.
- Gates: keyboard (15 passed), key_state (13 passed), input_rows (5 passed), focus (41 passed), routed (13 passed), stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean).

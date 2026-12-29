---
phase: 05-input-focus-gestures-and-popups
plan: 18
subsystem: input
tags: [keyboard, keyboard-accelerator, scope-owner, process-keyboard-accelerators, tree-06, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-13 keyboard routing (process_key_down step list, KeyRoutedEventArgs, modifier bits), 05-02 API-model KeyboardAccelerator types, 05-12 FocusManager, 05-15 Tab navigation, 05-17 XY focus"
provides:
  - "keyboard_accelerator: KeyboardAccelerator DependencyObject (Key, Modifiers, IsEnabled, ScopeOwner, Invoked), KeyboardAcceleratorCollection, KeyboardAcceleratorInvokedEventArgs, ProcessKeyboardAcceleratorEventArgs; registered in the activation table"
  - "UIElement::keyboard_accelerators (collection created on first access and stored in the read-only property) and UIElement::try_invoke_keyboard_accelerator"
  - "keyboard_accelerator_utility: matches, IsKeyValidForAccelerators, MapVirtualKeyModifiersToIntegersModifiers, per-element ProcessKeyboardAccelerators (local, owned, event), global search, TryInvoke subtree DFS with IsAcceleratorLocallyScoped"
  - "event_manager::raise_routed_event_with_class_handler (class-handler step before instance handlers on the KeyDown bubble)"
  - "keyboard.rs: accelerator step per KeyDown route element (uielement.cpp:11947, Control_Partial.cpp:493) and the post-KeyDown global pass (KeyboardInputProcessor.cpp:181-185)"
  - "tests/keyboard_accelerators.rs (34 tests: tracer, 17 behaviour tests, 16 ported Uno cases) and KeyboardAcceleratorTests.cs.json (16/54 ported, 38 awaiting)"
affects: [05-19 popups (Escape light dismiss after accelerators), 05-20 FlyoutBase.TryInvokeKeyboardAccelerator, 05-26 MenuFlyout, 05-22 access keys, phase8 Button/TextBox/MenuFlyoutItem/CommandBar accelerator rows]

actuals:
  tokens: 27461
  tasks: 3
  commits: 3
  plan_head_before: cc1d048269060dc976bbc80adfe48246c285ef00
  plan_head_after: 9e96085a0310dd414d9cd278b278b185a77f0253

tech-stack:
  added: []
  patterns:
    - "Non-element direct events reuse RoutedEventHandlerFn with typed args in the RoutedEventArgs payload slot (KeyboardAccelerator.Invoked, UIElement.ProcessKeyboardAccelerators), like VisualStateGroup and ImageBrush"
    - "KeyboardAcceleratorCollection is a DependencyObject whose class_data holds the items; UIElement::keyboard_accelerators creates it lazily and stores it through set_value_internal because the property is read-only in the model"
    - "The KeyDown bubble runs a per-element class handler (raise_routed_event_with_class_handler) before instance handlers, skipped once the key is handled — WinUI's CUIElement::OnKeyDown / Control::OnKeyDown accelerator pass"
    - "Accelerator searches snapshot the live-tree collections and each collection's items before raising any event (T-05-41); first match in a collection stops that collection even when unhandled (ProcessAllLiveAccelerators)"
    - "TDD RED evidence recorded as a TAP translation under .gsd/tdd-evidence/05-18/ (gitignored), validated with gsd_run check tdd-red-evidence"

key-files:
  created:
    - crates/uno-element/src/keyboard_accelerator.rs
    - crates/uno-element/src/keyboard_accelerator_utility.rs
    - crates/uno-element/tests/keyboard_accelerators.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json
  modified:
    - crates/uno-element/src/keyboard.rs
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs

key-decisions:
  - "KeyboardAccelerator.IsEnabled defaults to true through the class default_value hook (CKeyboardAccelerator.h:69); the model's default is Zero"
  - "The per-element accelerator pass runs as a class-handler step inside the KeyDown bubble (event_manager::raise_routed_event_with_class_handler) and is skipped once the key is handled, matching WinUI's observed ordering where a handled key stops ProcessKeyboardAccelerators on higher elements"
  - "ProcessAllLiveAccelerators is ported literally: an unhandled Invoked still stops the collection's search and continues to owned accelerators, ProcessKeyboardAccelerators and (after the bubble) the global pass — so a global accelerator on a focused non-Button element whose handler does not set Handled fires once in the bubble and once in the global pass; Button's automation action hides this upstream because it returns handled"
  - "KeyboardAccelerator_Partial.cpp RaiseKeyboardAcceleratorInvoked's KeyboardAutomationInvoker fallback contributes nothing in this phase (no automation peer); Button.Click behaviour awaits 08-01"
  - "All live accelerator collections are discovered by a pre-order walk of the root's live tree rather than a ContentRoot weak-collection registry: order matches WinUI's Enter registration order and collections created after Enter are still found"
  - "Modifiers are matched exactly against the key event's VirtualKeyModifiers bits (prohibited subset match); Key None never matches"
  - "MapVirtualKeyModifiersToIntegersModifiers keeps WinUI's assignment (not OR) in the Menu arm literally"
  - "The 38 unported Uno cases are dispositioned to phase8 (Button/TextBox/MenuFlyoutItem/MenuBar/CommandBar/AppBarButton/tooltips/PlacementMode/Pivot), awaiting:05-26 (Button/ListView flyouts), awaiting:05-19 (ContentDialog/popup), or ported (16)"

patterns-established:
  - "One Rust file per upstream file: keyboard_accelerator.rs (CKeyboardAccelerator.cpp + KeyboardAccelerator_Partial.cpp + Uno KeyboardAccelerator*.cs) and keyboard_accelerator_utility.rs (KeyboardAcceleratorUtility.cpp)"
  - "Ported Uno runtime tests live at the end of the test file under the tracker's snake_case-mapped names, replacing templated Buttons with code-built ContentControls (D-17)"
  - "Test handler context pointers use a label(n) helper; handlers mark Handled with a non-null context so one handler serves record-only and handled modes"

requirements-completed: [TREE-06]

coverage:
  - id: D1
    description: "KeyboardAccelerator DependencyObject (Key, Modifiers, IsEnabled default true, ScopeOwner, Invoked) and KeyboardAcceleratorCollection; UIElement::keyboard_accelerators creates and stores the collection; a Ctrl+S press anywhere in the root invokes a matching accelerator and a handled Invoked reports the key handled"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/keyboard_accelerators.rs#tracer_ctrl_s_pressed_anywhere_in_the_root_invokes_an_elements_keyboard_accelerator"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test keyboard_accelerators && --test keyboard && --test activation"
        status: pass
    human_judgment: false
  - id: D2
    description: "WinUI search order (route elements first, then the live tree for global accelerators), ScopeOwner scoping, IsEnabled/visible/disabled-owner/removed-owner rejection, exact modifier equality, ProcessKeyboardAccelerators raised per route element, TryInvokeKeyboardAccelerator subtree DFS skipping locally scoped accelerators, repeat KeyDown, collection mutation safety, Tab unaffected"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/keyboard_accelerators.rs (route_accelerator_wins_over_a_global_accelerator_elsewhere, scope_owner_limits_the_accelerator_to_focus_inside_the_owner, disabled_accelerator_is_skipped_and_a_later_enabled_duplicate_wins, collapsed_owner_and_collapsed_ancestor_accelerators_are_not_invoked, disabled_owner_control_accelerator_is_not_invoked, removed_owner_accelerator_is_not_invoked, modifiers_must_match_exactly, process_keyboard_accelerators_*, try_invoke_keyboard_accelerator_*, repeat_key_down_invokes_again_and_key_up_does_not, invoked_handler_*_is_safe_and_visible_on_the_next_key, tab_with_no_accelerator_still_moves_focus)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test focus_tab (23 passed) && --test focus_xy (29 passed) && --test routed (13 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "16 Uno KeyboardAcceleratorTests cases ported under their mapped names pass; all 54 rows dispositioned (16 ported, 38 awaiting with the missing feature and owning plan/phase named); port-status --check exits 0"
    requirement: TREE-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/keyboard_accelerators.rs (16 validate_*/verify_* ported cases); cargo xtask port-status --check (keyboard_accelerator_utility.rs 16/54 ported, 16/16 passing, exit 0)"
        status: pass
      - kind: other
        ref: "cargo xtask stub-gate; cargo xtask core-purity; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 9min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 18: KeyboardAccelerator Summary

**WinUI's KeyboardAccelerator in `uno-element`: the DependencyObject and collection, exact-modifier matching with scope-owner and enabled/visible rules, the per-element ProcessKeyboardAccelerators pass inside the KeyDown bubble, the post-KeyDown global search, TryInvokeKeyboardAccelerator, and 16 ported Uno cases — 34 tests.**

## Performance

- **Duration:** 9 min
- **Started:** 2026-12-18T05:24:15Z
- **Completed:** 2026-12-18T05:32:52Z
- **Tasks:** 3
- **Files modified:** 9 (4 created, 5 modified)

## Accomplishments
- `crates/uno-element/src/keyboard_accelerator.rs`: `KeyboardAccelerator` (`Key`, `Modifiers`, `IsEnabled` default true via the class default hook, `ScopeOwner`, `Invoked`), `KeyboardAcceleratorCollection` (items in class data, add/remove/clear/len/get/items snapshot), `KeyboardAcceleratorInvokedEventArgs`, `ProcessKeyboardAcceleratorEventArgs`; vtable registered in `activation.rs` at type 618.
- `crates/uno-element/src/keyboard_accelerator_utility.rs`: `matches` (exact modifier equality, `Key::None` never matches), `is_key_valid_for_accelerators`, `map_virtual_key_modifiers_to_integers_modifiers` (literal Menu-assign quirk), `ProcessKeyboardAccelerators` per element (local → owned via `ScopeOwner` → `ProcessKeyboardAccelerators` event), `ProcessGlobalAccelerators`, `IsAcceleratorLocallyScoped`, `try_invoke_keyboard_accelerator` (depth-first subtree, enabled children only), live-tree collection walk in pre-order, candidate snapshots before every raise (T-05-41).
- `crates/uno-element/src/event_manager.rs`: `raise_routed_event_with_class_handler` — runs the class-handler step before each element's instance handlers while the event is unhandled.
- `crates/uno-element/src/keyboard.rs`: `process_key_down` snapshots the live accelerator collections once before the KeyDown bubble, runs the per-element accelerator class step on each route element (valid-key gate `IsKeyValidForAccelerators`, same as WinUI's OnKeyDown), then after Tab/arrow default processing runs the global search if still unhandled and `HandledShouldNotImpedeTextInput` is false (`KeyboardInputProcessor.cpp:181-185`).
- `crates/uno-element/src/ui_element.rs`: `keyboard_accelerators()` (lazy collection stored via `set_value_internal`, parent link set) and `try_invoke_keyboard_accelerator()`.
- `crates/uno-element/tests/keyboard_accelerators.rs` (34 tests): Task 1 tracer, 17 Task 2 behaviour tests, and 16 ported Uno cases under their mapped names (Buttons replaced by code-built ContentControls per D-17).
- Tracking: `KeyboardAcceleratorTests.cs.json` — 54 rows, 16 ported, 38 awaiting (phase8 / 05-26 / 05-19), none undecided and none on 05-18; `port-status --check` exits 0 (`keyboard_accelerator_utility.rs | - | 16/54 | 16/16`).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — Ctrl+S pressed anywhere in the root invokes an element's KeyboardAccelerator** - `23fd3ab` (feat)
2. **Task 2: Search order, ScopeOwner, enabled rules, ProcessKeyboardAccelerators and TryInvokeKeyboardAccelerator** - `f61364d` (feat)
3. **Task 3: Port Uno's KeyboardAccelerator tests** - `9e96085` (test)

**Plan metadata:** (this commit) (docs: complete 05-18 plan)

Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end after the Task 1 commit and passed — `⚡ Tracer verified end-to-end — expanding`.

## TDD (Task 2)

- **RED:** the Task 2 behaviour tests were written first against a no-op `UIElement::try_invoke_keyboard_accelerator` skeleton and the Task 1 global-only utility. `cargo test -p uno-element --test keyboard_accelerators` exited 101 with **6 failed, 12 passed** on assertions: `process_keyboard_accelerators_raised_on_each_element_on_the_route_with_key_and_modifiers` (PKA log empty), `process_keyboard_accelerators_handled_stops_accelerator_processing` (ancestor accelerator still invoked), `scope_owner_limits_the_accelerator_to_focus_inside_the_owner` (focus inside not handled), `try_invoke_keyboard_accelerator_searches_the_subtree_and_sets_handled` and `..._skips_locally_scoped_accelerators` (`args.handled` false), `unhandled_invoked_stops_the_collection_search_and_continues_to_process_keyboard_accelerators` (PKA handler never reached). Raw output at `.gsd/tdd-evidence/05-18/red-raw.txt`, TAP translation at `red.tap`, record at `red.json`; `gsd_run check tdd-red-evidence .gsd/tdd-evidence/05-18/red.json --raw` returned `RED_EVIDENCE_OK` (`target_test_failed`, exit 101, format tap, 18 tests / 6 failed). Semantic assessment: the test binary compiled and all six target tests ran and failed on their planned assertions; none failed to compile, load or set up.
- **GREEN:** implemented `raise_routed_event_with_class_handler`, the per-element `ProcessKeyboardAccelerators` pass in the KeyDown bubble, owned/global policies, `IsAcceleratorLocallyScoped`, `try_invoke_keyboard_accelerator` and the utility delegation; all 18 tests passed.
- **REFACTOR:** clippy `manual_range_contains` in `IsKeyValidForAccelerators` and `manual_dangling_ptr` on test handler labels fixed; no behaviour change.
- **Commit shape:** one `feat(element)` commit for Task 2 (same as plans 05-13/05-15/05-17); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/keyboard_accelerator.rs` - `KeyboardAccelerator`, `KeyboardAcceleratorCollection`, `KeyboardAcceleratorInvokedEventArgs`, `ProcessKeyboardAcceleratorEventArgs`, `raise_keyboard_accelerator_invoked`
- `crates/uno-element/src/keyboard_accelerator_utility.rs` - matching, validity, ordered search, global search, TryInvoke, live-tree collection walk
- `crates/uno-element/src/keyboard.rs` - accelerator class step in `process_key_down` and the post-KeyDown global pass
- `crates/uno-element/src/event_manager.rs` - `raise_routed_event_with_class_handler`
- `crates/uno-element/src/ui_element.rs` - `keyboard_accelerators`, `try_invoke_keyboard_accelerator`
- `crates/uno-element/src/activation.rs` - `KeyboardAccelerator` vtable entry (type 618)
- `crates/uno-element/src/lib.rs` - modules and re-exports
- `crates/uno-element/tests/keyboard_accelerators.rs` - 34 tests
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json` - 54-row inventory (16 ported, 38 awaiting)

## Decisions Made
- `KeyboardAccelerator.IsEnabled` defaults to true through the class `default_value` hook (`CKeyboardAccelerator.h:69`); the model default is `Zero`.
- The per-element accelerator pass is a class-handler step in the KeyDown bubble (`raise_routed_event_with_class_handler`) and is skipped once the key is handled, matching the observed WinUI ordering where a handled key stops `ProcessKeyboardAccelerators` on higher elements.
- `ProcessAllLiveAccelerators` is ported literally: the first matching accelerator in a collection stops that collection's search even when its handler leaves `Handled` false, and processing continues to owned accelerators, the `ProcessKeyboardAccelerators` event, KeyDown handlers and finally the global pass. For a focused non-Button element whose global accelerator handler does not set `Handled`, this means the accelerator fires once in the bubble and once in the global pass; WinUI hides this for `Button` because its automation action returns handled. The ported tests that used an unhandled handler on a focused Button set `Handled` in the ContentControl stand-in (documented in the test), and `verify_parent_of_disabled_control_can_be_invoked` asserts every invocation is the parent's enabled accelerator rather than a single count (upstream only asserts `HasFired`).
- `RaiseKeyboardAcceleratorInvoked`'s `KeyboardAutomationInvoker::InvokeAutomationAction` fallback contributes nothing in this phase (no automation peer); `Button.Click` behaviour awaits 08-01.
- Live accelerator collections are discovered by a pre-order walk of the root's live tree rather than a ContentRoot weak-collection registry: order matches WinUI's Enter registration order and collections created after Enter are still found.
- Modifiers are matched exactly against the key event's `VirtualKeyModifiers` bits; `Key::None` never matches.
- `MapVirtualKeyModifiersToIntegersModifiers` keeps WinUI's Menu-arm assignment (not OR) literally.
- 38 unported Uno cases are dispositioned: phase8 for Button/TextBox/MenuFlyoutItem/MenuBar/CommandBar/AppBarButton/tooltips/PlacementMode/Pivot, `awaiting:05-26` for Button/ListView flyouts, `awaiting:05-19` for ContentDialog/popup.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] KeyboardAccelerators read-only property written via `set_value_internal`**
- **Found during:** Task 1
- **Issue:** `PROP_UIELEMENT_KEYBOARDACCELERATORS` is `PROP_FLAG_READ_ONLY` in the API model, so `set_value` refused to store the lazily created collection and the tracer saw no collection.
- **Fix:** `UIElement::keyboard_accelerators` stores the collection through `set_value_internal` (F-6 internal write), like other framework-owned read-only properties.
- **Files modified:** `crates/uno-element/src/ui_element.rs`
- **Verification:** tracer and all behaviour tests pass.
- **Committed in:** `23fd3ab` (Task 1)

**2. [Rule 3 - Blocking] `port-status --capture` cannot run repo-wide; inventory written in the capture schema**
- **Found during:** Task 3
- **Issue:** pre-existing uncited WinUI path in `crates/uno-binding/src/property_path_listener.rs` makes `--capture` exit 3 (recorded in 05-03 through 05-17).
- **Fix:** generated `KeyboardAcceleratorTests.cs.json` from the pinned Uno blob (`2644c82a6f`, blob `94f0a52a3e38a7c4d888f28575e5abe081e55a1d`) with the tracker's own extraction logic, sorted names and hand-set dispositions.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json`
- **Verification:** `cargo xtask port-status --check` exits 0, `keyboard_accelerator_utility.rs | - | 16/54 | 16/16`.
- **Committed in:** `9e96085` (Task 3)

**3. [Rule 1 - Bug] Tracker-mapped names for two ported tests**
- **Found during:** Task 3
- **Issue:** the tracker's `snake_case` mapping produces `validate_equals_key_can_be_akeyboard_accelerator` and `validate_keyboard_accelerator_event_ordering_on_uielement`; the first draft used a different casing and `--check` failed.
- **Fix:** renamed the two tests to the mapped names.
- **Files modified:** `crates/uno-element/tests/keyboard_accelerators.rs`
- **Verification:** `cargo xtask port-status --check` exits 0.
- **Committed in:** `9e96085` (Task 3)

---

**Total deviations:** 3 auto-fixed (1 missing critical, 1 bug, 1 blocking)
**Impact on plan:** No scope creep; deviation 1 is required by the model's read-only property, deviation 3 fixes port-tracker naming, deviation 2 is the known tracker tooling gap handled as in earlier plans.

## Prohibitions Check

- **No accelerator invoked for a disabled, collapsed, out-of-scope or removed owner (T-05-40):** owner validity (`is_enabled`, `is_visible`, `are_all_ancestors_visible`, live-tree walk) and `ScopeOwner` checks are ported from `KeyboardAcceleratorUtility.cpp`; covered by `disabled_*`, `collapsed_*`, `removed_owner_*`, `scope_owner_*`, `validate_keyboard_accelerators_can_be_scoped`, `verify_parent_of_disabled_control_can_be_invoked`.
- **No subset modifier match:** `matches` compares the full modifier bit set (`modifiers == modifiers`); `modifiers_must_match_exactly` and `validate_keyboard_accelerator_behavior_with_multiple_modifiers` cover Control-only, Shift-only and extra-Menu cases.
- **No RefCell borrow held across a handler (ADR 0003, T-05-41):** collections and items are snapshotted into `Vec<Strong<...>>` before any `Invoked` / `ProcessKeyboardAccelerators` raise; `invoked_handler_removing_*` and `invoked_handler_adding_*` exercise mutation during a raise.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; implements the planned T-05-40 owner/scope/modifier checks and T-05-41 snapshot-before-raise mitigation |

## Known Stubs
None - no stub patterns in the created/modified files. Documented ceilings (with code comments): `KeyboardAutomationInvoker` default action (Button.Click) is not ported until the control phase; accelerator tooltips and string representations are control-phase work; `OnProcessKeyboardAccelerators` protected virtual has no subclass overrides yet, so the public `ProcessKeyboardAccelerators` event is raised directly after local/owned accelerators.

## Issues Encountered
- `cargo xtask port-status --capture` fails repo-wide (pre-existing, Deviation 2); `port-status --check` and Skia-backed tests need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree.
- Upstream double-invocation for an unhandled global accelerator on a focused non-Button element was observed while porting the Uno tests; it is the literal `KeyboardAcceleratorUtility.cpp` behaviour and is documented in Decisions Made and in the affected test comments.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plans 05-19 (Escape/light dismiss runs after accelerators in `process_key_down`), 05-20 (`FlyoutBase.TryInvokeKeyboardAccelerator` can call `try_invoke_keyboard_accelerator` on flyout content) and 05-22 (access keys, which run before XAML input per `KeyboardInputProcessor.cpp:146`) can build on the accelerator pass.
- Phase 8: the 38 awaiting rows name Button/TextBox/MenuFlyoutItem/MenuBar/CommandBar/AppBarButton/tooltips/PlacementMode/Pivot (phase8), Button/ListView flyouts (05-26) and ContentDialog/popup (05-19).
- Open for verify-work: the literal double-invoke for an unhandled global accelerator on a focused non-Button element; the class-handler-skipped-when-handled ordering against a live WinUI run (edge-probe assumption); the Menu-arm assignment quirk in `MapVirtualKeyModifiersToIntegersModifiers`.

## Verification Results
- `cargo test -p uno-element --test keyboard_accelerators` - 34 passed
- `cargo test -p uno-element --test keyboard` - 15 passed
- `cargo test -p uno-element --test focus_tab` - 23 passed
- `cargo test -p uno-element --test focus_xy` - 29 passed
- `cargo test -p uno-element --test activation` - 7 passed
- `cargo test -p uno-element --test routed` - 13 passed
- `cargo xtask stub-gate`, `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` - exit 0, 0 violations (`keyboard_accelerator_utility.rs | - | 16/54 | 16/16`)
- `cargo clippy --workspace --all-targets -- -D warnings` - clean

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/keyboard_accelerator.rs`, `keyboard_accelerator_utility.rs`, `tests/keyboard_accelerators.rs`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/MUX/Input/KeyboardAccelerators/KeyboardAcceleratorTests.cs.json`, `05-18-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `23fd3ab`, `f61364d`, `9e96085`.
- Gates: keyboard_accelerators (34 passed), keyboard (15 passed), focus_tab (23 passed), focus_xy (29 passed), activation (7 passed), routed (13 passed), stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean).

---
phase: 05-input-focus-gestures-and-popups
plan: 06
subsystem: input
tags: [pointer-capture, cursor, protected-cursor, headless-input, tree-04, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "window_input and the pointer state machine (05-04), HostServices set_cursor/set_pointer_capture and ProtectedCursor model (05-02), hit testing (05-01)"
provides:
  - "uno_element::pointer_capture per-root capture registry with try_capture/release/release_all/captured_by/captures_of"
  - "UIElement::{capture_pointer, release_pointer_capture, release_pointer_captures, pointer_captures}"
  - "uno_element::input_cursor::{InputCursor, InputSystemCursor, InputSystemCursorShape, resolve_cursor}"
  - "Captured-pointer routing, PointerCaptureLost on release/cancel/host-loss/collapse/disable, silent release on leave-tree"
  - "HostServices.set_cursor sent only on resolved-shape change; capture owner holds the cursor"
  - "HeadlessHost::{input, services_log, finger, mouse, pen, keyboard}; uno_host_headless::input::{Finger, Mouse, Pen, Keyboard, ServiceCall}"
  - "tests/pointer_capture.rs (12), tests/input_rows.rs (5 ported rows), tests/input_pointer.rs (3)"
affects: [05-10 gestures (capture stays with owner), 05-13 keyboard, 05-14 text input, 08-controls]

actuals:
  tokens: 31571
  tasks: 3
  commits: 3
  plan_head_before: d92e62cb469b8d49e970d11983f34329d94134b1
  plan_head_after: 80cf4a58dd11fc4c055793c6ed8356707030732c

tech-stack:
  added: []
  patterns:
    - "Capture registry on the root's input state: pointer id -> weak owner + captured Pointer; host calls made outside the borrow, paired gain/loss"
    - "Capture-lost raised after removing the entry and dropping the state borrow (ADR 0003), suppressed when the owner is no longer live"
    - "While captured, enter/exit are raised only on the capture owner (Uno RaiseLeaveEnter capture branch); over chain is the owner chain while over and empty while out, reconciled by hit test on release"
    - "Cursor resolution walks ProtectedCursor up the ancestor chain; last sent shape stored per root so set_cursor is only called on change"
    - "Headless input helpers take &mut HeadlessHost and only build InputEvents stamped from the host clock"

key-files:
  created:
    - crates/uno-element/src/pointer_capture.rs
    - crates/uno-element/src/input_cursor.rs
    - crates/uno-element/tests/pointer_capture.rs
    - crates/uno-element/tests/input_rows.rs
    - crates/uno-host-headless/src/input.rs
    - crates/uno-host-headless/tests/input_pointer.rs
  modified:
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/src/lib.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json

key-decisions:
  - "One explicit capture per pointer (WinUI SetPointerCapture): capture requires a pressed, in-contact pointer and no other owner; re-capturing from the owner returns true with no second host call; another element gets false (T-05-14)"
  - "PointerCaptureLost is raised bubbling from the former owner after the entry is removed; a leaving element releases silently (WinUI CleanPointerElementObject) while collapse/disable raise it once on the still-live element"
  - "While captured, PointerEntered/PointerExited are raised only on the capture owner when the pointer crosses its bounds (Uno's managed behaviour, matching Given_InputManager); the over chain is recomputed by hit test on release so the element under the pointer gets its Entered"
  - "InputSystemCursor shape is stored in class_data rather than the read-only model property; resolve_cursor walks ProtectedCursor up the ancestor chain with Arrow (0) as default"
  - "Capture release on element leave is hooked in live_tree::leave, on collapse/disable in ui_element_property_changed, and on root replacement in ContentRoot::set_root_visual before unregistering the root"
  - "Touch presses take no implicit capture (follows WinUI's core; edge-probe assumption flagged for verify-work)"
  - "Headless helpers take &mut HeadlessHost; the method set mirrors Uno's InputInjectorExtensions (press, move_to, release, tap, drag, wheel; key_down, key_up, press_key, type_text, composition_*)"

requirements-completed: [TREE-04]

coverage:
  - id: D1
    description: "Pointer capture registry and UIElement capture API: capture requires a pressed pointer and no other owner, captured events route to the owner, PointerCaptureLost raised once on release/cancel/host-loss"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#tracer_captured_pointer_routes_to_owner_and_releases_with_capture_lost"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#capture_pointer_returns_false_when_pointer_not_pressed"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#second_element_cannot_hijack_capture"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#host_capture_lost_event_releases_capture_and_raises_once"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#pointer_cancel_releases_capture_and_raises_capture_lost_once"
        status: pass
    human_judgment: false
  - id: D2
    description: "Capture edge cases (removed/collapsed/disabled owners, two pointers, idempotence, paired host calls) and ProtectedCursor cursor resolution with no redundant set_cursor calls"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#capture_released_when_owner_removed_from_tree"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#capture_released_when_owner_collapsed_or_disabled"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#two_pointers_captured_by_one_element_listed_and_released"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#capture_and_release_twice_are_idempotent_and_host_calls_stay_paired"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#cursor_resolves_protected_cursor_up_ancestor_chain_without_redundant_calls"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#cursor_stays_owner_shape_while_pointer_captured_outside"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/pointer_capture.rs#capture_and_cursor_logic_run_without_host_services"
        status: pass
    human_judgment: false
  - id: D3
    description: "Headless Finger/Mouse/Pen/Keyboard helpers over window_input, recording HostServices log, and every awaiting:05-06 tracker row ported or re-dispositioned"
    requirement: TREE-04
    verification:
      - kind: integration
        ref: "crates/uno-host-headless/tests/input_pointer.rs#finger_tap_produces_entered_pressed_released_exited_in_order"
        status: pass
      - kind: integration
        ref: "crates/uno-host-headless/tests/input_pointer.rs#mouse_move_to_across_two_borders_produces_enter_exit_pair"
        status: pass
      - kind: integration
        ref: "crates/uno-host-headless/tests/input_pointer.rs#wheel_helper_sends_wheel_changed_and_scene_still_renders"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/input_rows.rs (when_rtl_hit_testing, when_leave_element_with_capture_then_pointer_enter_leave_only_on_captured_element_and_enter_raised_on_capture_lost, when_protected_cursor_basic, when_protected_cursor_pointer_captured, when_protected_cursor_set_reset)"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --check (exit 0, 0 violations, 0 awaiting:05-06 tokens)"
        status: pass
    human_judgment: false

metrics:
  duration: 10 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 6: Pointer Capture, Cursor and Headless Input Summary

**Per-root pointer capture with capture-lost, ProtectedCursor resolution with change-only host cursor calls, and a headless Finger/Mouse/Pen/Keyboard helper over the real window_input entry**

## Performance

- **Duration:** 10 min
- **Started:** 2026-12-18T03:48:08Z
- **Completed:** 2026-12-18T03:58:00Z
- **Tasks:** 3
- **Files modified:** 19

## Accomplishments
- `pointer_capture.rs` adds the per-root capture registry (`try_capture` requires a pressed, in-contact pointer and no other owner; re-capture from the owner is idempotent; another element is refused) and `UIElement::{capture_pointer, release_pointer_capture, release_pointer_captures, pointer_captures}`; host capture calls (`set_pointer_capture`) are paired on gain and loss.
- Captured pointer events route to the capture owner regardless of what is under the pointer; enter/exit are raised only on the owner while captured, and release reconciles the over chain by hit test so the element under the pointer gets PointerEntered. PointerCaptureLost is raised once on release, cancel, host capture-lost, collapse and Control disable; a leaving element releases silently (dead element) with the host capture cleared.
- `input_cursor.rs` models `InputCursor` / `InputSystemCursor` / `InputSystemCursorShape` and `resolve_cursor` walking `ProtectedCursor` up the ancestor chain (Arrow default); `pointer_input` recomputes the cursor for mouse and pen after each event and calls `HostServices.set_cursor` only when the shape changes, keeping the capture owner's cursor while captured.
- Headless host gains `HeadlessHost::input` (forwarding to `window_input`), the host window token, a recording `HostServices` log readable through `services_log()`, and the `Finger`/`Mouse`/`Pen`/`Keyboard` helpers that only build clock-stamped `InputEvent` values.
- All 13 `awaiting:05-06` tracker rows are settled: 5 ported (`When_RTL_HitTesting` and 4 Given_InputManager capture/cursor rows, translated to code-built trees) and 8 re-dispositioned to plan 05-10 (gesture/manipulation) or the Phase 7/8 control passes.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — pointer capture with capture-lost** - `883510f` (feat)
2. **Task 2: Capture edge cases and cursor resolution** - `785834c` (feat)
3. **Task 3: Headless Finger/Mouse/Pen/Keyboard helper and inherited rows** - `80cf4a5` (feat)

**Plan metadata:** (this commit) (docs: complete 05-06 plan)

## TDD (Task 2)

- **RED:** 7 capture edge-case tests were added to `tests/pointer_capture.rs` against the Task 1 implementation and run with `cargo test -p uno-element --test pointer_capture` (exit 101): 8 passed, 2 failed on planned assertions — `capture_released_when_owner_removed_from_tree` (host capture call left `[]`, expected `[(1, false)]`) and `capture_released_when_owner_collapsed_or_disabled` (same). Evidence recorded at `.gsd/tdd-evidence/05-06/red.json` (gitignored, with the raw cargo output in `red-output.txt` and a faithful TAP translation of the genuine cargo test lines); `gsd_run check tdd-red-evidence` returned `RED_EVIDENCE_OK` (`target_test_failed`). Semantic assessment: the target compiled and failed on the planned assertion, not a build/load/unrelated failure.
- **GREEN:** `input_cursor.rs`, the leave-tree / property-change / root-replacement release hooks, and cursor updates in `pointer_input.rs` made all 10 capture tests pass; the 2 cursor tests (added with the new `input_cursor` API) also passed (12/12).
- **REFACTOR:** none needed beyond clippy fixes (redundant closure, collapsible if) applied in place.
- **Commit shape:** one `feat(element)` commit per the plan (same as plans 05-03/05-04); `workflow.tdd_mode` is not enabled in the project config, so the RED evidence record and this section are the durable evidence.

## Files Created/Modified
- `crates/uno-element/src/pointer_capture.rs` - per-root capture registry, capture/release rules, PointerCaptureLost raising, leave-tree and subtree release
- `crates/uno-element/src/input_cursor.rs` - InputCursor, InputSystemCursor, InputSystemCursorShape, resolve_cursor
- `crates/uno-element/src/pointer_input.rs` - captured routing, capture-lost on up/cancel/host loss/leave, cursor recomputation
- `crates/uno-element/src/ui_element.rs` - capture_pointer/release_pointer_capture/release_pointer_captures/pointer_captures; collapse/disable release hook
- `crates/uno-element/src/input_manager.rs` - RootInputState captures registry and last cursor shape
- `crates/uno-element/src/content_root.rs` - root_state_for_element/host_window/input_state accessors; capture release before root unregister
- `crates/uno-element/src/live_tree.rs` - silent capture release when an element leaves the live tree
- `crates/uno-element/src/lib.rs` - pointer_capture and input_cursor modules and re-exports
- `crates/uno-element/tests/pointer_capture.rs` - 12 capture/cursor tests with a recording HostServices
- `crates/uno-element/tests/input_rows.rs` - 5 ported Uno rows (RTL hit testing, capture enter/leave, 3 cursor rows)
- `crates/uno-host-headless/src/headless_host.rs` - input, services_log, next_input_timestamp, HostError::Input, host window token, recording services install
- `crates/uno-host-headless/src/input.rs` - Finger/Mouse/Pen/Keyboard helpers, ServiceCall log, recording HostServices callbacks
- `crates/uno-host-headless/src/lib.rs` - input module and re-exports
- `crates/uno-host-headless/tests/input_pointer.rs` - 3 headless end-to-end pointer tests including rendering through run_until_idle
- `tracking/upstream-tests/.../Given_InputManager.cs.json`, `Given_FlowDirection.cs.json`, `Given_Border.cs.json`, `Given_TextBlock.cs.json`, `Given_TextBlock_ShapingCache.skia.cs.json` - 5 ported, 8 re-dispositioned, 0 awaiting:05-06

## Decisions Made
- One explicit capture per pointer; capture requires `pressed && is_in_contact`; owner re-capture returns true without a second host call; other elements get false.
- PointerCaptureLost bubbles from the former owner after the entry is removed; leaving the tree suppresses the event, collapse/disable raises it once on the live element.
- Captured enter/exit follow Uno's managed capture branch (only on the capture owner); release reconciles against the hit chain so the element under the pointer receives Entered (matches the ported Given_InputManager row).
- InputSystemCursor shape lives in class_data (the model's CursorShape property is read-only); resolve_cursor defaults to Arrow.
- No implicit capture for touch presses (WinUI core behaviour; edge-probe assumption flagged for verify-work).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Root lookup and input-state plumbing not in the plan's file list**
- **Found during:** Task 1 (capture registry) and Task 2 (leave-tree release)
- **Issue:** `UIElement::capture_pointer` only has the element and must find the owning content root's input state and host window; `live_tree::leave` and property changes must release captures before the parent link/root registration is gone.
- **Fix:** added `root_state_for_element` and `ContentRootState::{host_window, input_state}` in `content_root.rs`; added `captures` and `cursor_shape` to `RootInputState` in `input_manager.rs`; added the silent release call in `live_tree::leave` and the collapse/disable hook in `ui_element_property_changed`; released captures in the leaving subtree in `set_root_visual` before unregistering the root.
- **Files modified:** `crates/uno-element/src/content_root.rs`, `crates/uno-element/src/input_manager.rs`, `crates/uno-element/src/live_tree.rs`, `crates/uno-element/src/ui_element.rs`
- **Verification:** `capture_released_when_owner_removed_from_tree`, `capture_released_when_owner_collapsed_or_disabled`, and the full `pointer_capture`/`pointer` suites pass; T-05-13 paired-host-call assertions pass.
- **Committed in:** `883510f` (Task 1) and `785834c` (Task 2)

**2. [Rule 1 - Bug] Clippy and header-parse corrections**
- **Found during:** Task 2/3 verification
- **Issue:** clippy flagged a redundant closure and a collapsible `if` in `pointer_input.rs` and `chunks_exact(4)` in the headless test; the `Implements:` headers on new files listed member names that the port tracker parses as type names.
- **Fix:** applied the clippy suggestions in place and simplified the `Implements:` lines to `Microsoft.UI.Xaml.UIElement` / empty.
- **Files modified:** `crates/uno-element/src/pointer_input.rs`, `crates/uno-host-headless/tests/input_pointer.rs`, `crates/uno-element/src/pointer_capture.rs`, `crates/uno-element/tests/input_rows.rs`, `crates/uno-host-headless/src/input.rs`
- **Verification:** `cargo clippy --workspace --all-targets -- -D warnings` exits 0; `cargo xtask port-status --check` exits 0 with 0 violations.
- **Committed in:** `785834c` and `80cf4a5`

---

**Total deviations:** 2 auto-fixed (1 blocking, 1 bug)
**Impact on plan:** None on scope; the extra plumbing is required for capture ownership lookup and T-05-13 release paths.

## Issues Encountered
- `cargo xtask port-status --check` runs `cargo test --workspace` internally, which needs `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll` in a fresh worktree (same environment gap as plans 05-01/05-03/05-04); with it set, the check exits 0 with 0 violations. Headless tests likewise need `UNO_SKIA_LIB`.
- `When_ProtectedCursor_*` and `When_RTL_HitTesting` upstream trees were translated to code-built Borders/Grids per D-17 (Buttons-in-ScrollViewer and Rectangles respectively); the scrolled cursor rows need ScrollViewer scrolling and were re-dispositioned to Phase 7.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- TREE-04 capture and cursor behaviour is in place for plan 05-10 (gestures/manipulation) and later controls; the headless helper is the shared input source for subsequent plans' tests.
- Deferred tracker rows: `When_LeaveElementWhileManipulating_Then_CaptureNotLost` and the two Given_Border Tapped/DoubleTapped rows await plan 05-10; `When_ProtectedCursor_Disposed` and the two `When_ProtectedCursor_Scrolled*` rows await the Phase 7 control pass; `When_Inlines_XamlRoot` awaits Phase 7 and the shaping-cache Hyperlink hit-testing row awaits Phase 8.
- Edge-probe assumption still open for verify-work: touch presses take no implicit capture (WinUI core behaviour).

---

*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: pointer_capture.rs, input_cursor.rs, input_manager.rs, content_root.rs, live_tree.rs, tests/pointer_capture.rs, tests/input_rows.rs, headless_host.rs, input.rs, tests/input_pointer.rs, SUMMARY.md
- Commits verified in history: 883510f, 785834c, 80cf4a5
- Gates: `cargo test -p uno-element --test pointer_capture` (12 passed), `--test pointer` (20 passed), `--test input_rows` (5 passed), `cargo test -p uno-host-headless --test input_pointer` (3 passed), `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check` (exit 0, 0 violations), `cargo clippy --workspace --all-targets -- -D warnings` (clean)

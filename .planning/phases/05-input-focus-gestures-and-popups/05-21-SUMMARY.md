---
phase: 05-input-focus-gestures-and-popups
plan: 21
subsystem: input
tags: [tooltip, tooltipservice, placement, popups, d-09, d-10, d-11, d-16, d-18, tree-08]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-19 Popup/PopupRoot/light-dismiss/hit-testing, 05-20 FlyoutBase code-built presenter pattern, 05-15 FocusManager focus state, 05-18 keyboard routing, 05-10 Holding, 03 DispatcherTimer on the pump clock, uno-host HostServices.hover_time_ms"
provides:
  - "crates/uno-element/src/tool_tip.rs: ToolTip ContentControl (IsOpen, Placement, PlacementTarget, PlacementRect, HorizontalOffset, VerticalOffset; Opened/Closed) with a code-built presenter, internal non-hit-testable popup, mouse and directional placement ported from ToolTip_Partial.cpp, and 8 pure placement unit tests"
  - "crates/uno-element/src/tool_tip_service.rs: ToolTipService attached ToolTip/Placement/PlacementTarget, get_actual_tool_tip, owner registration (pointer/focus handlers + visibility/enabled observers), per-thread state, host hover-time scaled delays on DispatcherTimer (2x mouse/keyboard, 1x touch, 1.5x/0x reshow), 5s show duration, 200ms between-show window, owner/root close triggers"
  - "input_manager.rs root-level press/key/deactivation notifications; live_tree.rs owner-leave cleanup; popup.rs associated tooltip sync; hit_test.rs popup-layer skip for non-hit-testable popups; ui_element.rs Popup XamlRoot via open registration"
  - "tracking/deviations/05-21-tooltip-hover-time-source.md (A6 hover-time source, clamp 1..=10000 ms, 5s duration fallback, test-kind note)"
  - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json: 46 rows (18 ported, 16 awaiting, 12 n/a)"
  - "crates/uno-element/tests/tool_tip.rs: 38 tests (tracer, 19 behaviour, 18 ported Uno Given_ToolTip cases)"
affects: [07-09 ToolTip control pass, 08-01 Button/ToggleButton owners, 06-09 Fluent theme, verify-work]

actuals:
  tokens: 44210
  tasks: 3
  commits: 3
  plan_head_before: 13e3f94a2b8cd0ff66c2861f95fa0b532bdb7dee
  plan_head_after: e92c20603458cf768ce0288c48d62682044bae5a

tech-stack:
  added: []
  patterns:
    - "ToolTip is a ContentControl that hosts Content directly when no template is applied (FlyoutPresenter pattern, D-11); ToolTipState lives in ControlData::extra"
    - "The tooltip's internal Popup is non-light-dismiss and IsHitTestVisible=false; hit_test.rs skips popups whose IsHitTestVisible is false so pointer input falls through to the content beneath"
    - "Per-thread ToolTipService state holds owners weakly; a Registration entry is the only strong owner of an implicit wrapper and is removed on clear/replace or owner tree leave (T-05-46)"
    - "Timers are DispatcherTimers on the dispatcher clock; host hover time comes from HostServices.hover_time_ms clamped to 1..=10000 ms, never the OS or a wall clock (D-18)"
    - "Root-level press/key/deactivation notifications from input_manager.rs; press runs before pointer routing so a touch press does not cancel the touch timer it starts"
    - "Popup::associated_tool_tip hook mirrors associated_flyout: a popup closed outside ToolTip.IsOpen syncs the tooltip closed and releases service state"

key-files:
  created:
    - crates/uno-element/src/tool_tip.rs
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/tests/tool_tip.rs
    - tracking/deviations/05-21-tooltip-hover-time-source.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/ui_element.rs

key-decisions:
  - "Hover time comes from HostServices.get_hover_time_ms (400 ms fallback), clamped to 1..=10000 ms before scaling, and all delays run on DispatcherTimer intervals from the dispatcher clock (A6, D-18, T-05-46)"
  - "Show duration uses WinUI's DEFAULT_SHOW_DURATION_SECONDS = 5 s fallback (the core cannot read SPI_GETMESSAGEDURATION); between-show window is BETWEEN_SHOW_DELAY_MS = 200 ms"
  - "A string tooltip value becomes a ToolTip holding a code-built TextBlock (plan Task 1); WinUI's parent-ToolTip rule from ConvertToToolTip is ported (element parented by a ToolTip uses that ToolTip)"
  - "The pointer-press close notification runs before pointer routing so a touch press (which starts the touch tooltip timer on the enter it raises) is not cancelled by itself"
  - "An open Popup resolves XamlRoot through its open registration even though it is not itself in the live tree (needed for the ported When_ToolTip_Popup_XamlRoot)"
  - "Uno's implicit-wrapper reuse (GetToolTipReference/IsImplicitToolTip) is Uno-only and not ported (D-16); 12 Given_ToolTip rows are n/a for that reason"
  - "TemplateSettings, visual states, default style and automation peer await plan 07-09 (D-09, D-11); Button/ToggleButton owner rows await 08-01 and theme-resource rows 06-09"

patterns-established:
  - "Code-built ToolTip presenter: measure/arrange host Content directly, no template (D-11)"
  - "Non-hit-testable popup layer: Popup.IsHitTestVisible=false is honoured by the popup-layer hit test"
  - "Ported Uno tooltip tests replace wall-clock waits and Uno's 1000 ms ShowDelay with fake-clock pumps at WinUI-derived delays (2x/1x of host hover time)"

requirements-completed: [TREE-08]

coverage:
  - id: D1
    description: "ToolTip opens/closes programmatically and by hover, positions via mouse and directional placement (PlacementMode Top/Bottom/Left/Right/Mouse, PlacementRect, offsets, PlacementTarget, edge flipping inside root bounds), raises Opened/Closed, and hosts a code-built ContentControl presenter in a non-hit-testable popup"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs#tracer_mouse_hover_opens_tooltip_after_delay_and_closes_on_exit, programmatic_is_open_opens_and_closes_with_events_and_placement_target, press_through_tooltip_reaches_content_underneath, when_tool_tip_popup_xaml_root"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --lib tool_tip (8 placement tests)"
        status: pass
    human_judgment: false
  - id: D2
    description: "ToolTipService attached properties and timing: host hover time scaled per input mode on the dispatcher clock, 5s show duration, 200ms between-show window, close triggers (pointer leave, press, key down, lost focus, deactivation, owner removal/collapse/disable, value change), nested owners innermost-first, single-open rule, weak owner references and handler cleanup"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs (19 behaviour tests: keyboard/touch timing, hover-time 1000, no host services, duration, between_show, close triggers, removed, collapsed/disabled, handlers, nested owners, single_open, press_through)"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-element --test popup --test flyout --test pointer --test keyboard --test focus; cargo xtask core-purity; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false
  - id: D3
    description: "A6 hover-time deviation recorded (SPI_GETMOUSEHOVERTIME source, clamp bounds, 5s duration fallback, test-kind note) and Uno Given_ToolTip.cs inventoried and ported: 18 ported / 16 awaiting / 12 n/a of 46 rows; port-status --check exits 0"
    requirement: TREE-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/tool_tip.rs (18 ported Uno cases under mapped snake_case names)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; tool_tip.rs 8/9 members, 18/46 tests, 18/18 passing; tool_tip_service.rs 3/3 members, 18/18 passing); tracking/deviations/05-21-tooltip-hover-time-source.md"
        status: pass
    human_judgment: false

duration: 15min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 21: ToolTip and ToolTipService Summary

**WinUI's ToolTipService and ToolTip open/close/placement members with host-scaled hover timing on the dispatcher clock (2x mouse/keyboard, 1x touch, 1.5x reshow, 5s duration, 200ms between-show), WinUI mouse and directional placement inside the root, a non-hit-testable code-built popup presenter, the A6 hover-time deviation record and 18 ported Uno tooltip tests — 38 tooltip tests and clean gates.**

## Performance

- **Duration:** 15 min
- **Started:** 2026-12-18T06:34:00Z (approx.)
- **Completed:** 2026-12-18T06:49:16Z
- **Tasks:** 3
- **Files modified:** 12 (5 created, 7 modified)

## Accomplishments
- `crates/uno-element/src/tool_tip.rs`: `ToolTip` ContentControl (`TYPE_TOOLTIP` 467, registered in `activation.rs`) with `IsOpen`, `Placement`, `PlacementTarget`, `PlacementRect`, `HorizontalOffset`, `VerticalOffset`, `Opened`/`Closed`; hosts `Content` directly with no template (D-11); internal non-light-dismiss, non-hit-testable `Popup`; mouse placement (`PerformMousePlacementWithPopup`) and directional placement (`PerformNonMousePlacementWithPopup` + `ToolTipPositioning::QueryRelativePosition`) ported from `ToolTip_Partial.cpp` / `ToolTipService_Partial.cpp`, staying inside the root bounds (D-10); 8 pure placement unit tests.
- `crates/uno-element/src/tool_tip_service.rs`: attached `ToolTip`/`Placement`/`PlacementTarget` accessors and `get_actual_tool_tip`; string -> `ToolTip` with code-built `TextBlock`, UIElement -> `ToolTip` with that content (parent ToolTip reused), `ToolTip` as is; owner registration with six pointer/focus handlers and Visibility/IsEnabled observers; per-thread state with weak owners; host hover-time delays (`HostServices::hover_time_ms`, clamped 1..=10000 ms, 2x mouse/keyboard, 1x touch, 1.5x mouse reshow, 0x touch reshow, 200 ms window), 5 s show duration; close on pointer leave/press/key/deactivation/lost focus/owner removal/collapse/disable/value change; nested owners; single-open rule.
- `input_manager.rs` root-level press/key/deactivation notifications; `live_tree.rs` owner-leave cleanup; `popup.rs` associated-tooltip sync; `hit_test.rs` popup-layer skip for non-hit-testable popups; `ui_element.rs` open Popup `XamlRoot` via its open registration.
- `tracking/deviations/05-21-tooltip-hover-time-source.md`: A6 hover-time source (`SPI_GETMOUSEHOVERTIME` vs `HostServices.get_hover_time_ms`), clamp bounds, 5 s duration fallback, Uno delay non-use (D-16) and test-kind note.
- Uno `Given_ToolTip.cs` inventory: **46 rows — 18 ported, 16 awaiting, 12 n/a**; `port-status --check` exits 0.
- `crates/uno-element/tests/tool_tip.rs`: 38 tests — the tracer, 19 Task 2 behaviour tests (all required name fragments: `keyboard`, `touch`, `duration`, `between_show`, `removed`, `single_open`, `press_through`) and 18 ported Uno cases.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — resting the mouse on an element opens its tooltip after the delay, leaving closes it** - `f88b0a4` (feat)
2. **Task 2: Input-mode timing, close triggers, single-open rule, programmatic IsOpen, placement modes** - `cc53473` (feat)
3. **Task 3: The hover-time deviation record and Uno's tooltip tests** - `e92c206` (test)

**Plan metadata:** (this commit) (docs: complete 05-21 plan)

## TDD (Task 2)

Task 2 carries `tdd="true"`. Its behaviour tests and pure placement unit tests were written after the Task 1 tracer commit, whose implementation already carried the generic timing, close-trigger and placement paths, so the new tests were green on first run (TDD "unexpected green: feature may already exist"). During the Task 2 run two behaviours were corrected by the tests: the root-level pointer-press notification had to run before pointer routing so a touch press did not cancel the timer its own enter started, and the nested/placement expectations were confirmed against the ported WinUI formulas. `workflow.tdd_mode` is not enabled in the project config, so no separate RED commit exists; the Task 2 commit is the single `feat(element)` commit shape used by the earlier Phase 5 plans.

## Files Created/Modified
- `crates/uno-element/src/tool_tip.rs` - `ToolTip` element, properties, events, popup hosting, placement (mouse + directional) and pure placement unit tests
- `crates/uno-element/src/tool_tip_service.rs` - attached properties, owner registration, per-thread state, timers, close triggers, nested owners
- `crates/uno-element/tests/tool_tip.rs` (path `crates/uno-element/tests/tool_tip.rs`) - 38 tests (tracer, 19 behaviour, 18 ported Uno cases)
- `crates/uno-element/src/lib.rs` - `tool_tip`/`tool_tip_service` modules and re-exports
- `crates/uno-element/src/activation.rs` - `ToolTip` vtable at `TYPE_TOOLTIP` 467
- `crates/uno-element/src/popup.rs` - `associated_tool_tip` link and external-close sync
- `crates/uno-element/src/hit_test.rs` - popup-layer hit test skips `IsHitTestVisible=false` popups
- `crates/uno-element/src/input_manager.rs` - root-level press/key/deactivation tooltip notifications
- `crates/uno-element/src/live_tree.rs` - owner-leave cleanup hook
- `crates/uno-element/src/ui_element.rs` - open Popup resolves `XamlRoot` through its open registration
- `tracking/deviations/05-21-tooltip-hover-time-source.md` - A6 hover-time deviation record
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json` - 46-row inventory

## Decisions Made
- Hover time is read from `HostServices.hover_time_ms()` (400 ms fallback), clamped to 1..=10000 ms, and scaled as WinUI does; all delays run on `DispatcherTimer` (dispatcher clock), never the OS or a wall clock (A6, D-18, T-05-46).
- Show duration uses WinUI's 5 s `DEFAULT_SHOW_DURATION_SECONDS` fallback (the core cannot read `SPI_GETMESSAGEDURATION`); the between-show window is 200 ms.
- A string tooltip value becomes a `ToolTip` holding a code-built `TextBlock` (plan Task 1); WinUI's parent-ToolTip rule from `ConvertToToolTip` is ported.
- The pointer-press close notification runs before pointer routing so a touch press does not cancel the touch timer it starts.
- An open parentless Popup resolves its `XamlRoot` through its open registration (needed by the ported `When_ToolTip_Popup_XamlRoot`).
- Uno's implicit-wrapper reuse (`GetToolTipReference`/`IsImplicitToolTip`) is Uno-only and not ported (D-16): 12 `Given_ToolTip` rows are n/a for that reason.
- `TemplateSettings`, visual states, default style and automation peer await plan 07-09 (D-09, D-11); Button/ToggleButton owner rows await 08-01; theme-resource rows await 06-09.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Owner-leave hook added to `live_tree.rs`**
- **Found during:** Task 2 (owner removal test)
- **Issue:** The plan's file list omitted `live_tree.rs`, but an owner leaving the tree must stop its show timer, close its tooltip and unregister (T-05-46, must-have).
- **Fix:** `live_tree::leave` calls `tool_tip_service::on_element_leaving`, which cancels the timer, closes the tooltip and removes the registration/handlers for owners in the leaving subtree.
- **Files modified:** `crates/uno-element/src/live_tree.rs`, `crates/uno-element/src/tool_tip_service.rs`
- **Verification:** `owner_removed_from_tree_stops_timer_closes_tooltip_and_releases_owner`, `when_opening_cancelled_then_owner_collected`.
- **Committed in:** `cc53473` (Task 2)

**2. [Rule 1 - Bug] Pointer-press close notification cancelled a touch tooltip's own timer**
- **Found during:** Task 2 (`touch_pointer_opens_tooltip_after_single_delay_and_closes_on_release`)
- **Issue:** Running `on_root_pointer_pressed` after pointer routing cancelled the show timer that the touch press's `PointerEntered` had just started (touch opens after 1x hover time).
- **Fix:** the notification runs before pointer routing, so a touch press starts its timer afterwards while a press on an already-hovered owner still cancels the pending timer.
- **Files modified:** `crates/uno-element/src/input_manager.rs`
- **Verification:** the touch test and `pointer_press_closes_tooltip_and_cancels_pending_timer` pass.
- **Committed in:** `cc53473` (Task 2)

**3. [Rule 2 - Missing Critical] Open Popup `XamlRoot` resolved through its open registration**
- **Found during:** Task 3 (ported `When_ToolTip_Popup_XamlRoot`)
- **Issue:** An open parentless Popup is not itself in the live tree in this port (its child is), so `UIElement::xaml_root(&popup)` returned `None` although `content_root::root_state_for` already resolves an open popup through `registered_root_state`.
- **Fix:** `UIElement::xaml_root` falls back to `xaml_root_for` for a popup with an open registration.
- **Files modified:** `crates/uno-element/src/ui_element.rs`
- **Verification:** `when_tool_tip_popup_xaml_root`, `xaml_root` tests (7 passed).
- **Committed in:** `e92c206` (Task 3)

**4. [Rule 2 - Missing Critical] `get_actual_tool_tip` accessor exposed**
- **Found during:** Task 1 (tracer test needs the wrapper `ToolTip` created for a string value)
- **Issue:** `ToolTipService.GetToolTip` returns the original value (the string), so a test could not reach the wrapper to attach `Opened`/`Closed` handlers.
- **Fix:** ported WinUI's internal `GetActualToolTipObjectStatic` as `tool_tip_service::get_actual_tool_tip` (re-exported from `uno_element`).
- **Files modified:** `crates/uno-element/src/tool_tip_service.rs`, `crates/uno-element/src/lib.rs`
- **Verification:** tracer and ported string tests.
- **Committed in:** `f88b0a4` (Task 1)

**5. [Rule 3 - Blocking] `port-status --capture` exits 3 repo-wide; inventory generated from the pinned blob**
- **Found during:** Task 3
- **Issue:** pre-existing uncited WinUI path in `crates/uno-binding/src/property_path_listener.rs` makes `cargo xtask port-status --capture` exit 3 repo-wide (recorded in prior plans).
- **Fix:** generated `Given_ToolTip.cs.json` (blob `1980d90d…`, 46 sorted rows) from the pinned Uno blob in the capture schema, as prior plans did.
- **Files modified:** `tracking/upstream-tests/uno/.../Given_ToolTip.cs.json`
- **Verification:** `cargo xtask port-status --check` exits 0 (`tool_tip.rs | 8/9 | 18/46 | 18/18`, `tool_tip_service.rs | 3/3 | 18/46 | 18/18`).
- **Committed in:** `e92c206` (Task 3)

---

**Total deviations:** 5 auto-fixed (1 bug, 3 missing critical, 1 blocking)
**Impact on plan:** No scope creep; the owner-leave hook, press ordering and Popup XamlRoot fallback are required for the plan's stated lifetime and ported-test behaviours, and the accessor supports the tracer.

## Prohibitions Check

- **MUST NOT read OS parameters or wall-clock time in the core:** hover time comes from `uno_host::services::hover_time_ms()`; all timing uses `DispatcherQueue::now_ns` / `DispatcherTimer`; `cargo xtask core-purity` exits 0.
- **MUST NOT leave a timer running, or a strong reference alive, for an owner that left the tree or whose tooltip property was cleared:** owners are `Weak`; registrations are removed on clear/replace and tree leave; timers are dropped when cancelled; `owner_removed_from_tree_...`, `clearing_or_replacing_...` (100 cycles) and the collected-owner ported tests pass.
- **MUST NOT let a tooltip take pointer input or focus:** the popup and tooltip are `IsHitTestVisible=false` (popup also `IsTabStop=false`), the popup is non-light-dismiss and never takes focus, `hit_test.rs` skips non-hit-testable popups, and `press_through_tooltip_reaches_content_underneath` passes.
- **MUST NOT require a ControlTemplate or default style for a tooltip to show (D-11):** `ToolTip` hosts `Content` directly when no template is applied; every test builds trees in code; no template or style is used.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface; T-05-46 mitigated by weak owners, timer cleanup and the 1..=10000 ms hover clamp; T-05-47 mitigated by the non-hit-testable popup and `press_through_tooltip_reaches_content_underneath` |

## Known Stubs

None - no stub patterns in the created/modified files. Documented D-09/D-11 ceiling: `TemplateSettings`, visual states, the default style and the automation peer await plan 07-09; the D-09/D-11 notes are recorded in the SUMMARY decisions and the plan's deviation file.

## Issues Encountered
- `cargo xtask port-status --capture` exits 3 repo-wide (pre-existing, Deviation 5); the inventory was generated from the pinned Uno blob.
- `cargo xtask port-status --check` runs the workspace tests and needs `UNO_SKIA_LIB` pointing at the cached `libSkiaSharp.dll` in a fresh worktree (read-only against the main checkout, as in earlier plans); the tooltip tests themselves are Skia-free.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plan 07-09 (`Popup and ToolTip controls on the Phase 5 popup layer`) can build the templated ToolTip presenter, `TemplateSettings`, visual states, default style and automation peer on this element/service; the 16 `awaiting:07-09` rows in `Given_ToolTip.cs.json` name what it owns.
- Plan 08-01 owns Button/ToggleButton tooltip owner rows; plan 06-09 owns the XAML/theme-resource row.
- Open for verify-work: the A6 hover-time source and clamp bounds in `tracking/deviations/05-21-tooltip-hover-time-source.md`; the 5 s show-duration fallback (WinUI reads `SPI_GETMESSAGEDURATION`); `ToolTip.PlacementRect`/directional placement math is covered by unit tests plus integration checks.

## Verification Results
- `cargo test -p uno-element --test tool_tip` - 38 passed (1 tracer + 19 behaviour + 18 ported Uno cases)
- `cargo test -p uno-element --lib tool_tip` - 8 passed
- `cargo test -p uno-element --test popup` - 53 passed; `--test flyout` - 48 passed; `--test pointer` - 20 passed; `--test keyboard` - 15 passed; `--test focus` - 41 passed; `--test xaml_root` - 7 passed
- `cargo xtask stub-gate` - exit 0; `cargo xtask core-purity` - exit 0
- `cargo xtask port-status --check` (with `UNO_SKIA_LIB`) - exit 0, 0 violations; `tool_tip.rs | 8/9 | 18/46 | 18/18`; `tool_tip_service.rs | 3/3 | 18/46 | 18/18`
- `cargo clippy -p uno-element --all-targets -- -D warnings` - clean; `cargo clippy --workspace --all-targets -- -D warnings` - clean

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: `crates/uno-element/src/tool_tip.rs`, `crates/uno-element/src/tool_tip_service.rs`, `crates/uno-element/tests/tool_tip.rs`, `tracking/deviations/05-21-tooltip-hover-time-source.md`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json`, `05-21-SUMMARY.md`.
- Commits verified as ancestors of HEAD: `f88b0a4`, `cc53473`, `e92c206`.
- Gates: tool_tip (38 passed), lib tool_tip (8 passed), popup (53), flyout (48), pointer (20), keyboard (15), focus (41), xaml_root (7), stub-gate, core-purity, port-status --check (exit 0, 18/46 ported, 18/18 passing), clippy workspace (clean).

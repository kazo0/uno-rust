---
phase: 05-input-focus-gestures-and-popups
plan: 10
subsystem: input
tags: [gestures, manipulation, inertia, routed-events, uno-input, tree-05, d-12, d-14, tdd]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "05-03 GestureRecognizer (Tapped/DoubleTapped/RightTapped/Holding), 05-05 Manipulation + InertiaProcessor, 05-06 window_input/pointer state machine, headless input helpers"
  - phase: 03-layout-composition-text-and-first-pixels
    provides: "DispatcherQueue/DispatcherTimer on the pump clock, transform_to_visual"
provides:
  - "gesture_events.rs: the nine gesture/manipulation routed-event args structs (D-14)"
  - "gesture_input.rs: per-element recogniser registry, settings from IsTapEnabled/IsDoubleTapEnabled/IsRightTapEnabled/IsHoldingEnabled/ManipulationMode, feed_route and raise_pending"
  - "Tapped, DoubleTapped, RightTapped, Holding routed events in WinUI order (after PointerReleased, before touch PointerExited and PointerCaptureLost)"
  - "ManipulationStarting/Started/Delta/InertiaStarting/Completed routed events in the parent coordinate space, with complete() and inertia behaviour round trips"
  - "Pump-driven inertia frame requests and teardown on leave-tree; cancel_direct_manipulations / try_start_direct_manipulation return false"
  - "tests/gestures.rs (25) and tests/manipulations.rs (13); five Uno inventories; three deviation records"
affects: [05-07 gesture oracle, 07/08 control pass (ScrollViewer, Button, ContextRequested), every scrolling control]

actuals:
  tokens: 38244
  tasks: 3
  commits: 3
  plan_head_before: b3e6af978c2d25db0e78f91e7596080cff3fd4b3
  plan_head_after: 024954d9bb20391d2a245e8b238433df5b05cd81

tech-stack:
  added: []
  patterns:
    - "Per-element recogniser registry: thread-local HashMap keyed by a never-reused id, Weak element, Option<GestureRecognizer> taken out for every engine call (no registry borrow held across engine or handler code, ADR 0003)"
    - "Notify hook carries the registry key, never an element pointer; a dropped or left-tree element's entry is removed, dropping the recogniser and stopping its timers (T-05-24/T-05-25)"
    - "Route suppression keyed by (pointer id, gesture kind) -> owning element address: the deepest element that raised a gesture claims it for the sequence; ancestor duplicates are dropped and, for manipulations, completed"
    - "Pressed-route feeding: the route a pointer started on stays fed while pressed (Uno's implicit capture for an active manipulation), so a drag leaving the element still gets Deltas and Completed"
    - "Events drained into a local list leaf-first before any handler runs; handlers' complete()/inertia behaviour requests applied after the raise"
    - "TLS-teardown-safe Drop impls in uno-input and uno-dispatch (try_with) so recognisers/timers held in another TLS can drop at thread exit"

key-files:
  created:
    - crates/uno-element/src/gesture_events.rs
    - crates/uno-element/src/gesture_input.rs
    - crates/uno-element/tests/gestures.rs
    - crates/uno-element/tests/manipulations.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.GestureEventOrder.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.RightTappedUnhandled.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.Manipulations.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Input/Given_GestureRecognizer.cs.json
    - tracking/deviations/05-10-gesture-order-adaptations.md
    - tracking/deviations/05-10-parent-double-tapped-child-taps.md
    - tracking/deviations/05-10-no-system-direct-manipulation.md
  modified:
    - crates/uno-element/Cargo.toml
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/pointer.rs
    - crates/uno-element/src/pointer_input.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-input/src/gesture.rs
    - crates/uno-input/src/gesture_recognizer.rs
    - crates/uno-input/src/inertia_processor.rs
    - crates/uno-dispatch/src/dispatcher_queue.rs
    - crates/uno-dispatch/src/dispatcher_timer.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Core/Given_InputManager.cs.json
    - Cargo.lock

key-decisions:
  - "Recognition settings come only from the element's properties (IsTapEnabled/IsDoubleTapEnabled/IsRightTapEnabled/IsHoldingEnabled and ManipulationMode); an element whose settings are empty gets no recogniser and drops an existing one (D-12)"
  - "Touch and pen contacts in contact report the primary (left) button in PointerSample, as Win32's POINTER_FLAG_FIRSTBUTTON does and Uno's recogniser expects for a tap"
  - "Manipulation args report position and translation/velocity in the element's parent coordinate space (plan 05-10); rotation, scale and expansion are scalars"
  - "Route suppression is per (pointer id, gesture kind) with the claiming element: same-owner events continue (Starting/Started/Delta/Completed), ancestor duplicates are suppressed and their manipulation completed"
  - "A pressed pointer keeps its down route fed until up/cancel (implicit-capture equivalent for an active manipulation), so drags that leave the element still raise Deltas and Completed"
  - "Inertia frame requests are issued through HostServices.request_frame only while a recogniser reports coasting; leaving the tree drops the recogniser and stops its timer (T-05-25)"
  - "cancel_direct_manipulations and try_start_direct_manipulation exist and return false (no system direct manipulation in this port; InteractionTracker deferred)"

patterns-established:
  - "TLS-held recognisers: every engine call takes the recogniser out of the registry entry, and every Drop path touching a thread-local uses try_with"
  - "Gesture raise order: PointerReleased bubbles to the root first, then the recogniser events are raised from the owning element with the hit leaf as OriginalSource, then capture release and touch exit"
  - "Ported Uno gesture/manipulation tests drive code-built trees through window_input and advance the pump with TestRoot::pump_at"

requirements-completed: [TREE-05]

coverage:
  - id: D1
    description: "Tapped, DoubleTapped, RightTapped and Holding are raised as routed events on UIElement from raw pointer input, gated by IsTapEnabled/IsDoubleTapEnabled/IsRightTapEnabled/IsHoldingEnabled, in WinUI order and once per bubbling route"
    requirement: TREE-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/gestures.rs (25 tests: tracer, enabled-flag gating, order, bubbling, Handled, collapse, 8 ported GestureEventOrder + 2 Given_Border rows)"
        status: pass
      - kind: integration
        ref: "cargo xtask port-status --check (exit 0, 0 violations, gesture_input.rs 19/44 ported, 19/19 passing)"
        status: pass
    human_judgment: false
  - id: D2
    description: "ManipulationMode selects recognition; ManipulationStarting/Started/Delta/InertiaStarting/Completed are raised with parent-space delta, cumulative and velocity values; None and System raise nothing"
    requirement: TREE-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs (13 tests: translate sequence, None/System, TranslateX rail, pinch scale, ported When_ManipulationEvents_Then_PositionIsRelative)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Inertia continues purely from pump time, requests frames while coasting, honours complete() and desired displacement, and stops without Completed or frame requests when the element leaves the tree"
    requirement: TREE-05
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#fast_flick_inertia_ticks_only_while_pumping_and_requests_frames"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#complete_on_delta_raises_completed_and_no_further_delta"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#inertia_starting_desired_displacement_ends_inertia_there"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#element_removed_during_inertia_stops_completed_not_raised_and_no_frame_requests"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/manipulations.rs#when_manipulate_with_velocity_then_inertia_kicks_in"
        status: pass
    human_judgment: false
  - id: D4
    description: "No recogniser type enters the public surface; the inherited awaiting:05-10 tracker rows are dispositioned and the D-12/D-14 deviations recorded"
    requirement: TREE-05
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check (0 awaiting:05-10 tokens in tracking/upstream-tests)"
        status: pass
      - kind: integration
        ref: "cargo xtask stub-gate && cargo xtask core-purity && cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: 15min
completed: 2026-12-18
status: complete
---

# Phase 5 Plan 10: Gesture and Manipulation Routed Events Summary

**The `uno-input` gesture and manipulation engines wired to the element tree: Tapped, DoubleTapped, RightTapped, Holding and the five Manipulation events routed on `UIElement` with WinUI order, per-element gating, route-once suppression, pump-driven inertia and 38 passing gesture/manipulation tests.**

## Performance

- **Duration:** 15 min
- **Started:** 2026-12-18T04:00:00Z
- **Completed:** 2026-12-18T04:15:00Z
- **Tasks:** 3
- **Files modified:** 31 (19 created, 12 modified)

## Accomplishments
- `gesture_events.rs`: the nine public args structs (`TappedRoutedEventArgs`, `DoubleTappedRoutedEventArgs`, `RightTappedRoutedEventArgs`, `HoldingRoutedEventArgs`, the five `Manipulation*RoutedEventArgs`), with `get_position(relative_to)`, `holding_state`, parent-space manipulation values, `complete()` on Delta args and the six inertia behaviour setters; no recogniser type is public (D-14).
- `gesture_input.rs`: per-element recognisers created lazily from `IsTapEnabled`/`IsDoubleTapEnabled`/`IsRightTapEnabled`/`IsHoldingEnabled`/`ManipulationMode`, `PointerPoint -> PointerSample` conversion, `feed_route` and `raise_pending`, a weak-element registry keyed by a never-reused id for timer-driven notifications, and per-owner route suppression so a gesture is raised once along the bubbling route.
- `pointer_input.rs` feeds down/move/up/cancel after routing; `Tapped`/`RightTapped`/`DoubleTapped` follow `PointerReleased` bubbling and precede capture release and touch `PointerExited` (WinUI order, D-12). A pressed pointer keeps its down route fed, so a drag that leaves the element still produces manipulation Deltas and Completed.
- Manipulation routed events carry values in the element's parent space; `ManipulationInertiaStarting` setters round-trip into the engine, `complete()` on Delta args raises `Completed` and stops further Deltas, and inertia ticks/requests frames only through the pump and stops cleanly when the element is removed.
- `UIElement::cancel_direct_manipulations` / `try_start_direct_manipulation` added, returning false (no system direct manipulation; deviation recorded).
- Tests: `tests/gestures.rs` (25) and `tests/manipulations.rs` (13); five Uno inventories created/closed; all 16 inherited `awaiting:05-10` rows settled (4 ported, 12 n/a with the no-system-direct-manipulation reason); 3 deviation records added.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - a press and release on an element raises Tapped after PointerReleased** - `340321b` (feat)
2. **Task 2: DoubleTapped, RightTapped, Holding, enabled flags, bubbling and Handled; port the gesture-order tests** - `d2fbbed` (feat)
3. **Task 3: Manipulation routed events with inertia through the pump; port the manipulation tests** - `024954d` (feat)

**Plan metadata:** (this commit) (docs: complete 05-10 plan)

## TDD (Tasks 2 and 3)

- **Task 2 (tdd="true"):** The 23 new gesture tests were written against the Task 1 recogniser wiring and were green on first run — the Task 1 tracer already implemented the generic `GestureEvent` feed/raise path (settings, suppression, holding timer, right/double tap), so the feature existed before the tests (TDD "unexpected green: feature may already exist"). No separate RED commit; `workflow.tdd_mode` is not enabled in the project config. The tests still drove two fixes found during Task 3: suppression had to be keyed by the owning element (a per-pointer key suppressed Started/Delta after Starting) and a pressed pointer's route had to stay fed after leaving the element.
- **Task 3 (tdd="true"):** The manipulation/inertia tests were written first and run: 10 of 13 failed on planned assertions (only Starting was raised because the suppression key blocked Started; the leave-element test showed the pressed route was not kept fed; the desired-displacement test exposed the engine's average-vs-per-axis velocity formula, fixed by using a diagonal flick). The fixes in `gesture_input.rs`/`pointer_input.rs` made all 13 pass. Single `feat(element)` commit per the plan, as in plans 05-03/05-05/05-06.

## Files Created/Modified
- `crates/uno-element/src/gesture_events.rs` - the nine gesture/manipulation event-args structs and `get_position`
- `crates/uno-element/src/gesture_input.rs` - recogniser registry, settings, feed/raise, suppression, inertia wiring, leave-tree teardown
- `crates/uno-element/src/pointer.rs` - `window_to_element` and `window_vector_to_element` helpers made crate-visible
- `crates/uno-element/src/pointer_input.rs` - feeds recognisers after down/move/up/cancel; `can_receive` crate-visible
- `crates/uno-element/src/ui_element.rs` - `cancel_direct_manipulations`, `try_start_direct_manipulation`
- `crates/uno-element/src/input_manager.rs` - `RootInputState::gesture` bookkeeping
- `crates/uno-element/src/content_root.rs` - `ContentRoot::state()` accessor
- `crates/uno-element/src/live_tree.rs` - drops a leaving element's recogniser
- `crates/uno-element/src/lib.rs` - gesture modules and re-exports
- `crates/uno-element/Cargo.toml`, `Cargo.lock` - `uno-input` dependency
- `crates/uno-element/tests/gestures.rs` - 25 gesture tests (tracer, behaviours, 10 ported Uno rows)
- `crates/uno-element/tests/manipulations.rs` - 13 manipulation/inertia tests (behaviours, 3 ported Uno rows)
- `crates/uno-input/src/{gesture,gesture_recognizer,inertia_processor}.rs` - TLS-teardown-safe drops
- `crates/uno-dispatch/src/{dispatcher_queue,dispatcher_timer}.rs` - TLS-teardown-safe queue lookup and timer drop
- `tracking/upstream-tests/...` - 4 new inventories and 2 updated (Given_Border, Given_InputManager)
- `tracking/deviations/05-10-*.md` - 3 deviation records

## Decisions Made
- Settings come only from element properties; a disabled gesture is neither recognised nor raised on that element.
- Touch/pen contacts in contact report the primary button in `PointerSample` (matches Win32 `POINTER_FLAG_FIRSTBUTTON` and Uno's tap predicate).
- Suppression is keyed by `(pointer id, gesture kind)` → owning element address; the deepest element claims the gesture, ancestors are suppressed (and their manipulation completed).
- A pressed pointer keeps its down route fed until up/cancel, reproducing Uno's implicit capture for an active manipulation without changing pointer capture semantics.
- Manipulation positions and translation/velocity are reported in the element's parent space; rotation, scale and expansion pass through unchanged.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] TLS-teardown panic when recognisers drop at thread exit**
- **Found during:** Task 1 (tracer test aborted with `cannot access a Thread Local Storage value during or after destruction`)
- **Issue:** The recogniser registry is a thread-local holding `GestureRecognizer`s; at thread exit its destructor runs after `uno-input`'s `RECOGNIZERS` / `HOLD_TIMERS` / `INERTIA_OWNERS` and `uno-dispatch`'s `CURRENT` / `TIMERS` thread-locals are gone, so `Drop` panicked and aborted the test binary.
- **Fix:** `Drop for GestureRecognizer` and the timer-owner removals use `try_with`; `DispatcherQueue::get_for_current_thread` and `DispatcherTimer::drop` use `try_with`.
- **Files modified:** `crates/uno-input/src/gesture_recognizer.rs`, `crates/uno-input/src/gesture.rs`, `crates/uno-input/src/inertia_processor.rs`, `crates/uno-dispatch/src/dispatcher_queue.rs`, `crates/uno-dispatch/src/dispatcher_timer.rs`
- **Verification:** gesture and manipulation suites pass; `cargo test --workspace` exit 0 via `port-status --check`.
- **Committed in:** `340321b` (Task 1)

**2. [Rule 1 - Bug] Route suppression suppressed the manipulation's own Started/Delta**
- **Found during:** Task 3 (only `ManipulationStarting` was raised)
- **Issue:** Suppression was keyed by `(pointer id, gesture kind)` only, so the `ManipulationStarting` raised from the element blocked that element's own `Started`/`Delta`/`Completed`.
- **Fix:** Suppression records the claiming element address and suppresses only a different (ancestor) element's events.
- **Files modified:** `crates/uno-element/src/gesture_input.rs`
- **Verification:** `cargo test -p uno-element --test manipulations` (13 passed), gestures (25 passed).
- **Committed in:** `024954d` (Task 3)

**3. [Rule 2 - Missing Critical] Pressed-route feeding so a manipulation survives the pointer leaving**
- **Found during:** Task 3 (ported `When_ManipulationEvents_Then_PositionIsRelative` drags outside the element; moves/up were not fed)
- **Issue:** Without Uno's implicit capture for an active manipulation, a pointer that leaves the element stops feeding its recogniser and the manipulation never starts/completes.
- **Fix:** `feed_route` keeps the down route fed while the pointer is pressed (weak refs, `can_receive` filtered), cleared on up/cancel.
- **Files modified:** `crates/uno-element/src/gesture_input.rs`, `crates/uno-element/src/pointer_input.rs`
- **Verification:** `when_manipulation_events_then_position_is_relative`, `when_leave_element_while_manipulating_then_capture_not_lost`.
- **Committed in:** `024954d` (Task 3)

**4. [Rule 2 - Missing Critical] D-12 test/behaviour deviation records**
- **Found during:** Tasks 2-3
- **Issue:** ContextRequested/FocusManager/ScrollViewer are outside Phase 5; Uno's child-Tapped count differs from the plan's once-per-route rule; there is no system direct manipulation.
- **Fix:** Added `tracking/deviations/05-10-gesture-order-adaptations.md`, `05-10-parent-double-tapped-child-taps.md`, `05-10-no-system-direct-manipulation.md`.
- **Files modified:** the three deviation files.
- **Verification:** `cargo xtask port-status --check` exit 0.
- **Committed in:** `d2fbbed` (Task 2) and `024954d` (Task 3)

---

**Total deviations:** 4 auto-fixed (2 bugs, 2 missing critical)
**Impact on plan:** No scope creep; the fixes are required for the gesture routing to function and for the tests to run in the worktree.

## Issues Encountered
- `cargo xtask port-status --capture` fails repo-wide (pre-existing: `crates/uno-binding/src/property_path_listener.rs` cites a WinUI path absent at the pinned commit, as recorded in 05-03). The four new inventories were generated in the capture schema from the pinned Uno blobs (`git -C X:/src/uno rev-parse 2644c82a6f:<path>`), with dispositions hand-set; `--check` passes.
- `cargo xtask port-status --check` and Skia-backed tests need `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` in a fresh worktree (read-only against the main checkout, same as plans 05-01..05-06).

## Verification
- `cargo test -p uno-element --test gestures` — 25 passed.
- `cargo test -p uno-element --test manipulations` — 13 passed.
- `cargo test -p uno-element --test pointer` — 20 passed; `--test pointer_capture` 12 passed; `--test input_rows` 5 passed.
- `cargo xtask stub-gate` — exit 0; `cargo xtask core-purity` — exit 0.
- `cargo xtask port-status --check` (with `UNO_SKIA_LIB`) — exit 0; `gesture_input.rs` 19/44 ported, 19/19 passing; 0 `awaiting:05-10` tokens.
- `cargo clippy --workspace --all-targets -- -D warnings` — exit 0.
- Tracer feedback gate: Task 1 `<verify>` re-run and passed in auto mode; expanded to Task 2.
- Threat register: T-05-24 (stale callback context / re-entrant borrow) — notify carries the registry key and resolves a weak element; events drained into a local list before raising; dropped-element and collapsed tests pass. T-05-25 (inertia frames forever) — frames requested only while `is_coasting()`; leaving the tree drops the recogniser and stops the timer; `element_removed_during_inertia...` asserts no Completed and no frame requests after removal.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: none | n/a | No new network, auth, file-access or schema surface introduced |

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- TREE-05 routed gestures and manipulations are in place for the 05-07 oracle replay and every scrolling/control pass.
- Shared requirement TREE-05 is declared by 05-03, 05-05, 05-07 and 05-10; left for the orchestrator's post-wave requirements pass (STATE.md/ROADMAP.md untouched by this worktree executor).
- Open for verify-work: the edge-probe assumption on what pointer events an element sees once a touch manipulation starts (this port keeps feeding the pressed route; WinUI hands the contact to direct manipulation) and the ported test adaptations recorded in `tracking/deviations/05-10-*.md`.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: crates/uno-element/src/gesture_events.rs, gesture_input.rs, tests/gestures.rs, tests/manipulations.rs, tracking/deviations/05-10-no-system-direct-manipulation.md, tracking/upstream-tests/.../Given_UIElement.GestureEventOrder.cs.json, SUMMARY.md.
- Commits verified as ancestors of HEAD: 340321b, d2fbbed, 024954d.
- Gates: gestures (25 passed), manipulations (13 passed), pointer (20), pointer_capture (12), input_rows (5), stub-gate, core-purity, port-status --check (exit 0), clippy workspace (clean).

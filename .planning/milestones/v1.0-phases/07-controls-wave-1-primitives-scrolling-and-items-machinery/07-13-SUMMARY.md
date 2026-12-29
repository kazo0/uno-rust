---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 13
subsystem: uno-element input / direct manipulation
status: complete
tags: [direct-manipulation, inertia, scroll-chaining, LAYT-05]
requires: [07-10, 07-20]
provides:
  - DirectManipulationHandlerFns, DmHandlerId, register/unregister_direct_manipulation_handler
  - DirectManipulation state machine and DirectManipulationCollection
  - pre-routing contact offer and pointer-steal in window_input
  - UIElement::cancel_direct_manipulations wired to the managed layer
  - deviation 07-13-managed-direct-manipulation-follows-uno.md
affects: [07-06, 07-25]
tech-stack:
  added: []
  patterns:
    - "fn-pointer + usize ctx handler table in a thread-local registry, Weak element refs, never-reused ids"
    - "per-root DirectManipulationCollection inside RootInputState, recogniser notify -> DispatcherQueue work item"
key-files:
  created:
    - crates/uno-element/src/direct_manipulation.rs
    - crates/uno-element/src/direct_manipulation/direct_manipulation_collection.rs
    - crates/uno-element/tests/direct_manipulation.rs
    - tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md
  modified:
    - crates/uno-element/src/input_manager.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/lib.rs
key-decisions:
  - "Handler callbacks are the four fn pointers in DirectManipulationHandlerFns; on_delta returns the unconsumed remainder so the next ancestor handler consumes it"
  - "on_starting runs before the recogniser is created so the handler modes configure its GestureSettings (the Rust recogniser captures settings when the manipulation is created)"
  - "A new press force-completes inertial manipulations sharing a claimed handler (Uno CompleteInertialForHandler) instead of resuming them"
  - "Stealing the pointer raises PointerCanceled on the capture owner/hit element, releases capture (PointerCaptureLost) and drops routed pointer state"
  - "UIElement::cancel_direct_manipulations ports Uno's axis-aware ConflictsWithRequester using the manipulation's claimed modes"
requirements-completed: [LAYT-05]
metrics:
  duration: ~55m
  completed: 2026-12-19
estimate:
  tokens: 100000
actuals:
  tokens: 17822
  tasks: 3
  commits: 3
plan_head_before: 5539108288ea416a731e710dccb312a7002a69cc
plan_head_after: edf8f36c013f16c9ae2df6745ff140729736ac32
coverage:
  - deliverable: "Registered handler is offered a pressed contact before routed dispatch and receives a 50 px delta"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/direct_manipulation.rs#handler_claims_contact_and_receives_delta
        status: pass
  - deliverable: "Fling release coasts to completion on pump time with inertial deltas and frame requests"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/direct_manipulation.rs#fling_release_coasts_to_completion_on_pump_time
        status: pass
  - deliverable: "A second press cancels running inertia"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/direct_manipulation.rs#second_press_cancels_running_inertia
        status: pass
  - deliverable: "Inner handler's unconsumed delta remainder passes to the outer handler"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/direct_manipulation.rs#inner_handler_remainder_passes_to_outer_handler
        status: pass
  - deliverable: "UIElement::cancel_direct_manipulations cancels a registered managed manipulation"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/direct_manipulation.rs#cancel_direct_manipulations_cancels_registered_manipulation
        status: pass
  - deliverable: "Routed pointer contract while a DM owns the contact (PointerCanceled/PointerCaptureLost, no moves/release)"
    human_judgment: false
    verification:
      - kind: test
        ref: crates/uno-element/tests/direct_manipulation.rs#routed_pointer_canceled_and_capture_lost_when_manipulation_starts
        status: pass
      - kind: test
        ref: crates/uno-element/tests/direct_manipulation.rs#routed_events_continue_while_manipulation_is_preparing
        status: pass
---

# Phase 07 Plan 13: Managed Direct Manipulation Summary

Uno's in-process direct-manipulation layer (`IDirectManipulationHandler`, `DirectManipulation`, `DirectManipulationCollection`, `InputManager.Pointers.ManagedDirectManip`) now runs inside `window_input`: a registered handler is offered a pressed contact before routed pointer dispatch, claims it with `ManipulationModes`, receives deltas with remainder handoff up the ancestor chain, coasts on the Phase 5 pump-time inertia processor, and cancels through `UIElement::cancel_direct_manipulations`.

## Tasks

| Task | Name | Commit |
|------|------|--------|
| 1 (tracer) | Tracer — one registered handler claims a touch contact through window_input and receives a delta | 77a62f5 |
| 2 | Inertia, completion, cancellation and handler-to-handler inertia handoff | d5d557e |
| 3 | Deviation record and routed-event coexistence | edf8f36 |

Tracer gate: after Task 1, `<verify>` was re-run before Task 2 and passed (auto mode active; automated-only verify) — expanded to Task 2.

## Accomplishments

- Ported `IDirectManipulationHandler` as `DirectManipulationHandlerFns` (`on_starting`, `on_delta`, `on_inertia_starting`, `on_completed`, each `(ctx: usize, ...)`) in a thread-local registry keyed by never-reused ids with `Weak` element references and snapshot-before-callback dispatch.
- Added `register_direct_manipulation_handler` / `unregister_direct_manipulation_handler` in `input_manager.rs`; `window_input` offers a pressed contact to handlers on the hit element and its ancestors (innermost first) before `pointer_input::process_pointer`, and once the manipulation starts the pointer is stolen (Uno `CancelPointer`: `PointerCanceled` on the capture owner/hit element, capture release with `PointerCaptureLost`, routed moves and release suppressed).
- Ported the `DirectManipulation` state machine (Preparing/Interacting/Inertial/Cancelled/Completed) driven by a private Phase 5 `GestureRecognizer` configured from the claimed modes (`reports_unquantized_deltas = true`), and the `DirectManipulationCollection` child module (`scavenge`, `get`, `take`, `add`, `complete_inertial_for_handler`).
- Release with velocity starts the Phase 5 `InertiaProcessor` on its 30 Hz pump-time `DispatcherTimer`; inertial events are drained through a `DispatcherQueue` work item, frames are requested through `uno_host::services::request_frame` while coasting, and a new press force-completes inertial manipulations sharing a claimed handler.
- Non-inertial deltas flow inner-to-outer: each handler returns the remainder it did not consume, which the next registered ancestor handler receives; `on_inertia_starting` passes `is_handled` so the first claimer owns the inertia.
- `UIElement::cancel_direct_manipulations` now cancels managed manipulations owned by the element or an ancestor when they conflict with its `ManipulationMode` (Uno's axis-aware `ConflictsWithRequester`).
- Recorded the Uno-sourced seam against WinUI's system `DirectManipulation` in `tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md` and pinned the routed pointer contract with two tests.

## Verification

- `cargo test -p uno-element --test direct_manipulation` — 7 passed
- `cargo test -p uno-element --test manipulations` — 13 passed
- `cargo test -p uno-element --test pointer_capture` — 12 passed
- `cargo test -p uno-element` — full suite, 0 failures
- `cargo clippy -p uno-element --all-targets -- -D warnings` — clean
- `cargo xtask stub-gate`, `cargo xtask core-purity` — exit 0
- Acceptance greps: `register_direct_manipulation_handler` in `input_manager.rs` (2), `IDirectManipulationHandler.cs` in `direct_manipulation.rs` (1), `pub mod direct_manipulation;` in `lib.rs` (1), `-- --list` lists 7 tests.

## Deviations from Plan

1. **[Rule 1 - API shape] No `InputManager` struct.** The codebase has no `InputManager` type; the input manager is module functions over `ContentRoot`. `register_direct_manipulation_handler` / `unregister_direct_manipulation_handler` are module-level functions in `input_manager.rs` (re-exported from `lib.rs`), matching the rest of the crate.
2. **[Rule 1 - Recogniser settings] `on_starting` runs before the recogniser is created.** The Rust `GestureRecognizer` captures `GestureSettings` when the manipulation is created on `process_down_event` (unlike Uno's `ManipulationStarting` event handler setting `args.Settings` synchronously), so handlers are offered the contact first, their modes configure the recogniser, and the down sample is then fed.
3. **[Rule 1 - Four-callback seam] No `on_started` / `on_inertia_interrupted` / `CanAddPointerAt`.** The plan fixes the handler table to four function pointers. A new press therefore cancels running inertia by force-completing inertial manipulations sharing a claimed handler (`CompleteInertialForHandler`) rather than resuming the manipulation under the finger. `ManipulationStarted`'s initial travel is not replayed as a delta, matching Uno's recogniser (`#20473`) and the Phase 5 port.
4. **[Rule 1 - Collection subset] `DirectManipulationCollection` implements the used subset.** `scavenge`, `get`, `take`, `add`, `complete_inertial_for_handler`, `instances_mut` are ported; unused Uno members (`of_type`, `clear_for_fatal_error`) were left out to keep `-D warnings` clean.
5. **[Rule 1 - `on_delta` remainder] `on_delta` returns the unconsumed remainder** rather than Uno's `ref ManipulationDelta unhandledDelta`; semantics are identical (the next ancestor handler receives the remainder).

## Known limitations (ponytail)

- A handler that calls `UIElement::cancel_direct_manipulations` from inside an `on_delta`/`on_completed` callback does not cancel the manipulation currently checked out of the collection; the intended call sites are press-time (as in Uno).
- Multi-touch resume of an inertial manipulation is not implemented (the four-callback seam has no `CanAddPointerAt`).
- Handlers are snapshotted at press time; registering a new handler mid-manipulation does not join it.

## Threat Flags

None — the layer adds no new trust boundary beyond host input through `window_input` (T-07-18 mitigated by `InputEvent::validate`, snapshot dispatch, `Weak` refs and never-reused ids).

## Self-Check: PASSED

- Files exist: crates/uno-element/src/direct_manipulation.rs, crates/uno-element/src/direct_manipulation/direct_manipulation_collection.rs, crates/uno-element/tests/direct_manipulation.rs, tracking/deviations/07-13-managed-direct-manipulation-follows-uno.md
- Commits 77a62f5, d5d557e, edf8f36 are ancestors of HEAD (measured `git rev-list --count 5539108..HEAD` = 3)

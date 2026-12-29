---
phase: 05-input-focus-gestures-and-popups
plan: 02
subsystem: host-contract
tags: [input-event, host-services, routed-event-payload, api-model, abi-05, tree-04]
requires:
  - phase: 02-object-model-and-api-model
    provides: API model generator, ids.lock append-only IDs, RoutedEventArgs handler list
  - phase: 03-layout-composition-text-and-first-pixels
    provides: uno-host pump contract (Dispatcher, HostCallbacks), headless and Win32 hosts
provides:
  - uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind, CompositionClause, InputError} and UNO_INPUT_* constants
  - uno_host::services::{HostServices, HOST_SERVICES_ABI_VERSION, install, uninstall, request_frame, set_cursor, set_pointer_capture, set_ime_state, hover_time_ms}
  - RoutedEventArgs::{set_payload, payload, payload_mut, take_payload}
  - Model types Microsoft.UI.Input.{PointerPoint, PointerPointProperties, PointerUpdateKind, InputCursor, InputSystemCursor, InputSystemCursorShape}, input collections and UIElement.ProtectedCursor
  - uno-host as a normal dependency of uno-element
affects: [05-input-focus-gestures-and-popups, 06-app-lifecycle, 08-controls]
actuals:
  tokens: 27833
  tasks: 2
  commits: 2
  plan_head_before: 1807cfd5d622f9a03c6dd3e2ca207caa2124902c
  plan_head_after: b24cd85aba780c5def5d988a8ed54c21dd9beab6
tech-stack:
  added: []
  patterns:
    - "Platform-neutral input event with borrowed slices and a typed validate() at the host boundary"
    - "Append-only #[repr(C)] HostServices vtable with size/abi_version, thread-local Cell, copy-before-call"
    - "Type-erased Box<dyn Any> payload slot on RoutedEventArgs for event-args defined in uno-element"
key-files:
  created:
    - crates/uno-host/src/input_event.rs
    - crates/uno-host/src/services.rs
  modified:
    - crates/uno-host/src/lib.rs
    - crates/uno-props/src/events.rs
    - crates/uno-element/Cargo.toml
    - api/sources/overrides.json
    - api/model/uno-api.json
    - api/model/ids.lock
    - bindings/c/uno.h
    - crates/uno-meta/src/generated.rs
key-decisions:
  - "InputEvent borrows text and clause slices and validates UTF-16 caret/clause ranges, non-finite values and scale-changed scale; the C wire mirror stays in uno-capi (05-08)"
  - "HostServices accepts a larger table (tail ignored) when abi_version == 1 and rejects a smaller-than-first-version table or any other major version"
  - "RoutedEventArgs stores Option<Box<dyn Any>> (the struct is not Clone); wrong-type reads return None"
  - "PointerPoint FrameId/PointerId use i32 and Timestamp uses i64 to match the model's unsigned-free primitive set and Pointer.PointerId precedent"
  - "The three input collection types already referenced by UIElement.KeyboardAccelerators, UIElement.PointerCaptures and InputScope.Names were added as sealed classes; IPointerPointTransform is only referenced, not added"
requirements-completed: [ABI-05, TREE-04]
coverage:
  - id: D1
    description: "Platform-neutral InputEvent vocabulary with wire discriminants, flag constants and validate() rejecting malformed events"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "cargo test -p uno-host (input_event::tests)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Append-only HostServices table with size/version install checks and no-op-safe call wrappers, hover_time_ms defaulting to 400"
    requirement: ABI-05
    verification:
      - kind: unit
        ref: "cargo test -p uno-host (services::tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "RoutedEventArgs type-erased payload slot (set_payload, payload, payload_mut, take_payload)"
    requirement: TREE-04
    verification:
      - kind: unit
        ref: "cargo test -p uno-props --lib events::tests"
        status: pass
    human_judgment: false
  - id: D4
    description: "API model gains PointerPoint, PointerPointProperties, PointerUpdateKind, InputCursor, InputSystemCursor, InputSystemCursorShape, the three input collections and UIElement.ProtectedCursor, with append-only ids and regenerated bindings"
    requirement: ABI-05
    verification:
      - kind: other
        ref: "cargo run -p api-gen -- check && cargo test -p uno-meta && cargo test -p api-gen"
        status: pass
    human_judgment: false
metrics:
  duration: 4 min
  completed: 2026-12-18
  status: complete
---

# Phase 5 Plan 2: Input Seams Summary

**Platform-neutral InputEvent with boundary validation, append-only HostServices table, RoutedEventArgs payload slot, and the missing PointerPoint/cursor API-model types**

## Performance

- **Duration:** 4 min
- **Started:** 2026-12-18T03:14:40Z
- **Completed:** 2026-12-18T03:19:06Z
- **Tasks:** 2
- **Files modified:** 10

## Accomplishments
- `uno-host` gains the platform-neutral `InputEvent<'a>` vocabulary (20 `InputKind` discriminants, flag constants, `PointerDeviceKind`, `CompositionClause`) with `validate()` rejecting non-finite values, non-positive scale on `ScaleChanged`, and UTF-16 caret/clause ranges past the text.
- `uno-host` gains the append-only `#[repr(C)]` `HostServices` table with `install`/`uninstall`, size and major-version checks, no-op-safe wrappers, and `hover_time_ms()` defaulting to 400 ms.
- `RoutedEventArgs` gains a type-erased `Box<dyn Any>` payload slot so `uno-element` event-args travel the routed-event route with no new handler signature.
- API model gains the input types the UIElement events need, with append-only `ids.lock` (71 lines added, 0 removed) and regenerated model, C header and Rust tables.
- `uno-host` is now a normal dependency of `uno-element`; no new external crates.

## Task Commits

1. **Task 1: Tracer - InputEvent, HostServices and the routed-event payload slot** - `f08a094` (feat)
2. **Task 2: Add the missing public input types to the API model and regenerate** - `b24cd85` (feat)

**Plan metadata:** SUMMARY commit follows this file (docs: complete 05-02 plan)

## Files Created/Modified
- `crates/uno-host/src/input_event.rs` - `InputEvent`, `InputKind`, `PointerDeviceKind`, `CompositionClause`, `InputError`, constants and unit tests
- `crates/uno-host/src/services.rs` - `HostServices`, `ServicesError`, `install`/`uninstall`, wrappers, `hover_time_ms` and unit tests
- `crates/uno-host/src/lib.rs` - module declarations and crate doc note
- `crates/uno-props/src/events.rs` - payload slot methods and unit tests
- `crates/uno-element/Cargo.toml` - `uno-host` moved from dev-dependencies to dependencies
- `api/sources/overrides.json` - 9 `add_type` patches and 1 `set_member` (`UIElement.ProtectedCursor`) patch
- `api/model/uno-api.json` - regenerated model with new types and resolved property types
- `api/model/ids.lock` - append-only new type/member IDs (71 added, 0 removed)
- `bindings/c/uno.h` - regenerated C header constants
- `crates/uno-meta/src/generated.rs` - regenerated Rust id tables

## Decisions Made
- `InputEvent` borrows `text` and `clauses` as slices; the C wire struct stays in `uno-capi` (plan 05-08).
- `HostServices` accepts larger tables (tail ignored) at `abi_version == 1`; rejects smaller-than-first-version tables and other major versions.
- Payload slot uses `Option<Box<dyn Any>>` because `RoutedEventArgs` is not `Clone`; wrong-type reads return `None`.
- `PointerPoint` uses `i32` for `FrameId`/`PointerId` and `i64` for `Timestamp` (model has no unsigned primitives; matches `Pointer.PointerId` `i32`).
- The three input collections referenced by existing model members were added as sealed classes; `IPointerPointTransform` is referenced only, not added.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None. Tracer feedback gate (Task 1, auto mode): `<verify>` re-run end-to-end and passed before Task 2 — tracer verified end-to-end, expanding.

## Verification Results
- `cargo test -p uno-host` - 20 passed
- `cargo test -p uno-props` - 57 unit + 1 integration passed (payload tests included)
- `cargo build -p uno-element` - pass
- `cargo xtask core-purity` - pass
- `cargo clippy -p uno-host -p uno-props --all-targets -- -D warnings` - pass
- `cargo run -p api-gen -- check` - pass
- `cargo test -p uno-meta` - 12 passed
- `cargo test -p api-gen` - 22 passed
- `cargo build --workspace` - pass
- `cargo clippy --workspace --all-targets -- -D warnings` - pass
- `git diff --numstat api/model/ids.lock` - 71 added, 0 deleted

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Input vocabulary, HostServices table, payload slot and API-model types are in place for the rest of Phase 5; later plans can build pointer routing, focus, IME and popups on these seams.
- Note for 05-08: `HostServices` size/abi_version rule is documented in `services.rs`; the C mirror must set `size` to the first-version size and `abi_version` to 1.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

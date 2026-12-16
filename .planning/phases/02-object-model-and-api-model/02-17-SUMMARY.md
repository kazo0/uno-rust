---
phase: 02-object-model-and-api-model
plan: "17"
subsystem: object-model
tags: [uno-props, uno-element, uno-capi, tree-01, objm-09, validation, cycle-check, gap-closure]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-12"
    provides: ContentControl/UserControl Content hooks, UIElementCollection parent management
  - phase: 02-object-model-and-api-model
    plan: "02-09"
    provides: sparse property store, ClassVTable hooks, PropertyError
  - phase: 02-object-model-and-api-model
    plan: "02-14"
    provides: C ABI exports, status mapping, C harness

provides:
  - crates/uno-props/src/class_vtable.rs — ValidateSetFn and ClassVTable::validate_set slot
  - crates/uno-props/src/property_system.rs — class validate_set hook called before every base-level and animated write
  - crates/uno-props/src/dependency_property.rs — PropertyError::AlreadyParented and PropertyError::Cycle
  - crates/uno-element/src/content_control.rs — validate_content shared by ContentControl and UserControl
  - crates/uno-element/src/ui_element.rs — is_self_or_ancestor shared by content validation and collection cycle check
  - crates/uno-element/src/ui_element_collection.rs — owner-guarded removals; clear returns Result with the live-owner dispatcher check
  - crates/uno-capi/src/status.rs — AlreadyParented/Cycle map to UNO_ERR_INVALID_ARGUMENT
  - crates/uno-element/tests/tree.rs — content self/ancestor/already-parented/same-element/layout-loop and owner-guard tests
  - crates/uno-element/tests/loaded_order.rs — live clear without a dispatcher queue test
  - crates/uno-capi/tests/capi.rs — uno_set_object(cc, Content, cc) returns UNO_ERR_INVALID_ARGUMENT

affects: [02-19, phase-4]

actuals:
  tokens: 9413    # chars/4 over the realized diff (37,654 chars)
  tasks: 2
  commits: 2      # measured: git rev-list --count 81c84e515b4eeaee32b1fd5036c519a3a5d5cdb2..244a22675d353505840c604b0f4c1ee242e44048
plan_head_before: 81c84e515b4eeaee32b1fd5036c519a3a5d5cdb2
plan_head_after: 244a22675d353505840c604b0f4c1ee242e44048

tech-stack:
  added: []
  patterns:
    - "Pre-mutation class validation via ClassVTable::validate_set, called from check_writable and set_animated_value before the store update; Err refuses the write and fires nothing"
    - "is_self_or_ancestor shared by Content validation and UIElementCollection::check_child (CDOCollection::CycleCheck)"
    - "Collection removals detach a child only when its parent link names the collection's owner"

key-files:
  created: []
  modified:
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/dependency_property.rs
    - crates/uno-props/src/solid_color_brush.rs
    - crates/uno-props/tests/attached.rs
    - crates/uno-props/tests/precedence.rs
    - crates/uno-props/tests/reentrancy.rs
    - crates/uno-props/tests/store.rs
    - crates/uno-element/src/content_control.rs
    - crates/uno-element/src/user_control.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/src/canvas.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/dependency_object_collection.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/item_collection.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/tests/tree.rs
    - crates/uno-element/tests/loaded_order.rs
    - crates/uno-capi/src/status.rs
    - crates/uno-capi/tests/capi.rs

key-decisions:
  - "New PropertyError variants map to the existing UNO_ERR_INVALID_ARGUMENT with a distinct last-error message, so bindings/c/*.h is unchanged and capi-header-check stays green"
  - "Validation runs in a new ClassVTable::validate_set slot called before the store mutation, never in on_property_changed (which runs after the write and cannot refuse it)"
  - "Template-bound content (WinUI AddLogicalChild's exception) is unreachable before TemplateBinding; every write is validated until Phase 4"

requirements-completed: [TREE-01, OBJM-09]

coverage:
  - id: D1
    description: "ContentControl/UserControl refuse self, ancestor and already-parented Content before the store mutation (TREE-01, OBJM-09)"
    requirement: "TREE-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#content_control_rejects_itself_as_content"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#content_control_rejects_an_ancestor_as_content"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#user_control_rejects_itself_and_an_ancestor_as_content"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#content_rejects_an_element_already_in_a_panel"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#content_set_again_to_the_same_element_succeeds"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#content_cycle_through_panel_children_is_rejected"
        status: pass
    human_judgment: false
  - id: D2
    description: "The same refusal is reachable from C: uno_set_object(cc, Content, cc) returns UNO_ERR_INVALID_ARGUMENT and does not hang"
    requirement: "OBJM-09"
    verification:
      - kind: unit
        ref: "crates/uno-capi/tests/capi.rs#set_object_content_to_itself_returns_invalid_argument"
        status: pass
    human_judgment: false
  - id: D3
    description: "UIElementCollection removals clear a parent link only when they own it; clear checks the live-owner dispatcher before mutating"
    requirement: "TREE-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#collection_removal_clears_parent_only_when_owner"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/loaded_order.rs#live_clear_without_a_dispatcher_queue_returns_an_error"
        status: pass
    human_judgment: false

# Metrics
duration: 2 min
completed: 2026-12-16
status: complete
---

# Phase 02 Plan 17: Content parent validation and owner-guarded collection removals Summary

**Pre-mutation `ClassVTable::validate_set` refuses self, ancestor and already-parented Content in Rust and through the C ABI; collection removals only clear parent links they own**

## Performance

- **Duration:** 2 min
- **Started:** 2026-12-16T15:34:30Z
- **Completed:** 2026-12-16T15:36:46Z
- **Tasks:** 2
- **Files modified:** 23

## Accomplishments
- Added `ValidateSetFn` / `ClassVTable::validate_set` and called it from `check_writable` and `set_animated_value` before the store update; added `PropertyError::AlreadyParented` and `PropertyError::Cycle`, both mapped to `UNO_ERR_INVALID_ARGUMENT` with no C header change.
- `ContentControl` and `UserControl` now validate `Content` through shared `validate_content` + `is_self_or_ancestor`, mirroring WinUI `CFrameworkElement::AddLogicalChild`: self, ancestor and already-parented UIElement content is refused before mutation; re-setting the same element, a string or null still succeeds.
- `UIElementCollection::remove_at`, `remove_at_end`, `clear` and `replace_all` clear a removed child's parent link only when it names the collection's owner; `clear` now returns `Result` and checks the live-owner dispatcher queue before mutating (REVIEW WR-10).
- Added 9 regression tests (7 in tree.rs, 1 in loaded_order.rs, 1 in capi.rs), including the Uno `When_LayoutLoop` cycle scenario.

## Task Commits

1. **Task 1: Tracer - ContentControl refuses itself as Content through a pre-mutation validate_set slot, end to end from C** - `2a81968` (fix)
2. **Task 2: Ancestor, already-parented and UserControl cases; owner-guarded collection removals; clear dispatcher check** - `244a226` (fix)

**Plan metadata:** (docs commit follows)

## Files Created/Modified
- `crates/uno-props/src/class_vtable.rs` - `ValidateSetFn`, `ClassVTable::validate_set` slot
- `crates/uno-props/src/property_system.rs` - `validate_class` helper called from `check_writable` and `set_animated_value`
- `crates/uno-props/src/dependency_property.rs` - `PropertyError::AlreadyParented`, `PropertyError::Cycle` and Display strings
- `crates/uno-element/src/ui_element.rs` - `is_self_or_ancestor`
- `crates/uno-element/src/content_control.rs` - `validate_content`, `content_control_validate_set`, doc update
- `crates/uno-element/src/user_control.rs` - `user_control_validate_set`
- `crates/uno-element/src/ui_element_collection.rs` - `detach_child`, owner-guarded removals, `clear -> Result`, `check_child` uses `is_self_or_ancestor`
- `crates/uno-capi/src/status.rs` - `AlreadyParented`/`Cycle` -> `UNO_ERR_INVALID_ARGUMENT`
- `crates/uno-element/tests/tree.rs` - 7 content/collection regression tests
- `crates/uno-element/tests/loaded_order.rs` - `live_clear_without_a_dispatcher_queue_returns_an_error`
- `crates/uno-capi/tests/capi.rs` - `set_object_content_to_itself_returns_invalid_argument`
- 12 `ClassVTable` literal files plus 4 uno-props test files - `validate_set: None` field addition

## Decisions Made
- New errors reuse `UNO_ERR_INVALID_ARGUMENT` with distinct `uno_last_error` messages rather than adding status codes, keeping `bindings/c/*.h` unchanged.
- Validation is a pre-mutation `validate_set` vtable hook, never in `on_property_changed` (which runs after the store write).
- Template-bound content (WinUI's `AddLogicalChild` exception) stays unhandled until TemplateBinding arrives in Phase 4.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
- Task 2's `clear` signature change and the new tests that call `.unwrap()` required updating `clear`'s signature before the tests could compile; the owner-guard test then failed on its assertion (parent link cleared) before the guard was implemented, confirming the RED.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness
- TREE-01/OBJM-09 gap 1 (REVIEW CR-01) is closed: `set_content(cc, cc)` returns an error from Rust and C and never hangs; collections only clear parent links they own.
- `ClassVTable::validate_set` is available for plan 02-19's dependency.
- Workspace gates verified: `cargo test --workspace` (351 passed, 0 failed), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask port-status --check`, `cargo xtask capi-header-check`, `cargo xtask capi-harness` (20/20 ok) all exit 0.

## Self-Check: PASSED

- crates/uno-props/src/class_vtable.rs, crates/uno-element/src/content_control.rs, crates/uno-element/tests/tree.rs, crates/uno-element/tests/loaded_order.rs, crates/uno-capi/tests/capi.rs exist
- Commits 2a81968 and 244a226 are ancestors of HEAD
- All plan acceptance criteria and verification commands passed

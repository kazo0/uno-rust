---
phase: 04-styling-templating-animation-and-binding
plan: 16
subsystem: ui-core
tags: [rust, uno-anim, uno-binding, uno-props, storyboard, binding-expression, observer-lifetime, panic-guard, gap-closure]
status: complete
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-06: Storyboard/StoryboardError/time_manager; 04-08: BindingExpression and PropertyPathListener; 04-14: phase verification report (WR-01, WR-04, WR-05)"
provides:
  - "WR-04: Storyboard public entry points return InvalidArgument for non-timeline objects; getters return neutral values (commit d3d3f57)"
  - "WR-05: failed Storyboard::begin removes the top-level storyboard from the time manager (commit d3d3f57)"
  - "WR-01: BindingExpression stores a weak DataContext owner and runs disconnect() from Drop (commit 53ed4c8)"
  - "DependencyObject::property_changed_callback_count test diagnostics seam"
  - "Regression tests: non_timeline_object_is_refused_without_panic, failed_begin_leaves_time_manager_empty, data_context_binding_drop_unregisters_parent_observer"
affects: [04-17, 04-18]

estimate:
  tokens: 30000
  raw_tokens: 30000
  tasks: 2
  confidence: medium

actuals:
  tokens: 4400
  tasks: 2
  commits: 2
plan_head_before: 1807cfd5d622f9a03c6dd3e2ca207caa2124902c
plan_head_after: 53ed4c8da0abc28e6faa2d808723950efa5932f8

tech-stack:
  added: []
  patterns:
    - "Public entry-point guard: require_timeline returns StoryboardError::InvalidArgument; internal with_state expect remains the invariant"
    - "BindingExpression stores a Weak owner for cross-object observers so cleanup does not recompute the owner from a changed tree position"
    - "Drop runs disconnect() before registry removal; drain_owned already drops expressions outside the store borrow"

key-files:
  modified:
    - crates/uno-anim/src/storyboard.rs
    - crates/uno-anim/tests/storyboard.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-binding/tests/binding_expression.rs
    - crates/uno-props/src/dependency_object.rs

key-decisions:
  - "Guards live at the public Storyboard entry points; timeline::with_state keeps its expect as an internal invariant"
  - "BindingExpression::disconnect unregisters the DataContext observer on the stored weak owner, outside the target-alive branch, so unparent/re-parent and target drop both release it"

requirements-completed: [BIND-01, ANIM-01]

coverage:
  - id: D1
    description: "Non-timeline objects handed to Storyboard return InvalidArgument (or neutral getter values) and a failed Begin leaves the time manager empty (WR-04, WR-05)"
    requirement: ANIM-01
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs#non_timeline_object_is_refused_without_panic"
        status: pass
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs#failed_begin_leaves_time_manager_empty"
        status: pass
    human_judgment: false
  - id: D2
    description: "Dropping or unparenting a child whose DataContext property is bound releases the parent's DataContext observer (WR-01)"
    requirement: BIND-01
    verification:
      - kind: unit
        ref: "crates/uno-binding/tests/binding_expression.rs#data_context_binding_drop_unregisters_parent_observer"
        status: pass
    human_judgment: false

duration: ~15min
completed: 2026-12-18
---

# Phase 4 Plan 16: Gap Closure (WR-01, WR-04, WR-05) Summary

**Storyboard entry points refuse non-timeline objects and unenroll a failed Begin; BindingExpression drop and unparent release the parent DataContext observer**

## Performance

- **Duration:** ~15 min
- **Completed:** 2026-12-18
- **Tasks:** 2
- **Files modified:** 5

## Accomplishments
- WR-04: every Result-returning `Storyboard` entry point (`add_child`, `remove_child`, `set_target`, `set_target_name`, `set_target_property`, `begin`, `stop`, `pause`, `resume`, `seek`, `seek_aligned_to_last_tick`, `skip_to_fill`, `begin_with_first_frame`, `complete`) now starts with `require_timeline` and returns `StoryboardError::InvalidArgument`; the getters (`children`, `target`, `target_property_index`, `set_target_property_index`, `duration_seconds`, `get_current_state`, `get_current_time`, `is_paused`) return neutral values.
- WR-05: `begin_private`'s error path removes a top-level storyboard from the time manager, so a failed `Begin` never leaves `has_active_timelines()` true on an idle thread.
- WR-01: `BindingExpression` stores the DataContext observer's owner as a `Weak`, `stop_listening_for_data_context` unregisters on that stored owner instead of recomputing it from the target's current parent, and `Drop` runs `disconnect()` before removing the registry entry.
- Added `DependencyObject::property_changed_callback_count` as a test diagnostics seam.
- Three regression tests, each confirmed failing on HEAD first (Task 1: panic `object is a uno-anim timeline` and `has_active_timelines()` assertion; Task 2: observer count `1` vs expected `0`).

## Task Commits

1. **Task 1: Tracer — non-timeline Storyboard refusal and failed-Begin unenrollment (WR-04, WR-05)** — `d3d3f57` (fix)
2. **Task 2: BindingExpression drop/unparent DataContext observer release (WR-01)** — `53ed4c8` (fix)

## Files Created/Modified
- `crates/uno-anim/src/storyboard.rs` — `require_timeline` guard on 14 entry points, neutral getter values, `remove_timeline` on the `begin_private` error path
- `crates/uno-anim/tests/storyboard.rs` — `non_timeline_object_is_refused_without_panic`, `failed_begin_leaves_time_manager_empty`
- `crates/uno-binding/src/binding_expression.rs` — `data_context_owner_ref: RefCell<Option<Weak<DependencyObject>>>`, `stop_listening_for_data_context(&self)`, `Drop` calls `disconnect()`
- `crates/uno-binding/tests/binding_expression.rs` — `data_context_binding_drop_unregisters_parent_observer`
- `crates/uno-props/src/dependency_object.rs` — `property_changed_callback_count` test diagnostics

## Verification
- `cargo test -p uno-anim` — 33 storyboard tests pass, including the two new tests.
- `cargo test -p uno-binding` — all suites pass, including `data_context_binding_drop_unregisters_parent_observer`.
- `cargo test -p uno-props` — all suites pass.
- Acceptance greps: `fn require_timeline` = 1, `require_timeline(` = 15, `begin_private` `remove_timeline` = 1, `with_state` expect = 1; Drop `disconnect()` = 1, `data_context_owner_ref` = 4, `property_changed_callback_count` = 1.

## WR Disposition Map (for 04-17)
| Finding | Commit |
|---------|--------|
| WR-01 | `53ed4c8` |
| WR-04 | `d3d3f57` |
| WR-05 | `d3d3f57` |
| WR-06 | satisfied by complete `files_modified` scoping in the plan |

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## Next Phase Readiness
- WR-01, WR-04 and WR-05 are fixed with failing-first regression tests; ready for 04-17's disposition flip.

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-18*

## Self-Check: PASSED

- All 5 modified files exist on disk.
- Both task commits (`d3d3f57`, `53ed4c8`) are ancestors of HEAD.

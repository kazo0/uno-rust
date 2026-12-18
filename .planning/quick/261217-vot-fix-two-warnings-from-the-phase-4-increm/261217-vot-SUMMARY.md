---
phase: quick-261217-vot
plan: 01
subsystem: uno-element, uno-anim
tags: [ui-element-collection, transition-target, storyboard, validation]
status: complete

requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: UIElementCollection, TransitionTarget, Storyboard
provides:
  - side-effect-free UIElementCollection::check_child and post-commit cancel_leave
  - Storyboard-only entry points guarded by require_storyboard
affects: [04-styling-templating-animation-and-binding]

actuals:
  tokens: 4347
  tasks: 2
  commits: 2

tech-stack:
  added: []
  patterns: [validate-before-mutate, timeline kind guard]

key-files:
  created: []
  modified:
    - crates/uno-element/src/transition_target.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/tests/layout_transitions.rs
    - crates/uno-anim/src/storyboard.rs
    - crates/uno-anim/tests/storyboard.rs

key-decisions:
  - "TransitionTarget::is_leaving is a read-only TARGETS lookup; check_child treats a leaving child as unparented and performs no mutation"
  - "cancel_leave runs after check_live_owner in append/insert_at/set_at and after full validation (before detaching existing children) in replace_all"
  - "require_storyboard checks timeline kind == Storyboard; attached-property setters keep require_timeline"
---

# Phase quick-261217-vot Plan 01: Fix WR-01 and WR-02 from 04-REVIEW-GAP Summary

Made `UIElementCollection::check_child` side-effect free so a refused add no longer tears down a leaving child, and restricted Storyboard's group/control entry points to actual `Storyboard` instances.

## Tasks

### Task 1: WR-01 — side-effect-free check_child; cancel leave after add commits

- Added `TransitionTarget::is_leaving(&DependencyObject) -> bool` (read-only `TARGETS` lookup).
- `check_child` no longer calls `cancel_leave`; it treats a child owned by a transition target as unparented.
- `append`, `insert_at`, `set_at` call `cancel_leave` after `check_live_owner`; `replace_all` cancels leaves after full validation and before detaching existing children.
- Regression tests (RED confirmed at HEAD f480d51, active_count 0 vs expected 1):
  `refused_add_keeps_leave_on_cycle`, `refused_add_keeps_leave_on_replace_all_duplicate`, `refused_add_keeps_leave_on_replace_all_type_mismatch`, plus `replace_all_readds_leaving_child`.
- Commit: 910a67b

### Task 2: WR-02 — Storyboard-only entry points require a Storyboard

- Added `require_storyboard` (timeline kind == `Storyboard`, else `InvalidArgument`).
- Switched all 11 Storyboard-only entry points (`add_child`, `remove_child`, `begin`, `stop`, `pause`, `resume`, `seek`, `seek_aligned_to_last_tick`, `skip_to_fill`, `begin_with_first_frame`, `complete`) to `require_storyboard`; `set_target`, `set_target_name`, `set_target_property` keep `require_timeline`.
- Regression test `animation_is_refused_by_storyboard_only_entry_points` (RED confirmed at HEAD: `add_child` returned `Ok(())`).
- No internal caller relied on passing a bare animation to a Storyboard-only entry point.
- Commit: 730c6a1

## Verification

- `cargo test -p uno-anim -p uno-element` (with `UNO_SKIA_LIB`): **986 passed, 0 failed, 1 ignored**.
- `cargo clippy -p uno-anim -p uno-element --all-targets`: no new warnings (only pre-existing unused workspace dependency `uno-input`).
- Both grep gates pass (`is_leaving` in ui_element_collection.rs; `require_storyboard(` in storyboard.rs).

## Deviations from Plan

None — plan executed as written.

## Commits

- `910a67b`: fix(uno-element): cancel a leaving child's transition only after the add commits
- `730c6a1`: fix(uno-anim): refuse non-Storyboard timelines on Storyboard-only entry points

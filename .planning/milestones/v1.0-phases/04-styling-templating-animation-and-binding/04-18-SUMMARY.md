---
phase: 04-styling-templating-animation-and-binding
plan: 18
subsystem: uno-element (layout transitions, theme animations)
tags: [gap-closure, anim, transition-target, theme-animation, review-fix]
status: complete
requires: []
provides:
  - TransitionTarget::cancel_leave and owner-guarded release_entry
  - weak-storyboard-keyed POINTER_UP_LINKS; PointerUpThemeAnimation::pending_link_count
affects: [04-17]
tech-stack:
  added: []
  patterns: [weak-keyed registry pruned on push]
key-files:
  created: []
  modified:
    - crates/uno-element/src/transition_target.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/tests/layout_transitions.rs
    - crates/uno-element/src/theme_animations.rs
    - crates/uno-element/tests/theme_animations.rs
decisions:
  - "Re-adding a child during its delete fade-out cancels the leave (stop + leave now) from UIElementCollection::check_child, mirroring WinUI's unloading-storage removal"
  - "POINTER_UP_LINKS is pruned lazily on push by storyboard liveness (ponytail: one stale entry per live storyboard ceiling)"
metrics:
  duration: ~20 min
  completed: 2026-12-17
actuals:
  tokens: 2600
  tasks: 2
  commits: 2
plan_head_before: 1807cfd5d622f9a03c6dd3e2ca207caa2124902c
plan_head_after: 2fff3a4
---

# Phase 4 Plan 18: WR-02 / WR-03 gap closure Summary

A re-added child now cancels its in-flight delete transition instead of being torn out of its new parent later, and PointerUp completion links are pruned once their storyboard dies, so stopped runs no longer accumulate.

## Review finding map (for 04-17 disposition flip)

| Finding | Commit | Regression test(s) | RED on HEAD |
|---------|--------|--------------------|-------------|
| WR-02 | `6a81da9` | `readd_during_delete_transition_keeps_child_in_new_parent`, `readd_to_other_panel_during_delete_transition` (tests/layout_transitions.rs) | both panicked `re-adding a leaving child succeeds: AlreadyParented` |
| WR-03 | `2fff3a4` | `pointer_up_stop_does_not_accumulate_links` (tests/theme_animations.rs) | `PointerUp completion links stay bounded, got 50` |

WR-06 (review scoping) is satisfied by the disjoint `files_modified` lists of 04-16 and 04-18: this plan touched only the five uno-element files above.

## Tasks

1. **WR-02 (tracer)**: `TargetEntry` records its `owner` (weak). `TransitionTarget::cancel_leave(child)` removes the child's entry, stops the fade storyboard (animated values revert), and runs the leave sequence now. `UIElementCollection::check_child` calls it before the `AlreadyParented` check, so `append`/`insert_at`/`set_at`/`replace_all` all cover it. `release_entry` only runs `live_tree::leave` + `set_parent(None)` while the element's parent is still the recorded owner (or none). Tracer gate: `layout_transitions` (16/16), `collections` (39/39), `lifetime` (5/5) all pass.
2. **WR-03**: `POINTER_UP_LINKS` is now `(token, target weak, storyboard weak)`. `pointer_up_timelines` runs `retain` on live storyboards before pushing. `pointer_up_completed` behaviour is unchanged.

## Verification

The plan's Task 2 gate exited 0: the named test, `cargo test` for uno-anim, uno-binding, uno-props and uno-element, `cargo clippy --workspace --all-targets -D warnings`, `xtask stub-gate`, `xtask core-purity` and `xtask port-status --check`.

## Deviations from Plan

- `cancel_leave` reuses `release_entry` (it unregisters, stops, and runs the leave) rather than duplicating those steps. The behaviour is as specified.
- The RED test for WR-02 is split into two sibling tests that share a fixture helper, which the plan allows.
- `#[allow(clippy::type_complexity)]` is on the `POINTER_UP_LINKS` thread-local because of the three-field tuple type.

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: 6a81da9, 2fff3a4 (ancestors of HEAD)
- FOUND: all five modified files; acceptance greps print 1 for `fn cancel_leave`, `TransitionTarget::cancel_leave`, both test names, and `pub fn pending_link_count`.

---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
review: 07-REVIEW.md
dispositioned: 2026-12-19
---

# Phase 07 — Code Review Disposition Ledger

One row per finding in `07-REVIEW.md`. Default disposition is `open`; a finding is `fixed` only when a commit on `main` resolves it and a regression test covers it.

| ID | Severity | Summary | Disposition | Evidence |
|----|----------|---------|-------------|----------|
| CR-01 | critical | ScrollViewer zoom panics when MinZoomFactor > MaxZoomFactor (inverted `f32::clamp`) | fixed | `3affc03` — `when_min_zoom_factor_above_default_max_does_not_panic` (fails without the fix) |
| WR-01 | warning | Frame holds FrameData borrow across BackStack/ForwardStack change notifications | fixed | `323d0e0` — `when_stack_observer_reads_frame_during_navigation` |
| WR-02 | warning | RangeBase raw-write coercion bypass is thread-global and leaks to other controls | fixed | `c6e8f09` — `raw_write_bypass_does_not_leak_to_another_range_base`. Residual: a `ValueChanged` handler writing back to the *same* control during its own internal write still skips coercion; marked with a `ponytail:` comment in `range_base.rs` |
| WR-03 | warning | Phaser replaces pending list wholesale, dropping elements queued during callbacks | fixed | `b94fbdc` — unit test `merge_pending_keeps_elements_queued_during_the_callback` |
| WR-04 | warning | Image decode scaling has no size limit; zero-sized frame divides by zero | fixed | `c3c9a35` — `decode_pixel_width_with_extreme_aspect_ratio_raises_image_failed` |
| WR-05 | warning | Navigation-state string lengths written as UTF-8 bytes, not UTF-16 units | fixed | `ade3878` — `when_navigation_state_has_non_ascii_parameter` |
| WR-06 | warning | LinedFlowLayout realized-range clamp panics on empty/shrunk collection | fixed | `19e6a13` — unit test `realized_item_range_is_bounded_without_panicking` |
| IN-01 | info | Navigation-state integers parsed loosely (wrap to negative, no small-unsigned range check) | open | Accepted as info; not fixed in Phase 7 |
| IN-02 | info | ScrollViewer pending-update list keyed by memory address | open | Accepted as info; correct today because each entry holds a weak reference; a monotonic id would remove the reuse risk |

## Review coverage note

The reviewer read 29 of 213 changed source files closely at standard depth and pattern-scanned the rest. Not reviewed in depth: most of `repeater/` (including `selection_model.rs`, `view_manager.rs`), most of `virtualization/` (including `item_container_generator.rs`), all of `automation/`, `direct_manipulation.rs`, `focus_manager.rs`, `ui_element.rs`, `uno-text`, `uno-xaml/src/object_writer.rs`, the tooling and nearly all tests. A follow-up deep pass should start with `selection_model.rs`, `view_manager.rs`, `item_container_generator.rs` and `direct_manipulation.rs`.

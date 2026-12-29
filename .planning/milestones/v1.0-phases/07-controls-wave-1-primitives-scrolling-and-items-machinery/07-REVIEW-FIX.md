---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
fixed_at: 2026-12-19T00:00:00Z
review_path: .planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/07-REVIEW.md
iteration: 1
findings_in_scope: 7
fixed: 7
skipped: 0
status: all_fixed
---

# Phase 7: Code Review Fix Report

**Fixed at:** 2026-12-19
**Source review:** .planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/07-REVIEW.md
**Iteration:** 1

**Summary:**
- Findings in scope: 7 (CR-01, WR-01..WR-06; IN-01 and IN-02 left open by request)
- Fixed: 7
- Skipped: 0

**Verification:** ran in the isolated worktree (`.claude/worktrees/rf-07-*`, `CARGO_TARGET_DIR=target/rf07`, `UNO_SKIA_LIB` pointed at the main checkout's `.cache` libSkiaSharp because the worktree has no `.cache`). Before each commit: the affected test binaries, `cargo clippy -p uno-element --all-targets -- -D warnings` (plus `-p uno-imaging` for WR-04), and `cargo xtask stub-gate`, all clean. Final run: `cargo test -p uno-element -p uno-imaging`, 2275 passed and 0 failed. Each new regression test was confirmed to fail with the source fix reverted, except WR-03 and WR-06, whose tests are unit tests of an extracted helper (see below).

## Fixed Issues

### CR-01: ScrollViewer zoom range can become min > max, and `f32::clamp` then panics

**Files modified:** `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs`, `crates/uno-element/tests/scroll_viewer_snap_zoom.rs`
**Commit:** 3affc03
**Applied fix:** `on_min_zoom_factor_changed` lifts `max_zoom_factor` to the new minimum and saturates infinity to `f32::MAX`. `zoom_bounds`, which all three clamp sites use, never returns `min > max`. Test `when_min_zoom_factor_above_default_max_does_not_panic` covers `MinZoomFactor=15, MaxZoomFactor=20, ZoomMode=Enabled`, a run-time minimum above the maximum, and `1e300`. It panicked before the fix.

### WR-01: Frame commit and SetNavigationState hold the `FrameData` borrow while the stacks raise `VectorChanged`

**Files modified:** `crates/uno-element/src/navigation/frame.rs`, `crates/uno-element/src/navigation/navigation_history.rs`, `crates/uno-element/tests/frame_navigation.rs`
**Commit:** 323d0e0
**Applied fix:** `commit_navigation`, `parse_and_apply` and `NavigationHistory::clear` (now takes `&RefCell<FrameData>`) clone the stack handles out under a short borrow, mutate the stacks with no borrow held, and write `current_entry` with `replace`, so the displaced entry drops after the borrow ends. Test `when_stack_observer_reads_frame_during_navigation` reads the frame from a `VectorChanged` observer across navigate, back, forward and SetNavigationState. It hit `BorrowMutError` before the fix.

### WR-02: The RangeBase raw-write bypass is thread-global

**Files modified:** `crates/uno-element/src/scrolling/range_base.rs`, `crates/uno-element/tests/scroll_primitives.rs`
**Commit:** c6e8f09
**Applied fix:** The depth now lives in `RangeBaseData::raw_write_depth`, per object, behind an RAII `RawWriteGuard` so a panic cannot leave coercion off. Test `raw_write_bypass_does_not_leak_to_another_range_base` has a handler that sets `Value=200` on a second RangeBase with `Maximum=100`; it stored 200 before the fix. Known limit, marked with a `ponytail:` comment: a handler that re-writes the same object during its own raw write still bypasses coercion, while WinUI's bypass is per call.

### WR-03: The phaser overwrites the per-repeater pending list

**Files modified:** `crates/uno-element/src/repeater/phaser.rs`
**Commit:** b94fbdc
**Applied fix:** The write-back is now `merge_pending`: entries queued during the callback stay first, the callback's remaining elements are appended, and duplicates are skipped. Unit test `merge_pending_keeps_elements_queued_during_the_callback`. An end-to-end test was tried but cannot isolate the bug: the only public way to phase a new element mid-callback (`ItemsRepeater::get_or_create_element`) invalidates layout, and the next layout clears that element (`clear_element` calls `stop_phasing` unconditionally) before the next phaser callback, with or without the fix. Tracing confirmed that the merge keeps the queued element.

### WR-04: The DecodePixelWidth/Height scale allocates without a bound

**Files modified:** `crates/uno-imaging/src/bitmap_image.rs`, `crates/uno-imaging/tests/bitmap_image.rs`
**Commit:** c3c9a35
**Applied fix:** A missing or zero-sized first frame is now `GfxError::Decode`. A target that does not fit in `u32` is `TooLarge`. The scaled size then goes through the existing `uno_gfx::check_image_caps` (`MAX_IMAGE_PIXELS`, `MAX_GIF_FRAMES`) before allocation, so it fails through `ImageFailed`. Test `decode_pixel_width_with_extreme_aspect_ratio_raises_image_failed` loads a 1x30000 GIF at `DecodePixelWidth=10000`. Before the fix the process aborted on a 12 TB allocation.

### WR-05: Navigation-state string lengths are UTF-8 bytes, not UTF-16 units

**Files modified:** `crates/uno-element/src/navigation/navigation_history.rs`, `crates/uno-element/tests/frame_navigation.rs`
**Commit:** ade3878
**Applied fix:** `write_string` writes `encode_utf16().count()`. `read_string` consumes whole chars until it reaches that many UTF-16 units, and rejects a count that splits a surrogate pair or overruns the input. The `Parser` now keeps the `&str` so slicing stays O(1). The wire format changes only for non-ASCII text. No existing test needed updating, since they all use ASCII. Test `when_navigation_state_has_non_ascii_parameter` checks `12,4,café` and `12,3,😀x`, the round trip, and two malformed cases.

### WR-06: An unconditional `i32::clamp` in the LinedFlowLayout fast path can panic

**Files modified:** `crates/uno-element/src/repeater/lined_flow_layout.rs`
**Commit:** 19e6a13
**Applied fix:** The new helper `bound_realized_item_range` returns `None` for an empty collection and bounds the first index into `[0, item_count - 1]` before clamping the last. Unit test `realized_item_range_is_bounded_without_panicking`. The other `.clamp(` calls the review named (`:2767`, `:2772`, `:3773`) were checked and already have ordered bounds: `min(.., item_count - 1)` as the lower bound, an upper bound of at least 1 after the previous clamp, and `count >= 1`. They were left unchanged.

---

_Fixed: 2026-12-19_
_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_

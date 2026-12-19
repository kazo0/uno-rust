---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
reviewed: 2026-12-19T00:00:00Z
depth: standard
files_reviewed: 29
files_reviewed_list:
  - crates/uno-element/src/activation.rs
  - crates/uno-element/src/observable_vector.rs
  - crates/uno-element/src/navigation/frame.rs
  - crates/uno-element/src/navigation/navigation_history.rs
  - crates/uno-element/src/navigation/page_stack_entry_tracker_collection.rs
  - crates/uno-element/src/repeater/build_tree_scheduler.rs
  - crates/uno-element/src/repeater/element_manager.rs
  - crates/uno-element/src/repeater/index_range.rs
  - crates/uno-element/src/repeater/items_repeater.rs
  - crates/uno-element/src/repeater/items_source_view.rs
  - crates/uno-element/src/repeater/lined_flow_layout.rs
  - crates/uno-element/src/repeater/phaser.rs
  - crates/uno-element/src/repeater/recycle_pool.rs
  - crates/uno-element/src/repeater/selection_node.rs
  - crates/uno-element/src/scrolling/range_base.rs
  - crates/uno-element/src/scrolling/repeat_button.rs
  - crates/uno-element/src/scrolling/scroll_bar.rs
  - crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs
  - crates/uno-element/src/scrolling/scroll_viewer.rs
  - crates/uno-element/src/scrolling/scroll_wheel_simulation.rs
  - crates/uno-element/src/scrolling/thumb.rs
  - crates/uno-element/src/text_block/text_range_adapter.rs
  - crates/uno-element/src/virtualization/modern_collection_base_panel.rs
  - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
  - crates/uno-element/tests/activation.rs
  - crates/uno-imaging/src/bitmap_image.rs
  - crates/uno-imaging/src/exif_orientation.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/text_formatting.rs
findings:
  critical: 1
  warning: 6
  info: 2
  total: 9
  necessity: 0
status: issues_found
---

# Phase 7: Code Review Report

**Reviewed:** 2026-12-19
**Depth:** standard
**Files Reviewed:** 29 of 213 in scope (the rest were pattern-scanned only; see Coverage)
**Status:** issues_found

## Summary

The phase is about 188k added lines across 801 files. A full per-file pass over all 213 source files was not possible, so the review followed the brief's priority: `crates/uno-element/src`. The full read covered the Rust-specific glue, which is where a port tends to go wrong: re-entrancy and borrows (ADR 0003), thread-local registries, `f32`/`i32` `clamp` panics, slice indexing, and untrusted-input parsers (EXIF, navigation state, image scaling). The narrower upstream-algorithm files (selection, element manager, recycle pool, phaser) were spot-checked line by line against WinUI and match it closely.

Main concerns:

- **A reachable panic in ScrollViewer zoom.** A `MinZoomFactor` above the presenter's current maximum makes `f32::clamp(min, max)` panic, and this happens at template apply for ordinary XAML.
- **ADR 0003 violations.** Frame navigation holds the `FrameData` `RefCell` borrow while the back and forward stack vectors raise `VectorChanged` to outside observers.
- **A thread-global RangeBase raw-write flag.** It turns off clamping for every RangeBase on the thread, not just the one being written.
- **The phaser can lose work.** It overwrites a pending list that callbacks may have added to.
- **Image scaling has no bound.** The allocation is sized by `DecodePixelWidth` times the untrusted aspect ratio.

Did not re-report: the items in `deferred-items.md` (theme-animation storyboard children, the routed-event or RecyclePool TLS teardown order, ViewManager focus pinning, the EffectiveViewport zoom, `DataContextChanged`) or the documented deviations (the build-tree budget on pump time, the Thumb generic style, the minimal ButtonBase keyboard path).

## Coverage

Read in full or in the relevant sections: the 29 files listed in the frontmatter. `lined_flow_layout.rs`, `oriented_virtualizing_panel.rs`, `scroll_viewer.rs`, `scroll_content_presenter_managed.rs`, `scroll_bar.rs`, `bitmap_image.rs`, `frame.rs` and `items_repeater.rs` were only partly read: their index, `clamp` and borrow hot spots.

The remaining files in scope got only a repo-wide pattern scan (`unsafe`, `todo!`/`unimplemented!`/`dbg!`, `.clamp(`, `as usize` indexing). The scan found no `unsafe` and no `todo!` in `crates/uno-element/src`. None of these files were read in depth, including:

- the rest of `repeater/`: `selection_model.rs`, `view_manager.rs`, `viewport_manager_with_platform_features.rs`, `flow_layout*.rs`, `uniform_grid_layout*.rs`, `stack_layout*.rs`, `item_collection_transition_provider.rs`, `items_repeater_scroll_host.rs`, `inspecting_data_source.rs`, `transition_manager.rs`, and the event-args files
- the rest of `virtualization/`: `item_container_generator.rs`, `virtualizing_stack_panel.rs`, the `modern_collection_base_panel_*` files, and `*_layout_strategy*.rs`
- the rest of `scrolling/`: anchoring, snap points, scroll chaining, focus, fling and velocity, and the automation peers
- all of `automation/`, `icons/`, `documents/` and the rest of `navigation/`
- `direct_manipulation.rs`, `focus_manager.rs`, `ui_element.rs`, `items_control.rs`, `items_presenter.rs`, `stack_panel.rs`, `text_block.rs`, `image.rs`, `gesture_input.rs`, `visual_state_manager.rs`
- `uno-text` (`unicode_text*.rs`), `uno-xaml/src/object_writer.rs`, `uno-gfx-skia/src/skia_drawing_session.rs`, `uno-props/src/class_vtable.rs`
- `tools/xtask/src/*` and `tools/xamlom-extract/Program.cs` (grep only)
- all of `crates/uno-element/tests/*` and `crates/uno-theme-fluent/tests/*` (only `tests/activation.rs` was checked, for the vtable sort guard)

A follow-up `deep` pass should start with `selection_model.rs`, `view_manager.rs`, `item_container_generator.rs` and `direct_manipulation.rs`.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: ScrollViewer zoom range can become min > max, and `f32::clamp` then panics (at template apply for plain XAML)

**File:** `crates/uno-element/src/scrolling/scroll_content_presenter_managed.rs:270-289`, with panic sites at `:351`, `:604` and `:990`; the trigger is in `crates/uno-element/src/scrolling/scroll_viewer.rs:348-355` and `:397-416`

**Issue:** `on_min_zoom_factor_changed` stores `min = max(0.1, new_value)` but never raises `max_zoom_factor` to match. Only `on_max_zoom_factor_changed` keeps `max >= min`. When the new minimum is above the current maximum (default 10), `zoom_factor < min` holds, so `set(.., Some(min), ..)` runs. That calls `requested.clamp(min, max)` with `min > max`, and `f32::clamp` panics (`assertion failed: min <= max`).

`on_zoom_mode_changed` pushes the minimum before the maximum. So `<ScrollViewer ZoomMode="Enabled" MinZoomFactor="15" MaxZoomFactor="20">` panics in `OnApplyTemplate`: `on_min(15)` runs while the presenter's max is still the default 10. Setting `MinZoomFactor` above `MaxZoomFactor` at run time does the same, and so does any later pinch or Ctrl+wheel zoom (`:604`, `:990`) once the bounds are inverted.

A second path: `validate_set` only rejects non-finite `f64`, so `MinZoomFactor = 1e300` passes, becomes `f32::INFINITY` after `as f32`, and reaches the same clamp. The panic unwinds through layout or property code, and there is no catch on the native side.

**Fix:** Keep the invariant in the presenter and never call `clamp` with unchecked bounds:
```rust
pub(crate) fn on_min_zoom_factor_changed(presenter: &DependencyObject, new_value: f32) {
    let disabled = /* unchanged */;
    let new_value = if disabled { 1.0 } else { new_value };
    let min = 0.1f32.max(new_value).min(f32::MAX);
    scroll_state_mut(presenter, |state| {
        state.managed.min_zoom_factor = min;
        state.managed.max_zoom_factor = state.managed.max_zoom_factor.max(min);
    });
    // ...
}
// and at each clamp site:
let (min, max) = zoom_bounds(presenter);
let target = requested.max(min).min(max.max(min));
```
Also reject or saturate values above `f32::MAX` in `scroll_viewer_validate_set`. Add a test for `MinZoomFactor=15, MaxZoomFactor=20, ZoomMode=Enabled`.

## Warnings

### WR-01: Frame commit and SetNavigationState hold the `FrameData` borrow while the back/forward stack raises `VectorChanged` (ADR 0003)

**File:** `crates/uno-element/src/navigation/frame.rs:861-893`, `crates/uno-element/src/navigation/navigation_history.rs:421-433`

**Issue:** Both blocks keep `data.borrow_mut()` alive while they call `PageStackEntryTrackerCollection::append_internal`, `remove_at_end_internal` and `clear_internal`. Those call `ObservableVector::append`, `remove_at_end` and `clear`, which notify every registered `VectorChanged` observer synchronously (`observable_vector.rs:294-317`). The stacks are reachable as collections through the `CollectionSource` seam (`add_vector_changed` at `page_stack_entry_tracker_collection.rs:85`), so a binding, an `ItemsControl`/`ItemsRepeater` bound to `Frame.BackStack`, or an app observer can run inside the borrow.

Any re-entry that reads frame state through `frame_data(..).borrow()` then panics with `BorrowMutError`. That includes `SourcePageType`, `BackStack` access paths, and `GetNavigationState` from a handler. `clear_internal` also drops the displaced entries inside the borrow, and a `ForeignRef` release callback can re-enter there.

**Fix:** Mutate the stacks with no `FrameData` borrow held. Clone `back_stack`, `forward_stack` and `current_entry` out under a short borrow, release it, do the vector operations, then take a second short borrow to write `current_entry`, `pending_entry` and the flags. Do the same in `parse_and_apply`: call `history.clear` and the appends outside the borrow, and assign the new `current_entry` with `std::mem::replace` so the old one is dropped after the borrow ends.

### WR-02: The RangeBase "raw write" bypass is thread-global, so it disables coercion on every RangeBase during a dependent write

**File:** `crates/uno-element/src/scrolling/range_base.rs:119-122`, `:157-177`, `:206-210` and `:304`

**Issue:** `RAW_WRITES` is a single thread-local depth counter. While `set_raw` writes `Value` or `Maximum` on one RangeBase, the property-changed chain runs `OnValueChanged`, which raises `ValueChanged` to app handlers, along with TemplateBinding propagation and ScrollBar track updates. Any write to a different RangeBase in that window skips `range_base_coerce_value` entirely. Examples are a handler setting `Slider.Value = 200` with `Maximum = 100`, or a second ScrollBar bound to the same offset.

So that other control stores an unclamped `Value` outside `[Minimum, Maximum]` and does not record its uncoerced value. The re-coercion at `:304` is skipped for it as well. WinUI's `SetDoubleValueHelper` bypass is per call, not per thread.

`set_raw` also has no drop guard, so a panic between the increment and the decrement (`:158`/`:172`) leaves coercion off for the rest of the thread.

**Fix:** Scope the bypass to the object being written. One option is to keep the bypass flag in `RangeBaseData` (for example `raw_write_depth: u32`), set it in `set_raw` for `object` only, and check it in `range_base_coerce_value` and `range_base_property_changed` for that same object. Use an RAII guard so the counter is restored on unwind.

### WR-03: The phaser overwrites the per-repeater pending list after callbacks that can add to it

**File:** `crates/uno-element/src/repeater/phaser.rs:248-256`, `:290`, `:301` and `:351-353`

**Issue:** `do_phased_work_callback` moves `data.phaser.pending` into a local `Vec`, then runs `component.process_bindings` (app or compiler-generated code) and `UIElement::measure` for each element. If either one realizes or prepares an element of the same repeater, `phase_element` inserts it into `data.phaser.pending`. A nested measure or a bindings callback that touches the repeater are both ways this can happen. At `:352` that list is then replaced wholesale with the local `pending`, so the newly queued element is lost. It stays at its intermediate phase and never finishes its later x:Phase steps.

WinUI mutates `m_pendingElements` in place, so later insertions survive.

**Fix:** At the end, merge instead of assigning:
```rust
with_repeater_data(repeater, |data| {
    let added = std::mem::take(&mut data.phaser.pending);
    data.phaser.pending = added; // queued during the callback, newest first
    data.phaser.pending.extend(pending.into_iter().map(|e| e.downgrade()));
});
```
Keep the existing de-duplication, then call `register_for_callback` as now.

### WR-04: The DecodePixelWidth/Height scale allocates without a bound derived from untrusted image dimensions

**File:** `crates/uno-imaging/src/bitmap_image.rs:851-863`, `:901-921` and `:955-959`

**Issue:** When only one decode dimension is set, the other is computed as `native_other * target / native_this` in `i64`, then cast with `as u32` (which truncates silently) and multiplied as `dst_width as usize * dst_height as usize * 4` with no checked arithmetic. Take a hostile or extreme aspect ratio, such as a 1x65535 PNG with `DecodePixelWidth=1000`. That gives a 1000x65,535,000 target and an allocation of about 262 GB, which aborts the process. On `wasm32`, where `usize` is 32-bit, the product wraps in release builds, produces a small buffer, and the indexing at `:972`/`:980` then panics.

The `(Some(w), None)` and `(None, Some(h))` branches also divide by `native_width` or `native_height`, which panics on a zero-sized frame. `scale_image` computes `src_width - 1` and `src_height - 1`, which underflow for a 0-pixel source.

**Fix:** Use checked arithmetic and a cap, and treat overflow as a decode failure that raises `ImageFailed`:
```rust
if native_width <= 0 || native_height <= 0 { return Err(GfxError::/*InvalidImage*/); }
let (w, h) = compute_target_dimensions(..);
let bytes = u64::try_from(w).ok()
    .and_then(|w| w.checked_mul(u64::try_from(h).ok()?))
    .and_then(|px| px.checked_mul(4))
    .filter(|b| *b <= MAX_DECODED_BYTES)
    .ok_or(/* decode error */)?;
```

### WR-05: The navigation-state string lengths are UTF-8 byte counts, not WinUI's UTF-16 lengths, so the format is incompatible for non-ASCII strings

**File:** `crates/uno-element/src/navigation/navigation_history.rs:134-143` and `:263-284`

**Issue:** `write_string` writes `text.len()`, which is a UTF-8 byte count, and `read_string` slices that many bytes. WinUI's `NavigationHelpers::WriteHSTRINGToString` writes `WindowsGetStringLen`, which counts UTF-16 code units, and Uno's port writes `string.Length`.

A state from `GetNavigationState` with a non-ASCII `string` parameter (`"café"` is 4 UTF-16 units but 5 bytes), or with a non-ASCII type name or transition state, is therefore rejected as `InvalidState` by WinUI or Uno, and the reverse is also true. Navigation state is persisted across app sessions, and the milestone-two C# projection is expected to share it. This conflicts with the fidelity goal and silently loses navigation history.

**Fix:** Count and consume UTF-16 code units. Use `text.encode_utf16().count()` when writing. When reading, walk `char`s from `pos`, summing `c.len_utf16()` until the declared count is reached; fail if the sum overshoots or input runs out. Add a round-trip test with a non-ASCII parameter.

### WR-06: An unconditional `i32::clamp` in the LinedFlowLayout fast path can panic when the first realized index passes the end

**File:** `crates/uno-element/src/repeater/lined_flow_layout.rs:1635`

**Issue:** `new_last_realized_item_index.clamp(new_first_realized_item_index, item_count - 1)` panics if `new_first_realized_item_index > item_count - 1`. `new_first` comes from `get_first_item_index_in_line_index(first_realized_line_index)`, which uses line data that can be stale after a collection shrink. With `item_count == 0` in the non-virtualizing branch, `new_first = 0` and the upper bound is `-1`, which also panics.

The comments elsewhere call these clamps "defensive", but `Ord::clamp` turns the bad state WinUI asserts on into a hard panic. WinUI's `std::clamp` is UB in debug only.

**Fix:** Return early when `item_count <= 0`. Replace the call with `new_last_realized_item_index.min(item_count - 1).max(new_first_realized_item_index.min(item_count - 1))`, or clamp `new_first` into `[0, item_count - 1]` first. Then check the other `.clamp(` calls in this file (`:2767`, `:2772`, `:3773`) and their bounds in the same way.

## Info

### IN-01: Navigation-state integer types are parsed loosely and wrap

**File:** `crates/uno-element/src/navigation/navigation_history.rs:168-171` and `:294-313`

**Issue:** `Value::Enum` (an `i64`) is serialized as `Int32` (type 4), so an enum value outside the `i32` range writes a state that fails to parse. `UInt8`, `UInt16` and `Char16` (1, 3, 10) are parsed as `u32` without a range check. `UInt32` and `UInt64` are wrapped with `as i32` and `as i64`, so values above the signed maximum come back negative.

**Fix:** Parse each type with its own width (`u8`, `u16`, and so on) and map the result losslessly: `UInt32` to `I64`, and reject a `UInt64` value above `i64::MAX`. Write `Enum` as type 6 (`Int64`).

### IN-02: Address-keyed registries rely on a Weak check to avoid ABA

**File:** `crates/uno-element/src/scrolling/scroll_viewer.rs:194-197` and `:1112-1142`

**Issue:** `PENDING_UPDATES` keys entries by object address. If a ScrollViewer is dropped with an update queued and a new one is allocated at the same address, two entries share the key. The first dispatcher callback removes the stale entry, whose `upgrade` fails, and the second removes the live one. The result is correct today only because of the `Weak` check and the `position` order, and dead entries stay until the dispatcher runs.

**Fix:** Use a monotonic id, like the `LINKS` registries do in `items_repeater.rs` and `selection_node.rs`, instead of the address.

---

_Reviewed: 2026-12-19_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

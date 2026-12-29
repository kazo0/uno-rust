---
phase: 05-input-focus-gestures-and-popups
reviewed: 2026-12-18T18:00:00Z
depth: standard
files_reviewed: 12
files_reviewed_list:
  - bindings/c/uno_generic.h
  - crates/uno-capi/src/handles.rs
  - crates/uno-capi/src/host_contract.rs
  - crates/uno-capi/tests/host_contract.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/flyout_base.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/popup.rs
  - crates/uno-element/tests/flyout.rs
  - crates/uno-element/tests/loaded_order.rs
  - crates/uno-element/tests/transforms.rs
  - size-budget.toml
findings:
  critical: 0
  warning: 4
  info: 1
  total: 5
status: issues_found
---

# Phase 05: Code Review Report

**Reviewed:** 2026-12-18T18:00:00Z
**Depth:** standard
**Files Reviewed:** 12
**Status:** issues_found

## Summary

Incremental review of the files changed since `867db8f` (the 05-28/05-29 gap-closure commits:
`e1acdf5`, `fec4199`, `fcd56a2`, `053a407`, `af99793`, `f44d992`). The prior review's CR-01,
CR-02, WR-01, WR-02, WR-04, WR-05, IN-02, IN-03 and IN-04 fixes are present and correct on
inspection: the ancestry predicate in `on_element_leaving` now uses the right argument order,
`set_root_visual` rejects an already-live root and treats a re-set as a no-op, the flyout popup
resolves its root through `SetVisualTree` rather than `most_recent_root_state`, `uno_window_create`
validates the f32-cast values, `uno_window_destroy` propagates the leave error, and the capi
handle table is `ManuallyDrop` so thread exit leaks rather than drops a window's `ContentRoot`.
The new tests and the size-budget update (reason recorded in the commit body and the file) match
the changes.

Four warnings remain. The prior WR-03 (`ShowAtWithOptions` overwriting a configured `ShowMode`)
is still unfixed in a changed file. The new `impl Drop for ContentRoot` does not achieve its
stated guarantee in the repo's own `TestRoot` because the dispatcher queue is dropped before the
root, and it runs the full leave path (other thread-locals plus user event handlers) from a
destructor. Finally, keeping `owns_overlay_pass_through_element` across close leaves the
pass-through element bound to the previous root when a transient flyout is reshown on another
window.

Note: `~/.claude/gsd-core/references/necessity-review.md` could not be read, so the necessity
assessment was omitted and no `necessity:` count is emitted.

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: `ShowAtWithOptions` still overwrites a configured `ShowMode` with `Standard` (prior WR-03, still open)

**File:** `crates/uno-element/src/flyout_base.rs:633-651` (called from `show_at_impl` at `:812`)
**Issue:** `show_at_with_options` initialises `ShowOptionsData.show_mode = 0` (`Auto`) and only
replaces it when an options object supplies a concrete value. `update_state_to_show_mode`
(`:292-321`) maps `0 -> 1` and then persists the result with
`flyout.set_value_internal(PROP_FLYOUTBASE_SHOWMODE, Value::Enum(mode))`. A flyout configured
with `ShowMode = Transient (2)` that is shown via `FlyoutShowOptions` without an explicit
`ShowMode`, or via `ShowAtWithOptions(flyout, Some(target), None)`, has its `ShowMode` property
permanently changed to `Standard (1)`; a later plain `ShowAt` reads `show_mode(flyout)` and also
opens in Standard mode. The comment added in this diff (lines 289-291) justifies writing the
property back, but does not address resolving `Auto` against the flyout's current property
instead of hard-coding `Standard`. The existing test only covers an explicit options `ShowMode`.
**Fix:** Resolve `Auto` to the flyout's current `ShowMode` (defaulting to `Standard` only when
unset) in a local variable and keep the resolved flags separate from the property, or only write
the property when the caller supplied a concrete (non-`Auto`) mode:
```rust
let configured = prop_enum(flyout, PROP_FLYOUTBASE_SHOWMODE, 1);
let mode = if mode == 0 { configured } else { mode };
```

### WR-02: `ContentRoot::drop` is a no-op when the dispatcher queue drops first, stranding the tree live

**File:** `crates/uno-element/src/content_root.rs:411-431`
**Issue:** `ContentRoot::drop` checks `ROOT_REGISTRY.try_with` and then calls
`set_root_visual(None)`, which returns `Err(NoDispatcherQueue)` whenever
`DispatcherQueue::get_for_current_thread()` yields `None` (because the queue's `Arc<Inner>` is
dropped; `dispatcher_queue.rs:98-108` clears `CURRENT` in `Inner::drop`). The doc comment assumes
"no dispatcher queue" only happens while the thread is ending, but the repo's own `TestRoot`
declares `_queue` before `root` (`tests/support/mod.rs:109-112`), and Rust drops struct fields in
declaration order: `_queue` is dropped first, so every `TestRoot` drop calls `ContentRoot::drop`
with no live dispatcher queue, the `set_root_visual(None)` error is discarded (`let _ = ...`), and
the root visual keeps `IN_LIVE_TREE` set. The new `AlreadyLive` check then rejects any later
attempt to attach that element to another root. This contradicts the method's own guarantee that
"a dropped content root never strands its element live".
**Fix:** Either reverse `TestRoot`'s field order (`root` before `_queue`) so the root drops while
the queue is alive, and/or make `ContentRoot::drop` clear the live state even without a
dispatcher (run the leave walk with best-effort event scheduling) rather than returning early:
```rust
// in tests/support/mod.rs
pub struct TestRoot {
    root: Rc<ContentRoot>,
    _queue: DispatcherQueue,
}
```

### WR-03: `ContentRoot::drop` guards only `ROOT_REGISTRY` and runs user handlers / other thread-locals from a destructor

**File:** `crates/uno-element/src/content_root.rs:422-430` (and `crates/uno-element/src/live_tree.rs:152-202`)
**Issue:** Two related problems with doing the leave work in `Drop`:
1. The guard `ROOT_REGISTRY.try_with(|_| ()).is_err()` assumes `ROOT_REGISTRY` is destroyed before
   the other thread-locals used by `set_root_visual(None)`. That is not guaranteed: Rust's TLS
   destructor order is unspecified (LIFO in practice), and `ROOT_REGISTRY` is initialized in
   `register_root` (`content_root.rs:401-402`) *before* `live_tree::enter` initializes the
   enter/leave-path thread-locals (`event_manager::PENDING`, `access_keys`, `tool_tip_service`,
   `gesture_input`, `uno_props::expression`, `uno_styling`, ...). A `ContentRoot` stored in a
   thread-local initialized earlier and populated later can therefore be dropped while
   `ROOT_REGISTRY` is still alive and those TLS are already dead; `set_root_visual(None)` then
   panics with "cannot access a Thread Local Storage value during or after destruction" inside a
   destructor, which aborts the process. The C API's `ManuallyDrop` avoids this only for
   `uno-capi`'s own table.
2. `live_tree::leave` calls `flyout_base::on_element_leaving` (`live_tree.rs:175`), which calls
   `hide_internal` and synchronously raises `Closing`/`Closed` on any open flyout whose target is
   in the dropped tree, and `focus_manager::on_element_leaving` may move focus. Running arbitrary
   user event handlers from `Drop` means a handler that panics during unwinding (e.g. a failed
   assertion unwinding through a `TestRoot`) aborts with a double panic.
**Fix:** Suppress event-raising during teardown (silent close, as `ContentRootState::drop` already
does for popups) and make the destructor panic-safe or guard it with a teardown sentinel
initialized after the leave-path thread-locals (or `catch_unwind` around the leave walk). At
minimum, document that a `ContentRoot` must not be held in a thread-local, since the current
comment only claims `ROOT_REGISTRY` ordering.

### WR-04: Transient flyout keeps the previous root's pass-through element when reshown on another root

**File:** `crates/uno-element/src/flyout_base.rs:448-473, 952-968`
**Issue:** `on_popup_closed` no longer clears `owns_overlay_pass_through_element` (the comment at
`:959-960` says WinUI never clears it), and `set_popup_light_dismiss_behavior` only replaces
`OverlayInputPassThroughElement` when it is `None`. After a Transient show on root A, the property
holds root A's root visual and `owns` is true; closing and reshowning the same flyout in Transient
mode on root B leaves root A's visual on the flyout and hands it to root B's popup
(`popup::set_overlay_input_pass_through_element`, `:471-472`). `popup_root::pass_through_at`
(`popup_root.rs:393-415`) only matches "any input passes through" when the popup's element is
`state.root_visual()` of the *current* root; for root B that check fails and it falls back to the
old element's bounds (which are stale or identity for a detached root visual), so pass-through
either stops working over B's content or passes through the wrong region. The new test
`transient_pass_through_element_uses_target_root_in_multi_window`
(`tests/flyout.rs:946-995`) explicitly asserts root A's element is kept, baking the defect in.
The flyout also keeps a strong reference to the old window's root visual until a later Standard
show clears it or the flyout is dropped.
**Fix:** When the owned pass-through element belongs to a different content root than the one the
popup is opening on, replace it with the new root's root visual (keep `owns = true`), or clear the
owned element when the root changes; update the multi-window test to assert the pass-through
element tracks the root the popup actually opens on.

## Info

### IN-01: `uno_window_create` reports scale underflow with an out-of-range message

**File:** `crates/uno-capi/src/host_contract.rs:544-550`
**Issue:** The cast check rejects `scale` values that underflow to `0.0` (e.g. `1e-50`) with
"window size/scale out of f32 range", which describes overflow, not underflow. Callers see a
misleading `uno_last_error()`.
**Fix:** Use a message such as "window size/scale is not representable as a positive f32".

---

_Reviewed: 2026-12-18T18:00:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

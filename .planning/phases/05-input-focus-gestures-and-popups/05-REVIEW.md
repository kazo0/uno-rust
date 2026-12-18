---
phase: 05-input-focus-gestures-and-popups
reviewed: 2026-12-18T16:22:21Z
depth: standard
files_reviewed: 10
files_reviewed_list:
  - bindings/c/uno_generic.h
  - crates/uno-capi/src/host_contract.rs
  - crates/uno-capi/tests/host_contract.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/flyout_base.rs
  - crates/uno-element/src/tool_tip_service.rs
  - crates/uno-element/tests/flyout.rs
  - crates/uno-element/tests/tool_tip.rs
  - crates/uno-host/src/input_event.rs
  - size-budget.toml
findings:
  critical: 2
  warning: 5
  info: 4
  total: 11
  necessity: 0
status: issues_found
---

# Phase 05: Code Review Report

**Reviewed:** 2026-12-18T16:22:21Z
**Depth:** standard
**Files Reviewed:** 10
**Status:** issues_found

## Summary

Reviewed the ABI-05 host contract exports and wire types, the C header, the `ContentRoot`
root-visual lifecycle, `FlyoutBase` placement/lifecycle, `ToolTipService`, the host input
vocabulary and the size budget. The input validation at the C boundary is thorough and the
tests are extensive. Two correctness bugs stand out: `FlyoutBase` uses the ancestry predicate
with its arguments reversed when reacting to an element leaving the live tree (so removing a
descendant of the placement target closes the flyout), and `ContentRoot::set_root_visual`
accepts an element that is already another window's root (a root has no parent, so the
`AlreadyParented` guard does not catch it), corrupting both roots' registry/live-tree state.
The `FlyoutBase` transient pass-through element handling has two related defects (stale value
retained after close, and wrong root chosen in multi-window before the popup opens), and
`ShowAtWithOptions` overwrites the flyout's configured `ShowMode`.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Flyout closes when a descendant of the placement target leaves the live tree

**File:** `crates/uno-element/src/flyout_base.rs:967`
**Issue:** `is_self_or_ancestor(node, candidate)` (ui_element.rs:1364-1376) returns true when
`candidate` is `node` itself or an ancestor of `node` — i.e. the second argument is the
ancestor. `on_element_leaving` calls `is_self_or_ancestor(&leaving, &target)`, which is true
when `target` is an ancestor of `leaving`, i.e. when any **descendant** of the placement
target leaves the tree. `live_tree::leave` (live_tree.rs:148-171) calls `on_element_leaving`
for every element in the leaving subtree, so removing a child inside the placement target
spuriously hides the open flyout, even though the target is still live. The comment says the
intent is "A placement target leaving the live tree hides the flyout" (WinUI registers
`Unloaded` on the target itself).
**Fix:**
```rust
// target leaves, or an ancestor of target leaves (so target leaves with it)
if is_self_or_ancestor(&target, &leaving) {
    hide_internal(&flyout);
}
```

### CR-02: `set_root_visual` accepts an element already live as another window's root

**File:** `crates/uno-element/src/content_root.rs:360-390`
**Issue:** The guard `if root.parent().is_some()` rejects a child that is already parented,
but a root visual has **no parent** (`parent() == None`), so an element that is currently the
root of window A passes the guard and can be set as the root of window B via
`uno_window_set_content`. Consequences: `register_root` removes the entry for the same
element pointer (`roots.retain(|(p, _)| *p != ptr)` at line 157), stealing A's registry entry
so `root_state_for` now resolves the element to B's state (wrong size/scale); `live_tree::enter`
no-ops because `IN_LIVE_TREE` is already set; and later destroying A runs
`live_tree::leave` on the element while B still holds it as its root, unloading B's tree.
`live_tree::is_live` is not checked.
**Fix:** Reject an already-live root (or one that is already a registered root):
```rust
if let Some(root) = &root {
    if !is_ui_element(root) {
        return Err(LiveTreeError::NotUIElement);
    }
    if root.parent().is_some() || live_tree::is_live(root) {
        return Err(LiveTreeError::AlreadyParented);
    }
}
```
(If a distinct error variant is preferred for "already a root", map it to
`UNO_ERR_INVALID_ARGUMENT` in `map_live_tree_error`.)

## Warnings

### WR-01: Internally-owned `OverlayInputPassThroughElement` is never cleared on close

**File:** `crates/uno-element/src/flyout_base.rs:441-467, 937-952`
**Issue:** When `set_popup_light_dismiss_behavior` supplies the pass-through element itself it
sets `owns_overlay_pass_through_element = true` and writes the root visual to the flyout's
`OverlayInputPassThroughElement` property. `on_popup_closed` resets
`owns_overlay_pass_through_element = false` (line 944) but never clears the property. The
stale root visual therefore stays on the flyout forever: the flyout keeps a strong reference
to the old root visual, and on the next show `overlay_input_pass_through_element(flyout)`
returns `Some(old_root)` so the `is_none()` branch never replaces it, and the cleanup branch
(`else if owns`) can never run because `owns` was reset. Reusing the flyout on a different
root passes the old root's visual to the popup.
**Fix:** In `on_popup_closed`, if the flyout owns the element, clear it before resetting the
flag:
```rust
let owned = state(flyout, |state| state.owns_overlay_pass_through_element).unwrap_or(false);
if owned {
    let _ = set_overlay_input_pass_through_element(flyout, None);
}
state_mut(flyout, |state| {
    state.owns_overlay_pass_through_element = false;
    ...
});
```

### WR-02: Transient pass-through element resolves through `most_recent_root_state` before the popup opens

**File:** `crates/uno-element/src/flyout_base.rs:449-454`
**Issue:** `set_popup_light_dismiss_behavior` is called from `open_flyout` (line 824) *before*
`Popup::set_is_open` (line 870), so `root_state_for_element(popup)` returns `None` (the popup
is parentless and not yet registered as open). It then falls back to
`most_recent_root_state()`, which is whichever content root was registered last on the
thread. With two windows open, showing a transient flyout on the older window sets the
pass-through element to the *other* window's root visual. `open_flyout` already has the
target's `root_state` parameter and should pass it in.
**Fix:** Thread `root_state` into `set_popup_light_dismiss_behavior(flyout, &popup, root_state)`
(and from `update_state_to_show_mode` when a popup is open, resolve via
`popup::registered_root_state(&popup)`), instead of `most_recent_root_state()`.

### WR-03: `ShowAtWithOptions` overwrites a configured `ShowMode` with `Standard`

**File:** `crates/uno-element/src/flyout_base.rs:290-317` (called from `show_at_impl:806`)
**Issue:** `FlyoutShowOptions.ShowMode` defaults to `Auto` (`0`,
flyout_show_options.rs:140-146), and `show_at_with_options(..., None)` also supplies
`show_mode: 0`. `update_state_to_show_mode` maps `0 -> 1` and then writes the resolved value
back to the flyout's `ShowMode` property with `set_value_internal`. A flyout whose
`ShowMode` was set to `Transient` (`2`) and is then shown via `ShowAtWithOptions` without an
explicit `ShowMode` has its property permanently changed to `Standard` (`1`); a subsequent
plain `ShowAt` (which reads `show_mode(flyout)`) also uses `Standard`. Resolving `Auto` for
the current show should not persist the resolved value over the configured property.
**Fix:** Keep the resolved show-mode flags/state separate from the property, or only write the
property when the caller explicitly supplied a concrete (non-`Auto`) mode; resolve `Auto` to
the flyout's configured mode (default `Standard`) in a local variable.

### WR-04: Re-setting the same root visual unloads and reloads it

**File:** `crates/uno-element/src/content_root.rs:360-390`
**Issue:** `set_root_visual` has no early return when the requested root equals the current
root. Calling `uno_window_set_content(window, element)` twice with the same element (the root
has no parent, so the guard passes) executes `release_all_in_subtree(old)`,
`focus_manager::on_root_visual_leaving`, `live_tree::leave(old)`, then
`live_tree::enter(root)` — releasing pointer captures and focus, and queueing `Unloaded` then
`Loaded` for a tree that did not actually change.
**Fix:** Return `Ok(())` early when the new root is the same object as the current root
(`root` is `Some` and pointer-equal to `self.state.root_visual.borrow().as_ref()`).

### WR-05: `uno_window_create` silently truncates finite f64 width/height/scale to f32

**File:** `crates/uno-capi/src/host_contract.rs:530-547`
**Issue:** The export validates the `f64` arguments for finiteness and sign, then casts to
`f32`. A finite `f64` above `f32::MAX` (e.g. `1e39`) casts to `f32::INFINITY`;
`ContentRoot::set_size`/`set_rasterization_scale` reject the non-finite value and keep their
defaults, so `uno_window_create` returns `UNO_OK` while creating a `0 x 0` window (or leaving
scale at `1.0`). The ABI contract promises `UNO_ERR_INVALID_ARGUMENT` for invalid sizes/scales.
**Fix:** Validate the cast values before storing:
```rust
let (w, h, s) = (width as f32, height as f32, scale as f32);
if !w.is_finite() || !h.is_finite() || !s.is_finite() || s <= 0.0 {
    return Err(fail(UNO_ERR_INVALID_ARGUMENT, "window size/scale out of f32 range"));
}
```

## Info

### IN-01: Duplicated wire discriminant/flag constants across crates

**File:** `crates/uno-capi/src/host_contract.rs:34-102`
**Issue:** `UNO_INPUT_*` kind and flag constants are defined both here and in
`crates/uno-host/src/input_event.rs:17-85`, and are mirrored again into the generated C
header. They must stay numerically identical; a future edit to one crate that misses the
other silently misdecodes wire events (kind/device validation would pass for the wrong value).
**Fix:** Re-export the constants from `uno_host::input_event` (e.g. `pub use
uno_host::input_event::{UNO_INPUT_*};`) so cbindgen and validation share one source of truth.

### IN-02: Stale `#[allow(dead_code)]` on `popup_of`

**File:** `crates/uno-element/src/flyout_base.rs:1023`
**Issue:** `popup_of` is used at line 991 (`on_pointer_moved`), so the `#[allow(dead_code)]`
attribute is unnecessary and hides real dead code if the function later becomes unused.
**Fix:** Remove the attribute.

### IN-03: `is_open` set before `Popup::set_is_open` can fail

**File:** `crates/uno-element/src/flyout_base.rs:869-870`
**Issue:** `state.is_open = true` is stored before `Popup::set_is_open(&popup, true)?`. If the
popup open returns an error, the flyout is left reporting `IsOpen == true` with no open popup
and no `Opened`/`Closed` event to reset it. Currently hard to reach because the popup falls
back to `most_recent_root_state`, but the ordering is fragile.
**Fix:** Open the popup first and set `state.is_open = true` only on success (or roll the
flag back on `Err`).

### IN-04: `uno_window_destroy` discards `set_root_visual(None)` error

**File:** `crates/uno-capi/src/host_contract.rs:574`
**Issue:** `let _ = root.set_root_visual(None);` ignores the result, then removes and releases
the window handle regardless. If leaving the live tree fails (e.g. dispatcher queue
unavailable), the surviving element is not Unloaded and the documented invariant ("a
surviving element is Unloaded and can enter a later window") is violated silently.
**Fix:** Propagate the error through `map_live_tree_error` (or at minimum record it via
`fail` before removing the handle).

---

_Reviewed: 2026-12-18T16:22:21Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

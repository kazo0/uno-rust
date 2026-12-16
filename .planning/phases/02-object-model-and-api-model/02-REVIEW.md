---
phase: 02-object-model-and-api-model
reviewed: 2026-12-16T15:48:39Z
depth: standard
files_reviewed: 38
files_reviewed_list:
  - crates/uno-capi/src/handles.rs
  - crates/uno-capi/src/status.rs
  - crates/uno-capi/tests/capi.rs
  - crates/uno-capi/tests/threads.rs
  - crates/uno-element/src/canvas.rs
  - crates/uno-element/src/content_control.rs
  - crates/uno-element/src/control.rs
  - crates/uno-element/src/dependency_object_collection.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/item_collection.rs
  - crates/uno-element/src/panel.rs
  - crates/uno-element/src/text_block.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/ui_element_collection.rs
  - crates/uno-element/src/user_control.rs
  - crates/uno-element/tests/inheritance.rs
  - crates/uno-element/tests/loaded_order.rs
  - crates/uno-element/tests/tree.rs
  - crates/uno-props/src/class_vtable.rs
  - crates/uno-props/src/dependency_property.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/solid_color_brush.rs
  - crates/uno-props/src/text_formatting.rs
  - crates/uno-props/tests/attached.rs
  - crates/uno-props/tests/parent.rs
  - crates/uno-props/tests/precedence.rs
  - crates/uno-props/tests/reentrancy.rs
  - crates/uno-props/tests/store.rs
  - tools/xtask/src/port_status.rs
  - tracking/README.md
  - tracking/deviations/02-20-unset-value-is-clear-value.md
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json
findings:
  critical: 1
  warning: 2
  info: 3
  total: 6
  necessity: 2
status: issues_found
---

# Phase 02: Code Review Report (gap-closure re-review, plans 02-17..02-20)

**Reviewed:** 2026-12-16T15:48:39Z
**Depth:** standard
**Files Reviewed:** 38
**Status:** issues_found

## Summary

Incremental re-review of the gap-closure changes since `efc2ddebe8e2117d471b6f32b49f4bfc8f2e8129` (plans 02-17 content validation and collection removals, 02-18 owner-keyed ABI handles and post-release routing, 02-19 `IsTextScaleFactorEnabled` text-formatting family, 02-20 tracker extractor and completed-plan gate). I read every changed Rust file in full plus the changed tracking JSON and deviation record, and I inspected the `slotmap` 1.1.1 source for the semantics the new handle table relies on. Nothing was built or run for this review.

The four prior findings the plans targeted are closed:

- **CR-01** (content cycles / already-parented content): `validate_set` now runs from `check_writable` and `set_animated_value` before the store mutation; `ContentControl`/`UserControl` validate self, ancestor and already-parented content; `UIElementCollection` removals use `detach_child` and only clear a parent link they own.
- **CR-02** (cross-thread posted release): handles are issued from one process-wide `SlotMap` and posted releases carry the owning `ThreadId`; `drain_post_release` only returns the caller's entries.
- **WR-09** (exact type equality in text-formatting lookup): `is_text_block`, `is_rich_text_block`, `is_content_presenter` and `is_text_element` now use `is_assignable_from`.
- **WR-10** (`UIElementCollection::clear` live-owner check): `clear` returns `Result` and calls `check_live_owner` before mutating.

The remaining prior findings (WR-01..08, WR-11..15, IN-01..06) were not touched by these plans and stay open as recorded in `02-REVIEW-DISPOSITION.md`.

One critical defect sits in the handle resolution path that the 02-18 rewrite kept: `KeyData::from_ffi(0)` produces the key `(index 0, version 1)`, which is the first handle ever issued. Handle `0` is the ABI's documented null object reference, so passing it to any handle-taking export operates on the first live object — and `uno_post_release(0)` queues that object's handle for release on its owner's next pump. Two warnings cover a per-thread table memory regression from the process-wide key space and a RichTextBlock inconsistency in the new text-formatting family mapping.

## Critical Issues

### CR-01: Handle 0 aliases the first issued handle, so a null handle mutates or releases the first live object

**File:** `crates/uno-capi/src/handles.rs:94-96` (resolution used by `get`/`remove`/`push_token`/`remove_token`/`post_release`; also `crates/uno-capi/src/exports.rs:693-704,712-725`)
**Issue:** `key_of` calls `KeyData::from_ffi(handle)` with no validation. In `slotmap` 1.1.1, `from_ffi` does `let version = (value >> 32) | 1`, so `from_ffi(0)` yields `(idx 0, version 1)`. A fresh `SlotMap`'s first inserted key is also `(idx 0, version 1)` (`basic.rs:417`), whose `as_ffi()` is `0x1_0000_0000`. Handle `0` is the ABI's null object reference (`uno_set_object` treats `value_handle == 0` as null; `uno_get_object` writes `0` for a null property — `bindings/c/uno_generic.h:230,237`), yet every other export resolves it to the first live handle:
- `uno_release(0)` releases the first object's handle.
- `uno_set_f64(0, prop, v)` / `uno_get_f64(0, ...)` read or write the first object.
- `uno_post_release(0)` — the new owner-routing path — looks up `OWNERS.get((0, v1))`, finds the first handle's owner, queues `(owner, 0)`, and that owner's `uno_pump` drains it and calls `remove(0)`, releasing the first handle (`exports.rs:377-380`).

`from_ffi` also normalizes any even version with `| 1`, so a forged handle with version `2` aliases the live key `(same idx, version 3)`. The header only promises `UNO_ERR_STALE_HANDLE` for "never issued" handles (`bindings/c/uno_generic.h:38`), which 0 is. A C host that zero-initializes a handle and releases it on an error path (a common pattern, and the round-trip of `uno_get_object`'s null result) silently destroys the first object.
**Fix:** Validate the key before use; canonical handles round-trip through `as_ffi` exactly, and 0 never does:
```rust
fn key_of(handle: u64) -> Result<DefaultKey, i32> {
    let key: DefaultKey = KeyData::from_ffi(handle).into();
    if handle == 0 || key.data().as_ffi() != handle {
        return Err(fail(UNO_ERR_STALE_HANDLE, "stale or unknown handle"));
    }
    Ok(key)
}
```
Propagate the `Result` in `get`, `remove`, `post_release` (treat `Err` as a no-op), `push_token` and `remove_token`. Add a `crates/uno-capi/tests/capi.rs` case that creates one object, calls `uno_release(0)`, and asserts `UNO_ERR_STALE_HANDLE` and that the first object is still readable.

## Warnings

### WR-01: Per-thread handle table is a `SecondaryMap` sized by the process-wide slot high-water mark

**File:** `crates/uno-capi/src/handles.rs:42-44,109-117`
**Issue:** `HANDLES` changed from a per-thread `SlotMap` to a `SecondaryMap<DefaultKey, HandleEntry>` keyed by keys from the process-wide `OWNERS` slotmap. `SecondaryMap::insert` extends its `Vec<Slot<V>>` up to `key.idx()` (`slotmap-1.1.1/src/secondary.rs:307-309`) and never shrinks. A UI thread therefore allocates one `Slot<HandleEntry>` (about 40 bytes) for every slot index ever issued by *any* thread, not just its own handles. With N UI threads and a thread holding M live handles, each of the other threads pays O(M) memory for vacant slots; the table is also not reclaimed on `remove`. `slotmap`'s own docs recommend `SparseSecondaryMap` when values are sparse relative to keys.
**Fix:** Use `slotmap::SparseSecondaryMap<DefaultKey, HandleEntry>` (it performs the same version check in `get`, `sparse_secondary.rs:441-447`), or store a per-thread `HashMap<DefaultKey, HandleEntry>`. No other change is needed.

### WR-02: RichTextBlock is mapped for only one of the eight text-formatting family slots

**File:** `crates/uno-props/src/text_formatting.rs:59-97,102-222`
**Issue:** The new `IsTextScaleFactorEnabled` family adds `PROP_RICHTEXTBLOCK_ISTEXTSCALEFACTORENABLED` to `family_of` and a `is_rich_text_block` arm to `corresponding_property`. `RichTextBlock` owns all eight text-formatting DPs in the API model (`FontFamily`, `FontSize`, `FontStretch`, `FontStyle`, `FontWeight`, `Foreground`, `CharacterSpacing`, `IsTextScaleFactorEnabled` — `api/model/uno-api.json`, type 420), but the seven pre-existing families still omit RichTextBlock from both `family_of` and `corresponding_property`. As a result a `RichTextBlock` inherits `IsTextScaleFactorEnabled` from a `Control` ancestor but does not inherit `FontSize`/`Foreground`/..., and a `RichTextBlock` setting its own `FontSize` neither shadows nor propagates it to descendants — an inconsistency the new arm makes visible. This predates the diff for the other seven properties but is in the same mapping and was left half-updated by 02-19.
**Fix:** Add `PROP_RICHTEXTBLOCK_{CHARACTERSPACING,FONTFAMILY,FONTSIZE,FONTSTRETCH,FONTSTYLE,FONTWEIGHT,FOREGROUND}` to `family_of` and an `else if is_rich_text_block` arm (before `is_control`) to each of the seven `corresponding_property` matches, with a unit test mirroring `text_element_subtypes_resolve_family_properties`.

## Info

### IN-01: The completed-plan awaiting gate never fires for phase-scoped awaiting tokens

**File:** `tools/xtask/src/port_status.rs:533-563,739-744`
**Issue:** `completed_plan_ids` only collects `<id>-SUMMARY.md` stems (plan ids such as `02-13`). The tracking inventories use phase tokens for 60 of the 64 `awaiting:` dispositions (`awaiting:phase4:...` x52, `phase6` x6, `phase5` x2, `phase3`, `phase7`), and `tracking/upstream-tests/README.md:27` documents the form as `<phase-or-plan>`. When phase 3/4/... completes and produces `03-XX-SUMMARY.md` / `04-XX-SUMMARY.md`, none of those dispositions matches a plan-id stem, so the new gate stays silent — exactly the stale-awaiting state it exists to catch.
**Fix:** Also recognize phase tokens: map `phaseN` to the zero-padded phase directory prefix (`phase4` -> `04-`) and treat it as completed when that directory holds any `*-SUMMARY.md` (or require dispositions to use plan ids and reject `phaseN` tokens at parse time).

### IN-02: `UIElementCollection::set_at` duplicates the new `detach_child` logic

**File:** `crates/uno-element/src/ui_element_collection.rs:211-216` (compare `detach_child` at `63-74`)
**Issue:** `set_at` still inlines the same "parent names owner -> leave and clear" block that `remove_at`, `remove_at_end`, `clear` and `replace_all` now share through `detach_child`. Two copies of the owner-guard rule can drift (for example if the guard is tightened again).
**Fix:** Replace the inline block with `if let Value::Object(_) = &old { detach_child(Some(&owner), &old); }`.

### IN-03: Impossible-state guard — `Weak::upgrade` failure branch in `validate_content`

**File:** `crates/uno-element/src/content_control.rs:82-87`
**Category:** necessity
**Issue:** `validate_content` takes `object: &DependencyObject`, so a strong reference to the object is alive for the whole call; `Weak::upgrade` returns `None` only when the strong count is 0 (`crates/uno-base/src/refcount.rs:260-265`), so the upgrade can never fail here. The `else { return Ok(()) }` therefore only masks a missing `ContentHostData` (an object constructed with `DependencyObject::new(CONTENT_CONTROL_VTABLE)` instead of `create_content_control`), and in that case it silently skips the parent/cycle check (fail-open) while `sync_content_parent` later also skips the parent link. `self_weak.upgrade()` is provably `Some`; the missing-class-data case is a judgment call about whether the public constructor is supported.
**Fix:** Separate the two cases — `let data = object.class_data::<ContentHostData, _>(...).flatten();` and either `expect` the upgrade on the `Some(data)` branch, or treat a missing `ContentHostData` as an internal error rather than returning `Ok(())`.

### IN-04: Impossible-state guard — `OWNERS.as_mut()` is always `Some` in `handles::remove`

**File:** `crates/uno-capi/src/handles.rs:139-145`
**Category:** necessity
**Issue:** A key can only be in `HANDLES` if `insert` put it there, and `insert` fills `OWNERS` (`get_or_insert_with(SlotMap::new)`) before touching `HANDLES`; `OWNERS` is never reset to `None`. So when `remove` finds the entry in `HANDLES`, `owners.as_mut()` cannot be `None` — and if it ever were, the silent skip would leak the `OWNERS` entry (and its thread id) for the process lifetime. The `Option` wrapper exists only because `Mutex::new(None)` was needed for the `const` initializer.
**Fix:** `owners.as_mut().expect("OWNERS is populated before any key enters HANDLES").remove(key);` (or extract a helper that holds the invariant once).

---

_Reviewed: 2026-12-16T15:48:39Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

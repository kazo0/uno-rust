---
phase: 02-object-model-and-api-model
reviewed: 2026-12-16T05:41:05Z
depth: standard
files_reviewed: 162
files_reviewed_list:
  - .github/workflows/ci.yml
  - Cargo.lock
  - Cargo.toml
  - api/model/ids.lock
  - api/model/uno-api.json
  - api/sources/SOURCES.md
  - api/sources/defaults-check.md
  - api/sources/defaults.json
  - api/sources/idl-check.md
  - api/sources/overrides.json
  - api/sources/xamlom.json
  - apps/hello/Cargo.toml
  - bindings/c/uno.h
  - bindings/c/uno_generic.h
  - crates/uno-base/Cargo.toml
  - crates/uno-base/src/foreign.rs
  - crates/uno-base/src/lib.rs
  - crates/uno-base/src/refcount.rs
  - crates/uno-base/tests/lifetime.rs
  - crates/uno-capi/Cargo.toml
  - crates/uno-capi/cbindgen.toml
  - crates/uno-capi/src/exports.rs
  - crates/uno-capi/src/handles.rs
  - crates/uno-capi/src/lib.rs
  - crates/uno-capi/src/status.rs
  - crates/uno-capi/tests/capi.rs
  - crates/uno-dispatch/Cargo.toml
  - crates/uno-dispatch/src/dispatcher_queue.rs
  - crates/uno-dispatch/src/dispatcher_timer.rs
  - crates/uno-dispatch/src/lib.rs
  - crates/uno-dispatch/tests/dispatch.rs
  - crates/uno-element/Cargo.toml
  - crates/uno-element/src/activation.rs
  - crates/uno-element/src/canvas.rs
  - crates/uno-element/src/content_control.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/control.rs
  - crates/uno-element/src/dependency_object_collection.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/item_collection.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/namescope/mod.rs
  - crates/uno-element/src/namescope/name_scope_root.rs
  - crates/uno-element/src/namescope/name_scope_table.rs
  - crates/uno-element/src/namescope/name_scope_table_entry.rs
  - crates/uno-element/src/namescope/standard_name_scope_table.rs
  - crates/uno-element/src/namescope/template_name_scope_table.rs
  - crates/uno-element/src/namescope/template_namescope.rs
  - crates/uno-element/src/observable_vector.rs
  - crates/uno-element/src/panel.rs
  - crates/uno-element/src/routed_event.rs
  - crates/uno-element/src/routed_event_args.rs
  - crates/uno-element/src/text_block.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/ui_element_collection.rs
  - crates/uno-element/src/user_control.rs
  - crates/uno-element/src/visual_tree_helper.rs
  - crates/uno-element/tests/activation.rs
  - crates/uno-element/tests/collections.rs
  - crates/uno-element/tests/inheritance.rs
  - crates/uno-element/tests/lifetime.rs
  - crates/uno-element/tests/loaded_order.rs
  - crates/uno-element/tests/namescope.rs
  - crates/uno-element/tests/routed.rs
  - crates/uno-element/tests/tree.rs
  - crates/uno-host/Cargo.toml
  - crates/uno-host/src/lib.rs
  - crates/uno-meta/Cargo.toml
  - crates/uno-meta/src/dynamic_metadata.rs
  - crates/uno-meta/src/generated.rs
  - crates/uno-meta/src/lib.rs
  - crates/uno-meta/src/metadata_api.rs
  - crates/uno-meta/tests/meta.rs
  - crates/uno-props/Cargo.toml
  - crates/uno-props/src/class_vtable.rs
  - crates/uno-props/src/dependency_object.rs
  - crates/uno-props/src/dependency_property.rs
  - crates/uno-props/src/inherited_properties.rs
  - crates/uno-props/src/lib.rs
  - crates/uno-props/src/modified_value.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/solid_color_brush.rs
  - crates/uno-props/src/text_formatting.rs
  - crates/uno-props/src/theming.rs
  - crates/uno-props/src/value.rs
  - crates/uno-props/tests/attached.rs
  - crates/uno-props/tests/precedence.rs
  - crates/uno-props/tests/reentrancy.rs
  - crates/uno-props/tests/store.rs
  - crates/uno-types/Cargo.toml
  - crates/uno-types/src/color_conversions.rs
  - crates/uno-types/src/corner_radius.rs
  - crates/uno-types/src/duration.rs
  - crates/uno-types/src/geometry.rs
  - crates/uno-types/src/grid_length.rs
  - crates/uno-types/src/key_time.rs
  - crates/uno-types/src/known_colors.rs
  - crates/uno-types/src/lib.rs
  - crates/uno-types/src/matrix.rs
  - crates/uno-types/src/string_conversions.rs
  - crates/uno-types/src/types.rs
  - crates/uno-types/src/uri.rs
  - crates/uno-types/tests/converters.rs
  - spikes/s06-reentrancy/README.md
  - spikes/s08-api-model/README.md
  - tests/c/capi_harness.c
  - tests/c/header_smoke.c
  - tools/api-gen/Cargo.toml
  - tools/api-gen/src/lib.rs
  - tools/api-gen/tests/model.rs
  - tools/defaults-extract/README.md
  - tools/defaults-extract/defaults.cs
  - tools/xamlom-extract/Program.cs
  - tools/xamlom-extract/README.md
  - tools/xamlom-extract/XamlomExtract.csproj
  - tools/xamlom-extract/run.ps1
  - tools/xamlom-extract/upstream/Directory.Build.props
  - tools/xamlom-extract/upstream/OM/OM.csproj
  - tools/xamlom-extract/upstream/XamlOM.AutoSuggestBox/XamlOM.AutoSuggestBox.csproj
  - tools/xamlom-extract/upstream/XamlOM.Controls/XamlOM.Controls.csproj
  - tools/xamlom-extract/upstream/XamlOM.ExCore/XamlOM.ExCore.csproj
  - tools/xamlom-extract/upstream/XamlOM/XamlOM.csproj
  - tools/xtask/Cargo.toml
  - tools/xtask/src/capi.rs
  - tools/xtask/src/main.rs
  - tools/xtask/src/port_status.rs
  - tools/xtask/src/stub_gate.rs
  - tracking/README.md
  - tracking/deviations/02-03-converter-winui-differs.md
  - tracking/deviations/02-08-default-values.md
  - tracking/deviations/02-09-store-winui-differs.md
  - tracking/deviations/02-11-reentrant-notification-queued.md
  - tracking/deviations/02-13-iterative-enter-leave.md
  - tracking/deviations/02-13-removed-handler-skipped.md
  - tracking/deviations/02-13-routed-raise-not-live.md
  - tracking/deviations/02-16-duplicate-name-error.md
  - tracking/deviations/README.md
  - tracking/upstream-tests/README.md
  - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.AttachedPropagation.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyPropertyDetailsCollection.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_Matrix.cs.json
findings:
  critical: 2
  warning: 15
  info: 6
  total: 23
  necessity: 1
status: issues_found
---

# Phase 02: Code Review Report

**Reviewed:** 2026-12-16T05:41:05Z
**Depth:** standard
**Files Reviewed:** 162
**Status:** issues_found

## Summary

Scope: the 162 files changed by the 16 Phase 02 plans (diff base `6e3dfa0`). I read every hand-written Rust crate in full: uno-base, uno-capi, uno-dispatch, uno-element, uno-host, uno-meta (except `generated.rs`), uno-props, and the uno-types converters (I skimmed `geometry.rs`, `uri.rs` and `known_colors.rs` for indexing and panic paths only). I also read `tools/api-gen/src/lib.rs`, `tools/xtask/src/{capi,stub_gate}.rs`, the check path of `tools/xtask/src/port_status.rs`, the CI workflow, the C harness and the deviation register. I did not read the generators' outputs (`generated.rs`, `uno-api.json`, `ids.lock`, `xamlom.json`, `defaults.json`, `uno.h`, `uno_generic.h`) in full. I grepped them to test specific claims: struct field order, struct defaults, and type IDs. I spot-checked `tools/defaults-extract/defaults.cs` and `tools/xamlom-extract/Program.cs` where a finding depended on them. I skimmed the tracking JSON inventories and the test files only for reliability problems. Nothing was built or run for this review.

The refcount and release machinery in `uno-base`, and the borrow discipline in the property store, are careful and hold up. The worst defects are at the edges:

- Content hosts link a child to a parent without the parent and cycle checks that `UIElementCollection` enforces. A cycle created through `uno_set_object` makes the parent walks loop forever.
- The cross-thread post-release queue is process-global, but handle tables are per thread. That can release the wrong object.

Several warnings concern lifecycle mismatches: re-init, observers that are never unregistered, and drops under a held borrow. One latent generator bug would scramble non-uniform Thickness, Size and CornerRadius defaults on the next WinUI bump.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: ContentControl/UserControl content takes any UIElement as a child with no parent or cycle check, so an element can become its own ancestor

**File:** `crates/uno-element/src/content_control.rs:83-93` (also `user_control.rs:55-63`)
**Issue:** `sync_content_parent` calls `new.set_parent(Some(&host))` on any UIElement content. `UIElementCollection::check_child` (`ui_element_collection.rs:118-142`) rejects two cases that this path accepts:
- **Content that already has a parent.** The element is taken from its Panel. The Panel's collection still holds it, and a later `UIElementCollection::remove_at` (`ui_element_collection.rs:213-216`) clears the parent link without checking that the parent is that Panel. The ContentControl's link is wiped while the ContentControl still holds the content.
- **Content that is the host or one of its ancestors** (`cc.set_content(Value::Object(cc.clone()))`, or A.Content = B with B.Content = A). This makes a parent cycle. Every parent walk then loops forever:
  - `raise_routed_event` (`event_manager.rs:310-313`)
  - `inherited_walk` (`inherited_properties.rs:139-145`)
  - `inherited_properties_set_on_chain` (`inherited_properties.rs:258-270`)
  - `find_name` (`namescope/mod.rs:128-134`)
  - the cycle check itself (`ui_element_collection.rs:134-140`)

  It also leaks through a strong reference cycle. It is reachable from C through `uno_set_object(cc, UNO_PROP_CONTENTCONTROL_CONTENT, cc)`, so a host can hang the process. WinUI rejects content that already has a parent (`AG_E_MANAGED_ELEMENT_ASSOCIATED`). The hook runs after the store mutation, so it cannot refuse the set; validation has to happen earlier.

**Fix:** Add a pre-mutation validation slot to `ClassVTable` (for example `validate_set: Option<fn(&DependencyObject, PropertyIndex, &Value) -> Result<(), PropertyError>>`) and call it from `check_writable` in `property_system.rs:338-344`. Implement it for the content properties with the same rules as `check_child`:
```rust
fn validate_content(host: &DependencyObject, prop: PropertyIndex, v: &Value) -> Result<(), PropertyError> {
    if let Value::Object(child) = v && is_ui_element(child) {
        if child.parent().is_some_and(|p| !std::ptr::eq(&*p, host)) { return Err(PropertyError::AlreadyParented); }
        let mut a = Some(/* host strong */); while let Some(n) = a { if std::ptr::eq(&*n, &**child) { return Err(PropertyError::Cycle); } a = n.parent(); }
    }
    Ok(())
}
```
Also make `UIElementCollection` removal clear the parent only when `child.parent()` is the owner, as `set_at` already does at line 199.

### CR-02: Posted releases from one UI thread can be drained by another thread and release an unrelated object

**File:** `crates/uno-capi/src/handles.rs:41-49,137-151`, `crates/uno-capi/src/exports.rs:377-381`
**Issue:** The handle table (`HANDLES`) and the UI-thread id are thread-local, and `UI_THREADS` explicitly records several initialized threads. `POST_RELEASE`, however, is one process-wide `Mutex<Vec<u64>>`, and every `uno_pump` drains all of it into *its own* thread's table. Slotmap keys are `(index, version)` local to each table. A handle minted on thread A and posted for release can be drained by thread B, where the same `u64` can name a live, unrelated object (B's first allocation is also `index 1, version 1`). B then releases the wrong object, its host later sees `UNO_ERR_STALE_HANDLE` for a handle it still owns, and A's object leaks. The test suite already runs `init()` on many test threads in one process (`crates/uno-capi/tests/capi.rs`). It avoids failures only because just one test calls `uno_pump`.
**Fix:** Key the queue by the owning thread and drain only the current thread's entries, or refuse `uno_init` on a second thread:
```rust
static POST_RELEASE: Mutex<Vec<(ThreadId, u64)>> = Mutex::new(Vec::new());
// post_release: there is no way to know the owner from another thread, so require the owner
// to be passed, or encode the owning UI thread's index into the high bits of the handle.
pub fn drain_post_release() -> Vec<u64> {
    let me = std::thread::current().id();
    let mut q = POST_RELEASE.lock().unwrap_or_else(|p| p.into_inner());
    let (mine, rest): (Vec<_>, Vec<_>) = q.drain(..).partition(|(t, _)| *t == me);
    *q = rest; mine.into_iter().map(|(_, h)| h).collect()
}
```
The simplest correct option is a single-UI-thread invariant: `bind_ui_thread` returns `UNO_ERR_WRONG_THREAD` when another thread is already bound.

## Warnings

### WR-01: `uno_set_foreign` calls the host's release callback when the set fails

**File:** `crates/uno-capi/src/exports.rs:756-759`
**Issue:** The `ForeignRef` is built before validation. If `set_value` fails (unknown property, property not on the type, read-only, or kind mismatch), the `Value::Foreign` is dropped inside `set_value` and `ForeignRef::drop` calls `release(ud)`. The caller gets an error code and will usually free `ud` itself, which is a double release or use-after-free on the host side. The header documents the callback as running "when the core drops the value". It does not say that ownership passes even when the call fails.
**Fix:** Resolve the property and check `value_kind == VALUE_KIND_FOREIGN`, writability and type before building the `ForeignRef`. Alternatively, on `Err` recover the `Rc` (`Rc::try_unwrap`) and `std::mem::forget` the inner `ForeignRef` so the release does not run. Then document that ownership passes only on `UNO_OK`.

### WR-02: Releasing a handle drops its subscriptions but leaves the observers registered on the object

**File:** `crates/uno-capi/src/exports.rs:88-94,181-187`
**Issue:** `release_entry` removes each `Subscription` and calls its `release`, but never calls `object.unregister_property_changed_callback`. If the object outlives the handle (it sits in a tree, or `uno_get_object` minted another handle), its `observers` list keeps one dead entry per subscription forever. The trampoline runs on every change of that property and does a linear scan of `SUBSCRIPTIONS` that finds nothing. This is an unbounded leak in long-running hosts that subscribe and release repeatedly.
**Fix:** In `release_entry`, take the `Subscription`s and call `object.unregister_property_changed_callback(sub.property, sub.token)` before `drop(object)`.

### WR-03: ObservableVector drops removed items while its `items` borrow is held, so a re-entrant release callback panics

**File:** `crates/uno-element/src/observable_vector.rs:141,177,190,218,233`
**Issue:** `set_at` (`items[i] = value`), `remove_at` (`items.remove(i)`), `remove_at_end` (`items.pop()`), `clear` and `replace_all` drop the displaced `Value`s while `self.items` is mutably borrowed. Dropping the last `Value::Object` frees the object. That runs its `Value::Foreign` and event-handler `release` callbacks, which may re-enter the core and read the same collection (`size`/`get_at` call `items.borrow()`). The result is a `BorrowError` panic. This contradicts the module doc ("releases the list borrow, then notifies") and ADR 0003 rule 5, which `property_system.rs` follows by returning displaced values out of `with_entry`.
**Fix:** Move the values out inside the borrow and drop them after it:
```rust
let old = { let mut items = self.items.borrow_mut(); let i = checked_item_index(index, items.len())?; std::mem::replace(&mut items[i], value) };
drop(old);
// clear: let old = std::mem::take(&mut *self.items.borrow_mut()); drop(old);
```

### WR-04: Dropping an older `DispatcherQueue` tears down the thread's newer queue

**File:** `crates/uno-dispatch/src/dispatcher_queue.rs:89-97`
**Issue:** `Inner::drop` sets the thread's `CURRENT` to `None` whenever it runs on the owning thread, whatever queue `CURRENT` now holds. The documented sequence "create_on_current_thread replaces any queue previously created on this thread" followed by dropping the old handle leaves the thread with no dispatcher. `uno_init` works around this by dropping first (`exports.rs:352-354`), but every other caller of the public API hits it.
**Fix:** Clear only the queue's own state:
```rust
let _ = CURRENT.try_with(|c| { let mut c = c.borrow_mut(); if c.as_ref().is_some_and(|s| s.id == self.id) { *c = None; } });
```

### WR-05: Calling `uno_init` again stops Loaded/Unloaded for good and can stop unrelated timers

**File:** `crates/uno-element/src/event_manager.rs:72-74,213-226`; `crates/uno-host/src/lib.rs:202,213`; `crates/uno-dispatch/src/dispatcher_timer.rs:168-171`
**Issue:** `uno_init` explicitly supports re-initialization. That drops the old `Dispatcher` along with its posted work.
- If a `raise_pending_events` item was pending, `PENDING.work_queued` stays `true` forever, `schedule()` always returns early, and Loaded/Unloaded are never raised on that thread again. The `ponytail:` comment names this ceiling, but the public C API reaches it.
- `TimerId`s restart at 0 in the new `Dispatcher`. A `DispatcherTimer` started before re-init still holds an old id. `stop()` or `reschedule()` then calls `remove_timer` with an id that now names another timer, and removes it.

**Fix:** Tag `work_queued` and the stored `TimerId` with the queue id (`ThreadState.id`). Treat a mismatch as "not queued" or "no host timer". Alternatively, draw `TimerId` from a process-global counter.

### WR-06: Timer due-time arithmetic overflows for large intervals

**File:** `crates/uno-host/src/lib.rs:215,247,249`; `crates/uno-dispatch/src/dispatcher_timer.rs:167`
**Issue:** `DispatcherTimer::reschedule` saturates `ticks * 100` to `u64::MAX` (for example `TimeSpan.MaxValue`, a common "never" interval). `add_timer` then computes `self.now_ns + interval_ns`, and `take_due` computes `t.due_ns += t.interval_ns` and `now + t.interval_ns`. In debug builds that panics; under `uno_pump` it surfaces as `UNO_ERR_PANIC`. In release builds it wraps, so the "never" timer is due immediately and fires on every pump.
**Fix:** Use `saturating_add` in all three places, and treat `u64::MAX` as never due in `next_wake`.

### WR-07: DispatcherTimer Tick calls handlers that an earlier handler in the same tick removed or stopped

**File:** `crates/uno-dispatch/src/dispatcher_timer.rs:67-77`
**Issue:** `on_host_timer` copies `(f, ctx)` for every handler and calls them all. A handler removed with `remove_tick` by an earlier handler is still invoked, and its `ctx` may already be freed by the host. Handlers also keep running after an earlier handler calls `stop()`. The event manager deliberately skips removed handlers for exactly this reason (`tracking/deviations/02-13-removed-handler-skipped.md`), so the two dispatch paths disagree.
**Fix:** Snapshot the tokens too, and before each call re-check `state.borrow().handlers.iter().any(|h| h.token == token) && state.borrow().running`.

### WR-08: Struct defaults are extracted in C++ initializer order but read in alphabetical field order

**File:** `tools/defaults-extract/defaults.cs:397-411,533-538`; `crates/uno-props/src/value.rs:97-156`; `tools/api-gen/src/lib.rs:947-961`
**Issue:** `ParseStructConstants` emits the numbers in WinUI's initializer order: `XTHICKNESS{left,top,right,bottom}`, `XSIZEF{width,height}`, `XCORNERRADIUS{topLeft,topRight,bottomRight,bottomLeft}`. `xamlom-extract` sorts struct fields alphabetically (`Program.cs:338`), and both `struct_from_fields` and `uno-capi`'s `struct_components` read the array in that alphabetical order (Bottom, Left, Right, Top; Height, Width; BottomLeft, BottomRight, TopLeft, TopRight). `api-gen` checks only the field count. All 15 current struct defaults in `generated.rs` are uniform, a Point, or a FontWeight, so nothing is wrong today. A non-uniform Thickness, Size or CornerRadius default from the next WinUI pin would be silently scrambled; a Size would have width and height swapped.
**Fix:** In `defaults-extract`, map each WinUI struct's initializer order to the model's sorted field names (a per-struct table: `Thickness: [Left,Top,Right,Bottom]`) and emit in model order. Add an `api-gen` test with a non-uniform Thickness default.

### WR-09: Text formatting family lookup uses exact type equality, so TextElement subclasses never match

**File:** `crates/uno-props/src/text_formatting.rs:96-99`
**Issue:** `is_text_block`, `is_content_presenter` and `is_text_element` compare `ty == TypeIndex(...)`, while `is_control` uses `is_assignable_from`. `TextElement` is abstract, so no live object ever has that exact type: Run, Span, Paragraph and Hyperlink never resolve a family property, and inherited FontSize/Foreground never reach them. The same applies to ContentPresenter subclasses and any dynamic subtype. WinUI's `GetCorrespondingInheritedProperty` tests by type (`OfTypeByIndex`).
**Fix:** Use `is_assignable_from(TypeIndex(TYPE_X), ty)` for all four checks, keeping the current precedence order.

### WR-10: `UIElementCollection::clear` skips the live-owner dispatcher check

**File:** `crates/uno-element/src/ui_element_collection.rs:246-256`
**Issue:** Every other mutation calls `check_live_owner` first, because Unloaded cannot be scheduled without a queue. `clear` does not. On a live owner with no dispatcher, `live_tree::leave` runs, `queue_unloaded`'s `schedule()` failure is ignored, and the captured Unloaded raises sit in `PENDING.unloaded` until some later pump, holding strong references to the removed elements.
**Fix:** Return `Result<(), CollectionError>` and call `check_live_owner(Self::owner(collection).as_ref())?` before the loop, as `remove_at` does.

### WR-11: `UIElementCollection::replace_all` rejects lists that include the current children

**File:** `crates/uno-element/src/ui_element_collection.rs:269-276`
**Issue:** `check_child` runs on every new item *before* the old children's parent links are cleared, so an item that is already a child of this owner fails with `AlreadyParented`. Reordering children, `ReplaceAll([b, a])` on `[a, b]`, is impossible. WinUI's `ReplaceAll` is Clear followed by Append, so the existing children are valid. The deviation register does not record this.
**Fix:** In the validation pass, accept an item whose `parent()` is `owner`. Then clear the old links, set the new ones, and call `leave` and `enter` only for elements that actually left or joined.

### WR-12: `uno_set_struct` silently coerces out-of-range and fractional components

**File:** `crates/uno-capi/src/exports.rs:248-253,256,269-270,293`
**Issue:** `c(i)? as u8`, `as u16` and `as i32` saturate or truncate. Color `300.0` becomes `255`, `-1.0` and `NaN` become `0`, GridUnitType `1.9` becomes Pixel, Duration type `2.5` becomes Forever, and FontWeight `70000` becomes `65535`. A trust-boundary API accepts malformed data instead of returning `UNO_ERR_INVALID_ARGUMENT`.
**Fix:** Validate before casting:
```rust
let byte = |v: f64| (v.fract() == 0.0 && (0.0..=255.0).contains(&v)).then_some(v as u8);
```
Apply the same check for the enum discriminants and FontWeight (1 to 999), and return `None` on failure.

### WR-13: `uno_register_property` accepts any value kind and flags, and an unknown owner reports the wrong status code

**File:** `crates/uno-capi/src/exports.rs:914-944`; `crates/uno-props/src/dependency_property.rs:153-159`; `crates/uno-capi/src/status.rs:82-88`
**Issue:**
- `value_kind` and `flags` come straight from C and are not checked. A kind such as `999` or `UNO_VALUE_KIND_NAMED` (8) registers a property that can never hold a non-null value; the name is then taken for good, because there is no unregister. `PROP_FLAG_READ_ONLY` makes a custom property that nothing can ever set.
- An unknown `owner_type_id` maps to `PropertyError::NotOnType`, which becomes `UNO_ERR_UNKNOWN_PROPERTY` instead of `UNO_ERR_UNKNOWN_TYPE`. `map_meta_error`, which would map it correctly, is never called.

**Fix:** Reject kinds outside the set `{1,2,3,4,5,6,7,9,10,11}` and flags outside `ATTACHED | INHERITS` with `UNO_ERR_INVALID_ARGUMENT`. Add a `PropertyError::UnknownType` variant, or check `type_info(owner)` in the export and return `UNO_ERR_UNKNOWN_TYPE`.

### WR-14: CI jobs have no timeout, and the workflow never gates a pull request

**File:** `.github/workflows/ci.yml:3-6,12,88,109,139`
**Issue:** None of the four jobs (`size`, `miri`, `capi`, `image-diff`) sets `timeout-minutes`. A hung test or Miri run burns the default 6-hour limit; given CR-01, an infinite parent walk in a test would do exactly that. The workflow triggers only on `push` to `main` and `workflow_dispatch`, so the clippy, stub, drift and port-status gates run after the code has landed. I could not read `cicd-review-patterns.md`; I checked the fallback list instead. Actions are SHA-pinned and `cargo install` uses `--locked`.
**Fix:** Add `timeout-minutes:` to each job (for example 30 for `size`, `capi` and `image-diff`, 45 for `miri`), and add a `pull_request:` trigger for `main`.

### WR-15: `Duration::add` and `subtract` can overflow

**File:** `crates/uno-types/src/duration.rs:41,51`
**Issue:** `a + b` and `a - b` on `i64` ticks panic in debug builds and wrap in release builds. Uno's TimeSpan arithmetic throws `OverflowException`.
**Fix:** Use `checked_add`/`checked_sub` and return `Option<Duration>` (or a `Result`), as WinUI's HRESULT-returning arithmetic does.

## Info

### IN-01: `map_meta_error` is never called

**File:** `crates/uno-capi/src/status.rs:82-88`
**Issue:** Nothing calls it. The only metadata registration path, `uno_register_property`, goes through `PropertyError` instead (see WR-13).
**Fix:** Use it in `uno_register_property`, or delete it.

### IN-02: Two separate `DependencyObject` vtables

**File:** `crates/uno-props/src/solid_color_brush.rs:26-34`, `crates/uno-element/src/dependency_object_collection.rs:30-38`
**Issue:** Each crate defines its own `static` `ClassVTable` for `TYPE_DEPENDENCYOBJECT`, so base-chain identity (`ptr::eq` on vtables) differs depending on which crate built the object.
**Fix:** Export one `DEPENDENCY_OBJECT_VTABLE` from `uno-props` and reuse it in `uno-element`.

### IN-03: `port-status` keys test results by short name, so a same-named passing test can hide a failing one

**File:** `tools/xtask/src/port_status.rs:511-526`
**Issue:** `parse_test_log` keeps only the last `::` segment. Two tests with the same function name in different crates or modules overwrite each other, and whichever line comes last decides. A ported test that fails can be reported `ok`. CI's own `cargo test` step still fails the build, but `--test-log` runs elsewhere do not.
**Fix:** Key by the full path, or by `(crate, name)`, and resolve the expected test through `crate_of`.

### IN-04: `struct_from_fields` has no GridLength or Duration arm

**File:** `crates/uno-props/src/value.rs:97-156`
**Issue:** A future `DefaultValue::Struct` for `GridLength` or `Duration` would fall through to the zero value. GridLength's zero is `{Star, 1}`, so a non-default literal would be silently lost. No such default exists today (checked in `generated.rs`).
**Fix:** Add both arms, mirroring `struct_from_components` in `exports.rs:255-277`.

### IN-05: The C harness wrapper truncates the exit code to `u8`

**File:** `tools/xtask/src/capi.rs:175`
**Issue:** `ExitCode::from(code as u8)` maps an exit code of 256 to 0, which reports success. The current harness returns only 0 or 1, so this is latent.
**Fix:** `ExitCode::from(if code == 0 { 0 } else { 1 })`.

### IN-06: The two namescope table types are identical

**File:** `crates/uno-element/src/namescope/standard_name_scope_table.rs:22-60`, `crates/uno-element/src/namescope/template_name_scope_table.rs:22-61`
**Category:** necessity
**Issue:** Generality without instantiation. `StandardNameScopeTable` and `TemplateNameScopeTable` have identical fields and method bodies, both delegating to `register_in_map` and `lookup_in_map`. The `NameScopeTable` trait and `Box<dyn NameScopeTable>` in `name_scope_root.rs:34` distinguish nothing that the `NameScopeType` key does not already encode. This is a judgment call: Phase 4's shared `TemplateContent` index may make the template table differ.
**Fix:** Use one concrete table type until the template table actually diverges, and keep `NameScopeType` as the discriminator.

---

_Reviewed: 2026-12-16T05:41:05Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

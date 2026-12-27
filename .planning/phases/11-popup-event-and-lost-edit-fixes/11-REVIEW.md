---
phase: 11-popup-event-and-lost-edit-fixes
reviewed: 2026-12-27T09:09:42Z
depth: standard
files_reviewed: 60
files_reviewed_list:
  - crates/uno-binding/src/binding_expression.rs
  - crates/uno-element/src/automation/framework_element_automation_peer.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/context_menu_processor.rs
  - crates/uno-element/src/control.rs
  - crates/uno-element/src/direct_manipulation.rs
  - crates/uno-element/src/dropdowns/combo_box.rs
  - crates/uno-element/src/dropdowns/combo_box_event_args.rs
  - crates/uno-element/src/dropdowns/mod.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/flyout_base.rs
  - crates/uno-element/src/flyout_presenter.rs
  - crates/uno-element/src/flyout_presenter_automation_peer.rs
  - crates/uno-element/src/focus_manager.rs
  - crates/uno-element/src/framework_element.rs
  - crates/uno-element/src/gesture_events.rs
  - crates/uno-element/src/gesture_input.rs
  - crates/uno-element/src/items_control.rs
  - crates/uno-element/src/keyboard.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/live_tree.rs
  - crates/uno-element/src/menu_flyout_presenter.rs
  - crates/uno-element/src/menu_flyout_presenter_automation_peer.rs
  - crates/uno-element/src/menu_flyout_sub_item.rs
  - crates/uno-element/src/navigation/navigation_view.rs
  - crates/uno-element/src/navigation/navigation_view_item.rs
  - crates/uno-element/src/pointer_input.rs
  - crates/uno-element/src/popup.rs
  - crates/uno-element/src/popup_root.rs
  - crates/uno-element/src/selectors/selector.rs
  - crates/uno-element/src/selectors/selector_automation_peer.rs
  - crates/uno-element/src/selectors/selector_item.rs
  - crates/uno-element/src/text_block.rs
  - crates/uno-element/src/text_editing/mod.rs
  - crates/uno-element/src/text_editing/number_box.rs
  - crates/uno-element/src/text_editing/password_box.rs
  - crates/uno-element/src/text_editing/text_box.rs
  - crates/uno-element/src/text_editing/text_event_args.rs
  - crates/uno-element/src/text_editing/text_selection.rs
  - crates/uno-element/src/text_input.rs
  - crates/uno-element/src/tool_tip.rs
  - crates/uno-element/src/tool_tip_service.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/ui_element_collection.rs
  - crates/uno-element/src/virtualization/item_container_generator.rs
  - crates/uno-element/src/visual_state_manager.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/key_map.rs
  - crates/uno-props/src/inherited_properties.rs
  - crates/uno-props/src/namescope/mod.rs
  - crates/uno-props/src/namescope/name_scope_root.rs
  - crates/uno-props/src/namescope/name_scope_table.rs
  - crates/uno-props/src/namescope/standard_name_scope_table.rs
  - crates/uno-props/src/namescope/template_name_scope_table.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/theming.rs
  - crates/uno-styling/src/framework_theming.rs
  - crates/uno-styling/src/theme_resource.rs
  - crates/uno-xamlc/src/theme/created.rs
findings:
  critical: 1
  warning: 5
  info: 1
  total: 7
  necessity: 0
status: issues_found
---

# Phase 11: Code Review Report

**Reviewed:** 2026-12-27T09:09:42Z
**Depth:** standard, with a cross-file look where a call crosses crates
**Files Reviewed:** 60 (`9c615651..b8017c8e`, product source without generated files)
**Status:** issues_found

## Summary

Four of the seven findings (CR-01, WR-01 to WR-03) have one cause. Plan 11-11 commits an edited NumberBox or editable ComboBox inside `live_tree::leave`. So `ValueChanged` and `TextSubmitted` now run while the caller of `leave` is half done. In WinUI they come one dispatcher pass later. Plan 11-11 made `leave` itself and `UIElementCollection::remove_at` safe for this. `close_popup`, `set_at`, `clear`, `replace_all` and `FlyoutBase::show_at` are not.

The cause is partly older: by the record `09-26-binding-lost-focus.md`, a source setter of a `{Binding}` could already run inside `leave`. This phase adds two public control events, which are a more usual place for app code that opens or removes something. WR-04 and WR-05 are older defects next to a check that this phase added in a place that does not cover them. The base commit was read for comparison, not tested.

No security defect was found. The new event arguments and automation peers carry no password.

**How the findings were proven.** All seven findings were reproduced with small temporary tests on `b8017c8e` (debug build, Windows). They were copies of `lost_edits.rs`, `text_events.rs` and `tool_tip.rs` with cases added, and they are deleted. The NumberBox cases use the minimal template of `lost_edits.rs`. The same paths with an editable ComboBox follow from the code and were not run. The full suite was not run. The proposed fixes are sketches and were not built.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: A popup that a commit handler opens again stays painted for good

**Classification:** BLOCKER
**File:** `crates/uno-element/src/popup.rs:633-695` (the leave at 661, the reset at 663-666)

**Issue:** `close_popup` calls `live_tree::leave(child)` and then clears `open_root` and `is_light_dismiss`. If app code sets `IsOpen = true` during that leave, `open_popup` runs to its end: the popup is in the root's open list again and its child is live. Then `close_popup` goes on and clears the state of the new open.

**Trigger:** a `Popup` with an edited NumberBox. The app sets `IsOpen = false`, and its `ValueChanged` handler sets `IsOpen = true`, for example because the number is not acceptable.

**Seen in the test:**

| Step | Result |
|---|---|
| After the first close | `IsOpen` is true and the popup is shown |
| Light-dismiss popup, press outside, then Escape | It stays open: `is_light_dismiss` was cleared, so the user cannot dismiss it |
| App sets `IsOpen = false` again | `IsOpen` is false and the child has left the tree, but the popup is still in `GetOpenPopups` |
| Next frame | All 40,000 pixels of the 200 x 200 child are still painted (0 without the reopen) |

The second close finds no `open_root`, so it skips `remove_popup`. The popup root draws every popup in its list without a check of `IsOpen` (`popup_root_for_each_child`, `popup_root.rs:112`). The dead picture covers the page until the app opens and closes that popup once more. It takes no input, because the hit test does check `IsOpen`.

Control: the same reopen from a `Popup.Closed` handler works. It is rated Critical because the user sees a broken window and has no way out of it; no data is lost.

**Fix:** let the open wait until the close is complete.

```rust
// popup_property_changed, PROP_POPUP_ISOPEN
if new_open {
    // App code opened it again while its child left: open when the close is complete.
    if popup.class_data_mut::<PopupState, _>(|s| {
        s.reopen = s.closing;
        s.closing
    }).unwrap_or(false) {
        return;
    }
    finish_open(&popup, suppress); // the present body of this branch
} else {
    close_popup(&popup, suppress);
    // ... flyout and tooltip notifications as now ...
    let reopen = popup
        .class_data_mut::<PopupState, _>(|s| !s.closing && std::mem::take(&mut s.reopen))
        .unwrap_or(false);
    if reopen && is_open(&popup) {
        finish_open(&popup, false);
    }
}
```

Add a test for the open list and one for the pixels, for a plain and a light-dismiss popup.

## Warnings

### WR-01: `clear` and `replace_all` strand a child that a handler adds

**Classification:** WARNING
**File:** `crates/uno-element/src/ui_element_collection.rs:310-322` and `:329-361`

**Issue:** both detach a snapshot of the items and then empty the whole vector. A child that a handler added meanwhile is dropped from the vector, but nobody makes it leave. It stays live with the panel as its parent.

**Trigger:** `page.Children.Clear()` with an edited NumberBox on the page, whose `ValueChanged` handler adds a message to the same panel.

**Seen in the test:** the new child is not in the collection, it is live, and it has a parent. Adding it again fails with `AlreadyParented`. `replace_all` leaves the same state. The message is never shown and the element cannot be used again. From the code, it also gets no `Unloaded`.

Summary 11-11 mentions `clear` with a handler that adds *the same child* again, as "two contents may be live", not tested. This case is another child, and it is worse than that description: the element is lost.

**Fix:** remove only the items of the snapshot and keep what the handler added, which is also WinUI's result.

```rust
let old = items_of(&vector);
for value in &old {
    detach_child(owner.as_ref(), value);
}
let added: Vec<Value> =
    items_of(&vector).into_iter().filter(|value| !old.contains(value)).collect();
if added.is_empty() { vector.clear() } else { vector.replace_all(added) }
```

`replace_all` needs the same, with the added children after the new ones. An old child that the handler put back (`detach_child` returns false) must stay in the vector too.

### WR-02: `set_at` puts a child into the live tree that is no longer in the panel

**Classification:** WARNING
**File:** `crates/uno-element/src/ui_element_collection.rs:229-250`

**Issue:** `set_at` writes the new child to the vector, lets the old child leave (which runs app code), and then calls `child_added(&owner, &child)` without a check. If the handler removed the new child, it enters the live tree all the same.

**Trigger:** `Children[1] = other` while an edited NumberBox is at index 1, and its `ValueChanged` handler clears the panel.

**Seen in the test:** `set_at` returns `Ok`; the new child is not in the collection, has no parent, and is live. From the code, `Loaded` is requested for it, its bindings run, and no removal ever takes it out of the tree.

**Fix:**

```rust
// App code that ran while the old child left may have removed the new one.
if child.parent().is_some_and(|parent| parent.ptr_eq(&owner)) && !is_live(&child) {
    child_added(&owner, &child);
}
```

### WR-03: `ShowAt` from a commit handler of a closing flyout is ignored without an error

**Classification:** WARNING
**File:** `crates/uno-element/src/flyout_base.rs:940-966`

**Issue:** the flyout keeps `is_open = true` until its popup has closed. A `ShowAt` with the same target in that time takes the "already open on this target" exit and returns `Ok(())`. Then the close completes.

**Trigger:** a flyout with an edited NumberBox closes, and the `ValueChanged` handler calls `flyout.ShowAt(button)` so that the user can correct the number.

**Seen in the test:** `show_at` returns `Ok(())` and no flyout is open afterwards. The same call after `Hide()` has returned opens it. In WinUI the event comes one pass after the close, so the flyout opens again.

**Fix:** when the flyout's popup is closing, keep the target and options, and call `show_at_impl` with them at the end of `on_popup_closed`, after `Closed`. This belongs with CR-01, which needs the same "is closing" question on the popup.

### WR-04: A tooltip that is closed while it opens leaves its popup open

**Classification:** WARNING
**File:** `crates/uno-element/src/tool_tip.rs:675-688`

**Issue:** `open_tool_tip` calls `before_tool_tip_opened`, which closes the other open tooltip and so raises its `Closed`. A handler of that event may set `IsOpen = false` on the tooltip that is opening. This phase added a check for such a handler, but only after `Popup::set_is_open(popup, true)`. The function opens the popup, sees that the tooltip is closed, and returns.

**Trigger:** tooltip A is open; its `Closed` handler closes tooltip B; the app opens B.

**Seen in the test:** `ToolTip.IsOpen` of B is false, and one popup is still open. The tooltip stays on the screen, and `IsOpen = false` changes nothing because it is false already. From the code, `follow_owner_theme` has also added its handler to the owner, after the close that would have removed it. The missing check before the open is older than this phase; the late return and that handler are new.

**Fix:** check before the popup is touched, and close the popup on the late exit.

```rust
crate::tool_tip_service::before_tool_tip_opened(tooltip);
// The Closed handler of the other tooltip may have closed this one.
if !is_open(tooltip) {
    return;
}
```

### WR-05: A flyout whose popup is closed in `Popup.Opened` can never be shown again

**Classification:** WARNING
**File:** `crates/uno-element/src/popup.rs:453-464`, `crates/uno-element/src/flyout_base.rs:1203-1228` and `:942-966`

**Issue:** the `is_open` check that this phase added comes before `raise_popup_event(EVENT_POPUP_OPENED)`, not after it. If a `Popup.Opened` handler closes the popup, `on_popup_closed` runs first and `on_popup_opened` afterwards, which sets the flyout's `is_open` to true again. Only `on_popup_closed` clears it, and that needs an open popup.

**Trigger:** the app takes the flyout's inner popup from `GetOpenPopups` and closes it in its `Opened` handler. This is unusual, so the finding is a Warning in spite of its effect.

**Seen in the test:** the events come as `Closed`, `Opened`, and the flyout says it is open with a closed popup. After that, `ShowAt` on the same target and on another target returns `Ok(())` and shows nothing, and `Hide` changes nothing. In the control, where the popup is closed after `Opened`, all of these work. By reading, the base commit has the same defect; the new check only covers the theme walk.

**Fix:**

```rust
if !suppress {
    raise_popup_event(&popup, EVENT_POPUP_OPENED);
}
// The handler may have closed the popup, and the flyout heard that already.
if is_open(&popup) && let Some(flyout) = associated_flyout(&popup) {
    crate::flyout_base::on_popup_opened(&flyout);
}
```

## Info

### IN-01: `TextCompositionEnded` does not follow the port's own record when the commit is refused

**Classification:** INFO
**File:** `crates/uno-element/src/text_editing/text_box.rs:1915-1924`

**Issue:** point 2 of `tracking/deviations/11-10-text-composition-events.md` says that the length is 0 when the composition ends without a commit, because nothing of it is in `Text`. When `BeforeTextChanging` cancels the commit, the event still has the full length. In the test `Text` stayed "ab" and the length was 3. With `MaxLength` 3 only "x" of "xyz" went in, and the length was 3 too. Uno also gives `committedText.Length` here (`TextBoxCore.IME.cs`, `OnImeCompositionCompleted`), so the code may be what is wanted and the record incomplete.

**Fix:** either say in the record that a refused or shortened commit reports the committed length, as in Uno, or pass the length that went in.

## Checked and not reported

- **A flyout target that a `Closed` handler puts back while it leaves:** suspected to lose its bindings in the rest of the leave walk. The test showed that the element is live and its binding still writes.
- **`Closing` raised twice when a commit handler calls `Hide()`:** it happens, but WinUI's `HideImpl` also raises `Closing` without a check for an open flyout.

---

_Reviewed: 2026-12-27T09:09:42Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

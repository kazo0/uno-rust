---
phase: 11-popup-event-and-lost-edit-fixes
fixed_at: 2026-12-27T10:10:00Z
review_path: .planning/phases/11-popup-event-and-lost-edit-fixes/11-REVIEW.md
iteration: 1
findings_in_scope: 7
fixed: 7
skipped: 0
status: all_fixed
---

# Phase 11: Code Review Fix Report

**Source review:** `.planning/phases/11-popup-event-and-lost-edit-fixes/11-REVIEW.md`
**Iteration:** 1

**Summary:**
- Findings in scope: 7
- Fixed: 7 (six code fixes, one record)
- Skipped: 0

All code findings are state and order errors. Each has a test that failed before its fix, but a person should confirm the chosen behaviour: "fixed: requires human verification".

## Fixed Issues

### CR-01: A popup that a commit opens again

**Status:** fixed: requires human verification
**Commit:** db6ecc84
**Files:** `crates/uno-element/src/popup.rs`, `tracking/deviations/09-26-binding-lost-focus.md`
**Fix:** while a popup closes, a change of `IsOpen` is only recorded. The popup opens again when the close is complete, after `Closed` and after the flyout or tooltip has heard it. `IsOpen` goes back to false when the popup left with its page, when there is no root, and when it closed again during such a reopen. The last rule stops handlers that open and close it in turn.
**Tests** (`tests/lost_edits.rs`), all red before the fix:
- `a_popup_that_a_commit_opens_again_can_be_closed`: open list and pixels, plain and light dismiss, NumberBox and editable ComboBox
- `the_last_is_open_of_a_closing_popup_counts`
- `a_popup_that_leaves_with_its_page_is_not_opened_again`
- `a_child_that_is_set_while_the_popup_closes_is_live_when_it_opens`
- `a_popup_that_opens_at_each_close_does_not_hang`

### WR-01: Children that a handler adds while a panel is cleared

**Status:** fixed: requires human verification
**Commit:** 36627aa3
**Files:** `crates/uno-element/src/ui_element_collection.rs`
**Fix:** `clear` and `replace_all` keep the children that belong to the panel again after the old ones have left.
**Tests** (`tests/lost_edits.rs`), all red before the fix:
- `a_handler_may_add_children_while_the_panel_is_cleared`: clear and `replace_all`, also with old children that are put back
- `a_handler_that_adds_an_edited_child_each_time_does_not_hang`
- `a_handler_may_take_a_new_child_of_a_replacement`

### WR-02: A child that a handler has removed enters the tree

**Status:** fixed: requires human verification
**Commit:** 1c9f26fd
**Files:** `crates/uno-element/src/ui_element_collection.rs`
**Fix:** a child enters only when the panel is still its parent. `set_at` reads the old child after the fade-out of the new one is cancelled.
**Tests** (`tests/lost_edits.rs`), both red before the fix: `a_handler_may_remove_the_child_that_replaces_its_own`, `a_handler_may_change_the_panel_before_the_child_is_replaced`

### WR-03: A flyout that a handler shows while it closes

**Status:** fixed: requires human verification
**Commit:** ba0c677d
**Files:** `crates/uno-element/src/flyout_base.rs`, `crates/uno-element/src/popup.rs`, `tracking/deviations/09-26-binding-lost-focus.md`
**Fix:** `ShowAt` asks `popup::is_closing`, the same answer as for CR-01, and keeps its target and options until the close is complete.
**Tests** (`tests/lost_edits.rs`). The first three were red before the fix, the last one before the part of it that covers `Popup.Closed`:
- `a_flyout_that_a_commit_shows_again_opens_after_the_close`
- `a_flyout_that_is_shown_again_keeps_the_options`
- `a_flyout_that_is_shown_at_each_close_does_not_hang`
- `a_flyout_that_popup_closed_shows_again_opens_after_the_close`

### WR-04: A tooltip that a handler closes while it opens

**Status:** fixed: requires human verification
**Commit:** 78de0a0b
**Files:** `crates/uno-element/src/tool_tip.rs`
**Fix:** `open_tool_tip` checks again, after the other tooltip has closed and the theme is forwarded, that the tooltip is still to be opened.
**Test** (`tests/tool_tip.rs`): `a_tool_tip_that_a_handler_closes_while_it_opens_leaves_no_popup`. Closed, closed and opened again, and closed by an `ActualThemeChanged` handler. The first and third case were red on the old code. The second is a guard: it fails without the second check of the fix.

### WR-05: A flyout whose popup is closed in `Popup.Opened`

**Status:** fixed: requires human verification
**Commit:** bd056763
**Files:** `crates/uno-element/src/popup.rs`, `crates/uno-element/src/flyout_base.rs`
**Fix:** the flyout hears of the open only when the popup is still open after `Popup.Opened`, and only once when a handler has shown it again.
**Test** (`tests/flyout.rs`): `a_flyout_whose_popup_is_closed_in_popup_opened_can_be_shown_again`. Both cases were red before the fix.

### IN-01: The length of a refused or shortened commit

**Status:** fixed (record only, the code follows Uno)
**Commit:** 4ff497c5
**Files:** `tracking/deviations/11-10-text-composition-events.md`
**Fix:** the record says that a commit always reports the committed length, as in Uno (`TextBoxCore.IME.cs:269-292`).
**Test** (`tests/text_events.rs`): `a_refused_or_shortened_commit_reports_the_committed_length`. It is a guard and was never red.

## Other callers of `live_tree::leave`

The suspicion of 11-11 was right: setting another content while the old one left gave two live contents in every host of one child that was tested.

| Caller | Used by | Result |
|---|---|---|
| `content_control.rs` `sync_content_parent` | Border, Viewbox, UserControl, ContentControl, `Frame.Content`, SplitView, repeater scroll host | tested, failed, fixed (d9b130af). The scroll host by reading only: it shares the code |
| the same, through `Frame.Navigate` | Frame navigation | tested, was fine: a navigation inside another one is ignored, as in WinUI, so content, history and `BackStackDepth` agree |
| `content_presenter.rs` `update_hosted_child` | ContentPresenter, templated ContentControl | tested, failed, fixed (d9b130af) |
| `popup.rs` `popup_child_changed` | `Popup.Child` | tested, failed, fixed (d9b130af) |
| `popup.rs` close | Popup, Flyout, ToolTip | CR-01, WR-03, WR-04, WR-05 |
| `ui_element_collection.rs` | every panel | WR-01, WR-02 |
| the same, through `Items` | ItemsControl | tested, was fine: a handler that appends, removes, puts back or clears items while a container leaves (remove and clear) |
| `control.rs` `remove_template_child` | `Control.Template` | tested, failed when the handler also applies the new template (it lost its names and bindings), fixed (3867b5bc) |
| `tab_view.rs` `update_tab_content` | TabView | tested, failed (the presenter got the content template of another tab), fixed (3867b5bc) |
| `items_repeater.rs` (through `UIElementCollection`) | ItemsRepeater | tested, panicked with "RefCell already borrowed" when the handler set `ItemsSource` or `Layout` (fixed in 3867b5bc) or ran a layout pass (fixed in c184a92b). The `ItemTemplate` case has the same fix but was not run without it. See "Left open" for the borrow itself |
| `items_presenter.rs` `set_items_panel` | `ItemsControl.ItemsPanel` | tested, was fine |
| `content_root.rs` `set_root_visual` | the root visual | guarded and tested since 11-11 |
| `transition_target.rs` `release_entry` | children that fade out | by reading: nothing follows the leave except clearing the parent |
| `icon_element.rs` | the child that an icon makes itself | by reading: no app content in it |
| `content_dialog.rs` | ContentDialog | by reading: showing it again before it has closed is refused with `MultipleOpen` |

Tests:
- `tests/lost_edits.rs`: `a_handler_may_set_another_child_while_the_old_one_leaves` (191 failures before the fix), `a_handler_may_apply_a_template_while_the_old_one_leaves`, `a_handler_may_set_the_items_panel_while_the_old_one_leaves`, `a_handler_may_change_the_repeater_while_its_elements_leave`, `a_handler_may_navigate_while_the_old_page_leaves`, `a_handler_may_change_the_items_while_a_container_leaves`
- `tests/tab_view.rs`: `a_tab_that_a_commit_selects_is_presented`
- `tests/flyout.rs`: `a_flyout_of_a_window_that_is_gone_opens_in_another_window` (a guard for WR-05, never red)

## Verification

Everything ran in the isolated worktree of the fixer, not in the main checkout.

| Check | Result |
|---|---|
| `cargo test -p uno-element` | 3361 passed, 0 failed, 1 ignored |
| `cargo test -p uno-theme-fluent` | 218 passed, 0 failed |
| catalog `popup_lifecycle`, `catalog_pages`, `catalog_focus`, `catalog_a11y`, `goldens_catalog` | 11, 26, 7, 11 and 14 passed |
| `cargo clippy -p uno-element --all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `cargo xtask stub-gate` | exit code 0 |

The whole workspace suite did not run. No golden, reference, policy, threshold or size budget changed.

## Left open

- **ItemsRepeater still holds a borrow while app code runs.** `FlowLayoutAlgorithm` keeps its `ElementManager` borrowed while it recycles elements, so `ElementClearing` handlers and commits run inside it. The four ways back in that were found (`ItemsSource`, `Layout`, `ItemTemplate`, a layout pass) now wait or do nothing. Releasing the borrow itself means a rewrite of `ElementManager`, so another way in would panic again.
- **A popup that is opened without a child stays invisible when it gets one.** `open_popup` returns when there is no child, and `popup_child_changed` does not open it later. WinUI does (`CPopup::SetChild` calls `Open`, Popup.cpp:2370). Found by a test setup, not by a finding, and not fixed.
- A popup that leaves with its page is not opened again when a handler asks for it. WinUI would open it. This is in the deviation record.
- Handlers that open and close a popup or flyout in turn end with it closed. At the time of this report that held only when the reopen was asked for while the child left. From a `Closed` handler they nested without a limit. Plan 11-17 fixed that case too.
- A child that a handler removes and adds again before its own turn in `clear` is removed with the others. No child is left behind.

---

_Fixer: Claude (gsd-code-fixer)_
_Iteration: 1_

---
phase: quick-261227-pyl
plan: 01
subsystem: uno-element/navigation
tags: [navigation-view, menu-items-source, menu-item-template, selection, CTRL-03]
requires: [quick-261227-f74]
provides:
  - "NavigationView entries that come from data are invoked, selected and templated, and the app sees its own item"
affects: [uno-theme-fluent, catalog]
tech-stack:
  added: []
  patterns:
    - "Each container of a root repeater is set up in one ElementPrepared handler"
    - "The clicked container travels with the selection in the class data, and is looked up again after each event"
key-files:
  created:
    - tracking/deviations/261227-pyl-navigation-view-data-items.md
  modified:
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/navigation/navigation_view_item.rs
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-element/tests/navigation_view.rs
    - crates/uno-theme-fluent/tests/navigation_fluent.rs
    - tracking/deviations/261227-f74-top-navigation-overflow.md
    - .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md
key-decisions:
  - "A SelectionChanged that waits for a container uses the LayoutUpdated event when the tree still needs a layout, because the core cannot run a layout itself"
  - "Changes of a source are applied one by one, so the other containers of the menu survive, as in WinUI"
  - "NavigationViewItem elements in the lists are not templated, as the plan says; WinUI does template them"
requirements-completed: []
actuals:
  tokens: 35074
  tasks: 3
  commits: 8
plan_head_before: c407dc00b453834f667c9b2937b9ee809bcf76fe
plan_head_after: 5a10381ffa444b5e31302725c11289fd1c32cb43
completed: 2026-12-27
status: complete
---

# Quick 261227-pyl: NavigationView items from data Summary

A NavigationView entry that comes from `MenuItemsSource` or `FooterMenuItemsSource` data can now be
clicked, selected and templated, in the left, compact and top pane and in the overflow menu.
`SelectedItem` and the events carry the item of the app, not its container.

All checks ran on `5a10381ffa444b5e31302725c11289fd1c32cb43`. The commit of this file is the only
later one. CTRL-03 is not ticked. STATE.md, ROADMAP.md, REQUIREMENTS.md and 11-VERIFICATION.md are
not changed.

## What changed

- `navigation_view.rs` has WinUI's mapping between container and item, and every path uses it: click,
  Enter, Space, automation, `IsSelected`, `SelectedItem`, the overflow menu and visible children.
  `NavigationView::container_from_menu_item` and `menu_item_from_container` are public, as in WinUI.
- Each container is set up when its repeater prepares it, so late and virtualized ones are right too.
- `MenuItemTemplate` and `MenuItemTemplateSelector` apply.
- A change of `MenuItemsSource` keeps the other containers. The footer still makes its containers anew,
  and the selection is set on the new one. A selected item that is removed is cleared, in both.
- Home, End and the arrow keys work on the repeater that shows the item. Home and End also reach an
  item that is not realized, and scroll it into view.

## Failing tests before the change

"mode 1, menu" is the left pane with `MenuItemsSource`, the first pane that each test tries.

Task 1:

| Action | Events before the fix | Expected |
|---|---|---|
| click, Enter, Space, automation Invoke, click on another item, on the second of two equal strings, second click | `[]` | `ItemInvoked: Data 1, container 1` and `SelectionChanged: Data 1, container 1` (the second click: only the first) |
| automation Select, `IsSelected = true` | `SelectionChanged: container 1, container 1` | the same two events, with the item |
| `SelectedItem` from code | `SelectionChanged: Data 1, no container` | `SelectionChanged: Data 1, container 1` |
| click on a container that left the source | `SelectionChanged: another container, another container` | `[]` |
| GetSelection of the automation peer | 0 containers | 1 |

The two mapping tests in `uno-element` could not compile: the functions did not exist.

Task 2, on the code of Task 1 (17 failed, 66 passed):

| Test | Message |
|---|---|
| selected before the load; source set after `SelectedItem` | `SelectionChanged: Data 1, no container` in place of `container 1` |
| a handler of ItemInvoked changes the source | `SelectionChanged: Data 0, no container` in place of `container 1` |
| click on a child | `SelectedItem` is Null after a change of another top-level item; the click itself passed already |
| click on a data entry of the overflow menu | strings: 13 is in the bar |
| idle after a selection | strings: an item is selected |
| new source | `[]` in place of `SelectionChanged: null, no container` |
| template with `SelectsOnInvoked = false` | both events in place of ItemInvoked only |
| template with a NavigationViewItem | Content is the object in place of "Title 0" |
| template with a TextBlock; selector | no templated text; Icon is Null |
| scrolled away and back | container 59: IsSelected is false |
| empty source that is filled later; changing source | container 1, container 2: IsSelected is false |
| position of the containers | footer: 0 in place of 3 |
| text of the overflow entries; entry whose item is gone | "" for objects with a template; strings passed |

`a_selected_item_that_is_in_no_list_has_no_container` and
`an_element_that_is_selected_keeps_it_when_it_is_added` passed already.

Task 3: `home_and_end_focus_the_first_and_the_last_data_item` failed with "mode 1, menu, 3 items, key
35 on 1", container 1 in place of container 2.

## Ported upstream tests

All use data items and the shipped theme, in `navigation_fluent.rs`. They were written after the fix,
so they never failed against the old code.

| Upstream | Test |
|---|---|
| Uno Given_NavigationView.cs When_TopNav_Select_Overflow_Item_Overflow_Button_Remains | `when_top_nav_select_overflow_item_at_ten_widths`, now with the strings and the template of upstream; expectations unchanged |
| EventTests.cs:114, :142 | `verify_events_return_expected_data_types_menu_items_source`, `..._item_template` |
| SelectionTests.cs:519 | `modify_collection_on_item_invoke_test` |
| CommonTests.cs:312, :1908 | `item_source_test`, `verify_adding_new_items_from_index_zero` |
| TopModeTests.cs:454 | `top_navigation_menu_item_template_binding_test` |
| NavigationViewTests.cs:770 | `verify_closed_compact_visual_state`, at a width of 800. The pane is closed there whatever `IsPaneOpen` is, so the test covers the state of a late container, but not a pane that the app closed in the expanded mode (open point 2) |

The two mapping tests of NavigationViewTests.cs are in `uno-element/tests/navigation_view.rs`.

## Checks on 5a10381f

| Check | Result |
|---|---|
| `uno-element` | 3393 passed, 0 failed, 1 ignored (a doc example of control_template.rs, not from this task) |
| `uno-theme-fluent`, loader and compiled | 397 and 403 passed, 0 failed; `navigation_fluent` 91 in both |
| catalog, loader | 79 passed, 0 failed: a11y 11, focus 7, live_win32 4, pages 27, goldens 14, popup_lifecycle 13, top_navigation 3 |
| catalog, compiled | 42 passed, 0 failed: popups 5, reachability 5, theme_flip 2, goldens 14, popup_lifecycle 13, top_navigation 3 |
| goldens of the headless host and of hello | 9 and 2 passed, 0 failed |
| `created_controls` | 4 passed |
| clippy, workspace and compiled features | no warning |
| stub-gate, skia-gate, core-purity, xaml-check | passed |
| size | 6902272 of at most 7119974 bytes |
| protected files (goldens, toml, Cargo.lock, api, tests, baseline, tools, repeater, uno-xamlc) | none changed |

The size gate builds `hello` only. Its number was the same after Task 1, so it says little about the
cost of this change.

## Deviations from Plan

The differences from WinUI are in `tracking/deviations/261227-pyl-navigation-view-data-items.md`. The
work differs from the plan in these points:

1. **Waiting event.** The plan lets the work item call `layout_manager::update_layout`. That needs a
   `ContentRoot`, which code in the core cannot get. The event waits for the next LayoutUpdated instead.
2. **Settings item.** It is recognised by the identity of its Content string, not by equal text, so an
   item of the app called "Settings" is not taken for it. This follows WinUI.
3. **Unselecting.** The old containers are unselected also when a handler of ItemInvoked selected
   something else. WinUI leaves the old container selected.
4. **Pooled containers** lose `IsSelected` when they are recycled, not when they are prepared. This
   covers the child repeaters as well.
5. **Order of tests.** The test in which ItemInvoked changes the source moved from Task 1 to Task 2,
   because containers survive such a change only then.
6. **Home and End.** An item that is made for the focus has no place yet, so the pane did not scroll.
   It is brought into view after its first layout.
7. **Record of f74.** Its entry about the selection indicator in the arrange pass is deleted too. That
   code is gone; the indicator is now shown in LayoutUpdated, as in WinUI.

My new Home/End test first expected the last data item in the footer. The settings item is the last
one there, in WinUI too, so the test was corrected in `48deab1b`. No older test changed its expectation.

## Open points for the owner

1. NavigationViewItem elements in the lists are not given to `MenuItemTemplate`. WinUI and Uno template
   every entry but the settings item. The plan asked for the present behaviour.
2. An app that sets `IsPaneOpen = false` before the load still gets an open pane in the expanded mode.
   This is older than this task; found while porting `VerifyClosedCompactVisualState`.
3. Hierarchical data: a `SelectedItem` in a collapsed item, `IsChildSelected`, removal of the parent of
   a selected child, and the flyout of children.
4. `MenuItemContainerStyle` and `MenuItemContainerStyleSelector`: nothing reads them.
5. The loader cannot fill `NavigationViewItem.MenuItems` from XAML.

Points 2 to 5 are rows in `deferred-items.md` of phase 11.

## Known Stubs

None.

## Self-Check: PASSED

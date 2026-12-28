---
phase: quick-261227-pyl
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/uno-element/src/navigation/navigation_view.rs
  - crates/uno-element/src/navigation/navigation_view_item.rs
  - crates/uno-element/src/content_presenter.rs
  - crates/uno-element/tests/navigation_view.rs
  - crates/uno-theme-fluent/tests/navigation_fluent.rs
  - tracking/deviations/261227-f74-top-navigation-overflow.md
  - tracking/deviations/261227-pyl-navigation-view-data-items.md
  - .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md
autonomous: true
requirements: [CTRL-03]

estimate:
  tokens: 130000
  raw_tokens: 130000
  tasks: 3
  confidence: low

must_haves:
  truths:
    - "With strings or plain objects in MenuItemsSource or FooterMenuItemsSource, a click, Enter, Space, automation Invoke and automation Select raise ItemInvoked and SelectionChanged once each, in the left pane, the compact pane and the top pane"
    - "After each of them SelectedItem is the data item, not its container, and only that container is selected and shows the selection indicator"
    - "SelectedItem set to a data item from code, before or after the load, selects its container and raises SelectionChanged once"
    - "A click on a data entry of the top overflow menu selects the data item and moves it into the bar"
    - "MenuItemTemplate and MenuItemTemplateSelector decide what a data item looks like, with a NavigationViewItem or any other element as the root of the template"
    - "Adding to or removing from the source keeps the selection when the selected item is still there, and sets SelectedItem to null when it was removed"
    - "NavigationViewItem elements in MenuItems behave as before; no golden, reference, policy, threshold or size budget changed"
  artifacts:
    - path: "crates/uno-element/src/navigation/navigation_view.rs"
      provides: "the mapping between container and data item, used by every path that selects or invokes"
      contains: "container_from_data"
    - path: "crates/uno-theme-fluent/tests/navigation_fluent.rs"
      provides: "the behaviour tests and the ported upstream tests, with the shipped theme"
    - path: "crates/uno-element/tests/navigation_view.rs"
      provides: "the two API tests of the mapping"
    - path: "tracking/deviations/261227-pyl-navigation-view-data-items.md"
      provides: "what still differs from WinUI for data items"
  key_links:
    - from: "crates/uno-element/src/navigation/navigation_view_item.rs"
      to: "crates/uno-element/src/navigation/navigation_view.rs"
      via: "on_item_clicked takes the container and maps it to the data item before it selects"
      pattern: "on_item_clicked"
    - from: "crates/uno-element/src/navigation/navigation_view.rs"
      to: "crates/uno-element/src/repeater/items_repeater.rs"
      via: "the ElementPrepared event of the four root repeaters configures each container that is realized later"
      pattern: "EVENT_ITEMSREPEATER_ELEMENTPREPARED"
    - from: "crates/uno-element/src/navigation/navigation_view.rs"
      to: "crates/uno-element/src/repeater/item_template_wrapper.rs"
      via: "the items factory builds and recycles elements with MenuItemTemplate or MenuItemTemplateSelector"
      pattern: "ItemTemplateWrapper"
---

<objective>
Make NavigationView entries that come from data behave as in WinUI: they can be invoked, selected and templated, and the app sees its own data item.

Purpose: today a click on such an entry does nothing, in every pane (open point of quick task 261227-f74, CTRL-03). An app that binds its menu cannot navigate.
Output: WinUI's mapping between container and data item in `navigation_view.rs`, used by all paths; tests with the shipped theme; ported upstream tests; updated records.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@tracking/deviations/README.md
@tracking/deviations/261227-f74-top-navigation-overflow.md
@crates/uno-element/src/navigation/navigation_view.rs

Line numbers of the port are those at c4d85a87.

## Reproduced at c4d85a87

Fluent theme, headless host, three strings in the source, action on the container of "Data 1". The columns are the events, then the state. The result was the same for Left, LeftCompact and Top with MenuItemsSource, and for Left and Top with FooterMenuItemsSource.

| Action | Events | SelectedItem | IsSelected | Indicator |
|---|---|---|---|---|
| click, Enter, Space, automation Invoke | none | Null | false | 0 |
| automation Select, or IsSelected = true | SelectionChanged with the **container** as item; no ItemInvoked | the container | true | 1 |
| SelectedItem = "Data 1" | SelectionChanged without a container | "Data 1" | false | 0 |
| SelectedItem = "Data 1" before the load | none | "Data 1" | false | 0 |

Also:
- A click on "Data 13" in the overflow menu (Top, 600 wide, 14 strings) closes the menu and does nothing else.
- MenuItemTemplate has no effect, both with a NavigationViewItem root and with a TextBlock root.
- In LeftCompact only the first data item is in the closed compact state. Footer data items after the first keep position 0 in place of 3 (left) or 4 (top).
- Home and End do nothing on a data item. The arrow keys work.
- Removing the selected data item from the source leaves it in SelectedItem.
- A child of a NavigationViewItem, element or data, raises nothing on a click or Invoke.

These work already and must keep working: text of string items, the top split of data items, text of overflow entries.

## Root cause

The port has no mapping between a container and its data item. Every path takes the container for the item. For a NavigationViewItem element that is true; for data it is not.

| Port, `navigation_view.rs` | What it does with data | Upstream `NavigationView.cpp` |
|---|---|---|
| 3269-3281 `on_item_clicked` | looks for the container in MenuItems, does not find it, and returns | 1021-1052 OnNavigationViewItemInvoked |
| 3306-3323 `on_item_is_selected_changed`, 1465-1482 `select_item` | set SelectedItem to the container | 931-960, 3166-3180 MenuItemFromContainer |
| 3150-3160 `selected_container` | None for data | 4985-5031 GetContainerForData, 5405-5419 |
| 3163-3209 `change_selection` | no IsSelected, no indicator, no container in the event | 2318-2449 ChangeSelection and the pending event |
| 1569-1584 `on_overflow_menu_item_click` | returns for a Tag that is no element | 290-363, 3663-3766 |
| 725-748 `factory_get_element_core` | ignores the templates | NavigationViewItemsFactory.cpp, GetElementCore; 4190-4204 |
| 3062-3121 `update_items_visual_state` | configures only containers that exist at that moment | 1185-1266 OnRepeaterElementPrepared |
| 2097-2108 `on_menu_items_changed` | clears only a removed element | 275-330 OnSelectionModelSelectionChanged |
| 1800-1829 `sibling_items` | sees only elements | 2824-2850 |

Read upstream with `git -C X:/src/microsoft-ui-xaml show 14364e6c:src/controls/dev/NavigationView/<file>`. Uno: `git -C X:/src/uno show 2644c82a6f:<path>`.

## Decisions

1. **Two helpers, both ported.** `container_from_data(nav, &Value)`: a NavigationViewItemBase is its own container; else the index in the current menu repeater, then in the current footer repeater, with `ItemsRepeater::try_get_element`; else WinUI's search through the child repeaters of realized items (5035-5061). `data_from_container(nav, container)`: the value of the source view of the nearest parent ItemsRepeater at `get_element_index`. An element that no repeater holds is its own item, for example an element in the overflow or before the load. A container that the factory made and that no repeater holds has no item.
2. **Who may be invoked (T-08-18).** A container is admitted when `parent_root_items_repeater` finds a root repeater of this NavigationView, or when it is an element found in MenuItems or FooterMenuItems, or when it is the settings item. WinUI has no such check; it stays because the port has it as a mitigation.
3. **The clicked container travels with the selection**, in the class data, as `should_raise_item_invoked_after_selection` does. `change_selection` takes it out. It uses the lookup only when no container came along. So two equal strings select the one that was clicked. The three places that hand it over (`on_item_clicked`, `on_item_is_selected_changed`, the overflow click) clear it after the write of SelectedItem, because `change_selection` does not run when the value stays the same.
4. **Look the container up again after each event.** A handler may change the source. The container that came along stays in use only while a repeater still holds it and it still maps to the item; else use the lookup. When SelectedItem changed inside ItemInvoked, `change_selection` stops there (WinUI 2366-2370).
5. **SelectionChanged without a container waits**, as in WinUI: until the container was laid out (5678-5699), at the latest until a work item of Low priority runs (2429-2449). The hosts of the port run Low work before the layout of the frame (`headless_host.rs` 523-540). So the work item first calls `layout_manager::update_layout` on the root of the control, unless it has none or is in layout, and raises only what still waits after that. Without a dispatcher queue on the thread, or when it refuses the item, raise at once, as today.
6. **The prepare step raises no event of the NavigationView.** It runs inside the layout of the repeater. It may set IsSelected to true on any container of SelectedItem. It sets IsSelected to false only on a container that the factory or a template made, because such a container may come from a pool. An element of the app that has IsSelected = true keeps it.
7. **The left pane keeps its virtualization.** That is a recorded deviation of f74. The prepare step makes it work for data.
8. **An overflow entry stays flat text.** Its text is the Content of the container the item had in the bar, else the text of the data.

## Facts about the port

- `ElementPrepared` is raised after the container joined the repeater and before its first measure (`view_manager.rs` 451-456). DataContext is set before that, so `{Binding}` works on the root of a template.
- `Value` compares strings by content and objects by identity. `ItemsSourceView::index_of` and `ItemCollection::index_of` use that.
- `ItemsRepeater::get_or_create_element` returns None while its repeater is in layout.
- `mirror_source_into_items` replaces the whole list after every change of the source, so every container is made anew.
- A click on an overflow item moves it with `exchange_overflow_item`, which already works on any Value.
- The dispatcher pattern is in `dialogs/content_dialog.rs`, `schedule_deferred_open`.
- WinUI does not refresh containers that exist when MenuItemTemplate changes (4201-4204). The factory reads the property when it builds an element, so no property handler is needed.
- `crates/uno-xamlc/src/theme/created.rs` 131-134 expects exactly 2 creations of `NavigationViewItem`, 1 of `MenuFlyout` and 1 of `MenuFlyoutItem` in `navigation_view.rs`. Keep the numbers. That file is not in this plan.
- No catalog page and no golden uses MenuItemsSource or MenuItemTemplate. No golden should change.

## Scope of hierarchical data (CTRL-03 stays partial)

The two helpers also cover children that are **realized**, because they walk repeaters and not lists. So a click, Invoke or Select on a visible child of an expanded item works after this plan, for elements and for data, and the child factory uses the same templates. Task 2 has one test for it.

Not in this plan. Task 3 records it in `deferred-items.md`:
- SelectedItem set to a child that has no container, or that sits in a collapsed item
- `IsChildSelected` on the parents
- clearing SelectedItem when the parent of a selected data child is removed
- children in the flyout of the compact and top pane
- the upstream tests `VerifySelectingACollapsedItemShowsSelectionIndicator`, `VerifyContainerIsNonNullWhenSelectingANewlyAddedItem`, `VerifySelectingANewItemAfterExpanding...` and those of the HierarchicalNavigationViewDataBinding page

Also not in this plan: `MenuItemContainerStyle` and its selector (nothing reads them today), `RecommendedNavigationTransitionInfo`, templated content in the overflow menu, a pool for containers without a template.

## Rules for this work

Set `export PATH="$HOME/.cargo/bin:$PATH" UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`.

- Fix the shared path. Before you change a function, look at every caller. No new layer, trait or module.
- No golden, reference, policy, threshold or size budget may change to make a check pass. If one fails, stop and report.
- Present tests keep their expectations. If one contradicts WinUI's code, stop and report.
- No new dependency. `Cargo.lock` must not change. No rustfmt on a crate; match the lines around you.
- Nothing stubbed, no `todo!()`, no ignored test.
- Every difference from upstream goes into `tracking/deviations`.
- NEVER run `cargo xtask port-status` without `--test-log`, `baseline/run.ps1` or `tools/wasm/publish-baseline.ps1`.
- Never print environment variables wholesale. No push. No `git stash`. Do not touch `.planning/ui-reviews/`. Give temporary files your own unique names, and delete only files that you created.
- Conventional Commits, each ending with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: Invoke and select a data item in the left pane, from the input to the events and the indicator</name>
  <files>crates/uno-theme-fluent/tests/navigation_fluent.rs, crates/uno-element/tests/navigation_view.rs, crates/uno-element/src/navigation/navigation_view.rs, crates/uno-element/src/navigation/navigation_view_item.rs</files>
  <read_first>
    - NavigationView.cpp 931-1052, 2246-2267, 2318-2449, 3166-3193, 3337-3440, 4985-5061, 5385-5420
    - crates/uno-element/src/navigation/navigation_view.rs 1455-1690, 1780-1800, 2097-2135, 3140-3325
    - crates/uno-element/src/navigation/navigation_view_item_automation_peer.rs 225-320
    - crates/uno-theme-fluent/tests/navigation_fluent.rs 805-1094 (load_navigation_view and the TopPane helpers)
  </read_first>
  <behavior>
    One helper loads a NavigationView with three entries in MenuItemsSource or FooterMenuItemsSource, for a given pane mode, and records the events with their item and container. One table-driven test for each action, over Left, LeftCompact and Top, menu and footer, with strings, and once with plain objects:
    - click, Enter, Space, automation Invoke: ItemInvoked, then SelectionChanged, once each. InvokedItem and SelectedItem are the data item. Both events carry the container. SelectedItem of the control is the data item. IsSelected is true and the indicator is visible on that container only.
    - automation Select: the same.
    - IsSelected = true on the container: SelectionChanged only, with the data item. IsSelected = false: SelectedItem becomes null.
    - SelectedItem = the data item after the load: SelectionChanged once, with the container.
    - A second click on the selected item: ItemInvoked only.
    - A click on the second of two equal strings: only the clicked container is selected.
    - A click on another data item: the first container is no longer selected.
    - GetSelection of the control's automation peer returns the peer of the selected container.
    - A container that was taken out of the source and is still held by the test: IsSelected = true on it changes nothing.
    - A handler of ItemInvoked that changes the source: the events and the selected container are right, and nothing panics.
    In navigation_view.rs of uno-element, the ported WinUI API tests VerifyMenuItemAndContainerMappingMenuItemsSource (970) and VerifyMenuItemAndContainerMappingMenuItems (998) of NavigationView_ApiTests/NavigationViewTests.cs.
  </behavior>
  <action>
    RED: write the tests, run them, and check that they fail with the results in the table of the context, not because of a helper. Note the messages for the SUMMARY. Commit as test(261227-pyl).

    GREEN:
    (1) Add container_from_data and data_from_container as described in decision 1, with WinUI's names and lines in the doc comments. For "made by the factory", port CreatedByNavigationViewItemsFactory as a flag in the class data of NavigationViewItem, set by the factory. Over the two helpers add the public functions NavigationView::container_from_menu_item and NavigationView::menu_item_from_container, for the two mapping tests. They are WinUI's ContainerFromMenuItem and MenuItemFromContainer. The API model has both already (5226, 5228), so it does not change. menu_item_from_container returns Null for an element that no repeater holds (3166-3180), unlike the internal helper.
    (2) Make collection_contains compare by Value through ItemCollection::index_of, and change every caller (1579, 1789, 2103, 3276).
    (3) selected_container returns container_from_data of SelectedItem. Its callers are selected_container_last_visible, on_repeater_loaded, navigation_view_arrange and the automation peer of the control. Check each one for a container that is no NavigationViewItem.
    (4) on_item_clicked keeps the container as its parameter, applies decision 2, and maps the container to its item. select_item takes the item as a Value and the container as an Option. Without a container, SelectsOnInvoked counts as true and the item has no children.
    (5) change_selection: order as in WinUI 2356-2425. Raise ItemInvoked first, then stop when SelectedItem changed. Then unselect the old container, select the new one, move the indicator, raise SelectionChanged. Port IsSelectionSuppressed with UndoSelectionAndRevertSelectionTo (2322-2327, 3418-3440) for a container with SelectsOnInvoked = false. Hold no borrow of the class data across an event or a property write.
    (6) on_item_is_selected_changed compares SelectedItem with the item of the container, not with the container.
    (7) is_settings_item_value also accepts the Content of the settings item (3389-3401).
    The waiting SelectionChanged of decision 5 comes in Task 2. Until then an item without a container raises at once, as today.
  </action>
  <verify>
    <automated>for f in "" "--features compiled"; do cargo test -p uno-theme-fluent $f --test navigation_fluent || exit 1; done</automated>
    <automated>cargo test -p uno-element --test navigation_view --test navigation_tooltips --test lost_edits</automated>
  </verify>
  <done>
    Every row of the behaviour passes in both builds, and failed before. All present tests of navigation_view.rs and navigation_fluent.rs pass with their expectations unchanged.
  </done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: Prepare every container, apply the templates, and cover the overflow menu, late containers and source changes</name>
  <files>crates/uno-theme-fluent/tests/navigation_fluent.rs, crates/uno-element/src/navigation/navigation_view.rs, crates/uno-element/src/navigation/navigation_view_item.rs, crates/uno-element/src/content_presenter.rs</files>
  <read_first>
    - NavigationView.cpp 275-363, 1185-1266, 2400-2449, 4190-4223, 5678-5699; NavigationViewItemsFactory.cpp
    - crates/uno-element/src/navigation/navigation_view.rs 386-410, 720-765, 850-885, 1100-1205, 1425-1590, 2077-2200, 3062-3142
    - crates/uno-element/src/repeater/item_template_wrapper.rs, and get_or_create_element in items_repeater.rs
    - crates/uno-element/src/dialogs/content_dialog.rs, schedule_deferred_open
    - crates/uno-element/src/content_presenter.rs 270-290 (content_text)
  </read_first>
  <behavior>
    Late containers:
    - SelectedItem set before the load, in Left and Top, menu and footer: after the load SelectionChanged was raised once with the container, IsSelected is true and the indicator is visible.
    - SelectedItem set to a string that is in no list: SelectionChanged once, without a container.
    - Left pane with 60 items: SelectedItem set to the last one, then scrolled into view: its container is selected and shows the indicator. Scrolled away and back: the same, and no other container is selected.
    - LeftCompact: every data item is in the state ClosedCompactAndTopLevelItem. Every footer data item has the footer position.
    Templates, in Left and Top:
    - A NavigationViewItem root with Content and Icon: that element is the container. InvokedItem is its Content, SelectedItem is the data item.
    - A TextBlock root: a NavigationViewItem holds the data as Content and shows the TextBlock.
    - A selector that gives different templates for two items. The settings item and NavigationViewItem elements are not templated.
    - A container that comes back from the pool of the template is not selected for another item.
    - A NavigationViewItem element with IsSelected = true keeps it when it is added after the load.
    - A template whose NavigationViewItem has SelectsOnInvoked = false: a click raises ItemInvoked only, and SelectedItem set from code goes back to the old value.
    Overflow, Top with 14 strings, and with plain objects under a NavigationViewItem template with a bound Content:
    - Each entry has the text the item has in the bar.
    - A click on the last entry: ItemInvoked and SelectionChanged once each with the data item and the container, the item is in the bar with its indicator, the overflow button is still there, the split is right by the helper of f74.
    - An entry whose item left the source while the menu was open does nothing.
    - After the click, 60 more frames: the split stays the same and the host asks for no frame, as in the idle test of f74. The same for a data item selected in Left.
    Source changes with a data item selected, menu and footer:
    - Insert before it, append, remove another one: SelectedItem stays and its container is selected.
    - Remove it: SelectedItem is null, SelectionChanged once, no indicator.
    - A new MenuItemsSource: SelectedItem is null when the old source held it.
    - SelectedItem set first and the source after it, in both orders of MenuItemsSource and FooterMenuItemsSource, before the load; and with an empty source that is filled after the load: SelectedItem stays, and its container is selected.
    Children: a click on a visible child of an expanded NavigationViewItem, element and data: ItemInvoked and SelectionChanged once each with the right item.
  </behavior>
  <action>
    RED first, and commit. Record in the SUMMARY which rows fail and which already pass after Task 1.

    GREEN:
    (1) Prepare step. In OnApplyTemplate add one ElementPrepared handler on the four root repeaters, in the same list of part handlers as the Loaded and GettingFocus ones. It calls configure_container with the position that belongs to the repeater. It then sets IsSelected as decision 6 says, with updating_selection set. For the selected container it registers one LayoutUpdated handler that removes itself, shows the indicator and completes the waiting event. Delete the top-only block in factory_get_element_core; the prepare step runs before the first measure. Keep update_items_visual_state for the containers that exist when a property changes.
    (2) Waiting event. Port 2400-2449 and 5678-5699 with one Option in the class data for the waiting item and one work item of Low priority. Both ends take the Option, so the event is raised once. Like WinUI, a later selection does not cancel it.
    (3) Factory. Find the NavigationView from the parent repeater. Read MenuItemTemplate, else MenuItemTemplateSelector, and build the element with ItemTemplateWrapper. A NavigationViewItemBase root is returned as it is. For any other root, give that element back with recycle_element, and set Content to the data, and ContentTemplate and ContentTemplateSelector on the NavigationViewItem. An entry that is a NavigationViewItemBase is returned early, as today, which covers the settings item. In factory_recycle_element_core, after the detach, clear the NavigationView parent of a container that is no entry of its own, and give a template root back to its pool; RecyclePool::get_origin_template tells which one it is.
    (4) Overflow click. The handler reads the Tag as a Value, checks it with collection_contains against MenuItems (T-08-19), and goes through the same body as on_item_clicked with the item and no container. After select_item has moved the item, get its container from the top repeater with get_or_create_element and hand it over as in decision 3. When that gives None, the events follow decision 5.
    (5) Overflow text. When the split measures an item in the bar, store the text of its container's Content beside the cached width, for data entries only. Make content_text in content_presenter.rs pub(crate) and use it for both the stored and the fallback text. For an element keep the present code.
    (6) Source changes. Give the menu source and the footer source one callback each. Apply the reported change at its index with insert_at, remove_at or set_at of ItemCollection. Mirror the whole list for a Reset, and when the sizes do not agree afterwards, because a handler changed the source again. Containers then survive a change, as in WinUI.
    (7) Clearing. One function for menu and footer: after a removal or a replacement, a SelectedItem that is in neither list, is not the settings item, and has no container becomes null. For a selected child element, look for its outermost NavigationViewItem in the lists. While a whole source is mirrored, on_menu_items_changed does not clear; the mirror function does it afterwards, and only when the old list held SelectedItem. For data, clear nothing before the template is applied.
  </action>
  <verify>
    <automated>for f in "" "--features compiled"; do cargo test -p uno-theme-fluent $f --test navigation_fluent --test flyout_mouse && cargo test -p catalog $f --test top_navigation || exit 1; done</automated>
    <automated>cargo test -p uno-element --test navigation_view --test navigation_tooltips --test items_repeater --test repeater_layouts --test lost_edits</automated>
    <automated>cargo test -p uno-xamlc --test created_controls</automated>
  </verify>
  <done>
    Every behaviour above has a test that passes in both builds. No test needed a timer, an extra frame request or a higher layout limit.
  </done>
</task>

<task type="auto" tdd="true">
  <name>Task 3: Home and End, upstream data-item tests, records and regression checks</name>
  <files>crates/uno-theme-fluent/tests/navigation_fluent.rs, crates/uno-element/src/navigation/navigation_view.rs, tracking/deviations/261227-f74-top-navigation-overflow.md, tracking/deviations/261227-pyl-navigation-view-data-items.md, .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md</files>
  <read_first>
    - tracking/upstream-tests/README.md and tracking/deviations/README.md
    - src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs 427-600 in Uno
    - The WinUI test files named in the action, and the test pages NavigationViewInitPage, NavigationViewItemTemplatePage and NavigationViewMenuItemsSourcePage below NavigationView/TestUI
  </read_first>
  <behavior>
    Home and End move the focus to the first and the last data item, also with 60 items in the left pane.
    Ported upstream tests, all with data items:
    - Uno Given_NavigationView.cs, When_TopNav_Select_Overflow_Item_Overflow_Button_Remains, over its ten widths, with strings in MenuItemsSource and the MenuItemTemplate that upstream uses
    - WinUI NavigationView_ApiTests/NavigationViewTests.cs: VerifyClosedCompactVisualState (770). The two mapping tests came with Task 1
    - WinUI EventTests.cs: VerifyEventsReturnExpectedDataTypesMenuItemsSource (114), VerifyEventsReturnExpectedDataTypesItemTemplate (142)
    - WinUI SelectionTests.cs: ModifyCollectionOnItemInvokeTest (519), whose handler adds an item and removes the first one
    - WinUI CommonTests.cs: ItemSourceTest (312), VerifyAddingNewItemsFromIndexZero (1908)
    - WinUI TopModeTests.cs: TopNavigationMenuItemTemplateBindingTest (454)
  </behavior>
  <action>
    Home and End (2824-2850). First the failing test. Then let sibling_items return the realized elements of the nearest parent repeater. For the first and the last index use get_or_create_element, so that a virtualized item can take the focus.

    Upstream tests. In when_top_nav_select_overflow_item_at_ten_widths replace the NavigationViewItems by the strings and the template of upstream, with the expectations unchanged; the variant with elements is covered by a_click_on_an_overflow_entry_moves_the_item_into_the_bar. Port the others with the shipped theme. Name the source, the pin and the line in the doc comment of each test, as f74 did. Add no "Tests:" header line and no tracker file for the WinUI files: that needs an inventory of the whole file, which is a decision of the owner. The Uno test has its tracker row already.

    Record of f74: in the first entry, delete the last sentence of the reason and the second half of the evidence, which say that a data entry does nothing. In the entry of kind test for uno Given_NavigationView.cs:427-600, delete what it says about strings and MenuItemTemplate, and keep the part about 900 px. Leave the entry about virtualization.

    New record 261227-pyl, in the format of the README, one entry for each point that is true at the end: the text of an overflow entry in place of the templated container; two equal values: the first one is taken when SelectedItem is set from code or an overflow entry is clicked, and both containers are selected when they are prepared again; the check of decision 2, which WinUI does not have; containers without a template are not pooled; the footer list keeps its selection when another footer item changes, while WinUI replaces the whole footer source (by reading, NavigationView.cpp 782-893); the prepare step writes IsSelected, which WinUI does not need because it does not virtualize (1247-1262); the waiting event lays out first, and is raised at once when the thread has no dispatcher queue. Leave out what turned out not to differ, and add what else you found.

    Deferred rows: change the row "261227-f74 | NavigationView: an entry made from MenuItemsSource data" to say that quick task 261227-pyl confirmed and fixed it, and name the record. Add one row with the list of hierarchical data in the context. Add one row for MenuItemContainerStyle and MenuItemContainerStyleSelector, which nothing reads. Add one row for the loader, which cannot fill NavigationViewItem.MenuItems from XAML ("the property has no collection to add to"). Do not edit STATE.md, ROADMAP.md or 11-VERIFICATION.md.

    Run the checks below. A golden that differs, or a size over its limit, is a reason to stop and report, not to change the file.
  </action>
  <verify>
    <automated>cargo test -p uno-element --no-fail-fast</automated>
    <automated>cargo test -p uno-theme-fluent --no-fail-fast && cargo test -p uno-theme-fluent --features compiled --no-fail-fast</automated>
    <automated>cargo test -p catalog --test goldens_catalog --test catalog_pages --test catalog_a11y --test catalog_focus --test catalog_live_win32 --test popup_lifecycle --test top_navigation && cargo test -p catalog --features compiled --test goldens_catalog --test compiled_popups --test compiled_theme_flip --test compiled_reachability --test popup_lifecycle --test top_navigation</automated>
    <automated>cargo test -p uno-host-headless --tests -- golden && cargo test -p hello --test combined -- golden && cargo test -p uno-xamlc --test created_controls</automated>
    <automated>cargo clippy --workspace --all-targets -- -D warnings && cargo clippy -p uno-theme-fluent -p catalog --features uno-theme-fluent/compiled,catalog/compiled --all-targets -- -D warnings</automated>
    <automated>cargo xtask stub-gate && cargo xtask skia-gate && cargo xtask core-purity && cargo xtask xaml-check && cargo xtask size</automated>
    <automated>test -z "$(git diff --name-only c4d85a87 -- '*.png' '*.toml' Cargo.lock api tests/ baseline/ tools/ crates/uno-element/src/repeater crates/uno-xamlc)"</automated>
  </verify>
  <done>
    All checks pass. The listed upstream tests run with data items. Both deviation records and the deferred rows say what is true now. If the API model did change after all, which this plan does not expect, `cargo run -p api-gen -- check` and `cargo xtask capi-header-check` pass too.
  </done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| app data -> item lists | the app decides the number, type and content of the entries, and may change them at any time |
| app handler -> selection | handlers of ItemInvoked and SelectionChanged run in the middle of a selection |
| app template -> containers | MenuItemTemplate and its selector run while a repeater is in layout |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-pyl-01 | Denial of service | `change_selection`: a handler changes the source or SelectedItem; a held borrow or an old index ends the process | medium | mitigate | No borrow across events and property writes; the container is looked up again after each event; the selection stops when SelectedItem changed. Test: ModifyCollectionOnItemInvokeTest |
| T-pyl-02 | Tampering | `on_item_clicked` and the overflow menu invoke an item that the app has removed (T-08-18, T-08-19) | medium | mitigate | The admission check of decision 2; the menu checks its Tag against MenuItems; a detached container has no item. Tests in Task 1 and Task 2 |
| T-pyl-03 | Denial of service | the prepare step or the one LayoutUpdated handler dirties the layout in every pass | medium | mitigate | The prepare step raises no event; the handler removes itself before it runs; the idle and split checks of f74 run on data items. The layout limits stay |
| T-pyl-04 | Denial of service | the search through child repeaters is linear in the realized items | low | accept | WinUI does the same, and only after the two direct lookups failed |
| T-pyl-SC | Tampering | npm/pip/cargo installs | high | mitigate | No package is added; the last check of Task 3 fails when `Cargo.lock` or a `.toml` file changes |
</threat_model>

<verification>
- The tests of Task 1 failed before the change with the results in the table. The SUMMARY holds the messages.
- All commands in the `<verify>` blocks pass.
- `git diff --name-only c4d85a87` shows only the files in `files_modified` and the files of this quick task.
</verification>

<success_criteria>
- Every row of the reproduction table gives WinUI's result in the left, compact and top pane, menu and footer, and in the overflow menu.
- MenuItemTemplate and MenuItemTemplateSelector apply.
- NavigationViewItem elements behave as before.
- No golden, reference, policy, threshold or size budget changed.
</success_criteria>

<output>
Create `.planning/quick/261227-pyl-make-navigationview-items-from-menuitems/261227-pyl-SUMMARY.md` when done. It holds: the messages of the failing tests, the list of ported upstream tests, the result of the golden and size checks, open points for the owner (hierarchical data, MenuItemContainerStyle, the loader gap), and "## Self-Check: PASSED" only when every check passed.
</output>

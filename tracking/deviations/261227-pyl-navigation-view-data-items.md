kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:1337
reason: The entry of a data item in the overflow menu is plain text: the Content of the container that the item had in the bar, else the text of the data. WinUI shows the templated container in the menu. An entry whose container had no text Content, for example under a template with another root, has the text of the data.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs overflow_entries_have_the_text_of_their_data_item

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:1021-1052
reason: A click on a data item in the overflow menu first moves it into the bar, because the flat entry is no container; then ItemInvoked and SelectionChanged carry the container in the bar. In WinUI the container of the menu is the one that was clicked. Two things follow. An item whose template has SelectsOnInvoked = false moves into the bar as well, while an element stays in the menu. A click on an entry that is already selected raises ItemInvoked without a container.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_click_on_a_data_entry_selects_it_and_moves_it_into_the_bar; the two consequences by reading on_overflow_menu_item_click

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:4985-5031
reason: Two equal values in one source are one item. The first one is taken when SelectedItem is set from code or when an entry of the overflow menu is clicked, as in WinUI. A click on the container of the second one selects that container, which WinUI does not promise. When both containers are prepared again, both are selected. When one of two equal values is removed, SelectedItem stays, and it may have no selected container then.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_click_on_the_second_of_two_equal_strings_selects_that_container; the rest by reading on_repeater_element_prepared and clear_removed_selected_item

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:1021-1052
reason: A container may invoke or select only while a root repeater of this NavigationView holds it, or when it is an element of its lists or the settings item (T-08-18). WinUI has no such check.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_container_that_left_the_source_selects_nothing

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemsFactory.cpp:93-129
reason: A container that the factory made without a template is not pooled; it is dropped when its item leaves the view. WinUI keeps a list of them for later items.
evidence: factory_recycle_element_core in navigation_view.rs; crates/uno-theme-fluent/tests/navigation_fluent.rs a_selected_data_item_keeps_its_selection_when_it_is_scrolled_away_and_back

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:782-893
reason: The footer keeps its selection when another footer item is added or removed. WinUI replaces the whole footer source for each change. By reading.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs the_selection_follows_the_data_item_in_a_changing_source

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:1185-1266
reason: The prepare step writes IsSelected on the container of SelectedItem and shows its indicator after the next layout. The recycle step clears IsSelected of the containers that the factory or a template made. WinUI needs neither, because its pane does not virtualize (see 261227-f74).
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_selected_data_item_keeps_its_selection_when_it_is_scrolled_away_and_back

kind: ordering
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:2400-2449
reason: A SelectionChanged that waits for its container is raised by a work item of low priority, as in WinUI. The hosts of the port run that work before the layout of the frame, so when the root still needs a layout the event waits for the next LayoutUpdated. On a thread without a dispatcher queue the event is raised at once.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_data_item_selected_before_the_load_selects_its_container and a_selected_item_that_is_in_no_list_has_no_container

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:2318-2398
reason: When a handler of ItemInvoked selects another item, the containers of the old item are unselected before the selection stops. WinUI returns first and leaves the old container selected.
evidence: by reading change_selection; WinUI returns at 2366-2370

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:2318-2449
reason: The settings item is recognised by the identity of the string in its Content, as in WinUI, where a data item with an equal string is a different object. A string of the app that is the same allocation as that Content would still count as the settings item.
evidence: is_settings_item_value in navigation_view.rs

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemsFactory.cpp:36-69
reason: A NavigationViewItem, header or separator that is itself an entry of the lists is not templated. WinUI gives every entry but the settings item to MenuItemTemplate or its selector.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_template_selector_chooses_for_each_data_item

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemsFactory.cpp:36-69
reason: When MenuItemTemplateSelector has no template for an item, the item is shown as one without a template. WinUI throws.
evidence: by reading factory_get_element_core

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:275-330
reason: A SelectedItem that is in no list, because the app set such a value, becomes null at the next removal or replacement in a list. WinUI keeps it.
evidence: by reading clear_removed_selected_item

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:2824-2850
reason: Home and End make the first or the last item of the pane when it is not realized, and bring it into view after its layout. WinUI only looks for a realized one, and has them all. The port looks in the repeater that shows the item; WinUI takes the root repeater, also for a child. The port skips a header or a separator at the end; WinUI does not move the focus then.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs home_and_end_focus_the_first_and_the_last_data_item

kind: test
files: crates/uno-theme-fluent/tests/navigation_fluent.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView_ApiTests/NavigationViewTests.cs:770
reason: verify_closed_compact_visual_state runs in a window of 800, which is the compact mode. In the expanded mode the port opens the pane although the app set IsPaneOpen = false before the load, because it does not port the forced close of NavigationView.cpp 4258-4272. That gap is older than this task; see the deferred items of phase 11.
evidence: the test, tried at 1200 as well: the state was NotClosedCompactAndTopLevelItem

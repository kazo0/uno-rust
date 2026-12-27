kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:1337
reason: The overflow menu of a top NavigationView is a `MenuFlyout` with one flat text entry for each item. WinUI uses the `Flyout` of the template with a second ItemsRepeater. Two things follow. An item with children moves into the bar on the click, because the flat menu closes then; WinUI moves it when its menu closes. An entry made from data that is not a NavigationViewItem shows its text and does nothing on a click.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs an_overflow_item_with_children_moves_on_a_click_only and the_top_split_follows_the_menu_items_source

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:457
reason: The menu and footer repeaters of the left pane still virtualize. WinUI turns that off for them too (457, 544). The port turns it off only for the two repeaters of the top pane, which need the width of every item in the first measure pass.
evidence: navigation_view_on_apply_template_core sets IsVirtualizationEnabled only on the layouts of TopNavMenuItemsHost and TopFooterMenuItemsHost

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:3195
reason: When app code changes MenuItems or PaneDisplayMode while the split runs, for example in a `Loading` handler, the running pass finishes with the old lists. The arrange pass takes over the change and invalidates the measure. WinUI moves the items at once, and its ItemsRepeater throws when its source changes during its layout.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_loading_handler_removes_an_item_of_the_top_pane, a_loading_handler_adds_items_to_the_top_pane and a_loading_handler_leaves_the_top_mode

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:3615
reason: When there is room and an overflow item has no known width, the port arranges all items again. WinUI takes 0 for the width and moves too many items into the bar until the next pass. After items came back, the port also measures once more and removes the last ones when they turn out wider than before.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs the_top_split_follows_the_content_of_the_items and verify_navigation_view_content_change_on_top_nav_impacts_layout

kind: behaviour
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:3549
reason: The port invalidates the measure also when PaneHeader, PaneTitle, PaneCustomContent, PaneFooter, IsPaneToggleButtonVisible, IsSettingsVisible or the footer items change. The layout does not report a wider pane when the pane or the content below it already takes the whole width, and items would be clipped.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs the_top_split_follows_the_other_parts_of_the_pane fails without it

kind: ordering
files: crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:1365
reason: The selection indicator of an item that moved into the bar is shown at the end of the arrange pass. WinUI shows it in the next LayoutUpdated event. The arrange pass of the port also covers an item that comes back because the window got wider.
evidence: crates/uno-theme-fluent/tests/navigation_fluent.rs a_click_on_an_overflow_entry_moves_the_item_into_the_bar

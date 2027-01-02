kind: behaviour
files: crates/uno-element/src/selectors/list_view_item_presenter.rs, crates/uno-element/src/selectors/selector_item.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/ListViewBaseItemChrome.cpp:2581,2894-2940 (s_selectionIndicatorHeightShrinkage and press transitions)
reason: Decision D-10 keeps the pressed item and its selection indicator at their resting size. Press changes the brushes without shrinking the item or shortening the indicator.
evidence: crates/uno-element/tests/list_view_item_states.rs (the_mark_of_a_list_item_follows_the_state), crates/uno-theme-fluent/tests/lists_fluent.rs (list_items_show_the_pointer_and_the_press, grid_items_show_the_pointer_and_the_press)

kind: behaviour
files: crates/uno-element/src/selectors/list_view_item_presenter.rs, crates/uno-element/src/selectors/selector_item.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewItemPresenter_Partial.cpp
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewItemPresenter.cs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/ListViewBaseItemChrome.cpp:2500-2960,3289-3310,4232-4346,4441-4469,4784-4909
reason: The rounded presenter paints state backplates, the selection indicator, the GridView outer and inner borders and state foregrounds. Multi-select check boxes and drag, swipe and reorder chrome remain outside the port. DisabledOpacity still applies only to an existing ListViewItem content child on a state change. GridViewItem does not dim the child. The pressed geometry is recorded in 25-02-list-item-press-movement.md.
evidence: crates/uno-element/tests/list_view_item_states.rs covers the template sequence, border layers, indicator and foreground. crates/uno-theme-fluent/tests/lists_fluent.rs covers theme brushes, high contrast and the existing disabled content behaviour.

kind: behaviour
files: crates/uno-element/src/selectors/list_view_item_presenter.rs, crates/uno-element/src/selectors/selector_item.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewItemPresenter_Partial.cpp
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/ListViewItemPresenter.cs
reason: The Fluent ListViewItem/GridViewItem styles root on ListViewItemPresenter, which WinUI paints with a selection backplate, checkmark and selection-indicator chrome driven by its brush properties. The port implements the presenter as a ContentPresenter subclass so the real Fluent templates load and apply, and tracks item selection through SelectorItem.IsSelected, the item peer's SelectionItem pattern and the visual-state groups a template defines; the presenter's chrome drawing is not implemented.
evidence: crates/uno-theme-fluent/tests/contract/ListViewItem.json and GridViewItem.json pass (Root part is a ListViewItemPresenter); crates/uno-element/tests/selectors.rs asserts selection state and peers; Given_VisualCollection When_ListViewItem_Selected_Then_Content_Drawn_Over_Backplate is dispositioned n/a in its inventory.

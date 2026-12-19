kind: behaviour
files: crates/uno-element/src/selectors/list_view_base.rs, crates/uno-element/src/selectors/list_view.rs, crates/uno-element/src/selectors/grid_view.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ListViewBase_Partial.cpp
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/ListViewBase.cs
reason: ListViewBase generates containers through the ItemsControl IGeneratorHost surface and the Phase 7 ItemContainerGenerator. For the default ItemsStackPanel/ItemsWrapGrid hosts, the Phase 7 ModernCollectionBasePanel maps and recycles realised containers itself through IItemContainerMapping (07-26/07-28); the ItemContainerGenerator map is populated by the non-modern VirtualizingPanel path. ContainerFromIndex/IndexFromContainer on the control answer through whichever host is active, so behaviour matches WinUI while the generator's own map is not the lookup source for MCBP hosts.
evidence: crates/uno-element/tests/selectors.rs list_view_base_generates_containers_through_item_container_generator and list_view_base_recycles_containers_when_items_change; crates/uno-element/tests/item_container_generator.rs and items_wrap_grid.rs (Phase 7).

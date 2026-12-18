kind: behaviour
files: crates/uno-element/src/hit_test.rs, crates/uno-element/tests/hit_test.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:14003-14050
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/VisualTreeHelper.cs:490-530
reason: The hit-test walk visits children in reverse render order, sorting by Canvas.ZIndex (WinUI GetChildrenInRenderOrder, Uno's GetReverseSortedEnumerator(UIElementToCanvasZIndex)). The existing composition sync (crates/uno-element/src/composition_target.rs reconcile_children) still inserts visuals in collection order and does not sort by Canvas.ZIndex, so a ZIndex-elevated element is hit-tested first while it still renders in collection order. The composition gap is pre-existing and outside plan 05-01's files; recorded here so it is not mistaken for an upstream difference.
evidence: crates/uno-element/tests/hit_test.rs z_index_raises_earlier_sibling; crates/uno-element/src/hit_test.rs children_in_render_order.

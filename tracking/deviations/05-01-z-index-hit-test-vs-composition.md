kind: behaviour
files: crates/uno-element/src/hit_test.rs, crates/uno-element/src/composition_target.rs, crates/uno-element/tests/hit_test.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:14003-14050
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/VisualTreeHelper.cs:490-530
reason: The hit-test walk visits children in reverse render order, sorting by Canvas.ZIndex (WinUI GetChildrenInRenderOrder, Uno's GetReverseSortedEnumerator(UIElementToCanvasZIndex)). Plan 07-20 reconciled the composition sync (crates/uno-element/src/composition_target.rs sync_subtree): visuals are now inserted in the same stable Canvas.ZIndex render order, so paint order and hit-test order agree. The deviation is closed.
evidence: crates/uno-element/tests/hit_test.rs z_index_raises_earlier_sibling; crates/uno-element/src/hit_test.rs children_in_render_order; crates/uno-element/src/composition_target.rs sync_subtree; crates/uno-element/tests/panels_composition.rs when_verify_canvas_z_index.

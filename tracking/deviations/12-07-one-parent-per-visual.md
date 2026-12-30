kind: test
files: crates/uno-composition/src/visual_collection.rs, crates/uno-composition/tests/visuals.rs
upstream: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ContainerVisual.cs:60
reason: The inserts of VisualCollection refuse a visual that already has a parent, and one that is the owner or an ancestor of it. Uno has no check and lets a visual sit in two parents, and its test Given_ContainerVisual.When_Child_Removed_TotalMatrix_Updated depends on that. WinUI refuses an already parented visual with E_INVALIDARG (winui@14364e6c src/dxaml/xcp/components/comptree/HWCompNodeWinRT.cpp:3525-3527), and the port follows WinUI. The ported test therefore removes the child from the first parent before it inserts it into the second one; what it checks is unchanged.
evidence: crates/uno-composition/tests/visuals.rs insert_refuses_a_visual_with_a_parent, insert_refuses_a_visual_into_its_descendants and when_child_removed_total_matrix_updated

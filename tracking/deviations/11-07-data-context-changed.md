kind: behaviour
files: crates/uno-props/src/inherited_properties.rs, crates/uno-props/src/property_system.rs, crates/uno-binding/src/binding_expression.rs, crates/uno-element/src/framework_element.rs, crates/uno-element/src/live_tree.rs, crates/uno-element/src/tool_tip_service.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_partial.cpp:434-515; winui@14364e6c src/dxaml/xcp/dxaml/lib/FrameworkElement_partial.cpp:836-857; winui@14364e6c src/dxaml/xcp/dxaml/lib/Popup_Partial.cpp:338-357; uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.DataContext.cs:36-41
reason: the port inherits the DataContext through the property store and an iterative walk, not through a recursive call per element, and points 1 to 8 are where the two orders show. Elements without a handler, a tooltip or a binding are skipped, so a change on a page of 10,000 elements costs the same as before (about 9 ms, 54 ms with one binding for each element, dev profile).
evidence: crates/uno-element/tests/property_events.rs (module data_context_changed); crates/uno-binding/tests/binding_expression.rs (data_context_binding_drop_unregisters_parent_observer)

`FrameworkElement.DataContextChanged` follows WinUI: the element's own bindings are evaluated first, then the event is raised, then the change goes to the descendants and to the tooltip, and `Handled` stops both. A new parent in the live tree raises the event whatever the value is. Uno raises it only when the value changes; WinUI wins (D-02).

The port differs from WinUI in these points:

1. On entry WinUI raises the event when the parent changes, before the subtree enters. The port raises it when the outermost enter walk is over, in tree order, so a handler finds a live tree and evaluated bindings.
2. An element whose own `DataContext` is bound hears two events on entry in WinUI (the binding's value, then the new parent) and one in the port. An element that heard a set during the entry pass does not hear the entry again.
3. A handler that changes the DataContext again starts a nested change. WinUI goes on with the outer change and its old value afterwards. In the port the outer change skips the elements that the nested change has told, so nothing hears a value that is no longer current.
4. On entry `Handled` stops the event of the descendants and the tooltip, not their bindings: a binding starts when its target enters and reads the DataContext at that moment.
5. A child whose `DataContext` is bound hears its change right after its parent's event, before earlier siblings. WinUI goes in tree order.
6. The child of a closed popup hears nothing until the popup opens; then it hears the current value. WinUI passes the popup's change on to the child also while the popup is closed, and also when the popup's own event was handled.
7. A handler that another element's handler adds during the entry pass is not called for that entry.
8. A tooltip gets its owner's DataContext right after the owner's event. WinUI sets it after the descendants.

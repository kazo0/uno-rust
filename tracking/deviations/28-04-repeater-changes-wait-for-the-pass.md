kind: behaviour
files: crates/uno-element/src/repeater/items_repeater.rs, crates/uno-element/src/repeater/repeater_layout_context.rs, crates/uno-element/src/repeater/view_manager.rs
upstream: winui@14364e6c src/controls/dev/Repeater/ItemsRepeater.cpp:529-777, src/controls/dev/Repeater/ViewManager.cpp:735-755
reason: WinUI throws E_FAIL when ItemsSource, Layout or a second ItemTemplate is set while the repeater is laid out, and it clears the elements in the middle of the pass for a first ItemTemplate. The port has no exceptions, and a handler may change the control that calls it. So the change waits and is applied right after the pass, in the same frame. Uno takes a new template during the layout too, and has a test for it.
evidence: crates/uno-element/tests/handler_borrows.rs; crates/uno-element/tests/items_repeater_scroll.rs (when_item_template_set_to_custom_element_factory_during_layout_then_it_realizes_the_next_items)

Changes of different properties are applied in the order in which they were written. Of two changes of one property the last one wins. The rest of the pass still works with the old values.

WinUI throws for an edit of the collection during the layout as well. Here the edit waits too. The collection has it at once, but until the end of the pass the layout counts the items as they were before it, and so do the events of the repeater and `TryGetElement`. An item that the edit took out gets no element any more.

A handler that changes one of them in every pass would keep the frame from being drawn. After 30 such passes in a row the app gets one error through `UnhandledException`. From then on each change waits for a work item of the dispatcher, so the window draws and hears its input in between. When the changes end, the count begins again. Without a dispatcher the next measure applies what waits.

A source may have elements and other items together. The repeater then gives itself a template in the middle of a pass. WinUI clears the elements at that moment; the port does it after the pass.

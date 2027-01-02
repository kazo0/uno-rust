kind: behaviour
files: crates/uno-element/src/event_manager.rs, crates/uno-element/src/selectors/selector.rs, crates/uno-element/src/observable_vector.rs, crates/uno-xamlc/src/bind/bindable.rs
upstream: winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp:774-830, src/dxaml/xcp/dxaml/lib/Selector_Partial.cpp:920-995; uno@2644c82a6f src/Uno.Foundation/Collections/Internal/ObservableVector.cs
reason: A handler that answers each Loaded, SelectionChanged, collection change or update of an x:Bind with the next one starts a loop that never ends. WinUI has no limit in these places, so the app hangs there, or its stack fills up where the calls nest. The port allows 250 rounds. Then the app gets one error through UnhandledException. Loaded goes on with one round for each pass, and the other three loops stop.
evidence: crates/uno-element/tests/handler_loops.rs; crates/uno-xamlc/tests/xbind.rs (runaway_binding_ends, runaway_function_that_writes_its_own_source, runaway_nested_with_a_binding_in_the_chain, runaway_bindings_outside_of_a_handler_report_one_by_one, runaway_binding_when_the_report_changes_the_source, the_listeners_of_a_binding_are_not_those_of_the_app)

A round is what the round before it brought, so a handler that makes a thousand changes at once makes one round. A loop that makes two or more changes for each one doubles with every round and would never reach the limit. It is stopped after 2,500 changes that were answered with another one, for Loaded after 10,000. A loop that has another loop inside ends as soon as the inner one was stopped.

**Loaded.** What is left waits. Each later pass of the dispatcher and each frame raises one round of it, or 250 events that were answered with a new element, so the window draws and hears its input in between. Every element still gets its event, with one exception that the owner decided on 2026-12-31: as long as such a loop waits, an element with more than 250 ancestors gets no Loaded. Otherwise each pass would make the tree one level deeper, until a walk over it fills the stack. Such an element gets its event when it enters the tree again with fewer ancestors. This holds for the elements of all windows of the thread while one of them has such a loop.

**Selection.** The requests that wait are dropped. The selection is checked against the items once more, so an item that a handler removed is not selected any more, and the app hears of that. Then SelectedIndex, SelectedItem and SelectedValue are written back from the selection that is shown. No handler of the app is called for this last write.

**Collections.** The changes that wait are dropped, and every observer gets one Reset, which tells it to read the collection again. An observer that changes the collection even then does not get another one; the others get a second Reset after it. So a list shows the items that are in the collection. No handler of the app for an event or a property is called while the lists take the Reset. The final Reset still reaches the observers of the source. While a list copies it into Items, the control updates its containers and skips app observers of Items so they cannot change the source again.

**x:Bind.** The last value goes to the target once more without a listener of the app, so target and source are equal, as in `28-01-binding-change-during-transfer.md`.

A loop also ends when another chain or loop of handlers was stopped while it ran, because it would start that one again in each round. So a request or a change that waited in the same call is dropped with it, and the state is made to fit as above.

The app gets one report when the outermost handler has returned. An x:Bind outside of any handler of the app reports once for each binding of the source that loops, because each of them is an outermost call.

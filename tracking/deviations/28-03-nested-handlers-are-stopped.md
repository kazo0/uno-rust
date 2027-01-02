kind: behaviour
files: crates/uno-props/src/handler_nesting.rs, crates/uno-props/src/events.rs, crates/uno-props/src/property_system.rs, crates/uno-element/src/event_manager.rs, crates/uno-element/src/ui_element.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp:1971-2001, src/dxaml/xcp/dxaml/lib/AppBar_Partial.cpp:646-725
reason: WinUI raises these events in the call and has no limit for handlers that start each other. Two handlers that undo each other fill the stack, and the process ends with a stack overflow that nobody can handle. The port stops such a chain at 250 nested handlers or at 512 KiB of stack, whichever comes first. From then on, until the outermost handler has returned, no handler of the app is called that is running already. A handler that is not part of the chain, and every listener of the port itself, is called up to a second limit: 300 handlers or 640 KiB.
evidence: crates/uno-element/tests/app_faults.rs (runaway_tool_tip_is_stopped_and_works_again, runaway_app_bar_with_its_states, runaway_split_view_with_its_states, a_chain_of_a_hundred_bindings_fits_in_the_main_stack); crates/uno-props/tests/handler_nesting.rs; crates/uno-element/tests/listener_doors.rs

A write of a property is never refused, and a control hears of its own events also after the stop. So the control is in the state that the last write asked for, and it works as before. What is left out is a call of a handler of the app that is running already at that moment.

An app can meet the limit without a fault only if more than 250 of its handlers run inside each other and one of them runs twice, or if they use 512 KiB of stack. The main thread of Windows has 1 MiB in all.

A binding is a listener of the port, so only the second limit counts for it. A chain of 100 bindings uses 549,648 bytes in a debug build and 324,720 in a release build; the second limit is 655,360. By these figures a chain of about 119 bindings in debug and 201 in release reaches it. There the next binding is not updated and the app gets the same error.

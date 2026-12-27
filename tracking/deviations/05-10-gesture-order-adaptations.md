kind: test
files: crates/uno-element/tests/gestures.rs
upstream: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.GestureEventOrder.cs:230
reason: The ContextRequested handler of When_ContextRequested_Handler_Throws_Then_Release_Completes throws, and a Rust handler cannot throw across the callback. The ported handler takes the element under the pointer out of the tree instead. The asserted order is the one of upstream.
evidence: crates/uno-element/tests/gestures.rs when_context_requested_handler_throws_then_release_completes (passing)

kind: test
files: crates/uno-element/src/gesture_input.rs, crates/uno-element/tests/gestures.rs
upstream: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.GestureEventOrder.cs:154
reason: ContextRequested, FocusManager and ScrollViewer are not implemented in Phase 5 (D-11; the Phase 7-8 control pass owns them), so three GestureEventOrder tests are ported asserting their gesture-delivery and capture-release portions only: the ContextRequested count and order, the throwing ContextRequested handler, and the ScrollViewer focus reclaim are not exercised.
evidence: crates/uno-element/tests/gestures.rs when_right_tapped_ancestor_is_not_right_tapped_twice, when_right_tapped_then_raised_after_pointer_released_bubbled_and_before_context_requested, when_context_requested_handler_throws_then_release_completes, when_tapped_handler_moves_focus_outside_scroll_viewer_scroll_viewer_does_not_steal_it (all passing)

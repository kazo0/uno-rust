kind: behaviour
files: crates/uno-element/src/event_manager.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:1412
reason: WinUI hands an element's handlers to the event manager only while it is live (AddRequestsInOrder in EnterImpl, AddEventListener checks IsFiringEvents), so a routed event raised on a tree that is not live finds no handlers. Phase 2 raises routed and direct events on any tree, live or not, as Uno's UIElement.RaiseEvent does, so the synthetic-raise tests run without a ContentRoot. Loaded and Unloaded keep WinUI's live-only rules.
evidence: crates/uno-element/tests/routed.rs (Uno Given_TappedRoutedEvent ports raise on unloaded Canvas trees); uno@2644c82a6f src/Uno.UI/UI/Xaml/UIElement.RoutedEvents.cs RaiseEvent has no live check.

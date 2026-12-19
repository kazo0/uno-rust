kind: scope
files: crates/uno-element/src/automation/framework_element_automation_peer.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/FrameworkElementAutomationPeer.cpp
reason: CFrameworkElementAutomationPeer::ShowContextMenuHelper (FrameworkElementAutomationPeer.cpp:285-304) raises a mouse RightTapped on the owner and then InputManager::RaiseContextRequestedEvent at (-1, -1). The port has no ContextRequested event or ContextFlyout opening path yet (no plan in Phase 5-7 ported UIElement.ContextRequested), so ShowContextMenuCore raises the RightTapped routed event only. ContextRequested is added with the context-flyout work; the peer call then gains the second raise.
evidence: FrameworkElementAutomationPeer::show_context_menu_core raises EVENT_UIELEMENT_RIGHTTAPPED through event_manager::raise_routed_event; grep finds no ContextRequested raise in crates/uno-element/src.

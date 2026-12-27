kind: scope
status: resolved
files: crates/uno-element/src/automation/framework_element_automation_peer.rs, crates/uno-element/src/context_menu_processor.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/FrameworkElementAutomationPeer.cpp
reason: RESOLVED by Phase 11 plan 11-02. CFrameworkElementAutomationPeer::ShowContextMenuHelper (FrameworkElementAutomationPeer.cpp:285-304) raises a mouse RightTapped on the owner and then InputManager::RaiseContextRequestedEvent at (-1, -1). ShowContextMenuCore now does both. The request has no position (`ContextRequestedEventArgs::try_get_position` returns nothing), and it opens the ContextFlyout of the owner or of its nearest ancestor that has one.
evidence: `crates/uno-element/tests/context_requested.rs` `show_context_menu_raises_right_tapped_and_the_request_and_opens_the_flyout`; FrameworkElementAutomationPeer::show_context_menu_core calls context_menu_processor::raise_context_requested after the RightTapped raise.

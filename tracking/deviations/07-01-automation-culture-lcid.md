kind: scope
files: crates/uno-element/src/automation/framework_element_automation_peer.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/FrameworkElementAutomationPeer.cpp
reason: CFrameworkElementAutomationPeer::GetCultureHelper (FrameworkElementAutomationPeer.cpp:306-325) returns AutomationProperties.Culture when set and otherwise converts FrameworkElement.Language to an LCID with XStringPtrToLCID, which is the Win32 LocaleNameToLCID table. The core has no locale-name-to-LCID table and must not call Win32 (core purity), so GetCultureCore returns AutomationProperties.Culture (0 when unset). The Language fallback belongs to the Phase 8 UIA host bridge (A11Y-02), which runs on the platform that owns the LCID mapping.
evidence: FrameworkElementAutomationPeer::get_culture_core reads automation_properties::get_culture only; framework_element_peer_defaults in crates/uno-element/tests/automation.rs covers the AutomationProperties reads of the same peer.

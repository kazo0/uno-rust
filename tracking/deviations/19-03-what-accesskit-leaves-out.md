kind: behaviour
files: crates/uno-accessibility/src/roles.rs, crates/uno-accessibility/src/lib.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/AutomationPeer_Partial.cpp:148, uno@2644c82a6f src/Uno.UI.Runtime.Win32/Accessibility/Win32AccessibilityPatterns.cs:1
reason: D-01 uses the AccessKit adapters. The Windows adapter derives UI Automation patterns from roles and state. D-15 preserves HelpText in the description.
evidence: crates/uno-accessibility/tests/roles.rs and tests/tree.rs, accesskit_windows 0.35.3 src/node.rs:58-267,576-740, accesskit_consumer 0.39.3 src/node.rs:633-693,974-992 and src/filters.rs:17-36.

- Scroll, Grid, GridItem, Table, ItemContainer, VirtualizedItem and Drag are unavailable as patterns. Scroll offsets and realized list items with positions remain available.
- Light-dismiss popups lack Window. Dialog popups use Dialog and modal. The adapter lacks menu and tooltip open events.
- SelectionItem takes precedence over Invoke on TabViewItem and NavigationViewItem. NavigationView uses Navigation and loses Selection. Selection changes share one Click action.
- AppBar uses Toolbar and ExpandCollapse, losing its original control type and separate Toggle and Window patterns. Thumb becomes Unknown. FlipView uses ListBox.
- AccessKey, AcceleratorKey, ItemStatus, ItemType, IsPeripheral, IsDataValidForForm, IsOffscreen and ClickablePoint are omitted.
- Heading and landmark information use roles and levels instead of dedicated UI Automation properties. Explicit culture IDs resolve through Windows. Other platforms use the framework language.
- DescribedBy, FlowsTo and FlowsFrom lack Windows relationships. The description joins FullDescription, HelpText and the names of DescribedBy peers in that order, separated by newlines.
- A button with a flyout keeps Invoke by omitting has_popup. Toggle and radio menu items retain MenuItem and expose their toggle state.
- PasswordInput gets the peer's masked value, one dot per UTF-16 unit (D-10). This exposes the length. WinUI's PasswordBox peer lacks Value.

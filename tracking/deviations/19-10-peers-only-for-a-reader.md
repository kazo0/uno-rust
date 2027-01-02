kind: behaviour
files: crates/uno-element/src/layout_controls/info_bar.rs, crates/uno-element/src/layout_controls/expander.rs, crates/uno-element/src/tabs/tab_view_item.rs, crates/uno-element/src/dropdowns/combo_box.rs
upstream: winui@14364e6c src/controls/dev/InfoBar/InfoBar.cpp:164, src/controls/dev/Expander/Expander.cpp:176, src/controls/dev/TabView/TabViewItem.cpp:143, src/dxaml/xcp/dxaml/lib/ComboBox_Partial.cpp:6056-6065
reason: D-02 defers event-only peer creation until a reader listens for that event. InfoBar and Expander (19-01) and TabViewItem (19-10) can therefore call the app's OnCreateAutomationPeer later than WinUI does. ComboBox follows WinUI's PropertyChanged check. The Expander header still supplies its name without a listener.
evidence: crates/uno-element/tests/automation_on_demand.rs and crates/uno-element/tests/layout_controls.rs check peer counts with absent and unrelated listeners and delivery to matching listeners.

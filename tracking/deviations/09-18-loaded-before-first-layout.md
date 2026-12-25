kind: ordering
files: crates/uno-element/src/event_manager.rs
upstream: winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:6166-6177
reason: A WinUI tick updates layout, raises Loaded, then updates layout again, so Loading always precedes Loaded. The port raises Loaded from a dispatcher work item (since 02-13), and the hosts pump before they lay out the first frame, so an element that enters the tree there gets Loaded before its first measure and therefore before Loading. Loading itself follows WinUI. When layout runs before the pump the order is WinUI's.
evidence: crates/uno-element/tests/loading_event.rs#an_element_added_to_a_live_panel_raises_loading_once_then_loaded_once (layout, then pump); crates/uno-host-headless/src/headless_host.rs run_until_idle (pump, then frame), where a probe logged Loaded, then Loading; the workaround in crates/uno-element/src/navigation/navigation_view.rs navigation_view_on_apply_template.

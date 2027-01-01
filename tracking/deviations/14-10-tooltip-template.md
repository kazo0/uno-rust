kind: behaviour
files: crates/uno-element/src/tool_tip.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp:413-500
reason: In WinUI a closing tooltip waits for the storyboard of the `Closed` state, whose `Completed` handler is attached in `OnApplyTemplate`. WinUI's code has no rule for a template that is replaced or taken away meanwhile. In the port what would end the close goes with the old template, so the popup could stay open for ever. So a change of `Template` ends a close at once: the popup closes, and `Closed` comes once.
evidence: crates/uno-element/tests/tool_tip.rs a_tool_tip_that_loses_its_template_while_it_closes_ends_the_close

kind: ordering
files: crates/uno-element/src/commands/app_bar_button_automation_peer.rs, crates/uno-element/src/commands/app_bar_toggle_button_automation_peer.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/CommandBar_Partial.cpp:3459-3690
reason: Both command lists are public, so the button peers share the count in the AppBarButton peer file. This leaves command_bar.rs free for the open phase 25 branch.
evidence: crates/uno-element/tests/automation_sets.rs checks both button types, collapsed commands, separators, overflow moves and the More button.

This resolves the PositionInSet and SizeOfSet gap in item 7 of 08-13-command-bar.md.
The other command bar gaps in that record are unchanged.

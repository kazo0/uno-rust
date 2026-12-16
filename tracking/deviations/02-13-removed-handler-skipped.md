kind: behaviour
files: crates/uno-element/src/event_manager.rs
upstream: winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp:1007
reason: WinUI's RaiseHelper and the async Unloaded raise keep reference-counted REQUEST copies, so a handler removed after the snapshot can still be invoked. Rust handlers carry a C context whose release callback runs on removal, so invoking a removed handler could use a freed context; a snapshotted handler whose token is no longer registered is skipped, both within one routed raise and for Unloaded captured at Leave.
evidence: crates/uno-element/tests/routed.rs#handler_removed_during_raise_is_not_called_later_in_that_raise; crates/uno-element/tests/lifetime.rs#remove_handler_release_once_and_not_called_after.

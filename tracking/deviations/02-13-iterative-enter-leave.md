kind: behaviour
files: crates/uno-element/src/live_tree.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/depends.cpp:777
reason: WinUI's Enter/Leave recurse through CDependencyObject::Enter -> EnterImpl -> children (uielement.cpp:1251, :1625). The Rust walks use an explicit stack so a 10,000-deep tree does not overflow a small thread stack. The visit order is unchanged: IN_LIVE_TREE is set in pre-order, each element's requests (Loaded list) are added after its children (post-order), and Unloaded is queued parent first in pre-order.
evidence: crates/uno-element/tests/loaded_order.rs#enter_is_synchronous_pre_order_and_loaded_waits_for_the_pump and #leave_is_synchronous_and_unloaded_is_raised_parent_first_on_the_next_pump assert the order; crates/uno-element/tests/lifetime.rs#deep_10k_live_chain_on_a_256_kib_stack_drops_to_baseline runs the walks on a 256 KiB stack.

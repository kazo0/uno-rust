kind: behaviour
files: crates/uno-element/src/layout_manager.rs, crates/uno-element/src/ui_element.rs, crates/uno-element/src/content_root.rs
upstream: winui@14364e6c src/dxaml/xcp/core/layout/LayoutManager.cpp:226-488, 571-605; src/dxaml/xcp/core/core/elements/uielement.cpp:4221-4340
reason: When a layout does not come to rest in 250 rounds, WinUI ends it. UnhandledException gets the error AG_E_LAYOUT_CYCLE, and the process ends when nobody handles it. The port draws the window and tells the app once. After the 250 rounds the frame goes on for up to 250 more without the handlers of the app for SizeChanged, LayoutUpdated and EffectiveViewportChanged. If the tree is still dirty then, a last round gives every element, popup and list a place, and the frame draws that.
evidence: crates/uno-element/tests/layout_limits.rs (runaway_size_changed, runaway_layout_updated, runaway_effective_viewport_changed, runaway_actual_width_callback, runaway_beside_a_repeater)

What an app sees:

- One error through UnhandledException for each fault. The next one comes only after a layout of this window came to rest within the normal rounds.
- Until then a frame has 10 rounds with the handlers of the app and 10 without them, in place of 250 and 250, so that the window stays quick.
- When the layout changes itself, for example with a Width that is bound to an ActualWidth, the tree is never clean. Then the three handlers of the app do not run at all in this window until the fault ends, and the window asks for a new frame all the time.
- `UpdateLayout` and `update_layout` do not go on. They stop after 250 rounds, as before.

Two inner loops have a limit that WinUI does not have. A SizeChanged handler that arranges its own element again queues a new event each time; each such batch counts as a round. And the loops of nested `Arrange` calls do not multiply: when one of them has used its 250 turns, each call in this pass takes one turn and leaves the rest to the loop of the pass. WinUI leaves its loop as soon as an element needs a new measure.

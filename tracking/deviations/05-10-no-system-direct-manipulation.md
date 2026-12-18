kind: behaviour
files: crates/uno-element/src/ui_element.rs, crates/uno-element/src/gesture_input.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/UIElement_Partial.cpp (CancelDirectManipulations, TryStartDirectManipulation)
reason: WinUI hands touch contacts to system direct manipulation (DirectManipulation / InteractionContext) and offers UIElement.CancelDirectManipulations and TryStartDirectManipulation to control it; this port recognises every manipulation in-process with the Uno engine (D-12) and defers composition InteractionTracker, so no system direct manipulation exists. Both members exist and return false, the value WinUI returns when there is nothing to cancel or start; the Uno direct-manipulation tests in Given_InputManager are therefore n/a.
evidence: crates/uno-element/tests/manipulations.rs cancel_direct_manipulations_and_try_start_direct_manipulation_return_false (passing); Given_InputManager rows dispositioned n/a:no-system-direct-manipulation-in-this-port

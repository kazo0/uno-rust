kind: behaviour
files: crates/uno-element/src/text_editing/mod.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.Input.cs:824-827; uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBoxCore/TextBoxCore.Input.cs:1115-1142
reason: When the selection changes, Uno scrolls to the end that moves, also when the selection has a length, because it knows that end (`selectionEndsAtTheStart`). In the port the selection has a start and a length only. So the view follows the caret when the length is zero, and a change to a selection with a length leaves the view alone. Following the start would be wrong: after a drag to the right, Shift+Right would jump back to the start. What can be seen: Shift with an arrow key past the edge of the box does not scroll. A drag with the pointer scrolls, because there the place of the pointer counts.
evidence: crates/uno-element/tests/text_input.rs the_caret_stays_in_view_while_a_person_types, a_drag_past_the_edge_does_not_jump_back

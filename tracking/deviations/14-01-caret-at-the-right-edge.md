kind: behaviour
files: crates/uno-element/src/text_editing/mod.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:1755
reason: Uno makes the text of a box one pixel wider (`CaretThickness`), so that a caret behind the widest line has a place. In the port this would change the width of each box. So the caret takes no part in the measure, and behind the widest line it stands on the last pixel of the text and not next to it. The last letter and the caret can share that pixel.
evidence: crates/uno-element/tests/text_input.rs a_right_aligned_caret_stays_inside_and_at_rest

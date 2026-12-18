kind: test
files: crates/uno-element/src/gesture_input.rs, crates/uno-element/tests/gestures.rs
upstream: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs
reason: Uno's Parent_DoubleTapped_When_Child_Has_Tapped asserts childBorderTaps == 2 with the comment "This doesn't look right. It should be 1."; this port raises a gesture once per interaction along the bubbling route (plan 05-10 must-have; WinUI routing under D-12), so the child's Tapped handler runs once and the test asserts 1.
evidence: crates/uno-element/tests/gestures.rs parent_double_tapped_when_child_has_tapped (passing)

kind: behaviour
files: crates/uno-element/src/ui_element.rs, crates/uno-element/src/layout_storage.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/UIElement_Partial.cpp:279-345
reason: In WinUI, Measure fails for NaN, and Arrange for NaN or infinity, and the panel of the app gets the error. Both calls of the port have no result, so the port goes on with 0 in place of such a number. Measure with infinity works as in WinUI.
evidence: crates/uno-element/tests/layout.rs (a_measure_with_nan_is_one_with_zero, an_arrange_with_numbers_that_are_not_finite_is_one_with_zero, a_number_is_recorded_again_after_a_valid_one)

The port keeps one diagnostic record (`NumberReplaced`) for each element and each of the two calls. It records the next one only after the element got other, valid numbers.

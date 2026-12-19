kind: behaviour
files: crates/uno-element/src/scrolling/repeat_button.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/RepeatButton_Partial.cpp
reason: WinUI checks `Delay < 0` and `Interval <= 0` in `OnPropertyChanged2` (OnDelayPropertyChanged/OnIntervalPropertyChanged, :149-182), after the value is stored, and fails the set with E_FAIL. The port rejects the same values in `validate_set` with `PropertyError::InvalidValue`, before anything is stored, so a rejected value never becomes the effective value the repeat timer reads.
evidence: winui@14364e6c src/dxaml/xcp/dxaml/lib/RepeatButton_Partial.cpp:149-182; tested by crates/uno-element/tests/scroll_primitives.rs#repeat_button_defaults_follow_winui (Delay -1 and Interval 0 rejected, Delay stays 500).

kind: behaviour
files: crates/uno-types/src/grid_length.rs
upstream: winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp:1711
upstream: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs:28
reason: WinUI's GridLengthFromString calls FloatFromString on the trimmed string and never checks the remaining suffix, so "42,5" parses as Pixel 42; Uno's When_String DataRow expects InvalidOperationException for "42,5". WinUI wins (source-of-truth rule), so that DataRow is not ported.
evidence: crates/uno-types/tests/converters.rs when_string_matches_winui_grid_length_from_string asserts grid_length_from_string("42,5") == GridLength { value: 42.0, unit: Pixel }.

kind: behaviour
files: crates/uno-types/src/duration.rs, crates/uno-types/src/key_time.rs
upstream: winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp:1454
upstream: uno@2644c82a6f src/Uno.UI/Extensions/TimeSpanExtensions.cs:9
reason: WinUI's DurationToString/KeyTimeToString format a TimeSpan as [-]d.hh:mm:ss.fffffff ("0.00:00:24.0000000"), while Uno's Duration.ToString uses ToXamlString ("00:00:24"). WinUI wins, so When_Duration_Is_TimeSpan is n/a:winui-differs (its ToString assertion does not match WinUI).
evidence: crates/uno-types/tests/converters.rs when_duration_is_time_span_matches_winui asserts Duration::TimeSpan(240_000_000).to_string() == "0.00:00:24.0000000".

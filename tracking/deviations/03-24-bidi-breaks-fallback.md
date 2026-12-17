kind: behaviour
files: crates/uno-text/src/unicode_text.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/UnicodeText.cs:1180,1184
reason: Uno's ShapingRunEnumerator indexes its bidi break list unchecked; the port reads bidi_breaks with .get() and falls back to a terminal break (text end, direction of the last bidi break or LeftToRight) so no input string can index out of bounds (C-CR-01, T-03-53). With the multi-paragraph bidi fix the fallback is never taken; a debug_assert keeps a future regression visible in tests.
evidence: crates/uno-text/tests/layout_rules.rs multi_paragraph_non_ascii_measures_and_draws and bidi_runs_cover_every_paragraph ("café\nbar", "a\nب", "naïve\nمرحبا" LTR/RTL) panicked at unicode_text.rs:1648 before 03-24 and pass after it.

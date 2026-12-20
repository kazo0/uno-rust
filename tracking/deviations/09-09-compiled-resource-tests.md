# Compiled resource tests (09-09)

files: crates/uno-xamlc/tests/ported_resources.rs

The fixtures reproduce the XAML blobs at uno@2644c82a6f with a trailing source comment, UTF-8 without a BOM, and LF line endings. The linked dictionary follows the package path in Uno.UI.UnitTests.csproj. The UnitTests compiler profile adds that project's `unittests` namespace to the desktop profile.

The fixture manifest represents C# objects and ordinary properties as dependency objects and properties. The unused MyTextBox, StylesTestButton and StylesTestRadioButton subclasses use Control as their activatable base. The tests exercise the original template parts and custom properties on ResourceTestControl, StylesTestControl, MyControl and MyExtControl. Rust methods on the generated components apply the mode change, return GoToState's result and inspect the named states. The dispatcher and content root stand in for the test window.

The system foreground colors come from src/Uno.UI/UI/Xaml/Style/Generic/Generic.xaml at lines 1024, 2989 and 4951. The compiled test application merges Fluent resources and uses the same settings provider as the styling tests. All 13 ThemeResource rows and all three UserControl rows run. No tracker exceptions were added.

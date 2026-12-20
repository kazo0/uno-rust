kind: test
files: crates/uno-xaml/tests/repeater_templates.rs
upstream: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/
reason: The pinned inventory includes disabled tests and test-app-only controls. The entries below identify the specific contract missing in each case.
evidence: Line numbers refer to the pinned files in the upstream directory above.

## Item templates and view management

- `ItemTemplateTests.mux.cs`, `VerifyNullTemplateGivesMeaningfullError` (the HAS_UNO ignore above the method). This checks an exception message caught by the caller of UpdateLayout. Uno intentionally does not propagate layout exceptions to that caller.
- `ViewManagerTests.mux.cs:304–425`, `ValidateBringIntoViewOperations`. Uno disables the exact event-order test because the MUX CompositionPropertySpy synchronous UI-thread tick is unavailable. Ordinary wait-for-idle calls cannot reproduce that tick contract.
- `ViewManagerTests.mux.cs:499–556`, `ValidateElementCreationUponRemovals`. The same upstream ignore applies to vertical cache growth. A headless trial realized 18 items before the 16 removals and observed no subsequent ElementPrepared event. The upstream positive count assertion was retained during the trial. This is a coverage gap, not a passing port.
- `ViewManagerTests.mux.cs:746–785`, `CanResetLayoutAfterUniqueIdReset`. This disabled case expects null Layout to leave both items unrealized. The current WinUI implementation substitutes the default StackLayout (`winui@14364e6c src/controls/dev/Repeater/ItemsRepeater.cpp:820–840`). The active test `LayoutTests.mux.cs:133` explicitly requires that substitution.

## Harness

The dispatcher drives a ContentRoot and advances animation time on ChangeView. The headless tests supply the ScrollViewer presenter normally provided by the theme. The nested pages also receive an implicit 20 DIP minimum text line box because the test host has no font provider. Their XAML, final ViewChanged events, offsets and cache assertions remain in the tests. The binding case at `Given_ItemsRepeater.cs:1177–1282` uses the external object wrapper over a Rust BindableObject with an Items property.

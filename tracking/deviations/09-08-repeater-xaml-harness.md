kind: test
files: crates/uno-xaml/tests/repeater_templates.rs
upstream: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/
reason: The pinned inventory includes disabled tests and test-app-only controls. The entries below identify the specific contract missing in each case.
evidence: Line numbers refer to the pinned files in the upstream directory above.

## Item templates and view management

- `ItemTemplateTests.mux.cs:769–805`, `VerifyNullTemplateGivesMeaningfullError` (the HAS_UNO ignore above the method). This checks an exception message caught by the caller of UpdateLayout. Uno intentionally does not propagate layout exceptions to that caller.
- `ViewManagerTests.mux.cs:304–425`, `ValidateBringIntoViewOperations`. Uno disables the exact event-order test because the MUX CompositionPropertySpy synchronous UI-thread tick is unavailable. Ordinary wait-for-idle calls cannot reproduce that tick contract.
- `ViewManagerTests.mux.cs:499–556`, `ValidateElementCreationUponRemovals`. The same upstream ignore applies to vertical cache growth. A headless trial realized 18 items before the 16 removals and observed no subsequent ElementPrepared event. The upstream positive count assertion was retained during the trial. This is a coverage gap, not a passing port.
- `ViewManagerTests.mux.cs:746–785`, `CanResetLayoutAfterUniqueIdReset`. This disabled case expects null Layout to leave both items unrealized. The current WinUI implementation substitutes the default StackLayout (`winui@14364e6c src/controls/dev/Repeater/ItemsRepeater.cpp:820–840`). The active test `LayoutTests.mux.cs:133` explicitly requires that substitution.

## Flow layout

- `FlowLayoutTests.mux.cs:1302–1339`, `ValidateUniformGridWithItemsRelyingOnAspectRatio`. The XAML activates `MUXControlsTestApp.Utilities.AspectRatioRespectingControl`, a private test application control outside the public API model. A fixed-size replacement would bypass the very aspect-ratio measurement being tested.
- `FlowLayoutTests.mux.cs:1438–1458`, `VerifyUnconstrainedUniformGridLayout`. The XAML needs `Microsoft.UI.Xaml.Controls.LayoutPanel`. The API model lacks that type. The code-built test panel in `repeater_layouts.rs` has no public XAML activation contract. This is deferred to v2 control coverage (CTRL-05, remaining controls). LayoutPanel is not individually scheduled in the roadmap.
- `FlowLayoutCollectionChangeTests.mux.cs:534–549`, `ValidateRegularResets`. The test requires **four** GetAt calls on reset of three items. The trial made **three**. The pinned WinUI StackLayout preserves its measurement history on collection changes (`winui@14364e6c src/controls/dev/Repeater/StackLayout.cpp:103–116`, `StackLayoutState.cpp:30–49`). Only a cold layout measures an extra temporary item zero (`StackLayout.cpp:354–375`). The factory reads each item once (`ViewManager.cpp:732`). Uno's `src/Uno.UI/UI/Xaml/Controls/Repeater/StackLayout.mux.cs` has the same guard in GetAverageElementSize. The exact fourth-read expectation therefore remains unported. A separate test, `regular_reset_retains_stack_layout_size_estimate`, records four initial reads, three fresh reads after the seeded permutation in `Common/CustomItemsSource.mux.cs:118–134`, and all three realized text values. The stable reset test retains the upstream zero-read assertion.

## Harness

The dispatcher drives a ContentRoot and advances animation time on ChangeView. The headless tests supply the ScrollViewer presenter normally provided by the theme. The nested pages also receive an implicit 20 DIP minimum text line box because the test host has no font provider. Their XAML, final ViewChanged events, offsets and cache assertions remain in the tests. The binding case at `Given_ItemsRepeater.cs:1177–1282` uses the external object wrapper over a Rust BindableObject with an Items property.

The anchor fixture supplies a minimum button size of 64 by 32 DIPs for the otherwise unstyled button. `FlowLayoutTests.mux.cs:834–905` checks virtualization, factory calls and recycling bounds in both orientations. The test exposed a duplicate realization for index 900. Reusing the existing anchor as in `winui@14364e6c src/controls/dev/Repeater/ViewManager.cpp:26–66` fixes the extra recycle and preserves the anchor identity.

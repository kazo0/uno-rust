# API model sources

## Source files (Phase 2)

| File | Owner | Notes |
|------|-------|-------|
| `xamlom.json` | `tools/xamlom-extract` (plan 02-06) | Generated from XamlOM; **never hand-edited** (D-02). Primary source once the extractor lands. |
| `overrides.json` | hand-written | Patches (`add_type`, `remove_type`, `set_member`, `remove_member`) applied on top of the extractor output; every patch needs a non-empty `reason` (D-02). |
| `defaults.json` | `tools/defaults-extract` (plan 02-08) | Generated from WinUI's `GetDefaultValue` switch and checked against Uno (D-04); each literal entry carries a `source`, each `computed` entry an `owner`. |
| `types.json` | SPIKE-08 hand transcription | Legacy source, removed when `xamlom.json` lands (plan 02-06). |

`api-gen` reads exactly one of `xamlom.json` or `types.json` (both present, or
neither, is an error), then applies `overrides.json` and `defaults.json` when
present, in that order, before validating and assigning IDs.

`types.json` is hand-transcribed from WinUI 3 at `microsoft-ui-xaml`
`winui3/release/1.6-stable` `14364e6c` (local clone `X:\src\microsoft-ui-xaml`).
It is a representative subset of each type's members, not every member: enough
properties, events, methods and overridables to exercise every part of the model.

Abbreviations used below (all paths under `microsoft-ui-xaml/src/dxaml/xcp/`):

- `core.idl` = `dxaml/idl/winrt/core/microsoft.ui.xaml.coretypes.idl`
- `core2.idl` = `dxaml/idl/winrt/core/microsoft.ui.xaml.coretypes2.idl`
- `controls.idl` = `dxaml/idl/winrt/controls/microsoft.ui.xaml.controls.controls.idl`
- `controls2.idl` = `dxaml/idl/winrt/controls/microsoft.ui.xaml.controls.controls2.idl`
- `OM/` = `tools/XCPTypesAutoGen/XamlOM/Model/` (XamlOM's C# model)
- `Modules/` = `tools/XCPTypesAutoGen/Modules/` (XamlOM model types that live outside `Model/`)

## Per type

| Type | Came from | IDL (`runtimeclass`) | XamlOM class |
|------|-----------|----------------------|--------------|
| `Microsoft.UI.Xaml.DependencyObject` | IDL | `core.idl:1651` | `OM/Microsoft.UI.Xaml.cs:306` |
| `Microsoft.UI.Xaml.UIElement` | IDL; `inherits` flag from XamlOM | `core.idl:2115` | `OM/Microsoft.UI.Xaml.cs:602` (+ `OM/UIElement.cs:52`) |
| `Microsoft.UI.Xaml.FrameworkElement` | IDL; `inherits` flags from XamlOM | `core.idl:2471` | `OM/Microsoft.UI.Xaml.cs:1498` (+ `OM/FrameworkElement.cs:12`) |
| `Microsoft.UI.Xaml.Style` | IDL | `core.idl:2082` | `OM/Microsoft.UI.Xaml.cs:3752` |
| `Microsoft.UI.Xaml.SetterBase` | IDL | `core.idl:2053` | `OM/Microsoft.UI.Xaml.cs:3807` |
| `Microsoft.UI.Xaml.Setter` | IDL | `core.idl:2627` | `OM/Microsoft.UI.Xaml.cs:3826` |
| `Microsoft.UI.Xaml.Controls.Control` | IDL; `inherits` flags from XamlOM | `core.idl:3977` | `OM/Microsoft.UI.Xaml.Controls.cs:2986` |
| `Microsoft.UI.Xaml.Controls.ContentControl` | IDL | `controls.idl:1781` | `OM/Microsoft.UI.Xaml.Controls.cs:5765` |
| `Microsoft.UI.Xaml.Controls.Primitives.ButtonBase` | IDL | `controls.idl:2855` | `OM/Microsoft.UI.Xaml.Controls.Primitives.cs:294` |
| `Microsoft.UI.Xaml.Controls.Button` | IDL | `controls.idl:2386` | `OM/Microsoft.UI.Xaml.Controls.cs:1086` |
| `Microsoft.UI.Xaml.Controls.UserControl` | IDL | `controls.idl:2255` | `OM/Microsoft.UI.Xaml.Controls.cs:4129` |
| `Microsoft.UI.Xaml.Controls.Page` | IDL | `controls2.idl:1947` | `Modules/Controls/Page.cs:11` |
| `Microsoft.UI.Xaml.Controls.ItemsControl` | IDL | `controls.idl:1838` | `OM/Microsoft.UI.Xaml.Controls.cs:4171` |
| `Microsoft.UI.Xaml.Controls.Panel` | IDL | `controls.idl:1539` | `OM/Microsoft.UI.Xaml.Controls.cs:2429` |
| `Microsoft.UI.Xaml.Controls.StackPanel` | IDL | `controls.idl:2090` | `OM/Microsoft.UI.Xaml.Controls.cs:3469` |
| `Microsoft.UI.Xaml.Controls.Grid` | IDL; attached `Row`/`Column`/`RowSpan`/`ColumnSpan` from the static `Get*/Set*` pairs at `controls.idl:1822-1832` | `controls.idl:1801` | `OM/Microsoft.UI.Xaml.Controls.cs:3888` |
| `Microsoft.UI.Xaml.Controls.Border` | IDL | `controls.idl:1407` | `OM/Microsoft.UI.Xaml.Controls.cs:5658` |
| `Microsoft.UI.Xaml.Controls.TextBlock` | IDL; `inherits` flags from XamlOM | `controls.idl:1670` | `Modules/Controls/TextBlock.cs:13` |
| `Microsoft.UI.Xaml.Controls.Image` | IDL | `controls.idl:1495` | `OM/Microsoft.UI.Xaml.Controls.cs:2521` |
| `Microsoft.UI.Xaml.Shapes.Shape` | IDL | `core2.idl:1737` | `OM/Microsoft.UI.Xaml.Shapes.cs:10` |
| `Microsoft.UI.Xaml.Shapes.Rectangle` | IDL | `core2.idl:1828` | `OM/Microsoft.UI.Xaml.Shapes.cs:285` |

Every type exists in both the IDL and XamlOM. None needed Uno.

**Defaults came from neither.** WinUI's IDL has no default values, and XamlOM's
model carries none as attributes either. In WinUI the defaults live in the core
C++ (field initialisers such as `m_eOpacityPrivate`, and `GetDefaultValue`
overrides in `dxaml/lib/*_Partial.cpp`); in Uno they are the `PropertyMetadata`
/ `[GeneratedDependencyProperty(DefaultValue = ...)]` values in C#. The defaults
here are WinUI's documented defaults and must be checked against one of those
two before Phase 2 relies on them. A value that WinUI sets in `InitializeDefaults`
(`src/dxaml/xcp/core/core/elements/DefaultValues.cpp`) is a patch in
`overrides.json`; all of that file was compared with the model on 2026-12-28.

## Extractor rules (D-20)

`tools/xamlom-extract/Program.cs` `AddOverridables` emits the protected overridables XamlOM
declares, and — scoped to the `Microsoft.UI.Xaml.Automation.Peers` namespace only — also
synthesises a `<Name>Core` overridable for every public virtual method of a peer class
(`GetName` → `GetNameCore`, `IsEnabled` → `IsEnabledCore`, `SetFocus` → `SetFocusCore`, ...).
This mirrors the IDL generator's rule and produces the 47 `overridable` members of
`coretypes.idl` `runtimeclass AutomationPeer` (40 synthesised plus the 7 XamlOM declares as
protected virtual). The scope keeps every other type's `ids.lock` entries unchanged
(T-07-15, plan 07-10).

## What each source provides

| Need | IDL (`.idl`, 145 files) | XamlOM (`XamlOM/Model`, C#) | Uno (C# stubs and DPs) |
|------|-------------------------|-----------------------------|------------------------|
| Types, bases, namespaces | yes | yes | yes |
| Properties and value types | yes (as WinRT properties) | yes, plus `NativeStorageType` | yes |
| Read-only | yes (`{ get; }`) | yes (`[ReadOnly]`, private setters) | yes |
| Attached properties | only as static `GetX`/`SetX` pairs; must be inferred | yes (`[Attached]`-style metadata) | yes (`RegisterAttached`) |
| Inherited properties | **no** | yes (`[PropertyFlags(IsValueInherited = true)]`) | yes (`FrameworkPropertyMetadataOptions.Inherits`) |
| Default values | **no** | **no** | yes |
| Events and handler types | yes | yes | yes |
| Public methods, overloads | yes (`[method_name]` disambiguates overloads) | yes | yes |
| Overridables | yes (`overridable` keyword) | yes (`protected virtual`) | yes (`protected virtual`, but Uno-specific extras mixed in) |
| Protected members | yes (`protected` keyword) | yes | yes |
| Internal/private DPs (not ABI) | no (good) | yes, mixed in; must be filtered by `[DependencyPropertyModifier(Modifier.Private)]`/`internal` | yes, mixed in |
| Machine-readable without a C++/C# toolchain | needs a MIDL-grammar parser (no Rust crate does WinRT MIDL 3) | needs building XamlOM (a .NET project) and reflecting over it | needs Roslyn or reflection over `Uno.UI.dll` |

Mechanically, XamlOM gives everything the IDL gives plus the dependency-property
flags (inherits, storage, private DPs) in one place: XamlOM's generator emits
these IDL files (`tools/XCPTypesAutoGen/XamlGen/Program.cs` references
`coretypes.idl` and `controls.controls.idl`; XamlOM marks members with
`[CodeGen(CodeGenLevel.IdlAndPartialStub)]`). The recommendation is recorded in
`spikes/s08-api-model/README.md` ("Source of truth").

## `src/controls/dev` types (Phase 7 D-16, Phase 8 D-09)

XamlOM does not cover WinUI's `src/controls/dev` controls (the WinUI 2 lineage: ItemsRepeater,
ProgressBar, NavigationView, TabView, ...). Those types reach the model as `overrides.json`
`add_type` patches transcribed from the control's own `.idl` at `winui@14364e6c`; each patch
`reason` names the IDL path and line of its `runtimeclass`/`enum` block. Transcription rules:

- A constructor (parameterless, or the peer's owner constructor) sets `activatable`;
  `runtimeclass` without `unsealed` sets `sealed`.
- `{ get; }` sets `read_only`; a field-style member (`Double Value;`) is a get/set property.
- A `static DependencyProperty XProperty { get; }` field is not a member: it sets
  `dp_handle_public` on property `X`. A static `GetX`/`SetX` pair is the attached property `X`
  with `target_type` taken from the first parameter.
- `[contentproperty("X")]` sets `content_property`.
- Members in `[MUX_PREVIEW]`/`[MUX_INTERNAL]` groups are omitted:
  `src/controls/idl/Microsoft.UI.Xaml.Controls.idl:135` defines both as
  `feature(Feature_Experimental)`, which is not stable public API. `MUX_PUBLIC_V2`..`V7` members
  are public (WinAppSDK 1.1-1.6) and included.
- Implemented provider interfaces (`IExpandCollapseProvider`, `IRangeValueProvider`, ...) are not
  modelled: `TypeDef` has no interface list.

| Batch | Types | IDL (`src/controls/dev/`) |
|-------|-------|---------------------------|
| 08-01 Task 1 | `ProgressBar`, `ProgressBarTemplateSettings`, `ProgressBarAutomationPeer` | `ProgressBar/ProgressBar.idl` |
| 08-01 Task 2 | `ProgressRing`, `ProgressRingTemplateSettings`, `ProgressRingAutomationPeer` | `ProgressRing/ProgressRing.idl` |
| 08-01 Task 2 | `NumberBox`, `NumberBoxValueChangedEventArgs`, `NumberBoxSpinButtonPlacementMode`, `NumberBoxValidationMode`, `NumberBoxAutomationPeer` | `NumberBox/NumberBox.idl` |
| 08-01 Task 2 | `CommandBarFlyout`, `TextCommandBarFlyout` | `CommandBarFlyout/CommandBarFlyout.idl` |
| 08-01 Task 2 | `RadioMenuFlyoutItem` | `RadioMenuFlyoutItem/RadioMenuFlyoutItem.idl` |
| 08-01 Task 2 | `Expander`, `ExpanderTemplateSettings`, `ExpandDirection`, `ExpanderExpandingEventArgs`, `ExpanderCollapsedEventArgs`; `ExpanderAutomationPeer` | `Expander/Expander.idl`; `Expander/ExpanderAutomationPeer.idl` |
| 08-01 Task 2 | `InfoBar`, `InfoBarSeverity`, `InfoBarCloseReason`, `InfoBarClosedEventArgs`, `InfoBarClosingEventArgs`, `InfoBarTemplateSettings`, `Primitives.InfoBarPanel`, `InfoBarAutomationPeer` | `InfoBar/InfoBar.idl` |
| 08-01 Task 2 | `NavigationView`, `NavigationViewItem`, `NavigationViewItemBase`, `NavigationViewItemHeader`, `NavigationViewItemSeparator`, `NavigationViewTemplateSettings`, six enums, seven event-args types; `Primitives.NavigationViewItemPresenter`, `Primitives.NavigationViewItemPresenterTemplateSettings`; `NavigationViewAutomationPeer`, `NavigationViewItemAutomationPeer` | `NavigationView/NavigationView.idl`; `NavigationView/NavigationViewItemPresenter.idl`; `NavigationView/NavigationViewItemAutomationPeer.idl` |
| 08-01 Task 2 | `TabView`, `TabViewItem`, `Primitives.TabViewListView`, `TabViewItemTemplateSettings`, `TabViewWidthMode`, `TabViewCloseButtonOverlayMode`, eight event-args types, `TabViewAutomationPeer`, `TabViewItemAutomationPeer` | `TabView/TabView.idl` |

Not added: `HyperlinkAutomationPeer` and `SplitViewLightDismissAutomationPeer` are `internal class`
in XamlOM at the pin (`XamlOM/Model/Microsoft.UI.Xaml.Automation.Peers.cs:718`, `:1367`) and in
no public `.idl`, so they are not public API; their plans implement them as internal peers.
`MenuBar`, `MenuBarItem`, `Pivot`, `PivotItem` are out of the Phase 8 plan list (D-11).

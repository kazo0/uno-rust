---
phase: quick-261220-ou5
plan: 01
status: complete
subsystem: catalog
tags: [uno-headless, focus, combobox, autosuggestbox]
---

# Activated ComboBox and Find measurements for 08-60

**H8 is focus-state coercion.** Uno gives `ComboSelected` the initial focus. The focus manager retains a `Programmatic` request, but the control reports `Pointer` and its template selects the empty `PointerFocused` state. This explains why the selected ComboBox looks unfocused in the references. Preserve first-focusable selection and activation. The 08-54 hypothesis about inactive selection or an unfocused plugin did not hold.

## Activation and input

The probe sampled immediately after `window.Activate()`, after the first settled layout just before `OnLaidOut`, and after `BeforeSnapshot` just before `RenderTargetBitmap.RenderAsync`. At synchronous return the page had no XamlRoot. The named controls still reported Unfocused and ComboSelected.IsSelectionActive was false. The root-scoped owner and plugin could only be queried at the later samples.

At both later samples `IsPluginFocused()` was true. The request column is the focus manager's private `_realFocusStateForFocusedElement`. Device is `ContentRoot.InputManager.LastInputDeviceType`. Every theme and scale gave the same states for a given input.

| Page and sample | Focus owner | Request | Device | Control FocusState | Template CommonStates | Template FocusStates |
| --- | --- | --- | --- | --- | --- | --- |
| Dropdowns before input and normal snapshot | ComboSelected | Programmatic | None | Pointer | Normal | PointerFocused |
| Dropdowns pointerover snapshot | ComboSelected | Programmatic | Mouse | Pointer | PointerOver | PointerFocused |
| TextInput before input and normal snapshot | TextEmpty | Programmatic | None | Pointer | Focused | Combined with CommonStates |
| TextInput focused snapshot | TextFilled | Pointer | Mouse | Pointer | Focused | Combined with CommonStates |

- ComboSelected had SelectedIndex 1, IsSelectionActive true, IsEnabled true, IsTabStop true and UseSystemFocusVisuals false. LayoutRoot hosted both groups. Hover changed `m_IsPointerOverMain` from false to true. ComboEmpty remained Unfocused with inactive selection.
- TextFilled started Unfocused/Normal. Clicking it left TextEmpty Unfocused/Normal. The current CatalogScene.ApplyState injects a real move or click, superseding the 08-39 description of direct state changes.

### Source evidence

- WinUI `14364e6c`, `src/dxaml/xcp/core/dll/focusmgr.cpp:1837-38,1873,2001,3204-3251,3288-3297` and Uno `2644c82a6f`, `src/Uno.UI/UI/Xaml/Input/FocusManager.mux.cs:1698-99,1728,1835,1876,2947-3030` separate the request from the effective state. Initial window focus normally requests Programmatic. Coercion maps it to Pointer by default, Keyboard for keyboard or gamepad/remote, with an exception for non-navigation input from the software keyboard. Eligibility uses the original request.
- Uno `Controls/ComboBox/ComboBox.partial.mux.cs:314-333` maps Pointer to PointerFocused for an enabled, closed ComboBox with active selection and plugin focus. `src/Uno.UI.FluentTheme/Resources/PriorityDefault/ComboBox_themeresources.xaml:381,474-505` binds system visuals to the reveal setting and leaves PointerFocused empty. `Controls/TextBoxCore/TextBoxCore.cs:612-630` combines the groups and treats pointer focus as Focused.
- At worktree base `3859814e`, `crates/uno-element/src/focus_manager.rs:683-689` returns the input unchanged. Lines 751-816 already separate request, eligibility, stored real state and effective control state. The root tracks the last device (line 959). `dropdowns/combo_box.rs:615-616` already handles Pointer. Check the shared coercion path and test the distinction between a programmatic request and an actual pointer request, including AllowFocusOnInteraction.

## Find geometry

Window-relative (x, y, width, height) in DIPs at scale 1. All six 100% Dropdowns sheets agreed. At 150% the button, presenter and icon moved down 59 DIPs.

| Element | 100% | 150% | Details at 100% |
| --- | --- | --- | --- |
| SuggestQuery and embedded TextBox | (84,304,200,33) | (84,360,200,40) | TextBox padding 10,5,6,6 |
| QueryButton | (248,307,32,28) | (248,366,32,28) | Desired 34×28, left margin 2, font 14 |
| ContentPresenter | (249,310,30,22) | (249,369,30,22) | Desired 14×20, margins 1,3,1,3, font 12 |
| SymbolIcon, its Grid and TextBlock | (259,315,12,12) | (259,374,12,12) | Find, U+E721, font 12 |

The query grid columns measured 162, 0, 34, 4. The button and presenter each had centered content on both axes, border thickness 1, padding 0,0,-2,0 and the same type of content (SymbolIcon). Uno `Controls/AutoSuggestBox/AutoSuggestBox.cs:428-442` resets the symbol font size to inherit. Fluent `AutoSuggestBox_themeresources.xaml:9-29,102,227-243` supplies the icon size, margins, button and presenter bindings.

Uno `Controls/ContentPresenter/ContentPresenter.cs:1105-1148` computes the inner rectangle from border and padding, then centers the desired child. Here the inner rectangle is (250,311,30,20). The offset is ((30−12)/2, (20−12)/2) = (9,4), yielding (259,315). In the light normal 100% capture, 25 pixels inside the icon have alpha > 60 and red < 170, spanning x=260–269 and y=316–325 inclusive. This confirms the Uno side of 08-58. The reported Rust ink is 9 pixels farther right, exactly one horizontal centering offset. Compare the Rust column widths, presenter bounds, alignment and child origin in that order. A repeated offset or right alignment could explain the shift, but this run did not trace Rust or establish the exact H6 defect.

## Reproduction and verification

1. Copied `tools/oracles/uno-capture` to ignored `target/ou5/probe`, the two page files and all seven sidecar font paths under `target/ou5`, and the existing `X:/src/uno-rust/tools/oracles/uno-capture/bin/Release/net10.0/win-x64` output to `target/ou5/run`. Checked `git -C X:/src/uno rev-parse HEAD` against `2644c82a6f5ab02a9693c756fb7183c38c9b3217`. SHA-256 matched the local Release assemblies including Uno.UI, Headless, FluentTheme, Composition.Skia and the three Generic runtime assemblies. Used `git -C X:/src/microsoft-ui-xaml show 14364e6c:src/dxaml/xcp/core/dll/focusmgr.cpp` for the pinned C++ source.
2. In the copy only, added the three observations to ElementSceneBase.Capture. Used FocusManager.GetFocusedElement(root.XamlRoot), reflection on VisualTree.GetFocusManagerForElement and the manager and controls, CatalogScene.Tree, VisualStateManager.GetVisualStateGroups and TransformToVisual(null). Guarded the absent early root after the first probe showed that querying it throws. No input or layout overrides were added.
3. Ran the following from the worktree root. The temporary response file used the copied C# sources and generated global usings, .NET 10.0.16 reference pack, cached managed runtime references and the existing Uno.icu-win 77.4.1 resource named UnoCapture.icudt.dat. Compiled the probe only. No Uno project build or restore.

```powershell
Set-Location target/ou5
dotnet 'C:/Program Files/dotnet/sdk/10.0.303/Roslyn/bincore/csc.dll' /noconfig '@args.rsp'
dotnet run/UnoCapture.dll --repo . --scene catalog --page Dropdowns --theme light --text-scale 1 --state pointerover
python compare.py
python validate.py
```

The disposable scripts and response file are local to the ignored directory. The loop repeated the example command in fresh processes using page, theme, text scale and state from each tracked pair. Output went only to the isolated repo. Pillow decoded both images as RGBA and checked `ImageChops.difference(a,b).getbbox(alpha_only=False)` was empty. Parsed JSON, dimensions, owner, request, device, control and template states and Find geometry were also checked.

**Passed** — final probe compilation and 15/15 comparisons, each with zero differing pixels out of 1024×720 and identical parsed sidecars. Both pages covered Light, Dark and HighContrast at 100% normal and their respective state sheets, Light 150% normal, plus TextInput Dark 200% normal. No thresholds or masks. This verifies the diagnostic against the oracle. No Rust build, Rust candidate rerun, interactive window or WebAssembly test was performed for this docs-only task. No shared handoff, pin, reference or tracked code was edited.

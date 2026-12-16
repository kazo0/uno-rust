kind: default-value
files: crates/uno-meta/src/generated.rs
upstream: winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp, src/dxaml/xcp/core/dll/xcpcore.cpp, src/dxaml/xcp/core/text/common/InheritedProperties.cpp; uno@2644c82a6f src/Uno.UI (DependencyProperty.Register/RegisterAttached and [GeneratedDependencyProperty])
reason: WinUI C++ is the source of truth (D-04, PROJECT source-of-truth rule). Where Uno's PropertyMetadata or [GeneratedDependencyProperty(DefaultValue=...)] differs from WinUI's GetDefaultValue, the port takes WinUI's value and records the disagreement here; Uno-only values never become defaults.
evidence: api/sources/defaults-check.md (generated cross-check report; Agree 160, Disagree 15, Unchecked 26, Not in Uno 161, summing to the 362 WinUI literal defaults). Every default in api/sources/defaults.json cites winui@14364e6c file:line.

## Disagreements (15)

| Property | WinUI | Uno |
|----------|-------|-----|
| `Microsoft.UI.Xaml.Automation.AutomationProperties.Name` | `null` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:873` | `"" (empty string)` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Automation/AutomationProperties.cs:282` |
| `Microsoft.UI.Xaml.Controls.ContentPresenter.FontSize` | `11.0` — `winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:1518` | `14.0` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ContentPresenter/ContentPresenter.cs:244` |
| `Microsoft.UI.Xaml.Controls.Control.FontSize` | `11.0` — `winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:1518` | `14.0` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Control/Control.cs:577` |
| `Microsoft.UI.Xaml.Controls.FontIconSource.Glyph` | `null` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:913` | `"" (empty string)` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/IconSource/FontIconSource.cs:42` |
| `Microsoft.UI.Xaml.Controls.Primitives.RepeatButton.Delay` | `500` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:715` | `250` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/RepeatButton/RepeatButton.cs:34` |
| `Microsoft.UI.Xaml.Controls.Primitives.RepeatButton.Interval` | `33` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:719` | `250` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/Primitives/RepeatButton/RepeatButton.cs:53` |
| `Microsoft.UI.Xaml.Controls.RichEditBox.TextAlignment` | `Left` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:732` | `DetectFromContent` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RichEditBox/RichEditBox.Properties.cs:484` |
| `Microsoft.UI.Xaml.Controls.RichTextBlock.FontSize` | `11.0` — `winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:1518` | `14.0` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/RichTextBlock/RichTextBlock.Properties.cs:169` |
| `Microsoft.UI.Xaml.Controls.ScrollViewer.VerticalScrollBarVisibility` | `Visible` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:518` | `Auto` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs:183` |
| `Microsoft.UI.Xaml.Controls.ScrollViewer.ZoomMode` | `Enabled` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:509` | `Disabled` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ScrollViewer/ScrollViewer.cs:308` |
| `Microsoft.UI.Xaml.Controls.TextBlock.FontSize` | `11.0` — `winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:1518` | `14.0` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:482` |
| `Microsoft.UI.Xaml.Documents.TextElement.FontSize` | `11.0` — `winui@14364e6c src/dxaml/xcp/core/dll/xcpcore.cpp:1518` | `14.0` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Documents/TextElement.cs:119` |
| `Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition.FromHorizontalOffset` | `0.0` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:693` | `40.0` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/EntranceThemeTransition.cs:32` |
| `Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition.FromVerticalOffset` | `28.0` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:698` | `0.0` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/EntranceThemeTransition.cs:46` |
| `Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition.IsStaggeringEnabled` | `false` — `winui@14364e6c src/dxaml/xcp/components/DependencyObject/DependencyProperty.cpp:341` | `true` — `uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/Animation/EntranceThemeTransition.cs:61` |

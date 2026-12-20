---
phase: quick-261220-p3n
plan: 01
status: complete
subsystem: catalog
tags: [uno-headless, navigationview, commandbar, expander, visual-states]
---

# Navigation and command icon measurements for 08-60

**The compact pane is clipped to 48 DIPs, but its items arrange at 88 DIPs at 100% and 103 at 150%.** The active visual state resolves the source binding to 48. The effective Width on PaneContentGrid is Auto before arrange. The same discrepancy between a bound state setter and its public value explains why the expanded Expander header paints square top corners.

## Bound visual state setters

At snapshot, NavLeftCompact reported DisplayMode Compact, IsPaneOpen false and m_isClosedCompact true. Its CompactPaneLength was 48 at Style precedence. RootSplitView was closed in CompactOverlay, with CompactPaneLength 48 at Local precedence bound to NavLeftCompact.CompactPaneLength. RootGrid reported ClosedCompact and ListSizeCompact in PaneStateGroup and PaneStateListSizeGroup. The pinned template defines the two width setters in `src/Uno.UI.FluentTheme/Resources/PriorityDefault/NavigationView.xaml:80–91`.

| Active setter | Binding on Setter.InternalValueProperty | Public Setter.Value | Target local value | Effective target |
| --- | --- | --- | --- | --- |
| ListSizeCompact → PaneContentGrid.Width | NavLeftCompact.CompactPaneLength = 48 | null | UnsetValue, no direct Width binding | NaN (Auto), Animations precedence |
| ExpandDown → ExpanderHeader.CornerRadius | ExpanderExpanded.CornerRadius filtered to 4,4,0,0 | null | 4,4,4,4 via template binding | 0,0,0,0, Animations precedence |

Both bindings used RelativeSource TemplatedParent. Both setters had resolved element targets, instantiated target paths and null value providers. ShadowCaster.Width also had internal value 48 and public value null. The literal PaneContentGrid.HorizontalAlignment setter had public value Left. As controls, NavTop was in ListSizeFull with default Width on its hidden pane, and the collapsed Expander was in CollapseUp with effective Local radius 4,4,4,4.

At Uno `2644c82a6f`, `src/Uno.UI/UI/Xaml/Setter.cs:38–59,160–175,200–202` refreshes the internal binding, then assigns `path.Value = Value`. That getter reads the provider or backing field. The observed split occurs at setter application. There is no effective width of 48 for layout to override. The Expander template binds the state setter and the header's base radius separately in `Expander.xaml:63–65,112–115` in the same Fluent resources directory. These measurements describe this pinned renderer only.

## Compact NavigationView

Bounds are window-relative (x,y,width,height) in DIPs after transforms, before clipping. Desired sizes include margins. Tables use Light 100% at 96 DPI. Margins, padding and thickness run left, top, right, bottom. Radii start at top left and go clockwise. Unless specified, margins are zero and layout alignment is Stretch/Stretch.

| Element | Bounds | Desired | Details |
| --- | --- | --- | --- |
| NavLeftCompact | (24,56,976,200) | 320×200 | RootSplitView same bounds, desired 320×132, columns 48/928 |
| PaneRoot | (24,56,320,200) | 320×132 | Left/Stretch, border 1, local clip (0,0,48,200) |
| Inner Border | (25,57,318,198) | 86×130 | Contains PaneContentGrid |
| PaneContentGrid | (24,60,88,192) | 86×130 | Left/Stretch, margin −1,3,−1,3, rows 0/0/40/0/0/0/152 |
| ItemsContainerGrid | (24,100,88,152) | 88×84 | Rows 148/0/4/0 |
| MenuItemsScrollViewer, ScrollContentPresenter, MenuItemsHost | (24,100,88,148) | 88×80 | ItemsRepeater host |
| Home / Mail item, NVIRootGrid and NavigationViewItemPresenter | (24,100,88,40) / (24,140,88,40) | 88×40 / 76×40 | Same arranged widths |
| LayoutRoot | (28,102,80,36) / (28,142,80,36) | 88×40 / 76×40 | Margin 4,2,4,2, radius 4, min height 36 |
| PresenterContentRootGrid and ContentGrid | Same as LayoutRoot | 80×36 / 68×36 | ContentGrid columns 40/40/0/0 |
| Label ContentPresenter | (68,110,40,20) / (68,150,40,20) | 40×20 / 28×20 | Stretch/Center, XamlAutoFontFamily 14 |
| IconBox | (40,112,16,16) / (40,152,16,16) | 16×16 | Center/Center, SymbolIcon text U+E80F / U+E715 actual and desired 20×20 before Viewbox scaling |

The widest item needs 4 + 40 + 40 + 4 = 88. The selected background extends beyond the clip. Its selection indicator is (28,112,3,16). At Light 150% the pane and both rows move down 7. PaneContentGrid is (24,67,103,192) desired 101×130. Home / Mail presenters desire 103×40 / 87×40 and both arrange at 103×40. Layout roots are 95×36, content columns 40/55/0/0 and labels desire 55×27 / 39×27. Dark and HighContrast at 100% keep the Light 100% geometry.

## Toggle and ellipsis

| Element | Bounds | Desired | Details |
| --- | --- | --- | --- |
| ButtonHolderGrid | (24,60,48,40) | 48×48 | Margin 0,4,0,4 |
| TogglePaneButton | (24,60,48,40) | 48×40 | Center/Top, padding 4,2,4,2, centered content |
| LayoutRoot | (28,62,40,36) | 48×40 | Margin 4,2,4,2, columns 40/0 |
| AnimatedIcon → Grid → FontIcon → Grid → TextBlock | (40,72,16,16) | 16×16 each | Centered AnimatedIcon, FontIconSource U+E700 size 16, FontIcon Stretch/Stretch |
| MoreButton | (536,56,48,48) | 48×48 | Stretch/Top, padding 14,19,14,0, centered content |
| Button Grid | (536,56,48,48) | 26×32 | No padding |
| ContentPresenter | (538,62,40,36) | 26×32 | Margin 2,6,6,6, zero border and padding, centered content, XamlAutoFontFamily 14 |
| FontIcon EllipsisIcon | (549,70,18,20) | 18×20 | U+E712 size 18, explicit height 20, Stretch/Center |
| Inner Grid | (549,70,18,20) | 18×18 | Fills icon |
| Inner TextBlock | (549,71,18,18) | 18×18 | One DIP down inside Grid |

Both inner TextBlocks use Stretch/Center, centered text, normal weight 400 and disabled text scaling. The FontIcons themselves report scaling enabled. The glyph family is `ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf`. At Light 150% both chains move down 7 with unchanged sizes even though the command bar grows from 48 to 50. At Light 100%, pixels with alpha above 10 within each text box span x40–55, y74–84 for the hamburger (48 pixels) and x551–564, y78–81 for the ellipsis (32 pixels). This descriptive ink check is separate from the unthresholded image comparison.

## Expander edges

Both controls align Left/Center. The expanded control is (24,312,185,101), collapsed (24,425,142,48), each matching desired size. The two headers align Stretch/Center with Stretch/Center content and padding 16,0,0,0. Background sizing is InnerBorderEdge.

| Painted element | Bounds | Desired | Border | Radius |
| --- | --- | --- | --- | --- |
| Expanded ToggleButtonGrid | (24,312,185,48) | 144×48 | 1 all | 0 all |
| ExpanderContent | (24,360,185,53) | 185×53 | 1,0,1,1 | 0,0,4,4 |
| Collapsed ToggleButtonGrid | (24,425,142,48) | 142×48 | 1 all | 4 all |

- Header columns are 107/60 and 64/60. Chevron borders (168,320,32,32) and (125,433,32,32) desire 60×32 with margin 20,0,8,0 and radius 4. Both use centered FontIconSource U+E70D size 12 at (178,330) and (135,443). Text is 12×12, weight 400, Stretch/Center, centered, scaling off. Body padding 16 puts the presenter at (41,376,151,20). Collapsed content clip height is zero.
- Light brushes in ARGB are #0F000000 stroke, #B3FFFFFF header, #80F6F6F6 body. Decoded RGBA at the expanded top left (24,312) and seam (48,359) is 0000000F. The next row (48,360) is F5F5F580. The collapsed top left (24,425) is fully transparent. Dark uses #19000000, #0DFFFFFF and #08FFFFFF respectively.
- HighContrast uses white on black. Header and chevron borders become 2 all around, body stays 1,0,1,1. Expanded header desires 146×48, collapsed width becomes 144. Chevron text x becomes 177 / 136.
- At Light 150% expanded bounds are (24,335,243,108), header desired 169×48, body (24,383,243,60), collapsed (24,455,167,48). Chevron origins are (236,353) and (160,473).

## Reproduction and verification

1. Copied the 261220-ou5 probe, response file, run directory and fonts into ignored `target/p3n`. Rebased absolute response paths, copied both current catalog page files, and replaced the prior diagnostic with a pre-render visual tree walk after CatalogScene.BeforeSnapshot. That method already fixes the SplitView column and pane clip, clears AnimatedIcon.Source and settles storyboards. The probe added no layout overrides.
2. Logged ActualWidth/Height, TransformToVisual(null) bounds, DesiredSize, grid definitions, font and template properties. Read VisualStateManager groups, ReadLocalValue, GetBindingExpression and reflected GetCurrentHighestValuePrecedence, Setter.InternalValueProperty and GetBindingExpressionInternal. Resolved the target via ElementNameSubject.ActualElementInstance.
3. Verified local Uno HEAD `2644c82a6f5ab02a9693c756fb7183c38c9b3217`. All 26 copied DLLs other than the recompiled entry assembly matched the existing win-x64 Release output by SHA-256. The packaged Fluent font also matched (SHA-256 `2573f53b71ebee599dfc94c60e1ea848d6d20e7e777d2c65d063822850e738b6`).
4. Ran these commands from the worktree root using the local disposable files. The loop launched a fresh process per page, theme and text scale, with the isolated directory as repo.

```powershell
Set-Location target/p3n
dotnet 'C:/Program Files/dotnet/sdk/10.0.303/Roslyn/bincore/csc.dll' /noconfig '@args.rsp'
python compare.py
python validate.py
```

**Passed** — probe compilation, page and seven sidecar font hash checks, layout assertions and 8/8 normal captures. Each page covered Light, Dark and HighContrast 100% and Light 150%. Zero differing pixels in each 1024×720 decoded RGBA image, identical parsed JSON including diagnostics, no masks or exclusions. Only the disposable Uno headless Skia probe ran. No Rust build, candidate comparison, WebAssembly run or interactive desktop test was performed. Tracked changes are confined to the quick plan and summary.

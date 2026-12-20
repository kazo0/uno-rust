---
phase: quick-261220-pfs
plan: 01
status: complete
subsystem: catalog
tags: [uno-headless, navigationview, visual-states, image-diff]
---

# NavigationView compact width control for 08-60

**Applying the bound PaneContentGrid.Width alone reproduces every Rust pixel in the left NavigationView across all four captures.** ShadowCaster.Width alone changes zero pixels. Three pixels per frame still differ on the top Overview selection indicator, two above the project threshold.

## Pixel evidence

Each cell gives **T0 / T4** pixel counts. T0 counts any decoded RGBA difference. T4 counts a maximum absolute channel difference strictly greater than 4, as in `tools/xtask/src/image_diff.rs`. Each comparison covers 1024×720 pixels at 96 DPI with no exclusions. The control applies both active widths. Home and Mail partition the entire original-to-control difference.

| Theme and text scale | Original vs Rust | Original vs control | Home | Mail | Control vs Rust |
| --- | ---: | ---: | ---: | ---: | ---: |
| Dark 100% | 186 / 181 | 183 / 179 | 158 / 154 | 25 / 25 | 3 / 2 |
| HighContrast 100% | 127 / 126 | 124 / 124 | 99 / 99 | 25 / 25 | 3 / 2 |
| Light 100% | 186 / 177 | 183 / 175 | 158 / 150 | 25 / 25 | 3 / 2 |
| Light 150% | 203 / 194 | 200 / 192 | 158 / 150 | 42 / 42 | 3 / 2 |

Bounds below are inclusive image coordinates (left, top)–(right, bottom).

| Theme and text scale | Original vs control T0 | Original vs control T4 | Original vs Rust T0 | Original vs Rust T4 |
| --- | --- | --- | --- | --- |
| Dark 100% | (64,102)–(71,164) | (65,102)–(71,164) | (64,102)–(81,341) | (65,102)–(81,339) |
| HighContrast 100% | (64,102)–(71,164) | (64,102)–(71,164) | (64,102)–(81,341) | (64,102)–(81,339) |
| Light 100% | (64,102)–(71,164) | (66,102)–(71,164) | (64,102)–(81,341) | (66,102)–(81,339) |
| Light 150% | (64,109)–(71,174) | (66,109)–(71,174) | (64,109)–(93,355) | (66,109)–(93,353) |

- **Left pane.** The two-width control changes only the last eight columns of the 48-DIP pane. At 100% Home spans y102–137 and Mail y155–164. At 150% they span y109–144 and y161–174. Mail changes only at x69–71. The hamburger and left selection indicator are outside the changed bounds. All pixels outside the two NavigationViews agree in all comparisons.
- **Top.** Original and control match exactly, including the logged NavTop subtree. Both differ from Rust at (68,339), (81,339), (68,341) at 100%, or (80,353), (93,353), (80,355) at 150%. Maximum channel deltas in that order are 5, 5, 2. These sites lie on the selected Overview rectangle at (67,339) or (79,353), 16×3 with XAML radii 2 (`NavigationView_themeresources.xaml:906`). Dark and Light alpha is 255 in Uno vs 250, 250, 253 in Rust. HighContrast stays opaque with black vs RGB (0,5,5), (0,5,5), (0,2,2). Rounded-edge raster coverage is a plausible separate cause. This experiment does not isolate the drawing operation or Skia version.

## What was varied

The pinned templates specify both Width bindings to the templated parent's CompactPaneLength. See WinUI `14364e6c:src/controls/dev/NavigationView/NavigationView.xaml:81–84` and Uno `2644c82a6f:src/Uno.UI.FluentTheme/Resources/PriorityDefault/NavigationView.xaml:82–85`. Uno `src/Uno.UI/UI/Xaml/Setter.cs:42–58,160–175,200–202,240` refreshes the internal dependency property binding and assigns the public Value to an animation binding path.

After the normal CatalogScene.BeforeSnapshot, NavLeftCompact was closed in Compact, ClosedCompact, PaneVisible and ListSizeCompact. NavTop was in ListSizeFull. Only the current ListSizeCompact state's two Width paths qualified. Both had a null public Value and a double 48 on their own Setter.InternalValueProperty. Each expression's DataItem was NavLeftCompact and its path was CompactPaneLength. NavTop's inactive setters also held 48 and were skipped.

| Left target | Local Width throughout | Original effective / actual | Both applied effective / actual |
| --- | --- | --- | --- |
| PaneContentGrid | Unset | Auto / 88 at 100%, Auto / 103 at 150% | 48 / 48 |
| ShadowCaster | 320 bound to TemplateSettings.OpenPaneLength | Auto / 0 | 48 / 48 |

Both targets retained Animations precedence. An initial assertion expecting two unset local values stopped before applying either width. The pinned template at line 410 explains ShadowCaster’s base binding. The completed probe checks that each original local value survives. The PaneCollapsed zero-width setter was inactive. PaneRoot retained its normal capture clip (0,0,48,200). Home and Mail LayoutRoot widths fell from 80 or 95 to 40. The ContentGrid columns went from 40/40/0/0 or 40/55/0/0 to 40/0/0/0. Both label presenters became zero width while the selected background's right edge moved inside the clip.

## Reproduction and checks

1. Copied the 261220-p3n probe, response file, run assets and fonts to ignored `target/pfs` and rebased the response paths. Compared the page and seven sidecar font hashes, the packaged Fluent font against p3n and all 26 support DLLs against existing win-x64 Release output. Used Roslyn from SDK 10.0.303 to compile only the probe (`dotnet <sdk>/Roslyn/bincore/csc.dll /noconfig @args.rsp`). Ran a fresh process for each theme and scale, with the scratch directory as repo, NavigationView as page and normal state. **4/4 original renders matched tracked RGBA exactly and parsed JSON matched including diagnostics** on Uno 2644c82a6f5ab02a9693c756fb7183c38c9b3217, headless software SkiaSharp 4.158.1.
2. Added a disposable post-settle hook immediately before the tree report and RenderTargetBitmap. For each qualifying setter, resolved Target.Target.ActualElementInstance, verified membership in the source NavigationView and read the existing private _bindingPath. Via reflection, performed the equivalent of `path.Value = setter.GetValue(internalValueProperty)` for the chosen subset. No literal width, local override, template edit or Rust input entered rendering. Ran UpdateLayout, dispatcher idle, rendered-frame wait and UpdateLayout in every variant.
3. **16/16 diagnostic renders passed** across four variants. Extra layout alone and ShadowCaster alone both matched the original exactly. PaneContentGrid alone matched the two-width output exactly. Verified unchanged active groups, local values, effective precedence, actual widths, clip, label geometry and top subtree. Diagnostic sidecars matched the original metadata because the hook operates outside its reporting. These captures are disposable evidence only.
4. Copied just the four 08-60 candidate PNGs into scratch. Verified the supplied a9456daa T4 baseline against the originals before comparing the control. The candidate checkout had advanced to e491a089 when inspected. The counts and copied bytes identify the comparison, with no independent build provenance assertion. SHA-256 prefixes in table order are `e2fa376542efac4f`, `a2587abd8633c05e`, `847861bf52693c43`, `195912457bbad09e`.

This tests settled state only. It does not establish transition timing, other controls, native WinUI rendering or a general upstream fix. No Rust or Uno workspace build, WebAssembly run, interactive test, tracked reference update or upstream modification was performed.

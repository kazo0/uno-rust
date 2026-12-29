# 08-41 golden hand-off (pair | root-cause file | diagnosis) — 08-49 owns every pair listed here

These figures were measured after 08-41's NavigationView and TabView fixes with `cargo xtask image-diff`. The policy was not changed: T=4, F=0.0001, which is about 74 px of 737,280. Before this plan the pairs failed at these levels:

| Pair | Before | After |
|------|--------|-------|
| navigationview light | 1.98% | 0.46% |
| navigationview dark | 2.01% | 0.49% |
| navigationview highcontrast | 0.97% | 0.29% |
| navigationview light-ts150 | 2.38% | 0.69% |
| tabview light | 1.24% | 0.089% |
| tabview dark | 1.24% | 0.116% |
| tabview light-ts150 | 1.31% | 0.151% |
| tabview highcontrast | 0.34% | 0.0091% (PASS) |

All four NavigationView pairs now draw the left-compact pane: the hamburger button, Home and Mail icons, the selection indicator, a transparent closed pane, content offset by CompactPaneLength, and the acrylic background while the pane overlays. The top pane is laid out as in Uno, and its settings item shows only an icon. All four TabView pairs now draw the selected tab's content and its background path. The causes listed below are all in files this plan does not own:

- **R1 (08-35 hand-off), headings and content TextBlocks drawn opaque.** Root-cause file: `crates/uno-element/src/text_block.rs`. Every TextBlock that has no local Foreground is affected: "Left compact", "Top", "TabView", "Compact pane content", "Top pane content", "The first document.", and the item labels. In the TabView pairs this is about 90% of the remaining pixels.
- **R3 (08-35 hand-off), the accent shade is computed.** Root-cause file: `crates/uno-styling/src/framework_theming.rs`. The NavigationView selection indicator uses AccentFillColorDefault: ours is #0060AA, Uno's is #005A9E.
- **R4, `CornerRadiusFilterConverter` is not ported.** Root-cause files: the API model (`api/model/uno-api.json` patch) and a new `crates/uno-element` primitives file. It is listed in `tracking/xaml-unknowns-baseline.txt` as `Type primitives:CornerRadiusFilterConverter`. The TabViewItem `TabContainer` (`TopCornerRadiusFilterConverter`) and the NavigationView `RootSplitView` and `ContentGrid` (`RightCornerRadiusFilterConverter`) bind their CornerRadius through this converter, so they render with square corners. This accounts for the 1px border along the top of the selected tab, which is straight in ours and curves with the 8px radius in Uno: 59-67 px per TabView pair, which alone is below the 74 px limit.
- **R5, the Uno oracle does not clip the closed-compact SplitView pane.** Root-cause files: `tools/oracles/uno-capture` and `tests/golden/catalog-navigationview-*.png`, so a re-capture decision is needed. The Fluent SplitView `ClosedCompactLeft` state clips `PaneRoot` with `PaneClipRectangle` translated by `NegativeOpenPaneLengthMinusCompactLength`. WinUI and the port clip the pane to CompactPaneLength (48px). The Uno reference draws it unclipped:
  - the Home and Mail labels and an 80px selected-item background run past the pane into the content area;
  - in HighContrast the black pane background covers "Compact pane content".

  These pixels can only match if the port drops a WinUI clip. 08-49 should decide between re-capturing and excluding the region.
- **R6, the Uno oracle has no selection indicator on the top-mode selected item.** Root-cause file: `tests/golden/catalog-navigationview-*.png` (oracle timing). Uno calls `AnimateSelectionChanged` from `OnRepeaterLoaded` before the top item's presenter has its template. WinUI's `FindSelectionIndicator` fallback then finds no indicator, and nothing calls it again. The port templates the item first, so the "Overview" indicator shows: 16x3 px, which is WinUI's documented look.
- **R7, the pane toggle glyph.** Root-cause file: `crates/uno-element/src/icons/animated_icon.rs`, part of REND-05 (v2). Uno draws `AnimatedGlobalNavigationButtonVisualSource` as an animated visual with thin strokes. The port's static AnimatedIcon draws the fallback symbol glyph (U+E700). The settings gear is affected the same way (AnimatedSettingsVisualSource against the Setting symbol).

catalog-navigationview-dark-ts100-100.png | crates/uno-element/src/text_block.rs; crates/uno-styling/src/framework_theming.rs; tools/oracles/uno-capture (re-capture); crates/uno-element/src/icons/animated_icon.rs | R1 text + R3 indicator accent + R5 unclipped compact pane in the oracle + R6 top indicator missing in the oracle + R7 toggle/settings glyph (0.4892%, was 2.0062%) | closed by 007a59f2
catalog-navigationview-highcontrast-ts100-100.png | crates/uno-element/src/text_block.rs; tools/oracles/uno-capture (re-capture); crates/uno-element/src/icons/animated_icon.rs | R5 (the oracle's unclipped black pane hides "Compact pane content"; the labels overflow) + R6 + R7 + R1 (0.2945%, was 0.9656%) | closed by 007a59f2
catalog-navigationview-light-ts100-100.png | crates/uno-element/src/text_block.rs; crates/uno-styling/src/framework_theming.rs; tools/oracles/uno-capture (re-capture); crates/uno-element/src/icons/animated_icon.rs | R1 + R3 + R5 + R6 + R7 (0.4618%, was 1.9830%) | closed by 007a59f2
catalog-navigationview-light-ts150-100.png | crates/uno-element/src/text_block.rs; crates/uno-styling/src/framework_theming.rs; tools/oracles/uno-capture (re-capture); crates/uno-element/src/icons/animated_icon.rs | R1 + R3 + R5 + R6 + R7 (0.6862%, was 2.3763%) | closed by 007a59f2
catalog-tabview-dark-ts100-100.png | crates/uno-element/src/text_block.rs; api/model/uno-api.json + new CornerRadiusFilterConverter file | R1 heading and content text (about 800 px) + R4 square TabContainer border corners (59 px) (0.1162%, was 1.2424%) | closed by 6041be8
catalog-tabview-light-ts100-100.png | crates/uno-element/src/text_block.rs; api/model/uno-api.json + new CornerRadiusFilterConverter file | R1 + R4 (0.0892%, was 1.2428%) | closed by 6041be8
catalog-tabview-light-ts150-100.png | crates/uno-element/src/text_block.rs; api/model/uno-api.json + new CornerRadiusFilterConverter file | R1 + R4 (0.1514%, was 1.3091%) | closed by 6041be8

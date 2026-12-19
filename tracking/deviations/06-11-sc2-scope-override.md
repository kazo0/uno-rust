kind: test
files: tools/xtask/src/corpus_unknowns.rs, crates/uno-theme-fluent/tests/corpus.rs
upstream: uno@2644c82a6f src/Uno.UI.FluentTheme/Resources
reason: Owner override of ROADMAP Phase 6 SC2, accepted by Steve Bilogan on 2026-12-18 (G-06-01). The parsed corpus is the 114 Uno.UI.FluentTheme files, the generated merged themeresources.xaml and Material AppBarButton.xaml; the 127-file Uno.Themes and 49-file Toolkit corpora are not vendored. The unknowns report is fully attributed (deferred-v2 / phase-7 / phase-8 / phase-9 / phase-10) and ratcheting instead of deferred-v2 only, enforced by `cargo xtask corpus-unknowns --check`, which now also fails on an entry whose class is not one of those five. This supersedes the `unscheduled` class described in 06-09-unknowns-baseline-scope.md.
evidence: `tools/xtask/src/corpus_unknowns.rs` `check_fails_on_an_unattributed_baseline_entry` (fails before the change: `unattributed` did not exist) proves the gate rejects an `unscheduled` entry and an entry with no class. `cargo xtask corpus-unknowns --check` passes with 142 names. Final class counts in tracking/xaml-unknowns-baseline.txt: deferred-v2 98, phase-7 17, phase-8 27, phase-9 0, phase-10 0 (was deferred-v2 74, phase-7 6, phase-8 38, unscheduled 24).

## Unowned names classed deferred-v2

No ROADMAP phase or REQUIREMENTS tier owns these. 08-01 sends Pivot rows to v2 (D-11); 07-06 ports
Uno's managed ScrollViewer and records ScrollPresenter as not ported (D-19, `07-06-no-scroll-presenter.md`).

Pivot:
- Type PivotPanel
- Type PivotHeaderPanel
- Property PivotHeaderPanel.RenderTransform

WinUI ScrollView (`controls:ScrollView`):
- Type controls:ScrollView
- Property Background, BorderBrush, BorderThickness, HorizontalAnchorRatio, TabNavigation, XYFocusKeyboardNavigation

WinUI ScrollPresenter (`primitives:ScrollPresenter`):
- Type primitives:ScrollPresenter
- Property ContentOrientation, HorizontalScrollChainMode, HorizontalScrollMode, HorizontalScrollRailMode,
  IgnoredInputKinds, MaxZoomFactor, MinZoomFactor, VerticalAnchorRatio, VerticalScrollChainMode,
  VerticalScrollMode, VerticalScrollRailMode, ZoomChainMode, ZoomMode

## Re-attributions

From `phase-8 CTRL-03 NavigationView items host` to `phase-7 LAYT-04 ItemsRepeater (07-10/07-30/07-31)`:
- Type controls:ItemsRepeater, controls:StackLayout, controls:ItemsRepeaterScrollHost
- Property controls:ItemsRepeater.Layout, controls:ItemsRepeater.ItemTemplate, ItemsSource, ItemTemplate,
  HorizontalCacheLength, ItemTransitionProvider, Layout, Spacing

All other phase-8 entries were checked against the plans that deliver them and stay phase-8:
ProgressBar (08-03), NumberBox (08-05), InfoBarPanel (08-14), NavigationViewItemPresenter and
NavigationViewItemSeparator (08-15), TabViewListView (08-17).

## Attributed to a phase but owned by no plan

Classed phase-7 because CTRL-01 (Phase 7) is the first tier whose Fluent templates use them; no 07 or
08 plan names them. For the Phase 7 planner to pick up:
- Type primitives:CornerRadiusFilterConverter; Property Filter, Scale
- Type primitives:CornerRadiusToThicknessConverter; Property ConversionKind, Multiplier

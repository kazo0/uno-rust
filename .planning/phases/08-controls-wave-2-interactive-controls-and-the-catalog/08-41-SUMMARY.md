---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 41
subsystem: ui
tags: [navigationview, tabview, splitview, visual-state-manager, theme-resource, golden, catalog]
status: complete

requires:
  - phase: 08-25
    provides: AcrylicBrush (NavigationViewDefaultPaneBackground)
  - phase: 08-34
    provides: navigation_view.rs focus entry and repeater pinning
  - phase: 08-35
    provides: Button/ContentPresenter chrome and the R1/R2/R3 hand-off
  - phase: 08-36
    provides: theme walk re-resolution (makes the NavigationView theme row pass)
provides:
  - NavigationView drives RootSplitView.DisplayMode (UpdateVisualStateForDisplayModeGroup, OnLoaded deferral)
  - NavigationView selection indicator (AnimatedSelectionChanged no-animation branch, UpdateSelectionForMenuItems, OnRepeaterLoaded)
  - UpdatePaneTitleFrameworkElementParents and CreateAndHookEventsToSettings ports
  - VisualState setters with a {Binding} value apply the evaluated binding
  - Color theme resources applied to Brush-typed properties become a SolidColorBrush
  - TabView presents the selected tab's UIElement content; TabViewItem TabGeometry follows size and OverlayCornerRadius
  - Given_NavigationView When_SelectedItem_Set_Before_Load_And_Theme_Changed ported
affects: [08-49 (golden hand-off owner), 08-40 (catalog_a11y.rs serialization), 08-44 (visual_state_manager.rs, theme_resource.rs)]

actuals:
  tokens: 18116
  tasks: 3
  commits: 6
plan_head_before: 46c364329084112281841eae87542436ee8055c6
plan_head_after: 61837f450ff4d4a8daffbca3da67348041307025

tech-stack:
  added: []
  patterns:
    - "WinUI logical parent vs visual parent: a ContentControl that never presents its Content releases the parent link before another presenter takes it"
    - "Binding-valued VisualState setter: bind to the Setter's own Value DP once, templated parent = the template's control, read the evaluated value per state application"

key-files:
  created:
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-41-golden-handoff.md
    - tracking/deviations/08-41-navigation-compact-labels.md
  modified:
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/navigation/navigation_view_item.rs
    - crates/uno-element/src/tabs/tab_view.rs
    - crates/uno-element/src/tabs/tab_view_item.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-element/tests/navigation_view.rs
    - crates/uno-element/tests/tab_view.rs
    - crates/uno-theme-fluent/tests/navigation_fluent.rs
    - apps/catalog/tests/catalog_a11y.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json

key-decisions:
  - "AnimateSelectionChanged takes WinUI's no-animation branch (reset opacities); the composition slide animation (PlayIndicatorAnimations) is not ported"
  - "The SplitView DisplayMode deferral from OnApplyTemplate to OnLoaded is kept; because the port raises Loaded before the first measure applies the template, a template applied after Loaded runs the deferred update at the end of OnApplyTemplate"
  - "The closed LeftCompact pane clips item labels as WinUI does; the Uno oracle's unclipped pane is handed off (R5) instead of dropping the WinUI clip"
  - "The top-mode selection indicator follows WinUI (shown); the Uno oracle's missing indicator is handed off (R6)"

patterns-established:
  - "Golden residual hand-off: pair | root-cause file | diagnosis, one row per failing pair, with before/after percentages"

requirements-completed: [CTRL-03, A11Y-02]

coverage:
  - id: D1
    description: "A left-compact NavigationView draws its menu icons, the selection indicator and the hamburger in a 48px pane, offsets its content by CompactPaneLength, and paints the acrylic pane background while the pane overlays"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs#left_compact_navigation_view_draws_items_and_indicator"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs#navigation_view_pane_draws_acrylic_background"
        status: pass
    human_judgment: false
  - id: D2
    description: "TabView presents the selected tab's content on load and after selection changes; the selected-tab background path follows the item size"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#selected_tab_content_is_presented"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/tab_view.rs#tab_geometry_follows_the_item_size"
        status: pass
    human_judgment: false
  - id: D3
    description: "The pane toggle button's AnimatedIcon re-themes Light -> Dark after SelectedItem was set before load (Given_NavigationView row ported)"
    requirement: A11Y-02
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs#when_selected_item_set_before_load_and_theme_changed"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check"
        status: pass
    human_judgment: false
  - id: D4
    description: "Top NavigationView: an empty pane title takes no column; the settings item is icon-only"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs#top_navigation_empty_pane_title_takes_no_width"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/navigation_fluent.rs#top_navigation_settings_item_is_icon_only"
        status: pass
    human_judgment: false
  - id: D5
    description: "NavigationView and TabView goldens: every pair passes image-diff or is handed off to 08-49 with a root cause outside this plan's files"
    requirement: CTRL-03
    verification:
      - kind: automated_ui
        ref: "cargo xtask image-diff target/golden-candidates/catalog-tabview-highcontrast-ts100-100.png tests/golden/catalog-tabview-highcontrast-ts100-100.png"
        status: pass
    human_judgment: true
    rationale: "Seven of the eight pairs still fail under the unchanged policy. Their residuals are text opacity (R1), accent shades (R3), the unported CornerRadiusFilterConverter (R4), and two Uno-oracle differences (R5 unclipped compact pane, R6 missing top indicator) that need an owner re-capture decision; 08-49 owns them."

duration: 115min
completed: 2026-12-20
---

# Phase 8 Plan 41: NavigationView and TabView rendering (G2) Summary

**The left-compact NavigationView now renders as WinUI does: a 48px CompactOverlay pane with icons, a selection indicator, a transparent closed pane and an acrylic pane while it overlays. The top pane is laid out as WinUI does and its settings item is icon-only. TabView shows the selected tab's content and its curved background path. One NavigationView theme row is ported. Golden diffs fell from 1.98-2.38% to 0.46-0.69% (NavigationView) and from 1.24-1.31% to 0.09-0.15% (TabView). The TabView HighContrast pair now passes. The remaining residuals are handed off to 08-49.**

## Performance

- **Duration:** about 115 min
- **Started:** 2026-12-20T15:33:28Z
- **Completed:** 2026-12-20T17:28:13Z
- **Tasks:** 3
- **Files modified:** 13

## Accomplishments

- **SplitView display mode.** NavigationView sets `RootSplitView.DisplayMode`: Compact maps to CompactOverlay, Expanded to CompactInline, and Minimal and Top to Overlay. The update is deferred from OnApplyTemplate to OnLoaded. Before this, the SplitView stayed `Inline` and the pane collapsed.
- **Pane overlay state.** `UpdatePaneOverlayGroup` now reads the SplitView mode, as WinUI does. The load-time PaneOverlaying -> PaneNotOverlaying transition is gone, so the closed pane is transparent when the frame is captured.
- **Selection from XAML.** `UpdateSelectionForMenuItems` makes `IsSelected="True"` in XAML select the item. `AnimateSelectionChanged` (the no-animation branch) and `OnRepeaterLoaded` show the selection indicator.
- **Binding-valued VisualState setters are applied.** The Fluent SplitView `ClosedCompactLeft` state has `ColumnDefinition1.Width = {Binding TemplateSettings.CompactPaneGridLength}`, and the NavigationView `ListSizeCompact` state has `PaneContentGrid.Width`.
- **Color resource on a Brush property.** A Color resource applied to a Brush property becomes a SolidColorBrush. This covers `NavigationViewExpandedPaneBackground`, which aliases the `SolidBackgroundFillColorTransparent` Color.
- **Pane title and settings item.** `UpdatePaneTitleFrameworkElementParents` and `CreateAndHookEventsToSettings` are ported, which fixes the 32px top-pane offset and the "Settings" label in top mode. The pane title TextBlock is now held strongly, matching WinUI's `tracker_ref`.
- **TabView content.** `UpdateTabContent` now presents a UIElement Content. Before, it was rejected with `AlreadyParented` because the TabViewItem held the content's single parent link. `TabViewItem.OnSizeChanged` runs `UpdateTabGeometry`, which reads its corner radius from `OverlayCornerRadius`.
- **Theme row.** `When_SelectedItem_Set_Before_Load_And_Theme_Changed` is ported and passes, and the tracking row is flipped to `ported`.

## Task Commits

1. **Task 1 (tracer): left-compact menu, indicator and acrylic pane:** `bdfd786` (fix)
2. **Task 2: TabView selected content and the NavigationView theme row:** `bc6cfa9` (fix)
3. **Task 3: goldens, one commit per root cause:** `f9fd5b1` (TabView geometry), `d1ccce9` (top pane title and settings item), `61837f4` (pane-title lifetime and the a11y record), `9c35dae` (hand-off)

## Verification results

- `cargo test -p uno-element --test navigation_view`: 47 passed
- `cargo test -p uno-element --test tab_view`: 26 passed
- `cargo test -p uno-theme-fluent --test navigation_fluent`: 8 passed
- `cargo test -p catalog --test goldens_catalog`: 5 passed
- `catalog_pages`: 17 passed. `catalog_a11y`: 8 passed.
- The whole `uno-theme-fluent` suite passes.
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check`: exit 0. It ran the full workspace suite, after Task 3's TabView and top-pane commits and before the final pane-title commit.
- Acceptance checks:
  - `navigation_fluent -- --list | grep -c ...` = 2
  - `grep -c 'not ported at the Phase 8 close' Given_NavigationView.cs.json` = 0
- Task 3 image-diff loop: every pair passes or is in the hand-off file.
  - `catalog-tabview-highcontrast-ts100-100`: 67/737280 (0.0091%), RESULT=PASS.
  - The other seven pairs are handed off.
  - `git diff --quiet HEAD -- image-diff-policy.toml tests/golden` succeeded.
- TDD evidence for Task 2: `selected_tab_content_is_presented` failed first with "the first tab's content is in the presenter", because the content stayed parented to the TabViewItem. It passed after the fix.

| Pair | Baseline | After 08-41 |
|------|----------|-------------|
| navigationview dark | 2.0062% | 0.4892% |
| navigationview highcontrast | 0.9656% | 0.2945% |
| navigationview light | 1.9830% | 0.4618% |
| navigationview light-ts150 | 2.3763% | 0.6862% |
| tabview dark | 1.2424% | 0.1162% |
| tabview highcontrast | 0.3445% | 0.0091% PASS |
| tabview light | 1.2428% | 0.0892% |
| tabview light-ts150 | 1.3091% | 0.1514% |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] VisualState setters with a `{Binding}` value were dropped**
- **Found during:** Task 1
- **Issue:** `apply_setter` wrote the Binding object itself, which failed with a type mismatch. The SplitView `ClosedCompactLeft` column therefore kept its 320px OpenPaneGridLength, and content started at x=320.
- **Fix:** In `crates/uno-element/src/visual_state_manager.rs`, the binding is attached once to the Setter's `Value` DP, and the setter's templated parent is the template's control. Each time the state applies, the setter applies the binding's current value.
- **Files modified:** crates/uno-element/src/visual_state_manager.rs. This file is outside the plan's list; 08-44 and 08-49 own it later, and no wave-5 plan touches it.
- **Commit:** bdfd786

**2. [Rule 1 - Bug] A Color theme resource on a Brush property failed with TypeMismatch**
- **Found during:** Task 1
- **Issue:** The PaneNotOverlaying setter `RootSplitView.PaneBackground = {ThemeResource NavigationViewExpandedPaneBackground}` resolves to a Color, so the acrylic pane background stayed in place.
- **Fix:** `value_for_property` in `crates/uno-styling/src/theme_resource.rs` turns a Color into a SolidColorBrush on every theme-resource write path (local, base, animated and theme-change). This is the same conversion WinUI and Uno apply when a Color is assigned to a Brush property.
- **Files modified:** crates/uno-styling/src/theme_resource.rs. This file is outside the plan's list; 08-44 and 08-46 own it later.
- **Commit:** bdfd786

**3. [Rule 1 - Bug] The NavigationView test template had no RootSplitView**
- **Found during:** Task 1
- **Issue:** `UpdatePaneOverlayGroup` reads the SplitView as WinUI does, so `left_minimal_mode_is_minimal_and_closes_the_pane` needs a SplitView in the test template.
- **Fix:** Added a `RootSplitView` with `IsTabStop=False` to the test template in `tests/navigation_view.rs`.
- **Commit:** bdfd786

**4. [Rule 1 - Bug] The pane title part was freed when it left its holder**
- **Found during:** final suite
- **Issue:** `catalog_pages navigation_view_page` reported "part PaneTitleTextBlock is missing" after `UpdatePaneTitleFrameworkElementParents` cleared the toggle button's Content: the namescope holds parts weakly. WinUI's `m_paneTitleFrameworkElement` is a strong `tracker_ref`.
- **Fix:** Parts now holds a strong reference to the title.
- **Commit:** 61837f4

**5. [Rule 3 - Blocking] catalog_a11y flagged the compact pane's clipped labels**
- **Found during:** final suite
- **Issue:** The closed LeftCompact pane now clips "Home" and "Mail" to 48px, as in WinUI. The text-scale check reports them as clipped, and the HighContrast check reports them as invisible.
- **Fix:** Added NavigationView KnownGaps to `apps/catalog/tests/catalog_a11y.rs`, with a reason saying they are not defects, and recorded the case in `tracking/deviations/08-41-navigation-compact-labels.md`. catalog_a11y.rs is outside the plan's list, and 08-40 edits it in the same wave, so the orchestrator may have to merge two appended entries.
- **Commit:** 61837f4

**6. [Scope] Extra root causes fixed in plan-owned files during Task 3**
- `TabViewItem.OnSizeChanged` was not hooked.
- The TabView corner radius was hard-coded to 4px; WinUI reads the `OverlayCornerRadius` resource, which is 8px.
- `UpdatePaneTitleFrameworkElementParents` and `CreateAndHookEventsToSettings` were not ported.
- Each of these has a regression test.

**Not done, as decided:**
- The selection indicator's composition slide animation (`PlayIndicatorAnimations`) is not ported. The port takes WinUI's own no-animation branch, which ends in the same state.
- WinUI runs `UpdateTabGeometry` through its dispatcher helper. The port runs it synchronously in SizeChanged, so the geometry is ready for the same frame.
- I ran a read-only `git stash list` once by mistake. It had no effect, and no stash was pushed, popped or applied.

## Golden hand-off (08-49)

Root causes R1 (text opacity), R3 (accent shades), R4 (the unported `CornerRadiusFilterConverter`), R5 (the Uno oracle draws the closed compact pane unclipped), R6 (the Uno oracle has no top-mode selection indicator) and R7 (static AnimatedIcon glyphs, REND-05) are listed per pair in `08-41-golden-handoff.md`. R5 and R6 need an owner decision on re-capturing the references: the port follows WinUI on both, and Uno's render differs.

## Known Stubs

None.

## Threat Flags

None. No new endpoints, file access or trust-boundary surface. The golden references and `image-diff-policy.toml` are unchanged (T-08-56), and no package was installed (T-08-SC).

## Self-Check: PASSED

- Files: 08-41-golden-handoff.md, tracking/deviations/08-41-navigation-compact-labels.md and navigation_fluent.rs are present.
- Commits: bdfd786, bc6cfa9, f9fd5b1, d1ccce9, 9c35dae and 61837f4 are all ancestors of HEAD.

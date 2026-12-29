kind: behaviour
files: apps/catalog/tests/catalog_a11y.rs, apps/catalog/tests/catalog_focus.rs, crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:2626-2684,2854
upstream: winui@14364e6c src/controls/dev/CommonStyles/SplitView_themeresources.xaml (ClosedCompactLeft)
reason: The closed LeftCompact pane intentionally clips its item labels. The catalog keeps both visibility and clipping checks for this case.
evidence: apps/catalog/tests/catalog_a11y.rs (INVISIBLE_GAPS, CLIPPED_GAPS, shift_tab_walks_the_focus_order_backwards), apps/catalog/tests/catalog_focus.rs, crates/uno-element/tests/automation_tier2.rs

# 08-21 A11Y-02 catalog scope after gap closure

## Remaining exception

Only the NavigationView page's **Home** and **Mail** labels match the two existing
`KnownGap` predicates. The visibility check permits them in HighContrast and the clipping
check permits them at the tested text scales. A new failure or a predicate that stops
matching fails the suite.

WinUI's closed LeftCompact pane uses SplitView's `ClosedCompactLeft` state.
`PaneClipRectangle` restricts the pane to 48 DIPs. Icons remain visible and the labels
remain in the automation tree. [08-41](08-41-navigation-compact-labels.md) documents
the state and the bound width. The reviewed NavigationView captures in 08-60 apply
that width on state entry. The image comparisons exclude no part of the pane.

## What the checks cover

- Tab cycles through the named interactive controls on all 11 pages. Keyboard focus
  produces two focus rectangles and changes pixels around the focused control.
- On Buttons, Toggles, TextInput, RangeProgress and Settings, the test compares
  the complete Tab and Shift+Tab cycles by object identity. WinUI redirects entry
  to the selected item only in its own repeater (`NavigationView.cpp:2854-2955`).
  With Settings selected, both directions reach that footer item. The separate
  main menu has no selection, so Tab enters on Buttons and Shift+Tab on TabView.
  All other stops must match in reverse order. The shell focus suite also checks
  focus across frame navigation.
- Enter and Space activate buttons, Space operates the toggle controls, and Right,
  Home and End operate Slider. The peer tests check the supported automation patterns.
- The theme pass counts colours inside visible, nonempty, fully in-window TextBlocks
  under Light, Dark and HighContrast. The 100%, 150% and 200% text passes check
  layout clipping. Colour counts alone cannot establish a contrast ratio on a
  transparent background. The image gate compares the rendered catalog to Uno.

The pass uses headless Skia and the automation peer tree. OS bridges remain v2
A11Y-03 under [08-18](08-18-a11y-scope.md).

## Closed findings

| Finding | Evidence |
| --- | --- |
| RepeatButton keyboard activation | 08-21 chained the key handlers to ButtonBase. |
| Missing icons and command text | 08-31 supplied the symbol font and 08-40 restored AppBarButton and InfoBar content. 08-60 corrected fallback icon sizing. |
| Invisible live HighContrast text | 08-36 refreshed the theme and default foreground. 08-43 drew the text backplates and 08-60 restored hyperlink underlines. |
| Clipped GridView items | 08-45 wrapped the rows and sized them to the labels. |
| Clipped AutoSuggestBox Search placeholder at 200% | 08-52 corrected the grid column width. The placeholder fits and the old exception was removed there. |
| Shift+Tab entered the last menu item | 08-34 ported `OnRepeaterGettingFocus`. 08-49 compares the full cycle by object identity. |

The [08-49 summary](../../.planning/milestones/v1.0-phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-49-SUMMARY.md)
lists the 29 remaining Phase 8 close notes and their scope.

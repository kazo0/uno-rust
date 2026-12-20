kind: behaviour
files: apps/catalog/tests/catalog_a11y.rs, crates/uno-element/src/navigation/navigation_view.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationView.cpp:2854
reason: The Phase 8 catalog accessibility pass (A11Y-02) is headless and peer-tree based, as 08-18-a11y-scope.md decided (the OS UIA bridge is v2 A11Y-03). Running it found high-contrast, text-scale and keyboard gaps that Phase 8 does not close; they are recorded here and pinned as a ratchet in catalog_a11y.rs (a new failure fails the suite, a fixed gap fails it until its entry is removed).
evidence: apps/catalog/tests/catalog_a11y.rs (INVISIBLE_GAPS, CLIPPED_GAPS, shift_tab_walks_the_focus_order_backwards); the 08-20 golden diffs in .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md.

# 08-21 A11Y-02 catalog pass: scope and recorded gaps

## Scope (unchanged from 08-18)

A11Y-02 in Phase 8 is checked through the automation peer tree, keyboard-only operation of the
catalog, focus visuals, the HighContrast theme and the 100/150/200% text scales, all headless
(`apps/catalog/tests/catalog_a11y.rs`, `crates/uno-element/tests/automation_tier2.rs`). The
platform bridges (Win32 UIA, ARIA, AT-SPI, NSAccessibility) stay v2 **A11Y-03**; see
`08-18-a11y-scope.md`.

## What the pass proves

- Tab alone reaches every interactive `x:Name`d control on all 11 pages, and the focus order
  cycles within a bounded number of presses (no focus trap).
- Shift+Tab walks each page's stops in exactly the reverse order of Tab.
- Enter and Space click Button, RepeatButton and HyperlinkButton; Space toggles ToggleButton,
  CheckBox and ToggleSwitch and checks RadioButton; arrows/Home/End drive Slider.
- Keyboard focus shows the system focus visual (outer and inner rectangles) on every page.
- Every Tier 2, NavigationView and TabView peer reports its Invoke / Toggle / Selection /
  SelectionItem / Value / RangeValue / ExpandCollapse pattern.

## Bug fixed by the pass

- RepeatButton never clicked from the keyboard: its KeyDown/KeyUp class handlers replaced
  ButtonBase's instead of chaining to them (WinUI `RepeatButton::OnKeyDown` calls
  `RepeatButtonGenerated::OnKeyDown`, RepeatButton_Partial.cpp:200-250). Fixed in
  `crates/uno-element/src/scrolling/repeat_button.rs`.

## Recorded gaps (not closed in Phase 8)

| Gap | Where | Owner |
|-----|-------|-------|
| Live HighContrast switch: TextBlock text keeps the Light default text brush and draws black on the black HighContrast window colour, on every page | all pages, HighContrast | theme re-resolution of the default text brush (`CCoreServices::GetDefaultTextBrush` refreeze, framework.cpp:3433); same root as the `Given_ThemeResource.When_Theme_Changed_ContentControl` row |
| Icon glyphs (Segoe Fluent Icons code points) draw nothing and measure wider than their slot headlessly | TextInput, Dropdowns, CommandsLayout, NavigationView, TabView | the headless committed font set has no symbol font; the Win32 host uses the system font |
| InfoBar title/message and CommandBar AppBarButton labels are not drawn | CommandsLayout, Light/Dark | 08-19 deferred-items (Fluent rendering gaps) |
| GridView items "Three"/"Four" are clipped | Lists, 100% and 150% | 08-19 deferred-items (GridView items render clipped) |
| The AutoSuggestBox "Search" placeholder is clipped at 200% | Dropdowns, 200% | the page fixes the box at `Width="200"` |
| Shift+Tab into the shell NavigationView menu lands on the last item, not the selected one | catalog shell | `NavigationView::OnRepeaterGettingFocus` (NavigationView.cpp:2854) is not ported |

The pixel check for invisible text counts distinct colours inside each TextBlock's bounds. On a
transparent page background (Light/Dark: the page background is not painted, see 08-20's
HighContrast page background note) black text on a transparent pixel counts as visible, so the
check cannot see dark-on-dark contrast there; the golden diffs (`cargo xtask image-diff --all`)
remain the pixel authority.

## Tracker reconciliation

At the Phase 8 close every `awaiting:08-NN` row was ported (`Given_ComboBox` When_IsEditable_*,
three rows) or re-dispositioned `awaiting:v2:<original blocker>` (102 rows). Each keeps the
blocker recorded when the row was triaged (CoerceIsEnabled, the theme re-resolution walk, the
TryFocusAsync/TryMoveFocusAsync harness, keyboard-accelerator tooltips and Button.Flyout
accelerators, ViewManager focus pinning, effective viewport under transforms/clips, XAML-loaded
pages in crates that cannot depend on uno-xaml, ProtectedCursor, multi-contact manipulation).

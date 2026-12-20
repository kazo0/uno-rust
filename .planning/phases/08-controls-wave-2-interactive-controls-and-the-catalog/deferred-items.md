# Phase 8 deferred items (out of scope for the plan that found them)

## Isolated renderer corrections authorized on 2026-12-20

The owner approved three independent fixes to isolated copies of the pinned Uno renderer. Each patch requires its own review before regeneration. Limit replacements to five Lists, five Light or Dark RangeProgress and four NavigationView pairs. Record the original pin, exact patch, renderer assembly, commands and before and after hashes. Keep all other references, masks, thresholds and the sidecar guard unchanged. Verify the full matrix before closing the handoffs.

### NavigationView

The [setter probe](../../quick/261220-pfs-isolate-the-navigationview-width-setter-/261220-pfs-SUMMARY.md) found that the compact pane's width binding resolves to 48 DIPs but Uno applies Auto. Applying the bound value to PaneContentGrid alone eliminated every left-pane difference in the four comparisons at `a9456daa`. The owner authorized an isolated setter fix for those four references only. Independent review approved [261220-pn6](../../quick/261220-pn6-fix-bound-setter-application-in-isolated/261220-pn6-SUMMARY.md) at `28a0ff7a` for these four settled captures only. Reviewed patch SHA-256 `515ABFEC38E1920F99C12CD5554F1D7B460E5101780F159FF408BE54E64323CE`. Both fresh Release builds and all 16 captures passed. Clearing restored the original widths. State entry correctly applied 48, 61 and 77 DIPs. A parent change while continuously compact still requires state re-entry. These four captures use a fixed parent width. Task `261220-q5k` applies the setter patch alone.

### RangeProgress

The [brush ownership probe](../../quick/261220-p04-trace-shared-rangeprogress-brushes-in-pi/261220-p04-SUMMARY.md) reproduced all seven reference PNG hashes. In Light and Dark the pinned Uno renderer animates a shared brush when it resolves the inherited `Shape.Fill` property on a Rectangle. The Paused bar overwrites the Error color and unrelated slider fills. The pinned WinUI code clones the target brush. A disposable isolation experiment changed five images and left both High Contrast images and all sidecars intact. Independent review approved [261220-pn1](../../quick/261220-pn1-fix-animated-brush-ownership-in-isolated/261220-pn1-SUMMARY.md) at `c241b770` for these five captures only. Reviewed patch SHA-256 `AED37B94EB673601DFE9E5C673AFD83D2F130D030858C16C1403577F42D69AD5`. Both fresh Release builds and 28 captures reproduced the probe results. Both High Contrast sheets stay frozen. The review also found a change to nested `Border.Child.Fill.Color` ownership outside the sample. Broader use requires separate review. Task `261220-q2d` uses this patch alone.

### Grouped Lists

Independent review approved [261220-p2b](../../quick/261220-p2b-repair-grouped-headers-in-an-isolated-pi/261220-p2b-SUMMARY.md) at `80b7effd` for the five [08-47](08-47-golden-handoff.md) captures only. Reviewed patch SHA-256 `5D34FF0DD30C34FC31B3F3D48F35050B42314B8CA1491F3F21B916B847280B21`. A fresh build passed the six controls and two runs of all five captures. Changes were confined to the grouped viewport. Each capture contained three headers and six indexed items. The reviewer also verified clipping and remeasurement after scrolling. [261220-pn2](../../quick/261220-pn2-regenerate-reviewed-lists-references-wit/261220-pn2-SUMMARY.md) regenerated the five pairs in `41fec493`. The two scaled sidecars record one more settled scrollbar storyboard. Both passes matched byte for byte. All five comparisons passed against the pre-regeneration Rust output at `e693cc85` with 52 or 59 differing pixels per 737,280. The full matrix remains the closing check.

## Found by 08-03 (range family)

- **`cargo xtask port-status --capture` aborts on a pre-existing citation.**
  `crates/uno-binding/src/property_path_listener.rs` cites
  `winui@14364e6c src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp` (and `.h`), which do not exist
  at 14364e6c, so the capture's path pre-check fails before any inventory is written. 08-03 wrote
  its six inventories with a byte-identical replica of `run_capture` (verified by re-running it on
  `Given_ToolTip.cs.json` with no diff). Owner: whoever fixes the uno-binding header (Phase 4/6).
- **XAML loader: `{StaticResource}` inside a template cannot see the template root's
  `Grid.Resources`.** The Fluent Slider template defines `SliderThumbStyle` in its root Grid's
  resources and its thumbs use `Style="{StaticResource SliderThumbStyle}"`; the loader reports
  "cannot find a resource with the key 'SliderThumbStyle'", so the Fluent Slider thumbs fall back
  to the generic Thumb style (still 18x18 from the template). Owner: uno-xaml (Phase 6 loader).
- **Storyboards do not realize `x:DeferLoadStrategy="Lazy"` targets.** WinUI realizes a deferred
  element a VisualState animation targets; here the timeline resolves the `ElementStub`, so the
  Fluent Slider `Disabled` storyboard (whose first animation targets the lazy
  `HeaderContentPresenter`) changes nothing. Owner: uno-anim / VSM (Phase 4).
- **The template-contract suite runs without a system settings provider**, so accent-derived
  brushes (`AccentFillColor*Brush` -> `SystemAccentColor*`) stay unresolved and state checks that
  differ only in accent brushes cannot pass (Slider's CommonStates). Owner: the suite (07-02) /
  CTRL-04; `range_fluent.rs` installs `FixedSystemSettings::light()` for its Slider state test.

## Found by 08-08 (FlipView, grouping, MCBP carry-over)

- **ModernCollectionBasePanel grouped layout: group header containers are not generated by the
  panel.** The group cache (`GroupCache`, `ResetGroupCache*`) and the grouped
  `GenerateElements`/`ArrangeElements` paths of `ModernCollectionBasePanel_Partial.cpp`, plus the
  `ListViewBaseHeaderItem`/`ListViewHeaderItem`/`GridViewHeaderItem` container types, are not
  ported, so a grouped `ListView`/`GridView` lists every group's items (selection and keyboard run
  across groups) but realises no header containers in its `ItemsStackPanel`/`ItemsWrapGrid`. The
  sticky-header module (`modern_collection_base_panel_sticky_headers.rs`) and
  `ListViewBase::configure_group_header` work on any header handed to them; the panel-side
  realisation is the missing piece. `GroupStyleSelector` (`SelectGroupStyle`) is also not ported.
  Recorded in `tracking/deviations/08-08-mcbp-listview-only-files.md`. Owner: a follow-up
  grouping plan before the catalog's grouped ListView page (08-19/08-20).
- **Pointer drag-and-drop reorder** (`ListViewBase_Partial_Reorder.cpp` `OnDragGesture`/
  `OnDragOver`/`OnDrop`, drop indicators, edge auto-scroll) needs a drag-and-drop service (v2
  TREE-10); `CanReorderItems` reorders through the keyboard and `reorder_items_to` meanwhile.

## Found by 08-19 (catalog)

The catalog pages load and pass their template contracts, but the headless renders show these
pre-existing gaps (owners in brackets). The pages keep the plain WinUI XAML; none of these is
worked around in markup except the loader rows, which use equivalent property-element syntax.

- **XAML loader: no string -> `IconElement` conversion** (`Icon="Add"`, `QueryIcon="Find"`); WinUI
  builds a `SymbolIcon`. Pages use `<X.Icon><SymbolIcon Symbol="Add"/></X.Icon>`. [uno-xaml]
- **XAML loader: no string -> `Uri` conversion** (`HyperlinkButton NavigateUri="https://..."`
  fails with TypeMismatch). The page omits `NavigateUri`. [uno-xaml]
- **API model: no `ContentProperty` for `MenuFlyout` (Items), `MenuFlyoutSubItem` (Items) and
  `SplitView` (Content)**, so bare children are rejected ("does not take content"). Pages use
  `<MenuFlyout.Items>`, `<MenuFlyoutSubItem.Items>`, `<SplitView.Content>`. Needs an
  `overrides.json` batch + regeneration. [api-gen / API model]
- **Visual states lost on a theme walk**: after Light -> Dark -> Light, checked/indeterminate
  CheckBoxes render as unchecked (the current state's storyboard values are not re-applied
  after the theme references re-resolve). [VSM / uno-anim]
- **HighContrast value sticks after HighContrast -> Light/Dark** for `NavigationViewDefaultPaneBackground`:
  its Light/Dark value is an `AcrylicBrush` (dropped, deferred-v2 REND-04), so the lookup misses
  and the HighContrast brush stays. [REND-04 / resource lookup on miss]
- **Fluent rendering gaps seen on the pages**: the standard/accent Button and ToggleButton
  backgrounds are not drawn (Accent and checked ToggleButton text is invisible); CommandBar's
  AppBarButtons render nothing; InfoBar shows its background but no title/message; ListView
  selection is not visible; GridView items render clipped; TabView shows the tab strip but not
  the selected tab's content. [the owning control plans / 08-20 goldens will pin them]
- **ProgressRing** keeps no Fluent style (AnimatedVisualPlayer, v2), as known.

## Found by 08-20 (catalog goldens)

The catalog golden pipeline is in place: 65 Uno references (`tools/oracles/uno-capture --scene catalog`,
`tests/golden/catalog-*.png/.json`) and 65 Rust candidates (`apps/catalog/tests/goldens_catalog.rs`).
None of the 65 diffs passes the frozen policy (T=4, F=0.0001); the mismatches are the rendering gaps
already listed under 08-19 plus the new ones below. Thresholds were not changed.

- **Rust TextBlock default Fluent style is not applied.** A bare `<TextBlock>` renders at the metadata
  default `FontSize = 11` instead of the Fluent theme's 14 (`TextBlock_themeresources.xaml`
  `BodyTextBlockFontSize`). This shifts text size and line height on every catalog page. [uno-theme-fluent /
  text style lookup for non-Control elements]
- **Button / AppBarButton PointerOver is not driven by synthetic hover.** `Mouse::move_to` over
  `DefaultButton` (Buttons) or `FlyoutButton` (FlyoutsDialogs) changes 0 pixels in the Rust candidate,
  while the Uno reference enters `PointerOver`. [buttons / uno-element pointer state]
- **Uno oracle: ListViewBase containers are not realized under `XamlReader.Load`.** `ListBox.Items.Count`
  is 3, but `ItemsPresenter` has no children, so the oracle's Lists reference draws empty list boxes
  (ListBox, ListView, GridView, FlipView). `TabView` likewise renders only its first tab in the oracle.
  The Rust catalog renders the items. [tools/oracles/uno-capture (oracle limitation, flagged A2)]
- **High contrast page background**: the Uno HighContrast reference paints the ScrollViewer/page
  background opaque `SystemColorWindowColor` black, while the Light/Dark references stay transparent;
  the Rust catalog renders transparent. [background brush resolution]

## Found by 08-21 (catalog accessibility pass)

Recorded as a ratchet in `apps/catalog/tests/catalog_a11y.rs` and in
`tracking/deviations/08-21-a11y-scope.md`:

- **Live HighContrast switch leaves text invisible on every page**: TextBlock text keeps the Light
  default text brush and draws black on the black HighContrast window colour (the HighContrast
  page background does paint in the live switch). [theme re-resolution of the default text brush]
- **Icon glyphs** (Segoe Fluent Icons code points) draw nothing and over-measure headlessly: the
  committed font set has no symbol font. [headless fonts]
- **AutoSuggestBox "Search" placeholder clipped at 200%** in the page's fixed `Width="200"` box.
- **Shift+Tab into the shell NavigationView menu lands on the last item**:
  `NavigationView::OnRepeaterGettingFocus` (NavigationView.cpp:2854) is not ported.
- Fixed here: RepeatButton did not click from the keyboard (handlers did not chain to ButtonBase).
- `cargo xtask image-diff --all` still fails on the catalog goldens (08-20); thresholds unchanged.

## Found by 08-24 (synthetic hover, pointer rows)

- **BrushTransition animates the shared theme brush**: `simple_transitions::on_background_changed`
  begins a `ColorAnimation` on the new `SolidColorBrush` itself (Uno registers the transition on
  the element's `BorderVisual`), and it also fires on the first template-bound `Background`
  (Uno sets `Background` before `BackgroundTransition` is parsed, so no fade-in). Every Button
  sharing `ButtonBackground` fades from transparent after load; the normal catalog candidates are
  captured mid-fade (Accent label invisible). Now visible because ContentPresenter draws its
  chrome. [08-35 golden iteration; simple_transitions.rs] **Resolved in 08-35:** the transition
  is per element (Uno `Compositor.RegisterBackgroundTransition`), and headless wait-for-idle waits for it.
- **Headless `Finger` sends no left-button flag**: `uno-host-headless` `Mouse::flags` adds
  `UNO_INPUT_FLAG_LEFT_BUTTON` only for the mouse, so a headless touch contact reports
  `IsLeftButtonPressed = false` and a `Thumb` (ToggleSwitch, Slider) ignores it; WinUI and the
  Win32 host report a touch contact as the first button. [uno-host-headless input.rs]

## Found by 08-36 (theme walk, A11Y-02)

- Closed: checked/indeterminate CheckBoxes lost their state on a theme walk (08-19), the
  HighContrast `NavigationViewDefaultPaneBackground` stuck after HighContrast -> Light/Dark
  (08-19), and the live HighContrast invisible text (08-21). See
  `tracking/deviations/08-36-theme-walk.md`.
- **Correction to the 08-20 "High contrast page background" note**: the Uno HighContrast
  references do not paint the page/ScrollViewer background (their empty page area is
  transparent). Their opaque `SystemColorWindowColor` pixels are **TextBlock backplates**, one
  rectangle behind each text run (`CTextBlock::RenderBackplateIfRequired`,
  winui@14364e6c src/dxaml/xcp/core/text/TextBlock/TextBlock.cpp:3866). The Rust TextBlock draws
  no backplate, which is most of the remaining HighContrast golden difference. [08-38..08-49
  HighContrast page plans / TextBlock backplate port] **Resolved in 08-43 (`a87833b`,
  `feat(text): HighContrast TextBlock backplate`):** backplate and its high-contrast text
  foreground (`GetHighContrastTextColors()`) ported into the TextBlock record /
  `UnicodeText::draw_with_highlighters`; every HighContrast catalog golden moved closer, two now
  pass (table in 08-43-SUMMARY.md). Not ported with it: the HC opacity override
  (`IsHighContrastOpacityOverrideActive`) and HC selection colours.
- **08-54: Dropdowns pages after window activation (new hand-off cause, call it H8).** Once the
  golden driver activates the window like the oracle (`window.Activate()`), the port gives
  `ComboSelected` (the page's first focusable element) Programmatic focus. The ComboBox then goes
  to `Focused` (accent pill, highlight background) and draws the system focus rect. The Uno
  references show `ComboSelected` unfocused, while the TextInput references do show
  `TextEmpty` focused after the same activation. Dropdowns pairs went from 0.11-0.18% to
  1.23-1.50% (HighContrast 0.0209% -> 0.2897%). All of them already failed for H5/H6. Candidate
  root-cause files: `crates/uno-element/src/dropdowns/combo_box.rs` (when the FocusStates
  group goes to Focused on initial focus; Uno `ComboBox.partial.mux.cs:314-333` gates on
  `IsSelectionActive` and `IsPluginFocused`) and `crates/uno-element/src/focus_manager.rs` (the
  Uno first-focusable choice on this page). This needs an oracle probe that logs Uno's focused
  element and the ComboBox's FocusStates after `Activate()`. Owner: 08-49 follow-up.

- **08-52 (out of scope, pre-existing):** `cargo clippy -p uno-props -p uno-anim -p uno-xaml --all-targets -- -D warnings`
  also lints the path dependency `uno-styling`, which fails on two pre-existing `clippy::type_complexity`
  errors in `crates/uno-styling/src/framework_theming.rs` (`BUILT_IN_SYSTEM_BRUSHES` :488 and
  `SYSTEM_BRUSHES` :592). The three plan crates are clean with `--no-deps`. Owner: whichever plan
  next edits `framework_theming.rs` (08-44 / 08-49 / 08-58).

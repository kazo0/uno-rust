# Phase 8 deferred items (out of scope for the plan that found them)

## Isolated renderer corrections authorized on 2026-12-20

The owner approved three independent fixes to isolated copies of the pinned Uno renderer. Each patch requires its own review before regeneration. Limit replacements to five Lists, five Light or Dark RangeProgress and four NavigationView pairs. Record the original pin, exact patch, renderer assembly, commands and before and after hashes. Keep all other references, masks, thresholds and the sidecar guard unchanged. Verify the full matrix before closing the handoffs.

### NavigationView

The [setter probe](../../quick/261220-pfs-isolate-the-navigationview-width-setter-/261220-pfs-SUMMARY.md) found that the compact pane's width binding resolves to 48 DIPs but Uno applies Auto. Applying the bound value to PaneContentGrid alone eliminated every left-pane difference in the four comparisons at `a9456daa`. The owner authorized an isolated setter fix for those four references only. Independent review approved [261220-pn6](../../quick/261220-pn6-fix-bound-setter-application-in-isolated/261220-pn6-SUMMARY.md) at `28a0ff7a` for these four settled captures only. Reviewed patch SHA-256 `515ABFEC38E1920F99C12CD5554F1D7B460E5101780F159FF408BE54E64323CE`. Both fresh Release builds and all 16 captures passed. Clearing restored the original widths. State entry correctly applied 48, 61 and 77 DIPs. A parent change while continuously compact still requires state re-entry. These four captures use a fixed parent width. [261220-q5k](../../quick/261220-q5k-regenerate-reviewed-navigationview-refer/261220-q5k-SUMMARY.md) regenerated the four pairs in `007a59f2` with the setter patch alone. Both passes matched byte for byte. The four Rust comparisons each had zero pixels above tolerance.

### RangeProgress

The [brush ownership probe](../../quick/261220-p04-trace-shared-rangeprogress-brushes-in-pi/261220-p04-SUMMARY.md) reproduced all seven reference PNG hashes. In Light and Dark the pinned Uno renderer animates a shared brush when it resolves the inherited `Shape.Fill` property on a Rectangle. The Paused bar overwrites the Error color and unrelated slider fills. The pinned WinUI code clones the target brush. A disposable isolation experiment changed five images and left both High Contrast images and all sidecars intact. Independent review approved [261220-pn1](../../quick/261220-pn1-fix-animated-brush-ownership-in-isolated/261220-pn1-SUMMARY.md) at `c241b770` for these five captures only. Reviewed patch SHA-256 `AED37B94EB673601DFE9E5C673AFD83D2F130D030858C16C1403577F42D69AD5`. Both fresh Release builds and 28 captures reproduced the probe results. Both High Contrast sheets stay frozen. The review also found a change to nested `Border.Child.Fill.Color` ownership outside the sample. Broader use requires separate review. [261220-q2d](../../quick/261220-q2d-regenerate-reviewed-rangeprogress-light-/261220-q2d-SUMMARY.md) regenerated the five Light and Dark pairs in `f1a74910` using this patch alone. Two passes agreed byte for byte. All five comparisons passed with 24 or 26 differing pixels out of 735,232. Both High Contrast images and every exclusion stayed unchanged.

### Grouped Lists

Independent review approved [261220-p2b](../../quick/261220-p2b-repair-grouped-headers-in-an-isolated-pi/261220-p2b-SUMMARY.md) at `80b7effd` for the five [08-47](08-47-golden-handoff.md) captures only. Reviewed patch SHA-256 `5D34FF0DD30C34FC31B3F3D48F35050B42314B8CA1491F3F21B916B847280B21`. A fresh build passed the six controls and two runs of all five captures. Changes were confined to the grouped viewport. Each capture contained three headers and six indexed items. The reviewer also verified clipping and remeasurement after scrolling. [261220-pn2](../../quick/261220-pn2-regenerate-reviewed-lists-references-wit/261220-pn2-SUMMARY.md) regenerated the five pairs in `41fec493`. The two scaled sidecars record one more settled scrollbar storyboard. Both passes matched byte for byte. All five comparisons passed against the pre-regeneration Rust output at `e693cc85` with 52 or 59 differing pixels per 737,280. The full matrix remains the closing check.

### Reference inventory before regeneration

The original comparison at `e693cc85` passed 70 of 84 pairs. The table records the original SHA-256 digests for the 14 replacements, omitting the common `tests/golden/catalog-` prefix. PNG digests come from the Git LFS pointers and JSON digests cover the Git blobs. The three regeneration summaries above contain the replacement digests and renderer assembly hashes.

| Case | Original PNG SHA-256 | Original JSON SHA-256 |
| --- | --- | --- |
| lists-dark-ts100-100 | `50122fa309c9688ef010cb6f3ecae4ef83128f32d6e4ac05e2758a0ee10ee30d` | `3fab7cf89424eccf6ecdfd8b5d222c4b76f455d9c767a19abe883789bec22b12` |
| lists-dark-ts200-100 | `c631cf02c0762d78f6bb7a56b0c41fa68602e41b60053f95fd37c2ff7fa0c96b` | `c36bd452b60baed29602897605785bf245c056fba14d0466c474f9e09a15d9c6` |
| lists-highcontrast-ts100-100 | `3e8c75a27b6d2c1c53f942f411bd00d58a4795d8affed13a9ef93afdaa9bbbab` | `f7f7ceb3298b18cfa435abc20dba7f92b0cde43d9315a1f7272a76c446f4f629` |
| lists-light-ts100-100 | `161714b5e2eb907aee4a413c8875faa1bfcbc018f814b86ba4543b1a9e787bd2` | `1a569e13926a2e6775af9b3f1b1b8e280d77fa21b91a5ddcfa68a119add611de` |
| lists-light-ts150-100 | `a4410ad422d9da07e876d519a904afd089d42acf177dedd4fe7c9fb596a6f6f8` | `15a428768525339231fca9ce293b34467976c7e00f4c2f1fcfd743777abba003` |
| navigationview-dark-ts100-100 | `af1c741410f105a0b924a79360abb88b1948c3fa22b10f4530a807a129467dac` | `8eacde3077fe9adc8ac9da56975a8de2b6687fef465a3ac4e8b8c346e59a0be2` |
| navigationview-highcontrast-ts100-100 | `3d5623d280f909d57b32d8b5e3d86c45881222b8c2eecc1229ff864461f2f9ad` | `b0a498dd1ebcdf687ed6e9307161233e6ebfc2b48a023b859eb4307c3ff10adf` |
| navigationview-light-ts100-100 | `4bf4694c9cd8353487f23d8da182822075574977ec928c9f931d35daf1709388` | `725628731f52ced91bd5c37c4b7fcfd5c1120a786dddc2b3a0320f83d38f59dc` |
| navigationview-light-ts150-100 | `52392cc313466f4fa42053b7c69d76c8ff8d5c637e1ec3ea30616edd88c2b786` | `0c044f2fa9da83e8e7a768fcc34555978a5830bca8151e12e11cef2f9cc5b0f1` |
| rangeprogress-dark-ts100-100 | `b6eb7b495e939e9482c86c57de2ad1c758820a50395513f7127c9a5ac53dfcaf` | `f2cc06694356516f0c94786a7f3fdbb37eacf40aca42aa07c8ddebbccc220a81` |
| rangeprogress-dark-ts100-pointerover-100 | `bc57c9f04e9be69a65d61b39ca22131804c8bc979c557d2a0091a3ffdbfcf531` | `52353e9445f3f4bcaae12f45610b7d476eccdf09b2d43368d6ec8eac4610d682` |
| rangeprogress-light-ts100-100 | `fc0a772ed0ec7636d0cd02af42d2d5baa36a761bd06336fefda386bf941db0d2` | `9d842a6b6ae19686c875e399fba8ad242a5f60e47fc280b4a194182171d10371` |
| rangeprogress-light-ts100-pointerover-100 | `3f438973fbf48a8cf50b746f196108e5ea2f4e0e3bfcebfd3ef3fe6c2718933a` | `2a73480dc3e05335521f7c554853671beac334d832a6f5c3c639ffa882be3318` |
| rangeprogress-light-ts150-100 | `d41289dafee407fd3af97ef80b958f7f2a777abccbc92b8a23e02c89e09fc073` | `c523cbd278e067183a370b25dd80753d5d432486a2fee0ff8693ca3ad8164ba3` |

At `4db70df8`, all 84 comparisons passed. All 65 catalog LFS pointers matched the materialized bytes and sizes. The 51 other catalog pairs and 19 non-catalog pairs retained their original files. Both exclusion rectangles on each of the seven RangeProgress sheets, the sidecar guard and the comparison policy were unchanged. The separate catalog provenance test at `43b520cc` requires the reviewed renderer details for exactly these 14 cases and rejects them elsewhere.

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
  status: acknowledged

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
  status: acknowledged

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
  status: acknowledged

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
  status: acknowledged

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
  status: acknowledged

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
  status: acknowledged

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
  status: acknowledged

## Phase 8 gate at 08-49

On 2026-12-20 the full Windows gate passed at `85e26a03`. The workspace had
4,594 passing tests, zero failures and one ignored control-template doctest.
The tracker passed for phases 1 through 8 against that log. All 77 handoff rows
had closure commits. All 84 image comparisons passed, including 65 catalog
images, with the policy from `238bbb3` and the sidecar guard recorded by 08-59.
The build, Clippy with warnings denied, sidecar and ring checks, stub and purity
checks, API and C header checks, template contracts and corpus checks passed.

## Resolved by gap closure (08-22..08-60)

The entries above describe the checkout where each issue was found. This reconciliation
preserves those observations and the approved renderer changes and original hashes.

| Found in | Resolution and limits |
| --- | --- |
| 08-03 | Quick task 261220-nye (`1d034b2d`) corrected the pinned PropertyPath source paths. This gate uses the checked-in inventories. 08-22 resolved `SliderThumbStyle` through template resources and 08-23 realized lazy storyboard targets (G1). 08-38 verified Slider states and pixels with the settings-backed Fluent suite. The generic contract suite alone still provides no accent-state evidence. |
| 08-08 | 08-33 added group header containers and GroupStyleSelector, 08-51 the group cache and extent estimates, and 08-47 grouped realization, arrangement and the sample (G10). 08-60 closed the grouped comparisons with the reviewed inline header captures. Pointer drag-and-drop reorder remains v2 TREE-10. |
| 08-19 | 08-28 added IconElement and Uri conversions and the three content properties. 08-32 added the XAML page harness (G8). 08-25 supplied acrylic and 08-36 restored visual states and pane brushes on theme changes. 08-30/35 restored button layout and backgrounds, 08-42 toggle chrome, 08-40 AppBarButton and InfoBar, 08-41 TabView content and 08-45/60 list selection and GridView wrapping (G2). 08-38 applies the ProgressRing template. AnimatedVisualPlayer stays v2 REND-05. |
| 08-20 | 08-22 restored the 14 px text default, 08-23 deferred headers and 08-24 synthetic hover. 08-31 supplied the packaged symbol font and populated the Lists oracle. TabView already had content and needed its glyphs. 08-36 corrected the HighContrast background diagnosis and 08-43 drew the text backplates. 08-38..42, 08-45 and 08-47 covered the control families. 08-52..56 addressed conversions, text, focus, hit testing, corners and geometry. 08-57..59 aligned the oracle, palette and captures. 08-60 closed every handoff (G1–G3). |
| 08-21 | 08-36 fixed live HighContrast text, 08-31/40 the icons and labels and 08-52 the 200% Search placeholder. 08-34 ported selected-menu focus and 08-49 checks the full reverse cycle. RepeatButton was fixed in 08-21. See the [current scope](../../../tracking/deviations/08-21-a11y-scope.md) for the intentional compact labels. |
| 08-24 | 08-35 scoped background transitions to each element and waited for idle. 08-60 isolated animated solid brushes. The headless Finger helper still sets the left-button flag only for mouse input. These comparisons do not establish touch dragging. |
| 08-36 | 08-43 added backplates and foreground. Quick task 261220-s6a (`d406d1d2`) resolved TextBlock selection and gripper colours. The `live_high_contrast_selection_and_grippers_follow_system_colors` test checks pixels across two simulated system palettes and a return to ordinary colours on Windows software Skia. The separate HighContrast opacity override remains deferred. 08-54's Dropdowns focus observation (H8) was resolved by the activated Uno probe and 08-60 (`d9dde74e`, `f3f8e80c`). All seven Dropdowns comparisons pass. 08-46 (`141b863`) named the system brush tuple types flagged by Clippy in 08-52. |

For the other verifier findings, 08-36/43/44/46/50 covered theme changes (G4),
08-26/48 enabled-state coercion and disabled rendering (G5), 08-27/29 asynchronous
focus and frame navigation (G6), 08-34 repeater focus and menu entry (G7), and 08-37
Tier 2 accelerator behaviour (G9). [08-49](08-49-SUMMARY.md) lists the 29 accepted
or out-of-scope tracker rows individually.

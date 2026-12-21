# 08-60 progress — catalog rendering and handoffs

**Verified at `43b520cc`.** All 65 catalog pairs and all 19 other pairs pass. All 77 handoff rows cite reachable closure commits. See the [plan summary](08-60-SUMMARY.md) for the final counts, capture provenance and limits. The original counts below remain a record of the comparison before the three separately reviewed Uno fixes.

## Historical checkpoint at bda43698

Against the 08-59 references, the base `3859814e` passed 35 of 65 catalog pairs. Candidate code at `94274d8b` passed 51 of 65, plus all 19 other pairs. At that point `cargo xtask image-diff --all` exited 1. There were 59 stamped rows and 18 open rows for 14 images because four Lists cases appear in both 08-45 and 08-47.

The owner subsequently approved isolated renderer fixes and regeneration of only five Lists (`41fec493`), four NavigationView (`007a59f2`) and five RangeProgress (`f1a74910`) references and their sidecars. Those captures supersede the original references for the final gate. The original set remains available at `e693cc85:tests/golden`. The Rust fixes and original measurements below predate those replacements.

## Changes and regression evidence

The pinned sources are winui@14364e6c and uno@2644c82a6f.

| Local commit | Evidence |
|---|---|
| `c1e01f51` | Stamped 42 rows after measuring the base matrix and checking the closing commits from 08-52 through 08-59. |
| `0cfd1833` | Before the fix, capturing RangeProgress changed the next NavigationView and CommandsLayout accent samples from #005A9E to #C42B1C. Both are now independent of capture order. `uno-anim/src/animation.rs` isolates the first solid brush in an animated property path and tracks its owner for independent animation. See `xcpcore.cpp` lines 2299–2354 and `ProgressBar.xaml` lines 87–92. |
| `d9dde74e` | The focus test originally observed Programmatic before any input. `focus_manager.rs` now presents Pointer before input or after mouse, pen or touch, and Keyboard after physical keyboard or controller input. Events and policy retain the request. See `focusmgr.cpp` line 3204 and `FocusManager.mux.cs` lines 2947–2991. |
| `f3f8e80c` | The unwrapped alignment test originally kept the same caret X after narrowing the slot by 20. `text_block.rs` now recomputes alignment against the arranged width. This removes the 9 DIP Find offset and 11 DIP ellipsis offset. See `TextBlock.cpp` line 1819 and `TextBlock.cs` lines 1819–1855. All seven Dropdowns now have zero differing pixels. |
| `93f44752` | `range_fluent.rs` checks state restoration and propagation of later foreground changes through the template binding. |
| `a9456daa` | The NavigationView fallback glyph used size 20 instead of the toggle's 16. `framework_template.rs` resolves the fallback icon source's parent binding, including a subsequent change to 14. Both pinned `NavigationView_themeresources.xaml` files specify this binding. |
| `e491a089` | The high-contrast HyperlinkButton test read no underline. Setting it on the generated TextBlock alone left 172 differing pixels. `buttons/hyperlink_button.rs`, `text_block.rs` and `uno-props/src/text_formatting.rs` now propagate decorations into runs and refresh their cached style. Local run overrides and clearing are tested. Both high-contrast Buttons pairs now match. See `HyperLinkButton_Partial.cpp` lines 179–218, `HyperlinkButton.mux.cs` line 150 and `TextElement.cpp` lines 240–242. |
| `a34ba912` | Stamped 16 more verified rows including the two separate CommandsLayout light 100 handoffs. |
| `2e544545` | An opaque child leaked through a transparent panel's rounded corner. `panel.rs`, `border.rs` and `ui_element.rs` share rendered thickness and corner metrics for Grid, StackPanel and RelativePanel child clipping. See `Panel.cpp` lines 505–509 and `BorderVisual.skia.cs` lines 193–202 and 344–354. |
| `94274d8b` | Opaque GridView content hid the selected border. `composition_target.rs` and `selectors/list_view_item_presenter.rs` now append the selection layer above content and detach on deselection. See `ListViewBaseItemChrome.cpp` lines 4043 and 4083 and `ListViewBaseItemChrome.mux.cs` lines 2678–2733. |
| `723bbcb1` | Stamped the remaining Settings Dark T6 handoff after all four Settings captures matched pixel for pixel. |

The solid brush fix copies color, opacity and transform references. Other shareable objects and deep transform cloning are outside this change. The input model has no software input panel discriminator. The focus tests cover the available device kinds. Rendering used Windows headless Skia. The parent owns the workspace run.

### Diagnostic evidence

- **Settings.** Initial Dark differed on 78 thresholded pixels, 13 on each of six unchecked radio rings. An isolated comparison using both SkiaSharp 4.158.1 and the pinned 4.159.0 produced identical Rust pixels. The independent Uno replay traced a 20×20 ellipse with #19000000 fill and #8BFFFFFF stroke under antialiased 4 DIP rounded clips from RootGrid. With no clip, replay matched the original Rust raster. One or two rounded clips matched Uno on all 24 radios. Panel child clipping removed every raw difference on all four sheets.
- **Lists.** The original Uno managed layout omits group headers, shifting rows and their high-contrast backgrounds. See 08-47 and `VirtualizingPanelLayout.managed.cs`. Rust retains the headers. After correcting the border order, the counts outside the grouped area (x ≥ 408 and y ≥ 225) are 59, 59, 59, 52 and 52 in table order. These are diagnostic counts only. The comparison includes that entire area.
- **NavigationView.** The independent Uno probe found the pane clip intact. In ListSizeCompact, PaneContentGrid.Width's templated binding resolves 48 into Setter.InternalValueProperty. `Setter.cs` lines 49–59 and 160–175 then supply a null Value and Width becomes Auto. Uno arranges 88 DIPs at 100% and 103 at 150%. Rust applies 48. Applying the resolved value to PaneContentGrid alone in a diagnostic capture aligned the left pane on all four sheets. The original differences lie entirely within x=64–71. No change was made to the Rust binding or pane clip.
- **CommandsLayout.** The same Uno setter behavior loses ExpandDown's resolved 4,4,0,0 header CornerRadius. Uno draws square top corners where Rust keeps the bound radius. The 24–30 remaining pixels are confined to the expanded header's top corners. All four pairs pass against their original captures.
- **RangeProgress.** Independent pinned Uno captures confirmed shared brush mutation in Light and Dark, including paused color in sliders and unrelated progress bars. The Rust test asserts separate normal accent, error #C42B1C and paused #9D5D00 in Light. The two high-contrast pairs pass. Their existing ring exclusions are unchanged.

## Reproduction

Use PowerShell in a fresh worktree with hydrated LFS assets. At the historical checkpoint the first two commands passed 549 and 664 tests with two build jobs. The final run used three jobs and passed 552 and 684 tests respectively, plus one ring-bounds test. The first command renders the catalog, hello and headless candidates. S01 uses the checked-in spike image. Compare the reference tree with the integrated revision when reproducing this run. The original no-change check against `3859814e` for that tree applied only before capture integration.

```powershell
$env:UNO_SKIA_LIB='X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll'
$env:CARGO_BUILD_JOBS='3'
$env:CARGO_INCREMENTAL='0'
$env:CARGO_PROFILE_DEV_DEBUG='0'
$env:CARGO_PROFILE_TEST_DEBUG='0'
$env:CARGO_PROFILE_TEST_OPT_LEVEL='1'
$env:CARGO_TARGET_DIR=(Join-Path (Get-Location) 'target')
cargo test --locked -p catalog -p uno-element -p uno-theme-fluent -p uno-props -p uno-anim -p hello -p uno-host-headless --test transforms --test lists_fluent --lib --test combined --test goldens_border --test goldens_brushes --test goldens_images --test goldens_panels --test goldens_shapes --test goldens_text --test goldens_transforms --test focus --test focus_async --test focus_xy --test access_keys --test keyboard --test text_block --test theme_flip --test button_chrome --test navigation_fluent --test commands_fluent --test text_input_fluent --test range_fluent --test shapes --test goldens_catalog --test golden_sidecars --no-fail-fast
cargo test --locked -p catalog -p uno-element -p uno-theme-fluent -p uno-props -p uno-anim -p hello -p uno-host-headless --test focus_tab --test focus_visuals --test selectors --test panels_border --test buttons --test button --test data_templates --test templates --test text_input --test range --test visual_state_manager --test storyboard --test key_frames --test dependent_seam --test scroll_viewer --test scroll_viewer_viewport --no-fail-fast
cargo test --locked -p catalog --test progress_ring_bounds
cargo xtask image-diff --all
git diff --quiet 238bbb3 -- image-diff-policy.toml
git diff --quiet 43b520cc -- tests/golden
git diff --quiet 3859814e -- tools/xtask/src/image_diff.rs apps/catalog/tests/golden_sidecars.rs Cargo.lock
git hash-object apps/catalog/tests/golden_sidecars.rs
git diff --check 3859814e
```

The guard blob is `03b17e9fc9d51b382e170bf8874c96b9bac63254`, matching the 08-59 record in `tracking/deviations/08-57-catalog-oracle-alignment.md`. The protected diffs and the whitespace check pass.

## Historical per-pair comparison against 08-59

The frozen policy compares pixels at T=4 and permits a fraction of 0.0001. Base and pre-integration counts come from the same comparison tool. RangeProgress retains the two existing ring exclusions on each sheet. The denominator is unchanged for every pair.

| Catalog pair | Base pixels | Pre-integration pixels / compared | Pre-integration % | Result | Finding |
|---|---:|---:|---:|---|---|
| catalog-buttons-dark-ts100-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-buttons-dark-ts100-pointerover-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-buttons-dark-ts200-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-buttons-highcontrast-ts100-100.png | 172 | 0/737280 | 0.0000% | PASS | Hyperlink underline |
| catalog-buttons-highcontrast-ts100-pointerover-100.png | 172 | 0/737280 | 0.0000% | PASS | Hyperlink underline |
| catalog-buttons-light-ts100-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-buttons-light-ts100-pointerover-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-buttons-light-ts150-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-commandslayout-dark-ts100-100.png | 3249 | 24/737280 | 0.0033% | PASS | Expander corners |
| catalog-commandslayout-highcontrast-ts100-100.png | 86 | 30/737280 | 0.0041% | PASS | Expander corners |
| catalog-commandslayout-light-ts100-100.png | 3250 | 25/737280 | 0.0034% | PASS | Expander corners |
| catalog-commandslayout-light-ts150-100.png | 4171 | 25/737280 | 0.0034% | PASS | Expander corners |
| catalog-dropdowns-dark-ts100-100.png | 8194 | 0/737280 | 0.0000% | PASS | Focus and glyph alignment |
| catalog-dropdowns-dark-ts100-pointerover-100.png | 8194 | 0/737280 | 0.0000% | PASS | Focus and glyph alignment |
| catalog-dropdowns-highcontrast-ts100-100.png | 2080 | 0/737280 | 0.0000% | PASS | Focus and glyph alignment |
| catalog-dropdowns-highcontrast-ts100-pointerover-100.png | 2080 | 0/737280 | 0.0000% | PASS | Focus and glyph alignment |
| catalog-dropdowns-light-ts100-100.png | 8380 | 0/737280 | 0.0000% | PASS | Focus and glyph alignment |
| catalog-dropdowns-light-ts100-pointerover-100.png | 8380 | 0/737280 | 0.0000% | PASS | Focus and glyph alignment |
| catalog-dropdowns-light-ts150-100.png | 9836 | 0/737280 | 0.0000% | PASS | Focus and glyph alignment |
| catalog-flyoutsdialogs-dark-ts100-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-flyoutsdialogs-dark-ts100-pointerover-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-flyoutsdialogs-highcontrast-ts100-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-flyoutsdialogs-light-ts100-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-flyoutsdialogs-light-ts100-pointerover-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-flyoutsdialogs-light-ts150-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-lists-dark-ts100-100.png | 7008 | 6632/737280 | 0.8995% | FAIL | Missing Uno group headers |
| catalog-lists-dark-ts200-100.png | 10096 | 10069/737280 | 1.3657% | FAIL | Missing Uno group headers |
| catalog-lists-highcontrast-ts100-100.png | 85730 | 85726/737280 | 11.6273% | FAIL | Missing Uno group headers |
| catalog-lists-light-ts100-100.png | 6996 | 6612/737280 | 0.8968% | FAIL | Missing Uno group headers |
| catalog-lists-light-ts150-100.png | 8861 | 8433/737280 | 1.1438% | FAIL | Missing Uno group headers |
| catalog-navigationview-dark-ts100-100.png | 389 | 179/737280 | 0.0243% | FAIL | Compact width setter |
| catalog-navigationview-highcontrast-ts100-100.png | 240 | 124/737280 | 0.0168% | FAIL | Compact width setter |
| catalog-navigationview-light-ts100-100.png | 385 | 175/737280 | 0.0237% | FAIL | Compact width setter |
| catalog-navigationview-light-ts150-100.png | 402 | 192/737280 | 0.0260% | FAIL | Compact width setter |
| catalog-rangeprogress-dark-ts100-100.png | 4169 | 3333/735232 | 0.4533% | FAIL | Shared Uno accent brush |
| catalog-rangeprogress-dark-ts100-pointerover-100.png | 3424 | 2588/735232 | 0.3520% | FAIL | Shared Uno accent brush |
| catalog-rangeprogress-highcontrast-ts100-100.png | 844 | 7/735232 | 0.0010% | PASS | Isolated state brushes |
| catalog-rangeprogress-highcontrast-ts100-pointerover-100.png | 842 | 5/735232 | 0.0007% | PASS | Isolated state brushes |
| catalog-rangeprogress-light-ts100-100.png | 4153 | 3333/735232 | 0.4533% | FAIL | Shared Uno accent brush |
| catalog-rangeprogress-light-ts100-pointerover-100.png | 3416 | 2588/735232 | 0.3520% | FAIL | Shared Uno accent brush |
| catalog-rangeprogress-light-ts150-100.png | 4153 | 3333/735232 | 0.4533% | FAIL | Shared Uno accent brush |
| catalog-settings-dark-ts100-100.png | 78 | 0/737280 | 0.0000% | PASS | Panel child clipping |
| catalog-settings-highcontrast-ts100-100.png | 48 | 0/737280 | 0.0000% | PASS | Panel child clipping |
| catalog-settings-light-ts100-100.png | 0 | 0/737280 | 0.0000% | PASS | Panel child clipping |
| catalog-settings-light-ts150-100.png | 0 | 0/737280 | 0.0000% | PASS | Panel child clipping |
| catalog-tabview-dark-ts100-100.png | 17 | 17/737280 | 0.0023% | PASS | Within tolerance |
| catalog-tabview-highcontrast-ts100-100.png | 2 | 2/737280 | 0.0003% | PASS | Within tolerance |
| catalog-tabview-light-ts100-100.png | 17 | 17/737280 | 0.0023% | PASS | Within tolerance |
| catalog-tabview-light-ts150-100.png | 17 | 17/737280 | 0.0023% | PASS | Within tolerance |
| catalog-textinput-dark-ts100-100.png | 20 | 20/737280 | 0.0027% | PASS | Within tolerance |
| catalog-textinput-dark-ts100-focused-100.png | 58 | 58/737280 | 0.0079% | PASS | Within tolerance |
| catalog-textinput-dark-ts200-100.png | 34 | 34/737280 | 0.0046% | PASS | Within tolerance |
| catalog-textinput-highcontrast-ts100-100.png | 0 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-textinput-highcontrast-ts100-focused-100.png | 39 | 39/737280 | 0.0053% | PASS | Within tolerance |
| catalog-textinput-light-ts100-100.png | 4 | 4/737280 | 0.0005% | PASS | Within tolerance |
| catalog-textinput-light-ts100-focused-100.png | 58 | 58/737280 | 0.0079% | PASS | Within tolerance |
| catalog-textinput-light-ts150-100.png | 11 | 11/737280 | 0.0015% | PASS | Within tolerance |
| catalog-toggles-dark-ts100-100.png | 54 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-toggles-dark-ts100-checked-100.png | 46 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-toggles-highcontrast-ts100-100.png | 64 | 18/737280 | 0.0024% | PASS | Within tolerance |
| catalog-toggles-highcontrast-ts100-checked-100.png | 57 | 18/737280 | 0.0024% | PASS | Within tolerance |
| catalog-toggles-light-ts100-100.png | 15 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-toggles-light-ts100-checked-100.png | 19 | 0/737280 | 0.0000% | PASS | Zero above T |
| catalog-toggles-light-ts150-100.png | 15 | 0/737280 | 0.0000% | PASS | Zero above T |

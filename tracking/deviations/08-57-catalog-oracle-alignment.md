kind: behaviour
files: tools/oracles/uno-capture/Scenes/CatalogScene.cs, tools/oracles/uno-capture/Scenes/ElementSceneBase.cs, apps/catalog/tests/golden_sidecars.rs
upstream: winui@14364e6c src/dxaml/xcp/components/theming/FrameworkTheming.cpp:39-51
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Style/Generic/SystemResources.xaml:9-15
allowed-excludes: 2
golden_sidecars blob: 03b17e9fc9d51b382e170bf8874c96b9bac63254

# Catalog oracle alignment

All Uno paths below refer to 2644c82a6f and all WinUI paths to 14364e6c.
The only reference replaced in 08-57 is Toggles light at 100%. The other
measurements came from temporary captures of the same catalog XAML.

08-59 regenerated all 65 pairs with this oracle in `a99d7cf`. A second
run reproduced all 65 PNG and 65 JSON hashes. Every sidecar reports the
seven colors below and nonnegative integer counts for settled storyboards
and fallback icons. The guard also requires every measured bounds key for
its matching prefix. Only the seven RangeProgress sidecars have exclusions.

## Palette, symbols and switch content

WinUI reads its system accent from the theme provider. Uno's
`src/Uno.WinRT/Helpers/Theming/AccentColorHelper.cs:61` accepts an exact palette.
Use `AccentColorPalette.Default` through that hook, like Uno's
`Given_Hyperlink.cs:245`. Deriving shades from the base color changes them.
Read the seven resolved application resources back into the sidecar in base,
Dark1–3, Light1–3 order. The tracer resolved #FF0078D7, #FF005A9E, #FF004275,
#FF002642, #FF429CE3, #FF76B9ED and #FFA6D8FF.

WinUI `src/controls/dev/AnimatedIcon/AnimatedIcon.cpp:478,575` and Uno
`src/Uno.UI/UI/Xaml/Controls/AnimatedIcon/AnimatedIcon.cs:529-537,571-654`
construct the fallback when the primary visual is unavailable. Clearing Source
selects the template's own FallbackIconSource for CheckBox, ComboBox, Expander
and NavigationView. AnimatedVisualPlayer is deferred to REND-05. The tracer
found four icons. NavigationView light had six and CommandsLayout had two.

WinUI `src/dxaml/xcp/dxaml/lib/ToggleSwitch_Partial.cpp:311` and Uno
`Controls/ToggleSwitch/ToggleSwitch.mux.cs:218-233` get localized defaults.
The headless entry point lacks generated App resource registration. Registering
Uno.UI with ResourceLoader restores TEXT_TOGGLESWITCH_ON/OFF through
`src/Uno.UI/Helpers/WinUI/ResourceAccessor.cs:56`. The previously empty
light tracer now has Off ink at x=76..96 and On ink at x=238..256.

The disabled switch animates its outer border's stroke and fill colors
(WinUI `CommonStyles/ToggleSwitch_themeresources.xaml:337-340`, Uno
`PriorityDefault/ToggleSwitch_themeresources.xaml:16-23,337-340`). WinUI
`src/dxaml/xcp/core/dll/xcpcore.cpp:2325-2354` clones shared brushes on
property paths. Uno's animation reached the shared brushes. After settling,
the unrelated unchecked box at (24,149) had alpha 55 and the Off track fill
at (41,329) had alpha 0. Giving SwitchDisabled local instances of those two
resolved brushes restored alpha 115 and 6, matching the candidate. This
leaves the disabled animation intact. The two final independent tracer
captures share SHA-256 080376033e09bd4198d30eb6f3d897b8ae00dbc80ff6adc85b3c265123de1518.

## Time and input

The catalog hook runs after layout and input. Uno `VisualStateGroup.cs:369-385`
completes a running transition before the state's storyboard. Follow that order
with `Media/Animation/Storyboard.cs:282-309` SkipToFill, then update layout,
idle and render again. The tracer settled 18 storyboards. Its On knob is
white at (216,329) on the filled blue track.

The sole repeating storyboard is the pair of translations in WinUI
`src/controls/dev/ProgressBar/ProgressBar.xaml:100` and Uno
`src/Uno.UI.FluentTheme/Resources/PriorityDefault/ProgressBar.xaml:101`.
The integrated Rust driver advances the clock after activation and again
after hover. In `crates/uno-host-headless/src/headless_host.rs:32-35,501-502,558-564`
each input advances 1 ms and each frame renders before advancing 16,666,667 ns.
The last frame is therefore at about 484.33 ms or 985.33 ms.
Since 09-25 a storyboard that begins in the first frame starts its clock in that
frame, so `run_case` pumps 29 frames instead of 30 after activation, which gives
the same animation time. The owner approved this as D-23 (recorded 2026-12-26).
Uno's `DoubleAnimationUsingKeyFrames.cs:143-181` seek changes CurrentPlayTime
but reads the last AnimatedValue. `Animators/CPUBoundAnimator.cs:195-236`
only recomputes this on a stopwatch tick. A paused seek to the requested time
left the first translation near -160 and varied between captures. Stop this
storyboard and evaluate the actual bracketing bound frames with each Uno
key frame's own easing function at the driver's time. Apply those translations
to the named template targets before Uno renders. No coordinates come from
candidate pixels. Revisit this sampling if the driver timing or template changes.

Two full PNGs still differed by 21 pixels inside the indeterminate ring and
zero outside the rings. Uno `Controls/ProgressRing/ProgressRing.cs:331-359`
uses a separate player. Use `AnimatedVisualPlayer.SetProgress` at the start of
the loop or at the determinate control's own normalized value. Repeated
captures then produced identical PNG hashes for light normal and hover,
light 150% and high contrast hover. The v2 exclusions stay unchanged.

`src/Uno.WinRT/UI/Input/Preview.Injection/InputInjector.cs:503` works headlessly.
Use the same six targets as `apps/catalog/tests/goldens_catalog.rs:122-160`,
round their window centers to integer DIPs, move and, for clicks, press and
release without moving away. All four hover targets entered PointerOver.
CheckUnchecked reported IsChecked=true and CheckedPointerOver. TextFilled
reported pointer focus and TextEmpty lost focus. Reapplying the focused box's
current selection restarts Uno's visible caret phase
(`Controls/TextBoxCore/TextBoxCore.Input.cs:79,227`). Rust pumps 30 frames
inside its 530 ms visible phase. On the light focused sheet both carets are
visible, but the insertion points differ (Uno x=103, Rust x=35). Investigate
the Rust click hit test in 08-60. Keep both positions unmasked.

## Fluent default style and NavigationView

WinUI `src/controls/dev/CommonStyles/Button_themeresources.xaml:116,124,199`
and Uno `Resources/PriorityDefault/Button_themeresources.xaml:153,161,236`
supply padding from the default Button style. Uno's
`Given_Button.cs:537-559` requires equal padding and height for Accent.
Merging XamlControlsResources alone measured Standard 84×33 with 11,5,11,6
and Accent 62×31 with 8,4,8,5. Registering the Fluent dictionary as Button's
default provider via `Style/Style.cs:289` measured Accent 68×33 at (116,56)
with 11,5,11,6. The port already has these defaults.

WinUI `src/controls/dev/SplitView/SplitView_themeresources.xaml:543-549`
and Uno's corresponding `PriorityDefault/SplitView_themeresources.xaml:544`
set the first column to CompactPaneLength and translate the pane clip.
Settling alone left the labels visible and the content at x=512. Constrain
the column to the control's compact length and apply the equivalent local
rectangle to PaneRoot. The content now begins at x=72 (24 + 48). The
previous Home and Mail spill region matches the candidate.

WinUI `src/controls/dev/NavigationView/NavigationView.cpp` FindSelectionIndicator
and Uno `Controls/NavigationView/NavigationView.cs:2450-2472,4509-4528`
require the presenter. Reselecting after the initial load left opacity at
zero. Defer the original XAML item's IsSelected until layout. Uno then shows
the 16×3 Overview indicator at (67,339), opacity 1, without a replacement glyph.

## Scaled text

See `08-53-text-scale-fallback-runs.md`. WinUI
`src/dxaml/xcp/core/text/common/TextFormatting.cpp:181` scales fallback runs
too. Uno `Documents/UnicodeText.ShapedText.cs:293` uses the original size.
Apply Uno's `Internal/TextScaleHelper.cs:24` once to the fallback-only mask
TextBlock and disable automatic scaling on that block. At 150% its desired
size grew from 85×21 to 118×29 and the password region matched the candidate.
WinUI `src/dxaml/xcp/dxaml/lib/AppBar_Partial.cpp:487-524` grows a closed bar
with right labels. Uno `Controls/AppBar/AppBar.Partial.cs:351-372` returns
48 despite a taller template. Use the measured template height as the
minimum. The 150% bar now measures 50, correcting the two-pixel shift below it.

## Open for 08-60 — grouped Lists

WinUI `src/dxaml/xcp/dxaml/lib/ModernCollectionBasePanel_Partial.cpp:1181,1387`
calls GenerateHeaderAtGroupIndex. Uno `Controls/ListView/ListView.cs:25`
defines a header factory. The managed layout has no call to it and explicitly
leaves headers unimplemented in
`Controls/ListViewBase/VirtualizingPanelLayout.managed.cs:187,357,685`.
The normal ItemsStackPanel, an explicit sticky ItemsStackPanel, StackPanel
and ItemsWrapGrid each reported 3 groups, 6 items and 0 ListViewHeaderItems
on the light 100% page. No supported managed Skia panel tested generated
headers. Preserve the real grouped source, GroupStyle and Rust header
generation. In 08-59 all five sidecars again recorded three groups, six
items and zero headers. All five comparisons failed without exclusions.
High contrast alone had 64,701 differing pixels in the grouped area.
See 08-47-golden-handoff.md and 08-59-SUMMARY.md for the per-pair counts.
08-60 must carry this upstream limitation into the gate decision.

## Exclusion: catalog-rangeprogress- RingDeterminateBounds

See `08-31-catalog-oracle.md`. Uno uses the v2 Lottie player. Only the
determinate ring's transformed element bounds are excluded.

## Exclusion: catalog-rangeprogress- RingIndeterminateBounds

See `08-31-catalog-oracle.md`. The same applies separately to the
indeterminate ring. The linear progress bar stays fully compared.

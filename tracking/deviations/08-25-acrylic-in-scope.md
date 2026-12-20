kind: scope
files: crates/uno-element/src/acrylic_brush.rs, crates/uno-composition/src/acrylic_material_brush.rs
upstream: winui@14364e6c src/controls/dev/Materials/Acrylic/AcrylicBrush.cpp
upstream: winui@14364e6c src/controls/dev/Materials/Acrylic/AcrylicBrush.idl:9
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Media/AcrylicBrush/AcrylicBrush.cs
upstream: uno@2644c82a6f src/Uno.UI.Composition/Composition/AcrylicMaterialBrush.skia.cs
reason: Owner decision 2026-12-20 (phase 8 gap G3) moves `Microsoft.UI.Xaml.Media.AcrylicBrush` out of REND-04 (v2: "Acrylic/Mica/backdrop brushes") into milestone 1, so the catalog regions that show acrylic (the NavigationView pane background, `NavigationViewDefaultPaneBackground` -> `AcrylicInAppFillColorDefaultBrush` in Light and Dark) can match the Uno reference. Only AcrylicBrush moves: `DesktopAcrylicBackdrop`, `MicaBackdrop` and the other system backdrops stay REND-04 v2 (`Type DesktopAcrylicBackdrop` stays in tracking/xaml-unknowns-baseline.txt). Reversibility is costly: AcrylicBrush is a public API-model type with append-only ids.lock ids (type 1121, properties 5404-5408), so backing it out leaves tombstoned ids.
evidence: crates/uno-element/tests/brushes.rs acrylic_brush_loads_and_paints_tinted_noise and the five ported Given_AcrylicBrush rows; crates/uno-theme-fluent/tests/acrylic_fluent.rs navigation_view_pane_background_is_acrylic; crates/uno-host-headless/tests/goldens_brushes.rs golden_acrylic_basic (tests/golden/acrylic-basic-{100,150}.png, 0 differing pixels under the unchanged image-diff policy).

## What was ported, from where

- `AcrylicBrush` properties, defaults and the tint/luminosity math (`GetEffectiveTintColor`,
  `GetTintOpacityModifier`, `GetEffectiveLuminosityColor`, `GetLuminosityColor`) from
  `AcrylicBrush.cpp` / `AcrylicBrush.cs` (same math in both; the arithmetic follows Uno's C#:
  `/ 255.0f`, truncating byte casts, `Math.Round` ties-to-even).
- The rendering is Uno's direct Skia material, `AcrylicMaterialBrush.skia.cs`: backdrop
  Gaussian blur (sigma 30, clamped edges) -> Luminosity blend with the luminosity colour ->
  Color blend with the tint, applied as a backdrop save layer
  (`DrawingSession::draw_effect_backdrop`, Uno `SkiaDrawingSession.DrawEffectBackdrop`), then the
  noise tiled 1:1 at 2% opacity. The opaque-tint short-circuit draws tint + noise. Not WinUI's
  composition-effect graph.
- The gfx seam gained Uno's `BlendEffectNode` (`EffectNode::Blend`) and `BlendMode`
  (`DrawingEnums.cs`), fused by `SkiaEffectFuser` with `SKImageFilter.CreateBlendMode`.

## Noise texture provenance

`crates/uno-element/assets/NoiseAsset256x256.png` (3241 bytes, git blob
41de173d9014b38f8290acf270c490b37fc79a60) is byte-identical to both upstream copies:
`winui@14364e6c src/controls/dev/Materials/Acrylic/Assets/NoiseAsset_256X256_PNG.png` and
`uno@2644c82a6f src/Uno.UI/Resources/NoiseAsset256x256.png` (same blob id in both repos). It
was written from the upstream blob (`git cat-file blob`), not re-encoded. Uno decodes it once
in `AcrylicBrush.EnsureNoiseImage`; the port hands the encoded bytes to the material brush, which
decodes them on first paint with the painting factory's codec.

## Choices where WinUI and Uno differ (WinUI wins, Uno pixels still match)

- Defaults: the API model takes the IDL's `MUX_DEFAULT_VALUE`s (AcrylicBrush.h:42-44: TintColor
  #CCFFFFFF, TintOpacity 1.0, TintTransitionDuration 500 ms). Uno registers TintColor
  `default(Color)` (transparent) and TintOpacity 0.5. Every Fluent corpus entry and both golden
  brushes set these explicitly, so no rendered region depends on the default; the ported
  `When_Drawn` row sets Uno's values explicitly.
- `AlwaysUseFallback`: WinUI's `UpdateAcrylicBrush` paints a colour brush of `FallbackColor`;
  Uno at the pin re-creates the acrylic regardless (its `UpdateAcrylicBrush` always passes
  `forceCreateAcrylicBrush: true`). The port follows WinUI
  (`acrylic_always_use_fallback_paints_fallback_color`), so the `acrylic-basic` golden has no
  AlwaysUseFallback region: Uno's reference would show acrylic there.
- Not modelled: WinUI's tint/fallback transition animations (a property change re-creates the
  brush, as Uno does; `TintTransitionDuration` is stored only) and the material-policy fallback
  (`MaterialHelper::PolicyChanged`, battery saver / transparency off). Uno's
  `RequiresRepaintOnEveryFrame` / `DamageRegionSamplingMargin` (repaint when content behind a
  translucent acrylic changes) are not modelled either; the fused filter is rebuilt per paint
  rather than cached per bounds.
- `Given_AcrylicBrush.When_Idle` is `n/a`: it counts Uno's free-running `FrameRendered` loop;
  the port's frames are host-driven.

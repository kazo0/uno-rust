# Phase 3 — UI Review

**Audited:** 2026-12-17
**Baseline:** abstract 6-pillar standards (no UI-SPEC.md exists; Rust UI-framework port — rendered output is validated by committed Uno goldens in `tests/golden/`, the headless candidates in `target/golden-candidates/`, and the `apps/hello` demo app)
**Screenshots:** not captured (no dev server — not a web frontend; committed golden PNGs and candidates inspected directly)
**Interaction captures:** off (workflow.ui_interaction_capture is false)

---

## Pillar Scores

| Pillar | Score | Key Finding |
|--------|-------|-------------|
| 1. Copywriting | 3/4 | Demo and framework strings are specific and actionable; demo copy is a single label and diagnostics have no copy contract |
| 2. Visuals | 3/4 | 7 scene groups pixel-exact at 100%/150% outside documented exclusions; rotated rounded-card AA edges and opacity overlap diverge from Uno |
| 3. Color | 3/4 | BGRA premul + gradients match Uno at 0 diff; opacity compositing, gradient text and pre-m88 SkSL effects remain divergent |
| 4. Typography | 3/4 | Shaping 40/40, 194/194 oracle metrics, text-basic 0 diff at both scales; RTL multi-paragraph bidi order (WR-01) and paragraph direction unverified |
| 5. Spacing | 3/4 | 16 oracle scenes × 4 scales exact; layout clip (`needs_clip`) is computed but never applied, so content overflows its slot |
| 6. Experience Design | 3/4 | Loading/error/animation/host-failure states covered; GL path and 60 Hz pacing still unverified on real hardware after UAT issues |

**Overall: 18/24**

---

## Top 3 Priority Fixes

1. **Apply the FrameworkElement layout clip to element visuals** — `LayoutStorage.needs_clip` is computed in `crates/uno-element/src/framework_element.rs:411` but nothing reads it when syncing visuals (`crates/uno-element/src/ui_element.rs:575` exposes it; `sync_visual` never sets a clip). A `UniformToFill` Image in its slot therefore draws 5 DIP outside its bounds (visible in `images-basic`, excluded as a strip in `images-basic-100.json:2`), and every overflowing child in the framework will paint outside its layout slot. User impact: any clipped-content scenario (image fill, Viewbox overflow, ScrollContentPresenter bounds) leaks pixels. Concrete fix: in `UIElement::sync_visual` / `composition_target`, when `needs_clip` is true set an `InsetClip` on the element visual matching its render-size slot (clamped against the arranged slot as WinUI's `CUIElement::UpdateLayoutClip` does), re-render `images-basic`, and delete the 5 DIP exclusion from both sidecars.
2. **Settle RTL multi-paragraph bidi order and paragraph direction against ICU** — `crates/uno-text/src/unicode_text_icu.rs:182-198` reorders each paragraph separately and joins paragraphs in logical order, whereas ICU (without `ubidi_orderParagraphsLTR`) reorders the whole text as one line; the port's own review flags this as a fidelity defect against the core value (WR-01, `03-REVIEW.md:47-66`), and two `When_FlowDirection`/`When_Justify` rows are `awaiting:phase5:paragraph-direction`. User impact: RTL text with multiple paragraphs (and RTL justified lines) can shape glyphs in the opposite direction to WinUI/Uno. Concrete fix: build the run list from one `visual_order(&levels)` pass over the whole text (helper already at `unicode_text_icu.rs:214`), or record a deviation; add a direction-sensitive oracle (glyph-run x positions for `"ab\ncd"` RTL and the RTL+Justify row) so the tests can see direction, then re-run the `text-basic` golden.
3. **Re-run UAT tests 1 and 3 on real hardware and record the numbers** — the GL path has never presented a frame on a real GPU: UAT test 1 reported `sk_surface_new_backend_render_target returned null` (exit 1, `03-UAT.md:15-21`); 03-27 fixed the sample-count clamp and non-MSAA config picker in code with unit tests, but the live confirmation is explicitly not claimed (`03-27-SUMMARY.md:64-69`). Frame pacing on a 60 Hz console is likewise unverified (UAT test 3 measured 37–74 ms on a 32 Hz RDP session; 03-29 added a dev-profile opt-level override and README note, console re-run still pending). User impact: the APP-03 GL deliverable and display-paced presentation are unproven in the window. Concrete fix: on an OpenGL 2.0+ console machine run `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png` + `cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png`, and `cargo run --release -p uno-host-win32 --example scene -- --frames 300`; record both figures in `crates/uno-host-win32/README.md` (add a compatibility profile request only if GL still fails).

---

## Detailed Findings

### Pillar 1: Copywriting (3/4)

Audited strings in `apps/hello/src/main.rs`, `apps/hello/src/scene.rs`, `crates/uno-element/src/*`, `crates/uno-imaging/src/ms_appx.rs`, `crates/uno-host-win32/src/*`, and the capture scene text.

- **Good — no generic labels anywhere.** CLI diagnostics are specific and actionable: `"unknown flag {other}"`, `"--headless needs --out PATH"`, `"--recolor-at needs a frame >= 2 (frame 1 draws the scene)"`, `"--capture-before needs --recolor-at"`, `"the recolor frame re-recorded {recorded} elements, expected 2"` (`apps/hello/src/main.rs:45-76,129-140,236-239`). Framework errors name the concrete failure and the offending value: `"RelativePanel constraint names no child \`{name}\`"` (`crates/uno-element/src/rp_graph.rs:65`), `"URI scheme is not ms-appx"` (`crates/uno-imaging/src/ms_appx.rs:84`), `"OpenGL version '{}' is below the 2.0 the renderer requires"` (`crates/uno-host-win32/src/surfaces.rs:221`), `"GL context unavailable ({error}); falling back to the software context"` (`crates/uno-host-win32/src/host.rs:198`).
- **Good — test copy is representative, not filler.** `TextScene.cs:60-128` exercises meaningful sentences covering inlines, span overrides, RTL mixed script, Devanagari + emoji fallback, letter spacing, wrapping, character ellipsis, MaxLines, line height and underline; the truncation sentence itself explains what it is testing.
- **WARNING — demo copy is a single label.** The only rendered copy in the app is `"Combined scene"` (`apps/hello/src/scene.rs:229`, `CombinedScene.cs:147`); the window title is `"uno-rust hello"` (`main.rs:187`). Acceptable for a conformance demo, but there is no empty/error copy surface in the app to exercise the framework's `ImageFailed`/`ImageFailedEventArgs` wording from a user's perspective.
- **Minor — content fallback strings are type names by design.** `ContentPresenter` renders a non-UIElement DependencyObject as `"DependencyObject"` / `"System.Object"` (`crates/uno-element/src/content_presenter.rs:200-201`), matching WinUI `Content.ToString()`. Not a defect, noted so it is not mistaken for placeholder copy.

### Pillar 2: Visuals (3/4)

Evidence: direct visual inspection of all 8 scene groups in `tests/golden/` and `target/golden-candidates/`, plus per-pixel comparison against the committed Uno goldens.

| Scene (100% / 150%) | Compared px | Diff at T=4 | Excluded-region diff | Notes |
|---|---|---|---|---|
| border-basic | 24,000 / 54,000 | 0 / 0 | 0 / 0 | Pixel-exact |
| brushes-basic | 46,800 / 105,300 | 0 / 0 | 0 / 0 | Pixel-exact |
| panels-basic | 38,400 / 86,400 | 0 / 0 | 0 / 0 | Pixel-exact |
| text-basic | 76,800 / 172,800 | 0 / 0 | 0 / 0 | Pixel-exact (inlines, RTL, fallback, emoji, ellipsis, underline) |
| shapes-basic | 46,476 / 104,624 | 0 / 0 | 177 / 380 | Nonzero polygon exclusion (WinUI FillRule vs Uno EvenOdd) |
| transforms-clips | 46,448 / 104,508 | 0 / 0 | 352 / 792 | Opacity overlap exclusion |
| images-basic | 42,440 / 95,490 | 4 / 8 | 2,446 / 5,505 | NineGrid + 5 DIP overflow-strip exclusions; 4/8 px inside lossy WebP |
| combined-basic | 70,236 / 157,932 | 1 / 4 | 826 / 1,688 | Rotated-card edge + opacity-overlap exclusions |

- **Good — the rendered output reads cleanly.** Inspected goldens show correct geometry (rounded rects, ellipses, dashed path, arcs/Beziers, stars), gradients, images (PNG/JPEG/WebP/GIF + ImageBrush), transforms/clips and text. The combined scene's layout is coherent: card, ellipse, dashed path, four images, ImageBrush border, opacity panel, label and shared-brush swatches all place without overlap or clipping artifacts outside the known exclusions.
- **WARNING — two user-visible visual divergences are hidden behind sidecar exclusions.**
  - Rotated rounded Border children: Uno clips twice (pre-paint outer clip + post-paint corner clip, `BorderVisual.skia.cs:153-161,193-207`); the port applies one children-only clip, so the overflowing child's AA edge coverage differs. Measured ~184 differing px at 100% before exclusion (`tests/golden/combined-basic-100.json` exclusion reason; `deferred-items.md` "Found during 03-23"). A local experiment doubling the clip cut it to ~70 px, so the clip structure is the root cause. Fix: port Uno's two-clip structure in `crates/uno-element/src/border.rs` / `ui_element.rs:894` and remove the exclusion.
  - Opacity overlap: WinUI applies `Visual.Opacity` as one layer; Uno as-written modulates per paint call, so overlapping children blend sequentially (`transforms-clips` and `combined-basic` exclusions; D-02 record). The port follows WinUI, so this is a deliberate fidelity choice — but the pixel reference is Uno and the overlap region will look different from Uno-based apps.
- **WARNING — excluded regions are not small.** `images-basic` excludes 2,446 / 5,505 px inside its exclusion rects (NineGrid renders as a nine-slice in the port, Uno ignores NineGrid; the UniformToFill WebP overflows its 60×40 slot by 5 DIP because the layout clip is not applied). The second one is a real defect (see Pillar 5), not merely a WinUI-vs-Uno difference.
- **Minor — golden canvas backgrounds are inconsistent.** `border-basic`, `panels-basic` and `text-basic` are captured on transparent backgrounds (`corner alpha = 0`), while `brushes-basic`, `shapes-basic`, `images-basic`, `transforms-clips` and `combined-basic` are opaque. Functionally harmless (diff compares RGBA), but it makes visual review of the goldens harder and means the text golden has no opaque backing surface.
- **Minor — no accessibility surface in this phase.** No focus visuals, automation peers or accessible-name plumbing exist yet (explicitly Phase 5 scope, CONTEXT out-of-scope list). Not counted against the phase contract; recorded so the pillar score reflects that no accessibility review was possible.
- **Note — the demo is a conformance collage, not a product screen.** There is no focal point or hierarchy to judge; the combined scene's composition is deliberate for coverage. Scored on fidelity rather than hierarchy.

### Pillar 3: Color (3/4)

- **Good — colour pipeline is pixel-exact against the reference.** Switching `SkiaSoftwareTarget` to BGRA_8888 premul (SkiaSharp's Windows `PlatformColorType`) took the goldens from 17–25 differing low-alpha pixels to 0 (`03-12-SUMMARY.md`, `crates/uno-gfx-skia/src/skia_software_target.rs`). Linear and radial gradients (relative/absolute mapping, Reflect/Repeat spread, off-centre radial origin), `Brush.Opacity` and 90° `RelativeTransform` all match Uno at 0 diff (`brushes-basic`, 46,800 / 105,300 px). Live recolour of the shared `SolidColorBrush` changes exactly the two owners' pixels (`apps/hello/tests/combined.rs:26-70`).
- **Good — no hardcoded colours in framework source.** The 142 colour literals under `crates/*/src` are the CSS named-colour table (`crates/uno-types/src/known_colors.rs`) and conversion helpers (`crates/uno-types/src/color_conversions.rs`); brushes, gradients and theme values flow through properties.
- **WARNING — opacity compositing differs from the pixel reference.** Overlapping translucent children blend per paint in Uno and as one layer in the port (excluded regions in `transforms-clips-100/150.json` and `combined-basic-100/150.json`, D-02). Correct against WinUI, divergent against the Uno golden. If milestone-two apps are compared pixel-for-pixel to Uno, this will show up whenever translucent subtrees overlap.
- **WARNING — colour effects and gradient text are not fully painted.**
  - Pre-m88 SkSL effects (`Contrast`, `LinearTransfer`, `GammaTransfer`, `CrossFade`) compile to `None` on Skia m159 (`03-05-SUMMARY.md`, `tests/effects.rs`), matching Uno's null-effect behaviour on the same Skia but meaning those four effects are no-ops.
  - TextBlock glyphs paint one colour per run: a `LinearGradientBrush` foreground renders transparent and a `RadialGradientBrush` foreground renders `FallbackColor` (matching Uno's `UnicodeText.BrushToColor`, `03-20-SUMMARY.md` "Fidelity notes"). WinUI paints the gradient across glyphs.
  - `ColorInterpolationMode` / `InterpolationSpace` are stored on `GradientBrush` only, not modelled on `RadialGradientBrush`; gradients interpolate in sRGB as Uno does.
- **Minor — brush transform model follows WinUI, not Uno.** `RelativeTransform` maps through the unit square and `Transform` is appended (`03-20-SUMMARY.md`), which agrees with Uno only on square bounds; the brushes golden uses a square element, so the non-square rotated-brush case is untested.

### Pillar 4: Typography (3/4)

- **Good — text is pixel-exact at both scales.** `text-basic` matches Uno with 0 differing pixels at 100% (76,800 px) and 150% (172,800 px) across inlines, Bold/Italic/Underline/LineBreak, Span font-size/colour overrides (20/12), an RTL mixed-script paragraph, Devanagari + colour-emoji fallback, `CharacterSpacing` 50, wrapping, `CharacterEllipsis`, `MaxLines` 2, `LineHeight` 28 and underline. Inspected goldens show correct shaping, fallback, RTL reordering, spacing and ellipsis placement.
- **Good — engine-level verification is strong.** Shaping matches the HarfBuzz oracle 40/40 exactly at `SHAPE_SCALE = 512`; 194/194 DesiredSize comparisons match the Uno TextBlock oracle (80 corpus + 114 wrap/trim) at 1.00 and 1.50; variable-font axes are positioned (Noto Sans SC wght 400 vs fvar default 100) and handed to harfrust; ellipsis glyphs use the element's Foreground; text-scale formula and bounded 512-entry/64K-glyph shaping cache are tested. All 7 committed fonts are recorded with sha256 in every golden sidecar (D-08).
- **WARNING — RTL multi-paragraph bidi run order is an open fidelity risk (WR-01).** `crates/uno-text/src/unicode_text_icu.rs:182-198` reorders each paragraph separately and joins in logical order; ICU reorders the whole text as one line unless `ubidi_orderParagraphsLTR(true)` is set, and Uno does not set it (`03-REVIEW.md:47-66`). Sizes match Uno, so the oracle cannot see the difference; a temporary probe showed no visible effect, but the behaviour has never been checked against ICU or a direction-sensitive oracle. The RTL paragraph base level also uses the element FlowDirection rather than ICU's explicit embedding levels, leaving two `When_FlowDirection`/`When_Justify` rows `awaiting:phase5:paragraph-direction` (`deferred-items.md`).
- **WARNING — system-font path is unverified on a desktop.** Goldens and metric tests use committed fonts only; runtime desktop text uses `fontique` system enumeration (D-09), whose fallback face choice may differ from DWrite/Skia `MatchCharacter` (RESEARCH assumption A7). The `.manifest` weight/style sidecar probe and `FontWeightsToRawUrls` are not ported.
- **Minor — text-basic renders on a transparent canvas.** No opaque background is set in `TextScene.cs`, so the golden's anti-aliased glyph edges are compared over transparent pixels rather than a surface colour; fine for the diff but weaker as a visual reference.
- **Minor — variable-font positioning applies weight/width/slant/italic axes only**; other axes remain at file defaults.

### Pillar 5: Spacing (3/4)

- **Good — layout matches the Uno oracle at all four scales.** 16 oracle scenes (smoke-border-margin, fe-fixed-measure, fe-margin-alignment-minmax, border-thickness-padding, stackpanel-orientation-spacing, canvas-attached-measure, grid-star-auto-pixel, grid-span-minmax, relativepanel-constraints, vswg-spans, viewbox-stretch, presenters-content, shapes-stretch, image-stretch, text-corpus, text-wrap-trim, textblock-inlines, textblock-multiparagraph) are committed at 1.00/1.25/1.50/1.75 and compared as f32; `panels-basic` is pixel-exact at both scales. Layout rounding is WinUI's `LayoutRoundHelper` (f64 `floor(v*scale + 0.5)/scale`, non-finite passthrough, `UseLayoutRounding=false`), with rounding ties unit-tested at −1.5/−0.5/0.5/2.5. Sub-pixel disagreements assert the WinUI f32 value with per-field overrides and deviation records (`tracking/deviations/03-04`, `03-09`, `03-15`, `03-17`, `03-18`, `03-21`, `03-22`).
- **Good — layout invalidation and spacing semantics are tested.** Margin/alignment/Min-wins-over-Max/Stretch-with-explicit-size, StackPanel `Spacing` with collapsed children, Grid star/auto/pixel/spans/min-max/spacing and the clear-and-re-add regression (`crates/uno-element/src/grid.rs:196-199`, plan 03-25), RelativePanel/VSWG attached-property parent invalidation, Viewbox scaling and presenter padding all have oracle or translated Uno tests; dirty-path invalidation avoids sibling re-measure; the 250-iteration cycle guard stops re-dirtying handlers.
- **BLOCKER (framework-level) — layout clip is never applied.** `FrameworkElement::MeasureCore` computes `needs_clip` (`crates/uno-element/src/framework_element.rs:411`) and `UIElement::needs_clip` exposes it (`crates/uno-element/src/ui_element.rs:575`), but visual sync never installs a clip from it. The `images-basic` UniformToFill WebP arranges to 60×45 in a 60×40 slot and draws the full 45 DIP, so 5 DIP of image paints outside the element's slot (excluded strip in `images-basic-100/150.json`; `awaiting:phase7:layout-clip`). Any overflowing content in the framework is unclipped. This is the top priority fix.
- **WARNING — panel border painting is missing.** `Grid`, `StackPanel` and `RelativePanel` reserve `BorderThickness`/`Padding` in layout via `element_border_thickness`/`element_padding` (`crates/uno-element/src/border.rs`), and `Panel.Background` paints (`crates/uno-element/src/panel.rs:45-51`), but `BorderBrush`/`BorderThickness`/`CornerRadius` on panels are not painted (`awaiting:phase7:panel-border-painting`, `03-20-SUMMARY.md`). A Grid with a visible `BorderBrush` will lay out its children inset but draw no border.
- **WARNING — rounded `RectangleGeometry` clip corners are flatter than Uno.** `geometry::rounded_rectangle_path` (`crates/uno-element/src/geometry.rs:171`) uses `(1 - kappa) * r` control offsets where Uno uses `kappa * r`; no golden covers a rounded `RectangleGeometry` clip, so the defect is latent (`deferred-items.md` "Found during 03-21"). Fix and add a golden clipping through a rounded `RectangleGeometry`.
- **Minor — D-02 sub-pixel deviations are intentional and documented**, e.g. 2 Border fields, 5 VSWG offsets, 9 Viewbox offsets, 16 shape desired sizes + 5 offsets, 8 image desired sizes + 1 offset; each asserts the WinUI f32 chain over Uno's f64 oracle. They are not defects, but they mean "matches Uno exactly" is only true modulo the recorded ties.
- **Minor — `live_tree::children_of` and other `for_each_child` readers do not walk the base vtable chain** (`03-22-SUMMARY.md` "Deferred Issues"): a panel subclass that omits `for_each_child` silently has no children in layout/dirty-path walks. Every production panel sets it; the footgun is for embedders.

### Pillar 6: Experience Design (3/4)

- **Good — state coverage is broad and tested.** Loading: an `Image` measures 0×0 before its asynchronous `ms-appx` load completes and re-measures on `ImageOpened` (deterministic next-pump completion); errors: `ImageFailed` for missing/invalid/too-large images (`tests/bitmap_image.rs`), malformed path markup returns `ConvertError`, RelativePanel graph errors surface as `LayoutError` variants without hanging, layout cycles return `LayoutError::Cycle` after 250 iterations, `HostError::NotIdle` bounds `run_until_idle` at 600 frames, replay panics are caught per frame and reported as `RenderEvent::Failed` without killing the render thread, GL < 2.0 falls back to software with a logged message, invalid scales are ignored; animation: GIF/WebP frames advance only from host time (`DispatcherQueue::now_ns`) and the live window's 33-frame `animated.gif` was user-confirmed animating while dragging/resizing (`03-28-SUMMARY.md:47-49`); live resize/DPI: `ElementHost` forwards window size and scale, raising `XamlRoot.Changed` once and relaying out at the new scale (tested in `element_host.rs`); criterion 3: recolour re-records exactly two owners with no layout pass and unchanged identities in both hosts.
- **WARNING — the GL surface path has never presented a frame on a real GPU.** UAT test 1 reported `sk_surface_new_backend_render_target returned null` (exit code 1) on a physical GPU machine (`03-UAT.md:15-21`). Plan 03-27 fixed both root causes (sample-count clamp in `crates/uno-gfx-skia/src/skia_gl_target.rs`, fewest-samples WGL config in `crates/uno-host-win32/src/surfaces.rs`) with unit tests and a dev-box software-fallback regression check, but live confirmation is explicitly not claimed (`03-27-SUMMARY.md:64-69`; `03-23-SUMMARY.md` human-check unknown). `README.md:107-114` still reads "Not yet measured (no GL display)".
- **WARNING — display-paced presentation is unverified at 60 Hz.** UAT test 3 reported 37–74 ms present intervals (`03-UAT.md:31-36`); diagnosis attributes it to the 32 Hz RDP session plus the unoptimised debug `present_rgba` loop, and 03-29 added `[profile.dev.package.uno-host-win32] opt-level = 3` plus a README note (loaded debug p50 31.23 ms vs compositor floor 31.25 ms). The 60 Hz console re-run is still pending (`03-29-SUMMARY.md:64-70`).
- **Minor — the live window redraws continuously.** `HostConfig::continuous: true` requests a frame on every present (`apps/hello/src/main.rs:198-200`, with a `ponytail:` note); with the looping GIF in the live window this is justified, but there is no dirty-driven frame-request path yet, so an idle window (without the GIF) would still present at the display rate. No disabled-state or destructive-action patterns apply (no controls in this phase; input/focus/popups are Phase 5).
- **Minor — two `TextBlock` justify/flow-direction tests and several visual tests are parked for later phases** (`awaiting:phase4:templates`, `awaiting:phase5:paragraph-direction`, `awaiting:phase7:layout-clip`, `awaiting:phase7:panel-border-painting`, `awaiting:phase7:image-surface-release`, `awaiting:phase7:exif-orientation`). They are honestly dispositioned, but they define the gaps above.

---

## Files Audited

- `.planning/phases/03-layout-composition-text-and-first-pixels/03-01-PLAN.md` … `03-29-PLAN.md`
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-01-SUMMARY.md` … `03-29-SUMMARY.md`
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-CONTEXT.md`
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-VERIFICATION.md`
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-UAT.md`
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-REVIEW.md`
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-VALIDATION.md`
- `.planning/phases/03-layout-composition-text-and-first-pixels/deferred-items.md`
- `apps/hello/src/main.rs`, `apps/hello/src/scene.rs`, `apps/hello/tests/combined.rs`
- `crates/uno-host-win32/README.md`, `crates/uno-host-win32/src/{host,surfaces}.rs`
- `crates/uno-element/src/{framework_element,ui_element,border,panel,geometry,rp_graph,content_presenter,grid,layout_manager}.rs`
- `crates/uno-imaging/src/ms_appx.rs`, `crates/uno-gfx-skia/src/skia_software_target.rs`
- `crates/uno-types/src/{known_colors,color_conversions}.rs`
- `crates/uno-text/src/unicode_text_icu.rs`, `crates/uno-text/src/unicode_text.rs`
- `tools/oracles/uno-capture/Scenes/{TextScene,CombinedScene}.cs`
- `tests/golden/*.png`, `tests/golden/*.json`, `target/golden-candidates/*.png`
- `image-diff-policy.toml`, `size-budget.toml`
- `.planning/ui-reviews/.gitignore` (created by the gitignore gate)

---

*Registry audit: skipped (no `components.json`; shadcn not initialized).*

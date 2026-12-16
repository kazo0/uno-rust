# Phase 3: Layout, Composition, Text and First Pixels - Research

**Researched:** 2026-12-16
**Domain:** WinUI layout engine (f32 core), composition visual tree with record-then-replay, Skia C-API backend behind a narrow trait, text layout (harfrust + ICU4X + unicode-bidi), headless and Win32 (winit) hosts
**Confidence:** MEDIUM-HIGH (upstream sources read at the pinned SHAs; a few host/threading details are [ASSUMED] and flagged)

## Summary

Phases 1-2 left a working object model (`uno-element`: UIElement..TextBlock, live tree, Loaded/Unloaded, routed events), a std-only pump contract (`uno-host`), a bindgen'd libSkiaSharp C API (`uno-skia-sys`, still a standalone workspace), and three spikes that already prove the pieces this phase graduates: SPIKE-01 (every Uno `IDrawingSession`/`IDrawingFactory` op drawn through the C API, 0 NOT-DRAWABLE), SPIKE-04 (winit 0.30.13 pump host + `SetTimer` modal-loop deviation) and SPIKE-05 (harfrust = HarfBuzz 40/40, ICU4X + unicode-bidi match ICU modulo Unicode-version residuals). Nothing in the workspace measures, arranges or paints yet: `ClassVTable` has no measure/arrange slots, `ContentRoot` has no XamlRoot/scale, and there are **zero** tracker entries with `awaiting:phase3:*` (the CONTEXT's "Phase 2 entries marked awaiting:phase3:host" do not exist in `tracking/upstream-tests/`).

The single most useful finding: **Uno at `2644c82a6f` already ships the exact narrow drawing seam this phase needs.** `src/Uno.UI.Composition.Drawing` (backend-neutral: `IDrawingSession`, `IDrawingFactory`, `ICommandRecorder`, `IRenderRecord`, `IFont`, `IFontProvider`, `IImageEncoderDecoder`, `IGraphicsContext`/`IRenderTarget`/`ISoftwareRenderTarget`, `GlyphRunRenderer`, `FontFallback`) and `src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/*` (the Skia implementation: `SkiaDrawingSession`, `SkiaRenderRecord` = one `SKPicture` per visual, `SkiaFont` = `SKFont` metrics + HarfBuzz at `ShapeScale = 512`, `SkiaImageDecoder` = `sk_codec`). `uno-gfx` should be a port of `Uno.UI.Composition.Drawing`, `uno-gfx-skia` a port of the Skia `Drawing` folder. This makes "no Skia type above the trait" structural, keeps one-upstream-file-to-one-Rust-file, and SPIKE-01 already validated every op.

The three structural risks the planner must handle up front: (1) **WrapGrid in WinUI is an `OrientedVirtualizingPanel` that needs an items host** (2,184-line `WrapGrid_Partial.cpp` using the container generator), which is LAYT-03/Phase 7 territory; VariableSizedWrapGrid is a plain Panel and is portable now. (2) **Expected layout values at 125/150/175% do not exist anywhere** — Uno tests run at scale 1 and WinUI publishes no dxaml tests — so a Uno-driven layout oracle (Wave 0) must produce them. (3) **The render-thread snapshot must be `Send` while the core is `!Send`**: the snapshot must contain only backend render records (`SkPicture` is immutable and atomically refcounted) and plain data, never element/visual objects.

**Primary recommendation:** Port Uno's `Uno.UI.Composition.Drawing` seam as `uno-gfx` and its Skia folder as `uno-gfx-skia` first (Wave 1, parallel with the layout manager), land the headless host immediately after composition (do not leave it to the last plan), and build Wave 0 oracle tooling (layout-metrics oracle at 4 scales, TextBlock-metrics oracle at 2 DPIs, multi-scene uno-capture, Skia fetch) before any panel or TextBlock port.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Layout numerics
- **D-01:** The layout engine computes in **`f32`**, matching WinUI's core (`XFLOAT`/`XSIZEF`, `CUIElement::LayoutRound(XFLOAT)`). The public property types (`Size`, `Rect`, `Thickness` in `uno-types`) stay **`f64`**. Values convert at the property→layout boundary, where WinUI's DXaml→core boundary converts them. — **Reversibility:** costly — every Measure/Arrange signature, `DesiredSize`/`RenderSize` storage, rounding call site and golden layout number depends on it. PITFALLS lists "switch numeric type per layer; regenerate goldens" as the recovery.
- **D-02:** The **WinUI C++ value wins** when sources disagree by a sub-pixel amount. The open-source WinUI repo has no dxaml tests (`src/dxaml/test` has 0 files), so "WinUI value" means the value derived from WinUI's C++ logic in `f32`. When a ported Uno test expects a different number, the Rust test asserts the C++-derived value, and the Uno number goes in `tracking/deviations` with the reason and citations (WinUI file:line, Uno file:line). The pixel diff against Uno then treats those deviations as known exclusions.
- **D-03:** Golden layout tests run at **100, 125, 150 and 175 percent** scale with layout rounding, exactly the success-criterion set. Other scales are added only if a bug shows up there.

#### Win32 host shape
- **D-04:** The desktop host is built on **`winit` 0.30.13**, extending SPIKE-04, including its documented modal-loop `SetTimer` host deviation. `winit` stays confined to one host crate so the planned 0.31 migration stays cheap.
- **D-05:** Surface contexts in Phase 3: **software** (softbuffer plus Skia raster, the same raster path the headless host uses) and **GL** (glutin). **Vulkan is deferred**; APP-03 records it as the open remainder.
- **D-06:** The **Win32 host replays frames on its own host-owned render thread** in Phase 3, as Uno's Win32 host does (`RenderThread`). The UI thread commits a frozen snapshot of the recorded draw lists; the render thread owns the Skia/GL context for its lifetime. The snapshot type must be `Send`, enforced by a compile-time test. The core still creates no thread; only the host does. The owner chose to build this now (after discussion) because desktop needs it eventually and the hand-off contract should be designed while the composition layer is written. — **Reversibility:** costly — the snapshot ownership/hand-off contract shapes the composition layer's commit step and every later phase's visual updates.
- **D-07:** The **headless host stays single-threaded** and replays on the pumping thread, so frames driven by the fake clock are deterministic. The same snapshot shape serves both hosts, and Phase 10's WASM host will also use the single-thread path.

#### Fonts and text determinism
- **D-08:** **Golden tests use committed fonts only**: `OpenSans-Regular.ttf` (already used by `tools/oracles/uno-capture`) plus the SPIKE-05 Noto set in `spikes/s05-text/fonts/` (Sans, Arabic, Devanagari, SC, Thai, Color Emoji; OFL). The Uno capture side and the Rust side load the same font files, goldens reproduce on Windows and Linux CI, and the font is recorded per golden. — **Reversibility:** costly — every committed golden image and text-metric expectation is tied to these font bytes.
- **D-09:** **At runtime, desktop resolves fonts and fallback through `fontique`'s system enumeration**, with Uno's default `FontFamily` "Segoe UI" (`FeatureConfiguration.Font.DefaultTextFontFamily`). Tests inject a font collection made only of committed fonts. WASM's embedded/fetched font path is Phase 10.
- **D-10:** **Custom app fonts via `FontFamily="ms-appx:///...#Name"` are in scope.** They share one `ms-appx:///` resolver with images (LAYT-09).

#### Fidelity test sources
- **D-11:** The "ported upstream tests" for this phase are **Uno's**: `Uno.UI.UnitTests` (e.g. `Windows_UI_XAML_Controls/GridTests/*`) and `Uno.UI.RuntimeTests` (e.g. `Microsoft/UI/Xaml/Controls/Given_Grid*.cs`, `Given_StackPanel*.cs`, `Given_RelativePanel.cs`, `Given_TextBlock*.cs`, image/shape/brush tests), plus the Phase 2 entries marked `awaiting:phase3:host`. No public WinUI tests exist for these areas.
- **D-12:** Uno tests that build their tree from **XAML markup are translated to trees built in Rust code**, with the same asserts and a citation of the original `.cs`/`.xaml` lines. They are not deferred to Phase 6. Tests that depend on Phase 4+ features (styles, templates, binding, input) get `awaiting:<phase>:<reason>` per the tracker rules.
- **D-13:** The **composition layer exposes the public WinUI types**: `Compositor`, `Visual`, `ContainerVisual`, `SpriteVisual`, `ShapeVisual` and `CompositionBrush` with its subclasses, following Uno's `Microsoft.UI.Composition` surface. They go in the API model with `ids.lock` IDs, and `ElementCompositionPreview.GetElementVisual` works. — **Reversibility:** one-way — IDs in the append-only `ids.lock` and the generated C ABI surface become a published contract for the milestone-two C# projection.
- **D-14:** **Golden image scenes are captured from Uno via `tools/oracles/uno-capture`**. There is one small scene per plan area (panels, transforms/clips, brushes, shapes, images, text) at 100% and 150%, plus success criterion 3's combined scene. All go through the Phase 1 image-diff harness and tolerance policy (Phase 1 D-11/D-12).

#### Dependencies
- **D-15:** The Phase 3 dependency set is **approved as a set**: `fontique` 0.14, `winit` 0.30.13, `glutin` 0.32.3 + `glutin-winit` 0.5, `raw-window-handle` 0.6, `softbuffer` 0.4.8. `winit`, `glutin*` and `softbuffer` are allowed in host crates only. **Image decoding (PNG/JPEG/WebP/GIF) uses libSkiaSharp's `sk_codec`** through `uno-skia-sys`, so no image crate is added. Anything else is Claude's discretion under Phase 1 D-15 and gets recorded in the phase report.

#### Carried forward (not re-decided)
- **D-16 [informational]:** Skia goes through the libSkiaSharp C API in `uno-skia-sys` (ADR 0001). No Skia type appears above the `uno-gfx` trait, and one Skia and one shaper are linked.
- **D-17 [informational]:** Shaping uses `harfrust`, line breaking and segmentation use ICU4X, and bidi uses `unicode-bidi` with ICU4X property data (ADR 0004, SPIKE-05). The text engine ports Uno's `UnicodeText` onto these; Parley is an oracle only (STACK.md).
- **D-18 [informational]:** Paint records first and replays later (ARCHITECTURE.md decision 8). The core never creates a thread, blocks, owns a loop or reads the clock; hosts drive it through `uno-host`'s pump contract.
- **D-19 [informational]:** WinUI pin `winui3/release/1.6-stable` `14364e6c`, with Uno `2644c82a6f` as guide and pixel reference. Deviations get logged with citations (Phase 2 D-13, SPIKE-REPORT "Source-of-truth precedence").
- **D-20 [informational]:** Once `apps/hello` draws, re-measure and record the size budget per `size-budget.toml`'s rule (PROJECT.md Key Decisions, STATE.md blocker).

### Claude's Discretion
- Frame-pacing source on Win32 (GL swap interval / DWM flush / `winit` redraw) and GL loader details.
- Crate boundaries and names within ARCHITECTURE.md's structure (`uno-layout` or in `uno-element`, `uno-composition`, `uno-gfx`, `uno-gfx-skia`, `uno-text`, `uno-imaging`, host crates).
- Damage-tracking granularity and the layout-cycle guard limit (follow WinUI's C++ value).
- The exact list of Uno test files ported per plan, chosen by plan area.

### Deferred Ideas (OUT OF SCOPE)
- Vulkan surface context on Win32 (APP-03 remainder), in a later host plan.
- Scales beyond 100/125/150/175%, added only if a bug appears.
- WASM embedded/fetched fonts, in Phase 10.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| LAYT-01 | Measure/Arrange two-pass layout with overrides, LayoutUpdated, invalidation, layout-cycle guard, UseLayoutRounding, margin/alignment/min/max | `CLayoutManager::UpdateLayout` loop and `MaxLayoutIterations = 250` read at pin; `LayoutRoundHelper` read (f64 inside, f32 out); ClassVTable slot gap identified; Pattern 1, Pitfalls 1-3 |
| LAYT-02 | Core panels (Grid, StackPanel, Canvas, Border, RelativePanel, WrapGrid/VariableSizedWrapGrid, Viewbox, ContentPresenter, ItemsPresenter, ScrollContentPresenter) | Upstream file map (core/core/elements/*.cpp, components/relativepanel, dxaml/lib/VariableSizedWrapGrid_*); WrapGrid scope finding (Open Question 1); Uno test inventory with counts |
| LAYT-06 | RenderTransform, origin, CompositeTransform, Clip, Opacity, FlowDirection mirroring, CornerRadius clipping | components/transforms, Uno Visual.skia.cs (clip/opacity/transform at visual level), `ClipRoundRect` in the drawing seam |
| LAYT-07 | Shapes and geometry, StreamGeometry parser, stroke styles | `uno-types::geometry::parse_geometry` already ports `CPathGeometry::ParseGeometry` — reuse; Uno ShapeVisual/CompositionSpriteShape |
| LAYT-08 | Brushes Solid/Linear/Radial/Image, XamlCompositionBrushBase, live ThemeResource brushes | `IDrawingFactory.CreateLinearGradientShader/CreateRadialGradientShader`; brush→owner invalidation pattern; ThemeResource half is Phase 4 (awaiting) |
| LAYT-09 | Image, BitmapImage, ImageBrush, Stretch, PNG/JPEG/WebP/GIF, ms-appx:///, DPI qualifiers | `IImageEncoderDecoder` + `SkiaImageDecoder` (sk_codec, verified in SPIKE-01 run.ps1); one ms-appx resolver shared with fonts (D-10); decode-bomb guard |
| LAYT-10 | RasterizationScale, XamlRoot, window size changes, high-DPI snapping | `RootScale::GetRasterizationScaleForElement` drives `LayoutRound`; XamlRoot in model (id 924, `RasterizationScale` f64 read-only); ContentRoot extension |
| REND-01 | Composition layer: Visual, ContainerVisual, SpriteVisual, ShapeVisual, brushes, clips, transforms, damage tracking | Uno `Uno.UI.Composition/Composition/*.skia.cs` sizes; composition types absent from model (need overrides add_type); damage = `Visual.Damage.skia.cs` + `DamageRegion.skia.cs` |
| REND-02 | Skia backend behind narrow trait, one Skia instance | Port `Uno.UI.Composition.Drawing` → `uno-gfx`; `.Skia/.../Drawing` → `uno-gfx-skia`; skia-gate check |
| REND-03 | Text layout/rendering: shaping, bidi, line breaking, fallback, inlines, trimming, wrapping, MaxLines, line height, scaling | Uno `UnicodeText.cs` (3,247) + `.ICU.cs` (607) + `.ShapedText.cs` (653); metrics from `sk_font` (not read-fonts) to match Uno; `ShapeScale = 512` |
| APP-03 | Skia surface hosting on Win32: GL/software contexts, frame pacing, render thread | Uno `Win32WindowWrapper.RenderThread.cs` + `Win32RenderPacer.cs` read; DwmFlush for software, swap interval for GL; SPIKE-04 SetTimer |
| APP-04 | Headless host with real renderer, image comparison without a display | Raster `sk_surface` path (SPIKE-01), fake clock through `Dispatcher::pump(now_ns)`, candidate PNG → `cargo xtask image-diff --all` |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

- Rust only (C# only in tools/oracles and the milestone-two projection). [CITED: .claude/CLAUDE.md]
- WinUI 3 C++ is source of truth; Uno C# guides behaviour; **one upstream file to one Rust file**; upstream tests ported with the code; **no `todo!()`/`unimplemented!()`** (workspace clippy denies them; `cargo xtask stub-gate`). [CITED: .claude/CLAUDE.md; VERIFIED: Cargo.toml `[workspace.lints.clippy]` todo/unimplemented = "deny"]
- Platform order: Skia Desktop first. WASM is Phase 10.
- FerroUI is reference only (method, not code/object model).
- Binary-size rules from the first file: no per-type startup registration, thin generics over one non-generic core, **function pointers over stored closures**, one type-erased observer, optional subsystems behind Cargo features.
- No new dependencies without asking (Phase 3 set pre-approved as D-15; anything else is discretionary under Phase 1 D-15 and must be recorded in the phase report).
- Conventional Commits; no push/PR without asking; "done" = builds and relevant tests pass, results shown.
- GSD workflow: executors work in worktrees `X:\src\uno-rust-wt\NN-NN` on `phase1/NN-NN`-style branches; orchestrator merges.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi` and the Skia FFI crates. [CITED: 03-CONTEXT.md code_context]
- No `RefCell` borrow held across a callback (ADR 0003). Generated outputs checked in and drift-checked; new public types get `ids.lock` IDs append-only.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Measure/Arrange, layout queue, rounding, cycle guard | Core: `uno-layout` (or module in `uno-element`) | `uno-element` vtables | WinUI `CLayoutManager` + `CUIElement::Measure/Arrange`; synchronous on UI thread |
| Panels (Grid, StackPanel, ...) | Core: `uno-element` (panel modules) | — | Each panel is a class with `MeasureOverride`/`ArrangeOverride` vtable slots |
| Visual tree, visual sync, damage, commit snapshot | Core: `uno-composition` | `uno-gfx` (records) | Uno `Uno.UI.Composition`; elements push props into visuals after layout |
| Drawing seam (session, recorder, render record, font, image, shader) | `uno-gfx` (trait, backend-neutral) | — | Port of `Uno.UI.Composition.Drawing`; nothing above sees Skia |
| Skia implementation | `uno-gfx-skia` (+ `uno-skia-sys`) | — | Port of `Uno.UI.Composition.Skia/.../Drawing`; all `unsafe` here |
| Text segmentation/shaping/bidi/layout | Core: `uno-text` | `uno-gfx` (`Font` metrics + glyph draw) | Port of `UnicodeText*`; metrics from the backend font so they match Uno |
| Image decode + `ms-appx:///` resolution | `uno-imaging` | `uno-gfx` (`ImageEncoderDecoder`), host (asset root) | Decode is a backend op (`sk_codec`); path resolution is a host-supplied root |
| Event loop, window, GPU context, frame pacing, render thread | Host: `uno-host-win32` | `uno-host` (contract) | Core never owns a loop/thread/clock (D-18) |
| Deterministic frames, raster target, golden output | Host: `uno-host-headless` | `tools/xtask image-diff` | Single-threaded replay on pumping thread (D-07) |
| Font enumeration/fallback on desktop | `uno-text` font source (feature-gated `fontique/system`) | test-injected collection | D-09; keep `windows` 0.62 / fontconfig out of WASM and test builds |

## Standard Stack

### Core (all pre-approved by D-15 or already in Phase 1/2)
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `uno-skia-sys` (in-repo) | libSkiaSharp 4.159.0, mono/skia `b2cfee47` | Raw `sk_*`/`gr_*` FFI, dynamic (desktop) | ADR 0001, SPIKE-01 GO [VERIFIED: SPIKE-REPORT.md row SPIKE-01] |
| `harfrust` | =0.16.2 | Shaping | SPIKE-05: 40/40 exact vs HarfBuzz 15.0.0.1 [VERIFIED: spikes/s05-text/README.md] |
| `icu_segmenter`, `icu_properties` (`unicode_bidi`), `icu_locale` | =2.4.0 | Line/word/grapheme breaks, bidi class data | SPIKE-05 [VERIFIED: spikes/s05-text/Cargo.toml] |
| `unicode-bidi` | =0.3.18 | UAX #9 | ADR 0004 [VERIFIED: docs/adr/0004-bidi-source.md listed; s05 Cargo.toml] |
| `fontique` | =0.14.0 (latest, 2026-12-02) | System font enumeration + fallback (desktop) | D-09; read-fonts ^0.47 shared with harfrust → one font parser [VERIFIED: crates.io API deps] |
| `winit` | =0.30.13 (newest stable; 0.31.0-beta.5 exists) | Win32 window + event loop (host only) | D-04, SPIKE-04 [VERIFIED: crates.io API] |
| `softbuffer` | =0.4.8 | Software present (host only) | D-05, SPIKE-04 [VERIFIED: crates.io API] |
| `glutin` + `glutin-winit` | =0.32.3 + =0.5.0 | WGL GL context (host only) | D-05; glutin-winit 0.5.0 requires `winit ^0.30.0` — compatible [VERIFIED: crates.io API deps] |
| `raw-window-handle` | =0.6.2 | Handle vocabulary between winit/glutin/softbuffer | D-15 [VERIFIED: crates.io API] |
| `windows-sys` | =0.101.0 (host only) | `SetTimer` (SPIKE-04), `DwmFlush` | Already used by SPIKE-04 [VERIFIED: spikes/s04-winit-pump/Cargo.toml] |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `slotmap`, `smallvec`, `bitflags` | workspace pins | Existing | Already workspace deps |
| `png` | 0.18.1 | Candidate PNG encode in headless tests / xtask | Tool/test only (already approved discretionary, Phase 1). Prefer `sk_image` PNG encode through `uno-gfx-skia` in the headless host so core tests don't add it |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Per-visual Skia picture (`SkiaRenderRecord`) | Uno's backend-neutral `CommandList` (`CommandListRetainedSession.cs`) | Neutral list is testable without Skia but replays slower and Uno's Skia path does not use it; port only if a draw-list unit test needs it |
| `skrifa`/read-fonts metrics | `sk_font_get_metrics` via the backend `Font` | Uno uses `SKFont.Metrics` (`SkiaFont.cs:35`); a different metrics source will change TextBlock heights. Use the backend |
| WrapGrid full port | VariableSizedWrapGrid now, WrapGrid in Phase 7 | See Open Question 1 |

**Installation (Cargo, exact pins, host crates only for windowing):**
```toml
# workspace Cargo.toml [workspace.dependencies] additions
harfrust = "=0.16.2"
icu_segmenter = "=2.4.0"
icu_properties = { version = "=2.4.0", features = ["unicode_bidi"] }
icu_locale = "=2.4.0"
unicode-bidi = "=0.3.18"
fontique = { version = "=0.14.0", default-features = false, features = ["std"] }  # enable "system" only in the desktop font-source feature
winit = "=0.30.13"
softbuffer = "=0.4.8"
glutin = "=0.32.3"
glutin-winit = "=0.5.0"
raw-window-handle = "=0.6.2"
```

## Package Legitimacy Audit

Ecosystem: crates. Seam: `gsd-tools query package-legitimacy check --ecosystem crates`.

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| fontique | crates.io | since 2024-05 | ~549k/wk | github.com/linebender/parley | OK | Approved (D-15) |
| winit | crates.io | since 2016 | ~1.7M/wk | github.com/rust-windowing/winit | OK | Approved (D-15) |
| glutin | crates.io | since 2014 | ~1.1M/wk | github.com/rust-windowing/glutin | OK | Approved (D-15) |
| glutin-winit | crates.io | since 2022 | ~1.0M/wk | github.com/rust-windowing/glutin | OK | Approved (D-15) |
| raw-window-handle | crates.io | since 2019 | ~4.7M/wk | github.com/rust-windowing/raw-window-handle | OK | Approved (D-15) |
| softbuffer | crates.io | since 2022 | ~1.5M/wk | github.com/rust-windowing/softbuffer | OK | Approved (D-15) |
| harfrust | crates.io | — | — | github.com/harfbuzz/harfrust | OK | Approved (Phase 1) |
| icu_segmenter / icu_properties | crates.io | — | — | unicode-org/icu4x | OK | Approved (Phase 1) |
| unicode-bidi | crates.io | — | — | servo/unicode-bidi | OK | Approved (Phase 1) |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none
Crates have no postinstall; `build.rs` of `yeslogic-fontconfig-sys` (pulled by `fontique/system` on Linux) links fontconfig — use `fontique/fontconfig-dlopen` on Linux to avoid a link-time system dependency [VERIFIED: crates.io fontique 0.14.0 features].

## Architecture Patterns

### System Architecture Diagram

```
 host loop (winit on Win32 | test loop in headless)
   │ now_ns (host clock or fake clock)
   ▼
 uno-host Dispatcher::pump(now_ns) ── posted work, timers (Loaded/Unloaded, GIF frames, app timers)
   │ request_frame() ──► host schedules a frame (winit request_redraw | test calls frame())
   ▼
 core frame(now_ns)  [UI thread, core]
   ├─ LayoutManager::update_layout(root, window size)  (≤250 iterations, AG_E_LAYOUT_CYCLE on underflow)
   │     Measure → Arrange (f32, LayoutRound by RasterizationScale) → SizeChanged → LayoutUpdated
   ├─ visual sync: dirty elements push offset/size/clip/transform/opacity/brush into Visuals
   ├─ record: dirty visuals re-record via uno-gfx Recorder → RenderRecord (SkPicture in Skia backend)
   │     text: uno-text layout → glyph runs → DrawGlyphRun;  shapes → geometry → DrawPath
   ├─ damage: per-visual damage rects (Visual.Damage)
   └─ commit: FrameSnapshot { flattened visual list: matrix, clip, opacity, Arc<RenderRecord> ; damage } : Send
         │
         ├── headless (D-07): replay on same thread → raster sk_surface → PNG → xtask image-diff
         └── Win32 (D-06): hand to render thread (Mutex<Option<Snapshot>> + signal)
                 render thread owns GL ctx (glutin) or softbuffer surface
                 replay → present (SwapBuffers w/ swap interval | softbuffer present + DwmFlush pacing)
                 → EventLoopProxy "presented" → UI thread may produce next frame (1 frame in flight)
```

### Recommended Project Structure
```
crates/
├── uno-layout/         # LayoutManager, layout_storage, layout_round (or modules in uno-element — see Pitfall 6)
├── uno-element/        # + grid.rs, stack_panel.rs, border.rs, relative_panel/, variable_sized_wrap_grid.rs, viewbox.rs,
│                       #   content_presenter.rs, shapes/, image.rs, text_block.rs (one file per upstream class)
├── uno-composition/    # compositor.rs, visual.rs, container_visual.rs, sprite_visual.rs, shape_visual.rs,
│                       #   composition_*_brush.rs, damage_region.rs, frame_snapshot.rs
├── uno-gfx/            # port of src/Uno.UI.Composition.Drawing (traits + neutral types), forbid(unsafe)
├── uno-gfx-skia/       # port of src/Uno.UI.Composition.Skia/Composition/Uno/Drawing (unsafe allowed)
├── uno-skia-sys/       # joins the workspace this phase (remove from `exclude`)
├── uno-text/           # unicode_text.rs, unicode_text_icu.rs (→ ICU4X), unicode_text_shaped_text.rs, font_source.rs
├── uno-imaging/        # bitmap_image.rs, image_source.rs, ms_appx resolver
├── uno-host-headless/  # fake clock, raster target, PNG out
└── uno-host-win32/     # winit + glutin + softbuffer + windows-sys; render_thread.rs, render_pacer.rs
```

### Pattern 1: Layout overrides as ClassVTable slots (f32 core)
**What:** Add `measure_override` / `arrange_override` (and later a paint/record slot) to `uno_props::ClassVTable`, typed with an internal f32 size (`XSIZEF` equivalent). Core panels fill them; a foreign (C ABI) subclass trampoline converts f32↔f64 at the boundary, as WinUI's DXaml→core boundary does (D-01).
**When:** 03-01, before any panel.
**Cost:** ClassVTable is a struct literal in ~28-40 places (`grep "ClassVTable {"` = 40 hits, `for_each_child:` = 28) — every static vtable must gain the new fields. [VERIFIED: grep this session]
**Why vtable not trait objects:** ARCHITECTURE §1 example already shows `measure_override`/`arrange_override` in `ClassVTable`; §7.7 rule 2 "every overridable member is a vtable slot". Uno tests (e.g. `Given_GridLayouting.View`) subclass `FrameworkElement` with custom `MeasureOverride` — the Rust test defines a static vtable with its own slot. [VERIFIED: Given_GridLayouting.cs read at uno@2644c82a6f]

### Pattern 2: Layout rounding exactly as WinUI
```rust
// Port of winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:4759-4794
// and components/math/inlined.cpp XcpRound = XcpFloor(x + 0.5).
fn layout_round_helper(value: f32, scale: f32, op: fn(f64) -> f64) -> f32 {
    if !value.is_finite() { return value; }
    let v = value as f64;
    let s = scale as f64;
    let r = if s != 1.0 { op(v * s) / s } else { op(v) };
    r as f32
}
fn xcp_round(x: f64) -> f64 { (x + 0.5).floor() }   // NOT f64::round (half away from zero) — differs at -n.5
```
Verified facts: `LayoutRoundHelper` computes in `double` and returns `static_cast<float>` (uielement.cpp:4767-4788); `Arrange` rounds `finalRect.X/Y/Width/Height` when `GetUseLayoutRounding()` (uielement.cpp:4245-4251); scale comes from `RootScale::GetRasterizationScaleForElement(this)` (uielement.cpp:4811-4820). Uno's copy uses the same `Math.Floor(x + 0.5)` and comments that `Math.Round` would put a slot at 28.5 one pixel off. [VERIFIED: uielement.cpp read via `git show 14364e6c`; Uno UIElement.cs:1355-1395 read via `git show 2644c82a6f`]
Consequence for D-02: because WinUI rounds in f64 then casts to f32, **a Uno f64 rounded value cast to f32 equals WinUI's** whenever the inputs agree; divergence comes only from unrounded f32 arithmetic (Grid star distribution, alignment centring). Assert layout numbers as `f32` with exact equality and log mismatches as deviations.

### Pattern 3: Cycle guard = WinUI's iteration budget
`CLayoutManager::UpdateLayout` runs `while (count--)` with `count = MaxLayoutIterations`; order inside one iteration: Measure pass if root requires measure → else Arrange pass → else EffectiveViewport pass → else raise SizeChanged queue, `continue` if layout re-dirtied, raise LayoutUpdated, `break` if clean; when `count` underflows it reports `AG_E_LAYOUT_CYCLE` and clears the SizeChanged queue. `CUIElement::Measure` and `Arrange` each also loop up to `MaxLayoutIterations`. Re-entrancy guard: returns early if `m_isInUpdateLayout || m_cMeasuresOnStack != 0 || m_cArrangesOnStack != 0`. [VERIFIED: LayoutManager.cpp:226-488, uielement.cpp:3909-3959, 4221-4269 at 14364e6c]

Verbatim constants:
- `static const XUINT32 MaxLayoutIterations = 250;` and `static constexpr const unsigned int WarningLayoutIterations = 8;` [VERIFIED: src/dxaml/xcp/core/inc/LayoutManager.h:151,154 @14364e6c]
- `internal const int MaxLayoutIterations = 250;` [VERIFIED: uno src/Uno.UI/UI/Xaml/UIElement.cs:850 @2644c82a6f]
- `typedef float XFLOAT;` [VERIFIED: src/dxaml/xcp/inc/minxcptypes.h:39 @14364e6c]

Recommendation: the Rust guard returns a `LayoutError::Cycle` (no panic, no hang); the success-criterion test is a `LayoutUpdated`/`SizeChanged` handler that calls `invalidate_measure` every time and asserts `update_layout` returns the cycle error after exactly 250 iterations.

### Pattern 4: Port Uno's drawing seam as `uno-gfx`
Uno `src/Uno.UI.Composition.Drawing/IDrawingSession.cs` members (verbatim names): `TotalMatrix`, `SetMatrix`, `Concat`, `Translate`, `Scale`, `Save`, `SaveCount`, `Restore`, `RestoreToCount`, `SaveLayer()`, `SaveLayer(IColorFilter)`, `SaveLayerMask`, `SaveLayer(IEffectFilter)`, `ClipRect`, `ClipRoundRect`, `ClipPath`, `Clear`, `DrawRect(color|shader)`, `DrawRoundedRect`, `DrawRoundedRectBorder`, `DrawPath`, `DrawPaths`, `DrawGlyphRun`, `StrokeGlyphRun`, `DrawShadow`, `StrokePath`, `DrawLine`, `DrawImage`, `DrawImageTiled`, `DrawImageNineSlice`, `DrawEffectBackdrop`. `ICommandRecorder : IDrawingSession { IRenderRecord Finish(); }`. `IRenderRecord { void Replay(IDrawingSession into); }`. `IDrawingFactory` has `CreateLinearGradientShader`, `CreateRadialGradientShader`, `CreateTexture`, `CreateRecording`, `CreateTintColorFilter`, `CreateColorMatrixColorFilter`, `CreateEffectFilter`, `CreateDropShadowFilter`, `RenderOffscreen`, `SnapshotAsync`, and `IDrawingFactory<TTarget>.BeginPresent(target, damage)`. [VERIFIED: files read via `git show 2644c82a6f:src/Uno.UI.Composition.Drawing/*.cs`]

Rust shape (binary-size rules: object-safe traits, one dyn per backend, no generics fan-out):
```rust
// uno-gfx (forbid(unsafe_code)); port of IDrawingSession.cs / ICommandRecorder.cs / IRenderRecord.cs
pub trait DrawingSession { fn save(&mut self) -> i32; fn clip_round_rect(&mut self, r: &RoundRect, op: ClipOp); fn draw_glyph_run(&mut self, font: &dyn Font, glyphs: &[u16], pos: &[[f32;2]], baseline_y: f32, color: Color); /* ... */ }
pub trait CommandRecorder: DrawingSession { fn finish(self: Box<Self>) -> Arc<dyn RenderRecord>; }
pub trait RenderRecord: Send + Sync { fn replay(&self, into: &mut dyn DrawingSession); }
```
`RenderRecord: Send + Sync` is what makes the D-06 snapshot `Send`: Skia's `SkPicture` is immutable after `finish_recording` and uses atomic refcounting, the same object Uno hands to its render thread (`SkiaRenderRecord` wraps `sk_picture`; replay = `sk_canvas_draw_picture`). [VERIFIED: SkiaRenderRecord.cs read; ASSUMED: SkPicture thread-safety is Skia's documented contract, not re-checked this session]

### Pattern 5: Frame snapshot = data only
```rust
pub struct FrameSnapshot {               // must be Send; compile-time test: fn _assert<T: Send>() {} _assert::<FrameSnapshot>();
    pub items: Vec<SnapshotItem>,        // depth-first, pre-flattened
    pub damage: Vec<RectF>,
    pub size_px: (u32, u32),
    pub scale: f32,
}
pub enum SnapshotItem { Push { matrix: [f32;16], clip: Option<Clip>, opacity: f32 }, Record(Arc<dyn RenderRecord>), Pop }
```
No `Strong<DependencyObject>`, no `Rc`, no visual handles inside. Fonts/images are referenced only through render records (already baked) — the render thread never resolves a font or decodes an image. Never `unsafe impl Send` on a UI type (PITFALLS 11).

### Pattern 6: Text metrics and shaping like Uno
- Shape with harfrust at a fixed scale of 512 units and scale the output to the font size, as Uno does: `internal const int ShapeScale = 512;` and `font.SetScale(ShapeScale, ShapeScale);` [VERIFIED: SkiaFontFace.cs:25,57 @2644c82a6f].
- Ascent/descent come from `SKFont.Metrics` (`_metrics = font.Metrics; Ascent => _metrics.Ascent`) [VERIFIED: SkiaFont.cs:35,42,44 @2644c82a6f] → in Rust from `sk_font_get_metrics` through a `uno-gfx` `Font` trait (port of `IFont.cs`), not from skrifa.
- Feed UTF-16 to harfrust so clusters match HarfBuzz/C# indices (SPIKE-05 finding A5). [VERIFIED: spikes/s05-text/README.md]
- Glyph drawing: Uno's Skia session draws runs as `SKTextBlob` (`AddPositionedRun` then `DrawText(blob, 0, baselineY, paint)`), falling back to `GlyphRunRenderer` (outlines/COLR/raster) only for non-Skia fonts. [VERIFIED: SkiaDrawingSession.cs:172-209]

### Anti-Patterns to Avoid
- **Layout in f64 "for convenience" and casting at the end** — breaks D-01; star/centring arithmetic diverges by ulps from WinUI.
- **`f64::round` for layout rounding** — WinUI is `floor(x + 0.5)`.
- **Reading fonts' metrics with skrifa while Skia draws** — height mismatch vs Uno (PITFALLS 10 warning: "text measured by one shaper and drawn by another").
- **Snapshot holding visuals or elements** — forces `unsafe impl Send`.
- **GPU objects in visuals** — PITFALLS 11; keep `gr_direct_context` and GPU images on the render thread only.
- **Leaving the headless host to the last plan** — every golden test in 03-02..03-09 needs it.
- **Using `pump_app_events`/`run_app_on_demand`** — excluded by STACK "What NOT to use".

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Path mini-language | new parser | `uno_types::geometry::parse_geometry` (ports `CPathGeometry::ParseGeometry`) | Already ported and tested in Phase 2 [VERIFIED: crates/uno-types/src/geometry.rs header] |
| Image decode PNG/JPEG/WebP/GIF | `image`/`png` crates in core | `sk_codec_*` via `uno-gfx-skia` | D-15; SPIKE-01 run.ps1 already decodes with `sk_codec` |
| Shaping | own OpenType | `harfrust` | SPIKE-05 |
| Bidi, line break, grapheme | own tables | `unicode-bidi` + ICU4X | ADR 0004 |
| Font enumeration/fallback | registry scan / DWrite FFI | `fontique` (`system` feature) | D-09 |
| GL context / WGL | raw WGL | `glutin` + `glutin-winit` | D-15 |
| Software present | BitBlt by hand | `softbuffer` | D-15, SPIKE-04 |
| Image diff | new comparer | `cargo xtask image-diff` (`tools/xtask/src/image_diff.rs`, policy T=4 F=0.0001) | TOOL-06 frozen policy [VERIFIED: image-diff-policy.toml] |
| Modal-loop pumping | paint piggyback | SPIKE-04 `SetTimer(NULL, ...)` from `next_wake` | measured cheapest passing workaround [VERIFIED: spikes/s04-winit-pump/README.md] |
| Drawing seam design | invent a canvas trait | port `Uno.UI.Composition.Drawing` | already narrow, already Skia-validated |

**Key insight:** almost every subsystem here has either a Phase 1 spike to graduate or a Uno file that already solves the abstraction. The new code is the port itself plus oracles.

## Common Pitfalls

### Pitfall 1: No expected values at 125/150/175%
**What goes wrong:** Uno tests assert numbers at scale 1 (they call `Measure` on detached elements); WinUI ships no dxaml tests. Teams then "derive" expectations from the Rust code itself.
**How to avoid:** Wave 0 layout oracle: extend `tools/oracles/uno-capture` (or a sibling `layout-oracle`) to build each ported test tree in Uno headless at scales 1.0/1.25/1.5/1.75 and dump `DesiredSize`, `LayoutSlot`, `ActualOffset`, `RenderSize` to committed JSON. Rust tests compare as f32; disagreements become `tracking/deviations/03-xx-*.md` entries per D-02.
**Warning signs:** a test file with literals at 1.25 but no oracle JSON.

### Pitfall 2: WrapGrid is not a plain panel
WinUI: `runtimeclass WrapGrid : Microsoft.UI.Xaml.Controls.Primitives.OrientedVirtualizingPanel` (controls.idl:2191-2192) with 2,184-line `WrapGrid_Partial.cpp` driven by `GetItemsHostValidatedTick()`/container generation; VariableSizedWrapGrid is `: Microsoft.UI.Xaml.Controls.Panel` (controls.idl:2265-2266). Uno only ports `WrapGrid.ComputeAlignmentOffsets`. [VERIFIED: `git show 14364e6c` idl + WrapGrid_Partial.cpp grep; Uno WrapGrid.partial.mux.cs]
**How to avoid:** Treat WrapGrid as LAYT-03 (Phase 7) and port VariableSizedWrapGrid + the shared alignment helper now. Needs owner confirmation because success criterion 1 names WrapGrid (Open Question 1).

### Pitfall 3: Template-dependent presenters
ItemsPresenter and ScrollContentPresenter only make sense inside ItemsControl/ScrollViewer templates (Phase 4/7); ContentPresenter without templates works with UIElement content. Port their layout math where it is self-contained; their template-dependent tests get `awaiting:phase4:templates` / `awaiting:phase7:controls`.

### Pitfall 4: Text metrics source and font manager path
Uno creates typefaces through SkiaSharp (`SKTypeface.FromStream` → Skia's default font manager: DirectWrite on Windows, FreeType/fontconfig on Linux). Glyph rasterization therefore differs per OS. If Rust creates typefaces differently (e.g. a custom-data font manager), Windows pixels drift from Uno's goldens. [ASSUMED: Skia's platform font-manager behaviour; not re-checked this session]
**How to avoid:** create typefaces with the same C API path SkiaSharp's `FromStream`/`FromData` uses; keep Linux goldens informational (current CI policy) until cross-OS is measured.

### Pitfall 5: Two Windows binding stacks and two libloadings
`fontique/system` pulls `windows ^0.62.2`; `glutin` pulls `windows-sys ^0.52` and `libloading ^0.8`; `softbuffer` `windows-sys ^0.61.2`; SPIKE-04 lockfile already has windows-sys 0.52/0.59/0.61/0.101; `uno-skia-sys` pins `libloading =0.9.1`. [VERIFIED: crates.io dependency API; spikes/s04-winit-pump/Cargo.lock]
**How to avoid:** host-only crates may carry these; keep `fontique` `system` behind a Cargo feature enabled by the desktop app/host, not by `uno-text` defaults, so `apps/hello` size and WASM stay clean. Record the duplicate-crate count in the phase report.

### Pitfall 6: Layering when ClassVTable grows
`uno-props` (below `uno-element`) owns `ClassVTable`. Layout slot types must live in `uno-types` (an internal f32 `SizeF`/`RectF`), or a cycle appears. ARCHITECTURE lists `uno-layout` as a separate crate; if layout needs `uno-element` tree walks and `uno-element` needs layout for `Measure` calls, put the layout manager inside `uno-element` (module) or make `uno-layout` depend on `uno-element` and keep panels in a crate above it. Decide in 03-01; do not let 03-02 discover it.

### Pitfall 7: GL on CI and GL-vs-raster pixels
GitHub Windows runners have no hardware GL ≥3 (only the basic render driver) [ASSUMED]. Ganesh GL antialiasing also differs from raster. **How to avoid:** criterion 3's "identical in headless and live Win32" is gated on the Win32 **software** context (same raster path); the GL path gets a local/manual capture with a measured tolerance recorded in the phase report.

### Pitfall 8: Render-thread races on resize
UI thread gets `Resized`; render thread owns the surface. Pass the target size inside the snapshot and resize the surface on the render thread before replay; never call softbuffer/glutin resize from the UI thread. One frame in flight: the render thread posts `Presented` through the `EventLoopProxy` before the UI thread commits the next snapshot (Uno: `_shouldEnqueueRenderOnNextNativePlatformFrameRequested`). [VERIFIED: Uno CompositionTarget.RenderScheduling.cs read]

### Pitfall 9: The core reading a clock through GIF animation or `CompositionTarget.Rendering`
Animated GIF frames and frame events must take time from `pump(now_ns)`/`frame(now_ns)`; a `std::time::Instant` in core breaks D-18 and determinism. Add a CI grep gate (`Instant::now|SystemTime|thread::spawn|sleep` forbidden in core crates).

### Pitfall 10: Live brush invalidation
"Changing a brush color repaints its owners without a tree rebuild": brushes are shared DOs; WinUI/Uno keep a brush→owners link and mark owners' visuals dirty (re-record only). The existing `SolidColorBrush` in `uno-props` has no owner notification yet. Use the existing one-type-erased-observer (`RegisterPropertyChangedCallback` list) — no per-brush closure vectors.

### Pitfall 11: Composition objects are not DependencyObjects
The model has no `Microsoft.UI.Composition.Visual/Compositor/...` type definitions (only references: `CompositionBrush` ×3, `Compositor` ×2, `Visual` ×3) and the ABI handle table stores only `Strong<DependencyObject>` (`crates/uno-capi/src/handles.rs:27`). [VERIFIED: grep of api/model/uno-api.json and handles.rs this session]
**How to avoid:** add composition types through `api/sources/overrides.json` `add_type` patches (each with a `reason` citing Uno's `src/Uno.UI.Composition/Generated/3.0.0.0/Microsoft.UI.Composition/*.cs`) and either (a) allocate composition objects with the same intrusive header (type index + class vtable + class_data, no DP use) so the one handle table serves them, or (b) generalize `HandleEntry`. (a) is smaller; this is the D-13 one-way decision, so the planner should make it explicit in 03-04.

## Code Examples

### Headless host frame with a fake clock
```rust
// uno-host-headless: single-threaded (D-07). Sketch; names are recommendations.
let mut clock_ns = 0u64;
let mut host = HeadlessHost::new(width_px, height_px, scale /* 1.0|1.25|1.5|1.75 */, fonts::committed());
host.set_content(root);
loop {
    let r = host.dispatcher().pump(clock_ns);
    let snap = host.frame(clock_ns);           // layout -> sync -> record -> commit
    host.replay_raster(&snap);                 // same thread
    if !r.needs_frame && host.is_layout_clean() { break; }
    clock_ns += 16_666_667;                    // fake clock, never Instant::now()
}
host.write_png("target/golden-candidates/panels-150.png")?;
```

### Win32 pacing (render thread)
```rust
// software: present then DwmFlush (Uno Win32RenderPacer: DwmFlush, degrade to timer after 3 consecutive failures)
// GL: surface.set_swap_interval(&ctx, SwapInterval::Wait(NonZeroU32::new(1).unwrap())) and swap_buffers blocks on vsync
```
Uno's pacer constant: `private const int DwmFlushFailureThreshold = 3;` [VERIFIED: src/Uno.UI.Runtime.Win32/Rendering/Win32RenderPacer.cs @2644c82a6f, read via git show]

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Uno managed `SKPaint`/`SKCanvas` calls spread through composition | Backend-neutral `Uno.UI.Composition.Drawing` seam with Skia as one provider | present at uno@2644c82a6f | Port the seam, not scattered Skia calls |
| `rustybuzz` | `harfrust` | 2025-26 | Already chosen |
| winit 0.30 | 0.31 beta (EventLoopProvider, safe_area) | beta.5 2026-12-08 | Stay on 0.30.13 (D-04), keep winit in one crate |

**Deprecated/outdated:** Uno's pre-m88 SkSL effects (Contrast/LinearTransfer/GammaTransfer/CrossFade) fail on m158/m159 — do not port them as working features; reproduce Uno's null-effect behaviour or log a deviation (SPIKE-01 finding 4).

## Runtime State Inventory

Not a rename/refactor phase. One migration-like item: `crates/uno-skia-sys` moves from a standalone workspace into the root workspace (`exclude` entry removed). Its own `[workspace]` table and `Cargo.lock` must be deleted, and the `spikes/s01-skia-capi` path dependency keeps working because spikes stay standalone. Stored data / live config / OS registrations / secrets: none — verified by the repo layout (no services, no databases).

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `SkPicture` (sk_picture) is immutable and safe to replay on another thread with atomic refcount | Pattern 4/5 | Snapshot not `Send`-sound; would need a neutral command list (Uno `CommandList`) instead |
| A2 | Skia's default font manager differs per OS (DWrite vs FreeType) and Uno uses it via FromStream | Pitfall 4 | Windows goldens may drift if Rust uses another path |
| A3 | GitHub Windows runners cannot create a GL 3+ context for Ganesh | Pitfall 7 | If they can, GL golden could be gated in CI |
| A4 | `glutin` `NotCurrentContext` can be moved to the render thread and made current there; softbuffer surface usable from a non-UI thread on Win32 | Win32 host | Render thread design needs the context created on the render thread instead (still fine with raw-window-handle) |
| A5 | WrapGrid can be deferred to Phase 7 without failing criterion 1 | Pitfall 2 | Owner may require a WrapGrid port now (large, needs items host) |
| A6 | Composition objects can reuse the DependencyObject allocation header | Pitfall 11 | ABI/model decision (one-way); confirm before 03-04 |
| A7 | fontique's Windows fallback picks the same fallback faces as Skia's DWrite `matchFamilyStyleCharacter` for the corpus | D-09 runtime | Desktop runtime fallback differs from Uno; tests use committed fonts so goldens are unaffected |

## Open Questions (RESOLVED)

1. **WrapGrid scope (criterion 1).** What we know: WinUI WrapGrid is a virtualizing items-host panel; Uno has no working WrapGrid. Recommendation: port VariableSizedWrapGrid in 03-02, inventory WrapGrid tests as `awaiting:phase7:items-host`, and get owner sign-off that criterion 1's "WrapGrid" is satisfied by VariableSizedWrapGrid in this phase.
   **RESOLVED:** Owner decision D-21 (03-CONTEXT.md): criterion 1's "WrapGrid" is satisfied by VariableSizedWrapGrid in this phase; WinUI WrapGrid moves to Phase 7 (LAYT-03) with its tests inventoried as `awaiting:phase7:items-host`. VariableSizedWrapGrid and the shared `WrapGrid.ComputeAlignmentOffsets` helper are ported in plan 03-17.
2. **Where expected numbers at non-100% scales come from.** Recommendation: Uno oracle JSON (Pitfall 1); needs local Uno build (same as uno-capture today).
   **RESOLVED:** Adopted as recommended. Plan 03-02 builds the Uno-driven layout oracle (`tools/oracles/layout-oracle`, JSON under `tests/oracle/layout`) that emits expected numbers at 100/125/150/175% (D-03); the panel/shape/image plans assert against it, with D-02 governing sub-pixel disagreements.
3. **Linux goldens.** D-08 says goldens reproduce on Linux CI; current policy keeps ubuntu informational and cross-OS is unmeasured. Recommendation: keep ubuntu informational; measure in this phase and record.
   **RESOLVED:** Adopted as recommended. Plan 03-12 keeps the ubuntu image-diff job informational and uploads the candidates; plan 03-23 measures the cross-OS difference from those artifacts and records it in the phase SUMMARY (APP-04 note). D-08's committed fonts stay the basis for reproducibility.
4. **`awaiting:phase3:host` entries.** None exist in `tracking/upstream-tests/` (only the README example). Nothing to sweep; the planner should not budget for it.
   **RESOLVED:** Confirmed; no plan budgets a sweep of `awaiting:phase3:host` entries. Plans add their own `awaiting:<phase>:<reason>` entries per D-12.
5. **`uno-layout` as a crate vs a module** (Pitfall 6) — decide in 03-01.
   **RESOLVED:** Claude's discretion (03-CONTEXT.md, crate boundaries), settled in plan 03-01: no `uno-layout` crate; the layout manager is a module inside `uno-element`, because Measure needs tree walks and the panels live in `uno-element`.
6. **Plan ordering.** The roadmap puts hosts in 03-10; the headless host (or at least its raster replay + fake clock) must land right after 03-04/03-05 so 03-02/03/06/07/09 goldens can run. Recommend splitting 03-10 into headless (early) and Win32 (last), or moving the headless half into 03-05.
   **RESOLVED:** Settled by the plan set: the roadmap's 03-01..03-10 outline was re-sliced into 23 plans. `uno-host-headless` is created in 03-01, its single-threaded fake-clock host (D-07) lands in 03-12 (wave 5) before any golden-producing plan, and the Win32 host is split out as 03-11 (wave 4), joined with the headless path in 03-23. Plans before 03-12 verify against oracle numbers and unit tests, not goldens.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable | all | ✓ | 1.100.1 (`~/.cargo/bin`, not on default PATH) | — |
| Rust nightly | Miri job | ✓ | nightly-2026-11-07 | — |
| .NET SDK | uno-capture / oracles | ✓ | 11.0.101 | — |
| libSkiaSharp 4.159.0 win-x64 | uno-gfx-skia tests, hosts | ✗ in repo `.cache/` (NuGet cache has win32 up to 4.158.1) | — | `spikes/s01-skia-capi/run.ps1` downloads+verifies; generalize into a Wave 0 fetch step |
| Uno checkout @2644c82a6f | oracles, goldens | ✓ `X:\src\uno` (HEAD 2644c82a6f) | — | — |
| WinUI checkout | reading source | ✓ `X:\src\microsoft-ui-xaml` (working tree at `61382c07e`, **not** the pin) | — | Always read with `git show 14364e6c:<path>` |
| Committed fonts | goldens | ✓ OpenSans + 6 Noto in `spikes/s05-text/fonts/` | — | — |

**Missing dependencies with no fallback:** none.
**Missing with fallback:** libSkiaSharp 4.159.0 (scripted download).

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `cargo test` (workspace), plus `cargo xtask` gates |
| Config file | root `Cargo.toml` workspace; `image-diff-policy.toml`; `size-budget.toml` |
| Quick run command | `cargo test -p <crate>` (e.g. `cargo test -p uno-host` → 5 passed, verified this session) |
| Full suite command | `cargo test --workspace --no-fail-fast && cargo xtask port-status --check && cargo xtask stub-gate && cargo xtask image-diff --all && cargo xtask size` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| LAYT-01 | Measure/Arrange wrappers, margin/alignment/min/max, rounding at 4 scales | unit (ported Uno + oracle JSON) | `cargo test -p uno-element layout::` | ❌ Wave 0 |
| LAYT-01 | Cycle guard stops at 250 iterations, no hang | unit | `cargo test -p uno-element layout_cycle` | ❌ |
| LAYT-02 | Grid/StackPanel/Canvas/Border/RelativePanel/VSWrapGrid/Viewbox/ContentPresenter | unit (Given_GridLayouting 69, Given_Grid_And_Min_Max 20, Given_StackPanel(.Layout) 34, Given_Border 9+32, Given_RelativePanel 1+4, Given_Canvas_Measurement 5, Given_Viewbox 1) | `cargo test -p uno-element panels::` | ❌ |
| LAYT-06/10 | transforms, clip, opacity, CornerRadius clip, FlowDirection, scale/XamlRoot | unit + golden (Given_CompositeTransform 8, Given_Transform 7, Given_FrameworkElement_Opacity 2, Given_XamlRoot 2, Given_UIElement.TransformToVisual 13) | `cargo test -p uno-element transforms::` + `cargo xtask image-diff --all` | ❌ |
| LAYT-07 | shapes, stroke styles, path parser | unit + golden (Given_Path 14, Given_Rectangle 3, Given_Ellipse 3, Given_PathMarkupParser 8) | `cargo test -p uno-element shapes::` | ❌ |
| LAYT-08 | brushes + live repaint without rebuild | unit (Given_LinearGradientBrush 10, Given_ImageBrush 8, Given_CompositionGradientBrush) + golden + "re-record count" test | `cargo test -p uno-composition brush_` | ❌ |
| LAYT-09 | Image/BitmapImage/Stretch/codecs/ms-appx/DPI qualifier | unit + golden (Given_Image 42, Given_BitmapImage 2+4, Given_ImageSource 5) | `cargo test -p uno-imaging` | ❌ |
| REND-01 | visuals, damage | unit (Given_ContainerVisual 17, Given_Visual_Damage 14, Given_Compositor 7, Given_ShapeVisual 3, Given_VisualCollection 7) | `cargo test -p uno-composition` | ❌ |
| REND-02 | one Skia, no Skia types above trait, one shaper | static gate | `cargo xtask skia-gate` (new: only `uno-gfx-skia` and hosts depend on `uno-skia-sys`; Cargo.lock has no `skia-bindings`/`skia-safe`/`harfbuzz-sys`/`rustybuzz`/`swash`) | ❌ Wave 0 |
| REND-03 | TextBlock widths/heights vs Uno on SPIKE-05 corpus at 2 DPIs | oracle compare (Given_TextBlock 90, Given_TextBlock_ICU 8, Given_TextBlock_TextScaling 12, UnitTests Given_TextBlock 5) | `cargo test -p uno-text corpus_metrics` | ❌ Wave 0 oracle |
| APP-04 | deterministic headless frames | integration: render same scene twice with fake clock → byte-identical PNG; then image-diff | `cargo test -p uno-host-headless deterministic` + `cargo xtask image-diff --all` | ❌ |
| APP-03 | Win32 software path matches headless; GL path presents; pacing; snapshot `Send` | compile-time `Send` test (CI); interactive capture (manual, like SPIKE-04) | `cargo test -p uno-host-win32 snapshot_is_send`; `cargo run -p uno-host-win32 --example scene -- --capture out.png` (local) | ❌ |
| Core rules | no thread/clock/blocking in core | grep gate | `cargo xtask core-purity` (new) or a test that greps core crate sources for `thread::spawn|Instant::now|SystemTime|sleep` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test -p <touched crate>` + `cargo xtask stub-gate`
- **Per wave merge:** `cargo test --workspace --no-fail-fast && cargo xtask port-status --check && cargo xtask image-diff --all`
- **Phase gate:** full suite green, plus `cargo xtask size` re-measured with hello drawing (D-20), before `/gsd-verify-work`

### Wave 0 Gaps
- [ ] Skia fetch step reusable by tests and CI (generalize `spikes/s01-skia-capi/run.ps1`: download + `dotnet nuget verify` + set `UNO_SKIA_LIB`, win-x64 and linux-x64)
- [ ] Layout oracle: Uno-side tree builder for each ported layout test at scales 1/1.25/1.5/1.75 → committed JSON
- [ ] TextBlock metrics oracle over `spikes/s05-text/corpus` at two DPIs (1.0, 1.5) with committed fonts → committed JSON
- [ ] `uno-capture` generalized from one hard-coded scene (`s01-scene`) to a scene registry with `--scene` and `--scale`, writing `tests/golden/<scene>-<scale>.png/.json` whose `candidate` points at `target/golden-candidates/...`
- [ ] Rust test helper equivalent to Uno's `UITestHelper.Load`/`WaitForIdle`: headless content root + pump-until-layout-clean
- [ ] Upstream test inventories captured (`cargo xtask port-status --capture`) for every cited test file, with dispositions
- [ ] `skia-gate` and core-purity checks in xtask + CI
- [ ] CI image-diff job switched from the SPIKE-01 script to "build headless candidates, then `image-diff --all`"

## Security Domain

`security_enforcement: true`, ASVS level 1.

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | yes (file access) | `ms-appx:///` resolver confined to the app asset root: normalize, reject `..` escapes, absolute paths and other schemes; http(s) `UriSource` out of scope this phase |
| V5 Input Validation | yes | Image header bounds checked before allocation (max dimensions / pixel count; decode to target size like WinUI `ImageDecodeBoundsFinder`); path data parsed by the existing checked parser; font bytes parsed by read-fonts (safe Rust) and Skia |
| V6 Cryptography | no (NuGet signature verification of libSkiaSharp via `dotnet nuget verify` stays in the fetch step) | — |
| V14 Config / supply chain | yes | Exact `=` pins, legitimacy audit above, verified native package |

### Known Threat Patterns
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Malformed image → native decoder memory bug | Tampering / DoS | Decode only app-package assets this phase; size caps before `sk_codec` allocation; keep `unsafe` confined to `uno-gfx-skia` |
| Decompression bomb (huge PNG/GIF frame count) | DoS | Max pixel count + max GIF frames; reject before decode |
| Path traversal in `ms-appx:///` | Information disclosure | Root-confined resolver with tests for `..`, `%2e%2e`, absolute paths |
| Loading a second/foreign libSkiaSharp | Tampering | Load from the verified fetched path (`UNO_SKIA_LIB` set by the fetch step); log the resolved path |
| Panic across `extern "C"` callbacks from winit/glutin/softbuffer threads | DoS | Render thread catches panics per frame and reports through the proxy; no unwinding across FFI |

## Sources

### Primary (HIGH confidence)
- `git show 14364e6c:` WinUI — `src/dxaml/xcp/core/layout/LayoutManager.cpp` (UpdateLayout), `core/inc/LayoutManager.h:148-155`, `core/core/elements/uielement.cpp` (Measure 3909+, Arrange 4221+, LayoutRoundHelper 4759-4821), `components/math/inlined.cpp` (XcpFloor/XcpRound), `inc/minxcptypes.h:39`, `dxaml/idl/winrt/controls/microsoft.ui.xaml.controls.controls.idl` (WrapGrid, VariableSizedWrapGrid), `dxaml/lib/WrapGrid_Partial.cpp`
- `git show 2644c82a6f:` Uno — `src/Uno.UI/UI/Xaml/UIElement.cs` (850, 1290-1401), `src/Uno.UI.Composition.Drawing/*.cs`, `src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/{SkiaDrawingSession,SkiaRenderRecord,SkiaFont,SkiaFontFace}.cs`, `src/Uno.UI.Runtime.Win32/Rendering/{Win32WindowWrapper.RenderThread,Win32RenderPacer}.cs`, `src/Uno.UI/UI/Xaml/Media/CompositionTarget.RenderScheduling.cs`, `src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs`, `src/Uno.UI.RuntimeTests/.../Given_GridLayouting.cs`; test counts via `git ls-tree` + grep
- This repo — `crates/uno-host/src/lib.rs`, `crates/uno-props/src/class_vtable.rs`, `crates/uno-element/src/*`, `crates/uno-skia-sys/src/lib.rs`, `crates/uno-capi/src/handles.rs`, `Cargo.toml`, `SPIKE-REPORT.md`, spike READMEs s01/s04/s05, `image-diff-policy.toml`, `tracking/README.md`, `api/model/uno-api.json`, `.github/workflows/ci.yml`
- crates.io registry API (versions, deps, features) and `gsd-tools package-legitimacy check`

### Secondary (MEDIUM)
- `.planning/research/ARCHITECTURE.md`, `PITFALLS.md`, `STACK.md`

### Tertiary (LOW)
- Training knowledge for Skia thread-safety, CI GL availability, glutin/softbuffer thread affinity (Assumptions A1-A4)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — all pre-approved, versions and deps checked on crates.io
- Architecture: HIGH for the drawing seam and layout engine (read at pins); MEDIUM for render-thread mechanics (assumptions A1, A4)
- Pitfalls: HIGH for WrapGrid, rounding, missing scale oracles, composition-not-in-model; MEDIUM for cross-OS text pixels

**Research date:** 2026-12-16
**Valid until:** 2027-01-15 (stable pins; recheck winit 0.31 and fontique releases)

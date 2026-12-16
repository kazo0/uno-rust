# Phase 3: Layout, Composition, Text and First Pixels - Context

**Gathered:** 2026-12-16
**Status:** Ready for planning

<domain>
## Phase Boundary

A tree of elements measures, arranges, records and paints real text and graphics through Skia into a headless raster target and a live Win32 window, driven only by the pump.

Scope is fixed by ROADMAP.md §Phase 3: LAYT-01, LAYT-02, LAYT-06..LAYT-10, REND-01..REND-03, APP-03, APP-04, across plans 03-01..03-10. Styling, templating, animation, binding (Phase 4), input/focus/popups (Phase 5), the XAML loader (Phase 6) and controls (Phases 7-8) are out of scope.

</domain>

<decisions>
## Implementation Decisions

### Layout numerics
- **D-01:** The layout engine computes in **`f32`**, matching WinUI's core (`XFLOAT`/`XSIZEF`, `CUIElement::LayoutRound(XFLOAT)`). The public property types (`Size`, `Rect`, `Thickness` in `uno-types`) stay **`f64`**. Values convert at the property→layout boundary, where WinUI's DXaml→core boundary converts them. — **Reversibility:** costly — every Measure/Arrange signature, `DesiredSize`/`RenderSize` storage, rounding call site and golden layout number depends on it. PITFALLS lists "switch numeric type per layer; regenerate goldens" as the recovery.
- **D-02:** The **WinUI C++ value wins** when sources disagree by a sub-pixel amount. The open-source WinUI repo has no dxaml tests (`src/dxaml/test` has 0 files), so "WinUI value" means the value derived from WinUI's C++ logic in `f32`. When a ported Uno test expects a different number, the Rust test asserts the C++-derived value, and the Uno number goes in `tracking/deviations` with the reason and citations (WinUI file:line, Uno file:line). The pixel diff against Uno then treats those deviations as known exclusions.
- **D-03:** Golden layout tests run at **100, 125, 150 and 175 percent** scale with layout rounding, exactly the success-criterion set. Other scales are added only if a bug shows up there.

### Win32 host shape
- **D-04:** The desktop host is built on **`winit` 0.30.13**, extending SPIKE-04, including its documented modal-loop `SetTimer` host deviation. `winit` stays confined to one host crate so the planned 0.31 migration stays cheap.
- **D-05:** Surface contexts in Phase 3: **software** (softbuffer plus Skia raster, the same raster path the headless host uses) and **GL** (glutin). **Vulkan is deferred**; APP-03 records it as the open remainder.
- **D-06:** The **Win32 host replays frames on its own host-owned render thread** in Phase 3, as Uno's Win32 host does (`RenderThread`). The UI thread commits a frozen snapshot of the recorded draw lists; the render thread owns the Skia/GL context for its lifetime. The snapshot type must be `Send`, enforced by a compile-time test. The core still creates no thread; only the host does. The owner chose to build this now (after discussion) because desktop needs it eventually and the hand-off contract should be designed while the composition layer is written. — **Reversibility:** costly — the snapshot ownership/hand-off contract shapes the composition layer's commit step and every later phase's visual updates.
- **D-07:** The **headless host stays single-threaded** and replays on the pumping thread, so frames driven by the fake clock are deterministic. The same snapshot shape serves both hosts, and Phase 10's WASM host will also use the single-thread path.

### Fonts and text determinism
- **D-08:** **Golden tests use committed fonts only**: `OpenSans-Regular.ttf` (already used by `tools/oracles/uno-capture`) plus the SPIKE-05 Noto set in `spikes/s05-text/fonts/` (Sans, Arabic, Devanagari, SC, Thai, Color Emoji; OFL). The Uno capture side and the Rust side load the same font files, goldens reproduce on Windows and Linux CI, and the font is recorded per golden. — **Reversibility:** costly — every committed golden image and text-metric expectation is tied to these font bytes.
- **D-09:** **At runtime, desktop resolves fonts and fallback through `fontique`'s system enumeration**, with Uno's default `FontFamily` "Segoe UI" (`FeatureConfiguration.Font.DefaultTextFontFamily`). Tests inject a font collection made only of committed fonts. WASM's embedded/fetched font path is Phase 10.
- **D-10:** **Custom app fonts via `FontFamily="ms-appx:///...#Name"` are in scope.** They share one `ms-appx:///` resolver with images (LAYT-09).

### Fidelity test sources
- **D-11:** The "ported upstream tests" for this phase are **Uno's**: `Uno.UI.UnitTests` (e.g. `Windows_UI_XAML_Controls/GridTests/*`) and `Uno.UI.RuntimeTests` (e.g. `Microsoft/UI/Xaml/Controls/Given_Grid*.cs`, `Given_StackPanel*.cs`, `Given_RelativePanel.cs`, `Given_TextBlock*.cs`, image/shape/brush tests), plus the Phase 2 entries marked `awaiting:phase3:host`. No public WinUI tests exist for these areas.
- **D-12:** Uno tests that build their tree from **XAML markup are translated to trees built in Rust code**, with the same asserts and a citation of the original `.cs`/`.xaml` lines. They are not deferred to Phase 6. Tests that depend on Phase 4+ features (styles, templates, binding, input) get `awaiting:<phase>:<reason>` per the tracker rules.
- **D-13:** The **composition layer exposes the public WinUI types**: `Compositor`, `Visual`, `ContainerVisual`, `SpriteVisual`, `ShapeVisual` and `CompositionBrush` with its subclasses, following Uno's `Microsoft.UI.Composition` surface. They go in the API model with `ids.lock` IDs, and `ElementCompositionPreview.GetElementVisual` works. — **Reversibility:** one-way — IDs in the append-only `ids.lock` and the generated C ABI surface become a published contract for the milestone-two C# projection.
- **D-14:** **Golden image scenes are captured from Uno via `tools/oracles/uno-capture`**. There is one small scene per plan area (panels, transforms/clips, brushes, shapes, images, text) at 100% and 150%, plus success criterion 3's combined scene. All go through the Phase 1 image-diff harness and tolerance policy (Phase 1 D-11/D-12).

### Dependencies
- **D-15:** The Phase 3 dependency set is **approved as a set**: `fontique` 0.14, `winit` 0.30.13, `glutin` 0.32.3 + `glutin-winit` 0.5, `raw-window-handle` 0.6, `softbuffer` 0.4.8. `winit`, `glutin*` and `softbuffer` are allowed in host crates only. **Image decoding (PNG/JPEG/WebP/GIF) uses libSkiaSharp's `sk_codec`** through `uno-skia-sys`, so no image crate is added. Anything else is Claude's discretion under Phase 1 D-15 and gets recorded in the phase report.

### Carried forward (not re-decided)
- **D-16 [informational]:** Skia goes through the libSkiaSharp C API in `uno-skia-sys` (ADR 0001). No Skia type appears above the `uno-gfx` trait, and one Skia and one shaper are linked.
- **D-17 [informational]:** Shaping uses `harfrust`, line breaking and segmentation use ICU4X, and bidi uses `unicode-bidi` with ICU4X property data (ADR 0004, SPIKE-05). The text engine ports Uno's `UnicodeText` onto these; Parley is an oracle only (STACK.md).
- **D-18 [informational]:** Paint records first and replays later (ARCHITECTURE.md decision 8). The core never creates a thread, blocks, owns a loop or reads the clock; hosts drive it through `uno-host`'s pump contract.
- **D-19 [informational]:** WinUI pin `winui3/release/1.6-stable` `14364e6c`, with Uno `2644c82a6f` as guide and pixel reference. Deviations get logged with citations (Phase 2 D-13, SPIKE-REPORT "Source-of-truth precedence").
- **D-20 [informational]:** Once `apps/hello` draws, re-measure and record the size budget per `size-budget.toml`'s rule (PROJECT.md Key Decisions, STATE.md blocker).

### Decided at plan time (2026-12-16, after research)
- **D-21:** **Criterion 1's "WrapGrid" is satisfied by VariableSizedWrapGrid in this phase.** WinUI `WrapGrid` is an `OrientedVirtualizingPanel` items host (controls.idl:2191, `WrapGrid_Partial.cpp`), so it moves to Phase 7 (LAYT-03) with its tests inventoried as `awaiting:phase7:items-host`. Phase 3 ports VariableSizedWrapGrid plus the shared alignment helper (`WrapGrid.ComputeAlignmentOffsets`).
- **D-22:** **Composition objects are not DependencyObjects** (matches WinUI, where they share only the COM/WinRT refcounted base, and Uno, where `CompositionObject` is a plain class). A lean composition object type shares `uno-base`'s `ObjHeader`/`Strong` refcount but carries no property store, observers, theme, event list or DO parent. The one C ABI handle table stays: `HandleEntry` (`crates/uno-capi/src/handles.rs`) holds a two-variant object (DependencyObject | composition object), and a DP call on a composition handle returns a type error, like a failed WinRT QueryInterface. Composition types enter the API model via `api/sources/overrides.json` `add_type` patches citing Uno's `Microsoft.UI.Composition` generated sources. — **Reversibility:** one-way (part of D-13's published ABI contract); decided by the owner, so no further checkpoint is needed.

### Claude's Discretion
- Frame-pacing source on Win32 (GL swap interval / DWM flush / `winit` redraw) and GL loader details.
- Crate boundaries and names within ARCHITECTURE.md's structure (`uno-layout` or in `uno-element`, `uno-composition`, `uno-gfx`, `uno-gfx-skia`, `uno-text`, `uno-imaging`, host crates).
- Damage-tracking granularity and the layout-cycle guard limit (follow WinUI's C++ value).
- The exact list of Uno test files ported per plan, chosen by plan area.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table.
- `.planning/REQUIREMENTS.md` — LAYT-01, LAYT-02, LAYT-06..10, REND-01..03, APP-03, APP-04.
- `.planning/ROADMAP.md` §Phase 3 — goal, five success criteria, plans 03-01..03-10.
- `.planning/STATE.md` — Blockers/Concerns (apps/hello size budget).

### Prior decisions and evidence
- `docs/adr/0001-skia-binding.md` — Skia C API via `uno-skia-sys`.
- `docs/adr/0004-bidi-source.md` — bidi source.
- `docs/adr/0003-object-storage.md` — storage design; no borrow across callouts.
- `SPIKE-REPORT.md` — gate record, toolchain pins, "Source-of-truth precedence", "Fidelity findings" (cells 11/30/40 Uno-as-written: Phase 3 decides whether WinUI agrees).
- `spikes/s01-skia-capi/` — C-API scene, `coverage.md`.
- `spikes/s04-winit-pump/README.md` — winit pump host and the modal-loop `SetTimer` deviation.
- `spikes/s05-text/README.md`, `spikes/s05-text/fonts/FONTS.md` — text corpus, committed fonts, shaper/bidi results.
- `.planning/phases/01-spikes-baseline-and-tooling/01-CONTEXT.md` — D-11 (Uno pixels are the reference), D-12 (tolerance policy), D-15 (discretionary deps).
- `.planning/phases/02-object-model-and-api-model/02-CONTEXT.md` — D-09 (awaiting-host tests), D-13 (WinUI pin).
- `image-diff-policy.toml`, `size-budget.toml` — diff tolerance and size-budget rules.
- `tracking/upstream-tests/README.md` — disposition rules (`awaiting:<phase>:<reason>`).

### Research
- `.planning/research/ARCHITECTURE.md` — decisions 7 (text under layout, synchronous) and 8 (record-then-replay); component table (Composition, gfx, Text); Pattern 3 "Record, then replay"; frame pipeline; build order "First pixels".
- `.planning/research/PITFALLS.md` — Skia/GL thread rules and render-thread snapshot ownership; numeric types per layer and rounding goldens; two-Skia hazard.
- `.planning/research/STACK.md` — text stack, windowing and hosting rows, approved versions.

### Local upstream sources (read-only)
- `X:\src\microsoft-ui-xaml` @ `14364e6c` — `src/dxaml/xcp/inc/minxcptypes.h` (`XFLOAT`, `XSIZEF`); `src/dxaml/xcp/core/core/elements/uielement.cpp` (`LayoutRound`, Measure/Arrange); `core/layout`, `core/text`, `core/compositor`, `components/{brushes,transforms,graphics}`.
- `X:\src\uno` @ `2644c82a6f` — `Uno.UI/UI/Xaml/UIElement.cs` (`LayoutRound(double)`); `Uno.UI/UI/Xaml/Documents/UnicodeText*.cs`; `Uno.UI.Composition`, `Uno.UI.Composition.Skia`; `CompositionTarget.RenderScheduling.cs`; Win32 host `RenderThread`; `Uno.UI/FeatureConfiguration.cs` (`DefaultTextFontFamily`).
- Uno tests: `Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/`, `Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Grid*.cs`, `Given_StackPanel*.cs`, `Given_RelativePanel.cs`, `Given_TextBlock*.cs`.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/uno-host` — pump contract (`Dispatcher::pump`, `next_wake`, `HostCallbacks { wake, request_frame }`); both hosts drive it.
- `crates/uno-skia-sys` — bindgen'd C API with dynamic (desktop) and static (WASM) bindings; the base for `uno-gfx-skia` and `sk_codec` image decoding.
- `crates/uno-element` — `UIElement`, `FrameworkElement`, `Panel`, `Canvas`, `TextBlock`, `ContentControl`, live tree, Loaded/Unloaded; the layout wrappers attach here.
- `crates/uno-types` — `f64` `Size`/`Rect`/`Thickness`/`CornerRadius`/`GridLength`/`Matrix` (public API types per D-01).
- `crates/uno-props` — property store, `SolidColorBrush`, text formatting family, theming.
- `tools/oracles/uno-capture` — Uno reference renderer for goldens (already loads committed `OpenSans-Regular.ttf`).
- `tools/xtask` image diff (TOOL-06), `tests/golden/`.
- `spikes/s04-winit-pump`, `spikes/s01-skia-capi`, `spikes/s05-text` — code to graduate into host, gfx and text crates.

### Established Patterns
- One upstream file maps to one Rust file, with a header citing upstream files and SHA. The port tracker and stub gate are CI gates.
- A ported test counts only if it exists, asserts something and passes in the same run.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi` (and the Skia FFI crates).
- No `RefCell` borrow is held across a callback. Validation runs in the `ClassVTable::validate_set` slot.
- Generated outputs are checked in and drift-checked. New public types get `ids.lock` IDs append-only.

### Integration Points
- The API model and `ids.lock` gain the composition types (D-13) and the layout/panel/shape/brush/image properties.
- `apps/hello` starts drawing, which triggers the size-budget re-measure.
- `.github/workflows/ci.yml` gains golden-image jobs on Windows and Linux with committed fonts.

</code_context>

<specifics>
## Specific Ideas

- The owner asked for the render-thread trade-off in plain terms before deciding, and chose to build it now since desktop needs it eventually. Headless stays single-threaded.
- Uno-as-written fidelity findings from Phase 1 (drop shadow, nine-slice `centerHollow`, cells 11/30/40) get a WinUI check in this phase.

</specifics>

<deferred>
## Deferred Ideas

- Vulkan surface context on Win32 (APP-03 remainder), in a later host plan.
- Scales beyond 100/125/150/175%, added only if a bug appears.
- WASM embedded/fetched fonts, in Phase 10.

</deferred>

---

*Phase: 3-Layout, Composition, Text and First Pixels*
*Context gathered: 2026-12-16*

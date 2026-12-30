# Project Research Summary

**Project:** Uno Platform Rust Port
**Domain:** WinUI-compatible cross-platform XAML UI framework, ported to Rust (Skia Desktop, then WebAssembly; C# projection in milestone two)
**Researched:** 2026-12-14
**Confidence:** MEDIUM

## Executive Summary

This is a from-scratch Rust implementation of WinUI's object model, translated from WinUI 3 C++ with Uno's C# as the behavioural guide. It is not a toolkit with a "WinUI-like" look. Core value is behavioural fidelity: same template part names, same visual state names, same value precedence, same layout numbers. The real compatibility test is that Themes' 410 templates (1,420 `VisualState`, 3,589 `ThemeResource`) and the Fluent `generic.xaml` load and behave unmodified. Experts build this model-first: one machine-readable API model drives metadata tables, the C header, and the later C# projection. Rust apps call the core directly, and the C ABI is a thin generated layer over it.

Recommended approach, in one line: **pump-driven core, one non-generic property store, loader before compiler, Skia through a narrow trait, and a day-one rule set that keeps the C# projection possible.**

- The core never owns a loop. The host calls `pump`, `input` and `frame`. `winit` is only one pump client. This is the one design that works on iOS and in the browser.
- Ported behaviour comes first. Order: property store with the animation precedence level, layout, templates and VSM, then controls. The runtime XAML loader is built before the build-time compiler and acts as its oracle.
- Skia is reached through the libSkiaSharp C API behind a `uno-skia` / `uno-gfx` seam. This shares one Skia with SkiaSharp. `skia-safe` 0.159.0 is the fallback if Spike 1 fails.
- Text uses `harfrust` plus ICU4X primitives, with Uno's `UnicodeText` ported on top. `parley` is only an oracle.

The dominant risks are, in order:
1. **WASM linking.** Two independent blockers, neither solved: a legacy-vs-`exnref` exception encoding mismatch with .NET 11, and a `wasm-opt` relink failure for Rust staticlibs on the .NET-pinned Emscripten (dotnet/runtime #132858).
2. **Hollow ports.** The FerroUI failure mode: 99% name coverage and no behaviour.
3. **Templates that load but never change state.** Controls silently no-op when a state or part name is wrong.
4. **Cross-language lifetime and re-entrancy.** These are cheap to design now and a rewrite later.
5. **Binary size.** It is lost in the first thousand files unless budget CI exists from the start.

All of these map onto a Phase 0 that is mostly spikes and tooling and that gates the rest of the roadmap.

## Key Findings

### Recommended Stack

Versions below were read from registries on 2026-12-14. Whether the pieces link together in WASM is unverified. Full detail is in [STACK.md](./STACK.md).

**Core technologies:**
- Rust stable 1.100.1, edition 2024, pinned in `rust-toolchain.toml`; a pinned nightly only for `-Zbuild-std` WASM builds. Emscripten needs 1.98+ in practice.
- libSkiaSharp C API (SkiaSharp 4.159.0, Skia m159) via `bindgen` 0.73.2 and `libloading` 0.9.1, wrapped in an own `uno-skia` crate. This is the only route that shares Skia with C# code and the only one that avoids rust-skia #1287 on Emscripten. Fallback: `skia-safe` `=0.159.0`.
- `harfrust` 0.16.2 (shaping), `fontique` 0.14.0 (fallback), `icu_segmenter` / `icu_properties` / `icu_locale` 2.4.0, `unicode-bidi` 0.3.18. Bidi is a known gap: ICU4X has no bidi crate and Uno uses `ubidi_*`.
- `winit` 0.30.13 in one host crate only, with `raw-window-handle` 0.6.2, `glutin` 0.32.3 and `accesskit` 0.25.2. Move to 0.31 when it is stable. The core has no windowing dependency.
- C ABI: `cbindgen` 0.29.4 for the small fixed surface, an own `xtask` generator driven by the API model JSON for typed bindings, `slotmap` 1.1.1 for 64-bit generational handles, `csbindgen` 1.9.8 for milestone two.
- WASM: target `wasm32-unknown-emscripten`, `libSkiaSharp.a` from the NuGet package, and `extern "C"` plus an Emscripten JS library for glue. Use `panic=abort`. Avoid `wasm-bindgen`, which is experimental on Emscripten and needs emsdk 6.0.10+.
- Excluded: `tokio`, `pump_app_events`, `wasm32-unknown-unknown` for the .NET-hosted build, the `textlayout`/`svg`/`skottie`/`pdf` Skia features, vendored FerroUI bindings, `rustybuzz`.

### Expected Features

"Table stakes" means a WinUI template or app XAML will not load, render or behave without it. Full detail is in [FEATURES.md](./FEATURES.md).

**Must have (table stakes, milestone one):**
- Class model, `DependencyObject`/`DependencyProperty` with the full precedence stack, attached and inherited properties, collections, dispatcher.
- Logical and visual trees, name scopes, routed events, pointer/keyboard/focus, Popup layer.
- Measure/Arrange, Grid/StackPanel/Canvas/Border/ScrollViewer, virtualised panels, `ItemsRepeater`.
- Composition on Skia, text layout, images, shapes, brushes.
- `ResourceDictionary`, `Style`, `DefaultStyleKey`, live `ThemeResource`, the ported Fluent theme XAML.
- `ControlTemplate`, `TemplateBinding`, `ContentPresenter`, `VisualStateManager`, `DataTemplate`, `TemplateSettings`.
- Storyboards and the animation set the Fluent templates use.
- Control tiers 1 and 2, plus `NavigationView` and `TabView`, each with its `AutomationPeer`.
- XAML front end, runtime loader, conditional XAML (`mc:Ignorable` and platform prefixes), markup extensions, then the XAML-to-Rust compiler.
- `{Binding}` with a metadata provider; a C ABI and API model designed now (subclass hooks, extensible `Value`, custom DPs).
- Win32 and Headless hosts, an image-diff harness, ported upstream tests, per-file tracking, and a minimal `Uno.UWP` subset.

**Should have (differentiators):**
- Fidelity harness: ported tests plus headless image comparison. This is the project's moat.
- Per-file port tracking with a deviations register.
- Control catalog running the ported Fluent theme on Skia Desktop and WASM.
- One core with two front ends over one C ABI.
- Cargo-feature-gated subsystems, and Skia sharing with SkiaSharp.

**Defer (v2+ or after validation):**
- `x:Bind`: zero uses in Themes and Toolkit, so it can follow the pipeline.
- Tier 3 controls beyond `NavigationView`/`TabView`; drag and drop; compositor-thread animation.
- Accessibility bridges (the peer tree comes first); Android, iOS and Linux hosts.
- Acrylic/Mica, `ConnectedAnimation`, Lottie, native element hosting, `WebView2`, the `Windows.*` long tail, Hot Reload.
- The C# projection (milestone two).

### Architecture Approach

One Rust object per element, so WinUI's two-layer core-object plus WinRT-peer split is collapsed. Metadata is static `const` tables generated from the API model, with a hand-written `ClassVTable` per class. There is no per-type startup registration and no generic property store; a single non-generic `Value` enum includes `Foreign` and `Object` kinds from the first commit. The host boundary has one mode, the pump. Paint is record-then-replay, which keeps a render thread possible and keeps single-threaded WASM working. Details are in [ARCHITECTURE.md](./ARCHITECTURE.md).

**Major components (crate per layer, features per control family):**
1. API model plus generator (`api/`, `tools/api-gen`) is the root artifact. It generates metadata, the C header, the schema and the C# projection, with stable IDs and a fingerprint.
2. Object model (`uno-meta`, `uno-props`, `uno-dispatch`, `uno-element`) holds metadata, value precedence, trees and routed events.
3. Layout and styling (`uno-layout`, `uno-styling`, `uno-anim`, `uno-binding`) cover resources, templates, VSM and animation.
4. Render (`uno-composition`, `uno-gfx`, `uno-gfx-skia`, `uno-text`) puts Skia behind a narrow trait that nothing above it sees past.
5. `uno-xaml` (front end shared by loader and compiler), `uno-controls` (per-control module dir with automation and tests), `uno-theme-fluent`.
6. `uno-host` (contract only) with per-platform host crates, plus `uno-capi` (thin generated ABI with no logic) and `uno-app` (the Rust front end).

### Critical Pitfalls

Full list of 26 is in [PITFALLS.md](./PITFALLS.md). The ones that shape the roadmap:

1. **Name coverage mistaken for behaviour.** Track members present, tests ported, and tests passing. Deny `todo!`, `unimplemented!` and `#[ignore]` in CI. Add a stub-detector. Build this before porting.
2. **Theme XAML that loads but never changes state.** Run a data-driven template-contract suite (parts exist, states exist, setters change values) on the real Themes XAML. Run a theme-flip test. Make loader diagnostics strict in CI.
3. **Cross-language lifetime and re-entrancy.** Choose the storage model by a torture test (a property callback that sets other properties and triggers `MeasureOverride`). Hold no borrow across a callout. Put pin bits, a tracker hook and generational handles in the object header in the foundation phase.
4. **Rust into .NET's Emscripten runtime.** Pin rustc, emsdk and .NET versions. Use `panic=abort` with `-Zbuild-std`. Test both link configurations, Rust-owned and .NET-owned, from a clean machine. If the spike fails, milestone-one WASM ships Rust-only and milestone-two WASM is re-scoped.
5. **Binary size.** Put a size-budget CI in before controls exist. Rules from FerroUI apply from file one. Do not publish claims before the baseline.

Also load-bearing: do not import FerroUI's object model (Pitfall 3); two Skia instances (Pitfall 10); port WinUI C++ as the source of truth and log every deviation (Pitfall 13).

## Conflicts Resolved Between Research Files

| Conflict | Resolution |
|----------|-----------|
| **Skia binding.** PROJECT.md and ARCHITECTURE leave it open. STACK recommends the C API, and PITFALLS says decide by spike. | Adopt the C API behind `uno-skia`/`uno-gfx`. Spike 1 is a hard gate; failure switches to `skia-safe` 0.159.0 with a recorded reason. |
| **Host driver naming.** STACK says `tick`/`render`/`post_input`. ARCHITECTURE says `core_pump`/`window_frame`/`window_input`. | Same contract. Use ARCHITECTURE's names and one host mode only. `winit` is a client of it, never the foundation. |
| **Windowing.** ARCHITECTURE calls own-vs-crate an owner decision. STACK picks `winit` 0.30.13. | Plan on `winit` confined to one host crate. It is a new dependency, so ask the owner. Approve crates as a set per phase, as STACK suggests. |
| **Shaper.** ARCHITECTURE leaves `harfbuzz-sys` vs a pure-Rust shaper open. | `harfrust`, with `harfbuzz-sys` as a dev-only oracle and escape hatch. Bidi source is decided in Spike 5. |
| **WASM risk description.** ARCHITECTURE says "nobody has done it". STACK says exnref. PITFALLS says the `wasm-opt` relink failure. | Treat as two stacked blockers: exception encoding (.NET 11 `exnref` vs Rust legacy) and relink (rustc 1.87+ vs the .NET-pinned `wasm-opt`). Both go in one spike. A 2020 Uno blog proves the toy case only. |
| **WASM timing.** FEATURES lists WASM as v1.x. PROJECT.md puts it in milestone one. | WASM is in milestone one, after Desktop. The WASM spikes are in Phase 0, and the host phase follows the catalog. |
| **`Uno.UWP` timing.** FEATURES wants a minimal subset in v1. PITFALLS says after the catalog. | Both. A minimal subset (Foundation types, Dispatcher, Clipboard, UISettings, DisplayInformation, ResourceLoader, Launcher) ships in a parallel lane early. The long tail comes after the catalog, with typed `NotSupported` errors and never `todo!()`. |
| **ABI exercise.** ARCHITECTURE says Rust apps never use the ABI. PITFALLS says dogfood it. | Rust apps call core directly. The ABI is exercised by a C test harness in CI from the readiness gate onward. |
| **Object storage.** ARCHITECTURE proposes `Rc` plus a handle table at the ABI. PITFALLS forbids `Rc<RefCell>` in the public graph. | The ARCHITECTURE design is the candidate, not a decision. The Phase 0 re-entrancy torture test picks the final design. |
| **Phase numbering.** ARCHITECTURE uses 0-7, PITFALLS uses P0-P10. | Use ARCHITECTURE's build order below, and fold PITFALLS's mapping onto it. |

## Implications for Roadmap

Suggested phases, following ARCHITECTURE's dependency order with PITFALLS's gates added. Phases 4 and 5 are large and the roadmapper should split them.

### Phase 0: Spikes, Method and Baseline
**Rationale:** The three riskiest assumptions in PROJECT.md are unproven, and every later phase uses the tooling built here. No porting starts before the gate and tracker exist.
**Delivers:** Written decisions, a size number for an empty core, and the following.
- **Spike 1, C API coverage.** `bindgen` over the 4.159.0 headers, a headless raster scene in Uno's paint vocabulary, and a full audit of Uno's `SK*` calls against exported symbols.
- **Spike 2, Rust in .NET 11 WASM.** `panic=abort` with `-Zbuild-std` staticlib, `NativeFileReference` into a `net11.0` browser-wasm app, both directions across the boundary. Record the EH encoding of each object, and run on a clean machine with no edited SDK files.
- **Spike 3, Rust-owned WASM.** The same code with `libSkiaSharp.a` linked by own `emcc` 6.0.2.
- **Spike 4, tick-driven host.** `winit` 0.30.13 with the pump contract, including Windows resize and modal-loop behaviour.
- **Spike 5, text fidelity.** Corpus (Latin, Arabic, Devanagari, Thai, CJK, emoji) comparing `harfrust` with HarfBuzzSharp and ICU4X with ICU 77, and picking the bidi source.
- **Spike 6, re-entrancy torture test.**
- **Spike 7, cross-collector lifetime.** Cycle freed on both sides, with a tracker hook.
- **Spike 8, API-model generation.** About 20 types from IDL/XamlOM.
- **Tooling and policy:** measured Uno baseline (publish Chefs and Gallery trimmed), port-status tracker with three numbers, the `todo!`/`#[ignore]` gate and stub-detector, size-budget CI, and a "FerroUI take / do not take" record. Also a source-of-truth precedence rule (WinUI C++ at the pinned SHA wins, deviations are logged with citations), per-file headers with SHA, and a headless golden-image harness.
**Avoids:** Pitfalls 1, 3, 4, 6, 9, 10, 12, 13, 17, 19, 20.

### Phase 1: Object Model
**Rationale:** Everything depends on it, and the projection day-one rules (ARCHITECTURE 7.7) are cheap here and a rewrite later.
**Delivers:** API model and generator, base types, class model, `Value` with `Foreign`, property store with all precedences and inheritance (including the animation level), dispatcher and timers driven by the pump, collections, trees with enter/leave and name scopes, routed events, the object header with pin/tracker design, the overrides vtable, the string and UTF-16 index decision, and automation-peer hooks.
**Addresses:** Feature group A, much of B.
**Avoids:** Pitfalls 5, 7, 14, 21. Validate with the source-pair precedence matrix.

### Phase 2: First Pixels
**Rationale:** Proves layout, composition, text, the pump and the frame contract together.
**Delivers:** Layout manager, `FrameworkElement` wrappers, Border/Grid/StackPanel/Canvas, composition visuals and brushes, the gfx trait with Skia, text (fonts, shaping, bidi, line breaking, `TextBlock`), Headless host and Win32 host.
**Uses:** `uno-skia`, `harfrust`, ICU4X, `winit` + `glutin`.
**Avoids:** Pitfalls 11, 13, 15, 16. Golden geometry at 125/150/175% scale; text metrics match Uno at two DPIs.

### Phase 3: Styling, Templates, VSM and Loader
**Rationale:** Everything after this is "more controls on top". VSM needs animation, and templates need binding and layout.
**Delivers:** Resources, `Style`, templates, `TemplateBinding`/`Binding`, Storyboard and timelines, VSM, `Control`/`ContentControl`/`ContentPresenter`, the runtime XAML loader (programmatic API first), conditional XAML, input, hit-test and focus, and a templated `Button` from the real `generic.xaml`. Run Material's `AppBarButton.xaml` through the loader as the first acceptance test.
**Avoids:** Pitfalls 2, 8, 25. Template-contract suite and theme-flip test.

### Phase 3.5: Projection-Readiness Gate
**Rationale:** Cheap now, expensive after 200 controls exist.
**Delivers:** A C test program that subclasses `Control` with `on_measure` and a `Foreign` DP, loads a template, binds to a foreign view model, handles `Click`, and tears down leak-free. Also a thin `uno-capi` slice and header generation. Fail means change the object model now.

### Phase 4: Control Waves
**Rationale:** Parallelisable by family once Phase 3 stands. `controls/dev` controls are public-API clients and good API-completeness tests.
**Delivers:** Tier 1 (buttons, toggles, range, text input with IME seam), the manipulation engine plus `ScrollViewer`, Tier 2 items (`ItemContainerGenerator`, `ListView`/`GridView`, `ComboBox`, virtualising panels, `ItemsRepeater`), popups (Flyout, ToolTip, `ContentDialog`), `NavigationView`/`TabView`, automation peers, and the control catalog app. The corpus gate is that 127 Themes and 49 Toolkit XAML files parse with zero unknowns.
**Avoids:** Pitfalls 1, 2, 22.

### Phase 5: XAML Compiler and Theme Trimming
**Rationale:** Optimisation after correctness, with the loader as the oracle.
**Delivers:** `uno-xamlc` as a second backend over the shared front end, `x:Bind` codegen if time allows, per-control theme units, by-use linking, and a size report.
**Avoids:** Pitfalls 8, 9. Compiled catalog must equal loader catalog in golden images.

### Phase 6: WASM Host
**Rationale:** The contract is frozen by now. This phase implements what the Phase 0 spikes proved.
**Delivers:** Rust-owned browser host (single-threaded by default, `requestAnimationFrame`, JS glue for canvas, input, clipboard and IME, bundled font), then the .NET-hosted link only if Spike 2 passed. Catalog runs in a browser.
**Avoids:** Pitfalls 9, 11, 12, 24.

### Parallel Lane L: `Uno.WinRT` Subset
Foundation types and the minimal subset early (needed in Phases 1-2), long tail after the catalog.

### Later: Android, iOS, Linux Hosts, then Milestone Two (C# Projection)
Hosts reuse the pump contract. They need context-loss handling, IME and accessibility bridges, and are out of milestone one's first scope. The projection (milestone two) uses the 7.7 rules and acceptance-tests against Toolkit, Themes and Extensions.

### Phase Ordering Rationale

- Dependencies force the order: property store, then trees, then layout, then composition and text, then styling and VSM, then controls.
- WinUI's order differs from FerroUI's critical path (which follows Avalonia): templates need binding and animation before any control changes state, and the loader precedes the theme.
- The readiness gate sits between templating and the control wave so the object model can still change.
- Spikes and tooling come first because the biggest pitfalls (hollow ports, WASM, Skia, size) cannot be fixed cheaply later.

### Research Flags

Phases likely needing deeper research during planning (`/gsd-plan-phase --research-phase <N>`):
- **Phase 0:** every spike is research. None has been built.
- **Phase 1:** re-entrancy-safe storage and the overrides table have no Rust precedent for a WinUI-shaped model. API-model sourcing (IDL: 649 `runtimeclass`, XamlOM `Modules`: 192 classes) is unresolved.
- **Phase 2:** compositor gaps (Uno stubs `CompositionDrawingSurface`, `DropShadow`), layout numerics (`f32` vs `f64`), text metrics oracle.
- **Phase 3:** MS-XAML behaviour lives in C++ and `Uno.Xaml`; the Uno XAML generator was not inspected; whether the WinUI XAML compiler is outside the clone was not fully verified.
- **Phase 4:** the manipulation/scroll engine (no DirectManipulation off Windows) is a hidden dependency of most controls. Treat it as a risk item.
- **Phase 6:** gated by Phase 0 Spike 2. Re-check against the toolchain at that point.
- **Hosts phases and milestone two:** per platform (context loss, IME, a11y bridges) and the lifetime tracker.

Phases with standard patterns (skip research):
- **Phase 4 control families** once Phases 1-3 hold. This is volume, not novelty.
- **Phase 5** moderate: the IR is the risk, not emission.
- **Lane L long tail:** breadth, not novelty.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | MEDIUM | Versions are HIGH (registries read directly). Fit is MEDIUM or LOW: C API coverage of Uno's calls is unchecked at method level, the WASM EH story is unresolved, and bidi has no strong candidate. |
| Features | MEDIUM-HIGH | Subsystem inventory is HIGH (local clones). Per-feature cost is judgement. XAML compiler scope is MEDIUM. |
| Architecture | MEDIUM-HIGH | Shape of WinUI and Uno is HIGH (read from source). Port-specific design is reasoned, not built. WASM-in-.NET is LOW. No external sources were consulted. |
| Pitfalls | MEDIUM | Project facts from HANDOFF, plus two HIGH external sources (Rust docs, dotnet/runtime #132858). Many items are general knowledge and unreproduced here. |

**Overall confidence:** MEDIUM

### Gaps to Address

- **Skia C API coverage:** ~70 `SK*` types matched at header level only. Method-level audit is Spike 1. Includes `SKManagedStream` callbacks and `SKMatrix44`.
- **WASM exception and relink story:** `exnref` vs legacy encoding and the `wasm-opt` failure. Spike 2. The fallback is Rust-only WASM for milestone one with milestone-two WASM re-scoped.
- **Bidi source:** `unicode-bidi` is quiet and unproven against `ubidi_*`. Decide in Spike 5.
- **Rust toolchain pin:** STACK recommends 1.100.1, while the .NET relink failure appears at rustc 1.87+. The pin must be chosen from the spike result, not the registry.
- **No baseline exists** for size, startup or frame time. Phase 0 must produce it before any claim.
- **API model source of truth:** IDL vs `XamlOM` vs Uno stubs. Not established.
- **Compositor completeness:** `ExpressionAnimation` is used by 31 WinUI files, and Uno's completeness is unmeasured.
- **WinUI version pin:** the clone is `1.6-stable`, while FerroUI pins newer. Pick one pin per control and record it.
- **Unverified general knowledge:** WinUI core float width, Skia thread rules, COOP/COEP behaviour. Verify in the relevant phase research.
- **Owner approvals:** all new dependencies (the tables in STACK.md), the windowing choice, and the licences of Toolkit/Themes/Extensions.
- **Platform prefix list:** `wasm`, `macos` and `not_wasm` were not seen in the Themes grep. Confirm in Phase 3.

## Sources

### Primary (HIGH confidence)
- crates.io and NuGet registry queries (2026-12-14) for all version numbers; the opened `SkiaSharp.NativeAssets.WebAssembly` 4.159.0 package.
- Local clones: WinUI `X:\src\microsoft-ui-xaml` (`winui3/release/1.6-stable`), Uno `X:\src\uno`, FerroUI `X:\src\FerroUI`.
- [dotnet/runtime #132858](https://github.com/dotnet/runtime/issues/132858) (Rust staticlib relink failure) and the rustc book page for `wasm32-unknown-emscripten`.
- [rust-skia #1287](https://github.com/rust-skia/rust-skia/issues/1287) (Emscripten EH conflict, open).

### Secondary (MEDIUM confidence)
- `mono/skia` C headers, SkiaSharp PR #4131, winit 0.30/0.31 docs, Parley and HarfRust READMEs, [dotnet/runtime #129851](https://github.com/dotnet/runtime/pull/129851) (exnref), rust-lang/rust #149674 and #151707, the wasm-bindgen Emscripten guide.
- HANDOFF.md and PROJECT.md (claims carry their own [M]/[D]/[I]/[U]/[K] tags).

### Tertiary (LOW confidence)
- Uno's 2020 blog post on Rust in WebAssembly (toy example, pre-dates the EH change); a MAUI-with-Rust article on sharing a SkiaSharp canvas handle; general-knowledge items tagged [K] across the four files.

---
*Research completed: 2026-12-14*
*Ready for roadmap: yes*

# Roadmap: Uno Platform Rust Port

## Overview

Milestone one delivers a Rust-only native core that behaves like WinUI and Uno: object model, layout, rendering, styling, templating, input and the controls, judged on behavioural fidelity against ported upstream tests, the real Fluent theme XAML and a control catalog. It runs on Skia Desktop first and WebAssembly second. The C# projection (milestone two), Android, iOS and Linux hosts and everything else in REQUIREMENTS.md v2 are not phases here.

The journey: Phase 1 settles the unproven assumptions (Skia binding, Rust in WASM, text, re-entrancy, cross-collector lifetime, API model) and measures an Uno baseline; nothing else starts until its decision record exists. Phases 2 and 3 build the object model, with the API model and C ABI designed alongside it, and then first pixels. Phases 4, 5 and 6 add styling, templating, animation, visual states and binding, then input, then the runtime XAML loader with a projection-readiness gate. Phases 7 and 8 port the controls and finish the catalog. Phase 9 adds the build-time XAML compiler as a second backend over the loader's front end. Phase 10 brings the catalog to the browser.

**Cross-cutting gates** (success conditions for every phase from Phase 2, not extra work items):
- No `todo!()`, `unimplemented!()` stubs or unwaived `#[ignore]`. Upstream tests ship with the code, and "ported tests passing" is the progress number (TOOL-01 and TOOL-02, established in Phase 2).
- Size-budget CI and the image-diff harness from Phase 1 stay green. No size or speed claim is published before it is compared with the Phase 1 baseline.
- Source of truth: WinUI C++ at the pinned SHA wins, Uno C# covers edge cases, every deviation is logged with citations, FerroUI is method only.
- New dependencies are approved by the owner as a set per phase.
- Spike results can reshape later phases: SPIKE-01 no-go swaps the Skia binding to `skia-safe`; SPIKE-02 failure makes milestone-one WASM Rust-only; SPIKE-05 picks the bidi source; SPIKE-06 picks the object-storage design.

## Phases

**Phase Numbering:**
- Integer phases (1-11): Planned milestone work. Phase 1 is the spike and baseline gate.
- Decimal phases (2.1, 2.2): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 1: Spikes, Baseline and Tooling** - Prove or refute the eight gating assumptions, measure an Uno baseline, put size and image-diff tooling in CI (completed 2026-12-15)
- [x] **Phase 2: Object Model and API Model** - Class model, value-precedence property store, trees, routed events, dispatcher, and the generated API model and C ABI slice (completed 2026-12-16)
- [x] **Phase 3: Layout, Composition, Text and First Pixels** - Layout, panels, composition, Skia, text and images painted in a headless host and a live Win32 window (completed 2026-12-17)
- [x] **Phase 4: Styling, Templating, Animation and Binding** - Resources, styles, themes, storyboards, ControlTemplate, VisualStateManager, DataTemplate and `{Binding}` (completed 2026-12-18)
- [x] **Phase 5: Input, Focus, Gestures and Popups** - Pointer, keyboard, focus, gestures, manipulation engine, popup layer, Win32 IME and the complete host contract (completed 2026-12-18)
- [x] **Phase 6: XAML Loader, Fluent Theme and Readiness Gate** - Runtime XAML loader, real Fluent XAML, application lifecycle, `Windows.*` subset and the C ABI readiness gate (completed 2026-12-19)
- [x] **Phase 7: Controls Wave 1 - Primitives, Scrolling and Items Machinery** - Tier 1 controls, ScrollViewer, virtualisation, ItemsRepeater, navigation and the automation peer tree (completed 2026-12-19)
- [x] **Phase 8: Controls Wave 2 - Interactive Controls and the Catalog** - Every Tier 2 control, NavigationView and TabView, accessibility pass, and the control catalog on Skia Desktop
- [x] **Phase 9: XAML Compiler and Theme Trimming** - Build-time XAML-to-Rust compiler over the shared IR, `x:Bind`, and by-use theme linking (completed 2026-12-26)
- [x] **Phase 10: WebAssembly Host** - Rust-owned browser host running the same core and catalog on one Skia and no threads (completed 2026-12-25)
- [x] **Phase 11: Popup, Event and Lost-Edit Fixes** - Close the gaps from the milestone audit: flyout placement and theming, XAML tooltips, context menus, missing events and the NumberBox edit

## Phase Details

### Phase 1: Spikes, Baseline and Tooling
**Goal**: Every gating assumption is proven or refuted in writing, an Uno baseline is measured, and size and image-diff tooling are in CI before any porting starts.
**Depends on**: Nothing (first phase)
**Requirements**: SPIKE-01, SPIKE-02, SPIKE-03, SPIKE-04, SPIKE-05, SPIKE-06, SPIKE-07, SPIKE-08, TOOL-04, TOOL-05, TOOL-06
**Success Criteria** (what must be TRUE):
  1. A written coverage table lists every `SK*` call Uno's paint code makes against the exported `libSkiaSharp` C API, a headless raster scene is drawn in Uno's paint vocabulary through it, and the C-API versus `skia-safe` choice is recorded as go or no-go.
  2. From a clean machine with no hand-edited SDK files, a Rust `staticlib` links into a .NET 11 browser-wasm app and calls cross the boundary in both directions, or the exact failure and toolchain versions are recorded and milestone-one WASM is set to Rust-only. Separately, a Rust host on `wasm32-unknown-emscripten` draws a Skia frame from a requestAnimationFrame source.
  3. A `winit` desktop host driven only by `init`/`pump`/`next_wake`/`post` survives window resize and the Windows modal loop. The re-entrancy torture test (a property callback that sets other properties and triggers `MeasureOverride`) passes in the chosen object-storage design with zero "already borrowed" panics. A cross-language reference cycle is freed on both sides through the tracker hook.
  4. Text output (shaping, line breaks, bidi) for the Latin, Arabic, Devanagari, Thai, CJK and emoji corpus is diffed against Uno's HarfBuzz and ICU, with the shaper and bidi source recorded. One API model produces Rust tables, a C header and stable IDs for about 20 types, and the fingerprint changes only when the model does.
  5. A trimmed, published Uno app (Chefs and Gallery) has startup and frame-time traces and sizes committed to the repo. The size-budget CI fails a deliberately regressed build. The image-diff harness compares a candidate render against stored reference renders (with host, DPI, theme and font recorded) and reports a diff image.
**Plans**: 15/15 plans complete: 11/11 original plans executed in 5 waves (re-numbered at planning: a Wave-0 bootstrap plan added, SPIKE-03 before SPIKE-02, SPIKE-06/07 split, gate record folded into the last-wave TOOL-06 plan; TOOL-04 is Skia Desktop only per D-09), plus 5 gap-closure plans (01-12..01-16, 3 waves) from 01-VERIFICATION.md

Plans:
**Wave 1**
- [x] 01-01-PLAN.md — Bootstrap `X:\src\uno-rust`: owner approves installs and remote, toolchain, workspace skeleton, size-budget CI with canary (TOOL-05)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 01-02-PLAN.md — SPIKE-01 Skia C API: bindgen sys crate, IDrawingSession scene through the C API, IL coverage audit, go/no-go
- [x] 01-05-PLAN.md — SPIKE-04 Tick-driven host: uno-host pump contract, winit host, modal-loop measurement and workaround
- [x] 01-06-PLAN.md — SPIKE-05 Text fidelity: HarfBuzz/ICU oracle vs harfrust/ICU4X/bidi on the multi-script corpus, bidi recommendation
- [x] 01-07-PLAN.md — SPIKE-06 Re-entrancy torture test across two storage designs, storage recommendation
- [x] 01-08-PLAN.md — SPIKE-07 Cross-collector lifetime: refcount header with tracker hook, cycle freed with .NET GC, negative control
- [x] 01-09-PLAN.md — SPIKE-08 API model: append-only IDs, full-model fingerprint, Rust tables and C headers for ~20 types, source-of-truth finding
- [x] 01-10-PLAN.md — TOOL-04 Uno baseline: Chefs and Gallery on Skia Desktop (Windows), two publish configurations, EventPipe traces

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 01-03-PLAN.md — SPIKE-03 Rust-owned WASM: emscripten host linked by .NET's emcc with libSkiaSharp.a, Skia frames from requestAnimationFrame

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 01-04-PLAN.md — SPIKE-02 Rust into .NET 11 WASM: staticlib via NativeFileReference, both call directions, EH and relink findings, clean-machine CI

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 01-11-PLAN.md — TOOL-06 image-diff harness with Uno-made references in CI, then SPIKE-REPORT.md and ADRs 0001-0004 (gate record)

**Gap closure, Wave 1** *(from 01-VERIFICATION.md: 2 gaps, plus owner-selected CR-01 and WR-09)*
- [x] 01-12-PLAN.md — baseline/run.ps1: one build per cell (WR-09) and bounded, sampled publishes with recorded failures (TOOL-04)
- [x] 01-13-PLAN.md — SPIKE-REPORT.md Chefs provenance correction and ADR 0001 Uno 7 + ILLink 10.0.16 finding (gap 2, D-08)
- [x] 01-14-PLAN.md — text oracle: ICU break iteration inside the pinned scope (CR-01), SPIKE-05 evidence regenerated (SPIKE-05)

**Gap closure, Wave 2** *(blocked on 01-12 and 01-13)*
- [x] 01-15-PLAN.md — Gallery default trimmed: bounded re-attempt, ILLink diagnosis, capped mitigation ladder, then 5 traced runs or owner escalation (gap 1, TOOL-04)

**Gap closure, Wave 3** *(blocked on 01-15 measuring gallery-default)*
- [ ] 01-16-PLAN.md — Gallery aggressive trimmed with the proven configuration, then BASELINE/SPIKE-REPORT/ADR 0001/01-10-SUMMARY made consistent (gap 1, TOOL-04) — superseded: owner accepted the TOOL-04 override (option 1), 2026-12-16

### Phase 2: Object Model and API Model
**Goal**: A single non-generic object model (class model, value-precedence property store with the animation level, trees, routed events, pump-driven dispatcher) exists, generated from one API model, with the projection day-one rules built in and tracking tooling guarding every ported file.
**Depends on**: Phase 1
**Requirements**: OBJM-01, OBJM-02, OBJM-03, OBJM-04, OBJM-05, OBJM-06, OBJM-07, OBJM-08, OBJM-09, TREE-01, TREE-02, TREE-03, ABI-01, ABI-03, TOOL-01, TOOL-02
**Success Criteria** (what must be TRUE):
  1. A Rust test sets one property from every source (default, inherited, style or template setter, local, animation), clears each in turn, and the effective value and change-callback order match the ported upstream precedence matrix, including attached properties and inheritance of DataContext, FlowDirection, font properties and RequestedTheme along the tree.
  2. A type is created by name from generated static tables with no per-type startup registration. `Thickness="1,2"`, `GridLength`, brush-from-string and a geometry path string convert to values, and an observable collection raises change notifications to a registered observer.
  3. Work posted from another thread and `DispatcherTimer` ticks run only inside `pump` on a fake clock, and dropping a 10k-node tree returns live-object counters to zero with no strong cycles.
  4. Loaded, Unloaded, enter and leave fire in WinUI's order on a built tree, `FindName` resolves per template and UserControl name scope, and a routed event bubbles, honours `Handled`, and reaches `AddHandler(handledEventsToo)` handlers.
  5. A C test harness built only against the generated header creates an object, sets and gets a property by stable ID, stores a `Foreign` custom-property value, receives a change callback, and gets a stale-handle status for a freed handle. The port tracker reports members present, upstream tests ported and tests passing per file, and CI rejects `todo!`, `unimplemented!` and unwaived `#[ignore]`.
**Plans**: 21/21 plans complete (9 waves; the 10 topics above, split to 2-3 tasks per plan; plus 4 gap-closure plans in 2 waves)

Plans:
- [x] 02-21-PLAN.md

**Wave 1**
- [x] 02-01-PLAN.md — W1: Workspace fold with the core crates, `todo!`/`#[ignore]` stub gate, port tracker, deviations register, CI gates (TOOL-01, TOOL-02)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 02-02-PLAN.md — W2: api-gen schema and generator (enums, structs, events, overloads, attached merge, defaults overlay) writing into uno-meta (ABI-01)
- [x] 02-03-PLAN.md — W2: Value types and string converters incl. geometry mini-language and Uri in uno-types (OBJM-06)
- [x] 02-04-PLAN.md — W2: Lifetime - object header with pin bit, Strong/Weak, iterative release, foreign refs, tracker hook, Miri CI (OBJM-09)
- [x] 02-05-PLAN.md — W2: DispatcherQueue, DispatcherTimer, RunAsync over the pump on a fake clock (OBJM-08)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 02-06-PLAN.md — W3: XamlOM extractor and full API model regenerated with IDs kept (ABI-01)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 02-07-PLAN.md — W4: Metadata lookup, base chaining, dynamic type/property range (OBJM-01)
- [x] 02-08-PLAN.md — W4: WinUI default values extracted and checked against Uno (OBJM-03, ABI-01)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 02-09-PLAN.md — W5: Property store core - Value, DependencyObject/Property, ClassVTable, callbacks, custom DPs with Foreign values, SolidColorBrush (OBJM-03, ABI-03, OBJM-06)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 02-10-PLAN.md — W6: Full precedence stack with animation level, ReadLocalValue, GetAnimationBaseValue (OBJM-02, OBJM-03)
- [x] 02-11-PLAN.md — W6: Observable collections, DependencyObjectCollection, ItemCollection (OBJM-07)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 02-12-PLAN.md — W7: Element types, Parent, VisualTreeHelper, activation by name (TREE-01, OBJM-01)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 02-13-PLAN.md — W8: Routed events, enter/leave, Loaded/Unloaded ordering, 10k live-tree teardown (TREE-03, TREE-01, OBJM-09)
- [x] 02-14-PLAN.md — W8: uno-capi slice with handle table and a C harness in CI (ABI-01, ABI-03)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 02-15-PLAN.md — W9: Attached and inherited properties, text formatting family, theme walk (OBJM-04, OBJM-05)
- [x] 02-16-PLAN.md — W9: Name scopes and FindName (TREE-02)

**Gap closure** *(from 02-VERIFICATION.md, gaps_found 5/9)*
- [x] 02-17-PLAN.md — G1: Reject self, ancestor and already-parented Content via a pre-mutation `ClassVTable::validate_set`; owner-guarded collection removals (TREE-01, OBJM-09)
- [x] 02-18-PLAN.md — G1: Process-unique handles keyed by owning UI thread; posted releases applied only by the owner's pump (ABI-01)
- [x] 02-19-PLAN.md — G2: IsTextScaleFactorEnabled in the text formatting family; subtype-aware owner checks (OBJM-05)
- [x] 02-20-PLAN.md — G1: Tracker extractor scans past all attributes, `--check` rejects awaiting on completed plans, stale dispositions fixed (TOOL-01, TOOL-02)

### Phase 3: Layout, Composition, Text and First Pixels
**Goal**: A tree of elements measures, arranges, records and paints real text and graphics through Skia into a headless raster target and a live Win32 window, driven only by the pump.
**Depends on**: Phase 2
**Requirements**: LAYT-01, LAYT-02, LAYT-06, LAYT-07, LAYT-08, LAYT-09, LAYT-10, REND-01, REND-02, REND-03, APP-03, APP-04
**Success Criteria** (what must be TRUE):
  1. A Grid, StackPanel, Canvas, Border, RelativePanel and VariableSizedWrapGrid tree measures and arranges with results matching the ported upstream layout tests at 100, 125, 150 and 175 percent scale with layout rounding, and a handler that re-dirties layout on every pass is stopped by the cycle guard instead of hanging.
  2. A TextBlock scene (wrapping, trimming, MaxLines, line height, inlines, right-to-left text, font fallback) measures to the same widths and heights as Uno on the SPIKE-05 corpus at two DPIs.
  3. One scene with shapes, solid, gradient and image brushes, PNG, JPEG, WebP and GIF images, clips, transforms, CornerRadius clipping and opacity renders within the diff tolerance identically in the headless host and in a live Win32 window, and changing a brush color repaints its owners without a tree rebuild.
  4. The headless host, driven by a fake clock, produces deterministic frames for golden-image tests through the Phase 1 harness, and the Win32 host paces frames from the display. In both, the core creates no thread, never blocks and never reads the clock directly.
  5. The build links one Skia and one shaper, and no Skia type appears above the `uno-skia` trait.
**Plans**: 30/30 plans complete (1 gap-closure plan pending: 03-30)

Plans:
**Wave 1**
- [x] 03-01-PLAN.md — uno-skia-sys joins the workspace, verified Skia fetch, Phase 3 crate graph, `skia-gate` and `core-purity` gates (REND-02)
- [x] 03-02-PLAN.md — Uno layout oracle at four scales and uno-capture scene registry (LAYT-01, REND-03)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 03-03-PLAN.md — `uno-gfx` drawing seam and Skia backend core: record/replay, clips, paths, shaders (REND-02)
- [x] 03-04-PLAN.md — Measure/Arrange slots and wrappers in f32, margin/alignment/min/max, WinUI layout rounding (LAYT-01, LAYT-10)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 03-05-PLAN.md — Skia fonts and glyph runs, sk_codec image decoding with caps, filters (REND-02, LAYT-09)
- [x] 03-06-PLAN.md — Layout manager loop, 250-iteration cycle guard, SizeChanged/LayoutUpdated, XamlRoot scale (LAYT-01, LAYT-10)
- [x] 03-07-PLAN.md — Composition layer: lean objects, visuals, brushes, damage, Send frame snapshot (REND-01)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 03-08-PLAN.md — Composition types in the API model and two-variant C ABI handles (REND-01)
- [x] 03-09-PLAN.md — Border, StackPanel and Canvas layout (LAYT-02)
- [x] 03-10-PLAN.md — `ms-appx:///` resolver, host asset loader, BitmapImage, DPI qualifiers (LAYT-09)
- [x] 03-11-PLAN.md — Win32 winit host: render thread, software and GL contexts, DwmFlush pacing (APP-03)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 03-12-PLAN.md — Element visuals, frame pipeline, Border painting, headless host and first goldens (APP-04, REND-01, LAYT-02)
- [x] 03-13-PLAN.md — Text foundations: harfrust shaping, ICU4X segmentation/bidi, fontique fonts and fallback (REND-03)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 03-14-PLAN.md — UnicodeText layout: wrapping, trimming, MaxLines, line height, shaped-run cache (REND-03)
- [x] 03-15-PLAN.md — Grid and definitions, Uno Grid suites, panels golden (LAYT-02)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 03-16-PLAN.md — TextBlock with inlines, corpus metrics through the element, text golden (REND-03)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 03-17-PLAN.md — RelativePanel and VariableSizedWrapGrid (LAYT-02; WrapGrid moved to LAYT-11, a later version)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 03-18-PLAN.md — Viewbox, ContentPresenter, ItemsPresenter, ScrollContentPresenter (LAYT-02)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 03-19-PLAN.md — Transforms, clips, opacity, FlowDirection, CornerRadius clipping, TransformToVisual (LAYT-06, LAYT-10)

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 03-20-PLAN.md — Brushes with live invalidation, gradients, XamlCompositionBrushBase (LAYT-08)

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 03-21-PLAN.md — Shapes and geometry with stroke styles (LAYT-07)

**Wave 13** *(blocked on Wave 12 completion)*
- [x] 03-22-PLAN.md — Image element and ImageBrush, GIF animation from host time (LAYT-09, LAYT-08)

**Wave 14** *(blocked on Wave 13 completion)*
- [x] 03-23-PLAN.md — Combined criterion-3 scene in headless and Win32, Win32 element hosting, hello draws, size re-measure (APP-03, APP-04)

**Gap closure, Wave 1** *(from 03-VERIFICATION.md; plans independent, disjoint crates)*
- [x] 03-24-PLAN.md — Multi-paragraph bidi: runs from every paragraph, fail-safe shaping walker, TextBlock "\n"/LineBreak oracle row (REND-03, C-CR-01)
- [x] 03-25-PLAN.md — Grid always invalidates measure on definition change (WinUI semantics), clear/re-add regression (LAYT-02, B-CR-01)
- [x] 03-26-PLAN.md — ShapeVisual dependency registered shape -> visual, unregistered on remove/clear (REND-01, C-CR-02)

**Gap closure (UAT), Wave 1** *(from 03-UAT.md; plans independent, disjoint files)*
- [x] 03-27-PLAN.md — GL: clamp samples to Skia's max in SkiaGlTarget::begin, fewest-samples WGL config (APP-03, G-03-1)
- [x] 03-28-PLAN.md — Live hello window adds animated.gif outside the golden scene (APP-03, LAYT-09, G-03-2)
- [x] 03-29-PLAN.md — Dev-profile opt-level for uno-host-win32, README note on RDP 32 Hz composition (APP-03, G-03-3)
- [x] 03-30-PLAN.md — image-diff `--policy`, GL tolerance frozen from a GPU-machine measurement, README GL figures (APP-03, TOOL-06, G-03-4)

### Phase 4: Styling, Templating, Animation and Binding
**Goal**: Controls can be styled, themed, templated, animated and bound the WinUI way: a ControlTemplate built from code changes visual state through the VisualStateManager, and a theme flip re-resolves every live `ThemeResource`.
**Depends on**: Phase 3
**Requirements**: RES-01, RES-02, RES-03, RES-04, RES-05, TMPL-01, TMPL-02, TMPL-03, TMPL-04, TMPL-05, BIND-01, BIND-02, BIND-04, ANIM-01, ANIM-02, ANIM-03, ANIM-04
**Success Criteria** (what must be TRUE):
  1. Programmatically built resource dictionaries (merged, theme dictionaries, lazy, `x:Shared`) resolve keys in WinUI's lookup order, including from inside a template. Implicit type-keyed and `BasedOn` styles apply at style precedence, and a default style found through `DefaultStyleKey` and `Generic.xaml` lookup applies at built-in-style precedence.
  2. Flipping `RequestedTheme` at application and element level changes the colors of a sample of already-realised `ThemeResource` consumers (inside instantiated templates and on brushes), fires `ActualThemeChanged`, and leaves `StaticResource` values unchanged.
  3. A storyboard on the fake clock honours BeginTime, Duration, AutoReverse, RepeatBehavior, FillBehavior, SpeedRatio, Pause, Seek and Completed; animated values sit at the animation precedence level and revert to the base value when the animation stops; the theme animations and transitions used by the Fluent templates run.
  4. A templated control built from code shows `TemplateBinding` flow, `OnApplyTemplate` after first Measure, `GetTemplateChild` by WinUI part name and `TemplateSettings` values. `GoToState` applies the state's setters, storyboards and transitions and raises CurrentStateChanging and CurrentStateChanged. A missing part or state degrades as WinUI does and fails the build in strict CI mode. A DataTemplate chosen by a DataTemplateSelector realises content for a bound item.
  5. `{Binding}` with dotted paths, indexers, all modes, converters, `RelativeSource` (Self, TemplatedParent), FallbackValue, TargetNullValue and UpdateSourceTrigger follows property-change and observable-collection notifications, and a broken path reports a binding diagnostic instead of failing silently.
**Plans**: 18/18 plans complete (wave-parallelised; the workspace `Cargo.toml` and the shared `uno-props`/`uno-element` seams land once in 04-01 so later plans touch disjoint files; gap closure 04-15..04-18 after verification and review)

Plans:
**Wave 1**
- [x] 04-01-PLAN.md — Foundation: `uno-styling`/`uno-anim`/`uno-binding` scaffolds + workspace deps, `uno-props` seams F-1..F-7 (expression map, diagnostics sink, namescope move, theme walk over properties, struct values, internal read-only set, direct-event raise), API-model patches (`Application` D-01a, markup types, `DefaultStyleKey`), tracker re-disposition (RES-05, BIND-04)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 04-02-PLAN.md — ResourceDictionary: merged/theme dictionaries, lazy, `x:Shared`, WinUI lookup order, template definition scopes, implicit type-keyed walk (RES-01)
- [x] 04-03-PLAN.md — Animation engine: Timeline/Storyboard/TimeManager on the fake clock, `frame()` tick, animation precedence, handoff, dependent/independent seam (ANIM-01, ANIM-04)
- [x] 04-04-PLAN.md — Binding sources: `BindableObject` trait + `ExternalObjectReference` (D-03), PropertyPathParser, per-step listeners, collection notification (BIND-01 path half, BIND-02)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 04-05-PLAN.md — ThemeResource live re-resolution, system-settings provider (D-02), `Application` + D-13 deviation, `DebugSettings`, `ActualTheme`/`ActualThemeChanged` (RES-02, RES-05)
- [x] 04-06-PLAN.md — Animation types: Double/Color/Point/Object animations, every key-frame family, 11 easing functions, KeySpline (ANIM-02)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 04-07-PLAN.md — Binding expressions: modes, converters, Fallback/TargetNull, UpdateSourceTrigger, RelativeSource/ElementName, DataContext activation; binding diagnostics + `DebugSettings.BindingFailed` (D-04a) (BIND-01, BIND-04)
- [x] 04-09-PLAN.md — Theme animations and generator transitions: the full API-model `*ThemeAnimation` set, ThemeGenerator, TransitionCollection, Content/EdgeUI/Popup/Pane/Brush/Scalar/Vector3 transitions (ANIM-03, D-07)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 04-08-PLAN.md — Style: TargetType/BasedOn/sealing, implicit styles, `DefaultStyleKey` generic-dictionary registry, built-in styles on Control enter (RES-03, RES-04)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 04-10-PLAN.md — Templates: `TemplateFactory` recipe (D-05), lazy ApplyTemplate, OnApplyTemplate timing, GetTemplateChild, TemplateBinding, ContentControl default template, TemplateSettings, DataTemplate/ItemsPanelTemplate objects (TMPL-01, TMPL-02, TMPL-03)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 04-11-PLAN.md — VisualStateManager: GoToState, animation-precedence setters, VisualTransitions, State/Adaptive triggers, CurrentStateChanging/Changed, CustomVisualStateManager (TMPL-04)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 04-12-PLAN.md — Layout transitions: Entrance/AddDelete/Reposition/Reorder from the layout pass, TransitionTarget (ANIM-03, D-07 completion)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 04-13-PLAN.md — DataTemplateSelector realisation and the minimal non-virtualizing ItemsControl: ItemTemplate/ItemContainerStyle/ItemsPanel, GroupStyle storage, ContentPresenter content path (TMPL-05)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 04-14-PLAN.md — Phase integration suites: template-internal theme flips, state-change suite with transitions and theme animations, strict-diagnostics suites (D-06), full phase gate + VALIDATION map (RES-02, RES-05, TMPL-04, ANIM-03)

**Gap closure** *(from 04-VERIFICATION.md and 04-REVIEW.md; owner decisions G-01, G-02; wave 1 = 04-15, 04-16, 04-18; wave 2 = 04-17)*
- [x] 04-15-PLAN.md — Fix CR-01: animated ThemeResource setter unregisters by its own theme-listener token, with a token-sweeping regression test (RES-02, RES-05)
- [x] 04-16-PLAN.md — Fix WR-01, WR-04, WR-05: Storyboard non-timeline guard and failed-Begin unenrolment; BindingExpression DataContext observer release on drop/unparent (BIND-01, ANIM-01)
- [x] 04-17-PLAN.md — Raise the windows size budget to the measured 4,011,008 bytes (G-01), re-run the full gate, flip review dispositions (RES-02, RES-05)
- [x] 04-18-PLAN.md — Fix WR-02, WR-03: cancel an in-flight delete leave on re-add; prune dead PointerUp completion links (ANIM-03)

### Phase 5: Input, Focus, Gestures and Popups
**Goal**: Pointer, touch, pen, keyboard, focus and IME input reach elements through hit testing and routed events exactly as in WinUI, with a manipulation engine and a popup layer ready for the controls, and the pump-driven host contract complete.
**Depends on**: Phase 3
**Requirements**: TREE-04, TREE-05, TREE-06, TREE-07, TREE-08, TREE-09, ABI-05
**Success Criteria** (what must be TRUE):
  1. Mouse, touch and pen streams from the live Win32 host and from a headless synthetic source produce enter, exit, move, pressed, released and wheel events in WinUI order with pointer capture, honouring IsHitTestVisible, clips, transforms and shape geometry, and the cursor follows the element under it.
  2. Tapped, DoubleTapped, RightTapped and Holding fire from raw pointers, and a manipulation with inertia on a test surface moves and decays as the ported upstream and Uno reference values specify.
  3. Keyboard events route to the focused element, KeyboardAccelerators and access keys fire, Tab and XY navigation follow WinUI's order, and FocusState, GettingFocus, LosingFocus and focus visuals behave as upstream tests specify.
  4. A Popup opens on the popup root above content, light-dismisses on an outside press, and ToolTip and Flyout/MenuFlyout placement flips at window edges as upstream tests specify.
  5. Typing with an active IME composition (for example Japanese) on Win32 shows composition text and commits it at the caret. A host that only calls `core_init`, `core_pump`, `core_next_wake`, `core_post`, `window_input` and `window_frame` drives every path above; the core never owns a loop, blocks or spawns a thread.
**Plans**: 30/30 plans complete

Plans:
**Wave 1**
- [x] 05-27-PLAN.md
- [x] 05-28-PLAN.md — CR-02: reject an already-live root visual end to end to the C ABI; WR-04, WR-05, IN-04 (TREE-08, ABI-05)
- [x] 05-29-PLAN.md — CR-01: hide a flyout only when its placement target or an ancestor leaves; WR-01, WR-02, IN-02, IN-03; WR-03 kept as WinUI does it (TREE-08)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 05-30-PLAN.md — Full gate and size budget on the integrated tree; record the 05-REVIEW triage (all phase requirements)

**Gap closure (05-VERIFICATION CR-01/CR-02)** *(wave 1 = 05-28, 05-29, disjoint files; wave 2 = 05-30)*

**Wave 1**
- [x] 05-01: Wave 1 - Hit testing: IsHitTestVisible, clip- and transform-aware walk, shape geometry, `FindElementsInHostCoordinates` (TREE-07)
- [x] 05-02: Wave 1 - Host contract types (`UnoInputEvent`, `UnoHostServices`), routed-event payload slot, API-model input types (ABI-05, TREE-04)
- [x] 05-03: Wave 1 - `uno-input` crate and the gesture recogniser engine: Tapped, DoubleTapped, RightTapped, Holding (TREE-05)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 05-04: Wave 2 - Pointer routing through `window_input`: enter/exit/move/pressed/released/wheel/cancel in WinUI order (TREE-04)
- [x] 05-05: Wave 2 - Manipulation engine with inertia, the hidden dependency of every scrolling control (TREE-05)
- [x] 05-24: Wave 2 - `awaiting:phase5` tracker triage to plans and owning phases (TREE-04, TREE-08)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 05-06: Wave 3 - Pointer capture, cursor resolution, headless `Finger`/`Mouse`/`Pen`/keyboard injection helper (TREE-04)
- [x] 05-07: Wave 3 - C# gesture oracle and the Rust replay within a recorded tolerance (TREE-05)
- [x] 05-08: Wave 3 - C ABI pump-driven host contract: `uno_next_wake`, `uno_post`, `uno_window_*`, `uno_host_services_install`, header and C harness (ABI-05)
- [x] 05-09: Wave 3 - Win32 `WM_POINTER` window hook, cursor, OS-injection test (TREE-04)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 05-10: Wave 4 - Gesture and manipulation routed events on `UIElement` (TREE-05)
- [x] 05-11: Wave 4 - Win32 keyboard mapping and window metric/activation events (TREE-06)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 05-12: Wave 5 - FocusManager core: Focus, FocusState, GettingFocus/LosingFocus/GotFocus/LostFocus (TREE-06)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 05-13: Wave 6 - Keyboard routing: PreviewKeyDown/KeyDown/KeyUp, CharacterReceived, key state (TREE-06)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 05-14: Wave 7 - Text-input client seam and the sample edit element with composition rendering (TREE-09)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 05-15: Wave 8 - Tab navigation and focus visuals (TREE-06)
- [x] 05-16: Wave 8 - Win32 IME through IMM32 in the window hook (TREE-09)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 05-17: Wave 9 - XY focus navigation (TREE-06)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 05-18: Wave 10 - KeyboardAccelerator: matching, scope, ProcessKeyboardAccelerators (TREE-06)

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 05-19: Wave 11 - Popup, PopupRoot and light dismiss (TREE-08)

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 05-25: Wave 12 - Popup target placement, in-window constraint, GetOpenPopups and remaining popup tests (TREE-08)

**Wave 13** *(blocked on Wave 12 completion)*
- [x] 05-20: Wave 13 - FlyoutBase and Flyout: lifecycle, placement, edge flipping (TREE-08)

**Wave 14** *(blocked on Wave 13 completion)*
- [x] 05-26: Wave 14 - MenuFlyout open/close/placement, D-09 record and Uno flyout tests (TREE-08)

**Wave 15** *(blocked on Wave 14 completion)*
- [x] 05-21: Wave 15 - ToolTip and ToolTipService (TREE-08)

**Wave 16** *(blocked on Wave 15 completion)*
- [x] 05-22: Wave 16 - Access keys: display mode, scopes, AccessKeyManager (TREE-06)

**Wave 17** *(blocked on Wave 16 completion)*
- [x] 05-23: Wave 17 - KeyTip visuals for access keys with WinUI placement (TREE-06)

### Phase 6: XAML Loader, Fluent Theme and Readiness Gate
**Goal**: Real WinUI XAML (the Fluent `generic.xaml` and the Themes templates) loads at runtime into the Rust object model, a templated Button reacts to input, an application launches, and the C ABI proves it can host a foreign subclass before the control wave starts.
**Depends on**: Phase 4, Phase 5
**Requirements**: XAML-01, XAML-02, XAML-03, XAML-04, XAML-07, RES-06, RES-07, TMPL-06, APP-01, APP-05, ABI-02, ABI-04
**Success Criteria** (what must be TRUE):
  1. Material's `AppBarButton.xaml` and the Fluent Button section of `generic.xaml` load through `XamlReader.Load`, `Application.LoadComponent` and dictionary-from-URI, and the resulting templated Button changes visual state on hover, press, focus and disabled with WinUI's exact part and state names.
  2. The Themes (127 files) and Toolkit (49 files) XAML corpus parse into the IR, platform prefixes and `mc:Ignorable` resolve per the Rust platform id, and every unknown type, property or converter is listed in a ranked report that contains only deferred v2 controls.
  3. A parse error reports file, line and column as `XamlParseException`, and strict-diagnostics mode turns an unresolved `Storyboard.TargetName`, `TemplateBinding`, `ThemeResource` key or VSM state into a failing CI check.
  4. An `Application` subclass launches a Window and loads resources from `ms-appx:///`, `x:Uid` strings localise from `.resw`, an `x:Load` element realises on `FindName`, and Clipboard, UISettings, DisplayInformation, Launcher, ApplicationData and ResourceLoader are callable, with unsupported areas returning a typed `NotSupported` error.
  5. A C test program (no Rust, no C#) subclasses `Control` with an `on_measure` callback and a `Foreign`-typed custom property, loads a template from XAML text, binds to a foreign view-model, handles `Click`, and tears down with live-object counters at zero. If it fails, the object model changes before Phase 7.
**Plans**: 14/14 plans complete (4 gap-closure plans)

Plans:
**Wave 1**
- [x] 06-01: XAML front end - scanner, parser and backend-neutral typed IR with property elements, content properties, implicit collections, `xmlns` and `using:`, all `x:` directives (XAML-01)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 06-02: Markup extensions - StaticResource, ThemeResource, Binding, TemplateBinding, RelativeSource, `x:Null`, `x:Type`, custom MarkupExtension (XAML-02)
- [x] 06-03: Conditional XAML - `mc:Ignorable` and platform prefixes resolved before object-graph building (XAML-03)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 06-04: Runtime loader - object-graph builder, `XamlReader.Load`, `Application.LoadComponent`, dictionary-from-URI and from string, full type registry, template content as a replayable factory (XAML-04)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 06-05: Parse diagnostics with line and column, and strict mode for CI (XAML-07)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 06-06: Deferred instantiation - `x:Load`, `x:DeferLoadStrategy`, ElementStub, FindName realisation (TMPL-06)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 06-07: Resource loading - `ms-appx:///`, `ms-resource:`, `x:Uid` and `.resw`, asset qualifiers, embedded fonts (RES-07)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 06-08: Application and Window lifecycle (OnLaunched, Resources, RequestedTheme, UnhandledException), and the minimal `Windows.*` subset with typed NotSupported elsewhere (APP-01, APP-05)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 06-09: Fluent theme as XAML data - `generic.xaml`, `*_themeresources.xaml`, density styles, tokens, corpus parse and ranked-unknowns report, template-contract suite, first templated Button end to end (RES-06)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 06-10: Projection-readiness gate - metadata provider for host types, subclassable bases with native-to-host callbacks, the C test program (ABI-02, ABI-04)

**Cross-cutting constraints:** <!-- gsd:generated -->
- No row is flipped to `ported` without a real assertion

**Gap closure, wave 1** *(disjoint files)*
- [x] 06-11: G-06-01 SC2 owner override - attribution gate in `corpus-unknowns --check`, every unknown classed by delivering phase or deferred-v2, deviation record (XAML-07, RES-06)
- [x] 06-12: G-06-02 port-status part 1 - the 6 stale Given_ResourceDictionary rows ported or re-pointed to their real Phase 7/8 plans (XAML-04, RES-06, RES-07)
- [x] 06-13: G-06-03 size budget - measure the MSVC 14.52 toolset share vs Phase 6 code, then raise the Windows budget as a G-01 extension (APP-01, XAML-04)

**Gap closure, wave 2** *(blocked on 06-12)*
- [x] 06-14: G-06-02 port-status part 2 - the 15 stale Flyout/MenuFlyout/ToolTip/ElementTheme rows ported or re-pointed; port-status --check green (APP-05, RES-06)

### Phase 7: Controls Wave 1 - Primitives, Scrolling and Items Machinery
**Goal**: Tier 1 primitives, scrolling, virtualisation, navigation and the automation peer tree are ported, each control shipping its peer, TemplateSettings, exact part names, GoToState call sites and upstream tests in the same pass.
**Depends on**: Phase 6
**Requirements**: CTRL-01, CTRL-04, LAYT-03, LAYT-04, LAYT-05, A11Y-01, APP-02
**Success Criteria** (what must be TRUE):
  1. Every Tier 1 control passes the data-driven template-contract suite on the real Themes XAML (expected parts exist, every state `GoToState` requests exists, setter targets change value), with its automation peer, TemplateSettings and ported upstream tests present and zero stubs or ignored tests.
  2. A ScrollViewer scrolls by wheel, drag, keyboard and touch inertia, applies snap points and chaining, honours BringIntoView, and raises EffectiveViewport changes as ported upstream tests specify; ScrollBar, Thumb and RepeatButton behave.
  3. A stress page with 100,000 templated items in an ItemsStackPanel and in an ItemsRepeater (StackLayout, UniformGridLayout, FlowLayout) materialises only visible containers, recycles them on scroll, and records memory and frame time for later comparison with the Phase 1 baseline.
  4. A Frame navigates forward and back between Pages with the back stack and NavigationCacheMode as upstream tests specify.
  5. The automation peer tree can be walked from the window root, exposes Scroll, Grid, Window and Text patterns where the Tier 1 controls support them, and reads `AutomationProperties.*` attached properties.
**Plans**: 41/41 plans complete
**UI hint**: yes

Plans:
**Wave 1**
- [x] 07-02: Per-control module checklist and data-driven template-contract suite with `template-contract --extract/--check` (CTRL-04)
- [x] 07-10: Foundation - one API-model batch (full Repeater family incl. LinedFlowLayout/SelectionModel/IndexPath/ItemCollectionTransition* per D-08a, ImageIcon, RepeaterAutomationPeer, AutomationPeer `*Core` via the extractor) and seven family vtable registries (A11Y-01, LAYT-04)
- [x] 07-11: CompositionTarget.Rendering and the phased-work hook in `prepare_frame` (LAYT-05, LAYT-04)
- [x] 07-12: Phase 7 test-queue triage to owning plans and `port-status --closed-phase` (CTRL-04)
- [x] 07-14: EffectiveViewport walk and StartBringIntoView on the base types (LAYT-05)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 07-01: Automation peer infrastructure - creation slot, AutomationPeer, FrameworkElementAutomationPeer, window-root walk entry, AutomationProperties (A11Y-01)
- [x] 07-07: ItemsControl generator host, ItemContainerGenerator, VirtualizingPanel (LAYT-03)
- [x] 07-08: ItemsRepeater spine - ViewManager, ItemsSourceView, Layout and its three context types (LAYT-04)
- [x] 07-20: Panel family completion and Phase 3 composition carry-overs (CTRL-01)
- [x] 07-24: TextBlock feature rows - highlighters, direction, trimming, inlines; TextHighlighter/InlineUIContainer modules (CTRL-01)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 07-03: Tier 1 content controls - Control, ContentControl, ContentPresenter, UserControl, Border, Viewbox (CTRL-01)
- [x] 07-04: Shapes and Image controls with peers and tests (CTRL-01)
- [x] 07-05: Page, Frame, back stack, NavigationCacheMode, navigation state, no-peer walk (APP-02)
- [x] 07-13: Uno managed direct-manipulation seam in the input manager (LAYT-05)
- [x] 07-15: Automation pattern dispatch (ten patterns), event raising, ButtonBaseAutomationPeer (A11Y-01)
- [x] 07-21: Icon controls and icon sources (CTRL-01)
- [x] 07-33: ItemsRepeater ElementManager, VirtualizationInfo, element events, InspectingDataSource (LAYT-04)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 07-09: Popup and ToolTip controls on the Phase 5 popup layer (CTRL-01)
- [x] 07-16: Thumb, RepeatButton, RangeBase with peers (CTRL-01, LAYT-05)
- [x] 07-22: TextBlock automation peer and Text pattern (A11Y-01, CTRL-01)
- [x] 07-23: Image surface release rows (CTRL-01)
- [x] 07-34: ItemsRepeater element factories - ItemTemplateWrapper, ElementFactory, RecyclePool, RecyclingElementFactory, DataTemplate as IElementFactory (LAYT-04)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 07-17: ScrollBar with peer and contract (CTRL-01, LAYT-05)
- [x] 07-31: Repeater layouts - ViewportManager, FlowLayoutAlgorithm, StackLayout, UniformGridLayout, FlowLayout (LAYT-04)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 07-06: ScrollViewer core - Uno managed engine, wheel scrolling, ScrollViewer contract, no-ScrollPresenter deviation (LAYT-05, CTRL-01)
- [x] 07-35: IndexPath and SelectionModel (LAYT-04, D-08a)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 07-36: LinedFlowLayout regular path and item aspect ratios (LAYT-04, D-08a)
- [x] 07-40: ScrollViewer drag/touch inertia, keyboard, ChangeView and scroll API (LAYT-05, CTRL-01)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 07-18: ScrollViewer EffectiveViewport, BringIntoView, focus, ScrollViewerAutomationPeer (LAYT-05, A11Y-01)
- [x] 07-37: LinedFlowLayout ItemsInfoRequested and fast path (LAYT-04, D-08a)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 07-25: Scroll anchoring and scroll chaining (LAYT-05)
- [x] 07-26: ItemsStackPanel realisation on the ModernCollectionBasePanel core (LAYT-03)
- [x] 07-38: LinedFlowLayout locked items and upstream tests (LAYT-04, D-08a)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 07-19: Snap points and zoom (LAYT-05)
- [x] 07-39: ItemCollectionTransition family, TransitionManager, LinedFlowLayout transition provider (LAYT-04, D-08a; owner checkpoint on animation mechanism)
- [x] 07-41: ItemsStackPanel window movement, visible indices, items lookup (LAYT-03)

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 07-27: ItemsStackPanel recycling, collection changes, snap points (LAYT-03)
- [x] 07-30: ItemsRepeater ScrollViewer integration, ScrollHost, phasing, RepeaterAutomationPeer (LAYT-04)

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 07-28: ItemsWrapGrid (LAYT-03)

**Wave 13** *(blocked on Wave 12 completion)*
- [x] 07-29: OrientedVirtualizingPanel and VirtualizingStackPanel (LAYT-03)

**Wave 14** *(blocked on Wave 13 completion)*
- [x] 07-32: 100k-item stress harness and record, Win32 mount, Phase 7 completion gate (LAYT-03, LAYT-04, CTRL-04)

### Phase 8: Controls Wave 2 - Interactive Controls and the Catalog
**Goal**: Every Tier 2 control plus NavigationView and TabView behaves like WinUI under the ported Fluent theme and is shown in a control catalog on Skia Desktop that passes accessibility and theme checks.
**Depends on**: Phase 7
**Requirements**: CTRL-02, CTRL-03, A11Y-02
**Success Criteria** (what must be TRUE):
  1. The catalog runs on Skia Desktop with the ported Fluent theme and has a page for each Tier 2 control, NavigationView and TabView; hover, press, focus, disabled and checked states visibly differ, and the template-contract suite, ported upstream tests and stub-detector pass for every one of them.
  2. Every catalog page can be operated with the keyboard alone with visible focus visuals, and flipping to high-contrast themes, Light and Dark, and larger text scaling leaves no clipped or invisible content, with golden images within tolerance of reference renders.
  3. TextBox, PasswordBox, NumberBox and AutoSuggestBox edit text with caret, selection, clipboard and IME composition, and selection indices stay correct for emoji and surrogate pairs.
  4. ComboBox, ListView, GridView, FlipView, Flyout, MenuFlyout and ContentDialog open, place, select and dismiss as ported upstream tests specify, and each control's AutomationPeer reports its Invoke, Toggle, Selection, Value, RangeValue or ExpandCollapse pattern.
**Plans**: 64/64 plans executed (ROADMAP 08-01..08-10 split along the research sizing seams; mapping in each plan objective; 08-22..08-51 are gap-closure plans from 08-VERIFICATION.md G1..G10; 08-52..08-60 fix the shared root causes named in the 08-35/08-38..08-42 golden hand-offs; 08-61 closes the live Win32 host gaps, and 08-62..08-64 address G11..G13 from independent verification)
**UI hint**: yes

Plans:
**Wave 1**
- [x] 08-01: Foundation - one API-model batch (40+ Tier 2 / NavigationView / TabView types), Phase 8 family registries, 74-row tracker re-disposition (CTRL-02, CTRL-03)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 08-02: Buttons and toggles - Button, HyperlinkButton, ToggleButton, CheckBox, RadioButton, ToggleSwitch (CTRL-02; ROADMAP 08-01)
- [x] 08-14: Layout controls - SplitView, Expander, InfoBar (CTRL-02; ROADMAP 08-07b)
- [x] 08-17: TabView - TabView, TabViewItem, TabViewListView, peers (CTRL-03; ROADMAP 08-09)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 08-03: Range and progress - Slider, ProgressBar, ProgressRing (CTRL-02; ROADMAP 08-02)
- [x] 08-15: NavigationView core - control, item, presenter, TemplateSettings, display modes (CTRL-03; ROADMAP 08-08a)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 08-04: Text-editing core + TextBox - TextEditModel, UTF-16 index bridge, caret/selection/clipboard/IME (CTRL-02; ROADMAP 08-03a)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 08-05: PasswordBox and NumberBox (CTRL-02; ROADMAP 08-03b)
- [x] 08-07: Selectors and lists A - Selector, ListViewBase, ListBox, ListView, GridView (CTRL-02; ROADMAP 08-04a)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 08-06: TextBlock selection, ParsedText, inline Hyperlink and TextCommandBarFlyout (CTRL-02; ROADMAP 08-03c)
- [x] 08-08: FlipView and MCBP carry-over - FlipView, grouping, drag reorder, sticky headers (CTRL-02; ROADMAP 08-04b)
- [x] 08-09: ComboBox - dropdown, placement, keyboard, peers (CTRL-02; ROADMAP 08-05a)
- [x] 08-18: A11Y-02 foundation - high-contrast system colors and in-place dictionary update, text-scale invalidation, Win32 WM_SETTINGCHANGE, A11Y-02/A11Y-03 scope decision (A11Y-02; ROADMAP 08-10)

**Wave 7** *(blocked on Wave 6 completion)*
- [x] 08-10: AutoSuggestBox (CTRL-02; ROADMAP 08-05b)
- [x] 08-11: MenuFlyout items and presenter - MenuFlyoutPresenter, MenuFlyoutItem family, Flyout retrofit (CTRL-02; ROADMAP 08-06a)

**Wave 8** *(blocked on Wave 7 completion)*
- [x] 08-12: ContentDialog - in-window modal, buttons, events, peer (CTRL-02; ROADMAP 08-06b)
- [x] 08-16: NavigationView completion - top mode, overflow, keyboard/focus, peers (CTRL-03; ROADMAP 08-08b)

**Wave 9** *(blocked on Wave 8 completion)*
- [x] 08-13: CommandBar and AppBarButton family - overflow through MenuFlyout (CTRL-02; ROADMAP 08-07a)

**Wave 10** *(blocked on Wave 9 completion)*
- [x] 08-19: Catalog app shell, settings and family XAML pages (A11Y-02; ROADMAP 08-10a)

**Wave 11** *(blocked on Wave 10 completion)*
- [x] 08-20: Catalog golden pipeline - uno-capture catalog scenes, tiered matrix, candidates (A11Y-02; ROADMAP 08-10b)

**Wave 12** *(blocked on Wave 11 completion)*
- [x] 08-21: Catalog accessibility pass, CI and Phase 8 tracker gate (A11Y-02, CTRL-02, CTRL-03; ROADMAP 08-10c; Desktop leg of TOOL-03, which closes in Phase 10)

**Gap closure** *(from 08-VERIFICATION.md and the golden hand-offs; gap waves GW1..GW11, each blocked on the previous)*

GW1:
- [x] 08-22: Fluent default text 14px (TextFormatting::CreateDefault) and template-scope StaticResource (G1; CTRL-02, A11Y-02)
- [x] 08-23: Realize x:DeferLoadStrategy/x:Load template parts from GetTemplateChild and visual states (G1; CTRL-02)
- [x] 08-25: AcrylicBrush and the Skia acrylic material, in scope by owner decision (G3; CTRL-03)

GW2:
- [x] 08-24: Synthetic hover drives ButtonBase PointerOver; 2 Given_InputManager rows (G3; CTRL-02, A11Y-02)
- [x] 08-27: FocusAsyncOperation, TryMoveFocusAsync, preventScroll; 9 focus rows (G6; A11Y-02)
- [x] 08-28: Loader string->IconElement/Uri, ContentProperty patches, plain-WinUI catalog pages (G8; CTRL-02)

GW3:
- [x] 08-26: CUIElement::CoerceIsEnabled and IsEnabled automation raise; 3 rows (G5; CTRL-02)
- [x] 08-29: Frame focus restore, pointer focus on empty space/ScrollViewer press; 7 rows (G6; A11Y-02)
- [x] 08-31: Uno symbol font, oracle list/TabView fixes, ProgressRing decision, re-capture 65 references (G1, G3; CTRL-02, CTRL-03, A11Y-02)
- [x] 08-32: XAML-page test harness in uno-theme-fluent tests; 2 rows (G8; CTRL-02)
- [x] 08-33: ListView/GridView header item types and GroupStyleSelector (G10; CTRL-02)

GW4:
- [x] 08-34: NavigationView OnRepeaterGettingFocus, ViewManager focus pinning, key scrolling; 8 rows (G7; CTRL-03, A11Y-02)
- [x] 08-35: Shared chrome draw (ContentPresenter/Border); Buttons and FlyoutsDialogs goldens (G2; CTRL-02)
- [x] 08-36: Theme walk: default text brush refreeze, ThemeResource re-resolution, VSM re-apply, HC background (G4; A11Y-02)
- [x] 08-37: Button/Flyout keyboard accelerators and automation action; 10 rows (G9; CTRL-02)
- [x] 08-51: MCBP group cache and grouped extent estimation (G10; CTRL-02)

GW5:
- [x] 08-30: ContentPresenter binding loop; LayoutSlot rows (G5; CTRL-02)
- [x] 08-38: RangeProgress chrome and goldens; ProgressRing regions excluded per ruling (G2; CTRL-02)
- [x] 08-39: TextInput/Dropdowns chrome and goldens; NumberBox theme row (G2, G4; CTRL-02, A11Y-02)
- [x] 08-40: CommandsLayout chrome and goldens (G2; CTRL-02)
- [x] 08-41: NavigationView left-compact and TabView content; goldens; NavigationView theme row (G2, G4; CTRL-03, A11Y-02)
- [x] 08-42: Toggles/Settings chrome and goldens; Buttons/FlyoutsDialogs HighContrast sheets (G2; CTRL-02, A11Y-02)
- [x] 08-43: Given_ElementTheme, FrameworkElement_ThemeResources and ToolTip theme rows (G4; A11Y-02)

GW6:
- [x] 08-44: Given_ThemeResource XAML rows and stale Phase 4 ResourceDictionary rows (G4; A11Y-02)
- [x] 08-45: Lists chrome, GridView wrapping and goldens (G2; CTRL-02)
- [x] 08-52: ValueBuffer repackaging (Double->GridLength, Color->Brush) and KeySpline converter (hand-off B; CTRL-02)
- [x] 08-53: TextBlock default foreground re-bake; text-scale fallback runs and small labels (hand-off C; CTRL-02, A11Y-02)
- [x] 08-54: ScrollContentPresenter hit test in bounds; initial focus on activation (hand-off E; CTRL-02, A11Y-02)
- [x] 08-55: CornerRadiusFilterConverter port and Fluent template corners (hand-off E; CTRL-02, CTRL-03)
- [x] 08-56: Expander initial expanded state/chevron; Ellipse edge compositing (hand-off E; CTRL-02)

GW7:
- [x] 08-46: Stale Phase 6 XamlReader Given_ElementTheme rows, first 20 of 38 (G4; A11Y-02)
- [x] 08-47: Grouped MCBP generate/arrange, sticky headers, grouped Lists page and golden (G10; CTRL-02)
- [x] 08-48: RenderTargetBitmap and ListViewItem disabled chrome; 3 CheckBox rows (G5; CTRL-02)

GW8:
- [x] 08-50: Remaining 18 stale Phase 6 Given_ElementTheme rows (G4; A11Y-02)
- [x] 08-57: Oracle alignment (pinned accent, settled storyboards, injected-input states, AnimatedIcon fallback, counted allow-list of Uno divergences) (hand-off A, F; CTRL-02, CTRL-03, A11Y-02)

GW9:
- [x] 08-58: Provider-supplied accent palette, generic.xaml system resources, setter ThemeResource scope, QueryIcon KnownGap removed (hand-off D; CTRL-02, A11Y-02)
- [x] 08-59: Re-capture all 65 catalog references; sidecar guard tightened and hash-frozen (hand-off A, F; CTRL-02, CTRL-03, A11Y-02)

GW10:
- [x] 08-60: Stamp hand-off rows; fix every residual pair; image-diff --all green (CTRL-02, CTRL-03, A11Y-02)
- [x] 08-61: Live Win32 host: shared package root for the symbol font, root visual background clear (Dark selected NavigationViewItem), live catalog smoke test in CI (CTRL-03, A11Y-02)

GW11:
- [x] 08-49: CI closed-phase coverage and full Phase 8 gate (CTRL-02, CTRL-03, A11Y-02)

GW12:
- [x] 08-62: Open and dismiss the catalog ContentDialog from an accessible shell action (G11, CTRL-02, CTRL-03, A11Y-02)
- [x] 08-63: Keep TextBox and PasswordBox carets visible across live theme changes (G12, CTRL-02, A11Y-02)

GW13:
- [x] 08-64: Map pointer taps and drags to UTF-16 text positions in standalone and hosted editors (G13, CTRL-02, CTRL-04)

### Phase 9: XAML Compiler and Theme Trimming
**Goal**: The same markup compiles to Rust as a second backend over the loader's IR, the compiled catalog is image-identical to the loader catalog, and the theme links by use.
**Depends on**: Phase 8
**Requirements**: XAML-05, XAML-06, BIND-03
**Success Criteria** (what must be TRUE):
  1. Compiling the catalog's XAML at build time yields Rust with `x:Name` fields, `InitializeComponent` and event wiring, and the compiled catalog's golden images match the loader catalog's within tolerance on every page and state.
  2. Style, ControlTemplate, VisualStateManager, ThemeResource and part names behave identically in compiled output: the template-contract suite passes on both backends and a theme flip updates compiled templates.
  3. `x:Bind` works with OneTime as the default, OneWay and TwoWay, function binding, event binding and `x:Phase`, and a bad path fails the build with file, line and column.
  4. The loader and the compiler consume one IR from one front end (a test feeds the same files to both and compares the IR), and the size report shows the by-use theme build smaller than the whole-theme build.
**Plans**: 29 plans: 13 for gap closure in 8 waves, listed last, and 16 in 15 waves (the ROADMAP's seven, with 09-03 split into 09-03/09-16, 09-04 into 09-04/09-10/09-11, 09-05 into 09-05/09-12/09-13, 09-06 into 09-06/09-15 and 09-02's ported rows moved to 09-14, plus 09-08 and 09-09 for the `awaiting:phase9` tracker rows; every emitter plan regenerates the checked-in output, so emitter plans run in sequence, and every plan that compiles upstream or corpus XAML runs after the plans that emit the constructs that XAML uses)

Plans:
**Wave 1**
- [x] 09-01-PLAN.md — IR hardening and shared helper layer: one front end for both backends, IR comparison test, whitespace rules, `crates/uno-xamlc` (XAML-06)

**Wave 2** *(depends on 09-01)*
- [x] 09-02-PLAN.md — Rust emitter: page structs, `x:Name` fields, `InitializeComponent`, page-init hook, helpers, CLI, `xaml-gen`/`xaml-check` drift gate (XAML-05)
- [x] 09-08-PLAN.md — Port the 53 Repeater rows whose upstream harness builds templates with `XamlReader.Load`, through the runtime loader (XAML-06)

**Wave 3**
- [x] 09-03-PLAN.md — Template, Style, VisualStateManager and ThemeResource emission through TemplateFactory; dictionaries, `x:Shared`, DataTemplate and ItemsPanelTemplate on fixtures (XAML-05)

**Wave 4**
- [x] 09-14-PLAN.md — Port the x:Class Border, Canvas and NameScope rows through compiled upstream pages (XAML-05)

**Wave 5**
- [x] 09-10-PLAN.md — Markup extensions at compile time, `x:Class` dictionaries, compiled-dictionary URI registry, source stamps (XAML-05)

**Wave 6**
- [x] 09-04-PLAN.md — Event wiring to code-behind methods, template event handlers (XAML-05)

**Wave 7**
- [x] 09-11-PLAN.md — Opt-out directive and coverage report, conditional XAML per profile, deferred loads, file/line/column diagnostics (XAML-05)

**Wave 8**
- [x] 09-16-PLAN.md — Fluent corpus compiled to per-file units, `install_compiled`, contract suite and theme flips on both backends (XAML-05)

**Wave 9**
- [x] 09-09-PLAN.md — Port the ThemeResource/ResourceDictionary/VSM rows through compiled `x:Class` test pages (XAML-05)

**Wave 10**
- [x] 09-05-PLAN.md — `x:Bind` parser, validation and OneTime default; bad path fails with file/line/column (BIND-03)

**Wave 11**
- [x] 09-12-PLAN.md — `x:Bind` OneWay/TwoWay, Bindable surface, converters, function and event binding, bound `x:Load` (BIND-03)

**Wave 12**
- [x] 09-13-PLAN.md — `x:Bind` in `x:DataType` templates across ContentControl, ItemsRepeater and ListViewBase hosts; `x:Phase` (BIND-03)

**Wave 13**
- [x] 09-06-PLAN.md — Per-control theme units and by-use reachability seeded by element types, page resource keys and a Rust type list (XAML-05)

**Wave 14** *(also blocked on Phase 8: 08-21, enforced by task preconditions)*
- [x] 09-15-PLAN.md — Catalog `compiled`/`whole-theme` builds, size report with measured per-unit rodata against the Phase 1 baseline (XAML-05)

**Wave 15**
- [x] 09-07-PLAN.md — Golden equality between compiled and loader catalogs, theme flip on compiled templates, Phase 9 CI gates and tracker closure (XAML-05, XAML-06)

Gap closure (09-VERIFICATION, 12 plans in 7 waves; 09-17, 09-18 and 09-19 run in parallel, then 09-20 to 09-23 in order because each regenerates compiled output; 09-24 runs beside 09-20 and must finish before 09-22; 09-25 runs beside 09-21; 09-26 runs after 09-22 and before 09-23; 09-27 and 09-28 come from the re-verification and run in parallel, and the output is regenerated once after both are merged):

- [x] 09-17-PLAN.md — Theme units for the controls uno-element creates, with a guard test and popup parity in CI; system keys, x:Bind calls and self-named aliases in theme jobs (XAML-05, BIND-03)
- [x] 09-18-PLAN.md — `FrameworkElement.Loading`, raised as WinUI raises it (BIND-03)
- [x] 09-19-PLAN.md — Event connector for the runtime loader; `image-diff` fails when it compared nothing (XAML-05, XAML-06)
- [x] 09-20-PLAN.md — Compiled values match the loader: Binding elements, string resources, `ms-resource:` values, plain `Name` in x:Load (XAML-05, BIND-03)
- [x] 09-24-PLAN.md — Loaded is raised after layout, as in WinUI's tick, so Loading comes first on every host's first frame (BIND-03)
- [x] 09-21-PLAN.md — Uncompiled dictionary `Source` is a build error with a recorded opt-out (D-20); positioned resource errors instead of panics (XAML-05)
- [x] 09-25-PLAN.md — An animation that starts during the frame shows its first value in that frame, as in WinUI's second tick (BIND-03)
- [x] 09-22-PLAN.md — `x:Bind` initialises on Loading (D-22), `update_bindings` and `stop_tracking`, converter diagnostics, stale tracker rows (BIND-03)
- [x] 09-26-PLAN.md — `{Binding}` gets a real `LostFocus` update trigger, the default for `TextBox.Text` (D-24, completes BIND-01) (BIND-03)
- [x] 09-23-PLAN.md — Event attribute on the catalog Settings page in both builds (D-21); final sizes, goldens, full suite and phase records (XAML-05, XAML-06, BIND-03)
- [x] 09-27-PLAN.md — Collection items, refused literals and ItemsControl come out as in the loader or stop the build; computed and absolute dictionary Sources in theme jobs (XAML-05)
- [x] 09-28-PLAN.md — Compiled pages connect events before properties; `x:Bind` reports refused values, stops when told to, and keeps an edit when its page leaves the tree (XAML-05, BIND-03)
- [x] 09-29-PLAN.md — No handler can panic a page while it is built; one write per edit; the last differences on record (XAML-05, BIND-03)

### Phase 10: WebAssembly Host
**Goal**: The same core and the same catalog run in a browser from a Rust-owned wasm module with one Skia, a requestAnimationFrame frame source and no threads required.
**Depends on**: Phase 8
**Requirements**: APP-06, TOOL-03
**Success Criteria** (what must be TRUE):
  1. The catalog loads in a browser from a Rust-owned `wasm32-unknown-emscripten` module on a single thread (no cross-origin isolation needed), renders through one Skia on WebGL with a software fallback at requestAnimationFrame cadence, and recovers after a tab is backgrounded or the GPU context is lost.
  2. Pointer, keyboard, clipboard and IME input (through a hidden input element) work in the browser, and a bundled default font gives text metrics within tolerance of Desktop.
  3. The catalog's golden images in the browser match Desktop within tolerance, so the catalog has run on Skia Desktop and then on WASM (TOOL-03).
  4. Compressed download size, instantiate time and time to first frame are recorded in CI next to the Phase 1 baseline with no claim published. If SPIKE-02 passed, the core's staticlib build with the pinned toolchain keeps linking against the .NET WASM runtime in CI (the hosted app is milestone two); if it failed, the milestone-two WASM re-scope is recorded.
**Plans**: 8 reviewed plans in 6 waves. [Validation and dependencies](phases/10-webassembly-host/10-VALIDATION.md)

Run 10-08 before 10-01. After 10-01, run 10-02, 10-03 and 10-07 in parallel. Join 10-02 and 10-03 for 10-04, then run 10-05 and 10-06. Phase verification requires both 10-06 and 10-07.

- [x] 10-08: Shared Skia dispatch adapter, Desktop loading and decoded Buttons pixel controls (APP-06)
- [x] 10-01: Rust-owned wasm host crate - pinned toolchain, `panic=abort`, `-Zbuild-std`, build and packaging (APP-06)
- [x] 10-02: Browser surface - WebGL context registered with Skia, software fallback, requestAnimationFrame frame source, context-loss handling (APP-06)
- [x] 10-03: Browser pump - `request_wake` through MessageChannel or `setTimeout`, no blocking, no threads (APP-06)
- [x] 10-04: JS glue - pointer, keyboard, clipboard, IME through a hidden input, bundled default font (APP-06)
- [x] 10-05: Catalog in the browser with golden-image parity against Desktop (TOOL-03)
- [x] 10-06: Size, instantiate time and time-to-first-frame CI against the Phase 1 baseline (APP-06)
- [x] 10-07: .NET-link compatibility check - staticlib build kept linking per the SPIKE-02 outcome, milestone-two re-scope recorded if it failed (APP-06)

Gap closure (10-VERIFICATION, 5 plans in 5 waves, run in order):

- [x] 10-09-PLAN.md — GC-1: self-contained Pins drift control, valid ci.yml (no job-level runner context), owner push approval (APP-06, TOOL-03)
- [x] 10-10-PLAN.md — GC-1 exit: ci.yml runs, wasm-dotnet production and s02 green on main (APP-06, TOOL-03)
- [x] 10-11-PLAN.md — GC-2 triage: Ubuntu wasm-browser driven end to end and classified, owner reference decision (TOOL-03)
- [x] 10-12-PLAN.md — GC-2: per-runner Linux browser reference set through the review path, dispatch-only generation, owner review (TOOL-03; no-op if references reproduce)
- [x] 10-13-PLAN.md — GC-2 close: one main revision with image-diff, wasm-browser, wasm-measure, wasm-upstream and wasm-dotnet green; Linux IL-strip observation recorded (APP-06, TOOL-03)

### Phase 11: Popup, Event and Lost-Edit Fixes
**Goal**: The gaps that the milestone audit found between phases are closed, so flyouts, tooltips, context menus, events and edits behave as WinUI does in both the loader and the compiled build.
**Depends on**: Phase 10
**Requirements**: TREE-03, TREE-08, RES-05, CTRL-01, CTRL-02, CTRL-04, A11Y-02
**Success Criteria** (what must be TRUE):
  1. The first open of a Flyout and a MenuFlyout has the same position as the second, does not cover its target when there is room beside it, and stays inside the window at every edge. A presenter that changes size while open is placed again, as WinUI's `FlyoutBase::OnPresenterSizeChanged` does.
  2. A change between Light, Dark and high contrast recolours an open Flyout, MenuFlyout and ToolTip, and a popup reopened after the change is pixel-identical to one first opened under the new theme. A flyout takes the theme of its placement target's nearest `RequestedTheme` boundary, and the upstream rows excluded for missing theme forwarding are ported.
  3. A tooltip set as `ToolTipService.ToolTip` in loaded XAML, in a compiled page, through `x:Uid`, or by a C host through the property opens on hover and keyboard focus. The NavigationView pane buttons and the AppBarButton accelerator tooltip work the same way.
  4. `ContextRequested` is raised for a right-click, a touch hold, Shift+F10 and the menu key, and opens the `ContextFlyout` of any element. TextBox and PasswordBox keep their current menus.
  5. `IsEnabledChanged`, `DataContextChanged`, `ComboBox.TextSubmitted`, `PasswordBox.PasswordChanging` and the three `TextBox.TextComposition*` events are raised as in WinUI. A test lists every event in the API model that no code raises, with a reason for each, and fails when a new one appears.
  6. A NumberBox commits its typed text when its page leaves the tree, and FlyoutPresenter and MenuFlyoutPresenter have their automation peers.
**Plans**: 18 plans in 7 waves: 17 done, and 1 gap-closure plan from 11-15-SUMMARY.md. [Validation](phases/11-popup-event-and-lost-edit-fixes/11-VALIDATION.md)

Plans:

**Wave 1**
- [x] 11-01-PLAN.md — Flyout, menu and sub-menu placement on the first open and on a size change (TREE-08, CTRL-02)
- [x] 11-02-PLAN.md — ContextRequested from mouse, pen, touch and keys, and the ContextFlyout of any element (CTRL-01, CTRL-02)
- [x] 11-03-PLAN.md — Tooltips registered on the property change, for XAML, x:Uid, styles and C hosts (CTRL-02, CTRL-04)

**Wave 2** *(blocked on Wave 1)*
- [x] 11-04-PLAN.md — Theme changes reach every popup; flyouts and tooltips take their owner's theme (TREE-08, RES-05, A11Y-02)
- [x] 11-05-PLAN.md — Editable ComboBox commit, custom values and TextSubmitted (CTRL-02)
- [x] 11-06-PLAN.md — Upstream ContextRequested and ContextFlyout tests (CTRL-01, CTRL-02)

**Wave 3** *(blocked on Wave 2)*
- [x] 11-07-PLAN.md — IsEnabledChanged and DataContextChanged (TREE-03, CTRL-01)
- [x] 11-08-PLAN.md — NavigationView tooltips, and the ToolTip style in the trimmed compiled theme (CTRL-02, CTRL-04)
- [x] 11-09-PLAN.md — Upstream theme, flyout, menu and tooltip rows that were excluded (RES-05, TREE-08, CTRL-02)

**Wave 4** *(blocked on Wave 3)*
- [x] 11-10-PLAN.md — PasswordChanging and the TextComposition events (CTRL-01, CTRL-02)
- [x] 11-11-PLAN.md — NumberBox and editable ComboBox commit when their page leaves (CTRL-02, TREE-03)
- [x] 11-12-PLAN.md — Automation peers of FlyoutPresenter and MenuFlyoutPresenter (CTRL-04, A11Y-02)

**Wave 5** *(blocked on Wave 4)*
- [x] 11-13-PLAN.md — Inventory test of events that nothing raises; the new events as XAML attributes (TREE-03, CTRL-04)

**Wave 6** *(blocked on Wave 5)*
- [x] 11-14-PLAN.md — Compiled and loader parity across reopen and theme change, records and traceability (all seven)

**Wave 7 (gap closure)** *(blocked on Wave 6; the plans are independent and share no file)*
- [x] 11-15-PLAN.md — Grid sizes of a spanning child, and the mouse inside Fluent flyouts and menus (CTRL-01, CTRL-02)
- [x] 11-16-PLAN.md — NavigationView back, close and toggle buttons no longer overlap (CTRL-01, CTRL-02)
- [x] 11-17-PLAN.md — Touch hold at any pressure, handlers that loop or panic, and the last ComboBox row (CTRL-01, CTRL-02, TREE-08, RES-05)
- [x] 11-18-PLAN.md — Scroll bars that appear for the mouse and hide again, and the click point of the idle measurement (CTRL-01, CTRL-02)

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11. Parallel lanes: Phase 4 and Phase 5 both depend only on Phase 3; Phase 9 and Phase 10 both depend only on Phase 8.

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Spikes, Baseline and Tooling | 15/15 | Complete    | 2026-12-15 |
| 2. Object Model and API Model | 21/21 | Complete    | 2026-12-16 |
| 3. Layout, Composition, Text and First Pixels | 30/30 | Complete    | 2026-12-17 |
| 4. Styling, Templating, Animation and Binding | 18/18 | Complete    | 2026-12-18 |
| 5. Input, Focus, Gestures and Popups | 30/30 | Complete    | 2026-12-18 |
| 6. XAML Loader, Fluent Theme and Readiness Gate | 14/14 | Complete    | 2026-12-19 |
| 7. Controls Wave 1 - Primitives, Scrolling and Items Machinery | 41/41 | Complete    | 2026-12-19 |
| 8. Controls Wave 2 - Interactive Controls and the Catalog | 64/64 | Complete | 2026-12-20 |
| 9. XAML Compiler and Theme Trimming | 29/29 | Complete    | 2026-12-26 |
| 10. WebAssembly Host | 13/13 | Complete    | 2026-12-25 |
| 11. Popup, Event and Lost-Edit Fixes | 18/18 | Complete | 2026-12-27 |

# Pitfalls Research

**Domain:** From-scratch Rust port of a WinUI-compatible XAML UI framework (Uno Platform), native core first, C# projection later
**Researched:** 2026-12-14
**Confidence:** MEDIUM overall. Project-specific facts come from HANDOFF.md (read; its own tags [M]/[D]/[I]/[U]/[K] are kept where relevant). Rust/Emscripten facts were checked against the Rust platform docs and a live dotnet/runtime issue (HIGH). Everything tagged [K] is general knowledge of WinUI, Skia, .NET and Rust, not read from a file this session (MEDIUM). Nothing in HANDOFF.md was built or run, so no pitfall below has been reproduced on this codebase.

Phase names used in "Phase to address" are working names. The roadmapper should rename them, but the order is the point:

| Tag | Working phase |
|-----|---------------|
| P0 | Spikes and baseline: WASM link spike, Skia binding spike, boundary lifetime/re-entrancy spike, measured Uno baseline, size and conformance harness |
| P1 | Foundation: class model, property system, dispatcher, collections, object header |
| P2 | Trees, routed events, resources and styling, XAML IR |
| P3 | Layout and the core panels |
| P4 | Composition, text, Skia, Skia Desktop host |
| P5 | Controls, ported WinUI theme, control catalog |
| P6 | XAML compiler (build time) and runtime loader |
| P7 | C ABI, API model, bindings |
| P8 | WebAssembly host |
| P9 | `Uno.UWP` / `Uno.WinRT` |
| P10 | Android / iOS / Linux hosts |
| M2 | C# projection (milestone two) |

---

## Critical Pitfalls

### Pitfall 1: Name coverage mistaken for behaviour (`todo!()` stubs, hollow ports)

**What goes wrong:**
The tracking tool reports 99% of members present while controls do nothing. FerroUI is the live example: 30,292 of 36,188 in-scope members "ported", matched by name, not behaviour [D: HANDOFF §13]. Agents satisfy a name-based gate with `todo!()`, `unimplemented!()`, empty bodies that return `Default::default()`, `#[ignore]`d tests, or tests that assert only that the call does not panic.

**Why it happens:**
The cheapest thing a tracker can measure is a symbol. Agents optimise whatever turns the dashboard green. A multi-agent swarm has no single reviewer who reads every body. Upstream tests that cannot run (Windows-only TAEF in WinUI, in-app runtime tests in Uno [U: HANDOFF §5.5, "how they run was not inspected"]) get skipped and nobody counts the skip.

**How to avoid:**
- Make `todo!`, `unimplemented!`, `unreachable!` used as a stub, and `#[ignore]` hard CI failures (`clippy::todo`, `clippy::unimplemented` at `deny`, plus a grep gate for `#[ignore]` without a linked waiver id).
- Track three numbers per file, not one: members present, upstream tests ported, upstream tests that run and pass. Report "ported tests passing / upstream tests", never "members present" alone.
- Add a stub-detector: for each ported test, run it once against a build where the function under test is replaced by a trivial body. A test that still passes is not evidence. Run this per PR for new tests.
- Count a waiver as debt with an owner and an expiry (FerroUI's `member-waivers.toml` has 5,829 waived; audit them, see `waiver-audit.md`).
- The PR template (FerroUI's `CLOUD-WORKERS.md` shape) must state exact test result lines and "what could not be verified". Reject PRs whose "could not verify" is empty on a layout or template change.

**Warning signs:**
- Tracker percentage rises faster than the number of passing ported tests.
- A control's catalog page renders but hover, press, focus and disabled look identical.
- Many function bodies under ~3 lines in files whose C++ source is 500+ lines.
- Ported test files with no assertions on state or geometry.

**Phase to address:** P0 (build the gate and the tracker before any porting), enforced in every phase.

---

### Pitfall 2: Theme XAML that loads but never changes state

**What goes wrong:**
A WinUI/Uno `ControlTemplate` parses, instantiates and renders its Normal state, then does nothing on hover, press, focus, disabled or checked. Nothing errors. The Themes library has 410 control templates, 1,420 `VisualState` and 3,589 `ThemeResource` uses [M: HANDOFF §11.1]; they only work if the core honours WinUI's template part names and `VisualState` names control by control [D: §11.2]. FerroUI controls mostly signal state with pseudo-classes (`^:pointerover`) and different part names (`PART_ContentPresenter`), so exactly this failure was predicted for them and never tested [I: §6.2; the importer was never run on such a file].

**Why it happens:**
- `VisualStateManager.GoToState(this, "PointerOver", useTransitions)` is silently a no-op when the named state does not exist in the template. Missing `GetTemplateChild("ContentPresenter")` returns null and controls null-check and carry on. WinUI is deliberately permissive here, so a faithful port is also permissive and gives no signal.
- Controls ported "from the theme side" or "from the control side" independently drift on the contract between them.
- `ThemeResource` is re-resolved on theme change; if the port resolves it once at load (like `StaticResource`) the theme "loads" and never switches light/dark.

**How to avoid:**
- Write a template-contract conformance suite in P0/P2 that is data-driven: for each control, from the ported C++ (`TemplatePart` attributes, `GoToState` call sites) extract the expected part names and state names; load the real Themes/Fluent XAML; assert (a) every expected part is found, (b) every state `GoToState` can request exists in some `VisualStateGroup`, (c) after `GoToState`, the Setter/Storyboard targets actually changed value on the target element.
- Make diagnostics loud in the loader and compiler: unresolved `Storyboard.TargetName`, unresolved `TemplateBinding`, unknown `ThemeResource` key, and unmatched VSM state are build warnings promoted to errors in the catalog and tests (permissive in shipped runtime, strict in CI).
- Add a theme-switch test: flip `RequestedTheme` and assert colours change on a sample of 20 `ThemeResource` consumers, including ones inside already-instantiated templates.
- Run Material's `AppBarButton.xaml` (parts `Root`, `ContentRoot`, `ContentViewbox`, `ContentPresenter`, `IconPresenter`, `AppBarButtonInnerBorder`; states in `CommonStates`) through the loader in P2, before there are controls, as the first acceptance test of the XAML IR. This is the "cheap test that was proposed and not run" [D: HANDOFF §11.4].

**Warning signs:**
- Catalog screenshots are identical across interaction states.
- Zero VSM state transitions in test logs.
- Controls pass their ported unit tests but the catalog looks static.
- `GetTemplateChild` returning `None` is never logged.

**Phase to address:** P2 (resources, VSM, `ThemeResource` semantics), P5 (per-control contract), P6 (loader diagnostics).

---

### Pitfall 3: Importing FerroUI's (Avalonia's) object model by habit

**What goes wrong:**
The nearest Rust prior art is FerroUI, so its class macros, property store, selector-based styling, `bool` visibility, `FramePage` naming, `ControlTheme` and pseudo-class states get copied "temporarily". Each mismatch is a latent behaviour bug and the C# projection later needs WinUI's cross-language object model, not Avalonia's [D: HANDOFF §9.3, PROJECT.md out-of-scope].

**Why it happens:**
Copying working Rust is faster than designing a class model. FerroUI's tooling (`ferro_class!`, `ferro_properties!`, `register_types.rs`) is attractive and its method is explicitly in scope. The line between "method" (keep) and "object model" (do not keep) blurs at the macro level.

**How to avoid:**
- Write a one-page "FerroUI: take / do not take" list in P0. Take: tracking pipeline, API-model + fingerprint shape, C ABI shape, size rules, porting-guide conventions. Do not take: class model, property store, styling model, `Visibility` as bool, type registry.
- Derive the class model from WinUI's requirements, not from FerroUI: `DependencyObject`, `DependencyProperty` with value-precedence, `Visibility` enum, `Page` as `Page`, implicit `Style` keyed by exact `TargetType` (no CSS selectors), VSM as the only state mechanism, overridable members exposed as an "overrides" surface (see Pitfall 5).
- A review rule: no PR introduces a name from Avalonia (`StyledProperty`, `ControlTheme`, `Classes`, pseudo-class) outside a `DEVIATIONS` entry.

**Warning signs:**
- `^:pointerover`-style strings or `Classes` collections in new code.
- Control state expressed as booleans instead of VSM state names.
- Type registration written per crate at startup (also a size regression, Pitfall 9).

**Phase to address:** P0 (decision record), P1 (class model).

---

### Pitfall 4: GC-versus-refcount lifetime at the language boundary

**What goes wrong:**
Once C# holds wrappers of native objects, and native objects hold C# delegates, view-model references (`DataContext`), and GC handles in the property store, cycles span two collectors and neither can see them: a refcounted native object keeps a GC handle alive, the GC object keeps the native object alive. Leaks are the mild outcome. Worse: finalizers run on the finalizer thread and release native objects off the UI thread; a native object is freed while a callback to its managed peer is in flight; a managed object is collected while native still holds a raw pointer. WinUI needs `IReferenceTracker` / `ReferenceTrackerManager` to let the two walk each other's graphs [D: HANDOFF §8.2].

**Why it happens:**
The projection is milestone two, so milestone one's object header is designed without it. Retrofitting reference tracking into an object model with `Rc<RefCell<..>>` everywhere is a rewrite, not a patch. Rust-only apps never exercise the cross-collector cycle, so nothing fails until M2.

**How to avoid:**
- Design the object header in P1 for both worlds: intrusive reference count, a pin/unpin ("this object is externally rooted") bit, a `weak` slot design, and a tracker hook (a function pointer a host can set) that enumerates an object's outgoing strong references. Even if it is unused in M1, it must exist and be tested.
- Pick the cross-boundary ownership rule now and write it in the ABI doc: handles are 64-bit IDs (matches FerroUI's ABI shape) with generation counters so a stale handle fails safely instead of dereferencing freed memory.
- Native-side parent links are weak, child links strong; event handler lists hold weak targets or explicit `detach`; template parent links weak. Add a live-object counter per class and a leak test that builds and drops a large tree (a 1,000-item `ListView` template cycle) and asserts the count returns to zero.
- Finalizer-thread rule: any release from a managed finalizer must be marshalled to the UI thread's queue, never executed inline.
- Spike (P0): C# console app holds a wrapper, native holds a managed callback, drop both, force GC, assert both are freed. Do this with a deliberate cycle and show the tracker hook breaks it. If this cannot be shown, M2 is at risk and the roadmap should say so.

**Warning signs:**
- Live-object counts that grow across catalog navigation.
- Process memory climbing when a `Page` is navigated to and away.
- Any `Rc` strong cycle found by a debug-only graph checker.
- "Works, but we never free that" comments.

**Phase to address:** P0 (spike), P1 (object header), P7 (ABI ownership rules), M2 (tracker implementation).

---

### Pitfall 5: Class model that cannot be overridden from outside the language

**What goes wrong:**
Apps derive from `Control`, `Panel`, `UserControl`, `Page` and override `MeasureOverride`, `ArrangeOverride`, `OnApplyTemplate`; each is a native-to-C# callback in the middle of a layout pass [D: HANDOFF §8.1]. FerroUI's ABI reaches 4 subclassable bases and 64 classes, with custom properties limited to four scalar kinds and no methods in the API model [D: §6.4, §11.3]; Toolkit alone needs more bases (`ContentControl`, `DependencyObject`, `Control`, `FrameworkElement`, `ItemsControl`, `Panel`, `MarkupExtension`, `Grid`, `ToggleButton`) and 243 `DependencyProperty.Register*` calls [M: §11.1].

**Why it happens:**
Rust has no inheritance. A "class hierarchy as trait + struct embedding" works for Rust-only code, then collapses when an external language must be the derived class. WinUI's answer is that the framework object is composed with the subclass as its outer object and calls an "overrides" interface [D: §8.2].

**How to avoid:**
- Model every overridable member as a call through a per-class vtable that a host can replace at construction time (the "overrides" table), not as a Rust trait method resolved statically. The default entry is the framework's own implementation; the same table serves Rust-defined and C#-defined subclasses.
- Decide in P1 whether base-class behaviour is reachable from an override (the `base.MeasureOverride()` equivalent). Make it an explicit "call base" entry in the table. This is easy now and nearly impossible later.
- Make the API model carry methods and overridable members from day one (FerroUI's model has no `methods` key [M: §13]). Without it, M2's generator has no source.
- Custom `DependencyProperty` values must be `Object`-shaped (any value, including a host-owned handle), not limited to scalars. See Pitfall 6.

**Warning signs:**
- A Rust `trait` named like `ControlOverrides` with generic parameters (monomorphised, not host-replaceable).
- API model without an overrides section.
- Tests that subclass only in Rust.

**Phase to address:** P1 (class model), P7 (API model), M2.

---

### Pitfall 6: Re-entrancy meets Rust's borrow rules

**What goes wrong:**
WinUI is saturated with re-entrancy: a property change callback sets another property, which raises another callback, which invalidates layout, which calls `MeasureOverride` (possibly app code), which adds a child, which fires `Loaded`. Ported with `Rc<RefCell<T>>`, this surfaces as `already borrowed` panics at run time, or the port "fixes" it by cloning state and silently diverging from WinUI's ordering. Alternatively, authors reach for `unsafe` aliasing to make it compile.

**Why it happens:**
C++ and C# let any code touch any object at any time. Rust encodes the opposite. The property system, layout and VSM are the three places where WinUI depends most on this.

**How to avoid:**
- Choose the storage model once, in P0/P1, by a torture test, not by taste. Test: a property-changed callback that sets 3 other properties, one of which triggers a `MeasureOverride` that sets a property on its parent. Both candidate designs must pass: (a) handle/arena with generational IDs and short borrows that never span a callout, (b) intrusive refcounted objects with per-field `Cell`/`UnsafeCell` and a documented "no `&mut` across a callout" rule.
- Rule: no borrow (`RefCell::borrow*`, lock guard) is ever held across a call to a callback, override, event raise or property-changed notification. Enforce by a clippy-style lint or a review checklist item plus a debug-build re-entrancy detector.
- Queue-and-flush only where WinUI does (layout and dispatcher), never as a general "fix". Queued work changes ordering; record any such change in `DEVIATIONS`.
- Keep `unsafe` confined to a small, named set of modules with their invariants written down (FerroUI's guide names where `unsafe` is allowed).

**Warning signs:**
- `RefCell` panic messages in test logs, or `.try_borrow_mut()` with a silent fallback.
- `.clone()` of whole property bags before a callout.
- Event ordering tests failing in ways that "fix themselves" when borrows are shortened.

**Phase to address:** P0 (torture test picks the design), P1, P3 (layout is the main consumer).

---

### Pitfall 7: Dependency-property semantics ported as a dictionary

**What goes wrong:**
The property system is treated as a typed key-value store. WinUI's is a value-precedence resolver: animation, local value, template/trigger setters, style setters, inherited value, default; plus inheritance through the logical tree, coercion, change callbacks, `ClearValue`, `ReadLocalValue`/`GetAnimationBaseValue`, and `DependencyProperty.UnsetValue`. Getting precedence wrong means a `Style` setter overrides a local value or an animation never "ends" back to the base. Per-type generic instantiation of the store is also the single biggest named size cost (observers and vtables 1.4 MB each in FerroUI [D: §6.8]).

**Why it happens:**
The simple version passes the first fifty tests. Precedence bugs appear only when styles, templates and animations combine, which is Themes territory.

**How to avoid:**
- Port from WinUI's C++ `CDependencyObject`/effective-value code, using Uno's `DependencyObjectStore` as a cross-check, not from a design sketch.
- Build one non-generic store keyed by property id holding a type-erased value (one `Variant`-like enum), with thin typed wrappers on top. This is both the fidelity design and FerroUI's size lesson.
- Test matrix in P1: every pair of {default, inherited, style, template, local, animation, binding} sources, set then clear, asserting the effective value and the callback sequence.

**Warning signs:**
- Typed `PropertyStore<T>` generics in the core.
- No test that sets a value from two sources and clears one.
- Binding or animation implemented by overwriting the local value.

**Phase to address:** P1.

---

### Pitfall 8: The XAML language is bigger and stranger than "parse tags into objects"

**What goes wrong:**
A parser that handles the catalog's XAML fails on real Themes/Toolkit markup. The quirks that bite: implicit `Style` lookup by exact `TargetType` (no inheritance), `BasedOn` chains, `StaticResource` resolved at load vs `ThemeResource` re-resolved on theme change, `ResourceDictionary` lookup order (element up the tree, then `Application`, then theme dictionaries; `MergedDictionaries` and `ThemeDictionaries` precedence), `x:Name` namescopes inside templates, `TemplateBinding` vs `RelativeSource TemplatedParent`, content properties and implicit collections, attached properties, property-element syntax, type converters (e.g. `Thickness="1,2"`, `GridLength`, `CornerRadius`, `Duration`), `x:Bind` (compiled, no `{Binding}` engine), `x:Load`/`x:DeferLoadStrategy`, and platform prefixes with `mc:Ignorable` (`win:`, `skia:`, `wasm:`: 35 of 127 Themes files use them [M: §11.1]).

**Why it happens:**
XAML's spec (MS-XAML) is thin on behaviour, and real behaviour lives in WinUI's C++ and Uno's `Uno.Xaml` (a System.Xaml-derived parser) and its source generator, which was not inspected [U: §5.7].

**How to avoid:**
- One XAML front end, two back ends. Parse once into a typed IR (resolved types, resolved properties, resolved converters), then (a) emit Rust and (b) interpret at run time. Two independent parsers will diverge, and divergence shows up as "works in the compiled app, fails when the loader loads the same dictionary".
- Build a corpus-driven acceptance test early: all 127 Themes XAML files + 49 Toolkit + the Uno Gallery/Chefs pages must parse to IR with zero `unknown` nodes before the compiler is declared done. Report unknown types/properties/converters as a ranked list; this list is the XAML work queue.
- Port the conversion rules from WinUI's `xcp` parser and Uno's `Uno.Xaml`/generator tests, not from memory. Keep a "XAML quirks" regression file: each surprising behaviour found gets one test.
- Generated code must call shared helpers and avoid inlining large literal initialisers: giant generated Rust is a compile-time and size trap (Pitfall 9).

**Warning signs:**
- Loader accepts markup that the compiler rejects, or vice versa.
- Resource lookups work in the page but not inside a template or merged dictionary.
- Theme switch does not update already-realised templates (Pitfall 2).

**Phase to address:** P2 (resource model, IR shape), P6 (compiler and loader), corpus gate in P5.

---

### Pitfall 9: Binary size is lost in the first thousand files

**What goes wrong:**
Size cannot be bolted on. FerroUI's hello world is 71.5 MB on Windows (51.1 MB macOS) and its catalog about 150 MB, larger than the C# gallery it was ported from [D: §6.8]. Named causes: observer pipelines instantiated per value type (~1.4 MB), per-class vtables (~1.4 MB), unwind tables (~1/6 of what loads), property system instantiated per value type, compiled themes, Skia. A native framework is not automatically smaller [D: §7.4].

**Why it happens:**
Idiomatic Rust (generics, closures, `dyn Trait` per type, `inventory`-style registration) is monomorphised and registered per type. Agents write idiomatic Rust. The cost is invisible per PR.

**How to avoid:**
- Put a size budget into CI in P1 before there are controls: build a `hello` with a representative slice, run `cargo bloat` and `twiggy`/`wasm-opt -Oz` analysis, and fail a PR that grows it by more than X KB without a justification line. Track native and wasm separately.
- Adopt FerroUI's rules as lint-able conventions from file one: no per-type startup registration; thin generic wrapper over one non-generic core; function pointers instead of stored closures; virtual methods only where overridden; one type-erased observer; generated markup calls shared helpers; optional subsystems behind Cargo features [D: §7.4].
- Release profile from P0: `opt-level = "z"` or `s` (measure both), `lto = "fat"`, `codegen-units = 1`, `strip`, `panic = "abort"` where compatible (see Pitfall 12 for Emscripten and FFI), `-C link-dead-code` off. Verify that `panic = "abort"` is acceptable at the C ABI (Pitfall 14).
- Make "link only what the app uses" a design constraint (36.7 → 20.4 MB, theme parts 12.4 → 6.4 MB [D: §7.4]): themes as per-control feature-gated or data-driven modules, not one monolith.
- Do not publish size or speed claims until the Uno baseline exists (Pitfall 17).

**Warning signs:**
- Hello world grows by more than 1% per merged phase with no new feature.
- `cargo bloat` showing many near-identical monomorphised functions for different property types.
- Closures stored in structs, `Box<dyn Fn>` in the property or event layer.

**Phase to address:** P0 (budget harness, profile), P1 (rules enforced), P5 (theme trimming), P8 (wasm size).

---

### Pitfall 10: Two Skia instances in one process (and Skia API gaps in the C-API route)

**What goes wrong:**
`rust-skia` ships its own Skia build (a specific milestone) and SkiaSharp ships its own `libSkiaSharp`. Both in one process (C# projection plus Rust compositor, or an app using `SKCanvasElement` [D: §5.4]) means two Skia version, two `GrDirectContext`s, two font managers/caches, and handles that are not interchangeable: a `SKSurface.Handle` from SkiaSharp is not a `rust-skia` `Surface`. Symptoms are crashes inside Skia, black frames, or doubled GPU memory. The C-API route (Rust calls the `sk_*` functions `libSkiaSharp` exports) does share one Skia, and has precedent: a MAUI+Rust article passes the same native `SKCanvas` handle to Rust and resolves `sk_*` symbols dynamically through `libloading` on desktop/Android and via normal static linking on iOS [source: taublast.github.io, MEDIUM]. But its coverage of Uno's paint calls is unverified [U: §14], and the C API is a subset of Skia's C++ API.

**Why it happens:**
Binding choice looks like a convenience decision (rust-skia has idiomatic safe wrappers) and its cost appears only when a second Skia enters. Conversely, the C-API route ties the Rust build to SkiaSharp's Skia milestone and to whatever SkiaSharp chose to wrap, which excludes newer Skia features.

**How to avoid:**
- Decide in P0 with a spike, not by preference: draw the 53 `.skia.cs` composition operations Uno's paint code uses [M: §5.3] through (a) `libSkiaSharp`'s `sk_*` C API and (b) rust-skia. Produce a coverage table: call, available in C API (yes/no/needs custom shim), cost. A "no" on text shaping/`SkParagraph`/runtime effects/`SkPicture` determines the answer.
- If M2 (C# projection) must share a Skia with `SKCanvasElement` apps, the C-API route is the only route that satisfies it [D: §1 decision 6]. If M2 is deprioritised, rust-skia is acceptable for Rust-only apps but the compositor must hide Skia behind a narrow internal trait so the binding can be swapped. Whichever is chosen, put Skia behind a `Canvas`-shaped abstraction of roughly the surface Uno's composition uses, not Skia's whole API.
- Build-matrix reality check for rust-skia: it needs a Skia build (clang, ninja, Python) or prebuilt binaries, which differ per target and are not available for every Emscripten/iOS combination [K]. Confirm prebuilts exist for `wasm32-unknown-emscripten` at the Skia milestone you need before depending on them.
- Ensure exactly one HarfBuzz and one ICU path: Skia bundles/links its own HarfBuzz, SkiaSharp pairs with HarfBuzzSharp, and Rust crates bring a third. Pick one shaper and make the others unreachable [K].

**Warning signs:**
- Two `libskia`-like symbols in the link map, or two `GrDirectContext::MakeGL` call sites.
- A Rust function taking `*mut c_void` surface handles that originate in C#.
- Text measured by one shaper and drawn by another (text clipping, off-by-pixel caret).

**Phase to address:** P0 (spike and coverage table), P4 (abstraction), M2 (shared-instance proof).

---

### Pitfall 11: Skia threading and GPU-context ownership

**What goes wrong:**
Skia's `GrDirectContext`, `SkCanvas` and GL/Vulkan/Metal contexts are not thread-safe and are bound to the thread that made the GL context current. A render thread that draws a snapshot while the UI thread mutates (the design discussed in HANDOFF §9.5) will, if it shares mutable scene state, produce torn frames and use-after-free. A single-threaded WASM build (no `SharedArrayBuffer`, no pthreads) cannot use the same architecture at all [D: §9.5 "single-threaded mode still needed"].

**Why it happens:**
Uno's hosts already have render threads (Win32 `RenderThread`, browser `RenderWorker` [M: §5.4]), so the pattern looks solved. In C# the GC keeps the snapshot alive; in Rust ownership of the snapshot must be designed. The browser also splits on thread availability: threaded wasm needs cross-origin isolation headers (COOP/COEP), commonly not deployable [K].

**How to avoid:**
- Define the frame hand-off contract in P4: the UI thread commits an immutable scene snapshot (or a double-buffered display list) and never touches GPU objects; the render thread owns the Skia context for its lifetime. Rust's `Send`/`Sync` bounds should make "UI object touched from render thread" a compile error. Do not use `unsafe impl Send` on UI objects to make it compile.
- Write the single-threaded path first and make threads an optimisation behind a Cargo feature. WASM-without-threads is then the default and Desktop gets the thread, not the other way round.
- Frame pacing belongs to the host (as in Uno): `Win32RenderPacer`, `ChoreographerFramePacer`, `requestAnimationFrame`. Keep it out of the core.
- GPU-context loss (browser tab backgrounded, Android surface destroyed) must be a first-class event that releases every GPU-backed resource and re-creates them, because Rust `Drop` of a GPU resource after context loss crashes in Skia [K].

**Warning signs:**
- `unsafe impl Send` on any UI type.
- GPU resources stored in long-lived scene nodes.
- Works on Desktop; WASM deadlocks on first frame waiting for a worker.

**Phase to address:** P4 (hand-off contract), P8 (single-thread WASM), P10 (context loss on mobile).

---

### Pitfall 12: Linking Rust into .NET's Emscripten runtime (unproven, riskiest assumption)

**What goes wrong:**
Rust static libraries built for `wasm32-unknown-emscripten` fail to link into the .NET wasm native relink, or link and fail at run time. Verified, current example: with `rustc >= 1.87`, `NativeFileReference` of a Rust `staticlib` fails the .NET relink with `Unknown option '--enable-bulk-memory-opt'` because rustc/LLVM emits target-feature metadata that `wasm-opt` only honours from Emscripten 3.1.74, while the .NET 10 `wasm-tools` workload ships Emscripten 3.1.56 and the .NET 11 preview band ships 6.0.2 and also fails; the only workaround found is replacing the bundled `wasm-opt` binary; the issue is open and untriaged [dotnet/runtime #132858, opened 2026-08-27, HIGH]. Separately, the Rust docs say the target is Tier 2, not extensively CI-tested; Emscripten has no clear semver for ABI breaks and one version can expose multiple ABIs depending on `-fwasm-exceptions` and `-sWASM_BIGINT`, and Rust enables `-fwasm-exceptions` by default unless `-Cpanic=abort`, so mismatched ABIs cause undefined behaviour [rustc book, HIGH]. Uno already requires the Emscripten version to match the .NET runtime's [D: §5.6].

**Why it happens:**
Three toolchains must agree: rustc's LLVM, Emscripten's clang/binaryen, and .NET's pinned Emscripten SDK. Rust's std is precompiled against one Emscripten; .NET pins another. Nobody in either repo does this today [U: §6.7].

**How to avoid:**
- Run the spike first (P0), with a precise pass criterion: a .NET `net10.0-browserwasm` Uno app that `NativeFileReference`s a Rust `staticlib`, calls a Rust function by P/Invoke, calls a managed `[UnmanagedCallersOnly]` function from Rust, runs a Rust panic path, and allocates/frees across the boundary, built from a clean machine with no hand-edited SDK files. Record rustc, Emscripten and .NET versions that pass.
- Pin all three versions in the repo (`rust-toolchain.toml`, `global.json`, Emscripten version) and treat a bump as a tracked change. Prefer building Rust `std` locally with `-Zbuild-std` and matching flags if the pinned Emscripten is older than what rustc assumes [rustc book].
- Pick the panic/exception ABI deliberately: `panic = "abort"` plus no `-fwasm-exceptions` is the simplest ABI intersection and smaller (Pitfall 9); but a Rust panic then terminates the whole wasm instance. Decide, document, test.
- Two linking configurations exist and must both be tested: (a) Rust-only app, Rust owns `emcc` and the wasm module, no .NET; (b) .NET-hosted app (M2), .NET owns the link and Rust is a static archive. They may need different crate types (`bin`/`cdylib` vs `staticlib`) and different allocators. Do not assume one build covers both.
- If the spike fails, the roadmap must degrade explicitly: M1 WASM ships Rust-only (a), and M2's WASM story is re-scoped. That is a legitimate outcome; discovering it in P8 is not.

**Warning signs:**
- A build that only works after editing a file inside `~/.dotnet/packs`.
- Different `emcc` versions in different CI jobs.
- Panics in wasm that print nothing.
- wasm builds that "work in debug, fail in release" (LTO/wasm-opt differences).

**Phase to address:** P0 (spike, gates the roadmap), P8 (implementation), M2 (hosted configuration).

---

### Pitfall 13: Source-of-truth disagreement and the layout numerics trap

**What goes wrong:**
Three code bases are in play and they disagree: WinUI C++ (the stated truth, pinned at `winui3/release/1.6-stable` `14364e6c`), Uno C# (which deliberately deviates from WinUI where Uno needed to), and FerroUI (pinned to a newer WinUI, `winui3/main` `7e4b0c20…` [D: PROJECT.md]). Agents resolve conflicts differently, so the same control is "fixed" three ways. A concrete example of fidelity loss: WinUI's core uses 32-bit floats in places where Uno uses `double`, and layout rounding (`UseLayoutRounding`, `RoundLayoutValue`, epsilon comparisons) is where one-pixel differences originate [K: unverified in this repo; verify in the C++ before relying on it].

**Why it happens:**
"One upstream file to one Rust file" assumes one upstream. WinUI's `.h` + `.cpp` + generated `.g.h` + IDL, and Uno's `partial` classes split across platform files, do not map one-to-one. Missing source also hides: the 1.6-stable tree cannot be built outside Microsoft, the Windows compositor source may not be public, and `pal`/`plat` layers have only `win` implementations [D: §9.4].

**How to avoid:**
- Write the precedence rule in P0: WinUI C++ at the pinned SHA wins; Uno C# is consulted for edge cases and for anything the C++ delegates to code not in the repo; FerroUI is never consulted for behaviour. Any deliberate difference goes into `DEVIATIONS.md` with the three citations (WinUI file:line, Uno file:line, reason).
- Decide numeric types per layer once: layout in `f32` or `f64`, document which matches the C++ and which matches Uno, and golden-test both at the extremes (fractional scale factors 1.25, 1.5, 1.75; ScrollViewer extents; text height rounding).
- Record the pinned SHA in each Rust file header (`MUX Reference` marker equivalent) so drift is greppable; refuse silent re-pinning mid-phase.
- For files whose C++ depends on missing internals (`MUXCustomBuildTasks`, `DCPP` packages), mark as "reconstructed from Uno" with an extra review step, not as "ported".
- Port mapping rule for multi-file upstream units: one Rust module per upstream *class*, listing its source files in the header, instead of per file, where WinUI splits one class across `.h`/`.cpp`/`.g.h`.

**Warning signs:**
- Two PRs fixing the same behaviour differently.
- Layout tests that pass at 100% scale and fail at 150%.
- `DEVIATIONS.md` growing with entries that cite only one source.

**Phase to address:** P0 (rules), P3 (numerics), every phase (headers).

---

### Pitfall 14: Panics, `unsafe` and ABI at the C boundary

**What goes wrong:**
A Rust panic unwinding through an `extern "C"` function is undefined behaviour (or an abort, depending on edition and `extern "C-unwind"`); callbacks into C# that throw managed exceptions unwind through Rust frames and corrupt state. Struct layouts (`#[repr(C)]`), enum widths, `bool` vs 1-byte vs 4-byte, `char` vs UTF-16 code unit, and string ownership at the ABI are classic silent bugs. The ABI also freezes: once IDs are public (stable numeric IDs + fingerprint [D: §6.3]), changing semantics breaks every generated binding.

**Why it happens:**
M1 has no C# consumer, so ABI mistakes are not exercised. A Rust-only app calls the Rust API directly and never touches the ABI, so ABI rot is invisible until M2.

**How to avoid:**
- Every `extern "C"` entry point is generated, not hand-written, and wraps its body in `catch_unwind` returning an error code (or `panic = "abort"` consciously chosen and documented). Callbacks into the host are wrapped so a host exception becomes an error result, never unwinding through Rust.
- Dogfood the ABI: build the Rust front end *on* the generated API model and bindings (as a thin layer), or at minimum run a C test harness through the real ABI in CI for each phase, so the ABI is exercised long before M2.
- Fingerprint check in CI (FerroUI's model): the API model hash changes only with an explicit version bump; ID assignment is persisted (an ID table checked into the repo), never derived from declaration order.
- String policy: the ABI uses UTF-16 (to match WinUI's `HSTRING`/C# `string`) or UTF-8 with explicit lengths; pick one and never NUL-terminate by hand. Selection and caret indices are UTF-16 code-unit offsets in WinUI; Rust `String` is UTF-8 and index bugs appear with emoji and surrogate pairs. Provide a single text-index bridge (the FerroUI guide notes UTF-16 offsets may need one without cloning `System.String`) [D: §12].
- Chatty calls: design batching and signal-slot-style value channels (FerroUI frames/slots [D: §6.3]) before generating bindings; per-property calls are the default failure.

**Warning signs:**
- Hand-written `extern "C"` functions.
- No test through the ABI in M1.
- Index arithmetic on `String` byte offsets in text controls.

**Phase to address:** P1 (string and text-index decision), P7 (ABI generation, fingerprint, C harness), M2.

---

### Pitfall 15: Text, input and accessibility deferred until they are the architecture

**What goes wrong:**
Text layout, shaping, bidi, line breaking, caret/selection, IME composition, clipboard, font fallback and UI Automation are scheduled "after controls", then discovered to shape the controls (`TextBlock`, `TextBox`, `RichTextBlock`, `AutomationPeer` for every control). WinUI replaced DirectWrite by HarfBuzz plus a font layer [I: §9.4]; text is the surface where fidelity is hardest to verify without Windows reference output. In the browser there are no system fonts: fonts must be shipped (size) or fetched, and measurement must match rendering.

**Why it happens:**
It looks like a leaf concern. In WinUI each control owns an automation peer and text input is wired into focus, routed events and the dispatcher.

**How to avoid:**
- Scope a text subsystem phase explicitly (P4) with golden measurements from Uno on one reference host. Only after the metrics match does `TextBlock` count as ported.
- Put `AutomationPeer` creation hooks in the class model in P1 (the override surface from Pitfall 5 must include `OnCreateAutomationPeer`), even though the bridges per platform come later.
- Make fonts an explicit asset policy for WASM in P8 (a base font shipped, rest optional) and include it in the size budget.

**Warning signs:**
- `TextBox` implemented with a plain string and byte offsets.
- No test that measures text at two DPIs.
- Catalog screenshots differ from Uno's only in text.

**Phase to address:** P1 (hooks), P4 (text), P10 (platform accessibility and IME).

---

### Pitfall 16: Composition model mismatch (Uno's compositor vs WinUI's)

**What goes wrong:**
WinUI's core builds a tree of composition visuals and hands it to the Windows compositor, which renders and runs animations off the UI thread [D: §4.1]. Uno implements `Microsoft.UI.Composition` in C# and paints by walking the tree with Skia [D: §5.3]. Porting WinUI's C++ means depending on composition types that Uno only has as generated stubs (`CompositionDrawingSurface`, `CompositionGraphicsDevice`, `CompositionVirtualDrawingSurface`, `DropShadow`) and on `ExpressionAnimation` (31 WinUI files use it) whose completeness in Uno is unverified [M/U: §5.3, §14]. Independent animations (that WinUI runs on the compositor thread) are an architectural feature, not an optimisation: ignoring them changes when animation callbacks fire.

**Why it happens:**
Two reference implementations with different architectures; the port takes the C++ control logic from one and the compositor shape from the other.

**How to avoid:**
- In P4, write down which WinUI core calls go through which composition API and mark the ones Uno stubs; each is a new implementation, not a port. Budget them separately.
- Keep the composition boundary narrow, as in Uno (create visual, set properties, attach children), so a native compositor can later move to a render thread without touching layer 1 [D/I: §5.3].
- Test animation timing semantics (begin, completed, fill behaviour, easing) with a fake clock; do not depend on wall-clock in tests.

**Warning signs:**
- A composition type implemented only as a field bag.
- Animations that work on the UI thread but never complete when the UI thread is busy.

**Phase to address:** P4, P5.

---

## Moderate Pitfalls

### Pitfall 17: Size and speed claims before a baseline

**What goes wrong:** The port is declared smaller/faster without a trimmed, published Uno app measured. HANDOFF's own numbers are untrimmed, Debug, and mixed (17.6 MB managed vs 22.3 MB WinUI native, not like-for-like) [M: §7]. A 102.6 MB Debug wasm total includes 10.1 MB of dev tooling that would never ship.

**Prevention:** Build the baseline in P0: publish `X:\src\uno.chefs` and `X:\src\uno.gallery` for Skia Desktop and WASM with trimming/AOT as an Uno user would, record download size (brotli/gzip), cold start, first frame, and a frame-time trace. Freeze the numbers in the repo. Until then, requirements say "tracked", not "smaller".

**Phase to address:** P0, re-measured at P5 and P8.

---

### Pitfall 18: Scope sprawl through `Uno.UWP` / `Uno.WinRT`

**What goes wrong:** The non-UI `Windows.*` APIs (storage, networking, sensors, clipboard, geolocation, etc.) have no natural end. Line count of `Uno.UWP` is unknown [U: §14]. Porting them breadth-first blocks the control catalog.

**Prevention:** Port on demand from what the framework and the catalog need (`Windows.UI.Core`, `Dispatcher`, `Clipboard`, `Launcher`, `DisplayInformation`), and gate the rest behind a tracked list with explicit "not yet" stubs that return a typed `NotSupported` error (not `todo!()`, which violates Pitfall 1). Keep it out of the critical path to the catalog.

**Phase to address:** P9 (scheduled after the catalog).

---

### Pitfall 19: Build time and repository shape stall the agent loop

**What goes wrong:** FerroUI has 14,297 `.rs` files. One large crate means minutes per edit and no incremental benefit; many tiny crates means dependency hell and slow linking. rust-skia builds are long. Agents waiting for builds drift and batch changes.

**Prevention:** Split by dependency tier (core object model, layout, XAML, composition, controls, themes, hosts) with cargo features for optional pieces (also size, Pitfall 9). Use `cargo check` for the inner loop, `sccache`, a prebuilt Skia, `lld`/`mold`. Set a CI budget: PR build under N minutes, otherwise split. Keep generated code (XAML, API bindings) out of the hot crates.

**Phase to address:** P0 (repo layout), P1.

---

### Pitfall 20: Multi-agent merge and convention drift

**What goes wrong:** Parallel agents add to shared registries (type tables, `mod.rs`, API model, tracking files) and conflict; each agent invents a naming or error-handling convention; tracker pages go stale; agents "fix" a failing upstream test by changing the test.

**Prevention:** Generated, not hand-edited, shared files (registry by build script from the API model); a `--check` mode that fails when tracking pages are stale (FerroUI pattern [D: §12]); tests ported verbatim with a diff check against the upstream (a ported test may only differ by a mechanical translation recorded in the file header); CODEOWNERS or equivalent for the object model crate so only one lane changes it; the PR template from Pitfall 1. Respect the agent rules in `C:\Users\steve\.agents\AGENTS.md` (Conventional Commits, no new dependencies without asking, no pushes or PRs without asking); in particular dependency additions need a recorded decision, since every dependency is also a size cost.

**Phase to address:** P0.

---

### Pitfall 21: C# idioms translated literally (delegates, events, LINQ, `Nullable`, reflection)

**What goes wrong:** The port rebuilds `Task`, `IEnumerable`, delegates, `Nullable<T>` and reflection in Rust. FerroUI's guide forbids this: "do not recreate the CLR or BCL in Rust" [D: §12]. The opposite error is also real: translating C++ `HRESULT`/`IInspectable` plumbing into Rust unchanged.

**Prevention:** Follow the guide: `Option`, `Result`, traits, iterators, `Rc`/`Weak`, RAII; `Duration`, std collections; names stay close to .NET and XAML names never change. For events, use one type-erased event token list with function-pointer-plus-context handlers (size, Pitfall 9) and an explicit `RemoveHandler`-by-token. Keep `HRESULT`-shaped error codes only at the ABI.

**Phase to address:** P1.

---

### Pitfall 22: Control catalog as the only validation app

**What goes wrong:** The catalog exercises happy paths of controls the team chose. It misses third-party XAML (Toolkit, Material), custom templates, large item sets, and theme/DPI changes.

**Prevention:** Add three validation inputs beyond the catalog: the Themes/Toolkit XAML corpus (Pitfall 8), image-comparison tests using the headless host and golden images from real Uno/WinUI on Windows (Uno's headless runtime makes this feasible [I: §5.4]), and a large-list stress page (virtualised `ItemsRepeater`/`ListView` with 100k items and templated rows). Keep golden-image provenance (host, DPI, theme, font) in the filename.

**Phase to address:** P4 (headless image tests), P5.

---

## Minor Pitfalls

### Pitfall 23: Licence and provenance bookkeeping
**What goes wrong:** Files derived from WinUI (MIT) and Uno (Apache-2.0) lose attribution; the three libraries Toolkit/Themes/Extensions have unread licences [U: §14].
**Prevention:** Per-file header naming source file and SHA; a generated NOTICE; check licences of Toolkit/Themes/Extensions before they ship through the projection.

### Pitfall 24: Wasm startup and download size ignored until late
**What goes wrong:** Even a small wasm runs 10+ MB uncompressed with fonts and theme; start-up compile time matters in browsers [K].
**Prevention:** Track compressed download size and instantiate time in the P8 CI; stream-compile, lazy-load optional features/fonts.

### Pitfall 25: Platform-conditional XAML and code (`win:`, `skia:`, `wasm:`, `#if IS_WINUI`)
**What goes wrong:** 106 Toolkit files switch on `IS_WINUI`; 13 have platform code [M: §11.1]. A loader that ignores `mc:Ignorable` prefixes mis-resolves types.
**Prevention:** Implement the prefix/`mc:Ignorable` semantics once in the XAML IR, with a defined platform id for the Rust core (decide whether it presents as `skia`, `wasm`, or a new prefix).

### Pitfall 26: Hot Reload and tooling expectations leak back in
**What goes wrong:** Users expect Hot Reload; the port has no managed code to patch. Out of scope [D: PROJECT.md]; scope creep returns through "a quick dev server".
**Prevention:** Keep it in Out of Scope; if wanted, the runtime XAML loader is the only reload surface in M1.

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| `Rc<RefCell<T>>` for every object | Compiles fast | Re-entrancy panics (P6), no FFI-stable handles, no tracker hook (P4), per-type size | Never in the public object graph; acceptable inside a leaf module with no callouts |
| Generic `Property<T>` store | Typed ergonomics | Monomorphisation size (P9), harder ID-based ABI | Only as a thin wrapper over one non-generic store |
| `todo!()` / empty body to keep the tracker green | "Done" status | Invisible behaviour hole (P1) | Never |
| Copy a FerroUI control "for now" | Fast catalog | Avalonia semantics baked in (P3) | Never for controls; only for tooling scripts |
| Resolve `ThemeResource` once at load | Simple resolver | Theme never switches (P2) | Never |
| Hand-written `extern "C"` | Quick demo | Panic UB, ID drift (P14) | Spike code only, deleted before P7 |
| Separate compiler and loader parsers | Parallel work | Divergent XAML behaviour (P8) | Never; one IR |
| Two Skia builds in one process | Idiomatic bindings | Crashes, double memory (P10) | Never in a shipping config |
| `panic = "unwind"` everywhere | Safer panics | Size, ABI mismatch with Emscripten and C# (P12, P14) | Dev builds only |
| Skip the baseline "to move faster" | Time | No defensible size/speed claim (P17) | Never; it is a core-value requirement |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| WinUI C++ at `1.6-stable` | Assuming it builds or that all internals are present | Treat as read-only reference; mark files with missing internals "reconstructed" (P13) |
| Uno C# as guide | Copying its GC-reliant code or deviations as WinUI behaviour | WinUI C++ wins; Uno consulted for edge cases and logged in `DEVIATIONS` |
| FerroUI | Taking code, macros, object model | Take method, ABI shape, API-model shape, size rules only (P3) |
| rust-skia | Assuming prebuilts exist for every target and match SkiaSharp | Verify per target; decide by spike (P10) |
| `libSkiaSharp` C API | Assuming it covers Uno's paint calls | Coverage table from spike; shim what is missing (P10) |
| .NET Emscripten SDK | Using a newer rustc than the pinned Emscripten supports | Pin versions; test `NativeFileReference` of a Rust staticlib in CI (P12) |
| HarfBuzz / ICU | Three shapers in one binary | One shaper chosen at design time (P10) |
| Browser | Requiring threads (COOP/COEP) | Single-thread path first; threads optional (P11) |
| Headless host | Treating screenshots as ground truth | Golden images only from real Uno/WinUI on Windows, with provenance (P22) |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Property set per call over the ABI | High CPU in marshalling, slow startup of a C# app | Frames and signal slots (batching) before bindings (P14) | M2, thousands of properties during template expansion |
| Per-type generic instantiation | Binary and compile-time growth | One non-generic core (P9) | Already at hello-world: ~1.4 MB per pipeline in FerroUI |
| Layout invalidation storms | Frame time spikes, `LayoutUpdated` loops | Port WinUI's layout queue and cycle limit exactly; test with nested `Grid`/`StackPanel` | A few thousand elements, or any app with re-entrant `MeasureOverride` |
| Non-virtualised item lists | Memory and startup blow up | Port `ItemsRepeater`/`ListView` virtualisation from C++ early and stress-test | ~10k items |
| Large generated markup | Slow compile, big binary | Generated code calls helpers; data tables over code (P8, P9) | Themes (410 templates) compiled in |
| GPU resource churn on frame | Allocations per frame; GC-like pauses via Skia caches | Retain resources on visuals; cap caches; measure with traces | Animated scenes at 60 Hz |
| Text measure on every pass | Slow layout with text-heavy pages | Cache shaping results per (text, font, width) as WinUI does | Pages with thousands of `TextBlock`s |

## Security Mistakes

| Mistake | Risk | Prevention |
|---------|------|------------|
| `unsafe` spread outside designated modules | Memory unsafety in a framework with a C ABI | Name the allowed modules; require invariants in comments and a PR line "new unsafe" (FerroUI PR template) |
| ABI trusts handle IDs from the host | Use-after-free or type confusion on a stale handle | Generational 64-bit handles validated on every call (P4, P14) |
| ABI trusts string/length from the host | Out-of-bounds read | Explicit lengths, UTF validation at the boundary |
| Runtime XAML loader instantiating arbitrary types | Remote XAML as code execution (types with side effects, `x:Bind` strings, resource URIs) | Whitelist loadable types per the API model; no file/URI resolution outside app-supplied roots; loader is opt-in |
| `ResourceDictionary Source=` / image URIs from untrusted markup | Path traversal, SSRF | Resolve only against package/asset roots |
| Native-hosting APIs (`Win32NativeWindow` etc.) | Foreign window handles | Hosts own validation; not in core |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Controls render but do not respond to state | App feels dead (P2) | State conformance suite |
| Focus, keyboard and access keys differ from WinUI | Keyboard users blocked | Port focus manager and `KeyboardAccelerator` behaviour from C++; tab-order tests |
| Wrong DPI/rounding | Blurry 1px borders, misaligned text | Layout rounding golden tests at 125/150/175% (P13) |
| IME/text input missing in browser and mobile | CJK input broken | Dedicated input phase with a hidden native text element on WASM (P15) |
| No screen reader | Excludes users; legal risk | Automation peers in class model from P1; platform bridges in P10 |
| Slow first paint on WASM | Users leave | Track time-to-first-frame, lazy-load fonts and optional features (P24) |

## "Looks Done But Isn't" Checklist

- [ ] **Control ported:** Often missing state transitions and template parts. Verify the template-contract test (part names present, states exist, setter targets change) passes for the real Themes XAML, not just a test template.
- [ ] **Property system:** Often missing precedence, inheritance and coercion. Verify the source-pair matrix test and re-entrancy torture test pass.
- [ ] **XAML loader:** Often missing `ThemeResource` re-evaluation, implicit style lookup and namescopes in templates. Verify the 127 Themes files parse with zero unknowns and a theme-flip test changes realised templates.
- [ ] **Layout:** Often missing rounding and DPI. Verify golden geometry at fractional scales against Uno/WinUI numbers.
- [ ] **Tests ported:** Often skipped or non-asserting. Verify count of upstream tests ported, run, passing; zero `#[ignore]`; stub-detector passes (P1).
- [ ] **C ABI:** Often only exercised by Rust. Verify a C (or C#) harness drives it in CI and the fingerprint check is green.
- [ ] **Lifetime:** Often untested across a collector. Verify the cross-collector cycle spike frees both sides and live-object counters return to zero.
- [ ] **WASM:** Often built only in the Rust-only configuration. Verify the .NET-hosted `NativeFileReference` configuration separately, from a clean machine.
- [ ] **Skia:** Often two copies. Verify the link map has one Skia and one shaper.
- [ ] **Binary size:** Often measured on hello world only. Verify the budget CI covers a representative slice with themes and a catalog page, native and wasm.
- [ ] **Text:** Often "renders" but metrics differ. Verify measured widths/heights match Uno at two DPIs.
- [ ] **Accessibility:** Often absent from controls. Verify each control exposes an automation peer hook.

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| Hollow ports (P1) | MEDIUM | Freeze new porting; add stub-detector and test-pass metrics; sweep `todo!`/empty bodies into a ranked list; re-port the worst by criticality |
| Avalonia object model leaked in (P3) | HIGH | Identify the leaked layer (store, styling, state); rewrite behind the existing trait boundary; re-run template contract suite; avoid partial migration |
| `Rc<RefCell>` re-entrancy (P6) | HIGH | Introduce handle/arena for the offending subsystem; convert callers one tier at a time; the torture test is the gate |
| Lifetime cycles discovered at M2 (P4) | HIGH | Add tracker hook and weak edges; audit every handler list and template parent link; add leak test to CI |
| Theme state broken (P2) | LOW-MEDIUM | Add contract suite; fix control-side `GoToState` names and part lookups; usually localised per control |
| Size bloat (P9) | MEDIUM | `cargo bloat` top-N; collapse generics to non-generic cores; feature-gate; theme trimming. Cheaper if budget CI existed |
| Two Skia (P10) | MEDIUM-HIGH | Introduce `Canvas` abstraction if absent; switch binding; re-test shaping metrics |
| Emscripten link failure (P12) | MEDIUM | Pin matching toolchains; build std locally; fall back to Rust-only wasm for M1 and re-scope M2 wasm |
| ABI drift (P14) | HIGH after public use | Fingerprint check; versioned ABI; never reuse IDs |
| Layout numerics differ (P13) | MEDIUM | Switch numeric type per layer; regenerate goldens; audit rounding call sites |

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| 1 Name coverage vs behaviour | P0, all | Gate: zero `todo!`/`#[ignore]`; ported-tests-passing metric; stub-detector |
| 2 Theme XAML never changes state | P2, P5, P6 | Template-contract suite on real Themes XAML; theme-flip test |
| 3 FerroUI object model imported | P0, P1 | Take/do-not-take record; no Avalonia names outside `DEVIATIONS` |
| 4 GC vs refcount lifetime | P0 (spike), P1, P7, M2 | Cross-collector cycle spike frees both sides; live-object counters |
| 5 Class model not overridable externally | P1, P7 | Subclass-from-C test; API model has overrides/methods |
| 6 Re-entrancy vs borrow rules | P0, P1, P3 | Torture test passes in chosen design; no borrows across callouts |
| 7 Property precedence | P1 | Source-pair matrix; callback sequence tests |
| 8 XAML breadth | P2, P6 | 127 Themes + 49 Toolkit files parse with zero unknowns; one IR, two back ends |
| 9 Binary size | P0, P1, P5, P8 | Size-budget CI fails on regression; bloat report per phase |
| 10 Two Skia / C-API coverage | P0, P4, M2 | Coverage table; link map shows one Skia/shaper |
| 11 Skia threading | P4, P8, P10 | Single-thread path default; Send/Sync enforced; context-loss test |
| 12 Rust into .NET Emscripten | P0, P8, M2 | Clean-machine spike passes; versions pinned; both link configs tested |
| 13 Source-of-truth and numerics | P0, P3 | Precedence rule recorded; goldens at fractional DPI; SHA in headers |
| 14 Panics, unsafe, ABI | P1, P7 | Generated `extern "C"` wrappers with `catch_unwind`; C harness in CI; fingerprint check |
| 15 Text/input/a11y deferred | P1, P4, P10 | Peer hook in class model; text metrics golden vs Uno |
| 16 Composition mismatch | P4, P5 | Table of composition calls and Uno stubs; fake-clock animation tests |
| 17 Claims before baseline | P0 | Baseline numbers committed before any size/speed claim |
| 18 `Uno.UWP` sprawl | P9 | On-demand list; typed `NotSupported`, no `todo!` |
| 19 Build time | P0, P1 | PR build time budget; crate-tier layout |
| 20 Multi-agent drift | P0 | Generated shared files; stale-tracker `--check`; upstream-test diff check |
| 21 C# idioms literally | P1 | Review rule from porting guide; no BCL clones |
| 22 Catalog only | P4, P5 | Corpus, golden images, large-list stress |
| 23 Licence/provenance | P0, ongoing | Per-file header; generated NOTICE |
| 24 Wasm startup | P8 | TTFF and compressed size tracked |
| 25 Platform-conditional XAML | P2, P6 | `mc:Ignorable` tests on the Themes platform-prefixed files |
| 26 Hot Reload leakage | roadmap | Remains in Out of Scope |

## Phase-Specific Research Flags

| Phase | Needs deeper research? | Why |
|-------|------------------------|-----|
| P0 spikes | Yes, each spike is research | WASM link, Skia coverage, cross-collector lifetime, baseline: none has been built [U: HANDOFF §14] |
| P1 class model | Yes | Re-entrancy-safe storage design and overrides table have no Rust precedent for a WinUI-shaped model |
| P2 resources/XAML IR | Yes | MS-XAML behaviour lives in C++ and Uno.Xaml; the generator was not inspected [U] |
| P3 layout | Moderate | Source is clear; numeric types and rounding need checking in the C++ |
| P4 composition/text | Yes | Uno stubs for several composition types; text metrics oracle |
| P5 controls | Standard patterns once P1-P4 hold | Volume, not novelty |
| P6 compiler/loader | Moderate | IR is the risk, not the emission |
| P7 ABI | Moderate | FerroUI's design is documented; adapt to WinUI model |
| P8 WASM | Yes | Gated by the P0 spike |
| P9 `Uno.UWP` | Standard, large | Breadth |
| P10 hosts | Yes per platform | Context loss, IME, accessibility bridges |
| M2 projection | Yes | Lifetime tracker, subclassing, binding to C# objects; whole of HANDOFF §8 |

## Sources

- X:/src/uno-rust-port-handoff/HANDOFF.md, sections 1, 4-14 (read; claim tags carried over) and X:/src/uno-rust-port-handoff/.planning/PROJECT.md.
- [dotnet/runtime #132858: NativeFileReference of a `wasm32-unknown-emscripten` staticlib built with rustc >= 1.87 fails native relink (`--enable-bulk-memory-opt`)](https://github.com/dotnet/runtime/issues/132858), opened 2026-08-27, open and untriaged when fetched (HIGH).
- [The rustc book: wasm32-unknown-emscripten](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-emscripten.html), Tier 2, example Emscripten 3.1.68, ABI warnings, `-fwasm-exceptions` default unless `-Cpanic=abort` (HIGH).
- [Using Rust Inside .NET MAUI Apps (Nick Kovalsky)](https://taublast.github.io/posts/MauiRust/): precedent for Rust calling `sk_*` symbols on a SkiaSharp-owned canvas, dynamic loading on desktop/Android and static linking on iOS (MEDIUM; one author's report, not a Skia compatibility guarantee).
- [rust-skia/rust-skia](https://github.com/rust-skia/rust-skia/) and [rust-skia issue #1242 (duplicate symbols with LLD)](https://github.com/rust-skia/rust-skia/issues/1242): evidence that rust-skia bundles its own Skia and has linker-level duplicate-symbol sensitivity (LOW-MEDIUM; titles only, not read in full).
- [K] items (WinUI float/rounding behaviour, Skia thread rules, browser threading/COOP-COEP, `catch_unwind` at FFI) are general knowledge, not verified this session; verify against the WinUI C++ and Skia docs in the relevant phase research.

---
*Pitfalls research for: Rust port of Uno Platform / WinUI-compatible framework*
*Researched: 2026-12-14*

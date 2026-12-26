# Phase 9: XAML Compiler and Theme Trimming - Context

**Gathered:** 2026-12-19
**Status:** Ready for planning

<domain>
## Phase Boundary

The same markup compiles to Rust as a second backend over the loader's IR, the compiled catalog is image-identical to the loader catalog, and the theme links by use.

Scope is fixed by ROADMAP.md §Phase 9: XAML-05, XAML-06, BIND-03, across plans 09-01..09-07. The runtime loader stays for dynamic XAML (XAML-04); the WASM host is Phase 10; the C# projection is milestone two. Phase 8's catalog app (`apps/catalog`, pages in `apps/catalog/pages/*.xaml`) is the single XAML input for both catalogs.

</domain>

<decisions>
## Implementation Decisions

### Compiler integration
- **D-01:** **The compiler's output is checked-in generated Rust with a drift gate.** `cargo xtask xaml-check` fails CI when the checked-in generated files differ from what the compiler emits — the same pattern as `api-gen check`. Generated code is reviewable and compiles with the normal build (no build.rs codegen, no proc-macro). — **Reversibility:** reversible — output location and gate are generator conventions.
- **D-02:** **Each compiled XAML page emits a Page struct + `InitializeComponent`.** One Rust struct per XAML page (a `Page` subclass vtable) with `x:Name` fields, `InitializeComponent(&mut self)` building the object graph, and event wiring methods — matching WinUI's generated C# shape. Theme units emit equivalent builders. Catalog registers these structs in its page table. — **Reversibility:** costly — the catalog page registry, event-wiring contract and generated code all key to this shape; changing it rewrites the emitter and generated files.
- **D-03:** **The compiler lives in `crates/uno-xamlc`** — a library over `uno-xaml`'s IR plus a CLI binary that any app or Phase 10's WASM build can invoke; `cargo xtask xaml-gen` / `xaml-check` are thin wrappers over it. — **Reversibility:** reversible — crate location and CLI can move without changing emitted code.

### x:Bind model
- **D-04:** **`x:Bind` binds against code-behind struct fields.** The compiled page/UserControl struct is the x:Bind source; bindable members are Rust fields on that struct; the compiler validates the path against the struct definition and emits typed accessors. A bad path fails the build with file, line and column. DataTemplates bind against the item type named by `x:DataType`. — **Reversibility:** costly — the code-behind struct contract and generated accessors are the user-facing x:Bind surface.
- **D-05:** **OneWay/TwoWay change notification is a generated Bindable trait on the page struct.** Generated `get_<path>` / `set_<path>` accessors, a `subscribe("Field", callback, ctx)` method mirroring INotifyPropertyChanged, and a generated `notify_<field>_changed()`; TwoWay writes back through the generated setter and notifies the source. — **Reversibility:** costly — code-behind structs and user code call the generated notify/set methods.
- **D-06:** **`x:Bind` scope is pages/UserControls plus DataTemplates with `x:DataType`.** `x:Phase` gates phased binding evaluation per item in DataTemplates. ControlTemplates continue to use `TemplateBinding` / `ThemeResource` (no x:Bind in ControlTemplates this phase). OneTime is the default mode; OneWay, TwoWay, function binding and event binding are all in scope. — **Reversibility:** reversible — adding ControlTemplate support later is additive.

### Theme by-use linking
- **D-07:** **A theme unit is one per-control corpus file.** The vendored corpus is already split per control (`Button_themeresources.xaml`, `CheckBox_themeresources.xaml`, …); each control's file becomes a unit, and shared token files (`Common`, `CornerRadius`, `TextBlock`, …) form always-included base units. — **Reversibility:** reversible — the unit split is generated from the corpus.
- **D-08:** **Used units are computed by reachability.** The compiler derives used control types from the app's compiled XAML element names plus the Rust control types the app's code references (passed as an input list by the app/xtask), pulls each control's unit and its transitive resource references, and fails the build if a referenced type has no unit. No whole-crate scan, no hand-written manifest. — **Reversibility:** reversible — the reachability input is an explicit compiler parameter.
- **D-09:** **By-use is the default build mode** for apps using the compiler; the whole-theme build stays available via a flag/feature for comparison and for the loader-only path. — **Reversibility:** reversible — a build flag selects between the two embedded tables.
- **D-10:** **The size report is a checked-in JSON record plus an xtask report.** `cargo xtask size-report` builds the same app twice — whole-theme vs by-use — and records per-unit rodata bytes and totals to a checked-in JSON record (like `baseline/results.json` / `stress-07.json`); a test asserts by-use < whole-theme. No size claim is published before comparison with the Phase 1 baseline. — **Reversibility:** reversible — record format and location are regenerable.

### Parity proof
- **D-11:** **The compiled catalog is a feature-gated build of the one `apps/catalog` crate.** Default builds loader pages + loader theme; a `compiled` feature swaps in the generated page structs + by-use compiled theme units. The golden runner renders the same page/theme/text-scale/state matrix in both builds; compiled candidates are diffed against the loader candidates. — **Reversibility:** costly — the golden runner, catalog build matrix and CI jobs key to this feature split.
- **D-12:** **Compiled-vs-loader parity uses the existing image-diff policy with loader candidates as reference.** Tolerance is the frozen policy (`channel_threshold = 4`, `max_diff_fraction = 0.0001` CPU; GL policy unchanged); the loader goldens against Uno reference renders stay as Phase 8 produced them. No loosening without the policy re-baseline rule. — **Reversibility:** reversible — policy file and diff invocation are shared with Phase 8.
- **D-13:** **An uncompilable construct in an app page fails the build** with file, line and column. A page may opt out to the runtime loader only through an explicit directive (e.g. an `x:Compile="false"`-style attribute) that is recorded in a deviation/coverage report — fallbacks are visible, never silent. — **Reversibility:** reversible — the opt-out attribute and report are additive.

### Carried forward (not re-decided)
- **D-14 [informational]:** WinUI C++ at `winui3/release/1.6-stable` `14364e6c` wins on disagreement except where Phase 5 D-12 says otherwise; Uno `2644c82a6f` guides; differences go to `tracking/deviations` with citations (Phase 2 D-13, Phase 3 D-02, Phase 6 D-09).
- **D-15 [informational]:** Templates use the `TemplateFactory` recipe seam (Phase 4 D-05); the loader and the Phase 9 compiler produce the same recipe shape (Phase 6 D-10).
- **D-16 [informational]:** The Fluent theme corpus is Uno's `src/Uno.UI.FluentTheme` embedded in the binary (Phase 6 D-01..D-03); by-use linking replaces whole-theme embedding with per-control units. The template-contract suite (CTRL-04) is keyed to this corpus.
- **D-17 [informational]:** Catalog pages are `apps/catalog/pages/*.xaml`, the single input for the loader catalog, compiled catalog and Phase 10 WASM catalog (Phase 8 D-01); the catalog shell is NavigationView + Frame (Phase 8 D-02); no code-built pages, no state-override mode (Phase 8 D-03).
- **D-18 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22).
- **D-19 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated; anything unanticipated is asked about before adding. `roxmltree =0.21.3` is already approved (Phase 6).

### Gap closure (2026-12-25, after the first verification)
- **D-20 (owner):** **D-13 covers resource dictionaries too.** A `ResourceDictionary.Source` that names a file outside the compile set fails the build with file, line and column, unless it is explicitly opted out. It never falls back to the runtime loader silently (F-9-2, T-9-16).
- **D-21 (owner):** **A catalog page uses a real event attribute**, so the compiled catalog contains generated event wiring (SC1). The loader build of the same page must keep working and stay image-identical.
- **D-22 (follows the core value, WinUI fidelity):** **`x:Bind` initialises on `Loading`, as WinUI and Uno do**, not during activation. Check the upstream sources first. If they say otherwise, record that instead.
- **D-23 (owner, recorded 2026-12-26):** **`run_case` pumps 29 frames instead of 30 after activation**, because new storyboards now start their clock in the frame that begins them (09-25). It is kept only if all 84 candidates are byte-identical to the ones before 09-25. No reference, threshold or policy changes.
- **D-24 (owner, recorded 2026-12-26):** **`{Binding}` gets a real `LostFocus` update trigger in this phase** (plan 09-26), and `TextBox.Text` uses it by default, as in WinUI. This closes the leftover `awaiting:phase5:focus` marker in uno-binding and makes BIND-01's `UpdateSourceTrigger` true.

### Claude's Discretion
Not discussed — open for research/planning:
- Exact generated-file layout and module structure under `crates/uno-xamlc` and the catalog; the generated code's internal helpers (helpers instead of inline literals per ROADMAP 09-02).
- The IR hardening list (XAML-06) and the exact IR comparison test shape (a test feeding the same files to loader and compiler and comparing IR).
- The opt-out directive's exact syntax and coverage-report format.
- Theme unit dependency extraction details (how transitive `StaticResource`/`ThemeResource` references across corpus files are resolved, and how `ThemeDictionaries`/Light/Dark/HighContrast entries are kept per unit).
- How `x:Phase` maps onto the items machinery's phased realization; how function and event binding method signatures are typed against routed event args.
- The compiler's supported-construct matrix per plan and which Uno/WinUI tests are ported; plan order inside the phase.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table (binary size is a design input).
- `.planning/REQUIREMENTS.md` — XAML-05, XAML-06, BIND-03; XAML-04 (runtime loader stays); BIND-01/BIND-02 (existing binding layer); out-of-scope table.
- `.planning/ROADMAP.md` §Phase 9 — goal, four success criteria, plans 09-01..09-07; cross-cutting gates at the top.
- `.planning/STATE.md` — Blockers/Concerns (Phase 6 corpus gate; Phase 6 size budget history).

### Prior decisions and evidence
- `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-CONTEXT.md` — D-01..D-04 (catalog app shape, XAML pages as single input, settings).
- `.planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-CONTEXT.md` — D-01..D-04 (embedded corpus, unknowns baseline), D-10..D-15 (carried-forward rules).
- `.planning/phases/04-styling-templating-animation-and-binding/04-CONTEXT.md` — D-03 (`BindableObject`), D-05 (`TemplateFactory`), D-06 (diagnostics sink/strict flag).
- `.planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/07-CONTEXT.md` — D-14..D-18 (carried-forward rules).
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-CONTEXT.md` — D-13/D-22 (API model `add_type`).
- `.planning/phases/02-object-model-and-api-model/02-CONTEXT.md` — D-13 (WinUI pin), D-15 (ARCHITECTURE day-one rules).
- `docs/adr/0003-object-storage.md` — storage design; no borrow across callouts.
- `api/sources/SOURCES.md`, `api/sources/overrides.json` — how types not in XamlOM are added.

### Research and baselines
- `.planning/research/ARCHITECTURE.md` — §5.1 (resource lookup order), §5.2 (Style/templates/TemplateFactory), §6 (host boundary), §7 (C ABI seam), Pattern 4 (programmatic first, markup second).
- `.planning/research/PITFALLS.md` — Pitfall 2 (templates parse but never change state), Pitfall 6 (borrow panics), Pitfall 9 (size features), Pitfall 10 (XAML never inlined as Rust literals), Pitfall 13 (deviation logging).
- `.planning/research/STACK.md` — approved crates, "What NOT to use".
- `baseline/BASELINE.md`, `baseline/results.json`, `baseline/stress-07.json` — Phase 1 baseline and record conventions the size report follows.
- `image-diff-policy.toml`, `image-diff-policy-gl.toml` — frozen tolerance policy (T=4, F=0.0001 CPU).
- `tracking/xaml-unknowns-baseline.txt`, `tracking/upstream-tests/README.md`, `tracking/deviations/` — corpus unknowns baseline and deviation register.

### Local upstream sources (read-only)
- `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` — `src/dxaml/xcp/components/markup` (XAML compiler / x:Bind codegen, `XamlCompiler`, `Bind` codegen, `x:Phase`), `src/dxaml/xcp/core/Parser/` (XamlNode, parser), `src/dxaml/xcp/core/core/elements/` (VisualStateManager, Style, ControlTemplate, ThemeResource), `src/dxaml/xcp/dxaml/themes/generic.xaml`, `src/controls/dev/CommonStyles/*_themeresources.xaml`.
- `X:\src\uno` @ `2644c82a6f` — `src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/` (Uno's XAML code generator: `XamlCodeGenerator`, `XamlFileGenerator`, `XBindCodeGenerator`, `StateGenerator`, `GlobalStaticResources`), `src/Uno.UI/UI/Xaml/Markup/Reader/`, `src/Uno.UI.FluentTheme/` (corpus + `FluentMerge.targets`), `src/Uno.UI/UI/Xaml/Style/`, `Uno.UI.UnitTests`/`Uno.UI.RuntimeTests` for x:Bind and XAML generator tests.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/uno-xaml/` — the shared front end: `scanner.rs` (XML tokens with positions), `parser.rs` (typed positioned `XamlNode`s), `node.rs` (`XamlDocument`, `XamlNode`, `DirectiveKind` including `Phase`, `FieldModifier`, `Class`, `Load`), `namespace.rs`, `type_registry.rs`, `markup_extensions.rs`, `conditional` handling, `xuid.rs`, `loader.rs`/`object_writer.rs` (runtime loader, XAML-04). Its `lib.rs` and `node.rs` already document the IR as what the loader and the Phase 9 compiler both consume.
- `crates/uno-theme-fluent/` — `build.rs` embeds the 114-file corpus and generates the merged `themeresources.xaml` + `corpus_table.rs`; `src/lib.rs` `install()`, `corpus_table()`, `lookup()`, `THEME_RESOURCES_URI`. By-use units split this corpus per control file.
- `crates/uno-styling/` — `resource_dictionary.rs`, `theme_resource.rs`, `default_styles.rs`, `framework_theming.rs`; `ResourceDictionary` lazy/theme dictionaries and `ThemeResource` re-resolution the compiled templates must plug into.
- `crates/uno-element/src/visual_state_manager.rs`, `control_template.rs`, `template_binding_expression.rs`, `framework_template.rs`, `namescope/` — VSM, templates, TemplateBinding, name scopes the compiled output must behave identically through.
- `crates/uno-binding/` — `bindable_object.rs` (`BindableObject` trait, `subscribe`), `property_path_listener.rs`, `binding_expression.rs`, `binding.rs` (`ValueConverter`); x:Bind's generated change notification mirrors the same observer model.
- `crates/uno-meta/src/metadata_api.rs`, `crates/uno-meta/src/dynamic_metadata.rs` — type/property lookup and dynamic page registration the compiled page structs join.
- `apps/catalog/` (Phase 8, 08-19..08-21) — catalog crate, `build.rs` page embedding, `src/pages.rs` page registry, `pages/*.xaml`, `tests/goldens_catalog.rs`, `tests/catalog_pages.rs`.
- `tools/xtask` — CI gates (stub gate, port tracker, size budget, image diff, template-contract, corpus-unknowns); `xaml-gen`/`xaml-check`/`size-report` join here.
- `tools/api-gen` — the checked-in generated output + drift-check pattern (`api-gen check`) that `xaml-check` mirrors.
- `tools/oracles/uno-capture/`, `crates/uno-host-headless/src/golden.rs` — golden reference renderer and candidate runner; `image_diff.rs` policy checks.

### Established Patterns
- One upstream file maps to one Rust file with a header citing upstream files and SHA. The port tracker and stub gate are CI gates; `todo!()`, `unimplemented!()` and unwaived `#[ignore]` are rejected.
- A ported test counts only if it exists, asserts something and passes in the same run.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi`, the FFI and host crates.
- No `RefCell` borrow is held across a callback; validation runs in `ClassVTable::validate_set`.
- Generated outputs are checked in and drift-checked (`api-gen check`); new public types get append-only `ids.lock` IDs.
- Core is single-threaded, pump-driven, never reads the clock, never spawns a thread.
- Callbacks are `extern "C"` function pointers plus a context pointer, never stored closures; no per-type startup registration.
- XAML is never inlined as Rust string literals (Pitfall 10); the compiler emits code that builds the object graph through the normal activation/property APIs.
- The loader's `TemplateFactory` recipe shape (Phase 4 D-05, Phase 6 D-10) is the seam both backends emit through.

### Integration Points
- `crates/uno-xamlc` joins the workspace `members`; `cargo xtask xaml-gen` / `xaml-check` / `size-report` join `tools/xtask`.
- `crates/uno-xaml` IR gains whatever hardening XAML-06 needs (one front end for both backends; IR comparison test).
- `apps/catalog` gains the `compiled` feature build, generated page structs, and the compiled-vs-loader golden run.
- `crates/uno-theme-fluent` gains per-control units and the by-use table beside the whole-theme table.
- `tracking/upstream-tests` gains the x:Bind/XAML-generator rows; `tracking/deviations` gains any opt-out page records and compiler deviations.
- `.github/workflows/ci.yml` gains `xaml-check`, the compiled catalog golden run, the IR comparison test and the size report check.

</code_context>

<specifics>
## Specific Ideas

- Emitted code uses helpers instead of inline literals (ROADMAP 09-02); generated Rust is checked in and diffed by `xaml-check`.
- The IR comparison test feeds the same files (catalog pages + theme corpus) to both the loader and the compiler and compares the IR (SC4).
- The template-contract suite runs against both backends (loader templates and compiled templates); a theme flip updates compiled templates (SC2).
- The compiled catalog's golden images must match the loader catalog's within tolerance on every page and state (SC1).
- The size report shows the by-use theme build smaller than the whole-theme build (SC4), recorded against the Phase 1 baseline conventions without publishing a claim.
- `x:Bind` bad path fails the build with file, line and column (SC3).

</specifics>

<deferred>
## Deferred Ideas

- x:Bind inside ControlTemplates — deferred; ControlTemplates use TemplateBinding/ThemeResource this phase.
- Per-key theme trimming — deferred; per-control corpus-file units are the chosen granularity.
- Publishing a size claim — only after comparison with the Phase 1 baseline (PROJECT.md constraint).
- WASM host and browser catalog — Phase 10.
- C# projection — milestone two.

</deferred>

---

*Phase: 9-XAML Compiler and Theme Trimming*
*Context gathered: 2026-12-19*

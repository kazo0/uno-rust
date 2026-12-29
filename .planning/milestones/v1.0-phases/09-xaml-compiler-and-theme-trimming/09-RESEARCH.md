# Phase 9: XAML Compiler and Theme Trimming - Research

**Researched:** 2026-12-19
**Domain:** Build-time XAML-to-Rust compiler over a shared IR, `x:Bind` code generation, per-control theme trimming, compiled-vs-loader golden parity
**Confidence:** MEDIUM (HIGH for in-repo seams and current state; MEDIUM for the emitter/codegen design; the major shape decisions are locked in CONTEXT.md)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
- **D-01:** **The compiler's output is checked-in generated Rust with a drift gate.** `cargo xtask xaml-check` fails CI when the checked-in generated files differ from what the compiler emits — the same pattern as `api-gen check`. Generated code is reviewable and compiles with the normal build (no build.rs codegen, no proc-macro). — **Reversibility:** reversible — output location and gate are generator conventions.
- **D-02:** **Each compiled XAML page emits a Page struct + `InitializeComponent`.** One Rust struct per XAML page (a `Page` subclass vtable) with `x:Name` fields, `InitializeComponent(&mut self)` building the object graph, and event wiring methods — matching WinUI's generated C# shape. Theme units emit equivalent builders. Catalog registers these structs in its page table. — **Reversibility:** costly — the catalog page registry, event-wiring contract and generated code all key to this shape; changing it rewrites the emitter and generated files.
- **D-03:** **The compiler lives in `crates/uno-xamlc`** — a library over `uno-xaml`'s IR plus a CLI binary that any app or Phase 10's WASM build can invoke; `cargo xtask xaml-gen` / `xaml-check` are thin wrappers over it. — **Reversibility:** reversible — crate location and CLI can move without changing emitted code.
- **D-04:** **`x:Bind` binds against code-behind struct fields.** The compiled page/UserControl struct is the x:Bind source; bindable members are Rust fields on that struct; the compiler validates the path against the struct definition and emits typed accessors. A bad path fails the build with file, line and column. DataTemplates bind against the item type named by `x:DataType`. — **Reversibility:** costly — the code-behind struct contract and generated accessors are the user-facing x:Bind surface.
- **D-05:** **OneWay/TwoWay change notification is a generated Bindable trait on the page struct.** Generated `get_<path>` / `set_<path>` accessors, a `subscribe("Field", callback, ctx)` method mirroring INotifyPropertyChanged, and a generated `notify_<field>_changed()`; TwoWay writes back through the generated setter and notifies the source. — **Reversibility:** costly — code-behind structs and user code call the generated notify/set methods.
- **D-06:** **`x:Bind` scope is pages/UserControls plus DataTemplates with `x:DataType`.** `x:Phase` gates phased binding evaluation per item in DataTemplates. ControlTemplates continue to use `TemplateBinding` / `ThemeResource` (no x:Bind in ControlTemplates this phase). OneTime is the default mode; OneWay, TwoWay, function binding and event binding are all in scope. — **Reversibility:** reversible — adding ControlTemplate support later is additive.
- **D-07:** **A theme unit is one per-control corpus file.** The vendored corpus is already split per control (`Button_themeresources.xaml`, `CheckBox_themeresources.xaml`, …); each control's file becomes a unit, and shared token files (`Common`, `CornerRadius`, `TextBlock`, …) form always-included base units. — **Reversibility:** reversible — the unit split is generated from the corpus.
- **D-08:** **Used units are computed by reachability.** The compiler derives used control types from the app's compiled XAML element names plus the Rust control types the app's code references (passed as an input list by the app/xtask), pulls each control's unit and its transitive resource references, and fails the build if a referenced type has no unit. No whole-crate scan, no hand-written manifest. — **Reversibility:** reversible — the reachability input is an explicit compiler parameter.
- **D-09:** **By-use is the default build mode** for apps using the compiler; the whole-theme build stays available via a flag/feature for comparison and for the loader-only path. — **Reversibility:** reversible — a build flag selects between the two embedded tables.
- **D-10:** **The size report is a checked-in JSON record plus an xtask report.** `cargo xtask size-report` builds the same app twice — whole-theme vs by-use — and records per-unit rodata bytes and totals to a checked-in JSON record (like `baseline/results.json` / `stress-07.json`); a test asserts by-use < whole-theme. No size claim is published before comparison with the Phase 1 baseline. — **Reversibility:** reversible — record format and location are regenerable.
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

### Claude's Discretion
Not discussed — open for research/planning:
- Exact generated-file layout and module structure under `crates/uno-xamlc` and the catalog; the generated code's internal helpers (helpers instead of inline literals per ROADMAP 09-02).
- The IR hardening list (XAML-06) and the exact IR comparison test shape (a test feeding the same files to loader and compiler and comparing IR).
- The opt-out directive's exact syntax and coverage-report format.
- Theme unit dependency extraction details (how transitive `StaticResource`/`ThemeResource` references across corpus files are resolved, and how `ThemeDictionaries`/Light/Dark/HighContrast entries are kept per unit).
- How `x:Phase` maps onto the items machinery's phased realization; how function and event binding method signatures are typed against routed event args.
- The compiler's supported-construct matrix per plan and which Uno/WinUI tests are ported; plan order inside the phase.

### Deferred Ideas (OUT OF SCOPE)
- x:Bind inside ControlTemplates — deferred; ControlTemplates use TemplateBinding/ThemeResource this phase.
- Per-key theme trimming — deferred; per-control corpus-file units are the chosen granularity.
- Publishing a size claim — only after comparison with the Phase 1 baseline (PROJECT.md constraint).
- WASM host and browser catalog — Phase 10.
- C# projection — milestone two.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| XAML-05 | Build-time XAML-to-Rust compiler honouring `Style`/`ControlTemplate`/`VisualStateManager`/`ThemeResource`/part names, emitting `x:Name` fields, `InitializeComponent`, event wiring and `x:Bind`. | Shared IR in `uno-xaml` (Patterns 1-2); `TemplateFactory` recipe seam for templates/VSM (Pattern 3); checked-in generated output + drift gate (Pattern 6); per-control theme units and reachability (Pattern 5); diagnostics from `SourcePos` (Pitfalls 4, 6, 8, 12). |
| XAML-06 | One shared front end / intermediate form for the loader and the compiler. | Both already parse through `parser::parse_with_options` and fold through `object_writer::fold`; hardening list makes the folded IR and schema helpers public and adds an IR-equality test feeding the same files to both backends (Pattern 1). |
| BIND-03 | `x:Bind` — compile-time bindings, `OneTime` default, function binding, event binding, `x:Phase`. | WinUI `BindAssignment.cs`/`DefaultBindMode.cs`/`PhaseAssignment.cs`/`BindStatus.cs` define modes and phases; generated `Bindable` accessors over code-behind fields (Pattern 4); `BindableObject`/`BindingSource` observer model already exists in `uno-binding`. |
</phase_requirements>

## Summary

Phase 9 adds a second backend over the front end Phase 6 built. The XAML front end already produces a positioned, typed IR in two forms: the flat node stream (`XamlDocument { nodes, namespaces, unknowns }`) and the folded tree (`ObjectNode`/`MemberNode`/`ValueNode` via `object_writer::fold`). The runtime loader consumes that tree through `object_writer::write_document_with`; the compiler will consume the same tree. XAML-06 is therefore mostly a *hardening and exposure* task — making the shared entry point and schema helpers public/stable and adding the cross-backend IR comparison test — not a new parser. The compiler itself is a new workspace crate `crates/uno-xamlc` (library + CLI) with no new external dependencies, whose output is checked-in Rust verified by a drift gate mirroring `api-gen check`.

The largest new design surface is `x:Bind` code generation (BIND-03): a typed path/function expression parser over the code-behind struct, path validation with file/line/column errors, a generated `Bindable` surface (`get_`/`set_`/`subscribe`/`notify_`), OneTime default plus OneWay/TwoWay, event binding, and `x:Phase`-gated evaluation in DataTemplates. WinUI's compiler sources live at `X:/src/microsoft-ui-xaml/src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/` (`BindAssignment.cs`, `PhaseAssignment.cs`, `DefaultBindMode.cs`, `BindStatus.cs`) — **not** at `src/dxaml/xcp/components/markup` as the CONTEXT canonical-refs section states; that directory does not exist at the pin. Uno's generator (`XamlFileGenerator.cs`, `XBindEventInitializerDefinition.cs`) and its generator tests (`XamlGenerationTests/`, `Given_XBindParser.cs`, `Given_xBindPathParser.cs`) are the behavioural reference and the porting test queue.

Two structural risks dominate planning. First, **Phase 8 is still executing** (plan 1 of 21 at research time): `apps/catalog` does not exist yet, and the catalog contract is defined only in `08-19`/`08-20`/`08-21` PLAN.md files. Plans 09-01..09-05 can be developed against the IR and the existing crates with fixtures, but 09-06/09-07 (by-use size report, compiled-vs-loader goldens) depend on the catalog landing. Second, **compiled page construction does not slot into `Frame` activation without care**: `activate_type` creates a dynamic Page through `create_page_with`, which runs `DependencyObject::with_type` and then installs `ControlData`/`PageData`; the generated page's initialization cannot simply use `on_created` because `find_on_created` returns the nearest hook and would shadow `framework_element_created` (theme listener registration). This must be resolved in plan 09-02 before the emitter's shape is fixed.

**Primary recommendation:** Plan 09-01 first as a small, shared foundation: publicize the front end (`parse_and_fold`, `DocumentInfo`/schema helpers, `validate`, `convert_text`), fix the construction-hook chaining question in `uno-element`/`uno-props` or provide an explicit post-activation page initializer, and land the IR-equality test. Then build the emitter (09-02) against synthetic page fixtures, templates/VSM/ThemeResource (09-03), events/markup extensions/conditional/diagnostics (09-04), `x:Bind` (09-05), theme units + size report (09-06), and finally wire the catalog `compiled` feature and parity goldens (09-07) once Phase 8's catalog exists.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| XAML parse, conditional-XAML resolution, typed IR, schema helpers | Core crate (`crates/uno-xaml`) | Compiler (`crates/uno-xamlc`) | XAML-06 requires one front end; the parser/scanner/type registry already live in `uno-xaml` and are shared by the loader. |
| Folded IR validation and conversion at build time | Core crate (`crates/uno-xaml`) | Compiler | `validate`, `convert_text`, `DocumentInfo::resolve_type_name` are the loader's rules; the compiler must reuse them, not reimplement. |
| Rust code generation (`InitializeComponent`, page struct, event wiring, `x:Bind`, template recipes) | Compiler (`crates/uno-xamlc`) | App (`apps/catalog`) | Compiler library + CLI emits checked-in source; app owns the generated files and registers page types. |
| Generated-code drift gate (`xaml-gen`/`xaml-check`) | Tool (`tools/xtask`) | Compiler | Mirrors `api-gen check`: compare regenerated output with checked-in files, list drift. |
| Template / Style / VSM / ThemeResource behavior at runtime | Core crate (`crates/uno-element`, `crates/uno-styling`) | Generated code | The generated code emits through `TemplateFactory`, `Style`, `VisualStateManager`, `set_theme_resource_with_scope`; behavior stays in the core. |
| Page activation and navigation | Core (`uno-element` `Frame`/`Page`/`activation`) + `uno-meta` dynamic metadata | App page registry | `Frame::navigate` activates by `TypeIndex`; generated pages must register a dynamic type + vtable and initialize on activation. |
| `x:Bind` change notification | Generated page struct + `uno-binding` observer model | Compiler | Generated `get/set/subscribe/notify` methods mirror `BindableObject`; the binding engine stays in `uno-binding`. |
| Theme unit split and by-use reachability | Compiler (`uno-xamlc`) + `crates/uno-theme-fluent` | App / xtask input list | Corpus files are already per control; the compiler builds the unit dependency graph and emits the by-use table beside the whole-theme `CORPUS`. |
| Compiled-vs-loader golden parity | App (`apps/catalog`) tests + `uno-host-headless` | `tools/xtask image-diff` | `compiled` feature swaps pages + theme table; same matrix rendered in both builds; loader candidates are the reference. |
| Size report | Tool (`tools/xtask size-report`) | App | Builds same app whole-theme vs by-use, records per-unit rodata bytes and totals to checked-in JSON; a test asserts by-use < whole-theme. |

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `uno-xaml` (workspace) | current | Shared XAML front end, IR, loader, type registry, markup extensions | XAML-06: the compiler consumes the same front end and IR as the loader. |
| `uno-xamlc` (new workspace crate, `crates/*` glob) | 0.0.0 | Compiler library + CLI: validate IR, emit Rust, theme-unit reachability | D-03; no new external crate; `crates/*` is already in `Cargo.toml` members `[VERIFIED: Cargo.toml:3]`. |
| `uno-meta` | current | `TypeIndex`/`PropertyIndex` tables, `metadata_api`, `dynamic_metadata` | All IR nodes carry resolved indices; dynamic page types register through `dynamic_metadata::register_type` (`crates/uno-meta/src/dynamic_metadata.rs:96`). |
| `uno-element` | current | Object activation, `TemplateFactory`/`TemplateContext`, `ControlTemplate`, `DataTemplate`, `VisualStateManager`, `Page`/`Frame`, namescopes | The emitter targets these public APIs; templates emit `TemplateFactory` recipes (`crates/uno-element/src/framework_template.rs:40-64`). |
| `uno-styling` | current | `ResourceDictionary`, `ResourceKey`, `Style`, `ThemeResource` live references, `ResourceScope`, `framework_theming` | Generated Style/ThemeResource emission uses `set_theme_resource_with_scope` / `lookup_with_scope` (`crates/uno-styling/src/theme_resource.rs:196`, `crates/uno-styling/src/resource_resolver.rs:45`). |
| `uno-binding` | current | `BindableObject`, `BindingSource`, property-path parser, `BindingOperations` | Generated `x:Bind` change notification mirrors the observer model (`crates/uno-binding/src/bindable_object.rs:73-112`). |
| `uno-theme-fluent` | current | Embedded corpus table (`CORPUS`), merged `themeresources.xaml`, `install()` | Per-control units split this corpus; by-use table sits beside `CORPUS` (`crates/uno-theme-fluent/src/lib.rs:44-54`). |
| `roxmltree` | `=0.21.3` (workspace) | Already used by `uno-theme-fluent/build.rs` to read corpus files for the merge | Approved Phase 6. The compiler should consume `uno-xaml`'s IR, **not** parse XAML again with roxmltree (XAML-06). |

### Supporting (existing workspace dependencies)
| Library | Purpose | When to Use |
|---------|---------|-------------|
| `serde_json` (`=1.0.157` in workspace) | Size-report JSON and test fixtures | `cargo xtask size-report` record; theme unit graph snapshots. |
| `uno-host-headless` (`golden::render_scene`) | Headless golden candidates | Compiled catalog golden run. |
| `tools/xtask` modules | Gate pattern (`image_diff`, `template_contract`, `corpus_unknowns`) | New `xaml_gen`/`xaml_check`/`size_report` subcommands. |

### Upstream references (read-only)
| Source | Path at pin | Use |
|--------|-------------|-----|
| WinUI XAML compiler | `X:/src/microsoft-ui-xaml/src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/` | `BindAssignment.cs`, `DefaultBindMode.cs`, `PhaseAssignment.cs`, `BindStatus.cs`, `BindUniverse.cs`, `CompiledBindingParseException.cs`, `CodeGenerators/` |
| WinUI binding-path grammar | `.../src/XamlCompiler/BuildTasks/BindingPath/BindingPath.g4` and `BindingPathParser.cs` | `x:Bind` expression grammar reference |
| Uno XAML generator | `X:/src/uno/src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/` | `XamlFileGenerator.cs`, `XamlCodeGenerator.cs`, `XBindEventInitializerDefinition.cs`, `XamlGlobalStaticResourcesMap.cs` |
| Uno generator tests | `X:/src/uno/src/SourceGenerators/XamlGenerationTests/` (134 files), `.../Uno.UI.SourceGenerators.Tests/Given_XBindParser.cs`, `Given_xBindPathParser.cs`, `XamlCodeGeneratorTests/` | Porting test queue for XAML-05/BIND-03 |

**Version verification:** no package installation in this phase; every crate listed is an existing workspace member or dependency. `roxmltree = "=0.21.3"` is the only external crate relevant to XAML parsing and was owner-approved in Phase 6 `[VERIFIED: Cargo.toml:56-57]`.

## Package Legitimacy Audit

No external package is installed by Phase 9. `crates/uno-xamlc` is an internal workspace crate with path dependencies only; `Cargo.toml`'s `members` already includes `crates/*` `[VERIFIED: Cargo.toml:3]`, so adding the crate needs no workspace dependency line and no new external package. The Package Legitimacy Gate is therefore not triggered.

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| (none installed) | — | — | — | — | — | — |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Architecture Patterns

### System Architecture Diagram

```
apps/catalog/pages/*.xaml ──────────────┐
                                        │
theme corpus (115 .xaml files) ─────────┤
                                        ▼
                    uno-xaml::parse_with_options(profile)
                    (scanner → parser → ConditionalScope, one front end)
                                        │
                                        ▼
                    XamlDocument { nodes, namespaces, unknowns }
                                        │
                                object_writer::fold
                                        │
                                        ▼
                    ObjectNode tree (positioned, typed IR)
                     ┌──────────────────┴──────────────────┐
                     ▼                                     ▼
        runtime loader (object_writer)            uno-xamlc compiler
        builds live object graph                  validates + emits Rust
        (write_document_with)                     (validate, convert_text)
                     │                                     │
                     ▼                                     ▼
        loader catalog (default feature)        generated/*.rs (checked in)
                     │                                     │
                     ▼                                     ▼
        tests/golden + goldens_loader            compiled catalog feature
                     │                                     │
                     └────► golden runner ──► compiled candidates
                                              │
                              cargo xtask image-diff
                              (compiled candidate vs loader candidate,
                               image-diff-policy.toml T=4 F=0.0001)
```

### Recommended Project Structure

```
crates/uno-xamlc/
├── Cargo.toml              # lib + bin; path deps: uno-xaml, uno-meta, uno-props,
│                           # uno-styling, uno-element, uno-theme-fluent (types only), serde_json
├── src/
│   ├── lib.rs              # compile_app(), CompileOptions, CompileReport, Diagnostic
│   ├── main.rs             # CLI: gen | check | theme-units | size-info
│   ├── front_end.rs        # wraps uno-xaml: parse + fold + unknown/error policy (XAML-06)
│   ├── emit/
│   │   ├── mod.rs          # module/file layout, header, helpers
│   │   ├── page.rs         # Page struct, InitializeComponent, x:Name fields, vtable
│   │   ├── object.rs       # object-graph construction calls
│   │   ├── templates.rs    # TemplateFactory recipes, Style, VSM, ThemeResource
│   │   └── events.rs       # event wiring, markup-extension emission
│   ├── bind/
│   │   ├── mod.rs          # x:Bind scope, OneTime/OneWay/TwoWay, x:Phase
│   │   ├── parser.rs       # path/function/cast grammar
│   │   ├── validate.rs     # path validation against code-behind struct
│   │   └── bindable.rs     # generated Bindable trait + accessors
│   └── theme/
│       ├── mod.rs          # unit split from corpus
│       ├── graph.rs        # StaticResource/ThemeResource/BasedOn/type refs
│       └── reachable.rs    # reachability from app XAML + Rust control types
├── tests/
│   ├── ir_equivalence.rs   # feeds same files to loader and compiler, compares IR (SC4)
│   ├── diagnostics.rs      # bad path/construct → file:line:column
│   ├── snapshots/          # generated Rust golden text (reviewed)
│   └── theme_units.rs      # unit graph, reachability, missing-unit error
└── ...
apps/catalog/src/generated/ # checked-in generated pages + by-use theme units
tools/xtask/src/            # xaml_gen.rs, xaml_check.rs, size_report.rs (thin wrappers)
```

Exact layout is discretion (D-03, Claude's Discretion); the important seams are `front_end.rs` (the single shared parse+fold path), the emitter, the bind module, and the theme module.

### Pattern 1: One front end, two backends (XAML-06)

**What:** Both the loader and the compiler call the same parse-and-fold path in `uno-xaml`, and the compiler consumes the folded `ObjectNode` tree. The IR-equality test feeds the same files (catalog pages + theme corpus) to both paths and compares the node stream and folded tree.

**Why:** `loader::XamlReader::load_with_options` already parses with `parser::parse_with_options` and hands the `XamlDocument` to `object_writer::write_document_with`, which calls `fold(&doc.nodes, &doc.file)` `[VERIFIED: crates/uno-xaml/src/loader.rs:111-120]` `[VERIFIED: crates/uno-xaml/src/object_writer.rs:309-336]`. The compiler should call the same two functions — ideally a new public `uno_xaml::front_end::parse_and_fold(text, file, options) -> Result<FoldedDocument, XamlError>` used by both, so the test compares one function's output under two caller identities or compares the loader's documented IR path with the compiler's.

**Current public/private surface (hardening list for 09-01):**
- `parse_with_options`, `parse`, `XamlDocument`, `XamlNode`, `SourcePos`, `DirectiveKind`, `Unknown` are public `[VERIFIED: crates/uno-xaml/src/lib.rs:23-37]`.
- `object_writer::fold`, `ObjectNode`, `MemberNode`, `ValueNode` are `pub` in a `pub mod` `[VERIFIED: crates/uno-xaml/src/object_writer.rs:64-92,134]` — already usable by the compiler.
- `object_writer::DocumentInfo`, `Env`, `write_document_with`, `validate`, `convert_text`, `type_name_text`, and `deferred::check_not_root` are `pub(crate)` `[VERIFIED: crates/uno-xaml/src/object_writer.rs:207-215,309,838,1379]` `[VERIFIED: crates/uno-xaml/src/deferred.rs:40-42]` — the compiler cannot call them. XAML-06's hardening exposes a stable public subset: `DocumentInfo`/a schema context with `namespace`, `resolve_type_name`, `error`; `validate`; `convert_text` (or a compile-time conversion function); `check_not_root`; and the template/dictionary key helpers if the compiler emits them.
- `type_registry::{resolve_element, resolve_property, resolve_member, content_property, is_collection_property, is_collection_type, convert_string, converter_for}` are public `[VERIFIED: crates/uno-xaml/src/type_registry.rs:51-203]`.

**IR comparison test shape:** for each file in a fixed input set (`apps/catalog/pages/*.xaml`, `crates/uno-theme-fluent/corpus/Resources/**/*.xaml`), call `parse_with_options` + `fold` through the loader entry (or a public loader `parse_document` helper) and through `uno-xamlc::front_end`, assert `XamlDocument` equality (`XamlDocument` derives `PartialEq`) and `ObjectNode` equality (add `PartialEq`/`Eq` to `ObjectNode`/`MemberNode`/`ValueNode` if needed — they currently derive `Clone, Debug` only `[VERIFIED: crates/uno-xaml/src/object_writer.rs:63-92]`). The test must also assert both produce identical `unknowns` and identical conditional-XAML inclusion for the same `PlatformProfile`.

### Pattern 2: Emit through the existing runtime APIs, never XAML literals

**What:** Generated Rust constructs objects with `activate_type(TypeIndex)` / typed `::create()` calls, sets properties through `set_value(PropertyIndex, Value)`, converts literals through the same `type_registry::convert_string` / `default_value_converter` the loader uses, and calls `namescope::register_name`. No XAML string is embedded in generated Rust (Pitfall 10).

**Why:** The loader's `object_writer` is the reference for every rule — activation errors, value conversion, collection adds, `x:Uid` application, `Style.TargetType`/`Setter.Property` ranking, template validation. The compiler should reuse the exact same helpers (see Pattern 1) so compiled behavior matches loader behavior by construction, which is the cheapest route to SC1/SC2 parity.

**Emit helpers:** generated code should call small generated helper functions (one per page or a shared generated module) rather than inline long property-setting literals, per ROADMAP 09-02 and D-01 (reviewable generated Rust). The helpers can wrap `Value::F64`, `Value::Str`, `PropertyIndex`, etc.

**Page struct shape (D-02) — key open design point:**
The object model has no per-type Rust struct embedded in the object; instances are `Strong<DependencyObject>` with a `ClassVTable` and `class_data` (ADR 0003). A compiled page therefore is a generated Rust struct that *wraps* the page object plus typed `x:Name` fields:

```rust
// Illustrative shape (discretion; confirm against the construction-hook fix in 09-02)
pub struct ButtonsPage {
    pub page: Strong<DependencyObject>,
    pub content_presenter: Strong<DependencyObject>, // x:Name fields
    // ... one field per x:Name in the XAML
}

impl ButtonsPage {
    pub fn from_page(page: Strong<DependencyObject>) -> Self { /* read names via namescope::find_name */ }
    pub fn initialize_component(&mut self) { /* build object graph, set Content, register names, wire events */ }
    // event handlers / bindable accessors
}
```

`Frame::navigate` activates a page through `activate_type(key)` and checks `is_assignable_from(TYPE_PAGE, key)`; `get_content` calls `activate_type` then `PageStackEntry::prepare_content` `[VERIFIED: crates/uno-element/src/navigation/frame.rs:728-746]`. A compiled page's `InitializeComponent` must therefore run on activation. Two viable mechanisms:
1. **Post-activation initializer registry:** `uno-element::page` exposes a public hook or the catalog's page registry wraps navigation/activation so the generated initializer runs after `activate_type` returns and before the page is used. This avoids the `on_created` chaining problem below.
2. **Generated vtable `on_created`:** works only if the hook chains to the base's `framework_element_created`; `ClassVTable::find_on_created` returns the nearest `Some` and does not chain `[VERIFIED: crates/uno-props/src/class_vtable.rs:363-372]`, so a generated hook would shadow the theme-listener registration `[VERIFIED: crates/uno-element/src/framework_element.rs:178-192]`. Also `on_created` runs inside `DependencyObject::with_type` before `ControlData`/`PageData` are installed `[VERIFIED: crates/uno-props/src/dependency_object.rs:110-129]` `[VERIFIED: crates/uno-element/src/control.rs:151-158]` `[VERIFIED: crates/uno-element/src/page.rs:91-110]`. If this route is chosen, the `uno-props`/`uno-element` change to chain `on_created` or expose a base-hook helper must land first.

**Page registration:** register the page's dynamic type with `uno_meta::dynamic_metadata::register_type(name, TypeIndex(TYPE_PAGE))` and a `ClassVTable { type_index: index, base: Some(Page::class_vtable()), ... }` via `uno_element::register_foreign_vtable`; the existing test pattern is `register_page_subclass_with` in `crates/uno-element/tests/frame_navigation.rs:243-271`. Note `create_foreign` for `TYPE_PAGE` calls `create_page_with(type_index, vtable)` and does **not** call `vtable.create` `[VERIFIED: crates/uno-element/src/activation.rs:333-352]`, so the `create` slot cannot be the initializer either.

### Pattern 3: Templates, Style, VSM and ThemeResource through the shared TemplateFactory seam

**What:** Compiled `<ControlTemplate>`, `<DataTemplate>`, `<ItemsPanelTemplate>` emit a `TemplateFactory { instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>, ctx: Option<Rc<dyn Any>> }` whose `instantiate` is a generated `fn` that builds the tree using `TemplateContext::register_name`, `template_bind`, `set_visual_state_groups`, `set_theme_resource`, and `lookup_resource`. `Style`/`Setter`/`VisualStateManager` objects are built with the same generated object-graph code as any other object.

**Why:** This is the Phase 4 D-05 / Phase 6 D-10 seam and the explicit Phase 9 contract (D-15). `TemplateFactory` and every helper are public `[VERIFIED: crates/uno-element/src/framework_template.rs:40-64,137-224]`. `ControlTemplate::create_with_scope` / `DataTemplate::create_with_scope` take the definition `ResourceScope` `[VERIFIED: crates/uno-element/src/control_template.rs:75-86]` `[VERIFIED: crates/uno-element/src/data_template.rs:140-146]`. The loader's `build_template`/`replay_template_ir` in `object_writer.rs` show the exact recipe shape to mirror `[VERIFIED: crates/uno-xaml/src/object_writer.rs:1303-1375]`.

**ThemeResource:** compiled emission must install a live reference through `uno_styling::set_theme_resource_with_scope` (or `TemplateContext::set_theme_resource` inside a template), never a one-shot resolved value; the loader's `theme_resource` markup-extension path does the same `[VERIFIED: crates/uno-xaml/src/markup_extensions.rs:489-517]`. A theme flip then re-resolves the same key through the same scope, which is SC2's theme-flip requirement.

**Part names / VSM:** `VisualStateManager::set_visual_state_groups` and `VisualStateManager::go_to_state` are the runtime; compiled templates must register `x:Name` parts through `TemplateContext::register_name` so `GetTemplateChild`/`FindName` behave identically, and the template-contract suite (`crates/uno-theme-fluent/tests/template_contract.rs`) must pass on both backends.

### Pattern 4: `x:Bind` as typed accessors over code-behind fields (BIND-03)

**What:** For a page/UserControl with `x:Class` (or an implicit name), the compiler generates a code-behind struct with Rust fields for bindable members, validates each `{x:Bind path}` against those fields, and emits a `Bindable` surface: `get_<path>`, `set_<path>`, `subscribe(name, callback, ctx)`, and `notify_<field>_changed()`. `OneTime` is the default; `OneWay` tracks source; `TwoWay` tracks source and target and writes back through the generated setter. DataTemplates with `x:DataType` bind against the item type named there. Function binding, event binding and `x:Phase` are in scope; ControlTemplates are not (D-06).

**WinUI rules to follow:**
- `DefaultBindMode` is a flags enum with `OneTime = 0`, `OneWay = 1`, `TwoWay = 2` `[CITED: X:/src/microsoft-ui-xaml/src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/DefaultBindMode.cs:7-14]`.
- `BindStatus` flags: `HasBinding`, `TracksSource`, `TracksTarget`, `HasFallbackValue`, `HasTargetNullValue`, `HasConverter`, `HasEventBinding` `[CITED: .../Microsoft.UI.Xaml.Markup.Compiler.Core/BindStatus.cs:8-19]`.
- Mode handling in `BindAssignment` — mode is read from the binding, else the object's `DefaultBindMode`, else behaves as `OneTime`; non-OneTime sets `TracksSource`; `TwoWay` sets `TracksTarget`; `FallbackValue`/`TargetNullValue`/`Converter`/`ConverterParameter`/`ConverterLanguage`/`UpdateSourceTrigger` are all binding arguments `[CITED: .../XamlCompiler/BindAssignment.cs:36-103]`.
- `x:Phase` is an integer parsed from the phase member (default 0), ordered ascending by `PhaseAssignment.CompareTo` `[CITED: .../XamlCompiler/PhaseAssignment.cs:7-40]`.
- `x:Bind` path grammar (identifier, member access, indexers, casts, function steps) is in `BuildTasks/BindingPath/BindingPath.g4` and `Parsing/BindPathStep.cs`, `FunctionStep.cs`, `MethodStep.cs`, `RootStep.cs` `[CITED: X:/src/microsoft-ui-xaml/src/src/XamlCompiler/]`.

**Runtime observation:** `uno_binding::BindableObject` already defines `get`/`set`/`subscribe`/`unsubscribe`/`get_index`/`set_index`/`subscribe_collection`/`unsubscribe_collection` `[VERIFIED: crates/uno-binding/src/bindable_object.rs:73-112]` and `BindingSource` wraps either a `DependencyObject` or an `Rc<dyn BindableObject>` `[VERIFIED: crates/uno-binding/src/bindable_object.rs:270-345]`. The generated `Bindable` on the page struct can implement this trait (or a thin generated trait that adapts to it), so the existing binding engine observes generated fields without a second notification system. `notify_<field>_changed()` should call the subscribers registered for that field; TwoWay writes back via `set_<path>` and notifies source.

**Validation and diagnostics:** a bad path fails the build with file, line, column (SC3). Positions are available on every IR node (`SourcePos` on `XamlNode`/`ObjectNode`/`MemberNode`/`ValueNode` `[VERIFIED: crates/uno-xaml/src/node.rs:18-23]` `[VERIFIED: crates/uno-xaml/src/object_writer.rs:64-92]`), and the existing error type formats `file:line:column: message` `[VERIFIED: crates/uno-xaml/src/error.rs:16-37]`.

**`x:Phase` mapping:** `x:Phase` gates phased binding evaluation per item in DataTemplates. The items machinery (Phase 7) realizes containers; the compiler emits bindings tagged with a phase number and the generated item template evaluates phases in ascending order as items are realized. Exact mapping onto the items machinery's phased realization is discretion (Claude's Discretion; see Open Questions).

### Pattern 5: Theme units and by-use reachability (XAML-05)

**What:** The vendored corpus is already one file per control (`Resources/PriorityDefault/Button_themeresources.xaml`, `CheckBox_themeresources.xaml`, …) plus shared token files (`Priority01/Common_themeresources.xaml`, `CornerRadius_themeresources.xaml`, `TextBlock_themeresources.xaml`, `Deprecated_*`, `Common_themeresources_any.xaml`, …) and overlay files (`PriorityOverlay/UnoFluentOverlay.xaml`). Each control file becomes a unit; shared token files form always-included base units (D-07). The compiler builds a dependency graph over the corpus: an entry's key (`x:Key`, `x:Name`, implicit `Style.TargetType`/`DataTemplate.DataType`, or the element's type) and the `StaticResource`/`ThemeResource`/`BasedOn` keys and element type names it references. Reachability starts from the app's compiled XAML element types plus the Rust control type list passed by the app/xtask (D-08); a referenced type with no unit is a build error. `ThemeDictionaries` entries (`Default`, `Light`, `HighContrast`) stay per unit, with `Dark` folded into `Default` as the existing merge does.

**Why:** The corpus split is data (`crates/uno-theme-fluent/build.rs` walks `corpus/` and generates `CORPUS` `[VERIFIED: crates/uno-theme-fluent/build.rs:35-68]`), and the merged dictionary's merge rules (`Dark` → `Default`, duplicate-key replacement, theme-dictionary key hiding top-level) are already implemented in `build.rs:16-23` `[VERIFIED: crates/uno-theme-fluent/build.rs:16-23]`. Cross-file aliases are real: `Button_themeresources.xaml` has `<StaticResource x:Key="AccentButtonBackground" ResourceKey="AccentFillColorDefaultBrush" />` and references `ButtonPadding`, `DefaultButtonStyle`, `UseSystemFocusVisuals`, `ContentControlThemeFontFamily` (grep of the corpus file this session). A per-unit split must pull transitive units for these keys; `Common`/`CornerRadius`/`TextBlock` are always-included bases per D-07, and a key that lives in another control's unit must pull that unit or fail with a positioned error.

**Emission:** beside `CORPUS` (whole-theme), emit a by-use table (e.g. `UNITS: &[(&str, &str, &str)]` or a generated `by_use_table(used: &[TypeIndex]) -> ...` / a generated `compiled_theme_units` module) selected by a build flag/feature (D-09). The whole-theme table stays for comparison and loader-only builds. A missing type has no unit and fails the build (D-08). The size report (`cargo xtask size-report`, D-10) builds the same app whole-theme vs by-use and writes a checked-in JSON record with per-unit rodata bytes and totals; a test asserts by-use < whole-theme.

**Reachability input:** the app/xtask passes the Rust-referenced control types as an explicit compiler parameter (D-08). For `apps/catalog`, this is the list of control types used in `shell.rs`/`pages.rs`/generated code (e.g. `NavigationView`, `Frame`, `Button`, …) plus the element types found in the compiled XAML. Missing type = build error.

### Pattern 6: Checked-in generated output + drift gate (D-01)

**What:** `cargo xtask xaml-gen` runs `uno-xamlc` over the app's XAML and writes generated files into the app's source tree; `cargo xtask xaml-check` regenerates in memory and compares with the checked-in files, exiting 1 with a drift list. This mirrors `tools/api-gen`: `api-gen generate` writes `crates/uno-meta/src/generated.rs` and `bindings/c/uno.h`; `api-gen check` returns a list of drift strings and exits 1 `[VERIFIED: tools/api-gen/src/main.rs:13-46]`.

**Why:** D-01; reviewable generated code; no `build.rs` codegen or proc-macro. CI gains `cargo xtask xaml-check` (CI already runs `cargo run -p api-gen -- check` at `.github/workflows/ci.yml:77-78` `[VERIFIED: .github/workflows/ci.yml:76-78]`).

### Anti-Patterns to Avoid
- **Parsing XAML a second time in the compiler** (roxmltree or a new scanner): breaks XAML-06 and lets loader/compiler semantics diverge.
- **Inlining XAML text or long property-setting literals in generated Rust** (Pitfall 10): emit helper calls and object-graph construction.
- **A second template/closure mechanism**: use `TemplateFactory` (fn pointer + `Rc<dyn Any>` context); no stored closures (PROJECT binary-size rule).
- **A custom value converter or property-path parser for `x:Bind`**: reuse `type_registry::convert_string`/`default_value_converter` for literal conversion; `uno-binding` already has the observer and path machinery for `{Binding}` (x:Bind's typed grammar is separate but its runtime observation should reuse `BindableObject`).
- **Silent fallback from compiled to loader**: an uncompilable construct fails the build with file/line/column; opt-out is an explicit directive recorded in a coverage report (D-13).
- **Hand-written theme unit manifest**: derive units and reachability from the corpus + XAML + type list (D-08).
- **Loosening image-diff tolerance**: use the frozen policy `T=4`, `F=0.0001` CPU (`image-diff-policy.toml`) for compiled-vs-loader; no re-baseline without the policy rule (D-12).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| XAML tokenizing/parsing/conditional XAML | A second parser in `uno-xamlc` | `uno_xaml::{parse_with_options, object_writer::fold}` | XAML-06; the parser already handles `mc:Ignorable`, conditional namespaces, `PlatformProfile`, positions, unknowns. |
| Type/property lookup and value conversion | String tables or a converter | `uno_meta::metadata_api`, `uno_xaml::type_registry::{resolve_element, resolve_property, convert_string}` | Same tables the loader uses; type indices are the ABI's stable IDs. |
| Template replay | A bespoke factory/closure registry | `uno_element::TemplateFactory` + `TemplateContext` | Phase 4 D-05 seam; binary-size rule forbids stored closures; loader already emits this shape. |
| Name scope registration | A separate name map | `namescope::register_name` / `TemplateContext::register_name` | Per-document and per-template namescope behavior, `FindName`, duplicate-name errors. |
| Live ThemeResource | One-shot lookup or a custom theme listener | `uno_styling::set_theme_resource_with_scope` / `TemplateContext::set_theme_resource` | Theme flip re-resolution is built in; SC2 requires compiled templates to update on theme flip. |
| Style application/sealing | A new style applier | `uno_styling::Style` (`create_for_target`, `set_target_type`, `setters`, `apply`) | Precedence, `BasedOn`, sealing and implicit styles already match WinUI. |
| Dynamic page types | A custom registry | `uno_meta::dynamic_metadata::register_type` + `uno_element::register_foreign_vtable` + `ClassVTable` | Existing `Frame`/activation path; append-only dynamic IDs. |
| Binding change notification | A second observable/notifier | Generated `Bindable` implementing/adapting to `uno_binding::BindableObject` + `BindingSource` | Reuses `subscribe`/`unsubscribe` tokens and the observer bridge. |
| Property-path parsing for `{Binding}` | Another path parser | `uno_binding::property_path_parser::parse` | Existing `{Binding}` engine; x:Bind's typed grammar is a separate, narrower parser. |
| JSON record reading/writing | Hand-rolled JSON | `serde_json` (already workspace dependency) | Size report, unit graph snapshots. |
| Image comparison | A custom pixel diff | `cargo xtask image-diff` (pair mode) | Frozen policy, sidecar provenance, diff image output. |
| Drift detection | A bespoke comparison | Mirror `api-gen check`'s `generate`/`check` shape | Same CI gate pattern. |

## Common Pitfalls

### Pitfall 1: `on_created` does not chain — generated page initialization would lose the theme listener
**What goes wrong:** A generated dynamic Page vtable that sets `on_created: Some(initialize)` will be the first non-`None` hook `find_on_created` returns; `FRAMEWORK_ELEMENT_VTABLE.on_created` (`framework_element_created`, which registers the theme-changed and post-theme-changed listeners) never runs. Theme flips then fail to update `ActualTheme`/`ActualThemeChanged` on compiled pages — directly breaking SC2's theme-flip requirement.
**Why it happens:** `ClassVTable::find_on_created` walks the base chain and returns the first `Some` without calling base hooks `[VERIFIED: crates/uno-props/src/class_vtable.rs:363-372]`. `DependencyObject::with_type` calls that one hook at allocation `[VERIFIED: crates/uno-props/src/dependency_object.rs:125-128]`. `framework_element_created` is private `[VERIFIED: crates/uno-element/src/framework_element.rs:178-192]`.
**How to avoid:** In 09-01/09-02, either (a) make the generated initializer run after activation (e.g. a public `Page` initializer hook or a catalog page-registry wrapper that calls `InitializeComponent` after `activate_type`), or (b) add a chaining/helper mechanism so a subclass's `on_created` can invoke the base hook (and expose `framework_element_created` or a public wrapper). Do not silently set `on_created` on a generated page vtable.
**Warning signs:** compiled pages render in Light but do not update on theme flip; `ActualTheme` stays `Default`; theme-flip golden test fails only for compiled build.

### Pitfall 2: `on_created` runs before class data is installed
**What goes wrong:** `DependencyObject::with_type` runs `on_created` before `create_control_with` sets `ControlData` and before `create_page_with` sets `PageData` and `ensure_name_scope` `[VERIFIED: crates/uno-props/src/dependency_object.rs:110-129]` `[VERIFIED: crates/uno-element/src/control.rs:151-158]` `[VERIFIED: crates/uno-element/src/page.rs:91-110]`. Heavy page initialization (setting `Content`, using class data, registering names in a namescope) inside `on_created` can observe missing class data or a missing namescope.
**How to avoid:** Same as Pitfall 1 — initialize after activation, or explicitly ensure the namescope and do not depend on `ControlData`/`PageData` during `on_created`.

### Pitfall 3: Shared IR helpers are `pub(crate)` in `uno-xaml`
**What goes wrong:** `crates/uno-xamlc` is a separate crate; it cannot call `DocumentInfo`, `validate`, `convert_text`, `type_name_text`, `deferred::check_not_root`, or `write_document_with` `[VERIFIED: crates/uno-xaml/src/object_writer.rs:207-215,309,838,1379]` `[VERIFIED: crates/uno-xaml/src/deferred.rs:40-42]`. Reimplementing them in the compiler duplicates loader rules and breaks parity.
**How to avoid:** 09-01 makes a deliberate public front-end surface in `uno-xaml` (schema context, validation, conversion, fold) and has both the loader and the compiler call it; keep `Env`/`DocumentInfo` internals private where possible via narrow public functions.

### Pitfall 4: `drop_unresolved_entries` is theme-only — app pages must fail the build
**What goes wrong:** The loader's permissive mode drops unknown dictionary entries for the embedded corpus (`ParseOptions::drop_unresolved_entries` `[VERIFIED: crates/uno-xaml/src/context.rs:21-26]`, used by `uno_theme_fluent::install` `[VERIFIED: crates/uno-theme-fluent/src/lib.rs:84-88]`). If the compiler uses the same option for app pages, an unknown type/member silently disappears from compiled output, violating D-13.
**How to avoid:** The compiler always parses app pages with `drop_unresolved_entries: false`; any `XamlDocument::unknowns` entry or unresolved `ObjectNode.ty`/`prop` is a positioned build error (unless the page has the explicit opt-out directive). Theme corpus parsing for unit extraction may use the permissive policy but must report dropped entries against `tracking/xaml-unknowns-baseline.txt` (the `corpus-unknowns` gate already has a `phase-9` attribution class `[VERIFIED: tools/xtask/src/corpus_unknowns.rs:24-25]`).

### Pitfall 5: Conditional XAML profile must be a compiler parameter
**What goes wrong:** `ParseOptions::profile` defaults to `PlatformProfile::current()`, which is hard-coded to `SkiaDesktop` `[VERIFIED: crates/uno-xaml/src/context.rs:19-20,38]` `[VERIFIED: crates/uno-xaml/src/namespace.rs:92-96]`. Phase 10's WASM build must compile for `WebAssembly` (prefixes `wasm`/`not_desktop` vs `desktop`/`not_wasm` `[VERIFIED: crates/uno-xaml/src/namespace.rs:98-145]`). Compiling once for desktop and reusing the output in WASM would silently drop/include the wrong nodes.
**How to avoid:** `uno-xamlc` takes a profile parameter (`--profile skia-desktop|wasm`); generated output names or gates the profile, and the coverage report records which conditional branches were taken. The IR comparison test runs each profile.

### Pitfall 6: `x:Load` with a markup extension needs the compiler
**What goes wrong:** `deferred.rs` explicitly returns an error for `x:Load="{x:Bind ...}"` with the message `x:Load with a markup extension needs the XAML compiler` `[VERIFIED: crates/uno-xaml/src/deferred.rs:26]` (see `is_deferred` around `deferred.rs:60-75`). A compiled page using `x:Load` with a binding must either compile it or fail with a positioned error.
**How to avoid:** Implement `x:Load="{x:Bind ...}"` in the compiler (deferred subtree + binding-driven materialization) or reject with file/line/column and record in the supported-construct matrix.

### Pitfall 7: `x:Class`, `x:FieldModifier`, `x:Name` and `x:Phase` are directives the loader ignores
**What goes wrong:** The parser retains `DirectiveKind::{Name, Key, Uid, Load, DeferLoadStrategy, Type, Null, Class, Shared, Phase, FieldModifier}` `[VERIFIED: crates/uno-xaml/src/node.rs:25-59]`, but the loader only acts on `Name`, `Key`, `Uid`, `Load`, `DeferLoadStrategy`, `Shared`. The compiler must own `Class` (page/struct name), `FieldModifier` (field visibility), `Phase` (binding phase), and `x:Name` field generation.
**How to avoid:** Handle every directive in the emitter's dispatch; unknown/unsupported directives are positioned errors.

### Pitfall 8: Template/dictionary validation must happen at build time
**What goes wrong:** The loader validates template content and dictionary entries at load (`validate` `[VERIFIED: crates/uno-xaml/src/object_writer.rs:1379-1402]`); a compiled template that is emitted without validation could still fail at runtime. Compiled output should not contain an object graph that the loader would reject.
**How to avoid:** The compiler runs `validate` over every template content and dictionary entry at build time and fails the build with the node's position.

### Pitfall 9: Generated pages must be registered before `Frame` navigates
**What goes wrong:** `Frame::navigate`/`get_content` activates by `TypeIndex` via `activate_type` and requires `is_assignable_from(TYPE_PAGE, key)` `[VERIFIED: crates/uno-element/src/navigation/frame.rs:728-746]`. An unregistered type or a dynamic type without a vtable fails with `NavigationError::Activation`/`NotAPage`.
**How to avoid:** The catalog page registry (Phase 8 `apps/catalog/src/pages.rs` contract) registers each generated page type at startup with `register_type` + `register_foreign_vtable`, before the shell navigates. The generated page module exposes a `register()` function per page (or a table the registry iterates), and the compiled `pages.rs` swaps in that table under the `compiled` feature.

### Pitfall 10: `Frame` caches pages — `InitializeComponent` must run once per instance, not once per navigation
**What goes wrong:** `get_content` caches page instances when `NavigationCacheMode` is Enabled/Required and reuses them; `OnNavigatedTo` runs on every navigation `[VERIFIED: crates/uno-element/src/navigation/frame.rs:728-746]`. If initialization is tied to `OnNavigatedTo` without a guard, a cached page re-initializes (duplicate content, duplicate event handlers).
**How to avoid:** Guard initialization with an initialized flag on the page object/class data or run it once at construction; event wiring must also be idempotent.

### Pitfall 11: Theme unit dependency extraction must respect `ThemeDictionaries` and cross-file aliases
**What goes wrong:** Control files alias keys defined in `Common_themeresources.xaml` (e.g. `Button_themeresources.xaml` `StaticResource` aliases to `AccentFillColorDefaultBrush`, `ControlFillColorDefaultBrush`, …) and reference shared `Thickness`/`Style` keys (`ButtonPadding`, `DefaultButtonStyle`, `ContentControlThemeFontFamily`). The merged dictionary folds `Dark` into `Default` `[VERIFIED: crates/uno-theme-fluent/build.rs:16-23]`. A naive per-file split drops referenced keys or loses a theme variant.
**How to avoid:** Build the unit graph over all corpus files: parse each with `uno-xaml` (permissive for unresolved names, recording unknowns), index every key in every theme dictionary (`Default`/`Light`/`HighContrast`), resolve each unit's outgoing key references, and compute transitive closure. Shared token files are always-included bases (D-07). Keep `Dark` folded into `Default`. A key resolved to no unit is either always-included base or a build error; a referenced control type with no unit is a build error (D-08).

### Pitfall 12: `x:Bind` default is OneTime; TwoWay needs both directions and `BindBack`
**What goes wrong:** Treating `x:Bind` as OneWay by default changes behavior and fails SC3. `DefaultBindMode.OneTime = 0` `[CITED: .../DefaultBindMode.cs:9-13]`; `BindAssignment` reads mode from the binding, else the object's default, else OneTime, sets `TracksSource` for non-OneTime and `TracksTarget` for TwoWay `[CITED: .../BindAssignment.cs:45-62]`. TwoWay also supports `BindBack` (a separate path) `[CITED: .../BindAssignment.cs:36-43]`.
**How to avoid:** Default to OneTime; OneWay subscribes to source changes; TwoWay subscribes to source and writes back on target change (and honours `BindBack`, `UpdateSourceTrigger` where in scope); a bad path (or a missing `BindBack` path) is a positioned build error.

### Pitfall 13: `x:Phase` ordering and DataTemplate-only scope
**What goes wrong:** Applying `x:Phase` outside DataTemplates (pages) or evaluating phases out of order changes realized output; ControlTemplates are out of scope for `x:Bind` (D-06).
**How to avoid:** Follow `PhaseAssignment` (integer, default 0, ascending order) `[CITED: .../PhaseAssignment.cs:19-39]`; gate phased evaluation per item in DataTemplates; reject `x:Bind` inside ControlTemplates with a positioned error (or a documented supported-construct exception) for this phase.

### Pitfall 14: Image-diff sidecar and candidate naming
**What goes wrong:** `image-diff --all` diffs every `tests/golden/*.png` against the candidate named in its provenance sidecar; `PROVENANCE_KEYS` are required `[VERIFIED: tools/xtask/src/image_diff.rs:28-41]`. Compiled candidates written over loader candidates would make the comparison meaningless (compiled vs compiled) or clobber Phase 8 goldens.
**How to avoid:** Compiled candidates use a distinct directory/prefix (e.g. `target/golden-candidates-compiled/`); pair-mode `cargo xtask image-diff <compiled-candidate> <loader-candidate>` with the frozen policy. Loader goldens against Uno references stay as Phase 8 produced them (D-12).

### Pitfall 15: `corpus-unknowns` baseline has a `phase-9` class
**What goes wrong:** `tracking/xaml-unknowns-baseline.txt` attributes unknown corpus names to `phase-9` (the `CLASSES` list includes `"phase-9"` `[VERIFIED: tools/xtask/src/corpus_unknowns.rs:24-25]`). When a type lands in the API model, its baseline entries go stale and `cargo xtask corpus-unknowns --check` fails.
**How to avoid:** Treat the gate as part of the phase exit: run `corpus-unknowns --check`, remove stale `phase-9` entries, and ensure no new unknowns appear.

## Code Examples

### The shared IR node shapes (verified)
```rust
// crates/uno-xaml/src/object_writer.rs:64-92 (verbatim)
pub struct ObjectNode {
    pub ty: Option<TypeIndex>,
    /// Qualified name as written (`Border`, `x:Double`).
    pub name: String,
    pub pos: SourcePos,
    pub directives: Vec<(DirectiveKind, String, SourcePos)>,
    pub members: Vec<MemberNode>,
}
pub struct MemberNode {
    pub prop: Option<PropertyIndex>,
    pub name: String,
    pub pos: SourcePos,
    pub implicit: bool,
    pub collection: bool,
    pub values: Vec<ValueNode>,
}
pub enum ValueNode {
    Attribute(String, SourcePos),
    Text(String, SourcePos),
    Object(ObjectNode),
}
```

### The template recipe seam the compiler must emit through (verified)
```rust
// crates/uno-element/src/framework_template.rs:40-64 (verbatim)
#[derive(Clone)]
pub struct TemplateFactory {
    pub instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    pub ctx: Option<Rc<dyn Any>>,
}
impl TemplateFactory {
    pub fn new(instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>) -> Self { ... }
    pub fn with_context(
        instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
        ctx: Rc<dyn Any>,
    ) -> Self { ... }
}
```
`TemplateContext` exposes `register_name` `[VERIFIED: crates/uno-element/src/framework_template.rs:137-156]`, `template_bind` `[VERIFIED: ...:160-172]`, `set_visual_state_groups` `[VERIFIED: ...:177-187]`, `set_theme_resource` `[VERIFIED: ...:193-207]`, `lookup_resource` `[VERIFIED: ...:212-224]`.

### Live ThemeResource emission (verified)
```rust
// crates/uno-styling/src/theme_resource.rs:196-200 (verbatim signature)
pub fn set_theme_resource_with_scope(
    object: &DependencyObject,
    property: PropertyIndex,
    key: impl Into<ResourceKey>,
    base_source: BaseSource,
    scope: Option<&ResourceScope>,
) -> bool
```
Inside a template recipe, use `TemplateContext::set_theme_resource(target, property, key, base_source)` instead so the template's captured `ResourceScope` is used.

### Dynamic page subclass registration pattern (verified)
```rust
// crates/uno-element/tests/frame_navigation.rs:243-271 (shape)
let index = register_type(name, TypeIndex(TYPE_PAGE)).expect("register dynamic page type");
let vtable = Box::leak(Box::new(ClassVTable {
    type_index: index,
    base: Some(Page::class_vtable()),
    overrides: Some(overrides),
    on_created, // see Pitfall 1: do not set without chaining the base hook
    validate_set: Page::class_vtable().validate_set,
    on_property_changed: Page::class_vtable().on_property_changed,
    for_each_child: Page::class_vtable().for_each_child,
    drain_class_data: Page::class_vtable().drain_class_data,
    ..ClassVTable::EMPTY
}));
register_foreign_vtable(vtable);
```

### Bindable source trait the generated accessors mirror (verified)
```rust
// crates/uno-binding/src/bindable_object.rs:73-112 (verbatim signatures)
pub trait BindableObject {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError>;
    fn set(&self, name: &str, value: Value) -> Result<(), SourceError>;
    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64;
    fn unsubscribe(&self, name: &str, token: u64);
    fn get_index(&self, _key: &IndexKey) -> Result<Option<Value>, SourceError> { Ok(None) }
    fn set_index(&self, _key: &IndexKey, _value: Value) -> Result<(), SourceError> { Err(SourceError::Unsupported) }
    fn subscribe_collection(&self, _callback: VectorChangedFn, _ctx: *mut c_void) -> u64 { 0 }
    fn unsubscribe_collection(&self, _token: u64) {}
}
```

### Checked-in corpus table shape (verified)
```rust
// crates/uno-theme-fluent/src/lib.rs:41-54 (verbatim)
/// Every embedded file as `(package path, text)`, sorted by path: the 114 vendored Uno files
/// under `Uno.UI.FluentTheme/`, Material's files under `Uno.Material/`, and the generated
/// `Microsoft.UI.Xaml/Themes/themeresources.xaml`.
pub fn corpus_table() -> &'static [(&'static str, &'static str)] { CORPUS }
pub fn lookup(path: &str) -> Option<&'static str> { ... }
```

### Drift-gate shape to mirror (verified)
```rust
// tools/api-gen/src/main.rs:13-46 (shape): generate writes; check returns Vec<String> drift
let result = match cmd.as_str() {
    "generate" => generate(&paths).map(|()| Vec::new()),
    "check" => check(&paths),
    ...
};
match result {
    Ok(drift) if drift.is_empty() => ExitCode::SUCCESS,
    Ok(drift) => { for d in drift { println!("{d}"); } ExitCode::from(1) }
    Err(e) => { eprintln!("{e}"); ExitCode::from(2) }
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| XAML loaded only at runtime (Phase 6 loader) | Build-time compiler as a second backend over the same IR; runtime loader stays for dynamic XAML (XAML-04) | Phase 9 | Compiled pages get `x:Name` fields, event wiring, `x:Bind`; loader remains the reference oracle. |
| Whole-theme corpus embedded as one merged dictionary (~2.55 MB) | Per-control units with by-use reachability; whole-theme via flag/feature | Phase 9 | Smaller binaries; size report records the delta without a published claim. |
| Uno C# XAML generator generates C# | Rust emitter generates Rust through the Rust object model and `TemplateFactory` | Phase 9 | Same markup, second language backend. |
| WinUI C++ markup compiler (`XamlCompiler`) as reference | Uno's `XamlFileGenerator` as behavioural guide; WinUI `BindAssignment`/`PhaseAssignment`/`DefaultBindMode` for x:Bind rules | Phase 9 | Upstream path correction: WinUI compiler is under `src/src/XamlCompiler/`, not `src/dxaml/xcp/components/markup`. |

**Deprecated/outdated:**
- The CONTEXT canonical-refs path `src/dxaml/xcp/components/markup` for the WinUI XAML compiler is wrong at pin `14364e6c`; the compiler sources are at `src/src/XamlCompiler/`. Plan citations must use the real path.
- `uno-theme-fluent/build.rs` comment says XAML "never compiled to Rust (XAML-05 is Phase 9)" — that is the boundary Phase 9 moves; update the comment when the by-use table lands.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | The generated page struct wraps `Strong<DependencyObject>` plus `x:Name` fields; the object model has no per-type Rust struct embedded in the object. | Pattern 2 | If a different page-struct shape is chosen (e.g. generated code holds only field accessors and a free `initialize_component(&Strong<DependencyObject>)`), D-02's "Page struct + InitializeComponent" shape changes; re-verify against the user's intent. |
| A2 | Post-activation initialization is acceptable for compiled pages (versus construction-time). | Pattern 2, Pitfall 1 | If a compiled page must be fully initialized inside `activate_type` (e.g. a consumer calls `activate_type` directly), the `on_created` chaining fix becomes mandatory. |
| A3 | `x:Phase` mapping can reuse the items machinery's phased realization; exact API may need a small additive hook. | Pattern 4, Open Questions | If the items machinery has no phased hook, a small additive API in `uno-element` is needed; otherwise `x:Phase` degrades to per-item evaluation at realize time. |
| A4 | Theme unit reachability from "app compiled XAML element names + Rust-referenced control types" is sufficient; no whole-crate scan. | Pattern 5 | If an app references a control only through a string or dynamic activation, reachability misses its unit; the compiler should accept the explicit type list and report missing units. |
| A5 | Compiled-vs-loader goldens can run as pair-mode `image-diff` with loader candidates as reference; no new `--all` behavior is required. | Pattern 6, Pitfall 14 | If CI requires a single `image-diff --all` invocation for both, the golden runner/xtask needs a small compiled-parity mode. |
| A6 | `apps/catalog` (Phase 8) will exist with the contract in 08-19..08-21 (pages under `apps/catalog/pages/*.xaml`, `src/pages.rs` registry, `tests/goldens_catalog.rs`, `compiled` feature addition). | Summary, Pattern 6 | Phase 8 is still executing; if its catalog shape changes, 09-06/09-07 adapt. |

**If this table is not empty:** A1, A2, A3 and A5 need confirmation during planning/execution before their decisions are treated as locked; A4 and A6 are design/phase-order dependencies.

## Open Questions (RESOLVED)

1. **How should a compiled page be constructed and initialized under `Frame::navigate`?**
   - What we know: `Frame` calls `activate_type(key)`; `create_foreign` for `TYPE_PAGE` calls `create_page_with(type_index, vtable)`; `on_created` runs in `DependencyObject::with_type` and does not chain; `framework_element_created` is private.
   - What's unclear: whether the phase adds a public page initializer hook to `uno-element`, changes `find_on_created` to chain (a broader behavior change), or wraps activation in the catalog page registry.
   - Recommendation: 09-01/09-02 decide and record it; prefer a narrow public `Page`/`uno-element` initializer or catalog wrapper over changing `find_on_created` semantics globally.
   - **RESOLVED (09-02 Task 1):** additive `PageOverrides::initialize_component` hook called once by `create_page_with` after `PageData` and the namescope exist; `on_created` untouched, `find_on_created` unchanged.

2. **What is the exact `x:Phase` runtime mapping in the items machinery?**
   - What we know: WinUI parses `x:Phase` as an integer (default 0, ascending) `[CITED: PhaseAssignment.cs:19-39]`; the items machinery (Phase 7) realizes containers.
   - What's unclear: whether Phase 7's items machinery exposes a phased-realization hook or whether the compiler's generated item template evaluates phases itself on realize.
   - Recommendation: inspect `crates/uno-element/src/items_*`/`repeater` in 09-05; if no hook exists, add a minimal additive hook or evaluate phases at realize time and document.
   - **RESOLVED (09-13):** the generated template component implements the existing `repeater::DataTemplateComponent` (ItemsRepeater `Phaser`) and also observes the template root's DataContext for non-phasing hosts (ContentPresenter, ListViewBase), mirroring WinUI's generated `DataContextChangedHandler`/`ProcessBindings`; no new `uno-element` hook. ListViewBase container phasing is not ported (deviation in 09-13).

3. **What is the exact opt-out directive syntax and coverage-report format (D-13)?**
   - What we know: CONTEXT suggests an `x:Compile="false"`-style attribute; the parser currently retains only known `DirectiveKind` values and would report `x:Compile` as an unknown attribute unless added.
   - What's unclear: whether to add a new `DirectiveKind` (e.g. `Compile`) or an attribute in the presentation namespace; report location/format.
   - Recommendation: add a `DirectiveKind::Compile` (or a recognized attribute) in 09-01/09-04, record opted-out pages in a checked-in coverage report (e.g. `tracking/deviations/09-*.md` + a machine-readable list beside the generated output), and fail if an opted-out page has an uncompilable construct without the directive.
   - **RESOLVED (09-11 Task 1):** `xamlc:Compile="False"` in namespace `urn:uno-rust:xamlc` (declared `mc:Ignorable`) maps to `DirectiveKind::Compile`; every output directory carries a drift-checked `xamlc-coverage.json` (mode, profile, conditional branches per page).

4. **What is the exact generated-file layout under `apps/catalog` and `crates/uno-xamlc`?**
   - What we know: D-01/D-03 leave layout to discretion; `api-gen` writes `crates/uno-meta/src/generated.rs` and `bindings/c/uno.h`.
   - What's unclear: whether generated pages live in `apps/catalog/src/generated/` as modules per page or one file; how the `compiled` feature swaps the page table.
   - Recommendation: one module per page or one `generated/pages.rs` + per-page files, with a `generated/mod.rs` exposing `register_all()` and `page_type(name)`; the `compiled` feature in `apps/catalog/Cargo.toml` gates `mod generated;` and the registry swap.
   - **RESOLVED (09-02 context, 09-15 Task 1):** each job's output directory holds `mod.rs` (`register_all()`), `helpers.rs` and one module per page; fixtures under `crates/uno-xamlc/tests/generated/<area>/`, the catalog under `apps/catalog/src/generated/` behind the `compiled` feature.

5. **Which Uno/WinUI tests are ported for the compiler and `x:Bind`?**
   - What we know: Uno `XamlGenerationTests/` (134 files), `Given_XBindParser.cs`, `Given_xBindPathParser.cs`, `XamlCodeGeneratorTests/`; WinUI `BindAssignment`/`PhaseAssignment`/`BindStatus` rules.
   - What's unclear: which tests are unit-level (can port directly to Rust compiler tests) versus generated-code snapshot tests requiring a C# build.
   - Recommendation: port the parser/path tests and construct-level generator tests as Rust `uno-xamlc` tests; record the rest in `tracking/upstream-tests` with dispositions and reasons.
   - **RESOLVED (09-05 Task 2, 09-11 Task 3, plus the row-porting plans 09-01, 09-04, 09-08, 09-09, 09-10, 09-13, 09-14):** `Given_XBindParser.cs`, `Given_xBindPathParser.cs` and `Given_Parser.Errors.cs` are tracked and ported where they apply to a Rust emitter (`n/a:<reason>` for C#-only cases); all 112 `awaiting:phase9` rows are assigned to a plan.

6. **Does the size report need per-unit rodata attribution, and how is it measured?**
   - What we know: D-10 says per-unit rodata bytes and totals in a checked-in JSON record; the Phase 1 baseline conventions are in `baseline/results.json` / `stress-07.json`; `cargo xtask size` measures the `hello` binary against `size-budget.toml`.
   - What's unclear: whether per-unit bytes come from linker map/symbol sizes, `cargo-bloat`, or a generated table's `.rodata` size measured by `size`/`objdump` per build.
   - Recommendation: build the same app twice (whole-theme vs by-use) and measure the binary + the embedded theme table's symbol/rodata size; record per-unit sizes from the compiler's unit table plus binary totals; test asserts by-use < whole-theme. No published claim (D-10).
   - **RESOLVED (09-15 Task 3, with 09-03 Task 2):** per-unit `rodata_bytes`/`text_bytes` are measured from a linker map (MSVC `/MAP`, GNU `-Map`) by the unit's symbol path, with each unit's literal data in one named per-unit static; unattributed read-only bytes are reported per build; binary totals from the two `dist` builds; corpus-XAML absence is checked in both binaries.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable toolchain | Build/test | ✓ | pinned in `rust-toolchain.toml` | — |
| Cargo workspace | Build/test | ✓ | `Cargo.toml` with `crates/*` members | — |
| `X:/src/uno` (Uno pin) | Reference/porting | ✓ | `2644c82a6f` | Read-only reference; CI never reads clones |
| `X:/src/microsoft-ui-xaml` (WinUI pin) | Reference/porting | ✓ | `14364e6c` | Read-only reference |
| libSkiaSharp | Headless golden render | ✓ via `tools/fetch-skia.ps1` | per repo | CI fetches before image-diff |
| `apps/catalog` | 09-06/09-07 parity | ✗ at research time (Phase 8 executing, plan 1/21) | — | Build 09-01..09-05 against fixtures; gate 09-06/09-07 on Phase 8 completion |

**Missing dependencies with no fallback:**
- `apps/catalog` for 09-06/09-07 (catalog pages, page registry, golden runner, `compiled` feature) — Phase 8's output; plan 09-07 cannot complete before it exists. 09-06's size report can use a synthetic app/fixture until the catalog lands, then re-point at the catalog.

**Missing dependencies with fallback:**
- `apps/catalog` for development of 09-01..09-05 — use small XAML fixtures under `crates/uno-xamlc/tests/fixtures/` and the existing `uno-xaml` test patterns.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in test harness (`cargo test`); workspace lints deny `todo!`/`unimplemented!`/unwaived `#[ignore]` |
| Config file | none — standard Cargo test targets per crate |
| Quick run command | `cargo test -p uno-xamlc && cargo test -p uno-xaml && cargo test -p uno-theme-fluent --test template_contract` |
| Full suite command | `cargo test --workspace --no-fail-fast` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| XAML-06 | Same files fed to loader and compiler produce equal IR (node stream + folded tree) | unit/integration | `cargo test -p uno-xamlc --test ir_equivalence` | ❌ Wave 0 |
| XAML-06 | Both front-end paths resolve conditional XAML identically for a given `PlatformProfile` | unit | `cargo test -p uno-xamlc --test ir_equivalence` | ❌ Wave 0 |
| XAML-05 | Compiling catalog XAML emits `x:Name` fields, `InitializeComponent`, event wiring; generated files match checked-in output | integration + drift gate | `cargo xtask xaml-check`; `cargo test -p uno-xamlc --test emit_pages` | ❌ Wave 0 |
| XAML-05 | Template/Style/VSM/ThemeResource/part names behave identically on both backends; template-contract suite passes on compiled templates | integration | `cargo test -p uno-theme-fluent --test template_contract` (both backends); `cargo test -p uno-xamlc --test templates` | ❌ Wave 0 |
| XAML-05 | Uncompilable construct fails the build with file/line/column; opt-out directive recorded | unit | `cargo test -p uno-xamlc --test diagnostics` | ❌ Wave 0 |
| XAML-05 | Theme units: per-control split, transitive reachability, missing type = build error; by-use table smaller than whole-theme table | unit + size report | `cargo test -p uno-xamlc --test theme_units`; `cargo xtask size-report`; `cargo test -p uno-xamlc --test size_report` | ❌ Wave 0 |
| BIND-03 | `x:Bind` OneTime default, OneWay, TwoWay, function binding, event binding, `x:Phase`; bad path fails build with file/line/column | unit/integration | `cargo test -p uno-xamlc --test xbind` | ❌ Wave 0 |
| XAML-05 (SC1) | Compiled catalog golden images match loader catalog within frozen policy on every page and state | golden | `cargo test -p catalog --test goldens_compiled` (or feature-gated `goldens_catalog`) then `cargo xtask image-diff <compiled> <loader>` | ❌ Wave 0 (depends on Phase 8 catalog) |
| XAML-05 (SC2) | Theme flip updates compiled templates | integration/golden | `cargo test -p catalog --features compiled --test goldens_compiled` (Light/Dark/HighContrast) | ❌ Wave 0 |
| XAML-05 (SC4) | Size report shows by-use < whole-theme; record checked in | test + xtask | `cargo xtask size-report --check`; `cargo test -p uno-xamlc --test size_report` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** `cargo test -p uno-xamlc` plus `cargo test -p uno-xaml` and `cargo xtask xaml-check` once generated files exist.
- **Per wave merge:** `cargo test --workspace --no-fail-fast`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask template-contract --check`, `cargo xtask corpus-unknowns --check`.
- **Phase gate:** full suite green, `cargo xtask xaml-check`, compiled-vs-loader golden parity, `cargo xtask size-report --check`, `cargo xtask image-diff --all` (loader goldens unchanged), `cargo xtask port-status --check --closed-phase phase9` (with `--test-log`), CI updated with the new gates.

### Wave 0 Gaps
- [ ] `crates/uno-xamlc/` crate skeleton (`Cargo.toml`, `src/lib.rs`, `src/main.rs`) — joins `crates/*` automatically.
- [ ] `crates/uno-xamlc/tests/ir_equivalence.rs` — covers XAML-06 (SC4).
- [ ] `crates/uno-xamlc/tests/diagnostics.rs` — covers positioned build errors (SC3, D-13).
- [ ] `crates/uno-xamlc/tests/emit_pages.rs` + `tests/snapshots/` — covers emitter shape (XAML-05).
- [ ] `crates/uno-xamlc/tests/templates.rs` — template/style/VSM/ThemeResource emission and template-contract on compiled output.
- [ ] `crates/uno-xamlc/tests/xbind.rs` — covers BIND-03.
- [ ] `crates/uno-xamlc/tests/theme_units.rs` — unit graph/reachability/by-use table.
- [ ] `crates/uno-xamlc/tests/size_report.rs` — asserts by-use < whole-theme and validates the checked-in JSON record.
- [ ] `crates/uno-xamlc/tests/fixtures/*.xaml` — small fixtures for 09-01..09-05 until `apps/catalog` lands.
- [ ] `crates/uno-theme-fluent` by-use unit table tests (unit split, ThemeDictionaries preserved).
- [ ] `apps/catalog/tests/goldens_compiled.rs` (or feature-gated `goldens_catalog.rs`) — compiled-vs-loader golden parity (after Phase 8).
- [ ] `tools/xtask/src/xaml_gen.rs`, `xaml_check.rs`, `size_report.rs` — thin wrappers and CI gates.
- [ ] CI: add `cargo xtask xaml-check`, `cargo xtask size-report --check`, and the compiled catalog golden run; keep `image-diff --all`, `template-contract --check`, `corpus-unknowns --check`, `stub-gate`, `core-purity`, `api-gen check`.

## Security Domain

> `security_enforcement` is enabled (`.planning/config.json` `workflow.security_enforcement: true`; `security_asvs_level: 1`). Phase 9 compiles repo-controlled XAML into Rust; there is no network or untrusted runtime input, but the compiler is a build-time tool and the generated code runs in the core.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | no | — |
| V5 Input Validation | yes | The compiler validates every IR node at build time: unknown types/members are positioned build errors (D-13), template/dictionary content is validated with `validate`, `x:Bind` paths are validated against code-behind fields, and theme reachability fails on a missing type (D-08). Generated Rust must compile under the workspace lints (`forbid(unsafe_code)` in core crates, `todo!`/`unimplemented!` denied). |
| V6 Cryptography | no | — |
| V7 Error Handling / Logging | yes | Diagnostics carry file, line, column (`file:line:column: message`, matching `XamlParseException`); no silent fallback (D-13); opt-outs recorded in a coverage report. |
| V8 Data Protection | no | — |
| V14 Configuration | yes | The compiler is a build tool; its inputs are explicit parameters (page dirs, profile, Rust-referenced control types), not environment variables or network. |

### Known Threat Patterns for the XAML-compiler/theme-trimming stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Malicious/malformed XAML in a build input causing panics or unbounded recursion | Denial of Service | `uno-xaml` parser limits (`max_document_bytes`, `max_depth`, `MAX_MARKUP_NESTING` `[VERIFIED: crates/uno-xaml/src/markup_extensions.rs:38-39]`) apply to the compiler's parse; compiler must not `unwrap` on IR; no `todo!`/`unimplemented!` (stub gate). |
| Generated code injects untrusted text into Rust source (identifier/string injection) | Tampering | Escape/validate identifiers and string literals; `x:Name`/`x:Class`/field names must be valid Rust identifiers or the build fails with a positioned error; no raw text splicing of XAML. |
| Generated code escapes the core's purity/unsafe rules | Tampering | Generated crates live in app crates (not core); generated code must pass `cargo clippy --workspace --all-targets -- -D warnings`, `core-purity` and `skia-gate`. |
| Theme trimming drops a unit needed by a page, producing a runtime resource miss | Tampering / DoS | Reachability must include all XAML element types and explicit Rust control types; a missing unit is a build error (D-08); compiled-vs-loader goldens catch a dropped theme entry. |
| Drift gate bypassed or generated output hand-edited | Repudiation | `cargo xtask xaml-check` fails CI when checked-in files differ from compiler output (D-01); `api-gen check` precedent `[VERIFIED: .github/workflows/ci.yml:76-78]`. |
| Compiler reads upstream clones or network during CI | Information disclosure / supply chain | CI runs `xaml-check`/tests against checked-in inputs only; upstream sources are local-only references (as `template-contract` does `[VERIFIED: tools/xtask/src/template_contract.rs:6-7]`). |

## Sources

### Primary (HIGH confidence — read this session)
- `crates/uno-xaml/src/node.rs`, `parser.rs`, `loader.rs`, `object_writer.rs`, `markup_extensions.rs`, `context.rs`, `error.rs`, `deferred.rs`, `namespace.rs`, `type_registry.rs`, `xuid.rs` — IR shapes, shared front end, loader rules, directives, conditional profile, markup extension handling.
- `crates/uno-theme-fluent/build.rs`, `src/lib.rs` — corpus embedding, merge rules (`Dark`→`Default`), `CORPUS`/`lookup`/`install`.
- `crates/uno-element/src/framework_template.rs`, `control_template.rs`, `data_template.rs`, `visual_state_manager.rs`, `activation.rs`, `page.rs`, `control.rs`, `user_control.rs`, `framework_element.rs`, `navigation/frame.rs`, `tests/frame_navigation.rs` — template recipe seam, activation, dynamic page registration, Frame navigation/caching.
- `crates/uno-props/src/class_vtable.rs`, `dependency_object.rs` — `on_created` chaining behavior and allocation order.
- `crates/uno-styling/src/theme_resource.rs`, `resource_resolver.rs`, `resource_dictionary.rs`, `style.rs`, `framework_theming.rs`.
- `crates/uno-binding/src/bindable_object.rs`, `binding_expression.rs`, `binding_operations.rs`, `property_path_parser.rs`.
- `crates/uno-meta/src/metadata_api.rs`, `dynamic_metadata.rs`.
- `crates/uno-xaml/tests/{parse,diagnostics,templates,resources}.rs`, `crates/uno-theme-fluent/tests/template_contract.rs`, `crates/uno-host-headless/src/golden.rs`.
- `tools/xtask/src/{main,corpus_unknowns,image_diff,template_contract,xaml_strict,stub_gate}.rs`, `tools/api-gen/src/main.rs`.
- `Cargo.toml`, `.github/workflows/ci.yml`, `tracking/xaml-unknowns-baseline.txt`, `tracking/upstream-tests/README.md`, `baseline/BASELINE.md`, `baseline/results.json`.
- `.planning/phases/08-.../08-19-PLAN.md`, `08-20-PLAN.md`, `08-21-PLAN.md`, `08-CONTEXT.md`, `08-RESEARCH.md`; `.planning/phases/06-.../06-CONTEXT.md`, `06-RESEARCH.md`.
- `X:/src/microsoft-ui-xaml/src/src/XamlCompiler/BuildTasks/Microsoft/Xaml/XamlCompiler/{BindAssignment.cs,PhaseAssignment.cs,DefaultBindMode.cs,BindStatus.cs}` and `Microsoft.UI.Xaml.Markup.Compiler.Core/BindStatus.cs` — x:Bind modes/phases/flags.
- `X:/src/uno/src/SourceGenerators/Uno.UI.SourceGenerators/XamlGenerator/{XamlFileGenerator.cs,XBindEventInitializerDefinition.cs}` and `Uno.UI.SourceGenerators.Tests/{Given_XBindParser.cs,Given_xBindPathParser.cs}`, `XamlGenerationTests/` — generator reference and test queue.

### Secondary (MEDIUM confidence)
- Local grep of the corpus (`Button_themeresources.xaml`, `Common_themeresources.xaml`) for cross-file `StaticResource`/`ThemeResource` aliases and `ThemeDictionaries` keys — supports the unit-graph design.
- Directory listing of `X:/src/microsoft-ui-xaml/src/src/XamlCompiler` (WinUI compiler source location correction).

### Tertiary (LOW confidence)
- Exact shape of the generated page struct and the best post-activation initialization mechanism (Open Questions 1-2) — needs 09-01/09-02 resolution.
- Exact `x:Phase` runtime hook in the items machinery (not inspected in detail this session).

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — no new crates; all seams read this session.
- Architecture: MEDIUM — the shared IR and template seam are HIGH; the generated page initialization mechanism and x:Phase mapping are open (A1-A3).
- Pitfalls: HIGH — each pitfall cites verified code lines; the `on_created` chaining and `pub(crate)` helper issues are directly verified.
- Theme trimming: MEDIUM — corpus split and merge rules verified; exact reachability algorithm and size-measurement method are design discretion.

**Research date:** 2026-12-19
**Valid until:** 2027-01-18 (30 days for stable in-repo seams; re-check when Phase 8 lands `apps/catalog` and when `uno-element`/`uno-props` changes land).

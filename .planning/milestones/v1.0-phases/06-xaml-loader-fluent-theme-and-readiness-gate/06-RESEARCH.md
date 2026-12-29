# Phase 6: XAML Loader, Fluent Theme and Readiness Gate - Research

**Researched:** 2026-12-17
**Domain:** Runtime XAML loader, embedded Fluent theme corpus, application lifecycle, `Windows.*` subset, C ABI projection-readiness gate
**Confidence:** MEDIUM-HIGH (existing seams and upstream structure verified from local sources; loader/IR design and APP-05 member lists are reasoned and need owner confirmation where marked `[ASSUMED]`)

---

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

- **D-01:** **The Fluent theme XAML is embedded in the binary.** Tests, the headless host and the Win32 app all resolve `generic.xaml` and the `*_themeresources.xaml` files without an asset directory. Phase 9's by-use theme linking replaces this with per-control units. — **Reversibility:** reversible — delivery sits behind the `ms-appx:///` resolver seam; swapping to host asset files changes the provider, not the loader.
- **D-02:** **The shipped corpus is Uno's `src/Uno.UI.FluentTheme`** (115 XAML files, split per control across `Priority01`/`Priority02`/`PriorityDefault`/`PriorityOverlay`, with `themeresources.xaml` and `XamlControlsResources.cs`). It is the exact corpus Uno's Fluent theme uses and the one the tracker's `awaiting:phase6:fluent-theme-resources` entry refers to. WinUI's own `src/dxaml/xcp/dxaml/themes/generic.xaml` and `src/controls/dev/CommonStyles/*_themeresources.xaml` at `14364e6c` are the reference when semantics disagree. — **Reversibility:** costly — the template-contract suite and the unknowns baseline allowlist are keyed to this corpus; switching later re-baselines both.
- **D-03:** **A build script embeds the corpus as a generated static table.** It walks the vendored Themes directory, embeds each file as `&'static str` and generates a path→content table; the asset loader resolves `ms-appx:///Uno.UI.FluentTheme/Resources/...` through it. New corpus files are picked up automatically and the corpus list is data, not code. — **Reversibility:** reversible — internal build-script detail.
- **D-04:** **The unknowns report is gated by a checked-in baseline allowlist.** `xtask` parses the corpus and writes a ranked report (occurrence count, kind, name, first file:line); a checked-in baseline file lists the allowed deferred-v2 names. CI fails if a new unknown appears or a baseline entry goes stale (same pattern as the stub gate and port tracker). — **Reversibility:** reversible — baseline file and gate are regenerable.
- **D-05:** **Application launch follows WinUI's subclass shape.** The app supplies an `Application` subclass — a Rust vtable in tests, a foreign class over the C ABI for the readiness gate — whose `OnLaunched` runs when the framework starts the app; `Application.Start` creates the app object and then the Window. One launch path serves Rust tests, the Win32 host and the C readiness gate. — **Reversibility:** costly — the subclass/`OnLaunched` path is the ABI contract the C readiness gate and the milestone-two projection build on; changing it changes the host callback surface.
- **D-06:** **The core owns `Window`; each host adapts it.** `Application` creates and owns the `Window` (title, content, `Activate`, `Closed`, size events) and the Win32 host binds it to the winit `HWND` while the headless host binds it to a `ContentRoot` on the fake clock. `XamlRoot` has a single owner in the core. — **Reversibility:** costly — `XamlRoot` lifecycle and `Window` events thread through both host crates and any later multi-window support.
- **D-07:** **The core owns `Windows.*` data and logic; the host supplies only OS side effects.** Core: `DataPackage`, the Clipboard buffer, `ResourceLoader` over `.resw`, `ApplicationData` path rules, `UISettings` reads from the Phase 4 system-settings provider. Host, through append-only `HostServices` slots: OS clipboard get/set, `Launcher.LaunchUri`, the `ApplicationData` root directory, `DisplayInformation` raw size/scale. Headless uses in-memory/fake defaults so every member is callable in tests. — **Reversibility:** costly — the `HostServices` vtable is an append-only published ABI, and the split decides which members headless tests can exercise.
- **D-08:** **Unsupported members return a distinct `UNO_ERR_NOT_SUPPORTED` status.** A matching Rust error variant, the API model/overrides marking which members are unsupported, `uno_last_error` naming `type.member`, and a test asserting every listed member returns that code rather than a panic or generic failure. — **Reversibility:** costly — the status code enters the generated C header and the milestone-two projection's error mapping.
- **D-09 [informational]:** WinUI C++ at `winui3/release/1.6-stable` `14364e6c` wins on disagreement; Uno `2644c82a6f` guides; differences go to `tracking/deviations` with citations (Phase 2 D-13, Phase 3 D-02).
- **D-10 [informational]:** Templates use the `TemplateFactory` recipe seam (Phase 4 D-05); the Phase 6 loader and Phase 9 compiler produce the same recipe shape.
- **D-11 [informational]:** Strict diagnostics are the Phase 4 D-06 host-set sink flag; Phase 6 reuses the same sink for XAML loader diagnostics (XAML-07) — permissive default, strict in CI.
- **D-12 [informational]:** `Application` already exists in the API model and `uno-styling` (minimal, Phase 4 D-01a); Phase 6 extends that type rather than adding a second one.
- **D-13 [informational]:** `{Binding}` sources are `BindableObject` (Phase 4 D-03); the foreign/C-ABI binding adapter is this phase's work (ABI-02, ABI-04).
- **D-14 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22). Checked 2026-12-17: `Clipboard`, `DataPackage`, `UISettings`, `DisplayInformation`, `Launcher`, `ApplicationData`, `StorageFile` and `ResourceLoader` are **not** in `api/model/uno-api.json`; `Application`, `Window`, `XamlReader`, `MarkupExtensionBase`, `LaunchActivatedEventArgs`, `UnhandledExceptionEventArgs`, `DispatcherQueue`, `Windows.Foundation.Uri/Point/Rect/Size` and `Windows.UI.Color` are.
- **D-15 [informational]:** Dependencies are approved by the owner as a set per phase (Phase 1 D-13/D-15). No dependency was decided in this discussion: `roxmltree` (STACK's recommendation, 0.21.3) is not yet in the workspace `Cargo.toml`; research/planning must present the XML parser choice for owner approval before adding any crate.

### Claude's Discretion
- XML parser choice (roxmltree vs a hand-written scanner) and the IR shape (typed vs raw, source-position/trivia retention) — not discussed; per STACK default subject to owner dependency approval.
- Exact member list per `Windows.*` class in the APP-05 subset.
- `x:Uid` / `.resw` parsing details and language handling.
- `x:Load` / `x:DeferLoadStrategy` / `ElementStub` details (TMPL-06).
- Readiness gate C ABI shape: metadata provider for host types (ABI-04), native-to-host callbacks (ABI-02), and how the C test program is built and run in CI.
- Crate layout for the XAML loader within ARCHITECTURE.md's structure.
- Which Uno test files are ported per plan, and the plan order inside the phase.

### Deferred Ideas (OUT OF SCOPE)
- By-use theme linking and per-control theme units — Phase 9.
- Build-time XAML-to-Rust compiler and `x:Bind` — Phase 9.
- WASM host asset loading for the corpus (Emscripten VFS) — Phase 10.
- Toolkit (49-file) XAML corpus — source not located in the checked-out Uno tree; belongs with Toolkit consumption / Phase 8-9 unless research finds it.
- Full high-contrast/accent platform pass and `WM_SETTINGCHANGE` — Phase 8 (A11Y-02).
</user_constraints>

## Summary

Phase 6 is the first phase where **real WinUI/Uno markup** drives the Rust object model, and the first where a non-Rust program exercises the C ABI as a full client. Three independent bodies of work meet here: (1) a runtime XAML pipeline (`uno-xaml`: tokenizer → backend-neutral typed IR → object writer → live object graph / `TemplateFactory` recipes), (2) the embedded Fluent theme corpus and the `Windows.*` application layer (`Application`/`Window`, `ms-appx:///` + `.resw` resource resolution, the minimal `Uno.UWP` subset), and (3) the projection-readiness gate (`uno-capi`: foreign class registration, metadata provider, a C program built only against the generated headers).

The existing codebase already exposes almost every seam the loader needs to build on: `ResourceDictionary`/`ResourceResolver`/`ThemeResource`/`DefaultStyles` (`uno-styling`), `TemplateFactory`/`ControlTemplate`/`DataTemplate`/`VisualStateManager`/`Control::get_template_child` (`uno-element`), `Binding`/`RelativeSource`/`ExternalObjectReference`/`BindableObject` (`uno-binding`), the `ms-appx:///` resolver + host `AssetLoader` (`uno-imaging`), `metadata_api` + `dynamic_metadata` (`uno-meta`), and the generational handle table + C harness pattern (`uno-capi`, `tools/xtask`). The gaps are concrete: no XAML crate exists yet; `ResourceDictionary::load_source` explicitly returns `SourceLoadPhase6`; `Button` is not activatable in the C harness (asserted as `not_activatable` today); `Application` has no `OnLaunched`/`Start`/`UnhandledException`; `Window` has no core implementation; none of the eight APP-05 `Windows.*` types is in the API model; and there is no foreign-class registration or metadata-provider export in `uno-capi`.

**Primary recommendation:** Add one new crate, `crates/uno-xaml`, that ports WinUI's parser in the one-upstream-file-to-one-Rust-file shape (scanner → pull parser → node/IR → object writer → markup extensions), using `roxmltree` 0.21.3 strictly as the XML tokenizer with positions and **not** as the XAML semantic model; keep the IR backend-neutral and source-positioned so Phase 9's compiler consumes the same front end (XAML-06 closes in Phase 9 but the IR is designed now). Ship the Uno FluentTheme corpus vendored under a dedicated directory with a `build.rs` static table (D-01..D-03), gate the ranked-unknowns report with a checked-in baseline in `xtask` (D-04), and extend `uno-capi` with a foreign-class registration API, metadata-provider exports, `UNO_ERR_NOT_SUPPORTED`, and a second C harness modelled on the existing `cargo xtask capi-harness`. `roxmltree` is already a transitive Android-only dependency of `fontique` in `Cargo.lock`; promoting it to a workspace dependency still requires owner approval under D-15.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| XAML tokenizing, parsing, IR, conditional-XAML prefix resolution | Core (`uno-xaml`) | — | Pure data transformation; no host or Skia involvement; must be identical for loader and Phase 9 compiler. |
| Object-graph building, markup extensions, namescopes | Core (`uno-xaml` over `uno-element`/`uno-styling`/`uno-binding`) | — | Produces the same objects/`TemplateFactory` recipes as programmatic construction (Pattern 4). |
| Embedded Fluent corpus + `ms-appx:///` package provider | Core (`uno-theme-fluent` or `uno-styling` provider) | Host (`AssetLoader` fallback for disk assets) | D-01: no asset directory; the resolver seam lets a host provider replace it later. |
| `Application` / `Window` / `XamlRoot` lifecycle | Core (`uno-styling` / `uno-element`) | Host (binds the core `Window` to HWND / `ContentRoot`) | D-06: core owns `Window`; hosts adapt. |
| `Windows.*` data and logic (DataPackage, Clipboard buffer, ResourceLoader, ApplicationData path rules, UISettings) | Core (`uno-winrt` or `uno-appmodel`) | — | D-07: logic in core, callable headlessly. |
| OS side effects (OS clipboard, `Launcher.LaunchUri`, ApplicationData root dir, DisplayInformation raw size/scale) | Host (`HostServices` append-only slots in `uno-host`) | — | D-07: host supplies side effects; headless supplies fake defaults. |
| Foreign subclassing, metadata provider, `xaml_load`, `UNO_ERR_NOT_SUPPORTED` | ABI (`uno-capi`) over core | — | ARCHITECTURE §7: the ABI crate has no behaviour; logic lives in core and is reachable from Rust. |
| Corpus unknowns / strict-diagnostics / C readiness-gate CI | Build tooling (`tools/xtask`, `.github/workflows/ci.yml`) | — | D-04, XAML-07, ROADMAP SC5. |

## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| XAML-01 | Parser front end — XML to typed object graph, property-element syntax, content properties, implicit collection adds, `xmlns`/`using:`, all `x:` directives | Sections "Architecture Patterns" (pipeline + IR shape), "Recommended Project Structure", upstream mapping table. |
| XAML-02 | Markup extensions — StaticResource, ThemeResource, Binding, TemplateBinding, RelativeSource, `x:Null`, `x:Type`, custom MarkupExtension | Seam inventory (`uno-styling::theme_resource`, `uno-binding::binding`, `uno-element::template_binding_expression`, `MarkupExtensionBase`/`MarkupExtension` in the model). |
| XAML-03 | Conditional XAML — `mc:Ignorable` and platform prefixes resolved before object-graph building, per target | Corpus scan: FluentTheme uses contract*Present/NotPresent and `revealBrushPresent` (5 files, 14 occurrences); Uno.Themes/Toolkit use `mc:Ignorable` and `win`/`not_win`/`android`/`ios` prefixes; design section below. |
| XAML-04 | Runtime XAML loader (`XamlReader.Load`, `Application.LoadComponent`, dictionary-from-URI/string) with the full type registry | Existing `metadata_api` + `activation::activate_type`; `XamlReader` type (ID 673) already in the model; `ResourceDictionary::load_source` currently returns `SourceLoadPhase6`. |
| XAML-07 | Diagnostics with line and column (`XamlParseException`) | `uno-props::diagnostics` sink (D-06/D-11); WinUI `ParserErrorService.cpp`; Uno `XamlParseException`; strict-diagnostics CI section. |
| RES-06 | Fluent control theme consumed as XAML data (`generic.xaml`, `*_themeresources.xaml`, density styles, tokens) | Corpus inventory below (115 files, exact paths); `default_styles::framework_generic` / `register_library_generic` seam; WinUI reference corpus. |
| RES-07 | Resource loading — `ms-appx:///`, `ms-resource:`, `x:Uid`/`.resw`, asset qualifiers, embedded fonts | `uno-imaging::ms_appx` (path confinement, scale candidates), `AssetLoader`, headless `install_package_loader`; corpus has zero `x:Uid`/`ms-resource` (Uno.Themes has 4 `x:Uid`, 6 `ms-appx`). |
| TMPL-06 | Deferred instantiation — `x:Load`, `x:DeferLoadStrategy`, `ElementStub`, `FindName` realisation | FluentTheme uses `x:Load` (11 files/30) and `x:DeferLoadStrategy` (19/64); Uno `ElementStub.cs` + `FindName`; `uno-props::namescope`. |
| APP-01 | `Application` (`OnLaunched`, `Resources`, `RequestedTheme`, `UnhandledException`) and `Window`/`XamlRoot` lifecycle | `uno-styling::application` (current/existing/resources/requested_theme); `uno-element::xaml_root`/`content_root`; model `Application`/`Window`/`XamlRoot` members listed below. |
| APP-05 | Minimal `Uno.UWP`/`Uno.WinRT` subset — Clipboard, DataPackage, UISettings, DisplayInformation, Launcher, ApplicationData/StorageFile basics, ResourceLoader, DispatcherQueue, `Windows.Foundation` value types | Seam list + proposed member list and `UNO_ERR_NOT_SUPPORTED` mechanism below; model already has DispatcherQueue and Foundation value types; 8 types absent from the model. |
| ABI-02 | Subclassable bases with native-to-host callbacks for measure/arrange/template/input/property-changed | `ClassVTable` slots verified (`uno-props/src/class_vtable.rs`); missing `uno-capi` registration API; C harness pattern (`cargo xtask capi-harness`). |
| ABI-04 | Metadata provider for host types — property lookup by name, `x:Type` resolution, activation | `uno-meta::dynamic_metadata::register_type` + `metadata_api` fallback; missing `uno-capi` exports; `uno.h` constants. |

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `roxmltree` | `=0.21.3` (crates.io, published 2026-12-11) | XML tokenizer/tree with byte positions (`positions` feature, on by default) | STACK.md's recommendation; pure Rust, single dep (`memchr`), MIT/Apache-2.0; gives the line/column source needed for XAML-07. Already in `Cargo.lock` as `fontique`'s Android-only optional dependency (`[target.'cfg(target_os = "android")'.dependencies.roxmltree] version = "0.21.1"`, fontique 0.14.0 Cargo.toml:102-104). **Owner approval pending (D-15); not in workspace `Cargo.toml` today.** |
| Existing workspace crates | — | `uno-styling`, `uno-element`, `uno-binding`, `uno-meta`, `uno-props`, `uno-imaging`, `uno-host`, `uno-capi`, `uno-types`, `uno-dispatch` | All the loader/application/ABI seams already exist; see "Existing seams" table. |

**Version verification (this session):**
```bash
# crates.io API (direct, 2026-12-17)
# roxmltree 0.21.3: created_at 2018-08-31, 136,697,340 downloads (62,045,931 recent),
# repository https://github.com/RazrFalcon/roxmltree, license MIT OR Apache-2.0,
# features: default = ["std","positions"], rust_version 1.60, yanked false
cargo tree --workspace --all-targets -i roxmltree   # -> roxmltree v0.21.3 <- fontique 0.14.0 (android target only)
```
`roxmltree` is **not** listed in `Cargo.toml` (`grep -n roxmltree Cargo.toml` -> no match).

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| (none new) | — | — | Do not add `quick-xml`, `xmlparser`, `xml-rs`, or an XAML parser crate. `roxmltree` is the only new direct dependency proposed. |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| `roxmltree` as XML tokenizer | Hand-written scanner (WinUI `MeScanner.cpp` style) | Max fidelity to WinUI's scanner (it is hand-written), zero dependency, but re-implements XML entity/namespace/line-column edge cases (`&lt;`, CDATA, comments, duplicate attributes, XML encoding) that `roxmltree` already gets right; a hand-written scanner is also a source of XAML-07 line/column bugs. Choose hand-written only if the owner refuses the dependency; the IR and parser above the scanner are unaffected. |
| `roxmltree` | `quick-xml` | Streaming/event-based, lower memory, but gives byte offsets you must turn into line/column yourself and no built-in namespace-aware tree; no advantage here. |
| `roxmltree` | System.Xaml-style `XmlReader` | Not available in Rust; Uno uses .NET's `XmlReader` only as the token source, exactly the role `roxmltree` takes here. |

**Installation (proposed workspace change — requires owner approval, D-15):**
```bash
# Cargo.toml [workspace.dependencies]
# roxmltree = "=0.21.3"
# crates/uno-xaml/Cargo.toml
# roxmltree.workspace = true
```
Use `=0.21.3` (the workspace's exact-pin convention, `Cargo.toml` pins every dependency with `=`) and enable the default `positions` feature (required for `Document::text_pos_at` / node ranges used by XAML-07).

## Package Legitimacy Audit

> The `gsd_run` seam was **not present** in this environment (`C:\Users\steve\.claude-personal\gsd-core\bin\` does not exist), so the seam's `package-legitimacy check` could not be run. Registry facts were read directly from the crates.io API on 2026-12-17. The planner should still run the seam or treat the row as an owner-approval gate under D-15.

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| `roxmltree` 0.21.3 | crates.io | First published 2018-08-31 (8 yrs); 0.21.3 published 2026-12-11 | 136,697,340 total / 62,045,931 recent | github.com/RazrFalcon/roxmltree | OK (registry signals clean; seam not run) | Pending owner approval (D-15). Already a transitive Android-only dep of `fontique` 0.14.0. |

**Packages removed due to [SLOP] verdict:** none.
**Packages flagged as suspicious [SUS]:** none.
**No other external package is proposed.** Do not add `serde`/`serde_json` to production crates for the loader (they are already workspace deps for tools; the corpus build script and `xtask` may use them, the core crates do not need them).

## Existing Seams (verified this session)

| Seam | Location | What already exists | What Phase 6 adds |
|------|----------|---------------------|-------------------|
| `Application` | `crates/uno-styling/src/application.rs:94,107,113,141,157` | `current()`, `existing()`, `resources()`, `existing_resources()`, `requested_theme()`; `RequestedTheme` drives the theme walk | `Start(callback)`, `OnLaunched` vtable slot, `UnhandledException`, `LoadComponent`, `Exit`, Window ownership |
| `ResourceDictionary` | `crates/uno-styling/src/resource_dictionary.rs:188-189,430-468` | entries, merged/theme dictionaries, lazy, `x:Shared`, `set_source` validates `ms-appx:///`; `load_source` returns `ResourceDictionaryError::SourceLoadPhase6` (`"loading a ResourceDictionary Source is the Phase 6 XAML loader"`) | `load_source` calls the XAML loader through the asset provider; `x:Key` / type keys populated from IR |
| Default styles / generic | `crates/uno-styling/src/default_styles.rs:51,66,104` | `framework_generic()`, `register_library_generic(key, dict)`, `get_built_in_style_for_key(key, theme, high_contrast)` | Register the Fluent corpus dictionary through `register_library_generic` / framework generic |
| Resource lookup / theming | `crates/uno-styling/src/resource_resolver.rs`, `theme_resource.rs:171,210`, `framework_theming.rs:30-205` | lookup order, template definition scope, `static_resource`, live `set_theme_resource`, `SystemSettingsProvider` | Loader resolves `{StaticResource}`/`{ThemeResource}` through these; `UISettings` reads `SystemSettingsProvider` (D-07) |
| Template recipe | `crates/uno-element/src/framework_template.rs`, `control_template.rs`, `data_template.rs`, `control.rs:311-380` | `TemplateFactory { instantiate, ctx }`, `TemplateContext::{register_name, template_bind, set_visual_state_groups}`, `Control::apply_template`, `get_template_child` (records `TemplatePartMissing` in strict mode) | Loader turns a `<ControlTemplate>`/`<DataTemplate>` IR subtree into a `TemplateFactory` whose function replays the IR |
| VSM | `crates/uno-element/src/visual_state_manager.rs:88-230` | `go_to_state`, groups, setters at animation precedence, triggers, transitions; missing state records `VisualStateMissing` in strict mode | Loader builds `VisualStateGroup`/`VisualState`/`VisualTransition`/`Setter` objects from IR |
| Binding | `crates/uno-binding/src/binding.rs`, `relative_source.rs`, `external_object_reference.rs`, `bindable_object.rs` | `Binding::create/with_path`, modes, converters, `RelativeSource`, `ExternalObjectReference`, `BindableObject` trait | Loader builds `Binding` objects; C-ABI foreign view-model adapter (D-13, ABI-02/04) |
| Namescope | `crates/uno-props/src/namescope/` (`mod.rs:71-140`, `template_namescope.rs`) | `ensure_name_scope`, `register_name`, `find_name`, `templated_parent`, `find_template_name`, `TemplateNamescope` | `x:Name` registration during build; `FindName` realisation for `x:Load` (TMPL-06) |
| `ms-appx:///` + asset loader | `crates/uno-imaging/src/ms_appx.rs`, `asset_loader.rs`, `crates/uno-host-headless/src/headless_host.rs:122-205` | `resolve` (root-confined `PackagePath`, rejects `..`/backslash/drive/UNC), `scale_candidates` (16 known scales), `AssetLoader`, `request_asset`, headless `install_package_loader` | Embedded-corpus provider that answers `ms-appx` package paths without disk; `.resw` + fonts load through the same seam |
| Metadata / activation | `crates/uno-meta/src/metadata_api.rs:130-200`, `dynamic_metadata.rs` | `type_by_name`, `type_info`, `bases`, `is_assignable_from`, `property_by_name`, `declaring_type`, `property_info`; `register_type`, `register_property` above `DYNAMIC_BASE = 0x4000_0000` | Loader type registry lookups; ABI-04 metadata-provider exports for foreign types |
| Activation | `crates/uno-element/src/activation.rs` (`VTABLES`, `activate_type`, `activate`) | 106 vtables, falls through to `uno_styling::vtables()`, `uno_anim::vtables()`, `uno_binding::vtables()`; dynamic types walk bases | `Button` + any XAML-loadable types still missing; `ElementStub`; `XamlReader` |
| Diagnostics sink | `crates/uno-props/src/diagnostics.rs` | `set_strict`, `record`, `record_always`, `DiagnosticKind::{TemplatePartMissing, VisualStateMissing, TemplateBindingUnresolved, ThemeResourceUnresolved, StoryboardTargetUnresolved, BindingPathBroken, BindingConvertFailed, BindingSetterFailed}` | New `DiagnosticKind`s for XAML parse/loader diagnostics (or a parallel XAML diagnostic list carrying file:line:col) |
| Host contract | `crates/uno-host/src/lib.rs` | `HostCallbacks { ctx, wake, request_frame }`, `Dispatcher`, `Poster` | `HostServices` append-only slots (D-07). **Note: ABI-05 (`UnoHostServices`/`uno_host_services_install`) is Phase 5 plans 05-02/05-08 and has not started** — Phase 6 appends to the Phase 5 shape, it does not invent a second one. |
| C ABI | `crates/uno-capi/src/{lib,exports,handles,status}.rs` | handles (`u64` generational), `uno_init`, `uno_pump`, `uno_create*`, value setters/getters, `uno_register_property`, `uno_subscribe_property_changed`, `uno_set_foreign`/`uno_get_foreign`, `UNO_ERR_*` -1..-12; cbindgen `bindings/c/uno_generic.h`; api-gen `bindings/c/uno.h`; `tests/c/capi_harness.c` + `header_smoke.c` | Foreign class registration, metadata-provider exports, `xaml_load`, `UNO_ERR_NOT_SUPPORTED`, `Application.Start`/`Window` exports, readiness-gate C program |
| CI gates | `tools/xtask/src/*.rs`, `.github/workflows/ci.yml` | `size`, `image-diff`, `stub-gate`, `skia-gate`, `core-purity`, `port-status`, `capi-header-check`, `capi-harness`; jobs `size`, `miri`, `capi`, `image-diff` | `corpus-unknowns` (D-04), strict-XAML-diagnostics check, readiness-gate build/run |

## Architecture Patterns

### System Architecture Diagram

```
                       ┌──────────────────────────────────────────────────────────┐
                       │  corpus (vendored Uno.UI.FluentTheme, 115 files)         │
                       │  + app XAML strings / ms-appx:/// URIs / .resw            │
                       └──────────────────────────┬───────────────────────────────┘
                                                  │ text + base URI
                                                  ▼
  ┌────────────────────────────────────────────────────────────────────────────────────┐
  │ uno-xaml front end (backend-neutral, source-positioned)                             │
  │                                                                                     │
  │  [1] XML tokenizer (roxmltree, positions)                                           │
  │        │ element/attribute/text tokens with byte ranges                             │
  │        ▼                                                                            │
  │  [2] namespace + conditional-XAML resolution                                        │
  │        │ xmlns/default, xmlns:x, xmlns:mc, using:, contract*/IsTypePresent,         │
  │        │ mc:Ignorable + Rust platform id  ──► skipped/kept element+attribute nodes  │
  │        ▼                                                                            │
  │  [3] XAML pull parser + IR                                                          │
  │        │ XamlNode stream: StartObject / EndObject / StartProperty / EndProperty /   │
  │        │ Value / Text / Directive(x:Name, x:Key, x:Uid, x:Load, x:DeferLoadStrategy,│
  │        │ x:Type, x:Null, x:Class, x:Shared, x:Phase)  — typed where resolvable,     │
  │        │ raw with file:line:col where not                                          │
  │        ▼                                                                            │
  │  [4] schema resolution (TypeRegistry = uno-meta + dynamic types)                    │
  │        │ element→TypeIndex, attribute→PropertyIndex (incl. attached, owner-qualified│
  │        │ `Grid.Row`, `Setter.Target`), content property, collection add, converter  │
  │        │ lookup; unknowns → UnknownReport entries (D-04)                            │
  │        ▼                                                                            │
  │  [5] markup-extension dispatch (StaticResource, ThemeResource, Binding,             │
  │      TemplateBinding, RelativeSource, x:Null, x:Type, custom MarkupExtension)       │
  └──────────────────────────────────────┬─────────────────────────────────────────────┘
                                         │ IR subtree (replayable)
                    ┌────────────────────┴────────────────────┐
                    ▼                                         ▼
        ┌───────────────────────────┐            ┌──────────────────────────────┐
        │ [6] object writer (runtime)│            │ (Phase 9) Rust emitter      │
        │ activate → set props →    │            │ over the same IR             │
        │ content/collection adds → │            └──────────────────────────────┘
        │ register x:Name → build   │
        │ TemplateFactory recipe →  │
        │ ElementStub for x:Load →  │
        │ diagnostics (strict)      │
        └──────────────┬────────────┘
                       ▼
  ┌───────────────────────────────────────────────────────────────────────────────────┐
  │ live object model: uno-element / uno-styling / uno-binding / uno-anim            │
  │ Application → Window → ContentRoot → XamlRoot → Control → template tree → VSM    │
  └──────────────┬────────────────────────────────────────────────────────────────────┘
                 │ read-only views / calls
        ┌────────┴─────────┬───────────────────┬──────────────────────┐
        ▼                  ▼                   ▼                      ▼
   Rust tests        headless host        Win32 host             C readiness gate
   (uno-xaml,        (ContentRoot,        (winit HWND,           (uno-capi: foreign
   uno-styling,      fake clock,          HostServices           class, metadata
   uno-element)      embedded corpus)     side effects)          provider, Click)
```

### Recommended Project Structure

```
crates/
├── uno-xaml/                         # new (ARCHITECTURE.md: "XAML runtime")
│   ├── src/
│   │   ├── lib.rs                    # crate docs, public entry points
│   │   ├── scanner.rs                # port of winui core/Parser/MeScanner.cpp + XamlScanner.cpp
│   │   ├── parser.rs                 # port of winui core/Parser/XamlPullParser.cpp (+ MePullParser.cpp)
│   │   ├── node.rs                   # XamlNode / IR types (backend-neutral, positions)
│   │   ├── context.rs                # port of XamlParserContext.cpp / XamlSchemaContext.cpp
│   │   ├── predicate.rs              # port of XamlPredicateService.cpp (conditional XAML, XAML-03)
│   │   ├── namespace.rs              # xmlns / using: / mc:Ignorable resolution
│   │   ├── type_registry.rs          # IR type/property/converter resolution over uno-meta
│   │   ├── object_writer.rs          # port of core/Parser/ObjectWriter.cpp -> live graph
│   │   ├── error.rs                  # XamlParseException + file:line:col (XAML-07)
│   │   ├── markup_extensions.rs      # XAML-02 dispatch
│   │   ├── deferred.rs               # x:Load / x:DeferLoadStrategy / ElementStub (TMPL-06)
│   │   ├── unknown_report.rs         # ranked unknown collector (D-04)
│   │   └── loader.rs                 # XamlReader.Load / LoadComponent / dictionary from URI|string
│   └── tests/
├── uno-theme-fluent/                 # new: corpus + build.rs table + registration (D-01..D-03)
│   ├── build.rs                      # walks corpus dir, emits &'static str table + path->content
│   ├── corpus/                       # vendored Uno.UI.FluentTheme (115 XAML + LICENSE/provenance)
│   └── src/lib.rs                    # installs the corpus provider + registers generic dicts
├── uno-appmodel/ (or uno-winrt)      # new: APP-05 Windows.* subset, or split into uno-styling/uno-host
│   └── src/{clipboard,data_package,resource_loader,application_data,storage_file,ui_settings,display_information,launcher}.rs
├── uno-styling/                      # extend application.rs (OnLaunched/Start/UnhandledException)
├── uno-element/                      # add Button (minimal), ElementStub, Window core type
├── uno-capi/                         # add foreign classes, metadata provider, xaml_load, NOT_SUPPORTED
└── uno-host/ + uno-host-headless/ + uno-host-win32/   # HostServices slots + Window binding
tools/xtask/src/corpus_unknowns.rs    # D-04 gate + strict-XAML-diagnostics check
tracking/xaml-unknowns-baseline.txt   # checked-in allowlist (deferred-v2 names)
themes/ or crates/uno-theme-fluent/corpus/  # one vendored corpus location
```

**One-upstream-file-to-one-Rust-file mapping (proposed, follows the repo's `//! Port of:` header rule):**

| Rust file | WinUI upstream (`winui@14364e6c`) | Uno guide (`uno@2644c82a6f`) |
|-----------|-----------------------------------|------------------------------|
| `uno-xaml/src/scanner.rs` | `src/dxaml/xcp/core/Parser/MeScanner.cpp` (533 lines), `XamlScanner.cpp` (1118) | `src/Uno.UI/UI/Xaml/Markup/Reader/XamlStringParser.cs` (272) |
| `uno-xaml/src/parser.rs` | `src/dxaml/xcp/core/Parser/XamlPullParser.cpp` (1253), `MePullParser.cpp` (482) | `XamlStringParser.cs` `Visit` |
| `uno-xaml/src/node.rs` | `src/dxaml/xcp/core/Parser/XamlNode.cpp`, `XamlScannerNode.cpp` | `XamlFileDefinition.cs` (25), `XamlObjectDefinition.cs` (41), `XamlMemberDefinition.cs` (48) |
| `uno-xaml/src/context.rs` | `XamlParserContext.cpp` (97), `XamlSchemaContext.cpp` | `XamlTypeResolver.cs` (639) |
| `uno-xaml/src/predicate.rs` | `XamlPredicateService.cpp` (258) | `XamlNamespaceValidation.cs` (60) |
| `uno-xaml/src/object_writer.rs` | `src/dxaml/xcp/core/Parser/ObjectWriter.cpp` (2413) | `XamlObjectBuilder.cs` (1871) |
| `uno-xaml/src/error.rs` | `ParserErrorService.cpp` (196), `ParserErrorEventArgs.h` | `Uno.Foundation/Microsoft.UI.Xaml.Markup/XamlParseException.cs`, `SourceGenerators/System.Xaml/System.Xaml/XamlParseException.cs` (line/position ctor) |
| `uno-xaml/src/deferred.rs` | `src/dxaml/xcp/components/deferral/DeferredElementCustomWriter.cpp` | `src/Uno.UI/UI/Xaml/ElementStub.cs`, `ElementStub.crossruntime.cs` |
| `uno-xaml/src/loader.rs` | `src/dxaml/xcp/dxaml/lib/XamlReader.cpp` (110) | `src/Uno.UI/UI/Xaml/Markup/XamlReader.cs` (58), `Application.Components.cs` |
| `uno-styling/src/application.rs` (extend) | `src/dxaml/xcp/dxaml/lib/FrameworkApplication_Partial.cpp` (1339) | `src/Uno.UI/UI/Xaml/Application.cs` (1008) |
| `uno-element/src/window.rs` | `src/dxaml/xcp/dxaml/lib/Window_Partial.cpp` | `src/Uno.UI/UI/Xaml/Window/Window.cs` (617), `Window.WinAppSdk.cs` (38) |

### Pattern 1: Backend-neutral, source-positioned IR (XAML-01, XAML-06, XAML-07)

**What:** Parse once into a typed node stream (`StartObject`/`EndObject`/`StartProperty`/`EndProperty`/`Value`/`Text`/`Directive`), each node carrying its `TypeIndex`/`PropertyIndex` once resolved and its byte/line/column range. The runtime object writer and the Phase 9 Rust emitter both consume this stream. Keep unresolved nodes explicitly as `Unknown { kind, name, file, line, column }` rather than failing the parse — the unknown report (D-04) needs them.

**When to use:** Always. Two parsers would diverge on real Themes XAML (PITFALLS Pitfall 8).

**Design notes:**
- Positions come from `roxmltree`'s node ranges + a line-start table (`Document::text_pos_at`); the IR stores `(file_id: u32, line: u32, column: u32)` (1-based line/column, matching WinUI/Uno `XamlParseException`).
- Typed-vs-raw: resolve types/properties during parsing where the schema is known (XAML-01); keep raw qualified name + prefix when unknown so the ranked report can aggregate by `(kind, name)` with occurrence count and first `file:line` (D-04).
- Retain trivia (comments/whitespace) only enough to satisfy text content rules; do not retain full source text per node (binary-size rule; the corpus is embedded separately anyway).
- `x:` directives are part of the IR (`x:Name`, `x:Key`, `x:Uid`, `x:Load`, `x:DeferLoadStrategy`, `x:Type`, `x:Null`, `x:Class`, `x:Shared`, `x:Phase`, `x:FieldModifier`); the loader interprets them, the Phase 9 emitter will turn them into code.
- Content properties and implicit collection adds are resolved in the schema step using the API model (`ContentProperty` metadata is not in `TypeDef` today — see Open Questions; Uno has `ContentPropertyAttribute` and a static `_findContentProperty` in `XamlTypeResolver.cs`). Either add a `content_property` field to `TypeDef` via `overrides.json`/extractor, or keep a small static table in `uno-xaml` keyed by `TypeIndex` for the types the corpus uses. The first is more faithful and data-driven; decide in plan 06-01.

### Pattern 2: Conditional XAML resolved before object-graph building (XAML-03)

**What:** Resolve `mc:Ignorable` prefixes and conditional XML namespaces (`...?IsTypePresent(...)`, `...?IsApiContractPresent(Windows.Foundation.UniversalApiContract, N)`, `IsApiContractNotPresent`) to a keep/skip decision per element/attribute **during** parsing, before schema resolution or object creation. The platform id is a core constant (the Rust core presents as the Skia desktop target; also expose the WASM profile for Phase 10).

**Evidence from the corpora (verified this session):**
- Uno FluentTheme: **no** `mc:Ignorable`; 5 files / 14 occurrences of conditional xmlns (`contract4/6/7/8/12Present`, `contract7NotPresent`, `contract12NotPresent`, `revealBrushPresent`). Prefixes in the corpus: `animatedVisuals`, `animatedvisuals`, `contract12NotPresent`, `contract12Present`, `contract4Present`, `contract6Present`, `contract7NotPresent`, `contract7Present`, `contract8Present`, `controls`, `local`, `mc`, `media`, `primitives`, `revealBrushPresent`, `uno`, `x`.
- Uno.Themes library (134 files): 50 files use `mc:Ignorable`; prefixes include `android`, `ios`, `win`, `not_win`, `fluent`, `muxc`, `um`, `ut`, `uno`, `unobehaviors`, `lottie_not_win`, `todo`, `d`, `uc`, `contract*`.
- Uno.Toolkit library (33 files) + UI (16 files): 11 + 5 files use `mc:Ignorable`; prefixes `not_win`, `win`, `muxc`, `utu`, `uuxc`, `um`, `d`.
- `IsTypePresent` checks types by full name; `IsApiContractPresent(Windows.Foundation.UniversalApiContract, N)` can be answered from a static contract-level constant (Uno's `ApiInformation` semantics). An `[ASSUMED]` decision: treat the Rust core as UniversalApiContract level 12+ and every `IsTypePresent` as true for types present in the API model, false otherwise — record the rule in a deviation if WinUI's contract table differs.

### Pattern 3: Markup extensions (XAML-02)

**What:** A markup-extension value is parsed into a small name + positional/attribute-argument form, then dispatched by type name to a builder that produces the object graph the programmatic API would have produced:
- `{StaticResource Key}` → `uno_styling::static_resource` one-shot lookup at build time; unresolved records `ThemeResourceUnresolved`/a new XAML diagnostic in strict mode.
- `{ThemeResource Key}` → `uno_styling::set_theme_resource` (live expression) or `theme_resource_value(key)` when used as a `Setter.Value`.
- `{Binding Path, Mode, Source, ElementName, RelativeSource, Converter, ConverterParameter, ConverterLanguage, FallbackValue, TargetNullValue, UpdateSourceTrigger}` → `uno_binding::Binding::create` + setters; applied through `binding_operations`.
- `{TemplateBinding Property}` → recorded via `TemplateContext::template_bind` (only valid inside a template) or `template_binding_expression` for a setter value.
- `{RelativeSource Mode=Self|TemplatedParent}` → `uno_binding::RelativeSource::create`.
- `{x:Null}` → `Value::Null`; `{x:Type Name}` → type key / `TypeName`.
- Custom `MarkupExtension` subclass: the model already has `Microsoft.UI.Xaml.Markup.MarkupExtension` with two `ProvideValue` overridables; a foreign/Rust `MarkupExtension` supplies `ProvideValue(IXamlServiceProvider)` through a vtable slot (design the service-provider shape in 06-02; keep it minimal: target object, target property, root object, name resolver).

**Evidence:** FluentTheme uses `{ThemeResource}` 8,937 times / 93 files, `{StaticResource}` 3,125 / 91, `{TemplateBinding}` 3,715 / 82, `{RelativeSource}` 1,026 / 39, `{Binding}` 1,089 / 46, `{x:Null}` 8 / 3; **no** `{x:Type}`, `{CustomResource}`, `{x:Bind}` in the FluentTheme corpus. `{x:Type}` is still required by XAML-02 and is used by implicit style keys in app XAML; Uno.Themes/Toolkit use `{x:Null}` heavily too.

### Pattern 4: Template content as a replayable `TemplateFactory` (XAML-04, D-10)

**What:** When the object writer meets `<ControlTemplate>` / `<DataTemplate>` / `<ItemsPanelTemplate>`, it does **not** instantiate the child tree. It stores the IR subtree in an `Rc<...>` context and constructs a `TemplateFactory` whose `instantiate` function pointer replays that IR against the `TemplateContext` (registering names, recording `TemplateBinding`s, setting VSM groups). `TemplateFactory` is `{ instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>, ctx: Option<Rc<dyn Any>> }` (`framework_template.rs`). This is exactly the Phase 4 D-05 recipe seam and what Phase 9's compiler must also produce (a generated Rust fn calling shared helpers).

**Resource scope:** capture the dictionary scope where the template is defined into a `ResourceScope` (`uno_styling::scoped_resources`) and attach it with `ControlTemplate::create_with_scope` / `DataTemplate::create_with_scope`, matching WinUI's `XamlScope` capture.

### Pattern 5: Deferred instantiation — `x:Load`, `x:DeferLoadStrategy`, `ElementStub` (TMPL-06)

**What (Uno reference `src/Uno.UI/UI/Xaml/ElementStub.cs`):** `ElementStub` is a `FrameworkElement` placed in the tree in place of the deferred element; it holds `Load` (a DP with change callback that materializes/dematerializes), `ContentBuilder` (a function that builds the real element), a captured resource scope, `IsMaterialized`, and `MaterializationChanged`/`Materializing` events. `EnterImpl`/`LeaveImpl` are suppressed so entering the tree does not eagerly materialize; `OnLoaded` materializes when `Load` is true. The stub forwards Measure/Arrange to its first child.

**Loader behaviour:** for an element with `x:Load="False"` or `x:DeferLoadStrategy="Lazy"`, build an `ElementStub` whose content builder is a `TemplateFactory`-style replay of that element's IR; `x:Name` on the deferred element registers in the surrounding namescope such that `FindName(name)` realises the stub (Uno's `UIElement.mux.cs:1135` comment: an `x:Load` placeholder materializes its real element itself; `VisualTreeHelper.GetChild` skips stubs). `x:Load="True"` on an `ElementStub`/element materializes on load. The corpus uses `x:Load` in 11 files (30 occurrences) and `x:DeferLoadStrategy` in 19 files (64 occurrences); no `x:Load` appears in Uno.Themes/Toolkit library except 5/6 files.

### Pattern 6: Embedded corpus via build script (D-01..D-03)

**What:** Vendor the corpus into the repo, then a `build.rs` walks the directory, emits a sorted `&'static [(&'static str, &'static str)]` (path → `include_str!`) and an index; a core-side provider (`PackageProvider` trait or registration beside `uno_imaging::install_asset_loader`) answers `ms-appx:///Uno.UI.FluentTheme/...` from it. New corpus files are picked up automatically because the list is generated, not hand-maintained.

**Corpus facts (verified this session):**
- `X:/src/uno/src/Uno.UI.FluentTheme` at `2644c82a6f`: **115 XAML files, 58,248 lines total** — `DensityStyles/` (2), `Resources/Priority01/` (6), `Resources/Priority02/` (6), `Resources/PriorityDefault/` (99), `Resources/PriorityOverlay/` (1), `themeresources.xaml` (1). Plus `XamlControlsResources.cs`, `FluentMerge.targets`, `Uno.UI.FluentTheme.csproj`.
- `themeresources.xaml` **is tracked in git** at the pin (`git ls-files src/Uno.UI.FluentTheme/themeresources.xaml` returned the path) but `FluentMerge.targets` documents it as a **merge output** produced from `Resources/**/*.xaml` (comments: "Build artifact, not committed (#23399)" and `XamlMergeInput Include="Resources\**\*.xaml"`). Practical consequence for D-02/D-03: decide whether the build script embeds the 115 files as-is (including the merged `themeresources.xaml`, which is what `ms-appx:///Microsoft.UI.Xaml/Themes/themeresources.xaml` resolves to) **and** the per-control `Resources/**. Vendoring all 115 is the simplest and matches D-02's count; Phase 9's per-control units will use `Resources/PriorityDefault/*_themeresources.xaml` directly. Record the merge relationship in a deviation/README so the corpus is not mistaken for hand-authored source.
- `XamlControlsResources.cs` does three things in its constructor: `GlobalStaticResources.Initialize()`, `RegisterDefaultStyles()`, `RegisterResourceDictionariesBySource()`, then sets `Source = ms-appx:///Microsoft.UI.Xaml/Themes/themeresources.xaml`. The Rust equivalent registers the embedded dictionary as the framework/library generic dictionary and sets its source URI.

### Pattern 7: `Application` / `Window` launch (APP-01, D-05, D-06)

**What (Uno reference `Application.cs` / WinUI `FrameworkApplication_Partial.cpp`):**
- `Application.Start(ApplicationInitializationCallback)` invokes the callback to create the app instance (the callback may be a Rust vtable or a C-ABI foreign class), sets `Current`, then calls `PrepareOnLaunched()` → `InitializationCompleted()` → `InvokeOnLaunched()` → `OnLaunched(LaunchActivatedEventArgs)`.
- `OnLaunched` is a **protected virtual** on `Application`; the Rust core needs a `ClassVTable` slot (`on_launched`), and the C ABI needs a foreign-class callback table entry. Currently `Application`'s `ClassVTable` in `application.rs` has only `create` (and no `on_launched` slot exists in `ClassVTable` yet — add it to `class_vtable.rs` and `ClassVTable::EMPTY`).
- `UnhandledException`: `RaiseRecoverableUnhandledException(e)` creates `UnhandledExceptionEventArgs(e, false)`, raises the event, and returns `args.Handled`; if not handled, the exception propagates. In Rust: a callback slot returning handled/not.
- `Window`: the model already lists `Content`, `Title`, `Activate`, `Close`, `Closed`, `SizeChanged`, `Activated`, `VisibilityChanged`, `Bounds`, `Visible`, `DispatcherQueue`, `Current` (verified in `api/model/uno-api.json`). Core owns it (D-06); `Window.Content` feeds a `ContentRoot` (`uno_element::ContentRoot::set_root`); the Win32 host binds the `Window` to its winit `HWND`; the headless host binds it to its `ContentRoot` on the fake clock. `XamlRoot` already exists as a view over `ContentRootState` (`xaml_root.rs`).
- `Application.LoadComponent(object, uri)`: parse the XAML at `uri` and populate the component (Uno's `LoadUsingComponent`); for Rust, `LoadComponent` on an object whose type matches the root, plus `LoadComponent(uri)` returning a new root.

### Pattern 8: `ms-appx:///`, `ms-resource:`, `x:Uid`/`.resw`, fonts (RES-07)

**What:**
- `ms-appx:///` is already implemented and confined (`uno-imaging::ms_appx::resolve` → `PackagePath`; `AssetLoader` → host). The embedded corpus provider plugs in at the `AssetLoader` seam or a new synchronous `PackageProvider` for the loader (dictionary-from-URI must be synchronous in tests; `AssetLoader` is async-completion-on-next-pump). Recommend a synchronous `package_provider::lookup(path) -> Option<&'static str>` used by the XAML loader and the embedded provider, with the async `AssetLoader` remaining for images/fonts; document that the loader's `ms-appx:///` provider is the seam D-01 talks about.
- `ms-resource:` / `x:Uid`: Uno's `MarkupHelper.SetXUid` sets `IXUidProvider.Uid` on the target; `GetResourceStringForXUid(viewName, resourceName)` calls `ResourceLoader.GetForCurrentView(viewName)`. `x:Uid="Foo"` expands to property suffixes (`Foo.Text`, `Foo.Content`, `Foo.Header`, `Foo.PlaceholderText`, `Foo.AutomationProperties.Name`, …) resolved per property from `.resw`. `ResourceLoader` (Uno `ApplicationModel/Resources/ResourceLoader.instanced.cs` / `.static.cs`) loads `.resw` (XML `<root><data name="..."><value>...</value></data></root>`), keyed by culture (`_resources[CULTURE][RES_KEY]`), with `ApplicationLanguages` (`PrimaryLanguageOverride`, `Languages`, `ManifestLanguages`) and qualifier subtag matching (`MaxRequestedSubtags = 32`). `.resw` files live under a resources directory as `Strings/<lang>/Resources.resw`; the loader must parse them (roxmltree can parse `.resw` too, or a tiny XML reader) and resolve per culture with fallback to the default.
- **Corpus evidence:** FluentTheme has **zero** `x:Uid`, `ms-resource:`, `ms-appx:` — the Fluent theme is purely keyed resources. Uno.Themes has 4 files with `x:Uid` and 6 with `ms-appx:///`; the app pages/tests will exercise them. So RES-07's `.resw` path is exercised by dedicated tests/fixtures, not by the Fluent corpus.
- Embedded fonts: the model has `Microsoft.UI.Xaml.Media.FontFamily`; fonts resolve through `ms-appx:///` paths (`FontFamily` source) or `uno-text`'s committed font source. The loader should route `FontFamily` string values through the existing converter/font provider rather than a new font path.

### Pattern 9: APP-05 `Windows.*` minimal subset (D-07, D-08)

All eight types are absent from `api/model/uno-api.json` (only 24 `Windows.*` types exist, all value types/enums). They must be added via `api/sources/overrides.json` `add_type` patches (D-14). Proposed member list (`[ASSUMED]` — Claude's discretion per CONTEXT; confirm in planning):

| Type (namespace) | Proposed members | Core vs Host (D-07) | Uno reference |
|------------------|------------------|---------------------|---------------|
| `Windows.ApplicationModel.DataTransfer.Clipboard` | static `GetContent() -> DataPackageView`, `SetContent(DataPackage)`, `Clear()`, `Flush()`, event `ContentChanged` | Core owns the buffer; host slot `clipboard_get`/`clipboard_set` supplies OS; headless in-memory | `Uno.WinRT/ApplicationModel/DataTransfer/Clipboard.cs` (54 lines) + `.skia.cs` |
| `Windows.ApplicationModel.DataTransfer.DataPackage` (+ `DataPackageView`, `DataPackageOperation`, `StandardDataFormats`) | `SetText`, `GetTextAsync` (via View), `SetData`, `SetWebLink`, `SetUri`, `SetHtmlFormat`, `SetRtf`, `SetBitmap`, `RequestedOperation`, `Properties`, `GetView()` | Core (pure data) | `DataPackage.cs` (282 lines), `DataPackageView.cs`, `DataPackagePropertySet*.cs` |
| `Windows.ApplicationModel.Resources.ResourceLoader` | static `GetForCurrentView([name])`, `GetForViewIndependentUse([name])`; instance `GetString(key)`, `GetStringForUri(uri)` | Core over `.resw`; `.resw` bytes from package provider | `ResourceLoader.cs` (39), `.instanced.cs`, `.static.cs` |
| `Windows.Storage.ApplicationData` (+ `StorageFolder`, `StorageFile`, `ApplicationDataContainer`) | `Current`, `LocalFolder`, `RoamingFolder`, `LocalCacheFolder`, `TemporaryFolder`, `LocalSettings`, `RoamingSettings`, `Version`, `SignalDataChanged()`, `GetPublisherCacheFolder` | Core path rules; host slot `application_data_root`; headless temp dir/fake | `ApplicationData.cs` (149), `.skia.cs` |
| `Windows.Storage.StorageFile` | `GetFileFromPathAsync`/`GetFileFromApplicationUriAsync`, `Name`, `Path`, `Exists`, `OpenAsync` (basics); `[ASSUMED]` minimal set | Core path rules + host root; file I/O through package provider/root | `StorageFile.cs`, `FileIO.cs` |
| `Windows.System.Launcher` | static `LaunchUriAsync(Uri)`, `LaunchFileAsync(StorageFile)` | Core validates, host slot `launcher_launch_uri`; headless records calls and returns true | `Uno.WinRT/System/Launcher.cs` (generated) + `.skia.cs` |
| `Windows.UI.ViewManagement.UISettings` | `GetColorValue(ColorType)`, `GetDisplayRange(...)`, `TextScaleFactor` (read from Phase 4 `SystemSettingsProvider`), `AnimationsEnabled` | Core, reading `uno_styling::framework_theming` provider | `UISettings.cs` + `.skia.cs` |
| `Windows.Graphics.Display.DisplayInformation` | `GetForCurrentView()`, `LogicalDpi`, `RawPixelsPerViewPixel`, `ResolutionScale`, `ScreenWidthInRawPixels`, `ScreenHeightInRawPixels`, `CurrentOrientation`, events `DpiChanged`/`OrientationChanged` | Core fields; host slot `display_information` raw size/scale; headless fake (1920x1080 @ 96 dpi default, as Uno's skia fallbacks) | `DisplayInformation.cs` (250) + `.skia.cs` |
| `Windows.Globalization.ApplicationLanguages` | `PrimaryLanguageOverride`, `Languages`, `ManifestLanguages` | Core | `ApplicationLanguages.cs` (266) |
| `Windows.Foundation.*` value types, `DispatcherQueue` | already in the model (24 `Windows.*` types incl. `Point`/`Rect`/`Size`/`Color`/`Uri`; `DispatcherQueue` already in `uno-dispatch`) | already implemented | — |

**`UNO_ERR_NOT_SUPPORTED` mechanism (D-08):**
- Add `UNO_ERR_NOT_SUPPORTED: i32 = -13` in `crates/uno-capi/src/status.rs` (next in negative order after `UNO_ERR_NOT_INITIALIZED = -12` at line 38; the file documents "new codes append in negative order so existing bindings never change meaning").
- Add a Rust error variant (e.g. `ApiError::NotSupported` / `WinRtError::NotSupported`) in the owning core crate, mapped to `-13` in `status.rs` with `fail(code, "Type.member")` so `uno_last_error` names `type.member`.
- Mark unsupported members in the API model: the model has `flags` on properties/methods (`TypeDef`/`PropertyDef`/`MethodDef` in `tools/api-gen/src/lib.rs:143-230`); add an `unsupported` flag (or an overrides `set_member` with `"flags": ["unsupported"]`) and emit `UNO_*_UNSUPPORTED`? No — the contract is the status code, so a generated const/table or a runtime table listing `(type_id, member_id)` that `uno-capi` maps to `UNO_ERR_NOT_SUPPORTED`. The minimal data-driven shape: add `Flag::Unsupported` to api-gen, emit `unsupported: bool` in `PropInfo`/`MemberInfo`, and have the generic get/set/invoke exports return `UNO_ERR_NOT_SUPPORTED` for marked members. `uno_last_error` uses `Type.member`.
- Test: a table-driven Rust test and a C harness check asserting every listed unsupported member returns `UNO_ERR_NOT_SUPPORTED`, never `UNO_ERR_UNKNOWN_PROPERTY`/panic.

### Pattern 10: Foreign classes, metadata provider and readiness gate (ABI-02, ABI-04)

**What exists:** `uno-capi` has generational handles, `uno_create`/`uno_create_by_name`, `uno_register_property` (dynamic DP on an existing type, `UNO_VALUE_KIND_FOREIGN` supported), `uno_set_foreign`/`uno_get_foreign` (release-once), property-change subscriptions, composition exports. The C harness `tests/c/capi_harness.c` already exercises these, built by `cargo xtask capi-harness` (`tools/xtask/src/capi.rs:69-190`): `cargo rustc -p uno-capi --lib --crate-type staticlib -- --print native-static-libs`, compiles `header_smoke.c` (compile-only) and `capi_harness.c` with `-std=c11 -Wall -Werror`, links against the static lib, runs it.

**What is missing for ABI-02/ABI-04:**
1. **Foreign class registration export(s).** Proposed C shape (keep to scalars/pointers, no structs by value — `cbindgen.toml` `item_types = ["functions", "constants"]` and the ABI rule):
   - `uno_register_class(base_type_id, name_ptr, name_len, out_type_id) -> i32` — allocates a dynamic `TypeIndex` via `uno_meta::dynamic_metadata::register_type(name, base)` (already implemented; returns `DYNAMIC_BASE`-range IDs) and installs a foreign vtable.
   - A callback table set through scalar/pointer exports: e.g. `uno_class_set_callbacks(type_id, callbacks_ptr, callbacks_len)` or individual `uno_class_set_callback(type_id, slot_id, fn_ptr, ctx)` calls. Slot IDs map to `ClassVTable` slots: `create` (implicit), `measure_override`, `arrange_override`, `on_apply_template`, `on_property_changed`, `validate_set`, `for_each_child`, `on_enter_tree`, `go_to_state_core`, `go_to_element_state_core`, `on_created`, plus the input callbacks Phase 5 defines (`on_pointer_*`, `on_key_*`) — input callbacks depend on Phase 5's slots, so Phase 6 only needs the slots that exist by then plus measure/arrange/template/property-changed (ABI-02's list).
   - Per-instance foreign state: `uno_set_foreign_state(handle, ud, release)` / `uno_get_foreign_state(handle, out_ud)` stored in class data with release-once semantics (mirror `uno_set_foreign`); released on object destroy.
   - **Re-entry rule:** the core holds no `RefCell` borrow across any callback (ADR 0003, `ClassVTable` docs); the trampoline must copy state out before calling C and re-read after. The `PropertyChanged` trampoline in `exports.rs` already models this (copies `(cb, ctx, handle, prop)` out of `SUBSCRIPTIONS` before calling).
   - **Lifetime of the vtable:** `ClassVTable` is `&'static ClassVTable` in `DependencyObject` today (`create` returns `Strong<DependencyObject>` from a `&'static ClassVTable`). A foreign class needs a runtime-allocated vtable kept alive for the process (leak a `Box::leak`/arena entry per registered class — acceptable; foreign classes are process-lifetime) or change `DependencyObject` to hold `Rc<ClassVTable>`. The cheap option is a process-lifetime arena in `uno-capi` (or `uno-meta`) keyed by dynamic type ID; document it. `activation::activate_type` already walks bases for dynamic types and creates with the dynamic type index, so a dynamic type whose base has a vtable works today; a dynamic type with its own foreign vtable needs a registry hook in `uno-element::activation::find_vtable` (or register the foreign vtable through a `uno-element` registration seam).
2. **Metadata provider exports (ABI-04).** Host types and host properties must be visible to `x:Type`, `xaml_load` (type resolution), property lookup by name and activation:
   - `uno_register_type` (wraps `dynamic_metadata::register_type`) — returns type ID; `uno_register_property` exists.
   - Name lookups already exist via `uno_type_name`, `uno_property_value_kind`; add `uno_type_by_name(name) -> type_id`, `uno_property_by_name(type_id, name) -> prop_id`, `uno_type_is_assignable(base_id, derived_id) -> i32`.
   - The XAML loader's type registry (`uno-xaml`) must consult `uno-meta` (static + dynamic) so a foreign type is resolvable by `{x:Type}` and by element name; `activate_type` already handles dynamic types with a base vtable.
   - `xaml_load` export: `uno_xaml_load(text_ptr, text_len, base_uri_ptr, base_uri_len, out_handle) -> i32` calls the core `XamlReader::load`, returning a handle; errors map to a new `UNO_ERR_XAML_PARSE` with `uno_last_error` carrying `file:line:column: message`. Also `uno_xaml_load_template` or the same `xaml_load` returning a `ControlTemplate` object (the gate needs to load a template from XAML text and set it on a control via `uno_set_object(control, UNO_PROP_CONTROL_TEMPLATE, template_handle)`).
3. **`Click` handling.** `ButtonBase` has `Click` event in the model; the C gate must "handle `Click`" — needs a minimal `Button`/`ButtonBase` implementation (click → raise `Click` routed event → `uno_subscribe_event` export; note `uno-capi` has no event-subscribe export yet, only property-changed subscriptions). Add `uno_subscribe_event(handle, event_id, cb, ctx, release, out_token)` / `uno_unsubscribe_event` or generalize `uno_unsubscribe`.
4. **Binding to a foreign view-model (D-13).** `uno-binding`'s `BindableObject` trait is the seam; the C adapter wraps `(get_value_cb, set_value_cb, subscribe_cb)` function pointers + ctx in a `BindableObject` impl, wrapped in `ExternalObjectReference`, placed in `DataContext`. Export `uno_create_foreign_bindable(...)` or set a `Foreign` value as `DataContext` (the property is `object`/`INotifyPropertyChanged`-shaped; check `PROP_FRAMEWORKELEMENT_DATACONTEXT` value kind — likely `object`).
5. **Readiness-gate C program.** Add `tests/c/readiness_gate.c` (or a second harness `tests/c/projection_gate.c`) built and run by a new `cargo xtask capi-readiness-gate` (or extend `capi-harness`), wired into `.github/workflows/ci.yml` `capi` job. Compiler: `find_compiler()` tries `$CC`, `cc`, `clang`, then Windows fallbacks `%USERPROFILE%\LLVM\LLVM\bin\clang.exe` and `C:\Program Files\LLVM\bin\clang.exe` (`tools/xtask/src/capi.rs:181-201`); on this dev box `clang 23.1.7` is at `/c/Users/SteveBilogan/LLVM/LLVM/bin/clang` (`which clang`). CI `windows-latest` has LLVM; if not, `ubuntu-latest` is in the `capi` matrix and `cc`/`clang` exists there. Record in the plan that the gate runs on both `capi` matrix OSes.

### Anti-Patterns to Avoid

- **Parsing the Fluent corpus into Rust source at build time in Phase 6.** The build script embeds the corpus as strings; compiling XAML to Rust is Phase 9 (XAML-05). Only the `&'static str` table is generated.
- **Two front ends.** The loader and the Phase 9 compiler share one scanner/parser/IR (XAML-06); do not put resolution logic in the object writer that the IR lacks.
- **Using `roxmltree` as the semantic model.** `roxmltree` knows XML, not XAML: it has no `using:`, no `mc:Ignorable`, no property-element/content-property/attached-property rules. Keep the XAML semantics in `uno-xaml`.
- **Resolving `ThemeResource` once at load** (PITFALLS Pitfall 2). Use `uno-styling`'s live `set_theme_resource`.
- **A second `Application` type** (D-12) or a second `HostServices` contract (D-07; Phase 5 owns ABI-05).
- **`todo!()`/`unimplemented!()` for unsupported members** (PITFALLS Pitfall 1/18). They return `UNO_ERR_NOT_SUPPORTED` (D-08).
- **Failing the whole corpus parse on an unknown deferred-v2 type.** Unknowns go to the ranked report; the baseline allowlist gates only *new* unknowns and stale entries (D-04).
- **Embedding `themeresources.xaml` as if it were hand-authored source.** It is a merge artifact of `Resources/**`; note that in the vendored README.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| XML tokenizing, entities, namespaces, line/column positions | A hand-written XML scanner (unless the owner refuses `roxmltree`) | `roxmltree` 0.21.3 (`positions` feature) | Edge cases (entities, CDATA, comments, duplicate attributes, CRLF) are already solved; the scanner is not the fidelity differentiator — the XAML layer above it is. |
| Resource lookup order, theme dictionaries, lazy `x:Shared` | A loader-side dictionary resolver | `uno_styling::resource_dictionary` + `resource_resolver` + `theme_resource` | Phase 4 already implements WinUI's lookup order and live theme re-resolution. |
| Template instantiation / namescope / `TemplateBinding` | A loader-side template engine | `TemplateFactory` + `TemplateContext` + `uno_props::namescope` | D-10: loader and compiler must produce the same recipe. |
| VSM state application | A loader-side state runner | `VisualStateManager::go_to_state` | Phase 4 implements setters at animation precedence, transitions, triggers, strict diagnostics. |
| Binding expression evaluation | A loader-side binder | `uno_binding::{Binding, BindingExpression, RelativeSource, BindingOperations}` | BIND-01/02/04 done. |
| `ms-appx:///` path safety and DPI scale candidates | A second URI resolver | `uno_imaging::ms_appx::{resolve, scale_candidates}` + `AssetLoader` | Traversal/backslash/drive/UNC rejection is already tested. |
| Type/property metadata and activation | A loader-side type table | `uno_meta::{metadata_api, dynamic_metadata}` + `uno_element::activation` | OBJM-01 dynamic types are already there; ABI-04 extends the same registry. |
| Generational handles and panic guarding at the C boundary | New handle/guard code | `uno_capi::{handles, guard, status}` | Existing process-wide slotmap, wrong-thread checks, release queue. |
| C harness build/link/run | A new build script | `tools/xtask/src/capi.rs` (`capi-harness` pattern) | Already finds the compiler, links `native-static-libs`, runs on Windows+Linux CI. |
| `ids.lock` / fingerprint / header generation | Hand-editing `uno.h` or `generated.rs` | `cargo run -p api-gen -- generate` + `check` | Append-only IDs, fingerprint, drift check in CI. |
| XAML diagnostics sink | A parallel diagnostics system | `uno_props::diagnostics` (extend `DiagnosticKind` or add a parse-error list alongside it) | D-11: same host-set strict flag. |

## Common Pitfalls

### Pitfall 1: `Button` is asserted `not_activatable` in the existing C harness
**What goes wrong:** Plan 06-09 needs a templated `Button` end to end and the readiness gate needs `Click`; `tests/c/capi_harness.c` currently asserts `uno_create_by_name("Microsoft.UI.Xaml.Controls.Button") == UNO_ERR_NOT_ACTIVATABLE` and `uno-element`'s `VTABLES` has no `Button` vtable.
**Why it happens:** Phase 2's harness pinned the state of the model before controls existed.
**How to avoid:** Add the minimal `Button`/`ButtonBase` (and `ContentControl` exists) in Phase 6, and update that harness assertion (or replace it with a different still-not-activatable type such as a Tier 2 control) in the same plan. Grep `tests/c/capi_harness.c` for `not_activatable`.
**Warning signs:** CI `capi` job fails on `FAIL not_activatable` after Button lands.

### Pitfall 2: Fluent corpus semantics live in `themeresources.xaml` but source lives in `Resources/**`
**What goes wrong:** A build script that walks only `Resources/**` misses the merged dictionary the theme URL points at; one that walks only `themeresources.xaml` loses per-control files Phase 9 needs and duplicates keys.
**Why it happens:** `FluentMerge.targets` merges `Resources/**/*.xaml` into `themeresources.xaml` at build time; the checked-out file exists and looks like source.
**How to avoid:** Vendor all 115 files as-is; have the provider map `ms-appx:///Microsoft.UI.Xaml/Themes/themeresources.xaml` to the merged file and `ms-appx:///Uno.UI.FluentTheme/Resources/...` to the per-control files (D-03's path table). Document the merge in the corpus README.
**Warning signs:** Duplicate key warnings or missing `DefaultButtonStyle` in the parsed corpus.

### Pitfall 3: `x:DeferLoadStrategy` / `x:Load` placeholders leak into the visual tree
**What goes wrong:** `VisualTreeHelper` walks and hit testing see `ElementStub` nodes; `FindName` returns the stub instead of the real element.
**Why it happens:** Uno inserts the stub as a tree node and skips it in `VisualTreeHelper` (`UIElement.mux.cs:1135`), and `ElementStub::EnterImpl`/`LeaveImpl` are suppressed so entering the tree does not materialize.
**How to avoid:** Implement `ElementStub` as a `FrameworkElement` with the same enter/leave suppression and make `FindName`/`for_each_child`/visual-tree walkers skip or materialize it as Uno does; add a ported test for `FindName` realisation (TMPL-06).
**Warning signs:** Deferred elements appear in layout bounds or `GetChild` counts.

### Pitfall 4: Conditional XAML must resolve before schema resolution, not after
**What goes wrong:** A `win:`-prefixed attribute in an `mc:Ignorable="win"` namespace is looked up as a property and reported unknown, or a `contract7Present` namespace element is instantiated on a platform that should skip it.
**Why it happens:** `mc:Ignorable` is on the root element and read after child namespaces in a streaming parser (Uno's `XamlStringParser.TrackClrNamespaceDeclaration` defers validation for exactly this reason).
**How to avoid:** Two-pass per element: collect the root's `mc:Ignorable` and namespace declarations first (the IR can keep the whole document tree from `roxmltree`), then decide keep/skip per node before type resolution. Add corpus tests asserting the 5 FluentTheme conditional-namespace files parse with the expected branch.
**Warning signs:** Unknown-property reports for `win:*`/`contract*` names.

### Pitfall 5: `Application` model type lacks the Phase 6 surface
**What goes wrong:** `Application` in `uno-api.json` has only six properties (`Current`, `DebugSettings`, `FocusVisualKind`, `HighContrastAdjustment`, `RequestedTheme`, `Resources`); `Start`, `OnLaunched`, `UnhandledException`, `Exit` and `LoadComponent` are not in the model, and `ClassVTable` has no `on_launched` slot.
**How to avoid:** Extend `Application` through `overrides.json` `set_member` (or `add_type` if the extractor omitted it — it was added by `add_type` in 04-01) with methods/events/overridables per the WinUI IDL; add the `on_launched` slot to `ClassVTable` (and `EMPTY`). `api-gen generate` then updates `uno.h`/`generated.rs` and `ids.lock` (new names appended, existing IDs unchanged).
**Warning signs:** `api-gen check` drift or `port-status` reporting missing members for `Application`.

### Pitfall 6: APP-05 `Windows.*` types are not in XamlOM
**What goes wrong:** Expecting `Clipboard`/`DataPackage`/etc. to appear after regenerating from `xamlom.json`; the extractor only covers `Microsoft.UI.Xaml*`/`Microsoft.UI.Dispatching` plus referenced structs/enums.
**Why it happens:** `xamlom.json` has 946 types and none of the eight (verified).
**How to avoid:** Add each via `overrides.json` `add_type` with a non-empty `reason` citing the WinUI IDL at `14364e6c`; run `cargo run -p api-gen -- generate`; commit `api/model/uno-api.json`, `api/model/ids.lock`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h`. The `Windows.*` value types and enums the new types reference (`DataPackageOperation` exists; add `StandardDataFormats` etc. as needed) must also be added or referenced.
**Warning signs:** `api-gen` errors on unknown referenced types.

### Pitfall 7: `SourceLoadPhase6` is an explicit placeholder — replace it, don't leave it
**What goes wrong:** `ResourceDictionary::load_source` keeps returning `ResourceDictionaryError::SourceLoadPhase6`; `ThemeResource`/`ResourceDictionary` tests written for Phase 6 still pass against the placeholder.
**How to avoid:** In 06-04/06-07 make `load_source` call the loader (via the embedded provider), and remove/replace `SourceLoadPhase6`; check `uno-styling/tests/resource_dictionary.rs` for the placeholder assertion.
**Warning signs:** `grep -rn SourceLoadPhase6` still finds it after the loader lands.

### Pitfall 8: Host `HostServices` shape must not fork from Phase 5
**What goes wrong:** Phase 6 invents its own `HostServices` struct/vtable, and Phase 5's ABI-05 (`UnoHostServices`, `uno_host_services_install`, plan 05-02/05-08) adds a second one.
**Why it happens:** Phase 5 has not started as of this discussion (`ROADMAP` 05-02/05-08), so the Phase 5 shape is not in the tree yet.
**How to avoid:** Read `05-CONTEXT.md` and the 05-02/05-08 plans before planning 06-08; append the D-07 slots (`clipboard_get/set`, `launcher_launch_uri`, `application_data_root`, `display_information`) to the existing Phase 5 `HostServices` as append-only fields (the contract is explicitly append-only per D-07). If Phase 5 lands after 06-08 is planned, sequence 06-08 after 05-08 or land the slots in `uno-host` with a clear append-only note.
**Warning signs:** Two host-vtable types in `uno-host`.

### Pitfall 9: Strict diagnostics must fail CI without breaking the permissive runtime
**What goes wrong:** Making unresolved `Storyboard.TargetName`/`TemplateBinding`/`ThemeResource`/VSM state errors in the default path changes WinUI-faithful behaviour (WinUI is permissive) and breaks tests.
**How to avoid:** Follow D-06/D-11: `uno_props::diagnostics::set_strict(true)` only in the strict CI test/xtask path; permissive default records nothing. Add strict-mode corpus run that parses the whole Fluent corpus with strict on and asserts the expected diagnostics (or zero, if the corpus is clean) — the test that *defines* the strict CI check.
**Warning signs:** Strict flag on by default or read from env (the core must not read env/config for it — `diagnostics.rs` docs).

### Pitfall 10: `roxmltree` line/column and `themeresources.xaml` size
**What goes wrong:** `themeresources.xaml` is the largest single file in the corpus; parsing it for every test could make the suite slow or push `build.rs` output over compile-time/size limits if the table is generated badly.
**How to avoid:** Embed via `include_str!` in a generated table (not inline string literals in Rust source); parse lazily/once per thread with a cached IR (`OnceCell`/thread-local) for tests that need it; `cargo xtask size` keeps `hello` under budget (note `apps/hello` does not link the corpus until a plan adds it — re-measure per the size-budget rule in STATE.md).
**Warning signs:** `cargo test` time jumps or `cargo xtask size` over budget.

## Code Examples

### Source-positioned IR node (shape, `[ASSUMED]`)
```rust
// uno-xaml/src/node.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourcePos { pub file: u32, pub line: u32, pub column: u32 }

pub enum XamlNode {
    StartObject { type_index: Option<TypeIndex>, raw_name: String, pos: SourcePos },
    EndObject { pos: SourcePos },
    StartProperty { property: Option<PropertyIndex>, raw_name: String, pos: SourcePos },
    EndProperty { pos: SourcePos },
    Value { text: String, pos: SourcePos },
    Text { text: String, pos: SourcePos },
    Directive { kind: DirectiveKind, value: String, pos: SourcePos },
}
```
(Quoted from the design; not existing code. The IR is the contract both the runtime object writer and Phase 9's emitter consume.)

### Existing template recipe seam (`crates/uno-element/src/framework_template.rs`)
```rust
pub struct TemplateFactory {
    pub instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    pub ctx: Option<Rc<dyn Any>>,
}
```
The loader's `<ControlTemplate>` build produces `TemplateFactory::with_context(replay_ir, Rc::new(ir_subtree))`; `replay_ir` walks the IR against `TemplateContext::{register_name, template_bind, set_visual_state_groups}`.

### Existing C ABI status codes (`crates/uno-capi/src/status.rs:14-38`, verbatim)
```rust
pub const UNO_OK: i32 = 0;
pub const UNO_ERR_UNKNOWN_TYPE: i32 = -1;
pub const UNO_ERR_UNKNOWN_PROPERTY: i32 = -2;
pub const UNO_ERR_BUFFER_TOO_SMALL: i32 = -3;
pub const UNO_ERR_NULL_POINTER: i32 = -4;
pub const UNO_ERR_STALE_HANDLE: i32 = -5;
pub const UNO_ERR_PANIC: i32 = -6;
pub const UNO_ERR_WRONG_THREAD: i32 = -7;
pub const UNO_ERR_TYPE_MISMATCH: i32 = -8;
pub const UNO_ERR_NOT_ACTIVATABLE: i32 = -9;
pub const UNO_ERR_READ_ONLY: i32 = -10;
pub const UNO_ERR_INVALID_ARGUMENT: i32 = -11;
pub const UNO_ERR_NOT_INITIALIZED: i32 = -12;
```
`UNO_ERR_NOT_SUPPORTED` appends as `-13` (and `UNO_ERR_XAML_PARSE` next, if parse errors get their own code).

### Existing dynamic metadata (`crates/uno-meta/src/dynamic_metadata.rs`)
```rust
pub const DYNAMIC_BASE: u32 = 0x4000_0000;
pub fn register_type(name: &str, base: TypeIndex) -> Result<TypeIndex, MetaError>;
```
ABI-04 wraps `register_type`/`register_property` and `type_by_name`/`property_by_name` in `uno-capi` exports; `uno-element::activation::activate_type` already creates dynamic types by walking their base vtables.

### Existing C harness build (`tools/xtask/src/capi.rs:181-201`, verbatim compiler search)
```rust
fn find_compiler() -> Option<String> {
    if let Ok(cc) = std::env::var("CC")
        && !cc.trim().is_empty()
    {
        return Some(cc);
    }
    let mut candidates = vec!["cc".to_owned(), "clang".to_owned()];
    if cfg!(windows) {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            candidates.push(format!("{profile}\\LLVM\\LLVM\\bin\\clang.exe"));
        }
        candidates.push(r"C:\Program Files\LLVM\bin\clang.exe".to_owned());
    }
    candidates.into_iter().find(|candidate| {
        Command::new(candidate)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok()
    })
}
```

### Existing resource dictionary seam (`crates/uno-styling/src/resource_dictionary.rs:458-468`)
```rust
pub fn load_source(dictionary: &DependencyObject) -> Result<Value, ResourceDictionaryError> {
    if !Self::is_resource_dictionary(dictionary) {
        return Err(ResourceDictionaryError::NotAResourceDictionary);
    }
    if Self::source(dictionary).is_none() {
        return Err(ResourceDictionaryError::InvalidSource(
            "Source is not set".into(),
        ));
    }
    Err(ResourceDictionaryError::SourceLoadPhase6)
}
```
Phase 6 replaces the last line with a loader call; `SourceLoadPhase6` is removed.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Porting XAML by hand into Rust code | Runtime loader + IR shared with a build-time compiler | Phase 6 / Phase 9 | One front end, two backends (PITFALLS Pitfall 8); no divergence. |
| Compile-time `x:Name` fields / `InitializeComponent` | Deferred to Phase 9; Phase 6 uses runtime `x:Name` + namescope | Roadmap | XAML-05/06 close in Phase 9; Phase 6 must not pull them in. |
| Full `Uno.UWP` port | Minimal `Windows.*` subset with typed `NotSupported` | PITFALLS Pitfall 18, D-07/D-08 | Keeps APP-05 on the critical path small; `UNO_ERR_NOT_SUPPORTED` is the explicit boundary. |
| A separate `Themes` asset directory | Embedded corpus behind the `ms-appx:///` seam | D-01 | Tests/headless/Win32 resolve theme with no filesystem; Phase 9 swaps to per-control units. |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `roxmltree` 0.21.3 is the right tokenizer and should be added as a workspace dependency | Standard Stack | Owner may prefer a hand-written scanner; the IR/parser design is unaffected, only `scanner.rs` changes. |
| A2 | Proposed APP-05 member list per `Windows.*` class (D-07 says exact list is Claude's discretion) | Pattern 9 | Too broad: scope creep; too narrow: a success-criterion test calls a missing member. Confirm with owner/planning. |
| A3 | Conditional-XAML rule: `IsTypePresent` = type in API model; `IsApiContractPresent` = true for UniversalApiContract levels ≤ 12 | Pattern 2 | Wrong contract level could keep/skip the wrong branch in a corpus file; verify against WinUI `XamlPredicateService.cpp` and Uno `ApiInformation` during 06-03. |
| A4 | Content-property metadata is not in the API model (`TypeDef` has no `content_property` field) and needs a field or a static table | Pattern 1 | If a field already exists under another name in the extractor, no model change is needed; check `tools/xamlom-extract` first. |
| A5 | The readiness gate's foreign-class vtable can be process-lifetime (leaked) rather than making `ClassVTable` ref-counted | Pattern 10 | If the gate registers/unregisters classes dynamically, the arena leaks; acceptable for a process-lifetime ABI but confirm with owner. |
| A6 | A minimal `Button`/`ButtonBase` (click, `IsPointerOver`/`IsPressed`/`IsEnabled` → `GoToState`) is in scope for Phase 6 (plan 06-09/06-10), not deferred to Phase 8 | Pitfall 1, Summary | If the planner treats all Tier 2 controls as Phase 8, the templated-Button success criterion and C gate need a different minimal control; ROADMAP SC1/SC5 require it in Phase 6. |
| A7 | The embedded corpus provider should be synchronous for the loader (`&'static str`), with the async `AssetLoader` kept for images/fonts | Pattern 6/8 | If dictionary loading must be async to match `AssetLoader`, the loader API needs an async completion path (more complexity); tests would pump. |
| A8 | Uno.Themes @ `f4012e9c` and Uno.Toolkit @ `92fc3f65` are acceptable local sources for the Material AppBarButton / Themes / Toolkit corpus (not part of the two pinned read-only trees) | Corpus Sourcing | Pins/sha may need recording in `tracking/deviations` if cited in `//! Tests:` headers; verify owner accepts these SHAs. |
| A9 | The C readiness gate can share the existing `capi-harness` compiler/link logic (new xtask subcommand) | Pattern 10 | If the gate needs to link differently (e.g. separate cdylib), the xtask helper needs a parameter; low risk. |
| A10 | `x:Uid` property-suffix expansion follows Uno's `MarkupHelper` (`Uid.Property`) and `.resw` `<data name="..."><value>...</value></data>` | Pattern 8 | WinUI may expand a different suffix set; port from Uno's `UidManager`/`MarkupHelper` and verify with a fixture. |

## Open Questions (RESOLVED)

1. **Exact `Windows.*` member list and which members are `UNO_ERR_NOT_SUPPORTED` (D-08). — RESOLVED**
   - Answer: plan 06-08 Task 1 is a blocking `checkpoint:decision` that puts the proposed member table and unsupported list to the owner before implementation; the approved table is recorded in `api/sources/overrides.json` reasons and `tracking/deviations/0002-app05-unsupported-members.md`, and the Rust (`crates/uno-capi/tests/capi.rs`) and C tests iterate the same list (06-08 Task 3).

2. **Where the corpus lives and which files are vendored (D-02/D-03). — RESOLVED**
   - Answer: 06-09 vendors the 115 Fluent files from `X:/src/uno/src/Uno.UI.FluentTheme` (D-02) plus the single Material `AppBarButton.xaml` from `X:/src/uno.themes` at `f4012e9c`; the Toolkit corpus stays deferred (CONTEXT Deferred Ideas, Phase 8-9). The 127 Themes / 49 Toolkit vs 115 Fluent + 1 Material count reconciliation is recorded in `crates/uno-theme-fluent/corpus/README.md` and `tracking/deviations/0003-fluent-corpus-provenance.md` (06-09 Task 1).

3. **Content-property metadata source. — RESOLVED**
   - Answer: 06-01 Task 2 adds `content_property: Option<String>` to `TypeDef` in `tools/api-gen`, an overrides op to set it, the generated `content_property(TypeIndex)` accessor in `crates/uno-meta/src/generated.rs`, and populates it from XamlOM where present plus `api/sources/overrides.json` for the corpus types; 06-04's type registry reads that accessor.

4. **Phase 5 ordering dependency. — RESOLVED**
   - Answer: 06-08 Task 2 reads `05-CONTEXT.md` and appends the D-07 slots to the existing Phase 5 `HostServices`/`UnoHostServices` shape rather than forking it (adaptation recorded in the SUMMARY and `tracking/deviations`, Pitfall 8); 06-09 Task 3 drives hover/press/focus from the Phase 5 pointer/focus state that exists at execution time.

5. **`roxmltree` dependency approval (D-15). — RESOLVED**
   - Answer: 06-01 Task 1 is a blocking `checkpoint:decision` (D-15) that approves `roxmltree = "=0.21.3"` or requires the hand-written scanner; the choice is confined to `crates/uno-xaml/src/scanner.rs` and no later task depends on which was picked.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable | Build/test | ✓ | 1.100.1 (`rustc 1.100.1 (20ddd0171 2026-11-25)`) | — |
| Cargo | Build/test | ✓ | 1.100.1 | — |
| C compiler (clang) | C readiness gate (`cargo xtask capi-harness` pattern) | ✓ | clang 23.1.7 at `/c/Users/SteveBilogan/LLVM/LLVM/bin/clang` | `find_compiler` also tries `$CC`, `cc`, `%USERPROFILE%\LLVM\LLVM\bin\clang.exe`, `C:\Program Files\LLVM\bin\clang.exe` |
| `cbindgen` | `cargo xtask capi-header-check` | ✗ (not on PATH this session) | — | `cargo install cbindgen --version 0.29.4 --locked` (CI `capi` job installs it) |
| Upstream Uno clone | Corpus sourcing / port-status `--capture` | ✓ | `X:/src/uno` @ `2644c82a6f` | checked-in corpus + tracking files; CI never reads clones |
| Upstream WinUI clone | Reference / deviations | ✓ | `X:/src/microsoft-ui-xaml` @ `14364e6c` | — |
| Uno.Themes clone | Material `AppBarButton.xaml` | ✓ | `X:/src/uno.themes` @ `f4012e9c8f51b1c70c6e55d7e24e39a6f45e7e34` (2026-12-04) | `X:/src/themes2`, `X:/src/clone/Uno.Themes` |
| Uno.Toolkit clone | Toolkit corpus (deferred) | ✓ | `X:/src/uno.toolkit.ui` @ `92fc3f65a893ebf844ad5ebd77307c03a1b556be` (2026-10-12) | — |
| `gsd_run` | Research seam (`package-legitimacy check`, etc.) | ✗ | — | Not present at `C:\Users\steve\.claude-personal\gsd-core\bin\` this session; registry facts checked directly |

**Missing dependencies with no fallback:** none (clang present for the C gate; `cbindgen` installable as in CI).
**Missing dependencies with fallback:** `cbindgen` (install command above); `gsd_run` (direct registry checks used).

## Validation Architecture

Nyquist validation is enabled (`workflow.nyquist_validation` not set to false; verified from CONTEXT/config instructions — re-read `.planning/config.json` at plan time).

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust `cargo test` (workspace); C harness compiled by `cargo xtask capi-harness` (no C test framework — `check(name, ok)` prints `ok`/`FAIL` and exits non-zero) |
| Config file | `Cargo.toml` (`[workspace]`), `crates/uno-capi/cbindgen.toml`, `tools/xtask/src/*.rs` |
| Quick run command | `cargo test -p uno-xaml` / `cargo test -p uno-styling` / `cargo test -p uno-capi` (per plan); `cargo xtask capi-harness` |
| Full suite command | `cargo test --workspace --no-fail-fast` (CI runs this and feeds the log to `cargo xtask port-status --check --test-log target/test.log`) |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| XAML-01 | Parser produces typed object graph from real markup: property elements, content properties, implicit collections, `xmlns`/`using:`, `x:` directives | unit + corpus | `cargo test -p uno-xaml` | ❌ Wave 0 (new crate) |
| XAML-02 | Markup extensions: StaticResource, ThemeResource, Binding, TemplateBinding, RelativeSource, x:Null, x:Type, custom MarkupExtension | unit + integration | `cargo test -p uno-xaml` | ❌ Wave 0 |
| XAML-03 | Conditional XAML: `mc:Ignorable`, contract/platform prefixes resolved before graph building | unit + corpus | `cargo test -p uno-xaml` | ❌ Wave 0 |
| XAML-04 | `XamlReader.Load`, `Application.LoadComponent`, dictionary from URI/string, type registry | integration | `cargo test -p uno-xaml -p uno-styling` | ❌ Wave 0 |
| XAML-07 | Parse error reports file, line, column; strict mode turns unresolved target/key/state into failing CI | unit + xtask | `cargo test -p uno-xaml` + `cargo xtask xaml-strict` | ❌ Wave 0 |
| RES-06 | Fluent corpus parses; `generic.xaml`/`*_themeresources.xaml` register; ranked unknowns report gated by baseline | xtask gate + tests | `cargo xtask corpus-unknowns --check` + `cargo test -p uno-theme-fluent` | ❌ Wave 0 |
| RES-07 | `ms-appx:///` embedded corpus, `ms-resource:`, `x:Uid`/`.resw`, asset qualifiers, embedded fonts | unit + integration | `cargo test -p uno-xaml -p uno-imaging` | ❌ Wave 0 |
| TMPL-06 | `x:Load`/`x:DeferLoadStrategy`/`ElementStub`, `FindName` realisation | integration | `cargo test -p uno-element -p uno-xaml` | ❌ Wave 0 |
| APP-01 | `Application` subclass `OnLaunched`, Window lifecycle, `UnhandledException` | integration (headless + Win32) | `cargo test -p uno-styling -p uno-element` | ❌ Wave 0 |
| APP-05 | Clipboard/DataPackage/UISettings/DisplayInformation/Launcher/ApplicationData/StorageFile/ResourceLoader callable; unsupported → `UNO_ERR_NOT_SUPPORTED` | unit + C harness | `cargo test -p uno-appmodel` + `cargo xtask capi-harness` | ❌ Wave 0 |
| ABI-02 | Foreign subclass of Control with measure/arrange/template/property-changed callbacks | C harness | `cargo xtask capi-readiness-gate` | ❌ Wave 0 |
| ABI-04 | Metadata provider: property lookup by name, `x:Type` resolution, activation for host types | C harness + Rust | `cargo xtask capi-readiness-gate` + `cargo test -p uno-meta` | ❌ Wave 0 |

### Sampling Rate
- **Per task commit:** the affected crate's `cargo test -p <crate>` + `cargo clippy --workspace --all-targets -- -D warnings` + `cargo xtask stub-gate`.
- **Per wave merge:** `cargo test --workspace --no-fail-fast`; `cargo xtask port-status --check`; `cargo run -p api-gen -- check` (when the model changes); `cargo xtask capi-header-check` + `cargo xtask capi-harness` (when `uno-capi` changes); `cargo xtask corpus-unknowns --check` (once the gate exists).
- **Phase gate:** full suite green, `cargo xtask size` within budget, `cargo xtask image-diff --all` unchanged, strict-XAML-diagnostics check green, C readiness gate green before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] `crates/uno-xaml/` crate scaffold + first parser tests (XAML-01/02/03)
- [ ] `crates/uno-theme-fluent/` (or corpus dir + `build.rs`) and the vendored corpus README/provenance
- [ ] `tools/xtask/src/corpus_unknowns.rs` + `tracking/xaml-unknowns-baseline.txt` (D-04)
- [ ] strict-XAML-diagnostics test/xtask check (XAML-07)
- [ ] `tests/c/readiness_gate.c` + xtask subcommand + `ci.yml` `capi` job step (ABI-02/04)
- [ ] `tests/c/capi_harness.c` Button `not_activatable` assertion update (Pitfall 1)
- [ ] `crates/uno-appmodel/` (or module) for APP-05 + its test module
- [ ] `api/sources/overrides.json` additions for APP-05 types and `Application` methods/events/overridables + `api-gen generate`
- [ ] Existing test infra covers: `uno-styling/tests/*`, `uno-element/tests/*`, `uno-binding/tests/*`, `uno-meta/tests/*`, `uno-capi/tests/*`, headless goldens — reuse these patterns (`support::TestRoot`, `tests/c/capi_harness.c`).

## Security Domain

`security_enforcement` is not set to false (absent = enabled). Phase 6's attack surface is **untrusted XAML/XML/resw input** and the **C ABI boundary**.

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | yes (path confinement) | `uno-imaging::ms_appx::resolve` rejects `..`, backslash, drive letters, UNC, non-empty host, control chars; headless `read_package_file` canonicalizes and refuses paths leaving the root (`headless_host.rs:79-96`). Keep the same confinement for `.resw` and embedded-provider lookups; never accept a `ms-appx:///` path that escapes the package root. |
| V5 Input Validation | yes | `roxmltree`/XAML parser must reject malformed XML with `XamlParseException` (file:line:col), never panic; bound parser recursion (deep nesting) and unknown-report sizes; validate UTF-8 across the C ABI (`read_utf8` already does); reject oversized/NaN values in converters; `PackagePath` is the only path type handed to a provider. |
| V6 Cryptography | no | — |
| (memory safety at FFI) | yes | `#![forbid(unsafe_code)]` everywhere except `uno-base`/`uno-capi`/FFI/host crates; every `extern "C"` export wrapped in `guard` (catches panics → `UNO_ERR_PANIC`); no unwind across the boundary; no borrow held across callbacks (re-entry rule); handles are generational and thread-checked (`handles.rs`); `capi` job compiles C with `-Wall -Werror` and Miri runs on `uno-base`. |

### Known Threat Patterns for XAML/C-ABI stack

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Path traversal via `ms-appx:///../..` or percent-encoded `..` in dictionary `Source`/font/image URIs | Tampering | `ms_appx::resolve` `ResolveError::{Traversal, Backslash, DriveLetter, UncPath, ControlCharacter}`; host canonicalize + `starts_with(root)` check. |
| XML entity expansion / "billion laughs" / external entities | Denial of Service | `roxmltree` does not resolve external entities and has no DTD entity expansion; still cap input size and recursion depth; reject DOCTYPE/entity declarations in the scanner. |
| Malformed XAML causing panic or unwind into C | Tampering / DoS | `Result`-returning parser; `guard` at every export; `catch_unwind`; no `unwrap` on untrusted input. |
| Re-entrant C callbacks mutating core state mid-iteration | Tampering | Copy state out of `RefCell` before calling out; re-read after; the `property_changed_trampoline` pattern. |
| Foreign callback holding a stale handle | Spoofing | Generational `u64` handles; `UNO_ERR_STALE_HANDLE`; foreign-state release-once; per-UI-thread handle tables. |
| `UNO_ERR_NOT_SUPPORTED` path leaking a panic/generic error | Information disclosure | Every listed member returns `-13` with `uno_last_error` naming `type.member`; table-driven test asserts it. |
| `x:Uid`/`.resw` loading arbitrary files outside the package | Tampering | `.resw` resolved through the package provider / package root only, never an arbitrary filesystem path. |

## Sources

### Primary (HIGH confidence — read this session)
- `X:/src/uno-rust/.planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-CONTEXT.md`, `.planning/REQUIREMENTS.md`, `.planning/STATE.md`, `.planning/ROADMAP.md` — decisions, requirements, phase plan.
- `X:/src/uno-rust/.planning/research/ARCHITECTURE.md` §5.1/§5.2/§6/§7/§7.4/§7.8, `PITFALLS.md` Pitfalls 2/8/9/18/25, `STACK.md` (roxmltree line 137).
- Existing code: `crates/uno-styling/src/{application,resource_dictionary,default_styles,resource_resolver,theme_resource,framework_theming}.rs`; `crates/uno-element/src/{framework_template,control_template,data_template,control,visual_state_manager,content_control,activation,xaml_root,content_root,framework_element}.rs`; `crates/uno-binding/src/*`; `crates/uno-props/src/{class_vtable,diagnostics,theming}.rs` + `namescope/*`; `crates/uno-meta/src/{metadata_api,dynamic_metadata,generated}.rs`; `crates/uno-imaging/src/{ms_appx,asset_loader}.rs`; `crates/uno-host/src/lib.rs`; `crates/uno-host-headless/src/headless_host.rs`; `crates/uno-capi/src/{lib,exports,handles,status}.rs` + `cbindgen.toml`; `tools/xtask/src/{main,capi,port_status}.rs`; `tools/api-gen/src/lib.rs`; `tests/c/{capi_harness,header_smoke}.c`; `Cargo.toml`; `.github/workflows/ci.yml`; `api/sources/{SOURCES.md,overrides.json,xamlom.json}`; `api/model/{uno-api.json,ids.lock}`; `bindings/c/{uno.h,uno_generic.h}`; `tracking/{README.md,deviations/README.md}`; `tracking/upstream-tests/**/*.json`.
- Upstream Uno (`X:/src/uno` @ `2644c82a6f`): `src/Uno.UI.FluentTheme/**` (115 files, 58,248 lines, feature counts measured), `FluentMerge.targets`, `XamlControlsResources.cs`; `src/Uno.UI/UI/Xaml/Application.cs`; `src/Uno.UI/UI/Xaml/Window/Window.cs`; `src/Uno.UI/UI/Xaml/ElementStub.cs`; `src/Uno.UI/UI/Xaml/FrameworkTemplate.cs`; `src/Uno.UI/UI/Xaml/Markup/XamlReader.cs` + `Markup/Reader/*.cs`; `src/Uno.UI/Helpers/MarkupHelper.cs`; `src/Uno.WinRT/ApplicationModel/DataTransfer/{Clipboard,DataPackage}.cs` + `.skia.cs`; `src/Uno.WinRT/ApplicationModel/Resources/ResourceLoader*.cs`; `src/Uno.WinRT/Storage/ApplicationData.cs` + `.skia.cs`; `src/Uno.WinRT/Graphics/Display/DisplayInformation.cs` + `.skia.cs`; `src/Uno.WinRT/Globalization/ApplicationLanguages.cs`; `src/Uno.WinRT/System/Launcher.cs`; `src/Uno.WinRT/UI/ViewManagement/UISettings.cs`.
- Upstream WinUI (`X:/src/microsoft-ui-xaml` @ `14364e6c`): `src/dxaml/xcp/dxaml/themes/generic.xaml` (23,820 lines); `src/controls/dev/CommonStyles/` (40 `*_themeresources.xaml` incl. `AppBarButton_themeresources.xaml`); `src/dxaml/xcp/core/Parser/*` (MeScanner 533, XamlScanner 1118, XamlPullParser 1253, ObjectWriter 2413, ParserErrorService 196, XamlParserContext 97, XamlTextReader 207, MePullParser 482, XamlPredicateService 258); `src/dxaml/xcp/dxaml/lib/{XamlReader.cpp (110), FrameworkApplication_Partial.cpp (1339), Window_Partial.cpp}`; `src/dxaml/xcp/components/deferral/*`.
- Upstream Uno.Themes (`X:/src/uno.themes` @ `f4012e9c`): `src/library/Uno.Material/Styles/Controls/v2/AppBarButton.xaml` (parts `Root`, `AppBarButtonInnerBorder`, `ContentRoot`, `ContentViewbox`, `IconPresenter`, `ContentPresenter`; states `Normal`, `PointerOver`, `Pressed`, `Disabled`); 134 library XAML files, feature counts measured.
- Upstream Uno.Toolkit (`X:/src/uno.toolkit.ui` @ `92fc3f65`): 33 library + 16 UI = 49 XAML files, feature counts measured.
- crates.io API (direct, 2026-12-17): `roxmltree` 0.21.3 metadata.
- `cargo tree --workspace --all-targets -i roxmltree`, `git ls-files`, `which clang`, `rustc --version`.

### Secondary (MEDIUM confidence)
- `.planning/research/SUMMARY.md`, `FEATURES.md` (not re-read in full this session; consulted via CONTEXT citations).
- Uno docs / WinUI docs not fetched this session; semantics taken from the pinned local sources.

### Tertiary (LOW confidence)
- Proposed IR node shape, content-property storage, conditional-XAML contract-level rule, exact APP-05 member list, and foreign-vtable lifetime are `[ASSUMED]` design choices recorded in the Assumptions Log.

## Metadata

**Confidence breakdown:**
- Existing seams / upstream structure / corpus inventory: HIGH — every path, count and code reference above was read or measured this session; discrete values are quoted verbatim with file:line where cited.
- Loader/IR design and crate layout: MEDIUM — grounded in WinUI/Uno file structure and ARCHITECTURE.md, but not yet built; IR shape is `[ASSUMED]`.
- APP-05 member list, `UNO_ERR_NOT_SUPPORTED` marking mechanism, conditional-XAML contract rule: MEDIUM-LOW — reasoned from Uno sources; need owner/planning confirmation.
- Package legitimacy: MEDIUM — crates.io API checked directly; the `gsd_run` seam was unavailable this session.

**Research date:** 2026-12-17
**Valid until:** 2027-01-16 (30 days for stable upstream pins; re-check `roxmltree` and Phase 5 ABI-05 shape before planning 06-08/06-10).

## RESEARCH COMPLETE

Phase 6 research is complete. The planner can create PLAN.md files for 06-01..06-10. Open items needing owner/planning confirmation before locking: `roxmltree` dependency approval (D-15), the APP-05 member list and unsupported-member marks (D-08), the Phase 5 `HostServices` shape (ABI-05), and the corpus vendoring choice (115 Fluent files + single Material `AppBarButton.xaml`).

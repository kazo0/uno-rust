# Phase 6: XAML Loader, Fluent Theme and Readiness Gate - Context

**Gathered:** 2026-12-17
**Status:** Ready for planning

<domain>
## Phase Boundary

Real WinUI XAML (the Fluent `generic.xaml` and the Themes templates) loads at runtime into the Rust object model, a templated Button reacts to input, an `Application` launches, and the C ABI proves it can host a foreign subclass before the control wave starts.

Scope is fixed by ROADMAP.md §Phase 6: XAML-01, XAML-02, XAML-03, XAML-04, XAML-07, RES-06, RES-07, TMPL-06, APP-01, APP-05, ABI-02, ABI-04, across plans 06-01..06-10. The build-time XAML compiler, `x:Bind` and by-use theme linking (Phase 9), the control passes with automation peers (Phases 7-8), the WASM host (Phase 10) and the C# projection (milestone two) are out of scope. Phase 6 depends on Phases 4 and 5; Phase 4 is still executing (04-12..04-14 open) and Phase 5 has not started as of this discussion.

</domain>

<decisions>
## Implementation Decisions

### Theme corpus delivery
- **D-01:** **The Fluent theme XAML is embedded in the binary.** Tests, the headless host and the Win32 app all resolve `generic.xaml` and the `*_themeresources.xaml` files without an asset directory. Phase 9's by-use theme linking replaces this with per-control units. — **Reversibility:** reversible — delivery sits behind the `ms-appx:///` resolver seam; swapping to host asset files changes the provider, not the loader.
- **D-02:** **The shipped corpus is Uno's `src/Uno.UI.FluentTheme`** (115 XAML files, split per control across `Priority01`/`Priority02`/`PriorityDefault`/`PriorityOverlay`, with `themeresources.xaml` and `XamlControlsResources.cs`). It is the exact corpus Uno's Fluent theme uses and the one the tracker's `awaiting:phase6:fluent-theme-resources` entry refers to. WinUI's own `src/dxaml/xcp/dxaml/themes/generic.xaml` and `src/controls/dev/CommonStyles/*_themeresources.xaml` at `14364e6c` are the reference when semantics disagree. — **Reversibility:** costly — the template-contract suite and the unknowns baseline allowlist are keyed to this corpus; switching later re-baselines both.
- **D-03:** **A build script embeds the corpus as a generated static table.** It walks the vendored Themes directory, embeds each file as `&'static str` and generates a path→content table; the asset loader resolves `ms-appx:///Uno.UI.FluentTheme/Resources/...` through it. New corpus files are picked up automatically and the corpus list is data, not code. — **Reversibility:** reversible — internal build-script detail.
- **D-04:** **The unknowns report is gated by a checked-in baseline allowlist.** `xtask` parses the corpus and writes a ranked report (occurrence count, kind, name, first file:line); a checked-in baseline file lists the allowed deferred-v2 names. CI fails if a new unknown appears or a baseline entry goes stale (same pattern as the stub gate and port tracker). — **Reversibility:** reversible — baseline file and gate are regenerable.

### Application lifecycle and Windows.* subset
- **D-05:** **Application launch follows WinUI's subclass shape.** The app supplies an `Application` subclass — a Rust vtable in tests, a foreign class over the C ABI for the readiness gate — whose `OnLaunched` runs when the framework starts the app; `Application.Start` creates the app object and then the Window. One launch path serves Rust tests, the Win32 host and the C readiness gate. — **Reversibility:** costly — the subclass/`OnLaunched` path is the ABI contract the C readiness gate and the milestone-two projection build on; changing it changes the host callback surface.
- **D-06:** **The core owns `Window`; each host adapts it.** `Application` creates and owns the `Window` (title, content, `Activate`, `Closed`, size events) and the Win32 host binds it to the winit `HWND` while the headless host binds it to a `ContentRoot` on the fake clock. `XamlRoot` has a single owner in the core. — **Reversibility:** costly — `XamlRoot` lifecycle and `Window` events thread through both host crates and any later multi-window support.
- **D-07:** **The core owns `Windows.*` data and logic; the host supplies only OS side effects.** Core: `DataPackage`, the Clipboard buffer, `ResourceLoader` over `.resw`, `ApplicationData` path rules, `UISettings` reads from the Phase 4 system-settings provider. Host, through append-only `HostServices` slots: OS clipboard get/set, `Launcher.LaunchUri`, the `ApplicationData` root directory, `DisplayInformation` raw size/scale. Headless uses in-memory/fake defaults so every member is callable in tests. — **Reversibility:** costly — the `HostServices` vtable is an append-only published ABI, and the split decides which members headless tests can exercise.
- **D-08:** **Unsupported members return a distinct `UNO_ERR_NOT_SUPPORTED` status.** A matching Rust error variant, the API model/overrides marking which members are unsupported, `uno_last_error` naming `type.member`, and a test asserting every listed member returns that code rather than a panic or generic failure. — **Reversibility:** costly — the status code enters the generated C header and the milestone-two projection's error mapping.

### Carried forward (not re-decided)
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

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table.
- `.planning/REQUIREMENTS.md` — XAML-01..04, XAML-07, RES-06/07, TMPL-06, APP-01, APP-05, ABI-02, ABI-04; XAML-06 closes in Phase 9; out-of-scope table.
- `.planning/ROADMAP.md` §Phase 6 — goal, five success criteria, plans 06-01..06-10; cross-cutting gates at the top.
- `.planning/STATE.md` — Blockers/Concerns (Phase 6 unknown-corpus gate note).

### Prior decisions and evidence
- `.planning/phases/04-styling-templating-animation-and-binding/04-CONTEXT.md` — D-01a (`Application`), D-02 (system-settings provider), D-03 (`BindableObject`), D-05 (`TemplateFactory`), D-06 (diagnostics sink/strict flag).
- `.planning/phases/05-input-focus-gestures-and-popups/05-CONTEXT.md` — D-09/D-10 (popup scope, in-window), D-16..D-20 (carried-forward rules).
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-CONTEXT.md` — D-02 (WinUI wins), D-13/D-22 (API model `add_type`).
- `.planning/phases/02-object-model-and-api-model/02-CONTEXT.md` — D-13 (WinUI pin), D-15 (ARCHITECTURE day-one rules).
- `.planning/phases/01-spikes-baseline-and-tooling/01-CONTEXT.md` — D-11 (Uno pixels as reference), D-12 (tolerance policy), D-13/D-15 (dependency approval).
- `docs/adr/0003-object-storage.md` — storage design; no borrow across callouts.
- `tracking/upstream-tests/README.md` — disposition rules; the 99 `awaiting:phase6:*` entries (96 `xaml`, 1 `fluent-theme-resources`, 1 `ms-appdata`, 1 `xaml-binding-in-animation-to`, 1 `xaml-binding-in-visual-state-setter`) are this phase's work queue.
- `api/sources/SOURCES.md`, `api/sources/overrides.json` — how types not in XamlOM are added.

### Research
- `.planning/research/ARCHITECTURE.md` §5.1 (resource lookup order), §5.2 (Style/templates/TemplateFactory), §6 (host boundary and pump), §7 (C ABI seam), §7.4 (foreign classes), §7.8 (projection-readiness gate), Pattern 4 (programmatic first, markup second).
- `.planning/research/PITFALLS.md` — Pitfall 2 (templates parse but never change state; make diagnostics loud), Pitfall 6 (borrow panics), Pitfall 13 (deviation logging), Pitfall 9 (size features).
- `.planning/research/STACK.md` — approved crates (`roxmltree` 0.21.3 for XAML parsing with source positions), "What NOT to use".

### Local upstream sources (read-only)
- `X:\src\uno` @ `2644c82a6f` — `src/Uno.UI.FluentTheme/` (115 XAML files, `Resources/Priority01|Priority02|PriorityDefault|PriorityOverlay`, `themeresources.xaml`, `XamlControlsResources.cs`) — the shipped corpus (D-02); `src/Uno.UI/UI/Xaml/Application.cs`, `UI/Xaml/Markup/Reader/XamlReader.cs` and the `XamlReader`/`XamlObject` generated parser, `UI/Xaml/ResourceDictionary.cs`, `UI/Xaml/ApplicationData`, `Uno.UWP/ApplicationModel/DataTransfer/`, `Uno.UWP/Storage/`, `Uno.UWP/Globalization/ApplicationLanguages.cs`; `Uno.UI.UnitTests`/`Uno.UI.RuntimeTests` for the `awaiting:phase6:*` tests.
- `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` — `src/dxaml/xcp/dxaml/themes/generic.xaml` (reference theme), `src/controls/dev/CommonStyles/*_themeresources.xaml`, `src/dxaml/xcp/components/markup`, `src/dxaml/xcp/core/core/elements/` (Application/Window), `src/dxaml/xcp/dxaml/lib/Application_Partial.cpp`, `Window_Partial.cpp`, `src/dxaml/xcp/core/dll/xmlreader.cpp` / `XamlParser` (parse diagnostics with line/column).

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/uno-styling/src/application.rs` — minimal `Application` (`current`, `resources`, `requested_theme`, `debug_settings`, `existing`); Phase 6 extends it with `OnLaunched`, Window lifecycle and `UnhandledException`.
- `crates/uno-styling/src/resource_dictionary.rs` — `ResourceDictionary::set_source`/`load_source` already exist and await a loader; `ResourceKey`, merged/theme dictionaries and `LazyContext` are in place.
- `crates/uno-styling/src/theme_resource.rs` — `ThemeResourceRef`, `set_theme_resource`, `static_resource`; XAML `ThemeResource`/`StaticResource` markup extensions resolve through these.
- `crates/uno-styling/src/default_styles.rs` — `framework_generic()`, `register_library_generic`, `get_built_in_style_for_key`; the Fluent corpus registers through this.
- `crates/uno-binding/` — `binding.rs`, `binding_expression.rs`, `binding_operations.rs`, `relative_source.rs`, `property_path_parser.rs`; the `{Binding}`/`RelativeSource` markup extensions and the foreign adapter build on these.
- `crates/uno-props/src/theming.rs` — effective theme walk and listeners; used by `ThemeResource` re-resolution and `ActualThemeChanged`.
- `crates/uno-element/src/namescope/` — `NameScopeTable`, `TemplateNameScope`, `TemplateNameScopeTable`; `x:Name` and `x:Load` `FindName` realisation register here.
- `crates/uno-host/src/lib.rs` — `HostCallbacks { wake, request_frame }`, `Dispatcher`, `Poster`; APP-05's OS side-effect slots append to `HostServices` here (Phase 4/5 additions are append-only too).
- `crates/uno-host-headless/src/headless_host.rs` — `HeadlessHost` (`set_content`, `run_until_idle`, `pixels`); the fake defaults for Clipboard/ApplicationData/DisplayInformation and the headless `Window` binding land here.
- `crates/uno-host-win32/src/host.rs` — winit `ApplicationHandler`; binds the core `Window` to the HWND and supplies Win32 side effects.
- `crates/uno-capi/src/exports.rs` + `handles.rs` + `status.rs` — `uno_init`/`uno_pump`, value setters/getters and the status enum; `UNO_ERR_NOT_SUPPORTED`, host-type registration and the metadata provider exports land here.
- `crates/uno-meta/src/metadata_api.rs` — name/property lookup by `TypeIndex`/`PropertyIndex`; the loader's type registry and the ABI-04 metadata provider extend it.
- `crates/uno-imaging/` and `crates/uno-gfx-skia/` — `ms-appx:///` asset loading from Phase 3 (`03-10`); the embedded corpus provider plugs in beside the disk loader.
- `tools/xtask` — CI gates (stub gate, port tracker, size budget, image diff); the corpus unknown-report gate joins here.

### Established Patterns
- One upstream file maps to one Rust file with a header citing upstream files and SHA. The port tracker and stub gate are CI gates; `todo!()`, `unimplemented!()` and unwaived `#[ignore]` are rejected.
- A ported test counts only if it exists, asserts something and passes in the same run.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi`, the FFI and host crates.
- No `RefCell` borrow is held across a callback; validation runs in `ClassVTable::validate_set`.
- Generated outputs are checked in and drift-checked (`api-gen check`); new public types get append-only `ids.lock` IDs.
- Core is single-threaded, pump-driven, never reads the clock, never spawns a thread.
- Callbacks are `extern "C"` function pointers plus a context pointer, never stored closures; no per-type startup registration.

### Integration Points
- `api/model/uno-api.json`, `api/sources/overrides.json`, `ids.lock` gain the APP-05 types (Clipboard, DataPackage, UISettings, DisplayInformation, Launcher, ApplicationData, StorageFile, ResourceLoader) and the unsupported-member marks for D-08; `bindings/c/uno.h` regenerates.
- `crates/uno-styling` gains the Fluent corpus registration and the `ms-appx:///Uno.UI.FluentTheme/...` provider.
- `crates/uno-host` `HostServices` gains the OS side-effect slots (D-07); Win32 and headless supply them.
- `crates/uno-capi` gains `UNO_ERR_NOT_SUPPORTED`, foreign class registration (base type, callback table, custom DPs, `foreign_state`), metadata-provider exports (ABI-02/04) and the C readiness-gate test program in CI.
- `tracking/upstream-tests` `awaiting:phase6:*` dispositions flip to ported as tests land.
- `tracking/deviations` gains any D-02 corpus deviation and any D-08 unsupported-member records.
- `.github/workflows/ci.yml` gains the corpus unknowns gate, the strict-XAML-diagnostics check and the C readiness-gate build/run.

</code_context>

<specifics>
## Specific Ideas

- Uno's FluentTheme corpus has 115 XAML files as of `2644c82a6f` (ROADMAP says 127 Themes / 49 Toolkit; the Toolkit corpus is not in `X:\src\uno` and its sourcing is a research item).
- WinUI's `src/controls/dev/CommonStyles/AppBarButton_themeresources.xaml` exists at the pin; "Material's `AppBarButton.xaml`" from success criterion 1 is not in the checked-out Uno tree and its source is a research item.
- Headless tests must be able to call every APP-05 member; only genuinely unsupported areas return `UNO_ERR_NOT_SUPPORTED`.
- The C readiness gate is the go/no-go for Phase 7: if it fails, the object model changes before the control wave starts (ROADMAP SC5, ARCHITECTURE §7.8).

</specifics>

<deferred>
## Deferred Ideas

- By-use theme linking and per-control theme units — Phase 9.
- Build-time XAML-to-Rust compiler and `x:Bind` — Phase 9.
- WASM host asset loading for the corpus (Emscripten VFS) — Phase 10.
- Toolkit (49-file) XAML corpus — source not located in the checked-out Uno tree; belongs with Toolkit consumption / Phase 8-9 unless research finds it.
- Full high-contrast/accent platform pass and `WM_SETTINGCHANGE` — Phase 8 (A11Y-02).

</deferred>

---

*Phase: 6-XAML Loader, Fluent Theme and Readiness Gate*
*Context gathered: 2026-12-17*

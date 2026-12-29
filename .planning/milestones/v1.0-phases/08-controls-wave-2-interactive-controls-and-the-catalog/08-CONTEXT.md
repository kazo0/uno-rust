# Phase 8: Controls Wave 2 - Interactive Controls and the Catalog - Context

**Gathered:** 2026-12-18
**Status:** Ready for planning

<domain>
## Phase Boundary

Every Tier 2 interactive control plus NavigationView and TabView behaves like WinUI under the ported Fluent theme, and a control catalog on Skia Desktop shows each one with accessibility (keyboard-only, focus visuals, high-contrast, text scaling) and golden-image checks.

Scope is fixed by ROADMAP.md §Phase 8: CTRL-02, CTRL-03, A11Y-02 (and the Desktop leg of TOOL-03, which closes in Phase 10), across plans 08-01..08-10. Tier 1 primitives, ScrollViewer, virtualisation, ItemsRepeater, Frame/Page navigation and the automation peer tree are Phase 7; the build-time XAML compiler, `x:Bind` and by-use theme linking are Phase 9; the WASM host is Phase 10; the C# projection is milestone two.

This discussion covered only the **catalog app shape**. The other gray areas identified (text input core, A11Y-02 scope, golden-image references) were not selected and stay open for research/planning — see Claude's Discretion.

</domain>

<decisions>
## Implementation Decisions

### Catalog app shape (discussed)
- **D-01:** **The catalog is a Rust app in `apps/catalog` on the existing winit/Win32 host, with pages authored as XAML files loaded by the Phase 6 runtime loader** under the embedded Fluent theme. The headless host mounts the same pages for golden images, Phase 9's compiler consumes the same XAML files, and Phase 10 runs the same pages in the browser. No code-built catalog pages. — **Reversibility:** costly — Phase 9's compiled-vs-loader parity (SC1) and Phase 10's Desktop-vs-WASM parity (SC3) are keyed to these XAML files and page structure; moving to another catalog form re-baselines both.
- **D-02:** **The catalog shell is a NavigationView hosting a Frame that navigates to `Page` subclasses** — items per control family, header, and a footer/settings area, following the WinUI Gallery layout. This dogfoods NavigationView (08-08) and Frame/Page navigation (Phase 7 APP-02) in the same app. — **Reversibility:** reversible — the shell is catalog-side and can be swapped without touching controls or the core.
- **D-03:** **Pages show persistent states in markup; transient states are driven by synthetic input.** Pages lay out representative persistent states (checked, disabled, expanded, error, empty, long text) in XAML. The golden-image runner synthesises hover, press and focus through the Phase 5 headless input helper (`window_input`). No catalog-only state-override mode: the page is identical for a human and for a golden capture. — **Reversibility:** reversible — additive test-driver code; a state-override mode could be added later if synthetic input proves insufficient.
- **D-04:** **Theme and text scale are exposed as catalog settings controls wired to host-supplied settings.** The catalog shell's settings area switches Light / Dark / HighContrast and text scale (100% / 150% / 200%). These controls drive the same host-supplied theme, high-contrast and text-scale settings that the Win32 host reads from `UISettings` (Phase 6 D-07 `HostServices`); the golden runner sets the same values programmatically. Makes SC2 demonstrable by hand and by goldens with one mechanism. — **Reversibility:** reversible — settings UI is catalog-side; the host settings slots are append-only `HostServices` additions.

### Carried forward (not re-decided)
- **D-05 [informational]:** WinUI C++ at `winui3/release/1.6-stable` `14364e6c` wins on disagreement except where Phase 5 D-12 says otherwise (gesture recogniser and inertia: Uno is the source of truth); Uno `2644c82a6f` guides; differences go to `tracking/deviations` with citations (Phase 2 D-13, Phase 3 D-02, Phase 7 D-13).
- **D-06 [informational]:** The Fluent theme corpus is Uno's `src/Uno.UI.FluentTheme` embedded in the binary (Phase 6 D-01..D-03); templates use the `TemplateFactory` recipe seam (Phase 4 D-05); the template-contract suite (CTRL-04) is keyed to it.
- **D-07 [informational]:** Popups are in-window only (Phase 5 D-10); the Phase 5 D-06 internal text-input client seam is what `TextBox` implements; clipboard and the `HostServices` OS side-effect slots exist from Phase 6 D-07.
- **D-08 [informational]:** The full WinUI UIA peer model, per-control peers, pattern interfaces, `OnCreateAutomationPeer` lifecycle and raising hooks are Phase 7 (D-04..D-06); the OS UIA host bridge was deferred to Phase 8 (Phase 7 D-05).
- **D-09 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22).
- **D-10 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated for the catalog; anything unanticipated is asked about before adding.
- **D-11 [informational]:** The 74 `awaiting:phase8:*` entries in `tracking/upstream-tests` are the work queue (TextBlock selection / `TextCommandBarFlyout`, Hyperlink, menu/accelerator items, theme-change entries, plus entries naming `Pivot`). Research triages entries that name controls outside the ROADMAP 08-01..08-10 plan list (e.g. `Pivot`, `Hyperlink`) and proposes where they belong; the plan list is not silently widened.

### Claude's Discretion
Not discussed this session — open for research/planning, and owner-confirmed before locking if a decision changes behaviour or adds a contract:
- **Text input core** — source of truth for TextBox/PasswordBox/NumberBox/AutoSuggestBox (WinUI C++ delegates to closed RichEdit; Uno's managed implementation is the likely reference) and whether one shared editing model with a UTF-16 index bridge serves all text controls and TextBlock selection.
- **A11Y-02 scope** — what the OS UIA/Win32 provider bridge delivers versus peer-tree + keyboard-only catalog verification; how high-contrast theme dictionaries and text scale factor are supplied (D-04 fixes only the catalog side).
- **Golden images** — where reference renders come from (`tools/oracles/uno-capture` vs existing baseline), the Light/Dark/HighContrast x text-scale x state matrix, golden file locations, and tolerance policy.
- Crate/module layout for Tier 2 controls within ARCHITECTURE.md's structure; where catalog XAML pages live and how they are embedded; which Uno test files are ported per plan and the plan order inside the phase; how much of the Phase 5-7 partial types is retrofitted per plan versus extended in place.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table.
- `.planning/REQUIREMENTS.md` — CTRL-02, CTRL-03, A11Y-02, TOOL-03 (Desktop leg); CTRL-04 as a standing gate; out-of-scope table (CTRL-05 Tier 3 remainder).
- `.planning/ROADMAP.md` §Phase 8 — goal, four success criteria, plans 08-01..08-10; cross-cutting gates at the top.
- `.planning/STATE.md` — Blockers/Concerns (Phase 5 manipulation dependency; Phase 6 corpus gate; Phase 7/8 split notes).

### Prior decisions and evidence
- `.planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/07-CONTEXT.md` — D-04..D-06 (peer model, lifecycle, raising hooks; host bridge deferred to Phase 8), D-13..D-18 (carried-forward rules), D-23 (ListViewBase-only ModernCollectionBasePanel files move to Phase 8 with 08-04).
- `.planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-CONTEXT.md` — D-01..D-03 (embedded Fluent corpus), D-05..D-08 (Application/Window/Windows.* and `HostServices` slots).
- `.planning/phases/05-input-focus-gestures-and-popups/05-CONTEXT.md` — D-06/D-07 (text-input client seam and IME verification), D-09/D-10 (popup scope, in-window), D-12 (Uno recogniser/inertia exception), D-16..D-20.
- `.planning/phases/04-styling-templating-animation-and-binding/04-CONTEXT.md` — D-05 (`TemplateFactory`), D-06 (diagnostics sink/strict flag).
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-CONTEXT.md` — D-02 (WinUI wins), D-11/D-12 (Uno tests, XAML translated), D-13/D-22 (API model `add_type`).
- `.planning/phases/02-object-model-and-api-model/02-CONTEXT.md` — D-13 (WinUI pin), D-15 (ARCHITECTURE day-one rules).
- `docs/adr/0003-object-storage.md` — storage design; no borrow across callouts.
- `tracking/upstream-tests/README.md` — disposition rules; the 74 `awaiting:phase8:*` entries are this phase's work queue.
- `api/sources/SOURCES.md`, `api/sources/overrides.json` — how types not in XamlOM are added.

### Research
- `.planning/research/ARCHITECTURE.md` — §2 (live tree), §5.1 (resource lookup), §5.2 (templates), §6 (host boundary), §7 (C ABI seam); catalog layout note at line 154 (`apps/catalog/`).
- `.planning/research/FEATURES.md` — Tier 2 control table and fidelity checks (template part names, `ThemeResource` theme switch, control catalog row).
- `.planning/research/PITFALLS.md` — Pitfall 2 (templates parse but never change state), Pitfall 6 (borrow panics), Pitfall 13 (deviation logging), Pitfall 15 (text/input/accessibility shape controls), Pitfall 22 (catalog as the only validation app).
- `.planning/research/STACK.md` — approved crates and "What NOT to use".

### Local upstream sources (read-only)
- `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` — `src/controls/dev/` (`NavigationView`, `TabView`, `InfoBar`, `Expander`, `SplitView`, `CommandBar`, `AppBarButton`, `NumberBox`, `AutoSuggestBox`, `ComboBox`, `ListView`, `GridView`, `FlipView`, `ContentDialog`, `Flyout`, `MenuFlyout`, `ProgressBar`, `ProgressRing`, `Slider`, `ToggleSwitch`, `RadioButton`, `CheckBox`, `Button`, `HyperlinkButton`, `ToggleButton`); `src/dxaml/xcp/core/core/elements/` and `dxaml/lib/` (`TextBox`, `PasswordBox`, `ContentDialog`, `FlyoutBase`, `MenuFlyout`, `AutomationPeer` partials).
- `X:\src\uno` @ `2644c82a6f` — `src/Uno.UI/UI/Xaml/Controls/` (`TextBox`, `PasswordBox`, `NumberBox`, `AutoSuggestBox`, `ComboBox`, `ListView`, `GridView`, `FlipView`, `NavigationView`, `TabView`, `ContentDialog`, `CommandBar`, `AppBarButton`, `SplitView`, `Expander`, `InfoBar`, `ProgressBar`, `ProgressRing`, `Slider`, `ToggleSwitch`, `RadioButton`, `CheckBox`, `HyperlinkButton`, `TextBlock` selection / `TextCommandBarFlyout`), `Documents/Hyperlink.cs`, `Automation/` peers; `src/Uno.UI.FluentTheme/` templates for these controls; `Uno.UI.UnitTests` / `Uno.UI.RuntimeTests` for the `awaiting:phase8:*` tests.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `apps/hello/` (`Cargo.toml`, `src/main.rs`, `src/scene.rs`, `tests/combined.rs`) — the existing Rust app pattern on the winit/Win32 host plus headless tests; `apps/catalog` mirrors it and joins the workspace members list.
- `crates/uno-host-win32/`, `crates/uno-host-headless/` — the live Skia Desktop host and the headless host (`set_content`, `run_until_idle`, `pixels`) the catalog app and golden runner use.
- `crates/uno-styling/` (`default_styles.rs`, `theme_resource.rs`, `resource_dictionary.rs`, `application.rs`) — embedded Fluent corpus registration and theme switching the catalog's settings controls drive.
- `crates/uno-element/src/control.rs`, `content_control.rs`, `content_presenter.rs`, `text_block.rs`, `items_control.rs`, `popup.rs`, `flyout_base.rs`, `flyout.rs`, `flyout_presenter.rs`, `menu_flyout.rs`, `tool_tip.rs`, `focus_rect.rs`, `access_keys/`, `focus_manager.rs`, `text_input.rs`, `sample_edit.rs` — existing partial controls, popup layer and the text-input seam Phase 8 builds on (plus what Phase 7 adds: peers, ButtonBase, ScrollViewer, virtualising panels, Frame/Page, ItemsRepeater).
- `crates/uno-element/src/visual_state_manager.rs`, `control_template.rs`, `template_binding_expression.rs`, `framework_template.rs`, `namescope/` — VSM, templates and template parts the control pages and template-contract suite use.
- `crates/uno-input/`, `crates/uno-element/src/gesture_input.rs`, `pointer_input.rs`, `keyboard.rs` — input plumbing and the headless input helper (`window_input`) the golden runner uses for hover/press/focus.
- `crates/uno-capi/src/exports.rs`, `handles.rs`, `status.rs` — generated C ABI for new API-model types.
- `tools/oracles/uno-capture/`, `tools/oracles/layout-oracle/`, `tools/oracles/text-oracle/` — C# oracle pattern for reference renders/measurements.
- `tools/xtask` — CI gates (stub gate, port tracker, size budget, image diff); the catalog build and golden runs join here.
- `crates/uno-meta/src/metadata_api.rs` — type/property lookup for API-model additions.

### Established Patterns
- One upstream file maps to one Rust file with a header citing upstream files and SHA. The port tracker and stub gate are CI gates; `todo!()`, `unimplemented!()` and unwaived `#[ignore]` are rejected.
- A ported test counts only if it exists, asserts something and passes in the same run.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi`, the FFI and host crates.
- No `RefCell` borrow is held across a callback; validation runs in `ClassVTable::validate_set`.
- Generated outputs are checked in and drift-checked (`api-gen check`); new public types get append-only `ids.lock` IDs.
- Core is single-threaded, pump-driven, never reads the clock, never spawns a thread.
- Callbacks are `extern "C"` function pointers plus a context pointer, never stored closures; no per-type startup registration.
- XAML page tests are translated to code-built trees where they only need a tree (Phase 3 D-11/D-12); the catalog itself is the opposite: real XAML through the loader (D-01).

### Integration Points
- `Cargo.toml` workspace `members` gains `apps/catalog`; catalog XAML pages load through the Phase 6 loader and embedded Fluent corpus.
- `api/model/uno-api.json`, `api/sources/overrides.json`, `ids.lock` gain the Tier 2 control types, their peers, `TemplateSettings` and related enums; `bindings/c/uno.h` regenerates.
- `crates/uno-host` `HostServices` gains append-only slots for high-contrast and text-scale settings if not already present (D-04); Win32 and headless hosts supply them.
- `crates/uno-element` gains the Tier 2 controls, their templates parts/peers, text editing and selection, and the NavigationView/TabView families.
- `tracking/upstream-tests` `awaiting:phase8:*` dispositions flip to ported as tests land; `tracking/deviations` gains any source-of-truth exceptions.
- `.github/workflows/ci.yml` gains catalog build, golden-image and keyboard/theme/text-scale pass runs.

</code_context>

<specifics>
## Specific Ideas

- The catalog layout follows WinUI Gallery: NavigationView shell with a page per control, Frame/Page navigation, settings area in the shell.
- Catalog page XAML files are the single input for the loader catalog (Phase 8), the compiled catalog (Phase 9) and the WASM catalog (Phase 10).
- SC1 requires hover, press, focus, disabled and checked states to visibly differ; SC2 requires keyboard-only operation with visible focus visuals and no clipped/invisible content across high-contrast, Light, Dark and larger text scaling.
- Tracker entries name `Pivot` and `Hyperlink` as `awaiting:phase8:*` although neither is in the ROADMAP plan list; research should propose where they belong rather than silently widening scope (D-11).

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope.

</deferred>

---

*Phase: 8-Controls Wave 2 - Interactive Controls and the Catalog*
*Context gathered: 2026-12-18*

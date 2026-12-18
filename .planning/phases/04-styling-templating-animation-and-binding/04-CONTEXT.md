# Phase 4: Styling, Templating, Animation and Binding - Context

**Gathered:** 2026-12-17
**Status:** Ready for planning

<domain>
## Phase Boundary

Controls can be styled, themed, templated, animated and bound the WinUI way from code: a `ControlTemplate` built programmatically changes visual state through the `VisualStateManager`, and a theme flip re-resolves every live `ThemeResource` (including inside instantiated templates).

Scope is fixed by ROADMAP.md §Phase 4: RES-01..RES-05, TMPL-01..TMPL-05, BIND-01, BIND-02, BIND-04, ANIM-01..ANIM-04, across plans 04-01..04-10. The runtime XAML loader (Phase 6), input/focus/popups (Phase 5), controls (Phases 7-8), `x:Bind` (Phase 9) and the C# projection (milestone two) are out of scope. All markup in this phase is authored from Rust code; Uno tests that build their tree from XAML are translated to code-built trees with citations (Phase 3 D-12).

</domain>

<decisions>
## Implementation Decisions

### App theme and system inputs
- **D-01 [informational]:** *(Superseded by D-01a — kept for history; its member list is overridden, the rest stands.)* **Seed a minimal `Application` now** in the API model and `uno-styling`: `Current`, `Resources`, `RequestedTheme`, `ActualTheme`, `ActualThemeChanged`, `HighContrast` — exactly the members RES-05 names. Phase 6 (APP-01) extends the same type with `OnLaunched`, Window lifecycle and `UnhandledException` rather than inventing a second one. Ported Uno tests that touch `Application.Current.RequestedTheme` / `Application.Current.Resources` need only mechanical translation. — **Reversibility:** costly — the type enters the API model with append-only `ids.lock` IDs and a generated C ABI surface; its shape is a published contract for the milestone-two projection.
- **D-02:** **High contrast and system accent come from a host-provided system-settings provider.** The core defines a system-settings provider (high-contrast on/off + palette, accent colour, base theme) fed by the host through `HostServices` and settable directly in headless tests. Phase 4 ports the **lookup side**: HighContrast `ThemeDictionaries` selection, system-accent resource keys, and change notification when the provider reports a change. Win32 host wiring is minimal (read once; `WM_SETTINGCHANGE` handling can follow); the full platform pass and high-contrast fidelity remain in A11Y-02 (Phase 8). — **Reversibility:** reversible — the provider is an internal seam behind `HostServices`; the public WinUI surface is unaffected.

### Binding sources and diagnostics
- **D-03:** **`{Binding}` sources are `BindableObject` objects.** A `BindableObject` trait (get/set by property name, subscribe/unsubscribe change notification, child/collection observation) has a blanket implementation for `DependencyObject` that walks the metadata tables; Rust app view-models implement the same trait directly. Path resolution goes through metadata, so a C# or host object plugs in later by implementing the same trait through the Phase 6 ABI. **No `Foreign`/C-ABI binding adapter in Phase 4** — the foreign path lands with ABI-02/ABI-04 in Phase 6. — **Reversibility:** costly — the trait is the binding engine's source seam and the shape the milestone-two projection must match; changing it later touches the path walker, every binding expression and the projection.
- **D-04:** **Binding diagnostics surface as WinUI does plus a testable record.** Port `Application.BindingFailed` with `BindingFailedEventArgs` (both already in the API model), raised when a path breaks or a source fails, **and** emit a structured diagnostic record (target, property, path, reason) that tests can collect without subscribing to events. A broken path never fails silently (BIND-04). — **Reversibility:** reversible — additive event and record.

### Template recipe and strict diagnostics
- **D-05:** **Templates use a `TemplateFactory` recipe seam.** `FrameworkTemplate` (`ControlTemplate`, `DataTemplate`, `ItemsPanelTemplate`) holds a recipe — a vtable / function pointer plus context, following the binary-size rule of function pointers over stored closures — whose `instantiate(&mut TemplateContext)` returns the root element and registers names into the template's namescope. `TemplatedParent` and the template's resource scope come from the context. `VisualStateGroups` are set on the template root from code through the attached property. Phase 6's loader and Phase 9's compiler produce the same recipe shape, so the two backends cannot diverge on semantics (ARCHITECTURE §5.2). — **Reversibility:** costly — every template, VSM state, and both later backends build on this seam; changing it means rewriting template instantiation and both code generators.
- **D-06:** **Strict diagnostics are a host-set policy, not a build feature.** The core exposes a diagnostics sink with a `strict` flag that the host or test harness sets (the core reads no environment or config). Default is **permissive**, matching WinUI: a missing template part returns null, an unknown `GoToState` state is a no-op. In strict mode each unresolved template part (`GetTemplateChild`), `GoToState` state, `TemplateBinding`, `ThemeResource` key and storyboard target is recorded as a diagnostic; CI tests and `xtask` assert the list is empty. Phase 6 reuses the same sink for XAML loader diagnostics (XAML-07). — **Reversibility:** reversible — one sink and a flag; behaviour with strict off is WinUI's.

### Theme animations scope
- **D-07:** **The full API-model set of theme animations and transitions is implemented in Phase 4** — every `*ThemeAnimation`, `*ThemeTransition` and transition type in the API model (FadeIn/FadeOut, PopIn/PopOut, PointerUp/PointerDown, Reposition, Reorder, SlideIn/SlideOut, SplitOpen/SplitClose, DropTargetItem, SwipeBack/SwipeHint, Continuum/Continuum, Entrance/Content/AddDelete/Pane/Reposition/DropTarget transitions, `BrushTransition`, and any others present), plus `TransitionCollection` and `VisualTransition`-driven storyboards. (Uno's Themes corpus references PointerUp 72, PointerDown 35, FadeIn/Out 16/12, Reposition 4, Reorder/Entrance/Content/AddDelete/DropTargetItem/Split/Swipe and `BrushTransition`; the owner chose to implement the whole typed set rather than the corpus subset.) Types without a template consumer are still ported and tested against Uno semantics.

### Carried forward (not re-decided)
- **D-08 [informational]:** Programmatic APIs only in Phase 4; the XAML front end, loader and markup extensions over XAML are Phase 6. Uno XAML-built tests are translated to Rust code-built trees with source citations (Phase 3 D-12).
- **D-09 [informational]:** WinUI C++ at `14364e6c` wins on disagreement; Uno numbers go to `tracking/deviations` with citations (Phase 3 D-02, Phase 2 D-13). Uno's unit/runtime tests are the upstream tests (Phase 3 D-11); `awaiting:phase4:*` tracker entries are this phase's work queue.
- **D-10 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22). Checked 2026-12-17: `Style`, `Storyboard`, `Timeline`, `ControlTemplate`, `DataTemplate`, `ItemsPanelTemplate`, `DataTemplateSelector`, `GroupStyle`, `Binding`, `BindingFailedEventArgs`, `ApplicationTheme`, `ElementTheme` and the animation types are already in `api/model/uno-api.json`; `Application`, `ResourceDictionary`, `VisualStateManager`, `VisualStateGroup`, `VisualState`, `Setter`, `TriggerBase`, `StateTrigger`, `VisualTransition`, `RelativeSource`, `TemplateBindingExtension`, `BindingOperations` and the `StaticResource`/`ThemeResource` markup types are **not** and need `add_type` patches.
- **D-11 [informational]:** The animation precedence level, the theme walk (`uno-props/src/theming.rs`), template namescopes and the pump/fake-clock dispatcher already exist from Phases 2-3. The core never reads the clock; storyboard time comes from the pump.
- **D-12 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated for this phase (easing is pure arithmetic); anything unanticipated is asked about before adding.

### Amendments after research (2026-12-17, owner-confirmed)
- **D-01a (supersedes D-01's member list):** `Application` matches the WinUI IDL public surface exactly (`Current`, `Resources`, `RequestedTheme`, `DebugSettings`, …). It has **no** public `ActualTheme`, `ActualThemeChanged` or `HighContrast`; app-level actual theme and high-contrast state are internal and drive element-level `ActualTheme` / `ActualThemeChanged`. Phase 6 still extends the same type.
- **D-04a (supersedes D-04's event location):** `BindingFailed` lives on `DebugSettings` (reached through `Application.DebugSettings`), as in WinUI. The structured diagnostic record is unchanged.
- **D-13:** Setting `Application.RequestedTheme` at runtime is allowed (Uno behaviour, WinUI returns `E_NOT_SUPPORTED` after load). Record it in `tracking/deviations` with citations; success criterion 2's app-level flip test uses this runtime set. Element-level `RequestedTheme` follows WinUI.

### Claude's Discretion
- Crate split for the new subsystems within ARCHITECTURE.md's structure (`uno-styling`, `uno-anim`, `uno-binding`).
- Exact trait signatures for `BindableObject`, `TemplateFactory`/`TemplateContext` and the diagnostics sink; the shape of the diagnostic record.
- Resource key interning strategy and the internal representation of `ThemeResource` expressions.
- Which Uno test files are ported per plan, and the ported-test order within each area.
- Win32 host details for reading system settings once (high contrast, accent, base theme).

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions table.
- `.planning/REQUIREMENTS.md` — RES-01..05, TMPL-01..05, BIND-01/02/04, ANIM-01..04; out-of-scope table.
- `.planning/ROADMAP.md` §Phase 4 — goal, five success criteria, plans 04-01..04-10; cross-cutting gates at the top.
- `.planning/STATE.md` — Blockers/Concerns.

### Prior decisions and evidence
- `.planning/phases/03-layout-composition-text-and-first-pixels/03-CONTEXT.md` — D-01 (f32 layout), D-02 (WinUI C++ wins), D-11/D-12 (Uno tests, XAML-translated), D-13/D-22 (public types in API model, `overrides.json` `add_type`).
- `.planning/phases/02-object-model-and-api-model/02-CONTEXT.md` — D-07 (precedence levels incl. animation), D-13 (WinUI pin), D-15 (ARCHITECTURE day-one rules).
- `.planning/phases/01-spikes-baseline-and-tooling/01-CONTEXT.md` — D-11 (Uno pixels as reference), D-12 (tolerance policy), D-13/D-15 (dependency approval).
- `docs/adr/0003-object-storage.md` — storage design; no borrow across callouts.
- `tracking/upstream-tests/README.md` — disposition rules (`awaiting:<phase>:<reason>`); `awaiting:phase4:binding|templates|animation|datacontext` entries are the ported-test queue.
- `api/sources/SOURCES.md`, `api/sources/overrides.json` — how types not in XamlOM are added.

### Research
- `.planning/research/ARCHITECTURE.md` §5 — resource lookup order (5.1), Style/templates/TemplateFactory (5.2), VSM (5.3), animation split (5.4); §7 decision 10 (`BindableObject`); §2 live tree (`EnterImpl` triggers ThemeResource re-resolution, binding activation, initial VSM state); §1 precedence enum.
- `.planning/research/PITFALLS.md` — Pitfall 2 (templates parse but never change state; theme switch not updating live templates; make diagnostics loud: permissive runtime, strict in CI), Pitfall 6 (borrow panics), Pitfall 3/13 (deviation logging), Pitfall 9 (size features).
- `.planning/research/STACK.md` — approved crates and "What NOT to use".

### Local upstream sources (read-only)
- `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` — `src/dxaml/xcp/components/{resources,style,vsm,animation,namescope}`, `src/dxaml/xcp/core/core/elements/Binding.cpp`, `core/animation`, `dxaml/lib/*_Partial.cpp` (Control, FrameworkElement, Application).
- `X:\src\uno` @ `2644c82a6f` — `Uno.UI/UI/Xaml/ResourceDictionary.cs`, `Style/`, `VisualStateManager.cs`, `ControlTemplate.cs`, `Controls/Control.cs`, `Controls/ContentPresenter.cs`, `Media/Animation/`, `DependencyObject.Binder.cs`, `Data/`, `UI/Xaml/Application.cs`; `Uno.UI.Tests` and `Uno.UI.RuntimeTests` for resource, style, VSM, animation and binding tests; `src/Uno.UI/Themes` for the Fluent theme XAML corpus.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- `crates/uno-props/src/theming.rs` — effective theme per object and the iterative theme walk with listeners; Phase 4 hooks `ThemeResource` re-resolution and `ActualThemeChanged` here.
- `crates/uno-props/src/property_system.rs` — the value-precedence store already carrying the animation level (`GetAnimationBaseValue`, `ReadLocalValue`); storyboard writes and VSM setters go through it.
- `crates/uno-element/src/namescope/` — `NameScopeTable`, `TemplateNameScope`, `TemplateNameScopeTable`, `StandardNameScopeTable`; template instantiation registers into a template namescope.
- `crates/uno-element/src/control.rs`, `content_control.rs`, `content_presenter.rs`, `items_presenter.rs`, `user_control.rs` — existing class vtables and presenter types that template application and `TemplateBinding` attach to.
- `crates/uno-element/src/observable_vector.rs`, `dependency_object_collection.rs`, `item_collection.rs` — change-notifying collections; the observable-collection side of BIND-02 builds on these.
- `crates/uno-props/src/solid_color_brush.rs` — brush with live invalidation; `ThemeResource`-valued brushes are the theme-flip test consumers.
- `crates/uno-dispatch/src/dispatcher_timer.rs` — pump-driven timer on the fake clock; the animation clock follows the same pattern.
- `crates/uno-meta/src/metadata_api.rs` — name/property lookup by `TypeIndex`/`PropertyIndex`; `BindableObject` path walking uses it.
- `crates/uno-base/src/foreign.rs` — `Foreign` values in the boxed `Value` (not used as a binding source in Phase 4, per D-03).
- `crates/uno-host` — `HostServices`/pump contract; the system-settings provider joins `HostServices`.
- `tools/xtask` — CI gates (stub gate, port tracker, size budget, image diff); strict-diagnostics assertion joins here.
- `crates/uno-capi` — handle table and generated exports; new API-model types flow into the header.

### Established Patterns
- One upstream file maps to one Rust file with a header citing upstream files and SHA. The port tracker and stub gate are CI gates; `todo!()`/`unimplemented!()` and unwaived `#[ignore]` are rejected.
- A ported test counts only if it exists, asserts something and passes in the same run.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi` (and the Skia FFI crates).
- No `RefCell` borrow is held across a callback; validation runs in `ClassVTable::validate_set`.
- Generated outputs are checked in and drift-checked (`api-gen check`); new public types get append-only `ids.lock` IDs.
- Core is single-threaded, pump-driven, never reads the clock, never spawns a thread.

### Integration Points
- `api/model/uno-api.json` + `api/sources/overrides.json` + `ids.lock` gain `Application` (minimal), `ResourceDictionary`, `VisualStateManager`/`VisualStateGroup`/`VisualState`, `Setter`, trigger types, `VisualTransition`, markup-extension types; `bindings/c/uno.h` regenerates.
- `uno-props` theme walk gains `ThemeResource` re-resolution listeners and `ActualThemeChanged` notification.
- `uno-element` `Control` gains template application in `Measure`/`ApplyTemplate`, `GetTemplateChild`, `OnApplyTemplate` timing.
- `uno-host` `HostServices` gains the system-settings provider; the Win32 host supplies a minimal implementation.
- `tracking/upstream-tests` `awaiting:phase4:*` dispositions flip to ported as tests land.
- `.github/workflows/ci.yml` gains the strict-diagnostics check and new test jobs.

</code_context>

<specifics>
## Specific Ideas

- Success criterion 2's theme-flip sample should include consumers inside already-instantiated templates and on brushes, per PITFALLS Pitfall 2.
- Missing template part or VSM state degrades as WinUI does (permissive default); strict mode is opt-in from the host/test harness so the same binary stays WinUI-faithful (D-06).
- Uno's Fluent themes corpus counts (PointerUp 72, PointerDown 35, FadeIn/Out 16/12, Reposition 4, Reorder/Entrance/Content/AddDelete/DropTargetItem/Split/BrushTransition) are evidence for which theme animations matter first; the owner chose to implement the full API-model set anyway (D-07).

</specifics>

<deferred>
## Deferred Ideas

- Foreign / C-ABI binding adapter for host objects — Phase 6 (ABI-02, ABI-04).
- Win32 `WM_SETTINGCHANGE` handling and the full high-contrast/accent platform pass — Phase 8 (A11Y-02).
- XAML loader diagnostics over the same strict sink — Phase 6 (XAML-07).
- `x:Bind` — Phase 9 (BIND-03).

</deferred>

---

*Phase: 4-Styling, Templating, Animation and Binding*
*Context gathered: 2026-12-17*

### Owner decisions for gap closure (2026-12-17)
- **G-01 (size budget):** Raise `size-budget.toml` to the measured Phase 4 hello-dist size (4,011,008 bytes) with a recorded rationale in the gap-closure plan, so `cargo xtask size` is green. Do not trim the binary.
- **G-02 (code review):** The gap-closure plan fixes CR-01 (animated ThemeResource setter token mismatch) with a regression test, and also resolves the open warnings WR-01..WR-05 from `04-REVIEW.md`. Update `04-REVIEW-DISPOSITION.md` rows accordingly.
- **G-01 extension (2026-12-17):** After the 04-15/04-16/04-18 gap fixes, `hello` measures **4,012,544** bytes (1,536 over the original 4,011,008). G-01 is extended to **4,012,544** — the exact measured value, no headroom. Plan 04-17 sets Windows `max_bytes = 4012544`.
- **G-01 extension 2 (2026-12-18):** Quick task 261217-vot (WR-01/WR-02 fixes) added 512 bytes to Phase 4 code: 4,013,056 bytes measured on Phase 4 code alone. G-01 is extended to **4,013,056** — exact measured value, no headroom. Phase 5's concurrent growth on main is a separate budget decision for Phase 5.

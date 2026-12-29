# Phase 4: Styling, Templating, Animation and Binding - Research

**Researched:** 2026-12-17
**Domain:** WinUI resource/style/template/VSM/animation/binding subsystems, ported into the existing Rust core (uno-props / uno-element)
**Confidence:** HIGH for the existing-code seams and upstream file map (read this session); MEDIUM for the crate split and plan sequencing (recommendation); LOW only where tagged `[ASSUMED]`

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### App theme and system inputs
- **D-01:** **Seed a minimal `Application` now** in the API model and `uno-styling`: `Current`, `Resources`, `RequestedTheme`, `ActualTheme`, `ActualThemeChanged`, `HighContrast` — exactly the members RES-05 names. Phase 6 (APP-01) extends the same type with `OnLaunched`, Window lifecycle and `UnhandledException` rather than inventing a second one. Ported Uno tests that touch `Application.Current.RequestedTheme` / `Application.Current.Resources` need only mechanical translation. — **Reversibility:** costly — the type enters the API model with append-only `ids.lock` IDs and a generated C ABI surface; its shape is a published contract for the milestone-two projection.
- **D-02:** **High contrast and system accent come from a host-provided system-settings provider.** The core defines a system-settings provider (high-contrast on/off + palette, accent colour, base theme) fed by the host through `HostServices` and settable directly in headless tests. Phase 4 ports the **lookup side**: HighContrast `ThemeDictionaries` selection, system-accent resource keys, and change notification when the provider reports a change. Win32 host wiring is minimal (read once; `WM_SETTINGCHANGE` handling can follow); the full platform pass and high-contrast fidelity remain in A11Y-02 (Phase 8). — **Reversibility:** reversible — the provider is an internal seam behind `HostServices`; the public WinUI surface is unaffected.

#### Binding sources and diagnostics
- **D-03:** **`{Binding}` sources are `BindableObject` objects.** A `BindableObject` trait (get/set by property name, subscribe/unsubscribe change notification, child/collection observation) has a blanket implementation for `DependencyObject` that walks the metadata tables; Rust app view-models implement the same trait directly. Path resolution goes through metadata, so a C# or host object plugs in later by implementing the same trait through the Phase 6 ABI. **No `Foreign`/C-ABI binding adapter in Phase 4** — the foreign path lands with ABI-02/ABI-04 in Phase 6. — **Reversibility:** costly — the trait is the binding engine's source seam and the shape the milestone-two projection must match; changing it later touches the path walker, every binding expression and the projection.
- **D-04:** **Binding diagnostics surface as WinUI does plus a testable record.** Port `Application.BindingFailed` with `BindingFailedEventArgs` (both already in the API model), raised when a path breaks or a source fails, **and** emit a structured diagnostic record (target, property, path, reason) that tests can collect without subscribing to events. A broken path never fails silently (BIND-04). — **Reversibility:** reversible — additive event and record.

#### Template recipe and strict diagnostics
- **D-05:** **Templates use a `TemplateFactory` recipe seam.** `FrameworkTemplate` (`ControlTemplate`, `DataTemplate`, `ItemsPanelTemplate`) holds a recipe — a vtable / function pointer plus context, following the binary-size rule of function pointers over stored closures — whose `instantiate(&mut TemplateContext)` returns the root element and registers names into the template's namescope. `TemplatedParent` and the template's resource scope come from the context. `VisualStateGroups` are set on the template root from code through the attached property. Phase 6's loader and Phase 9's compiler produce the same recipe shape, so the two backends cannot diverge on semantics (ARCHITECTURE §5.2). — **Reversibility:** costly — every template, VSM state, and both later backends build on this seam; changing it means rewriting template instantiation and both code generators.
- **D-06:** **Strict diagnostics are a host-set policy, not a build feature.** The core exposes a diagnostics sink with a `strict` flag that the host or test harness sets (the core reads no environment or config). Default is **permissive**, matching WinUI: a missing template part returns null, an unknown `GoToState` state is a no-op. In strict mode each unresolved template part (`GetTemplateChild`), `GoToState` state, `TemplateBinding`, `ThemeResource` key and storyboard target is recorded as a diagnostic; CI tests and `xtask` assert the list is empty. Phase 6 reuses the same sink for XAML loader diagnostics (XAML-07). — **Reversibility:** reversible — one sink and a flag; behaviour with strict off is WinUI's.

#### Theme animations scope
- **D-07:** **The full API-model set of theme animations and transitions is implemented in Phase 4** — every `*ThemeAnimation`, `*ThemeTransition` and transition type in the API model (FadeIn/FadeOut, PopIn/PopOut, PointerUp/PointerDown, Reposition, Reorder, SlideIn/SlideOut, SplitOpen/SplitClose, DropTargetItem, SwipeBack/SwipeHint, Continuum/Continuum, Entrance/Content/AddDelete/Pane/Reposition/DropTarget transitions, `BrushTransition`, and any others present), plus `TransitionCollection` and `VisualTransition`-driven storyboards. (Uno's Themes corpus references PointerUp 72, PointerDown 35, FadeIn/Out 16/12, Reposition 4, Reorder/Entrance/Content/AddDelete/DropTargetItem/Split/Swipe and `BrushTransition`; the owner chose to implement the whole typed set rather than the corpus subset.) Types without a template consumer are still ported and tested against Uno semantics.

#### Carried forward (not re-decided)
- **D-08 [informational]:** Programmatic APIs only in Phase 4; the XAML front end, loader and markup extensions over XAML are Phase 6. Uno XAML-built tests are translated to Rust code-built trees with source citations (Phase 3 D-12).
- **D-09 [informational]:** WinUI C++ at `14364e6c` wins on disagreement; Uno numbers go to `tracking/deviations` with citations (Phase 3 D-02, Phase 2 D-13). Uno's unit/runtime tests are the upstream tests (Phase 3 D-11); `awaiting:phase4:*` tracker entries are this phase's work queue.
- **D-10 [informational]:** New public types enter the API model through `api/sources/overrides.json` `add_type` patches with append-only `ids.lock` IDs and regenerated bindings (Phase 3 D-13/D-22). Checked 2026-12-17: `Style`, `Storyboard`, `Timeline`, `ControlTemplate`, `DataTemplate`, `ItemsPanelTemplate`, `DataTemplateSelector`, `GroupStyle`, `Binding`, `BindingFailedEventArgs`, `ApplicationTheme`, `ElementTheme` and the animation types are already in `api/model/uno-api.json`; `Application`, `ResourceDictionary`, `VisualStateManager`, `VisualStateGroup`, `VisualState`, `Setter`, `TriggerBase`, `StateTrigger`, `VisualTransition`, `RelativeSource`, `TemplateBindingExtension`, `BindingOperations` and the `StaticResource`/`ThemeResource` markup types are **not** and need `add_type` patches.
- **D-11 [informational]:** The animation precedence level, the theme walk (`uno-props/src/theming.rs`), template namescopes and the pump/fake-clock dispatcher already exist from Phases 2-3. The core never reads the clock; storyboard time comes from the pump.
- **D-12 [informational]:** Dependencies are approved as a set per phase (Phase 1 D-13/D-15). No new crate is anticipated for this phase (easing is pure arithmetic); anything unanticipated is asked about before adding.

### Claude's Discretion
- Crate split for the new subsystems within ARCHITECTURE.md's structure (`uno-styling`, `uno-anim`, `uno-binding`).
- Exact trait signatures for `BindableObject`, `TemplateFactory`/`TemplateContext` and the diagnostics sink; the shape of the diagnostic record.
- Resource key interning strategy and the internal representation of `ThemeResource` expressions.
- Which Uno test files are ported per plan, and the ported-test order within each area.
- Win32 host details for reading system settings once (high contrast, accent, base theme).

### Deferred Ideas (OUT OF SCOPE)
- Foreign / C-ABI binding adapter for host objects — Phase 6 (ABI-02, ABI-04).
- Win32 `WM_SETTINGCHANGE` handling and the full high-contrast/accent platform pass — Phase 8 (A11Y-02).
- XAML loader diagnostics over the same strict sink — Phase 6 (XAML-07).
- `x:Bind` — Phase 9 (BIND-03).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| RES-01 | `ResourceDictionary` with `MergedDictionaries`, `ThemeDictionaries`, `Source="ms-appx:///…"`, lazy values, `x:Key`, `x:Shared` | §Pattern 2 (resource lookup), §Pitfall 4 (merge cycles), Uno `Given_ResourceDictionary.cs` (73 tests, mostly code-built) + `Given_ResourceDictionary_MergeCycle.cs` (5) |
| RES-02 | `StaticResource` (parse-time) and live `ThemeResource` re-resolution on theme and `RequestedTheme` change | §Pattern 3 (per-object theme-reference map, WinUI `Theming.cpp:260-400`), §Pitfall 1 (theme walk must visit property-held DOs) |
| RES-03 | `Style` — TargetType, BasedOn, setters with ThemeResource/Binding/TemplateBinding values, implicit styles, sealing, precedence | §Pattern 4; `set_value_with_source(.., BaseSource::Style)` already exists; Uno `Given_Style.cs` (5), `Given_Implicit_Style.cs` (13), `Given_Explicit_Style.cs` (9) |
| RES-04 | `DefaultStyleKey` + per-library `Themes/Generic.xaml` lookup | §Pattern 4; WinUI `Control.cpp:1012-1080` (`ApplyBuiltInStyle` on live Enter), `DefaultStyles.cpp`; `DefaultStyleKey` is **not** in the model (protected DP) |
| RES-05 | App theming — `Application.RequestedTheme`, `FrameworkElement.RequestedTheme`, `ActualTheme`/`ActualThemeChanged`, high contrast, system accent | §Open Question 1-3 (Application surface vs WinUI IDL), §Pattern 3, theme walk in `uno-props/src/theming.rs` |
| TMPL-01 | `Control` + `ControlTemplate` + `TemplateBinding` + `ContentPresenter` + `ItemsPresenter`, lazy application with `OnApplyTemplate` timing | §Pattern 5; WinUI `framework.cpp:1474-1498` (`InvokeApplyTemplate` in `MeasureCore`), `property_system.rs` `set_template_bound` already exists |
| TMPL-02 | `GetTemplateChild` and WinUI part names, degrading as WinUI does | `Control.cpp:277-293`; template namescope tables exist; API model already carries `template_parts` for 4 types |
| TMPL-03 | `TemplateSettings` read-only DPs | §Open Question 5; needs an internal read-only setter (§Foundation F-6) |
| TMPL-04 | VisualStateManager — groups, states, storyboards, setters (`Target="Name.Property"`), StateTriggers, VisualTransitions, GoToState, CurrentStateChanging/Changed, CustomVisualStateManager | §Pattern 6; WinUI `CVisualStateManager2.cpp:66-130`, `VisualStateSetterHelper.cpp:186,192` (setters at animation precedence) |
| TMPL-05 | DataTemplate, DataTemplateSelector, ItemsPanelTemplate, ItemTemplate, ItemContainerStyle, ContentTemplate, GroupStyle | §Pattern 5; §Open Question 6 (minimal ItemsControl in Phase 4) |
| BIND-01 | `{Binding}` paths, indexers, attached properties, modes, Source, ElementName, RelativeSource, converters, Fallback/TargetNull, UpdateSourceTrigger, DataContext inheritance | §Pattern 7; WinUI `PropertyPathParser.cpp` (324), `BindingExpression_Partial.cpp` (2600), `DefaultValueConverter.cpp` (1111); `DataContext` is already inherited (flags 12) |
| BIND-02 | Property and collection change notification | §Pattern 7; `ExternalObjectReference` wrapper for Rust view-models; `observable_vector.rs` `VectorChanged` |
| BIND-04 | Binding failure diagnostics | §Pattern 8; WinUI `DebugOutput.cpp:42-110` — `BindingFailed` lives on `DebugSettings` (Open Question 2) |
| ANIM-01 | Storyboard/Timeline semantics on the fake clock | §Pattern 9; WinUI `Timeline.cpp` (1328), `storyboard.cpp` (1431), `timemgr.cpp` (812); `frame(now_ns)` currently ignores `now_ns` |
| ANIM-02 | Double/Color/Point/ObjectAnimationUsingKeyFrames, easing | WinUI `DoubleAnimation.cpp`, `EasingFunctions.cpp` (353); Uno `Given_Ease.cs` (17), `Given_KeyFrameOrdering.cs` (4), `Given_RepeatBehavior.cs` (6), `Given_KeySpline.cs` (1) |
| ANIM-03 | Theme animations and transitions (D-07: whole API-model set) | §Pitfall 7 (layout transitions touch the layout manager); WinUI `ThemeAnimations.cpp` (1258), `ThemeGenerator.cpp` (900), `LayoutTransition_partial.cpp` (2336) |
| ANIM-04 | UI-thread animation everywhere, dependent/independent seam kept | WinUI `animation.cpp:1196-1210, 1327-1470` (`IsAllowedDependentAnimation`, `ShouldTickOnUIThread`) |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

Global (`~/.claude-personal/CLAUDE.md`) and project (`.claude/CLAUDE.md`) directives the planner must honour:

- **Done means it builds and the relevant tests pass**; show results; never claim done with red tests or skipped steps.
- **No new dependencies without asking.** D-12: none anticipated; nothing in this research needs one.
- **One upstream file to one Rust file**, header citing upstream files and SHA (`Port of:` / `Implements:` / `Tests:`), upstream tests ported with the code, **no `todo!()`/`unimplemented!()`/unwaived `#[ignore]`** (clippy `todo`/`unimplemented`/`ignore_without_reason` = deny; `cargo xtask stub-gate`).
- **Conventional Commits**; no push / force-push / PR without asking. Executors work in `X:\src\uno-rust-wt\NN-NN` worktrees on a branch per plan.
- **Binary-size rules from the first file:** no per-type startup registration, thin generics over one non-generic core, function pointers over stored closures, one type-erased observer, optional subsystems behind Cargo features.
- `forbid(unsafe_code)` everywhere except `uno-base`, `uno-capi` and the Skia FFI crates; no `RefCell` borrow held across a callback (ADR 0003).
- Core is single-threaded, pump-driven, never reads the clock (`cargo xtask core-purity` forbids `thread::spawn`, `thread::Builder`, `thread::sleep`, `Instant::now`, `SystemTime` in `crates/*/src` except hosts and `uno-skia-sys`).
- Generated outputs are checked in and drift-checked (`cargo run -p api-gen -- check`, `cargo xtask capi-header-check`); new public types get append-only `ids.lock` IDs via `overrides.json`.
- GSD workflow: work goes through `/gsd-execute-phase` (one `gsd-executor` per plan).
- Workspace `Cargo.toml` comment: "parallel plans never edit this file" — so every new crate and workspace dependency entry for Phase 4 must be added **once, in a Wave 0 plan** before parallel plans start.

## Summary

Phase 4 adds four subsystems on top of a property store that already has every precedence level this phase writes to: `Local`, `Style`, `BuiltInStyle`, template-bound local values, and the animation modifier (`set_animated_value` / `clear_animated_value` / `get_animation_base_value`). The theme walk with per-object listeners, the template namescope tables (with a member → templated-parent map), the pump-driven dispatcher, change-notifying collections, `ContentPresenter`/`ItemsPresenter` layout, and the generated metadata for almost every Phase 4 type are already in the repo. Most of the work is new code: resource dictionaries and lookup, theme references, styles, the timing engine, binding, template instantiation and VSM. It plugs into a small number of seams in `uno-props` and `uno-element`.

Research turned up four facts that change the plan relative to CONTEXT.md:
1. **The API model already has most of the types D-10 lists as missing.** `ResourceDictionary` (874), `VisualStateManager` (913, with `GoToState`), `VisualStateGroup` (912, with `CurrentStateChanging`/`CurrentStateChanged`), `VisualState` (910), `Setter` (17), `StateTrigger` (889), `VisualTransition` (914), `RelativeSource` (502), `BindingOperations` (483) and `DebugSettings` (508) are present. Only `Application`, the markup-extension types and the protected `Control.DefaultStyleKey` are missing.
2. **WinUI's `Application` has no `ActualTheme`, `ActualThemeChanged` or `HighContrast` members.** Its IDL is `Resources`, `DebugSettings`, `RequestedTheme`, `FocusVisualKind`, `HighContrastAdjustment`, `UnhandledException`, `Exit`, `Current`, `Start`, `LoadComponent`, `OnLaunched`.
3. **`BindingFailed` is an event on `DebugSettings`, not on `Application`.**
4. **In WinUI, `Application.RequestedTheme` cannot be set after the app has loaded** (`E_NOT_SUPPORTED`).

D-01 and D-04 are locked and costly to reverse, so the planner must put these to the owner (see Open Questions 1-3) rather than diverge silently.

The main architectural choice is the crate split. Recommendation: three new crates **below** `uno-element` (`uno-styling`, `uno-anim`, `uno-binding`), each depending only on `uno-base`/`uno-meta`/`uno-props`/`uno-types`, the same way `uno-text`/`uno-imaging` sit below `uno-element` today. Anything that builds or walks the element tree goes in `uno-element`: template instantiation, `Control.ApplyTemplate`, `TemplateBinding` wiring, VSM, theme animations and transitions, and `frame()` ticking the time manager. To avoid upward calls, three small foundation changes go into `uno-props` first: the namescope module moves down from `uno-element` (it depends only on `uno-base` + `uno-props`), a per-object **property-expression map** is added (WinUI's theme-resource map and DXaml expressions, behind one `dyn` trait), and a diagnostics sink is added.

**Primary recommendation:** Start with one Wave 0 foundations plan: crate scaffolding plus workspace deps, the namescope move, the expression map, the diagnostics sink, an internal read-only setter, `StructValue::TimeSpan`/`RepeatBehavior`, a theme walk that visits property-held objects, and the API-model patches. Then run resources, the animation engine and the binding engine in parallel, then styles and theme references, then templates, then VSM and items templates. Port WinUI's algorithms (`ResourceResolver.cpp`, `Theming.cpp`, `Timeline.cpp`, `storyboard.cpp`, `CVisualStateManager2.cpp`, `BindingExpression_Partial.cpp`) file for file, and use Uno's code-built unit tests as the test queue.

## Architectural Responsibility Map

The "tiers" here are the crate layers of the native core (there is no browser/server split in this phase).

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Precedence store, animation modifier, template-bound bit | `uno-props` (exists) | — | `property_system.rs` already implements Local > Style > BuiltInStyle > Default plus the modifier |
| Property-expression map (ThemeResource refs, BindingExpression, TemplateBindingExpression) | `uno-props` (new `expression.rs`) | `uno-styling`, `uno-binding`, `uno-element` implement the trait | `set_value` must detach a theme ref / one-way binding (WinUI `PropertySystem.cpp:1893-1894`) without calling upward |
| Diagnostics sink (strict flag + records) | `uno-props` (new) | every upper crate reports | lowest crate all reporters share; D-06 |
| Namescope (find name, templated parent) | `uno-props` (moved from `uno-element`) | `uno-element` re-exports | needed by Storyboard `TargetName`, `ElementName`, `RelativeSource TemplatedParent`, template-scoped resource walk |
| Theme walk incl. property-held objects (brushes) | `uno-props/theming.rs` (extend) | `uno-styling` re-resolves via the expression trait | WinUI `NotifyThemeChangedCoreImpl` visits sparse DO values |
| ResourceDictionary, lookup, ThemeDictionaries, `RequestedThemeForSubTree` | `uno-styling` (new) | `uno-element` supplies the `FrameworkElement.Resources` walk | pure DO-level data plus algorithm |
| Style / Setter / sealing / BasedOn / implicit + built-in style apply | `uno-styling` | `uno-element` (FE `Style` change hook, Control Enter) | writes at `BaseSource::Style` / `BuiltInStyle` |
| Application (minimal), system settings, DebugSettings events | `uno-styling` | hosts push settings | D-01/D-02 |
| Timing engine, Storyboard, From/To/By + key-frame animations, easing, TimeManager | `uno-anim` (new) | `uno-element::frame` ticks it | writes through `set_animated_value` |
| Binding engine (paths, modes, converters, BindableObject, ExternalObjectReference) | `uno-binding` (new) | `uno-element` activates on Enter | D-03 |
| FrameworkTemplate / TemplateFactory / instantiation / TemplateBinding / OnApplyTemplate / GetTemplateChild | `uno-element` | `uno-styling` (template resource scope) | builds trees, needs live-tree Enter and layout |
| VisualStateManager, StateTriggers, VisualTransition | `uno-element` | `uno-anim` (storyboards) | needs template root (`GetFirstChild`), window size for `AdaptiveTrigger` |
| Theme animations, ThemeTransitions, TransitionCollection, layout transitions | `uno-element` | `uno-anim` | targets `CompositeTransform`/`Opacity` (element types); layout transitions hook `LayoutManager` |
| Minimal ItemsControl item → container (ItemTemplate, ItemContainerStyle, ItemsPanel) | `uno-element` | `uno-binding` (DataContext) | `items_presenter.rs` explicitly deferred "ItemsControl coupling" to Phase 4 |
| System settings source (high contrast, accent, base theme) | `uno-host-win32` / `uno-host-headless` | `uno-styling` receives | D-02; core reads no OS state |

## Standard Stack

### Core
No new external crates. Everything is ported code on the existing workspace pins.

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `uno-props` (in-repo) | workspace | property store, theme walk, (new) expression map, diagnostics sink, namescope | already owns precedence and the animation modifier `[VERIFIED: crates/uno-props/src/property_system.rs:54-64]` |
| `uno-element` (in-repo) | workspace | templates, VSM, theme transitions, items host | already owns Control/ContentControl/presenters/live tree |
| `smallvec` | =1.16.6 | small collections (setter lists, path steps) | already a workspace pin `[VERIFIED: Cargo.toml]` |
| `bitflags` | =2.13.2 | flag sets (expression state, timeline flags) | already a workspace pin `[VERIFIED: Cargo.toml]` |

### New in-repo crates (Claude's discretion, recommended)
| Crate | Depends on | Purpose |
|-------|-----------|---------|
| `uno-styling` | uno-base, uno-meta, uno-props, uno-types | ResourceDictionary, resolver, ThemeResource reference, Style/Setter, Application, system settings, DebugSettings |
| `uno-anim` | uno-base, uno-meta, uno-props, uno-types | Timeline/Storyboard/animations/key frames/easing/TimeManager |
| `uno-binding` | uno-base, uno-meta, uno-props, uno-types (+ uno-styling for `TargetNullValue` theme refs only if needed) | PropertyPath parser, BindingExpression, converters, BindableObject, ExternalObjectReference |

`uno-element` gains `uno-styling`, `uno-anim`, `uno-binding` as dependencies. **No new crate may depend on `uno-element`.**

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| subsystems below `uno-element` | crates above `uno-element` with late-bound hooks (WinUI `FxCallbacks` style) | each hook must be installed at runtime; a forgotten install silently disables templates; reject |
| moving namescope into `uno-props` | name-resolver function pointer installed per thread | same install fragility; the move is mechanical (namescope imports only `uno_base` and `uno_props::DependencyObject`) `[VERIFIED: grep of crates/uno-element/src/namescope/*.rs imports]` |
| `Value::Bindable(..)` variant for Rust view-models | `ExternalObjectReference` DO wrapping `Rc<dyn BindableObject>` in `class_data` | a new `Value` variant changes the ABI value-kind set (ABI-03); the wrapper is what WinUI does (`ExternalObjectReference_partial.cpp` exists at the pin) `[VERIFIED: git ls-tree 14364e6c]` |
| everything in `uno-element` | — | `uno-element` is already ~70 modules; engines that need no tree stay out |

**Installation:** none (no external packages).

## Package Legitimacy Audit

This phase installs no external packages (D-12; easing, interpolation and path parsing are hand-ported arithmetic and string code from WinUI).

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| *(none)* | — | — | — | — | — | — |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none

## Architecture Patterns

### System Architecture Diagram

```
 host pump (now_ns) ──► uno-element::composition_target::frame(root, factory, now_ns)
                              │
                              ├─(1) uno-anim TimeManager::tick(now_ns)      [new; today `let _ = now_ns;`]
                              │        │ per active timeline: ComputeState → progress → interpolate/ease
                              │        └─► DependencyObject::set_animated_value / clear_animated_value
                              │                 (uno-props modifier; FillBehavior=Stop → clear → base value back)
                              ├─(2) update_layout(root)
                              │        └─ FrameworkElement::measure_core
                              │              └─ Control InvokeApplyTemplate (once, if no template child)
                              │                    resolve Template (Local > Style > BuiltInStyle)
                              │                    → TemplateFactory::instantiate(&mut TemplateContext)
                              │                    → template namescope + templated parent registered
                              │                    → TemplateBinding expressions attached (set_template_bound)
                              │                    → VisualStateGroups found on template root
                              │                    → class OnApplyTemplate (GetTemplateChild by part name)
                              └─(3) visual sync → record → commit snapshot

 element enters live tree (live_tree::enter)
     ├─ theming::apply_enter_theme                          (exists)
     ├─ expression map: UpdateAllThemeReferences            (new — re-resolve ThemeResource refs up the tree)
     ├─ Control: ApplyBuiltInStyle via DefaultStyleKey      (new — generic dictionary lookup)
     ├─ bindings: activate (DataContext / ElementName / TemplatedParent sources)
     └─ VSM: InitializeStateTriggers

 RequestedTheme change / system base-theme change (host → system settings)
     └─ theming::notify_theme_changed walk (pre-order, iterative)
           per node: expression map → ThemeResource refs re-resolve under RequestedThemeForSubTree
                     property-held DO values (brushes, transforms) walked too        (new)
                     FrameworkElement: ActualTheme changes → ActualThemeChanged     (new)

 {Binding} on target DP
     source: Source | ElementName (namescope) | RelativeSource Self/TemplatedParent | inherited DataContext
       → PropertyPath steps (name / attached / int indexer / string indexer)
           each step subscribes to BindableObject change notification
       → leaf value → Converter → TargetNullValue/FallbackValue → set at Local (binding expression owns it)
       TwoWay: target change (UpdateSourceTrigger) → ConvertBack → BindableObject::set
       failure → diagnostics record (always) + DebugSettings.BindingFailed (when tracing enabled)

 GoToState(control, "PointerOver", useTransitions)
     template root's VisualStateGroups → find state (missing → return false, nothing raised)
       → CurrentStateChanging → transition storyboard (VisualTransition/generated) → state storyboard
       → setters via set_animated_value (old state's setters cleared) → CurrentStateChanged
```

### Recommended Project Structure
```
crates/
├── uno-props/src/
│   ├── expression.rs            # NEW: per-object PropertyIndex → Rc<dyn PropertyExpression> map
│   ├── diagnostics.rs           # NEW: strict flag + DiagnosticRecord list (D-06)
│   ├── namescope/               # MOVED from uno-element (re-exported there)
│   └── theming.rs               # EXTEND: walk property-held DOs; expression refresh
├── uno-styling/src/             # NEW crate
│   ├── resource_dictionary.rs   # ResourceDictionary.cpp + ResourceDictionary_partial.cpp
│   ├── resource_resolver.rs     # components/resources/ResourceResolver.cpp
│   ├── scoped_resources.rs      # ScopedResources.cpp (template definition scope)
│   ├── theme_resource.rs        # components/theming/ThemeResource.cpp (+ ThemeResourceExpression.cpp)
│   ├── framework_theming.rs     # components/theming/FrameworkTheming.cpp (system settings, accent, HC)
│   ├── style.rs, setter.rs, setter_base_collection.rs
│   ├── default_styles.rs        # DefaultStyles.cpp (generic dictionary registry by library)
│   ├── application.rs           # FrameworkApplication_Partial.cpp (minimal, D-01)
│   └── debug_settings.rs        # DebugSettings_Partial.cpp + DebugOutput.cpp
├── uno-anim/src/                # NEW crate
│   ├── timeline.rs, storyboard.rs, parallel_timeline.rs, time_manager.rs
│   ├── animation.rs, double_animation.rs, color_animation.rs, point_animation.rs
│   ├── key_frame*.rs, object_animation_using_key_frames.rs
│   ├── easing_functions.rs, key_spline.rs, repeat_behavior.rs
├── uno-binding/src/             # NEW crate
│   ├── bindable_object.rs       # D-03 trait + DependencyObject blanket impl
│   ├── external_object_reference.rs
│   ├── property_path_parser.rs, property_path_listener.rs, *_path_step.rs
│   ├── binding.rs, binding_expression.rs, relative_source.rs, binding_operations.rs
│   └── default_value_converter.rs, dynamic_value_converter.rs
└── uno-element/src/
    ├── framework_template.rs, control_template.rs, data_template.rs, items_panel_template.rs
    ├── template_binding_expression.rs, control.rs (extend), content_presenter.rs (extend)
    ├── visual_state_manager.rs, visual_state_group.rs, visual_state.rs, visual_transition.rs,
    │   state_trigger*.rs, adaptive_trigger.rs
    ├── theme_animations.rs, theme_generator.rs, transition_target.rs, layout_transition.rs
    └── items_control.rs (minimal, Open Question 6)
```

### Pattern 1: Foundation seams in `uno-props` (Wave 0)

**What:** the small changes every later plan depends on. All are additive.

- **F-1 Expression map.** Add a per-object slot like the existing `render_state`/`layout_state` slots `[VERIFIED: crates/uno-props/src/dependency_object.rs:76-91]`, holding `PropertyIndex → Rc<dyn PropertyExpression>`. In `set_local` (the non-template-bound path) and `clear_value`, detach the property's expression, mirroring WinUI `UpdateEffectiveValue`: "If this DP had an associated theme reference, clear it because a new value has been set. `ClearThemeResource(args.m_pDP);`" `[VERIFIED: git show 14364e6c:src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp:1893-1894]`. The trait carries `on_detach`, `on_theme_changed`, `on_enter`/`on_leave` and a "writes from the expression itself" guard, so a binding's own write does not detach it.
- **F-2 Diagnostics sink.** A thread-local `strict: bool` plus `Vec<DiagnosticRecord { kind, target: Weak<DO>, property: Option<PropertyIndex>, key_or_path: Rc<str>, reason }>`, with `set_strict`, `take_records`. Kinds: `TemplatePartMissing`, `VisualStateMissing`, `TemplateBindingUnresolved`, `ThemeResourceUnresolved`, `StoryboardTargetUnresolved`, `BindingPathBroken`, `BindingConvertFailed`, `BindingSetterFailed`. Permissive behaviour never changes; strict only records (D-06).
- **F-3 Namescope move** to `uno-props` with `pub use` re-exports from `uno_element::namescope` so `crates/uno-element/tests/namescope.rs` keeps compiling.
- **F-4 Theme walk over property values.** `theming.rs` today walks only `for_each_child` children `[VERIFIED: crates/uno-props/src/inherited_properties.rs:109-115]`. WinUI also notifies every object-valued sparse property: "If property value is an object, notify it that theme has changed … Any DependencyObject property that happens to be a UIElement in the visual tree is skipped" `[VERIFIED: Theming.cpp NotifyThemeChangedCoreImpl, git show 14364e6c]`. Without this, a `SolidColorBrush` whose `Color` is a ThemeResource never updates (success criterion 2: "on brushes").
- **F-5 `StructValue` additions.** `Timeline.BeginTime` is `value_kind: 10, value_type: 936` (TimeSpan) and `RepeatBehavior` is `value_kind: 10, value_type: 746` `[VERIFIED: crates/uno-meta/src/generated.rs:22062,22065]`, but `StructValue` has no `TimeSpan` or `RepeatBehavior` arm `[VERIFIED: crates/uno-props/src/value.rs:37-49 — variants Point, Size, Rect, Thickness, CornerRadius, Color, GridLength, Duration, KeyTime, Matrix, FontWeight]`. Add both, and a `uno-types` `RepeatBehavior` type (port of `RepeatBehavior.cpp`). WinUI `BeginTime` is nullable (`IReference<TimeSpan>`), so null must be legal for it `[ASSUMED]`.
- **F-6 Internal read-only setter.** `check_writable` rejects `PROP_FLAG_READ_ONLY` `[VERIFIED: property_system.rs:373-381]`. `FrameworkElement.ActualTheme` is `flags: 10` (read-only + public) `[VERIFIED: generated.rs:6355]`, and `VisualStateGroup.CurrentState` and every `*TemplateSettings` property are read-only too. Add a crate-visible `set_value_internal` that skips only the read-only check, so their change callouts fire. The existing `default_value` hook pattern cannot fire change notifications.

### Pattern 2: Resource lookup (RES-01)

**WinUI order** `[CITED: components/resources/ResourceResolver.cpp @14364e6c, comments at :119-190, :284-336, :705-780, :819-900]`:
1. The element's own `Resources`, then up the parent chain (each dictionary: its own entries before merged dictionaries; merged dictionaries are searched **last-merged first**; then the active `ThemeDictionaries` entry).
2. A template member resolves first in the scope where the template was **defined** (saved parser context; for code-built templates this is the resource scope captured in `TemplateContext`, D-05), never walking past the templated parent.
3. `Application.Resources` (merged + theme dictionaries for the current `RequestedThemeForSubTree`).
4. Framework theme resources (`themeresources` / generic.xaml data, Phase 6 for the real Fluent data).

**Implicit style lookup** (`ResourceResolver.cpp:819-900`): walk the parent chain for a key equal to the type. For non-Control elements that have a templated parent, stop at the template root. Then use Application resources for controls, and for non-controls that are not template parts.

**Key representation (discretion):** a `ResourceKey { String(Rc<str>) | Type(TypeIndex) }` with string keys interned per thread. Type keys cover implicit styles and `DataTemplateKey`. Lazy values become a `fn(&ctx) -> Value` factory per entry. `x:Shared=false` creates a fresh value on each lookup; the default (shared) creates it once and caches it.

**Merge cycles throw:** Uno's `Given_ResourceDictionary_MergeCycle.cs` asserts `When_Dictionary_Merged_Into_Itself_Then_Throws`, `When_Dictionaries_Merged_Into_Each_Other_Then_Throws`, `When_Ancestor_Merged_Into_Descendant_Then_Throws`, `When_Dictionary_Replaced_By_Itself_Then_Throws`, and `When_Same_Dictionary_Merged_Into_Two_Parents_Then_Allowed` `[VERIFIED: uno@2644c82a6f file, grep]`.

### Pattern 3: ThemeResource as a per-object reference (RES-02, RES-05)

WinUI stores `CThemeResource` references in a per-object map (`SetThemeResource`/`ClearThemeResource`, `depends.cpp:1473-1540`). `SetThemeResourceBinding` resolves under the object's theme, sets the resolved value **at the property's current base value source**, then stores the reference. `UpdateAllThemeReferences` re-resolves every stored reference during a theme walk and on live Enter, looking the resource up the tree first (`FindNextResolvedValueNoRef`) `[VERIFIED: git show 14364e6c:src/dxaml/xcp/components/DependencyObject/Theming.cpp:260-400]`. The resolution theme comes from the core-global `RequestedThemeForSubTree`, which the walk pushes and pops (Theming.cpp:137-148).

Port it as: `ThemeResourceRef: PropertyExpression` in `uno-styling`, stored in the F-1 map. `on_theme_changed` re-runs the lookup and re-applies the value at the same `BaseSource` (Local or Style or BuiltInStyle). `StaticResource` is a one-shot lookup with no stored reference. `ActualTheme` follows the walk: set through F-6 and raise `ActualThemeChanged` from the FrameworkElement theme listener.

### Pattern 4: Style application (RES-03, RES-04)

- `FrameworkElement.Style` change → unapply the old style's setters at `BaseSource::Style` → apply the new, flattened `BasedOn` chain (base first, derived overrides) using `set_value_with_source(prop, v, BaseSource::Style)` `[VERIFIED: property_system.rs:499-518]`. Setter values that are ThemeResource refs go through Pattern 3 with `BaseSource::Style`. Binding-valued setters attach a binding expression.
- `Style.Seal()`: on first use, the style and its `BasedOn` chain become immutable. Modifying a sealed style throws (Uno `Given_Style.cs`: `When_Sealed_Style_Add_Setter`, `_Remove`, `_Setter_Update`, `_BasedOn_Sealed`, `_On_Apply`) `[VERIFIED: uno@2644c82a6f Given_Style.cs grep]`.
- **Built-in style** is applied in `CControl::EnterImpl` when live (`SupportsBuiltInStyles() && !m_fIsBuiltInStyleApplied` → `ApplyBuiltInStyle()`, under the element's theme), and StateTriggers are initialized there too `[VERIFIED: git show 14364e6c:src/dxaml/xcp/core/core/elements/Control.cpp:315-360]`. `ApplyBuiltInStyle` → `GetBuiltInStyle` → `FxCallbacks::Control_GetBuiltInStyle` → DXaml `DefaultStyles` (`StyleCache` keyed by `DefaultStyleResourceUri`, else assembly/namespace; framework styles from `Microsoft.UI.Xaml;component/themes/generic.xaml`) `[CITED: DefaultStyles.cpp:297-361, 489-575 @14364e6c]`.
- **Programmatic Generic.xaml for Phase 4:** a `default_styles` registry, `register_library_generic(library_key, ResourceDictionary)` plus a framework dictionary, keyed by `DefaultStyleKey` (a `TypeIndex`). Phase 6 fills it from the real XAML (RES-06). ContentControl needs a code-built default style in Phase 4 (the `awaiting:phase4:templates` ContentControl rows depend on it). WinUI's is: `<Style TargetType="ContentControl">` with `HorizontalContentAlignment=Left`, `VerticalContentAlignment=Top` and a `ControlTemplate` holding one `ContentPresenter` whose `Content`, `ContentTemplate`, `Margin`(=Padding), `ContentTransitions`, `HorizontalAlignment`(=HorizontalContentAlignment) and `VerticalAlignment`(=VerticalContentAlignment) are `TemplateBinding`s; `ContentPresenter`'s style sets `HorizontalAlignment=Left`, `VerticalAlignment=Top` `[VERIFIED: git show 14364e6c:src/dxaml/xcp/dxaml/themes/generic.xaml:7145-7166]`.
- `DefaultStyleKey` is not in the model (protected DP). Add it with an `overrides.json` patch, or keep it as Rust-only class state (Open Question 4).

### Pattern 5: Template application (TMPL-01/02/05)

- **When:** `CFrameworkElement::MeasureCore` calls `InvokeApplyTemplate` before measuring ("Templates should be applied here.") unless the element is in a layout transition `[VERIFIED: framework.cpp:1474-1498 @14364e6c]`. `ApplyTemplate` is a no-op when the element already has a template child, rejects circular templated-parent chains with `E_INVALIDARG`, and validates `TargetType` `[VERIFIED: framework.cpp:1314-1360]`. `OnApplyTemplate` fires only for `CControl` (framework.cpp:1199-1237). Hook it into `uno-element::framework_element::measure_core` `[VERIFIED: framework_element.rs:204]`.
- **Recipe (D-05):** `pub struct TemplateFactory { instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>, ctx: Option<Rc<dyn Any>> }`. `TemplateContext` carries the templated parent, the template namescope (`TemplateNamescope::new(owner)` already exists and registers the templated parent), the definition resource scope, and helpers `register_name`, `template_bind(target, target_prop, source_prop)` and `set_visual_state_groups(root, groups)`.
- **TemplateBinding:** WinUI `CControl::SetTemplateBinding` / `RefreshTemplateBindings` `[CITED: Control.cpp:460-520, 880-960]`. On a source-property change it writes the target with `set_template_bound` `[VERIFIED: property_system.rs:488-494]`. An explicit local set stops it (already handled by `stop_template_binding`).
- **GetTemplateChild** looks the name up in the control's template namescope and returns null if it is missing `[CITED: Control.cpp:277-293]`. In strict mode it also records `TemplatePartMissing` (D-06).
- **Template root** = the control's first visual child (`GetFirstChildNoAddRef`, used by the VSM actuator) `[VERIFIED: CVisualStateManager2.cpp:100-101]`.
- **DataTemplate / selector:** `ContentPresenter` uses `ContentTemplate` → `ContentTemplateSelector.SelectTemplate(item, container)` → implicit `DataTemplateKey` lookup. The realised root's DataContext is the content item. `DataTemplateSelector` is a class with overridable `SelectTemplate` (two overloads in the model) `[VERIFIED: uno-api.json DataTemplateSelector id 263 methods]`, so a class vtable slot `select_template_core` is needed.

### Pattern 6: VisualStateManager (TMPL-04)

- `GoToState`: find the template root's group collection. If the state is missing, `*succeeded = false` and nothing else happens. If it is already the current state and `useTransitions == false`, snap storyboards to their end and reevaluate setters. Otherwise `actuator.ChangeVisualState(group, current, new, useTransitions)` `[VERIFIED: git show 14364e6c:src/dxaml/xcp/components/vsm/CVisualStateManager2.cpp:66-130]`. `CustomVisualStateManager` (attached on the template root) intercepts through `GoToStateCore` (`VisualStateManager_Partial.cpp:364-430`).
- **Setters apply at animation precedence:** `targetObject->SetAnimatedValue(targetProperty, setterValue, originalSetter)` / `ClearAnimatedValue` `[VERIFIED: VisualStateSetterHelper.cpp:186,192 @14364e6c]`. Use the existing `set_animated_value`/`clear_animated_value`. `Setter.Target` (`Name.Property`) resolves through the template namescope.
- **Transition choice** (Uno `Given_VisualStateGroup_FindTransition.cs`, 5 tests): an exact From+To match wins, then From-only, then To-only, then none `[VERIFIED: test names read]`.
- Events: `VisualStateGroup.CurrentStateChanging` / `CurrentStateChanged` are in the model `[VERIFIED: uno-api.json VisualStateGroup events]`. They are raised from DXaml `VisualStateManager::RaiseCurrentStateChanging/ChangedImpl` (`VisualStateManager_Partial.cpp:18-64`).
- One active animation per (object, property): starting a new one removes the old (`pTimeManager->GetAnimationOnProperty` / `ClearAnimationOnProperty`) `[VERIFIED: VisualStateSetterHelper.cpp:134-143; animation.cpp:459-500]`.

### Pattern 7: Binding engine (BIND-01/02)

- **Source seam (D-03):** `trait BindableObject { fn get(&self, name) -> Option<Value>; fn set(&self, name, Value) -> Result; fn subscribe(&self, name, cb, ctx) -> Token; fn unsubscribe(..); fn index(&self, key: Index) -> Option<Value>; ... }`. The blanket impl for `DependencyObject` uses `uno_meta::metadata_api` name lookup and `register_property_changed_callback`. **Rust view-models** are wrapped in an `ExternalObjectReference` DO (class data holds `Rc<dyn BindableObject>`) so they fit in `Value::Object` and in the inherited `DataContext`. `DataContext` is `value_kind: 7, value_type: 0, flags: 12` (object, inherits, public) `[VERIFIED: generated.rs:6360]`, so it accepts any object.
- **Paths:** port `PropertyPathParser.cpp` (324 lines: dotted names, `(Owner.Attached)`, `[int]`, `["string"]`) and the step types (`PropertyAccessPathStep`, `IntIndexerPathStep`, `StringIndexerPathStep`) `[VERIFIED: file list + sizes @14364e6c]`. Each step re-subscribes when its source changes.
- **Pipeline:** leaf → `Converter.Convert` → null → `TargetNullValue`; unresolved path or conversion failure → `FallbackValue`; else the default value converter (`DefaultValueConverter.cpp`, 1111 lines). Modes `OneTime`/`OneWay`/`TwoWay` `[VERIFIED: uno-api.json BindingMode enum_values]`. `UpdateSourceTrigger` values `Default`/`Explicit`/`LostFocus`/`PropertyChanged` `[VERIFIED: uno-api.json]`. `LostFocus` needs focus, which is Phase 5. Implement `PropertyChanged` and `Explicit` (`BindingExpression.UpdateSource`) now and record `LostFocus` as `awaiting:phase5:focus`.
- **RelativeSourceMode** values `None`/`Self`/`TemplatedParent` `[VERIFIED: uno-api.json]`. TemplatedParent comes from the namescope root's member → templated-parent map (moved in F-3).
- **Activation:** bindings with an ElementName/DataContext source resolve on live Enter (ARCHITECTURE §2) and re-resolve when the DataContext changes.

### Pattern 8: Binding diagnostics (BIND-04)

WinUI: `BindingExpression::TraceSetterFailed` / convert-failed / path errors → `DebugOutput::LogBindingErrorMessage`, which writes debug output and raises `DebugSettings.BindingFailed` with `BindingFailedEventArgs.Message`, only when `IsLoggingForBindingEnabled()`. That is true when `DebugSettings.IsBindingTracingEnabled` (default `1`) and a debugger is present, or when there is no app `[VERIFIED: git show 14364e6c:src/dxaml/xcp/dxaml/lib/DebugOutput.cpp:42-110; DebugSettings_Partial.cpp:12]`. The core cannot check for a debugger, so the host/test policy (the D-06 sink) supplies "tracing active". The structured record is always written. Message text comes from WinUI string IDs (`TEXT_BINDINGTRACE_SETTER_FAILED`, `TEXT_BINDINGTRACE_CONVERT_FAILED`, …), and the planner should copy the template strings from the pinned resource file `[ASSUMED: location of the .resw/.rc string table not checked]`.

### Pattern 9: Timing engine (ANIM-01/02/04)

- **Clock:** `frame()` currently discards time: "Host-supplied time; animations arrive in a later plan. `let _ = now_ns;`" `[VERIFIED: crates/uno-element/src/composition_target.rs:45-47]`. WinUI ticks the time manager in `CCoreServices::Tick` ("Updates internal state (animations,events,etc) without drawing"), before drawing `[VERIFIED: xcpcore.cpp:4014-4058 @14364e6c]`. Put `TimeManager::tick(now_ns)` first in `frame()`, and expose `has_active_timelines()` / `next_tick_ns()` so hosts and the `DispatcherTimer`-style pump know to request another frame.
- **State machine:** port `CTimeline::ComputeState`/`ComputeCurrentClockState`/`ComputeLocalProgressAndTime`/`ComputeEffectiveDuration`/`FireCompletedEvent` (`Timeline.cpp`, 1328 lines) and `CStoryboard::Begin/Stop/Pause/Resume/Seek/SeekAlignedToLastTick/SkipToFill` (`storyboard.cpp`, 1431 lines) `[VERIFIED: function list @14364e6c]`. FillBehavior `Stop` → `clear_animated_value` brings the base value back. `HoldEnd` keeps the modifier.
- **Dependent/independent seam (ANIM-04):** `IsAllowedDependentAnimation()` is true for zero-duration animations and `ObjectAnimationUsingKeyFrames`. Otherwise a continuous animation ticks on the UI thread only if it is independent (`FindIndependentAnimationTargets`) or `EnableDependentAnimation` is set. A dependent animation without opt-in **does not tick** `[VERIFIED: animation.cpp:1196-1210, 1327-1470 @14364e6c]`. Keep the classification (target-property allow-list) and the no-op behaviour. Run every ticking animation on the UI thread (no compositor offload).
- **Handoff:** a new animation on the same (object, property) takes its base value from the running one (`ReadBaseValuesFromTargetOrHandoff`, animation.cpp:634) `[CITED]`.

### Anti-Patterns to Avoid
- **Storing a ThemeResource/Binding as the property's `Value`:** the store holds resolved values. References live in the expression map, and a local `set_value` detaches them (WinUI semantics).
- **Holding a store or expression-map borrow while resolving/converting:** converters, `BindableObject::get` and theme listeners can re-enter. Copy the `Rc<dyn PropertyExpression>` out, then call it (ADR 0003, Phase 2 CR-01).
- **Recursion over `BasedOn`, merged dictionaries, template chains or theme walks:** use explicit stacks plus cycle detection (Phase 2 did this for Enter/Leave and the theme walk; `tracking/deviations/02-13-iterative-enter-leave.md`).
- **Applying VSM setters at Local:** they must use the animation modifier, or they will overwrite user values and not revert.
- **Template application in `Arrange` or on property set:** only `MeasureCore` and explicit `ApplyTemplate()`.
- **Reading `Instant::now()` for storyboards:** `core-purity` fails the build. Time comes only from `tick(now_ns)`.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Precedence for style/animation/template-bound | new slots | `set_value_with_source`, `set_animated_value`, `set_template_bound` in `property_system.rs` | already ported with WinUI's `local_newer` / `stop_template_binding` rules |
| Theme propagation walk | a second walk | `uno_props::theming::notify_theme_changed` + listeners (extend per F-4) | iterative, guarded, already tested |
| Name lookup / templated parent | maps in styling/binding | `namescope` (`TemplateNamescope`, `NameScopeRoot::templated_parent`) | WinUI `components/namescope` port exists |
| Observable collection notifications | new collection | `observable_vector.rs` (`VectorChanged`, re-entrancy safe per 02-21) | already ported |
| Duration / KeyTime parsing and arithmetic | new code | `uno-types/src/duration.rs`, `key_time.rs` | ported with `Given_Duration` |
| Timer scheduling | own timers | `TimeManager::tick(now_ns)` from `frame()`; `uno-dispatch` for host wake | core-purity rule |
| Easing curves | approximations | port `EasingFunctions.cpp` (353 lines) exactly; Uno `Given_Ease.cs` (17 tests) as oracle | output values are asserted |
| String→value conversion in bindings | ad-hoc `parse` | port `DefaultValueConverter.cpp` + reuse `uno-types/string_conversions.rs` | WinUI conversion rules are specific |

**Key insight:** this phase's fidelity bugs come from ordering and precedence, not from algorithms. The existing store already encodes WinUI's ordering. The new code must route every write through it and must not invent a parallel store.

## Common Pitfalls

### Pitfall 1: Theme flip misses brushes and template internals
**What goes wrong:** elements recolor but a `SolidColorBrush` resource (or a brush inside an instantiated template) keeps the old color.
**Why:** the theme walk visits only tree children `[VERIFIED: inherited_properties.rs:109-115]`; WinUI also walks object-valued properties.
**How to avoid:** F-4. Include a brush-on-template-part consumer in the theme-flip suite (CONTEXT specifics; PITFALLS Pitfall 2).
**Warning signs:** a theme test passes on a `Border.Background` set directly but fails when the brush is a ThemeResource inside a template.

### Pitfall 2: Template applied but states never change
**What goes wrong:** GoToState returns false because groups are not found on the template root, or the template root is not the first child.
**How to avoid:** `set_visual_state_groups(root, ..)` in the recipe. In strict mode, record `VisualStateMissing`, and assert the record list is empty in the state-change suite (D-06).

### Pitfall 3: Borrow panics in re-entrant callbacks
**What goes wrong:** a converter or `OnApplyTemplate` sets a property on the same object while an expression map or class data borrow is held.
**How to avoid:** the "snapshot then call" pattern already used in `dispatch_change` `[VERIFIED: property_system.rs:699-718]`. Add a re-entrancy test per subsystem (Phase 2 CR-01).

### Pitfall 4: Recursion and cycles
Merged-dictionary cycles must error (Uno tests above). `BasedOn` cycles, a resource that resolves to itself, circular templated-parent templates (`framework.cpp:1328-1347`, `E_INVALIDARG`) and binding source loops all need explicit checks. Use iterative walks for deep chains.

### Pitfall 5: WinUI pin vs working tree
`X:\src\microsoft-ui-xaml` is checked out on `winui3/release/1.8-stable` (HEAD `61382c07e`), not the pin `[VERIFIED: git branch/log this session]`. Read every upstream file with `git show 14364e6c:<path>`, as Phase 3 did. Opening files in the working tree cites the wrong version.

### Pitfall 6: Port-tracker tokens that never bite
`port-status --check` fails `awaiting:<plan-id>:…` entries only once `<plan-id>-SUMMARY.md` exists. A phase token (`awaiting:phase4:…`) is never enforced `[VERIFIED: tools/xtask/src/port_status.rs:535-563, 739-742]`. The 100+ existing `awaiting:phase4:*` entries (53 binding, 23 templates, 9 style, 6 animation, …) `[VERIFIED: grep this session]` should be re-dispositioned to the plan that owns them (e.g. `awaiting:04-06:binding`), so the gate fails if a plan finishes without porting them.

### Pitfall 7: Layout transitions are a layout-manager feature, not an animation feature
`EntranceThemeTransition`/`AddDeleteThemeTransition`/`RepositionThemeTransition`/`ReorderThemeTransition` run from the layout pass (`MeasureCore` checks `GetTransitioningElement()`, framework.cpp:1474-1480). WinUI keeps leaving elements alive in a `TransitionRoot` (`LayoutTransition_partial.cpp` 2336 lines, `TransitionRoot.cpp`, `TransitionTarget.cpp`). Budget this separately from `FadeIn`/`PointerDown`-style storyboard generators (`ThemeAnimations.cpp`, `ThemeGenerator.cpp`). It is the largest single item in D-07.

### Pitfall 8: Implements headers for types not in the model
`port-status` errors on an `Implements:` type absent from the model (`UNKNOWN_TYPE_IS_ERROR = true`) `[VERIFIED: port_status.rs:14-18]`. Land the `Application`/markup-type/`DefaultStyleKey` patches (Wave 0) before any file names them. Internal types (`ExternalObjectReference`, `ThemeResourceRef`) carry no `Implements:` line.

### Pitfall 9: Uno vs WinUI on application theme changes
Uno lets `Application.RequestedTheme` change at runtime (`SetExplicitRequestedTheme`, `OnRequestedThemeChanged`) `[VERIFIED: uno Application.cs:200-330, 647]`. WinUI throws `E_NOT_SUPPORTED` once the app has loaded `[VERIFIED: FrameworkApplication_Partial.cpp:984-991 @14364e6c]`. D-09 says WinUI wins, so an app-level flip in tests must go through the system base-theme change (D-02 provider), or be logged as a deviation (Open Question 3).

## Code Examples

### Existing precedence API the new code calls (verified)
```rust
// Source: crates/uno-props/src/property_system.rs:481-518, 573-613 (read this session)
object.set_value_with_source(prop, value, BaseSource::Style)?;      // Style setters
object.set_value_with_source(prop, value, BaseSource::BuiltInStyle)?; // default style
object.set_template_bound(prop, value)?;                              // TemplateBinding push
object.set_animated_value(prop, value)?;                              // storyboards + VSM setters
object.clear_animated_value(prop)?;                                   // FillBehavior=Stop / state exit
let base = object.get_animation_base_value(prop);                     // From default for animations
```

### Theme listener hook (verified signature)
```rust
// Source: crates/uno-props/src/theming.rs:49-50, 87-103
pub type ThemeChangedFn =
    fn(ctx: *mut c_void, sender: &DependencyObject, old_theme: Theme, new_theme: Theme);
pub fn register_theme_changed_listener(object: &DependencyObject, callback: ThemeChangedFn, ctx: *mut c_void) -> u64;
// `Theme` variants: None = 0, Light = 1, Dark = 2 (theming.rs:38-45). There is no HighContrast
// variant: HC selection is a ThemeDictionaries key choice driven by the system-settings provider.
```

### Recipe shape (D-05; illustrative, discretion)
```rust
// uno-element/src/framework_template.rs (new) — fn pointer + optional context, no stored closure
pub struct TemplateFactory {
    pub instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    pub ctx: Option<Rc<dyn Any>>,
}
fn button_like_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root);
    cx.template_bind(&root, PropertyIndex(PROP_BORDER_BACKGROUND), PropertyIndex(PROP_CONTROL_BACKGROUND));
    // groups/states built in code and attached via VisualStateManager.VisualStateGroups
    root
}
```
`PROP_BORDER_BACKGROUND` is `[ASSUMED]` by name (not opened this session). `PROP_CONTROL_TEMPLATE = 28`, `PROP_FRAMEWORKELEMENT_STYLE = 129`, `PROP_FRAMEWORKELEMENT_RESOURCES = 3130`, `PROP_FRAMEWORKELEMENT_DATACONTEXT = 118`, `PROP_VISUALSTATEMANAGER_VISUALSTATEGROUPS = 4397`, `PROP_STYLE_BASEDON = 158`, `PROP_SETTER_PROPERTY = 145`, `PROP_SETTER_VALUE = 147`, `PROP_TIMELINE_BEGINTIME = 3815`, `PROP_TIMELINE_DURATION = 3816`, `PROP_TIMELINE_REPEATBEHAVIOR = 3818` `[VERIFIED: crates/uno-meta/src/generated.rs:336,532,531,512,5416,577,554,556,4842,4843,4845]`.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Uno: theme updates via `ResourceBinding`/`UpdateThemeBindings` per object | WinUI: per-object theme-reference map + theme walk + `RequestedThemeForSubTree` | WinUI pin `14364e6c` | port WinUI's (D-09); Uno tests still apply |
| WinUI composition (independent) animations | UI-thread ticking with the classification kept | this port (ANIM-04) | ANIM-05 (compositor thread) is v2 `[VERIFIED: REQUIREMENTS.md:157]` |
| XAML-built templates/styles | code-built recipes (D-05/D-08) | this phase | Uno XAML-based tests are translated to code with citations |

**Deprecated/outdated:** none relevant.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `Timeline.BeginTime` accepts null (WinUI `IReference<TimeSpan>`) | Pattern 1 F-5 | wrong null validation for BeginTime; small |
| A2 | Binding error message templates live in a pinned string table the planner can copy | Pattern 8 | message text differs from WinUI; diagnostics still recorded |
| A3 | `PROP_BORDER_BACKGROUND` constant name | Code Examples | compile fix only |
| A4 | Moving namescope to `uno-props` causes no port-status churn beyond file paths | Standard Stack | tracker report paths change; re-capture is cheap |
| A5 | WinUI's resolution of `x:Shared`/lazy entries matches the factory-per-entry model for code-built dictionaries | Pattern 2 | Uno `Given_ResourceDictionary` laziness tests may need adjustment |

## Open Questions (RESOLVED)

1. **RESOLVED (CONTEXT D-01a, owner-confirmed 2026-12-17; implemented by 04-01 model patch and 04-05 runtime): Application surface (D-01 vs WinUI IDL).**
   - What we know: the pinned IDL `Application` has `Resources`, `DebugSettings`, `RequestedTheme`, `FocusVisualKind`, `HighContrastAdjustment`, `UnhandledException`, `Exit()`, `Current`, `Start`, `LoadComponent`, `OnLaunched` (+ UWP-feature members). It has **no** `ActualTheme`, `ActualThemeChanged` or `HighContrast` `[VERIFIED: git show 14364e6c:src/dxaml/xcp/dxaml/idl/winrt/core/microsoft.ui.xaml.coretypes2.idl:703-749]`. Uno has the same public shape (`ActualElementTheme` is internal) `[VERIFIED: uno Application.cs:166-346]`. XamlOM declares `Application` (`OM/Microsoft.UI.Xaml.cs:3163`), but the extractor did not emit it.
   - Recommendation: add `Application` with the IDL members Phase 4 needs (`Current`, `Resources`, `RequestedTheme`, `DebugSettings`, `HighContrastAdjustment`) as public API-model members. Keep actual theme and high-contrast state **internal** (not projected) and fed by the D-02 provider. Expose `ActualTheme`/`ActualThemeChanged` through `FrameworkElement` (already in the model) `[VERIFIED: uno-api.json FrameworkElement properties/events]`. Because D-01 is locked and costly, the planner must put this before the owner as a `checkpoint:decision` in the API-model task.
2. **RESOLVED (CONTEXT D-04a, owner-confirmed; implemented by 04-05 DebugSettings and 04-07 raise): BindingFailed host (D-04).** WinUI raises it on `DebugSettings` (already in the model with `BindingFailed` and `XamlResourceReferenceFailed` events) `[VERIFIED: uno-api.json DebugSettings; DebugOutput.cpp:101-107]`. Recommendation: `Application.DebugSettings.BindingFailed`. This is a wording correction of D-04, to be confirmed with the owner. `XamlResourceReferenceFailed` is the natural WinUI event for unresolved ThemeResource keys.
3. **RESOLVED (CONTEXT D-13, owner-confirmed: runtime set allowed with a tracking/deviations entry; implemented by 04-05, tested by 04-14): "Flip RequestedTheme at application level" (success criterion 2).** WinUI forbids a runtime set (Pitfall 9). Recommendation: an app-level flip = the system base theme changing through the provider while `Application.RequestedTheme` is unset. Optionally allow Uno's runtime set and log a `tracking/deviations` entry. Owner choice.
4. **RESOLVED (added to the API model as a protected `Control.DefaultStyleKey` member patch in 04-01, consumed by 04-08; D-10): `DefaultStyleKey`:** add it to the API model as a protected member (its projection matters for C# subclasses in milestone two), or keep it Rust-only class state for now? Recommend adding it with a `set_member`/`add` patch, because foreign subclasses will need it.
5. **RESOLVED (04-10: F-6 mechanism plus `ToolTipTemplateSettings` as the test vehicle, as recommended): TemplateSettings test vehicle (TMPL-03).** Every `*TemplateSettings` type in the model belongs to a Phase 7-8 control (AppBar, ComboBox, ToolTip, SplitView, ToggleSwitch, …) `[VERIFIED: uno-api.json list]`. Recommendation: Phase 4 delivers the mechanism (internal read-only set F-6, binding through `TemplateSettings.X` with RelativeSource TemplatedParent) and ports one small settings class (`ToolTipTemplateSettings`: `FromHorizontalOffset`, `FromVerticalOffset`) as the test vehicle. The owning controls fill values in Phases 7-8.
6. **RESOLVED (04-13: minimal non-virtualizing ItemsControl with GroupStyle storage; virtualization and grouping data stay Phase 7): How much ItemsControl in Phase 4 (TMPL-05).** `ItemTemplate`, `ItemContainerStyle`, `ItemsPanel` and `GroupStyle` are `ItemsControl` properties; virtualization is Phase 7. Recommendation: a minimal non-virtualizing `ItemsControl` (Items/ItemsSource → `ContentPresenter` containers, ItemTemplate/Selector, ItemContainerStyle, ItemsPanelTemplate → panel via `ItemsPresenter`, GroupStyle stored and applied to group headers only if `IsGrouping`). The full `ItemsControl_Partial.cpp` (4037 lines) stays in Phase 7. Confirm the boundary when planning.
7. **RESOLVED (04-09: the API-model list is authoritative per D-07 "any others present"; ConnectedAnimation* excluded): D-07 entries not in the model.** "SlideIn/SlideOut", "Continuum" and "DropTarget transition" are named in D-07, but the model has no such types. It has `DrillIn/DrillOut`, `DragItem/DragOver`, `SplitOpen/SplitClose`, `SwipeBack/SwipeHint`, `EdgeUIThemeTransition`, `PopupThemeTransition`, `PaneThemeTransition`, `NavigationTransitionInfo` (base only), `BrushTransition`, `ScalarTransition` and `Vector3Transition` `[VERIFIED: uno-api.json scan]`. D-07 says "any others present", so the model list is authoritative. `ConnectedAnimation*` is in the animation namespace but is not a theme animation. Recommend excluding it and asking the owner.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust toolchain | all | ✓ (at `~/.cargo/bin`, not on the Git-Bash PATH by default) | cargo/rustc 1.100.1, pinned by `rust-toolchain.toml` | prepend `$HOME/.cargo/bin` |
| WinUI clone at pin | port sources | ✓ | `14364e6c` object present; working tree on 1.8-stable | `git show 14364e6c:<path>` |
| Uno clone at pin | port sources + tests | ✓ | `2644c82a6f` | — |
| libSkiaSharp (fetch-skia.ps1) | golden tests only | ✓ (Phase 3 CI) | 4.158/159 | — |
| cbindgen | `capi-header-check` after API-model patches | ✓ (`~/.cargo/bin/cbindgen.exe`) | CI pins 0.29.4 | — |

**Missing dependencies with no fallback:** none.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `cargo test` (workspace) plus `cargo xtask` gates |
| Config file | root `Cargo.toml` workspace; `image-diff-policy.toml`; `size-budget.toml` |
| Quick run command | `cargo test -p <touched crate> && cargo xtask stub-gate` |
| Full suite command | `cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log && cargo xtask port-status --check --test-log target/test.log && cargo xtask stub-gate && cargo xtask core-purity && cargo xtask skia-gate && cargo run -p api-gen -- check && cargo xtask capi-header-check && cargo xtask image-diff --all && cargo xtask size` |

Ported upstream tests are Rust functions named `snake_case(UpstreamName)` (`When_Sealed_Style_Add_Setter` → `when_sealed_style_add_setter`), in files whose header carries `Tests: uno@2644c82a6f <path>`. The tracker needs them to pass and to assert in the same run `[VERIFIED: port_status.rs:228-250, 6]`.

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| RES-01 | lookup order, merged/theme dicts, lazy, x:Shared, merge cycles | unit (ported Uno `Given_ResourceDictionary*`) | `cargo test -p uno-styling --test resource_dictionary` | ❌ Wave 0 |
| RES-02/05 | ThemeResource re-resolution on flip, StaticResource unchanged, ActualThemeChanged, HC dict selection | unit + suite | `cargo test -p uno-styling --test theme_resource` + `cargo test -p uno-element --test theme_flip` | ❌ |
| RES-03/04 | style precedence, BasedOn, sealing, implicit, built-in via DefaultStyleKey | unit | `cargo test -p uno-styling --test style` + `cargo test -p uno-element --test default_style` | ❌ |
| ANIM-01 | BeginTime/Duration/AutoReverse/Repeat/Fill/SpeedRatio/Pause/Seek/Completed on fake clock; revert to base | unit | `cargo test -p uno-anim --test storyboard` | ❌ |
| ANIM-02 | interpolation, key frames ordering, easing values | unit (Uno `Given_Ease`, `Given_KeyFrameOrdering`, `Given_RepeatBehavior`, `Given_KeySpline`) | `cargo test -p uno-anim --test easing --test key_frames` | ❌ |
| ANIM-03 | theme animations/transitions run | unit + golden frame series | `cargo test -p uno-element --test theme_animations` | ❌ |
| ANIM-04 | dependent animation without opt-in is a no-op; independent ticks | unit | `cargo test -p uno-anim --test dependent_seam` | ❌ |
| TMPL-01/02/03 | OnApplyTemplate after first Measure, TemplateBinding flow, GetTemplateChild, missing part degrade, TemplateSettings | unit | `cargo test -p uno-element --test templates` | ❌ |
| TMPL-04 | GoToState setters/storyboards/transitions/events, missing state no-op, CustomVSM, triggers | unit (Uno `Given_VisualStateManager*`, `Given_VisualStateGroup_FindTransition`, `Given_AdaptiveTrigger`) | `cargo test -p uno-element --test visual_state_manager` | ❌ |
| TMPL-05 | DataTemplateSelector realises content for bound item; ItemTemplate/ItemContainerStyle/ItemsPanel | unit | `cargo test -p uno-element --test data_templates` | ❌ |
| BIND-01/02 | paths/indexers/modes/converters/RelativeSource/Fallback/TargetNull/UpdateSourceTrigger/DataContext; INPC/collection notifications | unit (Uno `Given_Binder*`, `Given_BindingPath`, `Given_Binding`, `Given_BindingExpression`) | `cargo test -p uno-binding` | ❌ |
| BIND-04 | broken path → record + DebugSettings.BindingFailed | unit | `cargo test -p uno-binding --test diagnostics` | ❌ |
| D-06 | strict mode records every unresolved part/state/key/target; suites assert empty | integration | `cargo test -p uno-element --test strict_diagnostics` | ❌ |

### Sampling Rate
- **Per task commit:** `cargo test -p <touched crate> && cargo xtask stub-gate`
- **Per wave merge:** `cargo test --workspace --no-fail-fast` + `cargo xtask port-status --check --test-log target/test.log` + `cargo xtask core-purity`
- **Phase gate:** full suite green (including `image-diff --all` and `size`) before `/gsd-verify-work`

### Wave 0 Gaps
- [ ] `crates/uno-styling`, `crates/uno-anim`, `crates/uno-binding` scaffolds + `[workspace.dependencies]` entries (one plan only; the workspace file is otherwise frozen)
- [ ] `uno-props` F-1..F-6 with unit tests (expression detach on local set, strict sink, namescope re-export, brush theme walk, struct values, internal read-only set)
- [ ] API-model patches (`Application`, markup types, `DefaultStyleKey`) → `api-gen generate` → `ids.lock` append → `bindings/c/uno.h` regenerated → `capi-header-check` green
- [ ] `port-status --capture` for the new Uno test files cited by each plan's headers; re-disposition `awaiting:phase4:*` to plan tokens
- [ ] CI: add the strict-diagnostics suite to the Tests step (already covered by `cargo test --workspace`); no new job needed

## Security Domain

`security_enforcement: true`, ASVS level 1. The core has no network, auth or crypto surface in this phase. The inputs at the trust boundary are app-supplied strings (property paths, resource keys, `Setter.Target` names) and app callbacks (converters, `BindableObject` impls, template recipes).

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | no | — |
| V5 Input Validation | yes | strict parsers ported from WinUI (`PropertyPathParser.cpp`), validation through `check_writable`/`validate_for_set`; malformed paths become diagnostics, never panics |
| V6 Cryptography | no | — |
| V11/V12-style resource safety (DoS) | yes | iterative walks + cycle detection; bounded chains |

### Known Threat Patterns for this stack
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Stack overflow from deep BasedOn/merged-dict/template/path chains | DoS | explicit stacks (as in `live_tree.rs`, `theming.rs`), cycle errors (Uno MergeCycle tests) |
| `RefCell` borrow panic via re-entrant converter/listener | DoS | snapshot-then-call; re-entrancy tests per subsystem |
| Malformed binding path / indexer string | Tampering | parser returns error → `BindingPathBroken` diagnostic, FallbackValue |
| Unbounded animation frame requests (RepeatBehavior Forever) | DoS | frames only on host pump; `next_tick_ns` scheduling; no busy loop in core |
| `unsafe` creeping into new crates for `ctx` pointers | Elevation | `forbid(unsafe_code)` in all three new crates; recipe/converter context via `Rc<dyn Any>` |

## Sources

### Primary (HIGH confidence)
- In-repo, read this session: `crates/uno-props/src/{property_system,theming,class_vtable,value,dependency_object,modified_value}.rs`, `crates/uno-element/src/{control,content_control,content_presenter,items_presenter,live_tree,composition_target}.rs`, `crates/uno-element/src/namescope/mod.rs`, `crates/uno-host/src/lib.rs`, `crates/uno-meta/src/generated.rs` (constants cited), `api/model/uno-api.json` (type/member scans), `tools/xtask/src/{core_purity,port_status}.rs`, `.github/workflows/ci.yml`, `Cargo.toml`, `tracking/upstream-tests/**`.
- WinUI @ `14364e6c` via `git show`: `components/DependencyObject/{Theming,PropertySystem}.cpp`, `components/resources/ResourceResolver.cpp`, `components/vsm/{CVisualStateManager2,VisualStateSetterHelper}.cpp`, `core/core/elements/{framework,Control}.cpp`, `core/animation/{animation,Timeline,storyboard,timemgr}.cpp`, `core/dll/xcpcore.cpp`, `dxaml/lib/{DebugOutput,DebugSettings_Partial,FrameworkApplication_Partial,BindingExpression_Partial,VisualStateManager_Partial,DefaultStyles}.cpp`, `dxaml/idl/winrt/core/microsoft.ui.xaml.coretypes2.idl`, `dxaml/themes/generic.xaml`, `tools/XCPTypesAutoGen/XamlOM/Model/Microsoft.UI.Xaml.cs`.
- Uno @ `2644c82a6f`: `Uno.UI/UI/Xaml/Application.cs`, `DebugSettings.cs`; test inventories under `Uno.UI.UnitTests/{Windows_UI_Xaml,BinderTests,Animations,Windows_UI_Xaml_Media_Animation,Windows_UI_Xaml_Data}` and `Uno.UI.RuntimeTests/Microsoft/UI/Xaml/**` (test counts by `[TestMethod]` grep).

### Secondary (MEDIUM confidence)
- `.planning/research/ARCHITECTURE.md` §1, §2, §5 (design intent; cross-checked against the WinUI files above).

### Tertiary (LOW confidence)
- none used.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — no new external crates; in-repo seams read directly.
- Architecture: MEDIUM — crate split and foundation changes are recommendations (Claude's discretion) grounded in verified dependency edges.
- Pitfalls: HIGH — each tied to a file read this session.
- API-surface corrections (Open Questions 1-3, 7): HIGH on the facts; resolved by the owner-confirmed amendments D-01a, D-04a, D-13 (CONTEXT, 2026-12-17) and plan 04-09 for D-07.

**Research date:** 2026-12-17
**Valid until:** 2027-01-16 (stable: pinned upstream SHAs; re-check only if the repo seams change)

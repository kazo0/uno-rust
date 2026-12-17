# Phase 4: Styling, Templating, Animation and Binding - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-17
**Phase:** 4-Styling, Templating, Animation and Binding
**Areas discussed:** App theme & system inputs, Binding sources, Template recipe shape, Theme animations scope

---

## App theme & system inputs

### Where should app-level resources and theme live in Phase 4?

| Option | Description | Selected |
|--------|-------------|----------|
| Seed minimal Application now (Recommended) | Add a minimal `Application` (`Current`, `Resources`, `RequestedTheme`, `ActualTheme`, `ActualThemeChanged`, `HighContrast`) to the API model and `uno-styling` now; Phase 6 extends the same type with `OnLaunched`, Window lifecycle, `UnhandledException`. | ✓ |
| Resource root on XamlRoot | No `Application`; a resource/theme root on `XamlRoot` or `ThemeManager`; Phase 6 wraps it into `Application`. | |
| Host-supplied global theme | Host supplies app theme and resources through host services; no app-level core object yet. | |

**User's choice:** Seed minimal Application now (Recommended)
**Notes:** Keeps `Application.Current.RequestedTheme`/`Resources` literally true for ported Uno tests and avoids inventing a second app-level type in Phase 6.

### Where should high-contrast and system-accent values come from, and how much platform sourcing is in scope now?

| Option | Description | Selected |
|--------|-------------|----------|
| Host-provided provider now (Recommended) | Core defines a system-settings provider (HC on/off + palette, accent, base theme) fed through `HostServices` and settable in headless tests; Phase 4 ports the lookup side (HighContrast ThemeDictionary selection, accent resource keys, change notification); Win32 wiring minimal, full platform pass in Phase 8. | ✓ |
| Light/Dark now, HC in Phase 8 | Phase 4 does Light/Dark ThemeDictionaries and accent lookup keys; high contrast deferred to A11Y-02. | |
| Committed built-in defaults | Ship committed high-contrast palette and default accent as built-in dictionaries; host override optional. | |

**User's choice:** Host-provided provider now (Recommended)
**Notes:** Deterministic goldens come from tests setting the provider directly; the real system source stays a host concern.

---

## Binding sources

### What can a `{Binding}` source be in Phase 4?

| Option | Description | Selected |
|--------|-------------|----------|
| BindableObject trait + DO impl (Recommended) | `BindableObject` trait with blanket impl for `DependencyObject` via metadata tables; Rust view-models implement the trait; paths walk metadata so Phase 6 host objects plug in. No `Foreign`/C-ABI adapter in Phase 4. | ✓ |
| Trait + Foreign adapter now | Same trait plus a `Foreign`-backed implementation for host objects now. | |
| DependencyObject-only | Binding resolves only on `DependencyObject`; trait and view-model story deferred to Phase 6. | |

**User's choice:** BindableObject trait + DO impl (Recommended)
**Notes:** Matches ARCHITECTURE decision 10 and BIND-02's notification equivalents; keeps the C-ABI host-object seam in Phase 6.

### How should a binding diagnostic surface (BIND-04)?

| Option | Description | Selected |
|--------|-------------|----------|
| BindingFailed event + record (Recommended) | Port WinUI's `Application.BindingFailed` + `BindingFailedEventArgs` (already in the API model) and emit a structured diagnostic record (target, property, path, reason) collectable in tests. | ✓ |
| Diagnostics sink only | Structured sink/callback only; `BindingFailed` event added in Phase 6. | |
| tracing log only | Optional `tracing` feature, off in size builds. | |

**User's choice:** BindingFailed event + record (Recommended)
**Notes:** WinUI surface plus a testable record; broken paths never fail silently.

---

## Template recipe shape

### How should ControlTemplate, DataTemplate, ItemsPanelTemplate and VSM state groups be authored from code?

| Option | Description | Selected |
|--------|-------------|----------|
| TemplateFactory recipe seam (Recommended) | `FrameworkTemplate` holds a vtable/fn-pointer recipe whose `instantiate(&mut TemplateContext)` returns the root and registers names into the template namescope; `TemplatedParent` and resource scope come from the context; VSM groups set on the root from code; Phase 6/9 backends produce the same recipe shape. | ✓ |
| Declarative recipe structs now | Templates as data recipe structs interpreted by an instantiator — close to the Phase 6 IR, built before XAML-01 is designed. | |
| Closures / builder only | Plain closures or a builder returning elements; no shared seam yet. | |

**User's choice:** TemplateFactory recipe seam (Recommended)
**Notes:** Function pointers over stored closures per the binary-size rule; both later backends share the seam.

### How should strict CI diagnostics mode be switched on?

| Option | Description | Selected |
|--------|-------------|----------|
| Host-set diagnostics policy (Recommended) | Core diagnostics sink with a `strict` flag set by host/test harness; default permissive (WinUI behaviour); strict records unresolved template part, `GoToState` state, `TemplateBinding`, `ThemeResource` key and storyboard target; CI tests/xtask assert empty; Phase 6 reuses the sink. | ✓ |
| Cargo feature | `strict-diagnostics` feature compiles checks in; doubles CI build matrix. | |
| Record-only, CI scans | Core always records, never fails; xtask scans test output. | |

**User's choice:** Host-set diagnostics policy (Recommended)
**Notes:** Core reads no env/config; behaviour with strict off is WinUI's.

---

## Theme animations scope

### Which theme animations and transitions must run in Phase 4?

| Option | Description | Selected |
|--------|-------------|----------|
| Fluent-corpus set (Recommended) | Port only the animations/transitions Uno's Themes corpus references (PointerUp/Down, FadeIn/Out, Reposition, Reorder/Entrance/Content/AddDelete, DropTargetItem, SplitOpen/Close, BrushTransition, TransitionCollection, VisualTransition). | |
| Full API-model set | Implement every `*ThemeAnimation`, `*ThemeTransition` and transition type in the API model, whether or not a Fluent template uses it. | ✓ |
| Test-driven minimum | Only what the Phase 4 programmatic test suites exercise; rest driven by Phase 6 corpus unknowns. | |

**User's choice:** Full API-model set
**Notes:** Owner chose the broader typed set over the corpus subset; types with no template consumer are still ported and tested against Uno semantics.

---

## Claude's Discretion

- Crate split for the new subsystems (`uno-styling`, `uno-anim`, `uno-binding`).
- Exact trait signatures (`BindableObject`, `TemplateFactory`/`TemplateContext`, diagnostics sink) and diagnostic record shape.
- Resource key interning and internal `ThemeResource` expression representation.
- Which Uno test files are ported per plan.
- Win32 host details for reading system settings once.

## Deferred Ideas

- Foreign / C-ABI binding adapter — Phase 6 (ABI-02, ABI-04).
- Win32 `WM_SETTINGCHANGE` handling and full high-contrast/accent platform pass — Phase 8 (A11Y-02).
- XAML loader diagnostics over the same strict sink — Phase 6 (XAML-07).
- `x:Bind` — Phase 9 (BIND-03).

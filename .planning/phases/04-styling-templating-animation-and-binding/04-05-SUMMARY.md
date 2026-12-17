---
phase: 04-styling-templating-animation-and-binding
plan: 05
subsystem: ui-core
tags: [rust, uno-styling, uno-element, uno-props, theme-resource, theming, application, debug-settings, provider]
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: expression map, diagnostics sink, theme walk over property-held objects, set_value_internal, direct events, ResourceDictionary/resolver and application seam (04-01, 04-02)
provides:
  - uno_styling::framework_theming::{SystemSettingsProvider, FixedSystemSettings, install_system_settings, notify_system_settings_changed, system_resource, register_theme_root, effective_base_theme}
  - uno_styling::theme_resource::{set_theme_resource, clear_theme_resource, ThemeResourceRef, static_resource}
  - uno_styling::application::{Application (Current, Resources, RequestedTheme, DebugSettings, existing_resources, explicit_requested_theme)} filling the 04-02 application seam
  - uno_styling::debug_settings::DebugSettings (IsBindingTracingEnabled default true, BindingFailed/XamlResourceReferenceFailed event indices)
  - FrameworkElement ActualTheme (set_value_internal) and ActualThemeChanged via a per-instance theme listener (ClassVTable::on_created)
  - Win32 one-shot system settings read; headless fixed light provider; D-13 deviation record
  - theme_resource (13 tests) and theme_flip (27 tests) suites with 30 ported Uno rows
affects: [04-07, 04-08, 04-10, 04-14]

actuals:
  tokens: 33645
  tasks: 3
  commits: 3
plan_head_before: bdcef37bf38462a7466789aecc82539d8bdd808f
plan_head_after: 9678180d41e1e25bbb56af4632ef78fac8b855ee

tech-stack:
  added: []
  patterns:
    - host-provided thread-local SystemSettingsProvider seam (install_font_provider pattern) with registered weak theme roots
    - ThemeResourceRef: PropertyExpression stored in the F-1 map; own-write guard; re-resolves at the same BaseSource
    - ClassVTable::on_created hook (base-chained) registering a per-FrameworkElement theme listener
    - system color/accent/HC keys resolved from the provider before dictionary lookup

key-files:
  created:
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-styling/src/application.rs
    - crates/uno-styling/src/debug_settings.rs
    - crates/uno-styling/tests/theme_resource.rs
    - crates/uno-element/tests/theme_flip.rs
    - tracking/deviations/04-05-application-requested-theme-runtime-set.md
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResolution.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Theming/Given_Element_Theme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_ThemeResources.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_MergedAppResources_ThemeResource.cs.json
  modified:
    - crates/uno-styling/src/lib.rs
    - crates/uno-styling/src/resource_resolver.rs
    - crates/uno-styling/src/resource_dictionary.rs
    - crates/uno-styling/tests/resource_resolver.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/theming.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-host-win32/Cargo.toml
    - crates/uno-host-win32/src/host.rs
    - crates/uno-host-headless/Cargo.toml
    - crates/uno-host-headless/src/headless_host.rs
    - Cargo.lock

key-decisions:
  - "SystemSettingsProvider is a thread-local Arc<dyn> seam; the core never reads OS state. notify_system_settings_changed walks registered weak theme roots; ContentRoot registers its root on set_root_visual"
  - "Application.RequestedTheme set at runtime is allowed and drives the theme walk (D-13, deviation recorded); clearing it falls back to the provider theme"
  - "System color/brush keys (SystemAccentColor, SystemColorHighlightColor, variants, list accents) resolve from the provider before dictionary lookup; HC palette read from HKCU\\Control Panel\\Colors on Win32"
  - "ThemeResourceRef stores the target weakly and re-resolves via the normal element-parent/application lookup; brush keys resolve through Application.Resources (or a test-parent link) since a brush has no visual parent"
  - "FrameworkElement.ActualTheme default comes from the class default_value hook (base-chained), set through set_value_internal on theme change; ActualThemeChanged raised directly after the write"
  - "Theme expressions re-resolve before theme listeners (WinUI UpdateAllThemeReferences order) so handlers observe new ThemeResource values"

requirements-completed: [RES-02, RES-05]

coverage:
  - id: D1
    description: "Live ThemeResource re-resolution on provider theme flip; StaticResource untouched; system color/accent/HC keys from provider; strict ThemeResourceUnresolved records"
    requirement: RES-02
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/theme_resource.rs#brush_recolors_when_provider_theme_flips"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/theme_resource.rs#static_resource_unchanged_when_provider_theme_flips"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/theme_resource.rs#strict_mode_records_theme_resource_unresolved"
        status: pass
    human_judgment: false
  - id: D2
    description: "Application runtime (D-01a surface, Resources seam, D-13 runtime RequestedTheme, DebugSettings) and host system-settings wiring"
    requirement: RES-05
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/theme_resource.rs#application_requested_theme_runtime_set"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/theme_resource.rs#debug_settings_binding_tracing_default_true"
        status: pass
      - kind: build
        ref: "cargo build -p uno-host-win32 && cargo test -p uno-host-headless"
        status: pass
    human_judgment: false
  - id: D3
    description: "FrameworkElement ActualTheme/ActualThemeChanged and the element+brush theme-flip suite (element and app flips, subtree override, StaticResource unchanged)"
    requirement: RES-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#subtree_override_recolors_only_the_subtree"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#app_level_flip_recolors_everything_and_keeps_element_override"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/theme_flip.rs#static_resource_unchanged_on_element_and_app_flips"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask port-status --check (theme_flip 24/24, theme_resource 6/6 ported passing)"
        status: pass
    human_judgment: false

duration: 28 min
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 05: ThemeResource Re-resolution, Application Runtime and Element Theme Flips Summary

**Live `ThemeResource` re-resolution driven by the theme walk, the `Application` runtime with the D-13 runtime `RequestedTheme` deviation, `DebugSettings`, the host-provided system-settings provider, and per-element `ActualTheme`/`ActualThemeChanged` — verified by 40 new tests including 30 ported Uno rows.**

## Performance

- **Duration:** 28 min
- **Tasks:** 3
- **Files modified:** 29 (+3028 / -21)
- **Commits:** 3

## Accomplishments
- `framework_theming.rs`: `SystemSettingsProvider` seam (base theme, high contrast, accent, system-color palette), `FixedSystemSettings`, thread-local install, registered weak theme roots, `notify_system_settings_changed`, and the full WinUI system color/brush key set (`SystemAccentColor`, variants, list accents, `SystemColor*Color`/`Brush`) resolved before dictionary lookup.
- `theme_resource.rs`: `ThemeResourceRef: PropertyExpression` in the F-1 map, `set_theme_resource`/`clear_theme_resource`/`static_resource`; re-resolves at the same `BaseSource` with an own-write guard, records `ThemeResourceUnresolved` in strict mode.
- `application.rs` / `debug_settings.rs`: thread-local `Application.Current`, `Resources` (fills the 04-02 `application_resources` seam), `RequestedTheme` get/set (runtime set allowed per D-13 and drives the walk), `DebugSettings` (IsBindingTracingEnabled default true, BindingFailed/XamlResourceReferenceFailed event indices). Deviation record written.
- Host wiring: Win32 reads base theme, high-contrast flag + palette and accent once at init via windows-sys; headless installs a fixed light provider.
- `framework_element.rs`: per-instance theme listener (via new base-chained `ClassVTable::on_created` hook) writes `ActualTheme` through `set_value_internal` and raises `ActualThemeChanged` through `raise_direct_event`; `ActualTheme` default follows the app base theme.
- Suites: `uno-styling/tests/theme_resource.rs` (13 tests) and `uno-element/tests/theme_flip.rs` (27 tests); 30 ported Uno rows with upstream-test inventories.

## Task Commits

1. **Task 1: Tracer - provider base-theme flip recolors a brush ThemeResource and leaves StaticResource alone** - `4ad4f07` (feat)
2. **Task 2: Application runtime, D-13 runtime RequestedTheme, DebugSettings, host wiring** - `0ef7a96` (feat)
3. **Task 3: FrameworkElement ActualTheme / ActualThemeChanged + element-level flip suite** - `9678180` (feat)

## Decisions Made
- `Application.RequestedTheme` set at runtime is allowed and drives the walk; `read_local_value` distinguishes an explicit set from unset, so clearing falls back to the provider theme.
- `ThemeResourceRef` resolves through the normal `resource_resolver::lookup` from the target object; a property-held brush resolves app-level resources (brushes have no visual parent).
- Theme expressions re-resolve before theme listeners (WinUI `UpdateAllThemeReferences` order), so `ActualThemeChanged` handlers observe new `ThemeResource` values.
- `ClassVTable::default_value` now chains to the base vtable, so subclasses inherit `FrameworkElement.ActualTheme`'s app-theme default.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] No base-chained per-object creation hook for the FrameworkElement theme listener**
- **Found during:** Task 3
- **Issue:** Plan asked for a theme listener per FrameworkElement created with the element, but every subclass creates its own object through `DependencyObject::with_type` with its own vtable; there was no per-object construction hook.
- **Fix:** Added `ClassVTable::on_created: Option<CreatedFn>` with `find_on_created` (base-chained) and invoke it from `DependencyObject::with_type`; `FRAMEWORK_ELEMENT_VTABLE` registers the listener.
- **Files modified:** `crates/uno-props/src/class_vtable.rs`, `crates/uno-props/src/dependency_object.rs`, `crates/uno-element/src/framework_element.rs`
- **Committed in:** `9678180`

**2. [Rule 2 - Missing Critical] `default_value` hook did not chain to base vtables**
- **Found during:** Task 3 (`ActualTheme` read 0 on `Border` subclasses)
- **Issue:** `resolve_default` consulted only the object's own vtable, so a FrameworkElement default hook never ran for subclass vtables.
- **Fix:** `resolve_default` walks the vtable base chain, taking the first `Some` value.
- **Files modified:** `crates/uno-props/src/property_system.rs`
- **Committed in:** `9678180`

**3. [Rule 2 - Missing Critical] Theme walk notified listeners before re-resolving ThemeResource expressions**
- **Found during:** Task 3 (`When_ThemeResource_Resolved_During_ActualThemeChanged_Returns_New_Value`)
- **Issue:** WinUI updates theme references before property/event notification; our walk called listeners first, so an `ActualThemeChanged` handler saw stale ThemeResource values.
- **Fix:** `apply_theme_to_node` calls `on_theme_changed_all` before listeners.
- **Files modified:** `crates/uno-props/src/theming.rs`
- **Committed in:** `9678180`

**4. [Rule 2 - Missing Critical] `RequestedTheme = Default` root fallback was hard-coded Light**
- **Found during:** Task 3 (explicit theme returning to Default under a Dark provider)
- **Issue:** `on_requested_theme_changed` fell back to `Theme::Light`; with a Dark provider or app override, Default must return to the application base theme.
- **Fix:** Added `uno_props::theming::{set_base_theme, base_theme}` (updated by `install_system_settings` and the Application RequestedTheme observer) and used it as the fallback.
- **Files modified:** `crates/uno-props/src/theming.rs`, `crates/uno-styling/src/framework_theming.rs`, `crates/uno-styling/src/application.rs`
- **Committed in:** `9678180`

**5. [Rule 2 - Missing Critical] Root visuals entering a ContentRoot had no theme**
- **Found during:** Task 3 (live-tree rows)
- **Issue:** `apply_enter_theme` needs a parent; a root visual entering the live tree stayed at `Theme::None` until a flip.
- **Fix:** `live_tree::enter` applies the effective base theme to a parentless root with no theme, and `ContentRoot::set_root_visual` registers/unregisters the root as a theme root.
- **Files modified:** `crates/uno-element/src/live_tree.rs`, `crates/uno-element/src/content_root.rs`
- **Committed in:** `9678180`

**6. [Rule 2 - Missing Critical] System color keys did not resolve through the shared lookup**
- **Found during:** Task 1
- **Issue:** Only `theme_resource` looked up system keys; `lookup`/`static_resource` did not.
- **Fix:** `resource_resolver::lookup_with_scope` checks `framework_theming::system_resource` before walking dictionaries; `application_resources` now returns `Application::existing_resources()`.
- **Files modified:** `crates/uno-styling/src/resource_resolver.rs`
- **Committed in:** `4ad4f07` (system key) / `0ef7a96` (application seam)

**7. [Rule 3 - Blocking] Public `VTABLES` slice in `resource_dictionary.rs` could not hold the new sorted vtable list**
- **Found during:** Task 2
- **Issue:** `lib.rs::vtables()` needed DebugSettings (508), ResourceDictionary (874) and Application (975) sorted; a function-local slice cannot be returned as `'static`.
- **Fix:** `lib.rs` owns `static STYLING_VTABLES`; `RESOURCE_DICTIONARY_VTABLE` is `pub(crate)` and the old `resource_dictionary::VTABLES` was removed.
- **Files modified:** `crates/uno-styling/src/lib.rs`, `crates/uno-styling/src/resource_dictionary.rs`
- **Committed in:** `0ef7a96`

**8. [Rule 3 - Blocking] Win32 system settings needed a registry feature on windows-sys**
- **Found during:** Task 2
- **Issue:** Reading `AppsUseLightTheme` and `AccentColor` uses `RegGetValueW`; the `Win32_System_Registry` feature was not enabled.
- **Fix:** Added the feature to the existing `windows-sys` dependency (no new crate, D-12).
- **Files modified:** `crates/uno-host-win32/Cargo.toml`
- **Committed in:** `0ef7a96`

**9. [Rule 3 - Blocking] `port-status --capture` remains broken on a pre-existing header**
- **Found during:** Task 1 / Task 3
- **Issue:** Same pre-existing capture failure recorded in 04-01/04-02; new test inventories had to be generated from pinned Uno blobs.
- **Fix:** Generated the six inventory JSONs by script in capture format; `port-status --check` passes (24/24 theme_flip, 6/6 theme_resource ported passing).
- **Files modified:** `tracking/upstream-tests/**` (6 new JSONs)
- **Committed in:** `4ad4f07`, `9678180`

---
**Total deviations:** 9 auto-fixed (3 blocking, 6 missing critical)
**Impact on plan:** All additive/correctness fixes needed for the plan's own acceptance criteria; no scope creep.

## Issues Encountered
- The worktree has no `.cache/nuget` Skia library; Skia-dependent tests and `port-status --check` need `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll` (environment only).
- `cargo xtask port-status --check` runs the workspace tests and reports "not passing" for every Skia test when `UNO_SKIA_LIB` is unset.

## Known Stubs
None.

## Threat Flags
None — no new network, auth, file-access or schema surface. Threat register items: T-04-15 (re-entrancy) — expressions run with no map/store borrow held and the own-write guard keeps the reference attached; T-04-16 (silent unresolved key) — strict mode records `ThemeResourceUnresolved` (tested); T-04-14 accepted by design (provider is host-trust-level, core reads no OS state).

## Next Phase Readiness
- Ready for 04-07 (BindingFailed raise through `DebugSettings::BINDING_FAILED`), 04-08 (Style setters with `BaseSource::Style` ThemeResources), 04-10/04-14 (templates; template-internal theme consumers and the VSM ThemeResource rows remain `awaiting:04-11`/`04-14`).
- Flagged for verify-work: `Given_ThemeResource` rows using default styles/templates/VSM and XAML pages are dispositioned `awaiting:04-08`/`04-10`/`04-11`/`phase6:xaml`; `Given_ElementTheme` remaining rows are `awaiting:04-14:theme-suite`; HC palette fidelity beyond key selection stays A11Y-02 (Phase 8, D-02).

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- Created files found on disk: `crates/uno-styling/src/{framework_theming,theme_resource,application,debug_settings}.rs`, `crates/uno-styling/tests/theme_resource.rs`, `crates/uno-element/tests/theme_flip.rs`, `tracking/deviations/04-05-application-requested-theme-runtime-set.md`, six inventory JSONs.
- Task commits `4ad4f07`, `0ef7a96`, `9678180` are ancestors of HEAD (`git rev-list --count bdcef37..HEAD == 3`).
- Verification exit 0: `cargo test -p uno-styling`, `cargo test -p uno-element`, `cargo build -p uno-host-win32`, `cargo test -p uno-host-headless`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check` (with `UNO_SKIA_LIB`), `cargo clippy -p uno-props -p uno-styling -p uno-element -p uno-host-headless -p uno-host-win32 --all-targets -- -D warnings`.

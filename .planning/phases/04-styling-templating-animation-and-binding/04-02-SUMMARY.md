---
phase: 04-styling-templating-animation-and-binding
plan: 02
subsystem: ui-core
tags: [rust, uno-styling, resource-dictionary, resource-resolver, scoped-resources, theme-dictionaries, x-shared, implicit-style]
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: uno-styling crate scaffold with vtables() seam, namescope moved to uno-props, api-model ResourceDictionary/Application surface
provides:
  - uno_styling::ResourceDictionary (ResourceKey String|Type, insert/insert_lazy/insert_not_shared/remove, merge/replace_merged with MergeCycle, MergedDictionaries, ThemeDictionaries, Source ms-appx:/// validation + SourceLoadPhase6 boundary)
  - uno_styling::resource_resolver::{lookup, lookup_with_scope, find_by_type, application_resources} seam
  - uno_styling::scoped_resources::ResourceScope (template definition scope)
  - ported Uno Given_ResourceDictionary_MergeCycle (5), Given_SpecializedResourceDictionary (2), 19 Given_ResourceDictionary code-built rows and their upstream-test inventories
affects: [04-05, 04-08, 04-10]

actuals:
  tokens: 22718
  tasks: 3
  commits: 3
plan_head_before: 908e14758ccae84bb6c266c89d4a4b03e49ab0d6
plan_head_after: 5d2b45adc2142bb293f7a8e2a649cb75a56f2a60

tech-stack:
  added: []
  patterns:
    - ResourceDictionary as a DependencyObject subclass whose class data holds entries/merged/theme dictionaries (Resources DP stores it as Value::Object)
    - iterative DFS lookup with a visited pointer set (never recursion), last-merged-first push order and active theme dictionary pushed after merged
    - lazy entries as fn pointers plus Rc<RefCell<Option<Value>>> cache; x:Shared=false skips the cache
    - fn-pointer class vtable + drain_class_data hook moving owned Strong refs into the iterative release worklist
    - template-member detection through uno_props::namescope::templated_parent

key-files:
  created:
    - crates/uno-styling/src/resource_dictionary.rs
    - crates/uno-styling/src/resource_resolver.rs
    - crates/uno-styling/src/scoped_resources.rs
    - crates/uno-styling/tests/resource_dictionary.rs
    - crates/uno-styling/tests/resource_resolver.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/ResourceDictionaryTests/Given_ResourceDictionary_MergeCycle.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_SpecializedResourceDictionary.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionarySourceLocation.cs.json
  modified:
    - crates/uno-styling/src/lib.rs
    - crates/uno-props/src/namescope/mod.rs

key-decisions:
  - "ResourceDictionary is a DependencyObject subclass (class-data entries) so FrameworkElement.Resources stores it through the existing property store; no parallel value store"
  - "Theme dictionary selection follows WinUI EnsureActiveThemeDictionary: HighContrast (when the caller's flag is set) > Light/Dark for the caller's theme > Default; an existing Light entry wins even when empty (Uno When_Has_Default_And_Light), so Default is only consulted when no Light/Dark entry exists"
  - "Only the plan's four theme keys (Default/Light/Dark/HighContrast) are selected; HighContrastWhite/Black/Custom variants stay with A11Y-02 (Phase 8)"
  - "Source validates scheme ms-appx with an empty host and an absolute path through uno_types::Uri; load_source returns ResourceDictionaryError::SourceLoadPhase6 because the XAML payload loader is Phase 6 (D-08)"
  - "application_resources() returns None until plan 04-05 installs Application.Resources"

patterns-established:
  - "Resource lookup is always an explicit stack with a visited pointer guard; merged dictionaries are pushed in insertion order so the last merged is popped first"
  - "Lazy factory fn pointer + shared cache cell; materialization happens outside every class-data borrow"
  - "Template members stop the tree walk at the templated parent (lookup_with_scope) and at the template root for non-Control parts (find_by_type)"

requirements-completed: [RES-01]

coverage:
  - id: D1
    description: "ResourceDictionary entries, merged dictionaries last-merged-first, merge-cycle rejection and WinUI parent-chain lookup order"
    requirement: RES-01
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/resource_dictionary.rs#tracer_lookup_order_parent_chain_and_merged"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/resource_dictionary.rs#when_dictionary_merged_into_itself_then_throws"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-styling --test resource_dictionary"
        status: pass
    human_judgment: false
  - id: D2
    description: "ThemeDictionaries selection (HighContrast > Light/Dark > Default), lazy entries with x:Shared, and Source ms-appx:/// validation with the Phase 6 load boundary"
    requirement: RES-01
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/resource_dictionary.rs#high_contrast_selects_high_contrast_theme_dictionary"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/resource_dictionary.rs#not_shared_lazy_entry_returns_distinct_values"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/resource_dictionary.rs#source_ms_appx_uri_is_validated_and_load_is_phase6"
        status: pass
    human_judgment: false
  - id: D3
    description: "Template definition scopes and the implicit type-keyed walk (stop at template root for non-Control parts, application seam for controls and non-parts)"
    requirement: RES-01
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/resource_resolver.rs#definition_scope_resolves_template_member_and_not_unrelated_element"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/resource_resolver.rs#type_key_walk_stops_at_template_root_for_non_control_part"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-styling --test resource_resolver"
        status: pass
    human_judgment: false

duration: 17 min
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 02: Resource Dictionaries, Lookup Order, Theme Dictionaries and Template Scopes Summary

**`ResourceDictionary` with WinUI's exact lookup order, merge-cycle rejection, theme/high-contrast dictionary selection, lazy `x:Shared` entries, template definition scopes and the implicit type-keyed walk — backed by 26 ported Uno tests and 80 dispositioned upstream rows.**

## Performance

- **Duration:** 17 min
- **Started:** 2026-12-17T14:17:00-05:00
- **Completed:** 2026-12-17T14:34:00-05:00
- **Tasks:** 3
- **Files modified:** 11

## Accomplishments
- `ResourceDictionary` as a `DependencyObject` subclass (class-data entries) with `ResourceKey::String(Rc<str>)` (interned per thread) and `ResourceKey::Type(TypeIndex)`, `MergedDictionaries` last-merged-first, `ThemeDictionaries` (`Default`/`Light`/`Dark`/`HighContrast`), `insert`/`insert_lazy`/`insert_not_shared`/`remove`, and merge/replace cycle detection before linking (5 ported MergeCycle tests).
- `resource_resolver::{lookup, lookup_with_scope, find_by_type, application_resources}`: iterative parent-chain walk over each element's attached `Resources` dictionary, template-member stop at the templated parent, captured `ResourceScope` fallback, `ResolveImplicitStyleKeyImpl` stop at the template root for non-Control parts, and the application-dictionary seam (returns `None` until 04-05).
- `Source` stores and validates an `ms-appx:///` URI via `uno_types::Uri`; `load_source` returns `ResourceDictionaryError::SourceLoadPhase6` — the XAML payload loader is Phase 6 (D-08), recorded here rather than silently skipped.
- Upstream-test inventories generated for `Given_ResourceDictionary.cs` (73 rows: 19 ported, 6 high-contrast/system-resource rows awaiting Phase 8 A11Y-02, XAML-loader rows `awaiting:phase6:xaml`, Uno-generated/subclass rows `n/a:<reason>`), `Given_ResourceDictionary_MergeCycle.cs` (5 ported), `Given_SpecializedResourceDictionary.cs` (2 ported) and `Given_ResourceDictionarySourceLocation.cs` (5 `awaiting:phase6:xaml`).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - ResourceDictionary with merge cycles and WinUI lookup order** - `752e368` (feat)
2. **Task 2: ThemeDictionaries selection, lazy values and x:Shared** - `d7cffbe` (feat)
3. **Task 3: Template definition scopes and implicit type-keyed lookup** - `5d2b45a` (feat)

## Files Created/Modified
- `crates/uno-styling/src/resource_dictionary.rs` - ResourceKey interning, entries, lazy entries (`x:Shared`), MergedDictionaries + cycle detection, ThemeDictionaries, Source URI validation, iterative lookup.
- `crates/uno-styling/src/resource_resolver.rs` - parent-chain lookup, `lookup_with_scope`, `find_by_type`, `application_resources` seam.
- `crates/uno-styling/src/scoped_resources.rs` - `ResourceScope` capturing definition-site dictionaries and scope lookup.
- `crates/uno-styling/src/lib.rs` - module wiring, re-exports, `vtables()` now lists the ResourceDictionary vtable.
- `crates/uno-props/src/namescope/mod.rs` - added `templated_parent(element)` accessor (deviation 1).
- `crates/uno-styling/tests/resource_dictionary.rs` - 33 tests (tracer, MergeCycle x5, Given_ResourceDictionary rows, hash tests, lazy/x:Shared, high contrast, Source).
- `crates/uno-styling/tests/resource_resolver.rs` - 6 tests (definition scope, type-key walk, template-root stop, Control pass-through, application seam).
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/**` - four new inventory JSONs.

## Decisions Made
- `ResourceDictionary` is a `DependencyObject` subclass with class-data entries, matching WinUI (`ResourceDictionary : DependencyObject`) and letting `FrameworkElement.Resources` hold it through the existing property store (no parallel store).
- Theme selection matches WinUI/Uno: an existing `Light`/`Dark` entry is the active theme dictionary even when empty, so `Default` is only selected when no theme-specific entry exists (`When_Has_Default_And_Light`); plain entries are checked before the theme dictionary.
- Only the plan's four keys (`Default`/`Light`/`Dark`/`HighContrast`) select theme dictionaries; `HighContrastWhite`/`HighContrastBlack`/`HighContrastCustom` and ColorPaletteResources system-resource overrides stay with A11Y-02 (Phase 8).
- Lazy factories are plain fn pointers (`fn(&LazyContext) -> Value`) with an `Rc<RefCell<Option<Value>>>` cache for shared entries; materialization runs outside every class-data borrow.
- `find_by_type` follows `ResourceResolver::ResolveImplicitStyleKeyImpl`: non-Control template members stop before the templated parent; application lookup is attempted only for controls and non-template-part elements.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Needed a public `templated_parent` accessor in `uno_props::namescope`**
- **Found during:** Task 3 (template-root stop for `find_by_type`)
- **Issue:** The templated-parent map lives behind the thread-local `NameScopeRoot` (`with_root` is `pub(crate)`), and the plan's files_modified listed only `uno-styling` files. `find_by_type` must detect template membership without opening the namescope root.
- **Fix:** Added an additive `pub fn templated_parent(element: &DependencyObject) -> Option<Strong<DependencyObject>>` to `crates/uno-props/src/namescope/mod.rs` (6 lines, no behaviour change).
- **Files modified:** `crates/uno-props/src/namescope/mod.rs`
- **Verification:** `cargo test -p uno-styling`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask port-status --check`.
- **Committed in:** `5d2b45a` (Task 3 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** Additive accessor only; no scope creep. Sibling plans 04-03/04-04 do not touch `uno-props`.

## Issues Encountered
- `cargo xtask port-status --capture` remains broken on an unrelated pre-existing header (04-01 deviation 6), so the four upstream-test inventory JSONs were generated by script from the pinned Uno blobs in capture format (sorted keys/tests, trailing newline) and `port-status --check` passes with them (26/26 ported tests passing; `resource_resolver.rs` 0/5 ported with all rows `awaiting:phase6:xaml`).
- `port-status --check` runs the full workspace test suite; Skia-dependent tests need `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll` (environment only, no code change).

## Known Stubs
None. `ResourceDictionary::load_source` returning `SourceLoadPhase6` is the plan-mandated D-08 boundary (Phase 6 XAML loader), not a stub: `Source` is validated and stored, and `load_source` reports the boundary explicitly.

## Threat Flags
None — no new network, auth, file-access or schema surface. Cycle/DoS mitigations from the threat register are implemented: merge cycles rejected before linking (T-04-05), all lookups/walks use explicit stacks with visited guards (T-04-06), lazy factories are plain fn pointers returning `Value` (T-04-07).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Ready for 04-05: `application_resources()` is the single seam to fill with `Application.Resources`; `lookup`/`find_by_type` already fall back to it.
- Ready for 04-08: `find_by_type` implements the implicit-style/type-keyed walk with the template-root stop; `lookup` exposes per-element `Resources` resolution.
- Ready for 04-10: `ResourceScope` is the template definition scope value that `TemplateContext` carries beside the template namescope.
- Flagged for verify-work: lazy-entry materialization timing is verified against Uno's code-built laziness tests only (research A5); a XAML-loaded dictionary comparison belongs in Phase 6. High-contrast selection covers the `HighContrast` key only; `HighContrastWhite`/`HighContrastBlack` and palette semantics are A11Y-02 (Phase 8).

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- Created files found on disk: `crates/uno-styling/src/{resource_dictionary,resource_resolver,scoped_resources}.rs`, `crates/uno-styling/tests/{resource_dictionary,resource_resolver}.rs`, four tracking inventory JSONs.
- Commits `752e368`, `d7cffbe`, `5d2b45a` are ancestors of HEAD (`git rev-list --count 908e147..HEAD == 3`).
- Verification exit 0: `cargo test -p uno-styling` (33 + 6 + 4 tests), `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check` (26/26 ported passing), `cargo clippy --workspace --all-targets -- -D warnings`.

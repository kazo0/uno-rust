---
phase: 04-styling-templating-animation-and-binding
plan: 08
subsystem: ui-core
tags: [rust, uno-styling, uno-element, uno-props, style, setter, based-on, sealing, implicit-style, default-style-key, generic-dictionary, theme-resource, binding]
status: complete
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: set_value_with_source/BaseSource store (Phase 2), find_by_type + Application resources seam (04-02), set_theme_resource + theme walk + Application (04-05), set_binding/Binding (04-07), DefaultStyleKey DP (04-01)
provides:
  - uno_styling::style::{Style, StyleApplication, StyleError} (TargetType validation, explicit-stack BasedOn flatten + cycle error, seal, apply/unapply at BaseSource::Style, implicit and built-in application, enter/leave/style-change hooks)
  - uno_styling::setter::{Setter, SetterBase} and uno_styling::setter_base_collection::SetterBaseCollection
  - uno_styling::default_styles::{register_library_generic, framework_generic, get_built_in_style, get_built_in_style_for_key, default_style_key}
  - uno_styling::theme_resource::{theme_resource_value, theme_resource_key} + ThemeResource vtable
  - FrameworkElement Style validate/change/enter hooks and Control apply-built-in-style enter hook
  - DependencyObject style_state slot and base-chained validate_class lookup
  - ported Given_Style (5), Given_Explicit_Style (9), Given_Implicit_Style (13), Given_ThemeResource.When_Theme_Changed_ImplicitStyle suites plus default_style.rs (18 tests)
affects: [04-10, 04-11, 04-13, 04-14]

actuals:
  tokens: 40537
  tasks: 3
  commits: 3
plan_head_before: e21f694cfc784747f29b8073b556d1db21ce579b
plan_head_after: 48493bb58961d6896a7bea81b7b26c1c908afd4e

tech-stack:
  added: []
  patterns:
    - Style/Setter/SetterBaseCollection as DependencyObjects with class-data state; setters collection stored via set_value_internal (read-only DP)
    - per-element ElementStyleState in a new DependencyObject style_state slot (explicit/implicit/built-in slots with applied property lists, Weak style refs)
    - iterative BasedOn chain walk with visited set (StyleError::BasedOnCycle) before sealing or any setter write
    - setter value classification: ThemeResource -> set_theme_resource(.., BaseSource::Style), Binding -> returned for uno-element to attach via set_binding, TemplateBinding -> deferred to 04-10
    - implicit-style lookup fast path: ancestry_has_resources flag keeps deep chains without resources O(n)

key-files:
  created:
    - crates/uno-styling/src/style.rs
    - crates/uno-styling/src/setter.rs
    - crates/uno-styling/src/setter_base_collection.rs
    - crates/uno-styling/src/default_styles.rs
    - crates/uno-styling/tests/style.rs
    - crates/uno-element/tests/default_style.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Style.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Explicit_Style.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Implicit_Style.cs.json
  modified:
    - crates/uno-styling/src/lib.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/{border,content_control,content_presenter,user_control,viewbox}.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ThemeResource.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_MergedAppResources_ThemeResource.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - .planning/phases/04-styling-templating-animation-and-binding/deferred-items.md

key-decisions:
  - "Style.TargetType lives in class data (TypeName is a struct the value system does not model); FrameworkElement's validate_set refuses a mismatched TargetType before commit and Style::apply repeats the check"
  - "Setter Property/Value/Target live in class data so sealing is enforced with StyleError::Sealed; IsSealed is mirrored into the read-only DP; a Setter with no Target is sealed on collection add (Uno OnAdded)"
  - "Explicit style replaces implicit style (not additive); BuiltInStyle is additive and applied once per object on Control enter (UserControl excluded)"
  - "Binding-valued setters are returned from Style::apply as (property, binding) pairs; uno-element attaches them through uno-binding::set_binding (keeps uno-styling below uno-binding)"
  - "ThemeResource-valued setters resolve through set_theme_resource at the style's BaseSource and are detached on unapply"
  - "Implicit style enter lookup records ancestry_has_resources so a 10k-deep chain without resources stays O(n)"
  - "Default-style registry is a thread-local framework dictionary plus register_library_generic entries (code-built Phase 4 stand-in; Phase 6 replaces it with the static generic.xaml table)"
  - "TemplateBinding-valued setters and the Control StateTriggers call site are documented deferrals to 04-10 and 04-11"

requirements-completed: [RES-03, RES-04]

coverage:
  - id: D1
    description: "Style/Setter/SetterBaseCollection with TargetType validation, BasedOn flatten + cycle error, first-apply sealing, explicit apply/unapply at BaseSource::Style, ThemeResource and Binding setter values"
    requirement: RES-03
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/style.rs#when_sealed_style_add_setter"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/style.rs#based_on_flattening_derived_overrides_base"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/style.rs#style_setter_theme_resource_applies_and_tracks_theme_at_style_source"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/default_style.rs#binding_valued_setter_attaches_binding_expression"
        status: pass
    human_judgment: false
  - id: D2
    description: "Implicit type-keyed styles applied on live enter through find_by_type (non-Control template-root stop), unapplied on leave, re-enter safe"
    requirement: RES-03
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/style.rs#when_implicit_style_in_visual_tree_local_type"
        status: pass
      - kind: unit
        ref: "crates/uno-styling/tests/style.rs#when_theme_changed_implicit_style"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/default_style.rs#explicit_style_change_unapplies_old_and_applies_new"
        status: pass
    human_judgment: false
  - id: D3
    description: "DefaultStyleKey generic-dictionary registry and built-in style application on Control enter at BaseSource::BuiltInStyle once per object, overridable by explicit styles and local values"
    requirement: RES-04
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/default_style.rs#built_in_precedence_default_style_applies_on_enter"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/default_style.rs#explicit_overrides_built_in_style"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/default_style.rs#built_in_style_applies_once_across_reenter"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/default_style.rs#target_type_mismatch_refused_by_validate_set"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask port-status --check --test-log target/test.log (34/34 style ported passing)"
        status: pass
    human_judgment: false

duration: 20 min
completed: 2026-12-17
---

# Phase 4 Plan 08: Styles, Setters and Default Styles Summary

**`Style`/`Setter`/`SetterBaseCollection` with BasedOn flattening, WinUI sealing, explicit and implicit type-keyed application at `BaseSource::Style`, ThemeResource and Binding setter values, and `DefaultStyleKey` generic-dictionary built-in styles applied once on Control enter at `BaseSource::BuiltInStyle` — verified by 55 new tests including 27 ported Uno rows.**

## Performance

- **Duration:** 20 min
- **Tasks:** 3
- **Files modified:** 27 (8 created, 19 modified)
- **Commits:** 3

## Accomplishments

- `setter.rs` / `setter_base_collection.rs`: `Setter`/`SetterBase` and the typed `SetterBaseCollection` (`Add`/`Insert`/`SetItem` refused when sealed, `Clear`/`RemoveAt` allowed per Uno, `OnAdded` seals a target-less setter).
- `style.rs`: `TargetType` validation (T-04-23), iterative `BasedOn` chain walk with `StyleError::BasedOnCycle` before any write (T-04-22), first-apply sealing of the style, its collection, every setter and its whole chain (T-04-24); flattened base-first application through `set_value_with_source(prop, value, BaseSource::Style)`; ThemeResource-valued setters through 04-05 `set_theme_resource(.., BaseSource::Style)`; Binding-valued setters returned for `uno-element` to attach through 04-07 `set_binding`; TemplateBinding-valued setters documented for 04-10; `on_enter_tree` implicit lookup through 04-02 `find_by_type` (non-Control template-root stop); `on_leave_tree` unapplies the implicit style; `on_style_property_changed` swaps explicit styles and falls back to implicit.
- `default_styles.rs`: thread-local framework generic dictionary + `register_library_generic(library_key, dictionary)` + `get_built_in_style(type_index, theme, high_contrast)` / `get_built_in_style_for_key`; `default_style_key(element)` resolves `Control.DefaultStyleKey` (type by default, string type-name or string key).
- `control.rs`: `CONTROL_VTABLE.on_enter_tree` chains the FrameworkElement implicit-style step, then applies the built-in style at `BaseSource::BuiltInStyle` once per object (`UserControl` excluded), with a documented call site for 04-11 StateTriggers.
- `framework_element.rs`: `validate_set` refuses a mismatched `Style.TargetType` before commit; `on_property_changed` handles the `Style` DP; `on_enter_tree` applies implicit styles. The six FE-derived `validate_set` hooks chain to it.
- `uno-props`: new `DependencyObject` style-state slot (type-erased, drained iteratively) and base-chain `validate_class` lookup so Control subclasses inherit FrameworkElement validation.
- Suites: `crates/uno-styling/tests/style.rs` (37 tests: 28 `when_` rows including Given_Style 5, Given_Explicit_Style 9, Given_Implicit_Style 12 `when_` + `verify_framework_default_style_keys`, plus Given_ThemeResource.When_Theme_Changed_ImplicitStyle) and `crates/uno-element/tests/default_style.rs` (18 tests including the FE Style-change hook, built-in precedence, binding-valued setter, and ported DependencyProperty/Transform/MergedAppResources/TextBlock style rows).

## Task Commits

1. **Task 1: Tracer - explicit Style applies and unapplies at style precedence** - `a42dfbd` (feat)
2. **Task 2: Implicit type-keyed styles on live enter** - `cc0414f` (feat)
3. **Task 3: DefaultStyleKey and the generic-dictionary registry** - `48493bb` (feat)

## Decisions Made

- `Style.TargetType` is stored in class data (the API model's `TypeName` is a struct the value system does not model); validation happens in `FrameworkElement.validate_set` before commit and again in `Style::apply`.
- `Setter` members live in class data so sealing returns `StyleError::Sealed` without extending `PropertyError`; `IsSealed` is mirrored into its read-only DP.
- Explicit styles replace implicit styles; built-in styles are additive and applied once per object lifetime (`m_fIsBuiltInStyleApplied` never resets on leave).
- Binding-valued setters are returned as `(property, binding)` pairs rather than attached inside `uno-styling` (keeps the one-way `uno-binding -> uno-styling` edge).
- Implicit enter lookup records an `ancestry_has_resources` flag to avoid an O(n²) ancestor walk on deep resource-less trees.
- The default-style registry is thread-local code-built dictionaries (D-08); Phase 6 replaces it with the static `generic.xaml` table.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Needed a per-element style-state slot on `DependencyObject`**
- **Found during:** Task 1
- **Issue:** Explicit/implicit/built-in applied-style records cannot live in `class_data` (Border/ContentControl own that single slot) or `render_state`/`layout_state` (owned by UIElement/LayoutStorage).
- **Fix:** Added a type-erased `style_state` slot with `with_style_state`/`style_state`/`style_state_mut` and drained it in `drain_owned` (mirrors `event_list`/`layout_state`).
- **Files modified:** `crates/uno-props/src/dependency_object.rs`
- **Committed in:** `a42dfbd`

**2. [Rule 2 - Missing Critical] `validate_class` did not walk the class base chain**
- **Found during:** Task 3
- **Issue:** `property_system::validate_class` used only `self.class.validate_set`, so a Control subclass created with `CONTROL_VTABLE` never ran FrameworkElement's `Style` TargetType validation (T-04-23). Six FE-derived hooks (Border, ContentControl, ContentPresenter, UserControl, Viewbox, ScrollContentPresenter) also did not chain.
- **Fix:** `validate_class` now finds the nearest `validate_set` on the base chain; those six hooks chain explicitly to `framework_element_validate_set`.
- **Files modified:** `crates/uno-props/src/property_system.rs`, `crates/uno-element/src/{border,content_control,content_presenter,user_control,viewbox}.rs`
- **Verification:** `target_type_mismatch_refused_by_validate_set` (Control and Border).
- **Committed in:** `a42dfbd` (chaining) / `48493bb` (validate_class walk)

**3. [Rule 2 - Missing Critical] Live-tree leave did not unapply implicit styles**
- **Found during:** Task 2
- **Issue:** The plan asks for implicit styles to be unapplied on leave, but `live_tree::leave` has no class leave hook.
- **Fix:** `live_tree::leave` calls `uno_styling::Style::on_leave_tree(&element)` after expression `on_leave_all`.
- **Files modified:** `crates/uno-element/src/live_tree.rs`
- **Committed in:** `cc0414f`

**4. [Rule 2 - Missing Critical] Implicit-style enter hook made a 10k-deep tree O(n²)**
- **Found during:** Task 3 (full workspace test run; `deep_10k_live_chain_on_a_256_kib_stack_drops_to_baseline` hung >60s)
- **Issue:** `Style::on_enter_tree` called `find_by_type` for every entering FrameworkElement, walking all ancestors each time.
- **Fix:** Record `ancestry_has_resources` in `ElementStyleState` (own/parent `Resources` dictionary check) and skip the lookup entirely when no element, ancestor or application resources exist.
- **Files modified:** `crates/uno-styling/src/style.rs`
- **Verification:** lifetime suite passes in 0.27s; full workspace 1445 passed.
- **Committed in:** `48493bb`

**5. [Rule 2 - Missing Critical] Needed a `{ThemeResource Key}` value representation for setters**
- **Found during:** Task 1
- **Issue:** No code-built object represented a `ThemeResource` markup value as a `Setter.Value`.
- **Fix:** `theme_resource_value(key)` / `theme_resource_key(value)` plus a `ThemeResource` vtable registered in `STYLING_VTABLES`.
- **Files modified:** `crates/uno-styling/src/theme_resource.rs`, `crates/uno-styling/src/lib.rs`
- **Committed in:** `a42dfbd`

**6. [Rule 3 - Blocking] `Given_DependencyProperty.cs` style rows cannot be ported where they are cited**
- **Found during:** Task 3 (`port-status --check`)
- **Issue:** The inventory is cited by `crates/uno-props/src/*.rs` and `crates/uno-props/tests/*.rs`; `port-status` requires ported rows in the citing file's crate, and uno-props cannot depend on uno-styling. Citing the inventory from `default_style.rs` would also demand every other ported row of that inventory in uno-element.
- **Fix:** Re-dispositioned the 7 rows `awaiting:04-14:style-host-uno-props-citation`; the behaviours are ported in `default_style.rs` without citing the inventory (recorded in `deferred-items.md`).
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json`, `deferred-items.md`
- **Verification:** `cargo xtask port-status --check --test-log target/test.log` exits 0.
- **Committed in:** `48493bb`

**7. [Rule 3 - Blocking] `awaiting:04-08:style` rows would fail port-status once this SUMMARY exists**
- **Found during:** Task 3
- **Issue:** `port-status --check` rejects `awaiting:04-08:*` rows when `04-08-SUMMARY.md` exists.
- **Fix:** Ported the applicable rows (Given_ThemeResource.When_Theme_Changed_ImplicitStyle; Given_Transform 2; Given_MergedAppResources 1; Given_TextBlock 1; Given_DependencyProperty 7 re-dispositioned per deviation 6); re-dispositioned Given_ThemeResource's two Fluent/XAML rows to `awaiting:phase6:xaml`.
- **Files modified:** the six inventory JSONs above
- **Verification:** `port-status --check` exits 0 with 34/34 style ported tests passing.
- **Committed in:** `a42dfbd`, `cc0414f`, `48493bb`

### Scope Notes

- `default_styles.rs` (Task 3) and the implicit `on_enter_tree` / `on_style_property_changed` helpers (Task 2) landed in the Task 1 commit to keep `uno-styling` compiling as a unit; Task 2's commit lands the live-tree leave hook and the ported implicit suite, and Task 3's commit lands the Control built-in-style hook, `validate_class` base walk, and `default_style.rs`.

---

**Total deviations:** 7 auto-fixed (4 blocking, 3 missing critical) plus the scope note above
**Impact on plan:** All fixes are additive/correctness changes required by the plan's own acceptance criteria, the threat register, or the CI gates; no scope creep.

## Issues Encountered

- The first full workspace run hit an O(n²) implicit-style lookup on the 10k-deep lifetime test (fixed by the ancestry-resources fast path, deviation 4).
- `Given_StyleHelper.cs` rows are not applicable in Phase 4 (they toggle Fluent/UWP `XamlControlsResources`; Fluent `Generic.xaml` data is Phase 6 / RES-06), so that inventory is not cited.
- The worktree has no `.cache/nuget` Skia library; Skia-dependent tests and `port-status --check` need `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll` (environment only).

## Known Stubs

None. `TemplateBinding`-valued setters are a documented deferral to plan 04-10 (consumed by the template binding expression) and the `Control` StateTriggers initialisation is a documented call site for plan 04-11; neither is a stub.

## Threat Flags

None — no new network, auth, file-access or schema surface. Threat register items: T-04-22 (BasedOn cycle) — `when_based_on_sealed` asserts `StyleError::BasedOnCycle` before any write; T-04-23 (TargetType mismatch) — `target_type_mismatch_refused_by_validate_set` asserts `PropertyError::TypeMismatch` before commit; T-04-24 (sealed mutation during apply) — `Style::seal` runs before the first setter write and sealed mutation returns `StyleError::Sealed`.

## Next Phase Readiness

- Ready for 04-10: `Style` supports `TemplateBinding`-valued setters (deferred), the default-style registry accepts template-valued styles, and `Style::apply_with_source` is the seam for template application; ContentControl's default style with its ControlTemplate remains 04-10's.
- Ready for 04-11: `Control`'s enter hook has the documented StateTriggers call site.
- Flagged for verify-work: `Given_DependencyProperty` style rows remain `awaiting:04-14:style-host-uno-props-citation` (structural, same as the 04-07 binding-host rows); `DefaultStyleResourceUri`-based cache keying is still flagged (registry keyed by TypeIndex; the URI member is stored but not used as a cache key until Phase 6); dynamic TargetType-assignability edge stays flagged for Phase 6.

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- Created files found on disk: `crates/uno-styling/src/{style,setter,setter_base_collection,default_styles}.rs`, `crates/uno-styling/tests/style.rs`, `crates/uno-element/tests/default_style.rs`, three new style inventory JSONs.
- Task commits `a42dfbd`, `cc0414f`, `48493bb` are ancestors of HEAD (`git rev-list --count e21f694..HEAD == 3`).
- Verification exit 0: `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB`, 1445 passed, 0 failed), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check --test-log target/test.log`.

---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 02
subsystem: xaml
tags: [xaml, markup-extensions, theme-resource, binding, template-binding, class-vtable]

requires:
  - phase: 06-01
    provides: uno-xaml crate, SourcePos, XamlParseError, namespace classification, type_registry
  - phase: 04
    provides: uno-styling resource lookup and live ThemeResource, uno-binding Binding/RelativeSource/BindingOperations, uno-element TemplateContext/TemplateBinding
provides:
  - uno_xaml::parse_markup_extension (positional/named args, quotes, escapes, nested braces bounded at 32, positioned errors)
  - uno_xaml::{MarkupContext, resolve_markup_extension, apply_markup_extension, type_name_index, XamlServiceProvider}
  - Dispatch for StaticResource, ThemeResource (live), Binding, TemplateBinding, RelativeSource, x:Null, x:Type and custom MarkupExtension
  - uno_props::{MarkupServiceProvider, MarkupExtensionError, ProvideValueFn}
  - ClassVTable.provide_value slot and find_provide_value()
affects: [06-04, 06-05, 06-07, 06-09, phase-09-compiler, ABI-04]

actuals:
  tokens: 16175
  tasks: 3
  commits: 5
plan_head_before: 7dc06bcaf10006cd68380ad381b7094d3a73c359
plan_head_after: 58f92905f484b983a0e60c11731ab4a36ad6ccd2

tech-stack:
  added: []
  patterns:
    - "resolve_markup_extension returns Ok(Some(v)) for a value to assign, Ok(None) when the extension applied itself (live ThemeResource, attached Binding, recorded TemplateBinding) or provided UnsetValue"
    - "Nested extensions are evaluated with the target property taken away, so they provide a value and never apply themselves to the outer target"
    - "Setter.Value targets get markup objects (theme_resource_value, TemplateBinding::create, the Binding object) instead of live attachment"

key-files:
  created:
    - crates/uno-xaml/src/markup_extensions.rs
    - crates/uno-xaml/tests/markup_extensions.rs
    - crates/uno-props/src/markup_service.rs
  modified:
    - crates/uno-xaml/Cargo.toml
    - crates/uno-xaml/src/lib.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/lib.rs
    - Cargo.lock

key-decisions:
  - "provide_value returns Result<Option<Value>, MarkupExtensionError>: Value has no Unset variant, so Ok(None) is DependencyProperty.UnsetValue, the convention ValueConverter already uses"
  - "{x:Type} provides the full type name as Value::Str (WinUI TypeName.Name); type_name_index maps it back to a TypeIndex for ResourceKey::type_key"
  - "An unresolved {ThemeResource} key fails the load (WinUI behaviour) and detaches the live reference set_theme_resource_with_scope installed"
  - "Custom extensions resolve Name then NameExtension; a type that is not assignable to MarkupExtension, or whose activated vtable has no provide_value slot, is NotAMarkupExtension"
  - "MarkupContext.activate_host_type (fn pointer) is tried before uno_element::activate_type so a host MarkupExtension subclass can supply its own vtable until ABI-04 adds the foreign-vtable hook to activation::find_vtable"
  - "Custom extension positional arguments reach provide_value through MarkupServiceProvider::positional_arguments; named arguments are set as properties on the extension object"

patterns-established:
  - "Markup dispatch reuses uno-styling, uno-binding and uno-element seams; no loader-side resource order or binding evaluator"

requirements-completed: [XAML-02]

coverage:
  - id: D1
    description: "Markup-extension parser: name, positional and named arguments, quotes, escapes, nesting bounded at 32, {} literal escape, positioned errors for unbalanced braces"
    requirement: XAML-02
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/markup_extensions.rs#tracer_parse_static_and_theme_resource, malformed_markup_returns_positioned_errors"
        status: pass
    human_judgment: false
  - id: D2
    description: "{StaticResource} one-shot and {ThemeResource} live through uno-styling; theme change re-resolves ThemeResource and leaves StaticResource; unresolved keys are typed errors"
    requirement: XAML-02
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/markup_extensions.rs#tracer_static_resource_applies_one_shot_value, tracer_theme_resource_stays_live_across_theme_changes, tracer_theme_resource_resolves_through_the_target_resources, tracer_unresolved_keys_are_typed_errors"
        status: pass
    human_judgment: false
  - id: D3
    description: "{Binding} (all named arguments, ElementName, nested Source/Converter), {RelativeSource}, {TemplateBinding} (template and Setter.Value), {x:Null}, {x:Type}"
    requirement: XAML-02
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/markup_extensions.rs#binding_*, relative_source_*, template_binding_*, x_null_produces_null, x_type_resolves_the_type_name_as_a_style_key"
        status: pass
    human_judgment: false
  - id: D4
    description: "Custom MarkupExtension through the ClassVTable.provide_value slot with a service provider exposing target object, target property, root object and name resolver; error, UnsetValue and not-a-MarkupExtension cases"
    requirement: XAML-02
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/markup_extensions.rs#custom_extension_*, types_that_are_not_markup_extensions_are_typed_errors"
        status: pass
      - kind: unit
        ref: "crates/uno-props/src/markup_service.rs#tests::find_provide_value_walks_the_base_chain, tests::errors_name_what_failed"
        status: pass
    human_judgment: false

duration: 45min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 02: Markup Extensions Summary

**`{...}` markup extensions now parse into a bounded, positioned tree and dispatch onto the existing seams. `{ThemeResource}` installs the live uno-styling reference. `{StaticResource}` is a one-shot `lookup_with_scope`. `{Binding}` and `{RelativeSource}` build uno-binding objects and attach through `BindingOperations`. `{TemplateBinding}` records on the `TemplateContext`. `{x:Null}` and `{x:Type}` are supported. Custom extensions run through a new function-pointer slot, `ClassVTable.provide_value`.**

## Performance

- **Duration:** about 45 min
- **Completed:** 2026-12-18T21:37Z
- **Tasks:** 3
- **Files:** 3 created, 5 modified (1,602 lines added)

## Accomplishments

- `parse_markup_extension(text, pos)` returns `None` for plain text and for the `{}` literal escape. Otherwise it returns a `MarkupExtensionValue` with its name, positional args, named args and position. It handles quoted strings, `\` escapes and nested `{...}`.
  - Nesting is capped at 32 levels (T-06-03).
  - Unbalanced braces, an empty name, duplicate arguments and trailing text all return a `XamlParseError` with line and column.
- `MarkupContext` carries:
  - the target object and property, plus the base source;
  - the enclosing `ResourceScope`, the root, and an optional `&mut TemplateContext`;
  - the target type, the namespaces in scope, and an optional host activation hook.
- `resolve_markup_extension` / `apply_markup_extension` dispatch:
  - **StaticResource:** one-shot lookup through `lookup_with_scope`, or the template's own lookup when inside a template.
  - **ThemeResource:**
    - on a normal property, a live `set_theme_resource_with_scope` (Pitfall 2);
    - on a `Setter.Value`, `theme_resource_value`;
    - when nested inside another extension, a one-shot lookup.
  - **Binding:**
    - every argument goes through the `Binding` setters: Path (named or positional), Mode, UpdateSourceTrigger, ElementName, ConverterLanguage, Source, RelativeSource, Converter, ConverterParameter, FallbackValue, TargetNullValue;
    - it is attached with `BindingOperations::set_binding`.
  - **RelativeSource:** Self or TemplatedParent.
  - **TemplateBinding:** `template_bind`, `TemplateBinding::create` for a `Setter.Value`, or `NotInTemplate`.
  - **x:Null** and **x:Type.**
  - **Custom extensions** (described below).
- uno-props now has:
  - the `MarkupServiceProvider` trait (target object, target property, root object, resolve name, positional arguments);
  - `ProvideValueFn`;
  - `MarkupExtensionError` (UnknownExtension, NotAMarkupExtension, ProvideValueFailed, UnresolvedResource, NotInTemplate, InvalidArgument, UnknownType);
  - `ClassVTable.provide_value` and `find_provide_value()`.
- Custom extensions:
  - The name resolves as `Name`, then `NameExtension`, either bare in the default namespace or as `prefix:Name`.
  - The type is activated and its named arguments are set as typed properties.
  - The slot is called with an `XamlServiceProvider`, and the value is assigned. `Ok(None)` leaves the property unchanged.
- `MarkupExtensionValue::error(file, &err)` converts a dispatch error into the loader's `XamlParseError` for 06-04.

## Task Commits

1. **Task 1 (tracer): parser, StaticResource and ThemeResource.** `cfaad03` `feat(xaml): markup-extension parser with StaticResource and ThemeResource (XAML-02)`. Tracer gate: verify re-run, everything passed, then expansion went ahead.
2. **Task 2 (TDD):**
   - RED `95ef978` `test(06-02): add failing tests for Binding, TemplateBinding, RelativeSource and x:Type`
   - GREEN `09215cf` `feat(xaml): Binding, TemplateBinding, RelativeSource, x:Null and x:Type (XAML-02)`
3. **Task 3 (TDD):**
   - RED `f3757de` `test(06-02): add failing tests for custom MarkupExtension dispatch`
   - GREEN `58f9290` `feat(xaml): custom MarkupExtension dispatch via provide_value slot (XAML-02)`

## TDD Gate Compliance

- **Task 2 RED:** 10 of 17 tests failed at run time. They hit the `expect("resolves")` panics and the `NotInTemplate` / `UnknownType` assertions, because dispatch still returned `UnknownExtension` for Binding, TemplateBinding, RelativeSource and x:Type. That is the missing behaviour, not a build failure. The RED commit also added the 4-line `type_name_index` helper so that the test file compiles.
- **Task 2 GREEN:** 17/17 pass.
- **Task 3 RED:** 4 custom-extension tests failed at run time with `UnknownExtension` where the extension's value was expected. The RED commit also contains the uno-props seam the tests compile against: the trait, `ProvideValueFn`, the vtable slot, and the `activate_host_type` field.
- **Task 3 GREEN:** 21/21 pass.
- **REFACTOR:** none.

## Decisions Made

See `key-decisions` in the frontmatter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `uno-xaml` gained internal crate dependencies**
- **Found during:** Tasks 1 and 2.
- **Issue:** Dispatch has to call uno-styling, uno-binding and uno-element. `crates/uno-xaml/Cargo.toml` was not in `files_modified`.
- **Fix:**
  - Added `uno-base`, `uno-styling`, `uno-element` (Task 1) and `uno-binding` (Task 2). These are workspace path crates, not new packages.
  - Added `uno-types` as a dev-dependency.
  - `Cargo.lock` changed only in uno-xaml's dependency list.
- **Commits:** `cfaad03`, `95ef978`.

**2. [Rule 3 - Blocking] `MarkupExtensionError` was created in Task 1 instead of Task 3**
- **Issue:** Task 1's dispatch needs a typed error.
- **Fix:** The enum and its `Display` landed in `uno-props/src/markup_service.rs` in Task 1. The trait and slot followed in Task 3. Two variants were added beyond the plan's list: `InvalidArgument` (bad or unknown arguments) and `UnknownType` (for `{x:Type}`).
- **Commit:** `cfaad03`.

**3. [Rule 1 - Bug avoidance] The return type is `Result<Option<Value>, _>`, not `Result<Value, _>`**
- **Issue:** The plan's behaviour depends on `Value::Unset`, and `uno_props::Value` has no such variant. Adding one would touch every match on `Value` across the workspace.
- **Fix:** `Ok(None)` means UnsetValue, or that the extension applied itself. This matches `ValueConverter`'s existing convention. The slot takes `&mut dyn MarkupServiceProvider`, as the plan specified.
- **Commits:** `cfaad03`, `f3757de`.

**4. [Rule 3 - Blocking] Added the `MarkupContext.activate_host_type` hook**
- **Issue:** `uno_element::activate_type` gives a dynamic type its base's vtable, so a host `MarkupExtension` subclass can never be created with its own `provide_value` slot. The foreign-vtable hook in `activation::find_vtable` belongs to ABI-04, and `activation.rs` is not in this plan's files.
- **Fix:** Added an optional `fn(TypeIndex) -> Option<Strong<DependencyObject>>`, tried before `activate_type`. It is a function pointer, not a closure, and is marked with a `ponytail:` comment to remove it once ABI-04 lands. A subclass that cannot be activated or has no slot reports `NotAMarkupExtension`.
- **Commits:** `f3757de`, `58f9290`.

**5. [Rule 2 - Missing critical] Unresolved `{ThemeResource}` detaches its reference**
- **Issue:** `set_theme_resource_with_scope` installs the live reference even when the key does not resolve. Returning an error on top of that would leave a dangling expression.
- **Fix:** On failure, call `clear_theme_resource` and return `UnresolvedResource(key)`.
- **Commit:** `cfaad03`.

**6. [Scope] Positional arguments to custom extensions go through the service provider**
- **Issue:** WinUI custom markup extensions accept only named arguments, but the plan's test shape uses one positional.
- **Fix:** Added `MarkupServiceProvider::positional_arguments()`. Named arguments are still set as properties.
- **Commit:** `f3757de`.

---

**Total deviations:** 6: 3 blocking, 1 missing-critical, 1 bug avoidance, 1 scope. **Impact:** no new external dependency and no loader-side resolution logic. Every prohibition holds:
- ThemeResource stays live;
- uno-binding and uno-styling are reused, with no loader-side binding evaluator or resource order;
- the vtable slot is a function pointer.

## Issues Encountered

- `cargo` is not on the Bash PATH. Commands were run with `$HOME/.cargo/bin` prepended.
- The workspace warning `unused workspace dependency uno-xaml` is still there, as 06-01 noted. 06-04 resolves it.

## Known Stubs

None.

## Deferred / Known Limits

- ElementName resolution happens inside `BindingExpression` (`namescope::find_name` on the target), so a target that is not yet parented when the binding attaches resolves late. The 06-04 loader controls that order.
- Nested `{ThemeResource}` (for example `Source={ThemeResource X}`) is a one-shot lookup, not a live reference.
- `{RelativeSource}` supports only `Self` and `TemplatedParent`, the modes the uno-binding model has.
- `{x:Bind}`, `{CustomResource}` and `{x:Static}` report `UnknownExtension`.

## User Setup Required

None.

## Next Phase Readiness

- 06-04 can call `parse_markup_extension` on every `XamlNode::Value` and apply the result with a `MarkupContext`. It uses `MarkupExtensionValue::error(file, &err)` for positioned load errors and `type_name_index` for `TargetType="{x:Type ...}"`.
- ABI-04 can replace `activate_host_type` with a foreign-vtable hook in `activation::find_vtable`.

## Self-Check: PASSED

- Created files exist: `crates/uno-xaml/src/markup_extensions.rs`, `crates/uno-xaml/tests/markup_extensions.rs`, `crates/uno-props/src/markup_service.rs`.
- Commits `cfaad03`, `95ef978`, `09215cf`, `f3757de` and `58f9290` are ancestors of HEAD (5 commits, measured from `plan_head_before`).
- Plan verification:
  - `cargo test -p uno-xaml --test markup_extensions`: 21/21. All of `uno-xaml`: 38 pass.
  - `cargo test -p uno-props`: 101 pass. `-p uno-styling`: 93 pass. `-p uno-binding`: 113 pass.
  - `cargo clippy -p uno-props -p uno-xaml --all-targets -- -D warnings`: clean.
  - `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
  - `cargo check --workspace --all-targets`: clean.
- Acceptance greps:
  - `pub fn parse_markup_extension` = 1;
  - `set_theme_resource` ≥ 1;
  - `TemplateBinding` = 13;
  - `RelativeSource` = 11;
  - `provide_value` in `class_vtable.rs` = 6;
  - `MarkupServiceProvider` in `markup_extensions.rs` = 2;
  - the `markup_service` tests are listed by `cargo test -p uno-props -- --list`.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*

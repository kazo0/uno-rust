---
phase: 04-styling-templating-animation-and-binding
plan: 07
subsystem: ui-core
tags: [rust, uno-binding, uno-props, uno-styling, binding, converters, diagnostics, debug-settings]
status: complete
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: F-1 expression map with on_enter, F-2 diagnostics sink, namescope templated-parent map (04-01); BindableObject, ExternalObjectReference, PropertyPathParser and PropertyPathListener (04-04); Application.DebugSettings and the BindingFailed event index (04-05)
provides:
  - uno_binding::binding::{Binding, BindingMode, UpdateSourceTrigger, ValueConverter, ValueConverterObject}
  - uno_binding::binding_expression::{BindingExpression (update_source, data_item, parent_binding), set_binding, get_binding_expression, binding_failed_message}
  - uno_binding::relative_source::{RelativeSource, RelativeSourceMode}
  - uno_binding::binding_operations::BindingOperations::set_binding
  - uno_binding::default_value_converter::convert and dynamic_value_converter::{convert, convert_back, is_instance_of} (WinUI ports)
  - PropertyPathListener::{set_value, leaf_property, broken_reason, source}
  - uno_props::PropertyExpression::can_set_value (TwoWay set-through), uno_props::diagnostics::record_always, DependencyObject::default_value_for (now pub)
  - uno_styling::Application::existing
affects: [04-08, 04-10, 04-13, 04-14]

actuals:
  tokens: 48000
  tasks: 3
  commits: 3
plan_head_before: 73a432c4de3a23456dd6a785c7ade5ff6adca87b
plan_head_after: aec0c187a8987ec1487134d9604f68a6a15371be

tech-stack:
  added: []
  patterns:
    - BindingExpression as a PropertyExpression in the F-1 map; callbacks reach it through an integer id in a thread-local registry (no raw-pointer derefs)
    - WinUI BEState guard (SettingTarget / SettingSource) for re-entrancy and TwoWay loops
    - IValueConverter as a Rust trait wrapped in a DependencyObject typed IValueConverter (ExternalObjectReference pattern)
    - binding failures always recorded; BindingFailed message passed beside RoutedEventArgs through a scoped thread-local

key-files:
  created:
    - crates/uno-binding/src/binding.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-binding/src/binding_operations.rs
    - crates/uno-binding/src/relative_source.rs
    - crates/uno-binding/src/default_value_converter.rs
    - crates/uno-binding/src/dynamic_value_converter.rs
    - crates/uno-binding/tests/binding_expression.rs
    - crates/uno-binding/tests/binder.rs
    - crates/uno-binding/tests/diagnostics.rs
    - crates/uno-binding/tests/common/mod.rs
    - crates/uno-element/tests/binding.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/Given_Binder.TwoWay.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/Given_Binder.Converter.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/Given_Binder.TargetNullValue.cs.json
  modified:
    - crates/uno-binding/Cargo.toml
    - crates/uno-binding/src/lib.rs
    - crates/uno-binding/src/bindable_object.rs
    - crates/uno-binding/src/external_object_reference.rs
    - crates/uno-binding/src/property_path_listener.rs
    - crates/uno-binding/src/property_path_step.rs
    - crates/uno-props/src/expression.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/diagnostics.rs
    - crates/uno-styling/src/application.rs
    - tracking/upstream-tests (13 inventories re-dispositioned; see below)
    - .planning/phases/04-styling-templating-animation-and-binding/deferred-items.md

decisions:
  - "Binding failures always write the structured record (record_always), not only in strict mode: WinUI always traces a failed binding and BIND-04 forbids silent failures; the strict flag keeps governing template/VSM/theme diagnostics."
  - "BindingFailed is raised only when an Application exists, its DebugSettings.IsBindingTracingEnabled is true and a handler is registered (DebugOutput::LogBindingErrorMessage); a binding never creates an Application."
  - "A TwoWay binding stays attached on a local set and pushes the value to its source (WinUI GetCanSetValue via a new PropertyExpression::can_set_value); ClearValue still detaches."
  - "UpdateSourceTrigger.LostFocus behaves as Default (PropertyChanged) until Phase 5 focus: awaiting:phase5:focus."
  - "An empty or '.' path binds to the source itself without a listener (SourceAccessPathStep), so primitive DataContexts work."
---

# Phase 4 Plan 07: Binding Expressions and Diagnostics Summary

**The `{Binding}` pipeline on the 04-04 path listener. It resolves the source from Source, ElementName, RelativeSource Self or TemplatedParent, or the inherited DataContext. It supports OneTime, OneWay and TwoWay with PropertyChanged and Explicit triggers, and runs values through Converter, TargetNullValue, the WinUI DynamicValueConverter/DefaultValueConverter ports and FallbackValue. Every failure leaves a structured record and raises `DebugSettings.BindingFailed` when tracing is on.**

## Performance

- **Tasks:** 3 of 3
- **Commits:** 3 (plus this docs commit)
- **Files:** 38 changed in the code commits

## Accomplishments

- **Task 1 (tracer):** `Binding` is a DO with typed accessors and a vtable in the uno-binding registry. `BindingExpression` sits in the F-1 expression map. Its own Local write is guarded (`is_own_write`) and any other local set detaches it. It activates on `set_binding` and re-resolves on `on_enter`, and a DataContext observer follows inherited changes. The one-way `uno-binding -> uno-styling` manifest edge is in place: `cargo tree -p uno-styling` shows no `uno-binding`.
- **Task 2:** WinUI `ConvertToTarget`, `UpdateSourceInternal`, `GetConvertedFallbackOrDefaultValue` and `GetConvertedTargetNullOrDefaultValue` ported, plus TwoWay through `can_set_value`, Explicit through `update_source()`, OneTime that transfers only on activation and DataContext changes, `RelativeSource` and `ElementName`. The `DefaultValueConverter` port covers string↔number, string→core value (bool, enum by name, the uno-types struct parsers, brush via `SolidColorBrush::from_string`), number↔number truncation, value→string and bool↔Visibility. `BindingOperations::set_binding` added. Uno rows ported: TwoWay 6/7, Converter 4/4, TargetNullValue 3/3, Indexer 16, BindingPath 1, Border 1, DependencyProperty.DataContext 2.
- **Task 3:** Path errors (a missing member on a non-null source, an unresolved ElementName, a malformed path), converter and built-in conversion failures, and target or source setter failures each record `BindingPathBroken`, `BindingConvertFailed` or `BindingSetterFailed`. Each record holds the weak target, the property, the path and the reason. `DebugSettings.BindingFailed` is raised once per failure, with the message available through `binding_failed_message()`.

## Verification

- `cargo test -p uno-binding`: 68 passed (binding_expression 22, binder 30, diagnostics 7, bindable_object 9; property_path 44 unchanged and passing).
- `cargo test -p uno-element --test binding`: 3 passed.
- `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB`): exit 0, 1339 passed, 0 failed.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --test-log target/test.log`: no violations, and no `awaiting:04-07` rows remain.
- Tracer gate: the auto-mode re-run of `<verify>` passed before expansion.

## Tracker dispositions (the 75 `awaiting:04-07:binding` rows)

| Inventory | Rows | Disposition |
|-----------|------|-------------|
| Given_Binder.Indexer.cs | 16 | ported (`tests/binder.rs`) |
| Given_BindingPath.cs | 1 / 2 | ported `When_SetValue_Then_TargetUpdated`; 2 rows `n/a:uno-internal-bindingpath-animation-write-mode` (Uno's internal `BindingPath(forAnimations)`; port storyboards write through `set_animated_value`, 04-06) |
| Given_Border.cs | 1 | ported (`uno-element/tests/binding.rs`) |
| Given_DependencyProperty.DataContext.cs | 2 | ported (`uno-element/tests/binding.rs`) |
| Given_ContentPresenter.cs | 11 | `awaiting:04-13:binding` (04-13 owns the ContentPresenter binding rows) |
| Given_ItemsPresenter.cs | 2 | `awaiting:04-13:binding` (Header/Footer through ItemsControl templates) |
| Given_Image.cs, Given_TextBlock.cs | 1 + 1 | `awaiting:phase6:xaml` (XAML pages) |
| Given_DependencyProperty{,.ManualPropagation,.Propagation,.TypeDefaultValue,.Weak}.cs | 38 | `awaiting:04-14:binding-host` (see Issues) |

New inventories: Given_Binder.TwoWay (6 ported, `When_TwoWay_And_ConvertBack_Normal_xBind` is `awaiting:phase9:xbind`), Given_Binder.Converter (4 ported), Given_Binder.TargetNullValue (3 ported). `Given_Binding.cs` and `Given_BindingExpression.cs` are not cited because they are XAML-page and runtime-window suites (Phase 6). The behaviours they cover (ElementName, modes, Fallback/TargetNull, UpdateSource) have direct tests in `binding_expression.rs`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] Binding records bypass the strict flag**
- **Found during:** Task 3
- **Issue:** The F-2 `record` is a no-op unless strict is on, but BIND-04 and the plan truth require a record every time.
- **Fix:** Added `uno_props::diagnostics::record_always`. `record` now calls it after the strict check, so strict behaviour is unchanged.
- **Files:** crates/uno-props/src/diagnostics.rs
- **Commit:** aec0c18

**2. [Rule 2 - Missing critical] TwoWay local sets detached the binding**
- **Found during:** Task 2 design
- **Issue:** F-1 detached every expression on a local set. WinUI keeps a TwoWay binding (`GetCanSetValue`), and the Uno TwoWay rows depend on that.
- **Fix:** Added `PropertyExpression::can_set_value` (default false). `set_local` skips the detach when it returns true. `clear_value` still detaches.
- **Files:** crates/uno-props/src/expression.rs, crates/uno-props/src/property_system.rs
- **Commit:** 9989011

**3. [Rule 3 - Blocking] Target default value was crate-private**
- **Fix:** `DependencyObject::default_value_for` is now `pub`. This is WinUI's `GetDefaultValueInternal`, which a broken binding writes to the target.
- **Commit:** 9989011

**4. [Rule 1 - Bug] `Application::debug_settings()` returned a new object on every call**
- **Found during:** Task 3 (`BindingFailed` handlers never ran)
- **Issue:** `Application.DebugSettings` is read-only in the model, so the `set_value` that cached it failed silently and every call created a new `DebugSettings`.
- **Fix:** Store it with `set_value_internal` (F-6).
- **Files:** crates/uno-styling/src/application.rs
- **Commit:** aec0c18

**5. [Rule 3 - Blocking] Path listener could not write or report its leaf**
- **Fix:** `evaluate_path` now reports a broken step, so a missing member is told apart from a null intermediate. Added `PropertyPathListener::{set_value, leaf_property, broken_reason, source}` and `BindingSource::{set, set_index}`.
- **Commit:** 9989011

**6. [Scope] Uno-element-hosted test file**
- **Reason:** `port-status` checks ported rows in the citing file's crate. The Border and DataContext rows are cited from uno-element, so their tests are in `crates/uno-element/tests/binding.rs`. This is a new file and does not touch the 04-09 sibling's files.

## Issues Encountered / Deferred

- **38 rows in inventories cited from uno-props cannot be ported where they are cited:** uno-props sits below uno-binding. They are dispositioned `awaiting:04-14:binding-host:...` with the reason. The fix options (a uno-props dev-dependency on uno-binding, or re-homing the citation) are recorded in `deferred-items.md`. This is a structural choice for the 04-14 or phase-close owner.
- **BindingFailed message text** follows WinUI's `TEXT_BINDINGTRACE_*` shape, but the resource strings were not located (research A2, flagged in the plan). verify-work should diff the text.
- **Default trigger table:** Default is PropertyChanged for every target. WinUI's one LostFocus default (`TextBox.Text`) arrives with TextBox and Phase 5 focus.
- **Self and TemplatedParent bindings** hold their target strongly through the listener. `on_leave` breaks that cycle for live elements. A self-bound element that never enters the tree lives until its binding is detached; this is marked with a `ponytail:` comment.

## Known Stubs

None. LostFocus is a documented deferral (`awaiting:phase5:focus`), not a stub.

## Threat Flags

None beyond the plan's register. T-04-19 (re-entrant converter) has the test `reentrant_converter_setting_target_does_not_panic`. T-04-20 (weak record targets) has `stale_source_target_released_does_not_panic`. T-04-21 (TwoWay loop) has `two_way_binding_loop_between_two_objects_terminates` and `when_modified_from_callback_and_two_way`.

## Self-Check: PASSED

- Created files exist (binding.rs, binding_expression.rs, binding_operations.rs, relative_source.rs, default_value_converter.rs, dynamic_value_converter.rs, tests/binder.rs, tests/diagnostics.rs, uno-element/tests/binding.rs, three new inventories).
- Commits 9989011, 6111a29 and aec0c18 are ancestors of HEAD.

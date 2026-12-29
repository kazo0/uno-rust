---
phase: 02-object-model-and-api-model
plan: "09"
subsystem: object-model
tags: [uno-props, dependency-property, dependency-object, value, class-vtable, property-store, callbacks, foreign, solid-color-brush, objm-03, abi-03, objm-06]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-03"
    provides: uno-types value structs (Color, Thickness, Point, Size, Rect, CornerRadius, GridLength, Duration, KeyTime, Matrix, FontWeight) and color_from_string
  - phase: 02-object-model-and-api-model
    plan: "02-04"
    provides: uno-base Strong/Weak/Owner refcount, ForeignRef, live_objects
  - phase: 02-object-model-and-api-model
    plan: "02-07"
    provides: uno-meta metadata_api (TypeIndex/PropertyIndex, property_info, declaring_type, is_assignable_from) and dynamic_metadata (register_type, register_property, DYNAMIC_BASE)
  - phase: 02-object-model-and-api-model
    plan: "02-08"
    provides: WinUI-sourced generated defaults (DefaultValue in uno-meta generated.rs)

provides:
  - crates/uno-props/src/value.rs — Value (Null, Bool, I32, I64, F64, Str, Enum, Struct, Object, Foreign), StructValue, kind(), from_default(), zero_of_type(), WinUI change-suppression equality
  - crates/uno-props/src/class_vtable.rs — ClassVTable with base chaining and slots create, on_property_changed, default_value, drain_class_data
  - crates/uno-props/src/dependency_object.rs — DependencyObject on ADR 0003 storage, Owner impl, LocalValue, observers, class_data
  - crates/uno-props/src/dependency_property.rs — PropertyMetadata (default, create_default, changed), DependencyProperty::register / register_with_type / get_metadata, PropertyChange, PropertyError
  - crates/uno-props/src/property_system.rs — sparse local store, default resolution, validation, callout pipeline
  - crates/uno-props/src/solid_color_brush.rs — SolidColorBrush ClassVTable chain, create, from_string, color/opacity helpers
  - crates/uno-props/tests/store.rs — 57 tests (tracer, ported Uno tests, validation/callback/observer/custom-DP/Foreign behaviour)
  - crates/uno-props/tests/reentrancy.rs — SPIKE-06 torture order and re-entrant mutation/drop tests
  - tracking/upstream-tests/uno/.../DependencyProperty/*.cs.json (8 inventories) and RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json
  - tracking/deviations/02-09-store-winui-differs.md — two WinUI-vs-Uno store behaviour deviations

affects: [02-10, 02-11, 02-12, 02-13, 02-14, 02-15, 02-16]

actuals:
  tokens: 37370   # chars/4 over the realized diff (149,483 chars)
  tasks: 3
  commits: 3      # measured: git rev-list --count 6cfe299f6e63972cf028de40a8dbf410e9790f39..90291c717433e0d57d8a7711dc0fdf86eece37ff
  plan_head_before: 6cfe299f6e63972cf028de40a8dbf410e9790f39
  plan_head_after: 90291c717433e0d57d8a7711dc0fdf86eece37ff

tech-stack:
  added: []
  patterns:
    - "Value enum is the only value type of the store; clones share Object (Strong) and Foreign (Rc<ForeignRef>) handles; Foreign releases once on the last clone"
    - "DependencyObject { type_index, class, store: RefCell<SmallVec<[(PropertyIndex, Entry); 4]>>, observers: RefCell<Vec<Observer>>, class_data: RefCell<Option<Box<dyn Any>>> } — every borrow is scoped to one statement/helper that returns before any callout"
    - "ClassVTable slots: type_index, base, create, on_property_changed, default_value, drain_class_data (fn pointer aliases CreateFn, PropertyChangedHookFn, DefaultValueHookFn, DrainClassDataFn); base hooks are chained explicitly"
    - "Metadata changed callbacks are plain fn(&DependencyObject, &PropertyChange); RegisterPropertyChangedCallback observers are extern \"C\" fn(ctx, *const DependencyObject, *const PropertyChange) with a u64 token"
    - "Custom DP metadata lives in a thread-local side table keyed by the dynamic PropertyIndex; callbacks are copied out before calling and no borrow is held"
    - "Dynamic type tests pair a runtime TypeIndex with a static ClassVTable via DependencyObject::with_type(type_index, &VT)"

key-files:
  created:
    - crates/uno-props/src/value.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/dependency_property.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/solid_color_brush.rs
    - crates/uno-props/tests/store.rs
    - crates/uno-props/tests/reentrancy.rs
    - tracking/deviations/02-09-store-winui-differs.md
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyPropertyDetailsCollection.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json
  modified:
    - crates/uno-props/src/lib.rs

key-decisions:
  - "DependencyObject layout for 02-10..02-16: one non-generic struct with type_index, class vtable, sparse store of Entry { local: Option<Value> } (02-10 extends Entry with style/inheritance/animation levels), observer list, and an Any-typed class_data slot for subclass state"
  - "ClassVTable slots for later plans: type_index, base, create(TypeIndex)->Strong<DependencyObject>, on_property_changed, default_value, drain_class_data; later plans append slots they need"
  - "Default resolution order: class vtable default_value hook (WinUI GetDefaultValueInternal / Uno GetDefaultValue2) -> custom CreateDefaultValueCallback -> custom registered default -> generated DefaultValue -> zero-of-type; a create-default Null falls back to zero-of-type"
  - "zero-of-type follows WinUI StaticStore: primitives 0/false, enum 0 (null when value_type is untyped), structs zero except GridLength = 1* (CDependencyObject::DefaultValueGridLength), string/object/unknown types null"
  - "Set-value validation is WinUI-faithful: custom DPs accept any value including null; generated properties reject a mismatched kind/struct type/object assignability and reject null for non-nullable value kinds with TypeMismatch (two Uno disagreements logged in tracking/deviations/02-09-store-winui-differs.md)"
  - "Change callout order: metadata changed callback -> class vtable on_property_changed (explicit base chaining) -> observers in registration order; observers dispatch over a snapshot and skip entries removed during dispatch"
  - "Change suppression compares effective values with WinUI semantics: object identity, Foreign Rc::ptr_eq, f64 NaN == NaN, struct/string value equality"
  - "Value::from_default maps DefaultValue::Struct field arrays by API-model field order (alphabetical) using the property's value_type; Computed resolves to zero-of-type unless a vtable hook supplies a value"
  - "No 02-09-default-value-provider.md was needed: every test in Given_DependencyProperty.DefaultValueProvider.cs has a WinUI counterpart or is awaiting:02-13:tree"

patterns-established:
  - "Ported files carry //! Port of: headers with winui@14364e6c / uno@2644c82a6f paths and //! Tests: lines added together with their captured inventory"
  - "Tests for dynamic types register a unique dynamic type per test via uno_meta::register_type and create objects with DependencyObject::with_type(type_index, &STATIC_VTABLE)"
  - "Re-entrancy tests use thread-local logs/counters and fn-pointer callbacks, never boxed closures"

requirements-completed: [OBJM-03, ABI-03, OBJM-06]

coverage:
  - id: D1
    description: "Non-generic Value enum with struct/object/foreign kinds, generated default conversion and WinUI change-suppression equality; zero-of-type incl. GridLength 1*"
    requirement: OBJM-03
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/store.rs#when_are_different, #when_register_without_default_value_then_known_value_type_has_win_ui_default, #when_register_without_default_value_then_other_value_type_is_null, #when_get_default_value"
        status: pass
    human_judgment: false
  - id: D2
    description: "Sparse local/default store on DependencyObject: get/set/clear/read_local_value, TypeMismatch/ReadOnly/NotOnType validation, callback order (metadata -> vtable -> observers), observer snapshot semantics, SPIKE-06 re-entrancy torture"
    requirement: OBJM-03
    verification:
      - kind: unit
        ref: "cargo test -p uno-props (57 store tests + 3 reentrancy tests); tests/store.rs#type_mismatch_changes_nothing_and_fires_nothing, #callback_order_is_metadata_vtable_then_observers, #observer_snapshot_semantics; tests/reentrancy.rs#spike_06_torture_order_on_real_store"
        status: pass
    human_judgment: false
  - id: D3
    description: "Host-defined custom DPs with PropertyMetadata (static default, CreateDefaultValueCallback invoked per default resolution, changed callback) and Foreign values released exactly once"
    requirement: ABI-03
    verification:
      - kind: unit
        ref: "tests/store.rs#when_create_default_value_callback, #create_default_value_callback_per_instance_and_no_borrow, #create_default_value_callback_null_falls_back_to_zero_of_type, #create_default_value_callback_wrong_kind_is_type_mismatch, #create_default_value_callback_foreign_and_object_fresh_per_call, #custom_dp_every_value_kind_round_trips, #foreign_released_once_when_overwritten_cleared_and_owner_drops"
        status: pass
    human_judgment: false
  - id: D4
    description: "SolidColorBrush as an activatable DependencyObject with Color and Opacity (default 1.0) and brush-from-string"
    requirement: OBJM-06
    verification:
      - kind: unit
        ref: "tests/store.rs#tracer_solid_color_brush_local_default_observer_and_from_string"
        status: pass
    human_judgment: false
  - id: D5
    description: "Upstream Uno test inventories captured and triaged; port-status gate green with ported tests passing"
    requirement: OBJM-03
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; uno-props rows 9/9 and 30/30 ported passing); cargo xtask stub-gate; cargo clippy -p uno-props --all-targets -- -D warnings; cargo test --workspace"
        status: pass
    human_judgment: false

duration: 4 min
started: 2026-12-16T04:52:44Z
completed: 2026-12-16T04:56:11Z
status: complete
---

# Phase 2 Plan 9: Property system core, callouts, custom DPs and SolidColorBrush Summary

**`uno-props` now has the non-generic property-system core: `Value`, `ClassVTable`, `DependencyObject` on ADR 0003 storage, a sparse local/default store with WinUI callout order and observer snapshots, host-defined custom DPs with `CreateDefaultValueCallback` and `Foreign` values, and `SolidColorBrush` with brush-from-string — backed by 60 passing tests and 9 triaged Uno inventories.**

## Performance

- **Duration:** 4 min
- **Started:** 2026-12-16T04:52:44Z
- **Completed:** 2026-12-16T04:56:11Z
- **Tasks:** 3/3
- **Files modified:** 19 (18 created, 1 modified)
- **Tests:** `cargo test -p uno-props` 60 passed (57 `store` + 3 `reentrancy`); `cargo test --workspace` exit 0

## Accomplishments
- `Value` enum (Null, Bool, I32, I64, F64, Str, Enum, Struct, Object(Strong<DependencyObject>), Foreign(Rc<ForeignRef>)) with WinUI change-suppression equality (NaN == NaN, object identity, Foreign Rc::ptr_eq) and `from_default`/`zero_of_type` (GridLength zero = 1* per WinUI `DefaultValueGridLength`).
- `DependencyObject` + `ClassVTable` (base chaining, `create`, `on_property_changed`, `default_value`, `drain_class_data`), sparse local store, default resolution through vtable hook → create-default → registered default → generated default → zero-of-type.
- WinUI-faithful validation (`TypeMismatch`, `ReadOnly`, `NotOnType`, `UnknownProperty`, `Duplicate`), callout order metadata → vtable → observers, snapshot observer dispatch, and the SPIKE-06 re-entrancy torture order with zero borrow panics.
- Host-defined custom DPs above `DYNAMIC_BASE` with `PropertyMetadata` (static default, `CreateDefaultValueCallback` invoked on every default resolution outside any borrow, changed callback), `Foreign` release-once semantics, and every value kind round-tripping for custom and generated properties.
- `SolidColorBrush` with Brush → DependencyObject vtable chain, `Color` (default transparent black), `Opacity` (default 1.0 from the generated WinUI default), and `from_string("Red")` → `#FFFF0000`.
- 9 Uno test inventories captured and triaged: 40 ported tests (30 Given_DependencyProperty, 1 Given_DependencyObject, 3 TypeDefaultValue, 5 DefaultValueProvider, 1 RuntimeTests), the rest given `awaiting:` or `n/a:` dispositions with reasons; 2 WinUI-vs-Uno store disagreements logged in `tracking/deviations/02-09-store-winui-differs.md`.

## Layout and vtable contract for plans 02-10..02-16

- `DependencyObject { type_index: TypeIndex, class: &'static ClassVTable, store: RefCell<SmallVec<[(PropertyIndex, Entry); 4]>>, observers: RefCell<Vec<Observer>>, class_data: RefCell<Option<Box<dyn Any>>> }`; `Entry { local: Option<Value> }` (02-10 extends `Entry` with the style/inheritance/animation levels and template-bound bit); `Observer { token: u64, property: PropertyIndex, callback: PropertyChangedCallbackFn, ctx: *mut c_void }`.
- `ClassVTable { type_index, base: Option<&'static ClassVTable>, create: Option<CreateFn>, on_property_changed: Option<PropertyChangedHookFn>, default_value: Option<DefaultValueHookFn>, drain_class_data: Option<DrainClassDataFn> }` — `ClassVTable::create_object()` uses `create` or falls back to `DependencyObject::with_type`.
- `DependencyObject::with_type(type_index, &'static vtable)` lets a runtime-registered dynamic type share a static vtable (used by tests and by foreign subclasses later).
- `PropertyChangedCallbackFn = extern "C" fn(ctx, *const DependencyObject, *const PropertyChange)`; `ChangedFn = fn(&DependencyObject, &PropertyChange)`; `CreateDefaultFn = fn() -> Value`; `PropertyMetadata { default, create_default, changed }` in a thread-local side table keyed by `PropertyIndex`.
- `LocalValue::{Unset, Value(Value)}` (02-10 adds the template-bound case); `DependencyProperty::get_metadata`/`find`/`register`/`register_with_type` are available for later plans; `SolidColorBrush::class_vtable()` is the activation hook for 02-12.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — Value, DependencyObject and local/default store** - `96fc806` (feat)
2. **Task 2: Callback pipeline, validation, re-entrancy and ported Uno tests** - `aee3c4f` (feat)
3. **Task 3: Host-defined custom DPs with Foreign values** - `90291c7` (feat)

**Plan metadata:** this SUMMARY commit (docs: complete plan)

## Files Created/Modified
- `crates/uno-props/src/value.rs` - Value, StructValue, kind, from_default, zero_of_type, equality
- `crates/uno-props/src/class_vtable.rs` - ClassVTable and fn-pointer aliases
- `crates/uno-props/src/dependency_object.rs` - DependencyObject, Owner, observers, class_data
- `crates/uno-props/src/dependency_property.rs` - PropertyMetadata, DependencyProperty, PropertyChange, PropertyError
- `crates/uno-props/src/property_system.rs` - sparse store, default resolution, validation, callout pipeline
- `crates/uno-props/src/solid_color_brush.rs` - SolidColorBrush vtables, create, from_string, color/opacity
- `crates/uno-props/src/lib.rs` - module wiring and re-exports
- `crates/uno-props/tests/store.rs` - 57 tests (tracer, ported Uno tests, behaviour tests)
- `crates/uno-props/tests/reentrancy.rs` - SPIKE-06 torture order and re-entrant mutation/drop tests
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/*.json` - 8 captured, triaged inventories
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json` - RuntimeTests inventory
- `tracking/deviations/02-09-store-winui-differs.md` - two WinUI-vs-Uno behaviour deviations

## Decisions Made
- Layout and ClassVTable contract recorded above for 02-10..02-16.
- WinUI-faithful null handling: custom DPs store `Value::Null`; generated non-nullable value-kind properties reject null with `TypeMismatch`; generated reference kinds accept null; a create-default or static default of `Value::Null` falls back to zero-of-type.
- Tests keep the mapped upstream names; the three Uno null-on-value-type tests assert the WinUI outcome, and the wrong-type test is `n/a:winui-rejects-type-mismatch`, both explained in `tracking/deviations/02-09-store-winui-differs.md`.
- `DefaultValueProvider` tests are ported against the class vtable `default_value` hook (derived hooks chain to base explicitly); no `02-09-default-value-provider.md` was needed.
- `n/a:` dispositions are limited to Uno-only behaviour: coercion tests, `DependencyPropertyDetailsCollection` storage tests, the Uno enum table test, the Bindable attribute test, and the WinUI-rejects type-mismatch test.

## Deviations from Plan

None - plan executed as written. Two WinUI-vs-Uno behaviour disagreements were found while porting and logged in `tracking/deviations/02-09-store-winui-differs.md` (wrong-typed value accepted by Uno vs rejected by WinUI; null on a custom value-type DP converted to default by Uno vs stored by WinUI).

## Issues Encountered
- Task 1's tracer already implemented the store, validation, callback pipeline, create-default and Foreign handling, so Task 2/3's TDD test-first passes surfaced no implementation gaps (one off-by-one counter expectation in `when_create_default_value_callback` was corrected in the test).
- `When_GetDefaultValue` exists in both `Given_DependencyProperty.cs` and `Given_DependencyProperty.DefaultValueProvider.cs`; one Rust test (`when_get_default_value`) covers both mapped entries.
- `When_Register_Without_DefaultValue_Then_Known_ValueType_Has_WinUI_Default` maps to `..._has_win_ui_default` under the tracker's CamelCase-to-snake_case rule (consecutive capitals split).

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `uno-props` is ready for plan 02-10 to extend `Entry` with the full precedence stack (Style/BuiltInStyle/Inherited/Animation modifier, template-bound flag, `GetAnimationBaseValue`, `UnsetValue`).
- `ClassVTable::default_value` and `on_property_changed` are the hooks later plans (02-12 elements, 02-13 tree, 02-15 inheritance/theming) build on; `drain_class_data` lets subclass state participate in iterative release.
- `cargo test --workspace`, `cargo clippy -p uno-props --all-targets -- -D warnings`, `cargo xtask stub-gate` and `cargo xtask port-status --check` all pass.

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: `crates/uno-props/src/value.rs`, `class_vtable.rs`, `dependency_object.rs`, `dependency_property.rs`, `property_system.rs`, `solid_color_brush.rs`, `tests/store.rs`, `tests/reentrancy.rs`, `tracking/deviations/02-09-store-winui-differs.md`, and all 9 inventory JSONs.
- Commits exist on this branch: `96fc806`, `aee3c4f`, `90291c7` (all ancestors of HEAD).
- `cargo test -p uno-props`: 57 store + 3 reentrancy passed; `cargo test --workspace`: exit 0; `cargo clippy -p uno-props --all-targets -- -D warnings`: clean; `cargo xtask stub-gate`: exit 0; `cargo xtask port-status --check`: exit 0.

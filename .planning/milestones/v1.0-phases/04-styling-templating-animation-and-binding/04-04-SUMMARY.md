---
phase: 04-styling-templating-animation-and-binding
plan: 04
subsystem: ui-core
tags: [rust, uno-binding, bindable-object, external-object-reference, property-path, path-listener, collection-source, uno-props, uno-element]
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-01: uno-binding crate + vtables() seam, uno-props diagnostics/expression/namescope seams, re-dispositioned tracker rows"
provides:
  - "BindableObject trait seam (get/set/subscribe/unsubscribe, index + VectorChanged hooks) with DependencyObject blanket impl (D-03)"
  - "ExternalObjectReference wrapper DO carrying Rc<dyn BindableObject> in class_data (fits Value::Object and inherited DataContext)"
  - "WinUI PropertyPathParser port: dotted names, (Owner.Attached), [int] and [\"string\"] indexers, typed PathParseError with offset"
  - "PropertyPathListener with per-step subscription, intermediate re-subscription, collection VectorChanged updates, mutation-order delivery and re-entrancy queue"
  - "uno-props CollectionSource seam + ClassVTable::collection hook wired into uno-element collection vtables"
affects: [04-07]

actuals:
  tokens: 29508
  tasks: 3
  commits: 4
  plan_head_before: 908e14758ccae84bb6c266c89d4a4b03e49ab0d6
  plan_head_after: 886e459f319638b4417b7a9a74195d1688ad3607

tech-stack:
  added: []
  patterns:
    - "thread-local integer-id registry bridging extern C fn pointers to Rust callbacks without raw-pointer deref (safe, forbid(unsafe_code))"
    - "snapshot-then-call on every subscription list; state moved out of RefCell before evaluation and consumer callback (ADR 0003)"
    - "re-entrant notifications queued by count and delivered in mutation order without coalescing or drops"
    - "type-erased collection seam (CollectionSource in uno-props) exposed through ClassVTable::collection so uno-binding stays below uno-element"
    - "synthetic internal TypeIndex for non-public DO wrappers instead of entering the public API model/C ABI"

key-files:
  created:
    - crates/uno-binding/src/bindable_object.rs
    - crates/uno-binding/src/external_object_reference.rs
    - crates/uno-binding/src/property_path_parser.rs
    - crates/uno-binding/src/property_path_step.rs
    - crates/uno-binding/src/property_path_listener.rs
    - crates/uno-binding/tests/bindable_object.rs
    - crates/uno-binding/tests/property_path.rs
    - crates/uno-props/src/collection.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/Given_Binder.inpc.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/Given_BindingPath.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/Given_Binder.Indexer.cs.json
  modified:
    - crates/uno-binding/Cargo.toml
    - crates/uno-binding/src/lib.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/lib.rs
    - crates/uno-element/src/observable_vector.rs
    - crates/uno-element/src/dependency_object_collection.rs
    - crates/uno-element/src/item_collection.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/src/inline_collection.rs
    - crates/uno-element/src/transform_group.rs
    - crates/uno-element/src/grid_definitions.rs
    - crates/uno-element/src/gradient_stop_collection.rs
    - Cargo.lock

key-decisions:
  - "BindableObject callback is extern \"C\" fn(*mut c_void) (per-property subscription carries the name); the listener's consumer callback is a plain Rust fn pointer (ctx, Option<&Value>) so neither lib nor tests need unsafe"
  - "ExternalObjectReference takes a synthetic internal TypeIndex (0x3FFF_FFFF) rather than entering the public API model / C ABI header; its vtable lives in uno_binding::vtables() and wrap() constructs through that registry"
  - "Collection observation is a new uno-props CollectionSource trait + ClassVTable::collection hook; CollectionChange/VectorChangedFn moved to uno-props and re-exported by uno-element"
  - "Parser follows the plan's behavior list where it tightens WinUI: empty path, leading '.', stray ']'/')' are typed errors (WinUI accepts '' as SourceAccess, '.A' as A, 'A]B' as a property name); attached owners resolve by full name or unique short name"
  - "Uno's colon attached syntax and whitespace trimming are dispositioned n/a in Given_BindingPath (WinUI wins, D-09); the complex-path port uses WinUI-valid hello[world].(Grid.Row).value"

requirements-completed: [BIND-01, BIND-02]

coverage:
  - id: D1
    description: "BindableObject trait seam with DependencyObject blanket impl and ExternalObjectReference wrapper for Rust view-models (D-03)"
    requirement: BIND-02
    verification:
      - kind: unit
        ref: "crates/uno-binding/tests/bindable_object.rs#view_model_in_data_context_is_inherited"
        status: pass
      - kind: unit
        ref: "crates/uno-binding/tests/bindable_object.rs#dependency_object_blanket_impl_reads_writes_and_subscribes"
        status: pass
    human_judgment: false
  - id: D2
    description: "WinUI PropertyPathParser port with typed errors and offset (BIND-01 path half)"
    requirement: BIND-01
    verification:
      - kind: unit
        ref: "crates/uno-binding/tests/property_path.rs#when_parse_complex_path"
        status: pass
      - kind: unit
        ref: "crates/uno-binding/tests/property_path.rs#rejects_unknown_attached_owner"
        status: pass
    human_judgment: false
  - id: D3
    description: "Path listeners with per-step re-subscription and collection VectorChanged notification (BIND-02)"
    requirement: BIND-02
    verification:
      - kind: unit
        ref: "crates/uno-binding/tests/property_path.rs#listener_updates_on_intermediate_change"
        status: pass
      - kind: unit
        ref: "crates/uno-binding/tests/property_path.rs#listener_updates_on_collection_mutation"
        status: pass
      - kind: unit
        ref: "crates/uno-binding/tests/property_path.rs#listener_reentrant_set_is_delivered_after_current_callback"
        status: pass
    human_judgment: false
  - id: D4
    description: "Ported Uno Given_Binder.inpc, Given_BindingPath and Given_Binder.Indexer (read-only) rows with tracker inventories"
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check --test-log target/test.log"
        status: pass
    human_judgment: false

duration: 24 min
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 04: Binding Source Seam, Property Path Parser and Path Listeners Summary

**One `BindableObject` trait serves DependencyObject and Rust view-model sources (D-03), the WinUI path grammar parses to typed steps, and property/collection notifications flow through dotted and indexed paths with per-step re-subscription.**

## Performance

- **Duration:** 24 min
- **Started:** 2026-12-17T14:10:00Z (approx.)
- **Completed:** 2026-12-17T14:34:00Z (approx.)
- **Tasks:** 3
- **Files modified:** 24 (2848 insertions, 27 deletions)

## Accomplishments
- `BindableObject` trait (get/set/subscribe/unsubscribe, index and `VectorChanged` hooks) with a blanket `DependencyObject` implementation walking `uno-meta` metadata and `ClassVTable::collection`; Rust view-models implement it directly and travel in `Value::Object` / inherited `DataContext` via `ExternalObjectReference`.
- `PropertyPathParser` port (`parse` → `SmallVec<[PathStep; 4]>`, typed `PathParseError { kind, offset }`): dotted names, `(Owner.Attached)` resolved through metadata, `[int]` and `[key]`/`["key"]` indexers; malformed input never panics.
- `PropertyPathListener` / `property_path_step`: per-step subscription, full re-subscription when an intermediate source changes, collection updates driven by `VectorChanged`, unset delivery for missing properties/empty collections/null intermediates, mutation-order delivery with a re-entrancy queue, and snapshot-then-call on every callback path.
- New `uno-props::CollectionSource` seam and `CollectionChange`/`VectorChangedFn` shared vocabulary; wired into the observable collection vtables in `uno-element` (DependencyObjectCollection, ItemCollection, UIElementCollection, InlineCollection, TransformCollection, row/column definition collections, GradientStopCollection).
- Ported 14 Uno test rows (3 Given_Binder.inpc, 6 Given_BindingPath, 8 Given_Binder.Indexer read-only — 3+6+8 = 17 rows total, 14 parsed/ported rows counted by tracker), with hand-written inventories for the three BinderTests files (`port-status --check` green).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - a Rust view-model notifies a DependencyObject consumer through BindableObject** - `d6a36dd` (feat)
2. **Task 2: PropertyPathParser** - `0d23527` (test, RED) → `1f8df3e` (feat, GREEN)
3. **Task 3: Path listeners with per-step subscription and collection notification** - `886e459` (feat)

_Note: Task 2 is a TDD task (`tdd="true"`): failing parser tests were committed first (`0d23527`), then the parser implementation (`1f8df3e`)._

## Files Created/Modified
- `crates/uno-binding/src/bindable_object.rs` - `BindableObject` trait, `PropertyChangeFn`, `IndexKey`, `SourceError`, `BindingSource`, observer bridge registry and `DependencyObject` blanket impl.
- `crates/uno-binding/src/external_object_reference.rs` - `ExternalObjectReference` wrapper DO, synthetic internal `TypeIndex`, vtable registry entry.
- `crates/uno-binding/src/property_path_parser.rs` - WinUI `PropertyPathParser` port and `PathParseError`.
- `crates/uno-binding/src/property_path_step.rs` - per-step evaluation, subscription records, collection subscribe-once logic.
- `crates/uno-binding/src/property_path_listener.rs` - `PropertyPathListener` with re-subscription, re-entrancy queue and drop cleanup.
- `crates/uno-binding/tests/{bindable_object,property_path}.rs` - 53 tests (9 + 44).
- `crates/uno-props/src/collection.rs` + `class_vtable.rs` - `CollectionSource`, `CollectionChange`, `VectorChangedFn`, `ClassVTable::collection`/`find_collection`.
- `crates/uno-element/src/observable_vector.rs` + collection vtables - `CollectionSource` impl and vtable hooks.
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/*.json` - inventories for Given_Binder.inpc.cs, Given_BindingPath.cs, Given_Binder.Indexer.cs.

## Decisions Made
- `BindableObject` callbacks are `extern "C" fn(*mut c_void)` (per-property subscription already carries the name); the listener's consumer callback is a plain Rust `fn(ctx, Option<&Value>)` so neither library nor tests need `unsafe`.
- `ExternalObjectReference` uses a synthetic internal `TypeIndex(0x3FFF_FFFF)` and lives only in `uno_binding::vtables()`; it is a non-public WinUI type, so it does not enter the API model or `bindings/c/uno.h`.
- Collection observation is type-erased through a new `uno-props::CollectionSource` trait and `ClassVTable::collection` hook; `CollectionChange`/`VectorChangedFn` moved to `uno-props` and are re-exported from `uno-element::observable_vector` so existing imports keep working.
- Parser follows the plan's behavior list where it tightens WinUI: empty path, leading `.`, double dot and stray `]`/`)` are typed errors (WinUI's parser accepts `""` as `SourceAccess`, `.A` as `A`, `A]B` as a property name).
- Uno's colon attached syntax `(bonjour:le.monde)` and whitespace trimming are not WinUI grammar/behaviour: those two `Given_BindingPath` rows are dispositioned `n/a` (D-09); the complex-path port uses `hello[world].(Grid.Row).value` (WinUI requires a `.` before an attached step after an indexer).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] No type-erased collection seam existed for `uno-binding` to observe `ObservableVector`**
- **Found during:** Task 1 (BindableObject blanket impl design)
- **Issue:** `uno-binding` may not depend on `uno-element` (04-01 crate graph), but `ObservableVector` lives in `uno-element`'s `class_data`. `DependencyObject::get_index` / `subscribe_collection` could not reach it.
- **Fix:** Added `uno_props::CollectionSource` + `CollectionChange`/`VectorChangedFn` and a `ClassVTable::collection` hook; `ObservableVector` implements the trait and the collection vtables expose it (DependencyObjectCollection, ItemCollection, UIElementCollection, InlineCollection, TransformCollection, Row/ColumnDefinitionCollection, GradientStopCollection).
- **Files modified:** `crates/uno-props/src/{collection.rs,class_vtable.rs,lib.rs}`, `crates/uno-element/src/{observable_vector.rs,dependency_object_collection.rs,item_collection.rs,ui_element_collection.rs,inline_collection.rs,transform_group.rs,grid_definitions.rs,gradient_stop_collection.rs}`
- **Verification:** `listener_dependency_object_collection_indexer`, `dependency_object_collection_hook_reads_and_observes`; full workspace tests.
- **Committed in:** `d6a36dd` (Task 1)

**2. [Rule 3 - Blocking] `ExternalObjectReference` has no API-model type, so a static vtable needed a type index**
- **Found during:** Task 1
- **Issue:** The wrapper is an internal WinUI DXaml type not present in XamlOM/the API model; `uno_binding::vtables()` is sorted by `TypeIndex` and activation lookups need one.
- **Fix:** Added a documented synthetic internal `TypeIndex(0x3FFF_FFFF)` for the wrapper; `wrap()` constructs through `uno_binding::vtables()`.
- **Files modified:** `crates/uno-binding/src/external_object_reference.rs`, `crates/uno-binding/src/lib.rs`
- **Verification:** `view_model_in_data_context_is_inherited`, `view_model_wrapper_round_trips_get_set_subscribe`.
- **Committed in:** `d6a36dd` (Task 1)

**3. [Rule 3 - Blocking] `port-status --capture` fails on a pre-existing unrelated header**
- **Found during:** Task 2 (tracker inventories)
- **Issue:** `--capture` aborts on a pre-existing header citing a non-existent path at the pin (same issue 04-01 hit), so the three new `Tests:` inventories could not be captured.
- **Fix:** Hand-wrote `Given_Binder.inpc.cs.json`, `Given_BindingPath.cs.json`, `Given_Binder.Indexer.cs.json` in capture format using the pinned blob ids from `git -C X:/src/uno rev-parse`.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BinderTests/*.json`
- **Verification:** `cargo xtask port-status --check --test-log target/test.log` exit 0.
- **Committed in:** `d6a36dd`, `0d23527`, `886e459`

---

**Total deviations:** 3 auto-fixed (2 blocking, 1 missing critical)
**Impact on plan:** All three were necessary to keep `uno-binding` below `uno-element`, keep the internal wrapper out of the public ABI, and satisfy the tracker gate. No scope creep.

## Issues Encountered
- Task 2's first complex-path test used `hello[world](Grid.Row).value`; WinUI's parser requires a `.` before an attached step after an indexer, so the ported path became `hello[world].(Grid.Row).value` (matching WinUI's reject rule).
- `FrameworkElement.Width` defaults to NaN (auto) in WinUI, not 0.0; the blanket-impl test asserts NaN before the write.

## Tracker dispositions
- `Given_Binder.inpc.cs`: 3 rows ported (seam-level INPC same-reference/notify-all/converter-row adapted to the source seam; the converter half is exercised at seam level and the binding-engine half remains 04-07 work).
- `Given_BindingPath.cs`: 6 ported, 2 `n/a` (Uno colon syntax, Uno whitespace trimming), 3 `awaiting:04-07:binding` (SetValue/precedence rows need the binding expression).
- `Given_Binder.Indexer.cs`: 8 read-only indexer rows ported; 16 TwoWay/object-indexer rows `awaiting:04-07:binding`.
- `Given_DependencyProperty.Propagation.cs` rows were left `awaiting:04-07:binding`: all of them exercise binding expressions/converters/fallbacks, not the source/path half; the seam-level DataContext inheritance is covered in `tests/bindable_object.rs`.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Ready for plan 04-07: it consumes `BindableObject`, `BindingSource`, `ExternalObjectReference`, `parse`, `PathStep` and `PropertyPathListener` (`from_path`, `start`/`set_source`, `stop`, `value`).
- `uno-binding` still has no `uno-styling` dependency (04-07 adds it one-way).
- Edge-probe assumption remains: two bindings observing the same source property with one unsubscribing during the other's callback is covered by snapshot-then-call (and the observer bridge's registration re-check in `property_system.rs`), not a dedicated ported test.

---

*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- All 11 key created files found on disk.
- All 4 task commits (d6a36dd, 0d23527, 1f8df3e, 886e459) are ancestors of HEAD.
- Plan-level verification commands all exit 0 (`cargo test -p uno-binding` 53 passed, `cargo test --workspace` exit 0, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check --test-log target/test.log`, `cargo clippy --workspace --all-targets -- -D warnings`).

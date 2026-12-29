---
phase: 02-object-model-and-api-model
plan: "07"
subsystem: api-model
tags: [metadata, uno-meta, dynamic-metadata, objm-01, port]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02"
    provides: generated const tables in uno-meta (TypeInfo, PropInfo, TypeKind, TYPES, TYPES_BY_NAME, PROPS_BY_ID, ID/flag constants)
  - phase: 02-object-model-and-api-model
    plan: "06"
    provides: regenerated generated.rs from XamlOM at 14364e6c (949 types, 2325 properties)
provides:
  - crates/uno-meta/src/metadata_api.rs — TypeIndex/PropertyIndex, TypeRef/PropRef, type_by_name, type_info, bases, is_assignable_from, property_by_name, property_info, declaring_type
  - crates/uno-meta/src/dynamic_metadata.rs — DYNAMIC_BASE (0x4000_0000), thread-local lazy registry, register_type, register_property, MetaError { DuplicateName, UnknownType, Exhausted }
  - Static lookups are binary searches over const slices (no startup registration, no map/OnceCell); dynamic IDs and names resolve through the same lookups
  - 12 uno-meta integration tests in crates/uno-meta/tests/meta.rs
affects: [02-09, 02-12, 02-13, 02-14]

actuals:
  tokens: 5624   # chars/4 over the realized diff (22,495 chars)
  tasks: 2
  commits: 3     # measured: git rev-list --count 2c08497f2a2d5cbb1229a9d227cac45587219503..198a1ace57bd870b061c68769e8aba9f93efea9f

tech-stack:
  added: []
  patterns:
    - "Metadata lookups read generated const slices directly: TYPES_BY_NAME/TYPES/PROPS_BY_ID binary search, base chaining via TypeInfo.base (0 = no base)"
    - "TypeRef/PropRef are enums with Static(&'static generated) and Dynamic(snapshot) variants; the static/dynamic split is an ID range check inside uno-meta, never a second key type"
    - "Dynamic registry is a thread_local RefCell<Registry> with const init, touched only on registration or static-table miss"

key-files:
  created:
    - crates/uno-meta/src/metadata_api.rs
    - crates/uno-meta/src/dynamic_metadata.rs
    - crates/uno-meta/tests/meta.rs
  modified:
    - crates/uno-meta/src/lib.rs

key-decisions:
  - "TypeRef/PropRef carry Dynamic snapshots (cloned name Box<str>), so lookups return owned values with no lifetime tied to the registry RefCell borrow"
  - "property_info/declaring_type resolve static properties through PROPS_BY_ID (prop id -> owner type id), then find the PropInfo in the owner's generated properties slice"
  - "register_type accepts TypeIndex(0) as a root dynamic type; any other base must resolve, and register_property refuses a name already present on the owner's base chain (static or dynamic)"
  - "MetaError::Exhausted is returned when DYNAMIC_BASE + offset would overflow u32 (checked_add), never a panic"

patterns-established:
  - "New ported files carry `//! Port of:` headers with winui@14364e6c paths and no `Implements:` line when the upstream is internal (port-status shows `-`)"
  - "Dynamic IDs start at DYNAMIC_BASE and increment per thread-local registry; static lookups never initialise the registry"

requirements-completed: [OBJM-01]

coverage:
  - id: D1
    description: "Static metadata lookups over the generated tables: name->TypeIndex, TypeIndex->TypeInfo, base chain, IsAssignableFrom, property lookup through bases by name and index, case-sensitive/empty/unknown names return None"
    requirement: OBJM-01
    verification:
      - kind: unit
        ref: "crates/uno-meta/tests/meta.rs#type_by_name_resolves_uielement_and_framework_element, base_chain_of_control_walks_to_dependency_object, is_assignable_from_follows_the_base_chain, property_by_name_on_control_finds_inherited_opacity, property_info_resolves_by_index, type_info_resolves_by_index, empty_unknown_and_wrong_case_names_return_none"
        status: pass
      - kind: other
        ref: "grep binary_search_by in crates/uno-meta/src/metadata_api.rs (3 matches); grep OnceCell|OnceLock|lazy_static|HashMap exits 1"
        status: pass
    human_judgment: false
  - id: D2
    description: "Dynamic type and property range above DYNAMIC_BASE: registration, lookup through the same API, chaining to static bases, duplicate/unknown refusal, consecutive IDs"
    requirement: OBJM-01
    verification:
      - kind: unit
        ref: "crates/uno-meta/tests/meta.rs#dynamic_type_registers_and_resolves_through_lookups, dynamic_property_resolves_on_owner_and_derived, dynamic_duplicate_names_are_refused, dynamic_unknown_base_or_owner_is_refused, dynamic_ids_are_consecutive"
        status: pass
      - kind: other
        ref: "cargo test -p uno-meta -- --list lists dynamic_* tests; DYNAMIC_BASE constant present at dynamic_metadata.rs:17"
        status: pass
    human_judgment: false

duration: 1 min
started: 2026-12-16T04:43:17Z
completed: 2026-12-16T04:44:15Z
plan_head_before: 2c08497f2a2d5cbb1229a9d227cac45587219503
plan_head_after: 198a1ace57bd870b061c68769e8aba9f93efea9f
commits: 3
status: complete
---

# Phase 2 Plan 7: Runtime metadata and dynamic type/property range Summary

**`uno-meta` now resolves types and properties by name and index straight off the generated const slices (binary search, base chaining, `IsAssignableFrom`, property lookup through bases) and extends the same lookups at runtime with dynamic types and properties allocated from `DYNAMIC_BASE` (0x4000_0000), refusing duplicate names and unknown bases.**

## Performance

- **Duration:** <1 min (58 s wall clock)
- **Started:** 2026-12-16T04:43:17Z
- **Completed:** 2026-12-16T04:44:15Z
- **Tasks:** 2/2
- **Commits:** 3 (Task 2 followed TDD: test RED + feat GREEN)
- **Files modified:** 4 (3 created, 1 modified)

## Accomplishments
- `metadata_api.rs`: `TypeIndex`/`PropertyIndex` newtypes; `type_by_name` over `TYPES_BY_NAME.binary_search_by`; `type_info` over `TYPES.binary_search_by`; `bases()` iterator walking `TypeInfo.base` (0 = none); `is_assignable_from(base, derived)`; `property_by_name(ty, name)` walking the base chain; `declaring_type` via `PROPS_BY_ID`; `property_info` resolving `PropInfo` through the owner type. No `OnceCell`/`OnceLock`/`lazy_static`/`HashMap`; no startup registration.
- `dynamic_metadata.rs`: `DYNAMIC_BASE: u32 = 0x4000_0000`; thread-local `RefCell<Registry>` with const init (lazily touched only on registration or static-table miss); `register_type(name, base)` and `register_property(owner, name, value_kind, value_type, flags)`; `MetaError { DuplicateName, UnknownType, Exhausted }` with `Display` + `Error`.
- Duplicate-name refusal covers static type names, existing dynamic type names, same-owner properties, inherited static properties, and derived dynamic types' inherited properties (T-02-17). ID overflow returns `MetaError::Exhausted` via `checked_add` instead of panicking (T-02-18).
- `TypeRef`/`PropRef` gained `Dynamic` variants with the same accessors (`name`, `base`, `kind`, `flags`, `properties`, plus `id`, `value_kind`, `value_type`); dynamic types report `TypeKind::Class`, flags 0, and chain into static bases through the shared `type_info`.
- 12 integration tests in `crates/uno-meta/tests/meta.rs` (7 static + 5 dynamic).

## Task Commits

1. **Task 1: Tracer — metadata lookup over generated tables** - `39dd8e1` (feat)
2. **Task 2 (RED): failing tests for dynamic types and properties** - `641e9ca` (test)
3. **Task 2 (GREEN): dynamic type and property ranges** - `198a1ac` (feat)

## Files Created/Modified
- `crates/uno-meta/src/metadata_api.rs` - metadata lookups, `TypeIndex`/`PropertyIndex`, `TypeRef`/`PropRef`
- `crates/uno-meta/src/dynamic_metadata.rs` - `DYNAMIC_BASE`, registry, registration functions, `MetaError`
- `crates/uno-meta/src/lib.rs` - `pub mod dynamic_metadata; pub mod metadata_api;`
- `crates/uno-meta/tests/meta.rs` - 12 integration tests

## Decisions Made
- Static and dynamic ranges are separated by an ID check inside `uno-meta`; callers only ever hold `TypeIndex`/`PropertyIndex` (assumption-delta promotion applied).
- `property_info` resolves through `declaring_type` + the owner's `properties()`, so static and dynamic properties share one code path.
- `register_type` treats `TypeIndex(0)` as "no base"; any other base must resolve, else `UnknownType`.

## Deviations from Plan

None - plan executed exactly as written.

Note: the plan's TDD task named one `feat` commit; following the repo's TDD convention (as in plan 02-02), the failing-test commit `641e9ca` (`test(uno-meta): ...`) precedes the `feat` commit `198a1ac`.

## Issues Encountered
- RED for Task 2 was a compile failure (`unresolved import uno_meta::dynamic_metadata`) rather than an assertion failure, because the new module did not exist yet; the tests were written first and committed as the RED commit, then implemented to GREEN. `workflow.tdd_mode` is not enabled in config and the plan is `type: execute`, so no RED-evidence gate applied.

## Verification Evidence (all exit 0, run locally 2026-12-16 at HEAD `198a1ac`)

| Command | Result |
|---|---|
| `cargo test -p uno-meta` | 12 passed (0 failed) |
| `cargo clippy -p uno-meta --all-targets -- -D warnings` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 (pre-existing cargo unused-dependency manifest warnings on stub crates, not denied) |
| `cargo xtask stub-gate` | exit 0, no findings |
| `cargo xtask port-status --check` | exit 0; metadata_api.rs and dynamic_metadata.rs listed with `-` members (internal ports) |
| `cargo test --workspace --no-fail-fast` | all crates ok (uno-meta 12, uno-types 51+4, uno-host 5, xtask 33, api-gen) |
| `grep -nE 'OnceCell|OnceLock|lazy_static|HashMap' crates/uno-meta/src/metadata_api.rs` | no matches (exit 1) |
| `grep -n 'pub const DYNAMIC_BASE: u32 = 0x4000_0000;' crates/uno-meta/src/dynamic_metadata.rs` | match at line 17 |
| `cargo test -p uno-meta -- --list \| grep -E 'dynamic\|duplicate'` | 5 dynamic tests listed |

## Next Phase Readiness
- Plan 02-09 (`uno-props`) can key dynamic property defaults/callbacks by the `PropertyIndex` returned from `register_property` and read `value_kind`/`value_type`/`flags` from `property_info`.
- Plan 02-12 (activation) has name → `TypeIndex` and base-chain/assignability lookups ready; activation by name itself needs constructors, as planned.
- No files outside `crates/uno-meta` were touched; STATE.md/ROADMAP.md/REQUIREMENTS.md untouched (orchestrator owns them).

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

All listed files exist on disk (`metadata_api.rs`, `dynamic_metadata.rs`, `lib.rs`, `tests/meta.rs`, `SUMMARY.md`), the three task commits (`39dd8e1`, `641e9ca`, `198a1ac`) are ancestors of HEAD, and `cargo test -p uno-meta`, clippy, stub-gate and port-status `--check` exit 0.

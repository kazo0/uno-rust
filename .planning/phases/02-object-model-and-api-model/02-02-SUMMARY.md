---
phase: 02-object-model-and-api-model
plan: "02"
subsystem: api-model
tags: [api-gen, code-generation, id-lock, schema, uno-meta, abi]

requires:
  - phase: 02-object-model-and-api-model
    provides: tools/api-gen folded into the workspace, generated-output drift check in CI, tracking gates
provides:
  - Extended api-gen source schema (enums, structs, interfaces, type/property flags, events with routed/args_type, method overloads, attached target types, template parts)
  - Multi-source loading (xamlom.json xor legacy types.json) with overrides.json and defaults.json overlays
  - Same-named instance DP + attached property merge, non-default overload keying, typed DefaultValue emission
  - crates/uno-meta/src/generated.rs (TypeInfo, PropInfo, EventInfo, EnumValueInfo, FieldInfo, TypeKind, DefaultValue, TYPES, TYPES_BY_NAME, PROPS_BY_ID, flag constants) consumed via uno_meta::tables
  - bindings/c/uno.h value kinds 9..11 and UNO_ENUM_* defines; format uno-api/2 with v1 locks/models still readable
  - SPIKE-08 crate pruned; README records where its pieces went
affects: [02-06, 02-07, 02-08, 02-09, 02-13, 02-14]

actuals:
  tokens: 37500   # chars/4 over the realized diff (149981 diff chars)
  tasks: 3
  commits: 4      # measured: git rev-list --count 806a35dea74858d9fc72602fcf8d4c9042fea24f..8f6fc456c475da61763fec45c99a4b1a66d0c1bd

tech-stack:
  added: []
  patterns:
    - "Generated Rust tables included with include! inside uno_meta::tables so cbindgen never sees them"
    - "Typed DefaultValue enum emitted from model default strings (Zero/Null/Bool/I32/I64/F64/Str/Enum/Struct/Computed)"
    - "Const-name qualification: later colliding type (by ID) gets namespace segments prepended (TYPE_PRIMITIVES_X)"

key-files:
  created:
    - crates/uno-meta/src/generated.rs
  modified:
    - tools/api-gen/src/lib.rs
    - tools/api-gen/tests/model.rs
    - crates/uno-meta/src/lib.rs
    - api/sources/SOURCES.md
    - api/model/uno-api.json
    - api/model/ids.lock
    - bindings/c/uno.h
    - spikes/s08-api-model/README.md
  deleted:
    - spikes/s08-api-model/Cargo.toml
    - spikes/s08-api-model/Cargo.lock
    - spikes/s08-api-model/src/lib.rs
    - spikes/s08-api-model/src/api_tables.rs

key-decisions:
  - "Model/lock format is uno-api/2; ids.lock gained a format field (defaults to uno-api/1 when absent) so v1 locks/models stay readable and are rewritten as v2"
  - "EventInfo { id, name, handler, args_type, routed }; MemberInfo.name is the member key (overload_name for non-default overloads); FieldInfo { name, ty }"
  - "value_kind() takes the model type map: enum=9, struct=10, class/interface=7, unresolved=8; VALUE_KINDS keeps 1..7 and appends enum=9, struct=10, foreign=11"
  - "Default resolution order: defaults.json entry, then legacy inline default, then Zero; computed entries emit DefaultValue::Computed (tracked by a default_computed bool on PropertyDef)"
  - "Non-null defaults for class/interface or not-yet-modelled named types emit DefaultValue::Str(raw) so unchanged types.json regenerates; parse failures for known primitives/enums/structs are errors naming the property"
  - "Attached/instance DP merge unions flags, keeps target_type from the attached entry and the inline default from the instance DP; conflicting value types still error"

patterns-established:
  - "api-gen output path is crates/uno-meta/src/generated.rs; downstream plans read uno_meta::tables::*"
  - "Source files: xamlom.json generated never hand-edited, overrides.json hand-written with reasons, defaults.json generated with sources, types.json legacy"

requirements-completed: [ABI-01]

coverage:
  - id: D1
    description: "Extended schema + generated Rust/C output in uno-meta, existing IDs preserved, format uno-api/2"
    requirement: ABI-01
    verification:
      - kind: unit
        ref: "tools/api-gen/tests/model.rs#tracer_enum_struct_and_routed_event_emit_with_ids, colliding_short_type_names_are_qualified_deterministically, v1_lock_and_model_are_read_and_written_as_v2, unresolved_named_value_types_keep_named_kind_and_class_is_object"
        status: pass
      - kind: other
        ref: "cargo run -p api-gen -- check -> exit 0; ids.lock diff vs df0257b has 0 removed lines; UNO_TYPE_UIELEMENT 1u and UNO_PROP_UIELEMENT_OPACITY 1u present"
        status: pass
    human_judgment: false
  - id: D2
    description: "Multi-source loading, overrides/defaults overlays, DP/attached merge, overload keys"
    requirement: ABI-01
    verification:
      - kind: unit
        ref: "tools/api-gen/tests/model.rs#multi_source_both_present_is_error_and_neither_is_error, overrides_apply_add_set_remove_and_require_reason, overrides_reject_bad_patch, defaults_overlay_order_and_computed, default_strings_parse_by_value_type, bad_default_is_an_error_naming_the_property, attached_and_instance_dp_merge_into_one_member, duplicate_property_without_attached_merge_still_errors, overload_keys_use_overload_name_for_non_default"
        status: pass
      - kind: other
        ref: "cargo run -p api-gen -- check after regeneration -> no output drift on api/model, bindings/c, crates/uno-meta/src/generated.rs"
        status: pass
    human_judgment: false
  - id: D3
    description: "SPIKE-08 crate pruned; README records graduation"
    requirement: ABI-01
    verification:
      - kind: other
        ref: "test ! -e spikes/s08-api-model/src/api_tables.rs; git grep api_tables.rs (excluding .planning and README) exits 1; cargo test --workspace + cargo xtask stub-gate exit 0"
        status: pass
    human_judgment: false

duration: 11 min
started: 2026-12-16T04:12:00Z
completed: 2026-12-16T04:23:00Z
plan_head_before: 806a35dea74858d9fc72602fcf8d4c9042fea24f
plan_head_after: 8f6fc456c475da61763fec45c99a4b1a66d0c1bd
commits: 4
status: complete
---

# Phase 2 Plan 2: api-gen graduation to the real generator Summary

**api-gen now reads xamlom.json xor legacy types.json, overlays hand overrides and extracted defaults, merges attached DPs, keys overloads, emits typed DefaultValue tables into `crates/uno-meta/src/generated.rs` and `uno.h`, and kept every SPIKE-08 ID (`UIElement`=1, `UIElement.Opacity`=1) under format `uno-api/2`.**

## Performance

- **Duration:** 11 min
- **Started:** 2026-12-16T04:12:00Z
- **Completed:** 2026-12-16T04:23:00Z
- **Tasks:** 3/3
- **Commits:** 4 (Task 2 followed TDD: test RED + feat GREEN)

## Accomplishments
- Extended the source/model schema: type kinds class/struct/enum/interface, type flags (abstract/sealed/static/activatable), enum values with IDs in the members namespace (`Enum.Value`), struct fields, template parts, event `args_type`/`routed`, method `overload_name`/`default_overload`/`is_static`, property `target_type` and `dp_handle_public`/`affects_measure`/`affects_arrange` flags. All new fields are `#[serde(default)]` so legacy `types.json` still parses.
- Value kinds 1..7 unchanged; `enum`=9, `struct`=10, `foreign`=11 appended to Rust (`VALUE_KIND_*`) and C (`UNO_VALUE_KIND_*`); `value_kind()` resolves model types (enum 9, struct 10, class/interface 7, unresolved 8).
- `Paths::under` writes Rust tables to `crates/uno-meta/src/generated.rs` (included as `uno_meta::tables`); emitted `TypeInfo`, `PropInfo`, `EventInfo`, `EnumValueInfo`, `FieldInfo`, `TypeKind`, `DefaultValue`, `TYPES`, `TYPES_BY_NAME`, `PROPS_BY_ID`, `PROP_FLAG_*`, `TYPE_FLAG_*`, `ENUM_*`; `uno.h` gained matching `UNO_ENUM_*` and value-kind defines. Colliding short type names are qualified deterministically by namespace segment.
- `load_sources` picks `xamlom.json` xor `types.json` (both or neither is an error), applies `overrides.json` (`add_type`/`remove_type`/`set_member`/`remove_member`, every patch needs a non-empty reason), then `defaults.json` (literal entries override inline defaults; `computed` entries emit `DefaultValue::Computed`; unknown type/property is an error).
- Default strings parse by value type: f64 with `NaN`/`Infinity`/`-Infinity`, i32/i64, bool, string, enum value names, comma-separated struct numbers matching field count, `null` → `Null`; failures name the property.
- Same-named instance DP + attached property merge into one `attached` member (flags union, `target_type` kept); other duplicates still fail `duplicate member`. Non-default method overloads are keyed `Type.OverloadName`; default overload keeps `Type.Name`; existing keys unchanged.
- SPIKE-08 crate (`Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `src/api_tables.rs`) pruned; README records where the generator and generic C surface went.

## Verification Evidence (all exit 0, run locally 2026-12-16)

| Command | Result |
|---|---|
| `cargo test -p api-gen` | 22 passed (original 9 + 13 new) |
| `cargo run -p api-gen -- check` | exit 0, no drift |
| `cargo build -p uno-meta` | exit 0 |
| `cargo test --workspace` | all crates ok (api-gen 22, uno-host 5, xtask 33) |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate` | exit 0, no findings |
| `cargo xtask port-status --check` | exit 0 (empty table) |
| `git diff df0257b -- api/model/ids.lock` removed lines | 0 |
| `bindings/c/uno.h` | still has `#define UNO_TYPE_UIELEMENT 1u`, `#define UNO_PROP_UIELEMENT_OPACITY 1u` |
| `git grep -l 'api_tables.rs' -- ':!.planning' ':!spikes/s08-api-model/README.md'` | no matches (exit 1) |

## Task Commits

1. **Task 1: tracer — schema, emitter into uno-meta, IDs kept** - `52f0ad0` (feat)
2. **Task 2: multi-source, overrides/defaults, merge, overloads** - `6e59e4b` (test RED) + `763d146` (feat GREEN)
3. **Task 3: prune SPIKE-08 crate** - `8f6fc45` (chore)

## Files Created/Modified
- `tools/api-gen/src/lib.rs` - extended schema, `load_sources`, overrides/defaults, merge, overload keying, `DefaultValue` emission, `uno-meta` output path, `uno-api/2`
- `tools/api-gen/tests/model.rs` - 13 new tests (tracer enum/struct/routed event, const-name collision, v1→v2 format, unresolved named kinds, multi-source, overrides, defaults, parsing, merge, overloads)
- `crates/uno-meta/src/lib.rs` - `pub mod tables { include!("generated.rs"); }`
- `crates/uno-meta/src/generated.rs` - regenerated const tables from the unchanged `types.json`
- `api/sources/SOURCES.md` - "Source files (Phase 2)" section
- `api/model/uno-api.json`, `api/model/ids.lock`, `bindings/c/uno.h` - regenerated; only additive lock change (`"format": "uno-api/2"`)
- `spikes/s08-api-model/README.md` - Graduated section; crate files removed

## Decisions Made
- `ids.lock` gained `format` (default `uno-api/1` when absent) so old locks read and new locks write `uno-api/2`; model format is validated against `uno-api/1`|`uno-api/2`.
- `MemberInfo.name` is the member key (overload name for non-default overloads); `EventInfo` carries `handler`, `args_type`, `routed`; `FieldInfo` carries `name` and `ty`.
- `PropertyDef.default_computed` carries `defaults.json` `computed` entries into the model and fingerprint.
- Unresolved/class named defaults keep their raw text as `DefaultValue::Str` so unchanged `types.json` regenerates (legacy enum/struct/class defaults); known-type parse failures error naming the property.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] `default_computed` field on PropertyDef**
- **Found during:** Task 2
- **Issue:** The context schema has no place for defaults.json `computed` entries; without a marker the `DefaultValue::Computed` variant could not survive model serialisation/fingerprinting or be emitted from `emit_rust(&Model)`.
- **Fix:** Added `#[serde(default, skip_serializing_if = "is_false")] pub default_computed: bool` on `PropertyDef`; `apply_defaults` sets it for computed entries, `parse_default` emits `DefaultValue::Computed`.
- **Files modified:** tools/api-gen/src/lib.rs
- **Verification:** `defaults_overlay_order_and_computed` passes.
- **Committed in:** 763d146

**2. [Rule 1 - Bug] Unresolved and class-typed defaults must not fail regeneration**
- **Found during:** Task 1
- **Issue:** Legacy `types.json` has defaults like `Visible`, `0,0,0,0`, `XamlAutoFontFamily` for types absent from the model (enums, structs, classes). Erroring on them would break "regenerate from the unchanged types.json".
- **Fix:** Non-null defaults for class/interface or unresolved named types emit `DefaultValue::Str(raw)`; parse errors for known primitives/enums/structs still error naming the property.
- **Files modified:** tools/api-gen/src/lib.rs
- **Verification:** real regeneration passes `api-gen check`; `bad_default_is_an_error_naming_the_property` passes.
- **Committed in:** 52f0ad0, 763d146

**3. [Rule 2 - Missing critical] Default parse errors surface from build, not a panic**
- **Found during:** Task 1
- **Issue:** `emit_rust` returned `String`, so invalid defaults could only panic or be silently accepted.
- **Fix:** `emit_rust` returns `Result<String, String>`; `build` propagates the error naming the property.
- **Files modified:** tools/api-gen/src/lib.rs
- **Verification:** `bad_default_is_an_error_naming_the_property` passes.
- **Committed in:** 52f0ad0

**4. [Rule 2 - Missing critical] Overload and attached-merge validation**
- **Found during:** Task 2
- **Issue:** A non-default overload without `overload_name` and an attached/instance pair with different value types would produce ambiguous members.
- **Fix:** Both are explicit errors in `validate`/`merge_attached_properties`.
- **Files modified:** tools/api-gen/src/lib.rs
- **Verification:** covered by `attached_and_instance_dp_merge_into_one_member` and `overload_keys_use_overload_name_for_non_default`.
- **Committed in:** 763d146

---

**Total deviations:** 4 auto-fixed (3 missing-critical, 1 bug)
**Impact on plan:** All within the plan's intent; no architectural change. `emit_rust` signature change is internal to api-gen (no other caller exists yet).

## Issues Encountered
None beyond the deviations above. Note: `tests/c/header_smoke.c` still has a comment referring to the removed s08 `header_fingerprint_matches` test; plan 02-14 recreates that test in `uno-capi` and owns the header smoke update.

## Next Phase Readiness
- Plan 02-06 writes `api/sources/xamlom.json` in the schema accepted by `load_sources`; 02-08 writes `api/sources/defaults.json`; both then run `cargo run -p api-gen -- generate`.
- Downstream plans read generated tables as `uno_meta::tables::{TYPES, TYPES_BY_NAME, PROPS_BY_ID, TypeInfo, PropInfo, EventInfo, DefaultValue, ...}`; `TypeInfo` fields match the plan contract.
- `api/model/ids.lock` is append-only at format `uno-api/2`; all SPIKE-08 IDs preserved.

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

All listed files exist on disk (generated.rs, modified sources, regenerated outputs, SUMMARY.md), the four task commits (52f0ad0, 6e59e4b, 763d146, 8f6fc45) are ancestors of HEAD, and `spikes/s08-api-model/src/api_tables.rs` is removed.

# SPIKE-08: one API model to Rust tables, C header and stable IDs

## Graduated

This spike graduated into Phase 2:

- The generator is `tools/api-gen`; it writes the Rust tables to
  `crates/uno-meta/src/generated.rs` (included by `crates/uno-meta/src/lib.rs` as
  `uno_meta::tables`) and the C defines to `bindings/c/uno.h`.
- The generic C surface (`uno_type_count`, `uno_type_name`, `uno_api_fingerprint`,
  `uno_property_value_kind`) moves to `crates/uno-capi` in plan 02-14.
- `bindings/c/uno_generic.h` stays checked in unchanged until then.
- The spike crate (`Cargo.toml`, `Cargo.lock`, `src/lib.rs`, `src/api_tables.rs`)
  was pruned; this README and `cbindgen.toml` remain as the record and the config
  02-14 moves.

## Question

Can one machine-readable API model produce Rust tables, a C header and stable IDs
for about 20 WinUI types (properties, events, methods, overridables), with a
fingerprint that changes exactly when the model does?

Verdict: PROVEN

## Commands

Run from the repo root. Toolchain: Rust 1.100.1 (`rust-toolchain.toml`),
cbindgen 0.29.4, clang from LLVM 23.1.7 (see `TOOLCHAIN.md`; on this machine
`LIB` must point at the onecore CRT, per its "Known local gap").

```bash
# generator tests (9) and drift check against the checked-in outputs
cargo test --manifest-path tools/api-gen/Cargo.toml
cargo run --manifest-path tools/api-gen/Cargo.toml -- check      # exit 1 + "DRIFT: <file>" lines on drift

# regenerate after editing api/sources/types.json (flags default to these paths)
cargo run --manifest-path tools/api-gen/Cargo.toml -- generate \
  --sources api/sources --out-model api/model \
  --out-rust spikes/s08-api-model/src/api_tables.rs --out-c bindings/c/uno.h

# generic surface: tests, then its header
cargo test --manifest-path spikes/s08-api-model/Cargo.toml
cbindgen --config spikes/s08-api-model/cbindgen.toml --crate s08-api-model \
  --output bindings/c/uno_generic.h spikes/s08-api-model

# both headers compile together
mkdir -p .cache && "C:/Program Files/LLVM/bin/clang" -std=c11 -Wall -Werror \
  -Ibindings/c -c tests/c/header_smoke.c -o .cache/header_smoke.o
```

cbindgen takes the crate directory as its last argument: the root workspace
excludes `spikes/`, so `--crate` alone does not find it from the repo root.

## Pipeline

```
api/sources/types.json ─┐
api/model/ids.lock ─────┼─ api-gen ─┬─ api/model/ids.lock          (append-only, atomic rewrite)
api/model/uno-api.json ─┘ (prev)    ├─ api/model/uno-api.json      (model + fingerprint)
                                    ├─ spikes/s08-api-model/src/api_tables.rs  (TYPE_*, PROP_*, ..., TYPES)
                                    └─ bindings/c/uno.h            (UNO_TYPE_*, UNO_PROP_*, ..., UNO_API_FINGERPRINT)
spikes/s08-api-model/src/lib.rs ─ cbindgen ─ bindings/c/uno_generic.h  (uno_type_count, uno_type_name,
                                                                       uno_api_fingerprint, uno_property_value_kind)
```

The model has 21 types (see `api/sources/SOURCES.md`) with 118 properties,
20 events, 26 methods and 24 overridables. Each member has its own ID; the
generated C header has one `#define` per type and member.

## ID scheme

- `api/model/ids.lock` is `{ "types": {name: id}, "members": {"Type.Member": id}, "tombstones": [...] }`.
  Types and members are separate namespaces, both starting at 1.
- A name already in the lock keeps its ID. A new name gets max + 1 in its
  namespace (new names in one run are numbered in name order, so runs are deterministic).
- A name that leaves the model stays in the map and is added to `tombstones`; its
  ID still counts toward max, so it is never reused.
- The generator refuses (`ID CHANGE REFUSED: <name>`, exit 2) when the lock
  disagrees with the previously generated `uno-api.json`, when an entry
  disappears from the lock, and on duplicate or zero IDs.
- Every output is written to `<file>.tmp` and renamed, so an interrupted run
  leaves the previous file intact. Two concurrent runs are not supported.

Evidence that it works on real data: the tracer generated one type, so
`UIElement` = 1 and `UIElement.Opacity` = 1. Adding the other 20 types kept both
at 1 and numbered the rest from 2 (`git show bc02a03 -- api/model/ids.lock`).

## Fingerprint

64-bit FNV-1a (hand-written, about 8 lines) over the compact serialisation of the
whole model with the fingerprint field blank. Struct fields serialise in a fixed
order; types are sorted by name and each member list by name, flags sorted and
deduplicated. So it covers names, kinds, bases, value types, defaults, flags,
events, methods with parameters and returns, overridables, and the IDs.
Current value: `b1df5df04d3acca8`.

## Differences from FerroUI (method only, D-18; no code taken)

| | FerroUI (`scripts/generate_api_model.py:418-420`) | Here |
|-|------|------|
| IDs | `index + 1` over sorted names: inserting a type renumbers every later type | persisted in `ids.lock`, append-only, tombstones, refusal on change |
| Fingerprint | FNV-1a over names only: a property's type, default or flags can change without changing it | over every ABI-relevant field, IDs included |
| Methods / overridables | no `methods` key | `methods` and `overridables` with params and returns |

## Test results

`cargo test --manifest-path tools/api-gen/Cargo.toml`: 9 passed, 0 failed.

| Test | Shows |
|------|-------|
| `tracer_one_type` | one type gives UIElement = 1 and Opacity = 1, a 16-hex fingerprint, and a re-run is byte-identical |
| `t1_determinism` | two runs, and two separate output trees, are byte-identical |
| `t2_add_type_keeps_ids_changes_fingerprint` | adding a type keeps every old ID, gives the new one max + 1, changes the fingerprint |
| `t3_value_type_change_changes_fingerprint_only` | Opacity `f64` to `f32`: lock unchanged, fingerprint changed |
| `t4_whitespace_does_not_change_anything` | re-indented source with extra newlines: all four outputs identical |
| `t5_edited_lock_entry_is_refused` | Grid edited to 999 in the lock gives `ID CHANGE REFUSED: Microsoft.UI.Xaml.Controls.Grid`; a duplicate ID is refused too |
| `t6_interrupted_write_leaves_previous_lock` | a failure injected after the temp write leaves `ids.lock` unchanged and no `.tmp`; the next run succeeds |
| `removal_leaves_tombstone_and_id_is_not_reused` | a removed type keeps its ID as a tombstone; the next new type gets a fresh ID |
| `source_type_count_near_twenty` | `api/sources/types.json` has 21 types (18 to 24 allowed) |

`cargo test --manifest-path spikes/s08-api-model/Cargo.toml`: 3 passed
(`tables_read`, `generic_surface` covering the status codes and buffer checks,
`header_fingerprint_matches` asserting `uno.h`'s `UNO_API_FINGERPRINT` equals
`uno_api_fingerprint()`). `api-gen check`: clean. `header_smoke.c` compiles with
`-std=c11 -Wall -Werror` (also with `-Wextra -Wpedantic`).

## Source of truth

Finding for Phase 2, from transcribing the 21 types (`api/sources/SOURCES.md`
has the per-type citations and a feature-by-feature table).

**WinUI IDL** (`src/dxaml/xcp/dxaml/idl/winrt/*`, 145 `.idl` files in the repo)
gives the published shape: types, bases, properties with read-only, events with
handler types, methods with overload names (`[method_name]`), `overridable` and
`protected` members. Missing: inherited-property flags, default values, and
attached properties except as static `GetX`/`SetX` pairs. No Rust crate parses
MIDL 3, so using it means writing a parser.

**XamlOM** (`src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model` plus `Modules/`)
is a C# model from which WinUI's own generator emits the IDL. It has all of the
above plus the dependency-property metadata the IDL drops:
`[PropertyFlags(IsValueInherited = true)]`, `[Attached(TargetType = ...)]`,
`[ReadOnly]`, native storage types, and the private and internal DPs (marked, so
they can be filtered). It has no default values either. Reading it mechanically
means building the XamlOM project and reflecting over the assembly from a small
C# tool (the oracles in `tools/oracles` already use .NET).

**Uno** (C# DP registrations and generated stubs) is the only one of the three
with default values in data, but mixes in Uno-specific members and `NotImplemented`
stubs, so it is a check, not a source.

**Recommendation:** make XamlOM the primary source, read by a C# extractor that
writes `api/sources/*.json`; take default values from WinUI's core C++ and check
them against Uno's registrations; keep hand overrides in a separate source file.
Use the IDL only to check the public surface (anything in XamlOM but not in the
IDL is internal). Reason: XamlOM is upstream of the IDL and is the only place
the inherits and attached flags exist as data. Without them Phase 2 would
re-derive them by hand, and that breaks fidelity.

Defaults in this spike's `types.json` are WinUI's documented values, not yet
checked against the core C++ or Uno. That is fine for proving the generator, but
Phase 2 must not ship them unchecked.

## Not covered

- `uno_generic.h` is produced by cbindgen, outside `api-gen check`, so CI should
  regenerate it and diff it as well.
- No real property storage: `uno_property_value_kind` answers from the table and
  only for properties declared on that type, not inherited ones.
- Struct and enum value types are a single `UNO_VALUE_KIND_NAMED`; the model does
  not yet describe enums or structs themselves.

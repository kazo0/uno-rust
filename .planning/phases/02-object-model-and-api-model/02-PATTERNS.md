# Phase 2: Object Model and API Model - Pattern Map

**Mapped:** 2026-12-15
**Files analyzed:** every `files_modified` entry of plans 02-01..02-16 (grouped rows below; refreshed after plan revision 1)
**Analogs found:** rows with no in-repo analog cite the RESEARCH.md pattern or the pinned upstream file instead

## File Classification

Refreshed 2026-12-15 against the final 16-plan layout (02-01..02-16 `files_modified`). Where a file has no analog in this repo, the row cites the RESEARCH.md pattern or the pinned upstream file the plan ports; the plan's `<read_first>` names the same source.

| New/Modified File | Plan(s) | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|---------|------|-----------|----------------|---------------|
| `Cargo.toml`, `Cargo.lock` (root workspace fold, lints, exclude) | 02-01 | config | — | itself | exact |
| `crates/uno-host/Cargo.toml`, `tools/api-gen/Cargo.toml` (join workspace; delete own `Cargo.lock`) | 02-01 | config | — | `tools/xtask/Cargo.toml` | exact |
| `crates/uno-{types,base,meta,props,dispatch,element,capi}/Cargo.toml` + `src/lib.rs` (doc-only stubs) | 02-01 | config / core lib | — | `crates/uno-host/Cargo.toml`, `crates/uno-host/src/lib.rs` | role-match |
| `tools/xtask/src/stub_gate.rs` | 02-01 | tool | transform (source scan) | `tools/xtask/src/image_diff.rs` | role-match |
| `tools/xtask/src/port_status.rs` | 02-01, 02-06 | tool | file-I/O + transform | `tools/xtask/src/image_diff.rs` | role-match |
| `tools/xtask/src/main.rs` | 02-01, 02-14 | tool CLI | request-response | itself | exact |
| `tracking/README.md`, `tracking/deviations/README.md`, `tracking/upstream-tests/README.md` | 02-01 | doc | — | `api/sources/SOURCES.md` | partial |
| `tracking/deviations/02-08-default-values.md` | 02-08 | doc | — | `tracking/deviations/README.md` (02-01) | exact |
| `tracking/upstream-tests/**/*.cs.json` (captured test lists) | 02-03, 02-09..02-13, 02-15, 02-16 | data | — | `api/sources/types.json`; format fixed by `tracking/upstream-tests/README.md` (02-01) | partial |
| `.github/workflows/ci.yml` | 02-01, 02-04, 02-14 | config | — | itself | exact |
| `tools/api-gen/src/lib.rs`, `src/main.rs`, `tests/model.rs` | 02-02, 02-06, 02-08 | generator / test | transform | themselves | exact |
| `api/sources/SOURCES.md` | 02-02 | doc | — | itself | exact |
| `api/model/uno-api.json`, `api/model/ids.lock` (regenerated) | 02-02, 02-06, 02-08 | data | — | themselves | exact |
| `bindings/c/uno.h` (regenerated) | 02-02, 02-06, 02-08 | generated C | — | itself | exact |
| `crates/uno-meta/src/generated.rs` (replaces `spikes/s08-api-model/src/api_tables.rs`) | 02-02, 02-06, 02-08 | generated Rust | — | `spikes/s08-api-model/src/api_tables.rs` | exact |
| `spikes/s08-api-model/*` (prune to point at uno-meta) | 02-02 | spike | — | itself | exact |
| `tools/xamlom-extract/XamlomExtract.csproj`, `upstream/**/*.csproj`, `upstream/Directory.Build.props` | 02-06 | tool config | — | `tools/oracles/text-oracle/TextOracle.csproj` | exact |
| `tools/xamlom-extract/Program.cs`, `run.ps1`, `README.md` | 02-06 | tool | file-I/O + transform | `tools/oracles/text-oracle/Program.cs` | exact |
| `.gitignore` | 02-06 | config | — | itself | exact |
| `api/sources/xamlom.json` (generated), `overrides.json` (hand), `types.json`, `idl-check.md` | 02-06 | data | — | `api/sources/types.json` | exact |
| `tools/defaults-extract/defaults.cs`, `README.md` | 02-08 | tool | file-I/O + transform | `tools/oracles/text-oracle/Program.cs` | role-match |
| `api/sources/defaults.json`, `defaults-check.md` | 02-06, 02-08 | data / doc | — | `api/sources/types.json` | role-match |
| `crates/uno-types/src/{types,grid_length,corner_radius,duration,key_time,matrix}.rs` | 02-03 | core type | value | none in repo — RESEARCH Pattern (WinUI `xcp` value structs, ports per file) | none |
| `crates/uno-types/src/{string_conversions,color_conversions,known_colors}.rs` | 02-03 | utility | transform | none in repo — WinUI `StringConversions.cpp`, `KnownColors.h` (RESEARCH) | none |
| `crates/uno-types/src/geometry.rs`, `uri.rs` | 02-03 | utility | transform | none in repo — WinUI `ParseGeometry`, `WinURI.cpp` (RESEARCH) | none |
| `crates/uno-types/tests/converters.rs` | 02-03 | test | — | `spikes/s07-lifetime/tests/header.rs` | role-match |
| `crates/uno-base/src/refcount.rs`, `foreign.rs` | 02-04 | core lib (unsafe) | object lifecycle | `spikes/s07-lifetime/src/lib.rs` | exact |
| `crates/uno-base/tests/lifetime.rs` | 02-04 | test | — | `spikes/s07-lifetime/tests/header.rs` | exact |
| `crates/uno-host/src/lib.rs` | 02-05 | host | event-driven | itself | exact |
| `crates/uno-dispatch/src/{dispatcher_queue,dispatcher_timer}.rs` | 02-05 | core lib | event-driven | `crates/uno-host/src/lib.rs` (queue/pump) | exact |
| `crates/uno-dispatch/tests/dispatch.rs` | 02-05 | test | — | `crates/uno-host/src/lib.rs` (`mod tests`) | role-match |
| `crates/uno-meta/src/metadata_api.rs`, `dynamic_metadata.rs` | 02-07 | core lib | lookup/activation | `spikes/s08-api-model/src/lib.rs` (table lookup) | role-match |
| `crates/uno-meta/tests/meta.rs` | 02-07 | test | — | `tools/api-gen/tests/model.rs` | role-match |
| `crates/uno-props/src/{value,dependency_property,dependency_object,class_vtable}.rs` | 02-09, 02-10, 02-12, 02-13 | core lib | metadata / CRUD | `spikes/s06-reentrancy/src/rc.rs` (interior mutability); RESEARCH Pattern 3 | partial |
| `crates/uno-props/src/property_system.rs` | 02-09, 02-10, 02-15 | core lib | CRUD + callbacks | `spikes/s06-reentrancy/src/rc.rs` | role-match |
| `crates/uno-props/src/modified_value.rs` | 02-10 | core lib | CRUD | none in repo — WinUI `ModifiedValue.h` (RESEARCH Open Question 3) | none |
| `crates/uno-props/src/solid_color_brush.rs` | 02-09 | core lib | value | `crates/uno-props/src/dependency_object.rs` (02-09) | role-match |
| `crates/uno-props/src/{inherited_properties,text_formatting,theming}.rs` | 02-15 | core lib | tree walk | none in repo — RESEARCH Pattern 3/5 | none |
| `crates/uno-props/tests/{store,reentrancy,precedence,attached}.rs` | 02-09, 02-10, 02-15 | test | — | `spikes/s06-reentrancy/tests/torture.rs` | role-match |
| `crates/uno-element/src/{observable_vector,dependency_object_collection,item_collection}.rs` | 02-11 | core lib | event-driven | `crates/uno-host/src/lib.rs` (observer/queue) | partial |
| `crates/uno-element/src/{ui_element,framework_element,panel,ui_element_collection,canvas,control,content_control,user_control,text_block}.rs` | 02-12, 02-13, 02-16 | core lib | tree | `spikes/s06-reentrancy/src/rc.rs` | role-match |
| `crates/uno-element/src/visual_tree_helper.rs`, `activation.rs` | 02-12 | core lib | tree walk / activation | `spikes/s06-reentrancy/src/script.rs` | partial |
| `crates/uno-element/src/{event_manager,routed_event,routed_event_args}.rs` | 02-13 | core lib | event-driven | none in repo — RESEARCH Pattern 5 / WinUI eventmgr | none |
| `crates/uno-element/src/live_tree.rs`, `content_root.rs` | 02-13, 02-15 | core lib | event-driven (deferred) | `crates/uno-host/src/lib.rs` (queue/pump) | role-match |
| `crates/uno-element/src/namescope/*.rs` | 02-16 | core lib | lookup | none in repo — WinUI `namescope` component (RESEARCH) | none |
| `crates/uno-element/src/lib.rs` | 02-11..02-13, 02-16 | core lib | — | `crates/uno-host/src/lib.rs` | role-match |
| `crates/uno-element/tests/{collections,tree,activation,routed,loaded_order,lifetime,inheritance,namescope}.rs` | 02-11..02-13, 02-15, 02-16 | test | — | `spikes/s07-lifetime/tests/header.rs` | role-match |
| `crates/uno-capi/src/{status,handles,exports}.rs`, `cbindgen.toml` | 02-14 | ABI | request-response / handle table | `spikes/s08-api-model/src/lib.rs`, `spikes/s07-lifetime/src/lib.rs`, `spikes/s08-api-model/cbindgen.toml` | exact |
| `crates/uno-capi/tests/capi.rs` | 02-14 | test | — | `tools/api-gen/tests/model.rs` | role-match |
| `tools/xtask/src/capi.rs` | 02-14 | tool | transform | `tools/xtask/src/image_diff.rs` | role-match |
| `bindings/c/uno_generic.h` (regenerated from uno-capi) | 02-14 | generated C | — | itself | exact |
| `tests/c/capi_harness.c` | 02-14 | C test | integration | `tests/c/header_smoke.c` | exact |
| `tests/c/header_smoke.c` | 02-14 | C test | compile-only | itself | exact |
| `spikes/s06-reentrancy/*`, `spikes/s08-api-model/cbindgen.toml` (spike prune) | 02-14 | spike | — | themselves | exact |

The section headings under Pattern Assignments below were written before the final layout. They still apply under these mappings: `crates/uno-base` converters/geometry → `crates/uno-types`; `uno-props/src/store.rs` → `property_system.rs`; `property.rs` → `dependency_property.rs`; `attached.rs`/`inherited.rs` → `property_system.rs`/`inherited_properties.rs`; `uno-props/src/collections.rs` → `uno-element/src/{observable_vector,dependency_object_collection,item_collection}.rs`; `uno-meta/src/vtable.rs`/`registry.rs` → `uno-props/src/class_vtable.rs` and `uno-meta/src/{metadata_api,dynamic_metadata}.rs`; `uno-element/src/tree.rs`/`enter_leave.rs`/`loaded.rs`/`namescope.rs` → `ui_element.rs`/`framework_element.rs`/`panel.rs`/`live_tree.rs`/`namescope/*`.

## Pattern Assignments

### `tools/xtask/src/port_status.rs` (tool, file-I/O + transform)

**Analog:** `tools/xtask/src/image_diff.rs`

**Module shape and entry point** (lines 1-21, 84-121):
```rust
//! `cargo xtask port-status` (TOOL-02): per-file tracking against the API model.
//! Exit codes: 0 pass, 1 fail, 3 usage or I/O error.

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> { ... }
```
Mirror `image_diff::run(args, &workspace_root())` dispatch from `main.rs` (lines 14-20). Support `--capture` (local only, writes `tracking/upstream-tests/*.json`) and `--check` (CI, reads checked-in data only — Pitfall 8).

**Header parser** — target syntax (RESEARCH Pattern 6):
```rust
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs
```
Reject SHAs other than the pins (`14364e6c` WinUI, `2644c82a6f` Uno) unless `tracking/DEVIATIONS.md` has an entry (D-13). Members-present counts against `api/model/uno-api.json` (D-10).

**Test pattern** (lines 664-873): inline `#[cfg(test)] mod tests` with `temp_dir().join(format!("xtask-<name>-{}", std::process::id()))` fixtures, as in `image_diff.rs` lines 737-872.

### `tools/xtask/src/stub_gate.rs` (tool, source scan)

**Analog:** `tools/xtask/src/image_diff.rs` (module shape + tests)

**Core scan** (RESEARCH Code Examples "Stub gate"):
- Scan all `*.rs` under `crates/ tools/ apps/ tests/`, excluding `target/` and `spikes/`.
- Only what clippy cannot do: reject `#[ignore` unless followed by `= "waiver: ` and a link.
- `todo` / `unimplemented` / `ignore_without_reason` are handled at lint level in root `Cargo.toml`:
```toml
[workspace.lints.clippy]
todo = "deny"
unimplemented = "deny"
ignore_without_reason = "deny"
```
`image_diff.rs` lines 755-809 show the fixture style for file-scan tests.

### `tools/xtask/src/main.rs` (modify)

**Analog:** itself (lines 14-28). Add two arms:
```rust
Some("port-status") => port_status::run(&args[1..], &workspace_root()),
Some("stub-gate") => stub_gate::run(&args[1..], &workspace_root()),
```
and `mod port_status; mod stub_gate;` at line 7.

### `tools/xamlom-extract/Program.cs` (tool, file-I/O + transform)

**Analog:** `tools/oracles/text-oracle/Program.cs`

**Entry point + argument validation** (lines 14-36):
```csharp
internal static class Program
{
    private static int Main(string[] args)
    {
        if (args.Length != 2) { Console.Error.WriteLine("usage: ..."); return 2; }
        ...
        return 0;
    }
}
```
Use `net11.0` (or fall back to `net10.0`, A1), `JsonSerializerOptions` with `PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower`, `WriteIndented = true`, `DefaultIgnoreCondition = WhenWritingNull` (lines 606-615).

**Core extraction** (RESEARCH Pattern 1, verified probe):
```csharp
var asms = new[]{"XamlOM.Instant","XamlOM.ExCore.Instant","XamlOM.AutoSuggestBox.Instant","XamlOM.Controls.Instant"}
    .Select(n => Assembly.LoadFrom(Path.Combine(AppContext.BaseDirectory, n + ".dll"))).ToList();
OM.OMContext ctx = XamlOM.NewBuilders.ModelFactory.Create(asms);
foreach (var ns in ctx.Namespaces)
  foreach (var c in ns.Classes.Where(c => c.Modifier == OM.Modifier.Public && !c.IsPrivateProjection))
    foreach (var dp in c.DependencyProperties)
      // dp.Name, dp.PropertyType.Type?.FullName, dp.IsReadOnly, dp.DependencyPropertyModifier,
      // dp.IsHandlePublic, dp.XamlPropertyFlags.IsValueInherited
      ;
```
Takes `--winui-commit 14364e6c` and exports with `git -C <clone> archive <sha> src/dxaml/xcp/tools/XCPTypesAutoGen` (Pitfall 1); never reads the working tree. Writes `api/sources/xamlom.json`. Group by `FullName` (generic instantiations are not unique).

### `tools/xamlom-extract/XamlomExtract.csproj` (tool config)

**Analog:** `tools/oracles/text-oracle/TextOracle.csproj` (lines 1-30) for the `Microsoft.NET.Sdk` Exe pattern; plus the verified pinned-project shape (RESEARCH Code Examples):
```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net11.0</TargetFramework>
    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>
    <GenerateAssemblyInfo>false</GenerateAssemblyInfo>
    <GenerateTargetFrameworkAttribute>false</GenerateTargetFrameworkAttribute>
    <Nullable>disable</Nullable>
    <ImplicitUsings>disable</ImplicitUsings>
    <NoWarn>$(NoWarn);CS0067;CS0628;CS0618;CS0108;CS0114</NoWarn>
  </PropertyGroup>
  <ItemGroup><ProjectReference Include="../OM/OM.csproj" /></ItemGroup>
</Project>
```
Compile items come from each upstream project's `*.Sources.targets` (a directory glob fails: `XamlOM/Builders/DXamlTypeTableBaseType.cs` is dead and does not compile). One directory per project.

### `tools/api-gen/src/lib.rs` (modify — generator)

**Analog:** itself.

**Schema extension points** (lines 40-132): add `EnumDef`/`EnumValueDef`, struct definitions, `overload_name`/`is_default_overload` on `MethodDef`, merge DP + attached into one member with an `Attached` flag (Pitfall 5), add a `DpHandlePublic` flag and measure/arrange flags. Keep `#[serde(deny_unknown_fields)]`; bump `FORMAT` (`"uno-api/1"`, line 14) and keep old lock files readable (Pitfall 9).

**Value kinds** (lines 22-31): append struct, enum, foreign, handle kinds after `VALUE_KIND_NAMED = 8`; never renumber existing values.

**ID lock / validation / emission** (lines 214-356, 376-451): reuse `validate`, `check_lock`, `assign`, `emit_rust`, `emit_c`, `write_all` atomic tmp+rename (lines 455-475), `check` drift (lines 482-490). `Paths::under` (lines 150-159) changes `out_rust` from `spikes/s08-api-model/src/api_tables.rs` to `crates/uno-meta/src/generated.rs` (D-12). Existing IDs (`UIElement`=1, `UIElement.Opacity`=1) must survive (D-05).

**Tests** (`tools/api-gen/tests/model.rs` lines 9-189): `temp_root` fixture (lines 10-22), determinism (87-96), add-type-keeps-ids (99-110), edited-lock-refused (137-153), tombstone (172-189). Add tests for DP/attached merge, overload keys, and public/private DP handle flag.

### `tools/api-gen/Cargo.toml` (modify)

**Analog:** `tools/xtask/Cargo.toml` (lines 1-6): join the root workspace by removing the standalone `[workspace]` table (line 8) and using `edition.workspace = true`; keep `serde`/`serde_json` tools-only (D-06).

### `api/sources/xamlom.json`, `overrides.json`, `defaults.json` (data)

**Analog:** `api/sources/types.json` and `api/sources/SOURCES.md`.
- `xamlom.json` is generated by the extractor; never hand-edited (D-02).
- `overrides.json` is hand-written; applied on top of the extractor output (D-02).
- `defaults.json` comes from the `CDependencyProperty::GetDefaultValue` switch (302 cases) with a `source` file:line per entry; a `computed` list for the rest; zero-of-type rule otherwise (Pitfall 4). Checked against Uno's registrations (D-04); disagreements go to `tracking/DEVIATIONS.md`.

### `crates/uno-base/` (new crate)

**Analog:** `crates/uno-host/` (Cargo.toml lines 1-9: `edition = "2024"`, `version = "0.0.0"`, `publish = false`; single `src/lib.rs` with `#[cfg(test)] mod tests` inline). Add `edition.workspace = true` when folded into the root workspace (Pitfall 11).

**`src/refcount.rs`** — analog `spikes/s07-lifetime/src/lib.rs`:
- `ObjHeader` with `strong`/`weak` `Cell<u32>`, `flags` `Cell<u8>`, `foreign: Cell<Option<(usize, ReleaseFn)>>` (lines 37-42). Add a pin bit per OBJM-09/SC-3.
- Thread-local `SlotMap<DefaultKey, ObjHeader>` (lines 44-46), `TRACKER_HOOK: AtomicUsize`, `RELEASE_QUEUE: Mutex<Vec<u64>>` (lines 49-50).
- `guard` (`catch_unwind` → `PANIC`, lines 53-55), `key`/`with_live` (lines 57-67), `release` calls foreign `release_fn` outside every borrow (lines 77-95), `sweep` (lines 97-116).
- Iterative drop for the 10k-node test (Pitfall 6): push children onto a local worklist instead of recursive `Drop`; test both 10k-wide and 10k-deep (smaller N under Miri).
- `unsafe` confined to this module (ADR 0003); Miri job in CI.

**`src/value.rs`** — no exact analog. Follow ARCHITECTURE §7.3 + RESEARCH Pattern 3:
```rust
pub enum Value { Null, Bool(bool), I32(i32), I64(i64), F64(f64), Str(String),
                 Struct(/* inline small struct */), Object(/* strong ref */),
                 Boxed(/* Rc<dyn Any> */), Foreign(ForeignRef) }
```
`Foreign { ud, release }` from SPIKE-07 (`spikes/s07-lifetime/src/lib.rs:34-35`). One non-generic enum, no generics in the public object model (ARCHITECTURE §7.7 rule 3).

**`src/converters.rs` / `src/geometry.rs`** — no codebase analog. Use RESEARCH / WinUI references: `StringConversions.cpp` (`ThicknessFromString`, `GridLengthFromString`, `DurationFromString`, `KeyTimeFromString`, `MatrixFromString`), `ColorConversions.cpp` + `KnownColors.h`, `CornerRadius.cpp`, `geometry.cpp`. Pure functions returning `Result<_, ConvertError>`; no panics as control flow (ARCHITECTURE §7.7 rule 6).

**Tests** — analog `spikes/s07-lifetime/tests/header.rs` (lines 1-133): integration tests in `tests/`, `assert_eq!` against status constants, one behaviour per test. Port Uno `Given_GridLength.cs`, `Given_Color.cs`, `Given_Duration.cs`, `Given_Matrix.cs` (research Validation map, OBJM-06).

### `crates/uno-meta/` (new crate)

**Analog:** `crates/uno-host/` for crate layout; `spikes/s08-api-model/src/lib.rs` (lines 1-10) for the generated-table consumption:
```rust
pub mod tables { include!("generated.rs"); }
use tables::{API_FINGERPRINT, TYPES, TypeInfo};
```
`src/generated.rs` is the new output of `tools/api-gen` (D-12), replacing `spikes/s08-api-model/src/api_tables.rs`. Keep the generated-file header (`// @generated by tools/api-gen from api/model/uno-api.json. Do not edit.`) from `api-gen/src/lib.rs:379`.

**`src/vtable.rs` / `src/registry.rs`** — analog for class model: ARCHITECTURE §1 "Pattern: static metadata plus class vtable" (lines 192-218):
```rust
pub struct ClassVTable {
    pub base: Option<&'static ClassVTable>,
    pub on_property_changed: Option<fn(&DependencyObject, &PropertyChange)>,
    // every overridable member, nothing else
}
```
Name-to-type lookup: sorted const slice `(&str, u32)` with `binary_search_by` (RESEARCH Pattern 2 / lean recommendation), falling back to `rustc-hash` only if measured. Activation by name: lookup → `vtable.create`; `vtable: None` returns `UNO_ERR_NOT_ACTIVATABLE`, never a panic. Dynamic types/props above `DYNAMIC_BASE`.

**Size rule (Pitfall 10):** member-name strings behind a `names` Cargo feature (pattern: feature-gated module in `crates/uno-skia-sys/Cargo.toml` lines 11-17), IDs only by default; decide explicitly whether `apps/hello` links the object model.

### `crates/uno-props/` (new crate)

**Analog for store/re-entrancy:** `spikes/s06-reentrancy/src/rc.rs` and `src/script.rs`.

**Storage discipline** (`rc.rs` lines 1-13, 20-28, 79-189):
- per-field `Cell`/`UnsafeCell`; every `raw_*` touches the node through a shared ref and returns before dispatch calls a callback;
- `UnsafeCell<Vec>` mutated only inside a single statement, no `&mut` across a callout (lines 108-115);
- re-entrancy torture script `script.rs` (`EXPECTED_ORDER` lines 39-50, `Store` trait lines 55-128, `run_torture_on` lines 185-200) is the test to carry into `uno-props` tests.

**Value resolution** (RESEARCH Pattern 3, WinUI `PropertySystem.cpp`):
```rust
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BaseSource { Default, Inherited, BuiltInStyle, Style, Local } // D-07 reporting order
pub struct Entry { base: Value, source: BaseSource, animated: Option<Value>, template_bound: bool }
// get(): animated.or(base if source > Inherited).or_else(inherited_walk).unwrap_or(default)
// set(): mutate entry in its own statement -> compute old/new effective -> drop borrows -> callouts
```
Callouts after mutation: static metadata callback → class vtable `on_property_changed` → observer list (RESEARCH Pattern 4). Observer list must survive re-entrant add/remove (snapshot or generation counter). `ReadLocalValue`/`GetAnimationBaseValue`/`ClearValue`/`RegisterPropertyChangedCallback` per WinUI `PropertySystem.cpp:1455, :562`.

**`src/attached.rs` / `src/inherited.rs`** — no direct analog; RESEARCH Pattern 3 + Pitfall 3. Attached uses the merged `Attached` flag from the model; inherited is lazy read via inheritance parent (`GetValueInherited`), only for objects of the declaring type; text-property family IDs cross `Control.FontSize`→`TextBlock.FontSize`; theme walk separate (RequestedTheme is not an inherited DP).

**`src/collections.rs`** — partial analog `crates/uno-host/src/lib.rs` (observer/queue mechanics); WinUI `Collection.cpp` / `DependencyObjectCollection.cpp` and Uno `ObservableVector.cs` + `Given_ObservableVector.cs`.

### `crates/uno-dispatch/` (new crate)

**Analog:** `crates/uno-host/src/lib.rs` (exact).

Reuse `Dispatcher`/`Poster`/`HostCallbacks` (lines 18-160) as the contract crate; `uno-dispatch` adds `DispatcherQueue`, `DispatcherTimer`, `RunAsync` on top. Keep the callback style:
```rust
pub type WorkFn = extern "C" fn(*mut c_void); // no boxed closures (binary-size rule)
```
Tests mirror `uno-host` lines 162-248 (fake clock via `pump(now_ns)`, timer not before interval, late pump fires once). Core never calls `std::thread`, blocks, or reads the clock (ARCHITECTURE §7.7 rule 9). Add `crates/uno-host` to root workspace; rebuild `spikes/s04-winit-pump` to confirm path dep still works (Pitfall 11).

### `crates/uno-element/` (new crate)

**Analog for storage:** `spikes/s06-reentrancy/src/rc.rs` (`Cell` parent, `UnsafeCell` children). **Tree/enter-leave/Loaded** — no codebase analog; follow RESEARCH Pattern 5 (WinUI facts):
- Enter/Leave synchronous, set `IN_LIVE_TREE` flag (`spikes/s07-lifetime/src/lib.rs:29-32`).
- Loaded deferred to next pump, raised in handler-registration order (`eventmgr.cpp:440-452, :774-830`); Unloaded queued async, pre-order at Leave (`framework.cpp:2433-2443`).
- Per-root queue drained by `uno-dispatch` inside `pump`.
- One parent pointer + `templated_parent` + `inheritance_parent` (ARCHITECTURE §2).
- Name scopes: per page and per template instance; `FindName` resolves per template/UserControl scope (WinUI `components/namescope/lib/*`).
- Routed events engine (`src/routed_event.rs`): bubble, `Handled`, `handledEventsToo`, `OriginalSource`; `RaiseRoutedEvent` in `eventmgr.cpp`; XamlOM `EventDefinition.IsRouted` (83 events).
- Handlers are `extern "C" fn(ctx, sender, args)` + ctx `Value`; document weak-ctx ownership (Pitfall 7); test a handler referencing its own element still drops.

### `crates/uno-capi/` (new crate)

**Analog:** `spikes/s08-api-model/src/lib.rs` (exact) and `spikes/s07-lifetime/src/lib.rs`.

**Exports and status handling** (`spikes/s08-api-model/src/lib.rs` lines 12-70):
```rust
pub const UNO_OK: i32 = 0;
pub const UNO_ERR_UNKNOWN_TYPE: i32 = -1;
pub const UNO_ERR_UNKNOWN_PROPERTY: i32 = -2;
pub const UNO_ERR_BUFFER_TOO_SMALL: i32 = -3;
pub const UNO_ERR_NULL_POINTER: i32 = -4;
```
Unify status codes (Pitfall 9): keep the existing four values, add stale-handle, panic, wrong-thread, type-mismatch, not-activatable as new negative codes. Every entry is `#[unsafe(no_mangle)] pub extern "C" fn` wrapped in `guard(...)` (`spikes/s07-lifetime/src/lib.rs:53-55, 120-136`) so panics never unwind into C.

**Handle table** (`src/handles.rs`) — analog `spikes/s07-lifetime/src/lib.rs`: `SlotMap<DefaultKey, ...>` with `KeyData::as_ffi()`/`from_ffi()` (lines 23, 57-59); stale handle → `STALE_HANDLE`; thread-ID check → `WRONG_THREAD`. Validate handles, ID ranges, null pointers, lengths, UTF-8, and value tags (Security Domain table).

**Crate config:** `crate-type = ["rlib", "staticlib", "cdylib"]` (pattern `spikes/s07-lifetime/Cargo.toml:11-12`); cbindgen config from `spikes/s08-api-model/cbindgen.toml` (lines 1-11): `item_types = ["functions", "constants"]`, no structs by value, `usize_is_size_t = true`. Regenerate `bindings/c/uno_generic.h` via cbindgen and diff in CI (Pitfall 9; `--crate` needs crate dir when excluded, but once in workspace `cargo xtask capi-header-check`).

**Tests:** `spikes/s08-api-model/src/lib.rs` lines 72-107 (`tables_read`, `generic_surface`, `header_fingerprint_matches`) — extend for create/set/get by ID, `Foreign` custom DP, change callback, stale handle.

### `tests/c/capi_harness.c` (C integration test)

**Analog:** `tests/c/header_smoke.c` (lines 1-22).

Uses only `#include "uno.h"` and `#include "uno_generic.h"`; `_Static_assert` on ID constants; calls create, set/get by stable ID, `Foreign` custom property, change callback, stale-handle status. Compiled/linked in CI: `cc tests/c/capi_harness.c -Ibindings/c target/debug/libuno_capi.a -lpthread -ldl -lm` (ubuntu). Update `header_smoke.c` to match the new header.

### `.github/workflows/ci.yml` (modify)

**Analog:** itself. Existing `size` and `image-diff` jobs (lines 1-90). Add: clippy with `-D warnings`, `cargo xtask stub-gate`, `cargo xtask port-status --check`, `cargo run -p api-gen -- check`, `cargo xtask capi-header-check`, Miri (`nightly-2026-11-07` + `miri`), C harness (ubuntu). No WinUI/Uno clones in CI (Pitfall 8).

### `Cargo.toml` (modify — root workspace)

**Analog:** itself (lines 1-21). Add members `crates/uno-base`, `uno-meta`, `uno-props`, `uno-dispatch`, `uno-element`, `uno-capi`, `tools/api-gen`, `crates/uno-host`; narrow `exclude` to remaining standalone crates (`crates/uno-skia-sys` until Phase 3, `tools/oracles`, `tools/skia-bindgen`); remove each folded crate's `[workspace]` table and standalone `Cargo.lock` (Pitfall 11). Add `[workspace.lints.clippy]` (`todo`, `unimplemented`, `ignore_without_reason` = deny). Keep `dist` profile and size budget green.

### `tracking/` files

**Analog:** `api/sources/SOURCES.md` (citation style) and `api/model/uno-api.json` (generated JSON). `DEVIATIONS.md` entries: WinUI pin deviations (D-13), default-value disagreements (D-04), Uno ordering differences (A5), coercion if ever added (D-07). `upstream-tests/*.json` captured locally with test names + blob SHA; CI reads only checked-in JSON (Pitfall 8). Dispositions: `ported`, `awaiting:phaseN:reason`, `n/a:reason` (Pitfall 2).

## Shared Patterns

### No borrow across a callout
**Source:** `spikes/s06-reentrancy/src/rc.rs:1-13, 108-115` and `spikes/s07-lifetime/src/lib.rs:15-16, 77-95`
**Apply to:** `uno-props`, `uno-element`, `uno-base`, `uno-capi`
```rust
// mutate in its own statement, then release, then call out
slot.set(v);
if let Some((ud, release_fn)) = foreign { release_fn(ud); } // outside every borrow
```

### Panic boundary / status codes
**Source:** `spikes/s07-lifetime/src/lib.rs:53-55, 120-136`; `spikes/s08-api-model/src/lib.rs:12-16`
**Apply to:** `uno-capi` exports
```rust
pub fn guard(f: impl FnOnce() -> i32) -> i32 { catch_unwind(AssertUnwindSafe(f)).unwrap_or(PANIC) }
```
Every fallible core API returns `Result` mapped to `UnoStatus` (ARCHITECTURE §7.7 rule 6); no panics as control flow.

### Function-pointer callbacks, no stored closures
**Source:** `crates/uno-host/src/lib.rs:18-30`
**Apply to:** all core crates (`uno-props` observers, `uno-element` routed-event handlers, `uno-capi` callbacks)
```rust
pub type WorkFn = extern "C" fn(*mut c_void);
pub type ChangedFn = extern "C" fn(ctx: *mut c_void, h: Handle, prop: u32);
```

### Generated tables are data, drift-checked
**Source:** `tools/api-gen/src/lib.rs:376-451, 455-490`
**Apply to:** `uno-meta/src/generated.rs`, `bindings/c/uno.h`, `api/model/*`
Checked in; CI runs `api-gen check` and header diff; never hand-edited; `// @generated ... Do not edit.` header on every generated file.

### Workspace folding conventions
**Source:** `crates/uno-host/Cargo.toml:1-9`, `tools/xtask/Cargo.toml:1-6`, `spikes/s07-lifetime/Cargo.toml:1-19`
**Apply to:** every new crate in `crates/` and `tools/api-gen`
`edition = "2024"` (or `edition.workspace = true`), `version = "0.0.0"`, `publish = false`; `=`-pinned deps (D-06); no tools-only deps in core crates.

### Per-file port header (TOOL-02)
**Source:** RESEARCH Pattern 6; convention mirrors Uno's `// MUX Reference ...` comments
**Apply to:** every ported Rust file from 02-01 onward
```rust
//! Port of:
//!   winui@14364e6c <path>
//!   uno@2644c82a6f <path>
//! Implements: <qualified type>
//! Tests: uno@2644c82a6f <test file>
```

## No Analog Found

Files with no close match in the codebase (planner should use RESEARCH.md / WinUI patterns instead):

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `crates/uno-base/src/converters.rs` | utility | transform | No string/geometry converters exist yet |
| `crates/uno-base/src/geometry.rs` | utility | transform | No geometry mini-language exists yet |
| `crates/uno-props/src/property.rs` | core lib | metadata | No DependencyProperty model exists yet |
| `crates/uno-props/src/inherited.rs` | core lib | tree walk | Inheritance resolution is new (RESEARCH Pattern 3) |
| `crates/uno-element/src/enter_leave.rs` | core lib | tree walk | Enter/Leave is new (RESEARCH Pattern 5) |
| `crates/uno-element/src/namescope.rs` | core lib | lookup | Name scopes are new (TREE-02) |
| `crates/uno-element/src/routed_event.rs` | core lib | event-driven | Routed events are new (TREE-03) |

## Metadata

**Analog search scope:** `crates/`, `tools/`, `spikes/`, `bindings/c/`, `tests/c/`, `api/`, `.planning/research/ARCHITECTURE.md`, `docs/adr/`
**Files scanned:** ~25 tracked source files; all analogs are git-tracked (no mirror paths)
**Pattern extraction date:** 2026-12-15

# Phase 2: Object Model and API Model - Research

**Researched:** 2026-12-15
**Domain:** WinUI object model port (property system, trees, routed events, dispatcher, lifetime), API-model extraction from XamlOM, generated C ABI slice, port-tracking gates
**Confidence:** HIGH for the extractor route and the upstream mechanics (checked in source and with a working probe); MEDIUM for tracker and ABI shape (design recommendations); LOW where tagged `[ASSUMED]`

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### API model source
- **D-01:** The API model's primary source is **XamlOM** (`microsoft-ui-xaml/src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model` + `Modules/`), read by a **small C# extractor in `tools/`** (same pattern as `tools/oracles`) that reflects over the built XamlOM assembly and writes `api/sources/*.json`. This closes the STATE.md blocker "API-model source of truth is unestablished". — **Reversibility:** costly — `ids.lock` IDs, the fingerprint and every generated table/header key off what the extractor emits; switching source later means re-reconciling every type against the append-only lock.
- **D-02:** Hand overrides live in a **separate source file** under `api/sources/`, never edited into extractor output. The extractor output is regenerated, not hand-edited.
- **D-03:** Private/internal DPs that XamlOM marks (`[DependencyPropertyModifier(Modifier.Private)]`, internal) are **filtered out of the ABI surface**; the IDL is used only as a check of the public surface (in XamlOM but not in IDL ⇒ internal).
- **D-04:** **Default values come from WinUI's core C++** (field initialisers, `GetDefaultValue` overrides in `dxaml/lib/*_Partial.cpp`) and are **checked against Uno's `PropertyMetadata` / `[GeneratedDependencyProperty(DefaultValue=...)]`**. Disagreements are logged in the deviations register. SPIKE-08's hand-typed defaults must not ship unchecked.
- **D-05:** SPIKE-08's `ids.lock` stays authoritative: existing IDs (e.g. `UIElement`=1, `UIElement.Opacity`=1) are kept when the extractor replaces `types.json`; the append-only/tombstone/refusal rules apply unchanged.

#### Dependencies
- **D-06:** The Phase 2 dependency set is **approved as a set**: `slotmap` (ABI handle table), `smallvec` (sparse property store), `rustc-hash` (name-to-type lookup), `bitflags` (property/object flags) as runtime crates; `cbindgen`, `serde`/`serde_json` **tools only, never in core crates**. Anything else follows Phase 1's D-15 rule (Claude's discretion, recorded in the phase report).

#### Defaults adopted (proposed by Claude, owner raised no objection)
- **D-07:** Value precedence follows **WinUI's levels** (Animation > Local > TemplatedParent/Style setter > BuiltInStyle > Inherited > Default). Uno's extra `Coercion` level is not added unless a ported test requires it, and then as a logged deviation.
- **D-08:** WinUI's **core (`CDependencyObject`) / DXaml (`DependencyObject`) split is collapsed** into one Rust type per class; each Rust file's header cites every upstream file it ports (both layers where both exist), with source SHA.
- **D-09:** "Upstream tests" for this phase = **WinUI tests where they exist, plus Uno's `Uno.UI.Tests` unit tests** for the object model. Uno RuntimeTests that need a live window or host are recorded in the tracker as "awaiting host (Phase 3)", not ported as stubs and not silently dropped.
- **D-10:** The port tracker counts **"members present" against the API model** (not parsed C++), plus upstream tests ported and passing per file. It is a **CI gate**, not report-only.
- **D-11:** The only allowed ignore form is `#[ignore = "waiver: <reason> <link>"]`; CI rejects `todo!()`, `unimplemented!()` and any other `#[ignore]`.
- **D-12:** Crates are created **per layer as needed** following ARCHITECTURE.md's structure (`uno-base`, `uno-meta`, `uno-props`, `uno-dispatch`, `uno-element`, `uno-capi`, …) and folded into the root workspace; spike crates no longer referenced are pruned (Phase 1 D-03). `tools/api-gen` graduates from a spike-output generator to the real generator (output path moves from `spikes/s08-api-model/src/api_tables.rs` into the metadata crate).
- **D-13:** WinUI pin stays **`winui3/release/1.6-stable` `14364e6c`** for everything in this phase. Taking a newer upstream (FerroUI pins `winui3/main` `7e4b0c20`) for any file is a logged deviation with reason.

#### Carried forward (not re-decided)
- **D-14 [informational]:** Object storage per ADR 0003 — intrusive single-thread refcount, `Cell`/`UnsafeCell` fields, weak parent, generational `u64` handle table only at the ABI, `unsafe` confined to the refcount module with Miri in CI.
- **D-15 [informational]:** ARCHITECTURE.md §1 decisions and §7.7 day-one rules (static const tables, no startup registration, `ClassVTable` with base chaining, one non-generic `Value` with `Foreign`/`Object` kinds, dynamic IDs above `DYNAMIC_BASE`, no borrow across a callout, no thread/clock in core).

### Claude's Discretion
- Exact crate boundaries and names within D-12.
- Extractor implementation details (reflection vs. Roslyn over XamlOM sources), JSON shape of `api/sources/*.json`.
- Tracker output format and deviations register file layout (FerroUI's `TRACKING.md`/`DEVIATIONS.md` as method reference).
- Which unreferenced spike crates to prune, decided by reference.

### Deferred Ideas (OUT OF SCOPE)
- Uno RuntimeTests needing a live window — ported with the Phase 3 headless/Win32 hosts (tracked, not dropped; D-09).
- Moving to a newer WinUI pin per control — case by case, as a logged deviation (D-13).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| OBJM-01 | Runtime type metadata, name-to-type lookup, activation by name | Extractor gives 843 public `Microsoft.UI.Xaml*` classes; generator emits const tables; `rustc-hash` or a sorted-slice binary search for name lookup (§Architecture Patterns 2) |
| OBJM-02 | DP with full precedence stack incl. animation | WinUI `EvaluateBaseValue`/`EvaluateEffectiveValue` order verified (PropertySystem.cpp:1230-1353); `CModifiedValue` holds animated + base (ModifiedValue.h) |
| OBJM-03 | Metadata: default, changed callback, create-default, ReadLocalValue, ClearValue, GetAnimationBaseValue, RegisterPropertyChangedCallback | WinUI `ReadLocalValue` (PropertySystem.cpp:1455), `GetAnimationBaseValue` (:562), defaults from `CDependencyProperty::GetDefaultValue` (components/DependencyObject/DependencyProperty.cpp:71+) |
| OBJM-04 | Attached properties | XamlOM `DeclaredAttachedProperties` with `TargetType` (probe: `Grid.Row:FrameworkElement`); 136 attached in MUX |
| OBJM-05 | Inherited properties along the tree | 77 DPs carry `IsValueInherited` in XamlOM; WinUI reads them lazily via `GetValueInherited` (PropertySystem.cpp:858); font props use the TextFormatting storage group; **RequestedTheme is not an inherited DP** (Pitfall 3) |
| OBJM-06 | Value types and string converters | WinUI `components/xstring/StringConversions.cpp` (`ThicknessFromString`, `GridLengthFromString`, `DurationFromString`, `KeyTimeFromString`, `MatrixFromString`), `colors/lib/ColorConversions.cpp` + `KnownColors.h`, `primitiveDependencyObjects/CornerRadius.cpp`, `core/core/elements/geometry.cpp` |
| OBJM-07 | Collections with change notification | WinUI `components/DependencyObject/Collection.cpp`, `DependencyObjectCollection.cpp`; Uno `Uno.Foundation/Collections/Internal/ObservableVector.cs` + `Given_ObservableVector.cs` |
| OBJM-08 | Dispatcher, DispatcherQueue, DispatcherTimer, RunAsync | `crates/uno-host` pump (SPIKE-04) is the base; `DispatcherTimer_Partial.cpp` in WinUI; **DispatcherQueue has no WinUI source** (only the XamlOM stub) so Uno is the reference |
| OBJM-09 | Lifetime: parent links, weak refs, cycle-free handlers | ADR 0003 + `spikes/s07-lifetime` header; iterative drop needed for the 10k-node test (Pitfall 6) |
| TREE-01 | Logical/visual trees, VisualTreeHelper, Loaded/Unloaded/enter/leave order | `depends.cpp` Enter/Leave (:777, :1058), `uielement.cpp` EnterImpl/LeaveImpl (:1251, :1625), `framework.cpp` LeaveImpl raises Unloaded (:2440), `eventmgr.cpp` Loaded list (:440-452, :774-830) |
| TREE-02 | Name scopes | WinUI `components/namescope/lib/*` (NameScopeRoot, NameScopeTable, StandardNameScopeTable), `core/core/elements/TemplateNamescope.cpp`, `core/dll/xcpcore_namescope.cpp` |
| TREE-03 | Routed events | WinUI `core/dll/eventmgr.cpp` (`RaiseRoutedEvent`), `dxaml/lib/RoutedEvent_Partial.cpp`, `RoutedEventArgs_Partial.cpp`; Uno `UIElement.RoutedEvents.cs` (1,072 lines); XamlOM `EventDefinition.IsRouted` (83 routed events) |
| ABI-01 | Stable C ABI, handles, IDs, fingerprint, generated bindings | Existing `tools/api-gen` (ids.lock, fingerprint, drift check); cbindgen for the fixed generic surface; gaps listed in Pitfall 9 |
| ABI-03 | Host-defined custom DPs of arbitrary type; boxed Value holding host objects | ARCHITECTURE §7.3/§7.4; dynamic property IDs above `DYNAMIC_BASE`; `Foreign{ud, release}` from SPIKE-07 |
| TOOL-01 | Upstream tests ported with each file; no `todo!()` | WinUI's dxaml unit tests are **not in the open repo**; Uno `src/Uno.UI.UnitTests` (not `Uno.UI.Tests`) is the test source |
| TOOL-02 | Per-file tracking, `todo!`/`#[ignore]` gate, deviations register | Clippy lints `todo`, `unimplemented`, `ignore_without_reason` exist (verified); text scan needed for the `waiver:` form |
</phase_requirements>

## Project Constraints (from CLAUDE.md)

- Rust only in the core; C# only in tools (and milestone-two projection).
- Source of truth: WinUI C++ at the pin; Uno C# for behaviour and edge cases. One upstream file to one Rust file; upstream tests ported with the code; nothing stubbed with `todo!()`.
- FerroUI is method reference only (no code, no object model). It is **not present on this machine** (`X:\src\FerroUI` does not exist), so plans cannot read it.
- Binary-size rules from the first file: no per-type startup registration, thin generics over one non-generic core, function pointers over stored closures, one type-erased observer, optional subsystems behind Cargo features.
- C ABI: scalars, pointers and `f64` on the wire, **no struct by value**; never unwind across the boundary (catch at every entry, status code + `uno_last_error()`); callbacks are `extern "C" fn(ctx, ...)`.
- No `tokio`/`async-std`; the core is single-threaded, driven by the host pump.
- Conventional Commits; no push/PR without asking; "done" = builds and relevant tests pass, results shown; no new dependencies without asking (Phase 2 set pre-approved by D-06; others under D-15 and recorded); match repo conventions; small reviewable diffs.
- GSD workflow: executors work in worktrees `X:\src\uno-rust-wt\NN-NN` on `phase1/NN-NN`-style branches (Phase 2 will use the phase-2 equivalent); orchestrator never implements plan tasks inline.

## Summary

The phase is buildable as planned, and the riskiest locked decision (D-01) is now de-risked: in this session WinUI's own XamlOM model compiled under a modern .NET SDK and `XamlOM.NewBuilders.ModelFactory.Create(...)`, WinUI's own model builder, returned the full object model (63 namespaces, 1,222 classes, 220 enums, 1,764 DPs) with the inherited, attached and private flags D-03 relies on. The extractor should **not** reflect over XamlOM attributes itself. It should call `ModelFactory.Create` and serialise the resulting `OM.OMContext`, which is the same object WinUI's `XamlGen.exe` generates its IDL and type tables from. That makes the extractor about 200 lines of C# and gives WinUI's own interpretation of every attribute.

Two facts in the local environment change how plans must be written. (1) The WinUI clone `X:\src\microsoft-ui-xaml` is checked out at **`winui3/release/1.8-stable` 61382c07**, not the 1.6 pin. `14364e6c` is an ancestor, and XamlOM differs between them (6 files, 44 insertions). Every extractor run and every ported file must read the pinned blob through `git archive 14364e6c` / `git show 14364e6c:<path>`, never the working tree. (2) WinUI's dxaml unit tests are not in the open-source repo (only `unittest*.props` remain), so "upstream tests" for the object model are effectively Uno's `src/Uno.UI.UnitTests`. That is the project's real name; CONTEXT calls it `Uno.UI.Tests`. Many of those tests are Uno-only (coercion, `DependencyPropertyDetailsCollection`, binder) or need binding and XAML (Phases 4 and 6), so the tracker needs dispositions beyond "awaiting host".

The object-model mechanics hold several traps that look simple from the requirement text. WinUI resolves inherited properties **lazily on read** by walking the inheritance parent, and only for objects of the declaring type. Font properties inherit across *different* DPs (Control.FontSize to TextBlock.FontSize) through the TextFormatting storage group. RequestedTheme is **not** an inherited DP; it spreads by a theme walk. Loaded is **deferred** to the next tick and raised in **handler-registration order**. Unloaded is queued async, pre-order, at Leave. ScrollViewer has DP/attached pairs with the same name, which the current generator rejects as duplicates. Finally, generating 843 classes and about 2,500 properties into `apps/hello` would likely exceed the 64 KiB size-growth allowance.

**Primary recommendation:** In 02-02, write `tools/xamlom-extract` as an SDK-style C# project that compiles the pinned XamlOM sources (taken from each project's `*.Sources.targets` file list) and serialises `ModelFactory.Create(...)` output to `api/sources/xamlom.json`. Extend `api-gen` for enums, structs, DP/attached merging, overload keys and a DP-handle visibility flag. Build the store as a WinUI-shaped `EvaluateBaseValue` with a modifier slot, and write the precedence, Loaded-order and 10k-drop tests first.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| API model extraction | Build tooling (C# tool, `tools/`) | — | Reads the pinned WinUI sources; nothing ships |
| ID assignment, fingerprint, table and header generation | Build tooling (`tools/api-gen`, Rust) | CI drift check | Append-only lock; generated output checked in |
| Type metadata, name lookup, activation | Core: `uno-meta` | `uno-capi` (by-ID access) | Static const tables; dynamic range at runtime |
| Value, property store, precedence | Core: `uno-props` (with `uno-base` for refcount) | — | Non-generic store; callbacks after mutation |
| Attached and inherited properties | Core: `uno-props` + `uno-element` (inheritance parent) | — | Inheritance needs the tree |
| Converters (Thickness, GridLength, brush, geometry) | Core: `uno-base` or `uno-props` value types | — | Pure functions; used by XAML in Phase 6 |
| Dispatcher, timers | Core: `uno-dispatch` over `uno-host` | Host (pump caller) | Core never owns a loop or clock |
| Trees, enter/leave, name scopes, routed events | Core: `uno-element` | — | Needs store + dispatcher (deferred Loaded) |
| Lifetime, handles | Core: `uno-base` (refcount) + `uno-capi` (handle table) | — | ADR 0003: handles only at the ABI |
| C ABI slice | `uno-capi` (no logic) | C harness in `tests/c` | ARCHITECTURE §7.1: ABI crate has no behaviour |
| Port tracker, stub gate, deviations | Build tooling (`tools/xtask`) | CI | Gate, not report (D-10) |

## Standard Stack

### Core (runtime crates; approved by D-06)

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| `slotmap` | `=1.1.1` | ABI handle table (`KeyData::as_ffi`/`from_ffi` gives a 64-bit generational ID) | Already proven in SPIKE-06/07 `[VERIFIED: spikes/s07-lifetime/Cargo.toml; crates registry check OK]` |
| `smallvec` | `=1.16.6` | Sparse per-object property entries | STACK.md pin `[VERIFIED: crates registry check OK; local registry cache]` |
| `rustc-hash` | `=2.1.4` | Name-to-type map (if a sorted-slice binary search is not enough) | STACK.md pin `[VERIFIED: crates registry check OK]` |
| `bitflags` | `=2.13.2` | Property/object flags | STACK.md pin `[VERIFIED: crates registry check OK]` |

### Tools only (never in core crates)

| Library / tool | Version | Purpose |
|---------|---------|---------|
| `serde` + `serde_json` | `1` (api-gen today) | api-gen model I/O |
| `cbindgen` | 0.29.4 (installed: `cbindgen 0.29.4`) | Generic C surface header from `uno-capi` |
| .NET SDK | 11.0.101 per `global.json` (10.0.303 also installed) | XamlOM extractor (pattern of `tools/oracles`, `net11.0`) |

**Lean recommendation:** A const sorted slice of `(&str, TypeId)` with `binary_search_by` covers name-to-type lookup with no dependency and no startup hashing. Use `rustc-hash` only if a measured hot path needs it.

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Calling `ModelFactory.Create` | Reflecting over XamlOM attributes ourselves | Re-implements WinUI's model builder, its attribute semantics and its inheritance between `Model/` and `Modules/`. Rejected. |
| Calling `ModelFactory.Create` | Roslyn syntax over XamlOM sources | No compile step, but the same re-implementation problem. Rejected. |
| Building the upstream `.csproj` | New SDK-style csprojs listing the upstream `Sources.targets` files | The upstream projects are .NET Framework 4.8 legacy projects importing `Microsoft.UI.Xaml.Build.targets` and `$(ObjectPath)`. They do not build outside Microsoft. |

**Installation:** nothing new to install for runtime crates beyond adding them to `Cargo.toml` with `=` pins.

## Package Legitimacy Audit

| Package | Registry | Age | Downloads | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| slotmap | crates.io | 8 yrs (2018-07) | 4.2M/wk | github.com/orlp/slotmap | OK | Approved (D-06) |
| smallvec | crates.io | 11 yrs (2015-04) | 36.9M/wk | github.com/smallvec/smallvec | OK | Approved (D-06) |
| rustc-hash | crates.io | 8 yrs (2018-05) | 29.7M/wk | github.com/rust-lang/rustc-hash | OK | Approved (D-06) |
| bitflags | crates.io | 11 yrs (2015-01) | 55.8M/wk | github.com/bitflags/bitflags | OK | Approved (D-06) |
| serde | crates.io | 12 yrs | 41.2M/wk | github.com/serde-rs/serde | OK | Approved, tools only |
| serde_json | crates.io | 11 yrs | 41.6M/wk | github.com/serde-rs/json | OK | Approved, tools only |
| cbindgen | crates.io | 9 yrs | 1.8M/wk | github.com/mozilla/cbindgen | OK | Approved, tool binary |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none
*(Verdicts from `gsd-tools query package-legitimacy check --ecosystem crates`, run this session.)*

## Architecture Patterns

### System Architecture Diagram

```
 X:\src\microsoft-ui-xaml @14364e6c ──git archive──▶ .cache/xamlom-14364e6c/ (pinned sources, not the 1.8 working tree)
                                                         │
                                    tools/xamlom-extract (C#, net11.0)
                                    compile OM + XamlOM + Modules{Controls,ExCore,AutoSuggestBox}
                                    ModelFactory.Create(asms) ─▶ OM.OMContext
                                                         │ filter public, sort, serialise
                                                         ▼
 api/sources/xamlom.json (generated) + api/sources/overrides.json (hand) + api/sources/defaults.json (from C++ switch, checked vs Uno)
                                                         │
                                         tools/api-gen  (ids.lock append-only, refuse on change)
                       ┌───────────────────────────┬─────┴───────────────┬─────────────────────────┐
                       ▼                           ▼                     ▼                         ▼
          api/model/uno-api.json + ids.lock   crates/uno-meta/src/    bindings/c/uno.h        (CI: api-gen check
          (fingerprint)                       generated.rs (const)    (#define IDs)            + cbindgen diff of
                                                       │                                       uno_generic.h)
                                                       ▼
   host ─pump(now)─▶ uno-dispatch ─▶ queued work / timers / deferred Loaded
                                         │
   app/test ─▶ uno-element (tree: Enter/Leave, name scopes, routed events)
                    │  set/get by PropertyIndex
                    ▼
              uno-props (Value, sparse store, EvaluateBaseValue: Local▸Style▸BuiltInStyle▸Inherited▸Default; modifier: Animation)
                    │  callouts AFTER mutation (no borrow held)
                    ▼
              uno-base (intrusive refcount, weak, ObjHeader flags, live counter; unsafe only here, Miri)
                    ▲
   C harness ─▶ uno-capi (extern "C", slotmap handle table, catch_unwind, status codes) ─▶ uno-element/uno-props
```

### Recommended Project Structure (Phase 2 slice of ARCHITECTURE.md)

```
crates/
├── uno-base/       # refcount + ObjHeader (from s07), weak refs, live-object counters, Value, value types + converters
├── uno-meta/       # generated const tables (api-gen output), ClassVTable, name lookup, activation, dynamic type/prop ranges
├── uno-props/      # property store, precedence, callbacks, attached, inheritance resolution, collections
├── uno-dispatch/   # DispatcherQueue/DispatcherTimer over crates/uno-host (keep uno-host as the contract crate)
├── uno-element/    # DependencyObject/UIElement/FrameworkElement core, trees, Enter/Leave, Loaded queue, name scopes, routed events
└── uno-capi/       # extern "C" slice, handle table; crate-type = ["rlib", "staticlib", "cdylib"]
tools/
├── api-gen/        # graduates: joins root workspace, outputs into crates/uno-meta
├── xamlom-extract/ # new C# tool (net11.0), never shipped
└── xtask/          # + port-status, stub-gate, api check (cbindgen diff)
tracking/           # PORTING.json (generated), DEVIATIONS.md, upstream-tests/*.json (captured inventories)
tests/c/            # header_smoke.c + capi_harness.c
```

Merge value types and converters into `uno-base`, or give them a separate `uno-types` crate, whichever keeps `uno-props` free of string parsing. That is a discretion call. Fewer crates is better.

### Pattern 1: Extractor = WinUI's own model builder, serialised

**What:** Compile the pinned XamlOM projects and call `ModelFactory.Create`, exactly as `XamlGen/programparameters.cs:117-131` does. Pass `XamlOM.Instant.dll`, `XamlOM.ExCore.Instant.dll`, `XamlOM.AutoSuggestBox.Instant.dll` and `XamlOM.Controls.Instant.dll`, the Core run's `-a` list in `RunCodeGen/xamlgen.runcodegen.proj:39`. Leave out Phone, which is a separate extension run (`:40`).
**Verified this session:** builds and runs under .NET SDK 10.0.303 with these project settings: `EnableDefaultCompileItems=false`; compile items taken from each project's `*.Sources.targets` (a glob over the directory fails, because `XamlOM/Builders/DXamlTypeTableBaseType.cs` is a dead file not in the list and does not compile); `GenerateAssemblyInfo=false`; `GenerateTargetFrameworkAttribute=false` (because `OM/FrameworkMoniker.AssemblyAttributes.cs` declares one); one directory per project; and `NoWarn` for the legacy warnings.
**Probe output (pasted):**
```
namespaces=63 classes=1222 enums=220 dps=1764
Microsoft.UI.Xaml.FrameworkElement.DataContext: type=Object inherited=True dpMod=Public ro=False simpleDefault=
Microsoft.UI.Xaml.FrameworkElement.FlowDirection: type=Microsoft.UI.Xaml.FlowDirection inherited=True dpMod=Public ro=False simpleDefault=
Microsoft.UI.Xaml.Controls.Control.FontSize: type=Double inherited=True dpMod=Public ro=False simpleDefault=
Microsoft.UI.Xaml.FrameworkElement.RequestedTheme: type=Microsoft.UI.Xaml.ElementTheme inherited=False dpMod=Public ro=False simpleDefault=
Microsoft.UI.Xaml.UIElement.Opacity: type=Double inherited=False dpMod=Public ro=False simpleDefault=
Grid attached: Row:Microsoft.UI.Xaml.FrameworkElement,Column:Microsoft.UI.Xaml.FrameworkElement,RowSpan:Microsoft.UI.Xaml.FrameworkElement,ColumnSpan:Microsoft.UI.Xaml.FrameworkElement
FE private DPs: AutomationPeerFactoryIndex(Private),Triggers(Private),Resources(Private),Parent(Private),EffectiveViewport(Private),MaxViewport(Private),BringIntoViewDistanceX(Private),BringIntoViewDistanceY(Private)
FE.Resources: modifier=Public dpMod=Private handlePublic=False idl=True
dp public=1398 nonpublic=366 inherited=77
MUX public classes=843 interfaces=113 valuetypes=16 props=2482 events=265 methods=1016 attached=136 routedEvents=83
MUX enums=204 values=1334
overloaded: Frame.Navigate,ScrollContentPresenter.MouseWheelUp,...
name collisions across member kinds: ScrollViewer.HorizontalScrollBarVisibility,ScrollViewer.VerticalScrollBarVisibility,...
```
`[VERIFIED: probe run this session, scratchpad xomprobe; OM fields read from OM/*.cs at 14364e6c]`

**OM fields to serialise** (all read in `OM/*.cs` this session):
- `ClassDefinition`: `FullName`, `BaseClass`, `IsAbstract`, `IsSealed`, `IsStatic`, `IsInterface`, `IsActivatable`, `IsValueType`, `Modifier`, `IsPrivateProjection`, `Properties`, `DependencyProperties`, `DeclaredAttachedProperties`, `Events`, `Methods`, `TemplateParts`
- `DependencyPropertyDefinition`: `Name`, `PropertyType.Type.FullName`, `IsReadOnly`, `Modifier`, `DependencyPropertyModifier`, `IsHandlePublic`, `XamlPropertyFlags.IsValueInherited`, `IsValueCreatedOnDemand`, `AffectsMeasure`/`AffectsArrange`
- `AttachedPropertyDefinition.TargetType`
- `EventDefinition.IsRouted`, `EventArgsType`
- `MethodDefinition.OverloadName`, `IsDefaultOverload`, `IsVirtual`, `IsStatic`
- `EnumDefinition.Values` with `EnumValueDefinition.Value`

Keep `TemplateParts`. Phase 4 (TMPL-02) needs it, and it costs nothing now.

### Pattern 2: Const tables with base chaining (OBJM-01)

Generated, in `uno-meta`:
```rust
// @generated by tools/api-gen — shape illustrative; field names are the planner's choice
pub struct TypeInfo { pub id: u32, pub name: &'static str, pub base: u32, pub flags: TypeFlags,
                      pub props: &'static [PropInfo], pub vtable: Option<&'static ClassVTable> }
pub static TYPES: &[TypeInfo] = &[ /* sorted by id */ ];
pub static TYPES_BY_NAME: &[(&str, u32)] = &[ /* sorted by name, binary_search */ ];
```
Activation by name is `TYPES_BY_NAME` lookup, then `vtable.create`. Types without an implementation in this phase have `vtable: None`, and activating one returns a status error (`UNO_ERR_NOT_ACTIVATABLE`), never a panic. This is how "no `todo!()`" and "every type is in the table" coexist. Dynamic types and properties go into a runtime `Vec` above `DYNAMIC_BASE` (ARCHITECTURE §1).

### Pattern 3: WinUI-shaped value resolution (OBJM-02/03/05)

WinUI's `EvaluateBaseValue` (`components/DependencyObject/PropertySystem.cpp:1230-1307`, read this session) resolves the base value in this order:

1. **Local**: a modified value whose base source is `BaseValueSourceLocal`; or, with no modifier, the property is not default and not style-set, or it is template-bound.
2. **Style**: `CFrameworkElement::GetValueFromStyle` → `BaseValueSourceStyle`.
3. **Built-in style**: `CControl::GetValueFromBuiltInStyle` → `BaseValueSourceBuiltInStyle`.
4. **Default**: `GetDefaultValue(dp, ...)` → `BaseValueSourceDefault`.

`EvaluateEffectiveValue` (:1313-1353) then applies the modifier: `CModifiedValue::GetEffectiveValue`, where the animated value wins over the base value. Inherited DPs **are not in this chain**. `GetValue` (:810-833) sends `dp->IsInherited() && !dp->IsStorageGroup()` properties to `GetValueInherited` (:858-884). That walks `GetInheritanceParentInternal(...)` up to the first object that `OfTypeByIndex(declaringType)` and `!IsPropertyDefault(dp)`; if none is found, it uses `GetDefaultInheritedPropertyValue`. A style-set ancestor value is therefore inherited, because style-set counts as "not default".

So in the Rust store:
- each entry stores `{ base: Value, base_source: BaseSource, modifier: Option<Box<Modified>>, flags }`;
- `get` = modifier's animated value, else base, else (for inherited) the ancestor walk, else the default;
- `BaseSource` = `Default < BuiltInStyle < Style < Local` (D-07 adds `Inherited` between Default and BuiltInStyle for reporting).

`ReadLocalValue` (:1455-1502) returns null + `isTemplateBound` for template-bound properties, and "no local" when a modifier exists over a non-local base.

Uno's enum, quoted verbatim (`[VERIFIED: X:/src/uno/src/Uno.UI/UI/Xaml/DependencyPropertyValuePrecedences.cs:7-47]`): `Coercion = 0, Animations, Local, Style, BuiltInStyle, Inheritance, DefaultValue`. D-07 drops `Coercion`.

### Pattern 4: Callouts after mutation (Pitfall 6, ADR 0003)

Every `set` computes old/new with fields borrowed per statement, writes, **releases**, and only then invokes: the static metadata callback, the class vtable `on_property_changed`, and the observer list (`RegisterPropertyChangedCallback`). The observer list must survive re-entrant add/remove during iteration: snapshot it, or use a generation counter. SPIKE-06's script (`spikes/s06-reentrancy/src/script.rs`) is the torture test to carry over.

### Pattern 5: Deferred Loaded through the dispatcher (TREE-01)

WinUI facts, read this session:
- `CEventManager::AddRequest` appends the element to `m_pLoadedEventList` when a Loaded handler is added (`core/dll/eventmgr.cpp:440-452`). Its comment: "Loaded events should be fired in the order in which their handlers were added."
- `RaiseLoadedEvent` (:774-830) walks that list in order, nulling each entry first to guard re-entrant removal.
- `RaisePendingLoadedRequests` → `RequestRaiseLoadedEventOnNextTick` (`xcpcore.cpp:8119-8123`). Loaded is therefore **never synchronous with Enter**.
- `CFrameworkElement::LeaveImpl` raises Unloaded before calling `CUIElement::LeaveImpl` on the children, i.e. parent first (`framework.cpp:2433-2443`), through `CEventManager::Raise(...)`, whose `fRaiseSync` defaults to `false` (`eventmgr.h:83-91`). Unloaded is **queued**.

In Rust: Enter/Leave walk synchronously and set `IN_LIVE_TREE`; Loaded and Unloaded go into a per-root queue that `uno-dispatch` drains inside `pump`. With no layout pass in Phase 2, "next tick" means the next pump; Phase 3 inserts layout before it. **Write the ordering test against these rules first.** Uno's ordering differs on some platforms: log it as a deviation if a ported Uno test disagrees.

### Pattern 6: Port-tracking header (TOOL-02)

Mirror Uno's existing convention (`// MUX Reference PropertySystem.cpp, commit fc2f82117`, seen in `Uno.UI/UI/Xaml/DependencyObject.PropertySystem.mux.cs:3`) in a machine-parseable form:
```rust
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/DependencyObject.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/DependencyObject.Store.cs
//! Implements: Microsoft.UI.Xaml.DependencyObject
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs
```
`cargo xtask port-status` then:
1. parses the headers;
2. rejects SHAs other than the pins (D-13) unless `DEVIATIONS.md` has an entry;
3. computes members present for each `Implements:` type against `api/model/uno-api.json`;
4. maps upstream tests to Rust tests by name (`When_Each_Precedence_Set_Then_Highest_Wins` → `when_each_precedence_set_then_highest_wins`);
5. reads each upstream test's disposition from `tracking/upstream-tests/*.json`: `ported`, `awaiting:<phase>:<reason>`, or `n/a:<reason>`;
6. runs or consumes `cargo test` results;
7. writes `tracking/PORTING.json`, and with `--check` fails on drift or regression.

**CI has no WinUI or Uno clones**, so the upstream test inventory must be captured locally into checked-in JSON (Pitfall 8).

### Anti-Patterns to Avoid
- **Reading the WinUI working tree.** It is 1.8-stable. Always go through `git show 14364e6c:` or a `git archive` export.
- **Treating "inherits" as an eager push.** WinUI resolves on read. A push model invalidates differently and breaks the precedence tests' callback order.
- **Treating RequestedTheme as an inherited DP.** It is not one in XamlOM (`inherited=False`, probe output).
- **Emitting Loaded synchronously from Enter.** WinUI defers it and orders it by handler registration.
- **Treating "members present" as "symbol exists".** Phase 1's Pitfall 1 again: count members whose ported tests pass, not members that merely have a body.
- **Merging WinUI's private DP handle filter into property visibility.** `FrameworkElement.Resources`, `.Parent` and `.Triggers` are **public properties** whose DP handles are private (probe). D-03 removes the DP *handle* from the ABI, not the property.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Interpreting XamlOM attributes | A reflection walker over `[PropertyFlags]`, `[Attached]`, `[DependencyPropertyModifier]` | `XamlOM.NewBuilders.ModelFactory.Create` → `OM.OMContext` | WinUI's own semantics, including inheritance between Model and Modules |
| Generational handles | A custom slot or generation scheme | `slotmap` `KeyData::as_ffi()/from_ffi()` | Proven in SPIKE-07; a stale key returns `None` |
| `todo!`/`unimplemented!`/bare `#[ignore]` detection (fast feedback) | A custom lexer | Workspace lints `clippy::todo`, `clippy::unimplemented`, `clippy::ignore_without_reason` = deny (all three exist, verified with `cargo clippy --explain` on 1.100.1) | Leaves only the `waiver:`-prefix check to a text scan |
| C header for the generic surface | Hand-written `uno_generic.h` | `cbindgen` 0.29.4 with the existing `cbindgen.toml` shape | Already the Phase 1 method |
| Pump, timers, cross-thread post | A new queue | `crates/uno-host` `Dispatcher`/`Poster` (SPIKE-04, 5 tests) | Already matches the pump contract |
| Fingerprint | A crypto hash crate | Existing FNV-1a in api-gen | Already tested |
| Default-value table | Hand-typing 2,500 defaults | Rule "zero of the type" + the exception switch in `CDependencyProperty::GetDefaultValue` (302 `case` labels) parsed semi-mechanically, plus a hand list for computed cases | That switch is WinUI's actual source of non-zero defaults |

**Key insight:** WinUI already has a machine-readable model and a generator. The cheapest high-fidelity path reuses its model builder and its default switch, and keeps hand data to the few computed cases.

## Common Pitfalls

### Pitfall 1: Pinned sources versus the checked-out clone
**What goes wrong:** Files are ported or extracted from `winui3/release/1.8-stable` 61382c07 while headers claim `14364e6c`.
**Why:** The local clone's HEAD is 1.8-stable (`git reflog`: checked out 2025-09-09). XamlOM differs between the two commits (`Model/Microsoft.UI.Xaml.cs` +21/-11, `Model/UIElement.cs` +6, 6 files total), and 1,054 core/dxaml files differ.
**How to avoid:** The extractor takes a `--winui-commit 14364e6c` argument and exports with `git -C <clone> archive <sha> src/dxaml/xcp/tools/XCPTypesAutoGen`. Porting agents use `git show 14364e6c:<path>`. The tracker refuses headers whose cited path does not exist at the pin, checked locally against a captured file list.
**Warning signs:** Line numbers in a header that do not match `git show 14364e6c:`. Note that SOURCES.md's citations may have been taken from the working tree.

### Pitfall 2: Uno test project name and test applicability
**What goes wrong:** Plans look for `Uno.UI.Tests` (it does not exist at `2644c82a6f`) or port every test in a file.
**Facts:** Tests live in `X:\src\uno\src\Uno.UI.UnitTests\`. Object-model test files and `[TestMethod]` counts: `DependencyProperty/Given_DependencyProperty.cs` 76, `Given_DependencyPropertyDetailsCollection.cs` 12 (Uno-internal), `Given_DependencyProperty.DataContext.cs` 10, `.Propagation.cs` 19 (mostly binding), `.ManualPropagation.cs` 9, `.TypeDefaultValue.cs` 6, `.DefaultValueProvider.cs` 6, `.AttachedPropagation.cs` 4, `.Weak.cs` 3, `Given_DependencyObject.cs` 6, `Given_DependencyObjectCollection.cs` 3, `Windows_Foundation_Collections/Given_ObservableVector.cs` 7, `Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs` 3, `Windows_UI/Given_Color.cs` 5, `Animations/Given_Duration.cs` 6, `Windows_UI_Xaml_Media/Given_Matrix.cs` 4, `Windows_UI_Xaml/Given_Namescope.cs` 2, `FrameworkElementTests/Given_FindName.cs` 3, `Given_VisualTreeHelper_GetChild.cs` 5, `RoutedEventTests/Given_TappedRoutedEvent.cs` 10 (input, Phase 5).
**How to avoid:** The tracker records a disposition for every upstream test, not only for host-bound ones:
- `ported`
- `awaiting:phase3:host` (D-09)
- `awaiting:phase4:binding` (the `When_*Binding*` and `Propagation` path tests)
- `awaiting:phase6:xaml` (XAML-backed `When_NameScope*`)
- `n/a:uno-only` (coercion: `When_CoerceValueCallback_*`, `DependencyPropertyDetailsCollection`, `LazyDictionaries`, with WinUI having no `CoerceValueCallback`)

**Warning signs:** Large counts of `n/a` without a reason, or tests ported as no-ops.

### Pitfall 3: Inheritance that is not plain DP inheritance
**What goes wrong:** SC-1 ("inheritance of DataContext, FlowDirection, font properties and RequestedTheme") is implemented as one mechanism.
**Facts:** XamlOM marks 77 DPs `IsValueInherited`, including `FrameworkElement.DataContext`, `FlowDirection`, `Language`, `Control.FontSize/FontFamily/FontWeight/...`, `TextBlock.*`, `TextElement.*`, `ContentPresenter.*`, `IconElement.Foreground` and `UIElement.AllowDrop` (probe). Control.FontSize and TextBlock.FontSize are **different DPs** that inherit into each other through the TextFormatting storage group (`core/text/common/TextFormatting.cpp`, `InheritedProperties.cpp`, `EnsureTextFormatting` in `depends.cpp`). `GetValueInherited` matches only the same declaring type. `FrameworkElement.RequestedTheme` is **not** inherited (`inherited=False`); theme spreads through `components/DependencyObject/Theming.cpp` and `m_theme` (see `UpdateEffectiveValue` calling `NotifyPropertyValueOfThemeChange`, PropertySystem.cpp:1897-1900).
**How to avoid:** Three mechanisms, three test groups:
- same-DP lazy walk (DataContext, FlowDirection);
- a text-property group keyed by a "text property family" ID shared across owner types;
- a theme walk that sets the effective theme on Enter and on `RequestedTheme` change.

### Pitfall 4: Default values are a switch, not data
**What goes wrong:** Defaults are taken from docs, or every property gets an explicit default.
**Facts:** `CDependencyProperty::GetDefaultValue` (`components/DependencyObject/DependencyProperty.cpp:71+`) handles custom DPs first, then inherited-attached (`InheritedProperties::GetDefaultValue`), then inherited (`GetDefaultInheritedPropertyValue`). Its comment reads "Native objects almost always have default values of 0", followed by a `switch` of 302 `case KnownPropertyIndex::` labels. Some are peer-provided (`GetDefaultValueFromPeer` → the `dxaml/lib/*_Partial.cpp` overrides: RangeBase, DatePicker, CalendarView, ToggleSwitch, Hub). Some read theme resources or runtime feature flags (ListViewItemPresenter). Example: `UIElement_Opacity` → `SetFloat(1.0f)`.
**How to avoid:** `api/sources/defaults.json` = mechanical extraction of simple `case` groups → literal, with a `source` file:line on each entry; a `computed` list for the rest (deferred until the owning control's phase); the zero-of-type rule otherwise. The D-04 Uno check is a report (agree / disagree / unchecked), not a gate.
**Open:** the Uno-side extraction method (Open Question 2).

### Pitfall 5: Member-key collisions and overloads break `api-gen validate`
**What goes wrong:** The first full extraction fails with `duplicate member`.
**Facts:** ScrollViewer has an instance DP and an attached property with the same name for 12 members (`HorizontalScrollBarVisibility`, `IsZoomChainingEnabled`, …), which is one DP in WinUI. Overloaded methods exist (`Frame.Navigate`, `ScrollContentPresenter.MouseWheelUp`, …) and carry `OverloadName`.
**How to avoid:** Merge a same-named DP and attached property into one member with the `attached` flag. Key overloads as `Type.OverloadName`, with the default overload keeping the plain name; the existing `Control.ApplyTemplate`-style keys stay unchanged. Re-run against the existing lock and confirm `UIElement`=1 and `UIElement.Opacity`=1 survive (D-05).

### Pitfall 6: Recursive drop of a 10k-node tree
**What goes wrong:** The SC-3 test ("dropping a 10k-node tree returns counters to zero") stack-overflows on a deep chain, because each node's `Drop` releases its children recursively. Windows test threads have small stacks.
**How to avoid:** Iterative release in the refcount module: drop pushes children onto a local worklist. Test both a 10k-wide tree and a 10k-deep chain, under Miri for the refcount module (Miri is slow, so use a smaller N there).

### Pitfall 7: Handler ownership cycles
**What goes wrong:** An element's handler context holds a strong ref to the element (or an ancestor), so the refcount never reaches zero and the 10k test leaks.
**How to avoid:** Handlers are `extern "C" fn(ctx, sender, args)` plus a ctx `Value`. Document that ctx holds weak refs (add a `Weak` Value kind, or keep ctx foreign/opaque). Add a test that a handler referencing its own element still drops (WinUI uses `ReferenceTrackerManager`, `components/lifetime`; full parity is milestone two per ADR 0003).

### Pitfall 8: CI cannot see upstream repos
**What goes wrong:** Tracker checks that resolve upstream paths, or count upstream tests live, pass locally and fail in CI (CI has only this repo).
**How to avoid:** `cargo xtask port-status --capture` (local only) writes `tracking/upstream-tests/<file>.json` (test names, blob SHA). `--check` (CI) validates only against checked-in data.

### Pitfall 9: Phase 1 ABI and generator gaps
- `uno_generic.h` is outside `api-gen check` (s08 README "Not covered"). Add a CI step that runs cbindgen over `uno-capi` and diffs.
- **CI runs neither `api-gen check` nor the s08 tests** (`ci.yml` runs only `cargo test --workspace` on the root workspace, which excludes `tools/api-gen` and `spikes`). Once api-gen joins the workspace its tests run; `check` still needs its own step.
- **Status-code inconsistency:**
  - s08: `UNO_OK 0`, `UNO_ERR_UNKNOWN_TYPE -1`, `UNO_ERR_UNKNOWN_PROPERTY -2`, `UNO_ERR_BUFFER_TOO_SMALL -3`, `UNO_ERR_NULL_POINTER -4` `[VERIFIED: bindings/c/uno_generic.h:9-17]`.
  - s07: `OK = 0`, `STALE_HANDLE = 1`, `PANIC = 2` `[VERIFIED: spikes/s07-lifetime/src/lib.rs:25-27]`.

  ARCHITECTURE §7.2 says negative errors. Unify in `uno-capi`: add stale-handle, panic, wrong-thread, type-mismatch and not-activatable as new negative codes; keep the existing four values.
- `VALUE_KINDS` today are `("f64", 1) ("f32", 2) ("i32", 3) ("i64", 4) ("bool", 5) ("string", 6) ("object", 7)` and `VALUE_KIND_NAMED: i32 = 8` `[VERIFIED: tools/api-gen/src/lib.rs:22-31]`. Struct, enum, foreign and handle kinds must be added after 8; never renumber.
- `Flag` has only `Attached, ReadOnly, Inherits` `[VERIFIED: tools/api-gen/src/lib.rs:66-70]`. Add a DP-handle visibility flag and the measure/arrange flags.
- `IdLock` has `deny_unknown_fields`. Adding fields is a format change: bump `FORMAT` (`"uno-api/1"`, lib.rs:14) and keep old lock files readable.
- `tests/c/header_smoke.c` is compile-only; s08 README cites `C:/Program Files/LLVM/bin/clang`, but clang 23.1.7 is at `C:\Users\SteveBilogan\LLVM\LLVM\bin` on user `PATH` (TOOLCHAIN.md:25). Use `clang` from `PATH`.

### Pitfall 10: Size budget versus full metadata tables
**What goes wrong:** `apps/hello` starts linking `uno-meta`, and `cargo xtask size` fails.
**Facts:** Budget windows `max_bytes = 174080` (measured 108544), linux `max_bytes = 347448` (measured 281912), `allow_growth_bytes = 65536` `[VERIFIED: size-budget.toml:5-13]`. The MUX surface is 843 classes, 2,482 properties, 1,016 methods, 265 events and 204 enums (probe). Names alone are tens of KB.
**How to avoid:** Decide explicitly in 02-02/02-04. Either (a) `hello` does not link the object model in Phase 2, or (b) member-name strings sit behind a `names` feature, with IDs only by default, and the budget change is recorded per size-budget.toml's rule ("Raising a value needs a recorded reason"). Tables are data: never per-type init code.

### Pitfall 11: Workspace folding
`Cargo.toml` excludes the whole `crates` directory, and each Phase 1 crate has its own `[workspace]` and `Cargo.lock`. Folding requires removing each crate's `[workspace]` table and narrowing `exclude` to the crates that stay standalone (`uno-skia-sys` until Phase 3). `spikes/s04-winit-pump` depends on `crates/uno-host` by path; that keeps working when uno-host joins the root workspace, but rebuild s04 to confirm. Prune by reference: s06/s07/s08 are referenced only by docs (ADR/README links), so pruning their crates is allowed once the code has graduated. Keep their READMEs and evidence (ADR 0003 links to them).

## Code Examples

### Extractor core (C#, from this session's working probe)
```csharp
// Source: probe run this session; API per XamlGen/programparameters.cs:117-131 at 14364e6c
var asms = new[]{"XamlOM.Instant","XamlOM.ExCore.Instant","XamlOM.AutoSuggestBox.Instant","XamlOM.Controls.Instant"}
    .Select(n => Assembly.LoadFrom(Path.Combine(AppContext.BaseDirectory, n + ".dll"))).ToList();
OM.OMContext ctx = XamlOM.NewBuilders.ModelFactory.Create(asms);
foreach (var ns in ctx.Namespaces)
  foreach (var c in ns.Classes.Where(c => c.Modifier == OM.Modifier.Public && !c.IsPrivateProjection))
    foreach (var dp in c.DependencyProperties)
      // dp.Name, dp.PropertyType.Type?.FullName, dp.IsReadOnly, dp.DependencyPropertyModifier,
      // dp.IsHandlePublic, dp.XamlPropertyFlags.IsValueInherited
      ;
// Note: FullName is not unique across generic instantiations (Windows.Foundation.IAsyncOperation) — group by FullName.
```

### SDK-style project for a pinned XamlOM project (verified shape)
```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net11.0</TargetFramework><AssemblyName>XamlOM.Instant</AssemblyName>
    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>
    <GenerateAssemblyInfo>false</GenerateAssemblyInfo><GenerateTargetFrameworkAttribute>false</GenerateTargetFrameworkAttribute>
    <Nullable>disable</Nullable><ImplicitUsings>disable</ImplicitUsings>
    <NoWarn>$(NoWarn);CS0067;CS0628;CS0618;CS0108;CS0114</NoWarn>
  </PropertyGroup>
  <!-- Compile items = the <CompileFiles Include=...> list of XamlOM/XamlOM.Sources.targets, rooted at the export dir -->
  <ItemGroup><ProjectReference Include="../OM/OM.csproj" /></ItemGroup>
</Project>
```
The probe used `net10.0`. `net11.0` (the `tools/oracles` convention) is `[ASSUMED]` to behave the same.

### Store skeleton (illustrative; names are the planner's)
```rust
// Port of winui@14364e6c components/DependencyObject/PropertySystem.cpp EvaluateBaseValue/EvaluateEffectiveValue
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BaseSource { Default, Inherited, BuiltInStyle, Style, Local }   // D-07; reporting order
pub struct Entry { base: Value, source: BaseSource, animated: Option<Value>, template_bound: bool }
// get(): animated.or(base if source > Inherited).or_else(|| inherited_walk()).unwrap_or(default)
// set(): mutate entry in its own statement → compute old/new effective → drop borrows → callouts
```

### Stub gate (xtask) — only what clippy cannot do
```rust
// Reject `#[ignore` unless followed by ` = "waiver: ` and a link; clippy::todo/unimplemented/ignore_without_reason
// cover the rest at lint level. Scan all *.rs under crates/ tools/ apps/ tests/ (not target/, not spikes/).
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Uno `DependencyObjectStore` class | Store merged into `DependencyObject.*.cs` partials (`DependencyObject.Store.cs` 2,518 lines, `DependencyObject.PropertySystem.mux.cs` 340 lines) | before `2644c82a6f` (comment at `Uno.UI/UI/Xaml/DependencyObject.cs:17-21`) | Headers must cite the new file names, not `DependencyObjectStore.cs` |
| SPIKE-08 hand-typed `types.json` (21 types) | XamlOM extraction (843 public MUX classes) | this phase | IDs for the 21 stay; the rest append in name order |

**Deprecated/outdated:**
- s08 README clang path (`C:/Program Files/LLVM/bin/clang`): wrong on this machine.

## Runtime State Inventory

Phase 2 has a migration aspect (spike crates graduate, generator output paths move, `types.json` is replaced).

| Category | Items Found | Action Required |
|----------|-------------|-----------------|
| Stored data | `api/model/ids.lock` (21 types, members up to `Grid.Row`=47 and beyond) and `uno-api.json` (fingerprint `b1df5df04d3acca8` per s08 README) | Code edit only. Re-generate with the extractor and confirm no `ID CHANGE REFUSED`; removed names become tombstones automatically |
| Live service config | None. No external services; GitHub Actions config is in git (`.github/workflows/ci.yml`) | Add jobs in git |
| OS-registered state | None. Verified: no scheduled tasks or services in this project | None |
| Secrets/env vars | `LIBCLANG_PATH` (user env, bindgen) and clang on user `PATH`; no secrets | None; CI ubuntu uses system `cc`/`clang` |
| Build artifacts | `tools/api-gen/target`, `crates/uno-host/target`, `spikes/*/target` (per-crate targets from standalone workspaces) | Leave them or `cargo clean`; after folding, builds go to root `target/`. Delete `spikes/s08-api-model/src/api_tables.rs` once output moves (D-12) |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | The extractor builds under `net11.0` exactly as the probe did under `net10.0` | Code Examples | Low; fall back to `net10.0` (SDK 10.0.303 installed) |
| A2 | Uno default values can be read for the D-04 check by reflecting over a Uno build (e.g. `DependencyProperty.GetMetadata(type).DefaultValue`) without platform init | Pitfall 4 / Open Q2 | Medium; fallback is a source scan of `Register(...)`/`[GeneratedDependencyProperty]`, which misses computed defaults |
| A3 | WinUI's XAML diagnostics `BaseValueSource` numeric values are irrelevant to the Rust enum | Pattern 3 | Low; values are not part of the ABI in Phase 2 |
| A4 | A sorted const slice is fast enough for name-to-type lookup at Phase 2 scale (≈1,000 names) | Standard Stack | Low |
| A5 | Uno's Loaded/Unloaded ordering differs from WinUI's on some paths | Pattern 5 | Low; any disagreement surfaces as a deviation entry when tests are ported |

## Open Questions (RESOLVED)

All four were resolved during planning (2026-12-15). Each item keeps the original analysis and records the resolution and the plan that carries it.

1. **Which types get Rust implementations in Phase 2 (vtables) versus table-only?**
   - Known: SC needs DependencyObject, UIElement, FrameworkElement, Control/ContentControl/UserControl (name scopes), Panel-ish containers (trees), collections, DispatcherTimer.
   - Recommendation: the tracker's `Implements:` list defines it; everything else is table-only and returns a status error on activation.
   - **RESOLVED:** Phase 2 implements UIElement, FrameworkElement, Panel, Canvas, Control, ContentControl, UserControl, TextBlock (object model only), SolidColorBrush and the collections; every other type is table-only and `activate` returns `ActivationError::NotActivatable` (unknown names `UnknownType`), never a panic. Landed in 02-12 (`crates/uno-element/src/activation.rs`, truths), with 02-09 (SolidColorBrush) and 02-11 (collections); members present per `Implements:` type are reported by the 02-01 port tracker.
2. **How to read Uno defaults (D-04 check)?**
   - Known: Uno uses `DependencyProperty.Register(..., new FrameworkPropertyMetadata(DoubleBoxes.One))` (1,884 `Register` calls) plus 203 `[GeneratedDependencyProperty]` attributes, with constants and default-value methods.
   - Original recommendation: a 30-minute spike in 02-02. Try reflection over the cached `Uno.WinUI` package (versions 7.1/7.2-dev are in `~/.nuget/packages`; record the version mismatch to `2644c82a6f` as a deviation). If static constructors need a platform, fall back to a Roslyn syntax scan (`Microsoft.CodeAnalysis.CSharp` is in the local NuGet cache; a tool-only dependency under D-15).
   - **RESOLVED:** neither reflection nor Roslyn. 02-08 checks Uno by a text scan of Uno's sources at the pinned `2644c82a6f` (`git archive` into `.cache/uno-2644c82a6f/`), because the cached `Uno.WinUI` packages (7.1/7.2-dev) do not match the pin and reflection needs platform init; no package is added. Expressions the scan cannot evaluate are reported `unchecked` with the reason. The check is a report (`api/sources/defaults-check.md`) with disagreements logged in `tracking/deviations/02-08-default-values.md`, not a gate (Pitfall 4).
3. **Where does "TemplatedParent" precedence live (D-07)?**
   - Known: WinUI stores template bindings as local-level with a template-bound bit (`IsPropertyTemplateBound`, `ShouldTemplateBindingBeStopped` in ModifiedValue.h).
   - Recommendation: add the bit and the `ReadLocalValue` behaviour now; actual TemplateBinding arrives in Phase 4.
   - **RESOLVED:** as recommended. 02-10 stores the template-bound flag on the property entry (`crates/uno-props/src/modified_value.rs`, `property_system.rs`), treats template-bound values at the Local level of `EvaluateBaseValue`, and `read_local_value` returns `LocalValue::TemplateBound`; TemplateBinding itself is Phase 4.
4. **Does `apps/hello` link the object model in Phase 2?** See Pitfall 10. The owner should confirm if the budget must move.
   - **RESOLVED:** no (Pitfall 10, option a). `apps/hello` does not depend on the object-model crates in Phase 2, so `cargo xtask size` stays unchanged and no budget moves. Recorded as a truth in 02-01 and checked again in 02-06 (`cargo xtask size` equals the 02-01 value); revisit in Phase 3 when hello draws, under size-budget.toml's rule.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| Rust stable | all crates | ✓ (`~/.cargo/bin`, not on Git Bash PATH by default) | 1.100.1 | — |
| Rust nightly + Miri | refcount Miri job | ✓ | nightly-2026-11-07, `miri` + `rust-src` installed | — |
| cbindgen | `uno_generic.h` / capi header | ✓ | 0.29.4 | — |
| clang | C harness | ✓ (user PATH, `C:\Users\SteveBilogan\LLVM\LLVM\bin`) | 23.1.7 | CI ubuntu `cc` |
| .NET SDK | XamlOM extractor | ✓ | 11.0.101 (global.json), 10.0.303 | net10.0 TFM |
| WinUI clone | extractor, porting | ✓ but **HEAD is 1.8-stable** | 14364e6c reachable (ancestor) | `git archive 14364e6c` |
| Uno clone | porting, tests | ✓ | 2644c82a6f | — |
| FerroUI clone | method reference | ✗ (`X:\src\FerroUI` absent) | — | Design from ARCHITECTURE/HANDOFF notes; no plan may depend on it |

**Missing dependencies with no fallback:** none.
**Missing with fallback:** FerroUI (method only).

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `#[test]` (cargo test), Miri for the refcount module, C harness (clang/cc) |
| Config file | root `Cargo.toml` workspace; `.github/workflows/ci.yml` |
| Quick run command | `cargo test -p <crate>` |
| Full suite command | `cargo test --workspace && cargo xtask stub-gate && cargo xtask port-status --check && cargo run -p api-gen -- check && cargo xtask capi-header-check` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| TOOL-01/02 | Gate rejects `todo!`, `unimplemented!`, non-waiver `#[ignore]`; tracker check | unit + CI | `cargo test -p xtask && cargo xtask stub-gate` | ❌ Wave 0 |
| ABI-01 | Extractor → model; IDs preserved; fingerprint; drift | unit | `cargo test -p api-gen` (9 existing + new) | partial (`tools/api-gen/tests/model.rs`) |
| OBJM-06 | Converters (Thickness "1,2", GridLength, brush, geometry, Duration, KeyTime, Matrix, Color) | unit (ported Given_GridLength, Given_Color, Given_Duration, Given_Matrix) | `cargo test -p uno-base converters` | ❌ |
| OBJM-01 | Create by name from static tables | unit | `cargo test -p uno-meta` | ❌ |
| OBJM-02/03 | Precedence matrix + callback order | unit (ported `When_Each_Precedence_Set_Then_Highest_Wins` et al.) | `cargo test -p uno-props precedence` | ❌ |
| OBJM-04/05 | Attached + inherited (DataContext, FlowDirection, fonts cross-DP, theme walk) | unit | `cargo test -p uno-element inheritance` | ❌ |
| OBJM-07/08 | Observable vector notifications; post/timer only inside pump on fake clock | unit | `cargo test -p uno-dispatch -p uno-props` | uno-host has 5 tests |
| OBJM-09 | 10k wide + 10k deep drop → live count 0; handler self-ref drops | unit + Miri | `cargo test -p uno-base lifetime` / `cargo +nightly-2026-11-07 miri test -p uno-base` | ❌ |
| TREE-01 | Enter/Leave sync; Loaded deferred in handler order; Unloaded queued pre-order | unit | `cargo test -p uno-element loaded_order` | ❌ |
| TREE-02 | FindName per template / UserControl scope | unit | `cargo test -p uno-element namescope` | ❌ |
| TREE-03 | Bubble, Handled, handledEventsToo, OriginalSource | unit | `cargo test -p uno-element routed` | ❌ |
| ABI-01/03 | C harness: create, set/get by ID, Foreign custom DP, change callback, stale handle | integration (C) | `cc tests/c/capi_harness.c -Ibindings/c target/debug/libuno_capi.a -lpthread -ldl -lm && ./a.out` (ubuntu CI) | ❌ (`header_smoke.c` is compile-only) |

### Sampling Rate
- **Per task commit:** `cargo test -p <touched crate>` + `cargo xtask stub-gate`
- **Per wave merge:** full suite command
- **Phase gate:** full suite + Miri job + C harness + size budget green before `/gsd-verify-work`

### Wave 0 Gaps
- [ ] `tools/xtask` stub-gate + port-status (02-01 lands before any ported file)
- [ ] Root `Cargo.toml` `[workspace.lints.clippy]` `todo`/`unimplemented`/`ignore_without_reason` = "deny"; CI step `cargo clippy --workspace --all-targets -- -D warnings` (CI runs no clippy today)
- [ ] CI jobs: `api-gen check`, capi header diff, Miri (nightly pin + `miri` component), C harness (ubuntu)
- [ ] `tracking/DEVIATIONS.md` and `tracking/upstream-tests/` captured inventories

## Security Domain

### Applicable ASVS Categories

| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | no | — |
| V5 Input Validation | yes (C ABI inputs) | Validate every handle (generation), ID (range plus owner type), pointer (null), length, UTF-8 (`str::from_utf8`), and Value tag against the property kind; return a status, never panic |
| V6 Cryptography | no | FNV-1a is a fingerprint, not security |
| V14 Configuration / supply chain | yes | `=`-pinned crates (D-06), Cargo.lock committed, tools-only deps kept out of core crates |

### Known Threat Patterns for a Rust C-ABI core

| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Use-after-free via stale handle | Tampering/EoP | `slotmap` generational handles → `STALE_HANDLE` status (SPIKE-07) |
| Panic unwinding into C | DoS | `catch_unwind` at every export → `PANIC` status; `dist` profile aborts |
| Type confusion via wrong `UnoValue` tag | Tampering | Check the tag against the property's value kind → `TYPE_MISMATCH` |
| Re-entrant callback mutating while borrowed | DoS (panic) | No borrow across callouts (ADR 0003); re-entrancy torture test |
| Foreign `release` called twice or off-thread | Tampering | Release only on UI-thread drop, take-once (`Cell::take`), queued cross-thread releases (`uno_post_release`) |
| Cross-thread call into a `!Send` core | Tampering | Thread-ID check at entry → `WRONG_THREAD` status (ARCHITECTURE §7.2) |
| `unsafe` refcount bugs | EoP | `unsafe` confined to one module, Miri in CI |

## Sources

### Primary (HIGH confidence)
- WinUI `14364e6c` (read via `git show`/`git archive` this session):
  - `components/DependencyObject/PropertySystem.cpp` (:810-933, :1230-1353, :1455-1536, :1831-1943, :2794-2830)
  - `core/inc/ModifiedValue.h`
  - `components/DependencyObject/DependencyProperty.cpp:60-180`
  - `core/dll/eventmgr.cpp` (:425-460, :682-830, :840-900)
  - `core/inc/eventmgr.h:83-91`
  - `core/core/elements/framework.cpp:2395-2450`
  - `core/dll/VisualTree.cpp:470-505`
  - `core/core/elements/uielement.cpp:1251-1625` (structure)
  - `core/inc/InheritedProperties.h`
  - `tools/XCPTypesAutoGen/{XamlGen/Program.cs, XamlGen/programparameters.cs, XamlOM/XamlOM.Sources.targets, RunCodeGen/xamlgen.runcodegen.proj, OM/*.cs}`
- XamlOM probe (this session): compiled and executed `ModelFactory.Create`; output pasted above.
- Uno `2644c82a6f`: `DependencyPropertyValuePrecedences.cs:7-47`, `DependencyObject.cs:1-40`, `Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs:435-466`, test inventories via `git ls-files`/grep.
- This repo: `tools/api-gen/src/lib.rs`, `spikes/s07-lifetime/src/lib.rs`, `spikes/s06-reentrancy/src/rc.rs`, `crates/uno-host/src/lib.rs`, `spikes/s08-api-model/{README.md,src/lib.rs,cbindgen.toml}`, `bindings/c/*`, `tests/c/header_smoke.c`, `size-budget.toml`, `Cargo.toml`, `.github/workflows/ci.yml`, `docs/adr/0003-object-storage.md`, `.planning/research/ARCHITECTURE.md` §1/§2/§3/§7.
- Tooling probes: `cargo clippy --explain {todo,unimplemented,ignore_without_reason}`; `cbindgen --version`; `rustup component list` (miri); package-legitimacy seam.

### Secondary (MEDIUM confidence)
- `.planning/research/PITFALLS.md` Pitfalls 1, 6, 13, 14.

### Tertiary (LOW confidence)
- None used for decisions.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH. D-06 is locked; registry checks are OK.
- Extractor feasibility: HIGH. Compiled and run this session.
- Object-model mechanics: HIGH for what was read (precedence, inheritance walk, Loaded/Unloaded). MEDIUM for callback ordering, which still needs a line-by-line read of `OnPropertySetImpl` (:1986-2130) and DXaml `DependencyObject.cpp` during 02-05.
- Tracker/ABI design: MEDIUM. These are recommendations within Claude's discretion.

**Research date:** 2026-12-15
**Valid until:** 2027-01-15 (pins are fixed; the tooling is stable)

---
phase: 02-object-model-and-api-model
plan: "06"
subsystem: api-model
tags: [xamlom, extractor, api-gen, idl-check, overrides, defaults, ids-lock, port-status, csharp-tool]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02"
    provides: api-gen source schema (xamlom.json xor types.json, overrides.json, defaults.json), DP/attached merge, overload keys, generated tables in uno-meta
  - phase: 02-object-model-and-api-model
    plan: "03"
    provides: Wave 2 uno-types files carrying `Implements:` headers
  - phase: 02-object-model-and-api-model
    plan: "05"
    provides: Wave 2 uno-dispatch files carrying `Implements:` headers

provides:
  - tools/xamlom-extract (C# net11.0 tool + run.ps1): pinned git-archive export of winui@14364e6c, SDK-style wrappers over WinUI's own *.Sources.targets, ModelFactory.Create -> api-gen source schema
  - api/sources/xamlom.json (946 types, deterministic; generated) and api/sources/idl-check.md (counts + 59 excluded internal types)
  - api/sources/overrides.json (4 reasoned hand patches) and api/sources/defaults.json (118 SPIKE-08 hand defaults, source "spike-08 hand (unchecked)")
  - regenerated api/model/uno-api.json, api/model/ids.lock, bindings/c/uno.h, crates/uno-meta/src/generated.rs with every existing ID kept (UIElement=1, Opacity=1)
  - tools/xtask port_status UNKNOWN_TYPE_IS_ERROR = true

affects: [02-07, 02-08, 02-09, 02-11, 02-12, 02-13, 02-14, 02-15, 02-16]

actuals:
  tokens: 1143862   # chars/4 over the realized diff (4,575,449 chars; ~98% is generated output: xamlom.json, uno-api.json, generated.rs, uno.h, ids.lock; hand-written code/tests/docs = 70,678 chars ~ 17,670 tokens)
  tasks: 3
  commits: 3        # measured: git rev-list --count 03f2e49c831e8886ad596564d8049f5cb0c723e7..3218d7ed183c3ba87d1825d39c7dd3e57843f411
  plan_head_before: 03f2e49c831e8886ad596564d8049f5cb0c723e7
  plan_head_after: 3218d7ed183c3ba87d1825d39c7dd3e57843f411

tech-stack:
  added: []
  patterns:
    - "XamlOM extraction = WinUI's own ModelFactory.Create(asms) serialised; never reflection over XamlOM attributes"
    - "Pinned WinUI reads go through git archive <sha> into .cache/xamlom-<sha>/ (zip + System.IO.Compression; never the 1.8 working tree)"
    - "IDL check: declarations contracted to PrivateApiContract are internal; a full-name reference anywhere in the public IDL counts as present (external-IDL interfaces like Automation.Provider.IInvokeProvider, and Microsoft.UI.Dispatching.DispatcherQueue)"
    - "Interface-copied members (MemberDefinition.InterfaceMember != null) are skipped on classes; the interface is its own model type"
    - "Overload mapping: projected name -> name for the group, unique IDL method name -> overload_name on non-default overloads"

key-files:
  created:
    - tools/xamlom-extract/Program.cs
    - tools/xamlom-extract/run.ps1
    - tools/xamlom-extract/README.md
    - tools/xamlom-extract/XamlomExtract.csproj
    - tools/xamlom-extract/upstream/Directory.Build.props
    - tools/xamlom-extract/upstream/OM/OM.csproj
    - tools/xamlom-extract/upstream/XamlOM/XamlOM.csproj
    - tools/xamlom-extract/upstream/XamlOM.ExCore/XamlOM.ExCore.csproj
    - tools/xamlom-extract/upstream/XamlOM.AutoSuggestBox/XamlOM.AutoSuggestBox.csproj
    - tools/xamlom-extract/upstream/XamlOM.Controls/XamlOM.Controls.csproj
    - api/sources/xamlom.json
    - api/sources/idl-check.md
    - api/sources/overrides.json
    - api/sources/defaults.json
  modified:
    - tools/xtask/src/port_status.rs
    - tools/api-gen/tests/model.rs
    - api/model/uno-api.json
    - api/model/ids.lock
    - bindings/c/uno.h
    - crates/uno-meta/src/generated.rs
  deleted:
    - api/sources/types.json

key-decisions:
  - "Public XamlOM class count for Microsoft.UI.Xaml* (the RESEARCH probe's 843 measure: ns.Classes entries, class+interface+struct) = 843 at 14364e6c, reported in idl-check.md; after IDL filtering (59 excluded) and grouping generic instantiations (788 unique pre-filter) the model holds 635 classes (634 Microsoft.UI.Xaml* + DispatcherQueue), 79 interfaces, 33 structs (16 Xaml + 17 closure), 199 enums (183 Xaml public + 16 closure), 2340 properties (128 attached), 237 events (80 routed), 613 methods (+124 overridables), 31 template parts"
  - "Tombstones created: 0 (every name in the SPIKE-08 lock is still in the model; UIElement=1, UIElement.Opacity=1 kept)"
  - "Pitfall 10 decision: option (a) - apps/hello does NOT link uno-meta in Phase 2; cargo xtask size stays actual=108544 (unchanged from 02-01, delta=-65536); revisit in Phase 3 when hello draws, any budget change recorded per size-budget.toml's rule"
  - "IDL check counts full-name references in the public IDL as present: public WinRT interfaces defined in external IDLs (Automation.Provider.IInvokeProvider, ITextProvider2...) and Microsoft.UI.Dispatching.DispatcherQueue (referenced at coretypes.idl:1662) are public, not internal"
  - "Microsoft.UI.Dispatching.DispatcherQueueTimer, Microsoft.UI.Colors and Windows.Foundation.Uri are added via overrides.json add_type; Setter.Property is patched from the internal DependencyPropertyProxy to Microsoft.UI.Xaml.DependencyProperty (coretypes.idl:2632)"
  - "defaults.json carries SPIKE-08's 118 defaults with source 'spike-08 hand (unchecked)' (D-04: replaced by 02-08); Control.FontWeight's 'Normal' becomes '400' (FontWeight is a one-field struct {Weight})"

patterns-established:
  - "Generated api sources: xamlom.json + idl-check.md are rewritten by tools/xamlom-extract/run.ps1; hand corrections live only in overrides.json with a reason"
  - "Struct fields = public non-static, non-helper, non-content properties; structs carry no methods (XamlOM puts helper methods on the struct, the IDL exposes them via *Helper runtimeclasses)"
  - "Deterministic JSON: LF newlines, WriteIndented, SnakeCaseLower, ordinal sorting of types and members"

requirements-completed: [ABI-01]

coverage:
  - id: D1
    description: "XamlOM extractor builds the pinned 14364e6c sources, runs ModelFactory.Create and writes xamlom.json deterministically in the api-gen source schema"
    requirement: ABI-01
    verification:
      - kind: other
        ref: "pwsh -NoProfile -File tools/xamlom-extract/run.ps1 (twice, sha1sum identical); git diff --exit-code HEAD -- api/sources/xamlom.json; cargo run -p api-gen -- check"
        status: pass
      - kind: unit
        ref: "tools/api-gen/tests/model.rs#extracted_model_holds_the_xamlom_public_surface"
        status: pass
    human_judgment: false
  - id: D2
    description: "Model is WinUI's public surface at the pin (D-03): public classes/interfaces/structs/enums of Microsoft.UI.Xaml* + Microsoft.UI.Dispatching, struct/enum closure, private DP handles kept without dp_handle_public, IDL-absent types excluded and listed; all SPIKE-08 IDs kept (D-05)"
    requirement: ABI-01
    verification:
      - kind: other
        ref: "api/sources/idl-check.md reports public XamlOM class count 843 (range 838-848), 59 excluded; api/sources/overrides.json 4 patches each with a reason; api/sources/defaults.json has UIElement.Opacity with 'spike-08 hand (unchecked)'; uno-api.json has ScrollViewer.HorizontalScrollBarVisibility once flagged attached"
        status: pass
      - kind: other
        ref: "git diff df0257b -- api/model/ids.lock: 0 IDs removed/renumbered (semantic name->id check: all 21 old types and every old member unchanged, tombstones=0); UNO_TYPE_UIELEMENT 1u and UNO_PROP_UIELEMENT_OPACITY 1u in bindings/c/uno.h"
        status: pass
    human_judgment: false
  - id: D3
    description: "Port tracker fails on an Implements: type not in the model; all Wave 2 Implements: types resolve; size budget unchanged"
    requirement: ABI-01
    verification:
      - kind: unit
        ref: "cargo test -p xtask (33 passed, incl. unknown_type_fails_check)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check -> exit 0, 0 'not in model' lines; cargo xtask size -> actual=108544 max=174080; cargo tree -p hello -> no uno-meta"
        status: pass
    human_judgment: false

duration: 26 min
started: 2026-12-16T05:06:00Z
completed: 2026-12-16T05:32:00Z
commits: 3
plan_head_before: 03f2e49c831e8886ad596564d8049f5cb0c723e7
plan_head_after: 3218d7ed183c3ba87d1825d39c7dd3e57843f411
status: complete
---

# Phase 2 Plan 6: XamlOM extractor and real API model Summary

**`tools/xamlom-extract` compiles WinUI's own XamlOM at `14364e6c`, runs `ModelFactory.Create`, filters the public surface against the pinned IDL (843 public class entries, 59 internal types excluded) and regenerates the whole model, lock, uno.h and uno-meta tables with every SPIKE-08 ID intact (UIElement=1, Opacity=1, 0 tombstones).**

## Performance

- **Duration:** ~26 min
- **Started:** 2026-12-16T05:06:00Z
- **Completed:** 2026-12-16T05:32:00Z
- **Tasks:** 3/3
- **Files modified:** 21 (13 committed in Task 2, 10 created in Task 1, 1 in Task 3)

## Extracted counts (winui@14364e6c, reported in `api/sources/idl-check.md`)

| Metric | Value |
|---|---|
| public XamlOM class count for `Microsoft.UI.Xaml*` (class + interface + struct entries before the IDL check; the RESEARCH probe's 843 measure) | **843** (acceptance 838-848) |
| unique types after grouping generic instantiations | 788 |
| excluded by the IDL check (D-03: absent from the public IDL ⇒ internal) | 59 (25 classes, 34 interfaces) |
| classes in the model | 635 (634 `Microsoft.UI.Xaml*` + `Microsoft.UI.Dispatching.DispatcherQueue`) |
| interfaces | 79 |
| structs | 33 (16 Xaml + 17 closure) |
| enums | 199 (183 Xaml public + 16 closure) |
| properties | 2340 (128 attached) |
| events | 237 (80 routed) |
| methods | 613 (+ 124 overridables) |
| template parts | 31 |
| types added by the struct/enum closure | 33 |
| **tombstones created** | **0** |

IDL check: 8 `*.idl` files read, 957 public type names declared (declarations contracted to `PrivateApiContract` in `microsoft.ui.xaml.private.idl` are internal; `declare { ... }` blocks skipped). A full-name reference in the public IDL counts as present, so public interfaces defined in external IDLs (`Automation.Provider.IInvokeProvider`, `ITextProvider2`, ...) and `Microsoft.UI.Dispatching.DispatcherQueue` stay in.

## Pitfall 10 decision (size)

`apps/hello` does **not** link `uno-meta` (or any object-model crate) in Phase 2 — option (a) of RESEARCH Open Question 4. `cargo xtask size` is `actual=108544 max=174080 delta=-65536`, identical to the 02-01 value; `cargo tree -p hello` lists only `hello`. Revisit in Phase 3 when hello draws; any budget change is recorded per `size-budget.toml`'s rule.

## Task Commits

1. **Task 1: Tracer — pinned export, build, ModelFactory.Create, UIElement serialised and accepted by api-gen** - `df148f2` (feat)
2. **Task 2: Full extraction with D-03 filtering and IDL check; regenerate with IDs kept** - `24e0ad6` (feat)
3. **Task 3: Tracker strictness and size check** - `3218d7e` (test)

## Files Created/Modified

- `tools/xamlom-extract/run.ps1` - verifies the commit (`git cat-file -t`), exports `src/dxaml/xcp/tools/XCPTypesAutoGen` and `src/dxaml/xcp/dxaml/idl/winrt` with `git archive` into `.cache/xamlom-<commit>/`, builds with `-p:XamlOMRoot=...`, runs the extractor (`--winui-commit`, `--out`, `--idl-dir`)
- `tools/xamlom-extract/Program.cs` - `ModelFactory.Create` over the four `*.Instant` assemblies; public filter, IDL check, struct/enum closure, overload/interface-copy handling, JSON serialisation (LF newlines, sorted), `idl-check.md` writer
- `tools/xamlom-extract/XamlomExtract.csproj` + `upstream/*` - SDK-style `net11.0` projects compiling WinUI's own `*.Sources.targets` file lists; no PackageReference
- `tools/xamlom-extract/README.md` - what it does, why the working tree is not read, what is extracted, never hand-edit
- `api/sources/xamlom.json` - generated primary source (946 types)
- `api/sources/idl-check.md` - generated counts and excluded-type list
- `api/sources/overrides.json` - 4 hand patches, each with a `reason`: add `Microsoft.UI.Dispatching.DispatcherQueueTimer`, `Microsoft.UI.Colors`, `Windows.Foundation.Uri`; `set_member` `Setter.Property` → `Microsoft.UI.Xaml.DependencyProperty`
- `api/sources/defaults.json` - 118 SPIKE-08 defaults keyed `Type.Prop`, source `spike-08 hand (unchecked)` (replaced in 02-08)
- `api/sources/types.json` - removed
- `api/model/uno-api.json`, `api/model/ids.lock`, `bindings/c/uno.h`, `crates/uno-meta/src/generated.rs` - regenerated
- `tools/xtask/src/port_status.rs` - `UNKNOWN_TYPE_IS_ERROR = true`; `unknown_type_fails_check` test
- `tools/api-gen/tests/model.rs` - `REAL` reads `api/sources/xamlom.json`; `extracted_model_holds_the_xamlom_public_surface` replaces `source_type_count_near_twenty`; synthetic extra-type names no longer collide with the real model

## Decisions Made

- IDL-absent exclusion applies to types of the included namespaces; the struct/enum closure is included by definition (referenced by public members).
- Interface-copied members (`MemberDefinition.InterfaceMember != null`) are skipped on classes: the interface is its own model type, and the IDL runtimeclass declares only its own members (`Frame` keeps its own `Navigate`, not `INavigate.Navigate`).
- Overloads: group by `OverloadName ?? Name`; the default overload (with `[DefaultOverload]`, else the member whose name equals the group name, else the first) is emitted with `name = <projected name>`; non-default overloads get `name = <projected name>` and `overload_name = <unique IDL method name>`. This matches api-gen's keying (02-02) and WinRT `[method_name]`.
- Structs: fields are the public non-static, non-helper, non-content properties; no methods/overridables (XamlOM puts the helper methods on the struct; the IDL exposes them via `*Helper` runtimeclasses).
- `defaults.json` `Control.FontWeight` value is `400` (not `"Normal"`): `Windows.UI.Text.FontWeight` is now a modelled one-field struct `{ Weight }`, and api-gen parses struct defaults as comma-separated numbers.
- `Microsoft.UI.Dispatching.DispatcherQueue` is **not** in overrides: the public IDL references it by full name (`coretypes.idl:1662`), so the IDL check keeps it; `DispatcherQueueTimer` is not in the pin's XamlOM at all and is added via override.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `tar` in run.ps1 resolved to GNU tar (Git Bash) and failed on `X:\...` paths**
- **Found during:** Task 1
- **Issue:** `tar -xf` from pwsh picked `/usr/bin/tar` from PATH, which treats `X:` as a remote host.
- **Fix:** `git archive --format=zip` + `System.IO.Compression.ZipFile.ExtractToDirectory` (in-box, no external tool).
- **Files modified:** tools/xamlom-extract/run.ps1
- **Committed in:** `df148f2`

**2. [Rule 1 - Bug] Interface-copied members produced duplicate `Frame.Navigate`**
- **Found during:** Task 2 (first full `api-gen generate`)
- **Issue:** XamlOM copies implemented interface members onto the class (`InterfaceMember != null`); `Frame` got `INavigate.Navigate(TypeName)` next to its own `Navigate(TypeName, object)`, both named `Navigate`.
- **Fix:** skip `InterfaceMember != null` members on classes (properties, events, methods, overridables).
- **Files modified:** tools/xamlom-extract/Program.cs
- **Verification:** `cargo run -p api-gen -- generate` validates; Frame has `Navigate` + overload `NavigateWithTransitionInfo`, matching controls2.idl:1867-1868.
- **Committed in:** `24e0ad6`

**3. [Rule 1 - Bug] IDL declaration regex captured the wrong token on `interface X requires ...`**
- **Found during:** Task 2 (excluded list contained public interfaces `ITextProvider2` etc.)
- **Issue:** The optional return-type group in the declaration regex greedily matched the interface name and the next word (`Windows`), so those declarations were never recorded.
- **Fix:** separate regex alternatives per declaration kind (`runtimeclass|struct|enum|interface` + `delegate <ret> Name(`).
- **Files modified:** tools/xamlom-extract/Program.cs
- **Verification:** excluded list now holds only internal types (private interfaces and internal base/collection classes); 59 instead of 64.
- **Committed in:** `24e0ad6`

**4. [Rule 1 - Bug] `xamlom.json` was written with CRLF (OS-dependent)**
- **Found during:** Task 2 (api-gen test needle mismatch)
- **Issue:** `JsonSerializerOptions` defaults `NewLine` to `Environment.NewLine`; Linux CI would produce different bytes.
- **Fix:** `NewLine = "\n"`; verified two runs are byte-identical.
- **Files modified:** tools/xamlom-extract/Program.cs
- **Committed in:** `24e0ad6`

**5. [Rule 3 - Blocking] `tools/api-gen/tests/model.rs` had to change in Task 2, not Task 3**
- **Found during:** Task 2 (`git rm api/sources/types.json` broke `include_str!` in the test file)
- **Issue:** `REAL` included the deleted `types.json`, and `source_type_count_near_twenty` / three `with_extra_type` names collided with the real model; Task 3's plan owns the test file, but leaving the Task 2 commit uncompilable is worse.
- **Fix:** `REAL` reads `api/sources/xamlom.json`; `source_type_count_near_twenty` replaced early by `extracted_model_holds_the_xamlom_public_surface` (asserts ≥ 838 `Microsoft.UI.Xaml*` types, ≥ 630 classes, and `UIElement.Opacity`); extra types renamed to `FakeRangeBase`/`FakeCanvas`/`FakeRelativePanel`.
- **Files modified:** tools/api-gen/tests/model.rs
- **Verification:** `cargo test -p api-gen` → 22 passed.
- **Committed in:** `24e0ad6`

**6. [Rule 2 - Missing critical] `defaults.json` FontWeight value made parseable**
- **Found during:** Task 2 (extracting defaults)
- **Issue:** SPIKE-08's `Control.FontWeight = "Normal"` fails api-gen's struct default parse now that `Windows.UI.Text.FontWeight` is a modelled one-field struct.
- **Fix:** value `"400"` (WinUI's Normal weight), source `"spike-08 hand (unchecked); Normal weight = 400"`; all other 117 values moved verbatim.
- **Files modified:** api/sources/defaults.json
- **Verification:** `cargo run -p api-gen -- generate` succeeds.
- **Committed in:** `24e0ad6`

---

**Total deviations:** 6 auto-fixed (3 bugs, 2 blocking, 1 missing-critical)
**Impact on plan:** All within the plan's intent. The plan's Task 3 test threshold ("at least 838 Microsoft.UI.Xaml classes") was applied to the checked-in model's `Microsoft.UI.Xaml*` type count (916: 634 classes + 79 interfaces + 17 structs + 186 enums) plus a ≥ 630 class assertion, because 843 is the pre-IDL `ns.Classes` entry count (now reported in `idl-check.md`); post-IDL the model has 634 Xaml classes.

## Issues Encountered

- **Lock line diff guard is a false positive on two lines.** `git diff df0257b -- api/model/ids.lock | grep -c '^-[^-]'` prints 2 (`"Microsoft.UI.Xaml.UIElement": 1` and `"Microsoft.UI.Xaml.UIElement.Visibility": 171`). Both entries keep the same ID; they are the old trailing entries of the JSON objects and gained a trailing comma because new keys sort after them (`UIElementCollection`, `VisibilityProperty`). A semantic name→id comparison against `df0257b:api/model/ids.lock` shows 0 changed/removed IDs and 0 tombstones. D-05 holds.
- `microsoft.ui.xaml.private.idl` declares 70 types under `PrivateApiContract`; they are treated as non-public by the IDL check.

## Verification Evidence (all exit 0, run locally 2026-12-16 at final HEAD `3218d7e`)

| Command | Result |
|---|---|
| `pwsh -NoProfile -File tools/xamlom-extract/run.ps1` (twice) | identical sha1 for `api/sources/xamlom.json` and `api/sources/idl-check.md` |
| `git diff --exit-code HEAD -- api/sources/xamlom.json` | exit 0 (fresh extraction matches committed file) |
| `cargo run -p api-gen -- check` | exit 0, no drift |
| `cargo test -p api-gen` | 22 passed |
| `cargo test -p xtask` | 33 passed |
| `cargo test --workspace` | all crates ok |
| `cargo xtask port-status --check` | exit 0, 0 `not in model` lines |
| `cargo xtask stub-gate` | exit 0, no findings |
| `cargo xtask size` | `actual=108544 max=174080 delta=-65536` (same as 02-01) |
| `cargo tree -p hello` | no `uno-meta` |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 (pre-existing cargo unused-dependency manifest warnings on doc-only stub crates, not denied) |
| `api/model/ids.lock` semantic diff vs `df0257b` | 0 types/members changed or removed; tombstones 0 |
| `bindings/c/uno.h` | `#define UNO_TYPE_UIELEMENT 1u`, `#define UNO_PROP_UIELEMENT_OPACITY 1u` |

## Next Phase Readiness

- `api/sources/xamlom.json` is the checked-in primary source; 02-07 reads `uno_meta::tables::*` from the regenerated `generated.rs` (946 types, 2340 properties, 613 methods, 199 enums, 33 structs).
- 02-08 replaces `api/sources/defaults.json` (currently SPIKE-08's hand values marked `spike-08 hand (unchecked)`) with WinUI's `GetDefaultValue` switch; struct field counts are authoritative in `xamlom.json` (Thickness/CornerRadius/Rect 4, Size 2, FontWeight 1 `Weight`, Duration 2).
- `UNKNOWN_TYPE_IS_ERROR = true` now gates every `Implements:` header; new model types (e.g. `Microsoft.UI.Xaml.Controls.ScrollViewer`, `DependencyObject`) are available for port headers.
- Pitfall 10 option (a) stands until Phase 3; any `apps/hello` size change then needs a recorded reason in `size-budget.toml`.

---
*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

All listed files exist on disk (`tools/xamlom-extract/*`, `api/sources/{xamlom.json,idl-check.md,overrides.json,defaults.json}`, regenerated model/lock/header/tables, `SUMMARY.md`), `api/sources/types.json` is removed, the three task commits (`df148f2`, `24e0ad6`, `3218d7e`) are ancestors of HEAD, and no STATE.md / ROADMAP.md / REQUIREMENTS.md change is in this worktree.

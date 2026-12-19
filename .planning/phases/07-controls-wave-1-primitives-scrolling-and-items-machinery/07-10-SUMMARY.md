---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 10
subsystem: api-model
tags: [api-gen, xamlom, ids.lock, automation-peer, itemsrepeater, vtables, uno-element]

requires:
  - phase: 02-object-model-and-api-model
    provides: API model generator, ids.lock, XamlOM extractor, add_type override route
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: 06-10 foreign-vtable hook in activation.rs
provides:
  - Full public ItemsRepeater.idl surface in the API model (D-08, D-08a), ImageIcon and RepeaterAutomationPeer
  - AutomationPeer 47 IDL overridables via scoped xamlom-extract synthesis (D-20)
  - Seven family vtable registries chained into activation::find_vtable
  - tracking/deviations/07-10-internal-automation-peers.md
affects: [07-01..07-41]

actuals:
  tokens: 179318
  tasks: 3
  commits: 3
plan_head_before: 603332a57fecdcda7d12c6fc314da31c7c8de3c0
plan_head_after: 7650475c4157c00c33d22c28502f7c9b6d46122e

tech-stack:
  added: []
  patterns:
    - "Family module vtables(): sorted &'static [&ClassVTable] slice consulted by find_vtable"
    - "XamlOM extractor synthesises Automation.Peers <Name>Core overridables from public virtual methods"

key-files:
  created:
    - crates/uno-element/src/automation/mod.rs
    - crates/uno-element/src/scrolling/mod.rs
    - crates/uno-element/src/virtualization/mod.rs
    - crates/uno-element/src/repeater/mod.rs
    - crates/uno-element/src/navigation/mod.rs
    - crates/uno-element/src/icons/mod.rs
    - crates/uno-element/src/documents/mod.rs
    - tracking/deviations/07-10-internal-automation-peers.md
  modified:
    - api/sources/overrides.json
    - api/sources/xamlom.json
    - api/sources/SOURCES.md
    - api/model/ids.lock
    - api/model/uno-api.json
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - tools/xamlom-extract/Program.cs
    - tools/xamlom-extract/README.md
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/activation.rs

key-decisions:
  - "Static dependency-property fields (`*Property`) and overridable properties are omitted from add_type patches, matching what XamlOM emits for every other type"
  - "The unnamed GetOrCreateElementAt(Int32, ElementRealizationOptions) overload is keyed as GetOrCreateElementAtWithOptions"
  - "FlowLayoutAnchorInfo struct added because FlowLayout's overridables reference it and must_haves require every public type in ItemsRepeater.idl"
  - "Automation.Peers *Core synthesis scoped to that namespace, adding exactly the 40 missing names to AutomationPeer's existing 7"

patterns-established:
  - "Family module registry: each Phase 7 family owns a sorted vtables() slice; find_vtable chains them between VTABLES and uno-styling/uno-anim/uno-binding"
  - "Internal types borrowing a public base TypeIndex are never registered in a family slice"

requirements-completed: [A11Y-01, LAYT-04, CTRL-01]

coverage:
  - id: D1
    description: "Full public ItemsRepeater.idl surface (44 types) + ImageIcon + RepeaterAutomationPeer are API-model types with append-only ids.lock ids and generated C ABI entries"
    requirement: "LAYT-04"
    verification:
      - kind: integration
        ref: "cargo run -p api-gen -- check"
        status: pass
      - kind: integration
        ref: "cargo xtask capi-header-check && cargo xtask capi-harness"
        status: pass
    human_judgment: false
  - id: D2
    description: "AutomationPeer exposes the 47 IDL overridables; Popup/PopupRoot/ToolTip peers recorded as Rust-internal deviation"
    requirement: "A11Y-01"
    verification:
      - kind: integration
        ref: "cargo run -p api-gen -- check && cargo test -p uno-meta"
        status: pass
    human_judgment: false
  - id: D3
    description: "Seven family modules expose sorted vtables() slices chained into find_vtable with a sortedness/uniqueness test"
    requirement: "CTRL-01"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#family_vtable_slices_are_sorted_and_disjoint"
        status: pass
      - kind: integration
        ref: "cargo xtask stub-gate && cargo xtask core-purity"
        status: pass
    human_judgment: false

duration: 3 min
completed: 2026-12-19
status: complete
---

# Phase 7 Plan 10: Phase 7 API-model batch and family vtable registries Summary

**Full Repeater family (D-08a), ImageIcon and RepeaterAutomationPeer enter the API model in one regeneration, AutomationPeer gains its 47 IDL `*Core` overridables from a scoped extractor rule, and seven family vtable slices chain into `find_vtable`.**

## Performance

- **Duration:** 3 min
- **Started:** 2026-12-19T06:42:43Z
- **Completed:** 2026-12-19T06:45:37Z
- **Tasks:** 3
- **Files modified:** 21

## Accomplishments
- ItemsRepeater added via one `add_type` patch (tracer), then the rest of the public `ItemsRepeater.idl` surface: 29 more runtimeclasses, 9 enums, `IKeyIndexMapping` and `FlowLayoutAnchorInfo`, plus `ImageIcon` and `RepeaterAutomationPeer`, each with an IDL-line reason
- `tools/xamlom-extract/Program.cs` synthesises `<Name>Core` overridables for public virtual methods of `Microsoft.UI.Xaml.Automation.Peers` types; regenerated `xamlom.json` changes only AutomationPeer (+40, total 47)
- Seven family modules (`automation`, `scrolling`, `virtualization`, `repeater`, `navigation`, `icons`, `documents`) expose sorted `vtables()` slices chained into `activation::find_vtable`
- `tracking/deviations/07-10-internal-automation-peers.md` records Popup/PopupRoot/ToolTip peers as Rust-internal (XamlOM `internal class`)
- `api/sources/SOURCES.md` records the D-20 extractor rule

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — ItemsRepeater enters the API model** - `c0d57a6` (feat)
2. **Task 2: Rest of the batch — full Repeater family, ImageIcon, RepeaterAutomationPeer, AutomationPeer `*Core` overridables** - `7fecc86` (feat)
3. **Task 3: Family module registries chained into find_vtable** - `7650475` (refactor)

**Plan metadata:** (this SUMMARY commit)

## Files Created/Modified
- `api/sources/overrides.json` - add_type patches for ItemsRepeater, the Repeater family, ImageIcon, RepeaterAutomationPeer
- `api/sources/xamlom.json` - regenerated; AutomationPeer gains the 40 missing `*Core` overridables
- `api/sources/SOURCES.md`, `tools/xamlom-extract/README.md` - D-20 extractor rule documented
- `tools/xamlom-extract/Program.cs` - scoped `*Core` synthesis in `AddOverridables`
- `api/model/ids.lock`, `api/model/uno-api.json`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h` - regenerated (ids.lock append-only)
- `crates/uno-element/src/{automation,scrolling,virtualization,repeater,navigation,icons,documents}/mod.rs` - family `vtables()` slices
- `crates/uno-element/src/activation.rs` - `find_vtable` chains the seven slices
- `crates/uno-element/src/lib.rs` - seven `pub mod` lines
- `crates/uno-element/tests/activation.rs` - sortedness/uniqueness test
- `tracking/deviations/07-10-internal-automation-peers.md` - internal peers deviation

## Decisions Made
- Static dependency-property fields (`*Property`) and overridable properties are omitted from add_type patches, matching XamlOM's output for all other types.
- The second `GetOrCreateElementAt` overload (no `[method_name]` in IDL) is keyed `GetOrCreateElementAtWithOptions`.
- `FlowLayoutAnchorInfo` is added because `FlowLayout`'s overridables reference it and the plan requires every public type in the IDL.
- The extractor rule uses `m.Name + "Core"` for public virtual peer methods and skips names already declared protected virtual.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- The shared API-model files (`overrides.json`, `xamlom.json`, `ids.lock`, `uno-api.json`, `generated.rs`, `uno.h`) and shared `activation.rs`/`lib.rs` are settled for the rest of Phase 7; later plans register types only inside their family `mod.rs`.
- All plan-level verification passed: `api-gen check`, `uno-meta` tests, `capi-header-check`, `capi-harness`, activation tests, clippy, `stub-gate`, `core-purity`.

## Self-Check: PASSED

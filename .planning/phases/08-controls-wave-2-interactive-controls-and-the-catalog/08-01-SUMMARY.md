---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 01
subsystem: api-model
tags: [api-model, overrides, ids-lock, activation, family-registries, port-tracker]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: find_vtable family-registry chain (07-10), RangeBase (07-16), automation base (07-01/07-15), port-status --closed-phase (07-12)
provides:
  - 67 controls/dev API-model types (ProgressBar, ProgressRing, NumberBox, CommandBarFlyout/TextCommandBarFlyout, RadioMenuFlyoutItem, Expander, InfoBar, NavigationView and TabView families) with append-only ids 1053-1119
  - eight Phase 8 family registries (range, buttons, text_editing, selectors, dropdowns, commands, layout_controls, tabs) chained into activation::find_vtable
  - ProgressBar activation slot in range/progress_bar.rs (08-03 ports ProgressBar.cpp into it)
  - every awaiting:phase8 / pre-split awaiting:08-* tracker row re-tagged to a split plan or v2
affects: [08-02, 08-03, 08-04, 08-05, 08-06, 08-07, 08-08, 08-09, 08-10, 08-11, 08-12, 08-13, 08-14, 08-15, 08-16, 08-17, 08-18, 08-21]

actuals:
  tokens: 143372
  tasks: 3
  commits: 4
plan_head_before: 7b38e51b7228878bba619dc691673b1507d892e1
plan_head_after: d16b032876201edde03294cec5809782b31984bd

tech-stack:
  added: []
  patterns:
    - "controls/dev types enter the model as add_type patches transcribed from the control .idl (rules in api/sources/SOURCES.md)"
    - "Phase 8 control plans register vtables in their family mod.rs only; no shared-file edits"

key-files:
  created:
    - crates/uno-element/src/range/mod.rs
    - crates/uno-element/src/range/progress_bar.rs
    - crates/uno-element/src/buttons/mod.rs
    - crates/uno-element/src/text_editing/mod.rs
    - crates/uno-element/src/selectors/mod.rs
    - crates/uno-element/src/dropdowns/mod.rs
    - crates/uno-element/src/commands/mod.rs
    - crates/uno-element/src/layout_controls/mod.rs
    - crates/uno-element/src/tabs/mod.rs
    - tracking/deviations/08-01-tracker-out-of-plan.md
  modified:
    - api/sources/overrides.json
    - api/sources/SOURCES.md
    - api/model/ids.lock
    - api/model/uno-api.json
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/tests/activation.rs
    - tracking/xaml-unknowns-baseline.txt
    - tracking/upstream-tests/** (40 inventory files, disposition values only)

key-decisions:
  - "MUX_PREVIEW/MUX_INTERNAL IDL members are omitted from the model: Microsoft.UI.Xaml.Controls.idl:135 defines them as feature(Feature_Experimental), not stable API"
  - "HyperlinkAutomationPeer and SplitViewLightDismissAutomationPeer are not model types: XamlOM declares both internal at the pin; 08-06/08-14 implement them as internal peers"
  - "ProgressBar gets a class vtable (RangeBase base) in range/progress_bar.rs so the plan's activation test and done criterion hold; behaviour port stays with 08-03"
  - "Tracker rows no control plan ports (effective viewport, ViewManager focus pinning, VSM template bindings, ProtectedCursor, AcrylicBrush, ...) go to 08-21; out-of-milestone controls and A11Y-03 host-bridge rows go to awaiting:v2"

patterns-established:
  - "Family registry: <family>/mod.rs exposes vtables() over a TypeIndex-sorted static slice; activation chains it once"

requirements-completed: [CTRL-02, CTRL-03]

coverage:
  - id: D1
    description: "ProgressBar, ProgressBarTemplateSettings, ProgressBarAutomationPeer in the model; ProgressBar activates by name through the range registry and IsIndeterminate reads/writes"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#activate_progress_bar_by_name_through_range_registry"
        status: pass
  - id: D2
    description: "64 further Tier 2, NavigationView and TabView types with append-only ids; api-gen and C header in sync"
    requirement: CTRL-03
    verification:
      - kind: other
        ref: "cargo run -p api-gen -- check && cargo xtask capi-header-check"
        status: pass
  - id: D3
    description: "Eight family registries sorted, disjoint and chained into find_vtable"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#family_vtable_slices_are_sorted_and_disjoint"
        status: pass
  - id: D4
    description: "No awaiting:phase8 or awaiting:08-01 tracker token remains; dispositions well-formed"
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/p8-08-01-test.log"
        status: pass
---

# Phase 8 Plan 01: Phase 8 foundation Summary

**One API-model batch of 67 controls/dev types transcribed from the WinUI IDLs at 14364e6c, eight Phase 8 family registries wired into activation, and all 265 Phase 8 tracker rows re-tagged to split plan tokens or v2.**

## Accomplishments

- **API model (Tasks 1-2).** 67 `add_type` patches in `api/sources/overrides.json`, each citing its IDL path and line, generated by a throwaway transcriber over `src/controls/dev/{ProgressBar,ProgressRing,NumberBox,Expander,InfoBar,NavigationView,TabView,CommandBarFlyout,RadioMenuFlyoutItem}/*.idl`. Two regenerations (one per task); ids 1053-1119 appended, no existing type or id changed (checked by diffing every pre-existing model type). `add_type` count 106 -> 173.
- **Registries.** `range` (with the ProgressBar class slot), `buttons`, `text_editing`, `selectors`, `dropdowns`, `commands`, `layout_controls`, `tabs`. NavigationView reuses the Phase 7 `navigation` registry. 08-12 adds `dialogs` later.
- **Tracker (Task 3).** 0 `awaiting:phase8:` and 0 `awaiting:08-01` tokens remain; live tokens are 08-02..08-09, 08-11..08-13, 08-15, 08-18, 08-21 plus `awaiting:v2:*`. Out-of-plan decisions recorded in `tracking/deviations/08-01-tracker-out-of-plan.md`.

## Verification

| Gate | Result |
|------|--------|
| `cargo run -p api-gen -- check` | pass |
| `cargo xtask capi-header-check` | pass |
| `cargo test -p uno-element --test activation` | 9 passed |
| `cargo test -p uno-meta`, `-p api-gen`, `-p uno-capi` | pass |
| `cargo xtask stub-gate`, `cargo xtask core-purity` | pass |
| `cargo xtask corpus-unknowns --check` | pass (after baseline fix) |
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB set) | all pass except the corpus-unknowns test, fixed in 94842c0 and re-run green |
| `cargo xtask port-status --check --test-log` | pass |

The worktree has no `.cache/nuget` Skia binary; the workspace run used `UNO_SKIA_LIB` pointing at the main checkout's `libSkiaSharp.dll` (without it ~520 Skia-backed tests fail to load the library, which is environmental).

## Task Commits

1. Task 1: `cdbebbf` feat(api-model): ProgressBar types and range family registry (CTRL-02)
2. Task 2: `141c3ba` feat(api-model): Tier 2, NavigationView and TabView API types (CTRL-02, CTRL-03)
3. Deviation fix: `94842c0` fix(tracking): drop corpus-unknowns baseline entries the new API types resolve
4. Task 3: `d16b032` chore(tracking): assign Phase 8 test queue to split plans (CTRL-04)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Plan contradiction: empty range registry vs. activatable ProgressBar**
- **Found during:** Task 1
- **Issue:** The action asks for `range::vtables()` returning `&[]` and an activation test that activates ProgressBar; a static type with no vtable returns `NotActivatable`, and the done criterion says "activatable through the range family registry".
- **Fix:** `range/progress_bar.rs` registers a ProgressBar class vtable (base `RangeBase`, `create` through `RangeBase::create_with_vtable`). No `Port of:` header yet; 08-03 ports `ProgressBar.cpp` into the file.
- **Commit:** cdbebbf

**2. [Rule 1 - Bug] Two listed types are not public API**
- **Found during:** Task 2
- **Issue:** `HyperlinkAutomationPeer` and `SplitViewLightDismissAutomationPeer` are `internal class` in XamlOM at the pin (Automation.Peers.cs:718, :1367) and in no public IDL; adding them would publish internal types in the C ABI.
- **Fix:** Not added; recorded in SOURCES.md and the tracker deviation. 66 + ProgressBar trio = 67 types instead of 69.

**3. [Rule 1 - Bug] MUX_PREVIEW members excluded**
- **Found during:** Task 2
- **Issue:** NumberBox `InputScope`/`TextAlignment` and ProgressRing `DeterminateSource`/`IndeterminateSource` sit in `[MUX_PREVIEW]` groups (Feature_Experimental).
- **Fix:** Omitted from the model; each affected patch `reason` says so.

**4. [Rule 3 - Blocking] corpus-unknowns baseline went stale**
- **Found during:** Task 3 workspace test run
- **Issue:** The new types make 25 Fluent corpus names resolvable, so `corpus_unknowns::tests::check_passes_on_the_checked_in_baseline` failed on stale entries.
- **Fix:** Removed the 25 stale lines from `tracking/xaml-unknowns-baseline.txt`.
- **Commit:** 94842c0

**5. [Scope] Tracker re-tag covered 265 rows across 40 files, not 74 rows across 27**
- **Found during:** Task 3
- **Issue:** Phase 7 added or re-tagged many rows after research counted 74; the must-have truth requires none to remain.
- **Fix:** All re-tagged by body. Plan-text adjustments (recorded in the deviation file): the TextBox-in-NavigationView focus row goes to 08-15 (not 08-04, which runs before NavigationView); TextBox-in-ContentDialog goes to 08-12; `ValidateKeyboardAcceleratorPlacementMode` goes to 08-13 (AppBarButton + MenuFlyoutItem page); A11Y-03 host-bridge rows go to `awaiting:v2:a11y-03-platform-bridge`; 30 rows no control plan ports go to 08-21.

## Known Stubs

None. `range/progress_bar.rs` is a working class registration (activates, stores its DPs, inherits RangeBase coercion), not a placeholder; its behaviour port is planned work in 08-03.

## Notes for downstream plans

- Every `awaiting:08-NN` row must be flipped by plan 08-NN before its SUMMARY exists; gate with `cargo xtask port-status --check --closed-phase 08-NN`.
- Owner decisions flagged for confirmation are in `tracking/deviations/08-01-tracker-out-of-plan.md` (MenuBar/Pivot/RichTextBlock/SplitButton/SwipeControl/ItemsView/AnimatedIcon/SvgImageSource/A11Y-03 to v2).

## Self-Check: PASSED

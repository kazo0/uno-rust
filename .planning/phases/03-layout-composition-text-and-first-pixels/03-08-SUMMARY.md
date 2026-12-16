---
phase: 03-layout-composition-text-and-first-pixels
plan: 08
subsystem: composition
tags: [uno-composition, capi, api-model, ids-lock, handles, d-13, d-22, rend-01, t-03-17, t-03-18, t-03-19]

requires:
  - phase: 03
    provides: 03-07 lean composition objects, visuals, brushes, shapes, clips, damage and frame snapshot
  - phase: 02
    provides: API model, ids.lock append-only allocation, generated tables and C header, slotmap handle table

provides:
  - 24 Microsoft.UI.Composition types and their implemented members in api/model/uno-api.json with append-only ids.lock IDs (D-13, D-22)
  - HandleObject enum (DependencyObject | Composition) in the one C ABI handle table; wrong-kind calls return UNO_ERR_TYPE_MISMATCH
  - Composition C ABI exports: compositor/object creation, f64/vec2/vec3/bool/color/object/enum member get/set, visual-tree children, gradient stop append
  - C harness coverage for the composition tree over the regenerated header
  - Implements: Microsoft.UI.Composition.* headers on the 12 uno-composition files

affects: [03-11 render thread, 03-12 element visuals and frame pipeline, milestone-two C# projection]

actuals:
  tokens: 53951
  tasks: 3
  commits: 3
  plan_head_before: 1e1a755326e9d31e215fcea5ae8788807da419f7
  plan_head_after: 9123ae10aef4fa8f213d7966080eb5f587f2457b

tech-stack:
  added: []
  patterns:
    - "One handle table with HandleObject { DependencyObject, Composition }; get_dependency_object/get_composition map the wrong variant to UNO_ERR_TYPE_MISMATCH"
    - "Compositor is a lean composition object (CompositionKind::Compositor) so HandleObject::Composition owns it like every other composition object"
    - "Composition member dispatch is one match per setter kind in uno-capi keyed by generated member IDs; uno-composition does not depend on uno-meta"
    - "Public try_from_object constructors on composition wrappers validate the kind and are the ABI downcast seam"

key-files:
  created:
    - crates/uno-capi/src/composition_exports.rs
    - crates/uno-capi/tests/composition.rs
  modified:
    - api/sources/overrides.json
    - api/model/uno-api.json
    - api/model/ids.lock
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - bindings/c/uno_generic.h
    - crates/uno-capi/src/lib.rs
    - crates/uno-capi/src/handles.rs
    - crates/uno-capi/src/exports.rs
    - tests/c/capi_harness.c
    - crates/uno-composition/src/composition_object.rs
    - crates/uno-composition/src/compositor.rs
    - crates/uno-composition/src/visual.rs
    - crates/uno-composition/src/container_visual.rs
    - crates/uno-composition/src/sprite_visual.rs
    - crates/uno-composition/src/shape_visual.rs
    - crates/uno-composition/src/visual_collection.rs
    - crates/uno-composition/src/composition_brush.rs
    - crates/uno-composition/src/composition_color_brush.rs
    - crates/uno-composition/src/composition_gradient_brush.rs
    - crates/uno-composition/src/composition_shape.rs
    - crates/uno-composition/src/composition_clip.rs

key-decisions:
  - "Compositor is represented as a lean composition object (CompositionKind::Compositor) so the two-variant HandleObject (D-22) can own it without a third variant"
  - "Composition member dispatch matches generated member IDs in uno-capi (not uno-composition), keeping uno-composition free of a uno-meta dependency"
  - "Model includes the three geometry subtypes 03-07 implemented (Ellipse/Rectangle/RoundedRectangle) and every implemented member, with ABI support for f64, bool, vec2, vec3, color, object and enum values"

patterns-established:
  - "Composition ABI: every export runs guard(require_ui_thread + handle lookup + kind check) so wrong handles return UNO_ERR_TYPE_MISMATCH and panics return UNO_ERR_PANIC"
  - "Unknown composition member IDs are distinguished from known-but-wrong-kind members via declaring_type(PropertyIndex) -> TYPE_MISMATCH vs UNKNOWN_PROPERTY"

requirements-completed: [REND-01]

coverage:
  - id: D1
    description: "24 Microsoft.UI.Composition types and implemented members in the API model with append-only ids.lock IDs and regenerated tables/headers"
    requirement: REND-01
    verification:
      - kind: other
        ref: "cargo run -p api-gen -- check (exit 0); git diff -U0 69bd970 -- api/model/ids.lock removed lines == 0; grep -c 'Microsoft.UI.Composition\\.' api/model/ids.lock == 124"
        status: pass
    human_judgment: false
  - id: D2
    description: "Two-variant HandleObject handle table; DP calls on composition handles and composition calls on DependencyObject handles return UNO_ERR_TYPE_MISMATCH"
    requirement: REND-01
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/composition.rs#sprite_visual_size_round_trips_and_dp_call_is_type_mismatch, #every_dp_entry_point_rejects_composition_handles, #object_type_mismatch_on_wrong_value_handle"
        status: pass
    human_judgment: false
  - id: D3
    description: "Composition ABI exports (create, scalar/vec/color/object/enum members, visual children, gradient stops) exercised from Rust and C"
    requirement: REND-01
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/composition.rs (7 passed); cargo xtask capi-harness (all composition checks ok); cargo xtask capi-header-check (ok)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Implements: Microsoft.UI.Composition.* headers on the 12 composition files resolve against the model"
    requirement: REND-01
    verification:
      - kind: other
        ref: "git grep -l 'Implements: Microsoft.UI.Composition' -- crates/uno-composition/src | wc -l == 12; cargo test -p uno-composition (all passed); cargo xtask port-status --check reports zero Implements/model violations (two pre-existing 03-06 disposition violations remain, see Issues Encountered)"
        status: pass
    human_judgment: false

duration: 25 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [08]: Composition Surface in the API Model and C ABI Summary

**24 WinUI composition types published in the drift-checked API model with append-only IDs, a two-variant ABI handle with type-safe DP/composition separation, and composition creation/member/visual-tree exports exercised from Rust and C**

## Performance

- **Duration:** 25 min
- **Completed:** 2026-12-16T21:45:30Z
- **Tasks:** 3 (3 task commits)
- **Files modified:** 24 files (4927 insertions, 30 deletions)

## Accomplishments

- Added `add_type` patches for the 21 types named in the plan plus the 3 geometry subtypes 03-07 implemented (24 total), each reason citing Uno's generated `Microsoft.UI.Composition/*.cs` and the Rust implementing file; regenerated `uno-api.json`, `ids.lock`, `generated.rs` and `uno.h`. No existing `ids.lock` entry was renumbered, reused or removed.
- Replaced the single-typed handle entry with `HandleObject { DependencyObject, Composition }`; every DP entry point now matches the DependencyObject variant and returns `UNO_ERR_TYPE_MISMATCH` otherwise, and composition entry points return the same code for a DependencyObject handle.
- Added `composition_exports.rs`: `uno_compositor_create`, `uno_composition_create`, `uno_composition_set/get_{f64,vec2,vec3,bool,color,object,enum}`, `uno_visual_children_{insert_at_top,insert_at_bottom,remove,count}` and `uno_gradient_brush_append_stop`, all guarded, thread-checked and panic-safe.
- Added 7 integration tests in `crates/uno-capi/tests/composition.rs` and a composition section to `tests/c/capi_harness.c`; regenerated `uno_generic.h` via cbindgen.
- Added `Implements: Microsoft.UI.Composition.<Type>` headers to all 12 `uno-composition` source files so the port tracker resolves them against the model.

## Task Commits

1. **Task 1 (tracer): composition types in the API model and two-variant handles** - `a8ba2b2` (feat)
2. **Task 2: composition visual tree, brushes and clips over the C ABI** - `c6c0429` (feat)
3. **Task 3: resolve Implements headers against the API model** - `9123ae1` (docs)

## Files Created/Modified

- `crates/uno-capi/src/composition_exports.rs` - composition ABI exports, member dispatch and kind helpers
- `crates/uno-capi/tests/composition.rs` - 7 composition ABI tests (type mismatch, children, brush color, unknown member, object mismatch, gradient stops)
- `crates/uno-capi/src/handles.rs` - `HandleObject`, `get_dependency_object`, `get_composition`
- `crates/uno-capi/src/exports.rs` - DP entry points match the DependencyObject variant; `finish`/`require_ui_thread` shared with composition exports
- `crates/uno-capi/src/lib.rs` - composition exports module
- `crates/uno-composition/src/composition_object.rs` - `CompositionKind::Compositor`, `KindData::Compositor`
- `crates/uno-composition/src/compositor.rs` - `Compositor` is a lean composition object with `try_from_object`/`composition_object`
- `crates/uno-composition/src/{visual,container_visual,sprite_visual,shape_visual,composition_brush,composition_color_brush,composition_gradient_brush,composition_shape,composition_clip}.rs` - public `try_from_object` constructors (and `composition_object` accessors) for ABI dispatch; `Implements:` headers
- `crates/uno-composition/src/{visual_collection,composition_object}.rs` - `Implements:` headers
- `api/sources/overrides.json` - 24 `add_type` patches
- `api/model/uno-api.json`, `api/model/ids.lock`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h`, `bindings/c/uno_generic.h` - regenerated contract
- `tests/c/capi_harness.c` - composition tree section (create/set/insert/count/remove/release, DP type mismatch)

## Decisions Made

- `Compositor` is a lean composition object (`CompositionKind::Compositor`) so the plan's two-variant `HandleObject` (D-22) owns it through the existing `Strong<CompositionObject>` without adding a third handle variant.
- Composition member dispatch lives in `uno-capi` keyed by generated member IDs, so `uno-composition` keeps no dependency on `uno-meta`.
- Added the three geometry subtypes and every implemented member to the model so `composition_shape.rs`'s `Implements:` line resolves completely and all implemented composition properties are reachable.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Made `Compositor` a lean composition object**
- **Found during:** Task 1 (handle table owns `Strong<CompositionObject>` per D-22)
- **Issue:** `uno_compositor_create` must mint a handle, but `Compositor` was a plain struct and `HandleObject` is explicitly two-variant (DependencyObject | Composition), so it could not be stored.
- **Fix:** `Compositor` is now a newtype over `Strong<CompositionObject>` with `CompositionKind::Compositor` and `CompositorData { recorded_visual_count }`; public `try_from_object`/`composition_object` methods added. Public API is unchanged.
- **Files modified:** `crates/uno-composition/src/compositor.rs`, `crates/uno-composition/src/composition_object.rs`
- **Verification:** all `uno-composition` tests (32) and `uno-capi` tests pass; `live_objects` returns to baseline after releasing the compositor handle.
- **Committed in:** `a8ba2b2` (Task 1)

**2. [Rule 3 - Blocking] Added public `try_from_object`/`composition_object` seam to `uno-composition` wrappers**
- **Found during:** Task 1 (`uno_composition_set_vec2` had to reach `Visual` from a handle)
- **Issue:** All wrapper constructors (`Visual::from_object`, etc.) were `pub(crate)` and there was no public way to get the `Strong<CompositionObject>` back out for the handle table.
- **Fix:** Added kind-checked public `try_from_object(&Strong<CompositionObject>) -> Option<Self>` to each composition wrapper (and `composition_object()` to the base wrappers/Compositor) in Task 1 and Task 2.
- **Files modified:** `crates/uno-composition/src/{visual,container_visual,sprite_visual,shape_visual,composition_brush,composition_color_brush,composition_gradient_brush,composition_shape,composition_clip,compositor}.rs`
- **Verification:** `cargo test -p uno-composition` and `cargo test -p uno-capi` pass.
- **Committed in:** `a8ba2b2` (Task 1), `c6c0429` (Task 2)

**3. [Rule 2 - Missing Critical] Added bool and enum composition get/set and read-back for Task 1**
- **Found during:** Task 1/2 (model members include `Visual.IsVisible`, gradient mapping/extend modes and stroke caps/joins)
- **Issue:** The plan's export list covered f64/vec2/vec3/color/object but not bool or enum members, and Task 1's test needed to read the size back to assert the Rust-side value.
- **Fix:** Added `uno_composition_set_bool`/`get_bool`, `uno_composition_set_enum`/`get_enum`, and `uno_composition_get_vec2` in Task 1; enum values follow Uno's generated enum order (MappingMode Absolute=0/Relative=1, ExtendMode Clamp/Wrap/Mirror, StrokeCap/LineJoin 0..3).
- **Files modified:** `crates/uno-capi/src/composition_exports.rs`
- **Verification:** `composition.rs` tests and `capi-harness` pass; header regenerated and `capi-header-check` passes.
- **Committed in:** `a8ba2b2` (Task 1), `c6c0429` (Task 2)

**4. [Rule 2 - Missing Critical] Added the three implemented geometry subtypes to the model**
- **Found during:** Task 2 (model completeness for Task 3 `Implements:` headers)
- **Issue:** `composition_shape.rs` ports `CompositionEllipseGeometry`, `CompositionRectangleGeometry` and `CompositionRoundedRectangleGeometry`, which are creatable through `Compositor`, but the plan's type list omitted them.
- **Fix:** Added `add_type` patches for the three types and mapped them in `uno_composition_create` and the vec2 member dispatch; `Implements:` lists them.
- **Files modified:** `api/sources/overrides.json`, regenerated model/IDs/header, `crates/uno-capi/src/composition_exports.rs`, `crates/uno-composition/src/composition_shape.rs`
- **Verification:** `cargo run -p api-gen -- check` exit 0; `ids.lock` diff vs `69bd970` has 0 removed lines.
- **Committed in:** `c6c0429` (Task 2)

---

**Total deviations:** 4 auto-fixed (2 blocking, 2 missing critical)
**Impact on plan:** All additive and required for the plan's own ABI/type-checking contract. No scope creep: the extra exports/types mirror surfaces 03-07 already implemented.

## TDD Gate Compliance

Task 2 carried `tdd="true"`; the plan is `type: execute` and `workflow.tdd_mode` is not enabled. Tests were authored from the plan's `<behavior>` block before the implementation, but the test file references the new exports/constants so it could not compile before they landed; no separate compiling RED commit was produced. GREEN is `c6c0429` (7 tests in `crates/uno-capi/tests/composition.rs`). Task 1 is a tracer whose tests landed with the tracer commit `a8ba2b2`.

## Issues Encountered

- **Pre-existing `port-status --check` violation from plan 03-06.** `cargo xtask port-status --check` exits 1 with two violations in `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs.json`: `When_LayoutUpdated` and `When_LayoutUpdated_Should_Not_Keep_Elements_Alive` are still `awaiting:03-06:layout-updated`, and `03-06-SUMMARY.md` now exists. This is present at the worktree base commit `1e1a755` (plan 03-06's inventory was not updated when its summary landed). Per the scope boundary it was not fixed here — it belongs to 03-06's tracking and touches no plan-03-08 file. `port-status` reports zero violations for any `Implements:` type and zero violations from the 12 composition files; all other plan verification commands pass.
- `libSkiaSharp` was not present in the fresh worktree; copied the existing `.cache/nuget` payload from the main checkout (gitignored) so `cargo test --workspace` and `cargo test -p uno-composition` could run.

## Known Stubs

None.

## Threat Flags

None - all threat-register items are mitigated: T-03-17 (`HandleObject` match in `handles.rs` plus kind checks in `composition_exports.rs`; cross-call tests), T-03-18 (every export inside `guard`), T-03-19 (append-only IDs verified by `api-gen check` and zero removed `ids.lock` lines vs `69bd970`).

## User Setup Required

None - `tools/fetch-skia.ps1` provides libSkiaSharp; CI runs it automatically.

## Next Phase Readiness

- `cargo run -p api-gen -- check`, `cargo test --workspace --no-fail-fast`, `cargo xtask capi-header-check`, `cargo xtask capi-harness` and `cargo clippy --workspace --all-targets -- -D warnings` all exit 0.
- Plan 03-12 can use the model IDs and `uno-composition` `try_from_object` seam for `ElementCompositionPreview.GetElementVisual`; plan 03-11/03-12 can extend the ABI for matrix/path members if needed.
- Open follow-up (not this plan): re-disposition or port the two `awaiting:03-06:layout-updated` entries in `Given_FrameworkElement_Layouting.cs.json` so `port-status --check` is clean again.

## Self-Check: PASSED

- All created/modified files exist on disk.
- Commits `a8ba2b2`, `c6c0429` and `9123ae1` are ancestors of HEAD (`git rev-list --count 1e1a755..HEAD == 3`).
- `api-gen check`, `cargo test -p uno-capi` (7 composition tests), `cargo xtask capi-header-check`, `cargo xtask capi-harness`, `cargo test -p uno-composition` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0; `port-status --check` fails only on the two pre-existing 03-06 violations noted above.

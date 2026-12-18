---
phase: 05-input-focus-gestures-and-popups
plan: 01
subsystem: ui
tags: [hit-testing, visual-tree, class-vtable, path-containment, uno-element, uno-gfx]

requires:
  - phase: 03-layout-composition-text-and-first-pixels
    provides: layout offsets/sizes, transforms, clips, shapes, ContentRoot, PathData
  - phase: 02-object-model-and-api-model
    provides: DependencyObject, ClassVTable, live tree children_of, VisualTreeHelper
provides:
  - "ClassVTable.hit_test_local slot and find_hit_test_local()"
  - "uno_element::hit_test::{hit_test_point, hit_test_rect, top_most_element_at}"
  - "VisualTreeHelper::find_elements_in_host_coordinates_point / _rect"
  - "uno_gfx::PathData::{fill_contains, stroke_contains} (no Skia)"
  - "hit_test_local hooks on Border, Panel, Shape, TextBlock, Image"
  - "hit-test suite (22 tests) and two settled upstream inventories"
affects: [05-02..05-09 pointer input, focus, popups, gestures]

actuals:
  tokens: 27755
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - "Class vtable slot + find_*() base-chain lookup for per-class hit testing"
    - "Pure path containment in uno-gfx (curve flattening + winding/even-odd crossing)"
    - "Hit-test walk snapshots child lists before vtable callbacks (ADR 0003)"

key-files:
  created:
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/tests/hit_test.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_VisualTreeHelper.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/When_Shape.cs.json
    - tracking/deviations/05-01-hit-test-rect-sampling.md
    - tracking/deviations/05-01-z-index-hit-test-vs-composition.md
  modified:
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/visual_tree_helper.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/image.rs
    - crates/uno-element/src/shapes/shape.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-gfx/src/path_data.rs
    - tools/xtask/src/port_status.rs

key-decisions:
  - "Hit-test walk ports WinUI BoundsTestInternal: gate (Visible, IsHitTestVisible, Control.IsEnabled), inverse local matrix (singular skips subtree), UIElement.Clip, layout clip (arrange slot intersected with the max-size box), Border rounded corners, children in reverse Canvas.ZIndex render order, own content through hit_test_local"
  - "include_all_elements mirrors WinUI InvisibleHitTestMode: IsHitTestVisible bypassed, every element tests its arranged bounds; Visibility and enabled still apply"
  - "PathData containment flattens curves at 0.25 local units (StandardFlatteningTolerance) and counts windings/crossings; stroke is a half-width band around the flattened outline"
  - "Shape hit test is bounded by the layout clip (slot ∩ max-size box, framework.cpp UpdateLayoutClip), not the geometry bounds, so a Stretch.None path overhang is not hit (matches Uno's When_Shapes_HitTesting)"
  - "Rect overload of FindElementsInHostCoordinates samples centre/corners/edge midpoints (recorded deviation 05-01-hit-test-rect-sampling)"

requirements-completed: [TREE-07]

coverage:
  - id: D1
    description: "WinUI-faithful hit-test walk (visibility, enabled, IsHitTestVisible, transforms, clips, z-order, top-most-then-ancestors) through hit_test and VisualTreeHelper"
    requirement: TREE-07
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#tracer_nested_border_returns_inner_outer_grid"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#rotated_element_hits_rotated_outline"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#z_index_raises_earlier_sibling"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#clip_hides_child_outside_clip"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#disabled_control_ancestor_hides_descendants"
        status: pass
    human_judgment: false
  - id: D2
    description: "Shape, panel, text and image content hit tests with pure path containment (no drawing backend)"
    requirement: TREE-07
    verification:
      - kind: unit
        ref: "crates/uno-gfx/src/path_data.rs#containment_tests"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#ellipse_fill_centre_hit_and_corner_miss"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#ellipse_stroke_only_hits_outline_not_centre"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#path_fill_rule_hole_even_odd_miss_and_non_zero_hit"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#when_shapes_hit_testing"
        status: pass
    human_judgment: false
  - id: D3
    description: "Upstream hit-testing tests ported (Given_VisualTreeHelper, When_Shape) and tracker rows settled"
    requirement: TREE-07
    verification:
      - kind: integration
        ref: "cargo xtask port-status --check --test-log target/workspace-test.log (exit 0, 0 violations)"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/hit_test.rs#when_fill_null_or_transparent_hit_testing"
        status: pass
    human_judgment: false
  - id: D4
    description: "Rect overload of FindElementsInHostCoordinates matches WinUI's exact polygon intersection"
    requirement: TREE-07
    verification: []
    human_judgment: true
    rationale: "The rect overload approximates polygon intersection by sampling centre/corners/edge midpoints (recorded deviation 05-01-hit-test-rect-sampling); point hit testing (the pointer path and every ported test) is exact."

duration: 14 min
completed: 2026-12-18
status: complete
plan_head_before: 1807cfd5d622f9a03c6dd3e2ca207caa2124902c
plan_head_after: b04146049821dc0d3f0c428ab80b171fe72db1bb
commits: 3
---

# Phase 5 Plan 1: Hit testing (TREE-07) Summary

**WinUI-faithful, clip/transform/z-order-aware hit testing over the live element tree with pure path containment and the four FindElementsInHostCoordinates overloads, no drawing backend**

## Performance

- **Duration:** 14 min
- **Started:** 2026-12-18T03:14:36Z
- **Completed:** 2026-12-18T03:28:31Z
- **Tasks:** 3
- **Files modified:** 18 (2360 insertions, 5 deletions)

## Accomplishments
- `ClassVTable.hit_test_local` slot + `find_hit_test_local()`, and a `hit_test` walk porting WinUI `BoundsTestInternal`: gate (`IsEnabledAndVisibleForHitTest`), inverse local matrix (singular skips subtree), `UIElement.Clip`, layout clip (arrange slot ∩ max-size box), Border rounded corners, reverse `Canvas.ZIndex` child order, own content via the class hook, top-most-first-then-ancestors order.
- `VisualTreeHelper::find_elements_in_host_coordinates_point/_rect` and `hit_test::{hit_test_point, hit_test_rect, top_most_element_at}`; no Skia edge in `uno-element` normal dependencies.
- Pure `PathData::{fill_contains, stroke_contains}` in `uno-gfx` (curve flattening at 0.25, winding/even-odd crossing, half-width stroke band) with unit tests; `hit_test_local` on Border, Panel, Shape, TextBlock and Image.
- 22-test `tests/hit_test.rs` suite including the tracer, transform/clip/z-order/visibility/disabled cases and the ported Uno tests `Nested_Setup_HitTest`, `When_HitTestTranslatedElement`, `When_HitTestScaledElement`, `When_Fill_Null_Or_Transparent_HitTesting`, `When_Shapes_HitTesting` (12 shapes, 70 points).
- Two new upstream inventories with every row dispositioned (`Given_VisualTreeHelper.cs` 13 rows, `When_Shape.cs` 38 rows).

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer — hit-test walk and FindElementsInHostCoordinates** - `f2af8e7` (feat)
2. **Task 2: Shape geometry, clip and transform cases** - `c5d1d35` (feat)
3. **Task 3: Port upstream hit-testing tests and settle tracker rows** - `b041460` (test)

**Plan metadata:** (this commit) (docs: complete plan)

## TDD (Task 2)

- **RED:** the Task 2 tests were added to `crates/uno-element/tests/hit_test.rs` before the hooks existed; the suite compiled and failed on the planned assertions: `ellipse_fill_centre_hit_and_corner_miss` ("the filled centre is a hit"), `ellipse_stroke_only_hits_outline_not_centre`, `path_fill_rule_hole_even_odd_miss_and_non_zero_hit`, `panel_null_background_passes_through_and_background_is_hit` (4 failed, 11 passed).
- **GREEN:** `PathData::stroke_contains` + containment unit tests, and `hit_test_local` on Shape/Panel/TextBlock/Image made all 17 Task 2 tests pass.
- **REFACTOR:** none needed; clippy findings fixed in place.

## Files Created/Modified
- `crates/uno-element/src/hit_test.rs` - walk, `HitTarget`, clip checks, layout clip, z-order, public API
- `crates/uno-element/src/visual_tree_helper.rs` - `find_elements_in_host_coordinates_point/_rect`
- `crates/uno-props/src/class_vtable.rs` - `HitTestLocalFn` slot, `find_hit_test_local`
- `crates/uno-gfx/src/path_data.rs` - `fill_contains`, `stroke_contains`, flattening, unit tests
- `crates/uno-element/src/border.rs` - `border_hit_test_local`, rounded-rect containment
- `crates/uno-element/src/panel.rs`, `text_block.rs`, `image.rs`, `shapes/shape.rs` - content hooks
- `crates/uno-element/src/ui_element.rs` - `element_local_matrix` exposed crate-internally
- `crates/uno-element/src/framework_element.rs` - `margin` exposed crate-internally
- `crates/uno-element/tests/hit_test.rs` - 22-test suite (behaviour + ported upstream tests)
- `tools/xtask/src/port_status.rs` - extractor skips preprocessor lines between attributes and signature (+ unit test)
- `tracking/upstream-tests/uno/.../Given_VisualTreeHelper.cs.json`, `When_Shape.cs.json` - new inventories
- `tracking/deviations/05-01-hit-test-rect-sampling.md`, `05-01-z-index-hit-test-vs-composition.md`

## Decisions Made
- Layout clip uses WinUI `UpdateLayoutClip`'s rect (arrange slot minus margins, inverse alignment offset, intersected with the max-size box) instead of `(0, 0, render_size)`, so a `Stretch.None` shape that overflows its slot is not hit outside it (required by the ported `When_Shapes_HitTesting`).
- `include_all_elements` follows WinUI `InvisibleHitTestMode`: `IsHitTestVisible` bypassed and every element tests its arranged bounds; Visibility and enabled still apply.
- Z-order: hit testing sorts children by `Canvas.ZIndex` (stable); composition sync still uses collection order (pre-existing gap, recorded in `tracking/deviations/05-01-z-index-hit-test-vs-composition.md`).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Port-tracker extractor dropped tests with preprocessor directives**
- **Found during:** Task 3 (inventory capture)
- **Issue:** `extract_csharp_tests` in `tools/xtask/src/port_status.rs` stopped scanning at the first non-attribute line; `#if`/`#endif` between `[TestMethod]` and the signature hid 7 Given_VisualTreeHelper rows and `When_Shapes_HitTesting`, violating the tracker's "nothing silently dropped" rule.
- **Fix:** skip lines starting with `#` in the attribute scan; added `extracts_test_with_preprocessor_lines_between_attribute_and_method`.
- **Files modified:** `tools/xtask/src/port_status.rs`
- **Verification:** `cargo test -p xtask` (47 passed).
- **Committed in:** `b041460`

**2. [Rule 3 - Blocking] `cargo xtask port-status --capture` fails on pre-existing bad citations**
- **Found during:** Task 3 (capture)
- **Issue:** `--capture` validates every cited upstream path in the tree and fails on unrelated pre-existing citations that do not exist at the pins (`PropertyPathListener.cpp/.h`, `StateTrigger_Partial.cpp`, `Viewbox.cs`, `BindingExpression.cpp`, and several paths with trailing prose).
- **Fix:** the two new inventories were generated with the capture algorithm (git blob/`git show`, fixed extractor, sorted pretty JSON, trailing newline) rather than running the full capture; no unrelated files were modified. Recorded in deferred-items.
- **Verification:** `cargo xtask port-status --check --test-log target/workspace-test.log` exits 0 with 0 violations; only the two new files appear under `tracking/upstream-tests`.
- **Committed in:** `b041460`

---
**Total deviations:** 2 auto-fixed (1 bug, 1 blocking) + 2 recorded behaviour deviations (`05-01-hit-test-rect-sampling`, `05-01-z-index-hit-test-vs-composition`).
**Impact on plan:** None on scope; rect-overload precision and ZIndex-vs-render order are recorded for verification.

## Issues Encountered
- The worktree had no fetched `libSkiaSharp.dll`, so the full workspace test run initially failed on Skia-dependent suites (pre-existing environment gap). Re-running with `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` gave `cargo test --workspace --no-fail-fast` exit 0 (138 test binaries ok). The hit-test path itself never loads Skia.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- `hit_test_point` / `top_most_element_at` are the entry points pointer input (05-02..05-06) builds on; popup-root-first ordering is left for plan 05-19.
- Open items for later plans: popup rows (`awaiting:05-19`) and the x:Load ElementStub row (`awaiting:phase6`); composition sync still does not sort by `Canvas.ZIndex`.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: hit_test.rs (source + tests), path_data.rs, class_vtable.rs, visual_tree_helper.rs, border.rs, panel.rs, text_block.rs, image.rs, shapes/shape.rs, both inventories, deviations, SUMMARY.md
- Commits verified in history: f2af8e7, c5d1d35, b041460
- Gates: `cargo test -p uno-element --test hit_test` (22 passed), `cargo test -p uno-gfx` (3 containment tests passed), `cargo test -p uno-element --test layout` (9 passed), `cargo clippy --workspace --all-targets -- -D warnings` (clean), `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check` (exit 0), `cargo test --workspace --no-fail-fast` with `UNO_SKIA_LIB` (exit 0)

---
phase: 03-layout-composition-text-and-first-pixels
plan: 21
subsystem: rendering
tags: [shapes, geometry, stroke-styles, path-markup, stretch, golden, d-02, d-12, layt-07, t-03-46, t-03-47]

requires:
  - phase: 03
    provides: 03-19 Geometry base and RectangleGeometry; 03-20 brush_paint (paint_for, live brush owners); 03-03 uno-gfx StrokeStyle and the Skia geometry factory

provides:
  - uno_element::shapes (Shape, Rectangle, Ellipse, Line, Polyline, Polygon, Path) with Uno's Skia stretch layout and CompositionSpriteShape-style painting
  - Geometry family: EllipseGeometry, LineGeometry, PathGeometry (objects or parse_geometry markup), PathFigure(+Collection), all path segments (+PathSegmentCollection), GeometryGroup(+GeometryCollection), PointCollection, DoubleCollection
  - GeometryCollections (one non-generic collection API over Value for the five geometry collections)
  - geometry change notification (weak parent links, one on_property_changed per class) that re-measures the using Shape
  - geometry::tight_bounds (BoundsGeometrySink: on-curve extrema of quads, cubics and arcs)
  - uno-gfx-skia stroke caps: AddCustomCaps and FixDashEndpointCaps
  - shapes-stretch layout oracle (4 scales) and shapes-basic Uno goldens (100%, 150%)

affects: [03-22 ImageBrush (Path fill with an ImageBrush test awaits it), 03-23 combined scene, phase 7 (panel border painting, ScrollViewer, CompositionViewBox dispositions)]

actuals:
  tokens: 78400
  tasks: 3
  commits: 3
  plan_head_before: e100ffdfceed1d25fb86ceb5605a6f43f3983c6d
  plan_head_after: c7def67b083cadd28d124c46a91b7f1037389e26

tech-stack:
  added: []
  patterns:
    - "Shapes store what to draw at arrange (outline, stretch scale, layout-rounded offset; Uno Shape.Render) and paint it at record time: solid fill draws the path, other brushes clip to it and fill its bounds; the stroke fills GetStrokeFillGeometry(StrokeStyle)"
    - "Every geometry-family object carries one GeometryNode class data (weak self, weak parents, items for collections, parsed markup); property and collection changes walk the parent links to the Shape and invalidate its measure"
    - "Concrete shape vtables name shape_default_value: the property system consults only the object's own class default hook (Stretch defaults to Fill for Rectangle/Ellipse)"
    - "Absolute-shape stretch arithmetic in f64 (Uno), element boundary f32 (D-01); WinUI's MeasureCore floor applied by FrameworkElement"

key-files:
  created:
    - crates/uno-element/src/shapes/mod.rs
    - crates/uno-element/src/shapes/shape.rs
    - crates/uno-element/src/shapes/rectangle.rs
    - crates/uno-element/src/shapes/ellipse.rs
    - crates/uno-element/src/shapes/line.rs
    - crates/uno-element/src/shapes/polyline.rs
    - crates/uno-element/src/shapes/polygon.rs
    - crates/uno-element/src/shapes/path.rs
    - crates/uno-element/src/ellipse_geometry.rs
    - crates/uno-element/src/line_geometry.rs
    - crates/uno-element/src/path_geometry.rs
    - crates/uno-element/src/path_figure.rs
    - crates/uno-element/src/path_segments.rs
    - crates/uno-element/src/geometry_group.rs
    - crates/uno-element/src/point_collection.rs
    - crates/uno-element/src/double_collection.rs
    - crates/uno-element/tests/shapes.rs
    - crates/uno-host-headless/tests/goldens_shapes.rs
    - tools/oracles/layout-oracle/Scenes/ShapeScenes.cs
    - tools/oracles/uno-capture/Scenes/ShapesScene.cs
    - tests/oracle/layout/shapes-stretch@{1.00,1.25,1.50,1.75}.json
    - tests/golden/shapes-basic-{100,150}.png/.json
    - tracking/deviations/03-21-shapes.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/{Given_Path,Given_Path_FillRule,Given_Rectangle,Given_Ellipse,Given_ShapesMeasure_UITest}.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_PathMarkupParser.cs.json
  modified:
    - crates/uno-element/src/geometry.rs
    - crates/uno-element/src/rectangle_geometry.rs
    - crates/uno-element/src/transform.rs
    - crates/uno-element/src/brush_paint.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-gfx-skia/src/skia_geometry_factory.rs
    - crates/uno-host-headless/tests/support/mod.rs
    - tracking/upstream-tests (Given_ShapeVisual, Given_Border, Given_Grid, Given_SolidColorBrush_UITest: awaiting:03-21 sweep)

key-decisions:
  - "Shape layout follows Uno's Skia shape layout (the oracle and pixel reference), which mirrors WinUI's rules; where the WinUI f32 chain disagrees by a device pixel (MeasureCore's available-size floor, half-pixel offsets) the tests assert the WinUI value with D-02 overrides"
  - "Polygon/Polyline follow WinUI: the polygon figure is closed and both honour FillRule; Uno always fills EvenOdd and leaves the polygon open (D-02, golden exclusion for the Nonzero star)"
  - "Path markup becomes a PathGeometry carrying the uno_types::parse_geometry result (WinUI CPathGeometry::ParseGeometry), not Uno's internal StreamGeometry; no second parser"
  - "Geometry change notification uses weak parent links in one GeometryNode class data and the existing per-class on_property_changed hook; transforms notify geometry owners through the existing transform owner list"
  - "Path bounds are computed in Rust (tight_bounds, the BoundsGeometrySink rule) so measure needs no drawing backend"
  - "Panel BorderBrush/BorderThickness/CornerRadius painting is not done here (it is a Border-painting refactor, not shape stroke work); When_SolidColorBrush_Color_Changed is re-dispositioned to awaiting:phase7:panel-border-painting"

requirements-completed: [LAYT-07]

coverage:
  - id: D1
    description: "Rectangle, Ellipse, Line, Polyline, Polygon and Path with Stretch None/Fill/Uniform/UniformToFill, StrokeThickness 3.5, fixed and auto slots match the Uno layout oracle at 100/125/150/175% (16 desired sizes and 5 offsets asserted at the WinUI value, D-02)"
    requirement: LAYT-07
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/shapes.rs#rectangle_matches_oracle, #ellipse_matches_oracle, #line_matches_oracle, #polyline_matches_oracle, #polygon_matches_oracle, #path_markup_matches_oracle"
        status: pass
    human_judgment: false
  - id: D2
    description: "Geometry family and markup: markup and object PathGeometry produce the same path and bounds; IsFilled figures; geometry and GeometryGroup child transforms; GeometryGroup FillRule; Polygon EvenOdd/Nonzero; segment, Data, transform and Points changes re-measure; non-finite coordinates and bad markup rejected (T-03-46)"
    requirement: LAYT-07
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/shapes.rs#path_markup_and_object_geometry_have_equal_bounds, #polygon_even_odd_leaves_hole_and_nonzero_fills_it, #geometry_group_combines_children_with_its_fill_rule, #data_change_remeasure, #polyline_points_change_remeasures, #when_geometry_transform_changed_at_runtime, #geometry_rejects_non_finite_coordinates"
        status: pass
      - kind: other
        ref: "git grep -n 'fn parse_geometry' -- crates | wc -l == 1"
        status: pass
    human_judgment: false
  - id: D3
    description: "Stroke styles: dash arrays in stroke-thickness units, round dash caps, flat start/end caps at dashed figure ends, different start/end caps, all-zero dash arrays stroke solid (T-03-47); live brush repaint through brush_paint"
    requirement: LAYT-07
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/shapes.rs#line_dash_array_is_in_stroke_thickness_units, #line_dash_all_zero_array_strokes_solid, #line_start_and_end_caps_can_differ, #rectangle_fill_and_stroke_pixels"
        status: pass
    human_judgment: false
  - id: D4
    description: "Translated Uno tests: Given_Path (10 of 11), Given_Path_FillRule (2), Given_Rectangle (3, all DataRows), Given_Ellipse (3), Given_PathMarkupParser (8), plus Given_Grid.When_Negative_Margin_Should_Not_Clip, When_RenderTransform_Ensure_Correct_Clipping and Given_Border.When_CornerRadius"
    requirement: LAYT-07
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/test.log exit 0; the six tracker files contain no undecided"
        status: pass
    human_judgment: false
  - id: D5
    description: "shapes-basic golden matches Uno at 100% and 150% (0 differing pixels outside the documented Nonzero-polygon exclusion); all 13 goldens pass"
    requirement: LAYT-07
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-headless --test goldens_shapes; cargo xtask image-diff --all (13 PASS, 0 FAIL)"
        status: pass
    human_judgment: false

duration: 150 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [21]: Shapes and Geometry Summary

**Rectangle, Ellipse, Line, Polyline, Polygon and Path lay out like Uno at four scales and paint like Uno at 100% and 150%. The full WinUI Geometry family (markup through the one existing parser) re-measures its shape when anything inside it changes.**

## Performance

- **Duration:** ~150 min
- **Completed:** 2026-12-16
- **Tasks:** 3 (3 commits)
- **Files:** 49 changed (9656 insertions, 34 deletions, plus two LFS goldens)

## Accomplishments

- **Shape base** (`shapes/shape.rs`): Fill/Stroke via `brush_paint` (live repaint), StrokeThickness, StrokeDashArray/Offset/Cap, Start/EndLineCap, LineJoin, MiterLimit and Stretch. Stretch defaults to Fill for Rectangle and Ellipse. The relative layout (Rectangle, Ellipse) and absolute layout (Line, Polyline, Polygon, Path) are Uno's Skia `MeasureRelativeShape`/`ArrangeRelativeShape`/`MeasureAbsoluteShape`/`ArrangeAbsoluteShape`/`GetStretchMetrics`. Arrange stores the outline, the stretch scale (geometry only, never the stroke) and the layout-rounded offset. The record hook paints them as `CompositionSpriteShape.Paint` does. The stroke is drawn `LayoutRound(StrokeThickness)` wide, and dashes are multiples of the declared thickness.
- **Geometry family:** EllipseGeometry (kappa cubics from 3 o'clock), LineGeometry, PathGeometry (figures, or markup parsed by `uno_types::parse_geometry`, with F0/F1 setting FillRule), PathFigure/PathFigureCollection, every segment class plus PathSegmentCollection in one `path_segments.rs` (WinUI `segment.cpp`), GeometryGroup/GeometryCollection, and PointCollection/DoubleCollection. `GeometryCollections` is one non-generic collection API for all five geometry collections.
- **Change propagation:** each geometry object holds weak links to its users. Changing a property, a collection item or a geometry `Transform` walks those links to the Shape and invalidates its measure. When `Path.Data` is replaced, the old geometry stops reaching the path.
- **`tight_bounds`:** on-curve bounds that cover the extrema of quadratic and cubic curves and arcs (SVG endpoint-to-center conversion), so measuring needs no Skia.
- **Skia stroke caps** (`uno-gfx-skia`): ported `AddCustomCaps` (different start/end caps, or Triangle) and `FixDashEndpointCaps`. A dashed figure now ends in its start/end caps, not the dash cap, as WinUI draws it. This fixed the only golden difference in the dashed line.
- **Tests:** 51 `shapes` tests: the oracle tests for all six kinds, the plan behaviours, and the translated Uno suites: Given_Path 10, Given_Path_FillRule 2, Given_Rectangle 3 (every DataRow), Given_Ellipse 3 and Given_PathMarkupParser 8. Also ported: two Given_Grid tests and Given_Border.When_CornerRadius, which were waiting for shapes.
- **Goldens:** `shapes-basic` (260x180). It shows a rounded Rectangle, an Ellipse, a dashed Line with round dash caps, a miter Polyline, EvenOdd/Nonzero stars, a markup Path with arcs and Beziers, an EvenOdd GeometryGroup, and Uniform-stretched Path and Ellipse. Captured from Uno at 1.0 and 1.5, with 0 differing pixels outside one documented exclusion.

## Task Commits

1. **Task 1 (tracer): Shape base and Rectangle** - `c19b1d4` (feat). The tracer gate re-ran `cargo test -p uno-element --test shapes rectangle`: 3 passed.
2. **Task 2: Ellipse, Line, Polyline, Polygon, Path and geometries** - `2241c12` (feat)
3. **Task 3: shapes golden at 100% and 150%** - `c7def67` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Border bottom-left corner used the x radius for y**
- **Found during:** Task 2 (porting `Given_Border.When_CornerRadius`)
- **Issue:** `border.rs corner_radii` built `bottom_left: (left_bottom, left_bottom)`, while Uno's `CornerRadius.GetRadii` builds `(leftBottomArc, bottomLeftArc)`. With oversized radii, Skia then scaled every radius down, so a CornerRadius(200) Border on 200x100 was not the ellipse that WinUI and Uno draw (11.6% of pixels differed).
- **Fix:** `y: bottom_left`. border-basic (CornerRadius 8,4,12,0) and every other golden still match with 0 differing pixels.
- **Commit:** `2241c12`

**2. [Rule 1 - Bug] Dashed strokes put dash caps on the figure ends; different start/end caps were ignored**
- **Found during:** Task 3 (golden diff at both ends of the dashed line)
- **Fix:** ported Uno's `AddCustomCaps`, `FixDashEndpointCaps`, `BuildCapPath`, `BuildHalfPlaneCutter`, `IsPositionInDash` and `GetEndpointDashState` into `crates/uno-gfx-skia/src/skia_geometry_factory.rs`, the file that already cites `SkiaGeometrySource2D.Stroke.cs`. `sk_pathmeasure_*`, `sk_pathop_op` and `sk_pathbuilder_add_arc/add_poly` are in the existing bindings.
- **Verification:** the golden line matches, and `line_start_and_end_caps_can_differ` passes.
- **Commit:** `c7def67`

**3. [Rule 3 - Blocking] Default-value hook on every concrete shape**
- **Issue:** the property system calls only the object's own class `default_value` hook, so a hook on `Shape` alone left Rectangle's Stretch at None and nothing was drawn.
- **Fix:** each concrete shape vtable names `shape_default_value`.
- **Commit:** `c19b1d4`

**4. [Rule 3 - Blocking] `framework_element::get_min_max` made `pub(crate)`**
- `MeasureAbsoluteShape`'s "AtLeast(GetMinMax().min)" workaround needs the same rounded minimum as FrameworkElement.
- **Commit:** `2241c12`

**5. [Rule 3 - Blocking] port-status capture header normalization (temporary, not committed)**
- The capture needed the same seven pre-existing header lines dropped as in 03-19 and 03-20. A script dropped them and restored them byte for byte. The unrelated rewrites of `Given_ContentPresenter.cs.json` and the unit-test `Given_Grid.cs.json` were reverted.

### Plan notes

- **Layout source:** the plan says "stretch math verbatim" from `shape.cpp`. The oracle and goldens come from Uno, and Uno's Skia shape layout is a different (WPF-derived) implementation that matches WinUI's results, so the port follows Uno's code and cites both. The absolute-shape stretch arithmetic runs in `f64` as Uno's does, so render sizes match to the bit. Where WinUI's `f32` `MeasureCore` floor or a half-pixel tie gives a different device pixel, 16 desired sizes and 5 offsets assert the WinUI value (D-02, `tracking/deviations/03-21-shapes.md`).
- **Polygon/Polyline:** these follow WinUI: the polygon is closed and `FillRule` is honoured. Uno always fills EvenOdd, so the golden excludes the Nonzero star's inner pentagon (`[67,73,85,91]` at 100%, `[101,109,127,135]` at 150%). The exclusion reason cites polygon.cpp, Polygon.cs and StreamGeometry.cs.
- **Uno StreamGeometry tests:** `When_StreamGeometry_PolyBezierTo_Renders`, `..._PolyQuadraticBezierTo_Renders` and `When_EllipseGeometry_To_StreamGeometry_Round_Trips` use Uno's internal StreamGeometry. They are translated to the WinUI object model (PolyBezierSegment, PolyQuadraticBezierSegment, EllipseGeometry), keeping the same asserts.
- **When_RenderTransform_Ensure_Correct_Clipping:** the upstream red bounds stop at y = 239 while the rotated circle reaches y = 244. That shows the upstream render target is 240 px tall, so the test window is 300x240.
- **When_CornerRadius:** `ImageAssert.AreSimilarAsync(threshold 0.7)` is approximated as "at most 1% of pixels differ by more than 30% of a channel".
- **File layout:** `point_collection.rs` and `double_collection.rs` were added (WinUI `components/Collection/{Point,Double}Collection.cpp`). `path_figure.rs` also holds PathFigureCollection (WinUI `figure.cpp`), and `geometry_group.rs` holds GeometryCollection.
- **TDD:** the plan type is `execute` and the TDD gate is not active. Task 2's tests landed with the implementation in one commit, the same convention as 03-19 and 03-20.

### Tracker dispositions

- Ported: every test in Given_Rectangle, Given_Ellipse and Given_PathMarkupParser, and 10 of 11 in Given_Path. Given_Path_FillRule's two tests are ported as `when_non_zero_fills_nested_region` and `when_even_odd_holes_nested_region`, but the capture inventories none of them; its JSON has an empty test list.
- `Given_Path.When_PathGeometry_Figures_Not_Filled_ImageBrush` -> `awaiting:03-22:image-brush`.
- `Given_ShapesMeasure_UITest.When_Collapsed_Shape_In_Small_ScrollViewer` -> `awaiting:phase7:scroll-viewer`. Its layout half is covered by `collapsed_shape_measures_to_zero`.
- Swept `awaiting:03-21` entries:
  - `Given_Grid.When_Negative_Margin_Should_Not_Clip`, `Given_Grid.When_RenderTransform_Ensure_Correct_Clipping` and `Given_Border.When_CornerRadius` are now ported.
  - `Given_ShapeVisual.When_ShapeVisual_ViewBox_*` (x2) -> `awaiting:phase7:composition-viewbox`. They test the composition `ShapeVisual.ViewBox`, which has no port yet, not XAML shapes.
  - `Given_SolidColorBrush_UITest.When_SolidColorBrush_Color_Changed` -> `awaiting:phase7:panel-border-painting` (orchestrator note). It needs Grid BorderBrush/BorderThickness/CornerRadius painting, which means generalizing Border's BorderVisual painting to the panels, not shape stroke work. Its Ellipse stroke and fill halves are covered by the shapes tests, and its Border half by 03-20's criterion-3 test.
- No `awaiting:03-21` entries remain.

## Issues Encountered

- libSkiaSharp was copied from the main checkout's gitignored `.cache/nuget` into the worktree, as in earlier plans.
- The goldens were captured with the local Uno checkout at the pin (`2644c82a6f`): `dotnet run --project tools/oracles/uno-capture -c Release -- --scene shapes-basic --scale {1,1.5}`. The layout oracle came from `tools/oracles/layout-oracle/run.ps1 -Scene shapes-stretch`.

## Deferred Issues

Logged in `deferred-items.md`:
- `geometry::rounded_rectangle_path` (03-19, used by RectangleGeometry clips) places its control points at `(1-kappa)*r` instead of Uno's `kappa*r`. No golden covers it.
- Uno Skia stroke post-processing still unported: Triangle caps on interior dash ends, WinUI's clipped miter joins (Skia bevels when a join passes the miter limit), and the dash measure resolution.
- The pre-existing `port-status --capture` header defects.

## Known Stubs

None.

## Threat Flags

None. T-03-46: `node_validate_set` refuses non-finite F64/Point/Size/Rect values on every geometry class. `GeometryCollections` refuses non-finite points and doubles. Malformed markup returns `ConvertError` (`geometry_rejects_non_finite_coordinates`). T-03-47: a negative or all-zero dash array strokes solid (`line_dash_all_zero_array_strokes_solid`).

## Next Phase Readiness

- 03-22: an ImageBrush fill on a Path goes through the same `paint_for` path (`Paint::Shader` clips to the fill geometry). The awaiting test is `When_PathGeometry_Figures_Not_Filled_ImageBrush`.
- 03-23: shapes are available for the combined scene.
- Gates: `cargo test --workspace --no-fail-fast` (exit 0, 984 tests passed), `cargo clippy --workspace --all-targets -- -D warnings` (exit 0), `cargo xtask port-status --check --test-log target/test.log` (exit 0), `cargo xtask image-diff --all` (13 PASS), and `stub-gate`, `skia-gate` and `core-purity` (exit 0).

## Self-Check: PASSED

- Created files exist on disk: the eight `shapes/` modules, the eight geometry/collection modules, `tests/shapes.rs`, `goldens_shapes.rs`, `ShapeScenes.cs`, `ShapesScene.cs`, the four oracle JSONs, the four golden files, the six tracker JSONs and the deviation record.
- Commits `c19b1d4`, `2241c12` and `c7def67` are ancestors of HEAD (`git rev-list --count e100ffd..HEAD == 3`).
- Acceptance checks:
  - 4 `shapes-stretch@*.json` files.
  - `shapes -- --list` includes `rectangle_matches_oracle`, `ellipse_matches_oracle`, `line_dash_array_is_in_stroke_thickness_units`, `polyline_matches_oracle`, `polygon_even_odd_leaves_hole_and_nonzero_fills_it`, `path_markup_matches_oracle`, `geometry_group_combines_children_with_its_fill_rule` and `data_change_remeasure`.
  - `git grep -n 'fn parse_geometry' -- crates | wc -l` is 1.
  - The six tracker files contain no `undecided`.
  - `image-diff --all` lists shapes-basic-100 and shapes-basic-150 as PASS.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

# Plan 03-21 shape and geometry deviations (D-02)

## Layout

`shapes-stretch` matches the Uno oracle at 1.00/1.25/1.50/1.75 for every Rectangle and Ellipse
node and for the absolute shapes (Line, Polyline, Polygon, Path) except the nodes below, where the
Rust test asserts the WinUI value (`winui_override` in `crates/uno-element/tests/shapes.rs`).

kind: behaviour
files: crates/uno-element/src/shapes/shape.rs, crates/uno-element/tests/shapes.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:1544-1567
reason: WinUI's CFrameworkElement::MeasureCore floors the available size to device pixels before MeasureOverride (30 * 1.25 = 37.5 -> 37 -> 29.6); Uno's FrameworkElement.MeasureCore (uno@2644c82a6f src/Uno.UI/UI/Xaml/FrameworkElement.Layout.cs:301-315) does not. Absolute shapes with Stretch Fill/Uniform/UniformToFill measured in the fixed 40x30 slot therefore size to 29.6 (1.25) and 29.714285 (1.75) high in the port and to 30.4/30.285715 in Uno.
evidence: `line_matches_oracle`, `polyline_matches_oracle`, `polygon_matches_oracle` and `path_markup_matches_oracle` override 16 desired sizes (and one dependent offset, polygon_uniform_fixed at 1.25: 200.8 instead of 201.6) to the floored values.

kind: behaviour
files: crates/uno-element/tests/shapes.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:2096-2131
reason: Two Uniform shapes centre on an exact half device pixel. In f32 (WinUI XFLOAT) 80 + (30 - 25.333334) / 2 = 82.33333 multiplies to 123.5 at 1.5 and XcpRound gives 124 (82.666664); Uno's f64 lands at 123.49999 and rounds to 123 (82.0). The same happens for path_uniform at 1.75 (202.85715 vs 203.42857).
evidence: `winui_override` entries for line_uniform_auto/line_uniform_fixed at 1.5 and path_uniform_auto/path_uniform_fixed at 1.75.

kind: behaviour
files: crates/uno-element/src/shapes/shape.rs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Shape.layout.cs:71-205
reason: The absolute-shape stretch arithmetic (MeasureAbsoluteShape, GetStretchMetrics) runs in f64 as Uno's does, with the f32 path bounds widened, so render sizes such as 23.777779 and 32.17857 match the oracle bit for bit; WinUI's shape.cpp computes in f32 and differs in the last place. The element boundary stays f32 (D-01).
evidence: `path_markup_matches_oracle`, `polygon_matches_oracle` (render sizes match exactly).

## Geometry

kind: behaviour
files: crates/uno-element/src/shapes/polygon.rs, crates/uno-element/src/shapes/polyline.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/polygon.cpp:9-70
reason: WinUI's CPolygon closes its figure (DrawLines fIsClosed TRUE) and fills with m_nFillRule; CPolyline also takes FillRule. Uno's Polygon.GetPath (uno@2644c82a6f src/Uno.UI/UI/Xaml/Shapes/Polygon.cs:58-73) adds a line back to the first point without closing the figure and builds a StreamGeometry whose fill rule is always EvenOdd. The port follows WinUI, so a Polygon's first vertex gets a line join instead of two caps and Polygon/Polyline FillRule Nonzero fills self-intersections.
evidence: `polygon_even_odd_leaves_hole_and_nonzero_fills_it`; the shapes-basic golden excludes the Nonzero polygon (see its sidecar).

kind: behaviour
files: crates/uno-element/src/path_geometry.rs
upstream: uno@2644c82a6f src/Uno.UI/Media/Parsers.cs:7-18
reason: Uno converts path markup to its internal StreamGeometry; WinUI's string conversion produces a PathGeometry holding the parsed path data (CPathGeometry::ParseGeometry). The port follows WinUI: `PathGeometry::parse` keeps the `uno_types::parse_geometry` result on the geometry and sets FillRule from the F0/F1 prefix.
evidence: `when_path_fill_rule_f0_is_even_odd`, `when_path_fill_rule_f1_is_nonzero` (Given_PathMarkupParser translated to PathGeometry.FillRule).

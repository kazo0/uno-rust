kind: behaviour
files: crates/uno-element/src/hit_test.rs, crates/uno-element/tests/hit_test.rs
upstream: winui@14364e6c src/dxaml/xcp/core/core/elements/uielement.cpp:5656-5790
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/VisualTreeHelper.cpp:250-302
reason: WinUI's rect overload builds a HitTestPolygon and tests exact polygon/geometry intersection. The port's rect overload transforms the rect's corners into each element's local space (axis-aligned bounding box) and tests containment with the element's point hit-test hook and clip geometry at the centre, four corners and four edge midpoints. Point hit testing (the pointer-input path and every ported Uno test) is exact.
evidence: crates/uno-element/tests/hit_test.rs (the point-based suite) and crates/uno-element/src/hit_test.rs HitTarget::sample_points.

# Plan 03-17 RelativePanel and VariableSizedWrapGrid deviations (D-02, D-21)

`relativepanel-constraints` matches the Uno oracle exactly at 1.00/1.25/1.50/1.75 with no D-02
overrides. `vswg-spans` matches exactly except five `actual_offset` fields where WinUI's f32
arithmetic lands just below/above a half-device-pixel tie and Uno's f64 arithmetic rounds the
other way; the Rust test asserts the WinUI value with `assert_node_override` (D-02) and the
arithmetic is quoted below.

The plan's Task 2 behavior text described a constraint naming an element outside the panel as
"ignored as WinUI does". WinUI's `RPGraph.cpp:252-325` actually fails the measure with
`AG_E_RELATIVEPANEL_NAME_NOT_FOUND` (a string name matching no child) or
`AG_E_RELATIVEPANEL_REF_NOT_FOUND` (a direct element reference that is not a child), and Uno
throws `InvalidOperationException` for the same two cases; the port follows WinUI (PROJECT.md
source-of-truth rule) and maps them to `LayoutError` variants.

kind: behaviour
files: crates/uno-element/src/rp_graph.rs, crates/uno-element/src/relative_panel.rs, crates/uno-element/src/layout_manager.rs
upstream: winui@14364e6c src/dxaml/xcp/components/relativepanel/lib/RPGraph.cpp:252-325
reason: A constraint naming no child or referencing an element outside the panel is WinUI's AG_E_RELATIVEPANEL_NAME_NOT_FOUND / AG_E_RELATIVEPANEL_REF_NOT_FOUND error, not an ignored constraint; the Rust measure override has no Result return, so the error is recorded and reported by update_layout as LayoutError::RelativePanelNameNotFound / RelativePanelReferenceNotFound.
evidence: `constraint_outside_panel_errors` asserts both LayoutError variants for a missing name and a reference to a Border that is not a child of the panel.

kind: behaviour
files: crates/uno-element/src/rp_graph.rs, crates/uno-element/src/relative_panel.rs, crates/uno-element/src/layout_manager.rs
upstream: winui@14364e6c src/dxaml/xcp/components/relativepanel/lib/RPGraph.cpp:1107-1117
reason: WinUI's MeasureNode fails with E_FAIL and AG_E_RELATIVEPANEL_CIRCULAR_DEP when a node is already pending; Rust reports LayoutError::RelativePanelCircularDependency from update_layout and returns 0x0 desired size without recursing further.
evidence: `circular_dependency_errors_without_hanging` covers both A LeftOf B / B LeftOf A and a self-reference (the edge-probe case) and completes.

kind: behaviour
files: crates/uno-element/src/variable_sized_wrap_grid.rs
upstream: winui@14364e6c src/dxaml/xcp/dxaml/lib/VariableSizedWrapGrid_Partial.cpp:335-442, winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp:1728-2027
reason: VSWG computes in doubles like WinUI's dxaml layer, but the core Arrange/Measure boundary is f32 (D-01), so the child offset is computed in f32 while Uno's f64 oracle keeps extra precision; at half-device-pixel ties the widened f32 is just below/above the exact decimal and LayoutRound rounds the other way.
evidence: `vswg_spans_matches_oracle` overrides five offsets: 1.25 v_i0 offset.y = 47.2 (22.4f32 + (60 - 9.6000004f32) / 2 = 47.599998f32 -> *1.25 = 59.499998 -> 59 -> 47.2; Uno 47.6 * 1.25 = 59.5 -> 60 -> 48.0); 1.25 h_i0 offset.y = 144.8 (120 + (60 - 9.6000004f32) / 2 = 145.199997f32 -> *1.25 = 181.499996 -> 181 -> 144.8); 1.25 h_i5 offset.x = 131.2 (117.6f32 + (40.8f32 - 14.4f32) / 2 = 130.800003f32 -> *1.25 = 163.500004 -> 164 -> 131.2; Uno 130.8 * 1.25 = 163.49999999999997 -> 163 -> 130.4); 1.75 h_i1 offset.y = 130.85715 (120 + (30.285715f32 - 8) / 2 = 131.142857f32 -> *1.75 = 229.499999 -> 229 -> 130.85715); 1.75 h_i3 offset.x = 92.0 (76.571426f32 + (40.57143f32 - 10.285714f32) / 2 = 91.714287f32 -> *1.75 = 160.500002 -> 161 -> 92.0).

## WrapGrid deferral (D-21)

Uno has no `WrapGrid` test file at `2644c82a6f`; `WrapGrid` is an `OrientedVirtualizingPanel`
items host and its class moves to LAYT-03 in Phase 7. This plan ports only the shared
`WrapGrid.ComputeAlignmentOffsets` helper into `crates/uno-element/src/wrap_grid.rs`.

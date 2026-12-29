---
phase: 03-layout-composition-text-and-first-pixels
plan: 17
subsystem: panel-layout
tags: [layout, relativepanel, constraint-graph, variablesizedwrapgrid, occupancy-map, wrapgrid-alignment, f32, layout-rounding, oracle, d-01, d-02, d-03, d-12, d-14, d-21, layt-02, t-03-38, t-03-39]

requires:
  - phase: 03
    provides: 03-04 LayoutStorage, UIElement measure/arrange wrappers, FrameworkElement MeasureCore/ArrangeCore, oracle test support
  - phase: 03
    provides: 03-06 update_layout loop, dirty-path invalidation, SizeChanged
  - phase: 03
    provides: 03-09 Border/StackPanel/Canvas layout and border helpers
  - phase: 03
    provides: 03-15 Grid panel pattern, PanelData.extra, attached-property parent invalidation
  - phase: 02
    provides: UIElement..Panel object model, UIElementCollection, API-model property metadata (TYPE_RELATIVEPANEL = 414, TYPE_VARIABLESIZEDWRAPGRID = 470)

provides:
  - uno_element::RelativePanel (port of WinUI RelativePanel.cpp), RPGraph (RPGraph.cpp) and RPNode (RPNode.cpp)
  - RelativePanel circular/name/reference errors mapped to LayoutError (T-03-38)
  - relativepanel-constraints oracle scene at 1.00/1.25/1.50/1.75
  - crates/uno-element/tests/panels_relative.rs (36 tests: oracle + edge cases + translated Uno suites)
  - uno_element::VariableSizedWrapGrid (VariableSizedWrapGrid_Partial.cpp), OccupancyBlock/OccupancyMap (VariableSizedWrapGrid_OccupancyMap.cpp) and WrapGrid::ComputeAlignmentOffsets helper (D-21)
  - vswg-spans oracle scene at 1.00/1.25/1.50/1.75 with five D-02 f32 offset overrides
  - crates/uno-element/tests/panels_vswg.rs (8 tests: oracle + span/max/NaN/alignment behaviour + translated Uno integration suite)
  - four upstream test inventories (3 RelativePanel + 1 VSWG) all ported; tracking/deviations/03-17-relativepanel-vswg.md

affects: [03-18 presenters, 03-20 brushes, 03-23 combined scene, Phase 7 WrapGrid (LAYT-03), milestone-two C# projection]

actuals:
  tokens: 78017
  tasks: 3
  commits: 4
  plan_head_before: 39c780dbd161323bf5658cd8cccb534ec0cc757c
  plan_head_after: 4915b73bbc0d8a6feeb45539edd16aa17ae6618d

tech-stack:
  added: []
  patterns:
    - "RPNode stores neighbour indices into RPGraph's Vec<RPNode> instead of WinUI's raw RPNode* pointers, keeping the graph safe Rust with the same constraint/state bits and traversal order"
    - "RelativePanel graph errors (cycle, unknown name, non-child reference) are recorded in a thread-local pending layout error and reported by update_layout as LayoutError variants because measure_override returns SizeF"
    - "VariableSizedWrapGrid computes in f64 like WinUI's dxaml layer and converts to f32 only at the UIElement Measure/Arrange boundary (D-01)"
    - "VSWG occupancy blocks grow in BLOCK_SIZE (50) column blocks with span clamping to maxRow/maxCol (T-03-39)"
    - "Attached RelativePanel.* and VSWG RowSpan/ColumnSpan changes invalidate the parent panel's measure in ui_element_property_changed (Uno OnPositioningChanged / WinUI OnPropertyChanged2)"
    - "Oracle tests handle items the occupancy map never placed: no layout slot, compare desired size and zero offset/render (Uno GetLayoutSlot default)"

key-files:
  created:
    - crates/uno-element/src/relative_panel.rs
    - crates/uno-element/src/rp_graph.rs
    - crates/uno-element/src/rp_node.rs
    - crates/uno-element/src/variable_sized_wrap_grid.rs
    - crates/uno-element/src/variable_sized_wrap_grid_occupancy_map.rs
    - crates/uno-element/src/wrap_grid.rs
    - crates/uno-element/tests/panels_relative.rs
    - crates/uno-element/tests/panels_vswg.rs
    - tools/oracles/layout-oracle/Scenes/RelativePanelScenes.cs
    - tools/oracles/layout-oracle/Scenes/VariableSizedWrapGridScenes.cs
    - tests/oracle/layout/relativepanel-constraints@{1.00,1.25,1.50,1.75}.json
    - tests/oracle/layout/vswg-spans@{1.00,1.25,1.50,1.75}.json
    - tracking/deviations/03-17-relativepanel-vswg.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_RelativePanel.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/RelativePanelUnitTests.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/RelativePanelTests/Given_RelativePanel.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/IntegrationTests/dxaml/controls/variablesizedwrapgrid/VariableSizedWrapGridIntegrationTests.cs.json
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/layout_manager.rs
    - .planning/phases/03-layout-composition-text-and-first-pixels/deferred-items.md

key-decisions:
  - "RelativePanel graph errors follow WinUI's RPGraph.cpp (AG_E_RELATIVEPANEL_CIRCULAR_DEP / NAME_NOT_FOUND / REF_NOT_FOUND) rather than the plan's 'ignored' wording for out-of-panel constraints; mapped to LayoutError variants and recorded in tracking/deviations/03-17-relativepanel-vswg.md"
  - "RelativePanel oracle matches Uno exactly at all four scales with no D-02 overrides"
  - "VSWG computes in f64 at the dxaml boundary; five sub-pixel offset ties differ from Uno's f64 oracle and assert the WinUI f32 value with documented arithmetic (D-02)"
  - "WrapGrid class remains Phase 7 (LAYT-03, D-21); wrap_grid.rs carries only ComputeAlignmentOffsets and a header stating the deferral"
  - "Uno has no WrapGrid test file at 2644c82a6f; WrapGrid class -> LAYT-03 Phase 7 (D-21)"

patterns-established:
  - "Graph unit tests drive RPGraph/RPNode directly with fixed-size FrameworkElement nodes and assert measure_rect/arrange_rect, matching Uno's RelativePanelUnitTests"
  - "Oracle scenes that include unarranged items assert desired size + zero offset/render when layout_slot is absent"
  - "Thread-local pending layout error lets Result-less measure/arrange overrides surface WinUI AG_E_* errors through update_layout"

requirements-completed: [LAYT-02]

coverage:
  - id: D1
    description: "RelativePanel ports RelativePanel.cpp/RPGraph.cpp/RPNode.cpp: constraint graph, measure/arrange in graph order, border/padding, string-name and direct-reference constraints; relativepanel-constraints oracle matches at 100/125/150/175%"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_relative.rs#relativepanel_constraints_matches_oracle"
        status: pass
      - kind: other
        ref: "tests/oracle/layout/relativepanel-constraints@{1.00,1.25,1.50,1.75}.json (4 files)"
        status: pass
    human_judgment: false
  - id: D2
    description: "RelativePanel cycles, unknown names and out-of-panel references report LayoutError without hanging; collapsed siblings participate; all three Uno RelativePanel test files are ported (36 tests passing)"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_relative.rs (36 passed); cargo test -p uno-element --test panels_relative"
        status: pass
      - kind: other
        ref: "3 tracker JSONs: RuntimeTests Given_RelativePanel 4 ported, RelativePanelUnitTests 27 ported, UnitTests Given_RelativePanel 1 ported; no undecided"
        status: pass
    human_judgment: false
  - id: D3
    description: "VariableSizedWrapGrid ports ComputeBounds/MeasureOverride/ArrangeOverride and OccupancyMap; WrapGrid alignment helper; vswg-spans oracle matches at four scales (five documented D-02 offset ties); span/max-rows/NaN/alignment behaviour and translated Uno integration suite pass"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_vswg.rs (8 passed): vswg_spans_matches_oracle, span_occupancy_flows_around_spanning_item, max_rows_or_columns_wraps_after_three_slots, nan_item_size_uses_first_child_desired_size, alignment_offsets_match_winui, can_wrap_items_*, can_change_row_and_column_spans"
        status: pass
      - kind: other
        ref: "tests/oracle/layout/vswg-spans@{1.00,1.25,1.50,1.75}.json (4 files); VariableSizedWrapGridIntegrationTests.cs.json 3 ported; tracking/deviations/03-17-relativepanel-vswg.md"
        status: pass
    human_judgment: false
  - id: D4
    description: "Plan-level gates: workspace tests, clippy -D warnings, stub-gate, core-purity and skia-gate exit 0; port-status --check has only two pre-existing Given_Grid awaiting:03-16 violations from completed plan 03-16 (out of 03-17 scope, logged in deferred-items.md)"
    requirement: LAYT-02
    verification:
      - kind: other
        ref: "cargo test --workspace --no-fail-fast; cargo clippy --workspace --all-targets -- -D warnings; cargo xtask stub-gate; cargo xtask core-purity; cargo xtask skia-gate (all exit 0)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/test.log: 2 violations, both tracking/upstream-tests/.../Given_Grid.cs.json awaiting:03-16; zero violations for 03-17 files"
        status: fail
    human_judgment: false

duration: 5 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [17]: RelativePanel and VariableSizedWrapGrid Summary

**RelativePanel's constraint graph and VariableSizedWrapGrid's occupancy map port WinUI's C++ and match the Uno oracle at 100/125/150/175% (RelativePanel exactly; VSWG with five documented f32 offset ties), with all four Uno test files translated and WrapGrid's deferral to Phase 7 on record (D-21)**

## Performance

- **Duration:** ~5 min (commit span 17:55–18:00 -0500)
- **Started:** 2026-12-16T17:55:23-05:00
- **Completed:** 2026-12-16T18:00:44-05:00
- **Tasks:** 3 (3 task commits + 1 port-status assertion follow-up)
- **Files modified:** 28 files (8222 insertions, 8 deletions)

## Accomplishments

- `relative_panel.rs`, `rp_graph.rs`, `rp_node.rs` port WinUI's `RelativePanel.cpp`, `RPGraph.cpp` and `RPNode.cpp` one-to-one: attached constraints (LeftOf/RightOf/Above/Below/Align*With*/Align*WithPanel) resolve by child name or direct element reference, `MeasureNode` resolves dependencies in graph order with pseudo-arrange, `CalculateDesiredSize` walks horizontal/vertical chains with WinUI's positive/negative accumulators, and `ArrangeNodes` recomputes measure/arrange rects when the final size differs. Border thickness and padding use the shared `helper_get_combined_thickness`/`helper_get_inner_rect` (extended to RelativePanel).
- Circular constraints (mutual and self-reference) return `LayoutError::RelativePanelCircularDependency` without hanging; unknown names and non-child references return `RelativePanelNameNotFound`/`RelativePanelReferenceNotFound` per `RPGraph.cpp:252-325` (T-03-38). Collapsed siblings stay in the graph with 0x0 desired size.
- `relativepanel-constraints` oracle scene (chain of RightOf/Below/Align*With*/Align*WithPanel with fractional border/padding/margins and one direct element reference) matches Uno exactly at 1.00/1.25/1.50/1.75 with no overrides. `panels_relative.rs` has 36 tests: oracle, three edge cases, RuntimeTests `Given_RelativePanel` (4), UnitTests `Given_RelativePanel` (1) and all 27 `RelativePanelUnitTests` graph tests.
- `variable_sized_wrap_grid.rs` ports `ComputeBounds`/`MeasureOverride`/`ArrangeOverride`/`CalculateOccupancyMap` in f64 at the dxaml boundary with `OrientedSize`; `variable_sized_wrap_grid_occupancy_map.rs` ports `OccupancyBlock`/`OccupancyMap` including block chaining, span clamping (T-03-39), used-grid sizing and navigation helpers; `wrap_grid.rs` ports only `WrapGrid::ComputeAlignmentOffsets` with a header recording the Phase 7 deferral (D-21).
- `vswg-spans` oracle scene (ItemWidth 40.5, ItemHeight 30, MaximumRowsOrColumns 3, RowSpan/ColumnSpan 2 items, both orientations and alignments) matches at four scales with five documented D-02 f32 offset ties. `panels_vswg.rs` has 8 tests: oracle, 2x2 span occupancy and flow, MaximumRowsOrColumns wrapping in both orientations, NaN ItemWidth/Height fallback to the first child's desired size, alignment offsets for every alignment value, and the three translated `VariableSizedWrapGridIntegrationTests`.
- Recorded: **"Uno has no WrapGrid test file at 2644c82a6f; WrapGrid class -> LAYT-03 Phase 7 (D-21)"** (in `tracking/deviations/03-17-relativepanel-vswg.md` and here).

## Task Commits

1. **Task 1 (tracer): Tracer - RelativePanel constraint chain matches the oracle at four scales** - `b1f465f` (feat)
2. **Task 2: RelativePanel edge cases and Uno suites** - `4efb2c7` (test; clippy fixes folded in via amend)
3. **Task 3: VariableSizedWrapGrid with occupancy map and the shared alignment helper** - `38c8897` (feat)
4. **Follow-up: direct assertions in RelativePanel leaf tests** - `4915b73` (test; port-status requires an `assert` in the mapped test body)

**Plan metadata:** committed separately as `docs(03-17): complete ... plan`

## Files Created/Modified

- `crates/uno-element/src/relative_panel.rs` - RelativePanel vtable, measure/arrange, graph storage and error recording
- `crates/uno-element/src/rp_graph.rs` - RPGraph constraint resolution, measure/arrange/desired-size traversal, RelativePanelError
- `crates/uno-element/src/rp_node.rs` - RPNode state/constraint flags, anchors, leaf marking
- `crates/uno-element/src/variable_sized_wrap_grid.rs` - VSWG vtable, ComputeBounds, measure/arrange, alignment
- `crates/uno-element/src/variable_sized_wrap_grid_occupancy_map.rs` - OccupancyBlock/OccupancyMap
- `crates/uno-element/src/wrap_grid.rs` - shared ComputeAlignmentOffsets helper only (D-21)
- `crates/uno-element/src/{lib,activation}.rs` - module exports and sorted VTABLES entries (RelativePanel 414, VSWG 470)
- `crates/uno-element/src/border.rs` - RelativePanel BorderThickness/Padding branches in the shared helpers
- `crates/uno-element/src/ui_element.rs` - parent measure invalidation for RelativePanel.* and VSWG RowSpan/ColumnSpan attached changes
- `crates/uno-element/src/layout_manager.rs` - RelativePanel LayoutError variants, pending error slot, update_layout reporting
- `crates/uno-element/tests/panels_relative.rs`, `panels_vswg.rs` - oracle and translated Uno tests
- `tools/oracles/layout-oracle/Scenes/RelativePanelScenes.cs`, `VariableSizedWrapGridScenes.cs` - oracle scenes
- `tests/oracle/layout/relativepanel-constraints@*.json`, `vswg-spans@*.json` - eight committed oracle files
- `tracking/deviations/03-17-relativepanel-vswg.md`, four upstream-test inventories, `deferred-items.md` - deviations, dispositions and deferred item

## Decisions Made

- **WinUI error behaviour over plan wording for out-of-panel constraints:** WinUI `RPGraph.cpp:252-325` fails with `AG_E_RELATIVEPANEL_NAME_NOT_FOUND`/`REF_NOT_FOUND` (Uno throws `InvalidOperationException`); the port follows WinUI and maps to `LayoutError` variants (documented in `03-17-relativepanel-vswg.md`).
- **VSWG f64 inside, f32 at the boundary:** VSWG is a dxaml class like WinUI's; its doubles convert to f32 at Measure/Arrange. Five offset fields at 1.25/1.75 land on half-device-pixel ties where WinUI's f32 arithmetic differs from Uno's f64 oracle; the Rust test asserts WinUI's value with the arithmetic quoted in the deviation file (D-02).
- **Graph tests drive RPGraph/RPNode directly** with fixed-size FrameworkElement nodes, matching Uno's `RelativePanelUnitTests` internal API (`add_node`, constraint setters, `measure_rect`/`arrange_rect`).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] RelativePanel BorderThickness/Padding wired into shared border helpers**
- **Found during:** Task 1 (RelativePanel measure/arrange with fractional border/padding)
- **Issue:** `element_border_thickness`/`element_padding` only recognized Border, Grid and StackPanel, so `RelativePanel.BorderThickness`/`Padding` would be ignored.
- **Fix:** Added `TYPE_RELATIVEPANEL` branches reading `PROP_RELATIVEPANEL_BORDERTHICKNESS`/`PADDING` (`CRelativePanel::GetBorderThickness`/`GetPadding`, `RelativePanel.cpp:124-144`).
- **Files modified:** `crates/uno-element/src/border.rs`
- **Verification:** `relativepanel_constraints_matches_oracle` passes at four scales with border 1.25 and padding 2.25.
- **Committed in:** `b1f465f`

**2. [Rule 2 - Missing Critical] Attached constraint/span changes invalidate the parent panel's measure**
- **Found during:** Task 1/2 (RelativePanel attached properties) and Task 3 (VSWG RowSpan/ColumnSpan)
- **Issue:** RelativePanel attached props carry `AffectsMeasure` on the child, which only marks the ancestor measure-dirty path and skips the panel's MeasureOverride; VSWG RowSpan/ColumnSpan have no `AffectsMeasure` flag at all. WinUI/Uno explicitly invalidate the parent panel (`RelativePanel.Properties.cs:536-553`, `VariableSizedWrapGrid_Partial.cpp:44-45`).
- **Fix:** `ui_element_property_changed` invalidates the parent's measure for the 16 RelativePanel attached properties and VSWG RowSpan/ColumnSpan.
- **Files modified:** `crates/uno-element/src/ui_element.rs`
- **Verification:** `when_padding_set_in_size_changed` and all graph/layout tests pass.
- **Committed in:** `b1f465f` (RelativePanel) and `38c8897` (VSWG)

**3. [Rule 3 - Blocking] RelativePanel graph errors need a Result-less measure path**
- **Found during:** Task 1/2 (circular and unresolved constraint handling)
- **Issue:** `measure_override` returns `SizeF`, while WinUI's `MeasureOverride` returns HRESULT with `AG_E_RELATIVEPANEL_*` codes and an exception.
- **Fix:** Added `LayoutError::RelativePanelCircularDependency`/`NameNotFound`/`ReferenceNotFound`, a thread-local pending error slot, and `update_layout` reporting; RelativePanel returns 0x0 desired size on error and skips arrange.
- **Files modified:** `crates/uno-element/src/layout_manager.rs`, `relative_panel.rs`, `rp_graph.rs`
- **Verification:** `circular_dependency_errors_without_hanging` and `constraint_outside_panel_errors` pass and never hang.
- **Committed in:** `b1f465f` (mechanism) / `4efb2c7` (tests)

**4. [Rule 1 - Bug] Oracle test must handle items the occupancy map never placed**
- **Found during:** Task 3 (`vswg-spans` at 1.00)
- **Issue:** `v_i4..v_i6` are measured but not arranged when the 3x3 occupancy map fills; Uno's `GetLayoutSlot` returns an empty rect while `UIElement::layout_slot` returns `None`.
- **Fix:** The VSWG oracle test compares desired size and zero offset/render for unarranged nodes (asserting the oracle slot is `[0,0,0,0]`) and uses `assert_node` for arranged nodes.
- **Files modified:** `crates/uno-element/tests/panels_vswg.rs`
- **Verification:** `vswg_spans_matches_oracle` passes at all four scales.
- **Committed in:** `38c8897`

### Plan notes

- Task 2's edge-case behavior text ("a constraint naming an element outside the panel is ignored as WinUI does") conflicts with WinUI `RPGraph.cpp:252-325`; the port implements WinUI's errors and records the discrepancy in `tracking/deviations/03-17-relativepanel-vswg.md`.
- Task 2's clippy `collapsible_if` fixes in `rp_graph.rs`/`rp_node.rs` were folded into the Task 2 commit by amend (`4efb2c7`).
- `4915b73` adds direct assertions to the two multi-directional leaf test bodies because `port-status --check` requires the mapped Rust test function body to contain `assert`; the helpers already asserted.

## TDD Gate Compliance

The plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active. Tasks 2 and 3 (`tdd="true"`) added their behaviour tests and implementation in the same task commits: Task 2's edge-case tests were written against the graph behaviour added in Task 1 and verified with `panels_relative` (36 passed); Task 3's tests were written alongside the VSWG port and verified with `panels_vswg` (8 passed). No separate RED commit was produced, matching plan 03-15's recorded approach.

## Issues Encountered

- **Pre-existing `port-status --check` violations (out of scope):** `tracking/upstream-tests/.../Given_Grid.cs.json` still has two `awaiting:03-16:text-measure` entries (`When_Child_Added_Measure_And_Visible_Arrange`, `When_Definitions_Cleared_And_Empty`) after 03-16 completed. Both belong to the Grid suite in `panels_grid.rs` (outside this plan's files); `port-status --check --test-log target/test.log` reports exactly those two violations and zero for 03-17 files. Logged in `.planning/phases/03-layout-composition-text-and-first-pixels/deferred-items.md`.
- Oracle capture ran against the local Uno checkout at `X:\src\uno` (`2644c82a6f`); CI never runs capture. `cargo` is not on the default Bash PATH; tests ran with `$HOME/.cargo/bin` prepended and `UNO_SKIA_LIB` pointing at the cached 4.159.0 `libSkiaSharp.dll`.
- `vswg-spans` oracle revealed WinUI's unclipped desired size (199x240 for the horizontal panel) feeds ArrangeOverride after FrameworkElement clipping, which the port reproduces; five f32/f64 offset ties are recorded as D-02 overrides.

## Edge-probe assumption recorded (LAYT-02)

- RelativePanel with a constraint to itself: handled by the same pending-node cycle path; covered in `circular_dependency_errors_without_hanging` (second case). No explicit upstream test exists.

## Known Stubs

None.

## Threat Flags

None — T-03-38 (pending-node cycle detection reports `LayoutError` and never recurses forever; unknown names/outside references report errors) and T-03-39 (spans clamped to `max_row`/`max_col`, cell writes/reads bounds-checked, huge spans never allocate past the map) are mitigated. No new network, auth, file-access or schema surface.

## User Setup Required

None — oracle JSONs are committed; tests need libSkiaSharp via `tools/fetch-skia.ps1` (`UNO_SKIA_LIB`), same as earlier plans.

## Next Phase Readiness

- `RelativePanel` and `VariableSizedWrapGrid` are ready for later panels/presenters and the combined scene.
- Follow-ups (not this plan): port the two Given_Grid TextBlock tests or re-disposition their stale `awaiting:03-16` entries; `WrapGrid` class itself is LAYT-03 in Phase 7 (D-21).
- Gates: `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask skia-gate` all exit 0; `port-status --check` has only the two pre-existing Given_Grid violations above.

---

## Self-Check: PASSED

- Created files exist on disk (`relative_panel.rs`, `rp_graph.rs`, `rp_node.rs`, `variable_sized_wrap_grid.rs`, `variable_sized_wrap_grid_occupancy_map.rs`, `wrap_grid.rs`, `panels_relative.rs`, `panels_vswg.rs`, both oracle scenes, 8 oracle JSONs, 4 tracker JSONs, `03-17-relativepanel-vswg.md`, SUMMARY).
- Commits `b1f465f`, `4efb2c7`, `38c8897`, `4915b73` are ancestors of HEAD (`git rev-list --count 39c780d..HEAD == 4`).
- Acceptance: `relativepanel-constraints@*.json` count 4; `vswg-spans@*.json` count 4; `panels_relative --list` contains `circular`, `outside_panel`, `collapsed`; `panels_vswg --list` contains `oracle`, `span_occupancy`, `max_rows_or_columns`, `nan_item_size`, `alignment_offsets`; tracker JSONs contain no `undecided`; tests 36 + 8 passed.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

---
phase: 03-layout-composition-text-and-first-pixels
plan: 15
subsystem: panel-layout
tags: [layout, grid, grid-definitions, spans, min-max, spacing, f32, layout-rounding, oracle, golden, d-01, d-02, d-03, d-12, d-14, layt-02, t-03-34, t-03-35]

requires:
  - phase: 03
    provides: 03-04 LayoutStorage, UIElement measure/arrange wrappers, FrameworkElement MeasureCore/ArrangeCore, LayoutRoundHelper, oracle test support
  - phase: 03
    provides: 03-06 update_layout loop, dirty-path invalidation, SizeChanged
  - phase: 03
    provides: 03-09 Border/StackPanel/Canvas layout and border helpers
  - phase: 03
    provides: 03-12 element visuals, composition_target::frame and uno-host-headless golden rendering
  - phase: 02
    provides: UIElement..Panel object model, UIElementCollection, GridLength and Grid metadata (TYPE_GRID = 6)

provides:
  - uno_element::Grid (port of WinUI Grid.cpp in f32: cell groups, spans, star resolution, SetFinalSize, spacing, border/padding)
  - uno_element::RowDefinition, ColumnDefinition and RowDefinitionCollection, ColumnDefinitionCollection (GridDefinitions.cpp)
  - grid-star-auto-pixel and grid-span-minmax oracle scenes at 1.00/1.25/1.50/1.75
  - crates/uno-element/tests/panels_grid.rs (104 tests: 2 oracle + translated Uno Grid suites)
  - panels-basic goldens at 100% and 150% (0 differing pixels) with PanelsScene.cs and goldens_panels.rs
  - five Uno Grid test inventories dispositioned; tracking/deviations/03-15-grid.md

affects: [03-17 RelativePanel/VariableSizedWrapGrid, 03-18 presenters, 03-20 brushes, 03-23 combined scene, milestone-two C# projection]

actuals:
  tokens: 73487
  tasks: 3
  commits: 3
  plan_head_before: 41fd39c9194374df4c3e4d24a4c39af12ca430e0
  plan_head_after: 8813eeaff4f653696181ca92b9acdd31b427ca87

tech-stack:
  added: []
  patterns:
    - "Grid is a Panel subclass that stores its definition collections and DefinitionsChanged flag in PanelData.extra (type-erased), so Panel::children keeps working while the Grid owns its RowDefinitions/ColumnDefinitions collections"
    - "Definition collections parent their definitions to the owning Grid (CDOCollection::GetParentForItems) and call Grid::invalidate_definitions on add/insert/set/remove/clear"
    - "Definitions keep CDefinitionBase layout state in class_data; ActualWidth/ActualHeight is a default_value hook returning the measure/arrange size when parented to a Grid (CDefinitionBase::ActualSize)"
    - "Grid measure/arrange follows WinUI's CellGroups/MeasureCellsGroup/ResolveStar/DistributeStarSpace/SetFinalSize decomposition in f32 with LayoutRound at the C++ points; temp definition lists are local Vec<usize>"
    - "Grid attached properties Row/Column/RowSpan/ColumnSpan invalidate the parent's measure (Uno Grid.OnRowChanged etc.), matching the existing Canvas.Left/Top parent-arrange rule"
    - "Golden panels-basic scene: Grid root with Auto/1* rows and columns, StackPanel, Canvas and a rounded Border; solid colors only"

key-files:
  created:
    - crates/uno-element/src/grid.rs
    - crates/uno-element/src/grid_definitions.rs
    - crates/uno-element/tests/panels_grid.rs
    - crates/uno-host-headless/tests/goldens_panels.rs
    - tools/oracles/layout-oracle/Scenes/GridScenes.cs
    - tools/oracles/uno-capture/Scenes/PanelsScene.cs
    - tests/oracle/layout/grid-star-auto-pixel@{1.00,1.25,1.50,1.75}.json
    - tests/oracle/layout/grid-span-minmax@{1.00,1.25,1.50,1.75}.json
    - tests/golden/panels-basic-{100,150}.{png,json}
    - tracking/deviations/03-15-grid.md
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid_And_Min_Max.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_Grid_Def_ActualSize.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Grid.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_GridLayouting.cs.json
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-host-headless/tests/support/mod.rs

key-decisions:
  - "Grid arithmetic is f32 (D-01) with WinUI's LayoutRound points; where Uno's f64 oracle differs at half-device-pixel ties, tests assert the WinUI f32 value with per-field overrides and tracking/deviations/03-15-grid.md records the arithmetic (D-02)"
  - "RowDefinitions/ColumnDefinitions collections are created eagerly in create_grid with the Grid as owner (weak) so lazy default creation needs no strong self-reference; explicit set_value still wins over the default hook"
  - "Grid falls back to a single default definition per dimension without an owner when a user collection is empty (InitializeDefinitionStructure), matching WinUI's temporary default collection"
  - "Uno's [Ignore]d When_Single_Row_Multiple_Star_And_Auto is ported asserting the WinUI/UWP values (14, 100, 22) where Uno f64 gives 28"
  - "PanelsScene uses solid-color Borders only (Grid/StackPanel/Canvas paint is not in this plan; brush goldens are plan 03-20) and produced 0 differing pixels at 100% and 150%"

patterns-established:
  - "Grid-style panel tests build detached trees and call UIElement::measure/arrange directly; custom View/GridAdder elements use static ClassVTable overrides with thread-local per-address state"
  - "Tracker inventories for files whose tests are wrapped in #if attribute blocks are written manually with the same blob/sha schema when the capture parser skips them"

requirements-completed: [LAYT-02]

coverage:
  - id: D1
    description: "Grid ports WinUI Grid.cpp/GridDefinitions.cpp in f32: pixel/auto/star definitions, spans, min/max, spacing, ActualWidth/ActualHeight, border thickness/padding; oracle scenes match at 100/125/150/175% with documented WinUI f32 deviations"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_grid.rs#grid_star_auto_pixel_matches_oracle, #grid_span_minmax_matches_oracle"
        status: pass
      - kind: other
        ref: "tracking/deviations/03-15-grid.md; tests/oracle/layout/grid-star-auto-pixel@*.json and grid-span-minmax@*.json (4 each)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Every test in the five cited Uno Grid files is ported (translated to Rust trees) or carries an awaiting/n-a disposition; all inventories have no undecided entries"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test panels_grid (104 passed); cargo xtask port-status --check --test-log target/test.log (exit 0)"
        status: pass
      - kind: other
        ref: "five tracker JSONs: Given_Grid.cs (UnitTests) 3 ported, Given_Grid_And_Min_Max.cs 20 ported, Given_Grid_Def_ActualSize.cs 4 ported, RuntimeTests Given_Grid.cs 7 ported + 4 awaiting, Given_GridLayouting.cs 68 ported + 1 n/a"
        status: pass
    human_judgment: false
  - id: D3
    description: "panels-basic golden (Grid 2x2 with StackPanel, Canvas and rounded Border) renders headlessly within tolerance of Uno at 100% and 150%"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-headless --test goldens_panels; cargo xtask image-diff --all (panels-basic-100 and -150 PASS, 0 differing pixels)"
        status: pass
      - kind: other
        ref: "tools/oracles/uno-capture/Scenes/PanelsScene.cs; tests/golden/panels-basic-{100,150}.{png,json}"
        status: pass
    human_judgment: false
  - id: D4
    description: "Plan-level gates: workspace tests, clippy -D warnings, image-diff --all, port-status --check, stub-gate, core-purity, skia-gate all exit 0"
    requirement: LAYT-02
    verification:
      - kind: other
        ref: "cargo test --workspace --no-fail-fast; cargo clippy --workspace --all-targets -- -D warnings; cargo xtask image-diff --all; cargo xtask port-status --check --test-log target/test.log; cargo xtask stub-gate; cargo xtask core-purity; cargo xtask skia-gate (all exit 0)"
        status: pass
    human_judgment: false

duration: 75 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [15]: Grid Layout and Panels Golden Summary

**Grid and its row/column definitions port WinUI's Grid.cpp in f32, match the Uno oracle at four scales (with documented f32 tie deviations), pass Uno's translated Grid suites, and the panels-basic golden renders with 0 differing pixels at 100% and 150%**

## Performance

- **Duration:** ~75 min
- **Completed:** 2026-12-16
- **Tasks:** 3 (3 task commits)
- **Files modified:** 30 files (8004 insertions, 9 deletions; plus binary goldens)

## Accomplishments

- `grid.rs` ports `CGrid::MeasureOverride`/`ArrangeOverride` in f32 with the same decomposition as WinUI's `Grid.cpp`: `ValidateDefinitions`, `ValidateCells` (four cell groups), `MeasureCellsGroup`/`MeasureCell`, `RegisterSpan`, `EnsureMinSizeInDefinitionRange` (preferred/max/equally-distributed branches with the three stable insertion sorts), `ResolveStar`/`DistributeStarSpace`, `SetFinalSize` (star redistribution plus overflow shaving) and `GetDesiredInnerSize`/`GetAvailableSizeForRange`/`GetFinalSizeForRange`. Border thickness and padding use `helper_get_combined_thickness`/`helper_get_inner_rect`, with `element_border_thickness`/`element_padding` extended to Grid.
- `grid_definitions.rs` ports `RowDefinition`, `ColumnDefinition` (`CDefinitionBase` state, `GetPreferredSize`, `UpdateEffectiveMinSize`, `ActualWidth`/`ActualHeight` via the default-value hook when parented to a Grid) and the two collections (typed append/insert/set/remove/clear, definition parent links to the Grid, owner measure invalidation on collection change). `Height`/`Width` writes are validated with `GridLength::is_valid` (T-03-35); indices/spans are clamped to the definition count (T-03-34).
- `Grid` stores its definition collections and `DefinitionsChanged` flag in `PanelData.extra`; the attached `Row`/`Column`/`RowSpan`/`ColumnSpan` property changes invalidate the parent Grid's measure (Uno `Grid.OnRowChanged` etc.).
- Two oracle scenes (`grid-star-auto-pixel`, `grid-span-minmax`) captured from Uno at 1.00/1.25/1.50/1.75. `grid-span-minmax` matches exactly; `grid-star-auto-pixel` matches exactly except four D-02 fields where WinUI's f32 arithmetic differs from Uno's f64 oracle (documented in `tracking/deviations/03-15-grid.md`).
- `panels_grid.rs`: 104 tests — 2 oracle tests plus translated Uno suites: `Given_Grid.cs` XAML syntax (3), `Given_Grid_Def_ActualSize.cs` (4, including the upstream-ignored multiple-star test asserting WinUI values), `Given_Grid_And_Min_Max.cs` (20), `Given_GridLayouting.cs` (68, custom `View` with a static vtable), and RuntimeTests `Given_Grid.cs` (7, including the six DataRow spacing cases and live SizeChanged/change-after-load tests).
- `PanelsScene.cs` + `panels-basic-{100,150}` goldens: a 2x2 Auto/1* Grid with a StackPanel of three colored Borders, a Canvas with two positioned Borders, and a rounded-corner Border spanning the bottom row. Headless candidates match Uno with 0/38400 and 0/86400 differing pixels.
- All five Uno Grid test inventories dispositioned (no `undecided`); 102 tests `ported`, 4 `awaiting` (text measure / render clipping / render transform), 1 `n/a:upstream-ignored-issue-2733`.

## Task Commits

1. **Task 1 (tracer): Grid with star, auto and pixel definitions** - `5c630f2` (feat)
2. **Task 2: Grid spans, definition constraints and Uno Grid suites** - `1ea602d` (feat)
3. **Task 3: panels golden at 100% and 150%** - `8813eea` (test)

**Plan metadata:** committed separately as `docs(03-15): complete ... plan`

## Files Created/Modified

- `crates/uno-element/src/grid.rs` - Grid vtable, measure/arrange, star/span/constraint algorithms
- `crates/uno-element/src/grid_definitions.rs` - RowDefinition/ColumnDefinition and collections
- `crates/uno-element/src/{lib,activation}.rs` - module exports and VTABLES entries (Grid, ColumnDefinition[Collection], RowDefinition[Collection])
- `crates/uno-element/src/{panel,border,ui_element}.rs` - PanelData.extra slot, Grid thickness/padding helpers, Grid attached-property measure invalidation
- `crates/uno-element/tests/panels_grid.rs` - oracle tests and translated Uno Grid suites
- `crates/uno-host-headless/tests/{goldens_panels.rs,support/mod.rs}` - panels golden test and builder
- `tools/oracles/layout-oracle/Scenes/GridScenes.cs`, `tools/oracles/uno-capture/Scenes/PanelsScene.cs` - C# oracle/golden scenes
- `tests/oracle/layout/grid-star-auto-pixel@*.json`, `grid-span-minmax@*.json` - eight committed oracle files
- `tests/golden/panels-basic-{100,150}.{png,json}` - goldens and provenance sidecars
- `tracking/upstream-tests/.../GridTests/Given_*.cs.json`, `.../Controls/Given_Grid*.cs.json`, `tracking/deviations/03-15-grid.md` - inventories and deviation record

## Decisions Made

- **WinUI f32 over Uno f64 at ties (D-02):** the 1.25/1.50/1.75 oracle differences are all half-device-pixel ties where the widened f32 is just below the exact decimal; the port asserts WinUI's value and the override arithmetic is in `03-15-grid.md`.
- **Eager owned definition collections:** `create_grid` creates RowDefinitions/ColumnDefinitions collections owned by the Grid so the default-value hook never needs a strong self-reference; the `[Ignore]`d Uno multiple-star test now passes asserting the WinUI/UWP values.
- **Panels golden scope:** solid-color Borders only; Grid/StackPanel/Canvas background painting is not part of this plan and brush goldens are plan 03-20.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] PanelData gained a type-erased `extra` slot**
- **Found during:** Task 1 (Grid owning its definitions state)
- **Issue:** `PanelData` held only `Children`, and `DependencyObject` has one `class_data` slot; Grid needed both Panel's Children plumbing and its own definition collections/flags.
- **Fix:** Added `extra: Option<Box<dyn Any>>` to `PanelData` with `panel_extra`/`panel_extra_mut`/`set_panel_extra` helpers; Grid drains its collections through its own `drain_class_data`.
- **Files modified:** `crates/uno-element/src/panel.rs`, `crates/uno-element/src/grid.rs`
- **Committed in:** `5c630f2`

**2. [Rule 2 - Missing Critical] Border thickness/padding helpers extended to Grid**
- **Found during:** Task 1 (`helper_get_combined_thickness`/`helper_get_inner_rect` for Grid)
- **Issue:** `element_border_thickness`/`element_padding` only recognized Border and StackPanel, so Grid's `BorderThickness`/`Padding` would be ignored.
- **Fix:** Added the `TYPE_GRID` branches with `PROP_GRID_BORDERTHICKNESS`/`PROP_GRID_PADDING` (`CGrid::GetBorderThickness`/`GetPadding`).
- **Files modified:** `crates/uno-element/src/border.rs`
- **Committed in:** `5c630f2`

**3. [Rule 2 - Missing Critical] Grid attached properties invalidate the parent's measure**
- **Found during:** Task 2 (`Change_Grid_Row_After_Load`, `Change_Grid_Column_After_Load`)
- **Issue:** Changing `Grid.Row`/`Column`/`RowSpan`/`ColumnSpan` only marked the child measure-dirty; the Grid's measure override would not re-run when the child's desired size was unchanged.
- **Fix:** `ui_element_property_changed` invalidates the parent's measure for those four attached properties (Uno `Grid.OnRowChanged` etc.).
- **Files modified:** `crates/uno-element/src/ui_element.rs`
- **Committed in:** `5c630f2`

**4. [Rule 3 - Blocking] Tracker capture parser skips `#if`-wrapped tests**
- **Found during:** Task 2 (`cargo xtask port-status --capture`)
- **Issue:** UnitTests `GridTests/Given_Grid.cs` captured zero tests because each test's attribute block contains `#if RUNTIME_NATIVE_AOT` (known limitation noted by earlier plans); capture also needed the temporary header normalizations for `FontFallback*.cs` and the `minxcptypes.h` annotation.
- **Fix:** Temporarily normalized the two pre-existing headers for capture and restored them; wrote the three-test inventory for `Given_Grid.cs` with the captured blob/sha schema (all three ported and passing).
- **Files modified:** `tracking/upstream-tests/.../GridTests/Given_Grid.cs.json`
- **Committed in:** `1ea602d`

### Plan notes

- Task 2's implementation (spans, definition constraints, spacing, ActualWidth/ActualHeight) landed in the Task 1 commit because Grid's measure/arrange is one algorithm in one file and its tests share `panels_grid.rs`; the Task 2 commit carries the inventories and deviation record.
- The four RuntimeTests `Given_Grid` tests not ported are dispositioned `awaiting:03-16:text-measure` (TextBlock measure) and `awaiting:03-19:render-clipping` / `awaiting:03-19:render-transform` (RenderTargetBitmap pixel bounds); `When_One_Child_Alignment` is `n/a:upstream-ignored-issue-2733` (ignored upstream).

## TDD Gate Compliance

The plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active. Task 2 (`tdd="true"`) tests were written against the oracle and passed with the implementation in `5c630f2`; no separate RED commit was produced.

## Issues Encountered

- Oracle and golden capture ran against the local Uno checkout at `X:\src\uno` (`2644c82a6f`); CI never runs capture.
- `cargo` is not on the default Bash PATH in this environment; tests ran with `$HOME/.cargo/bin` prepended and `UNO_SKIA_LIB` pointing at the main checkout's cached `libSkiaSharp.dll`.

## Edge-probe assumption recorded (LAYT-02)

- Grid with zero definitions and zero children: covered by `when_empty_and_measured_empty` and `when_empty_and_measured_non_empty` (desired 0x0, no children); no separate contract.

## Known Stubs

None.

## Threat Flags

None — T-03-34 (spans/indices clamped to the definition count; per-child cell state sized by children count) and T-03-35 (`GridLength::is_valid` validation on definition writes; star weights below `REAL_EPSILON` resolve to 0 and are clamped to `GRID_STARVALUE_MAX`) are mitigated. No new network, auth, file-access or schema surface.

## User Setup Required

None — the oracle/golden artifacts are committed; tests need libSkiaSharp via `tools/fetch-skia.ps1` (`UNO_SKIA_LIB`), same as earlier plans.

## Next Phase Readiness

- `Grid` is ready for use by later layout plans (RelativePanel, presenters, combined scene) and by golden scenes.
- Follow-ups (not this plan): Grid/StackPanel/Canvas background/border painting (brush goldens plan 03-20), binding/XAML construction of definition collections, and the two pre-existing header path defects that require temporary normalization for `port-status --capture`.
- All gates pass: `cargo test --workspace --no-fail-fast`, `cargo xtask image-diff --all` (5 goldens, 0 failed), `cargo xtask port-status --check --test-log target/test.log`, `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo xtask skia-gate`, `cargo clippy --workspace --all-targets -- -D warnings`.

---

## Self-Check: PASSED

- Created files exist on disk (`grid.rs`, `grid_definitions.rs`, `panels_grid.rs`, `goldens_panels.rs`, `GridScenes.cs`, `PanelsScene.cs`, 8 oracle JSONs, 4 golden files, 5 tracker JSONs, `03-15-grid.md`, SUMMARY).
- Commits `5c630f2`, `1ea602d`, `8813eea` are ancestors of HEAD (`git rev-list --count 41fd39c..HEAD == 3`).
- Acceptance: `grid-star-auto-pixel@*.json` count 4; `grid.rs` header cites `14364e6c src/dxaml/xcp/core/core/elements/Grid.cpp`; `panels_grid --list` lists 104 tests; five tracker files have no `undecided`; `image-diff --all` lists `panels-basic-100` and `panels-basic-150` PASS with 0 differing pixels.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

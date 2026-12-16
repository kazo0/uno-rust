---
phase: 03-layout-composition-text-and-first-pixels
plan: 09
subsystem: panel-layout
tags: [layout, border, stackpanel, canvas, f32, layout-rounding, oracle, d-01, d-02, d-03, d-12, layt-02, t-03-20]

requires:
  - phase: 03
    provides: 03-04 LayoutStorage, UIElement measure/arrange wrappers, FrameworkElement MeasureCore/ArrangeCore, LayoutRoundHelper, oracle test support
  - phase: 03
    provides: 03-06 update_layout loop, dirty-path invalidation, SizeChanged/LayoutUpdated events
  - phase: 02
    provides: UIElement..Panel object model, UIElementCollection, ContentControl logical-child plumbing

provides:
  - uno_element::Border (MeasureOverride/ArrangeOverride, combined thickness/inner rect helpers, single Child property)
  - uno_element::StackPanel (vertical/horizontal MeasureOverride/ArrangeOverride with Spacing, Padding, BorderThickness)
  - Canvas MeasureOverride/ArrangeOverride with Canvas.Left/Top and NaN guard
  - UIElement property-changed hook propagating AffectsMeasure/AffectsArrange, Canvas.Left/Top arrange invalidation, Visibility parent measure invalidation; find_property_changed base-chain dispatch
  - Visibility collapsed (layout-suspended) measure/arrange handling
  - UIElementCollection owner measure invalidation on add/insert/remove/clear/replace
  - oracle scenes border-thickness-padding, stackpanel-orientation-spacing, canvas-attached-measure at 1.00/1.25/1.50/1.75
  - tests panels_border.rs (15), panels_stack.rs (28), panels_canvas.rs (6); 6 upstream test inventories; tracking/deviations/03-09-border-stack-canvas.md

affects: [03-12 headless host/Border painting, 03-15 Grid, 03-17 RelativePanel/VariableSizedWrapGrid, 03-18 presenters, all later layout plans]

actuals:
  tokens: 56900
  tasks: 3
  commits: 3
  plan_head_before: 1e1a755326e9d31e215fcea5ae8788807da419f7
  plan_head_after: 181f3e0d6864ca6b0e2ed307d160a27206f369fc

tech-stack:
  added: []
  patterns:
    - "Panel vtables set measure_override/arrange_override and (for Panels) name for_each_child explicitly; Border shares the ContentHostData validate_content/sync_content_parent/content_for_each_child plumbing with ContentControl for its single Child"
    - "on_property_changed is dispatched through ClassVTable::find_property_changed so UIElement's hook (AffectsMeasure/AffectsArrange propagation, Canvas.Left/Top arrange invalidation, Visibility parent measure invalidation) applies to every element; overrides chain to base.find_property_changed()"
    - "Fresh elements with no LayoutStorage yet are measure/arrange dirty (requires_measure/requires_arrange default true), matching LayoutStorage::default"
    - "Oracle-backed panel tests build the same SlotPanel tree as the C# scenes via tests/support::{slot_panel, assert_node, assert_node_override, arranged_rect}"
    - "D-02 deviations are asserted with per-field overrides computed from the WinUI f32 arithmetic and documented in tracking/deviations/03-09-border-stack-canvas.md"

key-files:
  created:
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/stack_panel.rs
    - crates/uno-element/tests/panels_border.rs
    - crates/uno-element/tests/panels_stack.rs
    - crates/uno-element/tests/panels_canvas.rs
    - tools/oracles/layout-oracle/Scenes/BorderScenes.cs
    - tools/oracles/layout-oracle/Scenes/StackPanelScenes.cs
    - tools/oracles/layout-oracle/Scenes/CanvasScenes.cs
    - tests/oracle/layout/border-thickness-padding@{1.00,1.25,1.50,1.75}.json
    - tests/oracle/layout/stackpanel-orientation-spacing@{1.00,1.25,1.50,1.75}.json
    - tests/oracle/layout/canvas-attached-measure@{1.00,1.25,1.50,1.75}.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/BorderTests/Given_Border.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.Layout.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas_Measurement.cs.json
    - tracking/deviations/03-09-border-stack-canvas.md
  modified:
    - crates/uno-element/src/canvas.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/src/content_control.rs
    - crates/uno-element/src/user_control.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-element/tests/support/mod.rs
    - crates/uno-element/tests/layout_manager.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs.json

key-decisions:
  - "Border/StackPanel share CBorder's helper functions through element_border_thickness/element_padding keyed on Border vs StackPanel type, mirroring CFrameworkElement's virtual GetBorderThickness/GetPadding"
  - "Border.Child reuses ContentHostData/validate_content/sync_content_parent/content_for_each_child so already-parented and cyclic children are refused before the store mutates; setting the same Child again re-invalidates measure/arrange explicitly (WinUI CBorder::SetChild removes and re-adds)"
  - "Property-change layout invalidation is generic: UIElement's on_property_changed hook propagates AffectsMeasure/AffectsArrange from generated property flags (WinUI PropertySystem.cpp:1970), dispatched via find_property_changed so it applies to every element class"
  - "Canvas.Left/Top invalidation follows Uno's OnLeftChanged/OnTopChanged (parent.InvalidateArrange, no measure) and Canvas.ArrangeOverride visits every child, because WinUI has no arrange invalidation for Canvas.Left/Top and its dirty guard would skip the clean child"
  - "Visibility collapsed is layout-suspended: measure returns 0x0 without MeasureCore and arrange records the (rounded) slot and skips ArrangeCore; Visibility change also invalidates the parent measure so StackPanel spacing re-evaluates"
  - "D-02: two Border oracle fields at 1.25/1.75 and the StackPanel collapsed child's slot rounding assert the WinUI f32 values; all other oracle fields match Uno exactly"
  - "UIElementCollection mutations invalidate the owner's measure (WinUI UIElementCollection.cpp:451/485/1212), matching the collection's AffectsOwnerMeasure behaviour"

patterns-established:
  - "Oracle scene tests: build the exact C# SlotPanel tree with support::slot_panel and assert every named node with assert_node / assert_node_override"
  - "Ported layout tests call UIElement::measure/arrange on detached elements and compare support::arranged_rect (Uno's LayoutSlotWithMarginsAndAlignments = offset + render size) and layout_slot"
  - "Counting override subclasses in tests wrap StackPanel's class vtable via Panel::create_with_vtable and call find_measure_override()/find_arrange_override() for the base behaviour"
  - "Test vtables for Panels must supply for_each_child explicitly when the panel's layout override iterates children_of"

requirements-completed: [LAYT-02]

coverage:
  - id: D1
    description: "Border measures/arranges its Child inside rounded BorderThickness and Padding, matching the oracle at four scales, and the 03-02 smoke scene passes at four scales; Border layout tests ported from both Uno suites"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_border.rs#border_thickness_padding_matches_oracle, #smoke_border_margin_matches_oracle (13 ported tests)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; both Border inventories dispositioned)"
        status: pass
    human_judgment: false
  - id: D2
    description: "StackPanel stacks vertically and horizontally with Spacing, infinite stacking-axis constraint, collapsed children taking no space/spacing, oversized child keeping desired size; matches oracle at four scales and the translated Uno StackPanel suites"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_stack.rs (28 tests: stackpanel_orientation_spacing_matches_oracle, 14 Given_StackPanel.Layout ports, 12 Given_StackPanel.cs ports)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; no undecided entries in either StackPanel inventory)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Canvas desired size is 0x0 regardless of children; fractional Canvas.Left/Top arrange at layout-rounded coordinates; changing Canvas.Left invalidates arrange only (no re-measure); NaN Left/Top treated as 0; matches oracle at four scales"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/panels_canvas.rs#canvas_attached_measure_matches_oracle, #canvas_zero_desired_size_regardless_of_children, #left_top_fractional_child_arranged_at_rounded_coordinates, #changing_canvas_left_invalidates_arrange_only, #nan_canvas_left_and_top_treated_as_zero, #when_measure_canvas_children"
        status: pass
      - kind: other
        ref: "tracking/deviations/03-09-border-stack-canvas.md exists; cargo xtask port-status --check exit 0"
        status: pass
    human_judgment: false
  - id: D4
    description: "Plan-level gates: workspace tests, clippy -D warnings, stub-gate, port-status check exit 0; oracle regeneration byte-identical; Given_FrameworkElement_Layouting awaiting:03-06 entries swept"
    requirement: LAYT-02
    verification:
      - kind: other
        ref: "cargo test --workspace --no-fail-fast; cargo clippy --workspace --all-targets -- -D warnings; cargo xtask stub-gate; cargo xtask port-status --check (all exit 0)"
        status: pass
    human_judgment: false

duration: 55 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [09]: Border, StackPanel and Canvas Layout Summary

**Border, StackPanel and Canvas layout ports verified against the Uno oracle at 100/125/150/175% with their Uno layout tests translated and six upstream inventories dispositioned**

## Performance

- **Duration:** ~55 min
- **Completed:** 2026-12-16
- **Tasks:** 3 (3 commits, one per task)
- **Files modified:** 39 files (7611 insertions, 40 deletions)

## Accomplishments

- `border.rs` ports `CBorder::MeasureOverride`/`ArrangeOverride` and `HelperCollapseThickness`/`HelperDeflateRect`/`HelperGetInnerRect`/`HelperGetCombinedThickness`/`GetLayoutRoundedThickness`: border thickness is layout-rounded per side when `UseLayoutRounding`, padding is unrounded, deflate clamps at 0. `Child` is a single logical child with the ContentControl validation/parent/live-tree plumbing, and setting the same child again re-invalidates measure/arrange. `Border` is registered in `VTABLES` (type index 2).
- `stack_panel.rs` ports `CStackPanel::MeasureOverride`/`ArrangeOverride`: infinite stacking-axis constraint, desired sum + `Spacing * (visible - 1)` + combined thickness, arrange from `HelperGetInnerRect` advancing only past visible children. Collapsed children measure 0x0 and add no spacing. Registered in `VTABLES` (type index 12).
- `canvas.rs` gains `CCanvas::MeasureOverride` (infinite child constraint, desired 0x0) and `ArrangeOverride` (child at `Canvas.Left`/`Canvas.Top` with desired size; NaN treated as 0 per T-03-20). `Canvas.Left`/`Top` changes invalidate the parent's arrange only.
- Supporting layout fixes required by the plan's behaviours: a `UIElement` `on_property_changed` hook (dispatched through the new `ClassVTable::find_property_changed`) propagates `AffectsMeasure`/`AffectsArrange` from generated property flags, invalidates the parent's measure on `Visibility` change, and invalidates the parent's arrange on `Canvas.Left`/`Top`; `UIElement::measure`/`arrange` treat collapsed elements as layout-suspended; `UIElementCollection` invalidates the owner's measure on add/insert/set/remove/clear/replace; `requires_measure`/`requires_arrange` treat an element with no layout storage yet as dirty.
- Three oracle scenes (`border-thickness-padding`, `stackpanel-orientation-spacing`, `canvas-attached-measure`) added to the C# layout oracle and generated at 1.00/1.25/1.50/1.75 (regeneration byte-identical).
- Tests: `panels_border.rs` (15), `panels_stack.rs` (28), `panels_canvas.rs` (6), plus the two ported `Given_FrameworkElement_Layouting` LayoutUpdated tests in `layout_manager.rs` (sweep of `awaiting:03-06` entries). Six upstream test inventories captured and dispositioned; two pre-existing `awaiting:03-06` entries in `Given_FrameworkElement_Layouting.cs.json` re-dispositioned to `ported`.
- `tracking/deviations/03-09-border-stack-canvas.md` records the two Border f32-vs-f64 rounding deviations (D-02), the collapsed-slot rounding order, the Uno-following Canvas.Left/Top invalidation and the T-03-20 NaN guard.

## Task Commits

1. **Task 1 (tracer): Border layout with thickness and padding** - `627d2ec` (feat)
2. **Task 2: StackPanel layout with spacing** - `8857733` (feat)
3. **Task 3: Canvas measure and arrange** - `181f3e0` (feat)

**Plan metadata:** committed separately as `docs(03-09): complete ... plan`

## Files Created/Modified

- `crates/uno-element/src/border.rs` - Border vtable, Child property, layout overrides and shared thickness/inner-rect helpers
- `crates/uno-element/src/stack_panel.rs` - StackPanel vtable and layout overrides
- `crates/uno-element/src/canvas.rs` - Canvas layout overrides, NaN guard, property-change citation
- `crates/uno-element/src/ui_element.rs` - property-changed hook, collapsed measure/arrange, requires_* default
- `crates/uno-element/src/ui_element_collection.rs` - owner measure invalidation
- `crates/uno-element/src/{activation,lib}.rs` - module exports and VTABLES entries (Border, StackPanel)
- `crates/uno-props/src/class_vtable.rs`, `property_system.rs` - `find_property_changed` base-chain dispatch
- `crates/uno-element/src/{content_control,user_control}.rs` - chain to `base.find_property_changed()`
- `crates/uno-element/tests/{panels_border,panels_stack,panels_canvas}.rs`, `tests/support/mod.rs`, `tests/layout_manager.rs` - oracle/ported tests and helpers
- `tools/oracles/layout-oracle/Scenes/{BorderScenes,StackPanelScenes,CanvasScenes}.cs` - three scenes
- `tests/oracle/layout/{border-thickness-padding,stackpanel-orientation-spacing,canvas-attached-measure}@*.json` - twelve committed oracle files
- `tracking/upstream-tests/...` - six inventories; `tracking/deviations/03-09-border-stack-canvas.md`

## Decisions Made

- **Shared helpers keyed on class:** Border and StackPanel read `BorderThickness`/`Padding` through `element_border_thickness`/`element_padding` (Border vs StackPanel type index), mirroring WinUI's virtual `GetBorderThickness`/`GetPadding`.
- **Generic property-change invalidation:** implemented as one `UIElement` hook fed by generated property flags (`AffectsMeasure`/`AffectsArrange`) plus the explicit Canvas.Left/Top and Visibility rules, rather than per-property hooks. Required for `When_Padding_Set_In_SizeChanged`, collection add/remove, and Visibility spacing.
- **Canvas.ArrangeOverride visits every child:** with Uno's parent-arrange invalidation, a WinUI-style `GetIsArrangeDirty` guard would skip the clean child and leave it at its old Left; `UIElement::arrange` still early-outs a clean child with an unchanged slot.
- **D-02 asserted values:** Border asymmetric DesiredSize.Height at 1.25 (24.8) and asym_child slot height/offset at 1.75 (70.85714 / 31.428572), and the StackPanel collapsed child's slot rounding, assert the WinUI f32 chain; the Uno oracle values and arithmetic are in the deviation record.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Generic `AffectsMeasure`/`AffectsArrange` property-change propagation and `find_property_changed` dispatch**
- **Found during:** Task 2 (padding/visibility/collection invalidation tests)
- **Issue:** No property change invalidated layout, so setting `Padding` in SizeChanged, toggling `Visibility`, or changing alignment after layout left the tree stale. `on_property_changed` was only called on the object's own vtable hook.
- **Fix:** Added `ClassVTable::find_property_changed` (base-chain dispatch, like `find_measure_override`), switched `dispatch_change` to it, added `ui_element_property_changed` that propagates `PROP_FLAG_AFFECTS_MEASURE`/`PROP_FLAG_AFFECTS_ARRANGE`, invalidates the parent measure on Visibility change and the parent arrange on Canvas.Left/Top; ContentControl/UserControl chain through `find_property_changed`.
- **Files modified:** `crates/uno-props/src/{class_vtable,property_system}.rs`, `crates/uno-element/src/{ui_element,content_control,user_control}.rs`
- **Committed in:** `627d2ec`

**2. [Rule 2 - Missing Critical] `Visibility` collapsed handling in measure/arrange**
- **Found during:** Task 2 (collapsed spacing behaviour and `When_Spacing_*_Collapsed` ports)
- **Issue:** `Visibility` had no layout effect, so collapsed children still measured/arranged at full size and added spacing.
- **Fix:** `is_collapsed` helper; `UIElement::measure` returns 0x0 without MeasureCore; `UIElement::arrange` records the (rounded) slot and skips ArrangeCore, with RenderSize 0x0 (WinUI `IsLayoutSuspended`, uielement.cpp:4065/4365; Uno UIElement.Layout.crossruntime.cs:267/359).
- **Files modified:** `crates/uno-element/src/ui_element.rs`
- **Committed in:** `627d2ec`

**3. [Rule 2 - Missing Critical] `UIElementCollection` invalidates the owner's measure**
- **Found during:** Task 2 (`When_Adding_Or_Removing_Child_Should_Re_Measure`)
- **Issue:** Appending/removing/clearing children did not dirty the owner panel's measure.
- **Fix:** Call `UIElement::invalidate_measure(&owner)` on successful append/insert/set/remove/remove_at_end/clear/replace_all (WinUI UIElementCollection.cpp:451/485/1212).
- **Files modified:** `crates/uno-element/src/ui_element_collection.rs`
- **Committed in:** `627d2ec`

**4. [Rule 1 - Bug] `requires_measure`/`requires_arrange` returned false for an element with no layout storage**
- **Found during:** Task 3 (`canvas_attached_measure_matches_oracle`: children were never measured)
- **Issue:** `layout_storage` returns `None` until `with_layout_storage` creates the default (measure/arrange dirty = true); Canvas's WinUI-style `requires_measure` guard skipped fresh children.
- **Fix:** Default to `true` when no layout storage exists (consistent with `LayoutStorage::default`).
- **Files modified:** `crates/uno-element/src/ui_element.rs`
- **Committed in:** `181f3e0`

**5. [Rule 1 - Bug] Canvas arrange skipped clean children after Canvas.Left changed**
- **Found during:** Task 3 (`changing_canvas_left_invalidates_arrange_only`)
- **Issue:** Uno's parent-arrange invalidation plus WinUI's `GetIsArrangeDirty` guard left the child at its old Left.
- **Fix:** Canvas arrange visits every child (Uno Canvas.Layout.cs); `UIElement::arrange` early-outs unchanged clean children.
- **Files modified:** `crates/uno-element/src/canvas.rs`
- **Committed in:** `181f3e0`

**6. [Rule 3 - Blocking] Swept stale `awaiting:03-06` entries so `port-status --check` passes**
- **Found during:** Task 1 (`cargo xtask port-status --check` failed on `Given_FrameworkElement_Layouting.cs.json`)
- **Issue:** Two LayoutUpdated tests still pointed at the completed plan 03-06; the port-status gate rejects awaiting entries naming a completed plan.
- **Fix:** Ported `When_LayoutUpdated` (StackPanel + Border tree, manual Measure/Arrange, then `update_layout`) and `When_LayoutUpdated_Should_Not_Keep_Elements_Alive` (weak subscriber list) into `tests/layout_manager.rs`; re-dispositioned both to `ported`.
- **Files modified:** `crates/uno-element/tests/layout_manager.rs`, `tracking/upstream-tests/.../Given_FrameworkElement_Layouting.cs.json`
- **Committed in:** `627d2ec`

**7. [Rule 3 - Blocking] Port header paths normalized temporarily for `port-status --capture`**
- **Found during:** Task 1/2/3 inventory capture
- **Issue:** The pre-existing skeleton headers (`crates/uno-imaging/src/lib.rs` glob `Image*.cpp`, `crates/uno-types/src/float_types.rs` annotation on `minxcptypes.h`) fail capture path validation, as noted in plans 03-04/03-06.
- **Fix:** Temporarily normalized in the working tree for each capture run and restored immediately (`git checkout --`); no diff committed. Recommend a follow-up fix.
- **Committed in:** n/a (no diff)

### Plan notes

- StackPanel's `MeasureOverride`/`ArrangeOverride` landed in the Task 1 commit because `lib.rs`/`activation.rs` must compile with the module present; the Task 2 commit carries the tests, scene, JSON and inventories.
- Test translations (D-12): `Grid` is replaced by `StackPanel`/`SlotPanel` (Grid is plan 03-15); Button/TextBox in the child-order test become Border/ContentControl (Phase 7 controls); the Ellipse child in the SizeChanged padding test becomes a Border; `LayoutSlotWithMarginsAndAlignments` is asserted as `offset + render_size` (`support::arranged_rect`).

## TDD Gate Compliance

The plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active.

- **Task 2 (tdd="true"):** No separate RED commit — the StackPanel port landed with the shared Border helpers in the Task 1 tracer commit, so the Task 2 tests were written against the oracle and passed on first run (they caught the missing property-change invalidation during development, fixed in `627d2ec`).
- **Task 3 (tdd="true"):** No separate RED commit for the same reason (Canvas overrides were in `627d2ec`); writing the tests exposed two defects — `requires_measure`/`requires_arrange` treating missing layout storage as clean and Canvas arrange skipping clean children after a Left change — both fixed in `181f3e0`.

## Issues Encountered

- `cargo test --workspace` and `port-status --check` need libSkiaSharp: ran with `UNO_SKIA_LIB` pointing at the main checkout's cached `skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` (no repo change).
- `port-status --capture`'s C# test parser still omits tests whose attribute block contains `#if`/`[Ignore]` lines (e.g. four UnitTests Border tests and `When_LayoutUpdated_Not_In_Visual_Tree`); the captured inventories are authoritative and the Rust tests for the omitted Border cases exist anyway.
- The baseline `port-status --check` was failing before this plan (uno-composition tests without libSkiaSharp; the two `awaiting:03-06` entries). Both resolved here.

## Edge-probe assumption recorded (LAYT-02)

- Panels with zero children and zero available size are covered by the translated Uno tests where they exist (`When_Vertical_And_Fixed_Height_Item_ArrangeOverride`, `When_Spacing_All_Collapsed`, the empty Border oracle case); no separate requirement-level contract exists.

## Known Stubs

None.

## Threat Flags

None — no new network, auth, file-access or schema surface. T-03-20 (NaN Left/Top) is covered by `nan_canvas_left_and_top_treated_as_zero`; deflate clamps at 0 per WinUI (`HelperDeflateRect`).

## User Setup Required

None — `tools/oracles/layout-oracle` builds against the local Uno checkout at `X:\src\uno` (`2644c82a6f`); CI never runs it. Tests need libSkiaSharp via `tools/fetch-skia.ps1` (`UNO_SKIA_LIB`), same as plan 03-01.

## Next Phase Readiness

- Plan 03-12 can paint Border's background/border from the Border layout fields; `Canvas.ZIndex` ordering and `UpdateLayoutClip` remain for 03-12.
- Plan 03-15 (Grid) and 03-17/03-18 (RelativePanel, VariableSizedWrapGrid, presenters) can reuse `helper_get_inner_rect`/`helper_get_combined_thickness`, the property-change invalidation hook, collapsed handling, and the SlotPanel oracle test pattern.
- Snap-point/virtualization StackPanel tests are inventoried as `awaiting:phase7:snap-points`; rendering/visual Border and Canvas tests as `awaiting:03-12:render`.

## Self-Check: PASSED

- All created/modified files exist on disk (`border.rs`, `stack_panel.rs`, three test files, three scene files, twelve oracle JSONs, six tracker JSONs, deviation record).
- Commits `627d2ec`, `8857733`, `181f3e0` are ancestors of HEAD.
- Plan verification: `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask port-status --check` all exit 0.
- Acceptance checks: `panels_border` lists `border_thickness_padding_matches_oracle` and `smoke_border_margin_matches_oracle`; four border JSON files; `panels_stack` lists vertical/horizontal/collapsed/oversized tests and both StackPanel inventories have no `undecided`; `panels_canvas` lists `zero_desired`, `left_top`, `arrange_only` tests; `tracking/deviations/03-09-border-stack-canvas.md` exists.
- Oracle regeneration leaves the committed JSON unchanged.

---

*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

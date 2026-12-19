---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 20
subsystem: element-layout-composition
tags: [panel, layout-clip, flow-direction, z-index, grid, shape-visual, viewbox, nine-grid-brush, focus-visual, CTRL-01]
status: complete
requires: [07-12, 07-14]
provides:
  - "WinUI layout clip on the element visual (ContainerVisual.LayoutClip) with FlowDirection mirroring and Panel ancestor clips"
  - "Canvas.ZIndex composition render order matching hit testing"
  - "CompositionViewBox / ShapeVisual.ViewBox scaling"
  - "Panel-subclass border painting and CompositionNineGridBrush"
  - "Transform-following system focus visual"
affects: [07-21, 08-01, 08-04]
tech-stack:
  added: []
  patterns:
    - "layout clip computed once in framework_element::layout_clip, shared by visual sync and hit testing"
    - "Canvas (CCanvas::UpdateLayoutClip) suppresses the layout clip"
    - "panel borders paint through border::paint_border_box (BorderVisual parity)"
key-files:
  created:
    - crates/uno-element/tests/panels_composition.rs
  modified:
    - crates/uno-composition/src/visual.rs
    - crates/uno-composition/src/container_visual.rs
    - crates/uno-composition/src/compositor.rs
    - crates/uno-composition/src/shape_visual.rs
    - crates/uno-composition/src/composition_brush.rs
    - crates/uno-composition/src/composition_shape.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/hit_test.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/brush_paint.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/xaml_composition_brush_base.rs
    - crates/uno-element/src/focus_rect.rs
    - crates/uno-element/tests/focus_visuals.rs
    - crates/uno-element/tests/shapes.rs
key-decisions:
  - "Layout clip lives on ContainerVisual as (rect, is_ancestor_clip); ancestor clips apply in parent space above the visual's transform"
  - "A NoWrap, untrimmed TextBlock keeps its measured layout width when arranged wider (UnicodeText.TryReuseForSize), so RTL text overflows on the left"
  - "CompositionNineGridBrush paints the source brush clipped to each nine-slice in bounds space (source bounds = bounds in Uno)"
decisions:
  - "Layout clip is computed once in framework_element::layout_clip; hit testing converts ancestor clips back to local coordinates"
  - "System focus visuals are built in element-local coordinates and placed by the element's local-to-root transform"
requirements-completed: [CTRL-01, CTRL-04]
metrics:
  duration: ~2h 30m
  completed: 2026-12-19
actuals:
  tokens: 72000
  tasks: 3
  commits: 3
plan_head_before: dafbc3e511523767f4ad7b8007906838a7addd27
plan_head_after: 1cb242057b95d95756b77fb20acecea3299aa08e
---

# Phase 7 Plan 20: Panel-family carry-over behaviour and composition rows Summary

WinUI layout clip on the element visual (with RTL mirroring and Panel ancestor clips), Canvas.ZIndex composition order, Grid re-entrant child add, ShapeVisual viewbox, Panel border paint, nine-grid composition brush and a transform-following system focus visual; all thirteen 07-20 rows are ported and `port-status --check --closed-phase 07-20` is clean.

## Tasks

| Task | Name | Commit |
|------|------|--------|
| 1 | Tracer — layout clip on an oversized child, ported from one Given_ContainerVisual row | 14ad891 |
| 2 | FlowDirection layout clip, Canvas z-order, Grid add-child during measure, composition Viewbox | b99e984 |
| 3 | Panel border painting, nine-grid child visual and the rotated system focus visual | 1cb2420 |

## Accomplishments

- Added `ContainerVisual.LayoutClip` (rect + ancestor-clip flag) to `uno-composition` and applied it in the commit clip pass; ported `CFrameworkElement::UpdateLayoutClip` into `framework_element::layout_clip`, including the FlowDirection mirror (`clipRect.X = RenderSize.width - (clipRect.X + clipRect.Width)`) and Panel ancestor clips; `Canvas` suppresses the clip (`CCanvas::UpdateLayoutClip`). Hit testing reuses the same computation.
- Composition children are inserted in stable `Canvas.ZIndex` order, matching the hit-test walk; deviation 05-01 is closed.
- Added `CompositionViewBox` and `ShapeVisual.ViewBox` scaling in `uno-composition`; fixed `paint_shape` applying the sprite-shape offset twice.
- Panel subclasses (`Grid`, `StackPanel`, `RelativePanel`) paint their Background/BorderBrush/BorderThickness/CornerRadius through the shared BorderVisual path, and their BorderBrush is a tracked brush owner so `SolidColorBrush.Color` mutations repaint.
- Added `CompositionNineGridBrush` and `Paint::Composition`, painted through `XamlCompositionBrushBase`.
- The system focus rectangle is built in element-local coordinates and placed by the element's local-to-root transform, so it follows rotation/scale/translate transforms.
- Ported 13 rows: `Given_ContainerVisual` (RenderRootVisual_NullParentAncestorClip_DoesNotThrow, When_Panel_Layout_Clip_Under_Flattening_Transform), `Given_ShapeVisual` (2), `Given_FlowDirection` (4), `Given_Canvas_Measurement.When_Verify_Canvas_ZIndex`, `Given_Grid.When_Child_Added_Measure_And_Visible_Arrange`, `Given_SolidColorBrush_UITest.When_SolidColorBrush_Color_Changed`, `Given_XamlCompositionBrushBase.When_CompositionBrush_Changes`, `Given_SystemFocusVisual.When_Focused_Element_With_Multiple_Parent_Transforms`.

## Verification

- `cargo test -p uno-element --test panels_composition` — 13 passed
- `cargo test -p uno-element --test focus_visuals` — 17 passed
- `cargo test -p uno-element --test panels_grid --test panels_canvas --test hit_test --test visual_sync --test text_block --test render_parity --test brushes --test shapes` — all passed
- `cargo test -p uno-composition` — 17 passed
- `cargo clippy -p uno-element -p uno-composition --all-targets -- -D warnings` — clean
- `cargo xtask stub-gate`, `cargo xtask core-purity` — clean
- `cargo xtask port-status --check --closed-phase 07-20` — exit 0, 0 violations (full workspace tests)

## Deviations from Plan

1. **[Rule 1 - Bug] Sprite-shape offset applied twice.** `CompositionSpriteShape::render_transform()` already folds `Offset`, and `paint_shape` also translated by the offset, so any offset sprite shape painted at twice its offset (found via the viewbox rows). Fixed `paint_shape` to use `render_transform` once.
2. **[Rule 1 - Bug] Canvas layout clip.** Rendering the WinUI layout clip clipped an oversized Canvas (`Given_Canvas_Measurement.When_Canvas_Larger_Than_Parent_Should_Not_Clip`). Ported `CCanvas::UpdateLayoutClip` (no layout clip unless forced).
3. **[Rule 1 - Bug] NoWrap text layout width.** `text_block_arrange` re-parsed at the final (overflow) width, hiding the RTL overflow behaviour. Kept the measured layout for NoWrap/untrimmed blocks (`UnicodeText.TryReuseForSize`), matching the upstream row's comment.
4. **[Rule 1] Grid clip test slot.** `tests/shapes.rs::when_render_transform_ensure_correct_clipping` used a 300x240 root window, giving the 100x100 child a 40px slot that the new layout clip correctly clipped; restored the 300x300 slot the test expects (screenshot still 300x240).
5. **[Rule 1] `When_Verify_Canvas_ZIndex` / `When_RTL_TextBlock_Overflows_Slot` names** follow `port_status`'s `snake_case` mapping (`when_verify_canvas_zindex`, `when_rtl_text_block_overflows_slot`).

**Total deviations:** 5 auto-fixed (all Rule 1). **Impact:** none on plan scope; all are fixes required for the ported rows to assert WinUI behaviour.

## Known Stubs

None.

## Self-Check: PASSED

- `crates/uno-element/tests/panels_composition.rs` exists with a `//! Tests:` line
- commits 14ad891, b99e984, 1cb2420 are ancestors of HEAD
- no `awaiting:07-20` rows remain; `port-status --check --closed-phase 07-20` exits 0

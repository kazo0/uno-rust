# Deferred items (phase 03)

Out-of-scope discoveries logged during plan execution; not fixed by the plan that found them.

## Found during 03-13

- **Pre-existing `port-status --check` violation from completed plan 03-11** (present in the
  wave-5 base `a6c8f8c`): `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_Compositor.cs.json`
  still marks `When_Skia_Backend_Then_IsSoftwareRenderer_Populated` as `awaiting:03-11:render-backend`
  after `03-11-SUMMARY.md` exists. Re-disposition it (port or `n/a`) in the plan that owns the
  Compositor tests. 03-13 does not touch that file and its own verification list does not run
  `port-status --check`.
  status: acknowledged

## Found during 03-17

- **Pre-existing `port-status --check` violations from completed plan 03-16** (present in the
  wave-7 base `39c780d`): `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Grid.cs.json`
  still marks `When_Child_Added_Measure_And_Visible_Arrange` and
  `When_Definitions_Cleared_And_Empty` as `awaiting:03-16:text-measure` after `03-16-SUMMARY.md`
  exists. Both tests need TextBlock measure (now ported by 03-16) and belong to the Grid suite in
  `panels_grid.rs`; 03-17 does not touch that file. `port-status --check --test-log` otherwise
  reports zero violations for the 03-17 files.
  status: acknowledged

## Found during 03-21

- **`geometry::rounded_rectangle_path` control points** (from 03-19): the cubic control offsets
  use `(1 - kappa) * r` where Uno's `CompositionGeometry.BuildRoundedRectangleGeometry` uses
  `kappa * r` (CompositionGeometry.skia.cs:62-130), so a rounded `RectangleGeometry` (clips) is
  flatter at the corners than Uno's. No golden uses a rounded RectangleGeometry; the
  `Rectangle` shape (03-21) builds its own Uno-exact outline (`shapes/rectangle.rs`). Fix with a
  golden that clips through a rounded RectangleGeometry.
- **Uno Skia stroke post-processing not ported**: 03-21 ports `AddCustomCaps` and
  `FixDashEndpointCaps` into `uno-gfx-skia` (`skia_geometry_factory.rs`); still missing are
  `AddInternalTriangleDashCaps` (Triangle dash caps draw flat), `AddClippedMiterJoints` (WinUI
  clips a miter at the limit, Skia bevels) and the dash measure resolution
  (`DashMeasureResolution * scale`). `SkiaGeometrySource2D.Stroke.cs:336-901`.
- **Pre-existing `port-status --capture` header defects** (as noted in 03-19/03-20): capture
  still needs the seven header lines dropped temporarily (`variable_sized_wrap_grid_occupancy_map.rs`,
  `viewbox.rs`, `wrap_grid.rs`, `unicode_text.rs`, `corpus_metrics.rs`, `fonts.rs`,
  `float_types.rs`); capture also rewrites `Given_ContentPresenter.cs.json` and the unit-test
  `Given_Grid.cs.json` for unrelated reasons (reverted, not committed).
  status: acknowledged

## Found during 03-23

- **Uno clips a rounded Border's children twice.** `BorderVisual.skia.cs` applies a pre-painting
  outer `ClipRoundRect` to the whole visual (`ApplyPrePaintingClipping`, :153-161) and then the
  post-painting corner clip to the children (`_childClipCausedByCornerRadius`, :193-207). The port
  applies only the children-only clip, so a rotated rounded Border's overflowing child has more
  anti-aliased edge coverage than Uno's. Measured on `combined-basic-100`: doubling the children
  clip as an experiment cut the edge difference from ~184 to ~70 px; clipping own paint plus
  children with the outer rect made it worse (805 px). The golden excludes the rotated card;
  porting Uno's exact clip structure needs a golden with a rotated rounded Border to measure.
- **TextBlock paragraph direction for justified lines.** Uno's `Rtl` is ICU's paragraph level with
  `UBIDI_DEFAULT_LTR/RTL` plus the runs' embedding levels; the port uses the flow direction. Using
  P2-P3's first strong character passes `When_Justify_Then_Last_Line_Follows_Text_Direction` and the
  RTL+Justify row of `When_FlowDirection_Then_TextAlignment_Is_Relative_To_It` but moves the RTL
  line of the `text-basic` golden, so the ICU rule with explicit levels is still to be ported
  (`awaiting:phase5:paragraph-direction`).
- **`cargo xtask port-status`** binds a `ported` test to the crate of each citing file, so an
  element-level test listed in a composition inventory (`Given_VisualCollection`
  `When_Panel_Children_Insert_Then_ZOrder_Follows_Index`) cannot be `ported`; it is `n/a` with the
  uno-element test named in the reason.
- **Linux size budget** not re-measured (no Linux Rust toolchain here); the ubuntu `size` job's next
  run gives the number.
  status: acknowledged

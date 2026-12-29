---
phase: 03-layout-composition-text-and-first-pixels
plan: 20
subsystem: rendering
tags: [brushes, live-invalidation, gradients, radial-gradient, xaml-composition-brush-base, panel-background, golden, d-02, d-12, layt-08, criterion-3, t-03-43, t-03-44, t-03-45]

requires:
  - phase: 03
    provides: 03-12 element visuals, record slot and selective re-record; 03-19 transforms with weak owner notification; 03-07/03-08 composition brushes and the add_type model path

provides:
  - brush_paint (Paint, paint_for, register_brush_owner, unregister_brush_owner, owner_link_count): live brush -> owner invalidation through one ANY_PROPERTY observer per (owner, brush) link
  - GradientBrush, LinearGradientBrush, GradientStop, GradientStopCollection (uno-element) with live stop/collection/transform repaint
  - XamlCompositionBrushBase with ClassVTable::on_connected/on_disconnected slots, CompositionBrush class data and FallbackColor
  - RadialGradientBrush (add_type, ids.lock id 974 + members 4714-4719, append-only)
  - Panel.Background painting (panel record hook)
  - ClassVTable RecordFn now receives the DrawingFactory; CompositionBrush::build_shader/solid_color public
  - brushes-basic Uno goldens at 100% and 150% (0 differing pixels)

affects: [03-21 shapes (fill/stroke brushes reuse brush_paint::paint_for / fill helpers), 03-22 ImageBrush (adds a paint_for arm), 03-23 combined criterion-3 scene, phase 4 ThemeResource brushes]

actuals:
  tokens: 39800
  tasks: 3
  commits: 3
  plan_head_before: 731e033cf1d613bc4c3dfe4141ff97c8f04c83fe
  plan_head_after: 86f9e73cf00995dc986f81199cbdd2cd92f30579

tech-stack:
  added: []
  patterns:
    - "Brush -> owner links: one register_property_changed_callback(ANY_PROPERTY, extern \"C\" fn, id ctx) per (owner, brush); the id names a thread-local link holding the owner weakly; a change only marks the owner render-dirty"
    - "Owners link from the frame's visual sync (live elements only), unlink on brush replace (old value in the change) and on live-tree leave; first/last owner drives XamlCompositionBrushBase.OnConnected/OnDisconnected"
    - "Changes the brush's own observers cannot see (stops, stop collection, brush transforms, composition brush) call brush_paint::notify_brush_changed"
    - "Record-time paint conversion: paint_for(brush, bounds, factory) -> Paint::Color | Paint::Shader; shaders fill by clip-to-shape + draw_rect_shader over the shape bounds (Uno CompositionSpriteShape non-solid path)"

key-files:
  created:
    - crates/uno-element/src/brush_paint.rs
    - crates/uno-element/src/gradient_brush.rs
    - crates/uno-element/src/gradient_stop.rs
    - crates/uno-element/src/gradient_stop_collection.rs
    - crates/uno-element/src/linear_gradient_brush.rs
    - crates/uno-element/src/radial_gradient_brush.rs
    - crates/uno-element/src/xaml_composition_brush_base.rs
    - crates/uno-element/tests/brushes.rs
    - crates/uno-host-headless/tests/goldens_brushes.rs
    - tools/oracles/uno-capture/Scenes/BrushesScene.cs
    - tests/golden/brushes-basic-100.png
    - tests/golden/brushes-basic-100.json
    - tests/golden/brushes-basic-150.png
    - tests/golden/brushes-basic-150.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_LinearGradientBrush.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_LinearGradientBrush_UITest.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_SolidColorBrush_UITest.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_XamlCompositionBrushBase.cs.json
  modified:
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/solid_color_brush.rs
    - crates/uno-props/src/lib.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/transform.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/text_block.rs
    - crates/uno-composition/src/composition_brush.rs
    - crates/uno-host-headless/tests/support/mod.rs
    - api/sources/overrides.json
    - api/model/uno-api.json
    - api/model/ids.lock
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - tracking/upstream-tests (Given_Border, Given_Canvas_Measurement, Given_Transform: awaiting:03-20 sweep)

key-decisions:
  - "The brush -> owner link uses the existing observer list with a new ANY_PROPERTY wildcard (one observer per owner-brush pair instead of one per brush property); the context is an id into a thread-local weak-owner table because uno-element forbids unsafe pointer round-trips"
  - "The gradient family (GradientBrush, LinearGradientBrush, GradientStop, GradientStopCollection) lives in uno-element, not uno-props: the stop collection needs uno-element's ObservableVector and the stop -> brush -> owner notification lives in brush_paint"
  - "RecordFn gains a &dyn DrawingFactory parameter (Uno IDrawingSession.Factory) so record hooks can build gradient shaders"
  - "Brush transforms follow WinUI CBrushTypeUtils::GetBrushTransform (RelativeTransform converted through the unit square, then Transform appended); Uno's Skia path uses a rigid M31*W/M32*H conversion and ignores Brush.Transform. The two agree on square bounds, which the golden uses"
  - "TextBlock glyphs paint one colour per run as Uno's UnicodeText.BrushToColor does: a GradientBrush foreground is transparent (WinUI GradientBrush has no FallbackColor), a XamlCompositionBrushBase (RadialGradientBrush) paints its FallbackColor; the run colours are re-baked at record time when the foreground brush changes"
  - "Panel.Background paints through a Panel record hook (Uno panels use a BorderVisual); Grid/StackPanel/RelativePanel BorderBrush/BorderThickness/CornerRadius are not painted yet"

requirements-completed: []

coverage:
  - id: D1
    description: "Changing a shared SolidColorBrush's Color repaints both owners by re-recording exactly those two elements, with no layout pass and element/visual identities unchanged (criterion 3)"
    requirement: LAYT-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/brushes.rs#shared_brush_color_change_repaints_owners (mutation-checked: removing the visual-sync registration makes it fail with 0 re-recorded)"
        status: pass
      - kind: other
        ref: "grep -cE 'Box<dyn Fn|Vec<Box<dyn' crates/uno-element/src/brush_paint.rs == 0"
        status: pass
    human_judgment: false
  - id: D2
    description: "LinearGradientBrush relative/absolute mapping, Reflect/Repeat spread, RadialGradientBrush off-centre origin, Brush.Opacity, RelativeTransform rotation, live GradientStop add/remove/change without relayout"
    requirement: LAYT-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/brushes.rs#linear_relative_mapping_midpoint_is_mid_colour, #linear_absolute_mapping_uses_element_points, #spread_repeat_and_reflect_extend_past_the_vector, #radial_origin_off_center_matches_the_focal_formula, #brush_opacity_halves_alpha, #relative_transform_rotate_90_turns_gradient_vertical, #gradient_stop_live_changes_repaint_without_relayout"
        status: pass
    human_judgment: false
  - id: D3
    description: "XamlCompositionBrushBase: OnConnected supplying a CompositionColorBrush paints it (connected once for two owners, re-entrant property change safe), OnDisconnected when the last owner leaves; FallbackColor without a composition brush; removed owners are released and unlinked"
    requirement: LAYT-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/brushes.rs#composition_brush_from_on_connected_paints_and_disconnects, #fallback_color_paints_without_composition_brush, #removed_owner_is_released_and_unlinked"
        status: pass
    human_judgment: false
  - id: D4
    description: "RadialGradientBrush in the API model through an add_type patch with append-only ids.lock entries; generated tables and C header regenerated"
    requirement: LAYT-08
    verification:
      - kind: other
        ref: "cargo run -p api-gen -- check (exit 0); grep -c '\"Microsoft.UI.Xaml.Media.RadialGradientBrush\"' api/model/ids.lock == 1; git diff -U0 731e033 -- api/model/ids.lock removed lines == 0; cargo xtask capi-header-check ok"
        status: pass
    human_judgment: false
  - id: D5
    description: "brushes-basic golden matches Uno at 100% and 150%; ported Uno brush tests pass and the four tracker files have no undecided"
    requirement: LAYT-08
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-headless --test goldens_brushes; cargo xtask image-diff --all (11 goldens, 0 failed; brushes-basic 0 differing pixels at both scales)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/test.log exit 0"
        status: pass
    human_judgment: false

duration: 70 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [20]: Brushes with Live Invalidation, Gradients and XamlCompositionBrushBase Summary

**A change to a shared brush now repaints only the elements that use it, with no layout pass and no element or visual rebuilt. Linear and radial gradients, Brush.Opacity, brush transforms, XamlCompositionBrushBase and Panel.Background paint like Uno, and the brushes-basic golden matches Uno with 0 differing pixels at 100% and 150%.**

## Performance

- **Duration:** ~70 min
- **Completed:** 2026-12-16
- **Tasks:** 3 (3 commits)
- **Files modified:** 43 (3153 insertions, 75 deletions, plus two LFS goldens)

## Accomplishments

- `brush_paint.rs`: each (owner, brush) pair registers one observer on the brush through `register_property_changed_callback(ANY_PROPERTY, brush_changed, id)`. The observer is an `extern "C"` function, and its context is an id into a thread-local table that holds the owner weakly. A brush change only marks the owner render-dirty. Owners are linked during the frame's visual sync, and unlinked when the brush property is replaced or the element leaves the live tree. `paint_for` turns a brush into `Paint::Color` or `Paint::Shader`. `fill_round_rect`/`fill_ring` draw a solid colour directly, and draw a shader by clipping to the shape and filling its bounds (Uno's `CompositionSpriteShape` path for non-solid fills).
- Border Background/BorderBrush, TextBlock Foreground and Panel.Background all paint through `paint_for`. A TextBlock re-bakes its run colours at record time when its foreground brush changes, so a colour change repaints without a relayout.
- The gradient family is in `uno-element`: `GradientBrush`, `LinearGradientBrush` (including the WinUI `f32` `EndPointFromAngle` constructor), `GradientStop` and `GradientStopCollection`. Changing, adding or removing a stop or the collection, or changing a brush `Transform`/`RelativeTransform`, repaints the brush's owners.
- `XamlCompositionBrushBase` has two new `ClassVTable` slots, `on_connected` and `on_disconnected`. The brush's first owner connects it and its last owner disconnects it. It also gets `CompositionBrush` class data and `FallbackColor`. `RadialGradientBrush` is a `XamlCompositionBrushBase` subclass with its own stop collection, added to the model through an `add_type` patch (type id 974, members 4714-4719, append-only).
- `brushes-basic` scene (260x180): linear relative, absolute with Reflect, Repeat, radial with an off-centre origin, Opacity 0.5, a RelativeTransform rotated by 90 degrees, a gradient border ring on a rounded Border, and a TextBlock whose Foreground is a RadialGradientBrush. Captured from Uno at 1.0 and 1.5. The headless candidates match with 0 differing pixels and no exclusions.
- 27 `brushes` tests pass. They include the ten `Given_LinearGradientBrush` unit tests, both `Given_LinearGradientBrush_UITest` tests, two `Given_Border` gradient tests, `When_Canvas_Larger_Than_Parent_Should_Not_Clip` and `When_Transform_Shared_By_Brushes_Then_Discarded_Brushes_Collected`.

## Task Commits

1. **Task 1 (tracer): live brush invalidation repaints owners without rebuild** - `b0d6169` (feat)
2. **Task 2: gradient brushes, XamlCompositionBrushBase and RadialGradientBrush** - `016b6bc` (feat)
3. **Task 3: brushes golden at 100% and 150%** - `86f9e73` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `ANY_PROPERTY` wildcard on the observer list**
- **Found during:** Task 1
- **Issue:** `register_property_changed_callback` observes a single property. Linking an owner to "any change of this brush" would take one observer per brush property per owner.
- **Fix:** Added `uno_props::ANY_PROPERTY` (`PropertyIndex(u32::MAX)`, never a real property). `dispatch_change` also delivers to wildcard observers. Unregistering stays keyed by token and property.
- **Files modified:** `crates/uno-props/src/dependency_object.rs`, `property_system.rs`, `lib.rs`
- **Commit:** `b0d6169`

**2. [Rule 3 - Blocking] `RecordFn` receives the `DrawingFactory`**
- **Found during:** Task 1
- **Issue:** `paint_for` needs the factory to build gradient shaders, but record hooks had only the session.
- **Fix:** `RecordFn = fn(&DependencyObject, &mut dyn DrawingSession, &dyn DrawingFactory)`, matching Uno's `IDrawingSession.Factory`. Updated the Border and TextBlock hooks and `composition_target`.
- **Commit:** `b0d6169`

**3. [Rule 3 - Blocking] Gradient classes placed in `uno-element` instead of `uno-props`**
- **Found during:** Task 2
- **Issue:** `GradientStopCollection` needs `uno-element`'s `ObservableVector`. The chain from stop to brush to owners goes through `brush_paint`, which `uno-props` cannot reach. Uno's `GradientBrush` constructor also creates the collection.
- **Fix:** `gradient_brush.rs`, `linear_gradient_brush.rs`, `gradient_stop.rs` and `gradient_stop_collection.rs` are in `crates/uno-element/src`. `uno-props` exposes the `Brush` base vtable (`Brush::class_vtable`, `is_brush`, `opacity`), and all brush classes chain to it.
- **Commit:** `016b6bc`

**4. [Rule 1 - Bug] TextBlock foreground colour was baked at measure time**
- **Found during:** Task 1
- **Issue:** Run colours were fixed when the text was laid out. A Foreground change, or a change to the foreground brush, invalidated render only, so the old colour was redrawn.
- **Fix:** A `foreground_stale` flag, set by the Foreground property hook and by brush-owner notification, makes the record hook re-parse at the last available size. The layout is the same; only the colours are new. The foreground colour now follows Uno's `UnicodeText.BrushToColor`.
- **Commit:** `b0d6169`

**5. [Rule 2 - Missing Critical] Panel.Background painting**
- **Found during:** Task 2 (tracker entry `awaiting:03-20:panel-background` from plan 03-19)
- **Fix:** Added a Panel record hook that fills the render size with `Background`. `Panel.Background` registers as a brush property, so it repaints live. `text_block.rs#when_moved_then_recording_is_kept_and_text_change_re_records` now expects 2 elements recorded on the first frame (the text and its Canvas).
- **Commit:** `016b6bc`

**6. [Rule 3 - Blocking] `CompositionBrush::build_shader`/`solid_color` made public**
- **Found during:** Task 2. A XamlCompositionBrushBase must paint whatever composition brush its subclass supplies.
- **Fix:** Added two thin public methods in `crates/uno-composition/src/composition_brush.rs` over the existing crate-private helpers.
- **Commit:** `016b6bc`

**7. [Rule 3 - Blocking] port-status capture header normalization (temporary, not committed)**
- Header path defects that already existed (`variable_sized_wrap_grid_occupancy_map.rs`, `viewbox.rs`, `wrap_grid.rs`, `unicode_text.rs`, `corpus_metrics.rs`, `fonts.rs`, `float_types.rs`) make `--capture` fail. I removed the offending lines temporarily, ran the capture, and restored the files with `git checkout --`. The same capture also rewrote `Given_ContentPresenter.cs.json` and `Given_Grid.cs.json` for reasons unrelated to this plan; I reverted both and did not commit them.

### Fidelity notes (WinUI vs Uno-as-written)

- **Brush transforms:** this port follows WinUI's `GetBrushTransform`: `RelativeTransform` is mapped through the unit square, then `Transform` is appended. Uno's Skia path converts the relative transform rigidly (`M31*W`, `M32*H`) and ignores `Brush.Transform` (`[NotImplemented("__SKIA__")]`). On non-square bounds a rotated RelativeTransform therefore differs from Uno. The golden uses a square element, where both agree.
- **Gradient text:** glyphs paint one colour per run, as in Uno. A `LinearGradientBrush` foreground is transparent, because WinUI's `GradientBrush` has no `FallbackColor`. A `RadialGradientBrush` foreground paints its `FallbackColor`. WinUI paints the gradient across the glyphs.
- **ColorInterpolationMode / InterpolationSpace:** stored on GradientBrush, not modelled on RadialGradientBrush. Gradients interpolate in sRGB, as in Uno.
- **LinearGradientBrush facade properties** (`CenterPoint`, `Rotation`, `Scale`, `TransformMatrix`, `Translation`) are not applied, as in Uno.

### Tracker dispositions

- Ported: all `Given_LinearGradientBrush` (10) and `Given_LinearGradientBrush_UITest` (2) tests, plus `Given_Border.Border_CornerRadius_GradientBrush`, `When_Gradient_Rendered_At_Twice_The_Scale_Then_Edges_Stay_Opaque`, `Given_Canvas_Measurement.When_Canvas_Larger_Than_Parent_Should_Not_Clip` and `Given_Transform.When_Transform_Shared_By_Brushes_Then_Discarded_Brushes_Collected`.
- `Given_SolidColorBrush_UITest.When_SolidColorBrush_Color_Changed` -> `awaiting:03-21:shapes-and-panel-border`. It needs Ellipse stroke/fill and Grid BorderBrush painting. Its Border part is covered by the criterion-3 tracer test.
- `Given_XamlCompositionBrushBase.When_CompositionBrush_Changes` -> `awaiting:phase7:nine-grid-brush-child-visual`. It needs `CompositionNineGridBrush` and `ElementCompositionPreview.SetElementChildVisual`.
- `Given_Border.Border_LinearGradient` -> `awaiting:phase7:textbox` (the assert is on a TextBox).
- No `awaiting:03-20` entries remain.

## TDD Gate Compliance

The plan type is `execute`, so the plan-level TDD gate is not active. For Task 2 (`tdd="true"`), the tests were written against the new API and landed in the same commit as the implementation, the same convention as plans 03-12 and 03-19. Task 1's tracer test was mutation-checked: disabling owner registration makes it fail.

## Issues Encountered

- libSkiaSharp is not present in a fresh worktree, so I copied the main checkout's gitignored `.cache/nuget` payload, as earlier plans did.
- The goldens were captured with the local Uno checkout at the pin (`2644c82a6f`) and .NET SDK 11: `dotnet run --project tools/oracles/uno-capture -c Release -- --scene brushes-basic --scale {1,1.5}`.

## Known Stubs

None.

## Threat Flags

None. T-03-43: owner invalidation only sets a dirty flag, and no borrow is held across observer, connect or disconnect calls. This is covered by an `OnConnected` that sets the composition brush and a property on the brush it is connecting. T-03-44: owner links are weak and dropped on brush replace and tree leave, tested by `removed_owner_is_released_and_unlinked` and `owner_link_count() == 0`. T-03-45: `ids.lock` additions only, and `api-gen check` passes.

## Next Phase Readiness

- 03-21 shapes can fill and stroke through `brush_paint::paint_for` / `fill_round_rect`, and add Shape Fill/Stroke to `brush_properties` for live repaint. Grid/StackPanel/RelativePanel border painting is still open (tracked by `awaiting:03-21:shapes-and-panel-border`).
- 03-22 ImageBrush adds one `paint_for` arm and uses `notify_brush_changed` when its image opens.
- Live ThemeResource brushes remain Phase 4 (resource lookup).
- Gates: `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask image-diff --all` (11 goldens, 0 failed), `cargo xtask port-status --check`, `cargo xtask capi-header-check`, `cargo xtask capi-harness`, `skia-gate`, `stub-gate`, `core-purity` and `cargo run -p api-gen -- check` all exit 0.

## Self-Check: PASSED

- Created files exist on disk: the seven new `uno-element` modules, `brushes.rs`, `goldens_brushes.rs`, `BrushesScene.cs`, the four brushes-basic golden files and the four new tracker JSONs.
- Commits `b0d6169`, `016b6bc` and `86f9e73` are ancestors of HEAD (`git rev-list --count 731e033..HEAD == 3`).
- Acceptance checks:
  - `brushes -- --list` lists `shared_brush_color_change_repaints_owners`, `linear_relative…`, `spread…`, `radial_origin…`, `brush_opacity…`, `relative_transform…`, `gradient_stop_live…`, `composition_brush…` and `fallback_color…`.
  - `grep -c '"Microsoft.UI.Xaml.Media.RadialGradientBrush"' api/model/ids.lock == 1`.
  - The four tracker files contain no `undecided`.
  - image-diff reports brushes-basic-100 and -150 as PASS.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

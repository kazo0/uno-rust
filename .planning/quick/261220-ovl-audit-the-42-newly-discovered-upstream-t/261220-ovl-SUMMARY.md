---
phase: quick-261220-ovl
plan: 01
subsystem: upstream-test-inventory
tags: [audit, port-status, uno, winui]
plan_head_before: 97b5c29fbee1d172df46a9c5345850ca7cd80c19
completed: 2026-12-20
status: complete
---

# Quick 261220-ovl — Audit the 42 newly discovered upstream tests

**17 covered, 20 uncovered in v1, 2 under the accepted v2 cursor decision, 2 disabled at both pins and 1 ignored on Skia.** All 42 are real methods in 13 Uno inventories. Of 18 matching Rust names in the passing log, one Repeater test covers only part of its namesake. A coverage finding applies to the audited baseline. It does not incorporate subsequent implementation work.

## Evidence and scope

[Phase 09 deferred items](../../phases/09-xaml-compiler-and-theme-trimming/deferred-items.md) and [quick 261220-o7r](../261220-o7r-retain-annotated-upstream-test-methods/261220-o7r-SUMMARY.md) describe the disposable capture, which preserved 3,357 existing rows and added 42. The audit uses `X:/src/uno-rust/target/capture-2bcf3bf/inventory-changes.json`. Headings give exact paths at `X:/src/uno@2644c82a6f`. Each corresponds to `tracking/upstream-tests/uno/<path>.json`. Line numbers point to method declarations.

Rust references are relative to `97b5c29`. L numbers identify exact `test <name> ... ok` lines in `X:/src/uno-rust/target/phase8-9-refresh-tests.log` (SHA-256 `45d11733006fd04a59883383514078e70e1eeb52c902cd2241015a143d96ba34`). I checked the owning test binary, mapped name, setup and assertions under the [tracker rules](../../../tracking/README.md). A dash means no mapped pass. The table describes differences where Rust follows the project's established WinUI translation. A passing test provides evidence only for the stated behavior.

## Implementation groups

| v1 group | Count | Where to start and what existing tests miss |
|---|---:|---|
| input | 2 | `crates/uno-element/tests/hit_test.rs:408` checks two Borders in `z_index_raises_earlier_sibling` (L1876). `panels_composition.rs:733` checks pixels in `when_verify_canvas_zindex` (L2630). Drive actual press and click routing in both new cases. |
| layout | 4 | Add the two StackPanel arrays, the detached LayoutUpdated case and the oversized scrolling matrix. `scroll_viewer_snap_zoom.rs:301,340,370` queries ItemsPresenter. `layout_manager.rs:739` uses two attached elements. `scroll_viewer_viewport.rs:1322` uses a 100-wide child. |
| mouse | 5 | Exercise drag, three double-click scenarios and click-to-clear in `crates/uno-element/tests/text_input.rs`. `when_pointer_selection_lines_trimmed` at 3336 (L3848) tests dragging out of a trimmed line. Verify painted ranges wherever Uno checks pixels. |
| menu | 2 | Test both right-click branches and invoke Select All through the menu. In `text_input.rs`, `when_text_block_is_text_selection_disabled_no_context_flyout` at 3890 (L3824) checks only the disabled flyout. `when_is_text_selection_enabled_context_menu_copy` at 3932 (L3785) starts with selected text and runs Copy. |
| touch | 7 | Exercise five gripper cases and two scroll cases. `crates/uno-element/src/text_editing/text_selection.rs:311,335,392` gates drag and tap paths on mouse input. Test the real touch path, selection lifetime and viewport clipping. |

The [owner decision](../../phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-VERIFICATION.md#accepted-deferrals-owner-decision-2026-12-19-not-gaps) covers ProtectedCursor and multi-contact manipulation. Uno `src/Uno.UI/UI/Xaml/Controls/TextBlock/TextBlock.cs:683–688` explicitly sets ProtectedCursor for both hover tests. Existing cursor plumbing passes basic and capture tests (L2061–2064) without proving hyperlink precedence. None of these 42 requires simultaneous contacts. The touch cases use one finger, including the case where a mouse is released first. TextBox-specific exclusions do not extend to TextBlock.

The Skia ignore is **platform-specific**. The Rust tint path exists at `crates/uno-element/src/image.rs:686–689,800–817`. A direct five-pixel Image test would close the remaining platform-specific evidence gap. `icons.rs:797` (L1911) and `crates/uno-gfx-skia/tests/effects.rs:49` (L4272) exercise a BitmapIcon and a filter respectively. No new v2 deferral is implied.

## Method audit

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Border_CornerRadius_HitTesting` | 1227 | v1 input | — | All three child/background combinations. Dispatch each of 31 presses and check cumulative Border, Rectangle and Grid counts, including transparent centre, clipped outer corners and child hits through the inner curve. Rendering rounded clips alone misses routing. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Grid.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Grid_Child_Canvas_ZIndex` | 189 | v1 input | — | Place Button first, overlapping Border second in Grid. Set Button Canvas.ZIndex to 1 and press/release at its centre. Require exactly one Click. Hit order and paint order alone are insufficient. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Image_Is_Monochromatic` | 397 | Skia ignore | — | Uno lines 390–396 exclude WINAPPSDK and ignore Skia. The test samples red at centre and four corners of a 100×150 UniformToFill Image over blue. Rust supports the tint, but BitmapIcon and filter tests never check this Image fixture. Keep the platform qualification. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Big_Elements_Horizontal_SnapPoints` | 252 | v1 layout | — | Horizontal StackPanel, margin 29, three 400-wide children with asymmetric margins. Assert near [0,433,873], far [433,873,1673], centre [231,653,1273]. |
| `When_Small_Elements_Horizontal_SnapPoints` | 308 | v1 layout | — | Same panel, 40-wide children with different margins. Assert near [0,73,135], far [73,135,215], centre [51,104,175]. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Hyperlink_Hovered_Then_HandCursor_Wins_Over_Selection` | 1442 | v2 | — | With selection enabled, hyperlink entry and exit change the resolved cursor from IBeam to Hand and back. ProtectedCursor decision applies. |
| `When_Hyperlink_Hovered_Without_Selection_Then_Hand_Else_Null` | 1478 | v2 | — | With selection disabled, expect Arrow → Hand → Arrow. The method name says Null, but the assertions inspect the resolved cursor. Same owner decision. |
| `When_IsTextSelectionEnabled_Chunking_DoubleTapped` | 1843 | v1 mouse | — | Double-click the first quarter of `Hello_world`. All ten vertical slices must show selection across the underscore. |
| `When_IsTextSelectionEnabled_ContextMenu_SelectAll` | 2154 | v1 menu | — | Right-click, find and click Select All in the menu, wait for selection and repaint, then verify all ten highlight slices. Keyboard Select All and Copy exercise different commands or input. |
| `When_IsTextSelectionEnabled_Disabled_Hides_Grippers` | 1698 | v1 touch | — | Tap to create grippers, disable selection, then verify the gripper pair is gone. |
| `When_IsTextSelectionEnabled_DoubleTapped` | 1794 | v1 mouse | — | Double-click the centre of `hello uno`. Highlight slices 0–4, leave 6–9 clear and skip the boundary slice. |
| `When_IsTextSelectionEnabled_Finger_DragGripper_ExtendsSelection` | 1614 | v1 touch | — | Select `hello` by touch, release, then drag the end handle to extend to `hello uno`. One finger, sequential gestures. |
| `When_IsTextSelectionEnabled_PointerDrag` | 1511 | v1 mouse | — | Drag from centre to right edge of `Hello world`. Slices 0–4 must be clear and 6–9 highlighted. A string or clipboard assertion misses paint. |
| `When_IsTextSelectionEnabled_Scrolled_Out_Of_View_Then_Hides_Grippers` | 1734 | v1 touch | — | Show both handles, scroll to 400 and wait for both to hide, then return to zero and require both visible again. |
| `When_IsTextSelectionEnabled_Tap_Gripper_Keeps_Selection` | 1657 | v1 touch | — | Tap the bottom of the end handle without moving. Keep `hello` selected after trimming trailing space and keep the grippers present. |
| `When_IsTextSelectionEnabled_TappedFinger_Then_SelectsWord` | 1584 | v1 touch | — | One tap in the first quarter of `hello uno` selects `hello` after trimming trailing space and creates both grippers. |
| `When_IsTextSelectionEnabled_TappedMouse_Then_ClearSelection` | 1557 | v1 mouse | — | Start with SelectAll, assert full text, click at centre and require empty SelectedText. |
| `When_IsTextSelectionEnabled_TouchScroll_Then_DoesNotAlterSelection` | 2295 | v1 touch | — | Mouse-select a nonempty range first, release the mouse, then drag one finger up 300 in the ScrollViewer. Preserve the exact selected string. |
| `When_IsTextSelectionEnabled_TouchScroll_Then_DoesNotSelectText` | 2263 | v1 touch | — | Drag one finger up 300 over a long wrapped TextBlock in the ScrollViewer. SelectedText must remain empty. |
| `When_IsTextSelectionEnabled_Wrapping_DoubleTapped` | 1885 | v1 mouse | — | Wrap one long word at width 50. Check no initial highlight, then double-click and verify highlight in both first and last sixths. |
| `When_TextBlock_RightTapped` | 2057 | v1 menu | — | Run both selection flags. Right-click an initially unselected TextBlock and check the root popup list and open flyout when enabled, empty list when disabled. Existing Copy starts with a selection. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/ViewportTests.mux.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `ValidateItemsRepeaterScrollHostScenario` | 133 | Disabled | `crates/uno-element/tests/items_repeater_scroll.rs:2234` `validate_items_repeater_scroll_host_scenario` L2171 | Partial only. Rust checks the final initial viewport, vertical scroll and x clamping to 300. Missing the three initial measures, completed ViewChanged signals and 2× zoom rect (300,100,100,150). Both upstream pins disable this test. |
| `ValidateLoadUnload` | 931 | Disabled | — | Both pins disable it. Repeatedly detach and reattach across unordered loads, move between two scrolling surfaces, bound subscriber counts, collect the repeater and check no stale callbacks. CollectionChanged cleanup alone is different. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_LayoutUpdated_Not_In_Visual_Tree` | 83 | v1 layout | — | Load only the Border. Also notify an unattached Button. Each gets two ordered handlers with null sender/args, allowing either element first. The existing test attaches both elements. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.TransformToVisual.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_PaddedElementBiggerThanParentScrollViewer_Then_TransformToVisual` | 679 | v1 layout | — | 300×300 Border in 200×200 ScrollViewer. Check full bounds at margin minus offset within 1 px, including half and full scroll on each enabled axis and both together. Lines 398–678 have 144 Skia rows out of 256. The smaller-child test never scrolls. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_XamlRoot.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Loaded_Matches_Window_Root` | 20 | Covered | `crates/uno-element/tests/xaml_root.rs:380` `when_loaded_matches_window_root` L4228 | Headless TestRoot fires Loaded, then layout runs. Checks content identity and XamlRoot size against RenderSize. Rust obtains the root after the pump, while Uno captures the reference in Loaded and checks it afterwards. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ObjectAnimationUsingKeyFrames.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Animate` | 47 | Covered | `crates/uno-anim/tests/key_frames.rs:325` `when_animate` L321 | Three discrete values, final v3 and Filling. The DP callback records v3 once. Uno’s ordinary property records a redundant final assignment. |
| `When_BeginTime` | 278 | Covered | `crates/uno-anim/tests/key_frames.rs:525` `when_begin_time` L323 | Stop at 5 ms before a 100 ms start. No value changes and state Stopped. |
| `When_PauseResume` | 119 | Covered | `crates/uno-anim/tests/key_frames.rs:376` `when_pause_resume` L328 | Pause after v2, tick past the nominal end and verify frozen history and pause state. Resume to v3 and Filling, with DP deduplication. |
| `When_RepeatCount` | 164 | Covered | `crates/uno-anim/tests/key_frames.rs:404` `when_repeat_count` L329 | Count 3. Assert three v1/v2 cycles, v3 at final fill and Filling. WinUI resets intermediate cycle boundaries where Uno emits v3. |
| `When_RepeatDuration` | 202 | Covered | `crates/uno-anim/tests/key_frames.rs:447` `when_repeat_duration` L330 | 300 ms repeat on 100 ms natural duration. WinUI clips at 30 ms and fills holding v1. Uno checks nine writes and ignores Skia for flakiness. Rust pins the native calculation. |
| `When_RepeatForever` | 236 | Covered | `crates/uno-anim/tests/key_frames.rs:482` `when_repeat_forever` L334 | More than nine changes, alternating v1/v2 prefix, still Active, then stop. No final fill in WinUI. Uno includes v3 each cycle. |
| `When_Stop` | 83 | Covered | `crates/uno-anim/tests/key_frames.rs:350` `when_stop` L335 | Stop after v2, advance past the final frame, reject v3 and verify Stopped plus the restored null DP base. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Path.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_EllipseGeometry_To_StreamGeometry_Round_Trips` | 430 | Covered | `crates/uno-element/tests/shapes.rs:1071` `when_ellipse_geometry_to_stream_geometry_round_trips` L3464 | Ellipse at (30,20), radii 30 and 20, measured Path 60×40 ±1. Native translation uses ellipse data directly. It does not test Uno’s internal stream converter. |
| `When_StreamGeometry_PolyBezierTo_Renders` | 380 | Covered | `crates/uno-element/tests/shapes.rs:1050` `when_stream_geometry_poly_bezier_to_renders` L3482 | Same six points in a PolyBezierSegment, open stroked Path, both desired dimensions positive. The assertion is measurement only. |
| `When_StreamGeometry_PolyQuadraticBezierTo_Renders` | 405 | Covered | `crates/uno-element/tests/shapes.rs:1060` `when_stream_geometry_poly_quadratic_bezier_to_renders` L3484 | Same four points in a PolyQuadraticBezierSegment, open stroked Path, both desired dimensions positive. |

### `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Shapes/Given_Path_FillRule.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_EvenOdd_Holes_Nested_Region` | 63 | Covered | `crates/uno-element/tests/shapes.rs:1185` `when_even_odd_holes_nested_region` L3473 | Nested clockwise rectangles. Screenshot centre (50,50) white and ring (10,10) red, tolerance 30. |
| `When_NonZero_Fills_Nested_Region` | 48 | Covered | `crates/uno-element/tests/shapes.rs:1176` `when_non_zero_fills_nested_region` L3468 | Same clockwise contours. Screenshot centre and ring both red, tolerance 30. |

### `src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/BorderTests/Given_Border.cs`

| Uno method | Line | Finding | Rust evidence | Comparison |
|---|---:|---|---|---|
| `When_Child_Has_Fixed_Size_Smaller_than_Parent` | 68 | Covered | `crates/uno-element/tests/panels_border.rs:345` `when_child_has_fixed_size_smaller_than_parent` L2591 | Despite the name, the child is 500×500 in a 100×100 parent. Parent desired size and child slot both 100×100. |
| `When_Child_Is_Not_Stretch_With_MinSize` | 228 | Covered | `crates/uno-element/tests/panels_border.rs:605` `when_child_is_not_stretch_with_min_size` L2589 | Left/top alignment with minimum 100×100. Parent measures 500×500 and the child’s aligned rectangle is 100×100. |
| `When_Child_Is_Stretch` | 101 | Covered | `crates/uno-element/tests/panels_border.rs:392` `when_child_is_stretch` L2587 | Default stretch. Parent measures 500×500 and the child receives its entire slot at (0,0). |
| `When_Top_Align_Nested_With_Margin` | 127 | Covered | `crates/uno-element/tests/panels_border.rs:437` `when_top_align_nested_with_margin` L2595 | Top-aligned middle Border with margin (15,5,0,7). Desired size and first two slots 65×34, innermost slot 50×22. Rust exercises real layout despite Uno’s unit-harness guard. |

## WinUI cross-checks

These references use Git objects from `X:/src/microsoft-ui-xaml@14364e6c`, independent of the checkout. Paths below the Repeater entry are relative to `src/dxaml/xcp/`.

- `src/controls/dev/Repeater/APITests/ViewportTests.cs:115–117,531–533` marks both tests with `TestProperty("Ignore", "True")`. Uno lines 131–133 and 929–931 carry unconditional Ignore attributes. The trailing comments explain the capture change. Neither test is a scanner artifact.
- `core/core/elements/Border.cpp:216,261,649`, `uielement.cpp:2773,3095,6564` and `StackPanel.cpp:145` cover measure/arrange, hit testing, Z order, transforms and irregular points. `core/layout/LayoutManager.cpp:421–444` dispatches LayoutUpdated based on subscribers. `dxaml/lib/XamlRoot_Partial.cpp:70,99` exposes content and size. [Phase 03-06](../../phases/03-layout-composition-text-and-first-pixels/03-06-SUMMARY.md) records the headless root translation.
- `core/text/TextBlock/TextBlock.cpp:3488–3511,3543,3775–3798` selects the cursor and routes input. `core/text/common/TextSelectionManager.cpp:515,663,704,895,1034` handles double tap, movement, press, right tap and tap. `core/core/elements/icon.cpp:1315` tints BitmapIcon. Uno's internal Image tint has a distinct test surface.
- [Phase 04-06](../../phases/04-styling-templating-animation-and-binding/04-06-SUMMARY.md) documents the native scheduler and dependency-property (DP) target. `core/animation/ObjectAnimationUsingKeyFrames.cpp:136–159` selects discrete values. `animation.cpp:299–340` advances the key segment. `Timeline.cpp:781–797,1043–1085` limits duration and advances fractional progress, using the final value on expiry. This explains the repeat histories. The earlier summary's estimate of six missed rows is superseded by seven verified additions. NativeAOT-only assertion-library guards do not exclude the Rust cases.
- [Phase 03-21](../../phases/03-layout-composition-text-and-first-pixels/03-21-SUMMARY.md) records the three internal StreamGeometry translations. `core/core/elements/segment.cpp:217,253` consumes the poly segments, `ellipse.cpp:251,400` supplies ellipse bounds and geometry, and `geometry.cpp:2088` distinguishes alternate and winding fills. The five tests cover the native Path behavior. Only the two fill-rule tests assert raster pixels.

## Verification

Compared all 42 unique (inventory, method) pairs with the capture in both directions, checked the 13 pinned source blobs against inventory metadata and confirmed the methods were absent from the tracked baseline. Checked exact test definitions and passing log locations for all 18 candidates, then excluded the partial Repeater match. No tracker refresh, implementation, build or new test run was performed for this documentation task.

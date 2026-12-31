---
phase: 14-text-keys-and-theme-animations
plan: 03
subsystem: element
tags: [theme-animation, transition-target, layout-transition, clip, hit-test]

requires: []
provides:
  - "theme_layer: a hidden opacity, transform with origin and clip of each element (WinUI's CTransitionTarget)"
  - "All generators of theme animations and all layout transitions move the hidden layer"
  - "layout_clip is cut with the clip of the layer, for drawing and hit test"
affects: [14-05, 14-06, 14-10]

actuals:
  tokens: 34161
  tasks: 3
  commits: 6
  plan_head_before: aa91921de54b9326bca89751f64c891376a249cc
  plan_head_after: 1bc04e64ddc1eed3a37374df4c029dd84ff51ff2

tech-stack:
  added: []
  patterns:
    - "A hidden property is a runtime property whose name holds U+0001; its number is looked up by name on each use and never kept"

key-files:
  created:
    - crates/uno-element/src/theme_layer.rs
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/focus_rect.rs
    - crates/uno-element/src/theme_generator.rs
    - crates/uno-element/src/theme_animations.rs
    - crates/uno-element/src/theme_animation_base.rs
    - crates/uno-element/src/layout_transition.rs
    - crates/uno-element/src/simple_transitions.rs
    - crates/uno-element/src/transition_target.rs
    - crates/uno-element/tests/theme_animations.rs
    - crates/uno-element/tests/layout_transitions.rs
    - crates/uno-element/tests/state_change.rs
    - crates/uno-xaml/tests/loader.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs.json

key-decisions:
  - "The hidden opacity and the hidden origin are runtime properties on UIElement, not a fallback object"
  - "The names hold U+0001, a character that XML 1.0 cannot write: a plain dotted name was reachable from markup"
  - "Once a generator clipped an element the clip stays, also at rest, as WinUI's m_hasClipAnimation"
  - "The clip origin is written on the layer by the generator, because no generator animates it"

patterns-established: []

requirements: [ANIM-03]
requirements-completed: []

duration: about 55min
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 03: The Theme Layer Summary

**Each element can have a hidden opacity, transform with origin and clip, as WinUI's `CTransitionTarget`; all 16 theme animations and all layout transitions move it, and `Opacity`, `RenderTransform`, `RenderTransformOrigin` and `Clip` stay as the app has set them.**

ANIM-03 is not ticked: Storyboards still refuse theme animations, plan 14-05 changes that.

## Commits

| Task | Red | Green |
|------|-----|-------|
| 1: hidden opacity and transform | 6c3bad50 | a585e89b |
| 2: generators and layout transitions use the layer | 5373b1f0 | cc0945dc |
| 3: the clip is drawn and hit tested | 9f5be0e3 | 1bc04e64 |

## How it works

- `ElementRenderState` has one more field, `Option<Box<ThemeLayer>>`: one pointer for an element without a layer. The first generator makes the box.
- Opacity: `element_opacity` multiplies the opacity of the element with the hidden one.
- Transform: `element_transform_matrix` is RenderTransform, then the layer, then the mirror for right to left, then the layout transform. `when_transform_composes_after_render_transform` (with a rotation) and `when_right_to_left_transform_applies_before_flip` hold the order.
- Clip: `layout_clip` cuts the clip of the arrange with the render size moved by the hidden clip transform about its origin. Its only callers are `VisualState::of` and the hit test; no measure or arrange code reads it.
- The way for the opacity is that of the runtime properties. The fallback object of the plan was not needed.

## Size

| State | Bytes | Difference to before |
|-------|-------|------|
| Before the first change | 6,950,912 | |
| After task 1 | 6,951,936 | +1,024 |
| After the plan | 6,953,984 | +3,072 |

The limit of this plan is +20 KB. `max_bytes` is 7,119,974 and did not change; 165,990 bytes are free.

## Checks

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast` | 6065 passed, 0 failed, 1 ignored (a doc example in control_template.rs, there before) |
| `cargo test -p uno-capi` | 71 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the log, phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `image-diff --all` | exit 0: 83 pictures rendered in this run pass, and s01-scene passes, whose candidate is a committed file. `UNO_ORACLE_STARTED` was not set, so the tool did not check the age of the candidates; none is older than the workspace run. All rendered candidates are byte for byte those that the main checkout had from 2026-12-30, before this plan |
| golden, golden-browser, golden-browser-linux, Cargo.lock, size-budget.toml against 967c93ac | no difference |
| crates/uno-meta, crates/uno-anim against the base | no difference |

Two edits fall outside the workspace run for certain or perhaps, and neither changes behaviour: the wrapping of one doc comment in `ui_element.rs` came after the compile, and the type alias `Fade` in `tests/theme_animations.rs` came while the run compiled its first dependencies. Clippy, the uno-capi tests, the test files named by the three tasks, the pictures and the size ran on the final code. No browser check was run: the plan asks for none.

## Red runs

**Task 1**, 54 passed and 10 failed:

- `when_opacity_multiplies_element_opacity`: "expected 0.4, got 0.800000011920929"
- `when_opacity_out_of_range_is_clamped`: "expected 0.25, got 0.5"
- `when_translate_x_animated_by_reference`: left (0.0, 0.0), right (25.0, 0.0)
- `a_layer_works_before_and_after_a_swap_of_the_registry`: left F64(0), right F64(1)

**Task 2**, three test files:

- theme_animations, 32 passed and 33 failed: "FadeIn at 0 ms: Opacity is that of the app: left 0.800000011920929, right 0.8"; "nothing pressed the element: left 2, right 0"
- layout_transitions, 12 passed and 8 failed: "Entrance, the element enters, 0 ms" (the RenderTransform was replaced); "leaving opacity mid-animation, got 1"
- state_change, 4 passed and 2 failed: "entrance starts transparent", left 1.0, right 0.0

**Task 3**, 64 passed and 6 failed: the three `when_clip_transform_*`, `split_open_uncovers_the_element_from_its_middle`, `the_clip_of_the_layer_is_cut_with_the_clip_of_the_layout` (pixels red where white was expected) and `when_origin_set_twice_only_first_is_kept` (left (0.0, 0.0), right (0.25, 0.75)).

## Tests that look at another place now

They read the hidden opacity, transform and origin instead of the public ones. A script compared every number in every changed test function with 967c93ac: times and end values are the same. The one difference is `when_origin_set_twice_only_first_is_kept`, which sets a second clip origin (1.0, 1.0) in addition.

**theme_animations.rs:** when_fade_in_theme_animation_animates_opacity, when_fade_out_theme_animation_animates_opacity, tracer_fade_in_theme_animation_fades_opacity_on_the_fake_clock, tracer_from_offset_translates_the_composite_transform, when_pop_in_translates_from_offset_and_fades, when_pop_out_fades_out, when_pointer_down_and_pointer_up_scale_the_composite_transform, when_reposition_translates_from_offset, when_drag_item_scales_and_fades, when_drag_over_translates_in_the_direction, when_drill_in_scales_and_fades_entrance_and_exit, when_drill_out_scales_and_fades_entrance_and_exit, when_drop_target_item_scales, when_split_open_runs_background_content_and_faceplate, when_split_close_runs_background_content_and_faceplate, when_swipe_back_translates_from_offset, when_swipe_hint_translates_down_and_back, when_theme_animation_target_name_resolves_through_the_namescope, when_easing_null_key_frame_is_discrete, when_easing_curve_key_frame_is_spline_from_inner_control_points, when_fade_in, when_drag_source_start_drag_source, when_drag_source_start_runs_to_end_and_reverts_on_stop, when_drag_between_translates_to_destination, when_origin_set_twice_only_first_is_kept, when_origin_storyboard_begins_value_applies_and_reverts_on_stop, when_popup_theme_transition_stores_offsets_and_generates_storyboard, when_edge_ui_theme_transition_slides_from_edge, when_pane_theme_transition_slides_from_edge, when_content_theme_transition_slides_and_fades; and the tests that use the helpers `assert_origin` and `assert_scale`.

- Fade tests that start at 0 set this base value on the hidden opacity. With an app `Opacity` of 0 the product would stay 0, as in WinUI.
- The last assertion of the PointerDown and PointerUp test is now that `RenderTransform` stays null, not that PointerUp removes it.

**layout_transitions.rs:** all tests that use the helpers `opacity()` and `translate()`, which read the layer now.

**state_change.rs:** transition_storyboard_runs_and_setters_apply_at_animation_precedence, transition_storyboard_is_the_fade_in_theme_timeline.

**Removed or moved:**

- `pointer_up_stop_does_not_accumulate_links` is gone with the list that it tested.
- `when_translate_x_moves_pixels_but_not_layout` and `when_no_transition_target_unaffected` were tests of layout transitions; tests of the layer with these names are in theme_animations.rs.
- `when_transition_target_removed_restores_element` is there too; its old body stays in layout_transitions.rs as `a_finished_delete_transition_leaves_the_elements_at_rest`.

All twelve entries of Given_TransitionTarget.cs are "ported" and name tests of the layer.

## Threats

| Threat | Evidence |
|--------|----------|
| T-14-08, values that are not finite | `when_opacity_out_of_range_is_clamped`, `a_matrix_that_is_not_finite_counts_as_no_transform`, 1e300 in `when_clip_transform_clips_sticky_and_hit_test` |
| T-14-09, hidden name from outside | `the_hidden_properties_of_the_theme_layer_are_unknown_members` (loader), `a_property_path_does_not_find_the_hidden_properties`. See "Doubtful" for the C interface |
| T-14-10, stale number of a property | `a_layer_works_before_and_after_a_swap_of_the_registry` |
| T-14-11, click outside the clip | `when_clip_transform_clips_sticky_and_hit_test`, `split_open_uncovers_the_element_from_its_middle` |
| T-14-SC, packages | no package added, Cargo.lock unchanged |

`a_storyboard_still_refuses_a_theme_animation` proves the first prohibition.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The hidden name could be written in markup**
- **Found during:** Task 1
- **Issue:** with the name `ThemeLayer.Opacity` the loader accepted `<Border UIElement.ThemeLayer.Opacity="0"/>`, because it splits at the first dot.
- **Fix:** the names hold U+0001, which XML 1.0 allows neither as a character nor as `&#1;`.
- **Commit:** a585e89b

### Other differences

- Four files changed that the plan does not list: `crates/uno-xaml/tests/loader.rs` (the tests of uno-element have no loader), `focus_rect.rs` (`intersect` is visible in the crate now), `theme_animation_base.rs` (the list of owned objects is gone) and `simple_transitions.rs` (a note).
- `hit_test.rs` did not change: it reads `layout_clip` already.
- `PointerDownThemeAnimation_Partial.cpp` and `PointerUpThemeAnimation_Partial.cpp`, which the plan names, do not exist in WinUI at 14364e6c. The code is in ThemeAnimations.cpp.
- The clippy run and the gates first ran by mistake in the worktree of plan 14-01, because both executors used one shell setup file with the same name. They compiled there and changed no source. All were repeated in this worktree, and the results above are from here.

## Known Stubs

None.

## Doubtful

- **C interface, a decision for the owner:** T-14-09 is mitigated for XAML and property paths only. From reading the code, `uno_property_by_name` with the exact name including U+0001 finds a hidden property after a generator registered it. The same holds for other code that passes a raw string to `property_by_name`, such as `TextMemberPath` of AutoSuggestBox. `TypeRef::properties()` lists them too. No test covers this. A block belongs in uno-capi or uno-meta, which this plan does not change.
- **Rotated panel:** the ancestor clip of a panel is mapped into the panel as a bounding box. A panel turned by 45 degrees shows a little more than its slot while a split animation clips it (`ponytail:` comment in framework_element.rs).
- **Speed:** an element without a layer pays one look at its render state for opacity, matrix and clip each. This was not measured.

## Notes for later plans

**14-05**
- `theme_layer::{opacity_property, transform_origin_property, transform, clip_transform}` give the targets. Never store the number of a property.
- `ThemeGeneratorHelper` needs the resolved element. A target name alone gives timelines without a target.
- Generate PointerUp before the storyboard of PointerDown stops: it reads the present scale of the layer. Within the 10 ms begin delay of PointerDown the scale is still 1 and PointerUp has no timelines.
- `a_storyboard_still_refuses_a_theme_animation` has to be turned round there.
- A layout transition and a theme animation of one element share the one layer.
- An app `Opacity` of 0 stays invisible during FadeIn.

**14-06**
- After a split animation the element stays clipped to its bounds, as in WinUI. Shadows and other content that reaches over the bounds of a ComboBox popup are cut from then on.
- `ThemeAnimationState.owned` is gone.

**14-10**
- The fades of ToolTip act on the hidden opacity. Code or a test that reads the public `Opacity` to see a fade has to read the layer or the visual.

**Merge with phases 13 and 28**
- Phase 13 changes `ui_element.rs` (zoom in hit test and TransformToVisual), phase 28 changes sizes that are not finite. Whoever merges second runs `transforms`, `hit_test` and the zoom tests.

## Self-Check: PASSED

- The created file and the six commits exist on the branch.
- Every test that this summary names exists, except `pointer_up_stop_does_not_accumulate_links`, which was removed.

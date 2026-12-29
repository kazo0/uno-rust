---
phase: 04-styling-templating-animation-and-binding
plan: 09
subsystem: animation
tags: [rust, uno-element, theme-animations, theme-generator, transitions, brush-transition, storyboard]
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-03: Timeline/Storyboard engine, time manager, handoff registry, dependent-animation seam"
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-06: Double/Color/Point/Object key-frame animations, easing and KeySpline"
provides:
  - ThemeAnimationBase (namescope target resolution, generated storyboard cache, begin/stop)
  - ThemeGenerator / ThemeGeneratorHelper (PVL tables and key-frame storyboard builder)
  - all 16 API-model *ThemeAnimation classes with DPs, vtables and generated storyboards
  - Transition base, TransitionCollection, NavigationTransitionInfo
  - Content/EdgeUI/Popup/Pane theme transitions, Brush/Scalar/Vector3 transitions
  - BackgroundTransition brush colour animation hook and ScalarTransition opacity/rotation hook
affects: [04-12]

estimate:
  tokens: 90000
actuals:
  tokens: 85478
  tasks: 3
  commits: 3
plan_head_before: 73a432c4de3a23456dd6a785c7ade5ff6adca87b
plan_head_after: 3a295eaec0e4b05061ea503d88821935fd28916f

tech-stack:
  added: []
  patterns:
    - Theme animations chain their vtable to uno-anim's Timeline base and store ThemeAnimationState (generator fn, storyboard cache, owned clip transform) in class data
    - ThemeGeneratorHelper groups key frames by target property into one DoubleAnimationUsingKeyFrames per property and targets objects/property indices directly
    - Generated theme timelines set EnableDependentAnimation (no IsThemeGenerated flag in the 04-03 engine) so transform-target timelines tick on the UI thread
    - Theme animations use a CompositeTransform on UIElement.RenderTransform (TransitionTarget is not in the API model); TransformOrigin maps to RenderTransformOrigin
    - BrushTransition animates the new SolidColorBrush.Color with a ColorAnimation from old to new colour; a change at animation precedence skips it

key-files:
  created:
    - crates/uno-element/src/theme_animation_base.rs
    - crates/uno-element/src/theme_generator.rs
    - crates/uno-element/src/theme_animations.rs
    - crates/uno-element/src/transition.rs
    - crates/uno-element/src/transition_collection.rs
    - crates/uno-element/src/simple_transitions.rs
    - crates/uno-element/tests/theme_animations.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeAnimation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratorHelper.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratedTimeline.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_BackgroundTransition.cs.json
  modified:
    - crates/uno-anim/src/lib.rs
    - crates/uno-anim/src/storyboard.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-element/src/ui_element.rs

key-decisions:
  - "TransitionTarget is not in the API model: theme animations target the element's RenderTransform CompositeTransform, map TransformOrigin to RenderTransformOrigin, and keep the clip-layer CompositeTransform alive on the animation state until plan 04-12"
  - "Theme-generated timelines set EnableDependentAnimation true because the 04-03 engine has no IsThemeGenerated flag and transforms have no parent element in its independent allow-list"
  - "The PVL rows present in Uno's ThemeGenerator.uno.cs dump (FadeIn/FadeOut and the drag/drop rows) are ported verbatim; PopIn/PopOut, Reposition, SwipeBack, EdgeUI/Pane and Content transition rows follow the WinUI partials and documented durations"
  - "PointerDown/PointerUp use a fixed CompositeTransform depression instead of WinUI's PlaneProjection tilt and pointer-scrubbed PointerAnimationUsingKeyFrames (neither type is in the model); PointerUp's Completed callback removes the RenderTransform"
  - "BrushTransition animates the new brush's Color with ColorAnimation(EnableDependentAnimation=true) over Duration and skips when Background is written at animation precedence (VSM/storyboard)"
  - "PopupThemeTransition stores its offsets and generates/plays its storyboard against a directly-begun target; popup triggering is Phase 5"

requirements-completed: [ANIM-03]

coverage:
  - id: D1
    description: "FadeIn/FadeOut generate real storyboards and run at animation precedence on the fake clock (tracer)"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/theme_animations.rs#tracer_fade_in_theme_animation_fades_opacity_on_the_fake_clock"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/theme_animations.rs#tracer_from_offset_translates_the_composite_transform"
        status: pass
    human_judgment: false
  - id: D2
    description: "All 16 API-model *ThemeAnimation classes are ported with vtables, DPs and generator tables; each runs its storyboard"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/theme_animations.rs (when_pop_in_*, when_pointer_down_*, when_drill_in_*, when_split_open_*, ... 16 types)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Given_ThemeAnimation, Given_ThemeGeneratorHelper and Given_ThemeGeneratedTimeline rows ported (24 ported, 2 n/a) with inventories"
    requirement: ANIM-03
    verification:
      - kind: automated_ui
        ref: "cargo xtask port-status --check --test-log target/test.log (theme_animations.rs 24/24 passing)"
        status: pass
    human_judgment: false
  - id: D4
    description: "TransitionCollection, Transition and NavigationTransitionInfo are ported with storage and activation"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/theme_animations.rs#when_transition_collection_adds_and_removes, #all_theme_animation_and_transition_types_activate_by_name"
        status: pass
    human_judgment: false
  - id: D5
    description: "Content/EdgeUI/Popup/Pane theme transitions store their DPs and generate/run storyboards; Popup triggering recorded as Phase 5"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/theme_animations.rs#when_popup_theme_transition_stores_offsets_and_generates_storyboard, #when_edge_ui_theme_transition_slides_from_edge, #when_pane_theme_transition_slides_from_edge, #when_content_theme_transition_slides_and_fades"
        status: pass
    human_judgment: false
  - id: D6
    description: "BrushTransition animates a background brush colour change over Duration instead of snapping (Uno Given_BackgroundTransition)"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/theme_animations.rs#when_has_brush_transition, #when_animation_with_brush_transition"
        status: pass
    human_judgment: false
  - id: D7
    description: "ScalarTransition animates Opacity over Duration; Vector3Transition stores components and samples on the UI thread"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/theme_animations.rs#when_scalar_transition_animates_opacity, #when_vector3_transition_samples_components"
        status: pass
    human_judgment: false

duration: ~2 h
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 09: Theme Animations, Theme Generator and Non-Layout Transitions Summary

**ANIM-03 part 1 delivered: all 16 API-model `*ThemeAnimation` classes generate and run real storyboards through the 04-03/04-06 engine, and `TransitionCollection` plus every non-layout transition type stores, generates and ticks (including `BrushTransition` animating background colour changes over its Duration).**

## Performance

- **Duration:** ~2 h
- **Tasks:** 3
- **Files modified:** 19 (11 created, 8 modified; 4 upstream test inventories)
- **Tests:** 51 in `tests/theme_animations.rs`; workspace 0 failed

## Accomplishments

- `theme_generator.rs`: port of WinUI `ThemeGenerator`/`ThemeGeneratorHelper` with the `vsanimation.h` storyboard/target ids, the PVL transform tables (FadeIn/FadeOut and drag/drop rows verbatim from Uno's dump, the rest from the WinUI partials), key-frame grouping by property, begin-time key-time correction, steady-state generation, spline easing from the inner control points, and the zero-duration object key frame for transform origins.
- `theme_animation_base.rs`: `ThemeAnimationBase` with `create_storyboard`, `begin` (explicit target or namescope-resolved `TargetName`/attached `Storyboard.TargetName`, recording `StoryboardTargetUnresolved` in strict mode for T-04-25), handoff-ordered begin-then-stop of the previous run (T-04-26), and `stop`/`storyboard` accessors.
- `theme_animations.rs`: all 16 model theme animations — FadeIn/FadeOut, PopIn/PopOut, PointerUp/PointerDown, Reposition, DragItem/DragOver, DrillIn/DrillOut, DropTargetItem, SplitOpen/SplitClose, SwipeBack/SwipeHint — each with its vtable in `VTABLES`, its model DPs, its WinUI partial constants (Drill/Split/SwipeHint/PointerUp durations and easing) and its generator rows.
- `transition.rs` / `transition_collection.rs`: `Transition` base and `TransitionCollection` (ordered list, `Transition`-only adds, removal/clear/len/get/items).
- `simple_transitions.rs`: ContentThemeTransition (offsets, incoming/outgoing/layout storyboards), EdgeUIThemeTransition and PaneThemeTransition (edge offsets from render size, load/unload storyboards), PopupThemeTransition (From offsets, load/unload storyboards), BrushTransition (Duration-driven brush colour animation hooked into Border/Panel/ContentPresenter `Background` changes), ScalarTransition (Duration-driven Opacity/Rotation animation hooked into UIElement changes), Vector3Transition (Duration/Components storage + component-masked UI-thread `sample`), NavigationTransitionInfo (navigation state storage).
- Tests: 51 integration tests including the tracer, one semantic test per theme animation type, ported `Given_ThemeAnimation` (4/4), `Given_ThemeGeneratorHelper` (15/15), `Given_ThemeGeneratedTimeline` (5 ported, 2 n/a), `Given_BackgroundTransition` (2/2), activation by name for every new type, and T-04-25 unresolved-target coverage.

## Task Commits

1. **Task 1: Tracer - FadeIn/FadeOut theme animations, base and generator** — `940381c` (feat)
2. **Task 2: The full API-model theme animation set** — `c8df8e1` (feat)
3. **Task 3: TransitionCollection and non-layout theme transitions** — `3a295ea` (feat)

## Verification

- `cargo test -p uno-element --test theme_animations`: 51 passed, 0 failed.
- `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB`): exit 0, 0 failed.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --test-log target/test.log`: exit 0 (`theme_animations.rs` 24/26 ported, 24/24 passing; `simple_transitions.rs` 2/2 passing).
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- Acceptance greps: `Implements:` theme animations = 16; `when_` tests = 38; transition/transition_collection `Implements:` sum = 2; `background_transition`/`brush_transition` tests present.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `uno-anim` accessors for out-of-crate timeline classes**
- **Found during:** Task 1
- **Issue:** `TIMELINE_VTABLE`/`validate_set` were crate-private, and the generator needed to read a timeline's manual target property and set a target from `&DependencyObject`.
- **Fix:** Added `uno_anim::timeline_vtable()`, `uno_anim::timeline_validate_set()`, `Storyboard::target_property_index()`; `Storyboard::set_target` now takes `&DependencyObject` (existing callers deref-coerce).
- **Files modified:** `crates/uno-anim/src/lib.rs`, `crates/uno-anim/src/storyboard.rs`
- **Commit:** `940381c`, `3a295ea`

**2. [Rule 2 - Missing Critical] Theme-generated timelines tick on the UI thread**
- **Found during:** Task 1
- **Issue:** The 04-03 independent-animation allow-list requires a transform to have a parent element, so `CompositeTransform` timelines were treated as dependent and never wrote.
- **Fix:** `ThemeGeneratorHelper` sets `EnableDependentAnimation` on the generated key-frame animations (the engine has no `IsThemeGenerated` flag).
- **Files modified:** `crates/uno-element/src/theme_generator.rs`
- **Commit:** `940381c`

**3. [Rule 2 - Missing Critical] `TransitionTarget` is not in the API model**
- **Found during:** Task 1/2
- **Issue:** WinUI animates `UIElement.TransitionTarget`'s own `CompositeTransform`, clip transform and origins; that internal type is absent from the model.
- **Fix:** Theme animations reuse/install a `CompositeTransform` on `UIElement.RenderTransform`, write `TransformOrigin` as `RenderTransformOrigin`, and target the clip-layer `CompositeTransform` on an object owned by the animation state (kept alive by `ThemeAnimationState.owned`). The clip layer is not yet attached to rendering; plan 04-12 (`TransitionRoot`/`TransitionTarget`) re-points it.
- **Files modified:** `crates/uno-element/src/theme_generator.rs`, `crates/uno-element/src/theme_animation_base.rs`, `crates/uno-element/src/theme_animations.rs`
- **Commit:** `c8df8e1`

**4. [Rule 1 - Port boundary] PointerDown/PointerUp tilt**
- **Found during:** Task 2
- **Issue:** WinUI's PointerDown/PointerUp use `PlaneProjection` (no vtable yet) and `PointerAnimationUsingKeyFrames` (not in the model, pointer-scrubbed).
- **Fix:** Ported the depression half as a `CompositeTransform` scale animation with WinUI's 10 ms delay / 0.97 factor and PointerUp's 150 ms / 200 ms return; PointerUp's Completed handler removes the `RenderTransform`. The 3D tilt is recorded as a simplification (revisit with input in Phase 5).
- **Files modified:** `crates/uno-element/src/theme_animations.rs`
- **Commit:** `c8df8e1`

**5. [Rule 2 - Missing Critical] Brush/Scalar transition hooks outside the plan's file list**
- **Found during:** Task 3
- **Issue:** `BrushTransition` must hook the `Background` change path on Panel/Border/ContentPresenter and `ScalarTransition` the Opacity/Rotation path on UIElement.
- **Fix:** Added `on_background_changed` calls to `border.rs`, `panel.rs` (new `panel_property_changed`), `content_presenter.rs` and `on_scalar_property_changed` to `ui_element.rs`.
- **Files modified:** `crates/uno-element/src/border.rs`, `panel.rs`, `content_presenter.rs`, `ui_element.rs`, `simple_transitions.rs`
- **Commit:** `3a295ea`

**6. [Rule 1 - Test adaptation] WinUI/Uno divergences documented in ported tests**
- **Found during:** Task 2
- **Issue:** The 04-03 engine writes key-frame values on the first tick rather than synchronously in `Begin`; `TransitionTarget` assertions became element/CompositeTransform assertions; `ClipTransformOrigin` has no target property yet; `Storyboard.SetTarget` is refused while filling (Uno retarget row marked n/a).
- **Fix:** Adapted assertions with comments; `Given_ThemeGeneratedTimeline`'s retarget row and the Uno-specific `IsThemeGenerated` dispatch row are dispositioned `n/a:<reason>` in the inventory.
- **Files modified:** `crates/uno-element/tests/theme_animations.rs`, tracking inventories
- **Commit:** `c8df8e1`

## Known Stubs / Simplifications

- No `todo!()`/`unimplemented!()` stubs; the stub gate is clean.
- `PopupThemeTransition` generates and plays its storyboard against a directly-begun target; popup-open triggering is **Phase 5** (popups do not exist yet).
- `EntranceThemeTransition`, `AddDeleteThemeTransition`, `RepositionThemeTransition` and `ReorderThemeTransition` (layout-pass driven) are **plan 04-12** (Pitfall 7, same requirement ANIM-03 part 2).
- PVL rows for PopIn/PopOut, Reposition, SwipeBack, EdgeUI/Pane and Content transitions are not in Uno's dumped table; they encode the WinUI partials' documented durations/offsets (edge-probe flag from the plan: verify-work may spot-check rows not covered by ported tests).
- `PointerDown`/`PointerUp` 3D tilt (`PlaneProjection` + pointer-scrubbed key frames) is omitted as described above.
- `Vector3Transition` has no `UIElement.Scale`/`Translation` hook because `uno-props` has no `Vector3` value yet; its Duration/Components storage and `sample` tick are implemented.
- `SplitOpen`/`SplitClose` clip-layer timelines target an animation-owned `CompositeTransform` not yet wired to rendering (awaiting `TransitionTarget` in plan 04-12).

## Threat Flags

None - no new network, auth or file-access surface. Target-name resolution records `StoryboardTargetUnresolved` in strict mode (T-04-25) and repeated begins hand off through the 04-03 one-animation-per-property registry (T-04-26).

---

*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- All created source/test/inventory files exist on disk; all 3 task commits (`940381c`, `c8df8e1`, `3a295ea`) are ancestors of HEAD.

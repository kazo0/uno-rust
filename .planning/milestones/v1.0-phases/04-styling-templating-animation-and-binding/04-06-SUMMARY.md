---
phase: 04-styling-templating-animation-and-binding
plan: 06
subsystem: animation
tags: [rust, uno-anim, animation, key-frames, easing, keyspline, double-animation, color-animation, point-animation, object-animation, uno-props]
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-01: uno-anim crate seam, TimeSpan/RepeatBehavior StructValues, KeyTime StructValue, diagnostics sink, uno-props direct events"
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-03: Timeline/Storyboard timing engine, time manager, animation core, DoubleAnimation From/To/By, dependent-animation seam"
provides:
  - DoubleAnimation with EasingFunction; ColorAnimation, PointAnimation From/To/By on the 04-03 engine
  - ObjectAnimationUsingKeyFrames (always-allowed dependent animation, discrete values)
  - Double/Color/Point AnimationUsingKeyFrames and all sixteen Linear/Discrete/Spline/Easing key frames
  - Double/Color/Point/Object KeyFrameCollections and Uno KeyFrameOrdering helpers
  - EasingFunctionBase + all eleven easing functions (Back, Bounce, Circle, Cubic, Elastic, Exponential, Power, Quadratic, Quartic, Quintic, Sine) with EasingMode
  - KeySpline with control-point validation and WPF pseudo-Newton evaluation
affects: [04-08, 04-11, 04-12]

estimate:
  tokens: 80000
actuals:
  tokens: 47555
  tasks: 3
  commits: 4
plan_head_before: bdcef37bf38462a7466789aecc82539d8bdd808f
plan_head_after: 8aab68257793b79fdccc7770c340de14f6d705bc

tech-stack:
  added: []
  patterns:
    - Animation operands are one AnimValue enum (Double/Color/Point/Object); per-kind From/To/By setup, easing and interpolation dispatch on TimelineKind
    - Key-frame animations resolve the active segment per tick in key_frame_collection::update_animation_using_key_frames and write through set_animated_value
    - Key-frame percent and the sorted frame list are computed once at Begin (InitializeKeyFrames) and stored on TimelineState
    - Easing functions are pure f32 arithmetic ported line-for-line from EasingFunctions.cpp; each is a DependencyObject with its own vtable and DP parameters
    - KeySpline is a DependencyObject whose validate_set hook rejects control points outside [0,1] (T-04-17)

key-files:
  created:
    - crates/uno-anim/src/easing_functions.rs
    - crates/uno-anim/src/key_spline.rs
    - crates/uno-anim/src/key_frame.rs
    - crates/uno-anim/src/key_frame_collection.rs
    - crates/uno-anim/src/color_animation.rs
    - crates/uno-anim/src/point_animation.rs
    - crates/uno-anim/src/object_animation_using_key_frames.rs
    - crates/uno-anim/tests/easing.rs
    - crates/uno-anim/tests/key_frames.rs
  modified:
    - crates/uno-anim/src/animation.rs
    - crates/uno-anim/src/double_animation.rs
    - crates/uno-anim/src/timeline.rs
    - crates/uno-anim/src/storyboard.rs
    - crates/uno-anim/src/lib.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-anim/tests/storyboard.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media_Animation/Given_Ease.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media_Animation/Given_KeyFrameOrdering.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_KeySpline.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ObjectAnimationUsingKeyFrames.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_DoubleAnimation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ColorAnimationUsingKeyFrames.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_DoubleAnimationUsingKeyFrames.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_Storyboard.cs.json

key-decisions:
  - "All 11 easing functions are ported in f32 from EasingFunctions.cpp (EaseInCore + EaseMode wrapper); EasingMode defaults to EaseOut (enum value 0) per the model"
  - "Key-frame animation natural duration is the largest key time (CAnimation::GetNaturalDurationFromKeyFrames), falling back to one second when the collection is empty"
  - "Key frames are ordered with Uno's stable KeyFrameOrdering insertion sort (equal key times keep collection order), the behaviour Given_KeyFrameOrdering asserts"
  - "KeySpline landed in Task 2 because Spline key frames depend on its evaluation; Task 3 added the ported test suite"
  - "Color/Point From/To/By are nullable like Double's (Uno Color?/Point?), so the uno-props null-write exception was extended to them"
  - "Double/Color/Point UsingKeyFrames refuse From/To/By through the public model (they derive from Timeline, so the properties are NotOnType), matching WinUI's E_INVALIDARG refusal"

requirements-completed: [ANIM-02]

coverage:
  - id: D1
    description: "DoubleAnimation From/To/By with EasingFunction produces WinUI-exact eased values on the fake clock (tracer)"
    requirement: ANIM-02
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/easing.rs#tracer_double_animation_with_cubic_ease_in_runs_on_the_fake_clock"
        status: pass
    human_judgment: false
  - id: D2
    description: "All eleven easing functions match Uno Given_Ease (17 rows, UWP oracle) and KeySpline matches cubic-Bezier reference samples (when_matching)"
    requirement: ANIM-02
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/easing.rs (17 when_* Given_Ease rows + when_matching)"
        status: pass
    human_judgment: false
  - id: D3
    description: "ColorAnimation and PointAnimation interpolate From/To/By per WinUI (fixed-point color blend, clamped By, independent x/y)"
    requirement: ANIM-02
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/key_frames.rs#color_animation_interpolates_rgba_channels_linearly, #point_animation_interpolates_x_and_y_independently"
        status: pass
    human_judgment: false
  - id: D4
    description: "All key-frame families (Linear/Discrete/Easing/Spline x Double/Color/Point, ObjectKeyFrame) resolve segments, hold discrete values and follow their spline/easing"
    requirement: ANIM-02
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/key_frames.rs#discrete_double_key_frame_holds_its_value_until_the_next_key_time, #easing_key_frame_applies_its_easing_function, #spline_point_key_frame_follows_its_key_spline, #color_key_frame_animation_hits_each_key_time"
        status: pass
    human_judgment: false
  - id: D5
    description: "ObjectAnimationUsingKeyFrames writes discrete values at key times, is always allowed as a dependent animation, and the ported ordering/UsingKeyFrames rows pass"
    requirement: ANIM-02
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/key_frames.rs (Given_KeyFrameOrdering 4 rows, Given_ObjectAnimationUsingKeyFrames rows, Given_Storyboard object rows, Given_DoubleAnimation local-value row)"
        status: pass
    human_judgment: false

duration: ~75 min
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 06: Animation Types, Key Frames, Easing and KeySpline Summary

**ANIM-02 delivered: Double/Color/Point/Object animations and every key-frame family run on the 04-03 timing engine with WinUI-exact easing (all 17 ported Given_Ease rows), stable key-frame ordering (4 Given_KeyFrameOrdering rows) and KeySpline evaluation.**

## Performance

- **Duration:** ~75 min
- **Tasks:** 3
- **Files modified:** 22 source/test/tracking files (9 created, 6 source/test modified, 7 tracking inventories)

## Accomplishments
- `easing_functions.rs`: all eleven easing classes + `EasingMode`, ported line-for-line from `EasingFunctions.cpp` in `f32`; verified against Uno's UWP-generated `Given_Ease` oracle (17 tests, tolerance 0.1).
- `key_spline.rs`: `KeySpline` with `IsControlPointValid` validation (invalid points refused with `PropertyError::InvalidValue`, T-04-17) and the WPF pseudo-Newton `GetSplineProgress`; `when_matching` checks 11 control-point rows against high-precision cubic-Bezier samples within 0.005.
- `color_animation.rs` / `point_animation.rs` / `object_animation_using_key_frames.rs`: From/To/By plus key-frame animations; Color uses the upstream fixed-point blend and clamped `By` add; Point interpolates x/y independently; Object writes discrete `Value`s and is always an allowed dependent animation.
- `key_frame.rs` / `key_frame_collection.rs`: all sixteen Linear/Discrete/Easing/Spline key frames, `ObjectKeyFrame`/`DiscreteObjectKeyFrame`, the four typed collections, Uno's `KeyFrameOrdering` helpers, `InitializeKeyFrames` percent computation and the per-tick `UpdateAnimationUsingKeyFrames` / `RequestNextTickForKeyFrames` port.
- `animation.rs` generalised to one `AnimValue` operand enum with per-kind dispatch for base values, From/To/By setup, easing, interpolation, target type compatibility and `EnableDependentAnimation`; `TimelineKind` gained the six new variants; all 37 concrete vtables are registered sorted by `TypeIndex`.
- Ported tests: Given_Ease (17/17), Given_KeyFrameOrdering (4/4), Given_KeySpline (1/1), Given_ObjectAnimationUsingKeyFrames rows, Given_DoubleAnimation `When_OverridingFillingValue_WithLocalValue`, and the two Given_Storyboard object-key-frame rows previously `awaiting:04-06`.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - a full DoubleAnimation with easing runs on the engine** - `0c143ce` (feat)
2. **Task 2: Color/Point animations and the key-frame families** - `2b6f0ce` (feat)
3. **Task 3: Full Given_Ease port and KeySpline** - `2040ad7` (feat)
4. **Follow-up: From+To+By precedence test (edge-probe flag)** - `8aab682` (test)

## Verification

- `cargo test -p uno-anim`: 87 passed (31 storyboard + 6 dependent_seam + 21 easing + 29 key_frames, 0 failed).
- `cargo test --workspace --no-fail-fast` with `UNO_SKIA_LIB`: 122 test binaries ok, 0 failed.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --test-log target/test.log`: exit 0 (uno-anim rows: Given_Ease 17/17, Given_KeyFrameOrdering 4/4, Given_KeySpline 1/1, Given_Storyboard 7/7 passing).
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- Acceptance greps: `grep -c 'pub struct.*Ease' easing_functions.rs` = 11; `Implements: Microsoft.UI.Xaml.Media.Animation` lines = 43 (>= 20); `key_frames -- --list | grep -c ordering` = 4; `easing -- --list | grep -c when_` = 18.

## TDD Evidence (Task 2)

RED: with the key-frame segment progress stubbed (`effective_progress` returning 0 for every frame), `cargo test -p uno-anim --test key_frames` failed on assertions in `spline_point_key_frame_follows_its_key_spline`, `easing_key_frame_applies_its_easing_function` and `discrete_double_key_frame_holds_its_value_until_the_next_key_time` (21 passed, 3 failed). GREEN: after restoring the real `effective_progress`, all 24 then 29 key-frame tests passed. The RED check was a controlled re-introduction of the pre-implementation stub against the finished test file (a compile failure would not have been a valid RED).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `key_spline.rs` implemented in Task 2, not Task 3**
- **Found during:** Task 2
- **Issue:** Spline Double/Color/Point key frames must call `KeySpline::get_spline_progress`; the plan's Task 2 file list omits `key_spline.rs` and Task 3 was to add it.
- **Fix:** Landed the complete `key_spline.rs` (validation, accessors, WPF evaluation) in Task 2 so the Spline key frames compile and work; Task 3 added the ported test suite and inventories.
- **Files modified:** `crates/uno-anim/src/key_spline.rs`
- **Commit:** `2b6f0ce`

**2. [Rule 2 - Missing Critical] Color/Point From/To/By must be nullable in `uno-props`**
- **Found during:** Task 2
- **Issue:** The model defaults Color/Point `From`/`To`/`By` to zero, which would make a To-only Color/Point animation start from black/(0,0) instead of the base value; WinUI/Uno declare them nullable (`IReference<Color>` / `Color?`, `Point?`).
- **Fix:** Class `default_value` hooks return `Value::Null` for these six properties, and `uno-props::validate_for_set` accepts null writes for them alongside `Timeline.BeginTime` and Double's From/To/By.
- **Files modified:** `crates/uno-anim/src/color_animation.rs`, `crates/uno-anim/src/point_animation.rs`, `crates/uno-props/src/property_system.rs`
- **Commit:** `2b6f0ce`

**3. [Rule 3 - Blocking] `port-status --capture` fails on pre-existing invalid citations elsewhere**
- **Found during:** Task 2
- **Issue:** The capture tool validates every cited upstream path in the tree before writing any inventory; unrelated files (uno-binding, uno-element, uno-text, uno-props diagnostics) cite paths that do not exist at the pinned commits.
- **Fix:** Did not touch unrelated files; generated the new inventories with the identical JSON layout and `[TestMethod]` extractor, then verified `--check --test-log` exits 0. Logged in `deferred-items.md`.
- **Files modified:** `tracking/upstream-tests/uno/**` (7 inventories)
- **Commit:** `2b6f0ce`, `2040ad7`

**4. [Rule 1 - Test adaptation] WinUI C++ vs Uno managed scheduler divergences documented in ported tests**
- **Found during:** Task 2
- **Issue:** Several Uno runtime rows assert Uno's managed `KeyFrameScheduler` behaviour, which differs from the WinUI C++ engine the port follows: natural duration is the largest key time in both, but WinUI holds the previous discrete frame through each segment (so a 1.0 key time only applies at fill), WinUI's `ComputeEffectiveDuration` multiplies the repeat duration by the natural duration (`min(0.3 s * 0.1 s, 0.3 s) = 30 ms`), WinUI writes values on the first tick rather than synchronously in `Begin`, and clearing an animated slot restores the base value (a property-system callout a non-DP Uno target does not have).
- **Fix:** Each ported row asserts WinUI's behaviour with a comment explaining the divergence; `When_RepeatDuration` pins the `ComputeEffectiveDuration` result (`v1` held at fill).
- **Files modified:** `crates/uno-anim/tests/key_frames.rs`
- **Commit:** `2b6f0ce`

**5. [Rule 1 - Test timing] f32 progress boundaries at exact key times**
- **Found during:** Task 2
- **Issue:** With WinUI's `f32` progress arithmetic, a tick at exactly 1 ms of a 2 ms duration lands one ulp below 0.5, so the key frame at 50% is not selected; the same happens after the storyboard's f32 round-trip for a 100 ms repeat count at 200 ms.
- **Fix:** Ported rows use key times whose ratios are exact in f32 (50/100 ms; 500/1000 ms for the repeat-count row) so the assertions test the animation logic, not float rounding.
- **Files modified:** `crates/uno-anim/tests/key_frames.rs`
- **Commit:** `2b6f0ce`

**6. [Edge-probe] From+To+By precedence covered**
- **Found during:** Task 3 follow-up
- **Issue:** The plan's edge-probe flagged that From+To+By all set (To wins over By) had no named Uno test.
- **Fix:** Added `double_animation_from_to_by_precedence_to_wins` in `tests/storyboard.rs` asserting the ported `ReadBaseValuesFromTargetOrHandoff` precedence.
- **Commit:** `8aab682`

## Known Stubs / Simplifications
- `crates/uno-anim/src/color_animation.rs` — `ponytail:` the inherited-Foreground child walk (`FindInheritedIndependentAnimationTargets`) is omitted; `uno-anim` has no element-children access. Add when a ported test needs it.
- `crates/uno-anim/src/color_animation.rs` — the `TextBoxView` exclusion in the Color allow-list is omitted (`TextBoxView` is internal and not in the API model).
- Key-frame animations store their sorted frame list on `TimelineState` at Begin; adding/removing key frames while a storyboard runs takes effect on the next `Begin` (matching WinUI's `InitializeKeyFrames` call site).
- `tracking/upstream-tests/.../Given_ObjectAnimationUsingKeyFrames.cs.json` holds 2 of 8 upstream rows because the capture extractor stops at `#if` directives between `[TestMethod]` and the method; the other six rows are ported as Rust tests without inventory rows.

## Issues Encountered / Flags for downstream plans
- `cargo xtask port-status --capture` currently fails on pre-existing invalid citations in unrelated files (see `deferred-items.md`); the `--check` gate is clean.
- `port-status`'s `members present/total` column only counts the last `Implements:` line per file (tool bug, coverage display only; see `deferred-items.md`).
- WinUI's `ComputeEffectiveDuration` for `RepeatBehavior::Duration` multiplies the repeat duration by the natural duration; a key-frame animation whose natural duration is not 1 s is clipped much earlier than its repeat duration. Ported as-is (04-03 engine), pinned by `when_repeat_duration`.

## User Setup Required
None.

## Next Phase Readiness
- 04-08 (VSM) and 04-11/04-12 (theme animations) can build storyboards from every animation type, key-frame family and easing curve; `EasingFunctionBase`, `KeySpline`, the key-frame types and the four collections are public and vtable-registered for activation.

---

*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- All 9 created source/test files exist on disk; all 4 task commits (0c143ce, 2b6f0ce, 2040ad7, 8aab682) are ancestors of HEAD.

---
phase: 04-styling-templating-animation-and-binding
plan: 03
subsystem: animation
tags: [rust, uno-anim, timeline, storyboard, time-manager, double-animation, handoff, dependent-animation, fake-clock]
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-01: uno-anim crate seam, TimeSpan/RepeatBehavior StructValues, nullable BeginTime, diagnostics sink, uno-props direct events, namescope in uno-props"
provides:
  - Timeline state machine (ComputeState / ComputeCurrentClockState / ComputeLocalProgressAndTime / ComputeEffectiveDuration / FireCompletedEvent)
  - Storyboard Begin/Stop/Pause/Resume/Seek/SeekAlignedToLastTick/SkipToFill/GetCurrentState/GetCurrentTime, SetTarget/SetTargetName/SetTargetProperty
  - time_manager::{tick, has_active_timelines, next_tick_ns} and the one-animation-per-(object, property) handoff registry
  - minimal DoubleAnimation (nullable From/To/By, EnableDependentAnimation), linear only
  - is_allowed_dependent_animation / find_independent_animation_targets (ANIM-04 seam)
  - composition_target::frame ticks the time manager before layout
affects: [04-06, 04-08, 04-11, 04-12]

estimate:
  tokens: 90000
actuals:
  tokens: 34000
  tasks: 3
  commits: 3
plan_head_before: 908e14758ccae84bb6c266c89d4a4b03e49ab0d6
plan_head_after: 4fb706a2b789a5c6936d48424c5b3e36f8bc0fcd

tech-stack:
  added: []
  patterns:
    - per-timeline TimelineState in DependencyObject class data, per-kind steps dispatched on TimelineKind (the CTimeline virtuals)
    - Completed queued during the tick and raised after it (CEventManager::Raise is queued), so handlers never re-enter the timing walk
    - frame requests folded into next_tick_ns (Some(0) = next frame, Some(t) = deadline, None = idle)
    - f64 times, f32 durations/progress/values as upstream XDOUBLE/XFLOAT

key-files:
  created:
    - crates/uno-anim/src/timeline.rs
    - crates/uno-anim/src/parallel_timeline.rs
    - crates/uno-anim/src/storyboard.rs
    - crates/uno-anim/src/time_manager.rs
    - crates/uno-anim/src/animation.rs
    - crates/uno-anim/src/double_animation.rs
    - crates/uno-anim/tests/storyboard.rs
    - crates/uno-anim/tests/dependent_seam.rs
    - crates/uno-element/tests/storyboard_frame.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_Storyboard.cs.json
  modified:
    - crates/uno-anim/src/lib.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-props/src/property_system.rs

key-decisions:
  - "Storyboard and DoubleAnimation are DependencyObjects of their model types with Timeline properties read through get_value; timing state lives in class data"
  - "Completed is queued and raised at the end of time_manager::tick (WinUI raises it through the queued event manager), not synchronously inside Seek/SkipToFill"
  - "DoubleAnimation From/To/By are nullable: class default hook returns null and uno-props accepts a null write for them (WinUI IsPropertyDefault / IsAnimationValueNull)"
  - "Storyboard.Children is exposed as add_child/remove_child/children over the group's child list; a TimelineCollection object for the Children DP is left to the XAML/collection work"
  - "The DComp/WUC offload branches are dropped (ANIM-04); every ticking animation runs on the UI thread inside tick"
  - "Custom-property animation writes are applied directly rather than through WinUI's deferred animation operation queue; the Completed queue already keeps app callbacks out of the timing walk"

requirements-completed: [ANIM-01, ANIM-04]

coverage:
  - id: D1
    description: "frame() ticks the time manager before layout; a value written this frame is laid out in the same frame"
    requirement: ANIM-01
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/storyboard_frame.rs#frame_ticks_storyboard_before_layout"
        status: pass
    human_judgment: false
  - id: D2
    description: "Storyboard honours BeginTime (incl. null), Duration, AutoReverse, RepeatBehavior Count/Duration/Forever, FillBehavior HoldEnd/Stop, SpeedRatio, Pause/Resume, Seek, SeekAlignedToLastTick, SkipToFill, Completed exactly once"
    requirement: ANIM-01
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs (30 tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Animated values sit at animation precedence and the base value returns on Stop / FillBehavior=Stop"
    requirement: ANIM-01
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs#tracer_double_animation_moves_value_at_animation_precedence"
        status: pass
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs#fill_behavior_stop_restores_base_value_at_end"
        status: pass
    human_judgment: false
  - id: D4
    description: "Handoff: a new animation on the same (object, property) takes control and its base value from the running one; same-tree composition is refused"
    requirement: ANIM-01
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs#handoff_takes_base_value_from_the_running_animation"
        status: pass
      - kind: unit
        ref: "crates/uno-anim/tests/storyboard.rs#handoff_within_one_storyboard_is_refused"
        status: pass
    human_judgment: false
  - id: D5
    description: "Dependent animation without EnableDependentAnimation is a no-op; zero-duration always allowed; independent allow-list (Opacity, Canvas.Left/Top under Canvas, transforms through their element)"
    requirement: ANIM-04
    verification:
      - kind: unit
        ref: "crates/uno-anim/tests/dependent_seam.rs (6 tests)"
        status: pass
    human_judgment: false
  - id: D6
    description: "Given_Storyboard: 5 rows ported, 2 ObjectAnimationUsingKeyFrames rows awaiting 04-06"
    requirement: ANIM-01
    verification:
      - kind: automated_ui
        ref: "cargo xtask port-status --check --test-log target/test.log"
        status: pass
    human_judgment: false

duration: 95 min
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 03: Timeline Engine, Storyboard and Dependent-Animation Seam Summary

**WinUI's Timeline/Storyboard/TimeManager clock ported to `uno-anim`, driven only by `frame(now_ns)`: storyboards honour every Timeline semantic on the fake clock, write at animation precedence, hand off per (object, property), and dependent animations without opt-in are WinUI-faithful no-ops.**

## Performance

- **Duration:** ~95 min
- **Tasks:** 3
- **Files modified:** 13 (10 created, 3 modified)

## Accomplishments
- `timeline.rs` / `parallel_timeline.rs` / `storyboard.rs` / `time_manager.rs` / `animation.rs` / `double_animation.rs`, each citing its WinUI files, with the upstream arithmetic (f64 times, f32 progress, 0.5 ms expiry tolerance, end-of-cycle hold, AutoReverse inversion).
- `composition_target::frame` now calls `uno_anim::time_manager::tick(now_ns)` before `update_layout` (`CCoreServices::Tick` order); the old `let _ = now_ns;` is gone. No clock read, no thread.
- `next_tick_ns()` reports the earliest requested frame: `Some(0)` while a From/To animation runs, the BeginTime deadline while waiting, `None` when paused or filling. RepeatBehavior=Forever just keeps asking for the next frame (T-04-08).
- Completed is queued during the tick and raised after it, so a handler can Stop/Begin its own storyboard without a borrow panic (T-04-10, tested).
- Unresolved `TargetName` / `TargetProperty` fails `Begin` and records a `StoryboardTargetUnresolved` strict diagnostic (T-04-09).
- ANIM-04: `is_allowed_dependent_animation`, `find_independent_animation_targets` and the DoubleAnimation allow-list (`FindIndependentAnimationTargetsRecursive`) ported; nothing is offloaded.

## Task Commits

1. **Task 1: Tracer - one DoubleAnimation moves a property on the fake clock through frame()** - `4c6b3d5` (feat)
2. **Task 2: Full Timeline semantics - BeginTime, AutoReverse, RepeatBehavior, SpeedRatio, Seek, handoff** - `07587ad` (feat)
3. **Task 3: Dependent/independent seam - classification and no-op ticking (ANIM-04)** - `4fb706a` (feat)

## Verification

- `cargo test -p uno-anim`: 36 passed (30 storyboard, 6 dependent_seam).
- `cargo test -p uno-element --test storyboard_frame --test layout`: 10 passed.
- `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB`): exit 0, 1094 passed across 116 test binaries.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: clean.
- `cargo xtask port-status --check --test-log target/test.log`: exit 0 (`storyboard.rs` 5/7 Given_Storyboard rows ported, 5/5 passing).

## Decisions Made
- Timelines are real `DependencyObject`s (`TYPE_STORYBOARD`, `TYPE_DOUBLEANIMATION`) registered in `uno_anim::vtables()`; Timeline properties come from the property system, state from class data.
- `Completed` goes through the existing `uno_props::events` handler list; `register_completed_callback` is a thin wrapper over `add_handler_record` (no second registry).
- `DoubleAnimation.From/To/By` nullable via a class default hook plus a three-property extension of the existing BeginTime null exception in `uno-props` `validate_for_set`.
- API constructors are `create()` (repo convention; clippy rejects `new()` returning `Strong`).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] uno-anim tests cannot use `TestRoot` (no crate may depend on `uno-element`)**
- **Found during:** Task 1
- **Issue:** The plan's tracer test uses `uno-element`'s `TestRoot::pump_at`, but PATTERNS forbids new crates depending on `uno-element`, and `pump_at` pumps the dispatcher, not `frame()`.
- **Fix:** `uno-anim` tests drive `time_manager::tick(now_ns)` directly with a dynamic test type; the `frame()` wiring is proven by a new `crates/uno-element/tests/storyboard_frame.rs` that runs `composition_target::frame` and checks the animated Width is laid out in the same frame.
- **Files modified:** `crates/uno-element/tests/storyboard_frame.rs` (new, not in the plan's file list)
- **Commit:** `4c6b3d5`

**2. [Rule 2 - Missing Critical] DoubleAnimation From/To/By must be nullable**
- **Found during:** Task 1
- **Issue:** The model default for From/To/By is `0.0`, which would make every "To" animation start from 0 instead of the current value (breaking handoff semantics).
- **Fix:** Class default hook returns null; `uno-props` `validate_for_set` accepts null for these three properties alongside `Timeline.BeginTime`.
- **Files modified:** `crates/uno-anim/src/double_animation.rs`, `crates/uno-props/src/property_system.rs`
- **Commit:** `4c6b3d5`

**3. [Rule 1 - Bug in test expectation] SeekAlignedToLastTick re-arms the seek**
- **Found during:** Task 2
- **Issue:** My first expectation assumed time advances on the tick after `SeekAlignedToLastTick`; WinUI calls `SeekInternal` again after the synchronous compute, so the next tick resumes from the seek time.
- **Fix:** Test asserts the WinUI behaviour (7 at the next tick, 8 one tick later).
- **Commit:** `07587ad`

**4. [Scope] `When_UsingCompletedCallback` asserts WinUI's state**
- Upstream asserts Uno's `ClockState.Stopped` and is excluded on native WinUI; the port asserts the completed count and WinUI's `Filling` (documented in the test).

---

**Total deviations:** 3 auto-fixed (1 blocking, 1 missing critical, 1 test expectation) + 1 documented upstream divergence.
**Impact on plan:** No scope creep; the `frame()` proof moved into `uno-element` tests.

## Known Stubs / Simplifications
- `crates/uno-anim/src/animation.rs:180` — `ponytail:` property paths support `Name`, `(Owner.Name)` and dotted chains, not indexer steps (`Children[0]`).
- `Timeline.AllowDependentAnimations` (static) is a constant `true`; no setter yet.
- `Storyboard.Children` is exposed as functions over the child list, not as a `TimelineCollection` object behind the `Children` DP.
- The `hasNoExternalReferences` lifetime check of `CTimeManager::Tick` is not ported: the time manager holds a strong reference until the storyboard leaves the active state.

## Issues Encountered / Flags for downstream plans
- **RenderTransform does not parent its transform.** `uno-element` sets parents for collections and content but not for property-held objects such as `UIElement.RenderTransform`. The independent-animation walk climbs parents (WinUI `CheckElementUsingAnimatedTarget`), so an animation of `TranslateTransform.X` set as a RenderTransform is currently treated as detached and does not tick without `EnableDependentAnimation`. 04-08 (VSM) and 04-11/04-12 (theme animations, transition targets) animate transforms and need either property-held parenting in `uno-element` or an explicit opt-in. Tested here with a manually parented transform.
- Edge-probe flags carried forward: Seek past the end / Seek while paused follow the ported algorithm only (not diffed against Uno); the independent allow-list is ported from `DoubleAnimation.cpp` without `TransitionTarget` (internal type, not in the model).

## User Setup Required
None.

## Next Phase Readiness
- 04-06 can add Color/Point/Object animations, key frames and easing by adding `TimelineKind` arms, `interpolate_current_value` variants and the `ObjectAnimationUsingKeyFrames` check already keyed in `is_allowed_dependent_animation`.
- VSM (04-08) can drive storyboards through `Storyboard::begin/stop/seek_aligned_to_last_tick/skip_to_fill` and target properties directly via `set_target_property_index`.

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- All 10 created files exist on disk; all 3 task commits (4c6b3d5, 07587ad, 4fb706a) are ancestors of HEAD.

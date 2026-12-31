---
phase: 14-text-keys-and-theme-animations
plan: 05
subsystem: animation
tags: [theme-animation, dynamic-timeline, storyboard, visual-state-manager, visual-transition]

requires:
  - phase: 14-03
    provides: "theme_layer: the hidden opacity, transform and clip that the generators animate"
provides:
  - "uno_anim::DynamicTimeline: a timeline that makes its children when it begins and drops them when it is over (WinUI's CDynamicTimeline)"
  - "The VisualStateManager decides for each storyboard whether its theme animations play or are at their end at once"
  - "A timed transition plays the theme animations of the new state"
  - "All 16 generators can give the end state only"
  - "Storyboard::is_essential, WinUI's internal flag for storyboards that are timers"
affects: [14-10, 14-06, 14-08]

actuals:
  tokens: 26812
  tasks: 2
  commits: 5
  plan_head_before: 36f2ee8969758095d4a87f849d07f09984549ead
  plan_head_after: 96c570b1cd0988fa380ca09af19b922d4a1711e8

tech-stack:
  added: []
  patterns:
    - "A generator is one function pointer in the state of the timeline; no closure and no generics"

key-files:
  created:
    - crates/uno-anim/src/dynamic_timeline.rs
    - crates/uno-anim/tests/dynamic_timeline.rs
  modified:
    - crates/uno-anim/src/animation.rs
    - crates/uno-anim/src/lib.rs
    - crates/uno-anim/src/parallel_timeline.rs
    - crates/uno-anim/src/storyboard.rs
    - crates/uno-anim/src/time_manager.rs
    - crates/uno-anim/src/timeline.rs
    - crates/uno-element/src/dynamic_transition_storyboard_generator.rs
    - crates/uno-element/src/scrolling/scroll_viewer.rs
    - crates/uno-element/src/theme_animation_base.rs
    - crates/uno-element/src/theme_animations.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/tests/theme_animations.rs
    - crates/uno-element/tests/visual_state_manager.rs

key-decisions:
  - "The children are made when the mode is set, before the length of the transition is read: a transition storyboard of theme animations alone would count as one without a length"
  - "Transition storyboards skip to their end when animations are off, as WinUI's AttemptStartStoryboard does; the mode alone cannot give the end values there"
  - "IsEssential is ported as an internal flag, because ScrollViewer needs it for the two seconds before its bars hide"
  - "A theme animation of an unknown part is dropped before the transition is generated, and a deferred part is made at the same place"

patterns-established: []

requirements: [ANIM-03]
requirements-completed: []

duration: about 65min
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 05: Timelines That Make Their Own Children Summary

**A Storyboard can hold a timeline that generates its children, as WinUI's `CDynamicTimeline`; the VisualStateManager lets such a timeline play or puts it at its end, and timed transitions take it along.**

ANIM-03 is not ticked: Storyboards still refuse the real theme animations. Plan 14-06 opens that.

## Commits

| Task | Red | Green |
|------|-----|-------|
| 1: a Storyboard plays generated children | 39b75bd6 | d2bd2c8a |
| 2: play or end state, transitions | 0cb70365 | 4a586872 |
| 2: the bars of ScrollViewer with animations off | the workspace run | 96c570b1 |

## How it works

- `TimelineKind::Dynamic` is a group with the clock of `parallel_timeline`. `DynamicTimeline::install(object, generate)` makes one out of any object whose vtable drains it. When it begins without a child, it calls the function and takes the storyboard as its one child; when its iteration ends, it takes the child out of its state first and then finalizes and drops it.
- `change_visual_state` decides the mode at one place, after both storyboards know their namescope and before anything reads their length. It asks `scroll_bar::animations_enabled` once.

| When | Theme animations of the storyboard |
|------|------|
| `Storyboard.Begin` of an app or a page | play |
| state entered with transitions, none found, animations on or storyboard essential | play |
| state entered with a `VisualTransition` | end state; a timed transition plays its own copies |
| state entered without transitions, or animations off | end state |
| storyboard of a `VisualTransition` | play |

- The transition generator is a port of `GenerateThemeAnimationTransitions` with `HasMatchingDynamicTimeline`. Timelines of theme animations get no "to" or "from" animation. So the layer is at rest at once when a state is left, and only plain values take the time of the transition.
- With animations off, the storyboard of a transition and the generated one go to their end after their first frame. That is not the mode but the skip of `AttemptStartStoryboard` (VisualStateManagerActuator.cpp:606-613).
- `ApplyTransformOrginWorkaround` is left out. It is for the origin of a `TransitionTarget`, which only theme animations animate, and those never get there.

## Size

| State | Bytes | Difference to before |
|-------|-------|------|
| Before the first change | 6,953,984 | |
| After task 1 | 6,955,520 | +1,536 |
| After the plan | 6,959,104 | +5,120 |

The limit of this plan is +25 KB. `max_bytes` is 7,119,974 and did not change; 160,870 bytes are free.

## Checks

All of these ran on 96c570b1, the last commit with code.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast` | 6088 passed, 0 failed, 1 ignored (a doc example, there before). 6065 before, 23 new tests |
| `cargo test -p uno-capi` | 71 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the log, phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `image-diff --all` | exit 0: 83 pictures of this run pass, and s01-scene, whose candidate is a committed file. All 84 candidates are byte for byte those of the main checkout from 2026-12-30, before phase 14. `UNO_ORACLE_STARTED` was not set, so the tool did not check their age |
| golden, golden-browser, golden-browser-linux, Cargo.lock, size-budget.toml against 967c93ac | no difference |

No browser check was run: the plan asks for none. Everything ran on Windows x64 only.

## Acceptance criteria

| Criterion | Evidence |
|-----------|----------|
| Size before and after task 1 | table above |
| uno-anim has no new dependency | no Cargo.toml and no Cargo.lock changed |
| One place decides the mode and asks `animations_enabled` | `change_visual_state`; it is the only call in `visual_state_manager.rs` |
| The existing tests of the VisualStateManager are unchanged and green | the file has 9 new tests, new helpers and imports; no old test function changed |
| A real theme animation is still refused | `a_storyboard_still_refuses_a_theme_animation`, unchanged and green |
| Goldens, Cargo.lock and budget unchanged | empty diff |

## Red runs

**Task 1:** does not compile: "unresolved imports `uno_anim::DynamicTimeline`, `uno_anim::resolve_target_object`", "could not find `dynamic_timeline` in `uno_anim`", "function `drain_timeline` is private". The code was written before the tests by mistake; for this run it was set aside, so the run is against the code before the plan.

**Task 2, first run** (the committed tests): does not compile: "no associated function or constant named `make_timeline`" and "`install`".

**Task 2, second run,** with the helper and the parameter of the generators, but before the change of the VisualStateManager. 8 failed:

- `a_state_plays_its_theme_animations_or_is_at_their_end`: "without transitions: at once", left 1.0, right 0.0
- `the_storyboard_of_a_transition_plays_its_theme_animations`: left ["Changing Normal->Faded", "Changed Normal->Faded"], right ["Changing Normal->Faded"]
- `a_timed_transition_takes_no_time_when_animations_are_off`: left (1.0, 1.0), right (0.0, 0.2)
- `a_theme_animation_of_an_unknown_part_costs_only_itself`: left (1.0, 1.0), right (0.0, 0.2)
- `a_transition_with_the_same_theme_animation_keeps_that_of_the_state_out`: left (2, 0), right (1, 1)
- `a_timed_transition_takes_the_theme_animations_along` and `a_theme_animation_makes_its_deferred_target`
- `the_end_state_of_each_theme_animation_has_no_length_and_the_same_end`: left Some(0.167), right Some(0.0)

The green commit changed numbers in these tests: the plain fade goes to 0.25 instead of 0.2, which `f32` cannot hold, and the transition without a `GeneratedDuration` ends after 167 ms, not after the second that the first version of the test assumed. `a_released_part_comes_back_from_its_scale` came with the green commit and had no red run of its own.

**Task 2, workspace run on 4a586872:** `the_thumb_can_be_dragged_and_the_bar_hides_when_animations_are_off` (uno-theme-fluent) failed. See the first deviation.

**Changed on purpose to see a test fail, and put back:** eight places. The check for targets on the tree, the theme walk, the end of an iteration, the Completed flag, the skip of generated nodes, the "each once" of the transition generator, and both uses of the essential flag. For the Completed flag and for "each once" no test failed at first; the tests were extended until one did.

## Threats

| Threat | Evidence |
|--------|----------|
| T-14-14, a begin that fails | `a_theme_animation_of_an_unknown_part_costs_only_itself`, `a_generator_that_fails_fails_the_begin`, `a_storyboard_of_a_page_plays_its_theme_animations`. See "Doubtful" for a rest |
| T-14-16, objects pile up, open borrow | `each_begin_after_a_stop_generates_again_and_a_stop_frees_everything`, `freeing_a_running_storyboard_frees_the_generated_children`, `a_completed_handler_may_begin_the_storyboard_again` |
| T-14-SC, packages | no package added, Cargo.lock unchanged |

No second switch for animations was added and no setting of the system is read.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The scroll bars were gone at once when animations are off**
- **Found during:** Task 2, workspace run
- **Issue:** ScrollViewer hides its bars with a transition that only waits two seconds. The new skip ended it at once. The plan expected that the port needs no essential storyboards.
- **Fix:** `Storyboard::is_essential`, set by ScrollViewer on the same storyboards as in WinUI (ScrollViewer_Partial.cpp:1534-1535 and 1575-1599). The API model does not have the property, because it is internal in WinUI; the header of `visual_state_manager.rs` says so. SemanticZoom, the only other user, is not ported.
- **Files modified:** storyboard.rs, timeline.rs, scroll_viewer.rs, visual_state_manager.rs, tests/visual_state_manager.rs
- **Commit:** 96c570b1

### Other differences

- `prune_unresolved_timelines` does not ask the theme animation for its names. `prepare_theme_animations` does that earlier, because the transition generator needs the children, and those need the target. Both share the report and the removal.
- `parallel_timeline.rs` (a comment) and `scroll_viewer.rs` changed and are not in the list of the plan.
- The body of one test loop in `tests/theme_animations.rs` moved into the function `configured`, which a new test uses too.

## Known Stubs

None. `ThemeAnimationBase::make_timeline` is a hidden helper for the tests and goes in 14-06.

## Doubtful

- **A transition whose own storyboard cannot begin never ends.** The state waits for a `Completed` that does not come. This is from reading the code, was so before for plain animations without a target, and is the same for a theme animation that names no target at all. An unknown name is no such case, it is dropped first. No test covers it.
- **Animations off is still a switch that only code sets.** No host reads the setting of the system. When one does, every timed transition of the app ends at once, except the two seconds of the scroll bars.
- **A theme animation that is longer than the transition is cut** and then shown at its end, as WinUI's code does with a storyboard that has a `Duration` of its own.
- **An endless storyboard of a transition plays on when animations are off.** WinUI seeks it to infinity; what that shows is not known.

## Notes for later plans

**14-10**
- Offsets are read in the `*_timelines` functions of `theme_animations.rs` (`f64_property`), not in `theme_animation_base.rs`.
- They are read when the state changes, by `DynamicTimeline::prepare`, before any storyboard starts. In a timed transition the end state is made then too and does not follow a later change of the binding.
- `Completed` comes on the tick after the last value, also for the end state only and for a storyboard without children. A storyboard whose begin fails gives none: that is the case that the close of the tooltip has to survive.

**14-06**
- In `create_theme_animation` call `DynamicTimeline::install(&object, generate)` instead of storing `ThemeAnimationState`. Then `drain_class_data` of the macro can be `uno_anim::drain_timeline`, and `ThemeTimelineFn`, `resolve_target_or`, `begin`, `begin_by_name`, `stop`, `storyboard`, `create_storyboard` and `make_timeline` can go. `target_names` and `generate_timelines` stay.
- An object has one place for class data. `install` replaces what is there.
- Split animations fall back to the target of `begin` when `OpenedTarget` is not set. WinUI does not: drop `or_else(|| target.cloned())` with `begin`.
- `a_storyboard_still_refuses_a_theme_animation` has to be turned round.
- A theme animation without any target name makes the begin of its whole Storyboard fail with `NoTarget`, as a plain animation does.

**14-08**
- `a_released_part_comes_back_from_its_scale` shows PointerDown and PointerUp in two states: the scale stays at 0.97 for the 150 ms that PointerUp waits, with and without a timed transition.
- SwipeHint has no timelines as an end state.
- A state that is entered without transitions, for example the first one of a control, never plays.

## Self-Check: PASSED

- Both created files and the five commits exist on the branch.
- Every test that this summary names exists.

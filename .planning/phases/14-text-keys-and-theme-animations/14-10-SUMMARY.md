---
phase: 14-text-keys-and-theme-animations
plan: 10
subsystem: animation
tags: [theme-animation, templated-parent, binding, tooltip, visual-state-manager]

requires:
  - phase: 14-05
    provides: "Timelines that make their own children; the VisualStateManager prepares them before a state starts"
provides:
  - "A timeline of a template with a binding to the templated parent has the value of its own control when the state starts"
  - "An offset or a length of a theme animation that is not finite counts as 0"
  - "A closing tooltip whose template gives nothing to wait for closes at once; with a timed transition it waits for transition and storyboard"
affects: [14-06, 14-08]

actuals:
  tokens: 9089
  tasks: 2
  commits: 6
  plan_head_before: ca7ce6595e0e0d44d1f1adf36d1c24c9c07adb27
  plan_head_after: 286689426ba4e17c17e0d8e9d6de89d3685e5cd9

tech-stack:
  added: []
  patterns:
    - "A release function of a handler reads its thread-local list with try_with: at the end of a thread the list may be gone first"

key-files:
  created: []
  modified:
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/theme_animations.rs
    - crates/uno-element/src/tool_tip.rs
    - crates/uno-element/tests/templates.rs
    - crates/uno-element/tests/tool_tip.rs

key-decisions:
  - "Only timelines that have a binding become template members at once; the others take their templated parent when the state starts, as before"
  - "Visual state groups without a name are walked too, because their transitions have no name either"
  - "A Closed state that nothing would end is finished at once, which WinUI does not do"

patterns-established: []

requirements: [ANIM-03]
requirements-completed: []

duration: about 60min, with one restart of the session
completed: 2026-12-31
status: complete
---

# Phase 14 Plan 10: Bound Offsets and a Tooltip That Always Closes Summary

**Timelines in a template read the values of the control that they belong to, and the popup of a tooltip goes when transition and storyboard are over, or at once when there is nothing to wait for.**

ANIM-03 is not ticked: Storyboards still refuse the real theme animations. Plan 14-06 opens that.

## Commits

| Task | Red | Green |
|------|-----|-------|
| 1: bound offsets | 50dd3bd8 | 3014428e |
| 2: the tooltip | c3a4d296 | 651c580f |
| 2: a template that goes during a close | | 28668942 |

The sixth commit in the count is the first version of this summary.

## How it works

**Task 1.** `animation_members` returns the timelines that have a binding, next to the key frames. `mark_template_members` gives them their templated parent and resolves the binding, once, before any state starts. It also walks the visual state groups of an element directly, because a group without `x:Name` is in no namescope.

**Task 2.** `close_tool_tip` goes to `Closed` and then asks `will_not_complete`. The same question is asked when `CurrentStateChanged` of the group comes while a close is going on, but not while `close_tool_tip` itself runs.

| Case | Finish |
|------|--------|
| `Closed` was the state already, or does not exist | at once, as before |
| no storyboard, one whose begin failed, or one without a length (all its targets unknown) | at once |
| the storyboard runs | on `Completed`, as before |
| a timed transition | at its end, or at the end of the storyboard of the state |
| the transition cannot begin | at once |
| the app moves the template out of `Closed` | when the state changes |
| the template is replaced or taken away during the close | at once |

## Size

| State | Bytes | Difference |
|-------|-------|------|
| Before the first change | 6,963,712 | |
| After the plan | 6,965,248 | +1,536 |

The limit of this plan is +6 KB. `max_bytes` is 7,119,974 and did not change; 154,726 bytes are free.

## Checks

All of these ran on 28668942, the last commit with code.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast` | 6134 passed, 0 failed, 1 ignored |
| `cargo test -p uno-theme-fluent --features compiled` | 497 passed. The suite without the feature is in the workspace run |
| `cargo test -p uno-capi` | 71 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the log, phases 1 to 9 closed | exit 0 |
| `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `image-diff --all` | exit 0: 83 pictures of this run pass, and one more whose candidate was not rendered in this run |
| golden, golden-browser, golden-browser-linux, Cargo.lock, size-budget.toml against 967c93ac | no difference |

No browser check was run: the plan asks for none. Everything ran on Windows x64 only.

## Acceptance criteria

| Criterion | Evidence |
|-----------|----------|
| The test with two controls was red | `timelines_of_a_template_have_the_values_of_their_control`, message below |
| A real theme animation is still refused | `a_storyboard_still_refuses_a_theme_animation`, unchanged and green |
| Size and difference | table above |
| Goldens, Cargo.lock and budget unchanged | empty diff |

## Red runs

**Task 1**, 25 passed and 2 failed:

- `timelines_of_a_template_have_the_values_of_their_control`: "group with a name: true, in a transition: false: the offset at the start", left F64(0), right F64(30)
- `an_offset_or_a_length_that_is_not_finite_counts_as_zero`: "length NaN: there is nothing to open", left 3, right 0

After the timelines were returned, the first test was red again for a group without a name: "group with a name: false, in a transition: false: the offset at the start", left F64(0), right F64(30). The walk over the groups fixed that. The green commit also gave the element of this test a width to start from: a `DoubleAnimation` from Auto (NaN) to a number gives NaN.

**Task 2**, 76 passed and 4 failed:

- `a_close_that_nothing_would_end_ends_at_once`: "No, None: the popup is closed". Each of the other six rows was red too when the rows before it were taken out.
- `a_close_ends_after_the_transition_and_the_storyboard`: "No, Some((100, No)): closed at 116 ms"
- `a_closed_handler_may_open_the_tool_tip_again`: "No, None: Closed, then Opened", left (0, 0), right (1, 1)
- `a_tool_tip_may_leave_the_tree_while_it_closes`: "Closed comes once", left 0, right 1

`a_tool_tip_that_opens_again_while_it_closes_stays_open` was green from the start: it holds what worked.

Three tests came with a green commit and were red before their fix:

- `a_tool_tip_closes_when_the_app_leaves_the_closed_state`: "Fade, None: the popup is closed"
- `a_tool_tip_may_outlive_the_list_of_its_handlers`: "cannot access a Thread Local Storage value during or after destruction"
- `a_tool_tip_that_loses_its_template_while_it_closes_ends_the_close`: "No, Some((100, No)), a new template: false: the popup is closed"

**Changed on purpose to see a test fail, and put back:** seven places in `tool_tip.rs` (the look in the middle of the change, the length of zero, the failed begin, the failed transition, the running transition, the look after the state change, the order with the service). Each made at least one test fail.

## Threats

| Threat | Evidence |
|--------|----------|
| T-14-15, an offset that is not finite | `an_offset_or_a_length_that_is_not_finite_counts_as_zero`: NaN, both infinities, and 1e300, which is infinite as `f32` |
| T-14-28, a popup that stays, a handler that opens again | the eight tests in `every_close_ends` |
| T-14-SC, packages | no package added, Cargo.lock unchanged |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] A thread could abort when it ended with a tooltip**
- **Found during:** Task 2, `cargo test -p uno-theme-fluent` (navigation_fluent)
- **Issue:** the handlers of a tooltip are released after their thread-local list is gone. The new handler on the group made this happen in an existing test.
- **Fix:** `try_with`, as other files do.
- **Commit:** 651c580f

**2. [Rule 1 - Bug] The service forgot a tooltip that a `Closed` handler had opened again**
- **Issue:** the bookkeeping came after `Closed`, so the next tooltip did not close this one.
- **Fix:** the bookkeeping comes first.
- **Commit:** 651c580f

**3. [Rule 1 - Bug] A template taken away during a transition to `Closed` left the popup open**
- **Fix:** a change of `Template` finishes a close that is going on. WinUI has no such rule.
- **Commit:** 28668942

### Other differences

- **The Fluent tooltip of today closes one frame earlier.** A `Closed` storyboard without a length counts as nothing to wait for, and the loader drops the fade of the theme, so its storyboard is empty. Tried with the real theme: the popup is gone when `IsOpen = false` returns; with the old rule it was still open then and gone after the next frame. The plan asks for "at once" when the target is missing, and such a storyboard looks the same. With 14-06 the fade gives it a length again.
- **`animation_members` does not return all timelines**, only those with a binding. With all of them the contract tests of the theme took 2.6 s instead of 1.9 s: the namescope walks all members on each call. With the filter they take 1.9 s again.
- The one place that reads offsets is `f64_property` in `theme_animations.rs`, so that file changed and `theme_animation_base.rs` did not. `EntranceThemeTransition` uses the function too.
- **"No `Closed` comes" when it is opened again** is read as: none after it opened. The close that was cut short raises its `Closed` before that, as in WinUI (ToolTip_Partial.cpp:330-334) and as the existing test `templated_tool_tip_plays_open_states_and_closes_after_the_closed_storyboard` expects. No old expectation changed.
- **WinUI leaves the popup open** when the `Closed` storyboard is missing or cannot begin (ToolTip_Partial.cpp:2105-2158 looks only at a missing state and at `Closed` being current). The plan asks for the finish at once. It is written in the header of `tool_tip.rs`; this plan has no file in `tracking/deviations/`, so 14-06 has to take it into its file.

## Known Stubs

None.

## Doubtful

- **An endless `Closed` storyboard never closes the tooltip**, as in WinUI. This is from reading the code.
- **The cause in the VisualStateManager stays:** a transition whose own storyboard cannot begin never ends, for every control. Only the tooltip gets over it. It was not changed here, as asked.
- **A tooltip that is opened from a handler of `CurrentStateChanging` or `CurrentStateChanged` of its own group** changes the state in the middle of a change. This was so before and is not tested.
- A `DoubleAnimation` with a `To` that is bound to NaN is not guarded: NaN is a legal value of `Width`.

## Notes for later plans

**14-06**
- Write in `14-06-theme-animations-winui.md` that a tooltip closes at once where WinUI would leave it open, see above.
- With animations off the `Closed` storyboard of the Fluent tooltip should have no length, so the popup should close at once and not one frame later. This follows from the rule and was not tried.
- The bindings of a theme animation need nothing more. `make_timeline` is used in `tests/templates.rs` too (`bound_timelines_root`) and goes away there.
- The offset is read when the state is entered. A later change of the control counts at the next start.

**14-08**
- `BoundAnimation` in Given_VisualStateManager.cs has a `DoubleAnimation` with a bound `To` that is read again when `GoToState` goes to the current state without transitions. The value of the binding follows the control now, but going to the current state only moves the storyboards to their end and does not begin them again. Whether the test passes was not tried.
- A `DoubleAnimation` without `From` on an element with an automatic width gives NaN.

## Self-Check: PASSED

- The commits exist on the branch.
- Every test that this summary names exists.

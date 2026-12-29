---
phase: 04-styling-templating-animation-and-binding
plan: 12
subsystem: animation
tags: [rust, uno-element, layout-transition, entrance, add-delete, reposition, reorder, transition-target, theme-generator]
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-09: ThemeGenerator/ThemeGeneratorHelper, Transition/TransitionCollection, PVL tables, fake-clock storyboards"
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-10: measure_core/invoke_apply_template with the documented transitioning-element check point"
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-11: Storyboard::begin_with_first_frame and the completed-callback token pattern"
provides:
  - EntranceThemeTransition, AddDeleteThemeTransition, RepositionThemeTransition, ReorderThemeTransition classes (DPs, WinUI defaults, vtables, activation)
  - uno_element::layout_transition (layout-pass transition engine: slot diffs, load/layout triggers, stagger, frozen measure/arrange, completion cleanup)
  - uno_element::transition_target::TransitionTarget (leaving element kept alive, rendered, released once on completion or root teardown)
  - measure_core/arrange_core transitioning-element checks and the FrameworkElement enter hook
  - layout_manager::begin_delete_transition routing AddDeleteThemeTransition removal through a TransitionTarget
  - crates/uno-element/tests/layout_transitions.rs (14 tests, 3 ported Given_TransitionTarget rows)
affects: [04-13, 04-14]

estimate:
  tokens: 80000
  tasks: 3
actuals:
  tokens: 23376
  tasks: 3
  commits: 3
plan_head_before: 527fbb9309b9b220432ca91194cc77cd573a320e
plan_head_after: caa1c96cc61eb716b1eecc0ccbf8bb0cdb613594

tech-stack:
  added: []
  patterns:
    - Layout transitions are driven by the layout pass (finish_layout_pass at the end of update_layout), never by the storyboard engine alone (Pitfall 7)
    - A transitioning element is frozen during its animation: measure_core returns its frozen desired size (and skips template application), arrange_core restores its frozen slot (WinUI GetTransitioningElement)
    - Leaving elements are kept alive by a TransitionTarget registry, rendered by composition_target::frame above the live tree, and released exactly once (completion callback or live-tree leave hook)
    - Transition completion handlers use the token-in-ctx pattern (no owned pointer), like the VSM and PointerUp links
    - Reposition/Reorder detect slot diffs from the previous pass; layout is already at the target and the visual translates from (old - new) to 0
    - Stagger (IsStaggeringEnabled) assigns a 50 ms per-child begin time via ThemeGeneratorHelper::set_additional_time

key-files:
  created:
    - crates/uno-element/src/layout_transition.rs
    - crates/uno-element/src/transition_target.rs
    - crates/uno-element/tests/layout_transitions.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs.json
  modified:
    - crates/uno-element/src/theme_animations.rs
    - crates/uno-element/src/theme_generator.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/layout_manager.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs

key-decisions:
  - "Layout transition engine lives in uno-element (layout_transition.rs) and is driven from update_layout's end-of-pass transition phase; measure_core/arrange_core freeze a transitioning element and measure_core skips InvokeApplyTemplate (framework.cpp:1474-1480)"
  - "TransitionTarget is internal (no Implements line): it holds a Strong for the leaving element and its fade-out storyboard, composition_target::frame renders target visuals on top of the root content, and release runs live_tree::leave + parent unlink exactly once"
  - "Transition classes use WinUI DP defaults (DependencyProperty.cpp): Entrance FromHorizontalOffset 0, FromVerticalOffset 28, IsStaggeringEnabled false; Reposition IsStaggeringEnabled true (Uno's 40/0/true values lose to WinUI per D-09)"
  - "PVL rows for TAS_ENTERPAGE/TAS_ADDTOGRID/TAS_DELETEFROMGRID are encoded from the WinUI partial flows (uxtheme's binary PVL table is not in the pinned sources): entrance 300 ms slide+fade, add 200 ms fade+slide, delete 167 ms fade, reposition/affected 200 ms translate (existing PVL_TRANSLATE_200)"
  - "ReorderThemeTransition participates on Layout/Reparent only in this port (not Load), so a remove+insert reorder animates the displaced siblings without a load fade on the reordered item"
  - "On transition completion the storyboard is stopped (animated values cleared) and the element's previous RenderTransform is restored (Uno PopRenderTransform)"

requirements-completed: [ANIM-03]

coverage:
  - id: D1
    description: "EntranceThemeTransition fades+slides an entering element on the fake clock with a frozen layout slot; no-transition layout is unchanged"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#tracer_entrance_transition_fades_and_slides_an_entering_element"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#entrance_transition_on_container_transitions_animates_entering_child"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#no_transition_immediate"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#entrance_transition_defaults_and_activation"
        status: pass
    human_judgment: false
  - id: D2
    description: "TransitionTarget keeps a leaving element visible while AddDeleteThemeTransition animates it out, then releases it exactly once (completion or root teardown)"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#delete_animates_out"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#released_after_complete"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#delete_transition_released_on_root_teardown"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#no_transition_leaves_immediately"
        status: pass
    human_judgment: false
  - id: D3
    description: "RepositionThemeTransition animates a displaced child from its old slot to its new slot; final layout slots are identical with and without the transition"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#reposition_transition_animates_displaced_child"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#reposition_transition_keeps_final_layout_identical"
        status: pass
    human_judgment: false
  - id: D4
    description: "ReorderThemeTransition animates displaced siblings around a reordered item with stagger"
    requirement: ANIM-03
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/layout_transitions.rs#reorder_transition_animates_displaced_siblings"
        status: pass
    human_judgment: false
  - id: D5
    description: "Given_TransitionTarget rows ported (translate moves pixels not layout, no target unaffected, target removed restores the element) with tracker inventory"
    requirement: ANIM-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/layout_transitions.rs#when_translate_x_moves_pixels_but_not_layout, #when_no_transition_target_unaffected, #when_transition_target_removed_restores_element"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask port-status --check --test-log target/test.log"
        status: pass
    human_judgment: false
  - id: D6
    description: "Stagger timing matches WinUI/Uno per-child delays (3-child comparison)"
    verification: []
    human_judgment: true
    rationale: "Edge-probe flag: the 50 ms stagger step and the inferred PVL durations come from the WinUI partials; uxtheme's binary PVL table is not in the pinned sources, so verify-work should compare a 3-child stagger against Uno's timings."

duration: ~45 min
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 12: Layout-Pass Theme Transitions Summary

**ANIM-03 part 2 delivered: Entrance, AddDelete, Reposition and Reorder transitions run from the layout pass on the fake clock, leaving elements animate out through a TransitionTarget and release exactly once, and final layout slots are identical with and without transitions.**

## Performance

- **Duration:** ~45 min
- **Tasks:** 3
- **Commits:** 3
- **Files modified:** 13 (4 created, 9 modified)
- **Tests:** 14 in `crates/uno-element/tests/layout_transitions.rs`; workspace 0 failed

## Accomplishments

- `theme_animations.rs`: `EntranceThemeTransition` (FromHorizontalOffset 0, FromVerticalOffset 28, IsStaggeringEnabled false), `AddDeleteThemeTransition`, `RepositionThemeTransition` (IsStaggeringEnabled true) and `ReorderThemeTransition` with `Implements:` lines, vtables chained to `Transition` and activation by name.
- `theme_generator.rs`: PVL rows for `TAS_ENTERPAGE`, `TAS_ADDTOGRID` (added/affected) and `TAS_DELETEFROMGRID` (deleted/remaining), plus the `vsanimation.h` constants.
- `layout_transition.rs`: the layout-pass engine — `finish_layout_pass` records each element's slot, diffs it against the previous pass, resolves the transition on the element (`UIElement.Transitions`) or its container (`Panel.ChildrenTransitions`, `ContentControl.ContentTransitions`, `Border.ChildTransitions`, `ItemsControl.ItemContainerTransitions`) and starts the generated storyboard; `is_transitioning`/`frozen_measure`/`frozen_arrangement` freeze a transitioning element; completion stops the storyboard, clears animated values and restores the previous `RenderTransform`.
- `framework_element.rs`: `measure_core` returns the frozen desired size and skips template application for a transitioning element (framework.cpp:1474-1480); `arrange_core` restores the frozen slot (framework.cpp:1728); the enter hook records Load transitions.
- `transition_target.rs`: `TransitionTarget` holds a leaving element and its fade-out storyboard, renders it through `composition_target::frame`, and releases it exactly once on completion or when its root subtree leaves the live tree.
- `layout_manager.rs`: `finish_layout_pass` at the end of `update_layout`; `begin_delete_transition` routes removal from a live container declaring `AddDeleteThemeTransition` through a `TransitionTarget` (called from `UIElementCollection`'s detach path).
- Tests: 14 fake-clock tests including the tracer, entrance defaults/activation, container transitions, delete animation + pixel check, release-on-complete/root-teardown lifetime gates, no-transition regressions, reposition animation + layout fidelity, reorder stagger, and 3 ported `Given_TransitionTarget` rows.

## Task Commits

1. **Task 1: Tracer — layout transition engine and EntranceThemeTransition** — `109f244` (feat)
2. **Task 2: TransitionTarget — leaving elements animate out, then release** — `769b5bf` (feat)
3. **Task 3: Reposition and Reorder transitions from layout diffs** — `caa1c96` (feat)

## Verification

With `UNO_SKIA_LIB` set:
- `cargo test -p uno-element --test layout_transitions`: 14 passed, 0 failed.
- `cargo test -p uno-element --test layout`: 9 passed; `--test lifetime`: 5 passed.
- `cargo test --workspace --no-fail-fast`: exit 0 (134 test binaries `ok`, 0 failed).
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --test-log target/test.log`: exit 0.
- Acceptance greps: `Implements: ...EntranceThemeTransition` in `theme_animations.rs` = 1; `TransitionTarget` in `layout_manager.rs` = 3; `--list` shows 3 `entrance` tests, `no_transition_immediate`, `delete_animates_out`, `released_after_complete`, 2 `reposition` tests and `reorder_transition_animates_displaced_siblings`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Frame pipeline had to render transition-target elements**
- **Found during:** Task 2
- **Issue:** `composition_target::frame` walks the live tree via `children_of`; a leaving child removed from `Children` would no longer be synced or drawn.
- **Fix:** `collect_elements`/`sync_visual_tree` include `TransitionTarget::active_elements()` as extra root-container children (WinUI's `TransitionRoot` role).
- **Files modified:** `crates/uno-element/src/composition_target.rs`
- **Commit:** `769b5bf`

**2. [Rule 2 - Missing Critical] Live-tree leave hooks for transition targets and slot bookkeeping**
- **Found during:** Task 2
- **Issue:** A root teardown while a delete animation runs must release the target element (T-04-33), and a remove+reinsert reorder must not look like a slot move from a stale entry.
- **Fix:** `live_tree::leave` calls `TransitionTarget::release_within(root)` and `layout_transition::on_subtree_left(root)`.
- **Files modified:** `crates/uno-element/src/live_tree.rs`
- **Commit:** `769b5bf`

**3. [Rule 2 - Missing Critical] Child removal routing**
- **Found during:** Task 2
- **Issue:** Removal is performed by `UIElementCollection::remove_at`/`clear`/`replace_all` via `detach_child`; the layout manager must own the decision.
- **Fix:** `detach_child` calls `layout_manager::begin_delete_transition(owner, child)` before the immediate leave path.
- **Files modified:** `crates/uno-element/src/ui_element_collection.rs`
- **Commit:** `769b5bf`

**4. [Rule 1 - Port boundary] Inferred PVL rows and stagger step**
- **Found during:** Task 1/3
- **Issue:** WinUI reads the layout-transition PVL table from uxtheme; the pinned sources carry no table, and Uno's dumped table only has the FadeIn/FadeOut and drag rows.
- **Fix:** Encoded entrance (300 ms decelerate translate + linear opacity 0→1), add (200 ms), delete (167 ms fade) and reused the existing 200 ms reposition row; stagger step is 50 ms per child. Documented in `theme_generator.rs`/`layout_transition.rs` and flagged for verify-work.
- **Files modified:** `crates/uno-element/src/theme_generator.rs`, `crates/uno-element/src/layout_transition.rs`
- **Commit:** `109f244`, `caa1c96`

**5. [Rule 1 - WinUI wins] Entrance/Reposition DP defaults**
- **Found during:** Task 1
- **Issue:** Uno's EntranceThemeTransition defaults (40, 0, true) disagree with WinUI's `DependencyProperty.cpp` (FromHorizontalOffset 0, FromVerticalOffset 28, IsStaggeringEnabled false; Reposition IsStaggeringEnabled true).
- **Fix:** Ported WinUI's defaults (D-09).
- **Files modified:** `crates/uno-element/src/theme_animations.rs`
- **Commit:** `109f244`

**6. [Rule 3 - Test adaptation] Lifetime baseline and first-frame pipeline caches**
- **Found during:** Task 2
- **Issue:** The Skia factory / shared compositor lazily create a few objects on the first frame, so raw `live_objects()` equality is sensitive to how much rendering a test has done.
- **Fix:** Lifetime tests warm the same scene up first, assert the leaving element's `Weak` cannot upgrade after release, and assert `live_objects() <= baseline` (no net growth). The element-release gate is therefore proven directly.
- **Files modified:** `crates/uno-element/tests/layout_transitions.rs`
- **Commit:** `769b5bf`, `caa1c96`

---
**Total deviations:** 6 auto-fixed (3 missing critical, 2 port boundary/WinUI fidelity, 1 test adaptation)
**Impact on plan:** All within ANIM-03 part 2; no new dependencies (D-12).

## Known Limitations (flagged for verify-work)

- Entrance/add/delete opacity rows animate 0→1 / 1→0 (PVL fixed values) rather than scaling from/to the element's own base opacity (WinUI's TransitionTarget opacity multiplies element opacity).
- `AddDeleteRepositionHelperReparentAndLayout`'s portalling/crossfade branch (grid column switch) is not ported; the straight translate path is.
- `TransitionTarget` does not implement the clip layer or hit testing; the 04-09 clip-layer timelines still target an animation-owned `CompositeTransform`.
- Stagger step (50 ms) and the inferred PVL durations are flagged by the plan's edge probe for a verify-work comparison against Uno's timings.
- `ReorderThemeTransition` participates on Layout/Reparent only (not Load) in this port.

## Known Stubs

None.

## Threat Flags

None — no new network, auth or file-access surface. Threat register: T-04-33 (leaving-element leak) — `released_after_complete`, `delete_transition_released_on_root_teardown`; T-04-34 (transition feedback loop) — transitioning elements' slots are frozen and skipped by slot-diff detection, guarded by `tracer_entrance_transition_fades_and_slides_an_entering_element`; T-04-35 (layout changes with transitions) — `reposition_transition_keeps_final_layout_identical`.

---

*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- Created files exist: `crates/uno-element/src/layout_transition.rs`, `crates/uno-element/src/transition_target.rs`, `crates/uno-element/tests/layout_transitions.rs`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs.json`.
- Task commits `109f244`, `769b5bf`, `caa1c96` are ancestors of HEAD (`git rev-list --count 527fbb9..HEAD == 3`).
- Verification exit 0: workspace tests, clippy `-D warnings`, stub-gate, core-purity, port-status `--check --test-log target/test.log`.

kind: behaviour
files: crates/uno-anim/src/time_manager.rs, crates/uno-anim/src/timeline.rs
upstream: winui@14364e6c src/dxaml/xcp/core/animation/timemgr.cpp:350-357
reason: WinUI keeps ticking a storyboard that never ends after its targets left the live tree, so one visited page with an indeterminate ProgressBar keeps every later page redrawing at the display rate. The time manager here suspends such a storyboard while none of its element targets is on the live tree.
evidence: `indeterminate_bar_that_leaves_the_tree_asks_for_no_frame_until_it_returns` and `indeterminate_bar_in_a_popup_animates_only_while_the_popup_is_open` in crates/uno-element/tests/range.rs; `an_endless_storyboard_off_the_tree_leaves_the_host_idle_until_its_target_returns` and `storyboards_that_end_complete_off_the_tree` in crates/uno-host-wasm/src/lib.rs; the `visit.RangeProgress` and `visit.Buttons` frame counts of `node tools/wasm/test.mjs catalog --case live`.

Owner approved 2026-12-23.

What WinUI does (paths under `src/dxaml/xcp` unless they start with `src/`):

- Leaving the tree calls `SkipToFill` on state storyboards
  (`components/collection/VisualStateGroupCollection.cpp:190-202`,
  `components/vsm/CVisualStateManager2.cpp:417-432`,
  `components/vsm/VisualStateManagerActuator.cpp:428-487`), which does nothing for an endless
  one (`core/animation/storyboard.cpp:797-813`). Endless there means that the storyboard has no
  expiration time, and the port uses the same test.
- A tick never looks at the live tree (`core/animation/DoubleAnimation.cpp:104-290`,
  `core/animation/animation.cpp:137-176`, `core/animation/ParallelTimeline.cpp:111-224`). The
  time manager drops a timeline only when it is inactive or nothing else references it
  (`core/animation/timemgr.cpp:350-357`). The port drops a suspended storyboard once all its
  targets are gone, also if the app still holds the storyboard.
- `src/controls/dev/ProgressBar/ProgressBar.cpp` has no Loaded or Unloaded handling.

Consequences:

- An endless storyboard does not advance or write values while none of its element targets is
  on the live tree. That includes a control that was never loaded: its storyboard starts when
  the control enters the tree. (`GoToState` still writes the first-frame values at once.)
- When a target enters the tree the storyboard continues in phase, at the value the host time
  gives, not from the value it left with.
- A storyboard that ends is unaffected and still raises Completed off the tree.
- A `Collapsed` ancestor does not suspend a storyboard: the element stays on the live tree.
- A target that is no element and has no element above it, such as a resource brush, counts as
  on the tree, so its storyboard keeps ticking.

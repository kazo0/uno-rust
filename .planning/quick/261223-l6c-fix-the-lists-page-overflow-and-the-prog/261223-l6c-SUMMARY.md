---
phase: quick-261223-l6c
plan: 01
subsystem: controls
tags: [virtualization, lists, visual-states, binding, lifetime, thread-exit]
status: complete
requires: [quick-261223-iv2]
provides:
  - A virtualizing panel's window comes from its own scroller, also while an outer scroller hides it
  - Visual state event arguments live for one raise
  - Self and TemplatedParent binding sources are held weakly
  - A thread that ends while it holds controls ends without an abort
affects: [Lists catalog page, every control with visual states, every template binding, time manager]
tech-stack:
  added: []
  patterns:
    - "Cleanup that can run at thread exit reads its thread-local with try_with"
key-files:
  created:
    - crates/uno-theme-fluent/tests/control_release.rs
  modified:
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_window_management.rs
    - crates/uno-element/src/virtualization/wrapping_layout_strategy_impl.rs
    - crates/uno-element/src/visual_state_group.rs
    - crates/uno-anim/src/time_manager.rs
    - crates/uno-binding/src/bindable_object.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-binding/src/property_path_listener.rs
    - crates/uno-binding/src/property_path_step.rs
    - tracking/deviations/261223-iv2-off-tree-endless-storyboards.md
key-decisions:
  - "The window is the viewport of the panel's own scroller, as CalculateVisibleWindowFromScrollData computes it; outer scrollers do not clip it"
  - "A list with no height limit inside another scroller builds all its items, as WinUI does (owner decision)"
  - "Self and TemplatedParent sources are weak, as WinUI's ValueWeakReference; DataContext and explicit Source stay strong"
  - "ComboBox and AutoSuggestBox stay unreleased here (owner decision, own task)"
requirements: [LAYT-03, CTRL-02, BIND-01, ANIM-01]
completed: 2026-12-24
duration: 66min
actuals:
  tokens: 20585
  tasks: 3
  commits: 3
plan_head_before: 88babacb804a0252fc9a70a7dbc87ab609f2fb49
plan_head_after: 7f68f64a2ce3dfc694c30ea305878f0ea2fad26d
---

# Quick task 261223-l6c: Fix the Lists page overflow and the control leak Summary

The Lists page no longer overflows when an outer scroller hides a list, because a virtualizing
panel now reads its own scroller's viewport. Every control in the release table is freed once it
leaves the tree and the app drops it, except ComboBox and AutoSuggestBox, which were left out by
the owner's decision.

## Commits

| Task | Commit | What |
|---|---|---|
| 1 | d04b00d3 | Keep a list's items while an outer scroller hides it |
| 2 | 4926a496 | Release a control that changed visual state |
| 3 | 7f68f64a | Hold Self and TemplatedParent binding sources weakly |

## What changed

**Task 1.** The effective viewport of a hidden element is (inf, inf, -inf, -inf), and the panel used
it as its window. It now uses the viewport of its nearest scroller, projected onto the panel, as
`CalculateVisibleWindowFromScrollData` does. With no scroller above, a non-finite viewport becomes
the zero-length window. `estimate_item_index_from_window` also multiplies with saturation, because
an unbounded line overflowed there on its own.

**Task 2.** `VisualStateGroup` kept the last event arguments, which hold the control. They now live
for one raise, and a nested raise restores the outer ones. The time manager drops a suspended
endless storyboard once all its targets are gone. Cleanup that can run at thread exit uses
`try_with`.

**Task 3.** A binding whose source is its own target or the templated parent holds that source
weakly, so a binding on a keyframe or a Setter no longer keeps the control.

### Changed behaviour: a list with no height limit inside a scroller

Such a list now builds all its items, as WinUI does and as the owner approved. Before, the port
virtualized it against the outer scroller. Measured with a temporary test (200 items of 30 px, no
cache, 300 px outer scroller, inner scroller with no height): 11 containers with the old window code,
200 now. The test was removed and no permanent test covers this case. Apps with long unbounded lists
should give the list a height.

## Release table

Each control is shown under the Fluent styles, removed and dropped, once after a single layout and
once after 40 frames. "Released" means released in both cases.

| Controls | Base | After task 2 | After task 3 |
|---|---|---|---|
| Border, Grid, TextBlock, Image, ContentControl, ItemsControl, ItemsRepeater, ScrollViewer, ListBox, ListView, GridView, FlipView, ListViewItem, Frame, Page | released | released | released |
| ProgressRing, Slider, Button, RepeatButton, HyperlinkButton, ToggleButton, CheckBox, RadioButton, ToggleSwitch, PasswordBox, NumberBox, ScrollBar, TabView, AppBarButton, InfoBar, ListBoxItem, ComboBoxItem | kept | released | released |
| ProgressBar, TextBox, NavigationView, CommandBar, Expander, indeterminate ProgressBar | kept (planning) | kept | released |
| ComboBox, AutoSuggestBox | kept (planning) | kept (planning) | **kept** |

"(planning)" marks results taken from the plan's own measurements and not measured again here. The
last cell of the ComboBox row was measured with a temporary test that was then removed.

## Tests before and after

| Test | Before the fix | After |
|---|---|---|
| items_wrap_grid: `a_list_hidden_by_an_outer_scroller_realises_its_own_viewport` | RED. Debug: "attempt to multiply with overflow" (`wrapping_layout_strategy_impl.rs:576`). Release: built [0], expected 0 to 11 | pass |
| items_wrap_grid: `a_hidden_list_follows_its_own_scroller` | RED. Debug: same panic. Release: built [0], expected 24 to 35 | pass |
| items_wrap_grid: `an_estimate_far_down_an_unbounded_line_is_the_last_item` | RED. Debug: same panic. Release: 0, expected 99999 | pass |
| virtualizing_panels: `a_list_scrolled_out_by_an_outer_scroller_keeps_its_containers` | RED. Debug: "attempt to add with overflow" (`stacking_layout_strategy_impl.rs:492`). Release: built [0], expected 0 to 10 | pass |
| catalog_pages: `lists_page_keeps_hidden_items_at_800x500`, `..._800x300` | RED, multiply overflow. With only the saturating multiply: SampleGridView item 0 at (-15000, -15000) | pass |
| catalog_pages: `page_scroll_leaves_the_first_group_header_in_place` | RED, multiply overflow. With only the saturating multiply: first header at (0, 8), expected (0, 0) | pass |
| visual_state_manager: control released after a state change | RED, kept after "Normal" | pass |
| visual_state_manager: same control with no state change (guard) | pass | pass |
| visual_state_manager: `nested_state_changes_keep_each_events_own_arguments` | RED, both events read "Changed PointerOver->Pressed" | pass |
| visual_state_manager: `an_endless_state_storyboard_leaves_with_its_control` | RED at "released"; with only the arguments fixed, RED at "its storyboard is gone" | pass |
| control_release: `controls_are_released_after_they_leave_the_tree` | RED, see the table above | pass |
| control_release: `a_thread_that_holds_controls_ends_normally` | RED, abort 0xe06d7363 | pass |
| control_release: `an_indeterminate_bar_takes_its_storyboard_along` | RED before task 3 | pass |
| binder: `a_self_binding_does_not_keep_its_target_alive` | RED at "a property step" | pass |
| binder: `a_templated_parent_binding_on_a_non_element_follows_and_releases_the_control` | RED at "the binding does not hold the control"; the following part passed (guard) | pass |
| binder: `data_item_is_the_element_of_a_relative_source` (guard) | pass | pass |
| binder: `a_data_context_or_source_only_the_binding_holds_stays_alive` (guard) | pass | pass |

## Deviations from the plan

1. **Three source files outside `files_modified`** (the plan allows extra `try_with` files if they
   are named here):
   - `crates/uno-element/src/content_root.rs`, `root_state_for`. The thread-exit test aborted in it.
   - `crates/uno-element/src/virtualization/modern_collection_base_panel.rs`, the cleanup of
     `PANEL_LINKS`. The thread-exit test aborted in it.
   - `crates/uno-element/src/virtualization/virtualizing_panel.rs`, the same cleanup. Found by
     reading, not by a failing test.
2. **The thread-exit abort was already on the base commit.** The plan expected it only after the
   arguments fix. It first showed in `animated_icon.rs`, `unsubscribe_ancestor_state`.
3. **Unsubscribing from a dead weak source is not a no-op for a property step.** The plan said it
   does nothing. The observer token is still released, otherwise its bridge table entry would leak.
   A dead collection source does nothing, as planned.
4. **The thread-exit test is wider than planned.** It holds all 37 types, ContentDialog and
   AnimatedIcon. It does not hold the `ContentRoot`, which the port already requires to be dropped
   before the thread ends.

No goldens, references, image policies, thresholds, size budgets, dependencies or generated bindings
were changed.

## Verification

| Step | Result |
|---|---|
| 1. Nine crate suites | exit 0 |
| 2. Catalog tests, with the live Win32 test | exit 0: pages 24, a11y 10, focus 6, live 3, sidecars 5, progress ring 1, browser metrics 3 |
| 3. Goldens and `image-diff --all` | exit 0: 84 goldens, 0 failed |
| 4. Compiled theme, compare-dirs, theme flip | exit 0: 65 of 65 images with 0 differing pixels |
| 5. clippy with `-D warnings`, stub-gate, core-purity | exit 0 each |
| 6. size, size-report --check | exit 0: 6788608 bytes, limit 7119974; whole theme 11219968 bytes |
| 7. Workspace tests, port-status --check | exit 0 each: 293 result lines, 4870 passed, 0 failed, 1 ignored |
| 8. Browser catalog live, with `--rebuild` | exit 0: 342 assertions, "CATALOG_OK assertions=342 elapsed_ms=404276" |
| 9. Changed files | 29 files: the 26 in `files_modified` and the 3 named above |

No log contains "aborting", and the workspace log has no panic.

The browser run built both packages again: their manifests record revision 7f68f64a and the same
source digest. The five Lists images differ from their goldens by 52 to 59 pixels, inside the
tolerance. In the one opened (light, 100%) the differing pixels are on rounded corners, not on items.

Browser frames presented in 2 s, for iv2's idle check on top of this change:

| Backend | Package | RangeProgress | Buttons, after every page |
|---|---|---|---|
| raster | Diagnostic | 120 | 0 |
| raster | Release | 120 | 0 |
| WebGL | Diagnostic | 120 | 0 |
| WebGL | Release | 120 | 0 |

The browser build needed the pinned `skiasharp.nativeassets.webassembly` package. It was copied from
the main checkout's `.cache/nuget` to this worktree's, which git ignores.

## Reported, not fixed

1. **ComboBox and AutoSuggestBox are still kept.** The template Popup's `PlacementTarget` holds the
   control, and per-control registries hold template parts strongly. Not setting `PlacementTarget`
   until the popup opens, or clearing it on close, was tried in planning and is not enough. This
   needs its own task.
2. **The grouped branch of `EstimateItemIndexFromWindow` is not ported** in the stacking or the
   wrapping strategy.
3. **A control removed during a visual transition is kept until the transition ends**, because
   `PendingTransition` holds the event arguments.

Also seen, in files or lines outside the plan:

- `crates/uno-binding/tests/binding_expression.rs`, near line 369, still says "Break the self cycle".
  The cycle no longer exists.
- `modern_collection_base_panel_items_lookup.rs:14` and the header of
  `modern_collection_base_panel.rs` still call the window the "effective viewport".

## Known Stubs

None.

## Self-Check: PASSED

All 29 changed files exist, the three commits are ancestors of HEAD, and the working tree holds no
other change than this file.

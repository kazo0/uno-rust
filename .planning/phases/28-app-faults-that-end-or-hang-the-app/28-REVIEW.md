---
phase: 28-app-faults-that-end-or-hang-the-app
reviewed: 2027-01-02T14:07:16Z
depth: standard
files_reviewed: 118
files_reviewed_list:
  - apps/catalog/examples/app_faults.rs
  - apps/catalog/src/browser.rs
  - crates/uno-anim/tests/key_frames.rs
  - crates/uno-appmodel/src/clipboard.rs
  - crates/uno-appmodel/src/display_information.rs
  - crates/uno-appmodel/src/lib.rs
  - crates/uno-binding/src/bindable_object.rs
  - crates/uno-binding/src/binding_expression.rs
  - crates/uno-binding/src/property_path_listener.rs
  - crates/uno-binding/tests/binding_expression.rs
  - crates/uno-binding/tests/property_path.rs
  - crates/uno-capi/tests/app_faults.rs
  - crates/uno-composition/src/composition_clip.rs
  - crates/uno-composition/src/composition_object.rs
  - crates/uno-composition/src/composition_shape.rs
  - crates/uno-composition/src/shape_visual.rs
  - crates/uno-composition/src/sprite_visual.rs
  - crates/uno-composition/src/visual.rs
  - crates/uno-composition/tests/dependents.rs
  - crates/uno-element/src/access_key_manager.rs
  - crates/uno-element/src/automation/automation_event_sink.rs
  - crates/uno-element/src/brush_paint.rs
  - crates/uno-element/src/button.rs
  - crates/uno-element/src/commands/app_bar.rs
  - crates/uno-element/src/commands/command_bar.rs
  - crates/uno-element/src/content_root.rs
  - crates/uno-element/src/dialogs/content_dialog.rs
  - crates/uno-element/src/direct_manipulation.rs
  - crates/uno-element/src/event_manager.rs
  - crates/uno-element/src/flyout_base.rs
  - crates/uno-element/src/focus_async_operation.rs
  - crates/uno-element/src/focus_manager.rs
  - crates/uno-element/src/hit_test.rs
  - crates/uno-element/src/icons/animated_icon.rs
  - crates/uno-element/src/layout_controls/split_view.rs
  - crates/uno-element/src/layout_manager.rs
  - crates/uno-element/src/layout_storage.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/src/menu_flyout.rs
  - crates/uno-element/src/navigation/navigation_view.rs
  - crates/uno-element/src/observable_vector.rs
  - crates/uno-element/src/repeater/element_manager.rs
  - crates/uno-element/src/repeater/flow_layout_algorithm.rs
  - crates/uno-element/src/repeater/items_repeater.rs
  - crates/uno-element/src/repeater/items_repeater_scroll_host.rs
  - crates/uno-element/src/repeater/items_source_view.rs
  - crates/uno-element/src/repeater/layout.rs
  - crates/uno-element/src/repeater/phaser.rs
  - crates/uno-element/src/repeater/repeater_layout_context.rs
  - crates/uno-element/src/repeater/selection_model.rs
  - crates/uno-element/src/repeater/transition_manager.rs
  - crates/uno-element/src/repeater/view_manager.rs
  - crates/uno-element/src/repeater/viewport_manager_with_platform_features.rs
  - crates/uno-element/src/scrolling/scroll_viewer.rs
  - crates/uno-element/src/selectors/flip_view.rs
  - crates/uno-element/src/selectors/selector.rs
  - crates/uno-element/src/tabs/tab_view.rs
  - crates/uno-element/src/tabs/tab_view_item.rs
  - crates/uno-element/src/text_editing/mod.rs
  - crates/uno-element/src/text_editing/text_command_bar_flyout.rs
  - crates/uno-element/src/tool_tip.rs
  - crates/uno-element/src/tool_tip_service.rs
  - crates/uno-element/src/ui_element.rs
  - crates/uno-element/src/variable_sized_wrap_grid.rs
  - crates/uno-element/src/variable_sized_wrap_grid_occupancy_map.rs
  - crates/uno-element/src/virtualization/item_container_generator.rs
  - crates/uno-element/src/virtualization/modern_collection_base_panel_container_content_changing.rs
  - crates/uno-element/src/virtualization/modern_collection_base_panel_window_management.rs
  - crates/uno-element/src/xaml_root.rs
  - crates/uno-element/tests/app_faults.rs
  - crates/uno-element/tests/direct_handlers.rs
  - crates/uno-element/tests/handler_borrows.rs
  - crates/uno-element/tests/handler_loops.rs
  - crates/uno-element/tests/host_driver.rs
  - crates/uno-element/tests/items_repeater.rs
  - crates/uno-element/tests/items_repeater_scroll.rs
  - crates/uno-element/tests/layout.rs
  - crates/uno-element/tests/layout_limits.rs
  - crates/uno-element/tests/listener_doors.rs
  - crates/uno-element/tests/navigation_view.rs
  - crates/uno-element/tests/nested_loaded.rs
  - crates/uno-element/tests/panels_vswg.rs
  - crates/uno-gfx-skia/src/skia_drawing_factory.rs
  - crates/uno-gfx-skia/src/skia_effect_filter.rs
  - crates/uno-gfx-skia/src/skia_geometry_factory.rs
  - crates/uno-gfx-skia/src/skia_handles.rs
  - crates/uno-gfx-skia/tests/dashes.rs
  - crates/uno-gfx-skia/tests/effects.rs
  - crates/uno-host-headless/tests/idle.rs
  - crates/uno-host-wasm/tests/driver.rs
  - crates/uno-imaging/src/bitmap_image.rs
  - crates/uno-imaging/src/image_source.rs
  - crates/uno-meta/src/dynamic_metadata.rs
  - crates/uno-props/examples/handler_cost.rs
  - crates/uno-props/src/dependency_object.rs
  - crates/uno-props/src/diagnostics.rs
  - crates/uno-props/src/events.rs
  - crates/uno-props/src/handler_nesting.rs
  - crates/uno-props/src/lib.rs
  - crates/uno-props/src/property_system.rs
  - crates/uno-props/src/theming.rs
  - crates/uno-props/tests/handler_nesting.rs
  - crates/uno-props/tests/number_checks.rs
  - crates/uno-styling/src/application.rs
  - crates/uno-styling/src/framework_theming.rs
  - crates/uno-theme-fluent/tests/app_faults.rs
  - crates/uno-types/src/grid_length.rs
  - crates/uno-types/tests/converters.rs
  - crates/uno-xamlc/src/bind/bindable.rs
  - crates/uno-xamlc/src/bind/phase.rs
  - crates/uno-xamlc/tests/generated/parity/helpers.rs
  - crates/uno-xamlc/tests/generated/xbind/helpers.rs
  - crates/uno-xamlc/tests/generated/xbind_templates/helpers.rs
  - crates/uno-xamlc/tests/xbind.rs
  - crates/uno-xamlc/tests/xbind_templates.rs
  - tools/wasm/build.ps1
  - tools/wasm/scenarios/measure.mjs
  - tools/xtask/src/port_status.rs
findings:
  critical: 4
  warning: 2
  info: 0
  total: 6
  necessity: 0
status: issues_found
---

# Phase 28 Code Review Report

## Summary

Four blockers can still hang the UI thread or exhaust its stack. Two warnings concern layout state during recovery and the amount of work a dash pattern can cause. These are static findings. The call sequences below are proposed bounded regression cases, not newly executed fault probes.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Deferred repeater edits can keep the same flush running forever

**BLOCKER** · `crates/uno-element/src/repeater/items_repeater.rs:944-975`

Start with one realized item. Insert a temporary item at index zero once during `ElementPrepared`. In `ElementIndexChanged`, remove that temporary item when the original moves to index one and insert it again when the original returns to zero. Add and Remove both raise the index event through `crates/uno-element/src/repeater/view_manager.rs:961-974,1018-1022,1046-1065`.

The first vector dispatch has finished by the time the pass replays the insertion. Each subsequent edit finishes its own vector dispatch while the repeater is processing the preceding change. It queues one more change at `items_repeater.rs:833-836` and returns because `flushing` is true. The outer loop takes that change and repeats at constant stack depth. Each vector drain starts with fresh counters (`crates/uno-element/src/observable_vector.rs:337-355`). The 30-pass limit at `items_repeater.rs:891-913` never runs again. The same loop can replay properties indefinitely if two custom layouts each set the other from their initialization hook (`items_repeater.rs:545-556,612-669,958-960`).

**Fix** — Bound both queues across the entire flush, counting successive rounds so a large finite batch still drains. On exhaustion, reconcile collection state with a reset and coalesce pending properties for a later pass. Release the flushing flag before reporting. Test both sequences with a callback cutoff, one report, a usable next frame and a successful subsequent edit.

### CR-02: Vector observers bypass the shared stack guard

**BLOCKER** · `crates/uno-element/src/observable_vector.rs:362-370`

The observer is invoked directly. The dispatch flag and round counter at lines 337–355 protect only the current vector. A handler that creates a fresh observable vector, subscribes the same function and appends one value enters another drain synchronously. Every vector is on its first round. No invocation passes through `handler_nesting::enter`, so neither the depth nor stack limit can interrupt the chain. The two-vector test at `crates/uno-element/tests/handler_loops.rs:1011-1029` eventually revisits an already dispatching vector and cannot exercise this path.

**Fix** — Guard the invocation in `notify`, including Reset delivery, using the shared-list policy needed by framework subscribers. Keep the per-vector queue for same-vector writes. Add a cutoff-protected chain through distinct vectors, then verify one report and normal delivery after unwinding.

### CR-03: Nested property-path loops restart a stopped inner loop on every delivery

**BLOCKER** · `crates/uno-binding/src/property_path_listener.rs:219-240`

Each listener counts only its own rounds and answered deliveries. Give four independent listeners one source each. Each callback increments its own source and, except for the last listener, increments the next source as well. The inner listener finishes and clears `dispatching` at lines 261–265 before the parent delivers again. Each parent delivery can therefore run another complete inner loop. Even excluding the final transfers, four listeners can drive more than 250⁴ leaf deliveries at shallow call depth. The callbacks still run during the final transfer because they enter as framework listeners at lines 302–309. `loop_stopped` records a stop without setting the recursive refusal flag (`crates/uno-props/src/handler_nesting.rs:277-284`).

The existing nested test at `crates/uno-binding/tests/property_path.rs:682-691` starts the second loop only on delivery 252. It cannot detect repeated restarts.

**Fix** — Snapshot the stop count before draining and end pending replay when an inner stop changes it, as generated bindings do in `crates/uno-xamlc/src/bind/bindable.rs:473-487`. Keep the final transfer and guard against restarting an already stopped chain during that transfer. Test with a shared callback cutoff and verify that subsequent independent writes still propagate.

### CR-04: An UnhandledException handler can recursively raise the same event without a limit

**BLOCKER** · `crates/uno-styling/src/application.rs:264-277`

Both the application slot and the subscribers are called directly. A subscriber calling the public `Application::raise_recoverable_unhandled_exception` again immediately re-enters itself. The reporting flag at `crates/uno-props/src/handler_nesting.rs:187-191,332-337` suppresses scheduling a second guard report. It does not prevent a direct raise. The test at `crates/uno-element/tests/app_faults.rs:278-297` starts a guarded ToolTip chain inside the reporter, so it misses this recursion.

**Fix** — Protect the slot and subscriber invocations against nested explicit raises and prevent the refusal from starting another reporting cycle. Cover a direct recursive raise with a bounded counter, both as the initial event and inside a guard report. Check that an independent later exception can still be handled.

## Warnings

### WR-01: A deferred Layout can run before its context is initialized

**WARNING** · `crates/uno-element/src/repeater/items_repeater.rs:1223-1228,1248-1251`

When the 31st pass holds a layout change for the dispatcher, `properties_held` makes the property part of `apply_changes_of_pass` return false (lines 895–913). With no queued collection edit, `layout_is_unmeasured` stays false. Arrange then reads the new dependency property through `effective_layout` (lines 478–482 and 505–506), although the old layout still owns the context. A switch from StackLayout to UniformGridLayout can return an empty size because the grid cannot find its state (`crates/uno-element/src/repeater/uniform_grid_layout.rs:547-554`). A custom layout can receive Arrange before Initialize. The same premature lookup is possible when a deferred source or template reset precedes a deferred layout change (lines 685–690 and 795–802).

**Fix** — Track the applied layout separately from the requested property and use the applied layout for context operations until the handoff. Test alternating layouts through the hold threshold and a single callback that sets source then layout. Assert initialization order and visible rows before and after the dispatcher runs.

### WR-02: The shared dash budget excludes two full pattern walks per figure

**WARNING** · `crates/uno-gfx-skia/src/skia_geometry_factory.rs:679-706,765-783`

The step counter is charged only after two full traversals of a pattern. Each open figure starts at index zero and sums the entire array again. For example, a thickness of 1, offset 0, a round cap, 99,999 zero entries followed by 1,000, and short open figures pass the density check at lines 216–222. Each endpoint walks all 100,000 entries without spending a step. With 20,000 figures this permits two billion iterations despite the stated two-million-step limit. The start-cap check can scan the same pattern again at lines 646–662 and 769–772.

**Fix** — Compute the period and start-cap state once per stroke. Charge the endpoint walk from its first step across all figures or use a precomputed lookup with bounded work. Add a small deterministic multi-figure test that inspects budget consumption without rendering the large example.

## Scope and verification

Reviewed the 118 paths listed above from `git diff --name-only d0e03073 37227b19 -- crates apps tools tests bindings`, including generated binding fixtures, host tests, the example and the diagnostic Wasm scenario. Planning files and deviation records informed the review and are excluded from the count. The later planning commit had no source diff in this scope.

- `git diff --check` for the requested range and `node --check tools/wasm/scenarios/measure.mjs` passed.
- Existing `target/28-10-recheck-*.log` results show the mixed-scroll test green in debug and release, standalone and in the workspace. The focused release rerun recorded 719 passes. The earlier mixed-scroll failure is resolved.
- Existing `target/28-10-final-nesting.log` reports 21 passing assertions in Chrome. Both control pairs reached 250 levels and recovered through the 75% trial. This evidence covers those two paths in the diagnostic package.
- The recorded 11 Windows surface failures occurred on a disconnected desktop. Synthetic touch and pen were excluded. Physical owner checks and other browsers remain unverified. No builds, Rust tests, browser sessions or desktop input were run during this review.

_Reviewer: gsd-code-reviewer · standard depth_

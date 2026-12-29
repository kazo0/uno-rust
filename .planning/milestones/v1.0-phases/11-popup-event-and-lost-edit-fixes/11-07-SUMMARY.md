---
phase: 11-popup-event-and-lost-edit-fixes
plan: 07
subsystem: ui
tags: [events, data-context, is-enabled, live-tree, binding, tooltip, items-control]

requires:
  - phase: 11-popup-event-and-lost-edit-fixes
    provides: "11-03: tooltips registered from the property. 11-05: earlier wave of the same files"
provides:
  - IsEnabledChanged is raised for each effective change on a live control, from the event queue
  - DataContextChanged is raised for a new own or inherited DataContext and for a new live parent, with Handled
  - Containers that ItemsControl generates without a virtualizing panel have their item as DataContext
  - The three upstream rows about DataContextChanged are ported
affects: [11-11, 11-13, 11-14, binding, items-control, tooltip]

actuals:
  tokens: 27416
  tasks: 3
  commits: 7
  plan_head_before: a3a057aac2cd6f4a041fb6e6d34d0f61b0280833
  plan_head_after: 4e35e183c0af73f7d120d5d7db643eb459289bee

tech-stack:
  added: []
  patterns:
    - "uno-props calls the class through the overrides slot (DataContextHook) for the event, so it needs no knowledge of uno-element"
    - "CHILD_DATA_CONTEXT is a pseudo-property: its observers on an element run after the element's DataContextChanged, unless that was handled"
    - "event_manager::queue_event posts any direct event with its arguments; a pass runs only what was queued when it began"

key-files:
  created:
    - tracking/deviations/11-07-data-context-changed.md
  modified:
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/src/items_control.rs
    - crates/uno-element/src/virtualization/item_container_generator.rs
    - crates/uno-props/src/inherited_properties.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-binding/src/binding_expression.rs
    - crates/uno-binding/tests/binding_expression.rs
    - crates/uno-element/tests/property_events.rs
    - crates/uno-element/tests/items_repeater.rs
    - crates/uno-element/tests/dropdowns.rs
    - crates/uno-element/tests/content_controls.rs
    - tracking/deviations/08-02-button-is-enabled-coercion.md

key-decisions:
  - "DataContextChanged on entry follows WinUI (raised whatever the value is), not Uno (only when the value changes)"
  - "The entry is raised after the outermost enter walk, so a handler finds a live tree and evaluated bindings"
  - "An element that a nested change has already told is skipped by the outer change, so nothing hears an old value"
  - "The extra ActualThemeChanged of 11-04 is reported, not fixed: WinUI's rule needs a flag that the port does not have"

patterns-established:
  - "Tests expect IsEnabledChanged only after the dispatcher ran"

requirements-completed: [TREE-03, CTRL-01]

coverage:
  - id: D1
    description: "IsEnabledChanged is raised once for each effective change, also for controls below a disabled one, and a handler may change IsEnabled or the tree"
    requirement: CTRL-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/property_events.rs#is_enabled_changed (11 tests)"
        status: pass
    human_judgment: false
  - id: D2
    description: "DataContextChanged is raised for own and inherited changes in and outside the live tree and once on entry; Handled stops descendants and tooltip; handlers may change the tree or the DataContext again"
    requirement: TREE-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/property_events.rs#data_context_changed (16 tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "The upstream ItemsRepeater, ComboBox and ContentControl rows about DataContextChanged"
    requirement: TREE-03
    verification:
      - kind: unit
        ref: "items_repeater.rs#when_item_removed_then_recycled_element_raises_data_context_changed; dropdowns.rs#when_combo_box_item_data_context_cleared; content_controls.rs#when_template_applied_on_loading_data_context_propagation"
        status: pass
    human_judgment: false

completed: 2026-12-27
status: complete
---

# Phase 11 Plan 07: IsEnabledChanged and DataContextChanged Summary

**Both events are raised in WinUI's order and cases, with `Handled` for the DataContext, and handlers may change the tree, the DataContext or IsEnabled again. A container that an ItemsControl generates itself now has its item as DataContext.**

## Accomplishments

- `IsEnabledChanged` (Control.cpp:1541-1570, uielement.cpp:6169-6270): raised for the control and then for the controls below it, in tree order, through the event queue. A control outside the live tree and an entry below a disabled parent are silent, and a control that leaves a disabled parent raises. The payload has the property, the old and the new value.
- `DataContextChanged` (FrameworkElement_partial.cpp:434-515, 836-857): the element's bindings, then the event, then the descendants and the tooltip. `Handled` stops the last two. A new live parent raises it whatever the value is.
- The three upstream rows are `ported`. The ItemsRepeater inventory has one `awaiting` row less.
- No borrow is held while a handler runs.

## One change that reaches beyond this event

`726dcdf4`: a container that `ItemsControl` generates without a virtualizing panel now gets its item as local `DataContext` (`LinkContainerToItem`, ItemContainerGenerator_Partial.cpp:2093-2123). The container generator for virtualizing panels already did this; `items_control.rs` skipped it, so the container inherited the DataContext of the page. The ComboBox row showed it. The plan says to fix a failing row in the files of the plan, but the cause was not in Task 2. The fix is one call to the existing function. All suites and all goldens pass with it.

## Task Commits

1. **Task 1: IsEnabledChanged** - `3d2bec1f` (test), `eaa983ba` (feat)
2. **Task 2: DataContextChanged** - `9c0da2c7` (test), `93a9e061` (feat)
3. **Task 3: upstream rows** - `3823d58c` (test), `726dcdf4` (fix), `4e35e183` (test: one more assertion, one comment)

## Red tests (D-04)

- Task 1: the first 10 tests of `is_enabled_changed` failed, because nothing was raised. `a_binding_that_starts_on_entry_is_silent` was added later and also failed on the old code. `a_control_outside_the_live_tree_raises_nothing` failed on an assertion that was itself wrong (it read `IsEnabled` too late). It was corrected and is a guard only.
- Task 2: all 16 tests of `data_context_changed` failed. Two expectations were corrected after the implementation: the content of a closed popup hears nothing until the popup opens, and a child with a bound DataContext hears right after its parent. Both are listed as differences below.
- Task 3: the three tests were written after Task 2, then run with the source files of Task 2 put back to `9c0da2c7`. All three failed (no event). On `3823d58c`, which has Task 2, only the ComboBox row failed, with `[Str("the page")]`.

## Existing test that changed

`uno-binding/tests/binding_expression.rs` `data_context_binding_drop_unregisters_parent_observer` counted observers of the parent's `DataContext`. It now counts `CHILD_DATA_CONTEXT`. A binding on a child's DataContext must hear the parent only after the parent's event, and not at all when that was handled (FrameworkElement_partial.cpp:493-512).

## Cost of a DataContext change without handlers

10,000 TextBlocks in 100 rows, dev profile, three runs each, in milliseconds:

| Case | Before | After |
|------|--------|-------|
| set, no bindings | 7.8 to 10.7 | 8.9 to 9.0 |
| set, one binding for each element | 54 to 55 | 52 to 55 |
| enter, no bindings | 100 to 118 | 95 to 96 |
| enter, one binding for each element | 134 to 170 | 130 to 147 |

The test that measured this is not committed.

## Verification

| Command | Result |
|---------|--------|
| `cargo test -p uno-element` | 3244 passed, 0 failed, 1 ignored |
| `cargo test -p uno-props -p uno-binding -p uno-xaml -p uno-capi -p uno-styling -p uno-theme-fluent` | 839 passed |
| `cargo test -p uno-xamlc --test xbind --test xbind_templates --test parity` | 86 passed |
| `cargo test -p catalog --test goldens_catalog --test catalog_pages --test catalog_a11y --test catalog_focus` | 58 passed; no image changed |
| `cargo test -p catalog --test popup_lifecycle` | 9 passed |
| `cargo test -p catalog --features compiled --test popup_lifecycle --test compiled_popups --test compiled_theme_flip --test catalog_pages` | 41 passed |
| `cargo clippy -p uno-props -p uno-binding -p uno-element --all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |

After the last commit, which changes only tests, `content_controls` and `binding_expression` ran again (31 and 26 passed), and clippy.

Not run: the workspace suite, workspace clippy (replaced by clippy per crate) and `port-status` (the orchestrator's). `Cargo.lock` is unchanged.

## Deviations from Plan

**1. Files outside the plan's list**

| File | Why |
|------|-----|
| `uno-element/src/event_manager.rs` | the queue took only Unloaded; it now takes events with arguments |
| `uno-element/src/composition_target.rs` | the renamed call `raise_queued_events` |
| `uno-props/src/property_system.rs` | the set path starts the change and calls the observers |
| `uno-binding/src/binding_expression.rs` and its test | bindings on a child's DataContext wait for the parent's event |
| `uno-element/src/items_control.rs`, `virtualization/item_container_generator.rs` | the container's DataContext, see above |

**2. The queue is bounded.** A pass raises only what was queued when it began. Without this a handler that toggles IsEnabled each time never ends.

**3. The children of a disabled element are coerced in order.** They were walked in reverse, which nothing could see before the event existed.

**4. The ItemsRepeater row is in `items_repeater.rs`,** as the plan says. The other rows of its group are in `items_repeater_scroll.rs`.

## Differences from WinUI that remain

`tracking/deviations/11-07-data-context-changed.md` lists eight: the time of the entry event, one event instead of two for a bound DataContext on entry, nested changes, `Handled` on entry and bindings, the order of a DataContext-bound child, closed popups, handlers added during the entry, and the time of the tooltip.

**Extra `ActualThemeChanged` (from 11-04): not fixed.** Content without a theme that enters a themed tree raises it once. The port compares the old and new theme as stored. WinUI takes the app's base theme for "no theme" and raises if the base themes differ, or if there was no theme and the base theme is changing (framework.cpp:3359-3369). The port has no `IsBaseThemeChanging`, so `framework_element.rs` alone cannot apply the rule: without the second part, content that never had a theme would hear nothing when the app theme changes. The fix needs a flag in `uno-styling/src/framework_theming.rs` that is set during `notify_theme_changed_roots` and `notify_system_settings_changed`.

## Next Phase Readiness

- 11-13: `IsEnabledChanged` is raised only for live controls and only after the dispatcher ran. Pump before expecting it.
- 11-11 also edits `live_tree.rs`: `enter` now notes the elements that listen and raises after the outermost walk, and `leave` coerces IsEnabled right after it queues Unloaded.
- Payload types: `uno_element::control::DependencyPropertyChangedEventArgs` and `uno_element::framework_element::DataContextChangedEventArgs`.
- A `{Binding}` in an `ItemContainerStyle` or on a generated container now reads the item, not the page.
- A tooltip owner has one property observer less.
- `.planning/phases/07-controls-wave-1-primitives-scrolling-and-items-machinery/deferred-items.md:47` still says that `DataContextChanged` is not raised. This plan did not edit it.

## Self-Check: PASSED

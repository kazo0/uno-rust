---
phase: 02-object-model-and-api-model
plan: "13"
subsystem: object-model
tags: [uno-element, uno-props, routed-events, live-tree, loaded, unloaded, content-root, tree-01, tree-03, objm-09]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-12"
    provides: element classes, weak parent link, UIElementCollection, Content hooks
  - phase: 02-object-model-and-api-model
    plan: "02-05"
    provides: DispatcherQueue pump driven by the host

provides:
  - crates/uno-element/src/event_manager.rs — raise_routed_event, raise_direct_event, Loaded list, deferred Unloaded queue drained by one DispatcherQueue work item
  - crates/uno-element/src/routed_event.rs — EventIndex, HandlerToken, RoutedEventHandlerFn, ReleaseFn, per-element EventList
  - crates/uno-element/src/routed_event_args.rs — RoutedEventArgs (original_source, handled)
  - crates/uno-element/src/live_tree.rs — iterative enter/leave, is_live, LiveTreeError, set_live_tree_observer
  - crates/uno-element/src/content_root.rs — ContentRoot (new, root_visual, set_root_visual)
  - crates/uno-element/src/ui_element.rs — UIElement::add_handler / remove_handler
  - crates/uno-element/src/framework_element.rs — FrameworkElement::LOADED / UNLOADED
  - crates/uno-props/src/class_vtable.rs — ClassVTable::for_each_child slot (filled by Panel, Canvas, ContentControl, UserControl; reused by 02-15)
  - crates/uno-props/src/dependency_object.rs — event-list slot (with_event_list / event_list), dropped last in drain_owned

affects: [02-14, 02-15, 02-16, phase-3, phase-5]

actuals:
  tokens: 24430   # chars/4 over the realized diff (97,718 chars)
  tasks: 3
  commits: 3      # measured: git rev-list --count 4d7779d9957393867ccfa4260bec6db9405d037b..d6d93c021a83d5fbfd6d2aa35a691cfb1f05c3f7
plan_head_before: 4d7779d9957393867ccfa4260bec6db9405d037b
plan_head_after: d6d93c021a83d5fbfd6d2aa35a691cfb1f05c3f7

tech-stack:
  added: []
  patterns:
    - "Per-element handler list in a dedicated DependencyObject slot (type-erased), not a global map; records hold fn + ctx + optional release"
    - "Handlers are snapshotted per element visit; a snapshotted handler whose token is gone is skipped"
    - "Explicit-stack Enter (pre-order flag, post-order request) and Leave (pre-order) walks over ClassVTable::for_each_child"
    - "Thread-local pending state (Loaded list, Unloaded queue) drained by one work item on the thread's DispatcherQueue"

key-files:
  created:
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/routed_event.rs
    - crates/uno-element/src/routed_event_args.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/tests/routed.rs
    - crates/uno-element/tests/loaded_order.rs
    - crates/uno-element/tests/lifetime.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs.json
    - tracking/deviations/02-13-iterative-enter-leave.md
    - tracking/deviations/02-13-routed-raise-not-live.md
    - tracking/deviations/02-13-removed-handler-skipped.md
  modified:
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/solid_color_brush.rs
    - crates/uno-props/tests/{precedence,reentrancy,store}.rs (new vtable field)
    - crates/uno-element/src/{lib,ui_element,framework_element,panel,canvas,control,content_control,user_control,text_block,ui_element_collection,observable_vector,dependency_object_collection,item_collection}.rs
    - crates/uno-element/Cargo.toml (uno-host dev-dependency, workspace crate)
    - Cargo.lock

key-decisions:
  - "Loaded list order follows the C++, not a simplified 'handler registration order': requests are added in CUIElement::EnterImpl after the children entered, so handlers registered before attach fire children-first (post-order); handlers added to a live element append in registration order"
  - "Adding a Loaded handler to an already-live element does not by itself raise Loaded; the list is raised only after RequestRaiseLoadedEventOnNextTick (root visual set, live child added), as in WinUI"
  - "Each Loaded handler fires once per live session (WinUI REQUEST::m_bFired with bRefire FALSE); Enter resets it"
  - "One pump drains Unloaded before Loaded (WinUI Tick processes the async event queue before the draw pass that raises Loaded)"
  - "An element added and removed before the pump gets Unloaded but not Loaded (Leave removes the Loaded request; Unloaded was captured at Leave)"
  - "A child added by a Loaded handler is Loaded in the same pump (RaiseLoadedEvent re-reads the list length)"
  - "Changing a live tree without a DispatcherQueue fails before any mutation: LiveTreeError::NoDispatcherQueue (ContentRoot), CollectionError::NoDispatcherQueue (UIElementCollection)"
  - "Handler records live in a new DependencyObject event-list slot rather than class_data, so every element class carries them without changing Panel/ContentControl class data"

patterns-established:
  - "Live-tree hooks: collection add -> enter + request Loaded tick; collection remove / content replace -> leave before clearing the parent link"
  - "for_each_child slot is not chained automatically; derived vtables name the hook they inherit (Canvas -> panel_for_each_child)"

requirements-completed: [TREE-03, TREE-01, OBJM-09]

coverage:
  - id: D1
    description: "Routed event bubbles leaf -> root; OriginalSource stays the leaf, sender changes; Handled stops ordinary handlers above and later on the same element; handled_events_too handlers still run; registration order per element"
    requirement: TREE-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/routed.rs (13 tests incl. 7 ported Given_TappedRoutedEvent)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Direct event (Loaded) invokes only the element's own handlers; re-entrant add/remove during a raise is safe"
    requirement: TREE-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/routed.rs#direct_event_invokes_only_the_elements_own_handlers, #handler_removed_during_raise_is_not_called_later_in_that_raise, #handler_added_during_raise_runs_from_the_next_element_visit"
        status: pass
    human_judgment: false
  - id: D3
    description: "Enter synchronous pre-order with IN_LIVE_TREE; Loaded only on the next pump in request order; Leave synchronous; Unloaded parent-first on the next pump; add+remove before pump; Loaded handler adding a child; no queue -> error"
    requirement: TREE-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/loaded_order.rs (10 tests)"
        status: pass
    human_judgment: false
  - id: D4
    description: "10k-wide and 10k-deep (256 KiB stack) live trees free to baseline; weak-ctx handler does not keep its element alive; release runs once on removal or element death"
    requirement: OBJM-09
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/lifetime.rs (5 tests: wide_10k, deep_10k, weak_ctx, release_once, pending Unloaded)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Upstream inventories triaged, port-status, stub-gate and clippy gates green"
    requirement: TREE-03
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; event_manager.rs 7/14 tests ported, 7/7 passing); cargo xtask stub-gate; cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
    human_judgment: false

duration: about 45 min
started: 2026-12-16T05:20:00Z
completed: 2026-12-16T06:05:00Z
status: complete
---

# Phase 2 Plan 13: Event manager — routed events, live tree, deferred Loaded/Unloaded Summary

**Routed events bubble with WinUI's Handled/handledEventsToo/OriginalSource rules, a ContentRoot makes element trees live through iterative Enter/Leave walks, and Loaded/Unloaded are raised on the next DispatcherQueue pump in the order WinUI's eventmgr.cpp produces; 10k-wide and 10k-deep live trees free to zero.**

## Performance

- **Tasks:** 3/3
- **Files:** 34 changed (13 created), +1791/-10
- **Tests:** `cargo test --workspace` all green; uno-element: routed 13, loaded_order 10, lifetime 5, plus the 45 earlier tests (activation 7, collections 24, tree 14)

## Accomplishments

- `UIElement::add_handler(element, EventIndex, fn, ctx, release, handled_events_too) -> HandlerToken` and `remove_handler`; `raise_routed_event` (bubbling via `parent()`, parent read after each element's handlers) and `raise_direct_event`.
- `ContentRoot::set_root_visual` and live `Panel.Children` / `Content` changes enter and leave subtrees; `is_live` reads `ObjFlags::IN_LIVE_TREE` on the header.
- Event manager state per thread: Loaded list (`AddRequest`/`RemoveFromLoadedEventList` semantics), `raise_loaded_needed`, Unloaded queue captured at Leave, one drain work item on the thread's `DispatcherQueue`.
- `ClassVTable::for_each_child` slot in uno-props, filled for Panel, Canvas, ContentControl and UserControl (plan 02-15 reuses it).
- Inventories: `Given_TappedRoutedEvent.cs` 7 ported / 3 `n/a:uno-native-bubbling`; `Given_FrameworkElement_Event.cs` 4 `awaiting:phase6:xaml` (all XAML/template-backed). No ported Uno test disagreed with WinUI's Loaded order, so `02-13-loaded-order-winui-differs.md` is not written (valid per plan).

## Task Commits

1. **Task 1: Routed event engine (tracer)** - `ccc7599` (feat)
2. **Task 2: Live tree Enter/Leave, deferred Loaded/Unloaded** - `247cd5c` (feat)
3. **Task 3: 10k live-tree teardown and handler ownership** - `d6d93c0` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Enabling change] Handler records in a new `DependencyObject` event-list slot, not `class_data`**
- **Found during:** Task 1
- **Issue:** The plan says handler records live in the element's class data, but `class_data` is a single slot already holding `PanelData` / `ContentHostData`, and Canvas/TextBlock/Control have none. Sharing it would mean wrapping every class's data.
- **Fix:** Added a type-erased `event_list` slot to `DependencyObject` (`with_event_list`, `event_list`), mirroring WinUI's separate `CUIElement::m_pEventList`. It is dropped in `drain_owned` after the store and class data, outside every borrow, so `release` callbacks run there (the Task 3 intent of draining handlers after store teardown). Still no global map.
- **Files modified:** crates/uno-props/src/dependency_object.rs
- **Commit:** ccc7599

**2. [Rule 1 - Plan vs C++] Loaded order for handlers registered before attach is post-order, not registration order**
- **Found during:** Task 2, reading `uielement.cpp:1355-1418`
- **Issue:** The must-have says Loaded fires "in the order their Loaded handlers were added". In the C++, requests (and Loaded-list entries) are added when an element enters, after its children, so for handlers registered before attach the order is children-first; registration order holds for handlers added while live.
- **Fix:** Implemented the C++ and asserted both cases (`enter_is_synchronous_pre_order_and_loaded_waits_for_the_pump`: a1, a, b, root; `loaded_handlers_added_while_live_fire_in_registration_order_on_the_next_request`: leaf then root).

**3. [Rule 2 - Safety] Removed handlers are skipped even when snapshotted**
- **Found during:** Task 1/2
- **Issue:** WinUI's refcounted `REQUEST` copies can still be invoked after removal; here removal runs `release`, which may free the context.
- **Fix:** Before each invocation the token is checked against the element's list. Logged in `tracking/deviations/02-13-removed-handler-skipped.md`.

**4. [Rule 3 - Phase 2 scope] Routed events raise on non-live trees**
- Uno's `RaiseEvent` behaviour; WinUI only finds requests for live elements. Needed for the synthetic-raise tests and ported Uno tests. Logged in `tracking/deviations/02-13-routed-raise-not-live.md`.

**5. [Rule 3 - Enabling change] `CollectionError::NoDispatcherQueue` and `uno-host` dev-dependency**
- A live owner's child change without a queue fails before mutation (new variant in observable_vector.rs). Tests build a fake host with `uno_host::HostCallbacks`, so uno-element gained `uno-host` (workspace crate, no new external dependency) as a dev-dependency.

### Known ceiling
- `event_manager.rs` `work_queued` (marked `ponytail:`): if a thread's DispatcherQueue is dropped or replaced with a drain item still queued, the flag goes stale and pending Loaded/Unloaded wait. Track the queue's identity if hosts swap queues mid-session.

## Known Stubs
None.

## Threat Flags
None beyond the plan's register: route/handler snapshots with no borrow across calls (T-02-27, routed.rs re-entrancy tests), explicit-stack walks tested on a 256 KiB stack (T-02-28), take-once release with release-count tests (T-02-29).

## Verification
- `cargo test -p uno-element --test routed`: 13 passed
- `cargo test -p uno-element --test loaded_order`: 10 passed (>= 6 required)
- `cargo test -p uno-element --test lifetime`: 5 passed; `--list` shows wide_10k, deep_10k, weak_ctx, release_once
- `cargo test --workspace`: all passed, 0 failed
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0 (pre-existing `uno-capi` unused-dependency manifest warnings, not errors, belong to plan 02-14)
- `cargo xtask stub-gate`: exit 0
- `cargo xtask port-status --check`: exit 0
- Acceptance: event_manager.rs header cites `winui@14364e6c src/dxaml/xcp/core/dll/eventmgr.cpp`; `02-13-iterative-enter-leave.md` has `kind: behaviour`; both inventories have no `undecided`.

---

*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: all created source, test, inventory and deviation files listed above.
- Commits exist on this branch: `ccc7599`, `247cd5c`, `d6d93c0` (all ancestors of HEAD).
- Both inventories have no `undecided` disposition.

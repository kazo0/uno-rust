---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 04
subsystem: controls
tags: [items-repeater, reentrancy, focus, events, unhandled-exception]

requires:
  - phase: 28-01
    provides: "uno_props::handler_nesting with enter, loop_stopped and the report to the app"
  - phase: 28-03
    provides: "The two doors for handlers, and raise_direct_event_to_framework"
provides:
  - "An ItemsRepeater takes another ItemTemplate, ItemsSource, Layout or collection edit while it is laid out, and applies it right after the pass"
  - "A limit of 30 passes in a row that the pass before caused, with one report; after it one change for each work item of the dispatcher"
  - "Debug builds panic when a handler that goes through handler_nesting::enter runs inside a closure of an accessor of DependencyObject"
  - "ElementManager with &self, which holds no borrow over a call of its context"
  - "Defaults for a payload that a handler took away, in LosingFocus, GettingFocus, the NavigationView and ContainerContentChanging"
affects: [28-05, 28-06, 28-07, 28-09]

actuals:
  tokens: 18942
  tasks: 3
  commits: 4
  plan_head_before: 2687da6cfc87dbe38806be71ba8ae6d81227734e
  plan_head_after: 56794e2a422bd02b97b9ff3b716566813b3caea8

tech-stack:
  added: []
  patterns:
    - "Code that raises an event or calls a callback takes its value out of class_data and the other closure accessors first. A debug build panics otherwise"
    - "During a layout pass the layout of a repeater counts the items as they were at its start; index_in_source gives the place in the source of today"

key-files:
  created:
    - crates/uno-element/tests/handler_borrows.rs
    - tracking/deviations/28-04-repeater-changes-wait-for-the-pass.md
  modified:
    - crates/uno-element/src/repeater/items_repeater.rs
    - crates/uno-element/src/repeater/element_manager.rs
    - crates/uno-element/src/repeater/flow_layout_algorithm.rs
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/repeater_layout_context.rs
    - crates/uno-element/src/repeater/phaser.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/virtualization/modern_collection_base_panel_container_content_changing.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/handler_nesting.rs
    - crates/uno-element/tests/items_repeater.rs
    - crates/uno-element/tests/items_repeater_scroll.rs
    - crates/uno-element/tests/navigation_view.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/Given_ItemsRepeater.cs.json

key-decisions:
  - "The debug check is a panic already, because the workspace has no place that it finds. Plan 28-09 only has to keep it"
  - "An edit of the collection during a pass is mapped by index until the pass is over, instead of a reset of the repeater, so the elements, the focus and the scroll position stay"

requirements: [OBJM-10]
requirements-completed: []

completed: 2027-01-01
status: complete
---

# Phase 28 Plan 04: A Handler May Change Its Own Control Summary

**A handler can change the ItemsRepeater that is calling it, in the middle of a layout pass, and the change is there right after the pass. A debug check in every test finds a borrow that is open while a handler runs, and a payload that is gone has a default.**

OBJM-10 is not ticked; the orchestrator does that.

## Commits

| Commit | What |
|--------|------|
| 2d901684 | feat: an ItemsRepeater takes changes while it is laid out (Task 1) |
| 7a898106 | feat: the debug check, `ElementManager`, and edits of the collection during a pass (Task 2) |
| c5f5cb01 | fix: defaults for a lost payload, and the NumberBox test (Task 3) |
| 56794e2a | test: the ElementClearing test draws frames (after the review) |

BASE is 2687da6c.

## Red runs

All on BASE, except where it says something else. The handlers are `extern "C"` functions, so a panic below one ends the test process.

| Test | Before |
|------|--------|
| `the_first_template_may_come_during_the_layout`, at the second element | `flow_layout_algorithm.rs:193:30: RefCell already borrowed`, then `panic in a function that cannot unwind` |
| `a_source_may_have_elements_and_other_items` | the same, without any handler of an app |
| `a_later_template_may_come_during_the_layout` | `left: ("a", 10)`, `right: ("a", 20)` |
| `another_source_may_come_during_the_layout` | the items of the old source are shown |
| `another_layout_may_come_during_the_layout` | `left: []` |
| `a_source_and_a_template_may_come_in_one_handler` | left a, b, c with 10; right d, e with 20 |
| `an_edit_and_then_another_source_may_come_in_one_handler` | left b, c; right d, e |
| `a_property_may_become_empty_during_the_layout` | assertion failed |
| `runaway_begins_after_thirty_passes` | `left: 2`, `right: 30` |
| `runaway_template_in_every_prepared` | `left: 0`, `right: 1` reports |
| `runaway_without_a_dispatcher_keeps_the_change` | `(2, 0)` and not `(31, 1)` |
| `when_item_template_set_to_custom_element_factory_during_layout_then_it_realizes_the_next_items` (ported) | `GetElement called for Item_1: []` |
| `an_element_prepared_handler_may_change_the_collection` | `stack, insert at 0, None, at 1: the item 3`, `left: Str("1")`, `right: Str("2")`; the same for the grid, the flow and the lined flow layout |
| `an_element_clearing_handler_may_change_the_collection` | `scroll, stack, insert at 0, None: the item 35`, `left: Str("33")`, `right: Str("34")`; also the grid and the flow layout |
| `a_handler_with_an_open_borrow_is_found` | `test did not panic as expected` (with step 1 of Task 2) |
| `a_changing_focus_event_may_lose_its_payload` | `focus_manager.rs:988:18: LosingFocusEventArgs payload` |
| `getting_focus_without_a_payload_is_not_redirected` | `focus_manager.rs:1012:18: GettingFocusEventArgs payload` |
| `container_content_changing_may_lose_its_payload` | `modern_collection_base_panel_container_content_changing.rs:155:10: ContainerContentChanging keeps its payload` |

Without the line that puts the counter of the StackLayout back to 0, `runaway_template_after_forty_measures` fails with `left: (0, true)`, `right: (1, false)`. The line was put back.

Green before and after, so they only pin what is there: `items_without_a_template_are_not_prepared_again`, `a_changing_focus_event_is_still_cancelled_or_redirected`, `pane_closing_without_a_payload_closes_the_pane`, `a_nested_value_of_a_number_box_is_stored_as_in_winui`.

## The places with an open borrow (Task 2, step 1)

**The list is empty.** The whole workspace ran with `--nocapture` and the check as a line on stderr: 6564 passed, and the one failure was the new unit test, which wanted the panic. Its own line was the only one: `uno: handler runs with an open borrow of u32: 0.1`. So there was nothing to repair in the files of other plans, and the line is a panic now. After that the workspace and both `compiled` suites ran with the panic, and they are green.

**What the empty list does not say.** The check looks only when a handler is called through `handler_nesting::enter`, and only at the twelve closure accessors of `DependencyObject`. It does not see other cells, and it does not see code of the app that comes in another way: recipes of templates, element factories, class overrides, the phase callbacks of ContainerContentChanging, and the three lists of callbacks that 28-03 named. The panic with a mixed source, which Task 1 repaired, would not have been found by it.

These files were read by hand for a `RefCell` that is held over a raise:

| File | Result |
|------|--------|
| `flow_layout_algorithm.rs`, `element_manager.rs` | The element manager was in a `RefCell` and was borrowed over `get_or_create_element` and `recycle_element`. Repaired |
| `items_repeater.rs`, `view_manager.rs`, `repeater_layout_context.rs`, `lined_flow_layout.rs` | Nothing. The LinedFlowLayout moves its state out before it calls |
| `focus_manager.rs` | Nothing. Each borrow ends before an event is raised |
| `navigation_view.rs` | Nothing, only the list of links |
| `modern_collection_base_panel_container_content_changing.rs` | `drop_pending` dropped an item of the app while the list was borrowed. Repaired |

## What an edit during a pass did before

The plan asked that the items on the screen are those of the collection. They were not, in any of the four layouts. The edit waited for the end of the pass, but the rest of the pass already read the changed source by index. After an insert at the front the next element got an item that was there already, and the wrong item stayed on the screen.

Now the layout counts the items as they were at the start of the pass. `index_in_source` takes an index of the layout through the edits that wait and gives the place in the source of now. An item that the edit took out gets no element. The edits are then applied in their order, as before.

**This is a choice that the plan does not name.** The simpler way is a reset of the repeater after each pass with an edit. It needs no index, but it makes every element again: a focused element loses the focus, and each ElementPrepared handler runs again for all items, also for an app that only adds items at the end while it scrolls. The mapping is about 40 lines in `items_repeater.rs`. To change it, replace `index_in_source` and `item_count` there.

T-28-15 is met in another way than the threat table says. It asks to read index and length again after each call. `ElementManager` does that, but the length of the collection stays the old one until the pass is over.

Cost, release build, 100,000 items, the handler of the second element edits: after a clear the layout takes 42 ms more, once, because the rest of the pass walks over the old count without elements (LinedFlowLayout: no difference). After 10,000 single removals the layout itself takes 5 to 27 ms; the removals take 2.2 to 4.4 s of their own, in the collection and its listeners.

## Payloads

- **Focus:** not cancelled, and the target from before the raise.
- **NavigationView:** both places are in its own listener for GettingFocus, and not in PaneClosing as the plan says. That listener returns at once when the payload is missing, so neither `expect` could fail. They are `if let` now. The crash that an app could cause was in the focus manager, and `getting_focus_without_a_payload_is_not_redirected` covers it.
- **PaneClosing** never reads its payload, see the findings.
- **ContainerContentChanging:** nothing is queued for a later phase.
- **NumberBox:** `number_box.rs` is unchanged. A nested Value is stored without a check of the range and without a second event, as in NumberBox.cpp:244-276.

The threats T-11-40 and T-08-95 of milestone 1.0 are closed with this plan. The archived files stay as they are.

## Cost and size

| | BASE | Now |
|---|------|-----|
| `cargo xtask size` | 7,028,224 | 7,027,712 (-512) |
| `handler_cost` with `--release`, file | 905,728 | 905,728 |
| event, one handler, three runs in turn | 72.5 / 58.7 / 51.0 ns | 60.7 / 58.9 / 54.5 ns |
| `set_value`, one observer | 207.6 / 183.8 / 165.7 ns | 204.5 / 235.9 / 145.4 ns |

The times were taken while other builds used the PC; the differences are noise. The text of the check is not in the release program. `max_bytes` is 7,119,974 and did not change.

## Checks

All ran on c5f5cb01, if nothing else is said. After it only `handler_borrows.rs` changed; its 19 tests passed again, and clippy for it is clean.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast`, without the injection test | 6573 passed, 0 failed, 1 ignored (as before) |
| `uno-theme-fluent` and `catalog` with `--features compiled` | 552 and 112 passed, 0 failed |
| `cargo test -p uno-props`, also with `--release` (on 7a898106) | passed; 15 and 14 unit tests, because the new one is for debug builds |
| `cargo clippy --workspace --all-targets -- -D warnings`, also with `--target x86_64-unknown-linux-gnu` | exit 0 |
| `port-status --check` with the log, `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `image-diff --all` | 83 pictures, 0 failed; one more was not rendered in this run |
| The 84 files in `target/golden-candidates` against those of BASE | all the same, byte for byte |
| `tools/wasm/build.ps1 -Mode Adapter` | `ADAPTER_SMOKE_OK groups=5` |
| `RefMut<.*ElementManager` in `crates/uno-element/src` | no line |
| `git diff --stat 2687da6c -- tests size-budget.toml Cargo.lock` | empty |

## Deviations from Plan

1. **[Rule 1]** `view_manager.rs` was not in the list. The port gives itself a default template in the middle of a measure, and that had the same panic.
2. **[Rule 1]** `repeater_layout_context.rs`, `phaser.rs` and again `view_manager.rs`: the index of an item during a pass, see above.
3. `tests/items_repeater.rs`: one `mut` is gone, because `ElementManager::get_at` takes `&self` now and clippy refuses the word. The plan says that no test of a layout is edited; this is the one exception, and no expectation changed.
4. The two tests of the NavigationView are in `tests/navigation_view.rs`, because the template they need is there.
5. Task 2, step 3: the check is a panic already. The plan left that to 28-09 only for the case that places remain.
6. The mapping of the index, see "What an edit during a pass did before".

## Findings

- **`NavigationView.PaneClosing` cannot be cancelled.** The port raises the event and does not read `Cancel`. This was so before.
- **A StackLayout without a cache can leave a gap.** With `VerticalCacheLength` 0, two removals at the front of the list leave the last row of the viewport empty, also after another measure. It needs no handler and is the same on BASE. With a cache the gap is outside of the viewport. It was not changed or compared with WinUI.
- **The loop that applies the changes of a repeater has no limit of its own.** Collection changes without an end go through the loop of `ObservableVector`, which 28-07 guards.
- **More than 60 measures of a StackLayout without a LayoutUpdated,** and then another ItemsSource outside of a pass, give an empty repeater, as in WinUI.

- **A LinedFlowLayout raises ElementClearing for a removed item in the next frame,** with its item transition, and not at once. The handler can edit the collection there too.
- **A LinedFlowLayout that is given to a second repeater,** after the first one is gone, fails the debug assertion `self.is_virtualizing_context()` in `ElementManager::data_source_changed`. WinUI does not let it be shared and throws. It is the same on BASE.

## For the plans that follow

- **28-05, 28-06, 28-07:** the debug check panics in every test from the merge of this plan on, and the code of these plans never ran with it. Run the whole workspace after each merge. A new closure of an accessor that calls a handler fails with `uno: handler runs with an open borrow of <state>: <event>`.
- **28-09:** run the workspace after the merge. The panic is on already.

## Not checked

- macOS, Linux at run time, and a page in the browser.
- The injection test `synthetic_touch_and_pen_streams_arrive_as_input_events` was left out, because the desktop session is disconnected.
- A LayoutPanel whose children change while it is measured. It has no list of edits, so an index can be old there; in a release build it gives an empty rect instead of a panic.

## Self-Check: PASSED

The four commits are in the branch, the files of `key-files` exist, and every number above comes from a log of this run.

---
phase: 09-xaml-compiler-and-theme-trimming
plan: "28"
subsystem: xaml-compiler
tags: [xamlc, xbind, events, lostfocus, tracking]
requires:
  - phase: "09-22"
    provides: The order of Loading handlers and of the first evaluation
  - phase: "09-26"
    provides: The leave write of {Binding} and its deviation record
provides:
  - Compiled pages, templates, dictionary entries and deferred recipes connect events before properties
  - A value that a property refuses is recorded and does not panic the page
  - stop_tracking ends a refresh that is running
  - A two-way x:Bind writes its edit when its target leaves the tree
affects: ["09-27"]
actuals:
  tokens: 124735   # whole diff; 22699 without generated files
  tasks: 3
  commits: 6
  plan_head_before: 8a0901424f367382f7083cb6afd2062170f1ff24
  plan_head_after: 3ee0a917f35d40bce21b17ea04a4b5ae0f8d5337
tech-stack:
  added: []
  patterns:
    - A generated link stays on its target property as a PropertyExpression to learn when the target leaves the tree
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/parity/EventOrder.xaml
    - crates/uno-xamlc/tests/fixtures/parity/EventOrder.xaml.rs
    - crates/uno-xamlc/tests/fixtures/xbind/HandlerPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/RefusedPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/EditPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/EditChild.xaml
    - crates/uno-xamlc/tests/fixtures/xbind_templates/RefusedTemplate.xaml
    - crates/uno-xamlc/tests/fixtures/xbind_templates/EditTemplate.xaml
    - crates/uno-xamlc/tests/fixtures/events/RefusedText.xaml
  modified:
    - crates/uno-xamlc/src/emit/page.rs
    - crates/uno-xamlc/src/emit/events.rs
    - crates/uno-xamlc/src/emit/deferred.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/helpers.rs.in
    - crates/uno-xamlc/src/bind/mod.rs
    - crates/uno-xamlc/src/bind/phase.rs
    - crates/uno-xamlc/src/bind/bindable.rs
    - tracking/deviations/09-11-compiler-constructs.md
    - tracking/deviations/09-12-xbind-modes.md
    - tracking/deviations/09-26-binding-lost-focus.md
key-decisions:
  - Follow WinUI. stop_tracking inside update_bindings does not end that call, because WinUI's Update sets its flag at the end too.
  - The leave write goes through the existing write function, so its checks apply. focus_manager.rs and live_tree.rs are unchanged.
requirements-completed: []
coverage:
  - id: D1
    description: Events of markup connect before the properties of their element, on pages and in every kind of recipe
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#events_connect_before_properties_as_in_the_loader"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#a_handler_during_the_load_can_use_the_component"
        status: pass
    human_judgment: false
  - id: D2
    description: A refused value is recorded with its path and place, and the page goes on
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#a_value_that_the_first_evaluation_cannot_set_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind_templates.rs#a_value_that_a_target_refuses_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_literal_that_a_handler_refuses_is_reported"
        status: pass
    human_judgment: false
  - id: D3
    description: stop_tracking ends a refresh that is running
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#stop_tracking_from_a_target_callback_ends_the_refresh"
        status: pass
    human_judgment: false
  - id: D4
    description: An x:Bind edit is written when its target leaves the tree, and not after stop_tracking
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#an_edit_is_written_when_a_frame_drops_its_page"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind_templates.rs#an_edit_in_a_template_is_written_when_its_page_leaves"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#a_page_that_is_not_tracking_writes_nothing_when_it_leaves"
        status: pass
    human_judgment: false
duration: 35 min
completed: 2026-12-26
status: complete
---

# Phase 9 Plan 28: Event Order, Refused Values and Leave Write Summary

**Compiled pages now raise the events that their own markup causes, a value that a property refuses no longer panics the page, `stop_tracking` ends a running refresh, and an x:Bind edit is written when its page leaves the tree.**

## Implementation

**Task 1, event order**
- Event members sort before the other members of an element. Plain events and `{x:Bind}` events register in place.
- The component is complete and set on its page before the first element is built. Slots of unnamed targets and the stub of a bound `x:Load` are cells that are set once; an empty one is skipped.
- `initialize_component` connects the links, builds the content, watches the two-way targets, then adds the Loading handler of the bindings and last a root `Loading="{x:Bind}"`. The order of 09-22 is unchanged.
- An `update_bindings` during the load does not count as the first evaluation.
- `__content_loaded` is a new reserved name.

**Task 2, refused values and `stop_tracking`**
- `helpers::Place` holds path, file, line and column. Its `set` records `BindingSetterFailed` for pages and templates, in strict and normal mode.
- `set` for literals reports through `report_deferred_error` with the type and the property. It has no position.
- `Link::stop` ends the running refresh and lets it observe nothing more. Templates stop an old entry before they drop it.

**Task 3, leave write**
- The link's `Dispatch` is a `PropertyExpression` on the bound property. `on_leave` writes if a LostFocus is owed.
- GotFocus and a focused FocusState set the mark, LostFocus clears it. It is cleared before the write, and no borrow is held.
- Checked in the code: every caller of `live_tree::leave` holds the root of the leaving subtree, and `leave` holds each element it visits, so a page and its component live until the write is done. The Frame test covers a page that nothing else holds.

## Test-first record

| Test | Failure before the change |
|---|---|
| `events_connect_before_properties_as_in_the_loader` | the compiled log lacked all entries of the load: page, template, dictionary entry and deferred recipe |
| `a_handler_during_the_load_can_use_the_component` | empty log |
| `a_value_that_the_first_evaluation_cannot_set_is_reported`, `a_refused_value_from_a_source_callback_keeps_the_valid_one` | process abort, "compiled x:Bind: InvalidValue" |
| `a_value_that_a_target_refuses_is_reported` | process abort, "compiled template binding: InvalidValue" |
| `a_literal_that_a_handler_refuses_is_reported` | panic, "compiled property: InvalidValue" |
| `stop_tracking_from_a_target_callback_ends_the_refresh` | "two" instead of "one" |
| `stop_tracking_from_a_bound_method_observes_nothing_more` | 1 observer instead of 0 |
| `a_replaced_item_does_not_write_its_target_again` | "old again" instead of "new" |
| `an_edit_is_written_when_…` (root removed, root replaced, Frame, focus moved, focus inside the control), `an_edit_in_a_user_control_…`, `focus_edit_and_removal_…`, `a_target_that_outlives_its_page_…` | nothing written instead of "typed" |
| `an_edit_after_the_window_was_activated_again_is_written` | the second edit is missing |
| `a_setter_may_change_the_page_that_is_leaving` | the setter did not run |
| `a_page_that_returns_writes_each_edit_once` | 0 writes instead of 1 |
| `an_edit_in_a_template_is_written_when_its_page_leaves` | "old" instead of "typed" |

- Green from the start, as guards: no write after `stop_tracking`, no write without focus, the other triggers, and the expression of another owner.
- `the_name_of_the_content_flag_is_reserved` was added with the Task 1 change, for a flag that did not exist before.

## Existing tests changed

None. The plan's tests are additions. `events/mod.rs` and `parity.rs` got one `mod` line each, `xbind_templates/xamlc-types.json` one type.

## Remaining `expect` calls in generated code

| Calls | Why they hold |
|---|---|
| "binding owner", "template link", "entry owner", "compiled entry", "deferred …", "template handlers", "component type" | The compiler writes both sides of the downcast. |
| "binding property", "resolved …", "registered …", "compiled type", "compiled class" | Metadata that the compiler has looked up. |
| "literal argument", "binding argument", "setter …", "style target", "compiled URI", "compiled timeline", brushes, geometry, transitions | Literals that are checked at compile time. No app value reaches them. |
| "compiled name" | Fails only if app code registers the same x:Name for another element in the same scope. The bound `x:Load` path removes the name before it adds it. |
| "child" in `append` | **Does not hold.** See Deviations. |
| The other items in `add_item` and `append`, the two `unreachable!` for collection kinds, and in `emit/resources.rs` "theme expression" and `panic!("compiled Binding")` | Read, not tested: the item or extension comes from the markup, and the compiler has checked its type. Both places belong to 09-27. |

Writes to a source ignore an error and do not panic.

## Commits

1. `a5881194` test: a compiled page must raise the events of its markup
2. `520eb670` feat: connect events before the properties of an element (Task 1)
3. `47526e40` test: refused values and stop_tracking inside a refresh
4. `669061fd` fix: report refused values and stop tracking inside a refresh (Task 2)
5. `0d4814a9` test: an x:Bind edit is lost when its page leaves the tree (its message says "the other five"; it is four)
6. `3ee0a917` feat: write an x:Bind edit when its target leaves the tree (Task 3)

## Deviations from Plan

- **One `expect` that does not hold is not fixed.** The plan asks to fix those, but the function belongs to 09-27. Since Task 1 a handler runs while the page is built. If it puts a named element that is not placed yet under another parent, the page's own `UIElementCollection::append` returns `AlreadyParented`, and `append` in `emit/helpers.rs.in` panics with "child". The process ends if the page is created from an event handler, because that is an `extern "C"` function. So T-9-66 is mitigated except for this case. Found by reading, no test. The fix is to report the error as `set` does.
- **`stop_tracking` inside `update_bindings()`:** the plan calls it final at every moment. Here it ends the refresh of the binding that is running, but the bindings after it are still evaluated and observed, and the page counts as initialised. WinUI's `Update` does the same (`CSharpPagePass2.tt` 879-895), so I recorded it in 09-12 and did not change it.
- **[Rule 2] `stop_tracking` from a bound method:** clearing the mark alone was not enough, because the running evaluation went on to observe what it read next. The link now remembers that it was stopped. One extra test.

## Open items

- **The "child" panic in `append`,** first item under Deviations. It needs an owner after 09-27 is merged.
- **An edit can be written twice.** A focused target that is removed and added again within one dispatcher pass, for example moved to another panel, writes during the leave and again on its LostFocus. The value is the current text both times. WinUI writes once. Skipping the second write could lose a change made in between.
- **What still differs from WinUI on leaving** is in `tracking/deviations/09-26-binding-lost-focus.md`, items 3 and 4. NumberBox does not commit a typed value when it leaves, and an edit inside a control that is focused, edited and removed within one dispatcher pass is not written. These follow from the code and have no test.
- **A cancelled BeforeTextChanging** is an error for the setter. New entry in `deferred-items.md`.
- **Theme size:** `baseline/theme-size-09.json` is not measured here, as planned.

## Verification

| Check | Result |
|---|---|
| `cargo xtask xaml-gen`, `xaml-check` | exit 0, no drift |
| `cargo test -p uno-xamlc -p uno-theme-fluent --no-fail-fast` | exit 0: 481 passed |
| `cargo test -p uno-binding -p uno-xaml --no-fail-fast` | exit 0: 349 passed |
| `cargo test -p catalog --features compiled --no-fail-fast` | exit 0: 84 passed |
| `cargo test -p uno-theme-fluent --features compiled --no-fail-fast` | exit 0: 185 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `stub-gate` | exit 0 |
| `git diff --stat` on lock file, manifests, goldens, policies, budget, baseline and the sources the plan excludes | empty |
| `grep` for the removed `expect` calls and for `new_cyclic` | no match |

**Not run here:** the full workspace suite and `port-status`, as instructed.

XAML-05 and BIND-03 are left out of `requirements-completed`, because 09-27 runs at the same time and the orchestrator owns the state files.

No new threat surface. No stubs.

## Self-Check: PASSED

## After the merge with 09-27

The orchestrator closed the "child" panic while merging: `helpers::add_item` and `helpers::append` now record a refused item as a deferred error, like `set`. `an_item_that_a_handler_moves_away_is_reported` (tests/events.rs) covers it; it failed with `AlreadyParented` when the old `expect` was put back. T-9-66 has no known open case.

---
phase: 15-one-host-driver
plan: 11
subsystem: hosting
tags: [host-driver, restart, images, templates, catalog, size]

requires:
  - phase: 15-04
    provides: "HostDriver::end, its clear_lists and its two rounds"
  - phase: 15-02
    provides: "DispatcherQueue::id, a number that no other queue of the process has"
provides:
  - "HostDriver::end empties the tables that hold elements and images of the app (D-02, the second half of CO-161 part 2), except what 'Waits for a decision' names"
  - "host_driver::drop_dead, the one way to drop entries with a dead owner, outside the borrow"
  - "uno-imaging: asset_loader::drop_image_requests and pending_image_releases::release_waiting; the timer and the check of the releases count only for their queue"
  - "shell::shutdown of the catalog, and apps/catalog/tests/restart.rs with ten starts in one process"
affects: [14-08, 15-05, 15-06, 15-07, 15-08, 28-03, 28-07]

actuals:
  tokens: 9372
  tasks: 2
  commits: 2
  plan_head_before: 2e11e734218677ff9a41accd211e6638cd96a4c9
  plan_head_after: 9630ec6fefbdd29cada25d08b25b127121c5ee0f

tech-stack:
  added: []
  patterns:
    - "A table with a weak owner and strong values calls drop_dead in its accessor and in drop_dead_owners; it has no retain of its own"

key-files:
  created:
    - apps/catalog/tests/restart.rs
  modified:
    - apps/catalog/src/main.rs
    - apps/catalog/src/shell.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/src/data_template.rs
    - crates/uno-element/src/dropdowns/auto_suggest_box.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/host_driver.rs
    - crates/uno-element/src/repeater/recycle_pool_factory.rs
    - crates/uno-element/src/sample_edit.rs
    - crates/uno-element/src/selectors/collection_view_source.rs
    - crates/uno-element/src/selectors/selector.rs
    - crates/uno-element/src/text_editing/text_command_bar_flyout.rs
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/tests/host_driver.rs
    - crates/uno-host-headless/tests/text_input.rs
    - crates/uno-imaging/src/asset_loader.rs
    - crates/uno-imaging/src/bitmap_image.rs
    - crates/uno-imaging/src/pending_image_releases.rs

key-decisions:
  - "The accessors of the tables use drop_dead too: that is what keeps the size under the limit, and it ends the drops inside a borrow"
  - "Requests for raw bytes stay, because the cache of the fonts lives on and knows its request by the number"
  - "The popups of ComboBox and AutoSuggestBox let go of their control at the end; the tables stay in the rounds"

requirements-completed: []

duration: 180 min
completed: 2027-01-01
status: halted
---

# Phase 15 Plan 11: What keeps an ended app alive, and ten starts of the catalog, Summary

**An ended app leaves no peer, flyout, pooled element, tooltip or image behind, and the catalog starts ten times in one process with the same first picture. Everything the plan lists is built and every check is green. One statement of the plan does not hold yet: the items of a ListBox, and the last page of a Frame, stay alive, and the cause is in two files outside the list of the plan. That waits for a decision.**

BASE is `2e11e734`. All numbers are of `9630ec6f`.

## Waits for a decision: two cycles in files outside the plan

The plan says that after an end no element of the old app is alive. Two pairs of objects hold each other, so no table helps. They leak in normal use too, without any end.

| Cycle | What stays | Today |
| --- | --- | --- |
| `ScrollContentPresenter` and its items panel, through `ScrollOwner` (virtualization/oriented_virtualizing_panel.rs:605) | the presenter, the panel and every realized item of each ListBox, about 300 objects for each start with the page Lists | not repaired. No test sees it |
| `Frame` and its page, through `Page.Frame` (page.rs:244) | the page that is shown last, whole | `shell::shutdown` takes the content out of its frame, so the catalog is clean. Every other app with a Frame loses one page for each start |

**Options**

1. Repair both in the core. Recommended.
   - `ScrollOwner`: take out the seven lines that also write the value into the property store. The state beside it is weak already, and the default value of the property answers from that state. Tried and taken back: no element of any of the ten pages was alive afterwards, and virtualizing_panels.rs, virtualizing_stack_panel.rs and scroll_viewer.rs stayed green (100 tests).
   - `Page.Frame`: keep a weak pointer in the data of the page and answer from it in the same way. Not tried. Then the line in `shell::shutdown` can go.
2. Leave both as a deferred item and change the statement of the plan. Memory grows with each start of an app with a ListBox or a Frame.

## Sizes

| apps/hello | BASE | Now | Difference |
| --- | --- | --- | --- |
| as it is | 6,968,832 | 6,965,760 | -3,072 |
| with one call of `HeadlessHost::end` at the end of `run_headless` | 6,973,440 | 6,974,976 | **+1,536**, limit 2,500 |

`max_bytes` is 7,119,974. **Waits for 15-08: 4,608 bytes** (1,536 with the line, less -3,072 without it). So the step that 15-08 sees is 9,216 from "as it is", of which 4,608 were there at BASE.

The first version was 9,216 over BASE. Variants, each built with the line:

| Variant | Over BASE |
| --- | --- |
| `extract_if` into a list, accessors as at BASE | 9,216 |
| the same, accessors use `drop_dead` | 4,608 |
| one dead entry at a time, accessors of ComboBox, AutoSuggestBox, CollectionViewSource and Selector as at BASE | 5,632 |
| one dead entry at a time, all accessors use `drop_dead` (this one) | 1,536 |

The accessors are generic, so each call of them had its own copy of the old `retain`.

## Commits

| Commit | What |
| --- | --- |
| 7ba114c1 | feat: the tables and the images (Task 1) |
| 9630ec6f | feat: `shell::shutdown` and the ten starts (Task 2) |

No expectation of an upstream test changed.

## Red runs

The new tests on the code of BASE:

| Test | Message |
| --- | --- |
| `tables_with_dead_owners_are_empty` | still alive: combo box, suggest box, five peers, its view, selected item, part of the combo box, part of the suggest box, row in the pool of the template, pool of the template, row that the app gave back, default flyout, button of the default flyout |
| `an_image_at_rest_is_released_in_the_next_app` | its wait ran at the end |
| `an_unanswered_load_does_not_reach_the_next_app` | cached: false, left `["source"]`, right `[]` |
| `a_wait_after_the_end_does_not_stop_the_next_app` | left `[]`, right `["released", "released", "released"]`. My first expectation was wrong, only the oldest two go at once; the test was corrected, and it is red below |
| `a_release_that_waits_again_runs_once_at_the_end` | left `[]`, right `["released"]` |
| `a_sample_edit_goes_with_its_app` | the SampleEdit of the old app |
| `ten_starts_in_one_process`, without `shutdown` | does not compile; with an empty one: start 0, Buttons: still alive: `["the shell", "the page"]` |

Each line taken out once, then put back:

| Without | Red |
| --- | --- |
| `SERVICE` | `nothing_runs_for_an_element_that_went_in_its_handler`: left `Some(1800000000)`, right `None` |
| `EDITS` | `a_sample_edit_goes_with_its_app` |
| `POOLS` | big test: `["row that the app gave back"]` |
| `ATTACHED` | big test: `["row in the pool of the template", "pool of the template"]` |
| image requests | `an_unanswered_load...`: `["source"]` |
| unfinished entries of `CACHE` | `an_unanswered_load...` panics (the loader is not asked again), and the process aborts, see the findings |
| requests for raw bytes stay (cleared in the test run) | `a_font_that_loads_at_the_end_comes_in_the_next_app`: the font of the app |
| queue of the timer | `a_wait_after_the_end...` and `an_image_at_rest...` |
| queue of the check | `a_wait_after_the_end...`: left `[]`, right two released |
| `release_waiting` | `a_release_that_waits_again...`, `an_image_at_rest...` |
| its bound (only what waits at the start) | `a_release_that_waits_again...` does not end; stopped after 400 s |
| popup of the ComboBox | big test: `["combo box", "peer", "part of the combo box"]` |
| popup of the AutoSuggestBox | big test: `["suggest box", "peer", "part of the suggest box"]` |
| `PEERS` | big test: five peers |
| `COMBO_BOXES` | big test: `["part of the combo box"]` |
| `AUTO_SUGGEST_BOXES` | big test: `["part of the suggest box"]` |
| `SOURCES` | big test: `["its view", "selected item"]` |
| `SELECTORS` | big test: `["selected item"]` |
| `DEFAULT_FLYOUTS` | big test: `["default flyout", "button of the default flyout"]` |
| `MENUS` | big test: `["button of the default flyout"]` |
| one round in place of rounds | big test: `["peer behind two other tables"]` |
| `TIMELINES` (the one the plan asks for) | `ten_starts_in_one_process`: the first page of start 1 comes to rest |
| the line for the frame in `shutdown` | `ten_starts_in_one_process`: start 0, Buttons: still alive: `["the first page", "the page"]` |

"Big test" is `tables_with_dead_owners_are_empty`. The ten starts stayed green without the clearing of `TIMELINES` until the test got an endless animation of a brush that outlives its app.

Never red: `a_tooltip_opens_in_the_next_app`, `a_finished_image_stays_in_the_cache`.

## Checks

| Check | Result |
| --- | --- |
| `cargo test --workspace --no-fail-fast` | 6273 passed, 0 failed, 1 ignored (BASE: 6261, 0, 1; the ignored one is the same doc test). No "FAILED" and no "warning:" line. It ran before the last change of restart.rs, which changed the first page only; that test, catalog_pages and goldens_catalog ran again on `9630ec6f`: 43 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` |
| Candidates against a run of BASE | 84 of 84 byte for byte the same |
| `cargo xtask size` | 6,965,760, under `max_bytes` |
| `build.ps1 -Mode Adapter` | exit 0, `ADAPTER_SMOKE_OK groups=5`; `ADAPTER_OK 5` in target/wasm/evidence/adapter/adapter.log |
| uno-theme-fluent and catalog with `--features compiled` | 610 passed, 0 failed |
| `git diff --stat BASE` over hello, the golden folders, Cargo.lock, size-budget.toml | empty |
| The catalog in a window, `--max-frames 5 --capture` | exit 0 with `shutdown`, no process left |
| `synthetic_touch_and_pen_streams_arrive_as_input_events` | passes, but prints `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied. (os error 5)`: the session has no desktop |

**Time of the ten starts:** 10.0 to 17.1 s in seven runs of the test as committed (9.96, 10.44, 11.42, 12.41, 13.79, 13.98 and 17.06), in a debug build, while two more agents built on the PC (59 to 96 % load at the last four). A copy of it with a probe once took 8.25 s. About half is the first frame of the shell and the first frame of each page; the frames after it are 250 ms apart and cost little. The test has no limit in time.

## Deviations from Plan

**1. The accessors of the tables changed.** The merge note says that this plan adds one function in each file and changes no other. In combo_box.rs, auto_suggest_box.rs, collection_view_source.rs, selector.rs, framework_element_automation_peer.rs and text_command_bar_flyout.rs the accessors now call the new function in place of their own `retain` or `partition`. Without that the size is 5,632 over BASE. It also ends the drops inside a borrow that the plan speaks of. Plans 14-08, 28-03 and 28-07 touch three of these files.

**2. `REGISTRY` of gesture_input.rs is not cleared.** A recogniser is made only for an element on the live tree, and it goes when that element leaves. No test could be made red, also not with an element that takes itself out in `PointerPressed`. So the file is not changed, and the table counts as one that empties itself.

**3. Requests for raw bytes, and `COMPLETED`, stay.** The plan says that all requests go. They hold no image. The cache of the fonts in uno-text keeps the number of its request, so without the answer the font would never come in the next app.

**4. [Rule 1] The popup of a ComboBox and of an AutoSuggestBox lets go of its control** (`PlacementTarget`) at the end. The template is a cycle: control, template, popup, control. To clear the table whole, which the plan names for such a case, did not help. The control sets the target again when it opens the popup. In normal use both controls still leak with their template.

**5. `shell::shutdown` also takes the content out of the frame**, see above.

**6. `release_waiting` runs only what waited when it began.** A release that waits again would keep the end from ending.

**7. Five tests more than the plan lists:** the ones on a wait after the end, a release that waits again, a font, a finished image, and an element that went in its handler.

**8. "Below ten seconds" for the ten starts is not shown**, only reached (9.96 s), see the time above. A quiet PC was not to be had.

## The statics of this plan

Paths without a crate are in uno-element.

| Static | Kind |
| --- | --- |
| tool_tip_service `SERVICE` | by hand |
| sample_edit `EDITS` | by hand |
| data_template `POOLS` | by hand |
| data_template `SELECTED` | may stay: two weak pointers for each entry |
| recycle_pool_factory `ATTACHED` | by hand |
| uno-imaging `PENDING` | by hand: images; raw bytes may stay |
| uno-imaging `COMPLETED` | may stay: bytes of fonts and other assets |
| uno-imaging `CACHE` | by hand: entries without a result; finished ones stay |
| uno-imaging `STATE` of pending_image_releases | by hand; its timer and check count only for their queue |
| `PEERS`, `COMBO_BOXES`, `AUTO_SUGGEST_BOXES`, `SOURCES`, `SELECTORS`, `DEFAULT_FLYOUTS`, `MENUS` | by hand, entries with a dead owner, in rounds |
| gesture_input `REGISTRY` | empties itself when the element leaves |

## Findings

- **Templates and styles of a page stay, and add up.** Each start leaves the `ControlTemplate` (7 to 26) and some `ResourceDictionary` and `Style` objects of its page, and on the page Lists also a CollectionViewSource with its groups. None is an element, image, peer or flyout. Counted with a temporary probe, with the repair of `ScrollOwner` in place. The cause was not looked for, and not whether BASE does the same. The same page again leaves the same number again: 8 objects for Buttons, 74 for TextInput.
- **What dies after the end stays until the next end.** The catalog holds its page until `shutdown`, which comes after `end`, as the plan orders it. The entries of a TextBox or a ComboBox on that page find their owner dead only then, so their parts stay until the next `end` or until somebody asks the table. It does not add up.
- **A panic while an image is open aborts the test process.** `pending_image_releases::add` uses its thread-local after it is gone when a source drops at the end of the thread. By reading it was so at BASE.
- A release function of the app that makes a new dead entry each time would keep the rounds going (T-15-35, accepted).

## For later plans

- **15-05, 15-06, 15-07:** let go of what the app itself keeps (its shell, its pages) after `end`. An app with a Frame must take the content out of it until the cycle is repaired. What the app drops after `end` may start waits: that is safe.
- **15-05:** the program does not call `end` yet. `run_with_input` makes the app on the calling thread and drops its queue and the host before it returns, so `shutdown` finds the shell but runs without a queue. 15-10 allows that; a window run of the catalog ends with 0. The test does it in the other order: `end`, `shutdown`, then the host goes.
- **15-06:** `shell::shutdown` is not in the browser build. Take its `cfg` and the comment above it away and call it after `end`.
- **15-08:** 4,608 bytes more wait, and hello without the call is 3,072 smaller than before.
- A new table with a weak owner and strong values: one function with `drop_dead`, called by its accessor and by `drop_dead_owners`.

## Not checked

- macOS, Linux and a browser (only CI can); the Adapter build is link and smoke only.
- `Page.Frame` as a weak pointer.

## Threat model

- T-15-14: `tables_with_dead_owners_are_empty` and the weak pointers and pictures of the ten starts. The items of a ListBox stay in memory until the decision; nothing shows them again.
- T-15-34: `an_image_at_rest_is_released_in_the_next_app`, `an_unanswered_load_does_not_reach_the_next_app`, `a_wait_after_the_end_does_not_stop_the_next_app`.
- T-15-35: a round goes on only when one before it removed an entry.
- T-15-SC: Cargo.lock is unchanged.

## Known Stubs

None.

## Self-Check: FAILED

The files and both commits exist, and every check is green. One statement of the plan does not hold: "After an end no element ... of the old app is alive". The items of a ListBox and, without the help of the app, the last page of a Frame stay. The repair is in files outside the plan.

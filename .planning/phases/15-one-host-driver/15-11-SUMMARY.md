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
  - "HostDriver::end empties the tables that hold elements and images of the app (D-02, the second half of CO-161 part 2)"
  - "Six pairs of objects that kept each other, also without an end of the app, go: a ListBox and its items, a Frame and its pages, a binding and the objects on its path, a ComboBox and an AutoSuggestBox and their popup, a template and its dictionary"
  - "host_driver::drop_dead, the one way to drop entries with a dead owner, outside the borrow"
  - "uno-imaging: asset_loader::drop_image_requests and pending_image_releases::release_waiting; the timer and the check of the releases count only for their queue"
  - "shell::shutdown of the catalog, and apps/catalog/tests/restart.rs with ten starts in one process"
  - "uno-props: is_weak_ref, the local value of a property can be a weak pointer (WinUI IsDependencyPropertyWeakRef)"
affects: [14-08, 15-05, 15-06, 15-07, 15-08, 28-03, 28-07]

actuals:
  tokens: 14325
  tasks: 2
  commits: 10
  plan_head_before: 2e11e734218677ff9a41accd211e6638cd96a4c9
  plan_head_after: a1d8f933818a5491e689d8ba8c287142f2d10afb

tech-stack:
  added: []
  patterns:
    - "A table with a weak owner and strong values calls drop_dead in its accessor and in drop_dead_owners; it has no retain of its own"

key-files:
  created:
    - .planning/phases/15-one-host-driver/deferred-items.md
    - apps/catalog/tests/restart.rs
    - crates/uno-xamlc/tests/fixtures/xbind/FramePage.xaml
  modified:
    - apps/catalog/src/main.rs
    - apps/catalog/src/shell.rs
    - crates/uno-binding/src/property_path_step.rs
    - crates/uno-element/src/automation/framework_element_automation_peer.rs
    - crates/uno-element/src/data_template.rs
    - crates/uno-element/src/dropdowns/auto_suggest_box.rs
    - crates/uno-element/src/dropdowns/combo_box.rs
    - crates/uno-element/src/host_driver.rs
    - crates/uno-element/src/page.rs
    - crates/uno-element/src/popup.rs
    - crates/uno-element/src/repeater/recycle_pool_factory.rs
    - crates/uno-element/src/sample_edit.rs
    - crates/uno-element/src/selectors/collection_view_source.rs
    - crates/uno-element/src/selectors/selector.rs
    - crates/uno-element/src/text_editing/text_command_bar_flyout.rs
    - crates/uno-element/src/tool_tip_service.rs
    - crates/uno-element/src/virtualization/oriented_virtualizing_panel.rs
    - crates/uno-element/tests/frame_navigation.rs
    - crates/uno-element/tests/host_driver.rs
    - crates/uno-host-headless/tests/text_input.rs
    - crates/uno-imaging/src/asset_loader.rs
    - crates/uno-imaging/src/bitmap_image.rs
    - crates/uno-imaging/src/pending_image_releases.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-styling/src/scoped_resources.rs
    - crates/uno-theme-fluent/tests/control_release.rs
    - crates/uno-xamlc/tests/xbind.rs

key-decisions:
  - "The accessors of the tables use drop_dead too: that is what keeps the size under the limit, and it ends the drops inside a borrow"
  - "Requests for raw bytes stay, because the cache of the fonts lives on and knows its request by the number"
  - "Page.Frame and OrientedVirtualizingPanel.ScrollOwner are weak in the property store, not in the class of the page or panel: each way to set and to read them goes through that one place, and it is where WinUI does it"
  - "The popups of ComboBox and AutoSuggestBox know their control weakly. They have no PlacementTarget, as in WinUI; that they are placed against the weak owner is the way of the port"

requirements-completed: []

duration: 330 min
completed: 2027-01-01
status: complete
---

# Phase 15 Plan 11: What keeps an ended app alive, and ten starts of the catalog, Summary

**An ended app leaves nothing behind: no element, peer, image, template or style, and a second start of each page of the catalog ends with as many objects as the first. The catalog starts ten times in one process with the same first picture. The six pairs of objects that kept each other are repaired in the core, so they go in normal use too.**

BASE is `2e11e734`. The first half was finished at `9630ec6f`; the coordinator then decided to repair the cycles in the core, outside the file list of the plan. The checks are of `5227681f`; the commit after it changes comments and a planning file only.

## The cycles, and how WinUI breaks each one

| Cycle | What stayed | WinUI at 14364e6c | Here now |
| --- | --- | --- | --- |
| A ListBox's `ScrollContentPresenter` and its items panel, through `ScrollOwner` | the presenter, the panel and every realized item | `ScrollData` holds the owner weakly: `m_wrScrollOwner`, `ctl::AsWeak` (ScrollData.cpp:40-49) | weak in the property store. `get_value(ScrollOwner)` answers the owner, also when an app sets it |
| A `Frame` and its page, through `Page.Frame` | the page shown last and every cached page | the property system wraps the value: `IsDependencyPropertyWeakRef(Page_Frame)` (PropertySystem.cpp:124-162), `ValueWeakReference` at the set (DependencyObject.cpp:1399), unwrapped at the get (:1049, :1149). An older comment in PageStackEntry_Partial.cpp:95-106 still says that the page holds the frame strongly until the content changes | the same, `is_weak_ref`, `Stored::wrap` and `unwrap` in property_system.rs. Null once the frame is gone |
| A page with `{Binding Frame.X}` that was never shown | the page and its frame | a reference tracker breaks it; Uno holds every step of a path weakly (BindingPath.BindingItem.cs:16) | dependency objects behind the first step are weak; a view-model stays strong |
| A ComboBox or AutoSuggestBox and the popup of its template, through `PlacementTarget` | the whole control with its template | never sets `PlacementTarget` there; the control computes the offsets of its popup. `Popup` has a weak owner (`SetOwner`, `m_wrOwner`, Popup_Partial.cpp:933-943), but only `ToolTip` sets it | `popup::set_owner`, a weak owner too. That the popup is placed against it when it has no `PlacementTarget` is the way of the port |
| A template and the dictionary that holds it, through the captured resource scope | for each ScrollBar its seven templates and their dictionary; the styles of other controls | the saved parser stack gets "weakrefs", "in order to avoid circular references" (ObjectWriterRuntime.cpp:733, 794-813) | the dictionaries of `ResourceScope` are weak |

The last row is the cause of the templates and styles that added up with each start (8 objects for Buttons, 74 for TextInput). Now the count after the second and third start of each of the ten pages is the count after the first.

**No deviation record:** nothing of this differs from WinUI for an app. Before, a page that the app held longer than its frame kept the frame and answered it, and the popup in the template of a ComboBox answered its control as `PlacementTarget`; WinUI answers null to both.

**What an app still has to let go of:** what it keeps itself, such as its shell in a thread-local, and a strong pointer that it stores from a child to an ancestor. One such pointer comes from markup: `{Binding X, ElementName=Root}` where `Root` is an ancestor. A Frame that is dropped then still leaves that page. `RelativeSource` Self and TemplatedParent are weak already, and `ElementName` would be one line more in `set_source` of uno-binding. **This waits for a decision**, because that file reads neither of the two values. It and four smaller items are in deferred-items.md.

## Sizes

| apps/hello | BASE | Now | Difference |
| --- | --- | --- | --- |
| as it is | 6,968,832 | 6,967,296 | -1,536 |
| with one call of `HeadlessHost::end` at the end of `run_headless` | 6,973,440 | 6,975,488 | **+2,048**, limit 2,500 |

`max_bytes` is 7,119,974. **Waits for 15-08: 3,584 bytes** (2,048 with the line, less -1,536 without it). So the step that 15-08 sees is 8,192 from "as it is", of which 4,608 were there at BASE. The repair of the cycles costs 1,536 without the line and 512 with it.

The first version of Task 1 was 9,216 over BASE. Variants at `9630ec6f`, each built with the line:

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
| b317d5b9, eee2176c | docs: the first summary |
| 555aa308 | fix: a dropped ListBox frees its items |
| 6f023712 | fix: a dropped Frame frees its pages |
| 0c8eca4e | refactor: the catalog ends without a break of its own cycle |
| b5fd2ee4 | fix: a ComboBox and an AutoSuggestBox go when the app drops them |
| 5227681f | fix: a template does not keep the dictionary that holds it |
| a1d8f933 | docs: deferred-items.md, two sources |
| eb61d79b and the one after it | docs: this summary, and the source of the weak owner |

No expectation of an upstream test changed. Sixteen tests made a template over a dictionary that nobody else held, in nine places; they hold it now (`support::scope_of`, and a variable in markup_extensions.rs). What they expect is the same.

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

The cycles, on the code before each repair:

| Test | Message |
| --- | --- |
| `a_list_box_that_is_dropped_frees_its_items` | list, panel, three containers, three contents: `[false, true, true, true, true, true, true, true]` |
| `when_frame_is_dropped_its_pages_go_with_it` (one page; seven steps with back and forward; cache mode Disabled, Required, Enabled) | DropDisabled after `["page"]`: a frame or a page is still there, left 2, right 0 |
| `when_page_outlives_its_frame_then_frame_is_null` | `Page::frame(&page).is_none()` |
| `a_frame_that_was_never_shown_is_not_kept_by_a_binding`, with `Page.Frame` weak and the path strong | the frame and its page |
| `controls_are_released_after_they_leave_the_tree`, with the two controls added | still alive: ComboBox and AutoSuggestBox, after 0 and after 40 frames |
| `an_open_drop_down_goes_with_its_control` | ComboBox |
| `a_control_leaves_no_template_and_no_dictionary_behind` | more objects: ScrollViewer, FlipView, Slider, PasswordBox, NumberBox, ScrollBar, TextBox, AutoSuggestBox, 5 to 9 each |
| `a_second_start_leaves_no_object_more` | TextInput: left 1691, right 1757 |

Green before and after, because they hold what must not change: `when_page_frame_changes_then_each_change_is_heard_once`, and the values in `bindings_read_the_frame_of_the_page_and_do_not_keep_it` (`{x:Bind}` OneTime and OneWay, `{Binding}`, and a back stack that is cleared). `Page::frame` in `OnNavigatedTo`, `OnNavigatingFrom` and `OnNavigatedFrom` is read by the overrides of `when_frame_is_dropped_its_pages_go_with_it` and `when_tracking_source_page_type`, for cached pages too.

Each line of the first half taken out once, then put back, at `9630ec6f`:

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
| `PEERS` | big test: five peers |
| `COMBO_BOXES` | big test: `["part of the combo box"]` |
| `AUTO_SUGGEST_BOXES` | big test: `["part of the suggest box"]` |
| `SOURCES` | big test: `["its view", "selected item"]` |
| `SELECTORS` | big test: `["selected item"]` |
| `DEFAULT_FLYOUTS` | big test: `["default flyout", "button of the default flyout"]` |
| `MENUS` | big test: `["button of the default flyout"]` |
| one round in place of rounds | big test: `["peer behind two other tables"]` |
| `TIMELINES` (the one the plan asks for) | `ten_starts_in_one_process`: the first page of start 1 comes to rest |
| the line for the frame in `shutdown` (gone now) | `ten_starts_in_one_process`: start 0, Buttons: still alive: `["the first page", "the page"]` |

"Big test" is `tables_with_dead_owners_are_empty`. The ten starts stayed green without the clearing of `TIMELINES` until the test got an endless animation of a brush that outlives its app.

Never red: `a_tooltip_opens_in_the_next_app`, `a_finished_image_stays_in_the_cache`.

## Checks

| Check | Result |
| --- | --- |
| `cargo test --workspace --no-fail-fast` | 6282 passed, 0 failed, 1 ignored (BASE: 6261, 0, 1; the ignored one is the same doc test). No "FAILED" and no "warning:" line |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean |
| the same with `--target x86_64-unknown-linux-gnu` | exit 0. Cargo itself warns about an unused dependency in crates/uno-host-win32/Cargo.toml, which is as at BASE |
| `port-status --check` with the test log and phases 1 to 9 closed | exit 0 |
| stub-gate, core-purity, skia-gate | exit 0 |
| `image-diff --all` | `83 golden(s), 0 failed; 1 more not rendered in this run, 0 failed` |
| Candidates against a run of BASE | 84 of 84 byte for byte the same |
| `cargo xtask size` | 6,967,296, under `max_bytes` |
| `build.ps1 -Mode Adapter` | exit 0, `ADAPTER_SMOKE_OK groups=5`; `ADAPTER_OK 5` in target/wasm/evidence/adapter/adapter.log |
| uno-theme-fluent and catalog with `--features compiled` | 614 passed, 0 failed |
| `git diff --stat BASE` over hello, the golden folders, Cargo.lock, size-budget.toml | empty |
| The catalog in a window, `--max-frames 5 --capture` | exit 0 with `shutdown`, no process left |
| `synthetic_touch_and_pen_streams_arrive_as_input_events` | passes, but prints `SKIPPED: touch: InjectSyntheticPointerInput failed: Access is denied. (os error 5)`: the session has no desktop |

**Time of the ten starts:** 12.6, 15.4 and 17.6 s in the last three runs, 10.0 to 17.1 s in seven runs at `9630ec6f` (9.96, 10.44, 11.42, 12.41, 13.79, 13.98 and 17.06). A debug build, while two more agents built on the PC (59 to 96 % load). About half is the first frame of the shell and the first frame of each page; the frames after it are 250 ms apart and cost little. The test has no limit in time.

## Deviations from Plan

**1. The accessors of the tables changed.** The merge note says that this plan adds one function in each file and changes no other. In combo_box.rs, auto_suggest_box.rs, collection_view_source.rs, selector.rs, framework_element_automation_peer.rs and text_command_bar_flyout.rs the accessors now call the new function in place of their own `retain` or `partition`. Without that the size is 5,632 over BASE. It also ends the drops inside a borrow that the plan speaks of. Plans 14-08, 28-03 and 28-07 touch three of these files.

**2. `REGISTRY` of gesture_input.rs is not cleared.** A recogniser is made only for an element on the live tree, and it goes when that element leaves. No test could be made red, also not with an element that takes itself out in `PointerPressed`. So the file is not changed, and the table counts as one that empties itself.

**3. Requests for raw bytes, and `COMPLETED`, stay.** The plan says that all requests go. They hold no image. The cache of the fonts in uno-text keeps the number of its request, so without the answer the font would never come in the next app.

**4. Files outside the list of the plan**, by the decision of the coordinator: the repairs of the cycles, and two that the decision named only by their effect. property_system.rs of uno-props holds the weak value, because there it costs one place for each way to set and read a property. property_path_step.rs of uno-binding reads `Page.Frame` and kept it. scoped_resources.rs of uno-styling was the cause of point 6, the objects that add up.

**5. `ScrollOwner` is not repaired as it was tried** (the write into the property store taken out), but weak in the store. So an app that sets the public property keeps nothing either, and a change of it is heard as before.

**6. `release_waiting` runs only what waited when it began.** A release that waits again would keep the end from ending.

**7. Tests more than the plan lists:** the ones of the cycles, and the ones on a wait after the end, a release that waits again, a font, a finished image, and an element that went in its handler.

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

- **What dies after the end stays until the next end.** The catalog holds its page until `shutdown`, which comes after `end`, as the plan orders it. The entries of a TextBox or a ComboBox on that page find their owner dead only then, so their parts stay until the next `end` or until somebody asks the table. It does not add up.
- deferred-items.md has five items: an `ElementName` source that is an ancestor, the other 21 weak properties of WinUI, parts that wait in a table, `{x:Bind Frame...}` that does not compile without a name, and a panic with an open image that aborts the test process.
- A release function of the app that makes a new dead entry each time would keep the rounds going (T-15-35, accepted).

## For later plans

- **15-05, 15-06, 15-07:** let go of what the app itself keeps (its shell, its pages) after `end`. Nothing has to be taken apart first. What the app drops after `end` may start waits: that is safe.
- **15-05:** the program does not call `end` yet. `run_with_input` makes the app on the calling thread and drops its queue and the host before it returns, so `shutdown` finds the shell but runs without a queue. 15-10 allows that; a window run of the catalog ends with 0. The test does it in the other order: `end`, `shutdown`, then the host goes.
- **15-06:** `shell::shutdown` is not in the browser build. Take its `cfg` and the comment above it away and call it after `end`.
- **15-08:** 3,584 bytes more wait, and hello without the call is 1,536 smaller than before.
- A new template or dictionary in a test: `ResourceScope` does not hold the dictionary any more, so hold it in the test (`support::scope_of`).
- A new table with a weak owner and strong values: one function with `drop_dead`, called by its accessor and by `drop_dead_owners`.

## Not checked

- macOS, Linux and a browser (only CI can); the Adapter build is link and smoke only.
- The other 21 properties that WinUI holds weakly.

## Threat model

- T-15-14: `tables_with_dead_owners_are_empty` and the weak pointers and pictures of the ten starts. `a_second_start_leaves_no_object_more` counts all objects.
- T-15-34: `an_image_at_rest_is_released_in_the_next_app`, `an_unanswered_load_does_not_reach_the_next_app`, `a_wait_after_the_end_does_not_stop_the_next_app`.
- T-15-35: a round goes on only when one before it removed an entry.
- T-15-SC: Cargo.lock is unchanged.

## Known Stubs

None.

## Self-Check: PASSED

- The files of `key-files` and all ten commits exist.
- "After an end no element, flyout, tooltip, peer or image of the old app is alive" holds: `tables_with_dead_owners_are_empty`, `ten_starts_in_one_process` and `a_second_start_leaves_no_object_more`. The one known exception is a page with an `ElementName` binding to an ancestor, which no page of the catalog has; see above.
- Each check above ran on `5227681f` or later. `a1d8f933` and what follows it change comments and planning files.

---
phase: 11-popup-event-and-lost-edit-fixes
plan: 13
status: complete
subsystem: testing
tags: [events, inventory, xaml-loader, xamlc, typed-event-args]
requires: [11-02, 11-05, 11-07, 11-10]
provides:
  - a test that compares the events of the API model with the raises in the sources
  - tracking/events-not-raised.txt, the 122 events that nothing raises, each with its reason
  - one page with the eight new events as attributes, run by the loader and compiled
affects: [11-14]
actuals:
  tokens: 20798
  tasks: 2
  commits: 3
  plan_head_before: ebe5ec3055cdd432fb47c6c64e9916b21a0d50d1
  plan_head_after: baf0b581e115b69ed3436c76609a92bbcde8e4dc
tech-stack:
  added: []
  patterns: [a token scan that follows an event constant into a handler-list call]
key-files:
  created:
    - crates/uno-element/tests/event_inventory.rs
    - tracking/events-not-raised.txt
    - crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml
    - crates/uno-xamlc/tests/fixtures/events/TypedEvents.xaml.rs
    - crates/uno-xamlc/tests/generated/events/typed_events.rs
  modified:
    - crates/uno-xaml/tests/loader_events.rs
    - crates/uno-xamlc/tests/events.rs
    - crates/uno-xamlc/tests/fixtures/events/mod.rs
    - crates/uno-xamlc/tests/generated/events/ (helpers.rs, mod.rs, xamlc-coverage.json)
key-decisions:
  - An event counts as raised when its id reaches the handler lists of uno_props::events, where XAML attributes, add_handler and the C ABI subscribe. An event with a list of its own is listed, with the function that delivers it.
  - The loader test reads the page that uno-xamlc compiles, so both builds run the same markup and the tests compare the same values.
requirements-completed: [TREE-03, CTRL-04]
completed: 2026-12-27
---

# Phase 11 Plan 13: Event inventory and typed events in XAML Summary

**A test now names every event of the API model that nothing raises: 159 of 281 are raised, and 122 are listed with a reason. The eight new events work as attributes in the runtime loader and in a compiled page, with their typed arguments.**

## Commits

| Commit | What |
| --- | --- |
| `e933dadc` | test: Task 1, the scanner and its own tests (red: no list yet) |
| `e73afe88` | docs: Task 1, the list with the reasons |
| `baf0b581` | test: Task 2, the page, the loader test and the compiled test |

## The inventory

| Section of the list | Events |
| --- | --- |
| delivered to a handler list of its own, with the function named | 22 |
| drag and drop | 14 |
| members of ported types | 20 |
| events that WinUI sends to itself or does not raise in a release build | 19 |
| types that are not ported | 47 |

**How the test tells a raise from a subscription.** It follows each `EVENT_*` constant through aliases, `let`, `if`, `match`, `for` and function parameters into a call that walks a handler list. The names of functions prove nothing. The function that raises must be named by other non-test code, so a raise that only tests call does not count.

**What it cannot see**
- Whether the raise is reached at run time, or under which conditions.
- Types. Names are matched, so two functions with the same name are one to the scan.
- A dead raise more than one call away: it only asks if some other code names the function.
- A queue under a new name. It knows `queued` and `invoke_snapshot`; the code of 7ea3b6c1 used a field called `unloaded`, which gave a false hit.

## Red evidence (D-04)

| Run | Result |
| --- | --- |
| inventory without the list | failed with 122 lines |
| inventory on the sources of 7ea3b6c1 | failed and named the eight events of this phase, `ContextCanceled` (added by 11-02) and `Unloaded` (the false hit above) |
| `queue_event` removed from control.rs, in a copy | "nothing raises Control.IsEnabledChanged" |
| `invoke_handlers` removed from context_menu_processor.rs, in a copy | "nothing raises UIElement.ContextRequested" |
| the DataContextChanged raise removed from framework_element.rs, in a copy | "nothing raises FrameworkElement.DataContextChanged" |
| compiled test before `xaml-gen` | did not compile: no `typed_events` in `generated` |
| each of the eight attributes removed from the page, in both builds | 16 of 16 runs failed on that event's assertion |

The loader needed no change: its test passed once the test itself selected the ComboBox text before typing again. The attributes already worked because 11-02, 11-05, 11-07 and 11-10 raise the events. No existing test changed.

## How each event is caused

| Event | Cause | Value compared |
| --- | --- | --- |
| DataContextChanged (page root) | the page enters a Border that has a DataContext, then the Border's value changes | the new value |
| IsEnabledChanged | `IsEnabled` set to false on a live control | old and new value |
| TextComposition* | composition input through `window_input` | start and length |
| PasswordChanging | a typed character, and `Password` set | IsContentChanging |
| TextSubmitted | typed text and Enter in the editable ComboBox | the text |
| ContextRequested | a right click | the point relative to the sender |

The TextSubmitted handler sets `Handled` for "No": the ComboBox keeps "Yes", which it took from the unhandled submission before.

## Found and listed, not fixed

These are gaps in the port that the list records. WinUI raises these events in cases that the port partly handles.
- **TextElement.AccessKeyInvoked, AccessKeyDisplayRequested, AccessKeyDisplayDismissed:** `access_keys/owner.rs` raises the UIElement events on a Hyperlink, so a subscriber to the TextElement events hears nothing. A small fix.
- **BitmapImage.ImageOpened and ImageFailed:** silent as a XAML attribute or by event id. The list slot holds one type, so `UIElement::add_handler` on a BitmapImage and `add_image_opened_handler` exclude each other, and the second one is ignored without an error.
- **Control.FocusEngaged and FocusDisengaged:** Slider subscribes, nothing raises them.
- **DisplayInformation.DpiChanged and OrientationChanged:** no host calls the `notify_*` functions.
- **TabView's TabStripDragOver, TabStripDrop, ExternalTornOutTabs\* and TabTearOut\*:** only tests call the functions that raise them.
- **Also silent:** CompositionTarget.Rendered, ScrollViewer.ViewChanging and DirectManipulationStarted/Completed, ContextMenuOpening, ListViewBase.ChoosingItemContainer and ChoosingGroupHeaderContainer, DebugSettings.XamlResourceReferenceFailed.

## Deviations from Plan

- **The plan expected FocusEngaged, FocusDisengaged and XamlResourceReferenceFailed to be raised through a helper.** Nothing raises them, so they are listed.
- **XamlRoot.Changed, IsDisplayModeEnabledChanged and the BitmapImage events are listed** with their function, because they go to a list of their own.
- **No hand-made table of raises.** The plan allowed one; the scan needs none.
- **The run on 7ea3b6c1 used a `git archive` copy** in the scratch folder and not a second worktree.
- **The loader test includes the page of uno-xamlc** with `include_str!`, and does not repeat it.
- **No typed-args row for the ComboBox was needed** (the note of 11-05). The generated code takes the type from the code-behind, so the page imports `ComboBoxTextSubmittedEventArgs` itself.

## Checks

| Check | Result |
| --- | --- |
| `cargo test -p uno-element -p uno-xaml -p uno-xamlc` | 3,897 passed, 0 failed, 1 ignored (a doc test that was there before) |
| event_inventory / loader_events / events / ported_events / emit_pages | 5 / 13 / 17 / 5 / 20 passed |
| `cargo clippy` on the three crates, `--all-targets -- -D warnings` | clean |
| `cargo xtask core-purity`, `stub-gate`, `xaml-check` | exit 0 |
| `crates/uno-xaml/src`, `crates/uno-xamlc/src`, `Cargo.lock` | unchanged |

Not run: the full workspace suite and `port-status --check`, which the orchestrator runs after the merge.

## For 11-14

- `tracking/events-not-raised.txt` is the list of known limits for the docs, and the gaps above are the part an app can notice.
- A plan that adds a raise must delete the event's line, and an event that loses its raise needs a line. The test names both mistakes.
- A new event with typed arguments needs no compiler change if the code-behind imports the type.

## Self-Check: PASSED

The created files exist, and the three commits are ancestors of HEAD.

---
phase: 28-app-faults-that-end-or-hang-the-app
plan: 03
subsystem: object-model
tags: [events, controls, theming, reentrancy, unhandled-exception]

requires:
  - phase: 28-01
    provides: "uno_props::handler_nesting, add_framework_handler_record, register_framework_callback"
provides:
  - "After a stop a control hears of its own events, so the last event and the state of the control agree"
  - "UIElement::add_framework_handler, and event_manager::add_handler_record as the door of the port"
  - "events::raise_direct_event_to_framework, which leaves out the handlers of the app"
  - "A handler of ActualThemeChanged may ask for another theme; before, that request was lost"
  - "listener_doors: a test that fails for a listener that nobody has judged"
  - "Measured limits and a measured cost of the guard, and the two records"
affects: [28-04, 28-05, 28-06, 28-07, 28-08, 28-09, 28-10]

actuals:
  tokens: 19848
  tasks: 3
  commits: 4
  plan_head_before: 73ec3b7aacdccff57884e513887e558da9331972
  plan_head_after: a3b0e8d14f6ecefc0b6e1d7c10d105c62174a311

tech-stack:
  added: []
  patterns:
    - "A listener of the port is registered with UIElement::add_framework_handler, event_manager::add_handler_record, events::add_framework_handler_record or register_framework_callback; the other doors are for the app"
    - "A new use of a door of the app in the port needs a row with a reason in listener_doors.rs"

key-files:
  created:
    - crates/uno-element/tests/listener_doors.rs
    - tracking/deviations/28-03-nested-handlers-are-stopped.md
    - tracking/deviations/28-03-app-goes-on-after-a-stop.md
  modified:
    - crates/uno-props/src/handler_nesting.rs
    - crates/uno-props/src/events.rs
    - crates/uno-props/src/theming.rs
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-styling/src/application.rs
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/commands/app_bar.rs
    - crates/uno-element/src/layout_controls/split_view.rs
    - crates/uno-element/src/tool_tip.rs
    - crates/uno-element/tests/app_faults.rs
    - crates/uno-props/tests/handler_nesting.rs

key-decisions:
  - "No limit was changed: 250 levels and 512 KiB, with 50 levels and 128 KiB above them for listeners of the port and for other handlers"
  - "The guard costs about 7 ns for an event, 11 % by the median; it was made simpler once and stays (decided by the orchestrator)"
  - "The theme walk counts as over before ActualThemeChanged comes, as in WinUI, where the event comes from the queue"

requirements: [OBJM-10]
requirements-completed: []

completed: 2027-01-01
status: complete
---

# Phase 28 Plan 03: The Listeners of the Port Have Their Own Door Summary

**After a stop every control still hears of its own events, so the last Opened or Closed of an AppBar or a SplitView agrees with IsOpen. A test judges every listener in the port, and the limits and the cost of the guard are measured.**

OBJM-10 is not ticked; the orchestrator does that.

## Commits

| Commit | What |
|--------|------|
| c27c2fab | feat: the two doors, AppBar, SplitView, the theme (Task 1) |
| 4c3b4833 | feat: every other listener of the port, and the test listener_doors (Task 2) |
| 436ad2e4 | perf: a simpler guard (Task 3) |
| a3b0e8d1 | docs: the two records (Task 3) |

BASE is 73ec3b7a. It was green: 6272 tests passed, and all gates, pictures and both compiled suites. The merge of 28-01 with phase 14 broke nothing.

## Red runs

| Test | Before |
|------|--------|
| `runaway_app_bar_with_its_states` | `AppBar: the last event says what IsOpen says`, `left: Some(Bool(false))`, `right: Some(Bool(true))` |
| `runaway_split_view_with_its_states` | `SplitView: the last event says what IsOpen says`, `left: Some(Bool(false))`, `right: Some(Bool(true))` |
| `runaway_actual_theme_changed`, `runaway_theme_of_the_application` | `the theme that is asked for`, `left: [2, 2]`, `right: [1, 1]`, after one call |
| `a_handler_sets_the_theme_back` | `left: [2, 2]`, `right: [1, 1]` |
| `a_handler_in_a_popup_sets_the_theme_of_the_application_back` | `left: [1, 1, 2, 2]`, `right: [1, 1, 1, 1]` |
| `listener_doors` | `public functions that are not in PUBLIC: ["uno-element/src/brush_paint.rs:365: register_brush_owner"]`, and all the calls that Task 2 changed as `not in the list` |

The tests can fail. With `split_view.rs` back on `VisualStateGroup::add_current_state_changed`, `listener_doors` says `uno-element/src/layout_controls/split_view.rs: add_current_state_changed in lines [502], not in the list`, and `runaway_split_view_with_its_states` fails too. The change was put back.

**What the defect was.** The plan expected a control that stays in the state "opening" and never works again. That does not happen in the port, because the next change of IsOpen sets the flag again. What happened is that the last event was lost: the app heard of Closed last while the control was open. It depends on the place in the chain where the limit is reached, so the two tests run at 16 different depths of the stack.

**The theme.** A handler of ActualThemeChanged that asked for another theme was ignored, because the walk over the tree still counted as running. So there was no chain to stop, and the app did not get the theme it asked for. In WinUI the event comes from the queue, after the walk. Now the walk is over before the handlers run. Two handlers that undo each other are a real chain now, and the guard stops it.

## Stack

Windows, main thread size 1 MiB, final code. "Levels" and "bytes" are the highest values at the stop. A round is one change and its undoing.

| Case | Build | Calls of the app | Levels | Bytes | Bytes for one round |
|------|-------|------------------|--------|-------|---------------------|
| ToolTip | debug | 119 | 119 | 520,544 | 8,700 |
| ToolTip | release | 186 | 186 | 523,512 | 5,600 |
| AppBar | debug | 125 | 125 | 521,648 | 8,300 |
| AppBar | release | 193 | 193 | 521,592 | 5,400 |
| AppBar with its state group | debug | 62 to 64 | 126 to 130 | 532,256 | 16,700 |
| AppBar with its state group | release | 103 to 106 | 208 to 214 | 528,887 | 10,000 |
| SplitView with its state group | debug | 62 to 64 | 126 to 130 | 531,888 | 16,700 |
| SplitView with its state group | release | 100 to 104 | 202 to 210 | 529,015 | 10,200 |
| ActualThemeChanged of an element | debug | 99 | 99 | 522,304 | 10,600 |
| ActualThemeChanged of an element | release | 169 | 169 | 524,056 | 6,200 |
| Theme of the application | debug | 84 to 87 | 169 to 175 | 527,536 | 12,400 |
| Theme of the application | release | 125 | 251 | 467,871 | 7,500 |
| Honest: chain of 100 bindings | debug | 0 | 100 | 549,648 | |
| Honest: chain of 100 bindings | release | 0 | 100 | 324,720 | |
| Honest: 40 nested controls with a DataContext | debug | 0 | 1 | 3,824 | |
| Honest: 40 nested controls with a DataContext | release | 0 | 1 | 1,807 | |

- **The rule of the plan holds.** 512 KiB + 128 KiB + the largest step between two levels (6,976 bytes) + 128 KiB is about 775 KiB, below 1 MiB. No limit was changed.
- **The chain of 100 bindings is never stopped,** in debug and in release. In debug it uses 537 KiB, more than the first limit, which is for the app only. With the 128 KiB of hard room it is 665 KiB, below 1 MiB. `a_chain_of_a_hundred_bindings_fits_in_the_main_stack` checks it. By the measured step, a chain of about 119 bindings in debug and about 201 in release reaches the hard limit; the longer ones were not run.
- **Honest code of the app** in the suite is far below half of the limits.
- **The browser.** The engine has a stack of its own that addresses do not show. There only the levels count, 250 and 300. Plan 28-10 measures it and may set a lower number for wasm.

## Cost

`handler_cost`, ns for one call. Three programs ran in turn, 11 rounds, high priority, on one fixed core, while other builds used the PC.

| Case | Before the guard (6bbdd3b1), median (best) | Guard of 28-01 | Now | Now against before, median |
|------|------|------|------|------|
| event, one handler | 61.3 (60.3) | 72.4 (68.0) | 68.0 (66.5) | +6.7 ns, 11 % |
| `set_value`, one observer | 193.3 (185.4) | 220.8 (212.4) | 212.7 (202.1) | +19.4 ns, 10 % |
| `set_value`, no observer | 151.5 (145.9) | 158.8 (151.3) | 161.3 (152.1) | +9.8 ns, 6 % |

In an earlier comparison with 9 rounds the event was 12 % and the observed change 8 % slower. So an event is still a little above 10 %, and an observed change is at that line (10.0 % by the median). The case without an observer does not call the guard at all; its difference comes from the code around it or from noise.

What was tried: the three addresses instead of a number made of them, the decision at a limit in a function of its own, the normal way inlined, no write that changes nothing, separate arrays for the three addresses (no better, not kept). Without any call of `enter` the event took 64 ns in a run where the final guard took 70 and the program from before the guard 62. So about 6 ns are the guard itself.

## Size

| State | Bytes |
|-------|-------|
| BASE | 6,977,536 |
| After this plan | 6,983,168 (+5,632) |

`max_bytes` is 7,119,974 and did not change; 136,806 bytes are left.

## Checks

All ran on a3b0e8d1.

| Check | Result |
|-------|--------|
| `cargo test --workspace --no-fail-fast`, without the injection test | 6284 passed, 0 failed, 1 ignored (the documentation example in `control_template.rs`, as before) |
| `uno-theme-fluent` and `catalog` with `--features compiled` | 540 and 110 passed, 0 failed |
| Whole suite with `--nocapture --skip runaway_`, debug | 6251 passed, 0 failed, 0 lines `uno: handlers stopped` |
| The same with `--release` | 6249 passed, 0 failed, 0 lines |
| uno-props, uno-binding and uno-styling with `--release`, with the tests that force a stop | 387 passed, 0 failed |
| `app_faults` with `--release`, all tests | passed |
| `app_faults runaway_` | passed, with the line `uno: handlers stopped` |
| `cargo clippy --workspace --all-targets -- -D warnings`, also with `--target x86_64-unknown-linux-gnu` | exit 0 |
| `port-status --check` with the log, `stub-gate`, `core-purity`, `skia-gate` | exit 0 |
| `image-diff --all` | 83 pictures, 0 failed; one more was not rendered in this run, as at BASE |
| The 84 files in `target/golden-candidates` against those of BASE | all the same, byte for byte |
| `tools/wasm/build.ps1 -Mode Adapter` | `ADAPTER_SMOKE_OK groups=5`; the script prints this only after the program in Node said `ADAPTER_OK 5` |

`size-budget.toml`, `tests`, `Cargo.lock` and `visual_state_group.rs` are unchanged.

## Deviations from Plan

1. **[Rule 1]** `crates/uno-props/src/theming.rs` and `crates/uno-styling/src/framework_theming.rs` were not in the list. Without them a handler cannot ask for another theme, see above.
2. **[Instruction]** `crates/uno-element/src/tool_tip.rs` was changed here, because phase 14 is merged: its size, the theme of its owner and its state group, which phase 14 added. Its row in `listener_doors` is 1.
3. **[Rule 2]** `navigation_view.rs` (Click of an overflow item) and `transition_manager.rs` (TransitionCompleted) use the door of the port. The plan left them with the app, but a handler of the app can start both again from inside.
4. The tests of AppBar and SplitView compare the last event with IsOpen, not "opens again", because that is the real defect.
5. `application.rs` is in the commit of Task 1, because the theme test needs it.
6. The numbers of calls in the plan were out of date after the merge; all were counted again.
7. An event is 11 % slower, more than the 10 % of the plan. The orchestrator decided to go on with the figures.
8. The honest chain of bindings is above half of the limits. The orchestrator replaced that rule for listeners of the port.
9. `event_manager::add_handler_record` became the door of the port, and `add_app_handler_record` is the new one behind `UIElement::add_handler`. So the files that use the first needed no change.

## Findings

- **Three lists of callbacks do not pass the guard at all:** the invalidation of a `Layout` (measure and arrange), the rendering event of `composition_target`, and the one of uno-imaging. A handler of the app for MeasureInvalidated that invalidates again is not stopped. Nobody has reported it; it was not changed here.
- `Timeline.Completed` is put into a queue and raised after the tick, never from Begin or Stop. So the four listeners that stay with the door of the app cannot be part of a chain.
- The threat T-11-39 of milestone 1.0 is closed with this plan. The archived file stays as it is.

## For the plans that follow

- **28-05:** `raise_direct_event_to_framework` is ready. The test `event_inventory` finds the raising of events by the names of functions, so a new name must be added there.
- **28-07:** the helper of x:Bind (`bindable.rs`, `phase.rs` in uno-xamlc) still uses the door of the app. Its crate is not in `listener_doors`.
- **Phase 13:** after its merge `listener_doors` names every new listener with file and line, and says which function to use.
- **28-10:** measure the stack of the browser.

## Not checked

- macOS, Linux at run time, and a page in the browser with an endless chain.
- The injection test `synthetic_touch_and_pen_streams_arrive_as_input_events` was left out, because the desktop session is disconnected.
- `listener_doors` reads names, not types. A listener that gets in through a function pointer or a macro is not seen.

## Every caller

Files of `crates` are named without that folder; lines are those of a3b0e8d1. An empty reason means: a listener with which a control or a binding of the port works. "no guard" means a list of callbacks that the guard does not see. Event names are those of `uno_meta::tables` without `EVENT_`. Tests in `tests` and `examples` are left out. A script made the table. Where a call gets its event from a variable, it lists the events that are named nearby in the same function, so such a row can hold an event of the call beside it.

| Place | Event or property | Kind | Reason |
|---|---|---|---|
| apps/catalog/src/browser.rs:465 | BUTTONBASE_CLICK | App | code of an app |
| apps/catalog/src/generated/settings.rs:40 | BUTTONBASE_CLICK (2081) | App | code of an app |
| apps/catalog/src/generated/settings.rs:50 | BUTTONBASE_CLICK (2081) | App | code of an app |
| apps/catalog/src/generated/settings.rs:60 | BUTTONBASE_CLICK (2081) | App | code of an app |
| apps/catalog/src/generated/settings.rs:76 | BUTTONBASE_CLICK (2081) | App | code of an app |
| apps/catalog/src/generated/settings.rs:86 | BUTTONBASE_CLICK (2081) | App | code of an app |
| apps/catalog/src/generated/settings.rs:96 | BUTTONBASE_CLICK (2081) | App | code of an app |
| apps/catalog/src/settings.rs:164 | CHECKED | App | code of an app |
| apps/catalog/src/shell.rs:73 | NAVIGATIONVIEW_SELECTIONCHANGED | App | code of an app |
| apps/catalog/src/shell.rs:159 | BUTTONBASE_CLICK | App | code of an app |
| apps/hello/src/live.rs:192 | POINTER_PRESSED | App | code of an app |
| apps/hello/src/live.rs:193 | POINTER_RELEASED | App | code of an app |
| apps/hello/src/live.rs:194 | POINTER_MOVED | App | code of an app |
| apps/hello/src/live.rs:196 | POINTER_MOVED | App | code of an app |
| apps/hello/src/live.rs:255 | POINTER_PRESSED | App | code of an app |
| apps/hello/src/live.rs:272 | POINTER_PRESSED | App | code of an app |
| uno-anim/src/timeline.rs:804 | TIMELINE_COMPLETED | App | a public function, for the app |
| uno-binding/src/bindable_object.rs:150 | a property that the caller names | Framework |  |
| uno-binding/src/binding_expression.rs:297 | a property that the caller names | Framework |  |
| uno-binding/src/binding_expression.rs:311 | UIELEMENT_LOSTFOCUS | Framework |  |
| uno-binding/src/binding_expression.rs:438 | DataContext | Framework |  |
| uno-capi/src/exports.rs:1056 | a property that the caller names | App | the app behind the C interface |
| uno-capi/src/exports.rs:1533 | every event | App | the app behind the C interface |
| uno-capi/src/host_contract.rs:925 | UIELEMENT_POINTERPRESSED | App | a unit test, which stands for the app |
| uno-element/src/brush_paint.rs:365 | ANY_PROPERTY | Framework |  |
| uno-element/src/button.rs:236 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_KEYDOWN, UIELEMENT_KEYUP | Framework |  |
| uno-element/src/button.rs:390 | ICOMMAND_CANEXECUTECHANGED | Framework |  |
| uno-element/src/buttons/check_box.rs:68 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/buttons/radio_button.rs:93 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/buttons/toggle_switch.rs:140 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_KEYDOWN, UIELEMENT_KEYUP | Framework |  |
| uno-element/src/buttons/toggle_switch.rs:294 | THUMB_DRAGSTARTED, THUMB_DRAGDELTA, THUMB_DRAGCOMPLETED, UIELEMENT_TAPPED | Framework |  |
| uno-element/src/buttons/toggle_switch.rs:299 | SIZE_CHANGED | Framework |  |
| uno-element/src/commands/app_bar.rs:201 | LOADED, UNLOADED, SIZE_CHANGED, UIELEMENT_KEYDOWN, UIELEMENT_POINTERPRESSED | Framework |  |
| uno-element/src/commands/app_bar.rs:359 | SIZE_CHANGED | Framework |  |
| uno-element/src/commands/app_bar.rs:373 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/commands/app_bar.rs:415 | VISUALSTATEGROUP_CURRENTSTATECHANGED | Framework |  |
| uno-element/src/commands/app_bar_button.rs:91 | FLYOUTBASE_OPENED | Framework |  |
| uno-element/src/commands/app_bar_button.rs:99 | FLYOUTBASE_CLOSED | Framework |  |
| uno-element/src/commands/command_bar.rs:709 | SIZE_CHANGED | Framework |  |
| uno-element/src/commands/command_bar.rs:720 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/commands/command_bar.rs:1278 | UIELEMENT_POINTERPRESSED | Framework |  |
| uno-element/src/commands/command_bar.rs:1631 | every event of the bar | App | a public function, for the app |
| uno-element/src/commands/command_bar.rs:1738 | APPBAR_OPENING | App | a public function, for the app |
| uno-element/src/commands/command_bar.rs:1743 | APPBAR_OPENED | App | a public function, for the app |
| uno-element/src/commands/command_bar.rs:1748 | APPBAR_CLOSING | App | a public function, for the app |
| uno-element/src/commands/command_bar.rs:1753 | APPBAR_CLOSED | App | a public function, for the app |
| uno-element/src/commands/command_bar.rs:1763 | COMMANDBAR_DYNAMICOVERFLOWITEMSCHANGING | App | a public function, for the app |
| uno-element/src/dialogs/content_dialog.rs:678 | events of its parts | Framework |  |
| uno-element/src/dialogs/content_dialog.rs:1159 | POPUP_OPENED | Framework |  |
| uno-element/src/dialogs/content_dialog.rs:1167 | POPUP_CLOSED | Framework |  |
| uno-element/src/dialogs/content_dialog.rs:1899 | every event of the dialog | App | a public function, for the app |
| uno-element/src/dialogs/content_dialog.rs:1912 | every event of the dialog | App | a public function, for the app |
| uno-element/src/dropdowns/auto_suggest_box.rs:163 | TEXTBOX_TEXTCHANGED, UIELEMENT_KEYDOWN, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/dropdowns/auto_suggest_box.rs:348 | POPUP_CLOSED | Framework |  |
| uno-element/src/dropdowns/auto_suggest_box.rs:358 | LISTVIEWBASE_ITEMCLICK | Framework |  |
| uno-element/src/dropdowns/auto_suggest_box.rs:368 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/dropdowns/auto_suggest_box.rs:379 | FRAMEWORKELEMENT_LOADED | Framework |  |
| uno-element/src/dropdowns/auto_suggest_box.rs:872 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/dropdowns/combo_box.rs:264 | UIELEMENT_KEYDOWN, UIELEMENT_CHARACTERRECEIVED, UIELEMENT_POINTERENTERED, UIELEMENT_POINTERMOVED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_POINTERWHEELCHANGED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, SELECTOR_SELECTIONCHANGED, FRAMEWORKELEMENT_UNLOADED | Framework |  |
| uno-element/src/dropdowns/combo_box.rs:401 | POPUP_CLOSED | Framework |  |
| uno-element/src/dropdowns/combo_box.rs:482 | UIELEMENT_PREVIEWKEYDOWN, UIELEMENT_KEYDOWN, UIELEMENT_CHARACTERRECEIVED | Framework |  |
| uno-element/src/dropdowns/combo_box.rs:506 | UIELEMENT_PREVIEWKEYDOWN, UIELEMENT_KEYDOWN, UIELEMENT_CHARACTERRECEIVED, UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED | Framework |  |
| uno-element/src/event_manager.rs:131 | every event | Framework | the door of the port itself |
| uno-element/src/event_manager.rs:148 | every event | App | the door of the app itself |
| uno-element/src/flyout_base.rs:472 | FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/flyout_base.rs:1248 | FRAMEWORKELEMENT_ACTUALTHEMECHANGED | Framework |  |
| uno-element/src/flyout_base.rs:1511 | every event of the class | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1521 | FLYOUTBASE_OPENING | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1531 | FLYOUTBASE_OPENED | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1541 | FLYOUTBASE_CLOSING | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1551 | FLYOUTBASE_CLOSED | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1787 | FLYOUTBASE_OPENING | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1797 | FLYOUTBASE_OPENED | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1807 | FLYOUTBASE_CLOSING | App | a public function, for the app |
| uno-element/src/flyout_base.rs:1817 | FLYOUTBASE_CLOSED | App | a public function, for the app |
| uno-element/src/icons/animated_icon.rs:68 | LOADED | Framework |  |
| uno-element/src/icons/animated_icon.rs:76 | UNLOADED | Framework |  |
| uno-element/src/icons/animated_icon.rs:241 | ANIMATEDICON_STATE | Framework |  |
| uno-element/src/image_brush.rs:167 | the image is ready | no guard | a list of its own, which the guard does not see |
| uno-element/src/keyboard_accelerator.rs:205 | KEYBOARDACCELERATOR_INVOKED | App | a public function, for the app |
| uno-element/src/layout_controls/expander.rs:217 | SIZE_CHANGED | Framework |  |
| uno-element/src/layout_controls/expander.rs:306 | every event of the class | App | a public function, for the app |
| uno-element/src/layout_controls/expander.rs:316 | EXPANDER_EXPANDING | App | a public function, for the app |
| uno-element/src/layout_controls/expander.rs:326 | EXPANDER_COLLAPSED | App | a public function, for the app |
| uno-element/src/layout_controls/info_bar.rs:242 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/layout_controls/info_bar.rs:567 | every event of the class | App | a public function, for the app |
| uno-element/src/layout_controls/info_bar.rs:577 | INFOBAR_CLOSEBUTTONCLICK | App | a public function, for the app |
| uno-element/src/layout_controls/info_bar.rs:587 | INFOBAR_CLOSING | App | a public function, for the app |
| uno-element/src/layout_controls/info_bar.rs:597 | INFOBAR_CLOSED | App | a public function, for the app |
| uno-element/src/layout_controls/split_view.rs:253 | SIZE_CHANGED | Framework |  |
| uno-element/src/layout_controls/split_view.rs:262 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/layout_controls/split_view.rs:445 | UIELEMENT_POINTERRELEASED | Framework |  |
| uno-element/src/layout_controls/split_view.rs:502 | VISUALSTATEGROUP_CURRENTSTATECHANGED | Framework |  |
| uno-element/src/layout_controls/split_view.rs:867 | every event of the class | App | a public function, for the app |
| uno-element/src/layout_controls/split_view.rs:877 | SPLITVIEW_PANEOPENING | App | a public function, for the app |
| uno-element/src/layout_controls/split_view.rs:887 | SPLITVIEW_PANEOPENED | App | a public function, for the app |
| uno-element/src/layout_controls/split_view.rs:897 | SPLITVIEW_PANECLOSING | App | a public function, for the app |
| uno-element/src/layout_controls/split_view.rs:907 | SPLITVIEW_PANECLOSED | App | a public function, for the app |
| uno-element/src/layout_transition.rs:447 | TIMELINE_COMPLETED | App | comes from a tick, never from inside itself |
| uno-element/src/menu_flyout.rs:82 | FLYOUTBASE_OPENING | Framework |  |
| uno-element/src/menu_flyout.rs:90 | FLYOUTBASE_CLOSED | Framework |  |
| uno-element/src/menu_flyout_item.rs:238 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_KEYDOWN, UIELEMENT_KEYUP | Framework |  |
| uno-element/src/menu_flyout_item.rs:531 | ICOMMAND_CANEXECUTECHANGED | Framework |  |
| uno-element/src/menu_flyout_item.rs:1035 | MENUFLYOUTITEM_CLICK | App | a public function, for the app |
| uno-element/src/menu_flyout_presenter.rs:179 | UIELEMENT_KEYDOWN, UIELEMENT_GOTFOCUS, FRAMEWORKELEMENT_LOADED | Framework |  |
| uno-element/src/menu_flyout_sub_item.rs:133 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_KEYDOWN, UIELEMENT_KEYUP | Framework |  |
| uno-element/src/menu_flyout_sub_item.rs:171 | FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/navigation/navigation_view.rs:630 | UIELEMENT_PREVIEWKEYDOWN, UIELEMENT_KEYDOWN, FRAMEWORKELEMENT_LOADED | Framework |  |
| uno-element/src/navigation/navigation_view.rs:894 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/navigation/navigation_view.rs:907 | FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/navigation/navigation_view.rs:931 | FRAMEWORKELEMENT_SIZECHANGED, FRAMEWORKELEMENT_LOADED, ITEMSREPEATER_ELEMENTPREPARED, UIELEMENT_GETTINGFOCUS | Framework |  |
| uno-element/src/navigation/navigation_view.rs:1611 | MENUFLYOUTITEM_CLICK | Framework | a handler of the app can click the item again |
| uno-element/src/navigation/navigation_view.rs:3271 | LAYOUT_UPDATED | Framework |  |
| uno-element/src/navigation/navigation_view_item.rs:287 | pointer events of its presenter | Framework |  |
| uno-element/src/navigation/navigation_view_item.rs:310 | UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERENTERED, UIELEMENT_POINTERMOVED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERCANCELED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_KEYDOWN, UIELEMENT_GOTFOCUS | Framework |  |
| uno-element/src/page.rs:121 | FRAMEWORKELEMENT_LOADED | Framework |  |
| uno-element/src/range/progress_bar.rs:89 | SIZE_CHANGED | Framework |  |
| uno-element/src/range/progress_ring.rs:94 | SIZE_CHANGED | Framework |  |
| uno-element/src/range/progress_ring.rs:95 | LOADED | Framework |  |
| uno-element/src/range/slider.rs:263 | CONTROL_FOCUSENGAGED, CONTROL_FOCUSDISENGAGED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_KEYDOWN, UIELEMENT_PREVIEWKEYDOWN, UIELEMENT_PREVIEWKEYUP, UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED | Framework |  |
| uno-element/src/range/slider.rs:357 | THUMB_DRAGSTARTED, THUMB_DRAGDELTA, THUMB_DRAGCOMPLETED, SIZE_CHANGED and the pointer events of the container | Framework |  |
| uno-element/src/repeater/item_collection_transition_provider.rs:371 | rendering | no guard | a list of its own, which the guard does not see |
| uno-element/src/repeater/item_collection_transition_provider.rs:469 | ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED | App | a public function, for the app |
| uno-element/src/repeater/items_repeater.rs:325 | LAYOUT_UPDATED | Framework |  |
| uno-element/src/repeater/items_repeater.rs:614 | measure_invalidated | no guard | a list of its own, which the guard does not see |
| uno-element/src/repeater/items_repeater.rs:619 | arrange_invalidated | no guard | a list of its own, which the guard does not see |
| uno-element/src/repeater/items_repeater_scroll_host.rs:370 | SCROLLVIEWER_VIEWCHANGED | Framework |  |
| uno-element/src/repeater/items_repeater_scroll_host.rs:378 | FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/repeater/lined_flow_layout.rs:4566 | LINEDFLOWLAYOUT_ITEMSINFOREQUESTED | App | a public function, for the app |
| uno-element/src/repeater/lined_flow_layout.rs:4598 | LINEDFLOWLAYOUT_ITEMSUNLOCKED | App | a public function, for the app |
| uno-element/src/repeater/recycling_element_factory.rs:271 | RECYCLINGELEMENTFACTORY_SELECTTEMPLATEKEY | App | a public function, for the app |
| uno-element/src/repeater/transition_manager.rs:67 | ITEMCOLLECTIONTRANSITIONPROVIDER_TRANSITIONCOMPLETED | Framework | a handler of the app can complete another transition |
| uno-element/src/repeater/view_manager.rs:729 | UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS | Framework |  |
| uno-element/src/repeater/viewport_manager_with_platform_features.rs:288 | LAYOUT_UPDATED | Framework |  |
| uno-element/src/repeater/viewport_manager_with_platform_features.rs:337 | EFFECTIVE_VIEWPORT_CHANGED | Framework |  |
| uno-element/src/repeater/viewport_manager_with_platform_features.rs:645 | rendering | no guard | a list of its own, which the guard does not see |
| uno-element/src/sample_edit.rs:310 | UIELEMENT_CHARACTERRECEIVED | App | a sample that stands for an app |
| uno-element/src/sample_edit.rs:318 | UIELEMENT_KEYDOWN | App | a sample that stands for an app |
| uno-element/src/scrolling/repeat_button.rs:127 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_KEYDOWN, UIELEMENT_KEYUP | Framework |  |
| uno-element/src/scrolling/scroll_bar.rs:204 | SIZE_CHANGED | Framework |  |
| uno-element/src/scrolling/scroll_bar.rs:214 | SIZE_CHANGED, UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_TAPPED, UIELEMENT_DOUBLETAPPED | Framework |  |
| uno-element/src/scrolling/scroll_bar.rs:354 | events of its thumbs and buttons | Framework |  |
| uno-element/src/scrolling/scroll_content_presenter_managed.rs:519 | rendering | no guard | a list of its own, which the guard does not see |
| uno-element/src/scrolling/scroll_content_presenter_managed.rs:674 | rendering | no guard | a list of its own, which the guard does not see |
| uno-element/src/scrolling/scroll_content_presenter_managed.rs:767 | rendering | no guard | a list of its own, which the guard does not see |
| uno-element/src/scrolling/scroll_viewer.rs:233 | UIELEMENT_POINTERWHEELCHANGED | Framework |  |
| uno-element/src/scrolling/scroll_viewer.rs:241 | FRAMEWORKELEMENT_UNLOADED | Framework |  |
| uno-element/src/scrolling/scroll_viewer.rs:242 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/scrolling/scroll_viewer.rs:249 | UIELEMENT_POINTERWHEELCHANGED, FRAMEWORKELEMENT_UNLOADED, UIELEMENT_KEYDOWN, UIELEMENT_POINTERMOVED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED | Framework |  |
| uno-element/src/scrolling/scroll_viewer.rs:251 | UIELEMENT_POINTERPRESSED | Framework |  |
| uno-element/src/scrolling/scroll_viewer.rs:259 | UIELEMENT_POINTERRELEASED | Framework |  |
| uno-element/src/scrolling/scroll_viewer.rs:298 | FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/scrolling/scroll_viewer.rs:597 | SCROLLBAR_SCROLL | Framework |  |
| uno-element/src/scrolling/thumb.rs:167 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERMOVED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_POINTERCANCELED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS | Framework |  |
| uno-element/src/selectors/flip_view.rs:224 | UIELEMENT_POINTERWHEELCHANGED, UIELEMENT_POINTERENTERED, UIELEMENT_POINTERMOVED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS | Framework |  |
| uno-element/src/selectors/flip_view.rs:414 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/selectors/flip_view.rs:415 | UIELEMENT_POINTERENTERED | Framework |  |
| uno-element/src/selectors/flip_view.rs:416 | UIELEMENT_POINTEREXITED | Framework |  |
| uno-element/src/selectors/flip_view.rs:466 | FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/selectors/flip_view.rs:467 | SCROLLVIEWER_VIEWCHANGED | Framework |  |
| uno-element/src/selectors/flip_view_item.rs:69 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/selectors/flip_view_item.rs:77 | UIELEMENT_POINTERRELEASED | Framework |  |
| uno-element/src/selectors/list_box.rs:92 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/selectors/list_box.rs:100 | UIELEMENT_GETTINGFOCUS | Framework |  |
| uno-element/src/selectors/list_view_base.rs:130 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/selectors/list_view_base.rs:138 | UIELEMENT_GETTINGFOCUS | Framework |  |
| uno-element/src/selectors/list_view_base_header_item.rs:115 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS | Framework |  |
| uno-element/src/selectors/selector_item.rs:108 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS | Framework |  |
| uno-element/src/tabs/tab_view.rs:341 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/tabs/tab_view.rs:496 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/tabs/tab_view.rs:507 | UIELEMENT_POINTERENTERED | Framework |  |
| uno-element/src/tabs/tab_view.rs:515 | UIELEMENT_POINTEREXITED | Framework |  |
| uno-element/src/tabs/tab_view_item.rs:195 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/tabs/tab_view_item.rs:254 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/tabs/tab_view_list_view.rs:123 | UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERMOVED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCANCELED, UIELEMENT_POINTERCAPTURELOST | Framework |  |
| uno-element/src/text_editing/hyperlink.rs:79 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/text_editing/mod.rs:188 | UIELEMENT_POINTERCANCELED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_POINTERMOVED, UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_TAPPED, UNLOADED | Framework |  |
| uno-element/src/text_editing/number_box.rs:299 | UIELEMENT_GOTFOCUS | Framework |  |
| uno-element/src/text_editing/number_box.rs:300 | UIELEMENT_LOSTFOCUS | Framework |  |
| uno-element/src/text_editing/number_box.rs:340 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/text_editing/number_box.rs:347 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/text_editing/number_box.rs:348 | UIELEMENT_KEYUP | Framework |  |
| uno-element/src/text_editing/password_box.rs:448 | UIELEMENT_KEYDOWN, UIELEMENT_CHARACTERRECEIVED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_PROCESSKEYBOARDACCELERATORS | Framework |  |
| uno-element/src/text_editing/password_box.rs:738 | UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERCANCELED, UIELEMENT_POINTERCAPTURELOST | Framework |  |
| uno-element/src/text_editing/text_box.rs:810 | UIELEMENT_KEYDOWN, UIELEMENT_CHARACTERRECEIVED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_PROCESSKEYBOARDACCELERATORS, FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/text_editing/text_box.rs:1354 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/text_editing/text_command_bar_flyout.rs:158 | FLYOUTBASE_OPENING, FLYOUTBASE_OPENED | Framework |  |
| uno-element/src/text_editing/text_command_bar_flyout.rs:429 | UIELEMENT_KEYDOWN | Framework |  |
| uno-element/src/text_editing/text_command_bar_flyout.rs:477 | BUTTONBASE_CLICK | Framework |  |
| uno-element/src/text_editing/text_command_bar_flyout.rs:599 | TOGGLEBUTTON_CHECKED, TOGGLEBUTTON_UNCHECKED, BUTTONBASE_CLICK | Framework |  |
| uno-element/src/text_editing/text_command_bar_flyout.rs:748 | FLYOUTBASE_CLOSED | Framework |  |
| uno-element/src/text_editing/text_selection.rs:310 | UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERMOVED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_TAPPED, UIELEMENT_DOUBLETAPPED, UIELEMENT_KEYDOWN, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UNLOADED | Framework |  |
| uno-element/src/text_editing/text_selection.rs:708 | UIELEMENT_POINTERPRESSED, UIELEMENT_POINTERMOVED, UIELEMENT_POINTERRELEASED, UIELEMENT_POINTERCANCELED, UIELEMENT_POINTERCAPTURELOST | Framework |  |
| uno-element/src/text_editing/text_selection.rs:777 | LAYOUT_UPDATED | Framework |  |
| uno-element/src/tool_tip.rs:213 | FRAMEWORKELEMENT_SIZECHANGED | Framework |  |
| uno-element/src/tool_tip.rs:283 | VISUALSTATEGROUP_CURRENTSTATECHANGED | Framework |  |
| uno-element/src/tool_tip.rs:292 | TIMELINE_COMPLETED | App | comes from a tick, never from inside itself |
| uno-element/src/tool_tip.rs:716 | FRAMEWORKELEMENT_ACTUALTHEMECHANGED | Framework |  |
| uno-element/src/tool_tip.rs:1492 | every event of the class | App | a public function, for the app |
| uno-element/src/tool_tip.rs:1502 | TOOLTIP_OPENED | App | a public function, for the app |
| uno-element/src/tool_tip.rs:1512 | TOOLTIP_CLOSED | App | a public function, for the app |
| uno-element/src/tool_tip.rs:1627 | TOOLTIP_OPENED | App | a public function, for the app |
| uno-element/src/tool_tip.rs:1637 | TOOLTIP_CLOSED | App | a public function, for the app |
| uno-element/src/tool_tip_service.rs:728 | UIELEMENT_POINTERMOVED | Framework |  |
| uno-element/src/tool_tip_service.rs:842 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_POINTERCANCELED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS | Framework |  |
| uno-element/src/tool_tip_service.rs:850 | UIELEMENT_POINTERENTERED, UIELEMENT_POINTEREXITED, UIELEMENT_POINTERCAPTURELOST, UIELEMENT_POINTERCANCELED, UIELEMENT_GOTFOCUS, UIELEMENT_LOSTFOCUS, UIELEMENT_VISIBILITY, CONTROL_ISENABLED | Framework |  |
| uno-element/src/transition_target.rs:168 | TIMELINE_COMPLETED | App | comes from a tick, never from inside itself |
| uno-element/src/ui_element.rs:417 | every event | App | the door of the app itself |
| uno-element/src/ui_element.rs:432 | every event | Framework | the door of the port itself |
| uno-element/src/virtualization/modern_collection_base_panel_window_management.rs:327 | EFFECTIVE_VIEWPORT_CHANGED | Framework |  |
| uno-element/src/visual_state_group.rs:276 | VISUALSTATEGROUP_CURRENTSTATECHANGING | App | a public function, for the app |
| uno-element/src/visual_state_group.rs:293 | VISUALSTATEGROUP_CURRENTSTATECHANGED | App | a public function, for the app |
| uno-element/src/visual_state_manager.rs:417 | TIMELINE_COMPLETED | App | comes from a tick, never from inside itself |
| uno-element/src/window.rs:312 | every event of the class | App | a public function, for the app |
| uno-element/src/window.rs:322 | WINDOW_ACTIVATED | App | a public function, for the app |
| uno-element/src/window.rs:332 | WINDOW_CLOSED | App | a public function, for the app |
| uno-element/src/window.rs:342 | WINDOW_SIZECHANGED | App | a public function, for the app |
| uno-element/src/window.rs:352 | WINDOW_VISIBILITYCHANGED | App | a public function, for the app |
| uno-host-wasm/src/lib.rs:1241 | LOADING | App | a unit test, which stands for the app |
| uno-host-wasm/src/lib.rs:1242 | LOADED | App | a unit test, which stands for the app |
| uno-host-wasm/src/lib.rs:1265 | LOADED | App | a unit test, which stands for the app |
| uno-host-wasm/src/lib.rs:1488 | rendering | no guard | a unit test, which stands for the app |
| uno-host-wasm/src/lib.rs:1543 | TIMELINE_COMPLETED | App | a unit test |
| uno-host-win32/src/host.rs:1333 | closed | App | a unit test, which stands for the app |
| uno-props/src/property_system.rs:1077 | a property that the caller names | App | a unit test |
| uno-props/src/property_system.rs:1115 | a property that the caller names | App | a unit test |
| uno-styling/src/application.rs:143 | APPLICATION_REQUESTEDTHEME | Framework |  |
| uno-xamlc/src/bind/bindable.rs:370 | a property that the caller names | App | the helper of x:Bind; plan 28-07 judges it |
| uno-xamlc/src/bind/bindable.rs:444 | events that say that a target changed | App | the helper of x:Bind; plan 28-07 judges it |
| uno-xamlc/src/bind/phase.rs:206 | DataContext | App | the helper of x:Bind; plan 28-07 judges it |
| uno-xamlc/src/emit/events.rs:190 | every event | App | code for an app |
| uno-xamlc/src/emit/page.rs:102 | LOADING | App | code for an app |

## Self-Check: PASSED

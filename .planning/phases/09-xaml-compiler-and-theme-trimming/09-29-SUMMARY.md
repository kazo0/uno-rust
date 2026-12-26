---
phase: 09-xaml-compiler-and-theme-trimming
plan: "29"
subsystem: xaml-compiler
tags: [xamlc, events, deferred-errors, xbind, lostfocus, tracking]
requires:
  - phase: "09-28"
    provides: Events connect before properties, helpers::set reports, the leave write of x:Bind
  - phase: "09-27"
    provides: add_item and append report, run-time resource failures have a position
provides:
  - No step of a compiled page that app code can make fail panics; it is recorded and the page goes on
  - An element that is no VisualStateGroup in VisualStateGroups is a positioned build error
  - An opted-out page that does not load is empty, with the loader's error on record
  - An x:Bind edit is written once when its target is moved within one dispatcher pass
affects: ["10"]
actuals:
  tokens: 1622782   # whole diff; 18161 without generated files
  tasks: 2
  commits: 6   # with the first commit of this summary
  plan_head_before: 039d199cb4cae6c2d642240977208d434485a990
  plan_head_after: 0e10fbd558760ebc5f42f1a5a3b929de798cfacc
tech-stack:
  added: []
  patterns:
    - One cold reporting function (`report` / `refused` in helpers.rs.in) behind every generated step that can be refused
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/events/LateSteps.xaml
    - crates/uno-xamlc/tests/fixtures/events/LateSteps.xaml.rs
    - crates/uno-xamlc/tests/fixtures/events/DuplicateName.xaml
    - crates/uno-xamlc/tests/fixtures/build_modes/BrokenOptOut.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/RetryPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/RetryPage.xaml.rs
  modified:
    - crates/uno-xamlc/src/emit/helpers.rs.in
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/templates.rs
    - crates/uno-xamlc/src/emit/deferred.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/src/emit/markup.rs
    - crates/uno-xamlc/src/theme/mod.rs
    - crates/uno-xamlc/src/coverage.rs
    - crates/uno-xamlc/src/bind/bindable.rs
    - crates/uno-xamlc/src/bind/mod.rs
    - crates/uno-xamlc/src/bind/phase.rs
    - crates/uno-xamlc/src/bind/validate.rs
    - tracking/deviations/09-11-compiler-constructs.md
    - tracking/deviations/09-26-binding-lost-focus.md
    - .planning/phases/09-xaml-compiler-and-theme-trimming/deferred-items.md
key-decisions:
  - A refused step has no position, as the refused literal of 09-28. A repeated x:Name in a template has one, because that call already carries it.
  - The LostFocus after a leave is skipped only if the write during the leave reached the source and the target has not changed since. Every other case still writes.
requirements-completed: []
coverage:
  - id: D1
    description: Steps that a handler can make fail while a page is built are recorded, and the page goes on
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_handler_that_builds_its_own_template_again_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_timeline_that_a_handler_takes_away_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_style_that_a_handler_uses_too_early_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_setter_that_a_handler_uses_too_early_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_name_that_a_handler_takes_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_name_that_a_handler_takes_in_an_inline_control_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_component_that_a_handler_replaces_is_reported"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/events.rs#a_repeated_name_in_a_template_is_reported_as_in_the_loader"
        status: pass
    human_judgment: false
  - id: D2
    description: A non-group in VisualStateGroups fails the build, an opted-out page that does not load is empty and reported
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/build_modes.rs#an_element_that_is_no_visual_state_group_fails_the_build"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/build_modes.rs#an_opted_out_page_that_fails_to_load_is_empty_and_reported"
        status: pass
    human_judgment: false
  - id: D3
    description: A moved x:Bind target writes its edit once, and no edit is lost
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#a_target_that_moves_in_one_dispatcher_pass_writes_its_edit_once"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#a_leave_that_cannot_write_leaves_the_edit_to_the_lost_focus"
        status: pass
    human_judgment: false
duration: 28 min
completed: 2026-12-26
status: complete
---

# Phase 9 Plan 29: Last Panics While a Page Is Built Summary

**A handler that runs while a compiled page is built can no longer panic it: every step it can make fail is recorded and the page goes on. An x:Bind edit is written once when its target moves.**

## Implementation

**Task 1, refused steps**
- `report` in `emit/helpers.rs.in` takes a result, the object and the step, and records `cannot {step} '{type}': {reason}` through `uno_xaml::report_deferred_error`. All callers share it.
- It covers names, template names, timelines, visual state groups, items, the target type of a Style, and the property, target and value of a Setter, theme and merged dictionaries.
- The compiler rejects an element in `VisualStateGroups` that is no VisualStateGroup, at the position of the property.
- An opted-out page that does not load stays empty. The record has the loader's position.

**Task 2, one write per edit**
- `Dispatch::written` is set when the write during the leave succeeded. A change of the target property or a new focus clears it. `lost_focus` writes nothing if it is set.
- The generated write functions now return whether the source got the value. Without that, a converter that refuses during the leave would lose the edit.

## Test-first record

Each test ran alone against the old compiler.

| Test | Failure before the change |
|---|---|
| `a_handler_that_builds_its_own_template_again_is_reported` | panic, `template name: DuplicateName("Label")` |
| `a_timeline_that_a_handler_takes_away_is_reported` | panic, `compiled timeline: InvalidArgument` |
| `a_style_that_a_handler_uses_too_early_is_reported` | panic, `style target: Sealed` |
| `a_setter_that_a_handler_uses_too_early_is_reported` | panic, `setter property: Sealed` |
| `a_name_that_a_handler_takes_is_reported` | panic, `compiled name: DuplicateName("After")` |
| `a_name_that_a_handler_takes_in_an_inline_control_is_reported` | panic, `inline name: DuplicateName("Inside")` |
| `a_component_that_a_handler_replaces_is_reported` | panic, `compiled UserControl` |
| `a_repeated_name_in_a_template_is_reported_as_in_the_loader` | panic, `template name: DuplicateName("Twice")` |
| `an_element_that_is_no_visual_state_group_fails_the_build` | the build succeeded |
| `an_opted_out_page_that_fails_to_load_is_empty_and_reported` | panic, `opted-out XAML: MarkupExtension` at 7:17 `NoSuchBrush` |
| `a_target_that_moves_in_one_dispatcher_pass_writes_its_edit_once` | `["typed", "typed"]` instead of `["typed"]` |

Green from the start, as guards: `a_page_that_no_handler_changes_records_nothing`, `an_edit_after_a_target_came_back_is_written_by_its_lost_focus`, `an_edit_and_a_move_inside_the_setter_are_written_by_the_lost_focus`, `the_lost_focus_of_an_element_inside_the_target_writes`, `a_leave_that_cannot_write_leaves_the_edit_to_the_lost_focus`. The second and the last fail if the line they guard is taken out; I ran both.

## Existing tests changed

No existing test or expectation changed. The fixture `EventControl.xaml.rs` got a `set_note` function, `fixtures/events/mod.rs` a `mod` line.

## Remaining panicking calls in generated code

A search of `apps/catalog/src/generated`, `uno-theme-fluent/src/compiled` and `uno-xamlc/tests/generated`, with the helpers, finds these and no `panic!` or `unreachable!`. The reasons come from reading the code.

| Calls | Why a handler cannot reach them |
|---|---|
| "compiled brush", "compiled geometry", "compiled spline", "compiled URI", "compiled path", "compiled UTF-8" and the `unwrap` on the string pool | Fixed text. The build has parsed it with the same function, or wrote it itself. |
| "binding argument", "literal argument" | Properties of a Binding that the line before created. Nobody else has it, and the build has checked the literals. |
| "inline text" | The same for a new Run. |
| "compiled type", "compiled class", "compiled component", "registered component", "registered property", "binding property" | Look up or create a type that the generated code has registered. No type is ever unregistered. |
| "component type", "app type", "app base", "app property", "app extension" | Registration, once per thread. The build registers the same names, so a repeated one stops the build. Not covered: an app that registers one of these names by hand before it calls the generated code. |
| "binding owner", "template link", "entry owner", "compiled entry", "template handlers", "deferred context", "deferred recipe", "deferred handlers" | Downcasts of contexts that the compiler writes on both sides and that app code never gets. |
| "observer overflow" | More than 2^64 subscriptions. |
| `assert!(add_theme_dictionary_lazy(…))` | False only if the object is no ResourceDictionary (`set_theme_slot`; a key that exists is replaced), and the compiler creates it. |
| Borrows of the generated `RefCell`s | Released before a callback runs. For the app's own borrow, see Open items. |

The `expect` calls in the emitter itself run at build time and are not in this list.

## Commits

1. `4cadd64e` test: app handlers can panic a page while it is built
2. `3a7fdb39` fix: report every generated step that app code can make fail (Task 1)
3. `b7704c5e` test: a moved x:Bind target writes the same edit twice
4. `3e141401` fix: write an edit once when an x:Bind target moves (Task 2, with the records)
5. `0e10fbd5` fix: do not assert that a theme expression is still attached (Task 1, found in the last review)

## Deviations from Plan

- **[Rule 1] More steps of the same class.** Not named in the plan and fixed the same way: `compiled name`, `compiled UserControl` (a handler replaces the component of a control), the arguments of a custom markup extension, an extension without a ProvideValue function, and the panic for a theme Binding. Only the first two have tests of their own.
- **More files than the plan lists.** `emit/deferred.rs`, `emit/markup.rs`, `theme/mod.rs`, `bind/mod.rs`, `bind/phase.rs` and `bind/validate.rs`. The first three hold calls of the same class; the last three because the write functions return a result.
- **The `"theme expression"` assert is deleted.** Attaching a theme expression detaches the one before it. If a handler had put a Binding there, that calls the `unsubscribe` of its source, which can be app code and can clear the property. Found by reading, no test. The page did not need the check.
- **`lost_focus` has its own flag.** The plan writes only if the owed mark is set. That mark can be missing although an edit is there, for example when an inner write was skipped because the setter was still running, or when the write during the leave failed. So every LostFocus still writes, except the one after a leave that has written.
- **A sealed Setter gives more than one record,** one for each part that the page sets.
- The GSD check for RED evidence does not read the output of cargo test, so the table above is the record.

## Open items

- **The app's own borrow.** A page keeps the app's state in `self.code`. If app code holds `self.code.borrow_mut()` while it raises a change, the generated getter panics on the second borrow. That is a misuse in the app and needs a decision about the API, so it is reported and not changed. Read, not run.
- **A skipped repeat.** If the focus was on an element inside the target, the target moves, and the focus returns to that element, the next LostFocus without a new edit writes nothing. WinUI writes the same value again. Recorded in 09-26.
- **Three known gaps** now have entries in `deferred-items.md`: `ElementName` of a named resource in the loader (case e), NumberBox text that is lost on leaving, and two extra template parts in a compiled left-pane NavigationView.
- **Theme size.** The generated theme code changed. `baseline/theme-size-09.json` was not measured again, because `baseline/` is off limits here. `size-report --check` was not run.

## Verification

| Check | Result |
|---|---|
| `cargo xtask xaml-gen`, `xaml-check` | exit 0, no drift |
| `cargo test -p uno-xamlc -p uno-theme-fluent -p uno-xaml --no-fail-fast` | exit 0: 734 passed |
| `cargo test -p catalog --features compiled --no-fail-fast` | exit 0: 84 passed |
| `cargo test -p uno-theme-fluent --features compiled --no-fail-fast` | exit 0: 185 passed |
| `cargo test -p uno-xamlc --features whole-theme --test theme_units` | exit 0: 24 passed |
| `cargo test -p catalog --features whole-theme --test compiled_reachability` | exit 0: 6 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `stub-gate` | exit 0 |
| `git diff --stat` of the plan on lock file, manifests, goldens, policies, budget and baseline | empty |
| The plan's `grep` for the removed `expect` calls | no match |

**Not run here:** the full workspace suite and `port-status`, as instructed.

XAML-05 and BIND-03 are left out of `requirements-completed`, because the orchestrator owns the state files.

No new threat surface. No stubs. T-9-65 and T-9-67 are mitigated, no package was added.

## Self-Check: PASSED

---
phase: 09-xaml-compiler-and-theme-trimming
plan: "22"
subsystem: xamlc
tags: [xaml, x-bind, loading, converters, diagnostics, tracking]
requires:
  - phase: "09-24"
    provides: Loading runs before Loaded, the template and the first layout on every host
  - phase: "09-18"
    provides: FrameworkElement::LOADING raised from the first live measure
  - phase: "09-12"
    provides: x:Bind modes, triggers, converters and BindBack
provides:
  - Compiled pages evaluate x:Bind once, on the first Loading
  - update_bindings() on every page with x:Bind, and stop_tracking() on every page with a tracked binding
  - A BindingConvertFailed record with key and XAML position for a broken x:Bind converter
affects: ["09-23"]
actuals:
  tokens: 55418
  tasks: 3
  commits: 7
  plan_head_before: 07eb263f152b474ce8f03df3c57b921adcd21a23
  plan_head_after: e3c4d5f2fe0942c1b0c4fd76d4457d521fc8285d
tech-stack:
  added: []
  patterns: [one generated update_bindings function shared by Loading and by the app]
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/xbind/LoadingPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/LoadingChild.xaml
    - crates/uno-xamlc/tests/fixtures/xbind/ConverterPage.xaml
    - crates/uno-xamlc/tests/fixtures/xbind_templates/ConverterTemplate.xaml
    - crates/uno-xamlc/tests/fixtures/xbind_templates/TextBox_XBind_TwoWay_Null_ViewModel.xaml
    - crates/uno-xamlc/tests/fixtures/xbind_templates/When_TwoWay_Text_Binding.xaml
  modified:
    - crates/uno-xamlc/src/bind/mod.rs
    - crates/uno-xamlc/src/bind/bindable.rs
    - crates/uno-xamlc/src/bind/validate.rs
    - crates/uno-xamlc/src/emit/page.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/events.rs
    - crates/uno-xamlc/src/emit/deferred.rs
    - crates/uno-xamlc/tests/xbind.rs
    - crates/uno-xamlc/tests/xbind_templates.rs
    - crates/uno-xamlc/tests/ported_xbind.rs
    - crates/uno-xamlc/tests/parity.rs
    - crates/uno-xamlc/tests/diagnostics.rs
    - tracking/deviations/09-11-compiler-constructs.md
    - tracking/deviations/09-12-xbind-modes.md
key-decisions:
  - Follow WinUI, not Uno. A page is not evaluated again when it re-enters the tree, and Unloaded does not stop tracking.
  - Observe a source when its binding is evaluated, so the first subscription and the one after stop_tracking share one path.
  - Leave When_TwoWay_Text_Binding as n/a, because {Binding} has no LostFocus trigger in uno-binding.
requirements-completed: []
coverage:
  - id: D1
    description: x:Bind is evaluated once on the first Loading, after app state is set and before app handlers added in code
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#tracer_state_set_after_navigation_reaches_a_one_time_target"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#bindings_initialise_before_app_handlers_and_a_parent_before_its_child"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#a_page_that_re_enters_the_tree_keeps_one_time_values_and_tracking"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#nothing_moves_between_source_and_target_before_loading"
        status: pass
    human_judgment: false
  - id: D2
    description: update_bindings and stop_tracking
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#update_bindings_before_loading_initialises_the_page"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#stop_tracking_ends_both_directions_until_the_next_initialisation"
        status: pass
    human_judgment: false
  - id: D3
    description: A broken converter is recorded with its key and position, on pages and in templates (WR-08)
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#a_broken_converter_is_recorded_with_its_key_and_position"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind_templates.rs#a_broken_converter_is_recorded_with_its_key_and_position"
        status: pass
    human_judgment: false
  - id: D4
    description: The three stale tracker rows are ported or name their real blocker
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/ported_xbind.rs#when_xbind_two_way_property_changed_view_model_nulled"
        status: pass
    human_judgment: true
    rationale: "When_TwoWay_Text_Binding could not be ported in full. The owner decides when {Binding} gets a LostFocus trigger."
duration: 32 min
completed: 2026-12-25
status: complete
---

# Phase 9 Plan 22: x:Bind on Loading Summary

**Compiled pages now evaluate x:Bind on their first `Loading`, as WinUI does, so state that an app sets after navigation reaches OneTime targets. Pages also get `update_bindings()` and `stop_tracking()`, and a broken converter is recorded with its key and position.**

## Open: `{Binding}` has no LostFocus trigger

`When_TwoWay_Text_Binding` is not ported. Four of its six data rows pass. The other two, `{Binding}` with `Default` and with `LostFocus`, fail at the same step:

| Step | Expected sets | Actual sets |
|---|---|---|
| Change the text while the TextBox has focus | 1 | 2 |

- **Cause:** uno-binding treats `Default` and `LostFocus` as `PropertyChanged` (`binding_expression.rs`, `connect_to_target`). Its comments still wait for Phase 5 focus, which has shipped.
- **Effect on apps:** a two-way `{Binding}` on `TextBox.Text` writes to the source on every text change. x:Bind is correct. BIND-01, which lists `UpdateSourceTrigger`, is marked complete.
- **Why it is not fixed here:** WinUI's version asks the focus manager (BindingExpression_Partial.cpp:355-373, 1567-1622). uno-binding cannot see the focus manager, so this needs its own design.
- **State now:** the tracker row is `n/a:` and names this gap. The four working rows run as `two_way_text_binding_without_the_binding_lost_focus_rows`.

This needs a decision or a follow-up plan.

## Implementation

- **Evaluation:** `update_bindings()` evaluates every binding in XAML order and sets the initialised flag last. A generated `Loading` handler calls it only while the flag is clear (CSharpPagePass2.tt:300, 870-886, 990).
- **Write-back:** a two-way write returns early until the page is initialised (1400-1428).
- **`stop_tracking()`:** it releases the sources and clears the flag (888-895). The next `Loading` or `update_bindings()` starts again. Only pages with a tracked binding have it.
- **Converters:** a missing key, a resource of another type, a converter error and a result of the wrong type each record one `BindingConvertFailed`. The record names the key and the position of `Converter=`. As with other diagnostics, it is kept only in strict mode.
- **Deferred subtrees:** x:Bind inside one still fails to compile. The error now gives that reason; before, it asked for a Page or UserControl.
- **Reserved names:** a code-behind method or x:Name that collides with a generated name is a positioned error.
- **`x:DefaultBindMode`:** it already failed with a position. A test and a matrix row now record that.

## Test-first record

| Test | Failure before the change |
|---|---|
| `tracer_state_set_after_navigation_reaches_a_one_time_target` | the target showed "Welcome", not "late" |
| `a_broken_converter_is_recorded_with_its_key_and_position`, page and template | nothing was recorded |
| `x_bind_in_a_deferred_subtree_is_refused_with_the_reason` | the old message, "x:Bind requires a Page or UserControl" |

- WR-08 is real for the missing key, the wrong resource type and the converter error.
- `default_bind_mode_is_refused` passed before any change.
- The other new timing tests, the `stop_tracking` test and the wrong-result-type case were written together with the code. They were not run against the old code.
- After the emitter change, one full uno-xamlc run failed 13 tests, all because they read bound values without a layout.

## Existing tests changed

All of them read bound values before any layout. WinUI has no values at that point (CSharpPagePass2.tt:300, 990). No assertion changed.

| File | Change | Tests |
|---|---|---|
| `xbind.rs` | lays the page out first | `tracer_xbind_onetime_and_bad_path`, `tracer_oneway_and_binding_share_notifications`, `intermediate_replacement_detaches_old_step_and_distinguishes_null`, `bound_load_replaces_the_same_slot_and_releases_old_names_and_handlers`, `bound_load_releases_a_plain_name_while_the_old_element_is_held` |
| `xbind.rs` | calls `update_bindings()` | `function_tracks_all_argument_roots_only_in_one_way`, `element_write_back_and_nested_field_replacement` |
| `xbind.rs` | calls `update_bindings()` in the `live_page()` helper | `two_way_routes_only_the_selected_trigger`, `bind_back_calls_method_without_echo`, `converter_in_both_directions_and_unset_fallback`, `source_change_during_target_callback_reapplies_latest_value`, `unsubscribe_during_notification_skips_released_context` |
| `parity.rs` | calls `update_bindings()` | `x_bind_calls_compile_with_theme_selection_on` |
| `ported_xbind.rs` | calls `update_bindings()`, as upstream `ApplyXBind` does | `when_two_way_and_convert_back_normal_x_bind` |

`xbind_templates.rs` also declares the code-behind of the two new pages, because it shares their generated module.

## Tracker rows

| Row | Now |
|---|---|
| `When_XBind_TwoWay_PropertyChanged_ViewModel_Nulled` | ported |
| `When_TwoWay_Text_Binding` | `n/a:`, `{Binding}` has no LostFocus trigger |
| `When_CommandBarFlyout_Compiled_Opens_First_Time_Label_Should_Not_Flash_Wrong_Theme` | `n/a:`, CommandBarFlyoutCommandBar has no class in uno-element, so no command label is drawn |

The copied null view model page has one change. Its path casts the view model, because the compiler accepts a nullable object field only as an untyped object.

## Commits

1. `60e175ba` test: state set after navigation must reach a OneTime target
2. `baa4048a` feat: initialise x:Bind on the first Loading (Task 1)
3. `e31619a4` test: broken converters and x:Bind in deferred subtrees
4. `163b26b4` feat: stop_tracking and converter diagnostics (Task 2)
5. `e54dd2f7` test: Given_TextBox ports, tracker rows and the timing record (Task 3)
6. `020ed5b2` docs: the first version of this summary
7. `e3c4d5f2` test: the set counter outlives its page

## Deviations from Plan

1. **When_TwoWay_Text_Binding is not ported.** See the open item. The plan allows this for a compiler limit. The limit is in uno-binding instead.
2. **Sources are observed during evaluation.** The plan left the subscriptions in `connect`. Observing at evaluation gives one path for the first start and for the one after `stop_tracking()`, and it is what WinUI does. Target listeners stay in `connect`.
3. **A `Loading="..."` attribute on the root runs before the bindings.** The plan says the bindings run before all app handlers. WinUI connects the root's plain attributes first (binaryformatobjectwriter.cpp:597-660), and the port follows it. Handlers added in code do run after the bindings.
4. **A OneTime target that the app removed before Loading is skipped.** The old code panicked there.
5. **Two emitter fixes for clippy.** Bound x:Load names are unregistered one by one, and a page whose fields are all typed gets a lint exemption for its `match`.
6. **`validate.rs` and `events.rs` also changed**, outside the plan's file list. `phase.rs` and `tests/events.rs` needed no change.
7. **Commit 5 was amended once**, before this summary. Its first version did not compile in `xbind_templates.rs` and failed clippy.

## Behaviour to know about

A page that is never laid out has no bound values. Code that reads them earlier must call `update_bindings()` first.

## Verification

| Check | Result |
|---|---|
| `cargo test -p uno-xamlc -p uno-element -p uno-xaml --no-fail-fast` | exit 0: 3,493 passed, 0 failed, 1 ignored |
| `cargo test -p uno-theme-fluent --features compiled --no-fail-fast` | exit 0: 184 passed |
| `cargo test -p catalog --features compiled --no-fail-fast` | exit 0: 72 passed |
| `cargo test -p xtask --no-fail-fast` | exit 0: 111 passed |
| `cargo xtask xaml-check`, `stub-gate`, `core-purity` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo test -p uno-xamlc --test ported_xbind`, again after commit 7 | exit 0: 5 passed |
| Stale Phase 9 reasons in `tracking/upstream-tests` | 0 |
| `git diff --stat` on `apps/catalog/src/generated` | empty |
| `git diff --stat` on `Cargo.lock`, goldens, image policies, size budget | empty |

`cargo xtask port-status --check` was run with the log of the first check only. It exits 1, because that log covers three crates. It reports nothing for the rows of this plan. Every violation is "not passing", and those in uno-element, uno-xaml and uno-xamlc name tests that live in crates outside the log.

**Not run here:** the full workspace suite, `port-status --check` with a full log (09-23), and the browser goldens.

`actuals.tokens` includes the regenerated test pages. Without them the diff is about 20,700 tokens.

BIND-03 is left out of `requirements-completed`, because 09-23 and 09-25 also carry it.

No new threat surface. No stubs.

## Self-Check: PASSED

---
phase: 02-object-model-and-api-model
verified: 2026-12-29T14:16:00Z
revision: 7945ad94
status: passed
score: 11/11 must-haves verified
covered_files:
  - ".github/workflows/ci.yml"
  - ".planning/phases/02-object-model-and-api-model/02-01-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-01-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-02-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-02-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-03-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-03-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-04-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-04-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-05-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-05-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-06-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-06-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-07-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-07-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-08-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-08-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-09-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-09-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-10-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-10-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-11-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-11-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-12-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-12-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-13-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-13-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-14-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-14-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-15-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-15-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-16-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-16-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-17-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-17-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-18-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-18-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-19-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-19-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-20-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-20-SUMMARY.md"
  - ".planning/phases/02-object-model-and-api-model/02-21-PLAN.md"
  - ".planning/phases/02-object-model-and-api-model/02-21-SUMMARY.md"
  - "Cargo.lock"
  - "Cargo.toml"
  - "api/model/ids.lock"
  - "api/model/uno-api.json"
  - "api/sources/SOURCES.md"
  - "api/sources/defaults-check.md"
  - "api/sources/defaults.json"
  - "api/sources/idl-check.md"
  - "api/sources/overrides.json"
  - "api/sources/xamlom.json"
  - "apps/hello/Cargo.toml"
  - "bindings/c/uno.h"
  - "bindings/c/uno_generic.h"
  - "crates/uno-base/Cargo.toml"
  - "crates/uno-base/src/foreign.rs"
  - "crates/uno-base/src/lib.rs"
  - "crates/uno-base/src/refcount.rs"
  - "crates/uno-base/tests/lifetime.rs"
  - "crates/uno-capi/Cargo.toml"
  - "crates/uno-capi/cbindgen.toml"
  - "crates/uno-capi/src/exports.rs"
  - "crates/uno-capi/src/handles.rs"
  - "crates/uno-capi/src/lib.rs"
  - "crates/uno-capi/src/status.rs"
  - "crates/uno-capi/tests/capi.rs"
  - "crates/uno-capi/tests/threads.rs"
  - "crates/uno-dispatch/Cargo.toml"
  - "crates/uno-dispatch/src/dispatcher_queue.rs"
  - "crates/uno-dispatch/src/dispatcher_timer.rs"
  - "crates/uno-dispatch/src/lib.rs"
  - "crates/uno-dispatch/tests/dispatch.rs"
  - "crates/uno-element/Cargo.toml"
  - "crates/uno-element/src/activation.rs"
  - "crates/uno-element/src/canvas.rs"
  - "crates/uno-element/src/content_control.rs"
  - "crates/uno-element/src/content_root.rs"
  - "crates/uno-element/src/control.rs"
  - "crates/uno-element/src/dependency_object_collection.rs"
  - "crates/uno-element/src/event_manager.rs"
  - "crates/uno-element/src/framework_element.rs"
  - "crates/uno-element/src/item_collection.rs"
  - "crates/uno-element/src/lib.rs"
  - "crates/uno-element/src/live_tree.rs"
  - "crates/uno-element/src/observable_vector.rs"
  - "crates/uno-element/src/panel.rs"
  - "crates/uno-element/src/routed_event.rs"
  - "crates/uno-element/src/routed_event_args.rs"
  - "crates/uno-element/src/text_block.rs"
  - "crates/uno-element/src/ui_element.rs"
  - "crates/uno-element/src/ui_element_collection.rs"
  - "crates/uno-element/src/user_control.rs"
  - "crates/uno-element/src/visual_tree_helper.rs"
  - "crates/uno-element/tests/activation.rs"
  - "crates/uno-element/tests/collections.rs"
  - "crates/uno-element/tests/inheritance.rs"
  - "crates/uno-element/tests/lifetime.rs"
  - "crates/uno-element/tests/loaded_order.rs"
  - "crates/uno-element/tests/namescope.rs"
  - "crates/uno-element/tests/routed.rs"
  - "crates/uno-element/tests/tree.rs"
  - "crates/uno-host/Cargo.toml"
  - "crates/uno-host/src/lib.rs"
  - "crates/uno-meta/Cargo.toml"
  - "crates/uno-meta/src/dynamic_metadata.rs"
  - "crates/uno-meta/src/generated.rs"
  - "crates/uno-meta/src/lib.rs"
  - "crates/uno-meta/src/metadata_api.rs"
  - "crates/uno-meta/tests/meta.rs"
  - "crates/uno-props/Cargo.toml"
  - "crates/uno-props/src/class_vtable.rs"
  - "crates/uno-props/src/dependency_object.rs"
  - "crates/uno-props/src/dependency_property.rs"
  - "crates/uno-props/src/events.rs"
  - "crates/uno-props/src/inherited_properties.rs"
  - "crates/uno-props/src/lib.rs"
  - "crates/uno-props/src/modified_value.rs"
  - "crates/uno-props/src/namescope/mod.rs"
  - "crates/uno-props/src/namescope/name_scope_root.rs"
  - "crates/uno-props/src/namescope/name_scope_table.rs"
  - "crates/uno-props/src/namescope/name_scope_table_entry.rs"
  - "crates/uno-props/src/namescope/standard_name_scope_table.rs"
  - "crates/uno-props/src/namescope/template_name_scope_table.rs"
  - "crates/uno-props/src/namescope/template_namescope.rs"
  - "crates/uno-props/src/property_system.rs"
  - "crates/uno-props/src/solid_color_brush.rs"
  - "crates/uno-props/src/text_formatting.rs"
  - "crates/uno-props/src/theming.rs"
  - "crates/uno-props/src/value.rs"
  - "crates/uno-props/tests/attached.rs"
  - "crates/uno-props/tests/parent.rs"
  - "crates/uno-props/tests/precedence.rs"
  - "crates/uno-props/tests/reentrancy.rs"
  - "crates/uno-props/tests/store.rs"
  - "crates/uno-types/Cargo.toml"
  - "crates/uno-types/src/color_conversions.rs"
  - "crates/uno-types/src/corner_radius.rs"
  - "crates/uno-types/src/duration.rs"
  - "crates/uno-types/src/geometry.rs"
  - "crates/uno-types/src/grid_length.rs"
  - "crates/uno-types/src/key_time.rs"
  - "crates/uno-types/src/known_colors.rs"
  - "crates/uno-types/src/lib.rs"
  - "crates/uno-types/src/matrix.rs"
  - "crates/uno-types/src/string_conversions.rs"
  - "crates/uno-types/src/types.rs"
  - "crates/uno-types/src/uri.rs"
  - "crates/uno-types/tests/converters.rs"
  - "spikes/s06-reentrancy/README.md"
  - "spikes/s08-api-model/README.md"
  - "tests/c/capi_harness.c"
  - "tests/c/header_smoke.c"
  - "tests/c/readiness_gate.c"
  - "tools/api-gen/Cargo.toml"
  - "tools/api-gen/src/lib.rs"
  - "tools/api-gen/tests/model.rs"
  - "tools/defaults-extract/README.md"
  - "tools/defaults-extract/defaults.cs"
  - "tools/xamlom-extract/Program.cs"
  - "tools/xamlom-extract/README.md"
  - "tools/xamlom-extract/XamlomExtract.csproj"
  - "tools/xamlom-extract/run.ps1"
  - "tools/xamlom-extract/upstream/Directory.Build.props"
  - "tools/xamlom-extract/upstream/OM/OM.csproj"
  - "tools/xamlom-extract/upstream/XamlOM.AutoSuggestBox/XamlOM.AutoSuggestBox.csproj"
  - "tools/xamlom-extract/upstream/XamlOM.Controls/XamlOM.Controls.csproj"
  - "tools/xamlom-extract/upstream/XamlOM.ExCore/XamlOM.ExCore.csproj"
  - "tools/xamlom-extract/upstream/XamlOM/XamlOM.csproj"
  - "tools/xtask/Cargo.toml"
  - "tools/xtask/src/capi.rs"
  - "tools/xtask/src/main.rs"
  - "tools/xtask/src/port_status.rs"
  - "tools/xtask/src/stub_gate.rs"
  - "tracking/README.md"
  - "tracking/deviations/02-03-converter-winui-differs.md"
  - "tracking/deviations/02-08-default-values.md"
  - "tracking/deviations/02-09-store-winui-differs.md"
  - "tracking/deviations/02-11-reentrant-notification-queued.md"
  - "tracking/deviations/02-13-iterative-enter-leave.md"
  - "tracking/deviations/02-13-removed-handler-skipped.md"
  - "tracking/deviations/02-13-routed-raise-not-live.md"
  - "tracking/deviations/02-16-duplicate-name-error.md"
  - "tracking/deviations/02-20-unset-value-is-clear-value.md"
  - "tracking/deviations/README.md"
  - "tracking/upstream-tests/README.md"
  - "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.AttachedPropagation.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyPropertyDetailsCollection.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json"
  - "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_Matrix.cs.json"
covered_digest: "v4:sha256:7149e3dc367cfa2cc77e9fbc23446204021d044c59c9dcfbaf3b04a7576fc617"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: passed
  previous_score: 11/11
  previous_verified: 2026-12-16T16:40:22Z
  previous_revision: "7ef9521"
  reason: "Regression re-check before v1.0 is closed. The report was stale: phases 3 to 11 built on the object model and changed most of its files."
  gaps_closed: []
  gaps_remaining: []
  regressions: []
  earlier_history:
    - "human_needed 9/9: one flagged prohibition of 02-09 (REVIEW WR-03)"
    - "2026-12-16 7ef9521: passed 11/11. Closed G-02-1 (WR-03: a displaced Value was dropped while the items borrow was held) and REVIEW CR-01 (a re-entrant release delivered its VectorChanged out of order)"
prohibitions:
  - plan: "02-09"
    statement: "Must not hold a RefCell/UnsafeCell borrow of any object across a callback (ADR 0003, ARCHITECTURE §7.7 rule 5)"
    verdict: "holds"
    flagged: false
    verification: judgment
    note: "Non-authoritative LLM verdict. Checked again on the ObservableVector mutators, which still move the displaced value out of the borrow before they drop it. The re-entrancy tests on the collections and on the store pass (spike_06_torture_order_on_real_store, propagation_callback_may_change_an_ancestor_without_a_borrow_panic). The rest of the store was not read line by line in this pass."
  - plan: "02-21"
    statement: "Must not change ObservableVector's public method signatures or notification semantics (raise/drain_pending untouched)"
    verdict: "holds"
    flagged: false
    verification: judgment
    note: "Later phases added a crate-internal move_internal, which raises nothing and drops nothing, and one error variant. The public mutators and their notifications are as they were."
human_verification: []
---

# Phase 2: Object Model and API Model Verification Report

**Phase Goal:** A single non-generic object model (class model, value-precedence property store with the animation level, trees, routed events, pump-driven dispatcher) exists, generated from one API model, with the projection day-one rules built in and tracking tooling guarding every ported file.
**Verified:** 2026-12-29T14:16:00Z, at `7945ad94`
**Status:** passed
**Re-verification:** Yes. This is a regression re-check before v1.0 is closed.

## Goal Achievement

All 11 must-haves still hold. No truth changed state.

Most files of this phase changed, because every later phase built on them. The truths rest on named tests, and those tests still exist and pass. Where a test itself changed, the table says how.

**Where the evidence comes from:**

- The full gate ran on `25829921`. HEAD differs from it only in `.planning`. The suite log says 5914 passed, 0 failed, 1 ignored (a documentation example in `uno-element`).
- On `7945ad94`, GitHub shows all ten `ci` jobs and both `wasm-dotnet` jobs green.
- This verifier ran no build and no test. It read the logs, the diffs and the code.
- There is no local log of the C harness. The evidence for it is the `capi` job, which is green on Windows and Linux.

### Observable Truths

| # | Truth | Status | Evidence at `7945ad94` |
|---|-------|--------|----------|
| 1 | SC-1: one property set from every source (default, inherited, style/template, local, animation), effective value and callback order match the matrix, incl. attached and inherited DataContext/FlowDirection/font/RequestedTheme | ✓ VERIFIED | `precedence_matrix_values_sources_and_callbacks` and `matrix_inherited_property_precedence_and_callbacks` ok. Totals: precedence 14, inheritance 18, attached 8, theming_walk 1. The store gained a coerced level (IsEnabled and range properties), float validation and hooks that chain along the base classes. The expected values in the matrix did not change |
| 2 | SC-2: activation by name from generated static tables, no startup registration; converters; observable collection notifies | ✓ VERIFIED | `activation.rs` still searches static, sorted slices (`find_vtable`), now one per control family. Only types that a host defines at run time are registered at run time. activation 9, meta 19, converters 54, store 57, collections 42 ok. `api-gen check` is clean |
| 3 | SC-3: cross-thread work and DispatcherTimer only inside pump on a fake clock; 10k-node teardown returns counters to baseline | ✓ VERIFIED | dispatch 13 ok. `wide_10k_live_children_detach_pump_drop_to_baseline` and `deep_10k_live_chain_on_a_256_kib_stack_drops_to_baseline` ok; both compare `live_objects()` with the value from before |
| 4 | SC-4: Loaded/Unloaded/enter/leave order, FindName scopes, routed bubbling/Handled/handledEventsToo | ✓ VERIFIED | loaded_order 14, namescope 10, routed 13 ok. Phase 9 (09-24) moved `Loaded` behind the first layout of the frame, which is closer to WinUI. The tests now run a layout before they check, and the order they expect is the same. What still differs is in `tracking/deviations/09-18-loaded-before-first-layout.md` |
| 5 | SC-5: C harness against generated header only; tracker per-file report; CI gates reject stubs | ✓ VERIFIED | The `capi` job is green on both systems. `capi_harness.c` only grew; no check was removed. Header check, readiness gate, `port-status --check` (phases 1 to 9 closed) and `stub-gate` are clean. `stub_gate.rs` is unchanged, so the gate was not weakened |
| 6 | Parent invariants (TREE-01, OBJM-09) | ✓ VERIFIED | tree 21, loaded_order 14, capi 28, `uno-props` parent 1 ok. The content of a `UserControl` is now also its visual child, as in WinUI |
| 7 | Freed handle always stale; posted release owner-routed (ABI-01) | ✓ VERIFIED | threads 4 and capi 28 ok |
| 8 | Text formatting family incl. text scale (OBJM-05) | ✓ VERIFIED | `is_text_scale_factor_enabled_cross_dp_inherits_from_control_to_textblock` and `font_size_cross_dp_inherits_from_control_to_textblock` ok. `Foreground` now has a default brush; it was null before |
| 9 | Every Phase 2-owned upstream test ported or re-dispositioned (TOOL-01/02) | ✓ VERIFIED | `port-status --check` reports no violation. There is no `todo!`, `unimplemented!` or `#[ignore]` in `crates/`, `tools/`, `apps/` or `tests/` |
| 10 | G-02-1: every ObservableVector mutator (set_at, remove_at, remove_at_end, clear, replace_all) releases the items borrow before the displaced Value drops; a re-entrant Foreign release runs exactly once without an "already borrowed" panic, incl. through DependencyObjectCollection and ItemCollection | ✓ VERIFIED | Code: all five still pass the displaced value to `raise_after_drop`, outside the borrow (`observable_vector.rs:139-247`). The five `*_drops_displaced_foreign_after_borrow_release` tests and the wrapper tests for `DependencyObjectCollection` and `ItemCollection` are ok |
| 11 | CR-01: when a release callback mutates the vector, observers get the VectorChanged events in mutation order | ✓ VERIFIED | Code: `raise_after_drop` queues the event, then drops the value, then drains the queue. The `*_reentrant_release_events_arrive_in_mutation_order` tests, `replace_all_reentrant_release_reset_arrives_first` and `displaced_foreign_release_runs_before_vector_changed_dispatch` are ok |

**Score:** 11/11 truths verified (0 present, behavior-unverified)

Truths 3, 4, 10 and 11 depend on behavior (cleanup and order). Each one rests on a named test that passes, not on the code being there.

### Advisory (New Scope, Unevidenced)

None.

### Known Differences That Are Already Recorded

These are not gaps. They are written down in the `deferred-items.md` of Phase 11 and touch OBJM-03: some property defaults differ from WinUI. Examples are `ContentPresenter.TextWrapping`, `SelectionHighlightColor`, `Storyboard.Children` read through `get_value`, and the opacities of `ListViewItemPresenter`. No must-have of this phase says that every default matches.

123 upstream test rows still wait for a later version: 117 for v2, 5 for Phase 10 and 1 for milestone two. None is assigned to this phase.

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/uno-element/src/observable_vector.rs` | displaced values dropped outside the borrow, ordered events | ✓ VERIFIED | See truths 10 and 11 |
| `crates/uno-props/src/{property_system,modified_value,theming,inherited_properties}.rs` | the property store | ✓ VERIFIED | Extended by later phases; the matrix tests hold |
| `crates/uno-props/src/namescope/`, `crates/uno-props/src/events.rs` | name scopes, routed events | ✓ VERIFIED | Moved here from `uno-element`, which exports them again. The six old paths under `crates/uno-element/src/namescope/` are gone, so the list of covered files names the new ones |
| `crates/uno-meta/src/generated.rs`, `api/model/ids.lock` | generated tables and stable IDs | ✓ VERIFIED | A script compared the lock file: all 5571 IDs from the end of this phase are unchanged |
| `crates/uno-dispatch/` | pump-driven dispatcher | ✓ VERIFIED | Gained `now_ns` and a safe path at thread exit |
| `crates/uno-capi/`, `bindings/c/uno.h`, `tests/c/` | C ABI and harness | ✓ VERIFIED | Header check clean, `capi` job green |
| `tools/xtask/src/{stub_gate,port_status,capi}.rs`, `tracking/` | gates and tracker | ✓ VERIFIED | xtask 111 tests ok |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| observable_vector.rs mutators | `raise_after_drop` | displaced value passed by move | WIRED | all five |
| activation.rs | generated type tables | static slices, binary search | WIRED | `vtable_table_is_sorted_by_type_index` and `family_vtable_slices_are_sorted_and_disjoint` ok |
| capi_harness.c | uno.h | generated header | WIRED | `capi` job, both systems |
| ci.yml | stub-gate, port-status, header check, api-gen check | CI steps | WIRED | green on `7945ad94` |

### Data-Flow Trace (Level 4)

Not applicable: library crates, nothing rendered.

### Behavioral Spot-Checks

| Behavior | Source | Result | Status |
|----------|--------|--------|--------|
| Whole workspace | suite log | 5914 passed, 0 failed, 1 ignored | ✓ PASS |
| Phase 2 test files | suite log | all ok, counts in the table above | ✓ PASS |
| Clippy, stub gate, tracker, header check, readiness gate, model drift | gate logs | clean | ✓ PASS |
| C harness | GitHub, `capi` on Windows and Linux | success | ✓ PASS |
| ID stability | script over `ids.lock` | 5571 IDs, 0 changed | ✓ PASS |

### Probe Execution

No `scripts/*/tests/probe-*.sh` exist and no plan declares one. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|-------------|--------|----------|
| OBJM-01 | 02-07, 02-12 | ✓ SATISFIED | Truth 2 |
| OBJM-02 | 02-10 | ✓ SATISFIED | Truth 1 |
| OBJM-03 | 02-08, 02-09, 02-10 | ✓ SATISFIED | Truth 1; some defaults differ and are recorded, see above |
| OBJM-04 | 02-15 | ✓ SATISFIED | Truth 1 |
| OBJM-05 | 02-15, 02-19 | ✓ SATISFIED | Truth 8 |
| OBJM-06 | 02-03, 02-09 | ✓ SATISFIED | Truth 2 |
| OBJM-07 | 02-11, 02-21 | ✓ SATISFIED | Truths 10, 11 |
| OBJM-08 | 02-05 | ✓ SATISFIED | Truth 3 |
| OBJM-09 | 02-04, 02-13, 02-17 | ✓ SATISFIED | Truths 3, 6 |
| TREE-01 | 02-12, 02-13, 02-17 | ✓ SATISFIED | Truths 4, 6 |
| TREE-02 | 02-16 | ✓ SATISFIED | Truth 4 |
| TREE-03 | 02-13 | ✓ SATISFIED | Truth 4. The first milestone audit found that some events were declared but never raised. Phase 11 fixed that, and REQUIREMENTS.md now traces this ID to Phase 11 (event_inventory 5, loading_event 23 ok) |
| ABI-01 | 02-02, 02-06, 02-08, 02-14, 02-18 | ✓ SATISFIED | Truths 5, 7 |
| ABI-03 | 02-09, 02-14 | ✓ SATISFIED | Truth 5 |
| TOOL-01 | 02-01, 02-20 | ✓ SATISFIED | Truths 5, 9 |
| TOOL-02 | 02-01, 02-20 | ✓ SATISFIED | Truths 5, 9 |

At least one plan claims each of the 16 IDs, and REQUIREMENTS.md marks all 16 Complete.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| crates/uno-element/src/observable_vector.rs | 221 | `let _ = self.remove_at(..)` hides a possible `OutOfRange` (REVIEW IN-01, open) | ℹ️ Info | Holds today, because nothing runs between the lookup and the removal |
| .planning/phases/02-object-model-and-api-model/02-REVIEW-DISPOSITION.md | rows CR-01, WR-03 | Still says `open` for fixed findings | ℹ️ Info | Bookkeeping only |

REVIEW WR-14 (no pull request trigger and no job timeouts in `ci.yml`) is fixed since the last report.

### Prohibitions (judgment tier, non-authoritative verdicts)

| Plan | Prohibition | LLM verdict | Flagged |
|------|-------------|-------------|---------|
| 02-09 | Must not hold a RefCell/UnsafeCell borrow across a callback | holds | no |
| 02-21 | Must not change ObservableVector public signatures / notification semantics beyond the fix | holds | no |
| 02-01..02-20 (others) | all other declared prohibitions | carried over; not judged again in this pass | no |

### Human Verification Required

None. No plan of this phase asks for a check by a person, and the only item in `02-UAT.md` is G-02-1, which is closed.

### Gaps Summary

There are no gaps. The five success criteria and the six later must-haves hold on the code of `7945ad94`.

---

_Verified: 2026-12-29T14:16:00Z_
_Verifier: Claude (gsd-verifier)_

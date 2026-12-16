---
phase: 02-object-model-and-api-model
verified: 2026-12-16T16:40:22Z
status: passed
score: 11/11 must-haves verified
covered_files: [".github/workflows/ci.yml",".planning/phases/02-object-model-and-api-model/02-01-PLAN.md",".planning/phases/02-object-model-and-api-model/02-01-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-02-PLAN.md",".planning/phases/02-object-model-and-api-model/02-02-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-03-PLAN.md",".planning/phases/02-object-model-and-api-model/02-03-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-04-PLAN.md",".planning/phases/02-object-model-and-api-model/02-04-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-05-PLAN.md",".planning/phases/02-object-model-and-api-model/02-05-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-06-PLAN.md",".planning/phases/02-object-model-and-api-model/02-06-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-07-PLAN.md",".planning/phases/02-object-model-and-api-model/02-07-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-08-PLAN.md",".planning/phases/02-object-model-and-api-model/02-08-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-09-PLAN.md",".planning/phases/02-object-model-and-api-model/02-09-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-10-PLAN.md",".planning/phases/02-object-model-and-api-model/02-10-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-11-PLAN.md",".planning/phases/02-object-model-and-api-model/02-11-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-12-PLAN.md",".planning/phases/02-object-model-and-api-model/02-12-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-13-PLAN.md",".planning/phases/02-object-model-and-api-model/02-13-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-14-PLAN.md",".planning/phases/02-object-model-and-api-model/02-14-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-15-PLAN.md",".planning/phases/02-object-model-and-api-model/02-15-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-16-PLAN.md",".planning/phases/02-object-model-and-api-model/02-16-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-17-PLAN.md",".planning/phases/02-object-model-and-api-model/02-17-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-18-PLAN.md",".planning/phases/02-object-model-and-api-model/02-18-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-19-PLAN.md",".planning/phases/02-object-model-and-api-model/02-19-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-20-PLAN.md",".planning/phases/02-object-model-and-api-model/02-20-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-21-PLAN.md",".planning/phases/02-object-model-and-api-model/02-21-SUMMARY.md","Cargo.lock","Cargo.toml","api/model/ids.lock","api/model/uno-api.json","api/sources/SOURCES.md","api/sources/defaults-check.md","api/sources/defaults.json","api/sources/idl-check.md","api/sources/overrides.json","api/sources/xamlom.json","apps/hello/Cargo.toml","bindings/c/uno.h","bindings/c/uno_generic.h","crates/uno-base/Cargo.toml","crates/uno-base/src/foreign.rs","crates/uno-base/src/lib.rs","crates/uno-base/src/refcount.rs","crates/uno-base/tests/lifetime.rs","crates/uno-capi/Cargo.toml","crates/uno-capi/cbindgen.toml","crates/uno-capi/src/exports.rs","crates/uno-capi/src/handles.rs","crates/uno-capi/src/lib.rs","crates/uno-capi/src/status.rs","crates/uno-capi/tests/capi.rs","crates/uno-capi/tests/threads.rs","crates/uno-dispatch/Cargo.toml","crates/uno-dispatch/src/dispatcher_queue.rs","crates/uno-dispatch/src/dispatcher_timer.rs","crates/uno-dispatch/src/lib.rs","crates/uno-dispatch/tests/dispatch.rs","crates/uno-element/Cargo.toml","crates/uno-element/src/activation.rs","crates/uno-element/src/canvas.rs","crates/uno-element/src/content_control.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/control.rs","crates/uno-element/src/dependency_object_collection.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/item_collection.rs","crates/uno-element/src/lib.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/namescope/mod.rs","crates/uno-element/src/namescope/name_scope_root.rs","crates/uno-element/src/namescope/name_scope_table.rs","crates/uno-element/src/namescope/name_scope_table_entry.rs","crates/uno-element/src/namescope/standard_name_scope_table.rs","crates/uno-element/src/namescope/template_name_scope_table.rs","crates/uno-element/src/namescope/template_namescope.rs","crates/uno-element/src/observable_vector.rs","crates/uno-element/src/panel.rs","crates/uno-element/src/routed_event.rs","crates/uno-element/src/routed_event_args.rs","crates/uno-element/src/text_block.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/ui_element_collection.rs","crates/uno-element/src/user_control.rs","crates/uno-element/src/visual_tree_helper.rs","crates/uno-element/tests/activation.rs","crates/uno-element/tests/collections.rs","crates/uno-element/tests/inheritance.rs","crates/uno-element/tests/lifetime.rs","crates/uno-element/tests/loaded_order.rs","crates/uno-element/tests/namescope.rs","crates/uno-element/tests/routed.rs","crates/uno-element/tests/tree.rs","crates/uno-host/Cargo.toml","crates/uno-host/src/lib.rs","crates/uno-meta/Cargo.toml","crates/uno-meta/src/dynamic_metadata.rs","crates/uno-meta/src/generated.rs","crates/uno-meta/src/lib.rs","crates/uno-meta/src/metadata_api.rs","crates/uno-meta/tests/meta.rs","crates/uno-props/Cargo.toml","crates/uno-props/src/class_vtable.rs","crates/uno-props/src/dependency_object.rs","crates/uno-props/src/dependency_property.rs","crates/uno-props/src/inherited_properties.rs","crates/uno-props/src/lib.rs","crates/uno-props/src/modified_value.rs","crates/uno-props/src/property_system.rs","crates/uno-props/src/solid_color_brush.rs","crates/uno-props/src/text_formatting.rs","crates/uno-props/src/theming.rs","crates/uno-props/src/value.rs","crates/uno-props/tests/attached.rs","crates/uno-props/tests/parent.rs","crates/uno-props/tests/precedence.rs","crates/uno-props/tests/reentrancy.rs","crates/uno-props/tests/store.rs","crates/uno-types/Cargo.toml","crates/uno-types/src/color_conversions.rs","crates/uno-types/src/corner_radius.rs","crates/uno-types/src/duration.rs","crates/uno-types/src/geometry.rs","crates/uno-types/src/grid_length.rs","crates/uno-types/src/key_time.rs","crates/uno-types/src/known_colors.rs","crates/uno-types/src/lib.rs","crates/uno-types/src/matrix.rs","crates/uno-types/src/string_conversions.rs","crates/uno-types/src/types.rs","crates/uno-types/src/uri.rs","crates/uno-types/tests/converters.rs","spikes/s06-reentrancy/README.md","spikes/s08-api-model/README.md","tests/c/capi_harness.c","tests/c/header_smoke.c","tools/api-gen/Cargo.toml","tools/api-gen/src/lib.rs","tools/api-gen/tests/model.rs","tools/defaults-extract/README.md","tools/defaults-extract/defaults.cs","tools/xamlom-extract/Program.cs","tools/xamlom-extract/README.md","tools/xamlom-extract/XamlomExtract.csproj","tools/xamlom-extract/run.ps1","tools/xamlom-extract/upstream/Directory.Build.props","tools/xamlom-extract/upstream/OM/OM.csproj","tools/xamlom-extract/upstream/XamlOM.AutoSuggestBox/XamlOM.AutoSuggestBox.csproj","tools/xamlom-extract/upstream/XamlOM.Controls/XamlOM.Controls.csproj","tools/xamlom-extract/upstream/XamlOM.ExCore/XamlOM.ExCore.csproj","tools/xamlom-extract/upstream/XamlOM/XamlOM.csproj","tools/xtask/Cargo.toml","tools/xtask/src/capi.rs","tools/xtask/src/main.rs","tools/xtask/src/port_status.rs","tools/xtask/src/stub_gate.rs","tracking/README.md","tracking/deviations/02-03-converter-winui-differs.md","tracking/deviations/02-08-default-values.md","tracking/deviations/02-09-store-winui-differs.md","tracking/deviations/02-11-reentrant-notification-queued.md","tracking/deviations/02-13-iterative-enter-leave.md","tracking/deviations/02-13-removed-handler-skipped.md","tracking/deviations/02-13-routed-raise-not-live.md","tracking/deviations/02-16-duplicate-name-error.md","tracking/deviations/02-20-unset-value-is-clear-value.md","tracking/deviations/README.md","tracking/upstream-tests/README.md","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.AttachedPropagation.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyPropertyDetailsCollection.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_Matrix.cs.json"]
covered_digest: "v4:sha256:587f8e13a6dad644dba1d3b3b3b8eba743068f1712dc945fe2ba7ccba930151f"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: human_needed
  previous_score: 9/9
  gaps_closed:
    - "G-02-1 (REVIEW WR-03): dropping a removed or replaced Value while ObservableVector's items RefCell borrow is held must not run a Foreign release callback that re-enters the collection and panics; displaced Values are dropped after the borrow ends"
    - "REVIEW CR-01 (incremental 02-21 review): a re-entrant release callback's VectorChanged is delivered after the outer mutation's event, in mutation order"
  gaps_remaining: []
  regressions: []
prohibitions:
  - plan: "02-09"
    statement: "Must not hold a RefCell/UnsafeCell borrow of any object across a callback (ADR 0003, ARCHITECTURE §7.7 rule 5)"
    verdict: "holds"
    flagged: false
    verification: judgment
    note: "Non-authoritative LLM verdict. Previously likely violated on the collection path (WR-03); every ObservableVector mutator now moves the displaced value out of the items borrow before dropping it (observable_vector.rs:146-243, raise_after_drop :281-285), proven by 15 passing re-entrancy tests."
  - plan: "02-21"
    statement: "Must not change ObservableVector's public method signatures or notification semantics (raise/drain_pending untouched)"
    verdict: "holds"
    flagged: false
    verification: judgment
    note: "Signatures unchanged; raise and drain_pending bodies unchanged. raise_after_drop adds a private helper; the only semantic change is the intended CR-01 ordering (events in mutation order)."
---

# Phase 2: Object Model and API Model Verification Report

**Phase Goal:** A single non-generic object model (class model, value-precedence property store with the animation level, trees, routed events, pump-driven dispatcher) exists, generated from one API model, with the projection day-one rules built in and tracking tooling guarding every ported file.
**Verified:** 2026-12-16T16:40:22Z
**Status:** passed
**Re-verification:** Yes — after gap-closure plan 02-21 (UAT G-02-1 / REVIEW WR-03) and review fixes 0b2ab13 (CR-01) and 21985f8 (WR-01)

## Goal Achievement

The one open item from the previous pass is closed. That item was the flagged 02-09 borrow-across-callback prohibition, which UAT recorded as gap G-02-1. I checked the fix in the code and with tests I ran myself.

- `cargo test --workspace` passed 378 tests, with 0 failed and 0 ignored.
- Clippy with `-D warnings` is clean.
- These gates all exit 0: `stub-gate`, `port-status --check`, `capi-header-check`, `api-gen check` and `capi-harness` (20/20 ok).

The fix also had an ordering bug, CR-01, found by the incremental review. It is fixed, and four ordering tests that replay the events against a mirror list cover it. Nothing is left for human verification.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC-1: one property set from every source (default, inherited, style/template, local, animation), effective value and callback order match the matrix, incl. attached and inherited DataContext/FlowDirection/font/RequestedTheme | ✓ VERIFIED | Regression: precedence.rs, inheritance.rs, attached.rs, theme-walk tests pass in the 378-test run. |
| 2 | SC-2: activation by name from generated static tables, no startup registration; converters; observable collection notifies | ✓ VERIFIED | Regression: activation/meta/converters/store/collections tests pass; `api-gen check` exit 0 (no model drift). |
| 3 | SC-3: cross-thread work and DispatcherTimer only inside pump on a fake clock; 10k-node teardown returns counters to baseline | ✓ VERIFIED | Regression: dispatch.rs, uno-element/tests/lifetime.rs pass. |
| 4 | SC-4: Loaded/Unloaded/enter/leave order, FindName scopes, routed bubbling/Handled/handledEventsToo | ✓ VERIFIED | Regression: loaded_order.rs, namescope.rs, routed.rs pass. |
| 5 | SC-5: C harness against generated header only; tracker per-file report; CI gates reject stubs | ✓ VERIFIED | `cargo xtask capi-harness` 20/20 ok; `capi-header-check` ok; `port-status --check --test-log <this run>` exit 0; `stub-gate` exit 0. |
| 6 | Parent invariants (TREE-01, OBJM-09) | ✓ VERIFIED | Regression: tree.rs, loaded_order.rs, capi.rs content-validation tests pass. |
| 7 | Freed handle always stale; posted release owner-routed (ABI-01) | ✓ VERIFIED | Regression: threads.rs (4) and capi.rs handle tests pass. |
| 8 | Text formatting family incl. text scale (OBJM-05) | ✓ VERIFIED | Regression: inheritance.rs text-scale test and text_formatting unit tests pass. |
| 9 | Every Phase 2-owned upstream test ported or re-dispositioned (TOOL-01/02) | ✓ VERIFIED | Regression: `port-status --check` exit 0; no `todo!`/`unimplemented!`/`#[ignore]` in crates/, tools/, tests/. |
| 10 | G-02-1: every ObservableVector mutator (set_at, remove_at, remove_at_end, clear, replace_all) releases the items borrow before the displaced Value drops; a re-entrant Foreign release (direct or via a last `Strong<DependencyObject>`'s ForeignSlot) runs exactly once without an "already borrowed" panic, incl. through DependencyObjectCollection and ItemCollection | ✓ VERIFIED | Code: `set_at` uses `std::mem::replace` in a borrow block (observable_vector.rs:147-151), `remove_at` returns `items.remove(i)` out of the block (:183-187), `remove_at_end` returns `items.pop()` (:194-200), `clear` uses `std::mem::take` on a temporary `RefMut` (:226), `replace_all` uses `std::mem::replace` (:241). All pass the displaced value to `raise_after_drop`, which drops it with no borrow held (:281-285). The wrappers hold no `items` borrow (no `borrow`/`borrow_mut` in dependency_object_collection.rs, item_collection.rs, ui_element_collection.rs). These tests pass, and their callback catches a borrow panic and asserts it did not happen: `set_at_/remove_at_/remove_at_end_/clear_/replace_all_drops_displaced_foreign_after_borrow_release`, `remove_displaced_foreign_does_not_borrow_panic`, `removing_last_object_with_foreign_release_reenters_vector`, `clear_last_objects_with_foreign_release_reenters_vector`, `dependency_object_collection_removal_of_foreign_backed_object_does_not_panic`, `item_collection_replace_all_drops_displaced_foreign_after_borrow_release`. The SUMMARY records TDD RED (6 and 10 failures at the pre-fix HEAD). |
| 11 | CR-01: when a release callback mutates the vector, observers get the VectorChanged events in mutation order. The displaced value drops after the borrow ends, and the release can run before the outer event is dispatched. | ✓ VERIFIED | Code: `raise_after_drop` pushes the outer `(change, index)` onto `pending`, then drops the displaced value, then calls `drain_pending` (:281-285). A nested `raise` from the release queues behind the outer event. These tests pass: `set_at_reentrant_release_events_arrive_in_mutation_order` `[(ItemChanged,1),(ItemRemoved,1)]`, `remove_at_reentrant_…` `[(ItemRemoved,0),(ItemRemoved,1)]`, `remove_at_end_reentrant_…` `[(ItemRemoved,1),(ItemRemoved,0)]` and `replace_all_reentrant_release_reset_arrives_first`. Each one replays the events against a mirror (`replay_len`), which panics on an out-of-range index, and checks the final length against `size()`. `displaced_foreign_release_runs_before_vector_changed_dispatch` asserts `["release","observer"]`. |

**Score:** 11/11 truths verified (0 present, behavior-unverified)

Truths 10 and 11 depend on behavior: a cleanup invariant and an ordering invariant. Each one is VERIFIED by named passing tests that exercise the re-entrant path, not by the code being present.

### Deferred Items

None.

### Advisory (New Scope, Unevidenced)

None. No new blocking findings in this pass. The Info items below are bookkeeping only.

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/uno-element/src/observable_vector.rs` | five mutators drop displaced values outside the items borrow; ordered notification | ✓ VERIFIED | `std::mem::replace` ×2, `std::mem::take` ×2 (clear + drain_items), matches the plan's acceptance counts; module doc (lines 21-28) states the ordering rule |
| `crates/uno-element/tests/collections.rs` | Foreign re-entrancy, last-object, wrapper and ordering tests | ✓ VERIFIED | 39 tests pass (15 new across 02-21 and the WR-01 fix) |
| All other Phase 2 artifacts (generated tables, property system, element tree, dispatcher, C ABI, xtask gates, tracking) | unchanged since the previous pass | ✓ VERIFIED | Regression via the full suite and every gate (no source change outside the two files above since 02-21 started at a5e710e) |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| observable_vector.rs mutators | `raise_after_drop` | displaced value passed by move, dropped after `pending` push and outside the borrow | WIRED | all five mutators call it |
| uno-base `ForeignRef::drop` | collections.rs tests | synchronous release callback re-enters the vector through thread-local target | WIRED | `reentrant_release` calls `size`/`get_at`/`remove_at` under `catch_unwind`; `assert_released` fails on a recorded panic |
| `release_box` (ForeignSlot of last object) | collections.rs last-object tests | `foreign_backed_brush()` sets `header().set_foreign_state` | WIRED | live_objects returns to baseline |
| Previously verified links (activation→generated tables, harness→header, validate_set, handle OWNERS, theming, inheritance, CI gates) | — | — | WIRED | regression green |

### Data-Flow Trace (Level 4)

Not applicable: library crates, nothing rendered.

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Whole workspace (run once, log saved) | `cargo test --workspace --no-fail-fast` | 378 passed, 0 failed, 0 ignored | PASS |
| 15 new/changed collection tests | grep of the saved log | all 15 `... ok` | PASS |
| Lints | `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 | PASS |
| Stub gate | `cargo xtask stub-gate` | exit 0 | PASS |
| Tracker | `cargo xtask port-status --check --test-log <saved log>` | exit 0 | PASS |
| C harness | `cargo xtask capi-harness` | 20/20 ok | PASS |
| Header drift | `cargo xtask capi-header-check` | ok | PASS |
| Model drift | `cargo run -q -p api-gen -- check` | exit 0. The first run failed on a stale `CARGO_MANIFEST_DIR` from a removed worktree. It passed after `cargo clean -p api-gen`. | PASS |

### Probe Execution

No `scripts/*/tests/probe-*.sh` exist and no plan declares one. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|-------------|--------|----------|
| OBJM-01 | 02-07, 02-12 | ✓ SATISFIED | activation from static tables (regression) |
| OBJM-02 | 02-10 | ✓ SATISFIED | precedence matrix (regression) |
| OBJM-03 | 02-08, 02-09, 02-10 | ✓ SATISFIED | store/precedence tests (regression) |
| OBJM-04 | 02-15 | ✓ SATISFIED | attached.rs (regression) |
| OBJM-05 | 02-15, 02-19 | ✓ SATISFIED | text-scale inheritance (regression) |
| OBJM-06 | 02-03, 02-09 | ✓ SATISFIED | converters.rs, store.rs (regression) |
| OBJM-07 | 02-11, 02-21 | ✓ SATISFIED | collections.rs 39/39, incl. re-entrant release and mutation-order tests (truths 10, 11) |
| OBJM-08 | 02-05 | ✓ SATISFIED | dispatch.rs (regression) |
| OBJM-09 | 02-04, 02-13, 02-17 | ✓ SATISFIED | 10k teardown, content invariants (regression) |
| TREE-01 | 02-12, 02-13, 02-17 | ✓ SATISFIED | loaded_order.rs, tree.rs (regression) |
| TREE-02 | 02-16 | ✓ SATISFIED | namescope.rs (regression) |
| TREE-03 | 02-13 | ✓ SATISFIED | routed.rs (regression) |
| ABI-01 | 02-02, 02-06, 02-08, 02-14, 02-18 | ✓ SATISFIED | harness 20/20; threads.rs (regression) |
| ABI-03 | 02-09, 02-14 | ✓ SATISFIED | harness foreign property / release-once checks |
| TOOL-01 | 02-01, 02-20 | ✓ SATISFIED | stub-gate exit 0, no `todo!`/`#[ignore]` |
| TOOL-02 | 02-01, 02-20 | ✓ SATISFIED | port-status --check exit 0 |

Each of the 16 IDs is claimed by at least one plan, so no requirement is orphaned. REQUIREMENTS.md marks all 16 Complete under Phase 2.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| crates/uno-element/src/observable_vector.rs | 213-214 | `let _ = self.remove_at(..)` hides a potential `OutOfRange` (REVIEW IN-01, open) | ℹ️ Info | holds today because there is no callout between the lookup and the removal; fragile to future edits |
| .planning/phases/02-object-model-and-api-model/02-REVIEW-DISPOSITION.md | rows CR-01, WR-03 | the disposition still says `open` for findings that are fixed (CR-01 in 0b2ab13 per 02-REVIEW-FIX.md; WR-03 in 02-21). Earlier fixed findings (old CR-02, WR-09) also still read `open` because the review reused the IDs. | ℹ️ Info | bookkeeping drift only; the code and tests show the fixes. Set these rows to `fixed` when the disposition is next recorded. |
| .github/workflows/ci.yml | 3-6 | no pull_request trigger, no job timeouts (REVIEW WR-14, open) | ⚠️ Warning (carried) | not tied to a must-have |

The two modified files contain no `TBD`/`FIXME`/`XXX` debt markers. There is no `todo!()`, `unimplemented!()` or `#[ignore]` in crates/, tools/ or tests/.

### Prohibitions (judgment tier, non-authoritative verdicts)

| Plan | Prohibition | LLM verdict | Flagged |
|------|-------------|-------------|---------|
| 02-09 | Must not hold a RefCell/UnsafeCell borrow across a callback | holds (was likely violated; fixed by 02-21) | no |
| 02-21 | Must not change ObservableVector public signatures / notification semantics beyond the fix | holds | no |
| 02-01..02-20 (others) | all other declared prohibitions | holds / not contradicted (carried forward) | no |

### Human Verification Required

None. REVIEW-FIX marked the CR-01 ordering logic "requires human verification". Four deterministic ordering tests now exercise it (truth 11), and they pass.

### Gaps Summary

UAT gap G-02-1 is closed. The follow-on review bug CR-01 is fixed, and the test gap WR-01 is covered. All 11 must-haves are verified: the 5 roadmap success criteria, the 4 earlier gap-closure truths, and the two 02-21/CR-01 truths. The full suite and every gate are green at HEAD (7ef9521). The remaining open review items are non-blocking (IN-01, WR-04..WR-15 and others in 02-REVIEW-DISPOSITION.md) and are not tied to any must-have.

---

_Verified: 2026-12-16T16:40:22Z_
_Verifier: Claude (gsd-verifier)_

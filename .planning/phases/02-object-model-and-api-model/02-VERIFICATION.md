---
phase: 02-object-model-and-api-model
verified: 2026-12-16T15:51:43Z
status: human_needed
score: 9/9 must-haves verified
covered_files: [".github/workflows/ci.yml",".planning/phases/02-object-model-and-api-model/02-01-PLAN.md",".planning/phases/02-object-model-and-api-model/02-01-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-02-PLAN.md",".planning/phases/02-object-model-and-api-model/02-02-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-03-PLAN.md",".planning/phases/02-object-model-and-api-model/02-03-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-04-PLAN.md",".planning/phases/02-object-model-and-api-model/02-04-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-05-PLAN.md",".planning/phases/02-object-model-and-api-model/02-05-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-06-PLAN.md",".planning/phases/02-object-model-and-api-model/02-06-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-07-PLAN.md",".planning/phases/02-object-model-and-api-model/02-07-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-08-PLAN.md",".planning/phases/02-object-model-and-api-model/02-08-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-09-PLAN.md",".planning/phases/02-object-model-and-api-model/02-09-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-10-PLAN.md",".planning/phases/02-object-model-and-api-model/02-10-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-11-PLAN.md",".planning/phases/02-object-model-and-api-model/02-11-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-12-PLAN.md",".planning/phases/02-object-model-and-api-model/02-12-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-13-PLAN.md",".planning/phases/02-object-model-and-api-model/02-13-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-14-PLAN.md",".planning/phases/02-object-model-and-api-model/02-14-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-15-PLAN.md",".planning/phases/02-object-model-and-api-model/02-15-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-16-PLAN.md",".planning/phases/02-object-model-and-api-model/02-16-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-17-PLAN.md",".planning/phases/02-object-model-and-api-model/02-17-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-18-PLAN.md",".planning/phases/02-object-model-and-api-model/02-18-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-19-PLAN.md",".planning/phases/02-object-model-and-api-model/02-19-SUMMARY.md",".planning/phases/02-object-model-and-api-model/02-20-PLAN.md",".planning/phases/02-object-model-and-api-model/02-20-SUMMARY.md","Cargo.lock","Cargo.toml","api/model/ids.lock","api/model/uno-api.json","api/sources/SOURCES.md","api/sources/defaults-check.md","api/sources/defaults.json","api/sources/idl-check.md","api/sources/overrides.json","api/sources/xamlom.json","apps/hello/Cargo.toml","bindings/c/uno.h","bindings/c/uno_generic.h","crates/uno-base/Cargo.toml","crates/uno-base/src/foreign.rs","crates/uno-base/src/lib.rs","crates/uno-base/src/refcount.rs","crates/uno-base/tests/lifetime.rs","crates/uno-capi/Cargo.toml","crates/uno-capi/cbindgen.toml","crates/uno-capi/src/exports.rs","crates/uno-capi/src/handles.rs","crates/uno-capi/src/lib.rs","crates/uno-capi/src/status.rs","crates/uno-capi/tests/capi.rs","crates/uno-capi/tests/threads.rs","crates/uno-dispatch/Cargo.toml","crates/uno-dispatch/src/dispatcher_queue.rs","crates/uno-dispatch/src/dispatcher_timer.rs","crates/uno-dispatch/src/lib.rs","crates/uno-dispatch/tests/dispatch.rs","crates/uno-element/Cargo.toml","crates/uno-element/src/activation.rs","crates/uno-element/src/canvas.rs","crates/uno-element/src/content_control.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/control.rs","crates/uno-element/src/dependency_object_collection.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/item_collection.rs","crates/uno-element/src/lib.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/namescope/mod.rs","crates/uno-element/src/namescope/name_scope_root.rs","crates/uno-element/src/namescope/name_scope_table.rs","crates/uno-element/src/namescope/name_scope_table_entry.rs","crates/uno-element/src/namescope/standard_name_scope_table.rs","crates/uno-element/src/namescope/template_name_scope_table.rs","crates/uno-element/src/namescope/template_namescope.rs","crates/uno-element/src/observable_vector.rs","crates/uno-element/src/panel.rs","crates/uno-element/src/routed_event.rs","crates/uno-element/src/routed_event_args.rs","crates/uno-element/src/text_block.rs","crates/uno-element/src/ui_element.rs","crates/uno-element/src/ui_element_collection.rs","crates/uno-element/src/user_control.rs","crates/uno-element/src/visual_tree_helper.rs","crates/uno-element/tests/activation.rs","crates/uno-element/tests/collections.rs","crates/uno-element/tests/inheritance.rs","crates/uno-element/tests/lifetime.rs","crates/uno-element/tests/loaded_order.rs","crates/uno-element/tests/namescope.rs","crates/uno-element/tests/routed.rs","crates/uno-element/tests/tree.rs","crates/uno-host/Cargo.toml","crates/uno-host/src/lib.rs","crates/uno-meta/Cargo.toml","crates/uno-meta/src/dynamic_metadata.rs","crates/uno-meta/src/generated.rs","crates/uno-meta/src/lib.rs","crates/uno-meta/src/metadata_api.rs","crates/uno-meta/tests/meta.rs","crates/uno-props/Cargo.toml","crates/uno-props/src/class_vtable.rs","crates/uno-props/src/dependency_object.rs","crates/uno-props/src/dependency_property.rs","crates/uno-props/src/inherited_properties.rs","crates/uno-props/src/lib.rs","crates/uno-props/src/modified_value.rs","crates/uno-props/src/property_system.rs","crates/uno-props/src/solid_color_brush.rs","crates/uno-props/src/text_formatting.rs","crates/uno-props/src/theming.rs","crates/uno-props/src/value.rs","crates/uno-props/tests/attached.rs","crates/uno-props/tests/parent.rs","crates/uno-props/tests/precedence.rs","crates/uno-props/tests/reentrancy.rs","crates/uno-props/tests/store.rs","crates/uno-types/Cargo.toml","crates/uno-types/src/color_conversions.rs","crates/uno-types/src/corner_radius.rs","crates/uno-types/src/duration.rs","crates/uno-types/src/geometry.rs","crates/uno-types/src/grid_length.rs","crates/uno-types/src/key_time.rs","crates/uno-types/src/known_colors.rs","crates/uno-types/src/lib.rs","crates/uno-types/src/matrix.rs","crates/uno-types/src/string_conversions.rs","crates/uno-types/src/types.rs","crates/uno-types/src/uri.rs","crates/uno-types/tests/converters.rs","spikes/s06-reentrancy/README.md","spikes/s08-api-model/README.md","tests/c/capi_harness.c","tests/c/header_smoke.c","tools/api-gen/Cargo.toml","tools/api-gen/src/lib.rs","tools/api-gen/tests/model.rs","tools/defaults-extract/README.md","tools/defaults-extract/defaults.cs","tools/xamlom-extract/Program.cs","tools/xamlom-extract/README.md","tools/xamlom-extract/XamlomExtract.csproj","tools/xamlom-extract/run.ps1","tools/xamlom-extract/upstream/Directory.Build.props","tools/xamlom-extract/upstream/OM/OM.csproj","tools/xamlom-extract/upstream/XamlOM.AutoSuggestBox/XamlOM.AutoSuggestBox.csproj","tools/xamlom-extract/upstream/XamlOM.Controls/XamlOM.Controls.csproj","tools/xamlom-extract/upstream/XamlOM.ExCore/XamlOM.ExCore.csproj","tools/xamlom-extract/upstream/XamlOM/XamlOM.csproj","tools/xtask/Cargo.toml","tools/xtask/src/capi.rs","tools/xtask/src/main.rs","tools/xtask/src/port_status.rs","tools/xtask/src/stub_gate.rs","tracking/README.md","tracking/deviations/02-03-converter-winui-differs.md","tracking/deviations/02-08-default-values.md","tracking/deviations/02-09-store-winui-differs.md","tracking/deviations/02-11-reentrant-notification-queued.md","tracking/deviations/02-13-iterative-enter-leave.md","tracking/deviations/02-13-removed-handler-skipped.md","tracking/deviations/02-13-routed-raise-not-live.md","tracking/deviations/02-16-duplicate-name-error.md","tracking/deviations/02-20-unset-value-is-clear-value.md","tracking/deviations/README.md","tracking/upstream-tests/README.md","tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.AttachedPropagation.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyPropertyDetailsCollection.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json","tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_Matrix.cs.json"]
covered_digest: "v4:sha256:2fad318bce95c8605f83fe7f4dfaec780efd530da0186d8a4907dfaf3f3e8c91"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 5/9
  gaps_closed:
    - "The element tree keeps WinUI's parent invariants: content that already has a parent, or that is the host or one of its ancestors, is rejected, so no element becomes its own ancestor and no strong parent cycle forms (TREE-01, OBJM-09)"
    - "A freed handle always reports UNO_ERR_STALE_HANDLE and a posted release can never release an unrelated live object (ABI-01, SC-5 stale-handle guarantee)"
    - "The cross-DP text formatting family (FontSize, FontFamily, FontWeight, FontStyle, FontStretch, Foreground, CharacterSpacing, text scale) inherits from Control to a TextBlock inside it (02-15 must-have, OBJM-05 'text scale')"
    - "Every upstream test owned by a Phase 2 plan is ported or re-dispositioned, and the tracker captures every upstream test from source (TOOL-01, TOOL-02)"
  gaps_remaining: []
  regressions: []
prohibitions:
  - plan: "02-09"
    statement: "Must not hold a RefCell/UnsafeCell borrow of any object across a callback (ADR 0003, ARCHITECTURE §7.7 rule 5)"
    verdict: "likely violated"
    flagged: true
    verification: judgment
    note: "unverified-prohibition — human review recommended. REVIEW WR-03 (open): ObservableVector drops removed/replaced Values (which may run Foreign release callbacks) while the items RefCell borrow is held (observable_vector.rs remove_at/set_at/clear/replace_all)."
human_verification:
  - test: "Resolve the flagged 02-09 prohibition (REVIEW WR-03): confirm whether dropping a removed or replaced Value while ObservableVector's items RefCell borrow is held can run a Foreign release callback that re-enters the collection and panics"
    expected: "Either the release is shown to be deferred until after the borrow ends (e.g. displaced Values returned and dropped by the caller, as property_system.rs update() does), or the prohibition is accepted as a known deviation / scheduled for a fix"
    why_human: "Judgment-tier prohibition with no deterministic failing test; the path is reachable only when a Value::Foreign or last-strong-object item is removed from a collection"
---

# Phase 2: Object Model and API Model Verification Report

**Phase Goal:** A single non-generic object model (class model, value-precedence property store with the animation level, trees, routed events, pump-driven dispatcher) exists, generated from one API model, with the projection day-one rules built in and tracking tooling guarding every ported file.
**Verified:** 2026-12-16T15:51:43Z
**Status:** human_needed
**Re-verification:** Yes — after gap closure (plans 02-17..02-20 and review fixes 5cba5de/588aca6/f9c04ba)

## Goal Achievement

All five roadmap success criteria and all four previously failed must-haves are now verified in the codebase by tests and gates I ran myself. The workspace test suite passed 363 tests with 0 failures and 0 ignored; every gate (`stub-gate`, `port-status --check`, `api-gen check`, `capi-header-check`, `capi-harness`) exited 0. One judgment-tier prohibition from plan 02-09 is still likely violated (REVIEW WR-03, open) and is flagged for human review — `unverified-prohibition — human review recommended`. That flag is why the status is `human_needed`, not `passed`.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC-1: one property set from every source (default, inherited, style/template, local, animation), cleared in turn, effective value and callback order match the matrix, incl. attached and inheritance of DataContext, FlowDirection, font properties, RequestedTheme | ✓ VERIFIED | Regression: `precedence_matrix_values_sources_and_callbacks` (uno-props/tests/precedence.rs), `matrix_inherited_property_precedence_and_callbacks` (uno-element/tests/inheritance.rs), attached.rs, three theme-walk tests — all pass in the 363-test workspace run. |
| 2 | SC-2: type created by name from generated static tables with no startup registration; Thickness "1,2", GridLength, brush-from-string, geometry path convert; observable collection notifies an observer | ✓ VERIFIED | Regression: activation reads `uno_meta::generated::TYPES_BY_NAME` + static `VTABLES`; no lazy_static/OnceLock/ctor in crates/; converters.rs, store.rs `SolidColorBrush::from_string`, collections.rs — all pass. |
| 3 | SC-3: cross-thread work and DispatcherTimer ticks run only inside pump on a fake clock; dropping a 10k-node tree returns live-object counters to baseline with no strong cycles | ✓ VERIFIED | Regression: dispatch.rs tests; uno-element/tests/lifetime.rs 10k wide/deep teardown tests — all pass. |
| 4 | SC-4: Loaded/Unloaded/enter/leave in WinUI order; FindName per template and UserControl scope; routed event bubbles, honours Handled, reaches handledEventsToo | ✓ VERIFIED | Regression: loaded_order.rs (11 tests), namescope.rs, routed.rs — all pass. |
| 5 | SC-5: C harness built only against the generated header creates, sets/gets by stable ID, stores a Foreign custom value, receives a change callback, gets stale-handle status; tracker reports members/tests/passing per file; CI rejects todo!/unimplemented!/unwaived #[ignore] | ✓ VERIFIED | `cargo xtask capi-harness`: 20/20 ok; `cargo xtask capi-header-check`: ok; `cargo xtask port-status --check`: exit 0 with per-file columns; `cargo xtask stub-gate`: exit 0; api-gen check: exit 0. |
| 6 | Parent invariants: no already-parented or cyclic content (TREE-01, OBJM-09) | ✓ VERIFIED | Gap closed. `ClassVTable::validate_set` runs from `check_writable` and `set_animated_value` before any store mutation (property_system.rs:338-353, 545-552). `validate_content` refuses self/ancestor (`PropertyError::Cycle`) and different-parent (`PropertyError::AlreadyParented`) in content_control.rs:67-108 and user_control.rs:58-69. `UIElementCollection` removals use `detach_child` (owner-guarded) in remove_at/remove_at_end/clear/replace_all and set_at. Passing tests: `content_control_rejects_itself_as_content`, `content_control_rejects_an_ancestor_as_content` (A.Content=B then B.Content=A), `user_control_rejects_itself_and_an_ancestor_as_content`, `content_rejects_an_element_already_in_a_panel`, `content_set_again_to_the_same_element_succeeds`, `content_cycle_through_panel_children_is_rejected`, `collection_removal_clears_parent_only_when_owner` (tree.rs), `live_clear_without_a_dispatcher_queue_returns_an_error` (loaded_order.rs), `set_object_content_to_itself_returns_invalid_argument` (capi.rs). |
| 7 | Freed handle always stale, posted release never hits an unrelated object (ABI-01) | ✓ VERIFIED | Gap closed. `OWNERS` is one process-wide `SlotMap<DefaultKey, ThreadId>` minting every handle (handles.rs:55,109-129); `POST_RELEASE` entries carry the owning `ThreadId` and `drain_post_release` returns only the caller's entries (handles.rs:60,185-224); per-thread strong table is a `SparseSecondaryMap` (review WR-01 fix). `key_of` rejects handle 0 and non-canonical handles as stale (handles.rs:100-106; review CR-01 fix). Passing tests: threads.rs `handles_are_unique_across_ui_threads`, `a_handle_from_another_ui_thread_is_stale`, `posted_release_is_applied_only_by_the_owning_thread`, `posting_a_released_handle_is_a_no_op`; capi.rs `null_handle_is_stale_and_leaves_first_object_alive`, `post_release_from_other_thread_frees_at_next_pump`. |
| 8 | Text formatting family includes text scale (02-15 truth, OBJM-05) | ✓ VERIFIED | Gap closed. `TextFamily::IsTextScaleFactorEnabled` with five-owner `family_of` mapping and `corresponding_property` arms (text_formatting.rs:58,100-104,230-244); assignability-based owner checks and all eight RichTextBlock families (review WR-09/WR-02 fixes). Passing tests: `is_text_scale_factor_enabled_cross_dp_inherits_from_control_to_textblock` (inheritance.rs:187), `is_text_scale_factor_enabled_maps_every_owner`, `text_element_subtypes_resolve_family_properties`, `rich_text_block_resolves_all_family_properties`. |
| 9 | Every Phase 2-owned upstream test ported or re-dispositioned; tracker captures every test (TOOL-01/02) | ✓ VERIFIED | Gap closed. Zero `awaiting:02-*` dispositions remain (only phase4/5/6/7/milestone2 tokens, none matching a completed plan); no `undecided`; `When_Set_Parent` ported (uno-props/tests/parent.rs); `Given_DependencyObjectCollection.When_ReplaceRange_Mutates_Then_Indexed_Walk_Is_Invalidated` is now captured and dispositioned; `UnsetValue` deviation recorded (tracking/deviations/02-20-unset-value-is-clear-value.md). `extract_csharp_tests` scans past any attribute run (port_status.rs:277-296); `completed_plan_ids` + `run_check` reject `awaiting:<token>` naming a completed plan (port_status.rs:535-556,739-744). Passing tests: `extracts_test_after_many_attribute_lines`, `awaiting_a_completed_plan_is_a_violation`; `cargo xtask port-status --check` exit 0. |

**Score:** 9/9 truths verified (0 present, behavior-unverified)

### Deferred Items

None. All Phase 2 requirements are claimed by plans and verified; later-phase `awaiting:` tokens point at Phase 3–7 or milestone 2 work, not at missing Phase 2 deliverables.

### Advisory (New Scope, Unevidenced)

None. No new Step 7 findings were raised in this pass. The 20 open non-blocking review findings (CR-02, WR-03..WR-15, IN-01..IN-06) are recorded in `02-REVIEW-DISPOSITION.md`; the three in-scope review findings from the incremental review (CR-01 handle 0, WR-01 SparseSecondaryMap, WR-02 RichTextBlock) are fixed by commits 5cba5de, 588aca6, f9c04ba.

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/uno-meta/src/generated.rs` | static TYPES/PROPS tables from the API model | ✓ VERIFIED | `api-gen check` exit 0 (no drift) |
| `api/model/uno-api.json`, `ids.lock` | one API model with stable IDs + fingerprint | ✓ VERIFIED | fingerprint in `bindings/c/uno.h`; header check ok |
| `crates/uno-props/src/{property_system,dependency_object,inherited_properties,text_formatting,theming}.rs` | precedence store, inheritance, theme walk, validation hook | ✓ VERIFIED | `validate_class` wired into `check_writable`/`set_animated_value`; text scale + RichTextBlock family mapping present |
| `crates/uno-element/src/*` | trees, live tree, routed events, name scopes, collections, activation, content validation | ✓ VERIFIED | content hosts validate before mutation; collection removals owner-guarded |
| `crates/uno-dispatch`, `crates/uno-host` | pump-driven DispatcherQueue/Timer | ✓ VERIFIED | tests pass |
| `crates/uno-capi`, `bindings/c/*.h`, `tests/c/capi_harness.c` | C slice + harness | ✓ VERIFIED | 20/20 harness checks; threads.rs + capi.rs handle tests pass |
| `tools/xtask/src/{stub_gate,port_status,capi}.rs` | gates and tracker | ✓ VERIFIED | attribute-skipping extractor, completed-plan awaiting gate; 35 xtask tests pass |
| `tracking/deviations/*.md` | deviations register | ✓ VERIFIED | 9 entries incl. 02-20 unset-value deviation with upstream citation |
| `crates/uno-capi/tests/threads.rs`, `crates/uno-props/tests/parent.rs` | gap-closure regression tests | ✓ VERIFIED | exist and pass |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| activation.rs | uno-meta generated tables | `TYPES_BY_NAME` + static `VTABLES` | WIRED | verified in prior pass; regression green |
| capi_harness.c | uno-capi staticlib | only `bindings/c` include dir | WIRED | `cargo xtask capi-harness` 20/20 ok |
| property_system.rs `check_writable`/`set_animated_value` | class `validate_set` | `validate_class` before store mutation | WIRED | refuses write, fires nothing |
| ContentControl/UserControl vtable | `validate_content` | `validate_set` hook | WIRED | self/ancestor/already-parented refused from Rust and C |
| `handles::insert` / `post_release` | `OWNERS` process-wide slotmap | owner `ThreadId` tag | WIRED | foreign handles stale; posted releases owner-routed |
| live_tree.rs | theming.rs | enter applies parent theme synchronously | WIRED | test passes |
| inherited_properties.rs | dependency_object.rs parent() | lazy walk | WIRED | text-scale cross-DP test passes |
| ci.yml | stub-gate / port-status / api-gen / capi gates | push to main + dispatch | WIRED | no pull_request trigger (REVIEW WR-14, open warning) |

### Data-Flow Trace (Level 4)

Not applicable: library crates, nothing rendered.

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Whole workspace | `cargo test --workspace --no-fail-fast` (run once) | 363 passed, 0 failed, 0 ignored | PASS |
| Stub gate | `cargo xtask stub-gate` | exit 0 | PASS |
| Tracker check | `cargo xtask port-status --check --test-log <saved log>` | exit 0, no violations | PASS |
| Model drift | `cargo run -q -p api-gen -- check` | exit 0 | PASS |
| Header drift | `cargo xtask capi-header-check` | ok | PASS |
| C harness | `cargo xtask capi-harness` | 20/20 ok | PASS |
| Content cycle / validation tests | `cargo test -p uno-element --test tree --test loaded_order` | 21 + 11 passed | PASS |
| Text scale inheritance | `cargo test -p uno-element --test inheritance` | 18 passed | PASS |
| Handle thread tests | `cargo test -p uno-capi` | 13 + 4 passed | PASS |
| Text formatting unit tests | `cargo test -p uno-props text_formatting` | 3 passed | PASS |
| Ported When_Set_Parent | `cargo test -p uno-props --test parent` | 1 passed | PASS |

Clippy and Miri were not re-run in this pass (reported green by the gap-closure plans).

### Probe Execution

No `scripts/*/tests/probe-*.sh` exist and no plan declares one. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| OBJM-01 | 02-07, 02-12 | Runtime type metadata + activation by name | ✓ SATISFIED | activation from static tables; tests pass |
| OBJM-02 | 02-10 | DependencyObject/Property with full precedence stack incl. animation | ✓ SATISFIED | precedence matrix tests pass |
| OBJM-03 | 02-08, 02-09, 02-10 | Property metadata, callbacks, ReadLocalValue, ClearValue, GetAnimationBaseValue, RegisterPropertyChangedCallback | ✓ SATISFIED | store/precedence tests pass |
| OBJM-04 | 02-15 | Attached properties | ✓ SATISFIED | attached.rs passes |
| OBJM-05 | 02-15, 02-19 | Inherited properties incl. text scale | ✓ SATISFIED | `is_text_scale_factor_enabled_cross_dp_inherits_from_control_to_textblock` + family unit tests pass |
| OBJM-06 | 02-03, 02-09 | Value types and string converters, brush-from-string | ✓ SATISFIED | converters.rs, store.rs pass |
| OBJM-07 | 02-11 | Collections with change notifications | ✓ SATISFIED | collections.rs passes (see WR-03 prohibition flag) |
| OBJM-08 | 02-05 | Dispatcher / thread affinity | ✓ SATISFIED | dispatch.rs passes |
| OBJM-09 | 02-04, 02-13, 02-17 | Lifetime and ownership: parent links, weak refs, cycle-free handlers | ✓ SATISFIED | 10k teardown tests pass; content parent invariants enforced and tested |
| TREE-01 | 02-12, 02-13, 02-17 | Logical/visual trees, VisualTreeHelper, Parent, Loaded/Unloaded/enter/leave ordering | ✓ SATISFIED | loaded_order.rs, tree.rs pass; content validation wired |
| TREE-02 | 02-16 | Name scopes / FindName | ✓ SATISFIED | namescope.rs passes |
| TREE-03 | 02-13 | Routed events bubbling, Handled, OriginalSource, handledEventsToo | ✓ SATISFIED | routed.rs passes |
| ABI-01 | 02-02, 02-06, 02-08, 02-14, 02-18 | Stable C ABI, opaque handles, stable IDs, model fingerprint, generated bindings | ✓ SATISFIED | capi harness 20/20; owner-keyed handles and null-handle rejection tested |
| ABI-03 | 02-09, 02-14 | Host-defined custom DPs, extensible Value with Foreign | ✓ SATISFIED | capi harness register_foreign_property / foreign_released_once ok |
| TOOL-01 | 02-01, 02-20 | Upstream tests ported with each file; no todo!() stubs | ✓ SATISFIED | no todo!/unimplemented!/unignored ignore; no stale 02-* awaiting; When_Set_Parent ported |
| TOOL-02 | 02-01, 02-20 | Per-file port tracking from source, todo!/ignore gate, deviations register | ✓ SATISFIED | port-status --check exit 0; extractor + completed-plan gate tests pass |

All 16 requirement IDs appear in at least one plan's `requirements` field; no orphaned requirements. REQUIREMENTS.md marks all 16 Complete.

### Decision Coverage

All trackable CONTEXT.md decisions are honored by shipped artifacts. (13/13; `check.decision-coverage-verify` exit 0, `not_honored: []`.)

### Test Quality Audit

| Test File | Linked Req | Active | Skipped | Circular | Assertion Level | Verdict |
|-----------|-----------|--------|---------|----------|-----------------|---------|
| crates/uno-element/tests/tree.rs | TREE-01, OBJM-09 | 21 | 0 | No | Behavioral | PASS |
| crates/uno-element/tests/loaded_order.rs | TREE-01 | 11 | 0 | No | Behavioral | PASS |
| crates/uno-element/tests/inheritance.rs | OBJM-05 | 18 | 0 | No | Value / Behavioral | PASS |
| crates/uno-capi/tests/capi.rs | ABI-01, ABI-03 | 13 | 0 | No | Behavioral | PASS |
| crates/uno-capi/tests/threads.rs | ABI-01 | 4 | 0 | No | Behavioral | PASS |
| crates/uno-props/src/text_formatting.rs (tests) | OBJM-05 | 3 | 0 | No | Value | PASS |
| crates/uno-props/tests/parent.rs | TOOL-01 | 1 | 0 | No | Value | PASS |
| tools/xtask/src/port_status.rs (tests) | TOOL-02 | 35 (suite) | 0 | No | Value / Behavioral | PASS |

**Disabled tests on requirements:** 0 — no `#[ignore]` anywhere in crates/, tools/ or tests/.
**Circular patterns detected:** 0 — expected values come from upstream tests and WinUI citations, not from the system under test.
**Insufficient assertions:** 0.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| crates/uno-element/src/observable_vector.rs | 137-235 | `Value` dropped while `items` RefCell borrow held (remove_at/set_at/clear/replace_all) | Warning (judgment-tier prohibition flag, not a blocker) | REVIEW WR-03: a `Foreign` release callback may re-enter and panic; 02-09 prohibition likely violated — see Human Verification |
| .github/workflows/ci.yml | 3-6 | no pull_request trigger, no job timeouts | Warning | REVIEW WR-14, open in disposition |
| (other open review findings) | | REVIEW CR-02, WR-04..WR-15, IN-01..IN-06 | Warning | open in 02-REVIEW-DISPOSITION.md; none tied to a failed must-have |

No `TBD`/`FIXME`/`XXX` debt markers in crates/, tools/ or tests/ (the only `XXX` grep hit is the literal `\uXXXX` in a comment in tools/xtask/src/image_diff.rs, not a debt marker). No `todo!()`/`unimplemented!()`/`#[ignore]`; no `lazy_static`/`OnceLock` startup registration in crates/.

### Prohibitions (judgment tier, non-authoritative verdicts)

| Plan | Prohibition | LLM verdict | Flagged |
|------|-------------|-------------|---------|
| 02-09 | Must not hold a RefCell/UnsafeCell borrow of any object across a callback | **likely violated** | yes — `unverified-prohibition — human review recommended` |
| 02-01, 02-02, 02-03, 02-04, 02-05, 02-06, 02-07, 02-08, 02-10, 02-11, 02-12, 02-13, 02-14, 02-15, 02-16 | (all other declared prohibitions) | holds / not contradicted | no |

Carried forward from the prior verification; the 02-09 prohibition remains flagged because REVIEW WR-03 is still open and the code path is unchanged since the prior pass (`git log --since=2026-12-16T07:30:00Z -- crates/uno-element/src/observable_vector.rs` is empty).

### Human Verification Required

1. **Resolve the 02-09 borrow-across-callback prohibition (REVIEW WR-03)**
   **Test:** Confirm whether dropping a removed or replaced `Value` while `ObservableVector`'s `items` RefCell borrow is held (`remove_at`, `set_at`, `clear`, `replace_all`) can run a `Foreign` release callback that re-enters the collection and panics.
   **Expected:** Either show the release is deferred until after the borrow ends (e.g. displaced `Value`s returned and dropped by the caller, as `property_system.rs::update` does), or accept the prohibition as a recorded deviation / schedule a fix.
   **Why human:** Judgment-tier prohibition with no deterministic failing test; the path is reachable only when a `Value::Foreign` (or last-strong-object) item is removed from a collection.

### Gaps Summary

All four gaps from the previous verification are closed and verified in the code and by passing tests:

1. **Tree invariant (CR-01)** — closed by plan 02-17: pre-mutation `validate_set` rejects self/ancestor/already-parented content; collection removals are owner-guarded.
2. **ABI handle safety (CR-02)** — closed by plan 02-18: process-wide handle issuer, owner-routed post-release queue, `SparseSecondaryMap` per-thread table; null-handle rejection added by review fix 5cba5de.
3. **OBJM-05 text scale** — closed by plan 02-19: `IsTextScaleFactorEnabled` in the text-formatting family, plus WR-09/WR-02 assignability and RichTextBlock fixes.
4. **Tracking integrity (TOOL-01/02)** — closed by plan 02-20: attribute-skipping extractor, completed-plan awaiting gate, all stale dispositions ported/re-dispositioned, deviation recorded.

No failed truths, missing/stub artifacts, or unwired links remain. Status is `human_needed` only because one judgment-tier prohibition (02-09, REVIEW WR-03) is flagged for human review; all automated evidence is green.

---

_Verified: 2026-12-16T15:51:43Z_
_Verifier: Claude (gsd-verifier)_

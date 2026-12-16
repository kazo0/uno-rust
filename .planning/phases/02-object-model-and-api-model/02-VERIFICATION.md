---
phase: 02-object-model-and-api-model
verified: 2026-12-16T07:30:00Z
status: gaps_found
score: 5/9 must-haves verified
covered_files: [".github/workflows/ci.yml", ".planning/phases/02-object-model-and-api-model/02-01-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-01-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-02-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-02-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-03-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-03-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-04-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-04-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-05-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-05-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-06-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-06-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-07-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-07-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-08-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-08-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-09-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-09-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-10-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-10-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-11-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-11-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-12-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-12-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-13-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-13-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-14-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-14-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-15-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-15-SUMMARY.md", ".planning/phases/02-object-model-and-api-model/02-16-PLAN.md", ".planning/phases/02-object-model-and-api-model/02-16-SUMMARY.md", "Cargo.lock", "Cargo.toml", "api/model/ids.lock", "api/model/uno-api.json", "api/sources/SOURCES.md", "api/sources/defaults-check.md", "api/sources/defaults.json", "api/sources/idl-check.md", "api/sources/overrides.json", "api/sources/xamlom.json", "apps/hello/Cargo.toml", "bindings/c/uno.h", "bindings/c/uno_generic.h", "crates/uno-base/Cargo.toml", "crates/uno-base/src/foreign.rs", "crates/uno-base/src/lib.rs", "crates/uno-base/src/refcount.rs", "crates/uno-base/tests/lifetime.rs", "crates/uno-capi/Cargo.toml", "crates/uno-capi/cbindgen.toml", "crates/uno-capi/src/exports.rs", "crates/uno-capi/src/handles.rs", "crates/uno-capi/src/lib.rs", "crates/uno-capi/src/status.rs", "crates/uno-capi/tests/capi.rs", "crates/uno-dispatch/Cargo.toml", "crates/uno-dispatch/src/dispatcher_queue.rs", "crates/uno-dispatch/src/dispatcher_timer.rs", "crates/uno-dispatch/src/lib.rs", "crates/uno-dispatch/tests/dispatch.rs", "crates/uno-element/Cargo.toml", "crates/uno-element/src/activation.rs", "crates/uno-element/src/canvas.rs", "crates/uno-element/src/content_control.rs", "crates/uno-element/src/content_root.rs", "crates/uno-element/src/control.rs", "crates/uno-element/src/dependency_object_collection.rs", "crates/uno-element/src/event_manager.rs", "crates/uno-element/src/framework_element.rs", "crates/uno-element/src/item_collection.rs", "crates/uno-element/src/lib.rs", "crates/uno-element/src/live_tree.rs", "crates/uno-element/src/namescope/mod.rs", "crates/uno-element/src/namescope/name_scope_root.rs", "crates/uno-element/src/namescope/name_scope_table.rs", "crates/uno-element/src/namescope/name_scope_table_entry.rs", "crates/uno-element/src/namescope/standard_name_scope_table.rs", "crates/uno-element/src/namescope/template_name_scope_table.rs", "crates/uno-element/src/namescope/template_namescope.rs", "crates/uno-element/src/observable_vector.rs", "crates/uno-element/src/panel.rs", "crates/uno-element/src/routed_event.rs", "crates/uno-element/src/routed_event_args.rs", "crates/uno-element/src/text_block.rs", "crates/uno-element/src/ui_element.rs", "crates/uno-element/src/ui_element_collection.rs", "crates/uno-element/src/user_control.rs", "crates/uno-element/src/visual_tree_helper.rs", "crates/uno-element/tests/activation.rs", "crates/uno-element/tests/collections.rs", "crates/uno-element/tests/inheritance.rs", "crates/uno-element/tests/lifetime.rs", "crates/uno-element/tests/loaded_order.rs", "crates/uno-element/tests/namescope.rs", "crates/uno-element/tests/routed.rs", "crates/uno-element/tests/tree.rs", "crates/uno-host/Cargo.toml", "crates/uno-host/src/lib.rs", "crates/uno-meta/Cargo.toml", "crates/uno-meta/src/dynamic_metadata.rs", "crates/uno-meta/src/generated.rs", "crates/uno-meta/src/lib.rs", "crates/uno-meta/src/metadata_api.rs", "crates/uno-meta/tests/meta.rs", "crates/uno-props/Cargo.toml", "crates/uno-props/src/class_vtable.rs", "crates/uno-props/src/dependency_object.rs", "crates/uno-props/src/dependency_property.rs", "crates/uno-props/src/inherited_properties.rs", "crates/uno-props/src/lib.rs", "crates/uno-props/src/modified_value.rs", "crates/uno-props/src/property_system.rs", "crates/uno-props/src/solid_color_brush.rs", "crates/uno-props/src/text_formatting.rs", "crates/uno-props/src/theming.rs", "crates/uno-props/src/value.rs", "crates/uno-props/tests/attached.rs", "crates/uno-props/tests/precedence.rs", "crates/uno-props/tests/reentrancy.rs", "crates/uno-props/tests/store.rs", "crates/uno-types/Cargo.toml", "crates/uno-types/src/color_conversions.rs", "crates/uno-types/src/corner_radius.rs", "crates/uno-types/src/duration.rs", "crates/uno-types/src/geometry.rs", "crates/uno-types/src/grid_length.rs", "crates/uno-types/src/key_time.rs", "crates/uno-types/src/known_colors.rs", "crates/uno-types/src/lib.rs", "crates/uno-types/src/matrix.rs", "crates/uno-types/src/string_conversions.rs", "crates/uno-types/src/types.rs", "crates/uno-types/src/uri.rs", "crates/uno-types/tests/converters.rs", "spikes/s06-reentrancy/README.md", "spikes/s08-api-model/README.md", "tests/c/capi_harness.c", "tests/c/header_smoke.c", "tools/api-gen/Cargo.toml", "tools/api-gen/src/lib.rs", "tools/api-gen/tests/model.rs", "tools/defaults-extract/README.md", "tools/defaults-extract/defaults.cs", "tools/xamlom-extract/Program.cs", "tools/xamlom-extract/README.md", "tools/xamlom-extract/XamlomExtract.csproj", "tools/xamlom-extract/run.ps1", "tools/xamlom-extract/upstream/Directory.Build.props", "tools/xamlom-extract/upstream/OM/OM.csproj", "tools/xamlom-extract/upstream/XamlOM.AutoSuggestBox/XamlOM.AutoSuggestBox.csproj", "tools/xamlom-extract/upstream/XamlOM.Controls/XamlOM.Controls.csproj", "tools/xamlom-extract/upstream/XamlOM.ExCore/XamlOM.ExCore.csproj", "tools/xamlom-extract/upstream/XamlOM/XamlOM.csproj", "tools/xtask/Cargo.toml", "tools/xtask/src/capi.rs", "tools/xtask/src/main.rs", "tools/xtask/src/port_status.rs", "tools/xtask/src/stub_gate.rs", "tracking/README.md", "tracking/deviations/02-03-converter-winui-differs.md", "tracking/deviations/02-08-default-values.md", "tracking/deviations/02-09-store-winui-differs.md", "tracking/deviations/02-11-reentrant-notification-queued.md", "tracking/deviations/02-13-iterative-enter-leave.md", "tracking/deviations/02-13-removed-handler-skipped.md", "tracking/deviations/02-13-routed-raise-not-live.md", "tracking/deviations/02-16-duplicate-name-error.md", "tracking/deviations/README.md", "tracking/upstream-tests/README.md", "tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_Duration.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObjectCollection.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.AttachedPropagation.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DefaultValueProvider.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Propagation.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyPropertyDetailsCollection.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/RoutedEventTests/Given_TappedRoutedEvent.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_Foundation_Collections/Given_ObservableVector.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI/Given_Color.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/GridTests/Given_GridLength.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/EventsTests/Given_FrameworkElement_Event.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json", "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml_Media/Given_Matrix.cs.json"]
covered_digest: "v4:sha256:462db19d0e3176d75febed5abe1582dc87d700f18257723f71c236e10cde17ba"
behavior_unverified: 0
overrides_applied: 0
gaps:
  - truth: "The element tree keeps WinUI's parent invariants: content that already has a parent, or that is the host or one of its ancestors, is rejected, so no element becomes its own ancestor and no strong parent cycle forms (TREE-01, OBJM-09)"
    status: failed
    reason: "ContentControl/UserControl content hooks call set_parent on any UIElement with no parent or cycle check (REVIEW CR-01, still open). Verifier probe: ContentControl::set_content(cc, cc) returned Ok and cc became its own parent; clearing the content afterwards never returned (infinite parent walk, process had to be killed). Reachable from C via uno_set_object(cc, UNO_PROP_CONTENTCONTROL_CONTENT, cc)."
    artifacts:
      - path: "crates/uno-element/src/content_control.rs"
        issue: "sync_content_parent (lines 83-93) reparents unconditionally after the store mutation; nothing can refuse the set"
      - path: "crates/uno-element/src/user_control.rs"
        issue: "same path (lines 55-63)"
      - path: "crates/uno-element/src/ui_element_collection.rs"
        issue: "remove_at clears the parent link without checking the parent is the owner, so a stolen child loses its ContentControl link"
    missing:
      - "Pre-mutation validation hook (e.g. ClassVTable validate_set called from check_writable) that rejects already-parented and ancestor content, mirroring UIElementCollection::check_child"
      - "UIElementCollection removal clears the parent only when it is the owner"
      - "Regression tests: self-content, A.Content=B/B.Content=A, and content stolen from a Panel all return an error"
  - truth: "A freed handle always reports UNO_ERR_STALE_HANDLE and a posted release can never release an unrelated live object (ABI-01, SC-5 stale-handle guarantee)"
    status: failed
    reason: "POST_RELEASE is one process-wide Mutex<Vec<u64>> while HANDLES and UI_THREAD are thread-local and UI_THREADS explicitly admits several UI threads; uno_pump drains every posted handle into the caller's own slotmap, where the same (index, version) key can name an unrelated object (REVIEW CR-02, still open). Evidence is code reading of crates/uno-capi/src/handles.rs:41-151; the C harness only exercises one UI thread."
    artifacts:
      - path: "crates/uno-capi/src/handles.rs"
        issue: "process-global post-release queue drained into a per-thread handle table"
    missing:
      - "Either a single-UI-thread invariant (bind_ui_thread fails with UNO_ERR_WRONG_THREAD when another thread is bound) or a queue keyed by owning thread"
      - "A test with two initialized threads where a release posted for thread A's handle does not touch thread B's object"
  - truth: "The cross-DP text formatting family (FontSize, FontFamily, FontWeight, FontStyle, FontStretch, Foreground, CharacterSpacing, text scale) inherits from Control to a TextBlock inside it (02-15 must-have, OBJM-05 'text scale')"
    status: partial
    reason: "text_formatting.rs's TextFamily covers seven members but not IsTextScaleFactorEnabled, and no deviation records the omission. Verifier probe: with Control.IsTextScaleFactorEnabled=false on a UserControl, the TextBlock content still read TextBlock.IsTextScaleFactorEnabled=true, while CharacterSpacing in the same probe inherited correctly. WinUI carries it in TextFormatting::m_isTextScaleFactorEnabled and pulls the parent's value when the element's own DP is default (Control.cpp:179, framework.cpp:529, uielement.cpp:1131)."
    artifacts:
      - path: "crates/uno-props/src/text_formatting.rs"
        issue: "family_of has no IsTextScaleFactorEnabled arm (Control/TextBlock/TextElement/ContentPresenter/RichTextBlock)"
    missing:
      - "IsTextScaleFactorEnabled member in TextFamily with the per-owner mapping, plus a test like font_size_cross_dp_inherits_from_control_to_textblock"
      - "Or a tracking/deviations entry deferring it with a named later plan"
  - truth: "Every upstream test owned by a Phase 2 plan is ported or re-dispositioned, and the tracker captures every upstream test from source (TOOL-01, TOOL-02)"
    status: partial
    reason: "Eight upstream tests still carry dispositions that point at completed Phase 2 plans: 7 x 'awaiting:02-13:tree' in Given_DependencyObject.cs.json / Given_DependencyProperty.cs.json / Given_DependencyProperty.DefaultValueProvider.cs.json (e.g. When_Set_Parent, When_AddCallback_OnPropertyChanged, When_RemoveCallback_OnPropertyChanged) and 1 x 'awaiting:02-14:unset-value-sentinel'. Neither 02-13 nor 02-14 mentions them. Separately, the tracker's C# extractor looks only 6 lines past [TestMethod] (port_status.rs:282), so Given_DependencyObjectCollection.When_ReplaceRange_Mutates_Then_Indexed_Walk_Is_Invalidated is not in any inventory (02-11 SUMMARY). port-status --check passes with both, so the gate cannot see them."
    artifacts:
      - path: "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json"
        issue: "awaiting:02-13:tree after 02-13 completed"
      - path: "tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json"
        issue: "awaiting:02-13:tree and awaiting:02-14:unset-value-sentinel after both plans completed"
      - path: "tools/xtask/src/port_status.rs"
        issue: "6-line attribute lookahead drops tests with many [DataRow] lines; --check does not flag awaiting dispositions that name a completed plan"
    missing:
      - "Port or re-disposition the eight tests (the UnsetValue one can become n/a or awaiting the milestone-two projection with a deviation entry, since WinUI maps SetValue(UnsetValue) to ClearValue at the DXaml layer)"
      - "Extractor scans to the method signature instead of a fixed 6 lines; re-capture Given_DependencyObjectCollection.cs.json"
      - "port-status --check fails on 'awaiting:02-NN' when plan 02-NN has a SUMMARY"
---

# Phase 2: Object Model and API Model Verification Report

**Phase Goal:** A single non-generic object model (class model, value-precedence property store with the animation level, trees, routed events, pump-driven dispatcher) exists, generated from one API model, with the projection day-one rules built in and tracking tooling guarding every ported file.
**Verified:** 2026-12-16T07:30:00Z
**Status:** gaps_found
**Re-verification:** No, initial verification

## Goal Achievement

All five roadmap success criteria are met by tests and gates I ran myself. The object model is real and wired: the generated static tables, the precedence store, the trees, routed events, the dispatcher and the C slice all work end to end. Four must-haves fail. Two come from the open critical review findings: I reproduced CR-01 with a probe, and CR-02 is plain from the code. The other two are a text-scale gap in OBJM-05 and stale tracking dispositions under TOOL-01/02.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC-1: one property set from every source (default, inherited, style/template, local, animation), cleared in turn, effective value and callback order match the matrix, incl. attached and inheritance of DataContext, FlowDirection, font properties, RequestedTheme | VERIFIED | `precedence_matrix_values_sources_and_callbacks` (uno-props/tests/precedence.rs:112) walks BuiltInStyle/Style/Local/Animation set and clear with per-step (old,new) callbacks; `matrix_inherited_property_precedence_and_callbacks` (uno-element/tests/inheritance.rs:218) adds the inherited level and reverse clears; attached.rs covers Grid.Row/Canvas.Left; inheritance.rs covers DataContext, FlowDirection, FontSize/Foreground cross-DP and three theme-walk tests. All pass in the workspace run. |
| 2 | SC-2: type created by name from generated static tables with no startup registration; Thickness "1,2", GridLength, brush-from-string, geometry path convert; observable collection notifies an observer | VERIFIED | `activate` reads `uno_meta::generated::TYPES_BY_NAME` and the static `VTABLES` slice (activation.rs:55); no lazy_static/OnceLock/ctor in crates/. converters.rs has `thickness_one_two_maps_to_left_top_right_bottom`, GridLength, 12 geometry tests and a no-panic corpus; store.rs:366 tests `SolidColorBrush::from_string("Red")`; collections.rs tests vector-changed observers. |
| 3 | SC-3: cross-thread work and DispatcherTimer ticks run only inside pump on a fake clock; dropping a 10k-node tree returns live-object counters to baseline with no strong cycles | VERIFIED | dispatch.rs `cross_thread_try_enqueue_runs_only_in_pump_on_ui_thread`, `timer_ticks_at_interval_not_before_and_late_pump_fires_once`; uno-element/tests/lifetime.rs wide and deep 10k trees (deep on a 256 KiB stack) assert `live_objects() == baseline`. Miri on uno-base was reported green (not re-run here). |
| 4 | SC-4: Loaded/Unloaded/enter/leave in WinUI order; FindName per template and UserControl scope; routed event bubbles, honours Handled, reaches handledEventsToo | VERIFIED | loaded_order.rs (11 tests incl. pre-order enter, parent-first Unloaded, move between live parents); namescope.rs `template_instances_keep_separate_tables`, `user_control_scope_is_a_namescope_boundary`; routed.rs `routed_event_bubbles_leaf_to_root_with_original_source_handled_and_handled_events_too`. Deviations 02-13-routed-raise-not-live and 02-13-removed-handler-skipped are recorded with upstream citations. |
| 5 | SC-5: C harness built only against the generated header creates, sets/gets by stable ID, stores a Foreign custom value, receives a change callback, gets stale-handle status; tracker reports members/tests/passing per file; CI rejects todo!/unimplemented!/unwaived #[ignore] | VERIFIED | `cargo xtask capi-harness`: 20/20 checks ok incl. stale_handle, register_foreign_property, change_callback, foreign_released_once. Harness includes only `uno.h` (api-gen output) and `uno_generic.h` (cbindgen output). `cargo xtask port-status` prints the three columns per file. stub_gate.rs rejects `todo!`, `unimplemented!` and non-waiver ignores; ci.yml runs it with clippy, api-gen check, port-status --check, capi-header-check and capi-harness. |
| 6 | Parent invariants: no already-parented or cyclic content (TREE-01, OBJM-09) | FAILED | CR-01 reproduced (see gaps). |
| 7 | Freed handle always stale, posted release never hits an unrelated object (ABI-01) | FAILED | CR-02, process-global queue drained into per-thread tables (see gaps). |
| 8 | Text formatting family includes text scale (02-15 truth, OBJM-05) | FAILED (partial) | Probe: TextBlock.IsTextScaleFactorEnabled stays true under a Control set to false. |
| 9 | Every Phase 2-owned upstream test ported or re-dispositioned; tracker captures every test (TOOL-01/02) | FAILED (partial) | 8 stale `awaiting:02-13/02-14` dispositions; one test dropped by the 6-line extractor. |

**Score:** 5/9 truths verified (0 present, behavior-unverified)

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `crates/uno-meta/src/generated.rs` | static TYPES/PROPS tables from the API model | VERIFIED | `TYPES` at line 5670, `TYPES_BY_NAME` at 25755; `api-gen check` exit 0 (no drift) |
| `api/model/uno-api.json`, `ids.lock` | one API model with stable IDs + fingerprint | VERIFIED | `UNO_API_FINGERPRINT` in uno.h |
| `crates/uno-props/src/{property_system,dependency_object,inherited_properties,text_formatting,theming}.rs` | precedence store, inheritance, theme walk | VERIFIED (text_formatting partial) | see truth 8 |
| `crates/uno-element/src/*` | trees, live tree, routed events, name scopes, collections, activation | VERIFIED (content hosts flawed) | see truth 6 |
| `crates/uno-dispatch`, `crates/uno-host` | pump-driven DispatcherQueue/Timer | VERIFIED | thread::spawn only in a test |
| `crates/uno-capi`, `bindings/c/*.h`, `tests/c/capi_harness.c` | C slice + harness | VERIFIED (handles.rs flawed) | see truth 7 |
| `tools/xtask/src/{stub_gate,port_status,capi}.rs` | gates and tracker | VERIFIED (tracker partial) | see truth 9 |
| `tracking/deviations/*.md` | deviations register | VERIFIED | 8 entries with upstream citations |

### Key Link Verification

| From | To | Via | Status |
|------|----|-----|--------|
| activation.rs | uno-meta generated tables | `TYPES_BY_NAME` + static `VTABLES` | WIRED |
| capi_harness.c | uno-capi staticlib | only `bindings/c` include dir (capi.rs:123-159) | WIRED |
| live_tree.rs | theming.rs | enter applies parent theme (`theme_enter_applies_parent_theme_synchronously`) | WIRED |
| inherited_properties.rs | dependency_object.rs parent() | lazy walk | WIRED |
| ci.yml | stub-gate / port-status / api-gen / capi gates | push to main + dispatch | WIRED (no pull_request trigger, see WR-14) |

### Data-Flow Trace (Level 4)

Not applicable: library crates, nothing rendered.

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Whole workspace | `cargo test --workspace` (run once) | 342 passed, 0 failed, 0 ignored | PASS |
| Stub gate | `cargo xtask stub-gate` | exit 0 | PASS |
| Tracker check | `cargo xtask port-status --check` | exit 0 | PASS |
| Model drift | `cargo run -p api-gen -- check` | exit 0 | PASS |
| Header drift | `cargo xtask capi-header-check` | ok | PASS |
| C harness | `cargo xtask capi-harness` | 20/20 ok | PASS |
| Self-content cycle (CR-01) | temporary probe test, deleted afterwards | `set_content(cc, cc)` Ok, cc is its own parent; the clear then hung and was killed | FAIL |
| Text scale cross-DP | temporary probe test, deleted afterwards | TextBlock.IsTextScaleFactorEnabled = true under Control = false; CharacterSpacing inherited 50 | FAIL |

Clippy and Miri were not re-run here (orchestrator reported both green).

### Probe Execution

No `scripts/*/tests/probe-*.sh` exist and no plan declares one. SKIPPED.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|-------------|--------|----------|
| OBJM-01 | 02-07, 02-12 | SATISFIED | activation by name from static tables; dynamic types above DYNAMIC_BASE |
| OBJM-02 | 02-10 | SATISFIED | precedence matrix incl. animation level |
| OBJM-03 | 02-08, 02-09, 02-10 | SATISFIED | ReadLocalValue, ClearValue, GetAnimationBaseValue, CreateDefaultValueCallback (dependency_property.rs:47) |
| OBJM-04 | 02-15 | SATISFIED | attached.rs (Grid.Row, Canvas.Left, target-type validation) |
| OBJM-05 | 02-15 | BLOCKED (partial) | text scale missing (truth 8) |
| OBJM-06 | 02-03, 02-09 | SATISFIED | converters.rs, brush from string |
| OBJM-07 | 02-11 | SATISFIED | collections.rs; see WR-03 note under prohibitions |
| OBJM-08 | 02-05 | SATISFIED | dispatch.rs |
| OBJM-09 | 02-04, 02-13 | BLOCKED (partial) | 10k teardown fine; CR-01 lets a host build a strong parent cycle |
| TREE-01 | 02-12, 02-13 | BLOCKED (partial) | ordering verified; content parent invariant broken (CR-01) |
| TREE-02 | 02-16 | SATISFIED | namescope.rs |
| TREE-03 | 02-13 | SATISFIED | routed.rs |
| ABI-01 | 02-02, 02-06, 02-08, 02-14 | BLOCKED (partial) | harness green; CR-02 breaks the generational-handle safety under several UI threads |
| ABI-03 | 02-09, 02-14 | SATISFIED | Foreign custom property via C |
| TOOL-01 | 02-01 | BLOCKED (partial) | 8 stale dispositions (truth 9) |
| TOOL-02 | 02-01 | BLOCKED (partial) | extractor drops a test; --check blind to stale awaiting |

All 16 IDs in the roadmap appear in at least one plan's `requirements`. No orphaned IDs. REQUIREMENTS.md already marks all 16 Complete; six of them are only partly met.

### Prohibitions (judgment tier, non-authoritative verdicts, flagged for human review)

| Plan | Prohibition | LLM verdict | Note |
|------|-------------|-------------|------|
| 02-04 | no unsafe outside refcount.rs in uno-base | holds | lib.rs only has `#![deny(unsafe_op_in_unsafe_fn)]` |
| 02-07 | no startup name-to-type map | holds | no lazy_static/OnceLock/ctor in crates/ |
| 02-09 | no borrow held across a callback | **likely violated** | REVIEW WR-03: ObservableVector drops displaced Values (and so may run Foreign/handler release callbacks) while `items` is mutably borrowed |
| 02-12 | unimplemented types stay NotActivatable | holds | Button returns NotActivatable; `Control` itself is abstract in the model, which matches WinUI's protected constructor |
| 02-14 | no panic across extern "C", no raw pointers | holds | 17 catch_unwind guards in exports.rs; workspace `panic = "abort"` |
| 02-15 | RequestedTheme is not an inherited DP | holds | RequestedTheme flags 8 (no INHERITS bit); theme walk separate |
| 02-16 | no single global name table | holds | per-scope tables |
| 02-01, 02-02, 02-03, 02-05, 02-06, 02-08, 02-10, 02-11, 02-13 | (see plans) | not contradicted | not fully audited |

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| crates/uno-element/src/content_control.rs | 83-93 | unchecked reparent | Blocker | CR-01, hang and leak reachable from C |
| crates/uno-capi/src/handles.rs | 46, 145-151 | global queue over thread-local tables | Blocker | CR-02, wrong-object release |
| crates/uno-element/src/observable_vector.rs | 141-233 | drop under borrow | Warning | WR-03 re-entrant panic |
| .github/workflows/ci.yml | 3-6 | no pull_request trigger, no job timeouts | Warning | WR-14, gates run after merge |
| (13 more) | | REVIEW WR-01..WR-15 | Warning | all `open` in 02-REVIEW-DISPOSITION.md |

No TBD/FIXME/XXX markers in crates/, tools/ or tests/.

### Human Verification Required

None for the status, which is already gaps_found. A human should still triage the 15 open review warnings and the WR-03 prohibition flag before or during gap closure.

### Gaps Summary

The phase delivers its core contract, and each of the five roadmap success criteria passes on its own tests. The gaps sit at the edges, in invariants the phase claims to own:

1. **Tree invariant (CR-01).** Content hosts accept any UIElement. A host can therefore make an element its own ancestor, which hangs the process. Fix it with a pre-mutation validation slot.
2. **ABI handle safety (CR-02).** The post-release queue is shared across UI threads. Fix it with a one-UI-thread rule or a queue per thread.
3. **OBJM-05 text scale.** IsTextScaleFactorEnabled is missing from the cross-DP family. This is a one-arm addition plus a test, or a recorded deviation. Plan 03-09 mentions "text scaling" for TextBlock rendering, but that does not clearly cover DP inheritance, so I did not defer this gap.
4. **Tracking integrity (TOOL-01/02).** Eight tests still say `awaiting:02-13` or `awaiting:02-14`, and the extractor misses one test. The `--check` gate cannot catch either problem.

Gaps 1 and 2 are the two critical findings that 02-REVIEW-DISPOSITION.md leaves `open`. Gaps 3 and 4 are small but contradict the PLAN must-haves and REQUIREMENTS.md, both of which mark the work complete.

---

_Verified: 2026-12-16T07:30:00Z_
_Verifier: Claude (gsd-verifier)_

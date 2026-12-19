---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 10
subsystem: capi
tags: [c-abi, foreign-class, subclassing, metadata-provider, xaml-load, events, binding, application, readiness-gate, cbindgen]

requires:
  - phase: 06-04
    provides: XamlReader::load, host types resolving by name through the loader
  - phase: 06-08
    provides: Application::start_with_object, window factory seam, on_launched / unhandled_exception slots, Phase 6 HostServices slots
  - phase: 06-09
    provides: Button / ButtonBase with Click (EVENT_BUTTONBASE_CLICK)
provides:
  - "uno_register_class / uno_class_set_callback: foreign classes over the nine ABI-02 bases plus Application and ResourceDictionary, 13 callback slots (UNO_SLOT_*)"
  - "activation::register_foreign_vtable + pub find_vtable; activate_type creates a host class with its own vtable"
  - "Page and Selector class vtables"
  - "metadata provider: uno_register_type, uno_type_by_name, uno_property_by_name, uno_type_is_assignable, uno_object_type"
  - "uno_xaml_load with UNO_ERR_XAML_PARSE (-14) and positioned uno_last_error"
  - "uno_set_foreign_state / uno_get_foreign_state; uno_subscribe_event / uno_unsubscribe_event / uno_raise_event"
  - "uno_application_start, uno_application_current, uno_application_window"
  - "uno_create_foreign_bindable (ForeignBindable: BindableObject in ExternalObjectReference)"
  - "uno_live_handle_count / uno_live_object_count"
  - "tests/c/readiness_gate.c + cargo xtask capi-readiness-gate, run in the CI capi job on both OSes"
  - "C UnoHostServices carries the Phase 6 entries (UnoDisplayInfo)"
affects: [phase-07, milestone-2-projection, phase-09-compiler]

actuals:
  tokens: 38650
  tasks: 3
  commits: 6
plan_head_before: a61e307e6e4ade835915b5c777f65ac79bbdbffd
plan_head_after: 0cc2a35c04831efd77a2e361b70c619e13c9f86f

tech-stack:
  added: []
  patterns:
    - "Foreign class slots are trampolines that resolve the object's type (and its metadata base chain) to the host's (fn, ctx); the callback receives a handle minted for the call"
    - "A host class is allocated by the shape of its nearest static base (create_foreign): no create hook -> with_type, else the base's _with(type, vtable) allocator"
    - "Chained slots (property-changed, validate, apply-template, enter-tree, created) run the nearest static base's hook before C; measure/arrange/for-each-child/hit-test replace it"
    - "Type aliases are not exported by cbindgen: export signatures spell function-pointer types inline"

key-files:
  created:
    - crates/uno-capi/src/foreign_class.rs
    - crates/uno-capi/src/foreign_bindable.rs
    - crates/uno-element/src/page.rs
    - crates/uno-element/src/selector.rs
    - tests/c/readiness_gate.c
  modified:
    - crates/uno-capi/src/exports.rs
    - crates/uno-capi/src/status.rs
    - crates/uno-capi/src/handles.rs
    - crates/uno-capi/src/host_contract.rs
    - crates/uno-capi/src/lib.rs
    - crates/uno-capi/Cargo.toml
    - crates/uno-capi/tests/capi.rs
    - crates/uno-capi/tests/host_contract.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-styling/src/resource_dictionary.rs
    - crates/uno-xaml/src/markup_extensions.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/tests/markup_extensions.rs
    - crates/uno-xaml/tests/dictionary.rs
    - bindings/c/uno_generic.h
    - tools/xtask/src/capi.rs
    - tools/xtask/src/main.rs
    - .github/workflows/ci.yml
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_ResourceDictionary.cs.json

key-decisions:
  - "Foreign classes are process-lifetime: uno_register_class leaks one ClassVTable, and each uno_class_set_callback re-registers a new leaked vtable (latest wins for objects created afterwards)"
  - "uno_class_set_callback takes a type-erased void(*)(void) plus slot id; the core casts back to the slot's documented signature"
  - "Per-instance foreign state is a hidden Foreign dependency property (Uno.ForeignState on DependencyObject), so release-once-on-destroy reuses ForeignRef"
  - "Event subscription tokens carry a tag bit so handle release removes event and property subscriptions alike"
  - "The readiness gate takes its live-object baseline after one warm-up frame: the first Control frame creates thread-lifetime framework caches"
  - "MarkupContext::activate_host_type (06-02 temporary hook) removed: host MarkupExtension subclasses register with register_foreign_vtable"

patterns-established:
  - "Host subclass in Rust tests: register_type + register_foreign_vtable(Box::leak(ClassVTable { type_index: ty, base: Some(base), .. }))"
  - "C programs under tests/c are built by capi.rs build_and_run(source, exe) against bindings/c only"

requirements-completed: [ABI-02, ABI-04, APP-01]

coverage:
  - id: D1
    description: "A C host registers a class derived from each of the nine ABI-02 bases with native-to-host callbacks; measure runs through the core layout pass"
    requirement: ABI-02
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#bases_every_abi02_base_is_subclassable"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#reentry_from_a_measure_callback_into_the_core_is_safe"
        status: pass
      - kind: e2e
        ref: "cargo xtask capi-readiness-gate"
        status: pass
    human_judgment: false
  - id: D2
    description: "Metadata provider exposes host types: registration, lookup by name, property by name, assignability, activation, element-name and x:Type resolution in the loader"
    requirement: ABI-04
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#metadata_provider_registers_and_resolves_host_types"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#metadata_xaml_load_resolves_host_type_by_element_name_and_x_type"
        status: pass
    human_judgment: false
  - id: D3
    description: "uno_xaml_load returns a handle; malformed XAML maps to UNO_ERR_XAML_PARSE with file:line:column: message"
    requirement: ABI-02
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#xaml_load_reports_positioned_parse_errors"
        status: pass
    human_judgment: false
  - id: D4
    description: "Foreign view-model bound through DataContext, Click subscribed and raised over the C ABI, foreign state and Foreign-typed properties released once"
    requirement: ABI-02
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#foreign_bindable_view_model_binds_through_data_context"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#event_subscription_receives_click_raised_through_raise_event"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#foreign_state_is_released_once_and_stale_handles_are_refused"
        status: pass
    human_judgment: false
  - id: D5
    description: "A foreign Application subclass launches through uno_application_start -> Application::start_with_object; OnLaunched runs and the core Window exists"
    requirement: APP-01
    verification:
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#application_subclass_launches_through_start_with_object"
        status: pass
      - kind: e2e
        ref: "cargo xtask capi-readiness-gate (on_launched_ran, application_current, application_window)"
        status: pass
    human_judgment: false
  - id: D6
    description: "The C readiness gate (no Rust, no C#) passes with live handles at zero and live objects back to baseline, and runs in CI on both capi matrix OSes"
    requirement: ABI-02
    verification:
      - kind: e2e
        ref: "cargo xtask capi-readiness-gate (47 checks)"
        status: pass
      - kind: integration
        ref: "crates/uno-capi/tests/capi.rs#teardown_leaves_no_live_handles_or_objects"
        status: pass
    human_judgment: true
    rationale: "Verified locally on Windows only; the ubuntu-latest CI leg of the new capi-readiness-gate step has not run yet"

duration: about 1h 40m (start time not recorded)
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 10: Projection-Readiness Gate Summary

**A C program with no Rust and no C# now subclasses `Application` and `Control`, loads a host-typed control and a `ControlTemplate` from XAML text, binds a foreign view-model through `DataContext`, handles `Button.Click` and tears down with zero live handles. All 47 gate checks pass, so Phase 7 is go.**

## Performance

- **Duration:** about 1h 40m (the start time was not recorded)
- **Completed:** 2026-12-18
- **Tasks:** 3 of 3, plus two carry-overs (the C host-services table and the `awaiting:06-10` rows)
- **Files modified:** 26

## Gate Result

`cargo xtask capi-readiness-gate`: **47/47 ok, exit 0 (Windows, clang).** **Phase 7: go.** The step is in the CI `capi` job on `windows-latest` and `ubuntu-latest`. The Linux leg has not run yet.

## Accomplishments

- **Foreign classes (ABI-02):**
  - `uno_register_class` allocates a dynamic type and a process-lifetime vtable. `uno_class_set_callback` fills 13 slots: measure, arrange, OnApplyTemplate, property-changed, validate, for-each-child, enter-tree, both GoToState cores, on-created, OnLaunched, UnhandledException and hit-test.
  - The slots are trampolines. Each one copies the host's callback out of the registry before calling C, so a callback can call back into the core.
  - Every one of the nine ABI-02 bases can be subclassed, and so can `Application` and `ResourceDictionary`.
- **Activation hook:**
  - `uno_element::register_foreign_vtable` is consulted by `find_vtable` (now public).
  - `activate_type` creates a host class with its own vtable, allocated in the shape of its nearest static base (`create_foreign`).
  - `Page` (base `UserControl`) and `Selector` (base `ItemsControl`, abstract) have class vtables.
- **Metadata provider (ABI-04):**
  - `uno_register_type`, `uno_type_by_name`, `uno_property_by_name`, `uno_type_is_assignable` and `uno_object_type` are exported.
  - The loader resolves host types by element name and by `{x:Type}`.
- **Other C exports:**
  - `uno_xaml_load`: a failure returns `UNO_ERR_XAML_PARSE` = -14, and `uno_last_error` gives `file:line:column: message`.
  - `uno_set_foreign_state` / `uno_get_foreign_state`: per-instance host state, released exactly once.
  - `uno_subscribe_event`, `uno_unsubscribe_event` and `uno_raise_event`, routed through the core event manager.
  - `uno_application_start` (D-05: the same `start_with_object` path the Rust tests and the Win32 host use), `uno_application_current` and `uno_application_window`.
  - `uno_create_foreign_bindable`: a `ForeignBindable` that implements `BindableObject`, inside an `ExternalObjectReference`.
  - `uno_live_handle_count` and `uno_live_object_count`.
- **Gate and CI:** `tests/c/readiness_gate.c` and `cargo xtask capi-readiness-gate` share their compile and link logic with `capi-harness`. CI runs the gate after `capi-harness`.
- **Carry-overs:**
  - 06-02: the temporary `MarkupContext::activate_host_type` field and its `ponytail:` comment are removed. Host `MarkupExtension` subclasses now register through the new hook.
  - 06-08: the C `UnoHostServices` table now carries the Phase 6 entries, plus `UnoDisplayInfo`.
  - 06-04: both `awaiting:06-10` `Given_ResourceDictionary` rows are ported.

## Task Commits

1. **Task 1 (tracer): foreign class registration and readiness-gate tracer**: `67f51ba` (feat)
2. **Task 2 (TDD): metadata provider, foreign state, xaml_load, events and foreign binding**
   - RED: `7b2cab8` (test)
   - GREEN: `4e4d593` (feat)
3. **Task 3: the full C gate, CI wiring and the Rust teardown counterpart**: `2b6cc33` (test)
4. **Carry-over: Phase 6 host services in the C table**: `90160ee` (feat)
5. **Carry-over: host `ResourceDictionary` subclasses and the two ported rows**: `0cc2a35` (feat)

## TDD Gate Compliance

- **RED (`7b2cab8`):** the commit holds the tests and the export signatures with placeholder bodies, each returning `-13 "not implemented"`.
  - `cargo test -p uno-capi --test capi`: 9 of 25 failed. Every failure was an assertion on the planned status or value: `not implemented` where `UNO_OK` was expected, or `load failed -13`. None was a build or fixture error.
  - Two of the new tests passed at RED because Task 1 already provides their behaviour: `reentry_from_a_measure_callback_into_the_core_is_safe` and `foreign_typed_property_on_a_foreign_class_round_trips_and_releases_once`.
  - The output is libtest's, which `check tdd-red-evidence` cannot parse (the known Rust gap). The assessment above was done by reading the run output, not by the classifier.
- **GREEN (`4e4d593`):** 25 of 25 pass.
- **REFACTOR:** none.

## Decisions Made

See `key-decisions` in the frontmatter. In short:
- Foreign classes live for the whole process.
- Callbacks cross the ABI as a type-erased function pointer plus a slot ID.
- Foreign state is stored in a hidden `Foreign` property.
- Event tokens carry a tag bit.
- The gate takes its object baseline after one warm-up frame.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] A host class could not be allocated through its base's `create` hook**
- **Found during:** Task 1.
- **Issue:** each static `create` hook allocates with its own hard-coded vtable, so a foreign vtable whose `create` points at the base's hook would build a base-class object.
- **Fix:** `create_foreign` in `activation.rs` allocates by the nearest static base:
  - no `create` hook: `DependencyObject::with_type(type, vtable)`;
  - otherwise the base's `_with(type, vtable)` allocator (`create_control_with`, `create_page_with`, `create_panel_object`, `ItemsControl::create_derived`, `Application::create_subclass`, `ResourceDictionary::create_subclass`);
  - any other base: `NotActivatable`.
- **Also:** the base-chain walk for a metadata-only type derived from a host class goes through it too.
- **Commits:** `67f51ba`, `0cc2a35`.

**2. [Rule 2 - Missing] Exports the gate needed to observe its own results**
- **Found during:** Tasks 2 and 3.
- **Issue:** the C program had no way to read an object's type or the running app and its window.
- **Fix:** added `uno_object_type`, `uno_application_current` and `uno_application_window`.
- **Commits:** `4e4d593`, `2b6cc33`.

**3. [Rule 1 - Bug] The loader accepted only the exact `ResourceDictionary` type**
- **Found during:** the `awaiting:06-10` row port.
- **Issue:** a subclass placed in `Resources` or `MergedDictionaries` was rejected ("is not a ResourceDictionary"), or treated as a keyless entry. Its own members were "unknown".
- **Fix:**
  - The checks in `object_writer.rs` now use assignability.
  - `populate_dictionary` applies a subclass's own properties as ordinary members.
- **Commit:** `0cc2a35`.

**4. [Scope] Carry-overs done in this plan**
- The C host-services table (06-08), removal of `activate_host_type` (06-02) and the two `awaiting:06-10` rows (06-04).
- They touch `host_contract.rs`, `uno-xaml` and `uno-styling`, which are outside the plan's file list.
- **Commits:** `67f51ba`, `90160ee`, `0cc2a35`.

**5. [Plan detail] The foreign-class internals live in a new module**
- They are in `crates/uno-capi/src/foreign_class.rs` rather than `exports.rs`.
- The exports themselves (`uno_register_class`, `uno_class_set_callback`) stay in `exports.rs`, as the acceptance criteria require.

---

**Total deviations:** 3 auto-fixed (1 blocking, 1 missing, 1 bug), plus 2 scope or placement notes.
**Impact on plan:** all were needed for the gate or are explicit carry-overs. No new external crate. `Cargo.lock` changed only by internal edges: `uno-capi` now depends on `uno-xaml`, `uno-binding` and `uno-styling`.

## Issues Encountered

- **Live objects at first:** the first gate run reported 2 live objects before the scenario and 10 after.
  - Bisecting showed the extra 8 are created by the first frame of a window with Control content, and never again: a second identical frame adds none.
  - The gate and its Rust counterpart now take the baseline after one warm-up frame (a `ContentControl`).
  - After the warm-up, the full scenario returns exactly to the baseline. Which caches the 8 objects are was not identified; this is logged in `deferred-items.md`.
- **`port-status --check`:** 21 violations, all "names a completed plan" and none in rows this plan owns. They are the 9 already known plus 12 stale `awaiting:06-09` rows. They are logged in `deferred-items.md` and were not re-tagged here.

## Known Stubs

None. The placeholder bodies from the RED commit were all replaced in GREEN.

## Verification

- `cargo test --workspace --no-fail-fast`: 2645 passed, 0 failed, 1 ignored. `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll`.
- `cargo test -p uno-capi`: all pass, 26 in `capi.rs` and 23 in `host_contract.rs`.
- `cargo test -p uno-meta`: pass.
- The following all exit 0:
  - `cargo xtask capi-readiness-gate` (47/47)
  - `cargo xtask capi-harness`
  - `cargo xtask capi-header-check` (`uno_generic.h` regenerated with cbindgen 0.29.4, never hand-edited)
  - `cargo xtask stub-gate`
  - `cargo xtask core-purity`
- `cargo clippy -D warnings` is clean for `uno-capi` and `xtask` (all targets), and for `uno-element`, `uno-xaml` and `uno-styling`.
- `cargo xtask port-status --check` exits 1 with the 21 violations described above, none in this plan's rows.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: ffi-callback | crates/uno-capi/src/foreign_class.rs | Host function pointers are cast back to their slot signature with `transmute_copy`. A host that registers a function with the wrong signature for a slot is undefined behaviour, which the C contract documents. This is within T-06-17, but nothing checks the signature at run time. |

## User Setup Required

None.

## Next Phase Readiness

- Phase 7 is go: controls can subclass `Control`, `ContentControl`, `ItemsControl` and `Selector`, and a projection can host them.
- Phase 7's Page and Selector ports fill in the minimal vtables added here.
- The Linux CI leg of `capi-readiness-gate` needs to be watched on its first run.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*

## Self-Check: PASSED

All created files exist; commits 67f51ba, 7b2cab8, 4e4d593, 2b6cc33, 90160ee, 0cc2a35 and ac798ad are on this branch.

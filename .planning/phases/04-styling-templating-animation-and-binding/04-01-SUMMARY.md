---
phase: 04-styling-templating-animation-and-binding
plan: 01
subsystem: ui-core
tags: [rust, uno-props, uno-types, uno-element, api-model, diagnostics, namescope, theming, repeat-behavior]
requires:
  - phase: 03-layout-composition-text-and-first-pixels
    provides: theming walk, precedence store, namescope, live-tree enter/leave, api-gen and port-status gates
provides:
  - three Phase 4 crates (uno-styling, uno-anim, uno-binding) in the frozen workspace graph with vtables() registry seams
  - API model Application (D-01a surface), MarkupExtensionBase, StaticResource, ThemeResource, CustomResource, TemplateBinding, Control.DefaultStyleKey
  - F-1 expression map, F-2 diagnostics sink, F-3 namescope in uno-props, F-4 theme walk over property-held objects, F-5 TimeSpan/RepeatBehavior + RepeatBehavior type, F-6 set_value_internal, F-7 direct-event raise in uno-props
  - ClassVTable::on_enter_tree + find_on_enter_tree and live-tree enter expression refresh
  - re-dispositioned 100 awaiting:phase4 upstream-test rows to plan/v2 tokens
affects: [04-03, 04-04, 04-05, 04-07, 04-08, 04-10, 04-13]

actuals:
  tokens: 43846
  tasks: 3
  commits: 3

tech-stack:
  added: []
  patterns:
    - per-object expression map (RefCell<BTreeMap<PropertyIndex, Rc<dyn PropertyExpression>>>) with own-write guard
    - thread-local strict diagnostics sink with Weak targets
    - vtables() registry fall-through in activation lookup
    - set_member append for members omitted by the extractor

key-files:
  created:
    - crates/uno-styling/Cargo.toml
    - crates/uno-styling/src/lib.rs
    - crates/uno-styling/tests/model_surface.rs
    - crates/uno-anim/Cargo.toml
    - crates/uno-anim/src/lib.rs
    - crates/uno-binding/Cargo.toml
    - crates/uno-binding/src/lib.rs
    - crates/uno-props/src/expression.rs
    - crates/uno-props/src/diagnostics.rs
    - crates/uno-props/src/events.rs
    - crates/uno-props/src/namescope/ (7 files, moved from uno-element)
    - crates/uno-props/tests/expression_map.rs
    - crates/uno-props/tests/diagnostics.rs
    - crates/uno-props/tests/theming_walk.rs
    - crates/uno-types/src/repeat_behavior.rs
    - crates/uno-types/tests/repeat_behavior.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_RepeatBehavior.cs.json
  modified:
    - Cargo.toml
    - Cargo.lock
    - crates/uno-element/Cargo.toml
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/event_manager.rs
    - crates/uno-element/src/routed_event.rs
    - crates/uno-element/src/routed_event_args.rs
    - crates/uno-element/src/namescope/mod.rs
    - crates/uno-props/src/{lib.rs,dependency_object.rs,property_system.rs,theming.rs,value.rs,class_vtable.rs}
    - crates/uno-types/src/{lib.rs,types.rs}
    - crates/uno-base/src/refcount.rs
    - crates/uno-capi/src/exports.rs
    - tools/api-gen/src/lib.rs
    - api/sources/overrides.json
    - api/model/{uno-api.json,ids.lock}
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - 19 tracking/upstream-tests JSON files

key-decisions:
  - "api-gen set_member now appends a PropertyDef when the extractor omitted the member (needed for protected Control.DefaultStyleKey)"
  - "MarkupExtensionBase added as an add_type so StaticResource/ThemeResource/CustomResource/TemplateBinding keep their XamlOM base"
  - "Weak::from_ref added to uno-base so the diagnostics sink can hold a Weak target from &DependencyObject"
  - "set_value_internal is pub (not pub(crate)) because uno-element/uno-styling write read-only properties such as ActualTheme"
  - "Timeline.BeginTime accepts null; TimeSpan and RepeatBehavior StructValue components are 100 ns ticks (matching the Duration convention)"

requirements-completed: [RES-05, BIND-04]

coverage:
  - id: D1
    description: "Phase 4 crate graph (uno-styling/uno-anim/uno-binding) and API-model patches (Application D-01a, markup resource types, TemplateBinding, DefaultStyleKey)"
    requirement: RES-05
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/model_surface.rs#application_has_no_actual_theme_or_high_contrast_members"
        status: pass
      - kind: unit
        ref: "cargo run -p api-gen -- check && cargo xtask capi-header-check"
        status: pass
    human_judgment: false
  - id: D2
    description: "F-1 per-object property expression map with own-write guard and detach on local set/clear"
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/expression_map.rs#local_set_detaches_expression"
        status: pass
      - kind: unit
        ref: "crates/uno-props/tests/expression_map.rs#own_write_does_not_detach_expression"
        status: pass
    human_judgment: false
  - id: D3
    description: "F-2 thread-local strict diagnostics sink with 8 kinds and weak targets"
    requirement: BIND-04
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/diagnostics.rs#strict_on_records_and_take_records_drains"
        status: pass
    human_judgment: false
  - id: D4
    description: "F-3 namescope module moved to uno-props and re-exported by uno-element"
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test namescope"
        status: pass
    human_judgment: false
  - id: D5
    description: "F-4 theme walk visits object-valued sparse properties with a seen guard"
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/theming_walk.rs#brush_held_in_a_property_receives_theme_change"
        status: pass
    human_judgment: false
  - id: D6
    description: "F-5 StructValue TimeSpan/RepeatBehavior, RepeatBehavior type and 6 ported Uno tests, BeginTime accepts null"
    verification:
      - kind: unit
        ref: "crates/uno-types/tests/repeat_behavior.rs"
        status: pass
    human_judgment: false
  - id: D7
    description: "F-6 set_value_internal, F-7 direct-event raise in uno-props, ClassVTable::on_enter_tree and live-tree enter expression refresh"
    verification:
      - kind: unit
        ref: "crates/uno-props/src/property_system.rs#set_value_internal_writes_read_only_property_and_fires_callout"
        status: pass
      - kind: integration
        ref: "cargo test --workspace --no-fail-fast"
        status: pass
    human_judgment: false
  - id: D8
    description: "100 awaiting:phase4 upstream-test rows re-dispositioned to plan/v2 tokens"
    verification:
      - kind: automated_ui
        ref: "cargo xtask port-status --check --test-log target/test.log"
        status: pass
    human_judgment: false

duration: 8 min
completed: 2026-12-17
status: complete
---

# Phase 4 Plan 01: Phase 4 Foundations Summary

**Three new crates, the Application/markup API-model surface, and the uno-props seams (expression map, diagnostics sink, namescope, theme walk, RepeatBehavior, direct events, enter hook) that every later Phase 4 plan builds on.**

## Performance

- **Duration:** 8 min
- **Started:** 2026-12-17T19:17:00Z
- **Completed:** 2026-12-17T19:25:00Z
- **Tasks:** 3
- **Files modified:** 67

## Accomplishments
- Scaffolded `uno-styling`, `uno-anim`, `uno-binding` with `#![forbid(unsafe_code)]` and `vtables()` registry seams; `uno-element` activation falls through to them after its own `VTABLES`.
- Added `Application` (D-01a public surface, no ActualTheme/ActualThemeChanged/HighContrast), `MarkupExtensionBase`, `StaticResource`, `ThemeResource`, `CustomResource`, `TemplateBinding` and `Control.DefaultStyleKey` to the API model; regenerated model, append-only `ids.lock`, `generated.rs` and C headers.
- Landed F-1..F-7: expression map with own-write guard, thread-local strict diagnostics sink, namescope moved to `uno-props`, theme walk over object-valued sparse properties, `StructValue::TimeSpan`/`RepeatBehavior`, `uno_types::RepeatBehavior` + 6 ported Uno tests, `set_value_internal`, direct-event raise in `uno_props::events`, `ClassVTable::on_enter_tree` and live-tree enter expression refresh.
- Re-dispositioned all 100 `awaiting:phase4:*` tracker rows to plan tokens (04-07/04-08/04-10/04-13) or v2 tokens; `port-status --check` green.

## Task Commits

Each task was committed atomically:

1. **Task 1: Tracer - three crates in the workspace, Application in the model, resolved end-to-end** - `30bebf7` (feat)
2. **Task 2: uno-props foundation seams F-1..F-7 + namescope move + enter hook** - `ded5a79` (feat)
3. **Task 3: Re-disposition the awaiting:phase4 tracker rows to plan tokens** - `170e00d` (docs)

## Files Created/Modified
- `Cargo.toml` - Phase 4 workspace dependency entries; `Cargo.lock` updated for the three new members.
- `crates/uno-styling/`, `crates/uno-anim/`, `crates/uno-binding/` - manifests + crate roots with `vtables()`.
- `crates/uno-styling/tests/model_surface.rs` - resolves Application and markup types through `uno_meta::metadata_api`.
- `crates/uno-element/src/activation.rs` - vtable lookup falls through to the three crate registries.
- `api/sources/overrides.json`, `api/model/uno-api.json`, `api/model/ids.lock`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h` - model patches and regenerated outputs.
- `tools/api-gen/src/lib.rs` - `set_member` appends a property when the extractor omitted it.
- `crates/uno-props/src/expression.rs`, `diagnostics.rs`, `events.rs`, `namescope/` - the new seams and the moved namescope.
- `crates/uno-props/src/{dependency_object,property_system,theming,value,class_vtable,lib}.rs` - expression slot/drain, detach on local set/clear, `set_value_internal`, BeginTime null, theme walk over property-held objects, StructValue arms, `on_enter_tree`.
- `crates/uno-props/tests/{expression_map,diagnostics,theming_walk}.rs` - seam tests.
- `crates/uno-types/src/{repeat_behavior,types,lib}.rs`, `crates/uno-types/tests/repeat_behavior.rs` - `RepeatBehavior` type, parsing/formatting and 6 ported tests.
- `crates/uno-element/src/{live_tree,event_manager,routed_event,routed_event_args,namescope/mod}.rs` - enter hook, re-export shims, event-manager wrappers.
- `crates/uno-base/src/refcount.rs` - `Weak::from_ref` for weak diagnostic targets.
- `crates/uno-capi/src/exports.rs` - TimeSpan/RepeatBehavior struct encode/decode arms.
- `tracking/upstream-tests/**` - 19 re-dispositioned files + new `Given_RepeatBehavior.cs.json`.

## Tracker mapping table (Task 3)

| Original disposition | Count | New disposition | Files / notes |
|---|---|---|---|
| `awaiting:phase4:binding` | 53 | `awaiting:04-07:binding` | Given_DependencyProperty* (incl. 2 in Given_ItemsPresenter), Given_Border, Given_Image, Given_TextBlock, Given_ContentPresenter |
| `awaiting:phase4:binding:Binding.TargetNullValue on Image.Source` | 1 | `awaiting:04-07:binding` | Given_Image |
| `awaiting:phase4:nullable-binding` | 1 | `awaiting:04-07:binding` | Given_DependencyProperty (UnitTests) |
| `awaiting:phase4:datacontext` | 1 | `awaiting:04-07:binding` | Given_Border |
| `awaiting:phase4:templates` | 14 | `awaiting:04-10:templates` | Given_ContentPresenter (7), Given_FrameworkElement_LayoutSlot (2), Given_VisualTreeHelper_GetChild (3), Given_DependencyProperty (RuntimeTests, 1), Given_TextBlock_ShapingCache (1) |
| `awaiting:phase4:templates:<long reason>` | 1 | `awaiting:04-10:templates` | Given_TextBlock_ShapingCache |
| `awaiting:phase4:templates` | 9 | `awaiting:04-13:items-templates` | Given_ItemsPresenter (needs ItemsControl) |
| `awaiting:phase4:data-template` | 1 | `awaiting:04-13:data-template` | Given_UIElement.TransformToVisual |
| `awaiting:phase4:style` | 9 | `awaiting:04-08:style` | Given_Transform (2), Given_DependencyProperty (UnitTests, 7) |
| `awaiting:phase4:styles` | 1 | `awaiting:04-08:style` | Given_TextBlock |
| `awaiting:phase4:animation` | 6 | `awaiting:v2:composition-animations` | Given_Compositor — Composition KeyFrameAnimation clock tests are ANIM-05 (REQUIREMENTS.md:157); the XAML storyboard clock lands in 04-03 |
| `awaiting:phase4:culture-line-breaks` | 2 | `awaiting:v2:text-culture-service` | Given_TextBlock, Given_TextBlock_ShapingCache — Uno re-shapes on .NET CultureInfo change events; no milestone-one requirement covers a runtime culture-change source |
| `awaiting:phase4:font-scale-service` | 1 | `awaiting:v2:font-scale-service` | Given_TextBlock_TextScaling — TextScaleFactor change invalidation; no milestone-one requirement covers the font-scale service |

Total: 100 rows, 0 `awaiting:phase4:*` remaining.

## Decisions Made
- `set_member` in api-gen appends a `PropertyDef` when the member is absent, so the protected `Control.DefaultStyleKey` could be added without a new patch op.
- `MarkupExtensionBase` is an `add_type` (excluded by the IDL check in xamlom.json) so the markup extensions keep their upstream base.
- `Weak::from_ref` lives in uno-base (the only unsafe crate) to give the diagnostics sink a weak target from `&DependencyObject`.
- `set_value_internal` is `pub` (plan said `pub(crate)`): `ActualTheme`/`CurrentState`/`*TemplateSettings` are written from `uno-element`/`uno-styling`.
- `Timeline.BeginTime` accepts null explicitly (nullable `TimeSpan?`, research A1).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] api-gen `set_member` could not add the omitted `Control.DefaultStyleKey` member**
- **Found during:** Task 1 (API-model patches)
- **Issue:** `SetMember` only replaced existing members; `Control.DefaultStyleKey` is a protected member omitted by the extractor.
- **Fix:** `SetMember` now appends a parsed `PropertyDef` (named like the member) when no member matches; existing unknown-member error preserved for non-PropertyDef values.
- **Files modified:** `tools/api-gen/src/lib.rs`
- **Verification:** `cargo run -p api-gen -- generate` / `check`, `model_surface` test.
- **Committed in:** `30bebf7`

**2. [Rule 2 - Missing Critical] `Microsoft.UI.Xaml.MarkupExtensionBase` missing from the model**
- **Found during:** Task 1 (API-model patches)
- **Issue:** The markup resource types derive from `MarkupExtensionBase`, which the IDL check excluded; `validate` rejects a base not in the model.
- **Fix:** Added an `add_type` patch for `MarkupExtensionBase` (base `DependencyObject`, no flags) citing XamlOM:4525.
- **Files modified:** `api/sources/overrides.json`, regenerated outputs.
- **Verification:** `cargo run -p api-gen -- check`.
- **Committed in:** `30bebf7`

**3. [Rule 3 - Blocking] `DiagnosticRecord.target: Weak` could not be built from `&DependencyObject`**
- **Found during:** Task 2 (F-2 diagnostics sink)
- **Issue:** `uno_base` only exposed `Strong::downgrade`; `record` receives `&DependencyObject`.
- **Fix:** Added `Weak::from_ref(&T)` in uno-base using `offset_of!` and the existing unsafe module.
- **Files modified:** `crates/uno-base/src/refcount.rs`
- **Verification:** `diagnostics` tests (weak target does not keep object alive).
- **Committed in:** `ded5a79`

**4. [Rule 3 - Blocking] New `StructValue` arms broke the exhaustive match in uno-capi**
- **Found during:** Task 2 (F-5)
- **Issue:** `crates/uno-capi/src/exports.rs::struct_components` failed to compile once `TimeSpan`/`RepeatBehavior` arms were added.
- **Fix:** Added encode/decode arms for `TYPE_TIMESPAN` and `TYPE_REPEATBEHAVIOR` (ticks convention).
- **Files modified:** `crates/uno-capi/src/exports.rs`
- **Verification:** `cargo clippy --workspace --all-targets -- -D warnings`.
- **Committed in:** `ded5a79`

**5. [Rule 3 - Blocking] `set_value_internal` `pub(crate)` would be dead code and unreachable from the callers F-6 targets**
- **Found during:** Task 2 (F-6)
- **Issue:** `ActualTheme`/`CurrentState`/`*TemplateSettings` live in `uno-element`/`uno-styling`; `pub(crate)` also triggered a dead-code warning under `-D warnings`.
- **Fix:** Made `set_value_internal` `pub` and added a unit test in `property_system.rs`.
- **Files modified:** `crates/uno-props/src/property_system.rs`
- **Verification:** `cargo test -p uno-props`, clippy.
- **Committed in:** `ded5a79`

**6. [Rule 3 - Blocking] `port-status --capture` fails on an unrelated pre-existing header; missing Given_RepeatBehavior inventory**
- **Found during:** Task 3 (tracker verify)
- **Issue:** `cargo xtask port-status --capture` aborts on `variable_sized_wrap_grid_occupancy_map.rs` citing a non-existent path at the pin; the new `repeat_behavior.rs` `Tests:` header therefore had no inventory and `--check` failed. The tracker also maps `WinUI` to `win_ui`, so the test name needed renaming.
- **Fix:** Hand-created `Given_RepeatBehavior.cs.json` in capture format (blob from `git -C X:/src/uno rev-parse`, 6 tests `ported`) and renamed the test to `when_to_string_matches_win_ui`.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Animations/Given_RepeatBehavior.cs.json`, `crates/uno-types/tests/repeat_behavior.rs`
- **Verification:** `cargo xtask port-status --check --test-log target/test.log` green.
- **Committed in:** `170e00d`

**7. [Rule 2 - Missing Critical] Added `on_leave_all` call in the live-tree Leave walk**
- **Found during:** Task 2 (F-1 trait)
- **Issue:** `PropertyExpression::on_leave` would otherwise never be invoked.
- **Fix:** `live_tree::leave` calls `uno_props::expression::on_leave_all` alongside the existing enter refresh.
- **Files modified:** `crates/uno-element/src/live_tree.rs`
- **Verification:** `cargo test --workspace`.
- **Committed in:** `ded5a79`

---

**Total deviations:** 7 auto-fixed (4 blocking, 3 missing critical)
**Impact on plan:** All necessary for correctness, compilation, or the CI gates; no scope creep.

## Issues Encountered
- The worktree had no `.cache/nuget` Skia native library, so Skia-dependent tests failed until `UNO_SKIA_LIB` was pointed at the main checkout's `libSkiaSharp.dll` (environment only, no code change).
- `port-status --capture` fails on a pre-existing header (see deviation 6); the one new inventory was created by hand.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Ready for plans 04-02..04-13: the workspace graph is frozen, the model resolves `Application` and markup types, and every shared `uno-props` seam is in place.
- Flagged for verify-work (edge-probe assumptions): RES-05 provider-driven high-contrast palette semantics beyond `ThemeDictionaries` key selection (model surface only here; 04-05 lands the provider); BIND-04 which binding failures raise `DebugSettings.BindingFailed` vs record-only (sink records all kinds; event policy decided in 04-07 per D-04a).
- `Given_RepeatBehavior` rows are `ported`; the 100 former `awaiting:phase4` rows now point at 04-07 (57 binding), 04-08 (10 style), 04-10 (15 templates), 04-13 (9 items-templates + 1 data-template), or v2 (9).

---
*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- All 14 key created files found on disk.
- All 3 task commits (30bebf7, ded5a79, 170e00d) are ancestors of HEAD.
- Plan-level verification commands all exit 0 (`cargo build --workspace`, `cargo test --workspace --no-fail-fast` with `UNO_SKIA_LIB`, `api-gen check`, `capi-header-check`, `stub-gate`, `core-purity`, `port-status --check --test-log target/test.log`, `clippy -D warnings`).

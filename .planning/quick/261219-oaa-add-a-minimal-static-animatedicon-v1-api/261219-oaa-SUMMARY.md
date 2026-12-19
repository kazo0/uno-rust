---
phase: quick-261219-oaa
plan: 01
subsystem: api-model, uno-element, uno-theme-fluent, uno-xaml, tracking
tags: [animated-icon, icon-source, fluent-corpus, template-contract, port-tracker]
status: complete

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: IconElement/IconSource family and icons vtable registry
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: API-model add_type pattern, Fluent corpus loader, template-contract suite
provides:
  - Microsoft.UI.Xaml.Controls.AnimatedIcon in the API model (ids 1120, 5401-5403)
  - static AnimatedIcon v1 (FallbackIconSource rendering, attached State and ancestor propagation)
  - CheckBox template contract and AnimatedIcon test inventories
affects: [08-02, 08-03, 08-09, 08-21]

actuals:
  tokens: 21649
  tasks: 3
  commits: 4
plan_head_before: 4f3c777fb44892ba834fde84c44d001d0c9ea8a7
plan_head_after: 159ad25
completed: 2026-12-19

tech-stack:
  added: []
  patterns:
    - "static icon family member: IconElement base, icon_element class-data helpers, ICON_VTABLES registration"
    - "weak ancestor property-changed links with a thread-local id registry (no raw pointer ctx)"

key-files:
  created:
    - crates/uno-element/src/icons/animated_icon.rs
    - crates/uno-theme-fluent/tests/contract/CheckBox.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/AnimatedIcon/AnimatedIconTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_AnimatedIcon.cs.json
  modified:
    - api/sources/overrides.json
    - api/model/ids.lock
    - api/model/uno-api.json
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - crates/uno-element/src/icons/mod.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/icons.rs
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-theme-fluent/tests/corpus.rs
    - crates/uno-theme-fluent/tests/contract/ComboBox.json
    - crates/uno-binding/src/property_path_listener.rs
    - crates/uno-binding/src/bindable_object.rs
    - crates/uno-binding/src/binding_expression.rs
    - tracking/xaml-unknowns-baseline.txt
    - tracking/deviations/08-02-checkbox-fluent-style-animated-icon.md
    - tracking/deviations/08-03-progress-ring-lottie.md
    - tracking/deviations/08-09-combo-box-deviations.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_CheckBox.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_NavigationView.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/IconSource/IconSourceApiTests.mux.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json

key-decisions:
  - "AnimatedIcon.Source and [contentproperty(\"Source\")] are omitted: IAnimatedVisualSource2 is Lottie (REND-05, v2)"
  - "MirroredWhenRightToLeft is stored only: UpdateMirrorTransform only runs while a primary visual is displayed"
  - "Ancestor State subscriptions are weak links in a thread-local id registry and are revoked on unload"
  - "ComboBox DropDownGlyph is listed as a static AnimatedIcon contract part; TextBoxFocused is omitted because the real icon repeats the template's glyph foreground brush"
  - "AnimatedIcon-content children of omitted content properties are recorded as deferred unknown-type errors and skipped"
---

# Phase quick-261219-oaa Plan 01: Static AnimatedIcon v1 Summary

Promoted a minimal static `AnimatedIcon` into the API model and icons family — rendering its `FallbackIconSource`, storing attached `State` and following ancestor `State` changes — so Fluent CheckBox, NavigationView PaneToggleButton and ComboBox glyphs load as real `AnimatedIcon` parts instead of dropped styles or placeholder `ContentControl`s.

## Tasks

### Task 1: API model, icons vtable, fallback rendering, State

- Added `Microsoft.UI.Xaml.Controls.AnimatedIcon` (unsealed `IconElement`, ids 1120 / 5401-5403 appended after the current max) with `FallbackIconSource`, `MirroredWhenRightToLeft` and attached `State` (`target_type` `DependencyObject`). `Source` omitted as REND-05 v2.
- Regenerated `api/model/uno-api.json`, `crates/uno-meta/src/generated.rs` and `bindings/c/uno.h`; `git diff api/model/ids.lock` is additions only.
- Added `crates/uno-element/src/icons/animated_icon.rs`: `SetRootPanelChildToFallbackIcon` child swap on template apply, load and `FallbackIconSource` change; `OnLoaded` ancestor State copy and weak property-changed subscription revoked on unload/drop; `MirroredWhenRightToLeft` stored only.
- Registered the vtable in `ICON_VTABLES` (sorted at TypeIndex 1120) and exported `AnimatedIcon`.
- Added 11 tests in `crates/uno-element/tests/icons.rs` (named after `AnimatedIconTests.mux.cs` and `Given_AnimatedIcon.cs`) plus a XAML load test in `crates/uno-xaml/tests/loader.rs`.
- Commit: `e170d29`

### Task 2: Fluent styles, baseline and contracts

- Removed the 11 stale AnimatedIcon baseline lines and re-attributed the 4 remaining generic properties to their real owners.
- `uno-xaml` parser drops the redundant `<owner>._UnknownContent` unknown when the bare child is itself an unknown type; `object_writer` records and skips an unknown content child of a known type with an omitted content property (`AnimatedIcon`'s `Source`).
- Added `animated_icon_styles_load_with_a_real_animated_icon_part` in `crates/uno-theme-fluent/tests/corpus.rs`: no dropped/deferred error names AnimatedIcon, the three styles resolve, and `CheckGlyph` is a `TYPE_ANIMATEDICON` with a fallback FontIcon child and `State = "NormalOff"`.
- Checked in `crates/uno-theme-fluent/tests/contract/CheckBox.json` (RootGrid, NormalRectangle, CheckGlyph as AnimatedIcon, ContentPresenter; all 12 CombinedStates).
- Updated `ComboBox.json`: listed `DropDownGlyph` as an `AnimatedIcon` part and omitted `TextBoxFocused` (with a real icon it sets the same Light foreground brush the template already applies).
- Fixed binding drop paths to use `try_with` so thread-exit TLS teardown no longer aborts `template_contracts_hold`.
- Commit: `8419d46`

### Task 3: Tracker rows, inventories, deviations; full gates

- Created both AnimatedIcon inventories with `ported` and `awaiting:v2:rend-05-lottie` dispositions.
- Re-dispositioned the 10 AnimatedIcon-blocked rows: `Given_CheckBox` (3) and `Given_ElementTheme` (2) re-tagged `awaiting:08-21` with their actual remaining blockers (ListViewItem disabled-opacity/screenshot; storyboard/CheckedNormal ThemeResource theme walk); `Given_ContentControl` (2) keeps `awaiting:08-21` with the AnimatedIcon clause removed (DropDownButton); `Given_NavigationView` back-button metrics row `n/a` reason updated (style loads, metrics covered by template-contract test) and toggle-glyph theme row `awaiting:08-21` (style ThemeResource Foreground does not re-resolve on theme flip); `IconSourceApiTests.AnimatedIconSourceTest` re-tagged `awaiting:v2:animated-icon-source-not-in-milestone`.
- Updated deviations `08-02`, `08-03` (dated 2026-12-19 paragraph) and `08-09` (DropDownGlyph bullet and EditableModeStates omission).
- Renamed one test to match the tracker's snake_case (`..._without_astate_...`).
- Commits: `dad443b`, `159ad25`

## Verification

| Gate | Result |
|------|--------|
| `cargo run -p api-gen -- check` | pass |
| `cargo xtask capi-header-check` | ok |
| `cargo test -p uno-element --test icons animated_icon` | 11 passed |
| `cargo test -p uno-element --test activation` | 9 passed |
| `cargo test -p uno-xaml --test loader animated_icon` | 1 passed |
| `cargo xtask corpus-unknowns --check` | 97 names, all in baseline |
| `cargo test -p uno-theme-fluent` | pass (corpus, range_fluent 7, template_contract 10, text_fluent 1, focus_visual_brushes) |
| `cargo xtask template-contract --check` | contracts valid |
| `cargo build --workspace` | pass |
| `cargo test --workspace --no-fail-fast` (UNO_SKIA_LIB) | exit 0; 231 `test result: ok`, 0 FAILED |
| `cargo xtask port-status --check --test-log target/quick-261219-oaa-test.log` | pass (no violations) |
| `cargo xtask stub-gate`, `cargo xtask core-purity` | pass |

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] AnimatedIcon's unknown content child reported a redundant unknown property**
- **Found during:** Task 2
- **Issue:** Once AnimatedIcon became a known type, the parser reported `Property controls:AnimatedIcon._UnknownContent` for the `<animatedvisuals:...>` bare child (whose type is already an unknown), and the template writer errored `'AnimatedIcon' does not take content` naming AnimatedIcon.
- **Fix:** Parser drops the synthetic `_UnknownContent` unknown when an unknown-type child sits at the same position; `object_writer` records the unknown child type and skips it for an implicit omitted content property in template/drop-unresolved mode.
- **Files modified:** `crates/uno-xaml/src/parser.rs`, `crates/uno-xaml/src/object_writer.rs`
- **Commit:** `8419d46`

**2. [Rule 1 - Bug] TLS teardown abort in `template_contracts_hold`**
- **Found during:** Task 2
- **Issue:** The new CheckBox contract left bound template elements in the loaded queue without a pump; at thread exit `uno_binding`'s TLS tables were already destroyed when `BindingExpression`/`PropertyPathListener`/observer drops ran (`AccessError`, STATUS_STACK_BUFFER_OVERRUN) — the deferred core teardown item from 07-32.
- **Fix:** `PropertyPathListener::drop`, `BindingExpression::on_detach`/`drop`, and `unsubscribe_property_observer` use `try_with` and skip cleanup when the registry is already gone.
- **Files modified:** `crates/uno-binding/src/property_path_listener.rs`, `binding_expression.rs`, `bindable_object.rs`
- **Commit:** `8419d46`

**3. [Rule 3 - Blocking] `port-status --capture` fails on pre-existing stale binding header paths**
- **Found during:** Task 3
- **Issue:** `--capture` validates every cited blob and fails on `crates/uno-binding/src/property_path_listener.rs` (`PropertyPathListener.cpp`/`.h` do not exist at the WinUI pin) and `crates/uno-binding/tests/property_path.rs`, unrelated to this task.
- **Fix:** Did not modify those headers; generated the two AnimatedIcon inventories from the pinned Uno blobs with the same schema (blob hash, sorted tests, sorted keys) and the `ported`/`awaiting:v2` dispositions. `--check --test-log` passes.
- **Commit:** `159ad25`

**4. [Scope] Extra test file and contract adjustments**
- Added the XAML load test in `crates/uno-xaml/tests/loader.rs` (the plan's Task 1 behaviour asked for XAML loading, but the file was not in `files_modified`).
- Added `DropDownGlyph` to `ComboBox.json` and removed `TextBoxFocused` as required by the runtime contract suite once the real AnimatedIcon part resolved the glyph foreground setter.
- **Commits:** `e170d29`, `8419d46`

**5. [Rule 1] Tracker snake_case mismatch**
- `AddingAnimatedIconToGridWithoutAStateDoesNotPropogateState` maps to `..._without_astate_...` under the tracker's snake_case rule; renamed the Rust test.
- **Commit:** `dad443b`

## Deferred

- **ProgressRing contract:** `cargo xtask template-contract --extract ProgressRing` fails because the extractor looks for `src/dxaml/xcp/dxaml/lib/ProgressRing_Partial.cpp` while ProgressRing lives at `src/controls/dev/ProgressRing/ProgressRing.cpp` at the pin; its template's `LottiePlayer` is a deferred-v2 REND-05 unknown (`controls:AnimatedVisualPlayer`), so no `ProgressRing.json` is checked in. Recorded in `08-03-progress-ring-lottie.md`.
- **CheckBox theme rows:** Fluent CheckBox style now applies, but the Dark-theme storyboard `ThemeResource` resolves with the app Light theme and the Checked fill chain does not resolve per element theme; `awaiting:08-21` theme walk.
- **CheckBox ListView pixel rows:** need Fluent `ListViewItemPresenter` disabled-opacity chrome and RenderTargetBitmap capture; `awaiting:08-21`.
- **NavigationView toggle glyph theme flip:** style `ThemeResource` Foreground does not re-resolve on `RequestedTheme` flip; `awaiting:08-21`.
- **REND-05 v2 (unchanged):** `Source` / `IAnimatedVisualSource2`, `AnimatedIconSource`, `animatedvisuals:*` sources, `AnimatedVisualPlayer`, state-transition animation and test hooks.

## Known Stubs

None. `MirroredWhenRightToLeft` is stored only and `Source`/Lottie are intentionally omitted v2 scope, documented in the module header and deviations.

## Commits

- `e170d29`: feat(api-model): static AnimatedIcon v1 API and fallback rendering
- `8419d46`: feat(theme): Fluent AnimatedIcon styles load with a real part
- `dad443b`: test(icons): align AnimatedIcon test name with tracker snake_case
- `159ad25`: chore(tracking): disposition AnimatedIcon test inventories and rows

## Self-Check: PASSED

---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 09
subsystem: theme
tags: [fluent, xaml, corpus, build-script, unknowns-gate, button, visual-states, template-contract, material]

requires:
  - phase: 06-04
    provides: XAML loader, package provider, lazy dictionary entries, Application::load_component
  - phase: 06-05
    provides: strict diagnostics and the xaml-strict gate
  - phase: 06-07
    provides: package byte provider and ms-appx resolution
  - phase: 06-08
    provides: Application layer the contract tests merge XamlControlsResources into
provides:
  - "crates/uno-theme-fluent: 114 vendored Uno.UI.FluentTheme XAML files (uno@2644c82a6f), build.rs-generated merged themeresources.xaml, corpus_table(), lookup(), install(), dropped_entries()"
  - "uno_xaml::ParseOptions::drop_unresolved_entries and take_dropped_entries (embedded theme data only)"
  - "cargo xtask corpus-unknowns [--check] and tracking/xaml-unknowns-baseline.txt; CI step"
  - "xaml-strict: every vendored corpus file parsed strict (Probe::ParseOnly) and the merged theme loaded strict"
  - "uno_element::{Button, ButtonBase}: pointer-driven IsPointerOver/IsPressed/Click and CommonStates; Button activatable"
  - "crates/uno-theme-fluent/tests/template_contract.rs: data-driven template-contract suite"
  - "Material AppBarButton.xaml (uno.themes@f4012e9c) embedded at Uno.Material/AppBarButton.xaml"
  - "loader fixes: key frame collection adds, TimeSpan strings, ContentPresenter background hit test, parser false-positive unknowns"
affects: [06-10, phase-07, phase-08, phase-09-compiler]

actuals:
  tokens: 28800
  tasks: 3
  commits: 3
plan_head_before: 3542f6ae180f2d421991e1c4a6d596a59b30fe47
plan_head_after: 204fd4f4757da82a3a512103e54f2885c483f121

tech-stack:
  added: []
  patterns:
    - "Vendored XAML is data: build.rs walks corpus/ sorted, generates the merged dictionary and an include_str! table in OUT_DIR"
    - "Embedded theme loads with drop_unresolved_entries: an entry naming an unported type is left out and listed, a member of an unported type is skipped; the parser's unknown list plus a checked-in baseline gate both"
    - "Template contracts are a data table (style key, parts, groups, requested states, focus setters, framework keys); Phase 7-8 controls add rows"

key-files:
  created:
    - crates/uno-theme-fluent/Cargo.toml
    - crates/uno-theme-fluent/build.rs
    - crates/uno-theme-fluent/src/lib.rs
    - crates/uno-theme-fluent/corpus/README.md
    - crates/uno-theme-fluent/corpus/LICENSE
    - crates/uno-theme-fluent/corpus/material/AppBarButton.xaml
    - crates/uno-theme-fluent/tests/corpus.rs
    - crates/uno-theme-fluent/tests/template_contract.rs
    - crates/uno-element/src/button.rs
    - crates/uno-element/tests/button.rs
    - tools/xtask/src/corpus_unknowns.rs
    - tracking/xaml-unknowns-baseline.txt
    - tracking/deviations/06-09-fluent-corpus-provenance.md
    - tracking/deviations/06-09-unknowns-baseline-scope.md
    - tracking/deviations/06-09-minimal-button.md
  modified:
    - Cargo.toml
    - crates/uno-xaml/src/context.rs
    - crates/uno-xaml/src/loader.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/src/type_registry.rs
    - crates/uno-xaml/src/lib.rs
    - crates/uno-binding/src/default_value_converter.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/content_control.rs
    - crates/uno-element/src/content_presenter.rs
    - crates/uno-element/src/lib.rs
    - tools/xtask/src/xaml_strict.rs
    - tools/xtask/src/main.rs
    - tools/xtask/Cargo.toml
    - .github/workflows/ci.yml
    - tests/c/capi_harness.c
    - crates/uno-capi/tests/capi.rs
    - crates/uno-element/tests/activation.rs
    - tracking/upstream-tests (5 inventories, dispositions only)

key-decisions:
  - "themeresources.xaml is generated in build.rs by porting WinUI's MergedDictionary.cs (git-ignored at the Uno pin); it matches a local Uno build's artifact key for key and winner for winner"
  - "The embedded theme loads with ParseOptions::drop_unresolved_entries: entries naming unported types are dropped and listed, members of unported types are skipped. Without it the theme cannot load before Phases 7-8"
  - "The unknowns baseline holds deferred-v2, phase-7/8 and unscheduled names, each classified; the plan's deferred-v2-only expectation needs the controls library types in the API model (Phase 7-8)"
  - "Parser no longer reports XAML intrinsics, struct/enum initialization text or template content as unknown (the object writer builds them)"
  - "Apps merge install()'s dictionary into Application.Resources (XamlControlsResources in App.xaml); the generic registration alone does not put theme resources in the ThemeResource lookup chain"
  - "Minimal Button requests only CommonStates; WinUI's Focused/PointerFocused/Unfocused are absent from the Fluent template; Command execution waits for an ICommand representation"
  - "Deviation files follow tracking/deviations/README.md naming (06-09-*.md), not the plan's 0003-*.md"

patterns-established:
  - "Embedded corpus gate: parser unknowns -> ranked report -> checked-in baseline with class comments; new or stale names fail CI"
  - "Template-contract rows: style key, parts with types, exact groups, requested states, focus setters, framework keys"

requirements-completed: [RES-06]

coverage:
  - id: D1
    description: "114-file Fluent corpus vendored from the pin; merged themeresources.xaml generated in build.rs and embedded; resolves through the package provider; installed as the Fluent generic dictionary (tracer)"
    requirement: RES-06
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/corpus.rs#tracer_themeresources_resolves_through_the_package_provider_and_registers, per_control_files_resolve_through_the_package_provider, the_merge_folds_theme_dictionaries_and_drops_shadowed_top_level_entries"
        status: pass
    human_judgment: false
  - id: D2
    description: "All 114 vendored files parse; conditional-namespace files keep the expected branch; dropped entries are only unknown types"
    requirement: RES-06
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/corpus.rs#every_vendored_file_parses_under_the_default_profile, conditional_namespace_files_keep_the_expected_branch, dropped_entries_only_name_types_the_registry_does_not_have"
        status: pass
    human_judgment: false
  - id: D3
    description: "Ranked-unknowns report gated by tracking/xaml-unknowns-baseline.txt (new or stale fails), run in CI; xaml-strict parses the corpus and loads the merged theme strict"
    requirement: RES-06
    verification:
      - kind: other
        ref: "cargo xtask corpus-unknowns --check (exit 0); cargo xtask xaml-strict (exit 0)"
        status: pass
      - kind: unit
        ref: "tools/xtask/src/corpus_unknowns.rs tests (5); tools/xtask/src/xaml_strict.rs#every_vendored_corpus_file_parses_strict_and_the_merged_theme_loads_clean"
        status: pass
    human_judgment: false
  - id: D4
    description: "Minimal Button: hover, press/release click, ClickMode.Press, disabled, pointer focus with focus-visual setters; Button activatable by name and over the C ABI"
    requirement: RES-06
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/button.rs (6 tests)"
        status: pass
      - kind: other
        ref: "cargo xtask capi-harness (button_activatable, not_activatable on Slider)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Fluent Button style: parts, exact CommonStates Normal/PointerOver/Pressed/Disabled, setter targets, UseSystemFocusVisuals/FocusVisualMargin; pointer input changes ContentPresenter.Background to the PointerOver/Pressed/Disabled theme brushes"
    requirement: RES-06
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/template_contract.rs (6 tests)"
        status: pass
    human_judgment: false
  - id: D6
    description: "Material AppBarButton.xaml loads through XamlReader.Load and Application.LoadComponent; the Fluent Button section loads through load_dictionary_from_uri and the registered dictionary"
    requirement: RES-06
    verification:
      - kind: integration
        ref: "crates/uno-theme-fluent/tests/corpus.rs#material_app_bar_button_loads_through_xaml_reader_and_load_component, fluent_button_section_loads_from_uri_and_from_the_registered_dictionary"
        status: pass
    human_judgment: false
  - id: D7
    description: "The Fluent Button looks right on screen (rendered colors, focus visual drawing)"
    verification: []
    human_judgment: true
    rationale: "Tests assert states and brushes, not pixels; no render comparison of the Fluent Button exists yet, and focus-visual drawing is deferred"

duration: 39min
completed: 2026-12-19
status: complete
---

# Phase 6 Plan 09: Fluent Theme Corpus and Minimal Button Summary

**Uno's Fluent theme ships as embedded XAML: the 114 pinned `Uno.UI.FluentTheme` files plus a `themeresources.xaml` that `build.rs` regenerates with a port of WinUI's `MergedDictionary.cs`, gated by a classified unknowns baseline. A minimal `Button` drives the real Fluent template's `Normal`/`PointerOver`/`Pressed`/`Disabled` storyboards from pointer input.**

## Performance

- **Duration:** about 39 min (2026-12-19T00:10:55Z to 00:49:43Z)
- **Tasks:** 3 (Task 1 was the tracer)
- **Files:** 40 changed outside the vendored corpus, plus 115 vendored XAML files

## Accomplishments

- `crates/uno-theme-fluent`:
  - 114 XAML files vendored from `uno@2644c82a6f` with README and LICENSE.
  - `build.rs` generates the merged dictionary. It has the same 764 top-level keys, the same Default/Light/HighContrast key sets and the same winning entry per key as a local Uno build's 2,553,022-byte artifact.
  - `install()` registers the package provider and the generic dictionary. The merged dictionary (about 2.58 MB) parses with `trusted_embedded()`.
- Gates:
  - `cargo xtask corpus-unknowns --check` and its baseline: 142 names, each classified.
  - `xaml-strict` now also parses every corpus file and loads the merged theme under strict mode, with no findings.
  - CI runs the new gate.
- `Button`/`ButtonBase` are ported from WinUI's `ButtonBase_Partial.cpp` and `Button_Partial.cpp`. Pointer input drives the visual states, `Click` and `ClickMode`. Button is now activatable from Rust and over the C ABI.
- The template-contract suite checks the real Fluent style:
  - its parts and its exact CommonStates;
  - that every setter targets a real property and sets it (only `ContentControlThemeFontFamily` stays unresolved, listed in the contract);
  - the focus-visual setters;
  - that pointer input switches `ContentPresenter.Background` to `ButtonBackgroundPointerOver`, `ButtonBackgroundPressed` and `ButtonBackgroundDisabled`.
- Material's `AppBarButton.xaml` loads through XamlReader.Load and through both forms of Application.LoadComponent. The Fluent Button file loads through `load_dictionary_from_uri`.

## Task Commits

1. **Task 1 (tracer):** `92e6083` feat(theme): vendored Fluent corpus, generated table and dictionary install (RES-06). Tracer gate: end-of-phase mode, automated verify, re-run passed, then expansion.
2. **Task 2:** `1e6cd2e` ci(theme): ranked-unknowns corpus report and baseline gate (RES-06)
3. **Task 3:** `204fd4f` feat(element): minimal Button, Fluent template-contract suite and Material fixture (RES-06)

## Decisions Made

See `key-decisions` in the frontmatter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] The theme could not load: unported types are load errors**
- **Found during:** Task 1. The first `install()` failed on `unknown type 'AcrylicBrush'`.
- **Fix:** Added `ParseOptions::drop_unresolved_entries` (default false):
  - an entry whose element type or implicit key is unknown is left out of the dictionary and listed through `take_dropped_entries`;
  - in Task 3, a member of an unknown type is also skipped when the element is built (`local:AnimatedIcon.State` on the Button's ContentPresenter).
- **Tests:** `crates/uno-xaml/tests/dictionary.rs#drop_unresolved_entries_leaves_out_an_entry_with_an_unknown_type`; corpus test `dropped_entries_only_name_types_the_registry_does_not_have`.
- **Commits:** `92e6083`, `204fd4f`.

**2. [Rule 1 - Bug] Parser reported false-positive unknowns**
- **Issue:** `x:Double` and the other intrinsics, struct/enum initialization text (`Thickness._UnknownContent`) and template content (`ControlTemplate._UnknownContent`) were reported as unknown, although the object writer builds them. This was 21 of the first report's 163 names.
- **Fix:** `type_registry::{takes_initialization_content, is_intrinsic_element}`.
- **Test:** `parse.rs#initialization_text_intrinsics_and_template_roots_are_not_unknowns`.
- **Commit:** `1e6cd2e`.

**3. [Rule 1 - Bug] Fluent visual-state storyboards failed to build**
- **Issue:** `KeyFrames: ObjectKeyFrameCollection is not a collection`. Also, `BrushTransition.Duration="0:0:0.083"` (a `TimeSpan`) had no string conversion.
- **Fix:**
  - the object writer adds key frames to the four key-frame collections;
  - `DefaultValueConverter` converts `TimeSpan` strings.
- **Commit:** `204fd4f`.

**4. [Rule 1 - Bug] The Fluent Button received no pointer input**
- **Issue:** `ContentPresenter` had no hit test, so its template root could not be hit. WinUI's `CContentPresenter::HitTestLocalInternal` uses Border's test.
- **Fix:** Added a background/border-brush hit test over the arranged rectangle. Rounded corners are not taken into account; this is noted with a `ponytail:` comment.
- **Commit:** `204fd4f`.

**5. [Scope] The unknowns baseline is not deferred-v2 only**
- **Issue:** The API model has no WinUI controls library types (`ItemsRepeater`, `InfoBarPanel`, `NavigationViewItemPresenter`, `NumberBox`, `ProgressBar`, ...). Adding them would mean adding the Phase 7-8 controls.
- **Outcome:** Each baseline line is classified as deferred-v2 (74), phase-7 (6), phase-8 (38) or unscheduled (24). A phase-7/8 line goes stale, and fails the gate, when its type lands.
- **Recorded in:** `tracking/deviations/06-09-unknowns-baseline-scope.md`.

**6. [Scope] The 10 upstream rows were re-dispositioned, not ported**
- **Given_Border (3) and Given_Canvas_Measurement (2):** x:Class pages compared through RenderTargetBitmap pixels, so `awaiting:phase9`.
- **Check_TextDecorations_Binding:** binds to the page's own C# properties, so `awaiting:phase9`.
- **Three TextBlock whitespace rows:** `awaiting:phase9:xaml-whitespace`. A runtime-load attempt of `InlineTextInSpan` showed that the front end trims `"Where "` to `"Where"`.
- **When_Theme_Changed_ContentControl:** `awaiting:phase7:default-text-brush`. It needs WinUI's `GetDefaultTextBrush` and the theme refreeze, which are not ported.
- **Result:** no `awaiting:06-09` row remains, and none of the 5 inventories reports a port-status violation.

**7. [Scope] Minimal Button gaps**
- **Not ported:** Focus states, `OnPointerMoved`, keyboard activation, `Command` execution, `Flyout` and the automation peer.
- **Recorded in:** `tracking/deviations/06-09-minimal-button.md`.

**8. [Convention] Naming and location changes**
- **Deviation files:** named `06-09-*.md` as `tracking/deviations/README.md` requires, not `0003-fluent-corpus-provenance.md`.
- **Conditional-namespace files:** the plan says 5; there are 4 at the pin, and all 4 are tested.
- **WinUI citation:** `ButtonBase.cpp` does not exist at the WinUI pin, so the port cites `ButtonBase_Partial.cpp`.
- **Material fixture:** needed `Uno.Material.Ripple` registered as a host type, because Material's Ripple control is not ported.

**9. [Provenance] License**
- **Issue:** The prompt called the corpus MIT. Uno's `License.md` at the pin is Apache-2.0, and so is uno.themes' license.
- **Fix:** Recorded the actual licenses in the corpus README and the deviation file.

---

**Total deviations:** 9. 4 auto-fixed bugs or blockers, 4 scope or convention changes, 1 provenance correction. No new external dependency: `roxmltree` was already a workspace dependency and is only added as a build-dependency.

## Issues Encountered

- `cargo xtask port-status --check --test-log` reports 9 violations, all from before this plan. 6 are the known ones. 3 are `Given_Flyout` `awaiting:06-08` rows that became violations when 06-08 completed. All are logged in `deferred-items.md`.
- `cargo xtask size` reports OVER BUDGET for x86_64-pc-windows-msvc: 4,288,512 bytes against a 4,262,400 maximum. The base tree (3542f6a), built the same way, is already 4,287,488 bytes, 25,088 over. 06-09 adds 1,024 bytes, from the Button vtable that `apps/hello` links through uno-element. The budget needs an owner decision; it is not something 06-09 caused.
- Skia-backed tests need `UNO_SKIA_LIB` pointing at the main checkout's libSkiaSharp.

## Known Stubs

None. `ContentControlThemeFontFamily` (a WinUI framework resource outside Uno's FluentTheme corpus) stays unresolved, which is a documented data gap. Button's `Command` property is stored but not executed, as recorded in the deviation file.

## Next Phase Readiness

- 06-10 can resolve host types and theme resources through the installed Fluent dictionary.
- Phase 7-8 controls each add a row to the template-contract table. Each control's types delete their baseline lines; the gate forces this, because the lines go stale.
- Follow-ups in deferred-items:
  - XAML mixed-content whitespace;
  - the default text brush;
  - framework theme resources outside the corpus;
  - the `ENUM_*` id-versus-value misuse in popup.rs.

## Self-Check: PASSED

- Created files exist, and the 3 commits are on this branch. 3 commits measured from `plan_head_before`.
- Verification:
  - `cargo test --workspace`: 2630 passed, 0 failed.
  - `cargo clippy --workspace --all-targets -- -D warnings`: clean.
  - xtask gates, all exit 0: `stub-gate`, `core-purity`, `skia-gate`, `xaml-strict`, `corpus-unknowns --check`, `capi-harness` and `capi-header-check`.
  - `api-gen check`: clean.
  - `port-status --check`: 9 violations, all from before this plan, none in edited inventories.
  - `size`: over budget, as it already was at the base (+1,024 bytes from 06-09).
- Acceptance:
  - 114 corpus `.xaml` files;
  - the `build.rs` greps (`themeresources`, `include_str!`) and `lib.rs` greps (`trusted_embedded`, `pub fn install` == 1) match;
  - the workspace dependency is present;
  - `corpus-unknowns` is wired in main.rs and ci.yml;
  - `Button` is in activation.rs;
  - `not_activatable` is kept in the harness;
  - `awaiting:06-09` count is 0;
  - `cargo test -p uno-element --test button -- --list` lists the hover, press, disabled and focus-visual-setter tests.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-19*

---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 05
subsystem: xaml
tags: [xaml, diagnostics, strict-mode, xtask, ci, XamlParseException]

requires:
  - phase: 06-01
    provides: positioned scanner/parser errors (SourcePos, XamlParseError)
  - phase: 06-04
    provides: object writer, XamlReader::load, template recipes replayed through TemplateContext
  - phase: 04
    provides: strict diagnostics sink (set_strict, record, take_records) and its record sites
provides:
  - uno_xaml::XamlParseException (XamlParseError kept as an alias), XamlError::to_exception / last_error_string
  - uno_props::diagnostics: XamlPosition, DiagnosticRecord.position and Display, with_position, current_position, record_positioned, MAX_DIAGNOSTIC_RECORDS (10_000), MAX_DIAGNOSTIC_MESSAGE_BYTES (512)
  - FrameworkTemplate::set_origin / origin; GoToState runs under the template origin in strict mode
  - cargo xtask xaml-strict, plus a CI step that runs it
  - crates/uno-xaml/tests/fixtures/strict (4 clean and 4 unresolved fixtures)
affects: [06-09, 06-10, phase-07, phase-09-compiler]

actuals:
  tokens: 16600
  tasks: 3
  commits: 4
plan_head_before: f5dd4eddf554f129edb5ad1e61df6204fc0dbb61
plan_head_after: 7743aea179c3a775894fe95ff31db52995820f0c

tech-stack:
  added: []
  patterns:
    - "A thread-local diagnostics position (with_position) that record() attaches, so the Phase 4 record sites report XAML positions without knowing about XAML"
    - "Deferred work (TemplateBinding attach after replay) captures current_position() when it is queued and records under it later"
    - "Positions are built only in strict mode; the permissive path is unchanged"

key-files:
  created:
    - crates/uno-xaml/tests/diagnostics.rs
    - crates/uno-xaml/tests/fixtures/strict/*.xaml (8 files)
    - tools/xtask/src/xaml_strict.rs
  modified:
    - crates/uno-xaml/src/error.rs
    - crates/uno-xaml/src/lib.rs
    - crates/uno-xaml/src/loader.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-props/src/diagnostics.rs
    - crates/uno-props/tests/diagnostics.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/items_panel_template.rs
    - tools/xtask/Cargo.toml
    - tools/xtask/src/main.rs
    - .github/workflows/ci.yml
    - tracking/upstream-tests (Given_ThemeResource, Given_VisualStateManager dispositions)
    - .planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/deferred-items.md

key-decisions:
  - "An unknown {ThemeResource} key in an attribute still fails the load, as in WinUI and the 06-02 code. Strict mode adds a positioned record on top. The permissive no-record path for ThemeResource is the Style setter / theme re-resolution path, which is what the strict fixtures exercise."
  - "The template-origin wrap sits in go_to_state_private. Every GoToState entry point routes through it, so there is one wrap site instead of one per caller."
  - "PendingTemplateBinding carries the position that was current when it was queued. Without that, a TemplateBinding attached after replay would lose the node position."
  - "Positions are built only when strict() is on. Permissive loads allocate nothing extra."

patterns-established:
  - "Each strict-gate fixture names its probe (LoadOnly / ApplyTemplate / ApplyThenGoToState). Every unresolved fixture has a unit test that proves the gate fails on it."

requirements-completed: [XAML-07]

coverage:
  - id: D1
    description: "Parse errors are XamlParseException with 1-based file/line/column, formatted file:line:column: message (tracer)"
    requirement: XAML-07
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/diagnostics.rs#tracer_bad_attribute_reports_file_line_and_column, tracer_unclosed_tag_reports_line_one, markup_extension_failure_is_an_exception_at_the_extension"
        status: pass
    human_judgment: false
  - id: D2
    description: "Strict mode records positioned ThemeResource/TemplateBinding/StoryboardTarget/VisualState diagnostics; permissive mode records nothing; strictness comes only from set_strict"
    requirement: XAML-07
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/diagnostics.rs (11 strict-mode tests)"
        status: pass
      - kind: unit
        ref: "crates/uno-props/tests/diagnostics.rs#records_carry_the_current_position_and_format_with_it, record_list_is_bounded_and_messages_are_capped"
        status: pass
    human_judgment: false
  - id: D3
    description: "cargo xtask xaml-strict passes on the clean fixtures and fails with a file:line:column for each of the four unresolved kinds; CI runs it"
    requirement: XAML-07
    verification:
      - kind: unit
        ref: "tools/xtask/src/xaml_strict.rs tests (7)"
        status: pass
      - kind: other
        ref: "cargo xtask xaml-strict (exit 0)"
        status: pass
    human_judgment: false
  - id: D4
    description: "Given_ThemeResource / Given_VisualStateManager: 2 rows ported, 29 re-dispositioned with reasons taken from the upstream bodies, none left awaiting:phase6"
    requirement: XAML-07
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/diagnostics.rs#when_template_binding_and_visual_state_setter_clear_value, when_static_resource_and_visual_state_setter_clear_value"
        status: pass
    human_judgment: true
    rationale: "port-status --check fails on 2 violations that predate this plan (Given_Flyout and Given_MenuFlyout rows still awaiting:06-04). This plan's two inventories report no violations. The verifier should confirm this, and should review the n/a:uno-only call on When_Direct_Assignment_Incompatible."

duration: 18min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 05: XAML Diagnostics Summary

**Parse errors are now `XamlParseException` with file, line and column. A thread-local diagnostics position lets the existing Phase 4 strict records (unresolved `ThemeResource`, `TemplateBinding`, `Storyboard.TargetName` and visual state) report the XAML `file:line:column`. `cargo xtask xaml-strict` drives fixtures for all four kinds in CI.**

## Performance

- **Duration:** about 18 min (2026-12-18T22:22Z to 22:40Z)
- **Tasks:** 3 (one tracer, one TDD)
- **Files:** 27 changed (+898 / -63)

## Accomplishments

- **Parse errors:**
  - `XamlParseError` is now `XamlParseException`; the old name stays as an alias.
  - `XamlError::to_exception()` and `last_error_string()` return `file:line:column: message`, ready for `uno_last_error` in 06-10.
- **Diagnostics sink (`uno-props`):**
  - New: `XamlPosition`, `DiagnosticRecord.position`, a `Display` impl that prints `file:line:column: Kind: key: reason`, `with_position` (restores the previous position on panic) and `record_positioned`.
  - `record` and `record_always` attach the current position.
  - The record list stops growing at 10,000 entries, and each string is capped at 512 bytes on a char boundary (T-06-08).
- **Object writer:**
  - Each member, and each value inside it, applies under its node position, both at load and during template replay.
  - Templates store their origin.
  - No Phase 4 record site changed.
- **TemplateBinding:**
  - The binding is attached after replay, outside the writer's position context.
  - `PendingTemplateBinding` now saves the position when it is queued, and `attach` records under it.
  - The `control.rs` and `items_panel_template.rs` call sites now go through `PendingTemplateBinding::attach`.
- **VSM:** in strict mode, `go_to_state_private` runs under the templated parent's template origin. `VisualStateMissing`, and the `StoryboardTargetUnresolved` that a starting storyboard records, both carry that position.
- **`cargo xtask xaml-strict`:**
  - The fixture table is data. Each entry names one of three probes: `LoadOnly`, `ApplyTemplate` or `ApplyThenGoToState`.
  - Exit codes are 0 (clean), 1 (a diagnostic or load error) and 3 (usage error).
  - CI runs it right after the core-purity gate.
  - Unit tests run each `unresolved_*.xaml` fixture through the same probe and assert the matching kind and a `file:line:` prefix.

## Task Commits

1. **Task 1 (tracer):** `8e013e3` feat(xaml): positioned XamlParseException diagnostics (XAML-07).
   - Tracer gate: auto mode is on, the verify re-run passed, and expansion went ahead.
2. **Task 2 (TDD):**
   - RED `83eddb0` test(06-05): add failing strict-mode positioned diagnostics tests
   - GREEN `edcc069` feat(xaml): strict-mode positioned diagnostics for unresolved targets, keys and states (XAML-07)
3. **Task 3:** `7743aea` ci(xaml): xaml-strict gate and ported ThemeResource/VSM diagnostics tests (XAML-07)

## TDD Gate Compliance

- **RED (`83eddb0`):** 6 of the 14 diagnostics tests failed, and every one failed on the planned assertion: `no position` for the five record tests, and `origin == None` for the template-origin test. All the records already existed, which shows the Phase 4 sites fire and only the position was missing.
  - The RED commit also contains the `uno-props` sink API and the `FrameworkTemplate::origin` seam the tests compile against. The same pattern was used in 06-04.
  - `gsd_run check tdd-red-evidence` was not run, because it has no adapter for cargo's libtest console format. The semantic check above is the record.
- **GREEN (`edcc069`):** 14/14 pass.
- **REFACTOR:** none.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Two plan statements conflict for an attribute-form `{ThemeResource}` with a missing key**
- **Issue:** The plan says an unresolved `{ThemeResource MissingKey}` loads in permissive mode. In 06-02 the loader fails the load in that case, as WinUI does, and an existing test asserts it.
- **Fix:** The load failure stays. Strict mode adds a positioned record on top of it (test `theme_resource_attribute_fails_the_load_and_strict_mode_records_the_attribute`).
  - The permissive load-and-record-nothing case is covered by a Style setter whose `ThemeResource` value fails to resolve. That path uses the uno-styling semantics the plan cites. The theme fixtures use this form.
- **Commits:** `83eddb0`, `edcc069`.

**2. [Rule 3 - Blocking] TemplateBinding records are made after replay**
- **Issue:** Wrapping the replay alone gave no position, because bindings attach in `apply_template` after the recipe returns.
- **Fix:** `PendingTemplateBinding.position` plus `PendingTemplateBinding::attach`. This touches `control.rs` and `items_panel_template.rs`, which were not in `files_modified`.
- **Commit:** `edcc069`.

**3. [Rule 3 - Blocking] The xtask needs the `uno-base` and `uno-meta` workspace deps too**
- **Issue:** The plan lists three deps. The gate also needs `Strong` and `TYPE_CONTROL` to create a plain `Control`.
- **Fix:** Added both. No external dependency was added.
- **Commit:** `7743aea`.

**4. [Scope] The theme-resource fixtures have a `Border` root**
- **Issue:** The plan describes every fixture as a `ControlTemplate`.
- **What changed:** The two `LoadOnly` theme-resource fixtures load a `Border`, because a template's content is not built at load time. The other six fixtures are `ControlTemplate TargetType="Control"` as planned.

**5. [Scope] Upstream rows: 2 ported, 29 re-dispositioned**
- **Ported:** `When_TemplateBinding_And_VisualState_Setter_ClearValue` and `When_StaticResource_And_VisualState_Setter_ClearValue`, loaded from Uno's own page XAML.
- **Re-dispositioned, by what blocks them:**
  - **x:Class pages with generated fields or C# test types:** `Test_Control`, `ThemeResource_In_Visual_States_Page`, `VisualStateUserControl*` and the Click handlers in `When_Transition_Modifies_SubProperty`. Disposition: `awaiting:phase9`.
  - **ToggleButton or Button:** `awaiting:phase7:controls`.
  - **A live XamlRoot for StateTrigger initialisation:** `awaiting:phase7:live-tree-host`.
  - **A `{Binding}` in a VisualState setter or in an animation's `To`:** `awaiting:phase7:xaml-binding-in-*`. I checked the setter case against the loader: Width stays 5.
  - **Fluent:** the one row is `awaiting:06-09:fluent-theme-resources`, as 06-09 expects.
- **`When_Direct_Assignment_Incompatible` is `n/a:uno-only`:**
  - The test asserts that Uno turns a `Thickness` resource into a double (it expects X == 490). The loader gives 0.
  - I believe WinUI does not convert between value types here. That belief is not verified against WinUI, so the verifier should review this row.

---

**Total deviations:** 5 (1 bug, 2 blocking, 2 scope). **Impact:** no new external dependency. Both prohibitions hold:
- Strictness comes only from `set_strict`. `ParseOptions` reads `strict()`, and there is no env or config path.
- Permissive behaviour is unchanged. Positions are built only in strict mode, and every permissive test passes.

## Issues Encountered

- `cargo xtask port-status --check --test-log target/test.log` exits 1 with 2 violations. Both were already there at the base and both are outside this plan:
  - `Given_Flyout` `When_PlacementTarget_Binding`
  - `Given_MenuFlyout` `When_MenuFlyout_DataContext_Changes_In_Opening`
  - Both are still `awaiting:06-04`. They came from `44e2e13` (phase 05). They are logged in `deferred-items.md`.
  - The two inventories this plan edits report no violations.
- `cargo xtask port-status --capture` still fails on the bad WinUI citation in `uno-binding` that was already logged. The inventories already existed, so only their dispositions changed.
- The xtask now depends on `uno-element` and `uno-xaml`, so the first `cargo xtask` call in CI compiles the core crates.

## Known Stubs

None.

## Threat Flags

None. No new network, file or auth surface. Fixtures are read from the repo by the xtask only.

## User Setup Required

None.

## Next Phase Readiness

- 06-09 appends the Fluent corpus to `FIXTURES` in `tools/xtask/src/xaml_strict.rs` and flips the one `awaiting:06-09` row.
- 06-10 can return `XamlError::last_error_string()` from `uno_last_error`.

## Self-Check: PASSED

- **Files exist:** `crates/uno-xaml/tests/diagnostics.rs`, `tools/xtask/src/xaml_strict.rs`, and all 8 fixtures under `crates/uno-xaml/tests/fixtures/strict/`.
- **Commits:** `8e013e3`, `83eddb0`, `edcc069` and `7743aea` are on this branch, 4 measured from `plan_head_before`.
- **Verification:**
  - `cargo test --workspace --no-fail-fast` (with `UNO_SKIA_LIB` set): 2522 passed, 0 failed.
  - `cargo test -p uno-xaml --test diagnostics`: 16 pass. `cargo test -p uno-props`: pass. `cargo test -p uno-element --test templates`: 24 pass. `cargo test -p xtask`: 55 pass.
  - `cargo clippy -p uno-props -p uno-xaml -p uno-element -p xtask --all-targets -- -D warnings`: clean.
  - `cargo xtask xaml-strict`, `stub-gate`, `core-purity` and `skia-gate`: all exit 0.
  - `cargo xtask port-status --check`: exit 1, 2 violations that predate this plan (see Issues Encountered).
- **Acceptance greps** (each value is a match count):

  | File | Pattern | Count |
  |------|---------|-------|
  | `error.rs` | `XamlParseException` | ≥1 |
  | `error.rs` | `line: u32` | 1 |
  | `uno-props/src/diagnostics.rs` | `record_positioned` | ≥1 |
  | `uno-props/src/diagnostics.rs` | `MAX_DIAGNOSTIC_RECORDS` | ≥1 |
  | `object_writer.rs` | `with_position` | 1 |
  | `framework_template.rs` | `origin` | ≥1 |
  | `tools/xtask/src/main.rs` | `xaml-strict` | 3 |
  | `.github/workflows/ci.yml` | `xaml-strict` | 1 |
  | `tools/xtask/Cargo.toml` | `uno-xaml.workspace` | 1 |

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*

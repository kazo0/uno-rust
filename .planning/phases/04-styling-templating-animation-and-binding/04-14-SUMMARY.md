---
phase: 04-styling-templating-animation-and-binding
plan: 14
subsystem: ui-core
tags: [rust, uno-element, uno-styling, uno-props, theme-flip, strict-diagnostics, visual-state-manager, state-change, phase-gate, validation]
status: complete
requires:
  - phase: 04-styling-templating-animation-and-binding
    provides: "04-05: ThemeResource re-resolution, framework_theming provider, ActualTheme/ActualThemeChanged; 04-09: theme animations and ThemeGenerator; 04-10: ControlTemplate/TemplateContext/definition scope; 04-11: VisualStateManager/VisualTransition; 04-12: layout transitions/EntranceThemeTransition; 04-13: DataTemplate realisation"
provides:
  - "crates/uno-element/tests/theme_flip.rs: 46 tests (template-internal + brush consumers, 34 ported Given_ElementTheme rows)"
  - "crates/uno-element/tests/state_change.rs: 5 tests (templated control + transitions + theme animations + strict/permissive split)"
  - "crates/uno-element/tests/strict_diagnostics.rs: 8 tests + support/strict.rs shared strict harness"
  - "ThemeResource template definition scope (set_theme_resource_with_scope / TemplateContext::set_theme_resource)"
  - "animated ThemeResource bindings for VisualState setters (set/clear_theme_resource_animated)"
  - "Control/ContentControl/UserControl for_each_child expose the template root to the theme walk"
  - "post-walk ActualThemeChanged ordering (children updated before ancestor events)"
  - "04-VALIDATION.md filled with all 13 requirement rows green and nyquist_compliant: true"
affects: [phase5, phase6, phase7]

estimate:
  tokens: 50000
  raw_tokens: 50000
  tasks: 3
  confidence: low

actuals:
  tokens: 39000
  tasks: 3
  commits: 3
plan_head_before: b059b58911c8670bf5a9de10ba2848482b2f1a51
plan_head_after: 17cf382526b9f041d34872881c8be367aaf05128

tech-stack:
  added: []
  patterns:
    - "ThemeResourceRef carries an optional ResourceScope so template members re-resolve through the template's captured definition scope"
    - "VSM ThemeResource setters attach a theme listener (token-in-ctx registry) that re-applies the resolved value at animation precedence while the state is active"
    - "Control/ContentControl/UserControl for_each_child yield the template root when applied, so the inherited-property and theme walks reach template members"
    - "FrameworkElement.ActualTheme is written pre-order; ActualThemeChanged is raised post-walk (descendants before ancestors, WinUI CFrameworkElement order) via register_post_theme_changed_listener"
    - "Shared strict-diagnostics harness in tests/support/strict.rs: strict_clean / strict_records with a Drop guard"

key-files:
  created:
    - crates/uno-element/tests/state_change.rs
    - crates/uno-element/tests/strict_diagnostics.rs
    - crates/uno-element/tests/support/strict.rs
  modified:
    - crates/uno-element/tests/theme_flip.rs
    - crates/uno-element/tests/support/mod.rs
    - crates/uno-styling/src/theme_resource.rs
    - crates/uno-styling/src/lib.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/content_control.rs
    - crates/uno-element/src/user_control.rs
    - crates/uno-element/src/visual_state_group.rs
    - crates/uno-element/src/visual_state_manager.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-props/src/theming.rs
    - crates/uno-props/src/lib.rs
    - .planning/phases/04-styling-templating-animation-and-binding/04-VALIDATION.md
    - .planning/phases/04-styling-templating-animation-and-binding/deferred-items.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty*.cs.json

key-decisions:
  - "Template-internal ThemeResource consumers resolve through the template's captured ResourceScope: ThemeResourceRef stores the scope and re-resolves with lookup_with_scope; TemplateContext::set_theme_resource is the recipe-side helper"
  - "VSM ThemeResource-valued setters re-resolve while active through a per-(target, property) theme listener that writes set_animated_value; the binding is cleared when the state is left or a plain setter replaces it"
  - "ActualThemeChanged is raised post-walk while generic theme listeners stay pre-order: the existing pre-order listener contract is preserved and WinUI's child-before-parent ActualThemeChanged order is matched"
  - "Given_ElementTheme: 17 of the 95 queued rows were ported in theme_flip.rs; the rest are re-dispositioned with body-grounded reasons (phase6 xaml/fluent-theme-resources, phase5 popups, phase7 controls, 2 n/a Uno-only APIs)"
  - "The 46 DependencyProperty awaiting:04-14 rows are structural citation-boundary rows (uno-props below the owning crate); re-dispositioned to n/a with the boundary reason and coverage pointers (deferred-items)"

requirements-completed: [RES-02, RES-05, TMPL-04, ANIM-03]

coverage:
  - id: D1
    description: "Criterion 2 in full: app- and element-level theme flips recolor template-internal ThemeResource consumers (brush value, template-part property, property-held brush), leave StaticResource unchanged, fire ActualThemeChanged, and record nothing in strict mode"
    requirement: RES-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/theme_flip.rs#template_internal_theme_resources_recolor_on_app_flip"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/theme_flip.rs#brush_and_template_consumers_recolor_on_element_flip"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/strict_diagnostics.rs#strict_theme_flip_inside_template_records_nothing"
        status: pass
    human_judgment: false
  - id: D2
    description: "Criterion 4 in full: GoToState over a fully templated control runs the FadeIn theme transition storyboard and generated storyboard, applies setters at animation precedence, raises Changing then Changed, snaps without transitions, clears setters returning to the first state; ThemeResource setter re-resolves while active; EntranceThemeTransition runs on the control root"
    requirement: TMPL-04
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/state_change.rs#transition_storyboard_runs_and_setters_apply_at_animation_precedence"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/state_change.rs#transition_storyboard_is_the_fade_in_theme_timeline"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/state_change.rs#theme_resource_setter_reflips_while_state_is_active"
        status: pass
    human_judgment: false
  - id: D3
    description: "Strict diagnostics (D-06): every healthy scenario asserts an empty record list with strict on; missing part and missing state degrade permissively and record exactly TemplatePartMissing / VisualStateMissing in strict mode"
    requirement: RES-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/strict_diagnostics.rs#strict_template_apply_and_part_lookup_records_nothing"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/strict_diagnostics.rs#strict_missing_part_records_exactly_one_diagnostic"
        status: pass
      - kind: unit
        ref: "crates/uno-element/tests/strict_diagnostics.rs#strict_missing_state_records_exactly_one_diagnostic"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/state_change.rs#missing_part_strict_only_records_template_part_missing"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/state_change.rs#missing_state_strict_records_visual_state_missing"
        status: pass
    human_judgment: false
  - id: D4
    description: "Phase gate: workspace tests, port-status, stub-gate, core-purity, skia-gate, api-gen check, capi-header-check, image-diff --all and clippy green; validation map filled"
    requirement: ANIM-03
    verification:
      - kind: automated_ui
        ref: "cargo test --workspace --no-fail-fast (137 test binaries ok, 0 failed)"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask port-status --check --test-log target/test.log"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask stub-gate && cargo xtask core-purity && cargo xtask skia-gate && cargo run -p api-gen -- check && cargo xtask capi-header-check && cargo xtask image-diff --all && cargo clippy --workspace --all-targets -- -D warnings"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask size — FAILED: actual=4011008 max=3801088 delta=+209920 (Phase 4 code growth; budget not re-baselined)"
        status: fail
    human_judgment: true
    rationale: "The size gate is over budget by 209,920 bytes from Phase 4 production code growth (not the 04-14 test suites). The plan prohibits re-baselining size-budget.toml; the owner must decide on a justified budget update or a size-trimming follow-up."

duration: ~1h 20m
completed: 2026-12-17
---

# Phase 4 Plan 14: Phase Integration Suites and Gate Summary

**Strict theme-flip, state-change and strict-diagnostics integration suites closing Phase 4: template-internal and brush ThemeResource consumers recolor on both flip paths with strict-clean records; a fully templated control runs FadeIn/generated transition storyboards, theme-animated setters and EntranceThemeTransition with the strict/permissive split proven in one binary; validation map filled and every gate green except the size budget (+209,920 bytes over the Phase 3 max).**

## Performance

- **Duration:** ~1h 20m
- **Tasks:** 3
- **Files modified:** 24 (3 test files created, 13 source/planning files modified, 6 tracker inventories updated)

## Accomplishments

- `theme_flip.rs` extended with the criterion-2 template-internal suite: a `ContentControl` template built with a definition-scope dictionary, three live consumers (`RootBorder.Background` ThemeResource brush, `PART_Border.Tag` ThemeResource value, `PART_BrushHost.Background` property-held brush with a ThemeResource `Color`) plus a StaticResource value; app-level and element-level flips assert recolor, StaticResource unchanged, `ActualThemeChanged` and strict-clean records. 17 further `Given_ElementTheme` rows ported (46 tests total).
- `state_change.rs`: a fully built templated control (named Border part, `Normal`/`Active` states with a `{ThemeResource StateBrush}` Background setter and numeric Opacity setter, a `Normal->Active` `VisualTransition` carrying a 04-09 `ThemeGenerator` FadeIn storyboard plus a `GeneratedDuration` generated storyboard, and an `EntranceThemeTransition` on the control root). Verifies transition timing, event order, animation-precedence setters, snap, setter clearing, live ThemeResource re-resolution while active, and the strict/permissive missing part/state split.
- `strict_diagnostics.rs` + `support/strict.rs`: shared strict harness (`strict_clean` / `strict_records` with a panic-safe guard) used by all three suites; healthy scenarios (template apply, VSM change, theme flip in a template, style ThemeResource, binding) assert an empty record list; negative scenarios assert exactly one diagnostic.
- Production seams required for the truths: `ThemeResourceRef` carries a template definition `ResourceScope` (`set_theme_resource_with_scope`, `TemplateContext::set_theme_resource`); animated ThemeResource bindings for VSM setters; Control/ContentControl/UserControl `for_each_child` expose the template root so the theme walk reaches template members; post-walk `ActualThemeChanged` ordering (`register_post_theme_changed_listener`) matching WinUI child-before-parent order while keeping pre-order generic theme listeners.
- `04-VALIDATION.md`: all 13 requirement rows ✅ green, Wave 0 and sign-off boxes checked, `nyquist_compliant: true`, `status: validated`.
- Tracker: all `awaiting:04-14` rows resolved (17 more `Given_ElementTheme` rows ported, the rest re-dispositioned with body-grounded reasons; the 46 structural `Given_DependencyProperty*` citation-boundary rows re-dispositioned to `n/a:` with coverage pointers, recorded in `deferred-items.md`).

## Task Commits

1. **Task 1: Tracer — strict theme-flip suite with template-internal consumers** - `a3b3eeb` (test)
2. **Task 2: State-change suite with transitions, theme animations and strict gates** - `b7440a7` (test)
3. **Task 3: Phase gate run and validation map filled** - `17cf382` (test)

## Files Created/Modified

- `crates/uno-element/tests/theme_flip.rs` — template-internal + brush scenarios and ported Given_ElementTheme rows (46 tests)
- `crates/uno-element/tests/state_change.rs` — criterion-4 state-change suite (5 tests)
- `crates/uno-element/tests/strict_diagnostics.rs` — strict-mode healthy/negative suite (8 tests)
- `crates/uno-element/tests/support/strict.rs`, `support/mod.rs` — shared strict harness
- `crates/uno-styling/src/theme_resource.rs`, `lib.rs` — scoped ThemeResource references + animated VSM theme bindings
- `crates/uno-element/src/framework_template.rs` — `TemplateContext::set_theme_resource`
- `crates/uno-element/src/control.rs`, `content_control.rs`, `user_control.rs` — template root in `for_each_child`
- `crates/uno-element/src/visual_state_group.rs`, `visual_state_manager.rs` — ThemeResource-valued VSM setters
- `crates/uno-props/src/theming.rs`, `lib.rs`; `crates/uno-element/src/framework_element.rs` — post-walk ActualThemeChanged
- `.planning/phases/04-styling-templating-animation-and-binding/04-VALIDATION.md`, `deferred-items.md`
- `tracking/upstream-tests/uno/.../Given_ElementTheme.cs.json`, `Given_DependencyProperty*.cs.json`

## Verification

Full gate run (with `UNO_SKIA_LIB` set):

| Command | Result |
|---|---|
| `cargo test --workspace --no-fail-fast` (log at `target/test.log`) | exit 0 — 137 test binaries ok, 0 failed |
| `cargo xtask port-status --check --test-log target/test.log` | exit 0 |
| `cargo xtask stub-gate` | exit 0 |
| `cargo xtask core-purity` | exit 0 |
| `cargo xtask skia-gate` | exit 0 |
| `cargo run -p api-gen -- check` | exit 0 |
| `cargo xtask capi-header-check` | exit 0 |
| `cargo xtask image-diff --all` | exit 0 — 17 goldens, 0 failed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask size` | **exit 1 — `size: x86_64-pc-windows-msvc actual=4011008 max=3801088 delta=+209920` OVER BUDGET by 209,920 bytes** |

Task suites: `theme_flip` 46 passed, `state_change` 5 passed, `strict_diagnostics` 8 passed.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] ThemeResource references had no template definition scope**
- **Found during:** Task 1
- **Issue:** The plan requires template-internal ThemeResource consumers resolved through the template's definition scope, but `ThemeResourceRef` always resolved via ambient `lookup` and never consulted the template's captured `ResourceScope`.
- **Fix:** `ThemeResourceRef` stores an optional `ResourceScope`; `set_theme_resource_with_scope` (and `TemplateContext::set_theme_resource`) resolve and re-resolve through `lookup_with_scope`.
- **Files modified:** `crates/uno-styling/src/theme_resource.rs`, `lib.rs`, `crates/uno-element/src/framework_template.rs`
- **Committed in:** `a3b3eeb`

**2. [Rule 2 - Missing Critical] Theme walk could not reach template members**
- **Found during:** Task 1
- **Issue:** `uno-props::theming` walks `ClassVTable::for_each_child`; Control had none and ContentControl/UserControl yielded only content, so a theme flip never re-resolved ThemeResource references inside instantiated templates.
- **Fix:** `control_for_each_child` yields the template root; ContentControl/UserControl yield the template root when a template is applied, else their content (matching `live_tree::children_of`).
- **Files modified:** `crates/uno-element/src/control.rs`, `content_control.rs`, `user_control.rs`
- **Committed in:** `a3b3eeb`

**3. [Rule 2 - Missing Critical] VSM ThemeResource setters were applied as plain values**
- **Found during:** Task 2
- **Issue:** 04-11 applied every VSM setter value with `set_animated_value`; a `{ThemeResource}` markup object would fail type validation and never re-resolve on a theme flip while active.
- **Fix:** `ResolvedSetter.theme_key`; `set_theme_resource_animated` resolves at apply time and registers a theme listener that re-applies the resolved value at animation precedence; `clear_theme_resource_animated` removes it when the state is left or a plain setter replaces it; VSM resolves keys in the template's definition scope.
- **Files modified:** `crates/uno-styling/src/theme_resource.rs`, `lib.rs`, `crates/uno-element/src/visual_state_group.rs`, `visual_state_manager.rs`
- **Committed in:** `a3b3eeb`

**4. [Rule 1 - WinUI ordering] ActualThemeChanged fired before children were updated**
- **Found during:** Task 3 (ported `When_ActualThemeChanged_Fires_After_Children_Updated`)
- **Issue:** The theme walk raised listeners pre-order, so an ancestor's ActualThemeChanged handler saw stale child ActualTheme; WinUI `CFrameworkElement::NotifyThemeChangedCore` raises after `CUIElement::NotifyThemeChangedCore` walks the subtree. An earlier post-order attempt broke the existing pre-order generic-listener contract (`theme_change_notifies_listeners_pre_order_once`).
- **Fix:** Split the FrameworkElement listener: `ActualTheme` is written pre-order via `register_theme_changed_listener`; `ActualThemeChanged` is raised post-walk (descendants first) via the new `register_post_theme_changed_listener`. Generic theme listeners stay pre-order.
- **Files modified:** `crates/uno-props/src/theming.rs`, `lib.rs`, `crates/uno-element/src/framework_element.rs`
- **Verification:** `inheritance.rs` (18), `theme_flip.rs` (46), `state_change.rs` (5), `strict_diagnostics.rs` (8), workspace 137 binaries ok.
- **Committed in:** `17cf382`

**5. [Rule 3 - Tracker] `awaiting:04-14` rows resolved at phase close**
- **Found during:** Task 3 (port-status gate would fail once this SUMMARY exists)
- **Issue:** 95 `Given_ElementTheme` rows and 46 structural `Given_DependencyProperty*` rows were dispositioned `awaiting:04-14:*`.
- **Fix:** 17 portable `Given_ElementTheme` rows ported in `theme_flip.rs`; the remaining rows re-dispositioned with body-grounded reasons; the 46 citation-boundary rows re-dispositioned `n/a:` with coverage pointers; recorded in `deferred-items.md`. `port-status --check` exits 0.
- **Files modified:** `tracking/upstream-tests/**`, `deferred-items.md`
- **Committed in:** `17cf382`

**Total deviations:** 5 auto-fixed (3 missing critical, 1 WinUI ordering, 1 tracker structural)
**Impact on plan:** All needed for the plan's truths; no new external dependency (D-12).

## Issues Encountered

- **`cargo xtask size` is over budget** — `actual=4,011,008` vs `max=3,801,088` (`delta=+209,920`). The growth is Phase 4 production code linked through `uno-element`, not the 04-14 suites. The plan forbids re-baselining the budget, so `size-budget.toml` was not touched; recorded in `deferred-items.md` for the owner (justified budget update or size-trimming follow-up).
- `port-status --check` initially rejected `state_change.rs`'s `Tests:` header (it cited inventories whose ported rows belong to other crates); the citations were moved to prose and the gate passes.

## Known Limitations

- VSM ThemeResource setters use a theme listener registry keyed by `(target, property)`; a state setter that animates a property also targeted by an authored state storyboard may overwrite the storyboard's animated value on a later theme flip (both write animation precedence).
- `ThemeResource` keys in VSM setters resolve through the templated parent's template scope, matching template members; a setter on a non-template element has no definition scope and uses ambient/app lookup.

## Known Stubs

None.

## Threat Flags

None — no new network, auth, file-access or schema surface. Threat register: T-04-39 (silently skipped strict assertion) — no `#[ignore]` in the suites, stub-gate clean, full workspace log checked; T-04-40 (budget/tolerance re-baselining) — `size-budget.toml` and `image-diff-policy.toml` untouched, size failure reported; T-04-SC (package installs) — none.

## Next Phase Readiness

- Phase 4 criteria 2 and 4 are proven end-to-end with strict-clean records; `04-VALIDATION.md` is filled and `nyquist_compliant: true`.
- Open for the owner: `cargo xtask size` over budget by 209,920 bytes (Phase 4 code growth) — decide budget update or size-trimming follow-up before Phase 5/6 CI gates rely on it.

---

*Phase: 04-styling-templating-animation-and-binding*
*Completed: 2026-12-17*

## Self-Check: PASSED

- Created files exist: `crates/uno-element/tests/state_change.rs`, `strict_diagnostics.rs`, `support/strict.rs`; task commits `a3b3eeb`, `b7440a7`, `17cf382` are ancestors of HEAD (`git rev-list --count b059b58..HEAD == 3`).
- Verification exit 0: workspace tests (137 ok, 0 failed), port-status, stub-gate, core-purity, skia-gate, api-gen check, capi-header-check, image-diff --all, clippy; size reported failing (`actual=4011008 max=3801088 delta=+209920`).
- `04-VALIDATION.md`: 13 `^| .*✅` rows, 1 `^nyquist_compliant: true`.

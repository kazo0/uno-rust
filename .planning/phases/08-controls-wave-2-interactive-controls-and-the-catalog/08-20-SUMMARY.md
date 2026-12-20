---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 20
subsystem: catalog golden pipeline
status: complete
tags: [A11Y-02, catalog, golden-images, uno-capture, image-diff, themes, text-scale, state-sheets]
requires: [08-19, 01-11]
provides:
  - "uno-capture --scene catalog with --page/--theme/--text-scale/--state flags and CatalogScene.cs loading apps/catalog/pages/*.xaml under the Fluent theme"
  - "apps/catalog/tests/goldens_catalog.rs: 65-case tiered matrix of Rust candidates driven through the headless host and window_input"
  - "tests/golden/catalog-*.png + .json: 65 Uno reference renders and provenance sidecars (flat naming)"
  - "sidecar provenance, naming and dummy-password tests; deferred-items record of the measured rendering gaps"
affects: [08-21, phase-09 compiled catalog, phase-10 WASM catalog]
tech-stack:
  added: []
  patterns:
    - "uno-capture CatalogScene: XamlReader.Load of the embedded catalog page + XamlControlsResources, SystemThemeOverride for Dark/HighContrast, VisualStateManager.GoToState as reference-only state device"
    - "Rust catalog candidates: page-only HeadlessHost render with settings::apply before page load (born in target theme, no theme walk), window_input for transient states, pump_frames for transition storyboards"
key-files:
  created:
    - tools/oracles/uno-capture/Scenes/CatalogScene.cs
    - apps/catalog/tests/goldens_catalog.rs
    - tests/golden/catalog-*.png (65 references)
    - tests/golden/catalog-*.json (65 sidecars)
  modified:
    - tools/oracles/uno-capture/Program.cs
    - tools/oracles/uno-capture/Scenes/ElementSceneBase.cs
    - tools/oracles/uno-capture/UnoCapture.csproj
    - apps/catalog/src/shell.rs
    - crates/uno-host-headless/src/headless_host.rs
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md
decisions:
  - "Both sides render the page alone at the catalog window size (1024x720); the shell is not part of the golden."
  - "Dark/HighContrast base theme is set through Uno's ambient SystemThemeOverride before the page loads; HighContrast uses the same High Contrast Black palette as apps/catalog/src/settings.rs."
  - "State sheets cover the six families with transient states (Buttons, Toggles, RangeProgress, TextInput, Dropdowns, FlyoutsDialogs), one state each, in three themes; Lists has no sheet because the Uno oracle does not realize ListViewBase containers under XamlReader.Load."
  - "Candidates are rendered through HeadlessHost directly rather than render_scene: settings must be applied before the page loads and input after it settles."
  - "image-diff thresholds are unchanged; all 65 catalog diffs currently fail and the mismatches are recorded in deferred-items.md."
metrics:
  duration: 40 min
  completed: 2026-12-19
estimate:
  tokens: 130000
  tasks: 3
actuals:
  tokens: 41000
  tasks: 3
  commits: 3
plan_head_before: 071010326fcf72e61123459c8f8b81f3484c4705
plan_head_after: 9f270edb6fc871ab67a7f8f7c0ae686f64f5b2a1
requirements-completed: [A11Y-02]
coverage:
  - id: D1
    description: "uno-capture catalog scene renders the catalog XAML pages with --theme, --text-scale and --state and writes sidecars with theme/text_scale/high_contrast/state"
    requirement: A11Y-02
    verification:
      - kind: other
        ref: "tools/oracles/uno-capture --scene catalog --page Buttons --theme light --text-scale 1.0 (65 references generated)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Rust catalog candidate runner renders the 65-case tiered matrix through the headless host and window_input"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/goldens_catalog.rs#tiered_matrix_candidates_render"
        status: pass
    human_judgment: false
  - id: D3
    description: "Every catalog sidecar carries the 12 provenance keys plus catalog keys, flat naming, and no password values"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/goldens_catalog.rs#sidecars_carry_provenance_and_flat_naming"
        status: pass
    human_judgment: false
  - id: D4
    description: "Catalog golden candidates match Uno references within the frozen policy (T=4, F=0.0001)"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "cargo xtask image-diff --all"
        status: fail
    human_judgment: true
    rationale: "All 65 catalog diffs fail (0.68%-20.33%, median 4.33%) because of pre-existing rendering gaps owned by other plans; fixing them is outside this plan's files."
---

# Phase 08 Plan 20: Catalog golden pipeline, tiered matrix and references Summary

**65 Uno catalog references and 65 Rust candidates through the existing uno-capture + image-diff pipeline, with theme, text-scale and state coverage; every diff currently fails on pre-existing rendering gaps.**

## Performance

- **Duration:** 40 min
- **Started:** 2026-12-19T18:35-05:00
- **Completed:** 2026-12-19T19:12-05:00
- **Tasks:** 3
- **Files modified:** 138 (65 PNG, 65 JSON, 8 source/planning)

## Accomplishments

- `tools/oracles/uno-capture`: `--page`, `--theme light|dark|highcontrast`, `--text-scale 1.0|1.5|2.0`, `--state` flags; `CatalogScene.cs` loads the same `apps/catalog/pages/<Page>.xaml` under Uno's headless host with `XamlControlsResources`, sets the base theme through `SystemThemeOverride`, applies the catalog's High Contrast Black palette, and drives state sheets with `VisualStateManager.GoToState`.
- `apps/catalog/tests/goldens_catalog.rs`: renders the 65-case tiered matrix (11 pages x Light/Dark/HighContrast @100%, Light@150% on every page, Dark@200% on Buttons/TextInput/Lists, 6 state sheets x 3 themes) through the headless host; transient states come from `window_input` (`Mouse::move_to`/`tap`).
- `tests/golden/catalog-*.png/.json`: 65 flat-named references and sidecars carrying all 12 provenance keys plus `text_scale`, `high_contrast`, `state`, `exclude`.
- Sidecar tests assert provenance, candidate stem matching, flat ASCII naming, fonts sha256, and no password keys/values (T-08-24); the PasswordBox page uses only the fixed dummy `secret`.

## Verification

- `cargo test -p catalog --test goldens_catalog`: 5 passed (195 s, renders all 65 candidates).
- `cargo xtask stub-gate`: exit 0.
- `cargo xtask image-diff --all`: **exit 1** — 82 goldens, 17 existing pass, **65 catalog fail** (min 0.68% settings light, max 20.33% commandslayout light ts150, median 4.33%; policy T=4, F=0.0001 unchanged). Mismatches and causes recorded in `deferred-items.md` under "Found by 08-20".

## Deviations from Plan

### Auto-fixed / implementation deviations

**1. [Rule 3 - Blocking] Candidates rendered through HeadlessHost directly, not `render_scene`**
- **Issue:** `render_scene` cannot apply catalog settings before the page loads or drive input after it settles.
- **Fix:** `goldens_catalog.rs` builds the page through `activate_type` + `pages::load_into` on a `HeadlessHost` and writes the same `target/golden-candidates/<stem>.png` path.
- **Files:** `apps/catalog/tests/goldens_catalog.rs`, `apps/catalog/src/shell.rs` (`install_fluent` made `pub`).

**2. [Rule 3 - Blocking] Fluent resources for the oracle**
- **Issue:** `uno-capture` did not reference `Uno.UI.FluentTheme`, so catalog controls had no default styles.
- **Fix:** added the `Uno.UI.FluentTheme` project reference and merged `XamlControlsResources` in `CatalogScene`.
- **Files:** `tools/oracles/uno-capture/UnoCapture.csproj`, `Scenes/CatalogScene.cs`.

**3. [Rule 3 - Blocking] State transition storyboards outlast the idle budget**
- **Issue:** after synthetic hover/click the dispatcher never reports idle within 600 frames.
- **Fix:** added `HeadlessHost::pump_frames(30)` and used it after state input (0.5 s on the fake clock).
- **Files:** `crates/uno-host-headless/src/headless_host.rs`, `apps/catalog/tests/goldens_catalog.rs`.

**4. [Rule 3 - Blocking] Oracle state hook after layout**
- **Issue:** `VisualStateManager.GoToState` needs realized template parts; `Build()` runs before layout.
- **Fix:** added `ElementSceneBase.OnLaidOut` hook called before the snapshot; `CatalogScene` applies the state there.
- **Files:** `tools/oracles/uno-capture/Scenes/ElementSceneBase.cs`, `Scenes/CatalogScene.cs`.

### Not met (out of scope)

**5. [Rule 4 - Architectural] `cargo xtask image-diff --all` exits 1 for all 65 catalog goldens**
- **Issue:** the Rust catalog renders differ from Uno on every page because of pre-existing rendering gaps owned by other plans (08-19 deferred items: missing Button/ToggleButton backgrounds, CommandBar buttons, InfoBar text, ListView selection, GridView clipping, TabView content, ProgressRing style; plus new findings: Rust TextBlock default Fluent style not applied — 11px vs 14px; Button/AppBarButton PointerOver not driven by hover; HighContrast page background opacity).
- **Decision:** thresholds were not weakened and no page-wide exclusions were added. Mismatches are recorded in `deferred-items.md`; the golden pipeline is complete and will gate once the owning control/theme plans close these gaps.
- **Files:** `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/deferred-items.md`.

**6. [Rule 4 - Flagged assumption A2 partial] Oracle does not realize ListViewBase containers**
- **Issue:** Uno's `XamlReader.Load` populates `Items` (Count=3) but `ItemsPresenter` has no children, so the Lists reference draws empty ListBox/ListView/GridView/FlipView containers, and TabView renders only its first tab. The Rust catalog renders the items.
- **Decision:** recorded as a deviation and in `deferred-items.md`; Lists has no state sheet (state target is a ListBoxItem that the oracle never creates). Code-built fallback scenes would hit the same ListViewBase limitation.

**Total deviations:** 4 auto-fixed (blocking), 2 out-of-scope/architectural recorded.
**Impact on plan:** pipeline, flags, matrix and sidecars are delivered; the golden diff gate cannot pass until the control/theme rendering gaps are fixed.

## Issues Encountered

- `--theme dark` first produced Light output when set via `FrameworkElement.RequestedTheme`; switched to Uno's ambient `SystemThemeOverride` before page load, which matches how the Rust catalog applies settings before loading.
- `HighContrastSystemColors` is an internal record struct; constructed via reflection with the same 14-colour High Contrast Black palette as `apps/catalog/src/settings.rs`.

## Known Stubs

None.

## Threat Flags

None. Sidecar tests enforce the provenance allowlist and reject password keys/values (T-08-24); no packages installed (T-08-SC).

## Next Phase Readiness

- 08-21 CI can run `cargo test -p catalog --test goldens_catalog` then `cargo xtask image-diff --all`; note that `--all` will be red until the rendering gaps in `deferred-items.md` are fixed.
- Oracle references are regenerated with `tools/oracles/uno-capture --scene catalog --page <P> --theme <T> --text-scale <S> [--state <S>]`.

## Self-Check: PASSED
- FOUND: tools/oracles/uno-capture/Scenes/CatalogScene.cs, apps/catalog/tests/goldens_catalog.rs, 65 tests/golden/catalog-*.png + .json
- FOUND commits: 6bea716, bbd2b1e, 9f270ed

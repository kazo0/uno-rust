---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 25
subsystem: rendering
tags: [acrylic, brushes, skia, backdrop-filter, api-model, golden]

requires:
  - phase: 03
    provides: XamlCompositionBrushBase, brush_paint owner links, the uno-gfx / uno-gfx-skia drawing seam and effect fuser
  - phase: 08-01
    provides: the controls/dev add_type convention for API-model types outside XamlOM
provides:
  - Microsoft.UI.Xaml.Media.AcrylicBrush (API model type 1121, properties 5404-5408), activatable and loadable from XAML
  - uno_composition::AcrylicMaterialBrush (Uno AcrylicMaterialBrush.skia.cs) painting blur + luminosity + tint + noise
  - EffectNode::Blend, uno_gfx::BlendMode and DrawingSession::draw_effect_backdrop on the gfx seam
  - acrylic-basic golden scene (Uno references at 100% and 150%)
affects: [08 catalog goldens (NavigationView pane background), REND-04, any later effect-brush work]

actuals:
  tokens: 22000
  tasks: 3
  commits: 3
plan_head_before: c03ae0183ba51f4d0979d7ff668d6b7d82a220e6
plan_head_after: 3102b0390d23a5662da322ed832cd43c7b54be61

tech-stack:
  added: []
  patterns:
    - "Backdrop effect brushes: fuse an EffectNode tree with SourceInput as the backdrop and apply it with draw_effect_backdrop (Skia save-layer-rec backdrop + restore)"
    - "Encoded assets a composition brush needs are handed over as &'static bytes and decoded on first paint with the painting factory's codec"

key-files:
  created:
    - crates/uno-element/src/acrylic_brush.rs
    - crates/uno-composition/src/acrylic_material_brush.rs
    - crates/uno-element/assets/NoiseAsset256x256.png
    - crates/uno-theme-fluent/tests/acrylic_fluent.rs
    - tools/oracles/uno-capture/Scenes/AcrylicScene.cs
    - tests/golden/acrylic-basic-100.png
    - tests/golden/acrylic-basic-150.png
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_AcrylicBrush.cs.json
    - tracking/deviations/08-25-acrylic-in-scope.md
  modified:
    - api/sources/overrides.json
    - api/model/ids.lock
    - api/model/uno-api.json
    - crates/uno-meta/src/generated.rs
    - bindings/c/uno.h
    - crates/uno-gfx/src/effect_filter.rs
    - crates/uno-gfx/src/drawing_enums.rs
    - crates/uno-gfx/src/drawing_session.rs
    - crates/uno-gfx-skia/src/skia_effect_filter.rs
    - crates/uno-gfx-skia/src/skia_drawing_session.rs
    - crates/uno-composition/src/composition_brush.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/tests/brushes.rs
    - crates/uno-host-headless/tests/goldens_brushes.rs
    - crates/uno-host-headless/tests/support/mod.rs
    - tracking/xaml-unknowns-baseline.txt

key-decisions:
  - "Rendering is Uno's direct AcrylicMaterialBrush (blur -> Luminosity blend -> Color blend -> 2% tiled noise); the Rust candidate matches Uno's headless capture with 0 differing pixels at 100% and 150%"
  - "API-model defaults are the WinUI IDL's (TintColor #CCFFFFFF, TintOpacity 1.0, TintTransitionDuration 500 ms), not Uno's (transparent, 0.5); every corpus entry and golden sets them explicitly"
  - "AlwaysUseFallback follows WinUI (paints FallbackColor); Uno at the pin ignores it, so the acrylic-basic golden has no AlwaysUseFallback region and a unit test covers it"
  - "TintLuminosityOpacity (IReference<double>) is modelled as f64 with a null default; clearing it uses clear_value"
  - "type_registry.rs needed no change: the loader resolves AcrylicBrush and its members through the generated metadata"

patterns-established:
  - "Backdrop effect brush: EffectNode tree over SourceInput + DrawingSession::draw_effect_backdrop"

requirements-completed: [CTRL-03]

coverage:
  - id: D1
    description: "AcrylicBrush is an activatable API-model type that paints Uno's acrylic material headlessly (blurred, tinted, noisy)"
    requirement: CTRL-03
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/brushes.rs#acrylic_brush_loads_and_paints_tinted_noise"
        status: pass
      - kind: other
        ref: "cargo run -p api-gen -- check"
        status: pass
    human_judgment: false
  - id: D2
    description: "Fluent corpus acrylic entries load (no AcrylicBrush unknowns); NavigationViewDefaultPaneBackground and AcrylicInAppFillColorDefaultBrush resolve to AcrylicBrush in Light and Dark with the corpus TintLuminosityOpacity"
    requirement: CTRL-03
    verification:
      - kind: other
        ref: "cargo xtask corpus-unknowns --check"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/acrylic_fluent.rs#navigation_view_pane_background_is_acrylic"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/acrylic_fluent.rs#when_tint_luminosity_opacity_is_set_by_theme_resources"
        status: pass
    human_judgment: false
  - id: D3
    description: "acrylic-basic golden matches Uno's render under the unchanged image-diff policy at 100% and 150%; brushes-basic unaffected"
    requirement: CTRL-03
    verification:
      - kind: automated_ui
        ref: "cargo xtask image-diff target/golden-candidates/acrylic-basic-100.png tests/golden/acrylic-basic-100.png"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask image-diff target/golden-candidates/acrylic-basic-150.png tests/golden/acrylic-basic-150.png"
        status: pass
      - kind: automated_ui
        ref: "cargo xtask image-diff target/golden-candidates/brushes-basic-100.png tests/golden/brushes-basic-100.png"
        status: pass
    human_judgment: false
  - id: D4
    description: "Given_AcrylicBrush inventoried; five rows ported and passing, When_Idle n/a"
    requirement: CTRL-03
    verification:
      - kind: other
        ref: "cargo xtask port-status --check"
        status: pass
      - kind: unit
        ref: "cargo test -p uno-element --test brushes (35 passed)"
        status: pass
    human_judgment: false
  - id: D5
    description: "Scope move recorded (AcrylicBrush into milestone 1, backdrops stay v2) with noise provenance"
    verification:
      - kind: other
        ref: "test -s tracking/deviations/08-25-acrylic-in-scope.md && grep -q AcrylicMaterialBrush tracking/deviations/08-25-acrylic-in-scope.md"
        status: pass
    human_judgment: false

duration: 58min
completed: 2026-12-20
status: complete
---

# Phase 8 Plan 25: AcrylicBrush and the Skia Acrylic Material Summary

**`AcrylicBrush` is now a real API-model type that loads from the Fluent corpus and paints Uno's Skia acrylic material (sigma-30 clamped backdrop blur, luminosity and colour blends, 2% tiled noise). It matches Uno's headless render pixel for pixel at 100% and 150%.**

## Performance

- **Duration:** 58 min
- **Started:** 2026-12-20T05:49:04Z
- **Completed:** 2026-12-20T06:47:21Z
- **Tasks:** 3
- **Files modified:** 34

## Accomplishments

- `Microsoft.UI.Xaml.Media.AcrylicBrush` was added to the API model through an `add_type` patch. Its ids are append-only: type 1121, properties 5404-5408. The bindings were regenerated and `api-gen check` passes.
- `crates/uno-element/src/acrylic_brush.rs` ports the WinUI/Uno properties and the effective tint and luminosity math. It also wires the connect and disconnect hooks and rebuilds the brush when a property changes.
- `crates/uno-composition/src/acrylic_material_brush.rs` ports `AcrylicMaterialBrush.skia.cs`. To support it, the gfx seam gained `EffectNode::Blend`, `BlendMode` and `draw_effect_backdrop`, which maps to Skia's save-layer-rec backdrop.
- The five AcrylicBrush lines were removed from the xaml-unknowns baseline, and the corpus gate passes. `DesktopAcrylicBackdrop` stays in the baseline.
- New `acrylic-basic` golden: Uno references were captured with uno-capture. The Rust candidates have 0 differing pixels at both scales.
- `Given_AcrylicBrush.cs` is inventoried: five rows are ported and `When_Idle` is `n/a`. `port-status --check` passes.

## Task Commits

1. **Task 1: Tracer — AcrylicBrush loads and paints acrylic pixels headlessly** - `7d5dc77` (feat)
2. **Task 2: Acrylic golden parity against an Uno reference and upstream rows** - `110d891` (test)
3. **Task 3: Deviation record for the REND-04 scope move** - `3102b03` (docs)

## Verification (exact results)

- `cargo test -p uno-element --test brushes`: 35 passed, 0 failed
- `cargo test -p uno-host-headless --test goldens_brushes`: 2 passed
- `cargo test -p uno-theme-fluent --test acrylic_fluent`: 2 passed
- `cargo run -p api-gen -- check`: exit 0
- `cargo xtask corpus-unknowns --check`: "92 names, all in tracking/xaml-unknowns-baseline.txt"
- `cargo xtask stub-gate`, `core-purity`, `skia-gate`: exit 0
- `cargo xtask image-diff ... acrylic-basic-100`: differing=0/26400 RESULT=PASS. `acrylic-basic-150`: differing=0/59400 RESULT=PASS. `brushes-basic-100`: differing=0/46800 RESULT=PASS.
- `git diff --quiet HEAD -- image-diff-policy.toml`: unchanged
- `cargo xtask port-status --check`: exit 0. The `acrylic_brush.rs` row reads 4/5 members, 5/6 tests, 5/5 passing.
- `cargo clippy -p uno-element -p uno-composition -p uno-gfx -p uno-gfx-skia -p uno-theme-fluent -p uno-host-headless --all-targets -D warnings`: clean
- Acceptance: `grep -v '^#' tracking/xaml-unknowns-baseline.txt | grep -c '^Type AcrylicBrush'` = 0. `--list | grep -c acrylic_brush_loads_and_paints_tinted_noise` = 1. Inventory and goldens are present. See deviation 2 for the `"AcrylicBrush"` grep.

## Decisions Made

- **Rendering:** the brush renders through Uno's direct material brush, which is the Uno Skia pixel reference, not through WinUI's composition-effect graph.
- **Defaults:** the WinUI IDL defaults are used. Uno's defaults differ, but no rendered region depends on them.
- **AlwaysUseFallback:** WinUI semantics are used, so the brush paints `FallbackColor`.
- **Golden scene:** it has two tint settings and no AlwaysUseFallback region. Uno at the pin ignores the flag, so its reference would show acrylic there.
- **Rounding:** the port follows Uno's arithmetic: single-precision `/255.0f`, truncating casts and ties-to-even rounding. WinUI and Uno use the same formulas.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Clearing TintLuminosityOpacity raised TypeMismatch**
- **Found during:** Task 2 (golden scene builder)
- **Issue:** `set_tint_luminosity_opacity(None)` wrote `Value::Null` into the f64 slot, and the store rejects that write.
- **Fix:** `None` now calls `clear_value`, which restores the null default.
- **Files modified:** crates/uno-element/src/acrylic_brush.rs
- **Verification:** golden_acrylic_basic passes
- **Committed in:** 110d891

**2. [Acceptance-criterion literal] `grep -c '"AcrylicBrush"' api/model/uno-api.json` returns 0**
- **Issue:** the model stores fully qualified names, so the literal `"AcrylicBrush"` never occurs.
- **Evidence it is met:** `grep -c 'Media.AcrylicBrush"' api/model/uno-api.json` = 1, and `TYPE_ACRYLICBRUSH = 1121` is in generated.rs.

**3. [Scope note] Plan files that needed no change, and extra files**
- `crates/uno-xaml/src/type_registry.rs` and `crates/uno-gfx-skia/src/lib.rs` needed no change. Type and member resolution goes through the generated metadata, and the Skia seam already exported everything needed.
- The work also touched files the plan did not list:
  - `bindings/c/uno.h`, regenerated by api-gen
  - `crates/uno-gfx/*`, `crates/uno-gfx-skia/src/skia_command_recorder.rs` and `crates/uno-text/tests/layout_rules.rs`, for the new seam verb
  - `crates/uno-element/src/activation.rs`, for the vtable
  - `crates/uno-theme-fluent/tests/acrylic_fluent.rs`, for the theme rows that need the Fluent corpus

**4. [Ported test adaptation] Theme-dependent rows**
- `When_AcrylicBrush_Over_Black_Background_Light_Theme` and `..._Saturated_Content_Keeps_Its_Hue` build the brush in code with the corpus values. uno-element cannot load the Fluent theme. The theme lookup itself is covered by `when_tint_luminosity_opacity_is_set_by_theme_resources` in uno-theme-fluent.
- `When_Drawn` sets Uno's defaults explicitly and uses two solid halves instead of the test image. It compares with Uno's `AreSimilarAsync` RMSD at 0.04.

---

**Total deviations:** 1 auto-fixed (Rule 1), 3 documentation-level adaptations.
**Impact on plan:** None on the goal. All truths are met.

## Issues Encountered

- The worktree has no `.cache/nuget` Skia library, so tests ran with `UNO_SKIA_LIB` pointing at the main checkout's `libSkiaSharp.dll`.
- The `port-status --capture` abort known from 08-03 was avoided. The inventory was written in the capture's format: sorted rows and the upstream blob id `79ce80a4`.

## Known Stubs

None. `TintTransitionDuration` is stored only: WinUI's transition animations are not modelled, as documented in the deviation file. This is the 4/5 members figure in port-status.

## User Setup Required

None.

## Next Phase Readiness

- The catalog's NavigationView pane background can now resolve its acrylic brush. Re-capturing or re-diffing the catalog goldens that show it is left to the catalog gap plans.
- Not modelled: repainting when the content behind a translucent acrylic changes. This is Uno's `RequiresRepaintOnEveryFrame` and damage margin. A static golden is unaffected.

## Self-Check: PASSED

- Files: all key-files.created exist on disk.
- Commits: 7d5dc77, 110d891, 3102b03 are ancestors of HEAD.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 31
subsystem: testing
tags: [golden, oracle, uno-capture, symbol-font, fonts, image-diff, a11y]

requires:
  - phase: 08-controls-wave-2-interactive-controls-and-the-catalog
    provides: "08-28 final plain-WinUI catalog pages; uno-capture catalog scene; catalog_a11y ratchet"
provides:
  - "Uno's symbol font (Uno.Fonts.Fluent 2.9.4 uno-fluentui-assets.ttf) at its ms-appx path in the test package, drawn by the headless host and the oracle"
  - "SymbolThemeFontFamily set in the Fluent theme dictionaries (ResourceResolver.SetSymbolsFontFamily port)"
  - "Headless host reads package fonts synchronously (FontDetailsCache inline read)"
  - "Valid Lists/TabView Uno references, sidecar diagnostics, ProgressRing exclude rects"
  - "golden_sidecars.rs guard; 65 re-captured catalog references; post-recapture baseline table"
affects: [08-35, 08-36, 08-37, 08-38, 08-39, G2 catalog chrome plans]

actuals:
  tokens: 18400
  tasks: 3
  commits: 4
plan_head_before: a1186ebc035329bf8944e218e5c70b948a368f66
plan_head_after: ff01af7

tech-stack:
  added: []
  patterns:
    - "Oracle sidecars carry an optional `diagnostics` object (oracle-validity facts), checked by apps/catalog/tests/golden_sidecars.rs"
    - "Exclude rects are computed by the oracle from element bounds at capture time and mirrored in diagnostics, never hand-typed"

key-files:
  created:
    - tests/assets/package/Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf
    - apps/catalog/tests/golden_sidecars.rs
    - tracking/deviations/08-31-catalog-oracle.md
  modified:
    - crates/uno-theme-fluent/src/lib.rs
    - crates/uno-theme-fluent/Cargo.toml
    - crates/uno-theme-fluent/tests/corpus.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/tests/window.rs
    - apps/catalog/tests/catalog_a11y.rs
    - apps/catalog/tests/goldens_catalog.rs
    - tests/assets/package/README.md
    - tools/oracles/uno-capture/Scenes/CatalogScene.cs
    - tests/golden/catalog-*.png
    - tests/golden/catalog-*.json

key-decisions:
  - "Font: Uno.Fonts.Fluent 2.9.4 (Apache-2.0) committed at ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf; SHA-256 2573f53b...38b6"
  - "SymbolThemeFontFamily lives in the Fluent dictionary's Default/Light/HighContrast theme dictionaries (the port has no generic.xaml system dictionary, where Uno's SetSymbolsFontFamily writes it)"
  - "Headless host serves package font files synchronously, as Uno's FontDetailsCache reads ms-appx fonts inline; images stay asynchronous"
  - "Oracle ListBox uses a StackPanel ItemsPanel: Uno at the pin does not implement VirtualizingStackPanel on Skia and its NotSupportedException aborted the Lists page layout; Uno's own overlay does the same for FlipView"
  - "TabView reference needed no oracle fix (all tabs and selected content were already drawn); only the glyphs were missing"
  - "Orchestrator ruling applied: both ProgressRings excluded in every RangeProgress sidecar, bounds computed by CatalogScene; no other excludes; image-diff-policy.toml unchanged"

patterns-established:
  - "Sidecar diagnostics + golden_sidecars.rs: a re-capture that regresses oracle validity or adds a non-ring exclude goes red"

requirements-completed: [CTRL-02, CTRL-03, A11Y-02]

coverage:
  - id: D1
    description: "Uno symbol font committed at its ms-appx path; FontIcon check glyph draws from it headlessly"
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: "crates/uno-host-headless/tests/window.rs#symbol_font_glyph_draws_from_package"
        status: pass
      - kind: unit
        ref: "crates/uno-theme-fluent/tests/corpus.rs#symbol_theme_font_family_is_the_uno_symbols_font"
        status: pass
    human_judgment: false
  - id: D2
    description: "catalog_a11y has no icon-font KnownGap; remaining icon failures recorded with real causes"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "cargo test -p catalog --test catalog_a11y (8 passed)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Oracle realizes ListBox/ListView/GridView/FlipView containers and renders TabView content; diagnostics in sidecars; ProgressRing excludes computed at capture"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "apps/catalog/tests/golden_sidecars.rs#catalog_sidecar_excludes_only_progress_rings"
        status: pass
      - kind: integration
        ref: "apps/catalog/tests/golden_sidecars.rs#lists_and_tabview_oracle_diagnostics_are_valid"
        status: pass
    human_judgment: false
  - id: D4
    description: "All 65 catalog references re-captured via uno-capture; candidates render; baseline table recorded"
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: "cargo test -p catalog --test goldens_catalog (5 passed)"
        status: pass
    human_judgment: true
    rationale: "Whether each re-captured reference is a faithful Uno render (icons present, lists populated) was checked by eye on Lists and TabView only; the other 63 images were not individually reviewed."

duration: 70min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 31: Catalog oracle and symbol font Summary

**Both renderers now draw icons from Uno's own Fluent symbol font at its ms-appx path. The oracle draws valid Lists (ListBox through StackPanel, since VirtualizingStackPanel is not implemented on Uno Skia) and TabView references. RangeProgress sidecars exclude the two Lottie ProgressRings at computed bounds. All 65 catalog references were re-captured.**

## Performance

- **Duration:** about 70 min
- **Started:** 2026-12-20T08:50:45Z
- **Completed:** 2026-12-20T10:00:00Z
- **Tasks:** 3 of 3
- **Files modified:** 75 (including 46 re-captured PNGs and 16 sidecars whose content changed)

## Accomplishments

- `uno-fluentui-assets.ttf` (Uno.Fonts.Fluent 2.9.4, Apache-2.0, SHA-256 `2573f53b71ebee599dfc94c60e1ea848d6d20e7e777d2c65d063822850e738b6`) is committed at `tests/assets/package/Uno.Fonts.Fluent/Fonts/`. The oracle's existing `Content Include` serves it unchanged.
- Port of `ResourceResolver.SetSymbolsFontFamily`: `SymbolThemeFontFamily` is set to the ms-appx URI (the `uno_text::SYMBOLS_FONT` constant) in the Fluent Default, Light and HighContrast theme dictionaries.
- The headless host now reads package font files synchronously through a byte provider, as Uno's `FontDetailsCache` reads fonts inline. Icons are measured with the symbol font on the first layout.
- The catalog_a11y icon-font gap is removed. The icon failures it hid are now recorded with their real causes: CommandBar AppBarButton icons are not drawn (same cause as the existing label gap), and the NavigationView hamburger reports a clip.
- The oracle's Lists page now realizes all four lists' containers (3, 3, 4 and 2). TabView diagnostics are true. Every RangeProgress sidecar has exactly the two ring rects (at 100% scale in Light: RingDeterminate [72,360,104,392] and RingIndeterminate [24,360,56,392]).
- `golden_sidecars.rs` checks that excludes are ProgressRing-only and that Lists and TabView are valid, across all 65 sidecars.

## Task Commits

1. **Task 1: Uno symbol font for headless and oracle**: `936f6b7` (feat)
2. **Task 2: Oracle fixes, ProgressRing exclusion, diagnostics, golden_sidecars.rs**: `525c916` (fix)
3. **Task 3: Re-capture all 65 catalog references**: `e591c47` (test)
4. **Rule 1 follow-up: goldens_catalog accepts the diagnostics key**: `ff01af7` (fix)

## Post-recapture baseline (Rust candidate vs re-captured Uno reference, policy T=4 F=0.0001)

This table is the baseline for 08-35 to 08-49. Every golden fails, as expected before the G2 chrome plans. The RangeProgress denominators exclude the 2,048 ring pixels.

| Golden | Differing | % | Result |
|---|---|---|---|
| catalog-buttons-dark-ts100-100 | 24163/737280 | 3.2773% | FAIL |
| catalog-buttons-dark-ts100-pointerover-100 | 21985/737280 | 2.9819% | FAIL |
| catalog-buttons-dark-ts200-100 | 46266/737280 | 6.2752% | FAIL |
| catalog-buttons-highcontrast-ts100-100 | 40681/737280 | 5.5177% | FAIL |
| catalog-buttons-highcontrast-ts100-pointerover-100 | 38264/737280 | 5.1899% | FAIL |
| catalog-buttons-light-ts100-100 | 24321/737280 | 3.2987% | FAIL |
| catalog-buttons-light-ts100-pointerover-100 | 22081/737280 | 2.9949% | FAIL |
| catalog-buttons-light-ts150-100 | 39156/737280 | 5.3109% | FAIL |
| catalog-commandslayout-dark-ts100-100 | 150490/737280 | 20.4115% | FAIL |
| catalog-commandslayout-highcontrast-ts100-100 | 154756/737280 | 20.9901% | FAIL |
| catalog-commandslayout-light-ts100-100 | 150397/737280 | 20.3989% | FAIL |
| catalog-commandslayout-light-ts150-100 | 150428/737280 | 20.4031% | FAIL |
| catalog-dropdowns-dark-ts100-100 | 18486/737280 | 2.5073% | FAIL |
| catalog-dropdowns-dark-ts100-pointerover-100 | 18434/737280 | 2.5003% | FAIL |
| catalog-dropdowns-highcontrast-ts100-100 | 33722/737280 | 4.5738% | FAIL |
| catalog-dropdowns-highcontrast-ts100-pointerover-100 | 33722/737280 | 4.5738% | FAIL |
| catalog-dropdowns-light-ts100-100 | 18709/737280 | 2.5376% | FAIL |
| catalog-dropdowns-light-ts100-pointerover-100 | 18709/737280 | 2.5376% | FAIL |
| catalog-dropdowns-light-ts150-100 | 23361/737280 | 3.1685% | FAIL |
| catalog-flyoutsdialogs-dark-ts100-100 | 6690/737280 | 0.9074% | FAIL |
| catalog-flyoutsdialogs-dark-ts100-pointerover-100 | 3861/737280 | 0.5237% | FAIL |
| catalog-flyoutsdialogs-highcontrast-ts100-100 | 10786/737280 | 1.4629% | FAIL |
| catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100 | 7889/737280 | 1.0700% | FAIL |
| catalog-flyoutsdialogs-light-ts100-100 | 6926/737280 | 0.9394% | FAIL |
| catalog-flyoutsdialogs-light-ts100-pointerover-100 | 3861/737280 | 0.5237% | FAIL |
| catalog-flyoutsdialogs-light-ts150-100 | 11147/737280 | 1.5119% | FAIL |
| catalog-lists-dark-ts100-100 | 88756/737280 | 12.0383% | FAIL |
| catalog-lists-dark-ts200-100 | 93156/737280 | 12.6351% | FAIL |
| catalog-lists-highcontrast-ts100-100 | 113213/737280 | 15.3555% | FAIL |
| catalog-lists-light-ts100-100 | 88657/737280 | 12.0249% | FAIL |
| catalog-lists-light-ts150-100 | 90731/737280 | 12.3062% | FAIL |
| catalog-navigationview-dark-ts100-100 | 14791/737280 | 2.0062% | FAIL |
| catalog-navigationview-highcontrast-ts100-100 | 50316/737280 | 6.8245% | FAIL |
| catalog-navigationview-light-ts100-100 | 14620/737280 | 1.9830% | FAIL |
| catalog-navigationview-light-ts150-100 | 17520/737280 | 2.3763% | FAIL |
| catalog-rangeprogress-dark-ts100-100 | 8064/735232 | 1.0968% | FAIL |
| catalog-rangeprogress-dark-ts100-pointerover-100 | 10173/735232 | 1.3836% | FAIL |
| catalog-rangeprogress-highcontrast-ts100-100 | 15835/735232 | 2.1537% | FAIL |
| catalog-rangeprogress-highcontrast-ts100-pointerover-100 | 15761/735232 | 2.1437% | FAIL |
| catalog-rangeprogress-light-ts100-100 | 7869/735232 | 1.0703% | FAIL |
| catalog-rangeprogress-light-ts100-pointerover-100 | 9973/735232 | 1.3564% | FAIL |
| catalog-rangeprogress-light-ts150-100 | 8433/735232 | 1.1470% | FAIL |
| catalog-settings-dark-ts100-100 | 526/737280 | 0.0713% | FAIL |
| catalog-settings-highcontrast-ts100-100 | 7187/737280 | 0.9748% | FAIL |
| catalog-settings-light-ts100-100 | 364/737280 | 0.0494% | FAIL |
| catalog-settings-light-ts150-100 | 624/737280 | 0.0846% | FAIL |
| catalog-tabview-dark-ts100-100 | 9160/737280 | 1.2424% | FAIL |
| catalog-tabview-highcontrast-ts100-100 | 3640/737280 | 0.4937% | FAIL |
| catalog-tabview-light-ts100-100 | 9163/737280 | 1.2428% | FAIL |
| catalog-tabview-light-ts150-100 | 9652/737280 | 1.3091% | FAIL |
| catalog-textinput-dark-ts100-100 | 134683/737280 | 18.2676% | FAIL |
| catalog-textinput-dark-ts100-focused-100 | 135241/737280 | 18.3432% | FAIL |
| catalog-textinput-dark-ts200-100 | 125197/737280 | 16.9809% | FAIL |
| catalog-textinput-highcontrast-ts100-100 | 130692/737280 | 17.7262% | FAIL |
| catalog-textinput-highcontrast-ts100-focused-100 | 130690/737280 | 17.7260% | FAIL |
| catalog-textinput-light-ts100-100 | 136284/737280 | 18.4847% | FAIL |
| catalog-textinput-light-ts100-focused-100 | 183809/737280 | 24.9307% | FAIL |
| catalog-textinput-light-ts150-100 | 133974/737280 | 18.1714% | FAIL |
| catalog-toggles-dark-ts100-100 | 9780/737280 | 1.3265% | FAIL |
| catalog-toggles-dark-ts100-checked-100 | 9790/737280 | 1.3279% | FAIL |
| catalog-toggles-highcontrast-ts100-100 | 20388/737280 | 2.7653% | FAIL |
| catalog-toggles-highcontrast-ts100-checked-100 | 20344/737280 | 2.7593% | FAIL |
| catalog-toggles-light-ts100-100 | 9415/737280 | 1.2770% | FAIL |
| catalog-toggles-light-ts100-checked-100 | 9370/737280 | 1.2709% | FAIL |
| catalog-toggles-light-ts150-100 | 10094/737280 | 1.3691% | FAIL |

The figures come from running `cargo xtask image-diff <candidate> <reference>` once per catalog golden. `cargo xtask image-diff --all --measure` stops with exit 3 at the first non-catalog golden whose candidate was not rendered in this worktree (`acrylic-basic-100.png`), so it produced no catalog rows. The plan's verify allows that failure (`|| true`).

## Decisions Made

See the `key-decisions` frontmatter. The full reasoning, with upstream line references, is in `tracking/deviations/08-31-catalog-oracle.md`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The real oracle defect was VirtualizingStackPanel, not capture timing**
- **Found during:** Task 2
- **Issue:** The plan expected containers to be missing because of load or layout timing. Probes showed that waiting more frames, or adding the page to an already-active window, changed nothing. The cause: Uno at the pin throws `NotSupportedException` from `OrientedVirtualizingPanel` (VirtualizingStackPanel, the Fluent ListBox ItemsPanel) during layout. That aborts the page's layout pass, so the ListView never applies its template and the GridView items are not drawn.
- **Fix:** The oracle adds an implicit ListBox Style (BasedOn DefaultListBoxStyle, ItemsPanel = StackPanel) to its own application resources. Uno's `UnoFluentOverlay.xaml` does the same for FlipView. The page XAML is untouched.
- **Files modified:** tools/oracles/uno-capture/Scenes/CatalogScene.cs
- **Verification:** The Lists diagnostics report 3/3/4/2 containers. golden_sidecars passes.
- **Committed in:** 525c916

**2. [Rule 2 - Missing critical] Package fonts load synchronously in the headless host**
- **Found during:** Task 1
- **Issue:** Before this change, ms-appx fonts went through the asynchronous asset loader, and nothing re-measured text when they arrived. Icon TextBlocks measured with the fallback font: TabView close glyphs, TextBox delete glyphs and NumberBox spin glyphs were reported invisible.
- **Fix:** A synchronous byte provider for font files under the package root, matching Uno's inline font read.
- **Files modified:** crates/uno-host-headless/src/headless_host.rs
- **Committed in:** 936f6b7

**3. [Rule 1 - Bug] goldens_catalog rejected the new `diagnostics` sidecar key**
- **Found during:** Task 3 verify
- **Fix:** Added an optional catalog key list.
- **Files modified:** apps/catalog/tests/goldens_catalog.rs
- **Committed in:** ff01af7

**4. [Scope] New catalog_a11y KnownGaps replace the icon-font gap**
- With the font present, the CommandBar AppBarButton icons (U+E710, U+E70F, U+E734) and the More ellipsis (U+E712) are still invisible. The cause is the same as the recorded CommandBar label gap, so that gap's predicate now includes the icons.
- The NavigationView hamburger (U+E700) is reported as clipped and is recorded as its own gap. Both are listed in the deviation file and are out of scope for this plan; the G2 chrome plans own them.

**5. [Planning note] TabView needed no oracle fix**
- The earlier reference already drew all three tab headers and the selected content. "First tab only" was a misreading; only the glyphs were missing. The diagnostic now confirms it on every capture.

**Total deviations:** 3 auto-fixed (2 bugs, 1 missing critical), plus 2 notes.
**Impact on plan:** All must-haves are met. Thresholds and image-diff-policy.toml are unchanged.

## Issues Encountered

- **Shared disk X: ran out of space** while other worktree agents were running. The first Task 1 commit failed at `git-lfs clean`, and one link step failed with a PDB error. I deleted this worktree's own `target/debug` build cache and ran the remaining cargo commands with `CARGO_TARGET_DIR` on C:. No source was lost.
- **`cargo xtask port-status --check` reports 609 "ported test is not passing" violations.** They are in crates this plan did not touch (for example uno-xaml `xuid.rs`). The check reads test-run records this worktree does not have. It is not in this plan's verify, and I did not investigate it.
- **The plan's verify line `cargo xtask image-diff --all --measure || true` produced no table** (see above), so I measured each catalog golden one by one.

## Verify results

- `cargo test -p uno-host-headless --test window`: 3 passed (including symbol_font_glyph_draws_from_package)
- `cargo test -p uno-theme-fluent`: all suites ok (corpus 10 passed)
- `cargo test -p catalog --test catalog_a11y`: 8 passed
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.
- Oracle: `dotnet build tools/oracles/uno-capture -c Release`: 0 errors. All 65 uno-capture runs returned rc=0.
- greps: ListBoxContainers 3, GridViewContainers 4, TabViewSelectedContentLoaded true; both ring names appear in the deviation file
- `ls tests/golden/catalog-*.png | wc -l` = 65; image-diff-policy.toml unchanged
- `cargo test -p catalog --test golden_sidecars`: 2 passed. `cargo test -p catalog --test goldens_catalog`: 5 passed.
- The re-capture commit e591c47 lists 46 catalog PNGs. The other 19 were byte-identical: no icons on those pages.

## Acceptance criteria

- `grep -c ICON_FONT apps/catalog/tests/catalog_a11y.rs` = 0: PASS
- `grep -c uno-fluentui-assets tests/assets/package/README.md` = 2: PASS
- `symbol_font_glyph_draws_from_package` listed once: PASS
- The ListBoxContainers grep and the TabViewSelectedContentLoaded grep each match once: PASS
- Both golden_sidecars tests exist and pass: PASS
- `git diff --stat HEAD -- image-diff-policy.toml` is empty: PASS
- The baseline table above: PASS

## User Setup Required

None.

## Next Phase Readiness

- Plans 08-35 to 08-49 can measure against valid Uno references that include icons. Use the baseline table above.
- Open items for the G2 plans: CommandBar AppBarButton labels and icons are not drawn, and the NavigationView hamburger clips. Both are KnownGaps in catalog_a11y.

## Self-Check: PASSED

- Files exist: the font, golden_sidecars.rs, the deviation file, 65 catalog PNGs and 65 sidecars.
- Commits on this branch: 936f6b7, 525c916, e591c47, ff01af7.

---
*Phase: 08-controls-wave-2-interactive-controls-and-the-catalog*
*Completed: 2026-12-20*

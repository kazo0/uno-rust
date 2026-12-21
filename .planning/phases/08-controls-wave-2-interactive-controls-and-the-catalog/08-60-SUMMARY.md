---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 60
status: complete
subsystem: rendering
tags: [catalog, skia, golden, git-lfs, focus, animation, accessibility]
requires:
  - phase: 08-45
    provides: List selection comparisons
  - phase: 08-47
    provides: Grouped ListView evidence
  - phase: 08-52
    provides: Value conversions and KeySpline
  - phase: 08-53
    provides: Default foreground and text scaling evidence
  - phase: 08-54
    provides: Initial focus and bounded hit testing
  - phase: 08-55
    provides: Filtered corner radii
  - phase: 08-56
    provides: Expander and radio diagnostics
  - phase: 08-57
    provides: Aligned Uno capture and exclusion policy
  - phase: 08-58
    provides: Host accent palette and scoped theme resources
  - phase: 08-59
    provides: Original catalog captures and frozen sidecar guard
provides:
  - Reachable closure commits for all 77 handoff rows
  - Regression tests for brush ownership, focus, text, fallback icons, clipping and selection
  - Verified 65 catalog and 19 other comparisons for the final gate
affects: [08-49]
tech-stack:
  added: []
  patterns: [headless Skia, isolated Uno captures, per-image provenance]
key-files:
  created:
    - .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-60-PROGRESS.md
  modified:
    - crates/uno-anim/src/animation.rs
    - crates/uno-element/src/focus_manager.rs
    - crates/uno-element/src/framework_template.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/buttons/hyperlink_button.rs
    - crates/uno-props/src/text_formatting.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/selectors/list_view_item_presenter.rs
    - apps/catalog/tests/goldens_catalog.rs
key-decisions:
  - Preserve Rust headers, bound pane width and private state brushes.
  - Accept only the 14 owner-approved captures from independently reviewed isolated Uno builds.
requirements-completed: [CTRL-02, CTRL-03, A11Y-02]
coverage:
  - id: D1
    description: Catalog and handoff comparisons
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: cargo xtask image-diff --all
        status: pass
    human_judgment: false
  - id: D2
    description: Ring bounds and permitted exclusions
    requirement: CTRL-02
    verification:
      - kind: integration
        ref: cargo test --locked -p catalog --test golden_sidecars --test progress_ring_bounds
        status: pass
    human_judgment: false
  - id: D4
    description: NavigationView fallback glyph binding and NavigationView and TabView comparisons
    requirement: CTRL-03
    verification:
      - kind: integration
        ref: crates/uno-theme-fluent/tests/navigation_fluent.rs#pane_toggle_fallback_binds_to_the_button_font_size
        status: pass
      - kind: integration
        ref: cargo xtask image-diff --all
        status: pass
    human_judgment: false
  - id: D3
    description: High-contrast hyperlink decoration
    requirement: A11Y-02
    verification:
      - kind: integration
        ref: apps/catalog/tests/goldens_catalog.rs#high_contrast_underlines_generated_hyperlink_text
        status: pass
    human_judgment: false
duration: 76min
completed: 2026-12-20
actuals:
  tokens: 33308
  tasks: 2
  commits: 13
  plan_head_before: 3859814eb59e32fd7209932db4b6fe5c4466cd89
  plan_head_after: 1ef896e4c76fa7109874ea53a4fa358387175f5b
---

# Phase 08 plan 60 summary

**All 84 comparisons pass under the frozen policy.** The 77 handoff rows cover 61 distinct catalog images across eight files. Every stamp resolves to an ancestor of the verified checkout. No handoff remains open.

## Accomplishments

The 76-minute estimate spans the original base commit through final verification, including the separate capture reviews.

The catalog went from 35/65 passing at `3859814e` to 51/65 with the Rust fixes, then to 65/65 after three independently reviewed Uno capture changes. The [progress record](08-60-PROGRESS.md) preserves the original 65 measurements, diagnoses, upstream locations and reproduction commands. The other 19 images passed throughout.

## Task commits

1. **Measure and reconcile.** `c1e01f51` stamped 42 rows after comparing the integrated base with the closure evidence in [08-52](08-52-SUMMARY.md), [08-53](08-53-SUMMARY.md), [08-54](08-54-SUMMARY.md), [08-55](08-55-SUMMARY.md), [08-56](08-56-SUMMARY.md), [08-57](08-57-SUMMARY.md), [08-58](08-58-SUMMARY.md) and [08-59](08-59-SUMMARY.md).
2. **Correct residual causes and verify.** The commits below landed through `e693cc85`. `a34ba912` stamped 16 more rows, `723bbcb1` closed Settings Dark and `bda43698` preserved the 59/77 checkpoint. `1ef896e4` closes the final 18 rows with the capture commits below. The capture and provenance tasks have their own histories outside the plan's 13 task commits.

| Rust commits | Root cause and regression evidence |
| --- | --- |
| `0cfd1833`, `93f44752` | A multipart animation wrote through the shared accent brush. Isolating the first solid brush at its supplying property keeps Error and Paused local. Capturing RangeProgress first no longer turns NavigationView or command accents red. Tests also cover state restoration and later template-bound foreground changes. |
| `d9dde74e`, `f3f8e80c` | The focus manager preserves the Programmatic request and presents Pointer or Keyboard according to the last device. Unwrapped text now aligns within the arranged width. The [focus and Find probe](../../quick/261220-ou5-measure-activated-uno-combobox-focus-and/261220-ou5-SUMMARY.md) and [icon geometry](../../quick/261220-p3n-measure-navigation-and-command-icon-layo/261220-p3n-SUMMARY.md) explain the empty PointerFocused state and 9 and 11 DIP offsets. All seven Dropdowns match. |
| `a9456daa` | The fallback icon source now resolves the toggle's templated parent font size. The icon had used size 20. The test now verifies 16 at load and 14 after a binding update. The [separate accessibility check](../../quick/261220-py4-retire-stale-navigationview-clipping-exc/261220-py4-SUMMARY.md) retired the stale clipping exception. |
| `e491a089` | The high-contrast hyperlink underline was absent from cached runs. Propagating decorations into runs fixes both 172-pixel failures. Tests cover generated text, local overrides and clearing. |
| `2e544545` | Rounded panel children need the inner clip even with a transparent background. The [radio replay](../../quick/261220-pb1-measure-settings-radio-geometry-in-pinne/261220-pb1-SUMMARY.md) distinguished clipping from Skia version differences. Settings Dark fell from 78 to zero. |
| `94274d8b` | Opaque GridView content obscured the selection border. Composing the selection layer above content and removing it on deselection fixes the tested case. |

## Hand-off lines closed

The stamp on each of the final 14 images identifies the approved reference commit. The original diagnosis remains on the row. Four Lists cases occur in two files. CommandsLayout light 100 also has two separate diagnoses in 08-40.

| Rows | Earlier fixes and remaining Uno cause | Reviewed patch and official evidence |
| --- | --- | --- |
| [08-45](08-45-golden-handoff.md) ×4 and [08-47](08-47-golden-handoff.md) ×5 | `eca4688` supplied the palette, `0cfd1833` prevented color leaks and `94274d8b` restored selection order. Managed Uno skipped group headers. Inline layout now yields three headers for three groups and six items. Only the two scaled sheets gained a scrollbar storyboard. | [p2b](../../quick/261220-p2b-repair-grouped-headers-in-an-isolated-pi/261220-p2b-SUMMARY.md) `80b7effd` → [pn2](../../quick/261220-pn2-regenerate-reviewed-lists-references-wit/261220-pn2-SUMMARY.md) `41fec493` |
| [08-38](08-38-golden-handoff.md) ×5 | A2–A5 used `b11ee60`, `40268ba` and `bd1296c`. A1 needed the pinned palette and private brushes on both sides. The [ownership probe](../../quick/261220-p04-trace-shared-rangeprogress-brushes-in-pi/261220-p04-SUMMARY.md) found inherited Fill metadata skipped cloning. Uno now checks the actual first value for setters and animations. High contrast kept its original references. | [pn1](../../quick/261220-pn1-fix-animated-brush-ownership-in-isolated/261220-pn1-SUMMARY.md) `c241b770` → [q2d](../../quick/261220-q2d-regenerate-reviewed-rangeprogress-light-/261220-q2d-SUMMARY.md) `f1a74910` |
| [08-41](08-41-golden-handoff.md) ×4 | `bd1296c`, `eca4688` and `a99d7cf` addressed foreground, palette, clip, selection timing and fallback choice. `0cfd1833` and `a9456daa` fixed brush leakage and glyph sizing. The [width control](../../quick/261220-pfs-isolate-the-navigationview-width-setter-/261220-pfs-SUMMARY.md) traced the remaining x=64–71 difference to Uno losing a bound setter. Applying the resolved width on state entry restores 48 DIPs. | [pn6](../../quick/261220-pn6-fix-bound-setter-application-in-isolated/261220-pn6-SUMMARY.md) `28a0ff7a` → [q5k](../../quick/261220-q5k-regenerate-reviewed-navigationview-refer/261220-q5k-SUMMARY.md) `007a59f2` |

## Measurements and provenance

All 65 newly rendered catalog images reproduced the pre-integration counts against the original LFS objects in an independent decoded RGBA comparison. The same check against the integrated set agreed with `image-diff --all`. The 51 unchanged cases retain the [recorded counts](08-60-PROGRESS.md#historical-per-pair-comparison-against-08-59). Each row below names the part of `catalog-<case>-100.png` that varies. Counts use maximum channel delta > 4. The two hashes are SHA-256 prefixes for the original and replacement PNGs.

| Case | Original | Final / compared | Final % | Original → reviewed |
| --- | ---: | ---: | ---: | --- |
| lists-dark-ts100 | 6,632 | 59/737,280 | 0.0080% | `50122fa309c9` → `9ad3e20a91e3` |
| lists-dark-ts200 | 10,069 | 59/737,280 | 0.0080% | `c631cf02c076` → `692d15d2e67d` |
| lists-highcontrast-ts100 | 85,726 | 59/737,280 | 0.0080% | `3e8c75a27b6d` → `a4478dbb167a` |
| lists-light-ts100 | 6,612 | 52/737,280 | 0.0071% | `161714b5e2eb` → `f485f9e17eb8` |
| lists-light-ts150 | 8,433 | 52/737,280 | 0.0071% | `a4410ad422d9` → `91e73976a7a6` |
| navigationview-dark-ts100 | 179 | 0/737,280 | 0.0000% | `af1c741410f1` → `60cb1fe632cb` |
| navigationview-highcontrast-ts100 | 124 | 0/737,280 | 0.0000% | `3d5623d280f9` → `7db9fb199405` |
| navigationview-light-ts100 | 175 | 0/737,280 | 0.0000% | `4bf4694c9cd8` → `a2fe6a192a82` |
| navigationview-light-ts150 | 192 | 0/737,280 | 0.0000% | `52392cc31346` → `e88dc4772ad8` |
| rangeprogress-dark-ts100 | 3,333 | 26/735,232 | 0.0035% | `b6eb7b495e93` → `80a164783a9a` |
| rangeprogress-dark-ts100-pointerover | 2,588 | 24/735,232 | 0.0033% | `bc57c9f04e9b` → `9afef390fcf2` |
| rangeprogress-light-ts100 | 3,333 | 26/735,232 | 0.0035% | `fc0a772ed0ec` → `c4ee4c13631d` |
| rangeprogress-light-ts100-pointerover | 2,588 | 24/735,232 | 0.0033% | `3f438973fbf4` → `76c4230812a4` |
| rangeprogress-light-ts150 | 3,333 | 26/735,232 | 0.0035% | `d41289dafee4` → `66809052ef31` |

The original `tests/golden` tree at `a99d7cf`, `3859814e` and `e693cc85` is `6d7901d72148f554c977c03da63be80a453db2cd`. The verified tree at `43b520cc` is `5d62c0a5e8c1ba42621e38f60902aef4bbf31b3f`. Each tree contains the full PNG LFS IDs and matching JSON blobs. The linked capture reports include the complete new PNG, JSON, patch and loaded DLL hashes and the regeneration scripts. All 28 changed files match those reports and their respective capture commits. Both passes per group used fresh processes with one build per group. Build paths can change DLL hashes.

## Verification

- The [PowerShell commands](08-60-PROGRESS.md#reproduction) ran from an empty local target on Windows at `43b520cc` using SkiaSharp 4.159.0, three jobs, incremental and debug info off and test optimization 1. The two locked suites passed 552 and 684 tests. Ring bounds passed 1 more. **1,237 of 1,237 passed, 0 ignored, 0 filtered**. This includes 11 catalog tests, 5 sidecar tests, 8 headless golden tests and 3 hello tests.
- `cargo xtask image-diff --all` exited 0. The 83 fresh images comprise 65 catalog, 16 headless and 2 hello candidates. S01 used the checked-in spike. Of the 19 non-catalog images, 15 had zero pixels above threshold. Combined had 1 and 4, images had 4 and 8 at 100% and 150% respectively.
- The policy blob `663dfb1856b64574c904801eece7142a701f7989` matches `238bbb3`. The guard blob `03b17e9fc9d51b382e170bf8874c96b9bac63254` matches the [08-59 record](../../../tracking/deviations/08-57-catalog-oracle-alignment.md). All 84 sidecars retained their original exclusions. Within the catalog, only the seven RangeProgress sheets omit two 32×32 ring rectangles each. The guard checks measured bounds and the Rust layout test checks agreement within one scaled pixel. The linear bars remain fully compared.
- SHA-256 matched all 137 materialized LFS files. The original 65 catalog PNGs also matched their pinned LFS IDs. The extra provenance tests in `6d206379`, integrated at `43b520cc`, require the reviewed base, patch commit and digest on exactly 14 stems and a valid consistent DLL digest per group. They reject extra renderer fields and provenance on other cases.

## Files and deviations from plan

The owner approved three separate fixes in isolated archives of Uno `2644c82a6f5ab02a9693c756fb7183c38c9b3217` and only the 14 regenerated pairs above. They used the Uno headless harness with SkiaSharp 4.158.1. The reviewed patches follow WinUI `14364e6c`. The plan resumed after integration without editing references, code, thresholds, exclusions or KnownGaps. No dependencies were added.

The frontmatter lists all Rust production files touched by the original executor, including fixes outside the forecast file list. The eight handoffs are 08-35, 38, 39, 40, 41, 42, 45 and 47.

- Element regressions cover `crates/uno-element/tests/access_keys.rs`, `crates/uno-element/tests/focus.rs`, `crates/uno-element/tests/focus_async.rs`, `crates/uno-element/tests/keyboard.rs`, `crates/uno-element/tests/text_block.rs`, `crates/uno-element/tests/transforms.rs`.
- Fluent regressions cover `crates/uno-theme-fluent/tests/lists_fluent.rs`, `crates/uno-theme-fluent/tests/navigation_fluent.rs`, `crates/uno-theme-fluent/tests/range_fluent.rs`.

## Limits and next gate

- 36 catalog pairs match exactly. The other 29 pass within 0.01%, with a maximum of 59 pixels. The original TextInput caret differences remain visible at x=35 and x=103–104 on focused light and dark sheets. CommandsLayout retains 24–30 Expander corner pixels. The setter patch was approved for NavigationView only. TabView, high-contrast Toggles, Lists and the linear progress bars also have small unmasked differences.
- The headers cover managed inline ListView layout. Sticky and adjacent placement, other panels, reorder and live mutation are outside the evidence. NavigationView applies bound widths on state entry. Parent changes while compact require re-entry. Rust isolates first-step solid brushes and shares transform references. Deep cloning, other shareable types and software keyboard discrimination remain outside these tests.
- These checks cover Windows headless Skia. They do not establish native WinUI, WebAssembly, live animation or full workspace parity. The parent owns workspace verification and shared planning updates. The comparison evidence is ready for 08-49.

## Self-Check: PASSED

All 77 rows end in reachable commits and map to passing images. The original measurements are preserved. The comparison implementation, guard, policy and lockfile are unchanged from the plan base. `git diff --check` passed.

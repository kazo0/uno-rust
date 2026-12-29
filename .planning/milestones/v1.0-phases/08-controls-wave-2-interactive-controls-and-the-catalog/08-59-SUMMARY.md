---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 59
status: complete
subsystem: testing
tags: [catalog, uno, skia, golden, git-lfs]
requires:
  - phase: 08-57
    provides: Aligned Uno capture project and measured exclusion allow-list
provides:
  - Reproducible references and capture diagnostics for the 65 catalog cases
  - Hash-frozen sidecar guard and pre-theme measurements
affects: [08-60, 08-49]
tech-stack:
  added: []
  patterns: [headless Uno capture, per-pair image-diff]
key-files:
  modified:
    - tests/golden/catalog-*.png
    - tests/golden/catalog-*.json
    - apps/catalog/tests/golden_sidecars.rs
    - tracking/deviations/08-57-catalog-oracle-alignment.md
    - tracking/deviations/08-31-catalog-oracle.md
    - tracking/deviations/08-41-navigation-compact-labels.md
    - tracking/deviations/08-42-toggles-oracle-mid-storyboard.md
key-decisions:
  - Keep the real grouped source and report zero Uno headers on all five sheets.
  - Keep caret and brush discrepancies visible for the integrated comparison.
requirements-completed: [CTRL-02, CTRL-03, A11Y-02]
duration: 12min
completed: 2026-12-20
actuals:
  tokens: 20851
  tasks: 2
  commits: 2
  plan_head_before: 6c3559b4d1bea180d685604d5866469f09891873
  plan_head_after: 57daec79fabfd0df256b2155680f89e6fab24e91
---

# Phase 08 Plan 59 summary

**All 65 Uno PNGs and 65 sidecars reproduced byte for byte across two runs. The pre-08-58 Rust candidates pass 18 comparisons and fail 47.** The parent and 08-60 own the integrated rerun and hand-off stamps.

## Task commits

1. `a99d7cf` regenerated the complete matrix. Git recorded 40 changed LFS pointers and 64 changed JSON files. The other 25 PNGs and the light Toggles tracer JSON already matched. Verified all 65 staged pointers against the oracle's SHA-256 and byte size.
2. `57daec7` requires the ordered seven-color palette from Uno SystemResources.xaml lines 9–15, nonnegative integer animation counts and each allow-listed diagnostics key for its prefix. The Toggles tracer still requires positive counts. Updated four deviation records. Guard blob `03b17e9fc9d51b382e170bf8874c96b9bac63254` matches the single entry in the 08-57 record.

## Hand-off lines closed

Each entry describes the oracle contribution delivered in `a99d7cf` from the 08-57 implementation (`d5b4c55`, `5677681`). Pair status follows separately. No hand-off files were stamped.

| Hand-off | Result after capture |
| --- | --- |
| 08-35 and 08-42 R2 | Accent padding and placement aligned. High contrast has no top button differences. Its remaining 172 pixels are on the hyperlink underline row at y=231. |
| 08-38 A1 | All seven RangeProgress sidecars read the same pinned resources as the other 58. Rendered brush colors still diverge, as detailed below. |
| 08-39 H3, H5, H7 | The drivers target the same controls with mouse input. The ComboBox chevron fallback and scaled password area no longer show isolated differences. H8 and the insertion point remain open. |
| 08-40 Expander and 150% CommandBar height | The chevron and expanded content now agree. Only 24–30 pixels along the Expander top edge differ. No two-pixel shift down the rest of the page. |
| 08-41 R5, R6, R7 | The 48 DIP pane clips correctly and Overview has its indicator. No spill at x≥72 in the compact rows. Fallback icons are selected, but 114 pixels still differ in the toggle glyph on every sheet. R7 remains open. |
| 08-42 T2, T4, T5 | Four fallback icons per Toggles sheet, 18 settled storyboards on normal and 19 on checked. The light On knob is white at (216,329). Both high-contrast sheets pass after settling and mouse input. |
| 08-53 scaled text | The light 150% TextInput differences are confined to the first field. The password mask agrees. |

## Per-pair measurements

These are the results from the 6c3559b candidate code, before concurrent 08-58. The table uses `cargo xtask image-diff` pair mode and its built executable, including sidecar exclusions. The frozen policy is T=4 and F=0.0001 (0.01%). Only RangeProgress excludes pixels, exactly the two original measured rings per sheet. Counts are differing pixels over compared pixels.

58 denotes the 08-58 theme work. 60 denotes a residual for 08-60. 58/60 needs remeasurement after the theme work. Causes reflect observed regions and the prior hand-offs. HC means high contrast.

Pair | Pixels | Difference | Result | Remaining cause and owner
--- | ---: | ---: | --- | ---
catalog-buttons-dark-ts100-100.png | 2568/737280 | 0.3483% | FAIL | 58 R3 accent and hyperlink
catalog-buttons-dark-ts100-pointerover-100.png | 2568/737280 | 0.3483% | FAIL | 58 R3 accent and hyperlink
catalog-buttons-dark-ts200-100.png | 5519/737280 | 0.7486% | FAIL | 58 R3 accent and hyperlink
catalog-buttons-highcontrast-ts100-100.png | 172/737280 | 0.0233% | FAIL | 60 HC hyperlink underlines
catalog-buttons-highcontrast-ts100-pointerover-100.png | 172/737280 | 0.0233% | FAIL | 60 HC hyperlink underlines
catalog-buttons-light-ts100-100.png | 2453/737280 | 0.3327% | FAIL | 58 R3 accent and hyperlink
catalog-buttons-light-ts100-pointerover-100.png | 2453/737280 | 0.3327% | FAIL | 58 R3 accent and hyperlink
catalog-buttons-light-ts150-100.png | 3782/737280 | 0.5130% | FAIL | 58 R3 accent and hyperlink
catalog-commandslayout-dark-ts100-100.png | 4922/737280 | 0.6676% | FAIL | 58 MoreButton width, 60 Expander edge and brush color, InfoBar icon
catalog-commandslayout-highcontrast-ts100-100.png | 2726/737280 | 0.3697% | FAIL | 58 MoreButton width, 60 Expander edge
catalog-commandslayout-light-ts100-100.png | 4718/737280 | 0.6399% | FAIL | 58 MoreButton width, 60 Expander edge and brush color
catalog-commandslayout-light-ts150-100.png | 6129/737280 | 0.8313% | FAIL | 58 MoreButton width, 60 Expander edge and brush color
catalog-dropdowns-dark-ts100-100.png | 8157/737280 | 1.1064% | FAIL | 58 H6 Find glyph, 60 H8 selected combo focus
catalog-dropdowns-dark-ts100-pointerover-100.png | 8157/737280 | 1.1064% | FAIL | 58 H6 Find glyph, 60 H8 selected combo focus
catalog-dropdowns-highcontrast-ts100-100.png | 2043/737280 | 0.2771% | FAIL | 58 H6 Find glyph, 60 H8 selected combo focus
catalog-dropdowns-highcontrast-ts100-pointerover-100.png | 2043/737280 | 0.2771% | FAIL | 58 H6 Find glyph, 60 H8 selected combo focus
catalog-dropdowns-light-ts100-100.png | 8342/737280 | 1.1315% | FAIL | 58 H6 Find glyph, 60 H8 selected combo focus
catalog-dropdowns-light-ts100-pointerover-100.png | 8342/737280 | 1.1315% | FAIL | 58 H6 Find glyph, 60 H8 selected combo focus
catalog-dropdowns-light-ts150-100.png | 9798/737280 | 1.3289% | FAIL | 58 H6 Find glyph, 60 H8 selected combo focus
catalog-flyoutsdialogs-dark-ts100-100.png | 0/737280 | 0.0000% | PASS | None
catalog-flyoutsdialogs-dark-ts100-pointerover-100.png | 0/737280 | 0.0000% | PASS | None
catalog-flyoutsdialogs-highcontrast-ts100-100.png | 0/737280 | 0.0000% | PASS | None
catalog-flyoutsdialogs-highcontrast-ts100-pointerover-100.png | 0/737280 | 0.0000% | PASS | None
catalog-flyoutsdialogs-light-ts100-100.png | 0/737280 | 0.0000% | PASS | None
catalog-flyoutsdialogs-light-ts100-pointerover-100.png | 0/737280 | 0.0000% | PASS | None
catalog-flyoutsdialogs-light-ts150-100.png | 0/737280 | 0.0000% | PASS | None
catalog-lists-dark-ts100-100.png | 2595/737280 | 0.3520% | FAIL | 58/60 selection color, 60 missing Uno headers (2,160 grouped pixels)
catalog-lists-dark-ts200-100.png | 6774/737280 | 0.9188% | FAIL | 58/60 selection color, 60 missing Uno headers (6,238 grouped pixels)
catalog-lists-highcontrast-ts100-100.png | 64764/737280 | 8.7842% | FAIL | 60 missing Uno headers (64,701 grouped pixels)
catalog-lists-light-ts100-100.png | 2596/737280 | 0.3521% | FAIL | 58/60 selection color, 60 missing Uno headers (2,160 grouped pixels)
catalog-lists-light-ts150-100.png | 4602/737280 | 0.6242% | FAIL | 58/60 selection color, 60 missing Uno headers (4,122 grouped pixels)
catalog-navigationview-dark-ts100-100.png | 389/737280 | 0.0528% | FAIL | 58/60 R3 indicator color, 60 R7 toggle and pane edge
catalog-navigationview-highcontrast-ts100-100.png | 240/737280 | 0.0326% | FAIL | 60 R7 toggle and pane edge
catalog-navigationview-light-ts100-100.png | 385/737280 | 0.0522% | FAIL | 58/60 R3 indicator color, 60 R7 toggle and pane edge
catalog-navigationview-light-ts150-100.png | 402/737280 | 0.0545% | FAIL | 58/60 R3 indicator color, 60 R7 toggle and pane edge
catalog-rangeprogress-dark-ts100-100.png | 4169/735232 | 0.5670% | FAIL | 58/60 A1 slider and bar brushes
catalog-rangeprogress-dark-ts100-pointerover-100.png | 3968/735232 | 0.5397% | FAIL | 58/60 A1 slider and bar brushes
catalog-rangeprogress-highcontrast-ts100-100.png | 844/735232 | 0.1148% | FAIL | 60 paused fill and moving edge
catalog-rangeprogress-highcontrast-ts100-pointerover-100.png | 842/735232 | 0.1145% | FAIL | 60 paused fill and moving edge
catalog-rangeprogress-light-ts100-100.png | 4153/735232 | 0.5649% | FAIL | 58/60 A1 slider and bar brushes
catalog-rangeprogress-light-ts100-pointerover-100.png | 3960/735232 | 0.5386% | FAIL | 58/60 A1 slider and bar brushes
catalog-rangeprogress-light-ts150-100.png | 4153/735232 | 0.5649% | FAIL | 58/60 A1 slider and bar brushes
catalog-settings-dark-ts100-100.png | 78/737280 | 0.0106% | FAIL | 60 T6 radio strokes
catalog-settings-highcontrast-ts100-100.png | 48/737280 | 0.0065% | PASS | Radio edges within tolerance
catalog-settings-light-ts100-100.png | 0/737280 | 0.0000% | PASS | None
catalog-settings-light-ts150-100.png | 0/737280 | 0.0000% | PASS | None
catalog-tabview-dark-ts100-100.png | 17/737280 | 0.0023% | PASS | Tab edges within tolerance
catalog-tabview-highcontrast-ts100-100.png | 2/737280 | 0.0003% | PASS | Tab edges within tolerance
catalog-tabview-light-ts100-100.png | 17/737280 | 0.0023% | PASS | Tab edges within tolerance
catalog-tabview-light-ts150-100.png | 17/737280 | 0.0023% | PASS | Tab edges within tolerance
catalog-textinput-dark-ts100-100.png | 814/737280 | 0.1104% | FAIL | 58 focus accent, 60 caret
catalog-textinput-dark-ts100-focused-100.png | 852/737280 | 0.1156% | FAIL | 58 focus accent, 60 caret
catalog-textinput-dark-ts200-100.png | 828/737280 | 0.1123% | FAIL | 58 focus accent, 60 caret
catalog-textinput-highcontrast-ts100-100.png | 0/737280 | 0.0000% | PASS | None
catalog-textinput-highcontrast-ts100-focused-100.png | 39/737280 | 0.0053% | PASS | 60 caret only
catalog-textinput-light-ts100-100.png | 798/737280 | 0.1082% | FAIL | 58 focus accent, 60 caret
catalog-textinput-light-ts100-focused-100.png | 852/737280 | 0.1156% | FAIL | 58 focus accent, 60 caret
catalog-textinput-light-ts150-100.png | 805/737280 | 0.1092% | FAIL | 58 focus accent, 60 caret
catalog-toggles-dark-ts100-100.png | 3135/737280 | 0.4252% | FAIL | 58 R3 checked colors, 60 shape edges
catalog-toggles-dark-ts100-checked-100.png | 3514/737280 | 0.4766% | FAIL | 58 R3 checked colors, 60 shape edges
catalog-toggles-highcontrast-ts100-100.png | 64/737280 | 0.0087% | PASS | Shape edges within tolerance
catalog-toggles-highcontrast-ts100-checked-100.png | 57/737280 | 0.0077% | PASS | Shape edges within tolerance
catalog-toggles-light-ts100-100.png | 3021/737280 | 0.4097% | FAIL | 58 R3 checked colors, 60 shape edges
catalog-toggles-light-ts100-checked-100.png | 3398/737280 | 0.4609% | FAIL | 58 R3 checked colors, 60 shape edges
catalog-toggles-light-ts150-100.png | 3553/737280 | 0.4819% | FAIL | 58 R3 checked colors, 60 shape edges

## Evidence for 08-60

- **Grouped Lists** retains three real groups, six items and zero Uno header containers in every sidecar. Rust draws three headers. The grouped area at x≥408 and y≥225 accounts for the counts in parentheses, including 64,701 of 64,764 high-contrast differences. The whole image remains compared. WinUI at 14364e6c calls GenerateHeaderAtGroupIndex in ModernCollectionBasePanel_Partial.cpp lines 1181 and 1387. Uno at 2644c82a6f leaves headers unimplemented in VirtualizingPanelLayout.managed.cs lines 187 and 357. Preserve the Rust headers.
- **TextFilled** has pointer focus. In light and dark, Uno's caret begins at x=103 and Rust's at x=35. The high-contrast focused comparison passes with 39 differences at x=103–104 where only Uno shows a visible caret. Keep these unmasked. Normal light and dark also have small differences at x=35 above the focus border. The measured sheets show no separate NumberBox H4 region.
- **RangeProgress** has stable resources but different rendered fills. Light 100% normal at x=50 and y=72, 140, 269, 284, 299 and 314 shows #9D5D00 throughout in Uno and #C42B1C in Rust. Dark shows #FCE100 and #FF99A4. Check shared brush mutations during the Error and Paused animations in Uno PriorityDefault/ProgressBar.xaml lines 82–92 and the Rust state application. High contrast has 837 paused-bar differences plus seven moving-edge pixels on normal and five on hover. The entire linear bar stays compared.
- **Selection colors** also need a check for state carried across cases. Light Lists at 100% and 150%, NavigationView and CommandsLayout show Rust #C42B1C against Uno #005A9E. Dark Lists at 100% shows #FF99A4 against #76B9ED. Dark Lists at 200% instead shows #66AEE5 against #76B9ED. A fixed palette alone may leave some of these colors unresolved.
- **Dropdowns** differs on the first ComboBox and the Find icon. Normal and hover have identical counts in each theme. Recheck H8 from 08-54 after H6. **Settings dark** still has 13 differences per radio stroke, matching 08-56 T6.

## Verification and deviations

- Restored only the capture project and built Release with `--no-dependencies --no-restore -m:1` against existing Uno outputs at `2644c82a6f5ab02a9693c756fb7183c38c9b3217`. Zero warnings and errors. Ran all 65 matrix cases with `dotnet run --no-build` and repeated them with the same Release executable. Both passes used the oracle alone to write each PNG and sidecar.
- `cargo test --locked -p catalog --test golden_sidecars --test progress_ring_bounds --test goldens_catalog` passed 4 + 1 + 6 before tightening. A subsequent parallel rerun failed the PNG header assertion in the matrix test. Both Buttons tests write the same light 100% candidate. With `RUST_TEST_THREADS=1` all 5 + 1 + 6 passed and the 65 candidate hashes matched the original measurement set. The separate five-test guard run also passed. Left the concurrent writer issue in the unowned driver for the parent.
- Used the requested Skia DLL, two Cargo jobs, incremental off, debug info off and test optimization 1. No packages, lockfiles, exclusion changes, hand-off edits or shared planning state changes. The assigned T3 worktree branch was used for both commits. No workspace-wide or post-theme gate was run here.
- Compared against both main and 6c3559b. All 104 changed golden files are catalog files. Policy unchanged against 238bbb3. The guard and record agree on two allowed exclusions and the blob hash. `git diff --check` passed. Standalone rustfmt still requests wrapping in pre-existing guard code.

## Self-Check: PASSED

Both task commits are in this worktree's history. Verified 65 distinct pair rows against the image-diff output, capture hashes, LFS pointers, scope and the recorded guard hash. Pixel parity remains open as reported above.

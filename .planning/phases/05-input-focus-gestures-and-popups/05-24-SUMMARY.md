---
phase: 05-input-focus-gestures-and-popups
plan: 24
subsystem: tracking
tags: [port-tracker, dispositions, d-15, d-17, triage, upstream-tests]
requires:
  - phase: 05-input-focus-gestures-and-popups
    provides: "Phase 5 plan list and D-15/D-17 work queue; the six awaiting:phase5 inventories"
provides:
  - "All 56 awaiting:phase5 tracker rows (43 planned + 13 added by Phase 4 plans) re-dispositioned to 05-06, 05-12, 05-25, 05-26, phase7, phase8 or v2 with reasons read from the pinned upstream bodies"
  - "Per-reason inherited-row counts for plans 05-06, 05-12, 05-13, 05-19, 05-25 and 05-26"
affects: [05-06, 05-12, 05-13, 05-19, 05-25, 05-26, phase7, phase8, v2]

actuals:
  tokens: 3925
  tasks: 1
  commits: 1

tech-stack:
  added: []
  patterns:
    - "Triage reads the pinned Uno test body (git show 2644c82a6f:<path>) before assigning a token; the reason names the missing feature"

key-files:
  created: []
  modified:
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json

key-decisions:
  - "The 13 awaiting:phase5 rows added after planning by Phase 4 commits (Given_ElementTheme 12 'popups', Given_DependencyProperty 1 'focus-is-tab-stop-default') are triaged here too: no other plan owns them and the must_have truth is that no awaiting:phase5 row remains"
  - "TextBlock input rows that need IsTextSelectionEnabled, TextCommandBarFlyout or Hyperlink inline go to phase8 (text input 08-03 / HyperlinkButton 08-01), not 05-06: text selection and Hyperlink are not built in Phase 5 (D-15)"
  - "Pure TextBlock text-layout features (highlighters, trimmed state, paragraph/per-run/layered flow direction, baseline offset, custom text layout, segments) go to phase7 (07-03 TextBlock pass); RichEdit paragraph format and spell check go to v2"
  - "Popup theme-propagation rows go to 05-25 (remaining popup tests); Flyout/FlyoutBase theme rows and the Flyout lifetime row go to 05-26 (plan 05-26 ports Uno's flyout tests); MenuFlyoutItem-templated rows go to phase8 (08-06)"

requirements-completed: [TREE-04, TREE-08]

coverage:
  - id: D1
    description: "Every awaiting:phase5 tracker row re-dispositioned to the Phase 5 plan or later phase that owns it, with a grounded non-empty reason; no awaiting:phase5 or undecided row remains"
    requirement: TREE-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (with UNO_SKIA_LIB set): exit 0, 0 violations"
        status: pass
      - kind: other
        ref: "grep -rho 'awaiting:phase5' tracking/upstream-tests | wc -l -> 0"
        status: pass
      - kind: other
        ref: "grep -rhoE 'awaiting:05-(06|13|19|25|26)' tracking/upstream-tests | wc -l -> 23 (19 new + 4 pre-existing from 05-01)"
        status: pass
    human_judgment: false

duration: 10 min
completed: 2026-12-18
status: complete
plan_head_before: 06838969731cb7b511d19e554cd4c96da4d9a207
plan_head_after: 44618950597e9d9eb12ccd1554295553466d4d80
commits: 1
---

# Phase 5 Plan 24: `awaiting:phase5` tracker triage Summary

**All 56 `awaiting:phase5` tracker rows triaged from the pinned Uno test bodies to the Phase 5 plan that ports them (05-06, 05-12, 05-25, 05-26) or the owning later phase (phase7, phase8, v2), with no text feature added to Phase 5**

## Performance

- **Duration:** 10 min
- **Started:** 2026-12-18T03:30:00Z
- **Completed:** 2026-12-18T03:39:40Z
- **Tasks:** 1
- **Files modified:** 8 (56 insertions, 56 deletions — disposition strings only)

## Accomplishments
- Re-dispositioned the 43 planned `awaiting:phase5` rows in the six inventories (`Given_Border`, `Given_TextBlock`, `Given_TextBlock_ShapingCache.skia.cs`, `Given_FlowDirection`, `Given_Transform`, `Given_FindName`) and the 13 `awaiting:phase5` rows added after planning by Phase 4 commits (`Given_ElementTheme` 12, `Given_DependencyProperty` 1).
- Every reason was read from the pinned upstream test body (`git -C X:/src/uno show 2644c82a6f:<path>`) and names the missing feature; existing long `paragraph-direction` reason text kept after the new token.
- `grep -rho 'awaiting:phase5' tracking/upstream-tests | wc -l` → 0; no `undecided` row; `cargo xtask port-status --check` exits 0 with 0 violations.
- No text feature added to Phase 5 (D-15): all text rows went to phase7, phase8, v2 or 05-06 (`xamlroot-on-inlines` only needs `XamlRoot`).

## Per-reason counts (rows inherited by later plans)

| Token | Rows | Breakdown |
|---|---:|---|
| `awaiting:05-06` | 5 | pointer injection + hit testing + Tapped routing (2: Given_Border), `xamlroot-on-inlines` (1: Given_TextBlock), `hit-testing` (1: ShapingCache), RTL hit testing (1: Given_FlowDirection) |
| `awaiting:05-12` | 1 | `focus-is-tab-stop-default` (Given_DependencyProperty `When_IsTabStop`) |
| `awaiting:05-13` | 0 | no row needs keyboard focus without a missing text feature |
| `awaiting:05-19` | 0 | none belongs to `Given_Popup_LightDismiss_UITest.cs` (4 pre-existing 05-19 rows from plan 05-01 in `Given_VisualTreeHelper.cs.json` are untouched) |
| `awaiting:05-25` | 4 | `popup` (1: Given_Transform), `popup-theme` (3: Given_ElementTheme) |
| `awaiting:05-26` | 10 | `flyout` (5: Given_FlowDirection 3, Given_FindName 2), `flyout-theme` (4: Given_ElementTheme), flyout lifetime (1: Given_ElementTheme `When_Flyout_Closed_Target_Does_Not_Hold_Flyout`) |
| `awaiting:phase7` | 16 | `text-highlighters` 6, `text-trimmed-state` 3, `paragraph-direction` 2, `baseline-offset` 1, `per-run-flow-direction` 1, `layered-flow-direction` 1, `segments` 1, `custom-text-layout` 1 |
| `awaiting:phase8` | 17 | `text-selection` 12 + `hyperlink` 1 (Given_TextBlock); `combobox` 1, `menuflyout-item` 2, `slider` 1 (Given_ElementTheme) |
| `awaiting:v2` | 3 | `rich-edit-format` 2, `spell-check` 1 (ShapingCache) |
| **Total** | **56** | 43 planned + 13 added by Phase 4 |

## Task Commits

1. **Task 1: Triage all awaiting:phase5 tracker rows to plans or owning phases (D-15, D-17)** - `4461895` (chore)

**Plan metadata:** this commit (docs: complete plan)

## Files Created/Modified
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json` - 2 input rows → 05-06
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs.json` - 29 rows: 13 input → phase8, 16 text rows → phase7 / 05-06
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs.json` - 5 rows: hit-testing → 05-06, custom-text-layout → phase7, rich-edit-format + spell-check → v2
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs.json` - 3 flyout → 05-26, RTL hit testing → 05-06
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_Transform.cs.json` - popup row → 05-25
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json` - 2 flyout rows → 05-26
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json` - 12 rows: popup theme → 05-25 (3), flyout theme/lifetime → 05-26 (5), ComboBox/MenuFlyoutItem/Slider → phase8 (4)
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json` - `When_IsTabStop` → 05-12

## Decisions Made
- Grounded each disposition in the pinned upstream test body rather than the old reason tag; token chosen by the missing feature per ROADMAP Phase 7 (Tier 1 TextBlock pass, 07-03) vs Phase 8 (text input 08-03, drop-down 08-05, flyout/menuflyout 08-06, range 08-02, HyperlinkButton 08-01) vs v2 (RichEdit).
- `When_IsTabStop` (per-class `IsTabStop` metadata defaults) points at 05-12 (FocusManager core, the focus-metadata plan that reads `IsTabStop`); 05-12 can re-tag if the metadata lands elsewhere.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] Triaged 13 additional `awaiting:phase5` rows in two inventories not listed in `files`**
- **Found during:** Task 1 (before editing)
- **Issue:** At HEAD there were 56 `awaiting:phase5` rows, not 43. Phase 4 commits added 12 `awaiting:phase5:popups` rows in `Given_ElementTheme.cs.json` (17cf382) and 1 `awaiting:phase5:focus-is-tab-stop-default` row in `Given_DependencyProperty.cs.json` (5cac5e0) after 05-24 was planned. No other plan owns them, and the plan's must_have truth ("No tracker row is tagged `awaiting:phase5` any more") and verification ("no `awaiting:phase5` row remains") cannot hold without triaging them.
- **Fix:** Treated them with the same grounded rule (popup theme → 05-25, flyout/flyout-theme/lifetime → 05-26, ComboBox/MenuFlyoutItem/Slider → phase8, IsTabStop metadata → 05-12).
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_ElementTheme.cs.json`, `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs.json`
- **Verification:** `cargo xtask port-status --check` exit 0 (0 violations); `awaiting:phase5` count 0.
- **Committed in:** `4461895`

---
**Total deviations:** 1 auto-fixed (1 missing critical)
**Impact on plan:** Scope expanded by two inventory files (8 modified instead of 6), so the plan's acceptance criterion "git status --short tracking/upstream-tests lists only the six inventories named in files" does not hold — the two extra files are required to satisfy the must_have truth and verification. Acceptance criterion 2's HEAD=0 note was also stale (4 pre-existing `awaiting:05-19` rows from plan 05-01 existed at HEAD); the post-plan count is 23 (19 new + 4 pre-existing), meeting EXPECT>=20. Acceptance criterion 1 passes (0 remaining).

## Issues Encountered
- The fresh worktree lacks the gitignored `libSkiaSharp.dll`; the first `cargo xtask port-status --check` failed 152 pre-existing Skia-backed "is not passing" checks. Re-running with `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll` (read-only against the main checkout's fetched library, same workaround as 05-01/05-03) exited 0 with 0 violations.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Plans 05-06 (5 rows), 05-12 (1), 05-25 (4) and 05-26 (10) inherit their `awaiting:05-xx` rows and must port or re-disposition each; 05-13 and 05-19 inherit none.
- Phase 7 inherits 16 text-layout rows, Phase 8 inherits 17 text-selection/Hyperlink/control rows, v2 inherits 3 RichEdit/spell-check rows.
- No `awaiting:phase5` or `undecided` row remains in the tracker.

---
*Phase: 05-input-focus-gestures-and-popups*
*Completed: 2026-12-18*

## Self-Check: PASSED

- Files verified on disk: the eight tracker inventories and this SUMMARY
- Commits verified in history: 4461895 (triage), and the plan metadata commit (docs: complete plan) containing this SUMMARY
- Gates: `cargo xtask port-status --check` (with `UNO_SKIA_LIB` set) exit 0, 0 violations; `awaiting:phase5` count 0; `undecided` count 0; `awaiting:05-(06|13|19|25|26)` count 23

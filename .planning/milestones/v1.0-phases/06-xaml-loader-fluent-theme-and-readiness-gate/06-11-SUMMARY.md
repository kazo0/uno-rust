---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 11
subsystem: testing
tags: [xtask, xaml, corpus-unknowns, gap-closure]
requires:
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: "06-09 corpus-unknowns gate and tracking/xaml-unknowns-baseline.txt"
provides:
  - "corpus-unknowns --check fails on baseline entries without a deferred-v2 / phase-7..10 class"
  - "every one of the 142 baseline entries attributed to a delivering phase or deferred-v2"
  - "SC2 owner override (G-06-01) recorded in 06-VERIFICATION.md and tracking/deviations/06-11-sc2-scope-override.md"
affects: [phase-7, phase-8]
actuals:
  tokens: 7900
  tasks: 2
  commits: 2
plan_head_before: cf058e8c0ee79045f9cc835caae84986ee42b0c5
plan_head_after: 6f40b951b8b2c2ba7880ccfa4a10a78287049838
tech-stack:
  added: []
  patterns: ["baseline class token = first word after '#', checked against a fixed CLASSES list"]
key-files:
  created:
    - tracking/deviations/06-11-sc2-scope-override.md
  modified:
    - tools/xtask/src/corpus_unknowns.rs
    - tracking/xaml-unknowns-baseline.txt
    - .planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/06-VERIFICATION.md
key-decisions:
  - "Pivot and WinUI ScrollView/ScrollPresenter classed deferred-v2: no ROADMAP phase or REQUIREMENTS tier owns them (08-01 D-11 sends Pivot to v2; 07-06 D-19 excludes ScrollPresenter)"
  - "ItemsRepeater / StackLayout / ItemsRepeaterScrollHost and members re-attributed phase-8 -> phase-7 (LAYT-04, 07-10/07-30/07-31)"
  - "CornerRadius*Converter primitives kept phase-7 although no plan names them; flagged for the Phase 7 planner"
requirements-completed: [XAML-07, RES-06]
coverage:
  - id: D1
    description: "Attribution gate in corpus-unknowns --check"
    requirement: RES-06
    verification:
      - kind: unit
        ref: "tools/xtask/src/corpus_unknowns.rs#check_fails_on_an_unattributed_baseline_entry"
        status: pass
      - kind: other
        ref: "cargo xtask corpus-unknowns --check"
        status: pass
    human_judgment: false
  - id: D2
    description: "SC2 override recorded with accepted_by/accepted_at"
    verification: []
    human_judgment: true
    rationale: "Owner override; the verifier re-evaluates SC2 against the narrowed wording on re-verification"
duration: 15min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 11: SC2 Override and Unknowns Attribution Gate Summary

**`corpus-unknowns --check` now rejects any baseline entry not classed deferred-v2 / phase-7..10; all 142 entries are attributed (deferred-v2 98, phase-7 17, phase-8 27) and the SC2 owner override is recorded.**

## Performance

- **Duration:** ~15 min
- **Completed:** 2026-12-19T04:33Z
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments
- `CLASSES` + `unattributed()` in `tools/xtask/src/corpus_unknowns.rs`; `run --check` prints `unattributed baseline entry: ...` and exits 1. RED confirmed first (test did not compile without `unattributed`); on the real baseline the gate then listed exactly the 24 `unscheduled` entries.
- Baseline re-classed: 24 `unscheduled` -> `deferred-v2`; 11 ItemsRepeater-group entries phase-8 -> phase-7; converter reasons state no plan owns them. Header updated (five classes, pointer to the new deviation).
- Deviation record and `overrides:` entry in 06-VERIFICATION.md (`status:` and `gaps:` untouched).

## Final class counts

| Class | Before | After |
|-------|--------|-------|
| deferred-v2 | 74 | 98 |
| phase-7 | 6 | 17 |
| phase-8 | 38 | 27 |
| phase-9 / phase-10 | 0 | 0 |
| unscheduled | 24 | 0 |

## Re-attribution list
- phase-8 -> phase-7 (LAYT-04, 07-10/07-30/07-31): Type controls:ItemsRepeater, controls:StackLayout, controls:ItemsRepeaterScrollHost; Property controls:ItemsRepeater.Layout, controls:ItemsRepeater.ItemTemplate, ItemsSource, ItemTemplate, HorizontalCacheLength, ItemTransitionProvider, Layout, Spacing.
- unscheduled -> deferred-v2: PivotPanel, PivotHeaderPanel (+1 member); controls:ScrollView (+6 members); primitives:ScrollPresenter (+13 members). Grep of ROADMAP, REQUIREMENTS and all 07/08 plans found no owner.
- Audit confirmed phase-8 stays for ProgressBar (08-03), NumberBox (08-05), InfoBarPanel (08-14), NavigationViewItemPresenter / NavigationViewItemSeparator (08-15), TabViewListView (08-17).

## Task Commits
1. **Task 1: Attribution gate + re-class unscheduled** - `0c4b7f5` (feat)
2. **Task 2: Audit, deviation, VERIFICATION override** - `6f40b95` (docs)

## Verification
- `cargo test -p xtask`: 63 passed, 0 failed (corpus_unknowns: 6 passed).
- `cargo xtask corpus-unknowns --check`: exit 0, `142 names, all in tracking/xaml-unknowns-baseline.txt`.
- `cargo xtask stub-gate`: exit 0. `cargo xtask core-purity`: exit 0.

## Deviations from Plan
None - plan executed as written. `accepted_at` uses the plan's `2026-12-18T00:00:00Z` (owner decision date).

## Issues Encountered
None.

## Next Phase Readiness
- Phase 7 planner: pick up `primitives:CornerRadiusFilterConverter` / `primitives:CornerRadiusToThicknessConverter` (no plan names them).
- G-06-01 awaits re-verification against the override.

## Self-Check: PASSED
- Files exist: tools/xtask/src/corpus_unknowns.rs, tracking/xaml-unknowns-baseline.txt, tracking/deviations/06-11-sc2-scope-override.md, 06-VERIFICATION.md.
- Commits 0c4b7f5 and 6f40b95 are ancestors of HEAD.

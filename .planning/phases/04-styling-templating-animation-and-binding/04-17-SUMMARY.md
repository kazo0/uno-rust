---
phase: 04-styling-templating-animation-and-binding
plan: 17
subsystem: build/size-gate
tags: [size-budget, gap-closure, blocked]
status: blocked
requires: [04-15, 04-16, 04-18]
provides: []
affects: [size-budget.toml]
key-files:
  created: []
  modified: []
decisions:
  - "Did not raise max_bytes: post-fix hello dist measures 4,012,544 bytes, above the G-01 ceiling of 4,011,008"
metrics:
  completed: 2026-12-17
actuals:
  tokens: 1000
  tasks: 0
  commits: 1
plan_head_before: a38201b61740732956b334c68f97ba23b5b207bb
---

# Phase 4 Plan 17: Size budget raise and review dispositions Summary

**BLOCKED: hello dist measures 4012544 > 4011008 after the gap fixes; owner decision G-01 covers only 4011008.**

## Measurement

`cargo xtask size` on base a38201b (04-15, 04-16 and 04-18 merged), rustc 1.100.1, Windows, 2026-12-17:

```
size: x86_64-pc-windows-msvc actual=4012544 max=3801088 delta=+211456
OVER BUDGET by 211456 bytes
```

- 04-14 measurement (the G-01 basis): 4,011,008 bytes.
- Now: 4,012,544 bytes, which is **+1,536 bytes** over the G-01 figure. The growth comes from the gap-closure fixes in 04-15, 04-16 and 04-18. No per-crate breakdown was taken (cargo-bloat is not installed locally).

## Tasks

| Task | Status | Commit |
|------|--------|--------|
| 1 (tracer): raise the Windows budget | **BLOCKED** at the plan's stop rule. `max_bytes` not edited, canary not run (moot) | none |
| 2: full gate and review dispositions | not started (it depends on Task 1 being green) | none |

`size-budget.toml`, `04-REVIEW-DISPOSITION.md` and `deferred-items.md` are unchanged.

## Owner decision needed

Choose one:
1. Extend G-01 to the post-fix measured size of **4,012,544** bytes, then re-run 04-17 with that number in place of 4,011,008.
2. Raise to 4,011,008 plus headroom (for example `allow_growth_bytes`). This goes against T-04-47's "no headroom added".
3. Find and trim the 1,536 bytes. This contradicts G-01's "do not trim".

## Deviations from Plan

None. The plan's explicit stop branch was taken.

## Self-Check: PASSED

- The SUMMARY exists, and no production or budget files changed.

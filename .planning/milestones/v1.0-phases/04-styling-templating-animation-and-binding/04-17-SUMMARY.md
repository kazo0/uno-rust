---
phase: 04-styling-templating-animation-and-binding
plan: 17
subsystem: build/size-gate
tags: [size-budget, gap-closure, review-disposition]
status: complete
requires: [04-15, 04-16, 04-18]
provides: [size-gate-green, review-ledger-closed]
affects: [size-budget.toml, 04-REVIEW-DISPOSITION.md, deferred-items.md]
tech-stack:
  added: []
  patterns: []
key-files:
  created: []
  modified:
    - size-budget.toml
    - .planning/phases/04-styling-templating-animation-and-binding/04-REVIEW-DISPOSITION.md
    - .planning/phases/04-styling-templating-animation-and-binding/deferred-items.md
decisions:
  - "G-01 extended to 4,012,544 (owner decision 2026-12-17): windows max_bytes raised to the exact measured post-fix hello dist size, no headroom; Linux entry unchanged"
  - "CR-01, WR-01..WR-05 fixed with cited SUMMARY + SHA; WR-06 skipped (process finding); IN-01..IN-04 remain open"
metrics:
  duration: 19 min
  completed: 2026-12-17
actuals:
  tokens: 2500
  tasks: 2
  commits: 3
plan_head_before: a38201b61740732956b334c68f97ba23b5b207bb
plan_head_after: c1a5b14
---

# Phase 4 Plan 17: Size budget raise and review dispositions Summary

Windows size budget raised to the measured Phase 4 `hello` dist size of 4,012,544 bytes under the G-01 extension; the full phase gate is green including size, and the review ledger is closed.

## What happened

Task 1 first hit the plan's stop rule: after 04-15, 04-16 and 04-18 merged, `cargo xtask size` measured 4,012,544 bytes, 1,536 over the 4,011,008 G-01 covered (blocked record committed as `3a7b424`). The owner resolved the blocking-human checkpoint by extending G-01 to 4,012,544 (exact measured value, no headroom), recorded in 04-CONTEXT.md as "G-01 extension (2026-12-17)". Execution resumed at Task 1.

## Tasks

| Task | Name | Commit |
|------|------|--------|
| 1 (tracer) | Raise Windows `max_bytes` to 4,012,544 with the G-01 extension rationale | `32f7229` |
| 2 | Full phase gate + review disposition flip + deferred-items note | `c1a5b14` |

- `size-budget.toml`: `max_bytes = 4012544` (was 3801088), dated measurement comment + G-01 extension rationale; `allow_growth_bytes = 65536` and the Linux entry (347448) unchanged.
- `cargo xtask size`: `actual=4012544 max=4012544 delta=+0` exit 0.
- `cargo xtask size --features size-canary`: exit 1 (OVER BUDGET by 262144 bytes) — the gate still detects growth.
- `04-REVIEW-DISPOSITION.md`: CR-01 fixed (04-15-SUMMARY.md eb08677); WR-01 fixed (04-16-SUMMARY.md 53ed4c8); WR-04, WR-05 fixed (04-16-SUMMARY.md d3d3f57); WR-02 fixed (04-18-SUMMARY.md 6a81da9); WR-03 fixed (04-18-SUMMARY.md 2fff3a4); WR-06 skipped (process finding); IN-01..IN-04 open. Vocabulary line added.
- `deferred-items.md`: 04-14 size bullet marked `Resolved by 04-17 (owner decision G-01): windows max_bytes raised to 4,011,008.` plus the G-01 extension note.

## Full phase gate (Task 2) — all exit 0

| Step | Exit |
|------|------|
| `cargo test --workspace --no-fail-fast` (137 test-result blocks ok, 0 FAILED) | 0 |
| `cargo xtask port-status --check --test-log target/test.log` | 0 |
| `cargo xtask stub-gate` | 0 |
| `cargo xtask core-purity` | 0 |
| `cargo xtask skia-gate` | 0 |
| `cargo run -p api-gen -- check` | 0 |
| `cargo xtask capi-header-check` | 0 |
| `cargo xtask size` | 0 |
| `cargo xtask image-diff --all` (17 golden, 0 failed) | 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 0 |

## Deviations from Plan

None. The plan's stop branch was taken once (measured 4,012,544 > 4,011,008) and then the owner-approved G-01 extension supplied the number for Task 1.

## Self-Check: PASSED

- `size-budget.toml` line 12: `max_bytes = 4012544`; line 19 Linux `max_bytes = 347448`.
- Disposition verify: 6 `disposition: fixed`, WR-06 `skipped`, IN-01..IN-04 `open`.
- `Resolved by 04-17` present in `deferred-items.md`.
- Commits `32f7229`, `c1a5b14`, `3a7b424` are ancestors of HEAD.

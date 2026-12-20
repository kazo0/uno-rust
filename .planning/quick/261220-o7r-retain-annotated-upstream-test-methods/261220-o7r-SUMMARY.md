---
phase: quick-261220-o7r
plan: 01
subsystem: tooling
tags: [rust, xtask, port-status]
requires: []
provides: [annotated MSTest capture]
affects: [upstream test inventory]
plan_head_before: 6c3559b4d1bea180d685604d5866469f09891873
actuals:
  tasks: 1
  commits: 1
  tokens: 1752
tech-stack:
  added: []
key-files:
  created: [261220-o7r-PLAN.md, 261220-o7r-SUMMARY.md]
  modified: [tools/xtask/src/port_status.rs]
key-decisions:
  - Keep exact attribute matching after removing a trailing line comment.
requirements-completed: []
duration: 9min
completed: 2026-12-20
status: complete
---

# Quick 261220-o7r — Retain annotated upstream test methods

Task 1 (`4d461d6`) recognizes `[TestMethod]` and `[DataTestMethod]` followed by a `//` comment. The line scanner skips examples in block comments and multiline strings. Extra tokens before a comment still fail the exact attribute match. Signature parsing, pin checks and disposition merging are unchanged.

## Verification

- Three focused regressions failed before the fix. They cover the four pinned ViewManager methods, data tests, misleading comments and strings, invalid suffixes and preservation of ported and awaiting rows on recapture.
- Locked xtask build and tests passed with 79 passed, zero failed and zero ignored. Strict all-target Clippy passed with and without dependencies. Stub gate and `git diff --check` passed.
- `cargo xtask port-status --check --test-log X:/src/uno-rust/target/merged-09-14-tests.log` passed for 673 files with zero violations. Workspace tests were not rerun.

## Full capture

A temporary driver invoked `port_status::run` under ignored `target/capture-o7r-final` with copies of 926 tracked Rust files and all 248 inventory files. Capture read Uno at `2644c82a6f` and WinUI at `14364e6c` and rewrote all 248 copies.

All 3,357 existing rows and all inventory metadata matched. Zero rows were removed or changed. All four annotated ViewManager tests retained `ported`. The 3,399 captured rows include 42 new `undecided` rows across 13 files. Of the other files, 26 changed only in order and 26 only in formatting.

The earlier capture at `86f1a80` found 40 of those additions. Both additional methods, `ValidateItemsRepeaterScrollHostScenario` and `ValidateLoadUnload`, have annotated attributes and `[Ignore]` in the pinned ViewportTests.mux.cs. No tracked inventory, disposition or shared planning state was changed.

## Self-Check: PASSED

Verified the plan, summary, task commit and source used for the final disposable capture.

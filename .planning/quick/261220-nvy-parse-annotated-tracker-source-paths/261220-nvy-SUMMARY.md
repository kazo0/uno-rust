---
phase: quick-261220-nvy
plan: 01
subsystem: tooling
tags: [rust, xtask, port-status]
plan_head_before: 6c38a13e3c4257d44d77aa911c2ae5d491cd3dcb
commits: 1
key-files:
  modified: [tools/xtask/src/port_status.rs]
requirements-completed: []
duration: 9min
completed: 2026-12-20
status: complete
---

# Quick 261220-nvy — Validate annotated source paths

Task 1 (`c42407e`) checks the literal Git path first. For a missing `Port of` path, capture can resolve a trailing parenthetical note, a numeric line or range, or both. Notes may continue on the next indented doc line. The alternate path must be a blob at the cited commit. Repository selection, pin checks and literal `Tests` paths are unchanged.

## Verification

- The new Git fixture reproduced the original ValueBuffer.cpp failure before the fix. It covers a two-line note, line references and literal spaces and parentheses. Negative cases cover missing files, malformed annotations, unknown repositories, incorrect SHAs and annotated test references.
- `cargo build -p xtask --locked` and `cargo test -p xtask --locked` passed with 77 tests and none ignored. Strict all-target Clippy passed both with and without dependencies. `git diff --check` passed.
- `cargo xtask port-status --check --test-log X:/src/uno-rust/target/merged-09-14-tests.log` passed with 673 files and zero violations. The earlier combined log also passed.

## Capture and deferred issues

Ran capture against X:/src/uno at 2644c82a6f and X:/src/microsoft-ui-xaml at 14364e6c using disposable copies under target/nvy. Before the fix it failed on the ValueBuffer.cpp note. After the fix it advanced to PropertyPathListener.cpp and exited 3. Git identified 32 citations of 28 missing paths across both repositories. The coordinator is handling header corrections separately.

For a separate inventory comparison only, omitted those 32 citations in the disposable copy. Capture passed and rewrote 248 inventory JSON files there. Of 65 byte differences, 25 changed formatting only, 27 changed test order only and 13 changed the test set. Capture added 40 undecided rows and removed CanPinFocusedElements, CanReuseElementsDuringUniqueIdReset, ValidateFocusMoveOnElementCleared and ValidateFocusMoveOnElementClearedWithUniqueIds from ViewManagerTests.mux.cs. All retained rows matched.

Tracked inventories, source headers and shared planning metadata stayed untouched. No workspace-wide tests ran in this worktree.

## Self-Check: PASSED

Verified the task commit, plan, source and summary in the assigned worktree. Full capture still requires the separate citation corrections.

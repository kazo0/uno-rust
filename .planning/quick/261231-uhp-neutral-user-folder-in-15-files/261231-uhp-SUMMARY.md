---
phase: quick-261231-uhp
plan: 01
subsystem: docs
tags: [docs, privacy]
key-files:
  modified:
    - TOOLCHAIN.md
status: complete
completed: 2026-12-31
---

# Quick task 261231-uhp: A neutral user folder in 15 files

25 places in 15 files named the user folder of a Windows account. They say `%USERPROFILE%` or `~` now: `TOOLCHAIN.md` and 14 older planning files. Only the path changed; no code, no test and no setting.

The older commits still have the name. Removing it there would mean rewriting the history of `main`, which was not done.

## Self-Check: PASSED

A search of the tree for the account name finds nothing, and the diff has 25 lines removed and 25 added.

---
phase: quick-261229-kfx
plan: 01
subsystem: ci
tags: [ci, disk, TOOL-05]
key-files:
  modified:
    - .github/workflows/ci.yml
status: complete
completed: 2026-12-29
---

# Quick task 261229-kfx: Free disk space on the Linux CI runners

The Linux jobs `size` and `wasm-upstream` ended because the disk of the runner was full. Both now remove the preinstalled
Android SDK first, and the `size` jobs build the test programs without debug info and incremental files.

**Result** (all 13 checks of pull request 18 pass on `7478f79c`):

| Job | Free at start | After the cleanup | After the tests |
|---|---|---|---|
| size (ubuntu-latest) | 16 GB | 28 GB | 17 GB |
| wasm-upstream | 13 GB | 24 GB | not measured |

`size (ubuntu-latest)`: 6395 passed, 0 failed, 1 ignored over all test steps. Tests, limits and budgets are unchanged.

**Deviation:** task 2 was added after the first try. With the cleanup alone, the runner still ran out of space.

Commits: `c1bf372b`, `7478f79c`.

## Self-Check: PASSED

- Both jobs ended with success in CI run 52601107045 on `7478f79c`.
- The change to `ci.yml` only adds lines: no test, limit, budget or measurement step changed.
- The logs of both jobs show the free space before and after the cleanup.
- Both commits exist.

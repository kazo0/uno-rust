---
phase: quick-261229-kfx
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - .github/workflows/ci.yml
autonomous: true
requirements: [TOOL-05]

must_haves:
  truths:
    - "The jobs size (ubuntu-latest) and wasm-upstream no longer end because the disk of the runner is full"
    - "Both jobs run the same tests, limits and measurements as before"
    - "The log of both jobs shows the free space before and after the cleanup"
---

# Quick task 261229-kfx: Free disk space on the Linux CI runners

**Why:** In CI run 52546804107 (code unchanged since the last green run) `size (ubuntu-latest)` failed twice: the linker
ended with a bus error while it wrote the large test programs. `wasm-upstream` failed with `ENOSPC`, after a warning that
97 MB were free.

**Task 1:** In `.github/workflows/ci.yml`, add one step after the checkout of both jobs (in `size` only on Linux). It prints
the free space, removes the preinstalled Android SDK (`/usr/local/lib/android`), which no job uses, and prints the free
space again. Change nothing else.

**Task 2** (added after CI run 52599283904, where the runner of `size (ubuntu-latest)` itself stopped with "No space left on
device" although task 1 had run): build the test programs of the `size` job without debug info and without incremental
files, as the local full gate does. Print the free space after the tests. The `dist` profile and the budgets stay as they are.

**Check:** the file is valid YAML; both jobs pass in CI on the pull request.

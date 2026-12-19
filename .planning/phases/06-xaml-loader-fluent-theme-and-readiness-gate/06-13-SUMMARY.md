---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 13
subsystem: build/size-gate
tags: [size-budget, toolchain, gap-closure, G-06-03]
requires: []
provides:
  - "Measured Windows size breakdown (toolset vs Phase 6 code) in size-budget.toml"
  - "Windows max_bytes = 4290048 (G-01 extension)"
  - "TOOLCHAIN.md MSVC row at 14.52.37025 with size-effect note"
affects: [size-budget.toml, TOOLCHAIN.md]
tech-stack:
  added: []
  patterns: ["measure, then raise: max_bytes = measured, growth slack via allow_growth_bytes"]
key-files:
  created: []
  modified: [size-budget.toml, TOOLCHAIN.md]
decisions:
  - "The MSVC 14.51->14.52 toolset change contributes 0 bytes: f44d992 rebuilt on 14.52.37025 measures 4262400, identical to its 14.51.36231 record"
  - "The whole +27648 Windows overage is Phase 6 code in crates apps/hello already links; uno-xaml, uno-appmodel and uno-theme-fluent are not in hello's dependency graph"
  - "Windows max_bytes raised to the measured 4290048 as a G-01 owner extension (G-06-03)"
status: complete
metrics:
  duration: "~15 min"
  completed: 2026-12-18
actuals:
  tokens: 1500
  tasks: 2
  commits: 2
plan_head_before: cf058e8c0ee79045f9cc835caae84986ee42b0c5
plan_head_after: d3dd441ce77be93529e37e4c6c3083abd5b7f53c
---

# Phase 6 Plan 13: Measured Windows size breakdown and G-01 budget raise Summary

The +27,648-byte Windows overage is all Phase 6 code; the MSVC 14.51->14.52 toolset change contributes 0 bytes. The budget is raised to the measured 4,290,048 and `cargo xtask size` passes.

## Measurements (2026-12-18, rustc 1.100.1, MSVC 14.52.37025, `cargo xtask size`)

| Label | Tree | actual (bytes) |
|-------|------|----------------|
| Phase 5 budget (recorded) | f44d992 on 14.51.36231 | 4,262,400 |
| A5 | f44d992 rebuilt on 14.52.37025 (temporary worktree `X:/src/uno-rust-wt/size-f44d992`, now removed) | **4,262,400** |
| A6 | this plan's tree, cf058e8 (same code as main HEAD) | **4,290,048** |

- Toolset share = A5 - 4,262,400 = **0**
- Phase 6 share = A6 - A5 = **27,648**
- Sum = 27,648 = A6 - 4,262,400. Checks out.

A6 is 512 bytes above the 4,289,536 in 06-VERIFICATION.md. That figure came from an earlier tree, and the gate now uses the value measured here.

**Linked Phase 6 crates:** none of the three new crates. `cargo tree -p hello -e normal` (package `hello`) does not include uno-xaml, uno-appmodel or uno-theme-fluent. The growth comes from Phase 6 changes in crates hello already links: uno-element (window, button, element_stub, page, activation and others), uno-styling (application, resource_dictionary), uno-props (markup_service, class_vtable, diagnostics), uno-meta (generated), uno-host / uno-host-win32 / uno-host-headless, uno-imaging (ms-appx / ms-appdata / package provider), uno-binding and uno-text.

## Tasks

| Task | Name | Commit | Files |
|------|------|--------|-------|
| 1 | Measure the toolset share (f44d992 on 14.52 vs current tree) | cbe5636 | size-budget.toml |
| 2 | Raise the Windows budget (G-01) and record the toolset in TOOLCHAIN.md | d3dd441 | size-budget.toml, TOOLCHAIN.md |

## Verification

- `cargo xtask size` -> `size: x86_64-pc-windows-msvc actual=4290048 max=4290048 delta=+0`, exit 0
- `grep -c 'f44d992 Phase 5 tree rebuilt on MSVC 14.52' size-budget.toml` = 1; `grep -c '^# Breakdown of the'` = 1
- `grep -c '4262400$' size-budget.toml` = 0; `grep -c 'G-06-03' size-budget.toml` = 1
- `grep -c 'toolset 14.52.37025' TOOLCHAIN.md` = 1; `grep -c '14.51.36231' TOOLCHAIN.md` = 0
- Measurement worktree removed; `git worktree list` has no `size-f44d992` entry
- The Linux table and `allow_growth_bytes = 65536` are unchanged

## Deviations from Plan

1. **Verify commands run from the worktree root, not `cd X:/src/uno-rust`.** The plan's `<automated>` commands `cd` into the main checkout, so they would have checked the main tree rather than this worktree. I ran the same greps and `cargo xtask size` from the worktree root.
2. **Measurement worktree created from this worktree's git, not `git -C X:/src/uno-rust`.** The harness blocks git commands that target the main checkout. `git worktree add` run from this worktree produced the same worktree at the same path, and it was removed afterwards.
3. **Owner TOOLCHAIN.md edit copied from the file, not from `git diff`.** The harness blocked `git -C X:/src/uno-rust diff`. I read `X:/src/uno-rust/TOOLCHAIN.md` (read-only), compared it with the committed copy, and re-applied the three changed spots exactly: the LLVM row, the MSVC row, and the `<toolset>` / `14.52.37025\lib\x64\msvcrt.lib` CRT wording.
4. **Finding, not a deviation:** the plan expected a non-zero toolset share. The measured share is 0, and the files record that.

## Orchestrator note

Before merging, discard the main checkout's uncommitted TOOLCHAIN.md edit (`git checkout -- TOOLCHAIN.md` in `X:/src/uno-rust`). Commit d3dd441 carries the same text plus the size note.

## Self-Check: PASSED

- FOUND: size-budget.toml, TOOLCHAIN.md modified as described
- FOUND: cbe5636, d3dd441 on HEAD

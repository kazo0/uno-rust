---
phase: quick-261220-m4w
plan: 01
subsystem: controls
tags: [rust, clippy, navigation-view, keyboard-accelerators, skia]
requires: []
provides:
  - Four Phase 8 lint fixes in uno-element and uno-host-headless
affects: [08]
tech-stack:
  added: []
  patterns: [Private tuple aliases, fixed-size RGBA chunks]
key-files:
  created: []
  modified:
    - crates/uno-element/src/navigation/navigation_view.rs
    - crates/uno-element/src/keyboard_accelerator_utility.rs
    - crates/uno-element/tests/text_block.rs
    - crates/uno-host-headless/tests/high_contrast_backplate.rs
key-decisions:
  - Keep the pane title alive while detached and collect all accelerators before dispatch.
requirements-completed: []
coverage:
  - id: D1
    description: Preserve pane title ownership and keyboard accelerator dispatch.
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test navigation_view --test keyboard_accelerators"
        status: pass
    human_judgment: false
  - id: D2
    description: Preserve text and backplate pixel assertions and clear the four diagnostics.
    verification:
      - kind: integration
        ref: "cargo test -p uno-element --test text_block default_foreground_change_rebakes_runs"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-host-headless --test high_contrast_backplate"
        status: pass
      - kind: other
        ref: "cargo clippy -p uno-element -p uno-host-headless --all-targets --no-deps -- -D warnings"
        status: pass
    human_judgment: false
actuals:
  tokens: 1156
  tasks: 2
  commits: 8
plan_head_before: dc42bef6d5dafc7b597720e84f15037999a821ce
plan_head_after: a47874869c799e76d022d57921482e916cf807f4
duration: 3min
completed: 2026-12-20
status: complete
---

# Phase quick-261220-m4w Plan 01: Phase 8 Clippy repairs

**All four diagnostics cleared and 92 focused tests passed.**

## Task commits

1. `1ea4113` retains the pane title through `_pane_title_element` and names the existing pre-dispatch tuple `AcceleratorCandidate`. The template lookup, collection order and dispatch loop are unchanged.
2. `a32e384` iterates complete RGBA pixels with `as_chunks::<4>()` and names the backplate helper's tuple `RenderResult`. Maximum-alpha selection, ARGB conversion and all assertions are unchanged.

The measured range includes six concurrent 08-56 commits. The token estimate covers only the four files in this plan.

## Verification

| Check | Result |
| --- | --- |
| NavigationView | 47 passed |
| Keyboard accelerators | 41 passed |
| TextBlock default foreground | 1 passed, 69 filtered out |
| High-contrast backplate | 3 passed |
| Clippy for all targets in both crates | Exit 0 with warnings denied |
| Scoped `git diff --check` | Passed |

Cargo separately reported the unused workspace dependency `uno-xamlc` at `Cargo.toml:62`. The manifest was outside this plan.

## Deviations from plan

The coordinator handled local commits because the GSD executor branch guard protects `main`. No changes to implementation scope or test expectations.

## Self-Check: PASSED

Verified all four files, this summary and both task commits in the current checkout.

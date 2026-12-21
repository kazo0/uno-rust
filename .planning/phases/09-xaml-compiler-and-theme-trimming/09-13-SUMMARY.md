---
phase: 09-xaml-compiler-and-theme-trimming
plan: "13"
subsystem: xamlc
tags: [rust, xaml, xbind, templates, phasing]
requires:
  - phase: "09-12"
    provides: Compiled binding accessors, transfer, links and BindableObject
provides:
  - Typed DataTemplate bindings driven by inherited DataContext or the ItemsRepeater Phaser
  - Sparse phase ordering, recycling, positioned diagnostics and three upstream ports
affects: [BIND-03, ItemsRepeater, ListViewBase]
actuals:
  tokens: 41155
  tasks: 3
  commits: 3
  plan_head_before: 7bc2e015f447347f39ce8aee5e3ab0892fbf4574
  plan_head_after: 155e7ccc640196b8ebf86c7ac83ec9c2250569e4
tech-stack:
  added: []
  patterns: [weak callback slots, element-owned components, sorted phase assignments]
key-files:
  created:
    - crates/uno-xamlc/src/bind/phase.rs
    - crates/uno-xamlc/tests/xbind_templates.rs
    - crates/uno-xamlc/tests/ported_xbind.rs
    - crates/uno-xamlc/tests/fixtures/xbind_templates/
    - crates/uno-xamlc/tests/generated/xbind_templates/
    - tracking/deviations/09-13-xbind-templates.md
  modified:
    - crates/uno-xamlc/src/bind/
    - crates/uno-xamlc/src/emit/
    - crates/uno-element/src/repeater/phaser.rs
    - crates/uno-element/src/repeater/item_template_wrapper.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-binding/src/default_value_converter.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - Each template instance owns a sorted assignment list with shared generated lifecycle code.
  - Release observers on pooling and destruction. Detach DataContext on phase zero.
  - Only a scanned string setter on a compiled UserControl can receive an unresolved literal.
requirements-completed: [BIND-03]
coverage:
  - id: D1
    description: Content changes, wrong types, API models, compiled classes and callback release
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test xbind_templates
        status: pass
    human_judgment: false
  - id: D2
    description: Sparse phases on 50 items, reuse, source changes, both list hosts and scope errors
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test xbind_templates
        status: pass
    human_judgment: false
  - id: D3
    description: TwoWay converter counts, six TextDecorations values and write-only UserControl
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test ported_xbind
        status: pass
    human_judgment: false
duration: 19 min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 13 - Typed DataTemplate bindings

**ContentPresenter-based hosts follow DataContext changes. ItemsRepeater runs phase zero at realization and drains later phases on the frame scheduler. All three remaining Phase 9 tracker rows now pass.**

## Task commits

1. `73de7f93` added metadata validation, generated weak target accessors and the ContentControl tracer. The initial XAML failed at the old page-only restriction. The tracer verifies A to B on the same visual, default selection on a wrong object and release of the callback slot.
2. `a04d79e1` added phase dispatch and diagnostics. The new fixtures first failed at the unsupported Phase directive. A 50-item repeater exercises phases 0, 1 and 3 with the latter two declared in reverse order. Tests cover inherited context during phasing, old observer removal, actual pool reuse, TwoWay and OneWay updates, and re-arming the handler. Both list views realize five containers each.
3. `155e7ccc` ported the three upstream tests, added API-model and x:Class item checks and retained the existing outside-template error contract. Verified all three upstream XAML files against uno@2644c82a6f after accounting for BOM, line endings and provenance comments. The programmatic binder row uses a compiled page with two MyDP resources.

## Integration and deviations

- The weak-key global component table retained the last component until a later lookup. The existing attachment API now stores it on the visual. The template wrapper also releases listeners when parking an element. The compiler shares one generated component implementation across recipes, each with its own weak targets and typed functions.
- The pinned WinUI generator detaches DataContext handling in phase zero. ContentPresenter, ListView and GridView apply all phases on context changes until container scheduling is available. Recycling clears stale values while waiting for later phases. Native struct items are diagnosed. ControlTemplate property and event bindings remain rejected.
- The converter port checks both direction counts. The decorations port uses ExternalObjectReference around the generated component, widens u32 to I64 and passes the enum through Value. Its initial failure exposed missing integral enum conversion. The binding converter now checks declared members. The write-only page uses the scanned setter, merges the Fluent dictionary and searches from the page using Uno's visual FindName algorithm. See `tracking/deviations/09-13-xbind-templates.md` for source references and limitations.

## Verification

- Locked build passed for uno-xamlc, uno-element, uno-binding and xtask. In the worktree target, compiler-tests.log contains 197 passing tests including 12 template and three upstream tests. binding-tests.log contains 114, element-tests.log contains 187 across items_repeater, items_repeater_scroll, selectors and content_controls, and xtask-tests.log contains 79. Total 577 passed, zero failed or ignored.
- XAML generation and drift check, strict all-target uno-xamlc Clippy, stub-gate and core-purity passed. WebAssembly-profile generation and check in target/09-13-wasm passed. All nine Rust files matched desktop byte for byte. No WebAssembly runtime or browser was exercised.
- The tracker initially caught Windows encoding in the deviation note. Corrected to UTF-8. Port-status --check passed with phases 1 through 8 closed, using the parent merged-09-12-tests.log plus the fresh compiler log in target/combined.log. The ported_xbind row reports 83/83 passing across the three cited inventories. The parent owns the full workspace gate.

## Self-Check: PASSED

All three implementation commits descend from the requested base. The implementation diff spans 43 files, with 164,619 characters divided by four for the token estimate. No dependency, threshold, guard, source clone, unrelated inventory or shared planning state changed. The three scoped inventories have no remaining awaiting:phase9 entries. The implementation diff passed git diff --check.

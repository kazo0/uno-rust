---
phase: 09-xaml-compiler-and-theme-trimming
plan: "08"
subsystem: xaml
tags: [rust, xaml, repeater, binding, layout]
requires:
  - phase: "09-01"
    provides: Shared front end and runtime template replay
provides:
  - Headless XamlReader and ItemsRepeater regression harness
  - Dispositions for all 53 Repeater tests previously awaiting Phase 9
  - Reuse of the made anchor when FlowLayout forces realization
affects: [09-07, uno-xaml, uno-element]
actuals:
  tokens: 25825
  tasks: 3
  commits: 4
plan_head_before: 27df3a61441d2e90d1e011cd94a83f62d0654ee8
plan_head_after: 794801d9755d2145d80e9796aed2977fcd25bfbf
tech-stack:
  added: []
  patterns: [DispatcherQueue and ContentRoot, XamlReader template replay, BindableObject]
key-files:
  created:
    - crates/uno-xaml/tests/repeater_templates.rs
    - tracking/deviations/09-08-repeater-xaml-harness.md
  modified:
    - crates/uno-element/src/repeater/view_manager.rs
    - crates/uno-element/src/repeater/viewport_manager_with_platform_features.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Repeater/
key-decisions:
  - "Use the existing headless dispatcher dependencies and a presenter template for ScrollViewer."
  - "Keep the regular reset read-count difference separate from passing upstream ports."
requirements-completed: [XAML-06]
coverage:
  - id: D1
    description: Runtime DataTemplates in the repeater, including binding, recycling and layout
    requirement: XAML-06
    verification:
      - kind: integration
        ref: cargo test -p uno-xaml --test repeater_templates
        status: pass
    human_judgment: false
  - id: D2
    description: Dispositions checked against pinned Uno sources and passing tests
    requirement: XAML-06
    verification:
      - kind: integration
        ref: cargo xtask port-status --check --test-log target/combined.log
        status: pass
    human_judgment: false
duration: 34min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 08 — Repeater templates through XamlReader

**The loader now drives 46 upstream Repeater tests and one additional regression test. All 53 assigned tracker rows have explicit dispositions.**

## Task commits

1. `9b4d793` built the headless dispatcher and ported ValidateBindingAndTemplateSelection. It checks the ten realized TextBlocks, their text and the data contexts of the bound items.
2. `1903bc2` added factory, selector, recycle-pool, view-manager, nested scrolling and binding cases. The CLR Items holder uses an external reference over `Rc<dyn BindableObject>` and an inherited Items path across unload and reload.
3. `af89e24` restored WinUI's made-anchor lookup. `794801d` added flow, stack, uniform grid and collection changes, including the regression that exposed the duplicate realization.

## Dispositions

| Upstream suite | Assigned | Ported | N/A | Awaiting v2 |
| --- | ---: | ---: | ---: | ---: |
| ItemTemplateTests | 11 | 10 | 1 | 0 |
| ViewManagerTests | 6 | 3 | 3 | 0 |
| RecyclePoolTests | 1 | 1 | 0 | 0 |
| RepeaterTests | 3 | 3 | 0 | 0 |
| Given_ItemsRepeater | 3 | 3 | 0 | 0 |
| FlowLayoutTests | 15 | 13 | 1 | 1 |
| FlowLayoutCollectionChangeTests | 13 | 12 | 1 | 0 |
| LayoutTests | 1 | 1 | 0 | 0 |
| **Total** | **53** | **46** | **6** | **1** |

The Items holder is included in the 53. No Repeater row remains on `awaiting:phase9` or an `awaiting:09-NN` token. The seven exceptions and their pinned evidence are in `tracking/deviations/09-08-repeater-xaml-harness.md`. The missing public LayoutPanel is grouped under v2 CTRL-05. The roadmap does not list it separately.

## Verification

- `cargo test -p uno-xaml --test repeater_templates` passed 47 of 47. The test list also reported 47. The existing template suite passed 8 and the whitespace suite passed 3.
- `cargo test -p uno-element --test items_repeater --test items_repeater_scroll --test repeater_layouts --test lined_flow_layout --no-fail-fast` passed all 179 tests.
- `cargo xtask port-status --check --test-log target/combined.log` and `cargo xtask stub-gate` passed. The log combines the existing workspace test run with fresh whitespace and Repeater results. The first check used an older log missing the three whitespace tests. All three passed locally and the corrected log passed. The final tracker reported 121/121 passing across all 147 inventoried tests. The parent owns the fresh full-workspace run.
- The test file passed rustfmt and the diff passed whitespace checks. `cargo clippy -p uno-xaml --all-targets --no-deps -- -D warnings` passed. Including dependencies failed on pre-existing type-complexity diagnostics in `crates/uno-styling/src/framework_theming.rs` at lines 490 and 595. No lint settings changed.
- Full `port-status --capture` stopped on the unrelated missing `src/dxaml/xcp/dxaml/lib/PropertyPathListener.cpp` at the WinUI pin. Running the same capture implementation against an isolated copy of the harness and eight inventories matched all eight blob IDs and all 53 assigned rows. It omits four previously ported ViewManager methods with trailing comments on their TestMethod attributes. The source and existing Rust tests contain those methods, so their rows were preserved.

## Deviations and issues

- **Rule 1 — duplicate anchor.** ValidateMakeAnchor measured 80 recycles for 79 realized items. The missing lookup in ViewManager recreated index 900 on ForceCreate. The small runtime fix follows `winui@14364e6c src/controls/dev/Repeater/ViewManager.cpp:26–66` and removes a matching anchor from the pinned pool. The test now also checks object identity.
- A regular reset performed three data reads where the upstream test expects four. The separate regression checks the cold and warm counts and each realized value. The upstream row remains explicitly unported. The disabled vertical cache test also produced no preparation event with the headless pump.
- The fontless headless host supplies minimum text and button dimensions where needed. No external packages, lockfile changes, thresholds or shared planning updates were introduced. No browser or WASM run was performed for this headless Rust suite.

## Self-Check: PASSED

Verified the harness, deviation note, all four implementation commits and the absence of Phase 9 tokens in the Repeater inventories.

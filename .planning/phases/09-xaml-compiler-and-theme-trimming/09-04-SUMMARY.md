---
phase: 09-xaml-compiler-and-theme-trimming
plan: "04"
subsystem: xaml
tags: [rust, xaml, events, templates]
requires:
  - phase: "09-10"
    provides: Compiled bindings, resource scopes, package URIs and component activation
provides:
  - Positioned signature checks for code-behind methods
  - Routed event wiring on compiled pages, UserControls and their template instances
  - Five passing upstream event and visual state cases
affects: [09-05, 09-11]
actuals:
  tokens: 31863
  tasks: 2
  commits: 2
plan_head_before: c51f63a41e497a7421bfab799a499c67bc9e92a0
plan_head_after: 9d61c05adb465bd73ff4007f16b9e5f484187a78
tech-stack:
  added: []
  patterns: [TemplateFactory::with_context, Rc::new_cyclic, Weak, ReleaseFn]
key-files:
  created:
    - crates/uno-xamlc/src/code_behind.rs
    - crates/uno-xamlc/src/emit/events.rs
    - crates/uno-xamlc/tests/events.rs
    - crates/uno-xamlc/tests/ported_events.rs
    - crates/uno-xamlc/tests/fixtures/events/
    - crates/uno-xamlc/tests/generated/events/
  modified:
    - crates/uno-element/src/lib.rs
    - crates/uno-xamlc/src/lib.rs
    - crates/uno-xamlc/src/main.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/emit/page.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/src/emit/templates.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - "Resolve inherited events through the metadata base chain and map XAML handler names to validated Rust identifiers."
  - "Pass the weak definition owner through lazy resources and nested template contexts."
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: Inspect code-behind signatures, dispatch a click to the expected sender and release slots after teardown.
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test events"
        status: pass
    human_judgment: false
  - id: D2
    description: Verify template ownership, Loaded and Checked notifications and the repeated visual state transition.
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test ported_events"
        status: pass
    human_judgment: false
duration: 16min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 04 — Compiled event handlers

**All five upstream cases pass on compiled components, including a template displayed by another page and three successive color transitions triggered by button clicks.**

## Task commits

- `6d57cf1` adds `Job::code_behind_dir`, the CLI flag, the restricted scanner, inherited event lookup, page connections, and the automation Invoke tracer. The code-behind directory mirrors the XAML package path with a trailing .rs extension. The app includes the impls in a scope visible to generated code. The fixtures use path modules and crate-visible methods. Existing test jobs opt out with None.
- `9d61c05a` adds template and lazy-entry owner propagation, the five upstream tests and a UserControl lifetime test. All six copied XAML files match uno@2644c82a6f byte for byte before their trailing provenance. The four Given_FrameworkElement_Event cases and the single transition case changed to ported.

## Integration notes and deviations

- The scanner skips balanced function bodies and records methods from direct inherent impls. Unsupported component items and malformed groups report Rust positions. A missing method or wrong event signature reports the XAML attribute position. No macros or app code run during scanning. Field scanning remains with 09-05.
- The generated code passes a one-based integer slot through the callback ABI. The table stores weak components, releases its borrow before invoking app code and clears registration slots on release. The click tracer clears Page.Frame before dropping the frame to break the existing navigation back-reference. The UserControl case checks typed SizeChanged arguments, dead-owner dispatch, template reuse after teardown and slot release. No stored handler closures, pointer dereferences or unsafe blocks appear in the generated event modules.
- The lazy entry helper now carries the defining owner so a template can be retrieved from a second page's resources. Regeneration updated the shared resource helpers for the markup and template jobs. The existing markup and URI suites pass.
- The transition exposed two name resolution gaps. Inline UserControl content now registers names in its runtime scope as well as the declaring component. Nonvisual storyboards receive a parent link to the component for TargetName lookup. A one-line re-export of Storyboard in uno-element lets generated code use the existing animation dependency without changing the compiler manifest or lockfile. The test initializes Green as in the upstream constructor, invokes each button through automation and advances the frame clock by one second per transition.
- The executor branch guard required an agent branch. The worktree uses `agent-09-04-events` at the requested base. Shared planning state, thresholds, and dependencies are unchanged.

## Verification

- The locked compiler build passed. All 64 uno-xamlc tests and 38 uno-element visual_state_manager tests passed with zero ignored. Both five-test event binaries passed separately. Native runs used the assigned Skia DLL. The WebAssembly CLI check matched the checked-in events output. Workspace integration and browser execution remain with the parent.
- `cargo xtask xaml-gen`, `cargo xtask xaml-check`, strict all-target Clippy for uno-xamlc, stub-gate, core-purity, formatting of hand-written compiler and fixture sources, and whitespace checks passed.
- Ran `cargo xtask port-status --capture` in a disposable workspace under `target/09-04-capture` with just the new test header in its scan set. Verified the pinned blobs, paths and names before applying only the five selected rows. All other dispositions and the ViewManager inventory are untouched.
- `cargo xtask port-status --check --test-log target/plan-09-04-combined.log` passed. This combined the parent's `X:/src/uno-rust/target/merged-09-10-combined.log` with fresh local `target/plan-09-04-local.log` and `target/plan-09-04-vsm.log`. The two inventories report 14 of 14 ported tests passing across 20 rows.

## Self-Check: PASSED

Verified both implementation commits, all 46 changed files, the guard patterns and the five-row tracker diff. The implementation diff measured 127,451 characters. No tracked file was deleted.

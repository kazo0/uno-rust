---
phase: 09-xaml-compiler-and-theme-trimming
plan: "14"
subsystem: xaml
tags: [rust, xaml, compiler, namescope, skia]
requires:
  - phase: "09-02"
    provides: Compiled component activation and named fields
  - phase: "09-03"
    provides: Generated DataTemplate factories and template namescopes
provides:
  - Seven passing upstream tests using eight pinned XAML files
  - Generator and drift checks for compiled Border, Canvas and NameScope pages
  - Public and Private field modifier support for named roots and children
affects: [09-07]
actuals:
  tokens: 23570
  tasks: 2
  commits: 3
plan_head_before: ddaba54f6405490bcf4c31554a0f43097e734ec7
plan_head_after: 4f2144913d7d22dc407d2c5e895628bc12a3b526
tech-stack:
  added: []
  patterns: [Generated component fields, headless Skia screenshots, template lookup during Loaded]
key-files:
  created:
    - crates/uno-xamlc/tests/ported_pages.rs
    - crates/uno-xamlc/tests/fixtures/ported/
    - crates/uno-xamlc/tests/generated/ported/mod.rs
  modified:
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/tests/emit_pages.rs
    - tools/xtask/src/xaml_gen.rs
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas_Measurement.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json
key-decisions:
  - "Use one field visibility mapping in directive validation and both emission paths."
  - "Resolve the nested template instance from its presenter's template scope during the outer control's Loaded event."
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: Three Border and two Canvas cases sample the compiled controls at the upstream coordinates.
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test ported_pages"
        status: pass
    human_judgment: false
  - id: D2
    description: Direct and templated nested controls resolve inner and outer names to the generated instances.
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test ported_pages when_name_scope"
        status: pass
    human_judgment: false
duration: 21min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 14 — Compiled upstream pages

**Seven upstream tests now exercise generated fields on live pages. All seven assigned tracker rows are ported, including the upstream-ignored DataTemplate case.**

## Task commits

- `8d4063b` fixed the prerequisite field visibility mapping. The regression test first reproduced the compiler error on `Public`, then passed for both supported casings of public and private on roots and children. Invalid values still fail.
- `e32d0bd` added the generator job and the Border thickness test. Five thickness configurations produced the expected exact colors at all 25 sampled targets. The tracer checks passed before and after commit.
- `4f21449` added the remaining pages, six tests and tracker dispositions. The ScrollViewer page uses the existing Fluent theme to realize its content. Canvas accessors read the generated fields. The NameScope tests walk parents through the runtime scope API and check object identity and the final Name value. The template case reads the realized control in the actual Loaded handler.

## Verification

- `cargo build -p uno-xamlc --locked` and `cargo test -p uno-xamlc --locked` passed. All 39 tests passed across 18 page and CLI tests, eight IR tests, seven ported cases and six template tests. The focused ported suite also passed independently.
- `cargo xtask xaml-gen` and `cargo xtask xaml-check` passed. The CLI's WebAssembly profile matched the same generated directory. Native Skia exercised the pixel tests. Browser execution and the full integration suite belong to the parent.
- `cargo clippy -p uno-xamlc --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask core-purity` and rustfmt checks on the hand-written Rust files passed.
- `cargo xtask port-status --check --test-log target/ported-aggregate.log` passed with the parent's completed workspace log for the base commit and the local seven-test log. The three cited inventories have 32 passing ported rows out of 38 total. No assigned Phase 9 rows remain.
- Compared all eight fixture bodies byte for byte with Uno at `2644c82a6f` after removing only the provenance comments. All matched. The three inventory blob IDs match the pin and exactly seven dispositions changed.

## Deviations and gaps

- The parent authorized the separate prerequisite compiler fix after the first pinned page failed at `x:FieldModifier="Public"`. No upstream markup, assertions or thresholds were changed.
- Global `cargo xtask port-status --capture` failed on an existing WinUI reference in `crates/uno-anim/src/key_frame_collection.rs` whose path includes `(RepackageValue_String)`. Ran the same capture module against the three cited inventories under the ignored target directory. It confirmed the seven tests and found one unrelated additional method, `When_Border_CornerRadius_HitTesting`. Left that inventory expansion for separate triage.
- `git diff --check` reports the original two tabs on line 16 of `When_NameScope_Inner.xaml`. Preserved the pinned whitespace as required. The check passed outside the verbatim fixtures.

## Self-Check: PASSED

Verified all 25 implementation files and the three commits. The implementation diff contains 94,279 characters. No tracked files were deleted. Shared planning state and lockfiles were left untouched.

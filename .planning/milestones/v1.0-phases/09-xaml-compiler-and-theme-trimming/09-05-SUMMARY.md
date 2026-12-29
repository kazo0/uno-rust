---
phase: 09-xaml-compiler-and-theme-trimming
plan: "05"
subsystem: xamlc
tags: [rust, xaml, xbind, parser, compiler]
requires:
  - phase: "09-09"
    provides: Compiled resources and attached app property metadata
  - phase: "09-04"
    provides: Component method scanner and activation
provides:
  - Bounded path and binding option parser with byte offsets
  - Typed code-behind accessors and OneTime page and UserControl assignments
  - Positioned XAML diagnostics and 24 ported Uno parser tests
affects: ["09-12", "09-13"]
actuals:
  tokens: 27526
  tasks: 2
  commits: 2
  plan_head_before: 2a4bd7d938321ee4246d057ab0ab645a431a2413
  plan_head_after: 928b021fe66bb734c64c0ce701cf2ddac546f517
tech-stack:
  added: []
  patterns: [recursive descent, metadata lookup, owned field snapshots]
key-files:
  created:
    - crates/uno-xamlc/src/bind/
    - crates/uno-xamlc/tests/xbind.rs
    - crates/uno-xamlc/tests/xbind_parser.rs
    - crates/uno-xamlc/tests/fixtures/xbind/
    - crates/uno-xamlc/tests/generated/xbind/
    - tracking/upstream-tests/uno/src/SourceGenerators/Uno.UI.SourceGenerators.Tests/Given_XBindParser.cs.json
    - tracking/upstream-tests/uno/src/SourceGenerators/Uno.UI.SourceGenerators.Tests/Given_xBindPathParser.cs.json
  modified:
    - crates/uno-xamlc/src/lib.rs
    - crates/uno-xamlc/src/code_behind.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/emit/events.rs
    - crates/uno-xamlc/src/emit/page.rs
    - crates/uno-xamlc/src/emit/object.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - Resolve queued bindings after collecting all named elements, including later siblings.
  - Keep the user-defined code struct and public helper types visible at the crate root.
  - Accept a typed collection getter for indexing without adding collection fields to the bindable field set.
requirements-completed: [BIND-03]
coverage:
  - id: D1
    description: Navigate a generated page and verify OneTime values, accessor snapshots and XAML diagnostics
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test xbind
        status: pass
  - id: D2
    description: Exercise both pinned parser inventories and nesting limits
    requirement: BIND-03
    verification:
      - kind: integration
        ref: cargo test -p uno-xamlc --test xbind_parser
        status: pass
status: complete
duration: 18 min
completed: 2026-12-20
---

# Phase 09 Plan 05 — OneTime compiled bindings

**A generated page displays the initial title on navigation and keeps it after the setter runs. The compiler locates the unknown member in the bad fixture at line 4, column 30.**

## Task commits

1. `de55adf4` adds parsing, field scanning and accessors, the first OneTime assignment and navigation tracer. The job accepts a single file so its adjacent negative XAML is only compiled by the diagnostic test.
2. `928b021f` completes path checks, tests typed assignments and ports the parser inventories. Before the validator extension, the expanded fixture failed on the forward reference to Box.Text at line 6, column 53. The live test now reads the later TextBox, a nested field, a typed collection getter, a child collection and a resource dictionary. It checks casts, attached properties, escaped function arguments and a converter with parameter and language.

## Integration and limits

- Generated components hold a RefCell of the default-constructed ClassCode type. The app includes or re-exports that type and named helper structs at the crate root. Public fields have owned getters and setters. Helper snapshots copy the supported public fields, so nested structs need no Clone implementation. The restricted scanner reads direct declarations and inherent signatures without executing Rust or expanding macros.
- The fixture supplies Items through get_items returning Vec<Model>. This preserves the specified field types. Metadata indexers also handle supported API collections and string keys on resource dictionaries. Dynamic property and type references use registered names. The compiler maps byte offsets to original XAML positions, including attribute whitespace, line breaks and XML character references.
- OneTime assignments run after initialize_component. Missing intermediate objects, failed runtime downcasts and out-of-range indexes leave the target unchanged. Method calls and static-resource converters run once. Tracking, write-back, full fallback and trigger behavior, event binding and bound Load remain with 09-12. Templates belong to 09-13. BIND-03 is complete only for this plan's portion.
- WinUI grammar and compiler rules were read at 14364e6c. The 23 expression methods and the single document rewrite method at uno@2644c82a6f are all ported. The latter exercises all 18 data rows at the path and option boundaries. Rust consumes parsed steps directly and has no C# document encoding stage.
- Only the two assigned inventories were imported from a disposable capture under target/09-05-capture. Pinned paths, test names and blob IDs matched git show and rev-parse. The blobs are 376561a4242ca9b265269338bd5320f5389b279e and b12f2c89b7897451129c3c78e935926d4f919634 respectively. Only dispositions changed after capture.

## Verification

- Locked build passed for uno-xamlc and xtask. The compiler passed 169 tests, including 8 xbind and 26 xbind_parser. xtask passed 79. Zero failures or ignored tests. The two focused binaries also passed separately.
- xaml-gen, xaml-check, stub-gate, core-purity and strict all-target Clippy passed. The tracker reported 24/24 ported and passing with zero violations using target/combined.log, combining the parent's merged-09-09-tests.log and fresh target/compiler-tests.log. An initial tracker run missed assertions in a shared helper. Each invocation test now asserts the method name directly and the helper verifies the receiver and argument steps.
- WebAssembly profile generation and check passed in target/09-05-wasm. Comparing against the desktop job first reported coverage drift. Byte comparison confirmed that only the manifest profile differs. No browser or WebAssembly runtime ran. The parent owns workspace integration.
- git diff --check passed. Handwritten Rust passed rustfmt except the existing duplicate-module insertion wrapping in emit/mod.rs. Its formatting difference matches the base exactly. The pinned 09-09 fixture and its trailing space are untouched.

## Self-Check: PASSED

Both implementation commits are local ancestors of this summary. All 24 implementation paths exist. The token figure estimates the 110,105-character implementation diff at four characters per token. No dependencies, gates, thresholds, shared state, unrelated inventories or reference checkouts changed.

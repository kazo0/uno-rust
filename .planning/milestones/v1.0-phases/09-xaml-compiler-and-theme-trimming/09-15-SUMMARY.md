---
phase: 09-xaml-compiler-and-theme-trimming
plan: "15"
subsystem: catalog
tags: [rust, xamlc, fluent, reachability, size]
requires:
  - phase: "09-06"
    provides: By-use selection and ordered compiled theme installation
  - phase: "08-62"
    provides: Page-owned live dialog header and host interaction coverage
provides:
  - Generated catalog pages under the original Frame type names
  - Optional by-use and whole-theme builds with loader behavior retained by default
  - Dist linker-map measurements and a cross-target record check
affects: ["09-07"]
actuals:
  tokens: 53650
  tasks: 3
  commits: 4
  plan_head_before: 2cf7579b486704717b3b62f5d0c52c7700d9e499
  plan_head_after: 74db0633a407f41125a2762be612f22c0474ffa3
tech-stack:
  added: []
  patterns: [generated Page activation, explicit Rust type seeds, linker-map attribution]
key-files:
  created:
    - apps/catalog/src/generated/mod.rs
    - apps/catalog/src/generated/theme.rs
    - apps/catalog/xamlc-rust-types.json
    - apps/catalog/tests/compiled_reachability.rs
    - crates/uno-xamlc/tests/catalog_regressions.rs
    - crates/uno-xamlc/tests/size_report.rs
    - tools/xtask/src/size_report.rs
    - baseline/theme-size-09.json
  modified:
    - apps/catalog/Cargo.toml
    - apps/catalog/src/pages.rs
    - apps/catalog/src/shell.rs
    - crates/uno-xaml/src/lib.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/theme/graph.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - Keep the shell's existing application resource merge and initialize generated components only during activation.
  - Supply the Rust-created FlipViewItem and follow the HyperlinkButton runtime resource dependency.
  - Use cargo rustc to pass the linker map argument only to the catalog binary.
requirements-completed: [XAML-05]
coverage:
  - id: D-08
    description: All 11 pages in three themes including runtime containers and the underline directive
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test --locked -p catalog --features compiled --test compiled_reachability", status: pass}
    human_judgment: false
  - id: D-09
    description: Ordered whole-theme builder identity and full reachability
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test --locked -p catalog --features whole-theme --test compiled_reachability", status: pass}
    human_judgment: false
  - id: D-10
    description: Both dist links, measured sections, corpus scans, inequality and unit list check
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo run --locked -p xtask -- size-report --check", status: pass}
    human_judgment: false
  - id: D-11
    description: Real Frame navigation and live dialog interaction in both builds
    requirement: XAML-05
    verification:
      - {kind: integration, ref: "cargo test --locked -p catalog --test catalog_pages", status: pass}
      - {kind: integration, ref: "cargo test --locked -p catalog --features compiled", status: pass}
    human_judgment: false
duration: 27min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 15 — Compiled catalog and internal size evidence

All 11 catalog pages compile without opt-outs. The shell navigates to the same registered types in both builds. The by-use catalog selects 58 of the 112 Fluent units.

## Task commits and failure evidence

1. `eeb4279d` added the naming input, CLI, job, generated pages and feature switch. The precondition passed all 20 loader page tests. The original catalog rejected the compiled feature and the compiler rejected the new flag. Tests now compare in-memory output with an activated fixture, check positioned naming errors and exercise the CLI. The default remains `{Stem}Page`. An explicit x:Class wins.
2. `ce9779a5` added header ownership and whole-catalog coverage. The new header test first failed with missing page resources. The by-use tree walk failed on Lists because FlipView creates FlipViewItem in Rust. Adding that control to the explicit type input restored its implicit style. Every live Control with a default style must resolve a Style. Generated Page subclasses host their own UserControl content. CommandBar's internal ItemsControl has no default style even with all builders, so the test verifies its template owner and supplied ItemsPanel.
3. `a7fdb237` fixed a second Task 2 failure. The full compiled catalog showed an underline in Light, Enum(1) instead of Enum(0). HyperlinkButton reads HyperlinkUnderlineVisible from code, outside its template. The style graph now follows that key to the Hyperlink unit. See winui@14364e6c HyperLinkButton_Partial.cpp line 207 and uno@2644c82a6f HyperlinkButton.mux.cs line 149. The unchanged Light and HighContrast test and a direct dictionary regression passed.
4. `74db0633` added the report and tests. The record test failed on the missing file and the old xtask rejected the subcommand. A deliberate replacement of the first recorded by-use path made the real check exit 3 with a unit mismatch. Restoring the exact bytes returned it to green.

## Deviations from plan

- Theme installation actually lives in shell.rs. A small feature switch there preserves the existing merge. The generated module lives inside pages.rs so the binary and tests that include it by path use the same registry. Loader-only embedding is gated at the include site.
- Lists exposed an unresolved uno_binding import during compilation. With the parent's agreement, uno-xaml mirrors its existing doc-hidden animation re-export for bindings. Application jobs import the runtime when needed. No dependency, lockfile or existing generated fixture changed. Existing Job literals received the new optional field.
- The actual Rust input includes FlipViewItem alongside NavigationView, NavigationViewItem and Frame. No unsupported syntax or change to the construct matrix was needed.
- The report uses locked cargo rustc with separate dist target directories beneath CARGO_TARGET_DIR or target. Only the final link receives the map option. Generation and checking use different map filenames to exercise both links independently.

## Internal measurements

Windows x64 MSVC, rustc 1.100.1, dist. These are internal executable measurements. No comparison with the Phase 1 baseline or published claim was made.

| Build | Units | Executable bytes | Attributed read-only bytes | Attributed code bytes | Unattributed read-only bytes | Corpus marker |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| By-use | 58 | 10,704,384 | 227,768 | 2,214,884 | 4,597,592 | absent |
| Whole | 112 | 11,198,976 | 281,400 | 2,599,153 | 4,643,800 | absent |

LINK spans extend to the next symbol or subsection end and can include padding. A separate calculation from the generated UTF-8 payloads and offset arrays matched every measured data row. Ten whole-only builders have no emitted literals. Both marker fragments were checked against the corpus, the merged XAML and the catalog sources. This is a targeted leak check. GNU ld and lld were covered with map fixtures. Only MSVC ran the full dist gate here.

## Verification and 09-07 handoff

- Locked builds passed for the loader, compiled and whole-theme catalog, uno-xaml, uno-xamlc and xtask. Strict all-target Clippy passed for these crates and all three catalog modes.
- Final locked runs passed 217 compiler tests, 216 XAML runtime tests, 55 compiled catalog tests, 20 loader page tests, 4 whole-theme reachability tests and 5 size-report tests. All three dialog cases passed on both paths. The compiled suite includes the Win32 and golden candidate tests. No fresh tests were ignored.
- Generation, xaml-check, xaml-strict, stub-gate, core-purity, size-report and size-report --check passed. Port status passed with phases 1 through 8 closed using merged-s6a-tests.log plus fresh tests.
- For 09-07 use the same goldens_catalog binary with and without `--features compiled`. It still writes the same candidate directory today. Separate the outputs before comparing them. Whole-theme is for the size and reachability comparison. Run `cargo xtask size-report --check` on both CI hosts. The target-specific byte counts can differ.
- The parent owns full workspace validation. No CI, tracker, shared state, reference image, policy, threshold, mask, focus test or editor change was made. The compiled-versus-loader image comparison and Phase 9 closure belong to 09-07.

## Self-Check: PASSED

All four implementation commits descend from the assigned base. The 47 implementation paths exist, the diff measured 214,600 characters and git diff --check passed.

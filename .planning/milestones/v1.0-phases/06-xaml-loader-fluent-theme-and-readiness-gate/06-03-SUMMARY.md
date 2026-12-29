---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 03
subsystem: xaml
tags: [xaml, conditional-xaml, mc-ignorable, api-contract, platform-profile]

requires:
  - phase: 06-01
    provides: uno-xaml scanner/parser/IR, NamespaceDecl, ParseOptions, type_registry
provides:
  - namespace::PlatformProfile { SkiaDesktop, WebAssembly } with current() and Uno include/exclude prefix lists
  - namespace::UNIVERSAL_API_CONTRACT_LEVEL (14, Uno ApiInformation table)
  - namespace::{crack_conditional_xmlns, evaluate_conditional_predicate, Predicate, ConditionalScope, Inclusion}
  - ParseOptions::profile
  - XamlParseError::new(file, pos, message)
  - keep/skip decided in parser.rs before any type or property resolution
affects: [06-04, 06-05, 06-07, 06-09, phase-10-wasm]

actuals:
  tokens: 11178
  tasks: 3
  commits: 4
plan_head_before: 7dc06bcaf10006cd68380ad381b7094d3a73c359
plan_head_after: ed22f999a1c6c874b7b897814d309c462799cad6

tech-stack:
  added: []
  patterns:
    - "Precedence: Uno platform prefixes > conditional namespace predicate > root mc:Ignorable (only for namespaces XAML does not resolve) > unknown report"
    - "Conditional predicates evaluated once per document (HashMap in ConditionalScope), at the declaring element, so a malformed predicate fails at its xmlns even if unused"
    - "A skipped element sets a depth counter; every token in its subtree is dropped"

key-files:
  created:
    - crates/uno-xaml/tests/conditional.rs
    - tracking/deviations/06-03-xaml-conditional-contract-level.md
  modified:
    - crates/uno-xaml/src/namespace.rs
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/src/error.rs
    - crates/uno-xaml/src/context.rs

key-decisions:
  - "UniversalApiContract level is 14, not the plan's assumed 12: Uno's ApiInformation.shared.cs at the pin returns majorVersion <= 14, and Uno's XAML generator compiles that file in. The FluentTheme corpus uses only levels 4 to 12, so the kept branches are the same (RESEARCH A3 asked for this check)"
  - "Uno's platform prefix lists are ported per profile (SkiaDesktop keeps desktop/not_win/not_wasm..., skips win/wasm/not_desktop...; WebAssembly swaps desktop and wasm). A force-included non-using prefix resolves in the presentation namespace, so not_win:Margin is FrameworkElement.Margin"
  - "WinUI's IsPropertyPresent/IsPropertyNotPresent are supported (Uno's generator leaves them TODO), answered from the API model"
  - "A prefixed attribute whose namespace is presentation (contract7Present:Margin, not_win:Margin) is now a plain member of the element, as in WinUI conditional XAML; before, only unprefixed attributes were"
  - "Unknown predicate, malformed predicate, wrong argument count or non-numeric version is a positioned XamlParseError (WinUI E_FAIL/E_INVALIDARG), not Uno's keep-the-namespace fallback"

requirements-completed: [XAML-03]

coverage:
  - id: D1
    description: "Tracer: a contract-7 element is kept and typed, a contract-15 element and its subtree are absent, and a win: mc:Ignorable attribute produces no Unknown"
    requirement: XAML-03
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/conditional.rs#tracer_*"
        status: pass
    human_judgment: false
  - id: D2
    description: "All predicate forms, precedence (conditional > ignorable), root ignorable covering descendants with a redeclared prefix shadowing it, nested skips, no type resolution in skipped namespaces, positioned errors"
    requirement: XAML-03
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/conditional.rs#is_type_*, is_property_*, contract_*, ignorable_*, nested_skip_*, unknown_predicate_*"
        status: pass
    human_judgment: false
  - id: D3
    description: "FluentTheme contract/revealBrush prefixes and Uno.Themes win/not_win/wasm/desktop fixtures under SkiaDesktop and WebAssembly"
    requirement: XAML-03
    verification:
      - kind: unit
        ref: "crates/uno-xaml/tests/conditional.rs#fluent_*, uno_themes_*"
        status: pass
    human_judgment: false

duration: 55min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 03: Conditional XAML Summary

**`mc:Ignorable`, the six WinUI conditional predicates and Uno's platform prefixes now decide keep or skip for each element and attribute during parsing. Skipped subtrees never reach type resolution. The contract answers come from Uno's `ApiInformation` table (UniversalApiContract 14).**

## Performance

- **Duration:** about 55 min
- **Completed:** 2026-12-18
- **Tasks:** 3
- **Files:** 2 created, 4 modified

## Accomplishments

- `namespace.rs`:
  - `PlatformProfile` with `current()` (SkiaDesktop) and Uno's include/exclude prefix lists.
  - All six `XamlPredicateService` predicates, parsed `Name(arg,...)` as WinUI does.
  - Uno's contract table.
  - A per-document `ConditionalScope`, which holds the root's ignored URIs and caches predicate results.
  - `decide(prefix, uri) -> Inclusion::{Keep(uri), Skip}`.
- `parser.rs`:
  - Reads the root's `mc:Ignorable` before anything else and evaluates every conditional `xmlns` at its declaring element.
  - Decides each element and attribute before `type_registry` is called.
  - A skipped element drops its whole subtree through a depth counter.
  - `mc:Ignorable` on the root is consumed and is not reported as unknown.
- `ParseOptions::profile` (default `PlatformProfile::current()`) lets tests and Phase 10 select WebAssembly.
- `tests/conditional.rs` has 16 tests: tracer, predicates, precedence, nested skips, errors, FluentTheme and Uno.Themes fixtures on both profiles.

## Task Commits

1. **Task 1 (tracer):** `6af8dc6` `feat(xaml): conditional namespaces and mc:Ignorable resolved before type resolution (XAML-03)`. Tracer gate: verify re-run passed (auto mode).
2. **Task 2 (TDD):**
   - RED `57f871c` `test(06-03): add failing tests for conditional predicates, ignorable precedence and nested skips`
   - GREEN `fdc70e3` `feat(xaml): complete conditional-XAML predicates and precedence (XAML-03)`
3. **Task 3:** `ed22f99` `test(xaml): corpus-shaped conditional fixtures and contract-level deviation (XAML-03)`

## TDD Gate Compliance

- **RED (`57f871c`):** 12 tests, 5 failed.
  - `is_type_present_*`, `is_property_present_*`, `contract_levels_*` and `nested_skip_never_resolves_*` panicked because `IsTypePresent`, `IsPropertyPresent` and the FoundationContract table entry did not exist yet.
  - `ignorable_plain_prefixes_*` failed its assertion because `win:` bound to presentation was kept: there were no platform prefix lists yet.
  - All of these are behaviour failures, not build failures.
- **GREEN (`fdc70e3`):** 12/12 pass. One test-helper fix went in with it: `members()` now ignores implicit content properties.
- **REFACTOR:** none.

## Decisions Made

See `key-decisions` in the frontmatter. The contract level is the one that matters.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Fidelity] UniversalApiContract level 14 instead of 12**
- **Found during:** Task 1, while checking Uno's `ApiInformation` as RESEARCH A3 asked.
- **Issue:** The plan fixed level 12 and a "13 is absent" test. Uno at the pin reports up to 14, and its XAML generator uses that table.
- **Fix:** `UNIVERSAL_API_CONTRACT_LEVEL = 14`, with Uno's full contract table. Tests use `level + 1` (15) for the absent case. The truth "level 12" in the plan is wrong for Uno, but corpus behaviour is the same.
- **Files:** `crates/uno-xaml/src/namespace.rs`, `crates/uno-xaml/tests/conditional.rs`.

**2. [Rule 3 - Blocking] `context.rs` modified though it is not in `files_modified`**
- **Issue:** The plan asks for the parse context to carry `PlatformProfile`, and that context is `ParseOptions` in `context.rs`.
- **Fix:** Added the `profile` field, defaulting to `current()`. Plan 06-02 does not list `context.rs`.
- **Commit:** `fdc70e3`.

**3. [Convention] Deviation file named `06-03-xaml-conditional-contract-level.md`, not `0001-...`**
- **Issue:** `tracking/deviations/README.md` requires `<plan>-<slug>.md` so parallel plans never collide.
- **Fix:** Followed the README. The file's `files:` line names `crates/uno-xaml/src/namespace.rs`.

**4. [Rule 2 - Missing] Uno platform prefix lists, IsPropertyPresent, presentation-aliased attributes**
- Uno.Themes markup (`not_win:Margin`, `win:Setter`) needs Uno's `IncludeXamlNamespaces` / `ExcludeXamlNamespaces`. Those lists are also what makes the two profiles behave differently.
- WinUI has `IsPropertyPresent`. Rejecting it as an unknown predicate would wrongly fail valid markup.

---

**Total deviations:** 4 (1 fidelity correction, 1 blocking, 1 convention, 1 missing-critical). **Impact:** no scope creep. The contract-level value differs from the plan text and needs the owner's attention.

## Issues Encountered

- The worktree has no `.cache/nuget` Skia binaries, so `cargo test --workspace` failed 348 Skia-backed tests until `UNO_SKIA_LIB` pointed at the main checkout's `libSkiaSharp.dll`. After that: 2421 passed, 0 failed.
- `cargo xtask port-status --check` without `--test-log` reports every ported test as "not passing" (156). With the workspace test log it exits 0.

## Known Stubs

None.

## Deferred / Known Limits

- `mc:Ignorable` is read from the root only, as both WinUI's scanner and Uno do. `mc:AlternateContent` and `mc:ProcessContent` are not handled; they are not in the corpus.
- `IsTypePresent` does not exclude `[NotImplemented]` types the way Uno's generator does, because the API model carries no such flag.

## User Setup Required

None.

## Next Phase Readiness

- 06-04 (loader) receives a node stream that already has conditional branches removed.
- Phase 10 selects `ParseOptions { profile: PlatformProfile::WebAssembly, .. }`.

## Self-Check: PASSED

- Files exist: `crates/uno-xaml/tests/conditional.rs`, `tracking/deviations/06-03-xaml-conditional-contract-level.md`.
- Commits `6af8dc6`, `57f871c`, `fdc70e3` and `ed22f99` are ancestors of HEAD.
- Verification:
  - `cargo test -p uno-xaml --test conditional`: 16/16 pass.
  - `cargo test -p uno-xaml --test parse`: 17/17 pass.
  - `cargo clippy -p uno-xaml --all-targets -- -D warnings`: clean.
  - `cargo xtask stub-gate`: exit 0.
  - `cargo xtask core-purity`: exit 0.
  - `cargo xtask port-status --check --test-log <workspace log>`: exit 0.
  - `cargo test --workspace` (with `UNO_SKIA_LIB` set): 2421 passed, 0 failed.
- Acceptance greps in `namespace.rs`: IsApiContractPresent 7, PlatformProfile 10, IsTypeNotPresent 4, mc:Ignorable 6, Port of: 1.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*

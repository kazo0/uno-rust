---
phase: "9"
slug: "xaml-compiler-and-theme-trimming"
status: open_threats
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 1
asvs_level: 1
created: "2026-12-25"
---

# Phase 9 — Security

> Threat register, accepted risks and audit trail for the XAML compiler and theme trimming.

Line numbers are those of `a0c8a0db`. The register covers the 16 phase plans: 37 threats, T-9-01 to T-9-37 without T-9-32 (never assigned), plus T-9-SC.

33 threats are closed, 1 is accepted, 1 is open and blocks the phase (T-9-16 high, reopened by the owner's decision on F-9-2), and 2 are open below the blocking severity (T-9-08 medium, T-9-34 low).

How it was checked: by reading code, tests, `ci.yml` and git history. The audit ran no cargo command. [CI run 51727200568](https://github.com/kazo0/uno-rust/actions/runs/51727200568) on `8827d295` passed on Windows and Ubuntu. That commit contains Phase 9, and `a0c8a0db` differs from it in code only under `tools/wasm`. Its `Tests` step runs the whole workspace with `pipefail` (`ci.yml` 86-87), so the tests named below ran and passed there, apart from the exception under T-9-23.

Paths: `xamlc` is `crates/uno-xamlc`, `xaml` is `crates/uno-xaml`, `fluent` is `crates/uno-theme-fluent`, `styling` is `crates/uno-styling`, `xtask` is `tools/xtask/src`.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| XAML text to the shared front end | Run-time strings (untrusted) and repo pages and corpus both enter through `parse_and_fold` | XAML text |
| App XAML to generated Rust | Names, attribute text, markup extensions and x:Bind paths become identifiers, literals and calls | Attribute text |
| Code-behind and `xamlc-types.json` to the compiler | App Rust is scanned, not executed; declared types drive resolution and registration | Rust source, type data |
| Generated trampolines and observers to app methods | Context values cross the event and property-changed callbacks | Integer slot ids |
| Host-supplied items to compiled templates | Values of any type reach typed accessors | DataContext, Content |
| Page markup and job profile to build mode | A directive selects compiled or loader output; the profile selects conditional branches | Directives, profile |
| Dictionary URI registry | URIs, including miscased and `ms-resource`, select a compiled builder | Package URIs |
| Corpus and app inputs to the linked theme | Reachability decides which theme units and keys ship | Vendored Uno XAML, page keys, Rust type list |
| Generated files, candidates and the size record to CI | Checked-in output, renders and numbers decide the gates | Files, PNGs, JSON |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|
| T-9-01 | D | `front_end::parse_and_fold` | medium | mitigate | `xaml/src/front_end.rs` 36-40; `scanner.rs` 134 (bytes), 204 (depth); `context.rs` 30-52; `loader.rs` 107, 213 use `untrusted()`; the two `expect`s in the crate are guarded (`markup_extensions.rs` 657 for 663, `object_writer.rs` 862 for 866); `xaml/tests/parse.rs` 362, 380 | closed |
| T-9-02 | T | `compiler_options` | medium | mitigate | `xamlc/src/front_end.rs` 18 (false for pages), 29 (true for the corpus only); `coverage.rs` 86; `ir_equivalence.rs` 153 `production_options_differ_only_as_documented` | closed |
| T-9-03 | E | public schema surface | low | mitigate | `xaml/src/front_end.rs` 42-91; `object_writer.rs` 208 and 262 keep `DocumentInfo` and `Env` `pub(crate)` | closed |
| T-9-04 | R | tracker re-dispositions (09-08) | medium | mitigate | The plan's diff adds 7 non-ported rows, and `tracking/deviations/09-08-repeater-xaml-harness.md` lists the same 7 with their blockers; grammar `xtask/port_status.rs` 281-304 | closed |
| T-9-05 | D | loader on test strings | low | accept | R-9-1; `xaml/tests/repeater_templates.rs` 36 calls `XamlReader::load`, which uses `untrusted()` (`loader.rs` 107) | closed (accepted) |
| T-9-06 | T | `emit/ident.rs`, `emit/value.rs` | high | mitigate | `emit/ident.rs` 3-59; `{:?}` literals in `emit/value.rs`; package paths limited at `lib.rs` 116; `emit_pages.rs` 139 (keyword, digit, hyphen, non-ASCII names), 302 with `fixtures/pages/Values.xaml` (quote, backslash and non-ASCII text); `theme/mod.rs` 283 | closed |
| T-9-07 | R | checked-in generated files | medium | mitigate | `lib.rs` 148-173 `compare`; `xtask/xaml_gen.rs` 7-165 covers all 14 generated sets and the theme; `ci.yml` 115; header `emit/mod.rs` 29-31; `emit_pages.rs` 225 `drift_is_byte_exact_and_reports_extra_and_missing_files` | closed |
| T-9-08 | D | compiler on malformed input | medium | mitigate | Present: front-end limits (T-9-01) and positioned errors (`emit_pages.rs` 186, 200; `diagnostics.rs`). Missing: the declared "no `unwrap`/`panic!` on IR (clippy + stub gate)". See Open Threats | **open (non-blocking)** |
| T-9-09 | E | `PageOverrides::initialize_component` | low | mitigate | `crates/uno-element/src/page.rs` 99-122; `emit/page.rs` 181; `frame_navigation.rs` 286, 302 | closed |
| T-9-10 | T | compiled units against the corpus | high | mitigate | `fluent/tests/compiled_theme.rs` 178 `tracer_compiled_theme_equals_loader` (keys, kinds, signatures, drops); `theme/mod.rs` 250 `invalid_known_entry_is_a_positioned_error`; `ci.yml` 90, 115 | closed |
| T-9-11 | D | generated corpus size | medium | mitigate | `fluent/src/lib.rs` 43 behind feature `compiled`, not default; lazy function-pointer factories `emit/resources.rs` 90-102; build time and line count recorded in 09-16-SUMMARY | closed |
| T-9-12 | T | ThemeResource resolved once | high | mitigate | `emit/markup.rs` 70-85; `emit/templates.rs` 43-45; `xamlc/tests/templates.rs` 248 `tracer_styled_page_template_and_theme_flip` | closed |
| T-9-13 | T | fixture copies (09-09) | low | mitigate | All 25 files in `fixtures/ported_resources` name their pinned path and match `uno@2644c82a6f` apart from comments and whitespace; `tracking/deviations/09-09-compiled-resource-tests.md` | closed |
| T-9-14 | R | re-dispositioned rows (09-09) | medium | mitigate | The plan's diff moves 32 rows from awaiting to ported and adds no exception; `port_status.rs` 281-304; `ci.yml` 94 | closed |
| T-9-15 | E | event trampolines | high | mitigate | `emit/events.rs` 170-182, 205-246 (integer slot, `Weak`, release clears); no `unsafe` in any generated directory; `xamlc/tests/events.rs` 18, 51 (`live_slots` returns to 0) | closed |
| T-9-16 | T | silent loader fallback | high | mitigate | `coverage.rs` 15-60; `emit/mod.rs` 135, 180; `build_modes.rs` 51 `tracer_opt_out_recorded_and_required`, 157, 173; the only recorded opt-out is the test page. Closed for page build mode; see F-9-2 for dictionary `Source` | **open** |
| T-9-17 | S | dictionary URI registry | low | mitigate | `styling/src/resource_resolver.rs` 50-62 cites Uno's `ResourceResolver`, 66-75; the only production callers are the generated tables (`emit/mod.rs` 166-176); one test registers by hand (`ported_uris.rs` 226) | closed |
| T-9-18 | D | code-behind scanner | medium | mitigate | `code_behind.rs` 48-356; 378-380 scans every truncated prefix without a panic; `events.rs` 161 `malformed_impl_names_the_rust_file` | closed |
| T-9-19 | T | `bind/parser.rs` to generated code | high | mitigate | Typed steps `bind/parser.rs` 30-53; `bind/validate.rs` 292-327, 415-449, 483 (`{:?}`); `xbind_parser.rs` 363 rejects `A.B;panic!()` | closed |
| T-9-20 | D | re-entrant notification | medium | mitigate | `bind/bindable.rs` 254-263 (list copied before callbacks); `xbind.rs` 301, 349, 678 | closed |
| T-9-21 | D | deep x:Bind expression | low | mitigate | `bind/parser.rs` 241-244; `MAX_MARKUP_NESTING` 32; `xbind_parser.rs` 363 `bounded_nesting_and_byte_offsets` (10,000 levels) | closed |
| T-9-22 | E | subscription contexts | medium | mitigate | `bind/bindable.rs` 270-298, 304-318, 332-336, 393-400; no `unsafe` in generated code; `xbind.rs` 349, 565, 588 | closed |
| T-9-23 | T/D | trimmed theme drops a unit or key | high | mitigate | `theme/reachable.rs` 54-61, 119, 145-199; `theme_units.rs` 137 and 214 (pixels against the whole theme in Light, Dark, HighContrast), 176, 383, 419; compiled goldens `ci.yml` 282-285. `compiled_reachability.rs` 81, 86 exists but no CI job runs it | closed |
| T-9-24 | R | size record | medium | mitigate | `baseline/theme-size-09.json` 416-419 (`method`, `phase1_baseline`, `published_claim: false`); `xtask/size_report.rs` 276-305; `ci.yml` 118; `xamlc/tests/size_report.rs` 10 | closed |
| T-9-25 | T | catalog default build | medium | mitigate | `apps/catalog/Cargo.toml` 7-8, no default feature; `ci.yml` 103 runs `catalog_pages` on the loader build; no plan range of Phase 9 touches `tests/golden` | closed |
| T-9-26 | T | candidate directories | high | mitigate | `goldens_catalog.rs` 86 (own directory); `xtask/image_diff.rs` 154-196 fails on a missing file in either direction; `ci.yml` 285; `tests/golden` unchanged by 09-07 | closed |
| T-9-27 | R | tolerance policy | high | mitigate | `image-diff-policy.toml` and `image-diff-policy-gl.toml` last changed on 2026-12-17, before the phase | closed |
| T-9-28 | T | CI gates | medium | mitigate | Separate named steps at `ci.yml` 90, 94 (`--closed-phase phase9`), 115, 118, 282, 285, 288 | closed |
| T-9-29 | I | CI reading upstream clones | low | mitigate | `xaml_gen.rs`, `size_report.rs` and `port_status.rs` 715 onward read repo files; clone paths are used only by `port-status --capture` (1020), which CI does not run | closed |
| T-9-30 | T | `emit/markup.rs` to generated code | high | mitigate | `emit/markup.rs` 47-321 (typed calls, `{:?}` strings); `markup.rs` 89, 164, 169; `diagnostics.rs` `unknown_extension`, `malformed_extension` | closed |
| T-9-31 | T | profile-specific output reuse | medium | mitigate | `coverage.rs` 48-59; `build_modes.rs` 173, 198 `conditional_branches_and_coverage_are_profile_specific` | closed |
| T-9-33 | E | DataContext observer context | medium | mitigate | `bind/phase.rs` 168-210, 277-281; no `unsafe` in generated code; `xbind_templates.rs` 63, 130 `dropping_root_releases_context_slot`, 218 | closed |
| T-9-34 | D | data root of the wrong type | low | mitigate | Present: `bind/phase.rs` 217-224 checks the type and otherwise clears the source; `xbind_templates.rs` 100 sets a wrong-typed Content. Missing: the declared "stub gate + clippy" check. See Open Threats | **open (non-blocking)** |
| T-9-35 | T | fixture copies (09-14) | low | mitigate | All 8 files in `fixtures/ported` name their pinned path and match `uno@2644c82a6f` apart from comments and whitespace; `ci.yml` 115 checks `generated/ported` | closed |
| T-9-36 | T | by-use binary carries the corpus | high | mitigate | `xtask/size_report.rs` 162-195, 244, 296; test 365 `each_marker_detects_a_leaked_corpus`; `theme-size-09.json` 5, 425 (`corpus_xaml_present: false`); `ci.yml` 118 | closed |
| T-9-37 | T | Fluent templates resolve ThemeResource once | high | mitigate | `compiled_theme.rs` 262 `live_template_theme_flips_match_loader_pixels` (four controls, three themes); `template_contract.rs` 798, 804; `ci.yml` 90 | closed |
| T-9-SC | T | Cargo installs (all 16 plans) | high | mitigate | `Cargo.lock` lists the same 271 registry packages at `439e6f25`, `7fb7d1c9` and now; the only new package is the workspace crate `uno-xamlc`. `serde_json` dates from Phase 3 (`61a27c24`), `roxmltree` is approved in TOOLCHAIN.md 61, and no CI action was added in the phase | closed |

---

## Open Threats

Neither counts toward `threats_open`: `security_block_on` is `high`.

| Threat ID | Severity | What is missing |
|-----------|----------|-----------------|
| T-9-08 | medium | No gate forbids `unwrap`, `expect` or `panic!` on the IR. Clippy runs with `-D warnings` only (`ci.yml` 54), the workspace lints deny `todo`, `unimplemented` and `ignore_without_reason`, and `stub_gate.rs` 110-137 scans for those same forms. The compiler does contain such calls, for example `emit/resources.rs` 498, 653, 847 and `emit/templates.rs` 53. Reading them found an earlier check in front of each one, so no reachable panic is known |
| T-9-34 | low | The same gate is missing. The code itself holds: no item downcast unwraps |

To close them, add a lint for `uno-xamlc` or accept the risk here with a rationale.

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-9-1 | T-9-05 | Test-only input under `ParseOptions::untrusted()` limits; no production path | Plan 09-08 | 2026-12-20 |

---

## Unregistered Flags

New surface with no threat ID. None of these blocks the phase.

| Flag | Source | Description |
|------|--------|-------------|
| F-9-1 | 09-10-SUMMARY, threat flags | The compiler now searches the input directory recursively. It skips linked directories and its output (`lib.rs` 83), limits package paths to ASCII letters, digits and `._/` (116) and rejects duplicate module names (`emit/mod.rs` 205) |
| F-9-2 | This audit | A compiled page can reach the runtime loader through `ResourceDictionary.Source` without the opt-out directive and without a coverage entry. Details below |

F-9-2 in detail:

- At build time, a `Source` that names a file outside the compile set is accepted. `emit/resources.rs` 684-712 emits the load call without a check, and `theme/reachable.rs` 152-156 skips unknown sources.
- At run time, `resource_dictionary.rs` 293-309 tries the compiled builder, then an installed loader, and otherwise returns an error, on which the generated helper panics (`emit/resources.rs` 917).
- The fallback works only if the app has a loader and a package provider that serves the file. Any `XamlReader::load` call installs the loader (`loader.rs` 128), including the one in an opted-out page.
- The compiled catalog is not affected: it installs neither (`pages.rs` 66-88, `shell.rs` 46-47) and no catalog page uses a dictionary `Source`.
- Plan 09-10 designed this order, but no threat row covers it. T-9-16 is closed because its component is the page build mode (D-13). If the owner reads "only `xamlc:Compile="False"` selects the loader" as covering dictionaries too, T-9-16 is open at high severity and blocks the phase.

The flags in 09-11-SUMMARY map to T-9-16 and T-9-31. The other summaries have no threat-flags section.

## Noted outside the register

- `apps/catalog/tests/compiled_reachability.rs` needs `--features compiled`, and no CI job runs it. The `whole-theme` variants of it and of `theme_units.rs` are not run in CI either.
- Three tracker rows give Phase 9 as the reason for `n/a`: two in `Given_TextBox.cs.json` (153, 161) and one in `Given_CommandBarFlyout.cs.json` (12). `--closed-phase phase9` catches only `awaiting:` rows, so nothing prompts a second look now that the compiler exists.
- The corpus leak check (T-9-36) searches for two marker strings, not the whole corpus.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Accepted | Open | Run By |
|------------|---------------|--------|----------|------|--------|
| 2026-12-25 | 37 | 34 | 1 | 2 (0 at or above high) | gsd-security-auditor on `a0c8a0db` |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter
- [x] Owner decision on F-9-2 (2026-12-25): the opt-out rule covers dictionaries, so T-9-16 is OPEN until an uncompiled `Source` fails the build (09-CONTEXT D-20)

**Approval:** audit complete 2026-12-25; the owner decided F-9-2 the same day, which reopened T-9-16

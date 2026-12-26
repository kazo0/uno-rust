---
phase: "9"
slug: "xaml-compiler-and-theme-trimming"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-25"
---

# Phase 9 — Security

> Threat register, accepted risks and audit trail for the XAML compiler and theme trimming.

The register covers all 26 phase plans: 64 threats, T-9-01 to T-9-64 without T-9-32 (never assigned), plus T-9-SC.

60 threats are closed, 2 are accepted (T-9-05 and T-9-52, each by its own plan), and 2 are open below the blocking severity (T-9-08 medium, T-9-34 low). None is open at or above it.

Line numbers in the rows T-9-01 to T-9-37 are those of `a0c8a0db`, except in T-9-16 and T-9-23. Those two and the rows T-9-38 to T-9-64 use the lines of `e6f2b28c`.

How it was checked:

- **T-9-01 to T-9-37:** by reading code, tests, `ci.yml` and git history on 2026-12-25. That audit ran no cargo command. [CI run 51727200568](https://github.com/kazo0/uno-rust/actions/runs/51727200568) on `8827d295` passed on Windows and Ubuntu. That commit contains plans 09-01 to 09-16, and `a0c8a0db` differs from it in code only under `tools/wasm`. Its `Tests` step runs the whole workspace with `pipefail` (`ci.yml` 86-87), so the tests named below ran and passed there.
- **T-9-16, T-9-23 and T-9-38 to T-9-64:** by plan 09-23 on 2026-12-26, by reading the code and by running the named tests on `e6f2b28c` on one Windows PC. No CI run contains plans 09-17 to 09-26 yet, because nothing was pushed.

Paths: `xamlc` is `crates/uno-xamlc`, `xaml` is `crates/uno-xaml`, `fluent` is `crates/uno-theme-fluent`, `styling` is `crates/uno-styling`, `xtask` is `tools/xtask/src`, `element` is `crates/uno-element`, `catalog` is `apps/catalog`.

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
| T-9-16 | T | silent loader fallback | high | mitigate | Pages: only the root directive selects the loader, `xamlc/tests/build_modes.rs` 51, 157, 173. Dictionaries (D-20): `xamlc/src/coverage.rs` 131-139 refuses a `Source` outside the compile set, `build_modes.rs` 310 `a_source_outside_the_compile_set_fails_the_build`, 370, 385; a computed `Source` uses a compiled-only lookup, `styling/src/resource_dictionary.rs` 624, `build_modes.rs` 452 `a_computed_source_never_reaches_the_loader`; the opt-out is recorded, 430 `an_opted_out_dictionary_loads_at_run_time_and_is_recorded`. Only test pages opt out | closed |
| T-9-17 | S | dictionary URI registry | low | mitigate | `styling/src/resource_resolver.rs` 50-62 cites Uno's `ResourceResolver`, 66-75; the only production callers are the generated tables (`emit/mod.rs` 166-176); one test registers by hand (`ported_uris.rs` 226) | closed |
| T-9-18 | D | code-behind scanner | medium | mitigate | `code_behind.rs` 48-356; 378-380 scans every truncated prefix without a panic; `events.rs` 161 `malformed_impl_names_the_rust_file` | closed |
| T-9-19 | T | `bind/parser.rs` to generated code | high | mitigate | Typed steps `bind/parser.rs` 30-53; `bind/validate.rs` 292-327, 415-449, 483 (`{:?}`); `xbind_parser.rs` 363 rejects `A.B;panic!()` | closed |
| T-9-20 | D | re-entrant notification | medium | mitigate | `bind/bindable.rs` 254-263 (list copied before callbacks); `xbind.rs` 301, 349, 678 | closed |
| T-9-21 | D | deep x:Bind expression | low | mitigate | `bind/parser.rs` 241-244; `MAX_MARKUP_NESTING` 32; `xbind_parser.rs` 363 `bounded_nesting_and_byte_offsets` (10,000 levels) | closed |
| T-9-22 | E | subscription contexts | medium | mitigate | `bind/bindable.rs` 270-298, 304-318, 332-336, 393-400; no `unsafe` in generated code; `xbind.rs` 349, 565, 588 | closed |
| T-9-23 | T/D | trimmed theme drops a unit or key | high | mitigate | `xamlc/tests/theme_units.rs` 137, 214 (pixels against the whole theme), 176, 383, 419, 496, 670; `catalog/tests/compiled_reachability.rs` 146 `every_compiled_page_finds_styles_in_each_theme` (every page and theme, and no unresolved key that the whole theme has); `catalog/tests/compiled_popups.rs` 378 `every_catalog_popup_matches_the_loader`; compiled goldens and these suites in `ci.yml` 282-288 | closed |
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
| T-9-38 | D | by-use theme lacks a unit for a framework-created control | high | mitigate | `xamlc/src/theme/created.rs` 40 `ROWS`, 186, 209, used by `theme/reachable.rs` 89, 158 and `theme/graph.rs`; `xamlc/tests/created_controls.rs` 219 `every_control_that_uno_element_creates_is_declared`; `theme_units.rs` 496, 523; `catalog/tests/compiled_popups.rs` 378; `ci.yml` 288 | closed |
| T-9-39 | T | guard test passes because its scan found nothing | medium | mitigate | `created_controls.rs` 197 compares both directions with counts; 232 `removing_any_row_is_noticed`, 253 `every_form_of_creation_is_seen`, 347 `a_second_site_in_a_listed_file_is_noticed` | closed |
| T-9-40 | T | `is_system_key` accepts a key the runtime does not supply | medium | mitigate | `styling/src/framework_theming.rs` 537, used at `theme/reachable.rs` 277; `theme_units.rs` 549 `system_keys_compile_and_unknown_keys_do_not` | closed |
| T-9-41 | R | size record out of date after new units | low | mitigate | `xamlc/tests/size_report.rs` 10 `compiled_catalog_size_record_matches_reachability`; record measured again at `e6f2b28c`, `cargo xtask size-report --check` passes there; `ci.yml` 118 | closed |
| T-9-42 | D | handler re-enters layout or the event list during measure | medium | mitigate | `element/src/event_manager.rs` 203-225 (handlers copied out, no borrow held); `element/tests/loading_event.rs` 279, 352, 371, 393 | closed |
| T-9-43 | D | Loading raised on every measure | medium | mitigate | `EventList::loading_fired`, `event_manager.rs` 206, 215, 224; `loading_event.rs` 212 `a_second_measure_in_the_same_stay_raises_nothing`, 228 | closed |
| T-9-44 | E | XAML names a handler the app did not mean to expose | medium | mitigate | `xaml/src/object_writer.rs` 735-779 and 784 `validate_events`; `xaml/tests/loader_events.rs` 136 `handler_the_connector_refuses_is_a_positioned_error`, 143, 151, 234 | closed |
| T-9-45 | D | connector called with a dead component from a retained template | medium | mitigate | `object_writer.rs` 331 (weak component), 768-770; `loader_events.rs` 246 `template_that_outlives_its_page_does_not_call_the_connector` | closed |
| T-9-46 | T | image gate passes without comparing | medium | mitigate | `xtask/image_diff.rs` 83, 253; 899 `image_diff_fails_when_every_pixel_is_excluded` | closed |
| T-9-47 | D | compiled page panics on a form the loader accepts | high | mitigate | `xamlc/tests/parity.rs` 158, 241, 280, 332 load each form in both backends and compare; `ported_resources.rs` `when_implicit_conversion` | closed |
| T-9-48 | T | `ms-resource` or font path leaves the package root | medium | mitigate | The compiled path calls the loader's functions, `xaml/src/front_end.rs` 87-106 and `xuid.rs` 84-116, from `xamlc/src/emit/object.rs` 648, 662, 668; `xamlc/tests/diagnostics.rs` 298 `a_refused_font_uri_fails_the_build`, 316 `a_refused_ms_resource_uri_fails_the_build` | closed |
| T-9-49 | T | uncompiled dictionary reaches the runtime loader silently (completes T-9-16) | high | mitigate | See T-9-16; `build_modes.rs` 310, 385, 430, 452, 487 | closed |
| T-9-50 | D | missing resource ends the process | medium | mitigate | `object_writer.rs` 1417 `report_deferred_error`; `build_modes.rs` 576 `missing_and_unusable_resources_are_reported_and_the_page_is_built`, 687; the grep of plan 09-21 for bare lookup panics in generated output prints 0 at `e6f2b28c` | closed |
| T-9-51 | T | stale-file clean-up deletes a hand-written file | medium | mitigate | `xamlc/src/lib.rs` 141-147 (output directory only, not recursive), 156-164 (exact header, no links); `diagnostics.rs` 388 `generate_removes_stale_output_only` | closed |
| T-9-52 | D | deferred-error list grows without limit | low | accept | R-9-2, the disposition of plan 09-21; `object_writer.rs` 1405-1412 stops at `MAX_DIAGNOSTIC_RECORDS` (10,000) | closed (accepted) |
| T-9-53 | D | app code re-enters bindings or layout from a Loading-time evaluation | medium | mitigate | `xamlc/src/bind/bindable.rs` 385-402 (refresh guard); `xamlc/tests/xbind.rs` 820 `bindings_initialise_before_app_handlers_and_a_parent_before_its_child`, 903 `a_getter_that_changes_an_earlier_source_refreshes_its_target` | closed |
| T-9-54 | E | handler slot outlives a page that was never shown | medium | mitigate | `xamlc/src/emit/page.rs` 90-102 (weak owner, release callback); `xbind.rs` 961 `a_dropped_page_leaves_no_slot_whether_it_was_shown_or_not` | closed |
| T-9-55 | T | a target edit before initialisation overwrites the source | medium | mitigate | `xamlc/src/bind/mod.rs` 327; `xbind.rs` 932 `nothing_moves_between_source_and_target_before_loading` | closed |
| T-9-56 | E | catalog connector accepts any handler name | medium | mitigate | `catalog/src/settings.rs` 152-166 matches one exact name; 186 `a_page_may_name_only_the_settings_handler` checks the refusal and its position | closed |
| T-9-57 | R | recorded evidence comes from different commits, or a reference changed to fit | high | mitigate | Every final gate ran on `e6f2b28c` with a clean tree (09-23-SUMMARY); the diff of goldens, browser references, image policies, size budget and `Cargo.lock` against `e40ea090` is empty | closed |
| T-9-58 | D | a Loaded handler changes the tree, pumps or removes its own element during the frame | medium | mitigate | `event_manager.rs` 315-342 (entry removed before its raise, nothing during layout); `loading_event.rs` 517, 539 `a_pump_from_a_loaded_handler_loses_and_repeats_nothing`, 563 `a_loaded_handler_may_change_the_tree_and_pump` | closed |
| T-9-59 | D | Loaded handlers that always dirty layout keep the frame busy | medium | mitigate | `element/src/composition_target.rs` 167-173 (one raise, two passes); `event_manager.rs` 287-301 (the work item never queues itself); `loading_event.rs` 633 `a_frame_measures_each_new_element_once_and_an_idle_frame_measures_nothing` | closed |
| T-9-60 | D | an entry of a root that gets no frame is kept alive in the list | low | mitigate | `event_manager.rs` 229 `remove_requests`; `loading_event.rs` 250 `an_element_removed_before_it_is_measured_raises_neither_event` | closed |
| T-9-61 | D | storyboards that begin others during the second tick, or a lost or repeated frame request | medium | mitigate | `crates/uno-anim/src/time_manager.rs` 66-90 (one pass over a snapshot); `crates/uno-anim/tests/storyboard.rs` 911, 965 `a_storyboard_begun_during_the_second_tick_waits_for_the_next_frame`; `element/tests/storyboard_frame.rs` 207, 263 | closed |
| T-9-62 | R | the capture timing is changed to make an image pass | medium | mitigate | `catalog/src/capture.rs` 225; 09-25-SUMMARY records 84 byte-identical candidates; the owner's approval is D-23 in 09-CONTEXT and in `tracking/deviations/08-57-catalog-oracle-alignment.md` 71-72 | closed |
| T-9-63 | T | a pending edit is lost, or written to the wrong source | medium | mitigate | `crates/uno-binding/src/binding_expression.rs` 222, 731-735; `element/tests/binding.rs` 320, 348, 374 `detaching_the_binding_drops_the_pending_edit`, 410 `an_edit_is_written_when_its_subtree_leaves_the_tree`. Covers `{Binding}` only; x:Bind is in `deferred-items.md` | closed |
| T-9-64 | D | LostFocus arrives after the binding, target or source is gone, or the setter changes the leaving tree | medium | mitigate | `binding_expression.rs` 101, 135-143 (id checked against the registry); `element/tests/binding.rs` 460 `a_setter_may_change_the_subtree_that_is_leaving` | closed |
| T-9-SC | T | Cargo installs (all 26 plans) | high | mitigate | `Cargo.lock` lists the same 271 registry packages at `439e6f25`, `7fb7d1c9` and now; the only new package is the workspace crate `uno-xamlc`. `serde_json` dates from Phase 3 (`61a27c24`), `roxmltree` is approved in TOOLCHAIN.md 61, and no CI action was added in the phase. `Cargo.lock` and every `Cargo.toml` are unchanged from `e40ea090` to `e6f2b28c` | closed |

---

## Open Threats

Neither counts toward `threats_open`: `security_block_on` is `high`.

| Threat ID | Severity | What is missing |
|-----------|----------|-----------------|
| T-9-08 | medium | No gate forbids `unwrap`, `expect` or `panic!` on the IR. Clippy runs with `-D warnings` only (`ci.yml` 54), the workspace lints deny `todo`, `unimplemented` and `ignore_without_reason`, and `stub_gate.rs` 110-137 scans for those same forms. The compiler does contain such calls, for example `emit/resources.rs` 498, 653, 847 and `emit/templates.rs` 53. Reading them found an earlier check in front of each one, so no reachable panic is known. That reading covers `a0c8a0db`; the code added by plans 09-17 to 09-26 was not read for this again |
| T-9-34 | low | The same gate is missing. The code itself holds: no item downcast unwraps |

Only the owner can accept these two risks or ask for a lint on `uno-xamlc`. Plan 09-23 did neither.

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-9-1 | T-9-05 | Test-only input under `ParseOptions::untrusted()` limits; no production path | Plan 09-08 | 2026-12-20 |
| R-9-2 | T-9-52 | The list is already capped at `MAX_DIAGNOSTIC_RECORDS` | Plan 09-21 | 2026-12-25 |

---

## Unregistered Flags

New surface with no threat ID. None of these blocks the phase.

| Flag | Source | Description |
|------|--------|-------------|
| F-9-1 | 09-10-SUMMARY, threat flags | The compiler now searches the input directory recursively. It skips linked directories and its output (`lib.rs` 83), limits package paths to ASCII letters, digits and `._/` (116) and rejects duplicate module names (`emit/mod.rs` 205) |
| F-9-2 | Audit of 2026-12-25 | **Resolved by plan 09-21 (D-20).** A compiled page could reach the runtime loader through `ResourceDictionary.Source` without the opt-out directive and without a coverage entry. Such a `Source` now fails the build, or is opted out and recorded. Evidence: T-9-16 |

The flags in 09-11-SUMMARY map to T-9-16 and T-9-31. The other summaries have no threat-flags section.

## Noted outside the register

- CI does not run the `whole-theme` variants of `compiled_reachability.rs` and `theme_units.rs`. Plan 09-23 ran both locally at `e6f2b28c`, and they pass.
- The corpus leak check (T-9-36) searches for two marker strings, not the whole corpus.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Accepted | Open | Run By |
|------------|---------------|--------|----------|------|--------|
| 2026-12-25 | 37 | 34 | 1 | 2 (0 at or above high) | gsd-security-auditor on `a0c8a0db` |
| 2026-12-26 | 64 | 60 | 2 | 2 (0 at or above high) | Plan 09-23 on `e6f2b28c`, not an independent audit |

The first row is from before the owner reopened T-9-16 on 2026-12-25. Plan 09-21 closed it again.

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter
- [x] Owner decision on F-9-2 (2026-12-25): the opt-out rule covers dictionaries, so T-9-16 stayed open until an uncompiled `Source` failed the build (09-CONTEXT D-20). Plan 09-21 did that

**Approval:** audit complete 2026-12-25; the owner decided F-9-2 the same day, which reopened T-9-16. Plan 09-23 updated the register on 2026-12-26. T-9-08 and T-9-34 still wait for the owner

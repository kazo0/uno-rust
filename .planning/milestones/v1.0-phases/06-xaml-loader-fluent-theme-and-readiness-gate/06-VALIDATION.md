---
phase: "6"
slug: "xaml-loader-fluent-theme-and-readiness-gate"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: false
wave_0_complete: true
created: "2026-12-17"
revised: "2026-12-29"
---

# Phase 6 — Validation Strategy

> Which test or gate proves which task and requirement today, and what has none.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test` (Rust 1.100.1), xtask gates, and a C program without Rust or C# (`tests/c/readiness_gate.c`) |
| **Config file** | `Cargo.toml` (workspace), `crates/uno-capi/cbindgen.toml`, `tracking/xaml-unknowns-baseline.txt`, `size-budget.toml` |
| **Quick run command** | `cargo test -p <crate> --test <name>`, as listed per task |
| **Full suite command** | `cargo test --workspace --no-fail-fast` and `cargo test -p uno-theme-fluent --features compiled` |
| **Gates** | clippy with `-D warnings`, stub-gate, core-purity, xaml-strict, corpus-unknowns --check, template-contract --check, capi-header-check, capi-harness, capi-readiness-gate, api-gen check, port-status --check, size |
| **Runtime** | Full suite on this PC: 80 s to build the test programs and 406 s to run them, 4 at a time |

## Sampling Rate

- **After every task commit:** the command of the task below, then `cargo xtask stub-gate`.
- **After every plan wave:** the full suite, port-status with its log, api-gen check, capi-header-check, capi-harness and corpus-unknowns --check.
- **Before `/gsd:verify-work`:** all gates of the table above, and `cargo xtask image-diff --all`.
- **CI:** `ci.yml` runs all of these gates. The tests, the XAML gates and the C gates run on Windows and Linux.

## Requirement Coverage

COVERED: a test asserts the behaviour and passed. PARTIAL: a part that the requirement names has no test. The test files are in `crates/<crate>/tests/`.

| Requirement | Status | Evidence |
|-------------|--------|----------|
| XAML-01 | COVERED | uno-xaml `parse` (23 tests: property elements, content properties, implicit adds, `using:`, every `x:` directive, limits), `loader` (40). The refused content properties and collections of the milestone audit (N3 to N5) now have tests in `loader`. |
| XAML-02 | COVERED | uno-xaml `markup_extensions` (24): every built-in extension, live theme changes, custom extensions with the service provider, positioned errors |
| XAML-03 | **PARTIAL** | uno-xaml `conditional` (16): all predicates, `mc:Ignorable`, nested skips, both platform profiles. Gap 3: no test checks that a browser build uses the WebAssembly profile, and no code selects it. |
| XAML-04 | COVERED | uno-xaml `loader`, `templates` (8), `dictionary` (32: from a string, from a URI, LoadComponent, lazy entries, cycles); uno-element `activation` (9) |
| XAML-07 | COVERED | uno-xaml `diagnostics` (16); xtask `xaml_strict` tests drive all four unresolved kinds; `cargo xtask xaml-strict` in CI; the C gate reads a positioned parse error |
| RES-06 | **PARTIAL** | uno-theme-fluent `corpus` (10), `template_contract` (13), `compiled_theme`; `corpus-unknowns --check`: 89 names, 80 deferred to v2 and 9 under phases 7 and 8 (see Limits Not Counted as Gaps). Gap 2: the density styles are parsed and never loaded. |
| RES-07 | COVERED | uno-appmodel `resource_loader` (10), uno-xaml `resources` (18), uno-imaging `ms_appx` (25), uno-text `fonts` (13), uno-element `image` (scale-150 asset), uno-host-headless `window` (packaged font is drawn) |
| TMPL-06 | COVERED | uno-xaml `deferred` (10), uno-element `element_stub` (18), `hit_test` |
| APP-01 | COVERED | uno-styling `application` (8), uno-element `application` (4) and `xaml_root` (7), uno-host-headless `window`, uno-host-win32 `launch_binds_the_core_window_and_close_and_resize_reach_it` |
| APP-05 | COVERED | uno-appmodel `appmodel` (15) and `resource_loader`, uno-dispatch `dispatch` (13), uno-types `converters` (54), uno-capi `every_unsupported_member_returns_not_supported_naming_type_member`. The two Windows calls are under Manual-Only. |
| ABI-02 | **PARTIAL** | uno-capi `capi` (28), among them `bases_every_abi02_base_is_subclassable`; C readiness gate, all 46 checks. Measure and template callbacks are proven. Gap 1: the arrange and property-changed callbacks of a subclass are not. |
| ABI-04 | COVERED | uno-capi `metadata_provider_registers_and_resolves_host_types`, `metadata_xaml_load_resolves_host_type_by_element_name_and_x_type`; uno-meta `meta` (19); C gate `type_by_name`, `xaml_creates_foreign_control` |

**Count:** 9 COVERED, 3 PARTIAL, 0 MISSING.

## Per-Task Verification Map

`T` stands for `cargo test`, `X` for `cargo xtask`. The commands are those of the plans, without the stub-gate, core-purity and clippy calls that most of them end with.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 06-01-T1 | 01 | 1 | XAML-01 | T-06-SC | Only an approved crate is added | decision | n/a, recorded in `TOOLCHAIN.md` | yes | done |
| 06-01-T2 | 01 | 1 | XAML-01 | T-06-01, T-06-02 | Malformed XML gives a positioned error | unit | `T -p uno-xaml --test parse` | yes | green |
| 06-01-T3 | 01 | 1 | XAML-01 | T-06-01, T-06-02 | DOCTYPE, depth and size are limited | unit | `T -p uno-xaml --test parse && cargo run -p api-gen -- check && T -p uno-meta` | yes | green |
| 06-02-T1 | 02 | 2 | XAML-02 | T-06-03 | Nesting is limited | unit | `T -p uno-xaml --test markup_extensions && T -p uno-styling` | yes | green |
| 06-02-T2 | 02 | 2 | XAML-02 | T-06-04 | Bad syntax gives a positioned error | unit | `T -p uno-xaml --test markup_extensions && T -p uno-binding` | yes | green |
| 06-02-T3 | 02 | 2 | XAML-02 | T-06-04 | An unknown extension is a typed error | unit | `T -p uno-props && T -p uno-xaml --test markup_extensions` | yes | green |
| 06-03-T1 | 03 | 2 | XAML-03 | T-06-05 | A skipped subtree is never resolved | unit | `T -p uno-xaml --test conditional` | yes | green |
| 06-03-T2 | 03 | 2 | XAML-03 | T-06-05 | An unknown predicate is an error | unit | `T -p uno-xaml --test conditional --test parse` | yes | green; gap 3 |
| 06-03-T3 | 03 | 2 | XAML-03 | T-06-05 | same | unit | `T -p uno-xaml --test conditional && X port-status --check` | yes | green |
| 06-04-T1 | 04 | 3 | XAML-04 | T-06-07 | Only activatable types are created | integration | `T -p uno-xaml --test loader && T -p uno-imaging` | yes | green |
| 06-04-T2 | 04 | 3 | XAML-04 | T-06-06, T-06-07 | A `Source` cycle is an error | integration | `T -p uno-xaml --test templates --test loader && T -p uno-styling` | yes | green |
| 06-04-T3 | 04 | 3 | XAML-04 | T-06-06 | `..` in a relative `Source` is refused | integration, ported | `T -p uno-xaml && T -p uno-styling && X port-status --check` | yes | green |
| 06-05-T1 | 05 | 4 | XAML-07 | T-06-08 | - | unit | `T -p uno-xaml --test diagnostics` | yes | green |
| 06-05-T2 | 05 | 4 | XAML-07 | T-06-08 | The record list is limited | integration | `T -p uno-props && T -p uno-xaml --test diagnostics && T -p uno-element --test templates` | yes | green |
| 06-05-T3 | 05 | 4 | XAML-07 | T-06-08 | Unresolved names fail CI | gate, ported | `T -p xtask && X xaml-strict && X port-status --check` | yes | green |
| 06-06-T1 | 06 | 5 | TMPL-06 | T-06-09 | - | integration | `T -p uno-xaml --test deferred && T -p uno-element --test templates && cargo run -p api-gen -- check` | yes | green |
| 06-06-T2 | 06 | 5 | TMPL-06 | T-06-09 | A stub is built once and never hit | integration | `T -p uno-element --test element_stub --test hit_test && T -p uno-xaml --test deferred` | yes | green |
| 06-06-T3 | 06 | 5 | TMPL-06 | T-06-09 | same | ported | `T -p uno-element --test element_stub && X port-status --check` | yes | green |
| 06-07-T1 | 07 | 6 | RES-07 | T-06-10, T-06-11 | A `.resw` file is limited, without DOCTYPE | integration | `T -p uno-appmodel && T -p uno-xaml --test resources && cargo run -p api-gen -- check` | yes | green |
| 06-07-T2 | 07 | 6 | RES-07 | T-06-10 | Paths outside the package are refused | integration | `T -p uno-appmodel && T -p uno-xaml --test resources && T -p uno-imaging` | yes | green |
| 06-07-T3 | 07 | 6 | RES-07 | T-06-10 | same | ported | `T -p uno-xaml --test resources && X port-status --check` | yes | green |
| 06-08-T1 | 08 | 7 | APP-05 | - | - | decision | n/a, accepted by the owner in `06-UAT.md`, test 1 | yes | done |
| 06-08-T2 | 08 | 7 | APP-01 | T-06-12 | No borrow while a callback runs | integration | `T -p uno-styling --test application && T -p uno-element --test application && T -p uno-host-headless --test window` | yes | green |
| 06-08-T3 | 08 | 7 | APP-05 | T-06-13, T-06-14 | An unsupported member is named in the error | integration | `T -p uno-appmodel --test appmodel && T -p uno-capi --test capi && T -p uno-host && cargo run -p api-gen -- check` | yes | green |
| 06-08-T4 | 08 | 7 | APP-01, APP-05 | T-06-12, T-06-13 | A path cannot leave the app folders | integration, ported | `T -p uno-styling --test application && T -p uno-appmodel --test appmodel && T -p uno-host-win32 && X port-status --check` | yes | green |
| 06-09-T1 | 09 | 8 | RES-06 | T-06-15, T-06-16 | Every file obeys the parser limits | integration | `T -p uno-theme-fluent --test corpus` | yes | green; gap 2 |
| 06-09-T2 | 09 | 8 | RES-06 | T-06-16 | A new unknown name fails CI | gate | `T -p xtask && X corpus-unknowns --check && X xaml-strict && T -p uno-theme-fluent --test corpus` | yes | green |
| 06-09-T3 | 09 | 8 | RES-06 | - | - | integration, C, ported | `T -p uno-element --test button && T -p uno-theme-fluent --test corpus --test template_contract && X capi-harness && X port-status --check` (the plan runs the whole theme crate) | yes | green |
| 06-10-T1 | 10 | 9 | ABI-02 | T-06-17 | A callback may call back into the core | integration, C | `T -p uno-capi && X capi-readiness-gate && X capi-harness` | yes | green; gap 1 |
| 06-10-T2 | 10 | 9 | ABI-02, ABI-04 | T-06-18, T-06-19 | A stale handle is refused | integration | `T -p uno-capi --test capi && T -p uno-meta && X capi-header-check` | yes | green |
| 06-10-T3 | 10 | 9 | ABI-02, ABI-04, APP-01 | T-06-17, T-06-19 | No live handle is left | C | `X capi-readiness-gate && X capi-harness && T -p uno-capi && X capi-header-check` | yes | green |
| 06-11-T1 | 11 | 1 | RES-06, XAML-07 | T-06-20 | An entry without an owner fails | gate | `T -p xtask corpus_unknowns && X corpus-unknowns --check` | yes | green |
| 06-11-T2 | 11 | 1 | RES-06 | T-06-21 | The override names who accepted it | gate, record | `X corpus-unknowns --check` | yes | green |
| 06-12-T1 | 12 | 1 | XAML-04, RES-07 | T-06-22 | `ported` needs a passing test | gate | `T -p uno-xaml --test dictionary && X port-status --check` | yes | green |
| 06-12-T2 | 12 | 1 | XAML-04, RES-06 | T-06-22 | same | gate | same | yes | green |
| 06-13-T1 | 13 | 1 | APP-01, XAML-04 | T-06-23 | A raise is tied to a measurement | record | the greps on `size-budget.toml` in its verify block | yes | green |
| 06-13-T2 | 13 | 1 | APP-01, XAML-04 | T-06-23 | same | gate | `X size` and the grep on `TOOLCHAIN.md` | yes | green |
| 06-14-T1 | 14 | 2 | APP-05, RES-06 | T-06-24 | `ported` needs a passing test | gate | `T -p uno-element --test flyout && X port-status --check` | yes | green |
| 06-14-T2 | 14 | 2 | APP-05, RES-06 | T-06-24 | same | gate | `T -p uno-element --test flyout --test theme_flip --test tool_tip && X port-status --check` | yes | green |

*Status: pending, green, red or flaky. "Green; gap N": the command passes, but it does not test everything that the requirement names.*

Where the results come from:

- **Local gate run of 2026-12-28, 19:01 to 19:15**, on the code of `25829921`; later commits change no code. Workspace: 5914 passed, 0 failed, 1 ignored (a doc example in `control_template.rs`). Compiled theme: 496 passed. Compiled catalog: 110 passed. Header check, readiness gate, corpus-unknowns, template contract, image-diff (84 images) and size (6,931,456 of 7,119,974 bytes) pass.
- **[CI run 52421487658](https://github.com/kazo0/uno-rust/actions/runs/52421487658)** on `7945ad94` (`main`) passed every job. It is the evidence for `capi-harness`, which has no local log, for the gates that print nothing when they pass (stub-gate, core-purity, xaml-strict, port-status, api-gen), and for the readiness gate on Linux.
- This audit read logs, tests and code. It ran no build and no test.

## Success Criteria

| Criterion | Tasks | Covered |
|---|---|---|
| 1. AppBarButton and Button load, states change | 06-09-T1, 06-09-T3 | Yes. Focus is tested through the focus-visual setters, because the pinned template has no Focused state. |
| 2. Corpus parses, prefixes resolve per platform, ranked unknowns | 06-03, 06-09-T2, 06-11 | In part: gap 3. The corpus was narrowed by the owner (`06-11-sc2-scope-override.md`). |
| 3. Positioned errors, strict gate | 06-05 | Yes |
| 4. Launch, resources, `x:Uid`, `x:Load`, app services | 06-06, 06-07, 06-08 | Yes |
| 5. C program | 06-10 | Yes. The criterion names only the measure callback; ABI-02 names more (gap 1). |

## Wave 0 Requirements

- [x] `crates/uno-xaml/` with parser tests (06-01)
- [x] `crates/uno-theme-fluent/` with the vendored corpus and its README (06-09)
- [x] `tools/xtask/src/corpus_unknowns.rs` and `tracking/xaml-unknowns-baseline.txt` (06-09, 06-11)
- [x] Strict XAML check: `cargo xtask xaml-strict` (06-05)
- [x] `tests/c/readiness_gate.c`, its xtask command and the step in the `capi` job (06-10)
- [x] `tests/c/capi_harness.c`: Button is expected to activate, `not_activatable` uses another type (06-09)
- [x] `crates/uno-appmodel/` with tests (06-07, 06-08)
- [x] `api/sources/overrides.json` has the APP-05 types; `api-gen check` passes (06-07, 06-08)

## Coverage Gaps

All three are escalated to the owner. This audit wrote no tests and changed no code.

| # | Requirement | Behaviour without a test | What exists today | Suggested test and command |
|---|-------------|--------------------------|-------------------|----------------------------|
| 1 | ABI-02 | A host subclass gets its **arrange** callback with the final rectangle, and the size it returns is used. It gets its **property-changed** callback, and the hook of the base class still runs. Plan 06-10 also promises the **unhandled-exception** callback of an Application subclass. | The tests and the C gate fill only the slots measure, apply-template and launched. `UNO_SLOT_ARRANGE_OVERRIDE`, `UNO_SLOT_ON_PROPERTY_CHANGED` and `UNO_SLOT_UNHANDLED_EXCEPTION` appear in no test. `change_callback_receives_handle_and_property` tests a subscription on one object, which is another path. The trampolines exist in `crates/uno-capi/src/foreign_class.rs`; by reading, nothing is wrong with them. | `crates/uno-capi/tests/capi.rs`, three tests named `foreign_class_*`: `cargo test -p uno-capi --test capi foreign_class` |
| 2 | RES-06 | The **density styles** can be used: `DensityStyles/Compact.xaml` loads from its `ms-appx:///` URI, and merged into the app resources it replaces values such as `TextControlThemeMinHeight` (24) and `ListViewItemMinHeight` (32). | `every_vendored_file_parses_under_the_default_profile` parses both files and creates no object. `build.rs` keeps them out of the merged theme on purpose, so no other test reaches them. | `crates/uno-theme-fluent/tests/corpus.rs`: `cargo test -p uno-theme-fluent --test corpus compact_density` |
| 3 | XAML-03 | A **browser build** resolves `wasm:` and `not_wasm:` for the browser. | The rules of both profiles are tested, but each test passes the profile itself. `PlatformProfile::current()` (`crates/uno-xaml/src/namespace.rs:96`) always returns `SkiaDesktop`, and no host sets another one. By reading the code, this is a defect: in the browser, `XamlReader.Load` would keep `desktop:` content and drop `wasm:` content. The test would fail today. No page of the catalog or of the theme uses these prefixes, so only app markup is affected. Plan 06-03 promised the profile as "available for Phase 10", and Phase 10 did not connect it. | A new case in `tools/wasm/test.mjs` that loads markup with both prefixes in the browser, for example `node tools/wasm/test.mjs catalog --case platform-prefixes`. It needs a fix in `namespace.rs` first. |

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Text copied in the app reaches the Windows clipboard and back | APP-05 | A test would replace the clipboard of the developer. The core side is tested with fake host calls. No record of a manual check on Desktop was found; the one in `10-UAT.md` is for the browser. | Start the Desktop catalog, page TextInput. Copy text and paste it into Notepad, then the other way round, with an emoji in the text. |
| `Launcher.LaunchUriAsync` opens the browser | APP-05 | A test would open a browser window. Validation of the URI and the host call are tested. | Call it with an `https:` URI from a Desktop app. |

## Limits Not Counted as Gaps

No requirement of this phase names these behaviours, or the owner accepted them:

- **Accepted by the owner in `06-UAT.md`:** the list of unsupported APP-05 members; live objects return to a start value instead of zero; xaml-strict does not build the lazy entries of the merged theme (WR-08); a prefix inside an attribute value uses the first declaration in the document (WR-05).
- **Open in the milestone audit:** no host reports a DPI change to `DisplayInformation` (N12), so its event never fires outside tests; errors in deferred XAML are kept with their position, but only tests read them (W11).
- **Old entries in the unknowns baseline:** 9 of the 89 names still carry the class of phase 7 or 8, and both phases are finished. The gate checks only that a class is valid. One of the names is a type: `CornerRadiusToThicknessConverter`. No plan ported it, and no record moves it to v2. The theme defines six resources with it, and no other theme file uses them.
- **Not recorded elsewhere:** `ApplicationData.LocalSettings` and `RoamingSettings` live in memory and are lost when the app closes. Uno saves them. Only a comment in `application_data.rs` says so; there is no deviation record.

## Validation Sign-Off

- [x] All tasks have an automated verify (37 of 39; the other two are decisions)
- [x] No three tasks in a row without one
- [x] Wave 0 covers all missing references
- [x] No watch-mode flags
- [x] Feedback under 300 s with the commands above. The whole `uno-theme-fluent` crate, which plan 06-09 ran, now takes longer: its test programs add up to 576 s, because later phases added tests to it.
- [ ] `nyquist_compliant: true` set in frontmatter. It stays `false` because of gaps 1 to 3.

**Approval:** validated 2026-12-29, partial; the owner decides on the three gaps

## Validation Audit 2026-12-29

| Metric | Count |
|---|---|
| Gaps found | 3 |
| Resolved | 0 |
| Escalated | 3 |

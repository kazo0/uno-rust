---
phase: "9"
slug: "xaml-compiler-and-theme-trimming"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: validated
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-19"
---

# Phase 9 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (Rust workspace) |
| **Config file** | `Cargo.toml` (workspace) |
| **Quick run command** | `cargo test -p uno-xaml -p uno-xamlc` |
| **Full suite command** | `cargo test --workspace && cargo xtask xaml-check && cargo xtask stub-gate && cargo xtask core-purity` |
| **Estimated runtime** | Quick: about 1 min on this PC, plus the rebuild. Workspace tests with the build: about 6 min on this PC with the test programs side by side, 15 min 50 s on the CI Windows runner. |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p uno-xaml -p uno-xamlc`
- **After every plan wave:** Run `cargo test --workspace && cargo xtask xaml-check`
- **Before `/gsd:verify-work`:** Full suite must be green
- **Max feedback latency:** 300 seconds per task; dist size builds, full golden-matrix renders and the full workspace suite run at wave end and in CI (09-15, 09-07 `<verification>`)

---

## Per-Task Verification Map

Filled by the planner from each PLAN.md task's `<verify>` block; every task carries an `<automated>` command plus `<fails_when>`.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 09-01-T1 | 09-01 | 1 | XAML-06 | T-9-01 | parse limits kept | integration | `cargo test -p uno-xamlc --test ir_equivalence` | ✅ | ✅ green |
| 09-01-T2 | 09-01 | 1 | XAML-06 | T-9-03 | narrow public surface; production options compared | integration | `cargo test -p uno-xamlc --test ir_equivalence && cargo test -p uno-theme-fluent` | ✅ | ✅ green |
| 09-01-T3 | 09-01 | 1 | XAML-06 | T-9-02 | — | unit | `cargo test -p uno-xaml --test parse && cargo xtask port-status --check` | ✅ | ✅ green |
| 09-02-T1 | 09-02 | 2 | XAML-05 | T-9-07, T-9-09 | drift gate, init hook | integration | `cargo test -p uno-xamlc --test emit_pages && cargo xtask xaml-check` | ✅ | ✅ green |
| 09-02-T2 | 09-02 | 2 | XAML-05 | T-9-06, T-9-08 | identifier/literal escaping | integration | `cargo test -p uno-xamlc && cargo xtask xaml-check` | ✅ | ✅ green |
| 09-08-T1..T3 | 09-08 | 2 | XAML-06 | T-9-04, T-9-05 | recorded dispositions | integration | `cargo test -p uno-xaml --test repeater_templates && cargo xtask port-status --check` | ✅ | ✅ green |
| 09-03-T1 | 09-03 | 3 | XAML-05 | T-9-12 | live ThemeResource | integration | `cargo test -p uno-xamlc --test templates` | ✅ | ✅ green |
| 09-03-T2 | 09-03 | 3 | XAML-05 | — | — | integration | `cargo test -p uno-xamlc --test templates && cargo xtask xaml-check` | ✅ | ✅ green |
| 09-14-T1..T2 | 09-14 | 4 | XAML-05 | T-9-35 | — | integration | `cargo test -p uno-xamlc --test ported_pages && cargo xtask port-status --check` | ✅ | ✅ green |
| 09-10-T1 | 09-10 | 5 | XAML-05 | T-9-30 | typed extension emission | integration | `cargo test -p uno-xamlc --test markup` | ✅ | ✅ green |
| 09-10-T2 | 09-10 | 5 | XAML-05 | T-9-17 | — | integration | `cargo test -p uno-xamlc --test ported_uris && cargo test -p uno-styling` | ✅ | ✅ green |
| 09-04-T1 | 09-04 | 6 | XAML-05 | T-9-15, T-9-18 | no pointer deref in trampolines | integration | `cargo test -p uno-xamlc --test events` | ✅ | ✅ green |
| 09-04-T2 | 09-04 | 6 | XAML-05 | T-9-15 | — | integration | `cargo test -p uno-xamlc --test ported_events` | ✅ | ✅ green |
| 09-11-T1 | 09-11 | 7 | XAML-05 | T-9-16 | no silent fallback | integration | `cargo test -p uno-xamlc --test build_modes` | ✅ | ✅ green |
| 09-11-T2 | 09-11 | 7 | XAML-05 | T-9-31 | no cross-profile reuse | integration | `cargo test -p uno-xamlc --test build_modes` | ✅ | ✅ green |
| 09-11-T3 | 09-11 | 7 | XAML-05 | T-9-16 | — | unit | `cargo test -p uno-xamlc --test diagnostics && cargo xtask port-status --check` | ✅ | ✅ green |
| 09-16-T1 | 09-16 | 8 | XAML-05 | T-9-10, T-9-11 | corpus parity | integration | `cargo test -p uno-theme-fluent --features compiled --test compiled_theme` | ✅ | ✅ green |
| 09-16-T2 | 09-16 | 8 | XAML-05 | T-9-37 | — | integration/pixel | `cargo test -p uno-theme-fluent --features compiled && cargo xtask template-contract --check` | ✅ | ✅ green |
| 09-09-T1..T3 | 09-09 | 9 | XAML-05 | T-9-13, T-9-14 | — | integration | `cargo test -p uno-xamlc --test ported_resources && cargo xtask port-status --check` | ✅ | ✅ green |
| 09-05-T1 | 09-05 | 10 | BIND-03 | T-9-19, T-9-21 | typed path emission | unit/integration | `cargo test -p uno-xamlc --test xbind` | ✅ | ✅ green |
| 09-05-T2 | 09-05 | 10 | BIND-03 | T-9-19 | — | unit | `cargo test -p uno-xamlc --test xbind_parser && cargo xtask port-status --check` | ✅ | ✅ green |
| 09-12-T1..T3 | 09-12 | 11 | BIND-03 | T-9-20, T-9-22 | no borrow across callbacks | integration | `cargo test -p uno-xamlc --test xbind` | ✅ | ✅ green |
| 09-13-T1..T2 | 09-13 | 12 | BIND-03 | T-9-33, T-9-34 | slot-id observer contexts | integration | `cargo test -p uno-xamlc --test xbind_templates` | ✅ | ✅ green |
| 09-13-T3 | 09-13 | 12 | BIND-03 | — | — | integration | `cargo test -p uno-xamlc --test ported_xbind && cargo xtask port-status --check` | ✅ | ✅ green |
| 09-06-T1..T2 | 09-06 | 13 | XAML-05 | T-9-23 | missing unit/key = build error | integration/pixel | `cargo test -p uno-xamlc --test theme_units && cargo test -p uno-xamlc --features whole-theme --test theme_units` | ✅ | ✅ green; `whole-theme` only at `e6f2b28c` |
| 09-15-T1..T2 | 09-15 | 14 | XAML-05 | T-9-25 | default build unchanged | integration | `cargo test -p uno-xamlc --test emit_pages --test catalog_regressions && cargo test -p catalog --features compiled --test compiled_reachability && cargo test -p catalog --features whole-theme --test compiled_reachability` | ✅ | ✅ green; `whole-theme` only at `e6f2b28c` |
| 09-15-T3 | 09-15 | 14 | XAML-05 | T-9-24, T-9-36 | no published claim; no corpus XAML in by-use binary | unit/size | `cargo test -p xtask size_report && cargo test -p uno-xamlc --test size_report` (wave end: `cargo xtask size-report --check`) | ✅ | ✅ green |
| 09-07-T1..T2 | 09-07 | 15 | XAML-05, XAML-06 | T-9-26, T-9-27 | frozen tolerance | golden | `cargo test -p xtask image_diff && cargo test -p catalog --test goldens_catalog && cargo test -p catalog --features compiled --test goldens_catalog --test compiled_theme_flip && cargo xtask image-diff --compare-dirs target/golden-candidates-compiled target/golden-candidates --only=catalog- && cargo test -p uno-xamlc --test ir_equivalence` | ✅ | ✅ green |
| 09-07-T3 | 09-07 | 15 | XAML-05, XAML-06 | T-9-28, T-9-29 | CI gates | gate | `cargo xtask port-status --check --closed-phase phase9` (wave end: full workspace with `--test-log`) | ✅ | ✅ green |
| 09-17-T1 | 09-17 | 1 | XAML-05 | T-9-38 | framework-created controls get their unit | pixel | `cargo test -p catalog --features compiled --test compiled_popups` | ✅ | ✅ green |
| 09-17-T2 | 09-17 | 1 | XAML-05 | T-9-38, T-9-39, T-9-41 | the table matches the source in both directions | integration | `cargo test -p uno-xamlc --test created_controls --test theme_units --test size_report` | ✅ | ✅ green |
| 09-17-T3 | 09-17 | 1 | XAML-05, BIND-03 | T-9-40 | unknown keys still fail | integration | `cargo test -p uno-xamlc --test parity --test theme_units` | ✅ | ✅ green |
| 09-18-T1 | 09-18 | 1 | BIND-03 | T-9-42 | no borrow while a handler runs | integration | `cargo test -p uno-element --test loading_event --test loaded_order` | ✅ | ✅ green |
| 09-18-T2 | 09-18 | 1 | BIND-03 | T-9-42, T-9-43 | one raise per stay | integration | `cargo test -p uno-element -p uno-props` | ✅ | ✅ green |
| 09-19-T1 | 09-19 | 1 | XAML-05, XAML-06 | T-9-44, T-9-45 | refused handler is a positioned error | integration | `cargo test -p uno-xaml --test loader_events --test loader --test templates` | ✅ | ✅ green |
| 09-19-T2 | 09-19 | 1 | XAML-06 | T-9-46 | a comparison of nothing fails | unit | `cargo test -p xtask image_diff` | ✅ | ✅ green |
| 09-20-T1 | 09-20 | 2 | XAML-05, BIND-03 | T-9-47 | same value as the loader | integration | `cargo test -p uno-xamlc --test parity --test ported_resources` | ✅ | ✅ green |
| 09-20-T2 | 09-20 | 2 | XAML-05 | T-9-47, T-9-48 | refused paths fail the build | integration | `cargo test -p uno-xamlc --test parity --test diagnostics --test ported_uris && cargo test -p uno-xaml --test resources` | ✅ | ✅ green |
| 09-20-T3 | 09-20 | 2 | BIND-03 | T-9-47 | names released on unload | integration | `cargo test -p uno-xamlc --test xbind` | ✅ | ✅ green |
| 09-21-T1 | 09-21 | 3 | XAML-05 | T-9-16, T-9-49 | uncompiled Source fails the build | integration | `cargo test -p uno-xamlc --test build_modes --test diagnostics --test ported_resources` | ✅ | ✅ green |
| 09-21-T2 | 09-21 | 3 | XAML-05 | T-9-50, T-9-52 | positioned reports, no panic | integration | `cargo test -p uno-xamlc --test build_modes --test parity --test theme_units --test ported_resources --test markup && cargo test -p uno-theme-fluent --features compiled` | ✅ | ✅ green |
| 09-21-T3 | 09-21 | 3 | XAML-05 | T-9-51 | only stale generated files are removed | integration | `cargo test -p uno-xamlc` | ✅ | ✅ green |
| 09-22-T1 | 09-22 | 4 | BIND-03 | T-9-53, T-9-54, T-9-55 | no write-back before Loading, no leaked slot | integration | `cargo test -p uno-xamlc --test xbind --test xbind_templates --test ported_xbind --test events --test parity` | ✅ | ✅ green |
| 09-22-T2 | 09-22 | 4 | BIND-03 | T-9-53 | broken converters are recorded | integration | `cargo test -p uno-xamlc --test xbind --test xbind_templates --test diagnostics` | ✅ | ✅ green |
| 09-22-T3 | 09-22 | 4 | BIND-03 | — | — | integration | `cargo test -p uno-xamlc --test ported_xbind && cargo test -p xtask port_status` | ✅ | ✅ green |
| 09-23-T1 | 09-23 | 6 | XAML-05, XAML-06 | T-9-56 | one exact handler name | integration/pixel | `cargo test -p catalog --test catalog_pages && cargo test -p catalog --features compiled --test compiled_reachability --test compiled_theme_flip --test compiled_popups` | ✅ | ✅ green |
| 09-23-T2 | 09-23 | 6 | XAML-05, XAML-06, BIND-03 | T-9-57 | evidence from one clean commit | gate | `set -o pipefail; cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log && cargo xtask port-status --check --test-log target/test.log --closed-phase phase1 --closed-phase phase2 --closed-phase phase3 --closed-phase phase4 --closed-phase phase5 --closed-phase phase6 --closed-phase phase7 --closed-phase phase8 --closed-phase phase9` | ✅ | ✅ green |
| 09-23-T3 | 09-23 | 6 | XAML-05 | T-9-57 | records match the code | gate | `(P=.planning/phases/09-xaml-compiler-and-theme-trimming; for id in $(seq 38 64); do grep -q "^. T-9-$id " $P/09-SECURITY.md \|\| exit 1; done; for p in $(seq 17 26); do grep -q "^. 09-$p-T" $P/09-VALIDATION.md \|\| exit 1; done; ! grep -qE "^. T-9-16 .*[*][*]open" $P/09-SECURITY.md)` | ✅ | ✅ green |
| 09-24-T1 | 09-24 | 2 | BIND-03 | T-9-58, T-9-59 | one raise per frame | integration | `cargo test -p uno-host-headless --test loaded_after_layout && cargo test -p uno-element -p uno-props` | ✅ | ✅ green |
| 09-24-T2 | 09-24 | 2 | BIND-03 | T-9-58, T-9-59, T-9-60 | — | integration | `cargo test -p uno-host-headless -p uno-host-win32 -p uno-host-wasm -p uno-capi && cargo xtask capi-header-check` | ✅ | ✅ green |
| 09-25-T1 | 09-25 | 3 | BIND-03 | T-9-61 | one pass over a snapshot | integration | `cargo test -p uno-anim && cargo test -p uno-element` | ✅ | ✅ green |
| 09-25-T2 | 09-25 | 3 | BIND-03 | T-9-62 | no reference changed | golden | `cargo test -p uno-host-headless --tests -- golden && cargo test -p hello --test combined -- golden && cargo test -p catalog --test goldens_catalog && cargo xtask image-diff --all` | ✅ | ✅ green |
| 09-26-T1 | 09-26 | 5 | BIND-03 | T-9-63 | one write per edit | integration | `cargo test -p uno-xamlc --test ported_xbind && cargo test -p uno-binding` | ✅ | ✅ green |
| 09-26-T2 | 09-26 | 5 | BIND-03 | T-9-63, T-9-64 | no edit lost on leave | integration | `cargo test -p uno-element && cargo test -p uno-binding -p uno-xaml -p uno-capi` | ✅ | ✅ green |
| 09-27-T1 | 09-27 | 7 | XAML-05 | T-9-69 | refused items stop the build or are recorded | integration | `cargo test -p uno-xamlc --test parity --test build_modes --test templates --test emit_pages` | ✅ | ✅ green |
| 09-27-T2 | 09-27 | 7 | XAML-05 | T-9-69 | a refused literal never panics the page | integration | `cargo test -p uno-xamlc --test parity --test build_modes --test markup --test emit_pages && cargo test -p uno-props` | ✅ | ✅ green |
| 09-27-T3 | 09-27 | 7 | XAML-05 | T-9-70, T-9-71 | a Source names the same file as at run time | integration | `cargo test -p uno-xamlc -p uno-theme-fluent && cargo test -p uno-xaml -p uno-props` | ✅ | ✅ green |
| 09-28-T1 | 09-28 | 7 | XAML-05 | T-9-66 | handlers can run on a half-built page | integration | `cargo test -p uno-xamlc --test parity --test events --test ported_events --test xbind --test xbind_templates --test ported_xbind` | ✅ | ✅ green |
| 09-28-T2 | 09-28 | 7 | BIND-03 | T-9-65, T-9-66 | refused app data is recorded, no panic | integration | `cargo test -p uno-xamlc --test xbind --test xbind_templates --test ported_xbind --test events` | ✅ | ✅ green |
| 09-28-T3 | 09-28 | 7 | BIND-03 | T-9-67, T-9-68 | no edit lost, none written after stop_tracking | integration | `cargo test -p uno-xamlc -p uno-theme-fluent && cargo test -p uno-binding -p uno-xaml` | ✅ | ✅ green |
| 09-29-T1 | 09-29 | 8 | XAML-05 | T-9-65, T-9-66, T-9-69, T-9-50 | no handler can panic a page while it is built | integration | `cargo test -p uno-xamlc` | ✅ | ✅ green |
| 09-29-T2 | 09-29 | 8 | BIND-03 | T-9-67 | one write per edit | integration | `cargo test -p uno-xamlc -p uno-theme-fluent -p uno-xaml` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

Where the results come from:

- **09-01 to 09-26:** [CI run 51968966671](https://github.com/kazo0/uno-rust/actions/runs/51968966671) on `5ce38f2a` passed every job. Its code is that of `e6f2b28c`, where 09-23 ran the same checks on this PC. Not in that run: the `whole-theme` commands of 09-06 and 09-15, which last ran on `e6f2b28c`. 09-27 changed the theme selection after that.
- **09-27 and 09-28:** a local run of the finished phase on `641109a3`, with both plans merged. No CI run contains them yet. Every test program of the workspace exited 0: 5,053 passed, 0 failed, 1 ignored. That includes 304 tests of uno-xamlc, 229 of uno-xaml, 185 of uno-theme-fluent, 122 of uno-props and 120 of uno-binding. With `--features compiled`, 84 catalog tests and 185 uno-theme-fluent tests passed. 65 compiled images match the loader images and 84 images match the Uno goldens, 0 failed. The logs of `size`, `port-status`, clippy, `xaml-check`, `core-purity` and `stub-gate` have no error. They do not contain the exit codes. The run first wrote a new `baseline/theme-size-09.json`, and `size-report --check` compared with that file, not with the committed one. It measured 10,479,104 bytes by use and 10,937,344 bytes for the whole theme. The same run covers the earlier plans again, except for the `whole-theme` commands, `template-contract --check` (09-16-T2) and `capi-header-check` (09-24-T2). The last two last passed in the CI run above. The commands of the six rows were not run one by one; their test programs are part of this run.
- **09-29:** the same local run was repeated on `96390b3c` with 09-29 merged: 5,069 passed, 0 failed, 1 ignored; compiled catalog 84 and compiled theme 185 passed; 65 and 84 image comparisons passed. The `whole-theme` commands passed on the code of 09-29 (24 and 6 tests). Gap 7 is closed by 09-29.
- **Test names:** the 77 test functions that the summaries name in their coverage lists exist and passed at `641109a3`. All test files of this map exist.

---

## Wave 0 Requirements

- [x] `crates/uno-xamlc` crate skeleton and IR-equality test harness (09-01 Task 1, `71b4aefa`)
- [x] `cargo xtask xaml-gen` / `xaml-check` gate wired into CI (09-02 Task 1; `ci.yml`, step "XAML compiler drift check")
- [ ] Each later test file is created by the tracer task of the plan that owns it (see map above). **Not true as written.** Each file was created by its own plan, but ten by a later task: `ported_events`, `ported_uris`, `ported_xbind`, `xbind_parser`, `diagnostics`, `catalog_regressions`, `size_report`, `created_controls` and `parity` of uno-xamlc, and `compiled_theme_flip` of the catalog. No file is missing.

*Existing test infrastructure (cargo test, xtask gates, image-diff, template-contract) covers the rest.*

---

## Coverage Gaps

XAML-06 has no gap: `ir_equivalence` compares both backends on the fixtures, the catalog pages and the whole corpus. XAML-05 and BIND-03 are covered in part. These behaviours have no automated test, or none that runs regularly:

| # | Requirement | Behaviour | What exists today |
|---|-------------|-----------|-------------------|
| 1 | XAML-05 (D-13) | Every construct that the loader takes compiles to the same result or is refused with a position | Tests for the forms that were written down or reported. No test runs a broad set of pages through both backends. 09-VERIFICATION found four open cases that way with 37 pages of its own, which are not in the repository. |
| 2 | XAML-05 (D-13) | A refused literal on an element that the compiler cannot create, such as `Width="-5"` on an app type derived from `Control`, or on a property of a type of the compile set | By reading the code: the error is recorded as `<unknown>`, line 0, and the loader gives the position. `a_literal_that_a_handler_refuses_is_reported` runs the same report, but only for a handler that refuses. |
| 3 | XAML-05 | A `<StaticResource/>` item that fails inside a template | By reading the code, the loader leaves out the items after it and the compiled page keeps them. `a_static_resource_item_that_fails_is_recorded` runs a page only. |
| 4 | XAML-05 | Same template parts in both backends for the items of a left-pane `NavigationView` | The compiled build has `ExpandCollapseChevron` and `InfoBadgePresenter`, the loader build does not (09-VERIFICATION). No pixel differs, so the image comparison cannot see it. There is no deviation record. |
| 5 | XAML-05 (D-09) | The `whole-theme` build | `theme_units` and `compiled_reachability` with `--features whole-theme` are run by hand. CI only builds and measures that catalog (`size-report --check`). |
| 6 | BIND-03 | `{x:Bind}` on an event, a function call, and `UpdateSourceTrigger=Explicit` inside a `DataTemplate` with `x:DataType` | By reading the code, the compiler refuses all three, and the 09-13 deviation record says that they belong to the page. Uno has a test page with a method call in a template (`Binding_TypeCast_DataTemplate.xaml` at `2644c82a6f`); WinUI was not checked. No test here has such markup, so neither the error nor its position is checked. |
| 7 | BIND-03 | A focused two-way target that is removed and added again within one dispatcher pass | The edit is written twice; WinUI writes once (09-28-SUMMARY). `a_page_that_returns_writes_each_edit_once` runs the dispatcher in between. |
| 8 | BIND-03 | Leaving the tree, items 3 and 4 of `tracking/deviations/09-26-binding-lost-focus.md`: a `NumberBox` that has not committed its text; `clear_value` on the bound property; an edit inside a control, or after a window was activated again, that is removed within one dispatcher pass | The record says that these cases follow from the code and have no test. For the `NumberBox`, x:Bind writes the old value and `{Binding}` writes nothing. In the other cases the edit is not written on leaving. |
| 9 | BIND-03 | The behaviour that Uno's own x:Bind tests check, `src/Uno.UI.UnitTests/Windows_UI_Xaml_Data/xBindTests/Given_xBind_*.cs` at `2644c82a6f` (79 test methods on compiled pages) | Uno's two x:Bind parser suites are ported. These five files have no inventory in `tracking/upstream-tests`, and no record of the phase says why. The project's own tests cover many of the same behaviours, but the two sets were not compared. |

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| The `whole-theme` build passes the theme tests (gap 5) | XAML-05 | No CI job has the feature | `cargo test -p uno-xamlc --features whole-theme --test theme_units && cargo test -p catalog --features whole-theme --test compiled_reachability` |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies (73 of 73)
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references (none is missing)
- [x] No watch-mode flags
- [x] Feedback latency < 300s, for the quick command and the commands of a task on this PC (see below)
- [ ] `nyquist_compliant: true` set in frontmatter. It stays `false` because of the gaps above.

**Latency.** No run recorded a whole command from edit to result, so this adds up recorded parts:

- **Quick command:** the test programs of uno-xaml and uno-xamlc took 12 s and 55 s on this PC, while others ran beside them. Rebuilding the test programs of one crate took 18 to 52 s in the recorded runs, and those of the whole workspace 3 min 10 s.
- **Longest task commands:** the four catalog suites of 09-23-T1 ran for about 106 s. The compiled catalog took 34 s to build. The two reachability runs of 09-15 took 42 s and 69 s. `cargo test -p uno-theme-fluent --features compiled` took 87 s with its build.
- **On the CI Windows runner** some rows can take longer than the limit: uno-theme-fluent alone ran for 272 s there.
- **Not counted, because they are gates for the end of a wave or phase:** 09-07 and 09-25-T2, which render images (about 5 and 3 min on the CI runner), and 09-23-T2, the full suite.

**Approval:** pending. The owner decides whether the gaps are accepted or get tests.

## Validation Audit 2026-12-26

| Metric | Count |
|---|---|
| Gaps found | 9 |
| Resolved | 0 |
| Escalated | 9 |

Escalated means reported to the owner: this audit wrote no tests. Only gap 5 is under Manual-Only.

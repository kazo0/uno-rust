---
phase: "9"
slug: "xaml-compiler-and-theme-trimming"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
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
| **Estimated runtime** | ~300 seconds |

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
| 09-08-T1..T3 | 09-08 | 2 | XAML-06 | T-9-04 | recorded dispositions | integration | `cargo test -p uno-xaml --test repeater_templates && cargo xtask port-status --check` | ✅ | ✅ green |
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
| 09-06-T1..T2 | 09-06 | 13 | XAML-05 | T-9-23 | missing unit/key = build error | integration/pixel | `cargo test -p uno-xamlc --test theme_units && cargo test -p uno-xamlc --features whole-theme --test theme_units` | ✅ | ✅ green |
| 09-15-T1..T2 | 09-15 | 14 | XAML-05 | T-9-25 | default build unchanged | integration | `cargo test -p uno-xamlc --test emit_pages && cargo test -p catalog --features compiled --test compiled_reachability` | ✅ | ✅ green |
| 09-15-T3 | 09-15 | 14 | XAML-05 | T-9-24, T-9-36 | no published claim; no corpus XAML in by-use binary | unit/size | `cargo test -p xtask size_report && cargo test -p uno-xamlc --test size_report` (wave end: `cargo xtask size-report --check`) | ✅ | ✅ green |
| 09-07-T1..T2 | 09-07 | 15 | XAML-05, XAML-06 | T-9-26, T-9-27 | frozen tolerance | golden | `cargo xtask image-diff --compare-dirs target/golden-candidates-compiled target/golden-candidates --only=catalog-` (renders at wave end) | ✅ | ✅ green |
| 09-07-T3 | 09-07 | 15 | XAML-05, XAML-06, BIND-03 | T-9-28 | CI gates | gate | `cargo xtask port-status --check --closed-phase phase9` (wave end: full workspace with `--test-log`) | ✅ | ✅ green |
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
| 09-23-T2 | 09-23 | 6 | XAML-05, XAML-06, BIND-03 | T-9-57 | evidence from one clean commit | gate | `cargo test --workspace --no-fail-fast, then cargo xtask port-status --check --test-log target/test.log with the nine closed phases` | ✅ | ✅ green |
| 09-23-T3 | 09-23 | 6 | XAML-05 | T-9-57 | records match the code | gate | `the two grep loops of 09-23-PLAN Task 3` | ✅ | ✅ green |
| 09-24-T1 | 09-24 | 2 | BIND-03 | T-9-58, T-9-59 | one raise per frame | integration | `cargo test -p uno-host-headless --test loaded_after_layout && cargo test -p uno-element -p uno-props` | ✅ | ✅ green |
| 09-24-T2 | 09-24 | 2 | BIND-03 | T-9-58, T-9-59, T-9-60 | — | integration | `cargo test -p uno-host-headless -p uno-host-win32 -p uno-host-wasm -p uno-capi && cargo xtask capi-header-check` | ✅ | ✅ green |
| 09-25-T1 | 09-25 | 3 | BIND-03 | T-9-61 | one pass over a snapshot | integration | `cargo test -p uno-anim && cargo test -p uno-element` | ✅ | ✅ green |
| 09-25-T2 | 09-25 | 3 | BIND-03 | T-9-62 | no reference changed | golden | `cargo xtask image-diff --all` | ✅ | ✅ green |
| 09-26-T1 | 09-26 | 5 | BIND-03 | T-9-63 | one write per edit | integration | `cargo test -p uno-xamlc --test ported_xbind && cargo test -p uno-binding` | ✅ | ✅ green |
| 09-26-T2 | 09-26 | 5 | BIND-03 | T-9-63, T-9-64 | no edit lost on leave | integration | `cargo test -p uno-element && cargo test -p uno-binding -p uno-xaml -p uno-capi` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

Where the results come from:

- **09-01 to 09-16:** [CI run 51727200568](https://github.com/kazo0/uno-rust/actions/runs/51727200568) on `8827d295`, which passed. It did not run `theme_units` with `whole-theme` (09-06) or `compiled_reachability` (09-15). Those two passed locally on `e6f2b28c`.
- **09-17 to 09-26:** a local run on `e6f2b28c` with a clean tree, listed in 09-23-SUMMARY. No CI run contains these plans yet.

---

## Wave 0 Requirements

- [ ] `crates/uno-xamlc` crate skeleton and IR-equality test harness (09-01 Task 1)
- [ ] `cargo xtask xaml-gen` / `xaml-check` gate wired into CI (09-02 Task 1)
- [ ] Each later test file is created by the tracer task of the plan that owns it (see map above)

*Existing test infrastructure (cargo test, xtask gates, image-diff, template-contract) covers the rest.*

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| *(none)* | — | — | — |

*All phase behaviors have automated verification.*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending

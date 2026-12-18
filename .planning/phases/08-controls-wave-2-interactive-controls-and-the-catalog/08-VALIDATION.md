---
phase: "08"
slug: "controls-wave-2-interactive-controls-and-the-catalog"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-18"
---

# Phase 8 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `#[test]` (integration tests in `crates/*/tests/*.rs`, `apps/catalog/tests/*.rs`) |
| **Config file** | none. CI: `.github/workflows/ci.yml` |
| **Quick run command** | `cargo test -p uno-element --test <file>` / `cargo test -p catalog --test <file>` |
| **Full suite command** | `cargo test --workspace --no-fail-fast 2>&1 \| tee target/test.log && cargo xtask port-status --check --test-log target/test.log` |
| **Estimated runtime** | ~10–20 minutes for the full workspace suite (Phase 7 precedent); per-target quick run seconds |

---

## Sampling Rate

- **After every task commit:** touched test target(s) + `cargo xtask stub-gate` + `cargo clippy -p uno-element --all-targets -- -D warnings`
- **After every plan wave:** full suite + `cargo xtask port-status --check --test-log target/test.log` + `cargo run -p api-gen -- check` + `cargo xtask capi-header-check` + `cargo xtask image-diff --all` (once catalog goldens exist)
- **Before `/gsd:verify-work`:** Full suite must be green; no `awaiting:phase8` rows left; all catalog pages in the golden matrix rendered and diffed; `tracking/deviations` updated (text-input Uno source, any HC/text-scale deviation, A11Y-02/A11Y-03 scope note)
- **Max feedback latency:** 300 seconds (per-task quick run)

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 08-01..08-07 | 01-07 | TBD | CTRL-02 | — | Control behaviour, parts/states, peers, ported Uno tests | integration (per family) | `cargo test -p uno-element --test buttons` / `range` / `text_input` / `selectors` / `dropdowns` / `flyouts` / `commands` | ❌ W0 | ⬜ pending |
| 08-03 | 03 | TBD | CTRL-02 | T-08-01 | Text editing, caret/selection/clipboard/IME, UTF-16 surrogate indices; bounded edits, `utf16_floor` clamping, no unwrap on user strings | integration | `cargo test -p uno-element --test text_input` | ❌ W0 | ⬜ pending |
| all control plans | 01-09 | TBD | CTRL-04 (gate) | — | Template contract per Tier 2 control on real Fluent XAML | integration (data-driven) | `cargo test -p uno-theme-fluent --test template_contract` | ❌ W0 (06-09/07-02 create base) | ⬜ pending |
| 08-08/08-09 | 08-09 | TBD | CTRL-03 | — | NavigationView/TabView behaviour, parts/states, peers | integration | `cargo test -p uno-element --test navigation_view` / `tab_view` | ❌ W0 | ⬜ pending |
| 08-10 | 10 | TBD | A11Y-02 | T-08-02 | Keyboard-only operation, focus visuals, HC/Light/Dark, text scaling, no clipping | integration + golden | `cargo test -p catalog --test catalog_a11y` / `catalog_pages` | ❌ W0 | ⬜ pending |
| HC resources | foundation | TBD | A11Y-02 | — | System color defaults, in-place HC dictionary update, lazy restore | integration | `cargo test -p uno-styling --test high_contrast` (6 ported `Given_ResourceDictionary` rows) | ❌ W0 | ⬜ pending |
| SC1/SC2 goldens | 10 | TBD | A11Y-02 / TOOL-03 | T-08-03 | Catalog pages match Uno reference renders within tolerance; PasswordBox goldens use fixed dummy passwords only | tool run + diff | `cargo test -p catalog --test goldens_catalog -- golden && cargo xtask image-diff --all` | ❌ W0 | ⬜ pending |
| SC4 peers | control plans | TBD | CTRL-02 | — | Every Tier 2 peer reports its Invoke/Toggle/Selection/Value/RangeValue/ExpandCollapse pattern | integration | `cargo test -p uno-element --test automation_tier2` | ❌ W0 | ⬜ pending |
| Tracker gate | all | TBD | CTRL-02/03 | — | No `awaiting:phase8` rows remain; out-of-list rows dispositioned | tool gate | `cargo xtask port-status --check --test-log target/test.log` + phase-gate check | ❌ W0 | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] API-model batch (40+ missing types, one regeneration) + `crates/uno-element/src/text_editing/` core + tracker re-disposition + catalog settings/HC/text-scale host wiring
- [ ] `apps/catalog` workspace member, `build.rs` page embedding, shell + settings + first page (after Phase 6/7)
- [ ] Test files per plan above; contract JSON per control
- [ ] Phase-gate check for leftover `awaiting:phase8` rows
- [ ] `uno-capture` catalog scenes + `--theme`/`--text-scale` flags + sidecar fields
- [ ] `image-diff` flat-name or recursion decision

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Catalog interactive feel on the live Win32 window (hover/press/focus, keyboard-only walk, theme flip by hand) | A11Y-02 / SC1-2 | Human visual/operability check; golden images cover rendered states, not live interaction | Run `apps/catalog` on Skia Desktop, tab through every page, flip Light/Dark/HighContrast and text scale 100/150/200% via the catalog settings controls, confirm no clipped or invisible content |
| High-contrast and text-scale reference renders from Uno (if the oracle cannot enable them — assumption A3) | A11Y-02 | Oracle capability unverified | If `uno-capture` cannot switch HC/text scale, verify in Rust against a recorded baseline and state the gap |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending

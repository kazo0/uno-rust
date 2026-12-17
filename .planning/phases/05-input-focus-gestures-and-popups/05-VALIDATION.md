---
phase: "5"
slug: "input-focus-gestures-and-popups"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-17"
---

# Phase 5 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|---------|
| **Framework** | Rust `cargo test` (workspace), `cargo xtask` gates, C harness for `uno-capi` |
| **Config file** | `Cargo.toml` (workspace), `.github/workflows/ci.yml` |
| **Quick run command** | `cargo test -p uno-input -p uno-element --tests` (plus `cargo test -p uno-host-win32 --lib` for hook unit tests) |
| **Full suite command** | `cargo test --workspace --no-fail-fast`; then `cargo xtask stub-gate`, `cargo xtask core-purity`, `cargo run -p api-gen -- check`, `cargo xtask port-status --check --test-log target/test.log`, `cargo xtask capi-header-check`, `cargo xtask capi-harness` |
| **Estimated runtime** | ~120–300 seconds (workspace build dominates on a cold cache) |

---

## Sampling Rate

- **After every task commit:** Run `cargo test -p <touched crate> --tests` (+ `cargo clippy --workspace --all-targets -- -D warnings` for the touched crate)
- **After every plan wave:** Run `cargo test --workspace --no-fail-fast`
- **Before `/gsd-verify-work`:** Full suite plus phase gates (`stub-gate`, `core-purity`, `skia-gate`, `api-gen check`, `port-status --check`, `capi-header-check`, `capi-harness`, `image-diff`) must be green
- **Max feedback latency:** ~120 seconds

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 5-01-* | 01 | 1 | TREE-07 | — | N/A | unit/integration | `cargo test -p uno-element --test hit_test` | ❌ W0 | ⬜ pending |
| 5-02-* | 02 | 2 | TREE-04 | — | N/A | integration (headless) + Win32 unit | `cargo test -p uno-element --test pointer`; `cargo test -p uno-host-headless --test input_pointer` | ❌ W0 | ⬜ pending |
| 5-02-* | 02 | 2 | TREE-04 | T-5-01 | `window_input` / synthetic pointer entry validates kind, pointer id, device type, button bits, finite coords; ignores out-of-range values | integration (Win32, desktop-gated) + manual UAT | `cargo test -p uno-host-win32 --test pointer_injection` | ❌ W0 | ⬜ pending |
| 5-03-* | 03 | 2 | ABI-05 | T-5-01 / T-5-02 | Every new `extern "C"` export guards pointers, lengths, enum ranges, finite `f64`, handle validity and UI thread; `guard` catches panics → `UNO_ERR_PANIC`; no unwinding across FFI | unit + C harness | `cargo test -p uno-capi --test host_contract`; `cargo xtask capi-harness` | ❌ W0 | ⬜ pending |
| 5-04-* | 04 | 3 | TREE-05 | — | N/A | unit | `cargo test -p uno-input gesture` | ❌ W0 | ⬜ pending |
| 5-05-* | 05 | 3 | TREE-05 | — | N/A | unit + oracle | `cargo test -p uno-input manipulation`; `cargo test -p uno-input --test gesture_oracle` | ❌ W0 | ⬜ pending |
| 5-06-* | 06 | 4 | TREE-06 | — | N/A | integration | `cargo test -p uno-element --test keyboard` | ❌ W0 | ⬜ pending |
| 5-07-* | 07 | 4 | TREE-06 | — | N/A | integration | `cargo test -p uno-element --test focus` | ❌ W0 | ⬜ pending |
| 5-08-* | 08 | 5 | TREE-08 | — | N/A | integration | `cargo test -p uno-element --test popup` | ❌ W0 | ⬜ pending |
| 5-09-* | 09 | 5 | TREE-09 | T-5-01 | IME text buffers length-validated at the C entry; text stays in memory | integration + unit | `cargo test -p uno-element --test text_input`; `cargo test -p uno-host-win32 --lib ime` | ❌ W0 | ⬜ pending |
| 5-* | all | all | TOOL-02 | — | N/A | gate | `cargo xtask port-status --check --test-log target/test.log` | ✅ existing | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/uno-input/` crate + `Cargo.toml` (pure engines: gesture, manipulation, focus_nav, accelerators, placement)
- [ ] `crates/uno-element/tests/hit_test.rs`, `pointer.rs`, `keyboard.rs`, `focus.rs`, `popup.rs`, `text_input.rs`
- [ ] `crates/uno-host-headless/src/input.rs` + tests: `Finger`/`Mouse`/`Pen`/`Keyboard` helper over `window_input`
- [ ] `crates/uno-capi/tests/host_contract.rs` + C harness additions in `tests/c/capi_harness.c` (new exports)
- [ ] `crates/uno-host-win32/tests/pointer_injection.rs` (desktop-gated) + `ime` recorded-sequence fixtures in `crates/uno-host-win32/tests/fixtures/`
- [ ] `tools/oracles/gesture-oracle/` + `tests/oracle/gesture/*.json` + tolerance README
- [ ] API-model `add_type` patches in `api/sources/overrides.json` for `PointerPoint`, `PointerPointProperties`, `PointerUpdateKind`, `KeyboardAcceleratorCollection`, `PointerCollection`, `InputScopeNameCollection`; regenerate `api/model`, `bindings/c`, `crates/uno-meta/src/generated.rs`
- [ ] Tracker triage (D-15/D-17): `Given_TextBlock*.json`, `Given_Border.cs.json`, `Given_FlowDirection.cs.json`, `Given_Transform.cs.json`, `Given_FindName.cs.json` awaiting entries
- [ ] `tracking/deviations` entries for D-10 (in-window popups) and D-12 (Uno gesture/inertia source)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Live Win32 touch/pen injection (`InjectSyntheticPointerInput`) | TREE-04 | Needs an interactive desktop session; CI `windows-latest` may not permit synthetic injection (D-03 allows a local run plus stated gap) | Run `cargo test -p uno-host-win32 --test pointer_injection` locally on a desktop session; record result in VERIFICATION.md |
| Typing Japanese with an active IME composition on Win32 shows composition text and commits at the caret | TREE-09 | Requires a real IME (e.g. Microsoft Japanese IME) in an interactive session | Launch the Win32 host, focus a text target, type with the Japanese IME, confirm composition string renders and commits at the caret; record in VERIFICATION.md |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending

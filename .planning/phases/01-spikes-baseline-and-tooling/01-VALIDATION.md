---
phase: "01"
slug: "spikes-baseline-and-tooling"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-14"
---

# Phase 01 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Regenerated against the 11-plan layout (01-01 .. 01-11). Every command runs with cwd = `X:\src\uno-rust` in Git Bash unless it starts with `pwsh`.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | Rust built-in `cargo test` (no extra test crates); C# oracles/tools are console apps whose JSON/PNG output Rust tests consume (no C# test framework introduced) |
| **Config file** | none yet — 01-01 Task 2 creates the root `Cargo.toml` workspace (`tools/xtask`, `apps/hello`); 01-01 Task 3 creates `.github/workflows/ci.yml` |
| **Layout** | Each spike is a standalone Cargo workspace, so spike tests run with `--manifest-path <spike>/Cargo.toml`, never `-p <spike>`. Only `xtask` is addressed with `-p`. |
| **Quick run command** | `cargo test --manifest-path <crate touched>/Cargo.toml`, or the spike's `pwsh -File spikes/<spike>/run.ps1` |
| **Full suite command** | every plan's `<automated>` commands below, then `cargo xtask size && cargo xtask image-diff --all` |
| **Estimated runtime** | ~60–180 seconds per spike; WASM lanes and the baseline publish run longer and are sampled per plan, not per task |

---

## Sampling Rate

- **After every task commit:** that task's `<automated>` commands (table below)
- **After every plan wave:** `cargo xtask size` (from wave 1), plus `cargo xtask image-diff --all` once 01-11 lands
- **Before `/gsd-verify-work`:** full suite green on `windows-latest` and `ubuntu-latest` CI; every `spikes/*/README.md` carries a verdict; `SPIKE-REPORT.md` complete
- **Max feedback latency:** 180 seconds (WASM lanes and the baseline publish excepted; see above)

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------|-------------------|-------------|--------|
| 01-01-T1 | 01-01 | 1 | TOOL-05 | T-01-01, T-01-SC | checkpoint:decision | — (owner approval) | n/a | ⬜ pending |
| 01-01-T2 | 01-01 | 1 | TOOL-05 | T-01-02 | integration | `cargo xtask size`; `cargo xtask size --features size-canary; test $? -eq 1` | ❌ W0 | ⬜ pending |
| 01-01-T3 | 01-01 | 1 | TOOL-05 | T-01-03 | CI | `gh run list --workflow ci.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'` | ❌ W0 | ⬜ pending |
| 01-02-T1 | 01-02 | 2 | SPIKE-01 | T-01-04 | integration | `pwsh -File spikes/s01-skia-capi/run.ps1 -Out spikes/s01-skia-capi/evidence/tracer.png; test -s …/tracer.png` | ❌ W0 | ⬜ pending |
| 01-02-T2 | 01-02 | 2 | SPIKE-01 | T-01-04 | integration | `pwsh -File spikes/s01-skia-capi/run.ps1 -Out spikes/s01-skia-capi/evidence/scene.png; test -s …/scene.png` | ❌ W0 | ⬜ pending |
| 01-02-T3 | 01-02 | 2 | SPIKE-01 | T-01-05, T-01-SC | audit + artefact | `dotnet run tools/oracles/skia-audit/audit.cs -- --out spikes/s01-skia-capi/evidence && test -s …/coverage.csv`; `grep -Eq "^Verdict: (GO\|NO-GO)" spikes/s01-skia-capi/README.md` | ❌ W0 | ⬜ pending |
| 01-03-T1 | 01-03 | 3 | SPIKE-03 | T-01-06 | e2e (headless Chrome) | `pwsh -File spikes/s03-rust-wasm/run.ps1` | ❌ W0 | ⬜ pending |
| 01-03-T2 | 01-03 | 3 | SPIKE-03 | T-01-07 | e2e (headless Chrome) | `pwsh -File spikes/s03-rust-wasm/run.ps1`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s03-rust-wasm/README.md` | ❌ W0 | ⬜ pending |
| 01-04-T1 | 01-04 | 4 | SPIKE-02 | T-01-08 | e2e (headless Chrome) | `pwsh -File spikes/s02-dotnet-wasm/run.ps1` | ❌ W0 | ⬜ pending |
| 01-04-T2 | 01-04 | 4 | SPIKE-02 | T-01-09 | e2e (headless Chrome) | `pwsh -File spikes/s02-dotnet-wasm/run.ps1` | ❌ W0 | ⬜ pending |
| 01-04-T3 | 01-04 | 4 | SPIKE-02 | T-01-10 | CI + artefact | `gh run list --workflow wasm-dotnet.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s02-dotnet-wasm/README.md` | ❌ W0 | ⬜ pending |
| 01-05-T1 | 01-05 | 2 | SPIKE-04 | T-01-11 | unit + integration | `cargo test --manifest-path crates/uno-host/Cargo.toml`; `cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --frames 120` | ❌ W0 | ⬜ pending |
| 01-05-T2 | 01-05 | 2 | SPIKE-04 | T-01-12 | integration + manual | `pwsh -File spikes/s04-winit-pump/run.ps1` | ❌ W0 | ⬜ pending |
| 01-06-T1 | 01-06 | 2 | SPIKE-05 | T-01-13 | integration | `pwsh -File spikes/s05-text/run.ps1` | ❌ W0 | ⬜ pending |
| 01-06-T2 | 01-06 | 2 | SPIKE-05 | T-01-13 | integration | `pwsh -File spikes/s05-text/run.ps1` | ❌ W0 | ⬜ pending |
| 01-06-T3 | 01-06 | 2 | SPIKE-05 | T-01-14 | integration + artefact | `pwsh -File spikes/s05-text/run.ps1`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s05-text/README.md` | ❌ W0 | ⬜ pending |
| 01-07-T1 | 01-07 | 2 | SPIKE-06 | T-01-15 | unit | `cargo test --manifest-path spikes/s06-reentrancy/Cargo.toml` | ❌ W0 | ⬜ pending |
| 01-07-T2 | 01-07 | 2 | SPIKE-06 | T-01-16 | unit + Miri | `cargo test --manifest-path spikes/s06-reentrancy/Cargo.toml`; `cargo +nightly miri test --manifest-path spikes/s06-reentrancy/Cargo.toml` | ❌ W0 | ⬜ pending |
| 01-08-T1 | 01-08 | 2 | SPIKE-07 | T-01-17 | integration | `pwsh -File spikes/s07-lifetime/run.ps1` | ❌ W0 | ⬜ pending |
| 01-08-T2 | 01-08 | 2 | SPIKE-07 | T-01-18, T-01-19 | unit + integration | `cargo test --manifest-path spikes/s07-lifetime/Cargo.toml`; `pwsh -File spikes/s07-lifetime/run.ps1` | ❌ W0 | ⬜ pending |
| 01-09-T1 | 01-09 | 2 | SPIKE-08 | T-01-20 | unit + C compile | `cargo test --manifest-path tools/api-gen/Cargo.toml`; `cargo run --manifest-path tools/api-gen/Cargo.toml -- check`; clang `-std=c11 -Wall -Werror` on `tests/c/header_smoke.c` | ❌ W0 | ⬜ pending |
| 01-09-T2 | 01-09 | 2 | SPIKE-08 | T-01-21 | unit | `cargo test --manifest-path tools/api-gen/Cargo.toml`; `cargo run --manifest-path tools/api-gen/Cargo.toml -- check` | ❌ W0 | ⬜ pending |
| 01-09-T3 | 01-09 | 2 | SPIKE-08 | T-01-22 | C compile + artefact | clang `-std=c11 -Wall -Werror` on `tests/c/header_smoke.c`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s08-api-model/README.md` | ❌ W0 | ⬜ pending |
| 01-10-T1 | 01-10 | 2 | TOOL-04 | T-01-23 | manual-run, checked artefacts | `pwsh -File baseline/run.ps1 -App chefs -Config default -Runs 1 && test -s baseline/results.json` | ❌ W0 | ⬜ pending |
| 01-10-T2 | 01-10 | 2 | TOOL-04 | T-01-24 | manual-run + manual | `pwsh -File baseline/run.ps1 -App gallery -Config aggressive -Runs 5 && test -s baseline/results.json` | ❌ W0 | ⬜ pending |
| 01-11-T1 | 01-11 | 5 | TOOL-06 | T-01-25 | unit + integration | `cargo test -p xtask image_diff`; `cargo xtask image-diff spikes/s01-skia-capi/evidence/scene.png tests/golden/s01-scene.png --out target/image-diff/s01-scene.diff.png` | ❌ W0 | ⬜ pending |
| 01-11-T2 | 01-11 | 5 | TOOL-06 | T-01-26 | integration + CI | `cargo xtask image-diff --all`; `gh run list --workflow ci.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'` | ❌ W0 | ⬜ pending |
| 01-11-T3 | 01-11 | 5 | all (gate report) | T-01-27 | artefact check | loop asserting every SPIKE-01..08, TOOL-04..06 ID in `SPIKE-REPORT.md` and ADRs 0001–0004 non-empty | ❌ W0 | ⬜ pending |

Exact command text, `<fails_when>` and the validation notation for each command live in the plan's `<verify>` block; this table summarises them.

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] Toolchain install (rustup stable 1.100.1, nightly + rust-src + miri, wasm32 target, LLVM/libclang, dotnet-trace) — 01-01 Task 1 human checkpoint
- [ ] `X:\src\uno-rust` repo: `git init`, root workspace (`tools/xtask`, `apps/hello`), `rust-toolchain.toml`, `size-budget.toml` — 01-01 Task 2
- [ ] LFS attributes, `global.json`, `.github/workflows/ci.yml` (windows-latest, ubuntu-latest; `permissions: contents: read`), remote and first green run — 01-01 Task 3, push per the Task 1 approval
- [ ] `cargo xtask size` lands in 01-01 (TOOL-05); `cargo xtask image-diff` lands in 01-11 (TOOL-06)

---

## Manual-Only Verifications

| Behavior | Requirement | Plan | Why Manual | Test Instructions |
|----------|-------------|------|------------|-------------------|
| Windows modal-loop / resize visual behaviour | SPIKE-04 | 01-05 Task 2 | Modal resize is a real OS interaction; the pump-count log is automated but "window stays animating" needs eyes | Run `cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --workaround WINNER`, drag-resize for 5 s, then hold the title bar for 5 s; the bar keeps animating and redraws at each size |
| Baseline traces plausibility and version sign-off | TOOL-04 | 01-10 Task 2 | Traces are captured on this machine; the owner confirms they reflect a real app launch and accepts the pinned SHAs/Uno.Sdk (D-09) | Open one chefs and one gallery `.speedscope.json` at speedscope.app, launch one published exe from `baseline/.work/out`, read the SHA and Uno.Sdk in `BASELINE.md` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 180s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending

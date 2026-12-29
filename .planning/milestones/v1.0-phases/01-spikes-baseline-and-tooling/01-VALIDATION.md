---
phase: "01"
slug: "spikes-baseline-and-tooling"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
status: validated
nyquist_compliant: true
wave_0_complete: true
created: "2026-12-14"
---

# Phase 01 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Regenerated against the 15-plan layout (01-01 .. 01-15; 01-16 superseded by the owner's TOOL-04 option-1 decision, 2026-12-16). Every command runs with cwd = `X:\src\uno-rust` in Git Bash unless it starts with `pwsh`.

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
| 01-01-T1 | 01-01 | 1 | TOOL-05 | T-01-01, T-01-SC | checkpoint:decision | — (owner approval) | n/a | ⚠️ manual-only |
| 01-01-T2 | 01-01 | 1 | TOOL-05 | T-01-02 | integration | `cargo xtask size`; `cargo xtask size --features size-canary; test $? -eq 1` | ✅ | ✅ green |
| 01-01-T3 | 01-01 | 1 | TOOL-05 | T-01-03 | CI | `gh run list --workflow ci.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'` | ✅ | ✅ green |
| 01-02-T1 | 01-02 | 2 | SPIKE-01 | T-01-04 | integration | `pwsh -File spikes/s01-skia-capi/run.ps1 -Out spikes/s01-skia-capi/evidence/tracer.png; test -s …/tracer.png` | ✅ | ✅ green |
| 01-02-T2 | 01-02 | 2 | SPIKE-01 | T-01-04 | integration | `pwsh -File spikes/s01-skia-capi/run.ps1 -Out spikes/s01-skia-capi/evidence/scene.png; test -s …/scene.png` | ✅ | ✅ green |
| 01-02-T3 | 01-02 | 2 | SPIKE-01 | T-01-05, T-01-SC | audit + artefact | `dotnet run tools/oracles/skia-audit/audit.cs -- --out spikes/s01-skia-capi/evidence && test -s …/coverage.csv`; `grep -Eq "^Verdict: (GO\|NO-GO)" spikes/s01-skia-capi/README.md` | ✅ | ✅ green |
| 01-03-T1 | 01-03 | 3 | SPIKE-03 | T-01-06 | e2e (headless Chrome) | `pwsh -File spikes/s03-rust-wasm/run.ps1` | ✅ | ⚠️ manual-only |
| 01-03-T2 | 01-03 | 3 | SPIKE-03 | T-01-07 | e2e (headless Chrome) | `pwsh -File spikes/s03-rust-wasm/run.ps1`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s03-rust-wasm/README.md` | ✅ | ⚠️ manual-only |
| 01-04-T1 | 01-04 | 4 | SPIKE-02 | T-01-08 | e2e (headless Chrome) | `pwsh -File spikes/s02-dotnet-wasm/run.ps1` | ✅ | ✅ green |
| 01-04-T2 | 01-04 | 4 | SPIKE-02 | T-01-09 | e2e (headless Chrome) | `pwsh -File spikes/s02-dotnet-wasm/run.ps1` | ✅ | ✅ green |
| 01-04-T3 | 01-04 | 4 | SPIKE-02 | T-01-10 | CI + artefact | `gh run list --workflow wasm-dotnet.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s02-dotnet-wasm/README.md` | ✅ | ✅ green |
| 01-05-T1 | 01-05 | 2 | SPIKE-04 | T-01-11 | unit + integration | `cargo test --manifest-path crates/uno-host/Cargo.toml`; `cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --frames 120` | ✅ | ✅ green |
| 01-05-T2 | 01-05 | 2 | SPIKE-04 | T-01-12 | integration + manual | `pwsh -File spikes/s04-winit-pump/run.ps1` | ✅ | ✅ green |
| 01-06-T1 | 01-06 | 2 | SPIKE-05 | T-01-13 | integration | `pwsh -File spikes/s05-text/run.ps1` | ✅ | ✅ green |
| 01-06-T2 | 01-06 | 2 | SPIKE-05 | T-01-13 | integration | `pwsh -File spikes/s05-text/run.ps1` | ✅ | ✅ green |
| 01-06-T3 | 01-06 | 2 | SPIKE-05 | T-01-14 | integration + artefact | `pwsh -File spikes/s05-text/run.ps1`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s05-text/README.md` | ✅ | ✅ green |
| 01-07-T1 | 01-07 | 2 | SPIKE-06 | T-01-15 | unit | `cargo test --manifest-path spikes/s06-reentrancy/Cargo.toml` | ✅ | ✅ green |
| 01-07-T2 | 01-07 | 2 | SPIKE-06 | T-01-16 | unit + Miri | `cargo test --manifest-path spikes/s06-reentrancy/Cargo.toml`; `cargo +nightly miri test --manifest-path spikes/s06-reentrancy/Cargo.toml` | ✅ | ✅ green |
| 01-08-T1 | 01-08 | 2 | SPIKE-07 | T-01-17 | integration | `pwsh -File spikes/s07-lifetime/run.ps1` | ✅ | ✅ green |
| 01-08-T2 | 01-08 | 2 | SPIKE-07 | T-01-18, T-01-19 | unit + integration | `cargo test --manifest-path spikes/s07-lifetime/Cargo.toml`; `pwsh -File spikes/s07-lifetime/run.ps1` | ✅ | ✅ green |
| 01-09-T1 | 01-09 | 2 | SPIKE-08 | T-01-20 | unit + C compile | `cargo test --manifest-path tools/api-gen/Cargo.toml`; `cargo run --manifest-path tools/api-gen/Cargo.toml -- check`; clang `-std=c11 -Wall -Werror` on `tests/c/header_smoke.c` | ✅ | ✅ green |
| 01-09-T2 | 01-09 | 2 | SPIKE-08 | T-01-21 | unit | `cargo test --manifest-path tools/api-gen/Cargo.toml`; `cargo run --manifest-path tools/api-gen/Cargo.toml -- check` | ✅ | ✅ green |
| 01-09-T3 | 01-09 | 2 | SPIKE-08 | T-01-22 | C compile + artefact | clang `-std=c11 -Wall -Werror` on `tests/c/header_smoke.c`; `grep -Eq "^Verdict: (PROVEN\|REFUTED)" spikes/s08-api-model/README.md` | ✅ | ✅ green |
| 01-10-T1 | 01-10 | 2 | TOOL-04 | T-01-23 | manual-run, checked artefacts | `pwsh -File baseline/run.ps1 -App chefs -Config default -Runs 1 && test -s baseline/results.json` | ✅ | ⚠️ manual-only |
| 01-10-T2 | 01-10 | 2 | TOOL-04 | T-01-24 | manual-run + manual | `pwsh -File baseline/run.ps1 -App gallery -Config aggressive -Runs 5 && test -s baseline/results.json` | ✅ | ⚠️ manual-only |
| 01-11-T1 | 01-11 | 5 | TOOL-06 | T-01-25 | unit + integration | `cargo test -p xtask image_diff`; `cargo xtask image-diff spikes/s01-skia-capi/evidence/scene.png tests/golden/s01-scene.png --out target/image-diff/s01-scene.diff.png` | ✅ | ✅ green |
| 01-11-T2 | 01-11 | 5 | TOOL-06 | T-01-26 | integration + CI | `cargo xtask image-diff --all`; `gh run list --workflow ci.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'` | ✅ | ✅ green |
| 01-11-T3 | 01-11 | 5 | all (gate report) | T-01-27 | artefact check | loop asserting every SPIKE-01..08, TOOL-04..06 ID in `SPIKE-REPORT.md` and ADRs 0001–0004 non-empty | ✅ | ✅ green |
| 01-12-T1 | 01-12 | 1 | TOOL-04 | T-01-28, T-01-30 | integration | `pwsh -NoProfile -File baseline/smoke.ps1` | ✅ | ✅ green |
| 01-12-T2 | 01-12 | 1 | TOOL-04 | T-01-29, T-01-31 | integration + artefact | `pwsh -NoProfile -File baseline/smoke.ps1`; `grep -c "PublishTimeoutMinutes" baseline/BASELINE.md` | ✅ | ✅ green |
| 01-13-T1 | 01-13 | 1 | TOOL-04 | T-01-32 | artefact check | `test "$(grep -v '^#' SPIKE-REPORT.md \| grep -c 're-measured at the head of uno.chefs PR')" -eq 0 && grep -q 'd3591606' SPIKE-REPORT.md && grep -q 'ff4a2a0f' SPIKE-REPORT.md && grep -q '7.0.22' SPIKE-REPORT.md && grep -q '6.6.42' SPIKE-REPORT.md` | ✅ | ✅ green |
| 01-13-T2 | 01-13 | 1 | TOOL-04 | T-01-32 | artefact check | `grep -q 'ILLink 10.0.16' docs/adr/0001-skia-binding.md && grep -q '7.0.22' docs/adr/0001-skia-binding.md && grep -q '7.0.0-dev.87' docs/adr/0001-skia-binding.md && grep -q '6.6.42' docs/adr/0001-skia-binding.md && test "$(grep -c '^- \[ \] Re-measure' .planning/HANDOFF-MACHINE-MOVE.md)" -eq 0` | ✅ | ✅ green |
| 01-14-T1 | 01-14 | 1 | SPIKE-05 | T-01-33 | integration | `dotnet run --project tools/oracles/text-oracle -- spikes/s05-text/corpus target/cr01/oracle.json` compared to `spikes/s05-text/evidence/oracle.json` ("ORACLE SAME") | ✅ | ✅ green |
| 01-14-T2 | 01-14 | 1 | SPIKE-05 | T-01-33 | integration + artefact | `pwsh -NoProfile -File spikes/s05-text/run.ps1`; `git diff --exit-code -- spikes/s05-text/evidence/` | ✅ | ✅ green |
| 01-15-T1 | 01-15 | 2 | TOOL-04 | T-01-34, T-01-35 | manual-run, checked artefacts | `pwsh -NoProfile -c '...["gallery-default"]... "OUTCOME RECORDED"'` | ✅ | ⚠️ manual-only |
| 01-15-T2 | 01-15 | 2 | TOOL-04 | T-01-34, T-01-36 | manual-run, checked artefacts | `pwsh -NoProfile -c '...["gallery-default"]... "LADDER EXHAUSTED"'` | ✅ | ⚠️ manual-only |
| 01-15-T3 | 01-15 | 2 | TOOL-04 | T-01-36 | manual-run, checked artefacts | `pwsh -NoProfile -c '...["gallery-default"]... "MEASURED"/"ESCALATED"'` | ✅ | ⚠️ manual-only |

Exact command text, `<fails_when>` and the validation notation for each command live in the plan's `<verify>` block; this table summarises them.

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] Toolchain install (rustup stable 1.100.1, nightly + rust-src + miri, wasm32 target, LLVM/libclang, dotnet-trace) — 01-01 Task 1 human checkpoint
- [x] `X:\src\uno-rust` repo: `git init`, root workspace (`tools/xtask`, `apps/hello`), `rust-toolchain.toml`, `size-budget.toml` — 01-01 Task 2
- [x] LFS attributes, `global.json`, `.github/workflows/ci.yml` (windows-latest, ubuntu-latest; `permissions: contents: read`), remote and first green run — 01-01 Task 3, push per the Task 1 approval
- [x] `cargo xtask size` lands in 01-01 (TOOL-05); `cargo xtask image-diff` lands in 01-11 (TOOL-06)

---

## Manual-Only Verifications

| Behavior | Requirement | Plan | Why Manual | Test Instructions |
|----------|-------------|------|------------|-------------------|
| Windows modal-loop / resize visual behaviour | SPIKE-04 | 01-05 Task 2 | Modal resize is a real OS interaction; the pump-count log is automated but "window stays animating" needs eyes | Run `cargo run --release --manifest-path spikes/s04-winit-pump/Cargo.toml -- --workaround WINNER`, drag-resize for 5 s, then hold the title bar for 5 s; the bar keeps animating and redraws at each size |
| Baseline traces plausibility and version sign-off | TOOL-04 | 01-10 Task 2 | Traces are captured on this machine; the owner confirms they reflect a real app launch and accepts the pinned SHAs/Uno.Sdk (D-09) | Open one chefs and one gallery `.speedscope.json` at speedscope.app, launch one published exe from `baseline/.work/out`, read the SHA and Uno.Sdk in `BASELINE.md` |
| Toolchain install approval (decision checkpoint) | TOOL-05 | 01-01 Task 1 | Human decision checkpoint by design | Approval recorded under "Approvals" in `TOOLCHAIN.md` |
| SPIKE-03 Rust-WASM headless Chrome run | SPIKE-03 | 01-03 Task 1 | Local-only headless Chrome run; no CI job covers it | `pwsh -File spikes/s03-rust-wasm/run.ps1` → `RESULT=PASS` in `spikes/s03-rust-wasm/evidence/run.log` |
| SPIKE-03 Rust-WASM verdict | SPIKE-03 | 01-03 Task 2 | Local-only headless Chrome run; no CI job covers it | Same run; `spikes/s03-rust-wasm/README.md` carries `Verdict: PROVEN` |
| Baseline Chefs run and re-measure | TOOL-04 | 01-10 Task 1 | Manual run on this machine; the `ff4a2a0f` (Uno.Sdk 7.0.22) re-measure was stopped on the ILLink 10.0.16 stall (01-13) — Chefs stays at `d3591606` (Uno.Sdk 6.6.42) | `pwsh -File baseline/run.ps1 -App chefs -Config default -Runs 5` → `baseline/results.json` |
| Baseline Gallery trimmed run (D2) | TOOL-04 | 01-10 Task 2 | Owner accepted the TOOL-04 override (option 1, 2026-12-16): Chefs on Uno 6.6 is the trimmed baseline; Gallery stays an untrimmed size ceiling only (01-15 re-attempt stalled in ILLink; 01-16 superseded) | Owner override recorded in `01-VERIFICATION.md` |
| Gallery default trimmed re-attempt (01-15) | TOOL-04 | 01-15 Tasks 1-3 | Manual-run publishes on this machine (interactive desktop); the ILLink stall was diagnosed and escalated to the owner | `pwsh -NoProfile -File baseline/run.ps1 -App gallery -Config default -Runs 5 -PublishTimeoutMinutes 90 -SampleSeconds 60` |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies (8 manual-only tasks accepted)
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 180s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** validated 2026-12-15 — 23 automated COVERED, 5 accepted manual-only; re-audited 2026-12-16 for gap-closure plans 01-12..01-15 — 6 automated COVERED, 3 accepted manual-only

## Validation Audit 2026-12-15

| Metric | Count |
|---|---|
| Gaps found | 5 |
| Resolved | 0 |
| Escalated | 5 |

## Validation Audit 2026-12-16

| Metric | Count |
|---|---|
| Gaps found | 3 |
| Resolved | 0 |
| Escalated | 3 |

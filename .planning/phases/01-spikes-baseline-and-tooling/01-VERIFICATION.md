---
phase: 01-spikes-baseline-and-tooling
verified: 2026-12-29T14:15:00Z
revision: 7945ad94
status: passed
score: 16/16 must-haves verified
covered_files:
  - ".github/workflows/ci.yml"
  - ".github/workflows/wasm-dotnet.yml"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-01-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-01-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-02-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-02-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-03-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-03-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-04-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-04-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-05-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-05-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-06-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-06-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-07-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-07-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-08-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-08-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-09-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-09-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-10-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-10-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-11-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-11-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-12-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-12-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-13-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-13-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-14-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-14-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-15-PLAN.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-15-SUMMARY.md"
  - ".planning/phases/01-spikes-baseline-and-tooling/01-16-PLAN.md"
  - "SPIKE-REPORT.md"
  - "api/model/ids.lock"
  - "baseline/BASELINE.md"
  - "baseline/frame-hook/BaselinePublish.props"
  - "baseline/results.json"
  - "baseline/run.ps1"
  - "baseline/smoke.ps1"
  - "bindings/c/uno.h"
  - "crates/uno-host/src/lib.rs"
  - "crates/uno-props/tests/reentrancy.rs"
  - "docs/adr/0001-skia-binding.md"
  - "docs/adr/0002-wasm-scope.md"
  - "docs/adr/0003-object-storage.md"
  - "docs/adr/0004-bidi-source.md"
  - "image-diff-policy.toml"
  - "size-budget.toml"
  - "spikes/s01-skia-capi/README.md"
  - "spikes/s01-skia-capi/evidence/coverage.md"
  - "spikes/s02-dotnet-wasm/README.md"
  - "spikes/s03-rust-wasm/README.md"
  - "spikes/s04-winit-pump/README.md"
  - "spikes/s04-winit-pump/evidence/pump.log"
  - "spikes/s05-text/README.md"
  - "spikes/s05-text/evidence/diff.md"
  - "spikes/s05-text/evidence/oracle.json"
  - "spikes/s06-reentrancy/README.md"
  - "spikes/s07-lifetime/README.md"
  - "spikes/s08-api-model/README.md"
  - "tests/golden/s01-scene.json"
  - "tools/api-gen/src/lib.rs"
  - "tools/oracles/text-oracle/Program.cs"
  - "tools/wasm/check-dotnet.ps1"
  - "tools/xtask/src/image_diff.rs"
  - "tools/xtask/src/main.rs"
covered_digest: "v4:sha256:5c7b6447cdbb25b7d337b78ae2b85079117dabfe17e4f19262c276caff7e191e"
behavior_unverified: 0
overrides_applied: 2
overrides:
  - must_have: "A trimmed, published Uno app (Chefs and Gallery) has startup and frame-time traces and sizes committed to the repo"
    reason: "Uno 7 + ILLink trim does not complete (dotnet/runtime #136766; Gallery 3h25m/24.7 GB; 6 attempts on 2 machines across ILLink 10.0.11/10.0.16/11.0.1 and Uno.Sdk 7.0.0-dev.87/7.1.0-dev.74). Chefs (Uno 6.6) is the trimmed baseline; Gallery is recorded untrimmed as a size ceiling only."
    accepted_by: "Steve Bilogan"
    accepted_at: "2026-12-16T00:15:00Z"
  - must_have: "01-12 truth 1 (WR-09): a results.json cell's runs come from one app SHA, one .NET SDK and one traced publish; when a publish is redone the earlier runs and traces are discarded instead of appended to"
    reason: "Normal path verified; the interrupted-traced-run path (review CR-01) affects only future re-measures, and no phase-1 plan re-runs run.ps1. Fix before the next baseline measurement."
    accepted_by: "Steve Bilogan"
    accepted_at: "2026-12-16T00:38:37Z"
re_verification:
  previous_status: passed
  previous_score: 16/16
  previous_verified: 2026-12-16T02:00:00Z
  previous_revision: "1980415d"
  reason: "Regression re-check before v1.0 is closed. The report was stale: 12 covered files changed in later phases."
  gaps_closed: []
  gaps_remaining: []
  regressions: []
  earlier_history:
    - "2026-12-15 cda79a0d: gaps_found (Gallery trimmed, Chefs provenance)"
    - "2026-12-16 252420a7: gaps_found 14/16 (CR-01)"
    - "2026-12-16 efafe020: human_needed 16/16 (D-09)"
    - "2026-12-16 d70d47f0: passed 16/16. The owner confirmed the two-machine provenance (01-UAT.md test 1)"
advisory:
  - finding: "The frame-interval figures of the Uno baseline (p50 about 31 ms) are probably the refresh rate of a remote desktop session, not a property of Uno"
    category: other
    reason: "BASELINE.md says the cause was not investigated and that the figure is no per-frame cost. Phase 3 later measured a plain DwmFlush loop at 31.25 ms on an RDP session (.planning/debug/win32-frame-pacing-slow.md). Measure on a local console session before any frame-time comparison."
    evidence_status: "inferred from two measurements that agree; the session type of the baseline runs is not recorded"
human_verification: []
---

# Phase 1: Spikes, Baseline and Tooling Verification Report

**Phase Goal:** Every gating assumption is proven or refuted in writing, an Uno baseline is measured, and size and image-diff tooling are in CI before any porting starts.
**Verified:** 2026-12-29T14:15:00Z, at `7945ad94`
**Status:** passed
**Re-verification:** Yes. This is a regression re-check before v1.0 is closed.

## Goal Achievement

All 16 must-haves still hold: 14 are verified and 2 pass by the owner's overrides. No truth changed state.

Twelve covered files changed since `1980415d`. The spike evidence, the ADRs, `SPIKE-REPORT.md`, `baseline/results.json`, the traces and `image-diff-policy.toml` did not. The two spike crates that were deleted (s06, s08) live on in the product code, where their tests pass.

**Where the evidence comes from:**

- The full gate ran on `25829921`. HEAD differs from it only in `.planning`. The suite log says 5914 passed, 0 failed, 1 ignored (a documentation example in `uno-element`).
- On `7945ad94`, GitHub shows all ten `ci` jobs and both `wasm-dotnet` jobs green.
- This verifier ran no build and no test. It read the logs, the diffs and the code.

### Observable Truths

| # | Truth | Status | Evidence at `7945ad94` |
|---|-------|--------|----------|
| 1 | SC1: Skia C API coverage table, raster scene, go/no-go | ✓ VERIFIED | `coverage.md`, the scene and ADR 0001 are unchanged. imagediff.log: `s01-scene` 0/1,032,192 px, PASS. `run.ps1` of s01 now calls the shared `tools/fetch-skia.ps1` for its download |
| 2 | SC2a: a Rust staticlib links into .NET 11 browser-wasm from a clean machine | ✓ VERIFIED | The `s02` job of `wasm-dotnet` still builds the spike on a clean runner and is green on `7945ad94`. The new `production` job does the same with the real `uno-capi` library, also green |
| 3 | SC2b: a Rust host on wasm32-unknown-emscripten draws Skia from requestAnimationFrame | ✓ VERIFIED | The s03 evidence is unchanged. The product host (`crates/uno-host-wasm`) does the same in the `wasm-browser` job, green |
| 4 | SC3a: the winit host survives resize and the Windows modal loop | ✓ VERIFIED (person, 2026-12-15 and 2026-12-16) | The spike and `pump.log` are unchanged. `crates/uno-host` grew (priority lanes, timer IDs, input types), but `init`/`pump`/`next_wake`/`post` kept their contract, and its 23 tests pass. The `SetTimer` workaround is now in `uno-host-win32/src/host.rs:468-482`. The spike was not built again against the new `uno-host` |
| 5 | SC3b: re-entrancy torture test, zero "already borrowed" | ✓ VERIFIED | The spike crate was removed by plan 02-14. The same script and the same expected order run on the real store: `uno-props/tests/reentrancy.rs`, `spike_06_torture_order_on_real_store` ok. For real layout: `reentrant_update_layout_from_measure_override_returns_without_recursing` ok |
| 6 | SC3c: a cross-language cycle is freed through the tracker hook | ✓ VERIFIED | The s07 code and `gc-host.log` are unchanged. `tracker_hook_reports_root_flag_transitions` passes on the product type |
| 7 | SC4a: shaping, breaks and bidi diffed against HarfBuzz and ICU | ✓ VERIFIED | The s05 evidence and the oracle are unchanged. The product code passes the same corpus: `shaping_corpus_matches_harfbuzz_oracle`, `line_breaks_match_oracle_scenes`, `bidi_levels_match_oracle_scenes` |
| 8 | SC4b: the API model generates Rust tables, a C header and stable IDs | ✓ VERIFIED | `api-gen check` is clean. The model grew from about 20 types to the full set, and none of the 209 IDs of Phase 1 changed (compared by script). `t2_add_type_keeps_ids_changes_fingerprint`, `t3_value_type_change_changes_fingerprint_only` and `t4_whitespace_does_not_change_anything` cover the fingerprint; the 24 model tests pass |
| 9 | SC5a: trimmed published Uno app (Chefs **and** Gallery) with traces and sizes | ✓ PASSED (override) | Accepted by Steve Bilogan, 2026-12-16T00:15:00Z. `results.json` is unchanged: Chefs default and aggressive have 5 runs each, Gallery only untrimmed |
| 10 | SC5b: the size-budget CI fails a deliberately regressed build | ✓ VERIFIED | size.log: 6,931,456 of 7,119,974 bytes. canary.log: 7,455,744 bytes, "OVER BUDGET by 335770 bytes", exit 1. The owner changed the headroom to 5% on 2026-12-22, and the canary grew to 512 KiB so that it still exceeds it. The CI step demands exit 1 on Windows and Linux |
| 11 | SC5c: image-diff harness with provenance and a diff image | ✓ VERIFIED | `--all`: 84 goldens, 0 failed, each with a provenance file. The harness is stricter than before: a comparison that excludes every pixel now fails. The CPU tolerance is unchanged |
| 12 | 01-12 (WR-09): one build per cell; runs and traces discarded when the publish is redone | ✓ PASSED (override) | Accepted by Steve Bilogan, 2026-12-16T00:38:37Z. `run.ps1` is unchanged, so the CR-01 defect is still there. The condition of the override holds: nobody has measured the baseline again |
| 13 | 01-12: bounded, sampled publish; failures recorded as not_completed with previous_attempts | ✓ VERIFIED | `run.ps1` and `results.json` unchanged |
| 14 | 01-13: SPIKE-REPORT Chefs provenance; ADR 0001 addendum | ✓ VERIFIED | Both files unchanged |
| 15 | 01-14: ICU break iterator inside `fixed`; evidence unchanged | ✓ VERIFIED | `Program.cs`, `oracle.json` and `diff.md` unchanged |
| 16 | 01-15: Gallery default re-attempted, diagnosed, escalated, recorded | ✓ VERIFIED | The record is unchanged. BASELINE.md only gained a section for the Phase 7 stress run, which states that it makes no speed claim |

**Score:** 16/16 verified (2 by override, 0 behavior-unverified).

### Advisory (New Scope, Unevidenced)

| # | Finding | Category | Why Advisory |
|---|---------|----------|--------------|
| 1 | The baseline's frame interval of about 31 ms is probably the refresh rate of a remote session | other | BASELINE.md already warns against reading it as a cost. Phase 3 found the likely cause later. It matters only when somebody compares frame times |

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| Spike READMEs, SPIKE-REPORT.md, ADR 0001-0004 | ✓ VERIFIED | Present. The s06 and s08 READMEs now say where the code went |
| size and image-diff tooling, ci.yml | ✓ VERIFIED | Blocking on Windows. The Linux image diff is still informational, as in Phase 1 |
| `baseline/{run.ps1,smoke.ps1,BASELINE.md,results.json,traces/}` | ✓ VERIFIED (override on run.ps1 CR-01) | 30 trace files present |
| `spikes/s04-winit-pump/evidence/pump.log` | ✓ VERIFIED | Unchanged |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| run.ps1 | results.json (failure + previous_attempts) | WIRED | Unchanged |
| run.ps1 | results.json (runs from one build) | PARTIAL, overridden | CR-01, deferred by the owner |
| SPIKE-REPORT.md | results.json Chefs cells | WIRED | Unchanged |
| Program.cs | s05 oracle.json | WIRED | Unchanged |
| ci.yml | xtask size / canary / image-diff | WIRED | `ci.yml` lines 122, 124-132 and 292; also runs on pull requests now |
| wasm-dotnet.yml | s02 spike | WIRED | Through `tools/wasm/check-dotnet.ps1 -Case Spike` |

### Behavioral Spot-Checks

| Behavior | Source | Result | Status |
|----------|---------|--------|--------|
| Size budget and canary | size.log, canary.log | within the budget; the canary fails | ✓ PASS |
| All goldens | imagediff.log | 84 goldens, 0 failed | ✓ PASS |
| Model drift | apigen.log | clean | ✓ PASS |
| xtask tests | suite.log | 111 passed | ✓ PASS |
| ID stability since Phase 1 | script over `ids.lock` | 209 IDs, 0 changed | ✓ PASS |
| Clean-machine link into .NET 11 | GitHub, `wasm-dotnet` on `7945ad94` | `production` and `s02` success | ✓ PASS |

### Checks By a Person (from the plans)

| Plan | Check | State |
|------|-------|-------|
| 01-05 | Drag, resize and hold the title bar of the s04 window | Done by the owner on 2026-12-15 (01-05-SUMMARY); the measurement was repeated on 2026-12-16 |
| 01-10 | Accept the pinned versions as the baseline (D-09) | Done by the owner on 2026-12-16 (01-UAT.md test 1) |
| 01-10 | Look at a Chefs and a Gallery trace, and start a published exe by hand | **No record that anybody did this.** The earlier reports did not say so. It does not hold the phase back, because the question behind it (do the traces show the real apps?) can be answered from the files. This verifier read the three run-1 SpeedScope files: Chefs builds its ShellControl and WelcomePage, Gallery its Shell and samples, no error page or unhandled exception appears, and every later run has between 556 and 588 frames |

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|-------------|--------|----------|
| SPIKE-01 | 01-02 | ✓ SATISFIED | Truth 1 |
| SPIKE-02 | 01-04 | ✓ SATISFIED | Truth 2 |
| SPIKE-03 | 01-03 | ✓ SATISFIED | Truth 3 |
| SPIKE-04 | 01-05 | ✓ SATISFIED | Truth 4 |
| SPIKE-05 | 01-06, 01-14 | ✓ SATISFIED | Truths 7, 15 |
| SPIKE-06 | 01-07 | ✓ SATISFIED | Truth 5 |
| SPIKE-07 | 01-08 | ✓ SATISFIED | Truth 6 |
| SPIKE-08 | 01-09 | ✓ SATISFIED | Truth 8 |
| TOOL-04 | 01-10, 01-12, 01-13, 01-15 (01-16 superseded) | ✓ SATISFIED (override) | Truths 9, 12, 13, 16 |
| TOOL-05 | 01-01 | ✓ SATISFIED | Truth 10 |
| TOOL-06 | 01-11 | ✓ SATISFIED | Truth 11 |

All 11 requirement IDs of the phase are accounted for, and REQUIREMENTS.md marks them Complete.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `baseline/run.ps1` | 466-489, 620 | Review CR-01: reset not persisted | ⚠️ Warning (overridden) | Must be fixed before the next baseline measurement |
| `baseline/run.ps1` | 573-608 | Review WR-01: a cell rewrite drops `note` / `comparability_note` | ⚠️ Warning | Matters on any re-run of gallery-untrimmed |
| `docs/adr/0001-skia-binding.md` | 38, 43, 61-64 | Review WR-06: wording inconsistent with the addendum | ⚠️ Warning | Wording only |
| `baseline/BASELINE.md` | 435-443 | Review IN-13, IN-14: loose wording of the sign-off, no pointer to its record | ℹ️ Info | Traceability only |

The changed files contain no debt marker. `image_diff.rs:716` names the escape form `\uXXXX`, and `plan_gate.rs:535` is test data for the check that looks for "TBD".

### Prohibitions (judgment-tier, non-authoritative)

Carried over from the previous reports. Spot checks found no violation. **unverified-prohibition: human review recommended** (the owner-directed Uno.Sdk 7.1-dev / NU1605 attempts of 01-15 fall outside the plan's class of mitigations; both were disclosed).

### Human Verification Required

None. See "Checks By a Person" for the one plan item that has no record.

### Gaps Summary

There are no gaps. Two must-haves pass by the owner's overrides, and the reasons for both still apply. Before anybody measures the baseline again, CR-01 in `baseline/run.ps1` must be fixed, and the frame times should be measured on a local console session.

---

_Verified: 2026-12-29T14:15:00Z_
_Verifier: Claude (gsd-verifier)_

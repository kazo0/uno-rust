---
phase: 01-spikes-baseline-and-tooling
verified: 2026-12-16T02:00:00Z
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
  - "tools/xtask/src/image_diff.rs"
  - "tools/xtask/src/main.rs"
covered_digest: "v4:sha256:95eef8fb269463a5dd4cebd04b14b49058d877b83c1ba02ba77d09880eca7c6e"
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
  previous_status: human_needed
  previous_score: 16/16
  gaps_closed:
    - "D-09 human item: owner confirmed the two-machine provenance (01-UAT.md test 1, result pass); BASELINE.md line 435 retitled 'Owner sign-off (D-09, confirmed 2026-12-16)' in commit 1980415"
  gaps_remaining: []
  regressions: []
human_verification: []
---

# Phase 1: Spikes, Baseline and Tooling Verification Report

**Phase Goal:** Every gating assumption is proven or refuted in writing, an Uno baseline is measured, and size and image-diff tooling are in CI before any porting starts.
**Verified:** 2026-12-16T02:00:00Z
**Status:** passed
**Re-verification:** Yes. This is the third and final re-verification, after the owner's D-09 sign-off.

## Goal Achievement

All 16 must-haves hold: 14 are verified and 2 pass by owner override. No human items remain.

Since the previous report (efafe02), the only covered input that changed is `baseline/BASELINE.md`, in commit 1980415. That commit retitles the line-435 paragraph from "Owner review needed (D-09)" to "Owner sign-off (D-09, confirmed 2026-12-16)" and records that the owner confirmed the two-machine provenance (sizes compare across machines, timings do not). `git diff efafe02 HEAD` touches no other covered file; the other changes are planning docs (01-UAT.md, 01-REVIEW.md, 01-REVIEW-DISPOSITION.md, COVERAGE.md). The recomputed `covered_digest` changed from e645a8e5… to 95eef8fb… because of that single docs edit. No code, CI or evidence file changed, so the earlier behavioural checks still stand and were not re-run.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: Skia C API coverage table, raster scene, go/no-go | ✓ VERIFIED | Inputs unchanged. Previous `cargo xtask image-diff --all`: 0/1,032,192 px, RESULT=PASS |
| 2 | SC2a: Rust staticlib links into .NET 11 browser-wasm from a clean machine | ✓ VERIFIED | Inputs unchanged (CI run 49535141925) |
| 3 | SC2b: Rust host on wasm32-unknown-emscripten draws Skia from rAF | ✓ VERIFIED | Inputs unchanged (committed run.log, 120 distinct frames) |
| 4 | SC3a: winit host survives resize and the Windows modal loop | ✓ VERIFIED (owner re-run) | Owner's interactive re-run: `PASSING=paint:89986pumps,settimer:1198pumps`, `WINNER=settimer`. The verdicts match the committed pump.log; the raw counts differ (committed: `paint:33061, settimer:1088`) |
| 5 | SC3b: re-entrancy torture test, zero "already borrowed" | ✓ VERIFIED | Inputs unchanged (6 passed) |
| 6 | SC3c: cross-language cycle freed via tracker hook | ✓ VERIFIED | Inputs unchanged |
| 7 | SC4a: text shaping, breaks and bidi diffed vs HarfBuzz+ICU | ✓ VERIFIED | Inputs unchanged (ORACLE SAME) |
| 8 | SC4b: API model generates Rust tables, C header and stable IDs | ✓ VERIFIED | Inputs unchanged (9 tests, `check` exit 0) |
| 9 | SC5a: trimmed published Uno app (Chefs **and** Gallery) with traces and sizes | ✓ PASSED (override) | Uno 7 + ILLink trim does not complete (#136766). Chefs (Uno 6.6) is the trimmed baseline; Gallery is an untrimmed ceiling. Accepted by Steve Bilogan, 2026-12-16T00:15:00Z. The D-09 sign-off now explicitly covers the Uno-generation and two-machine splits behind this baseline |
| 10 | SC5b: size-budget CI fails a deliberately regressed build | ✓ VERIFIED | Inputs unchanged (actual=108544 max=174080, exit 0; canary exit 1) |
| 11 | SC5c: image-diff harness with provenance and a diff image | ✓ VERIFIED | Inputs unchanged |
| 12 | 01-12 (WR-09): one build per cell; runs and traces discarded when the publish is redone | ✓ PASSED (override) | The normal path is verified; the CR-01 interrupted-run path is deferred to the next baseline re-measure. Accepted by Steve Bilogan, 2026-12-16T00:38:37Z. run.ps1 is unchanged, so the defect still exists in code |
| 13 | 01-12: bounded, sampled publish; failures recorded as not_completed with previous_attempts | ✓ VERIFIED | Unchanged |
| 14 | 01-13: SPIKE-REPORT Chefs provenance; ADR 0001 addendum | ✓ VERIFIED | Unchanged |
| 15 | 01-14: ICU break iterator inside `fixed`; evidence unchanged | ✓ VERIFIED | Unchanged |
| 16 | 01-15: Gallery default re-attempted, diagnosed, escalated, recorded | ✓ VERIFIED | Unchanged. BASELINE.md:435 now carries the owner's D-09 sign-off |

**Score:** 16/16 verified (2 by override, 0 behavior-unverified).

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| Spike READMEs, SPIKE-REPORT.md, ADR 0001-0004 | ✓ VERIFIED | Unchanged |
| size-budget / image-diff tooling + ci.yml | ✓ VERIFIED | Unchanged |
| `baseline/{run.ps1,smoke.ps1,BASELINE.md,results.json,traces/}` | ✓ VERIFIED (override on run.ps1 CR-01) | BASELINE.md D-09 paragraph now records the sign-off. The CR-01 defect is deferred, not fixed |
| `spikes/s04-winit-pump/evidence/pump.log` | ✓ VERIFIED | Committed log stands; the owner's re-run reproduced its verdicts on a second machine |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| run.ps1 | results.json (failure + previous_attempts) | WIRED | Unchanged |
| run.ps1 | results.json (runs from one build) | PARTIAL, overridden | CR-01, deferred by the owner |
| SPIKE-REPORT.md | results.json Chefs cells | WIRED | Unchanged |
| Program.cs | s05 oracle.json | WIRED | Unchanged |
| ci.yml | xtask size / canary / image-diff | WIRED | Unchanged |
| BASELINE.md D-09 paragraph | 01-UAT.md test 1 (pass) | WIRED (implicit) | Same decision, same date; BASELINE does not cite the UAT record (review IN-14) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Covered-input drift | `git diff efafe02 HEAD` + `verification.fingerprint` | Only BASELINE.md changed (docs paragraph); new digest 95eef8fb… | ✓ PASS |
| D-09 sign-off recorded | read BASELINE.md:435-443, 01-UAT.md | Heading "Owner sign-off (D-09, confirmed 2026-12-16)"; UAT status complete, test 1 pass ("confirmed d-09") | ✓ PASS |
| s04 modal loop | owner interactive re-run (previous report) | None FAIL / Paint PASS / SetTimer PASS, WINNER=settimer | ✓ PASS (owner) |

Build and test checks (size, image-diff, xtask/api-gen/s05/s06 tests, oracle) were not repeated. None of their inputs changed since they last passed.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|-------------|--------|----------|
| SPIKE-01 | 01-02 | ✓ SATISFIED | Truth 1 |
| SPIKE-02 | 01-04 | ✓ SATISFIED | Truth 2 |
| SPIKE-03 | 01-03 | ✓ SATISFIED | Truth 3 |
| SPIKE-04 | 01-05 | ✓ SATISFIED | Truth 4 (owner re-run) |
| SPIKE-05 | 01-06, 01-14 | ✓ SATISFIED | Truths 7, 15 |
| SPIKE-06 | 01-07 | ✓ SATISFIED | Truth 5 |
| SPIKE-07 | 01-08 | ✓ SATISFIED | Truth 6 |
| SPIKE-08 | 01-09 | ✓ SATISFIED | Truth 8 |
| TOOL-04 | 01-10, 01-12, 01-13, 01-15 (01-16 superseded) | ✓ SATISFIED (override) | Chefs trimmed baseline; Gallery and CR-01 covered by overrides; D-09 signed off |
| TOOL-05 | 01-01 | ✓ SATISFIED | Truth 10 |
| TOOL-06 | 01-11 | ✓ SATISFIED | Truth 11 |

All 11 phase requirement IDs are accounted for; none are orphaned. REQUIREMENTS.md still shows them as Pending; updating that belongs to the phase-complete step.

### Prohibitions (judgment-tier, non-authoritative)

Unchanged from the previous report. Spot checks found no violations. **unverified-prohibition: human review recommended** (the 01-15 owner-directed Uno.Sdk 7.1-dev / NU1605 attempts fall outside the plan's mitigation class; both were disclosed).

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `baseline/run.ps1` | 466-489, 620 | Review CR-01: reset not persisted | ⚠️ Warning (overridden) | Must be fixed before the next baseline re-measure |
| `baseline/run.ps1` | 573-608 | Review WR-01: a cell rewrite drops `note` / `comparability_note` | ⚠️ Warning | Matters on any re-run of gallery-untrimmed |
| `docs/adr/0001-skia-binding.md` | 38, 43, 61-64 | Review WR-06: wording inconsistent with the addendum | ⚠️ Warning | Wording only |
| `baseline/BASELINE.md` | 439-440 | Review IN-13: sign-off puts all Gallery trimmed attempts on the EPYC machine; attempt 1 ran on the 01-10 laptop | ℹ️ Info | Wording looser than the provenance tables; does not change any measured cell |
| `baseline/BASELINE.md` | 435-439 | Review IN-14: sign-off does not cite its record (01-UAT.md test 1) | ℹ️ Info | Traceability only |

No TBD/FIXME/XXX markers. The previous Info row ("Owner review needed (D-09)" at line 435) is resolved.

**Working-tree note:** `TOOLCHAIN.md`, `.planning/state.json` and `.planning/milestone.lock` have uncommitted edits outside this verification's scope.

### Human Verification Required

None. The D-09 item is answered (01-UAT.md test 1, pass; BASELINE.md retitled in 1980415).

### Gaps Summary

There are no gaps and no open human items. Two must-haves pass by owner override (SC5a Gallery trimmed; CR-01/WR-09 deferred to the next baseline re-measure). The CR-01 defect is still in `baseline/run.ps1` and must be fixed before the next baseline measurement. Review findings IN-13 and IN-14 are wording and traceability notes on the new sign-off paragraph and do not block the phase.

---

_Verified: 2026-12-16T02:00:00Z_
_Verifier: Claude (gsd-verifier)_

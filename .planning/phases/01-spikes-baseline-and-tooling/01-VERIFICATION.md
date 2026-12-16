---
phase: 01-spikes-baseline-and-tooling
verified: 2026-12-16T01:30:00Z
status: human_needed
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
covered_digest: "v4:sha256:e645a8e541eee8a91ca9d458c5e140aeba2f29b400167018095df098d3235c5b"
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
  previous_status: gaps_found
  previous_score: 14/16
  gaps_closed:
    - "01-12 truth 1 (WR-09) partial / review CR-01: closed by the owner's override (accepted 2026-12-16T00:38:37Z), deferred to the next baseline re-measure. run.ps1 is unchanged, so the defect itself remains"
    - "SC3a behavior-unverified: answered by the owner's interactive s04 re-run (None FAIL, Paint PASS, SetTimer PASS, WINNER=settimer)"
  gaps_remaining: []
  regressions: []
human_verification:
  - test: "Confirm the D-09 sign-off covers the two-machine provenance (01-10 laptop vs AMD EPYC gap-closure machine), then retitle BASELINE.md 'Owner review needed (D-09)' (line 435)"
    expected: "Owner confirms. The paragraph records the Uno split as accepted, but its heading still reads 'needed' and the machine split is stated, not explicitly signed off"
    why_human: "Owner decision; the verifier cannot record it"
---

# Phase 1: Spikes, Baseline and Tooling Verification Report

**Phase Goal:** Every gating assumption is proven or refuted in writing, an Uno baseline is measured, and size and image-diff tooling are in CI before any porting starts.
**Verified:** 2026-12-16T01:30:00Z
**Status:** human_needed
**Re-verification:** Yes. This is the second re-verification, after the owner's CR-01 override and s04 re-run.

## Goal Achievement

All 16 must-haves now hold: 14 are verified and 2 pass by owner override. Nothing in the covered inputs has changed since the previous report. HEAD is still 252420a, and the recomputed `covered_digest` matches the previous one byte for byte. Fast regressions are still green.

One owner item remains open: the D-09 wording and sign-off. That keeps the status at `human_needed`.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: Skia C API coverage table, raster scene, go/no-go | ✓ VERIFIED | Regression: `cargo xtask image-diff --all` gives 0/1,032,192 px, RESULT=PASS (re-run now) |
| 2 | SC2a: Rust staticlib links into .NET 11 browser-wasm from a clean machine | ✓ VERIFIED | Inputs unchanged (CI run 49535141925) |
| 3 | SC2b: Rust host on wasm32-unknown-emscripten draws Skia from rAF | ✓ VERIFIED | Inputs unchanged (committed run.log, 120 distinct frames) |
| 4 | SC3a: winit host survives resize and the Windows modal loop | ✓ VERIFIED (owner re-run) | The owner re-ran `spikes/s04-winit-pump/run.ps1` interactively. Output: `PASSING=paint:89986pumps,settimer:1198pumps`, `WINNER=settimer`. I saw the overwritten pump.log in the working tree before it was restored to HEAD. Machine: Windows 11 Enterprise 26300, a different machine from the committed log (Pro). None: FAIL (modal min 0). SetTimer resize: min 4/100 ms, counter 180/188, posts 47/47, frames at new size 294. SetTimer caption hold: min 4, counter 180/188, posts 46/46, frames 180. Paint: PASS. **Correction:** the verdicts match the committed pump.log, but the numbers do not. The committed log reads `paint:33061, settimer:1088`. This was a fresh run that reproduced the result; it did not produce the same file |
| 5 | SC3b: re-entrancy torture test, zero "already borrowed" | ✓ VERIFIED | Inputs unchanged; previous run (6 passed) stands |
| 6 | SC3c: cross-language cycle freed via tracker hook | ✓ VERIFIED | Inputs unchanged |
| 7 | SC4a: text shaping, breaks and bidi diffed vs HarfBuzz+ICU | ✓ VERIFIED | Inputs unchanged; previous ORACLE SAME re-run stands |
| 8 | SC4b: API model generates Rust tables, C header and stable IDs | ✓ VERIFIED | Inputs unchanged (9 tests, `check` exit 0) |
| 9 | SC5a: trimmed published Uno app (Chefs **and** Gallery) with traces and sizes | ✓ PASSED (override) | Override: Uno 7 + ILLink trim does not complete (#136766). Chefs (Uno 6.6) is the trimmed baseline; Gallery is an untrimmed ceiling. Accepted by Steve Bilogan on 2026-12-16T00:15:00Z |
| 10 | SC5b: size-budget CI fails a deliberately regressed build | ✓ VERIFIED | `cargo xtask size`: actual=108544 max=174080, exit 0 (re-run now). Canary exit 1 from the previous run; inputs unchanged |
| 11 | SC5c: image-diff harness with provenance and a diff image | ✓ VERIFIED | Re-run PASS; diff.png written to `target/image-diff` |
| 12 | 01-12 (WR-09): one build per cell; runs and traces discarded when the publish is redone | ✓ PASSED (override) | Override: the normal path is verified, and the CR-01 interrupted-run path is deferred to the next baseline re-measure. Accepted by Steve Bilogan on 2026-12-16T00:38:37Z. run.ps1 is unchanged, so the defect at lines 466-489/620 still exists in code |
| 13 | 01-12: bounded, sampled publish; failures recorded as not_completed with previous_attempts | ✓ VERIFIED | Unchanged (real 01-15 records in results.json) |
| 14 | 01-13: SPIKE-REPORT Chefs provenance; ADR 0001 addendum | ✓ VERIFIED | Unchanged |
| 15 | 01-14: ICU break iterator inside `fixed`; evidence unchanged | ✓ VERIFIED | Unchanged |
| 16 | 01-15: Gallery default re-attempted, diagnosed, escalated, recorded | ✓ VERIFIED | Unchanged |

**Score:** 16/16 verified (2 by override, 0 behavior-unverified).

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| Spike READMEs, SPIKE-REPORT.md, ADR 0001-0004 | ✓ VERIFIED | Unchanged |
| size-budget / image-diff tooling + ci.yml | ✓ VERIFIED | Regression re-run green |
| `baseline/{run.ps1,smoke.ps1,BASELINE.md,results.json,traces/}` | ✓ VERIFIED (override on run.ps1 CR-01) | Data and docs are consistent. The CR-01 defect is deferred, not fixed |
| `spikes/s04-winit-pump/evidence/pump.log` | ✓ VERIFIED | Committed log stands. The owner's re-run reproduced its verdicts on a second machine |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| run.ps1 | results.json (failure + previous_attempts) | WIRED | Unchanged |
| run.ps1 | results.json (runs from one build) | PARTIAL, overridden | CR-01, deferred by the owner |
| SPIKE-REPORT.md | results.json Chefs cells | WIRED | Unchanged |
| Program.cs | s05 oracle.json | WIRED | Unchanged |
| ci.yml | xtask size / canary / image-diff | WIRED | Unchanged |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Size budget | `cargo xtask size` | actual=108544 max=174080 delta=-65536, exit 0 | ✓ PASS |
| Image diff | `cargo xtask image-diff --all` | 0/1032192, RESULT=PASS, 0 failed | ✓ PASS |
| Covered-input drift | `verification.fingerprint` | digest identical to previous report (e645a8e5…) | ✓ PASS |
| s04 modal loop | owner interactive re-run | None FAIL / Paint PASS / SetTimer PASS, WINNER=settimer | ✓ PASS (owner) |

Other checks (xtask/api-gen/s05/s06 tests, oracle re-run) were not repeated, because their inputs are byte-identical to the previous verification.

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
| TOOL-04 | 01-10, 01-12, 01-13, 01-15 (01-16 superseded) | ✓ SATISFIED (override) | Chefs trimmed baseline. Gallery and CR-01 are covered by overrides |
| TOOL-05 | 01-01 | ✓ SATISFIED | Truth 10 |
| TOOL-06 | 01-11 | ✓ SATISFIED | Truth 11 |

No requirements are orphaned. REQUIREMENTS.md still shows them as Pending; updating that belongs to the phase-complete step.

### Prohibitions (judgment-tier, non-authoritative)

Unchanged from the previous report. Spot checks found no violations. **unverified-prohibition: human review recommended** (the 01-15 owner-directed Uno.Sdk 7.1-dev / NU1605 attempts fall outside the plan's mitigation class, and both were disclosed).

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `baseline/run.ps1` | 466-489, 620 | Review CR-01: reset not persisted | ⚠️ Warning (overridden) | Must be fixed before the next baseline re-measure |
| `baseline/run.ps1` | 573-608 | Review WR-01: a cell rewrite drops `note` / `comparability_note` | ⚠️ Warning | Matters on any re-run of gallery-untrimmed |
| `docs/adr/0001-skia-binding.md` | 38, 43, 61-64 | Review WR-06: wording inconsistent with the addendum | ⚠️ Warning | Wording only |
| `baseline/BASELINE.md` | 435 | "Owner review needed (D-09)" after the decision | ℹ️ Info | Human item |

No TBD/FIXME/XXX markers.

**Working-tree note:** the owner's s04 re-run overwrote `spikes/s04-winit-pump/evidence/pump.log`, and it was restored to HEAD while this verification ran. The re-run numbers exist now only in the owner's console output and in this report. Committing them as a second-machine log is optional. `TOOLCHAIN.md` has uncommitted machine-specific edits (LLVM path, MSVC 14.52) that are outside this verification's scope.

### Human Verification Required

1. **D-09 provenance sign-off wording.** Test: confirm the two-machine split is accepted, then retitle the BASELINE.md "Owner review needed (D-09)" paragraph (line 435). Expected: an explicit sign-off. Why human: this is an owner decision.

### Gaps Summary

There are no gaps. The CR-01 gap from the last report is closed by the owner's override. The defect is still in `baseline/run.ps1` and is due before the next baseline re-measure. The SC3a behavior item is closed by the owner's interactive re-run, which reproduced the committed verdicts (SetTimer PASS through the drag-resize and the caption hold) on a second machine, with different raw counts. The phase is held only by the D-09 wording sign-off.

---

_Verified: 2026-12-16T01:30:00Z_
_Verifier: Claude (gsd-verifier)_

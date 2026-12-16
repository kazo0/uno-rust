---
phase: 01-spikes-baseline-and-tooling
verified: 2026-12-16T01:00:00Z
status: gaps_found
score: 14/16 must-haves verified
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
behavior_unverified: 1
overrides_applied: 1
overrides:
  - must_have: "A trimmed, published Uno app (Chefs and Gallery) has startup and frame-time traces and sizes committed to the repo"
    reason: "Uno 7 + ILLink trim does not complete (dotnet/runtime #136766; Gallery 3h25m/24.7 GB; 6 attempts on 2 machines across ILLink 10.0.11/10.0.16/11.0.1 and Uno.Sdk 7.0.0-dev.87/7.1.0-dev.74). Chefs (Uno 6.6) is the trimmed baseline; Gallery is recorded untrimmed as a size ceiling only."
    accepted_by: "Steve Bilogan"
    accepted_at: "2026-12-16T00:15:00Z"
re_verification:
  previous_status: gaps_found
  previous_score: 9/11
  gaps_closed:
    - "SC5 / 01-10 truth 1: Gallery trimmed baseline (closed by the accepted owner override, option 1; 01-15 re-attempt evidence committed; 01-16 superseded)"
    - "SPIKE-REPORT.md is an accurate gate decision record (D-08): Chefs provenance corrected by 01-13 (a060c82); ADR 0001 addendum added (1de9c6d)"
  gaps_remaining: []
  regressions: []
gaps:
  - truth: "01-12 truth 1 (WR-09): a results.json cell's runs come from one app SHA, one .NET SDK and one traced publish; when a publish is redone the earlier runs and traces are discarded instead of appended to"
    status: partial
    reason: "Holds on the normal path (smoke cases B/C/D per 01-12-SUMMARY), but fails when a traced run throws after a reset. run.ps1 computes $resetReason only from this invocation's $needSize/$needTraced and the stored app_sha/dotnet_sdk (lines 475-478), deletes the cell's traces (482-484), and persists results.json only at the end (620). If dotnet-trace (518) or analyze.cs (536) throws mid-loop, results.json keeps the old build's runs. On the next invocation the new stamps are current and SHA/SDK match after -Force or an argument change, so the old runs are reused (488) and new-build runs are appended after them, pointing at deleted trace files. The runs carry traced_publish_utc, but nothing compares it. Same finding as 01-REVIEW.md CR-01 (disposition: open). No committed cell is affected: Chefs and gallery-untrimmed predate 01-12, and gallery-default is a failure record with 0 runs."
    artifacts:
      - path: "baseline/run.ps1"
        issue: "Lines 466-489 and 620: reset not persisted before the run loop; stored runs not filtered by traced_publish_utc"
    missing:
      - "Reuse only stored runs whose traced_publish_utc equals the current traced stamp's finished_utc (needs Read-Results to keep dates as strings, review WR-02), and/or persist the reset (runs emptied) before the first traced run"
      - "Or: an owner override deferring CR-01 until the next baseline re-measure (no phase-1 consumer remains now that 01-16 is superseded)"
behavior_unverified_items:
  - truth: "SC3a: a winit desktop host driven only by init/pump/next_wake/post survives window resize and the Windows modal loop"
    test: "On an interactive Windows desktop, run `pwsh -File spikes/s04-winit-pump/run.ps1` (it moves the real cursor)"
    expected: "RESULT workaround=None FAIL (caption hold starves the pump, MODAL_PUMP_MIN_PER_100MS=0); RESULT workaround=SetTimer PASS with MODAL_PUMP_MIN_PER_100MS > 0, counter advancing, all posts delivered, frames at the new size during the drag and the caption hold"
    why_human: "Interactive-only test that is never run in CI. The verifier only had the executor's committed pump.log and could not reproduce it without driving the real mouse"
human_verification:
  - test: "Re-run the s04 modal-loop measurement interactively"
    expected: "SetTimer workaround PASS during resize and caption hold, matching spikes/s04-winit-pump/evidence/pump.log"
    why_human: "Moves the real cursor; not automatable here"
  - test: "Confirm the D-09 sign-off covers the two-machine provenance (01-10 laptop vs AMD EPYC gap-closure machine), then retitle BASELINE.md 'Owner review needed (D-09)'"
    expected: "Owner confirms; the paragraph records the Uno split as accepted but its heading still reads 'needed' and the machine split is only stated, not explicitly signed off"
    why_human: "Owner decision; the verifier cannot record it"
---

# Phase 1: Spikes, Baseline and Tooling Verification Report

**Phase Goal:** Every gating assumption is proven or refuted in writing, an Uno baseline is measured, and size and image-diff tooling are in CI before any porting starts.
**Verified:** 2026-12-16T01:00:00Z
**Status:** gaps_found
**Re-verification:** Yes, after gap closure (plans 01-12..01-15; 01-16 superseded)

## Goal Achievement

The roadmap contract holds: all eleven success criteria are met, one of them through the owner's override, and one (SC3a, the s04 modal loop) is backed by a committed log rather than a re-run. Both earlier gaps are closed. Gap 1 is closed by the override, with the 01-15 re-attempt evidence committed. Gap 2 is closed by 01-13's corrected SPIKE-REPORT.

One new gap is in the gap-closure tooling itself. The WR-09 fix in `baseline/run.ps1` (01-12) can still mix builds in one cell if a traced run fails after a reset. No committed baseline data is affected. The fix is small, and an override is a reasonable alternative.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: Skia C API coverage table, raster scene, go/no-go | ✓ VERIFIED | Regression: `cargo xtask image-diff --all` gives 0/1,032,192 px, RESULT=PASS (re-run now) |
| 2 | SC2a: Rust staticlib links into .NET 11 browser-wasm from a clean machine | ✓ VERIFIED | Unchanged since the last verification (CI run 49535141925) |
| 3 | SC2b: Rust host on wasm32-unknown-emscripten draws Skia from rAF | ✓ VERIFIED | Unchanged (committed run.log, 120 distinct frames) |
| 4 | SC3a: winit host survives resize and the Windows modal loop | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | Unchanged. Interactive-only test, so the verifier relies on the committed pump.log. See Human Verification |
| 5 | SC3b: re-entrancy torture test, zero "already borrowed" | ✓ VERIFIED | `cargo test` s06: 6 passed (re-run; evidence log restored afterwards) |
| 6 | SC3c: cross-language cycle freed via tracker hook | ✓ VERIFIED | Unchanged files; previous run evidence stands |
| 7 | SC4a: text shaping, breaks and bidi diffed vs HarfBuzz+ICU | ✓ VERIFIED | `cargo test` s05 passes. Re-ran the **fixed** oracle (post-9f58d36) into scratch: `ORACLE SAME` against the committed oracle.json. This also settles review WR-09 (evidence predates the fix) |
| 8 | SC4b: API model generates Rust tables, C header and stable IDs | ✓ VERIFIED | api-gen tests 9 passed, `api-gen check` exit 0 |
| 9 | SC5a: trimmed published Uno app (Chefs **and** Gallery) with traces and sizes | ✓ PASSED (override) | Override: Uno 7 + ILLink trim does not complete (#136766); Chefs on Uno 6.6 is the trimmed baseline and Gallery is an untrimmed ceiling. Accepted by Steve Bilogan on 2026-12-16T00:15:00Z. The data matches: Chefs default/aggressive have 5 runs each and 10 nettrace files in LFS; gallery-default is `not_completed` with 60 samples and 5 previous_attempts; BASELINE.md records "Owner decision (2026-12-16): option 1 accepted" |
| 10 | SC5b: size-budget CI fails a deliberately regressed build | ✓ VERIFIED | `cargo xtask size`: 108,544 ≤ 174,080, exit 0. `--features size-canary`: exit 1 (re-run now) |
| 11 | SC5c: image-diff harness with provenance and a diff image | ✓ VERIFIED | Re-run PASS, diff.png written. xtask tests 12 passed |
| 12 | 01-12 (WR-09): one build per cell; runs and traces discarded when the publish is redone | ✗ FAILED (partial) | Normal path implemented (`Test-PublishCurrent` ×3, per-run `app_sha`/`dotnet_sdk`/`traced_publish_utc`). Interrupted-run path mixes builds, confirmed by reading run.ps1:466-489/620 (= review CR-01). See Gaps |
| 13 | 01-12: bounded, sampled publish; capped or failed publish recorded as not_completed with previous_attempts | ✓ VERIFIED | Exercised for real by 01-15: the gallery-default `failure` has reason `timeout`, 60 samples and `illink_version` 10.0.16; previous_attempts keeps the 01-10 record (3h25m19s) plus 4 rungs. No user-profile path in results.json. Success path (status `measured`, no `failure`) is present at run.ps1:587 and was proven by smoke case B per the SUMMARY (smoke not re-run: it clones and opens an app window) |
| 14 | 01-13: SPIKE-REPORT states the Chefs provenance the data supports; ADR 0001 records the Uno 7 ILLink finding | ✓ VERIFIED | The false "re-measured at the head" sentence is gone; `d3591606`/6.6.42 and `ff4a2a0f`/7.0.22 are present; the TOOL-04 row carries the override outcome. ADR 0001 has one `## Addendum` with the Decision untouched |
| 15 | 01-14: ICU break iterator stays inside `fixed`; evidence unchanged | ✓ VERIFIED | Program.cs:345-362: `ubrk_open`/`first`/`next`/`close` all inside `fixed (char* p = text)`. Oracle re-run gives ORACLE SAME |
| 16 | 01-15: Gallery default re-attempted bounded, diagnosed, ladder tried, outcome recorded and escalated | ✓ VERIFIED | results.json diff vs 492e6fe changes only `gallery-default` and `_meta` (checked per key). BASELINE.md has the attempts table, per-machine provenance (i7-12800H and AMD EPYC) and `## Owner escalation` with the decision recorded |

**Score:** 14/16 verified (1 present but behavior-unverified, 1 failed). All 11 roadmap SCs are met, one by override.

### Required Artifacts

| Artifact | Status | Details |
|----------|--------|---------|
| Spike READMEs, SPIKE-REPORT.md, ADR 0001-0004 | ✓ VERIFIED | SPIKE-REPORT corrected (gap 2 closed) |
| size-budget / image-diff tooling + ci.yml | ✓ VERIFIED | Regression re-run green |
| `baseline/{run.ps1,smoke.ps1,BASELINE.md,results.json,traces/}` | ⚠️ PARTIAL | Data and docs are consistent. run.ps1 has the CR-01 reset defect (gap) |
| `baseline/frame-hook/BaselinePublish.props` | ✓ VERIFIED | `BaselineILLinkPackVersion` override, a no-op when unset. 11.0.1 and 10.0.11 confirmed in the recorded `illink_version` |
| `tools/oracles/text-oracle/Program.cs` | ✓ VERIFIED | CR-01 (previous review) fixed |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| run.ps1 | results.json (failure + previous_attempts) | WIRED | Real 01-15 records present |
| run.ps1 | results.json (runs from one build) | PARTIAL | Reset not persisted, stored runs not filtered by traced stamp |
| SPIKE-REPORT.md | results.json Chefs cells | WIRED | SHA and Uno.Sdk match the `chefs-*` cells |
| Program.cs | spikes/s05-text/evidence/oracle.json | WIRED | Regenerated output is identical |
| ci.yml | xtask size / canary / image-diff | WIRED | Unchanged |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Size budget | `cargo xtask size` | actual=108544 max=174080, exit 0 | ✓ PASS |
| Canary | `cargo xtask size --features size-canary` | exit 1 | ✓ PASS |
| Image diff | `cargo xtask image-diff --all` | 0/1032192, RESULT=PASS | ✓ PASS |
| xtask tests | `cargo test -p xtask` | 12 passed | ✓ PASS |
| api-gen | tests + `check` | 9 passed, exit 0 | ✓ PASS |
| s05 diff | `cargo test` s05 | passed | ✓ PASS |
| Fixed oracle | `dotnet run text-oracle` to scratch + semantic compare | ORACLE SAME (40 cases) | ✓ PASS |
| s06 torture | `cargo test` s06 | 6 passed | ✓ PASS |
| results.json integrity | per-key compare vs 492e6fe | only `gallery-default`, `_meta` changed | ✓ PASS |
| baseline smoke | `pwsh baseline/smoke.ps1` | not run (clones Chefs, opens a window, minutes) | ? SKIP |
| s04 modal loop | interactive | not run | ? SKIP → human |

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|-------------|--------|----------|
| SPIKE-01 | 01-02 | ✓ SATISFIED | Truth 1 |
| SPIKE-02 | 01-04 | ✓ SATISFIED | Truth 2 |
| SPIKE-03 | 01-03 | ✓ SATISFIED | Truth 3 |
| SPIKE-04 | 01-05 | ? NEEDS HUMAN | Truth 4 |
| SPIKE-05 | 01-06, 01-14 | ✓ SATISFIED | Truths 7, 15 |
| SPIKE-06 | 01-07 | ✓ SATISFIED | Truth 5 |
| SPIKE-07 | 01-08 | ✓ SATISFIED | Truth 6 |
| SPIKE-08 | 01-09 | ✓ SATISFIED | Truth 8 |
| TOOL-04 | 01-10, 01-12, 01-13, 01-15 (01-16 superseded) | ✓ SATISFIED (override) | Requirement text ("a trimmed, published app") met by Chefs; SC5's Gallery part covered by the override. Tooling gap in truth 12 does not affect the committed baseline |
| TOOL-05 | 01-01 | ✓ SATISFIED | Truth 10 |
| TOOL-06 | 01-11 | ✓ SATISFIED | Truth 11 |

No requirements are orphaned. REQUIREMENTS.md still lists all eleven as Pending, which is housekeeping for the phase-complete step.

### Prohibitions (judgment-tier, non-authoritative, flagged for human review)

Spot checks found no violations. 01-13 changed no baseline numbers and left the ADR Decision section alone. 01-14 changed only `Breaks`. 01-15 did not modify Gallery sources (the 7.1-dev global.json change was in the gitignored clone and was restored, per the SUMMARY), changed no chefs-* or gallery-untrimmed cell (verified per key), raised no cap above its limit, re-ran no capped rung, and did not decide the override itself (the owner did, commit 735d477). The 01-15 Uno.Sdk 7.1-dev and `NoWarn=NU1605` attempts fall outside the plan's mitigation class. They were owner-directed and disclosed. **unverified-prohibition: human review recommended.**

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `baseline/run.ps1` | 466-489, 620 | Review CR-01: reset not persisted; stale runs mixed after a failed traced run | 🛑 Blocker (gap, truth 12) | Future re-measures only; committed data unaffected |
| `baseline/run.ps1` | 573-608 | Review WR-01: a cell rewrite drops hand-written `note` / `comparability_note` keys | ⚠️ Warning | Would lose the machine-readable "size ceiling" guard on gallery-untrimmed if it is ever re-run |
| `docs/adr/0001-skia-binding.md` | 38, 43, 61-64 | Review WR-06: "ILLink 10.0.16"-only wording and "is tracked" contradict the addendum's later paragraph and the owner decision | ⚠️ Warning | Gate record internally inconsistent; outcome itself stated at line 57 |
| `baseline/BASELINE.md` | 435 | Heading "Owner review needed (D-09)" after the decision was recorded | ℹ️ Info | See human item 2 |
| override `accepted_at` | — | 00:15Z, four minutes after the commit that records it (735d477, 00:10:59Z) (review IN-03) | ℹ️ Info | Cosmetic. The override was written into the files by an agent-co-authored commit under the owner's name; treated as owner-accepted per the orchestrator's instruction |

No TBD/FIXME/XXX markers in the files these plans modified.

### Human Verification Required

1. **s04 modal-loop re-run.** Test: `pwsh -File spikes/s04-winit-pump/run.ps1` on an interactive Windows desktop. Expected: the SetTimer workaround passes through the drag-resize and the caption hold. Why human: it moves the real cursor.
2. **D-09 provenance sign-off wording.** Test: confirm the two-machine split is accepted, then retitle the BASELINE.md "Owner review needed (D-09)" paragraph. Expected: an explicit sign-off. Why human: this is an owner decision.

### Gaps Summary

There is one gap, and it sits in the tooling that gap closure produced, not in the phase goal. `baseline/run.ps1` keeps a cell to one build on every path except one: a traced run fails after a reset, and the next run then appends to the old build's runs. The fix is a few lines. Filter the stored runs by `traced_publish_utc`, or persist the emptied cell before the first traced run. Nothing in phase 1 will re-run `run.ps1` now that 01-16 is superseded. If you'd rather defer it to the next baseline re-measure, this override closes the gap:

```yaml
overrides:
  - must_have: "01-12 truth 1 (WR-09): a results.json cell's runs come from one app SHA, one .NET SDK and one traced publish; when a publish is redone the earlier runs and traces are discarded instead of appended to"
    reason: "Normal path verified; the interrupted-traced-run path (review CR-01) affects only future re-measures, and no phase-1 plan re-runs run.ps1. Fix before the next baseline measurement."
    accepted_by: "<owner>"
    accepted_at: "<ISO timestamp>"
```

---

_Verified: 2026-12-16T01:00:00Z_
_Verifier: Claude (gsd-verifier)_

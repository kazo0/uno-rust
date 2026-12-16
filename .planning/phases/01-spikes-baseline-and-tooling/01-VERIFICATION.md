---
phase: 01-spikes-baseline-and-tooling
verified: 2026-12-15T20:10:00Z
status: gaps_found
score: 9/11 must-haves verified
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
  - "SPIKE-REPORT.md"
  - "api/model/ids.lock"
  - "baseline/BASELINE.md"
  - "baseline/results.json"
  - "baseline/run.ps1"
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
  - "spikes/s06-reentrancy/README.md"
  - "spikes/s07-lifetime/README.md"
  - "spikes/s08-api-model/README.md"
  - "tests/golden/s01-scene.json"
  - "tools/api-gen/src/lib.rs"
  - "tools/oracles/text-oracle/Program.cs"
  - "tools/xtask/src/image_diff.rs"
  - "tools/xtask/src/main.rs"
covered_digest: "v4:sha256:5c7a2fa307db26dbbe66252685e85cc9037ad5df6a8f00400dbafdb6c492396c"
behavior_unverified: 1
overrides_applied: 1
overrides:
  - must_have: "A trimmed, published Uno app (Chefs and Gallery) has startup and frame-time traces and sizes committed to the repo"
    reason: "Uno 7 + ILLink trim does not complete (dotnet/runtime #136766; Gallery 3h25m/24.7 GB; 6 attempts on 2 machines across ILLink 10.0.11/10.0.16/11.0.1 and Uno.Sdk 7.0.0-dev.87/7.1.0-dev.74). Chefs (Uno 6.6) is the trimmed baseline; Gallery is recorded untrimmed as a size ceiling only."
    accepted_by: "Steve Bilogan"
    accepted_at: "2026-12-16T00:15:00Z"
gaps:
  - truth: "SC5 / 01-10 truth 1: A trimmed, published Uno app (Chefs AND Gallery) has startup and frame-time traces and sizes committed, in two configurations (default trimmed, aggressive)"
    status: partial
    reason: "Chefs is measured trimmed in both configurations at d3591606 (Uno.Sdk 6.6.42) with 20 LFS traces. Gallery has no trimmed measurement at all: gallery-default is 'not_completed' (ILLink killed after 3 h 25 min, 24.7 GB), gallery-aggressive is 'not_attempted'. Only an untrimmed size-ceiling row exists, and BASELINE.md says it must not be used as the trimmed figure. No later phase picks this up."
    artifacts:
      - path: "baseline/results.json"
        issue: "gallery-default status=not_completed, gallery-aggressive status=not_attempted"
      - path: "baseline/BASELINE.md"
        issue: "Gallery rows 'not completed' / 'not attempted'; Owner review (D-09) of the Chefs 6.6 vs Gallery 7.0-dev split is still open"
    missing:
      - "A trimmed Gallery measurement (default + aggressive), OR an owner-accepted override recording that Uno 7 + ILLink 10.0.16 trim is pathological and Gallery stands as untrimmed ceiling only"
      - "Owner sign-off on the baseline SHAs/traces (D-09), which BASELINE.md asks for"
  - truth: "SPIKE-REPORT.md is an accurate gate decision record (D-08)"
    status: failed
    reason: "SPIKE-REPORT.md line 33 says 'Chefs was re-measured at the head of uno.chefs PR #1781'. The committed data contradicts this: results.json and BASELINE.md both carry Chefs at d3591606 (Uno.Sdk 6.6.42). HANDOFF-MACHINE-MOVE.md records that the re-measure at ff4a2a0f was attempted and stopped (Uno 7 ILLink stall), with its checkbox still unticked. The gate record makes a provenance claim the evidence does not support."
    artifacts:
      - path: "SPIKE-REPORT.md"
        issue: "Line 33 claims a Chefs re-measure at PR #1781 that the baseline files do not show"
    missing:
      - "Correct SPIKE-REPORT.md TOOL-04 note: Chefs measured at d3591606 / Uno.Sdk 6.6.42; re-measure at ff4a2a0f (Uno.Sdk 7.0.22) stopped on the same ILLink stall as Gallery"
      - "Record the 'Uno 7 + ILLink 10.0.16' finding in ADR 0001 / the size-budget note, as HANDOFF-MACHINE-MOVE.md asks"
behavior_unverified_items:
  - truth: "SC3a: a winit desktop host driven only by init/pump/next_wake/post survives window resize and the Windows modal loop"
    test: "On an interactive Windows desktop, run `pwsh -File spikes/s04-winit-pump/run.ps1` (it moves the real cursor)"
    expected: "RESULT workaround=None FAIL (caption hold starves the pump, MODAL_PUMP_MIN_PER_100MS=0); RESULT workaround=SetTimer PASS with MODAL_PUMP_MIN_PER_100MS > 0, counter advancing, all posts delivered, frames at the new size during the drag and the caption hold"
    why_human: "Interactive-only test that is never run in CI. The verifier only had the executor's committed pump.log and could not reproduce it without driving the real mouse"
human_verification:
  - test: "Re-run the s04 modal-loop measurement interactively"
    expected: "SetTimer workaround PASS during resize and caption hold, matching spikes/s04-winit-pump/evidence/pump.log"
    why_human: "Moves the real cursor; not automatable here"
  - test: "Owner sign-off on TOOL-04 baseline provenance (app SHAs, Uno generations split 6.6 vs 7.0-dev, traces)"
    expected: "Owner accepts or redirects the baseline SHAs per D-09"
    why_human: "Explicit owner decision requested in BASELINE.md"
---

# Phase 1: Spikes, Baseline and Tooling Verification Report

**Phase Goal:** Every gating assumption is proven or refuted in writing, an Uno baseline is measured, and size and image-diff tooling are in CI before any porting starts.
**Verified:** 2026-12-15T20:10:00Z
**Status:** gaps_found
**Re-verification:** No (initial verification)

## Goal Achievement

All eight gating spikes hold up against evidence I reproduced, and both tools run in CI. The gap is the baseline. Chefs is measured. Gallery, which roadmap SC5 names explicitly, has no trimmed measurement. The gate record (SPIKE-REPORT.md) also claims a Chefs re-measure that never landed.

### Observable Truths

| # | Truth (roadmap SC) | Status | Evidence |
|---|-------|--------|----------|
| 1 | SC1: coverage table of every `SK*` call vs the C API, headless raster scene in Uno's paint vocabulary, go/no-go recorded | ✓ VERIFIED | `coverage.md`/`.csv`: 1,120 call sites, 372 members, 0 unexported in 4.158.1/4.159.0. README: `Verdict: GO`. ADR 0001. Scene drawn through the C API: `cargo xtask image-diff --all` gives 0/1,032,192 px differing from the Uno-made golden, RESULT=PASS (run by verifier) |
| 2 | SC2a: Rust staticlib links into a .NET 11 browser-wasm app from a clean machine; calls both directions | ✓ VERIFIED | `wasm-dotnet` CI run 49535141925 (success) log: `ADD=5 CALLBACK=OK ALLOC_LIVE=0 SKIA=1 ... PANIC_TRAPPED ... RESULT=PASS`. Workflow installs only `wasm-tools` + rustup. ADR 0002 |
| 3 | SC2b: Rust host on `wasm32-unknown-emscripten` draws a Skia frame from requestAnimationFrame | ✓ VERIFIED | `spikes/s03-rust-wasm/evidence/run.log`: `FRAMES=120 DISTINCT=120 RESULT=PASS`, two screenshots. The same emcc/libSkiaSharp.a/nightly recipe is independently proven on a clean CI runner by SC2a. The s03 EH count was produced by a broken scanner (documented); s02's fixed scanner with a positive control is the evidence relied on |
| 4 | SC3a: winit host via `init`/`pump`/`next_wake`/`post` survives resize and the Windows modal loop | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `crates/uno-host` tests pass (5/5, run by verifier). `pump.log` records None=FAIL, Paint=PASS, SetTimer=PASS. The test is interactive, never runs in CI, and the verifier could not reproduce it. See Human Verification |
| 5 | SC3b: re-entrancy torture test passes in the chosen storage design with zero "already borrowed" panics | ✓ VERIFIED | `cargo test` s06: 6/6 pass, including `rc_matches_expected_order` and `both_designs_produce_identical_logs` (run by verifier). Committed Miri log: 6 passed. ADR 0003 |
| 6 | SC3c: a cross-language reference cycle is freed on both sides through the tracker hook | ✓ VERIFIED | Verifier ran `spikes/s07-lifetime/run.ps1`: positive `NATIVE_LIVE=0 MANAGED_ALIVE=false PASS`; no-hook negative control `NATIVE_LIVE=1 MANAGED_ALIVE=true`; live-tree rooted kept, unrooted freed. cargo tests 6/6 |
| 7 | SC4a: Latin/Arabic/Devanagari/Thai/CJK/emoji shaping, line breaks and bidi diffed vs HarfBuzz+ICU; shaper and bidi source recorded | ✓ VERIFIED | `spike05_diff` test passes. `diff.md`: every script exact, including 9/9 emoji; residuals classified version/tailoring, 0 bug. The verifier re-ran the oracle into scratch and the output matches the committed `oracle.json` semantically (so CR-01 did not corrupt this evidence). ADR 0004 |
| 8 | SC4b: one API model → Rust tables, C header, stable IDs for ~20 types; fingerprint changes only when the model does | ✓ VERIFIED | api-gen tests 9/9 (t1 determinism, t2 add-type, t3 value-type, t4 whitespace, t5 edited lock refused, t6 interrupted write, tombstone, ~20 types). `api-gen check` exit 0. s08 `header_fingerprint_matches` passes |
| 9 | SC5a: trimmed published Uno app (Chefs **and** Gallery) has startup/frame-time traces and sizes committed | ✗ FAILED (partial) | Chefs default+aggressive trimmed: sizes, 20 nettrace files in LFS, first-frame and interval stats. **Gallery: no trimmed result** (default `not_completed`, aggressive `not_attempted`), untrimmed ceiling only. Runs 2-5 `.speedscope.json` are empty profiles (no sampling provider on those runs) |
| 10 | SC5b: size-budget CI fails a deliberately regressed build | ✓ VERIFIED | Verifier ran `cargo xtask size`: 108,544 ≤ 174,080, exit 0. With `--features size-canary`: `OVER BUDGET by 203264 bytes`, exit 1. ci.yml runs both on windows+ubuntu; recent `ci` runs succeed |
| 11 | SC5c: image-diff harness compares candidate vs stored references (host/DPI/theme/font recorded) and reports a diff image | ✓ VERIFIED | `cargo xtask image-diff --all` writes `target/image-diff/s01-scene.diff.png`, PASS. xtask tests 12/12, including `all_fails_on_missing_provenance` and `sidecar_missing_fonts_fails`. CI job `image-diff` gates on windows-latest (run 49619220544 success) |

**Score:** 9/11 truths verified (1 present but behavior-unverified, 1 failed)

### Required Artifacts (summary)

| Artifact | Status | Details |
|----------|--------|---------|
| Spike READMEs s01-s08 with `Verdict:` | ✓ VERIFIED | GO / PROVEN x7 |
| `SPIKE-REPORT.md`, `docs/adr/0001-0004` | ⚠️ PARTIAL | ADRs Accepted with Decision sections. SPIKE-REPORT has a false provenance note (gap 2) |
| `size-budget.toml`, `tools/xtask/src/main.rs`, `.github/workflows/ci.yml` | ✓ VERIFIED | Wired: alias → xtask → budget → CI |
| `tools/xtask/src/image_diff.rs`, `image-diff-policy.toml`, `tests/golden/s01-scene.{png,json}` | ✓ VERIFIED | Policy frozen T=4, F=0.0001 with measurement recorded |
| `baseline/{run.ps1,analyze.cs,BASELINE.md,results.json,traces/}` | ⚠️ PARTIAL | Present for Chefs. Gallery trimmed cells empty |
| `api/model/{ids.lock,uno-api.json}`, `bindings/c/uno.h`, `tools/api-gen` | ✓ VERIFIED | Drift check clean |

### Key Link Verification

| From | To | Status | Details |
|------|----|--------|---------|
| ci.yml | xtask size / canary | WIRED | Inverted canary step expects exit 1 |
| ci.yml | xtask image-diff --all | WIRED | Rebuilds the s01 scene through the C API first |
| wasm-dotnet.yml | s02 run.ps1 | WIRED | Clean runner, wasm-tools + rustup only |
| frame-hook EventSource | baseline/traces | WIRED (Chefs) | FirstFrame/Frame events parsed by analyze.cs into results.json |
| uno-capture | tests/golden/s01-scene.png | WIRED | Sidecar records host, backend, DPI, theme, fonts+SHA |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Size budget passes | `cargo xtask size` | actual=108544 max=174080, exit 0 | ✓ PASS |
| Canary fails budget | `cargo xtask size --features size-canary` | OVER BUDGET by 203264, exit 1 | ✓ PASS |
| Image diff | `cargo xtask image-diff --all` | 0/1032192, RESULT=PASS, diff.png written | ✓ PASS |
| xtask tests | `cargo test -p xtask` | 12 passed | ✓ PASS |
| API model | `cargo test` api-gen + `api-gen check` + s08 tests | 9 + 3 passed, check exit 0 | ✓ PASS |
| Re-entrancy | `cargo test` s06 | 6 passed | ✓ PASS |
| Lifetime cycle | `pwsh spikes/s07-lifetime/run.ps1` | positive/no-hook/live-tree all PASS | ✓ PASS |
| Text diff | `cargo test` s05 + oracle re-run to scratch | 2 passed; oracle JSON semantically identical | ✓ PASS |
| Pump contract | `cargo test` uno-host | 5 passed | ✓ PASS |
| Modal loop (s04) | interactive | not run | ? SKIP → human |
| WASM (s02/s03) | browser | CI log (s02) / committed log (s03) | ✓ (CI evidence) |

Note: the s06 and s07 test runs overwrite their committed evidence logs (review IN-07). The verifier restored both files with `git checkout`.

### Requirements Coverage

| Requirement | Source Plan | Status | Evidence |
|-------------|-------------|--------|----------|
| SPIKE-01 | 01-02 | ✓ SATISFIED | Truth 1 |
| SPIKE-02 | 01-04 | ✓ SATISFIED | Truth 2 (exnref/relink answered in README; #132858 does not reproduce) |
| SPIKE-03 | 01-03 | ✓ SATISFIED | Truth 3 |
| SPIKE-04 | 01-05 | ? NEEDS HUMAN | Truth 4 (log-backed, not reproduced) |
| SPIKE-05 | 01-06 | ✓ SATISFIED | Truth 7 |
| SPIKE-06 | 01-07 | ✓ SATISFIED | Truth 5 |
| SPIKE-07 | 01-08 | ✓ SATISFIED | Truth 6 |
| SPIKE-08 | 01-09 | ✓ SATISFIED | Truth 8 |
| TOOL-04 | 01-10 | ⚠️ PARTIAL | Requirement text ("a trimmed, published app") is met by Chefs. Roadmap SC5's Chefs **and** Gallery is not |
| TOOL-05 | 01-01 | ✓ SATISFIED | Truth 10 |
| TOOL-06 | 01-11 | ✓ SATISFIED | Truth 11 |

Orphaned requirements: none. REQUIREMENTS.md maps exactly these 11 IDs to Phase 1, and every one is claimed by a plan. (REQUIREMENTS.md still shows SPIKE-* and TOOL-04/06 as Pending. That is housekeeping, not a gap.)

### Prohibitions (judgment-tier, non-authoritative LLM verdict, flagged for human review)

The spot-checked prohibitions show no violation. No reference was generated from the Rust candidate (the golden comes from uno-capture). T and F were not loosened. Spike crates were kept. The baseline is Uno-only, with no port claim. The stale local clones were not measured (BASELINE.md records the local clone SHAs as excluded). No SDK pack files were edited (s02 passes on a clean runner). These are **unverified-prohibition — human review recommended**, not a silent pass.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| `tools/oracles/text-oracle/Program.cs` | 345-358 | CR-01: `ubrk_*` iteration outside the `fixed` scope | ⚠️ Warning | Latent memory-safety bug. The verifier's re-run reproduced identical oracle output, so the SPIKE-05 evidence holds. Fix before the oracle is reused |
| `SPIKE-REPORT.md` | 33 | Provenance claim contradicted by data | 🛑 Blocker (gap 2) | Gate record inaccurate |
| `.github/workflows/ci.yml` | 30 | WR-01: api-gen, uno-host, s08 and the header smoke test are not run in CI | ⚠️ Warning | SC5 only requires size and image-diff in CI (met), but drift goes unchecked |
| `tools/xtask/src/image_diff.rs` | ~202 | WR-05: a full-image exclusion passes with 0 compared pixels | ⚠️ Warning | Gate can pass silently |
| `baseline/run.ps1` | 120-336 | WR-09: mixes runs across SHAs | ⚠️ Warning | Directly relevant to the pending Chefs re-measure. Fix before re-running |
| `baseline/traces/*-[2-5].speedscope.json` | — | Empty profiles (240 bytes) | ℹ️ Info | Only run 1 carries CPU samples. Timings come from the nettrace files |

No TBD/FIXME/XXX debt markers found in the phase files.

### Human Verification Required

1. **s04 modal-loop re-run.** Test: `pwsh -File spikes/s04-winit-pump/run.ps1` on an interactive Windows desktop. Expected: SetTimer workaround PASS through the drag-resize and the caption hold. Why human: it moves the real cursor and is never run in CI.
2. **TOOL-04 owner sign-off.** Test: review the BASELINE.md SHAs and the Uno 6.6 vs 7.0-dev split. Expected: owner accepts or redirects. Why human: BASELINE.md asks for an explicit owner decision (D-09).

### Gaps Summary

Both gaps share one root cause: the baseline work stopped on the Uno 7 + ILLink 10.0.16 trim stall.

1. **Gallery trimmed baseline missing.** SC5 names Chefs and Gallery. Only Chefs has trimmed numbers. No later phase covers it, so it is not deferred. The deviation looks intentional and well-documented, so it may be accepted as an override rather than closed by more measurement:

```yaml
overrides:
  - must_have: "A trimmed, published Uno app (Chefs and Gallery) has startup and frame-time traces and sizes committed to the repo"
    reason: "Uno 7 + ILLink 10.0.16 trim does not complete (Gallery 3h25m/24.7 GB; Chefs on Uno.Sdk 7.0.22 the same). Chefs (Uno 6.6) is the trimmed baseline; Gallery is recorded untrimmed as a size ceiling only."
    accepted_by: "<owner>"
    accepted_at: "<ISO timestamp>"
```

2. **SPIKE-REPORT.md misstates Chefs provenance.** This is a one-line correction plus the ADR 0001 note on the ILLink finding. It must be fixed whatever is decided about gap 1, because downstream phases read the gate record.

Everything else in the phase goal holds. All gating assumptions are proven in writing with reproducible evidence, and size and image-diff tooling gate in CI.

---

_Verified: 2026-12-15T20:10:00Z_
_Verifier: Claude (gsd-verifier)_

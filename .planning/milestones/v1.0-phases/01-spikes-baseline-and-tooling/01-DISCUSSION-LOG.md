# Phase 1: Spikes, Baseline and Tooling - Discussion Log

> **Audit trail only.** Do not use as input to planning, research, or execution agents.
> Decisions are captured in CONTEXT.md — this log preserves the alternatives considered.

**Date:** 2026-12-14
**Phase:** 1-Spikes, Baseline and Tooling
**Areas discussed:** Code home and survivors, Gate rule and spike execution, Baseline and reference artefacts, Dependency approval, Corpus/traces/gate record

---

## Code home and survivors

| Option | Description | Selected |
|--------|-------------|----------|
| Create X:\src\uno-rust now | New repo before the first spike; spikes land as real crates there; survivors kept, dead ends deleted at the gate | ✓ |
| Scratch spikes/ here first | Throwaway spike code in the planning repo; create the code repo only at the gate | |
| Both: repo now, spikes/ subfolder | Create the repo now for CI/tooling, keep spikes in a disposable subfolder | |

**User's choice:** Create X:\src\uno-rust now
**Notes:** Follow-ups — full proposed workspace skeleton from day one; every spike crate kept until Phase 2 then pruned; GitHub Actions (windows-latest + ubuntu-latest) from day one.

---

## Gate rule and spike execution

| Option | Description | Selected |
|--------|-------------|----------|
| Evidence bar per spike, timeboxed | Pass evidence defined up front plus a hard stop date | |
| Evidence bar only, no timebox | Define what proves each spike; run until it passes or fails on the merits | ✓ |
| Timebox only, verdict at review | Fixed budget per spike; go/no-go decided after | |

**User's choice:** Evidence bar only, no timebox
**Notes:** Evidence form — runnable reproduction + recorded output + written verdict. Refuted spikes exercise their fallback inside Phase 1. Spikes run in parallel where the machine allows; WASM spikes serialised.

---

## Baseline and reference artefacts

| Option | Description | Selected |
|--------|-------------|----------|
| Numbers + traces in git, images via LFS | Text tables/traces committed; binary reference renders in git LFS with provenance sidecars | ✓ |
| Everything in plain git | Commit renders directly, no LFS dependency | |
| Baseline numbers only for now | Commit numbers; defer reference renders to Phase 3 | |

**User's choice:** Numbers + traces in git, images via LFS
**Notes:** Baseline apps: Chefs + Gallery, Skia Desktop (Windows) only. Two publish configurations (default trimmed Release; aggressive trim+single-file with R2R off). Uno's own Skia Desktop output is the reference. Tolerance: per-pixel channel threshold + cap on differing-pixel fraction.

---

## Dependency approval

| Option | Description | Selected |
|--------|-------------|----------|
| Approve a Phase 1 set now | Lock exact crate list before planning | |
| Approve per spike at the gate | Each spike names its minimal deps | |
| Pre-approve STACK.md wholesale | Treat the researched stack table as the approved Phase 1 set | ✓ |

**User's choice:** Pre-approve STACK.md wholesale
**Notes:** "What NOT to use" is a strong default, overridable with a recorded reason. Fallbacks (`skia-safe` 0.159.0, `harfbuzz-sys` oracle) pre-approved. Unlisted crates at Claude's discretion, recorded in the gate report.

---

## Corpus, traces and gate record

| Option | Description | Selected |
|--------|-------------|----------|
| Uno tests + ICU data | Uno's UnicodeText tests plus ICU BidiTest/LineBreakTest/GraphemeBreakTest, with a hand-authored scene set | ✓ |
| Hand-authored, Uno-generated | Fixed corpus per script with expected output from Uno | |
| ICU conformance first | ICU suites primary, Uno only for end-to-end | |

**User's choice:** Uno tests + ICU data
**Notes:** Traces via dotnet-trace / EventPipe, analysed in PerfView or SpeedScope, committed. Gate record: one SPIKE-REPORT.md plus an ADR for each decision that reshapes later phases (Skia binding, WASM scope, object storage, bidi).

---

## Clarification requested

User asked for a re-explanation of why the FerroUI object model is not adopted. Answered from HANDOFF §6.2/§9.3: FerroUI is Avalonia's model with WinUI bolted alongside (renamed types, selectors/`ControlTheme` instead of `TargetType` styles + `VisualStateManager`, panels without border/padding, `Visibility` as `bool`), so WinUI/Uno templates would load and not change state. Decision reaffirmed: FerroUI is method only.

## Claude's Discretion

- Exact workspace contents per directory beyond what Phase 1 needs.
- Spike implementation approach within each evidence bar.
- Unlisted dependency selection (recorded in the gate report).
- PerfView vs SpeedScope for trace analysis.

## Deferred Ideas

- WASM baseline — Phase 10.
- Empty-app framework-size floor — add to size-budget CI later if needed.
- Perceptual image metric (SSIM/ΔE) — only if per-pixel + diff cap proves brittle.

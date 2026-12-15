# Phase 1: Spikes, Baseline and Tooling - Context

**Gathered:** 2026-12-14
**Status:** Ready for planning

<domain>
## Phase Boundary

This phase delivers **decisions and evidence, not product**: eight spike verdicts in writing, one measured Uno baseline, size-budget CI, an image-diff harness, and a gate record that Phase 2 starts from. Code written here exists to answer questions; some of it is kept, some pruned at the gate.

Scope is fixed by ROADMAP.md: SPIKE-01..08, TOOL-04, TOOL-05, TOOL-06, across 10 plans. No porting starts until the gate record exists. New capabilities belong in later phases.

</domain>

<decisions>
## Implementation Decisions

### Code home and survivors
- **D-01:** Create the code repo at `X:\src\uno-rust` **now**, before the first spike. — **Reversibility:** costly — the remote, GitHub Actions workflows, git LFS objects and clone instructions all key off the path and remote; moving later means re-creating CI and LFS history.
- **D-02:** The workspace goes in with the **full proposed skeleton** from `ARCHITECTURE.md` §"Recommended Project Structure": `Cargo.toml`, `api/`, `tools/`, `crates/`, `apps/`, `tests/`, with only the directories Phase 1 needs populated. Later phases fill crates in place.
- **D-03:** **Keep every spike crate until Phase 2**, then prune what is not referenced. Nothing is deleted at the gate; the Phase 2 planner decides survivors by reference.
- **D-04:** **GitHub Actions from day one**, on `windows-latest` and `ubuntu-latest`, running the size-budget and image-diff jobs. The repo gets a GitHub remote immediately.

### Gate rule and spike execution
- **D-05:** **No timebox.** A spike is proven or refuted on the merits. Each spike commits a **runnable reproduction + recorded output** (logs, traces, tables) **+ a short written verdict**, so a reviewer can re-run it.
- **D-06:** A **refuted spike exercises its roadmap fallback inside Phase 1** far enough to prove the fallback works (SPIKE-01 → `skia-safe`; SPIKE-02 → Rust-only milestone-one WASM). The gate record has a working path either way.
- **D-07:** Spikes run **in parallel where the machine allows**; WASM spikes are serialised (shared toolchain/emcc constraint). The gate record is written at the end.
- **D-08:** The gate decision record is **one `SPIKE-REPORT.md`** with a row per spike (question, repro path, evidence, verdict, fallback taken), **plus a separate ADR for each decision that reshapes later phases** — Skia binding, WASM scope, object storage, bidi source.

### Baseline and reference artefacts
- **D-09:** TOOL-04 baseline is **Chefs + Gallery on Skia Desktop (Windows) only**. WASM baseline arrives with Phase 10. — **Reversibility:** costly — every later size/startup comparison and the size-budget CI thresholds derive from this table.
- **D-10:** Measure **two publish configurations**: default trimmed Release, and aggressive (trim + single-file, ReadyToRun off). Record exact flags and SDK versions with the numbers.
- **D-11:** **Uno's own Skia Desktop output is the reference** for the image-diff harness. The port is judged against Uno's actual pixels. — **Reversibility:** costly — the committed reference renders and the fidelity contract of every later golden test depend on this.
- **D-12:** Tolerance policy is a **per-pixel channel threshold plus a cap on the differing-pixel fraction** (absorbs antialiasing/font-hinting noise, catches real layout and colour drift). — **Reversibility:** costly — changing the threshold after golden sets exist forces a re-baseline of every stored reference.

### Dependency approval
- **D-13:** **STACK.md is pre-approved wholesale** as the Phase 1 dependency set. `skia-safe` 0.159.0 and `harfbuzz-sys` (oracle only) are pre-approved so a refuted spike can switch without an approval round-trip.
- **D-14:** The **"What NOT to use" list in STACK.md is a strong default, overridable with a recorded reason** (not a hard block).
- **D-15:** A crate not in STACK.md may be used at **Claude's discretion, provided it is recorded in the gate report**.

### Corpus, traces and gate record
- **D-16:** The SPIKE-05 corpus comes from **Uno's own `UnicodeText` tests plus ICU standard test data** (`BidiTest`, `LineBreakTest`, `GraphemeBreakTest`), with a small hand-authored scene set for Latin, Arabic, Devanagari, Thai, CJK and emoji.
- **D-17:** Startup and frame-time traces are captured with **`dotnet-trace` / EventPipe**, analysed in PerfView or SpeedScope, with trace files committed.
- **D-18 [informational]:** Reaffirmed, not reopened: **FerroUI is method only, never its object model** (PROJECT.md Key Decisions). It is Avalonia's model with WinUI bolted alongside — `FramePage`, selectors/`ControlTheme` instead of `TargetType` styles + `VisualStateManager`, panels without border/padding, `Visibility` as `bool`. WinUI/Uno templates would load and then not change state.

### Claude's Discretion
- Exact workspace contents per directory beyond what Phase 1 needs.
- Spike implementation approach within each spike's evidence bar.
- Unlisted dependency selection (recorded, per D-15).
- Choice of PerfView vs SpeedScope for trace analysis.

</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Project and requirements
- `.planning/PROJECT.md` — core value, constraints, Key Decisions (FerroUI method-only; WinUI C++ as source of truth).
- `.planning/REQUIREMENTS.md` — SPIKE-01..08, TOOL-04/05/06 definitions; out-of-scope list.
- `.planning/ROADMAP.md` §Phase 1 — goal, success criteria, the 10 plans and their scope.

### Handoff findings
- `HANDOFF.md` §6.2 — FerroUI's object-model mismatch, measured (the reason not to adopt it).
- `HANDOFF.md` §6.5 — FerroUI API-model and C ABI shape (the pattern to copy).
- `HANDOFF.md` §5.4 — Uno's Skia hosting/paint vocabulary (SPIKE-01 audit scope).
- `HANDOFF.md` §9.3 — the "adopt FerroUI as the core" option and its costs.
- `HANDOFF.md` §14 — open questions the spikes answer.

### Research
- `.planning/research/STACK.md` — the pre-approved stack (D-13), "What NOT to use" (D-14), toolchain versions.
- `.planning/research/ARCHITECTURE.md` §"Recommended Project Structure" — the workspace skeleton (D-02); §6 host/pump contract; §7 C ABI seam.
- `.planning/research/SUMMARY.md` §"Phase 0: Spikes, Method and Baseline" — the spike briefs.
- `.planning/research/PITFALLS.md` — Pitfalls 1, 3, 4, 6, 9, 10, 12, 13, 17, 19, 20 are the ones this phase exists to avoid.
- `.planning/research/FEATURES.md` — feature inventory behind the roadmap.

### Local upstream sources (read-only reference)
- `X:\src\uno` @ `2644c82a6f` — `src/Directory.Packages.props` (SkiaSharp 4.158.1, HarfBuzzSharp 15.0.0.1, ICU 77.4.1); `Uno.UI/UI/Xaml/Documents/UnicodeText*.cs` (SPIKE-05 oracle).
- `X:\src\microsoft-ui-xaml` @ `winui3/release/1.6-stable` `14364e6c` — source of truth.
- `X:\src\FerroUI` @ `ef5a56e4e` — method reference only.
- `X:\src\uno.chefs`, `X:\src\uno.gallery` — TOOL-04 baseline apps.

</canonical_refs>

<code_context>
## Existing Code Insights

### Reusable Assets
- No code exists yet — this is the first phase and `X:\src\uno-rust` is created by it.
- Planning corpus in `.planning/` (PROJECT, REQUIREMENTS, ROADMAP, research/) is the only prior artefact set.
- Local clones of Uno, WinUI, FerroUI, Chefs and Gallery are available for audit, oracle and baseline work.

### Established Patterns
- FerroUI's method is the pattern to copy: `PORTING-GUIDE.md`, `TRACKING.md`, `DEVIATIONS.md`, port-status tooling, binary-size rules (no per-type startup registration, thin generics over one non-generic core, function pointers over stored closures, one type-erased observer, features for optional subsystems).
- FerroUI's API model is JSON + generated tables/header with stable IDs and a fingerprint — the shape SPIKE-08 reproduces.
- Spike output is evidence: reproduction + recorded output + verdict (D-05).

### Integration Points
- The new repo's `tools/xtask` becomes the home of size-budget and image-diff CI jobs.
- `api/model` + `tools/api-gen` from SPIKE-08 become Phase 2's generator.
- The pump contract from SPIKE-04 becomes `uno-host`; the Skia sys crate from SPIKE-01 becomes `uno-gfx-skia`/`uno-skia-sys`.

</code_context>

<specifics>
## Specific Ideas

- Skia C API target: SkiaSharp **4.159.0** (Skia m159) headers from `mono/skia` `include/c/*.h`; Uno currently pins 4.158.1.
- SPIKE-02 blockers to resolve explicitly: `exnref` EH encoding mismatch and `wasm-opt` relink failure ([dotnet/runtime #132858](https://github.com/dotnet/runtime/issues/132858)).
- SPIKE-03 links `libSkiaSharp.a` with own `emcc` 6.0.2.
- Reference renders must record provenance (host, DPI, theme, font) in a sidecar.
- No size or speed claim is published before the baseline exists.

</specifics>

<deferred>
## Deferred Ideas

- WASM baseline (Chefs/Gallery in the browser) — Phase 10.
- Empty-app framework-size floor as a separate measurement — can be added to the size-budget CI later if app-vs-framework size needs separating.
- Perceptual image metric (SSIM/ΔE) — only if per-pixel + diff cap proves too brittle across machines.

</deferred>

---

*Phase: 1-Spikes, Baseline and Tooling*
*Context gathered: 2026-12-14*

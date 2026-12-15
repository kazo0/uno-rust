# Phase 1: Spikes, Baseline and Tooling - Research

**Researched:** 2026-12-14
**Domain:** Gating spikes (Skia C ABI, Rust in Emscripten/.NET 11 WASM, tick-driven winit host, text oracles, object storage and lifetime, API-model generation), Uno baseline measurement, size and image-diff CI
**Confidence:** MEDIUM. Machine and toolchain facts are HIGH because they were probed on this machine today. Spike outcomes are unknown by definition.

## Summary

Project-level research (STACK, ARCHITECTURE, PITFALLS, SUMMARY) already covers which libraries to use and why. This file covers what the planner needs on top of that: the per-spike commands, file locations, pass/fail bars, and the facts about this machine and the upstream sources that change how the spikes should be run. Six findings from today's probes change the plan:

1. **No Rust toolchain is installed on this machine** (`rustup`, `rustc` and `cargo` are not on PATH, and `~/.cargo` does not exist). `libclang`, which `bindgen` needs, is also missing. Every Rust spike depends on a Wave-0 toolchain install. MSVC 14.51, Windows SDK 10.0.26100, the .NET 11.0.101 SDK, the `wasm-tools` workload, Node 24.4.1, Chrome, Edge, git-lfs and an authenticated `gh` are present. [VERIFIED: probes below]
2. **The `wasm-opt` relink blocker ([dotnet/runtime #132858](https://github.com/dotnet/runtime/issues/132858)) probably does not apply to the installed .NET 11 GA band.** The issue reports Binaryen 117 rejecting `--enable-bulk-memory-opt`. The installed `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64/11.0.0` ships `wasm-opt version 129`, which lists `--enable-bulk-memory-opt` in its help. SPIKE-02 must still show this with a real Rust staticlib, but the "swap the binary" workaround should not be needed. [VERIFIED: local `wasm-opt --help`]
3. **Mixing EH encodings links and runs in V8.** The `exnref` mismatch is not the hard blocker the project research assumed. .NET 11 links with `-fwasm-exceptions -s WASM_LEGACY_EXCEPTIONS=0`, and SkiaSharp's 6.0.2 `libSkiaSharp.a` already contains only `try_table`/`throw_ref`. In a probe built today with .NET's own emcc, a C++ object compiled with legacy EH was linked into an exnref module at `-O2`. An exception thrown in the legacy object was caught by exnref code under Node 24 with `--experimental-wasm-exnref`. Rust objects, and browsers other than Chromium, are still untested. The safe route (`-Zbuild-std` + `panic=abort`, which removes all EH instructions) stays the primary plan. [VERIFIED: probe output pasted below]
4. **Uno now has a formal paint vocabulary.** `Uno.UI.Composition.Drawing/IDrawingSession.cs` (~30 methods) and `IDrawingFactory.cs` define it, and `Uno.UI.Composition.Skia` (4,949 lines) implements it over SkiaSharp, plus 9 direct `sk_*` P/Invokes in `UnoSkiaApi.skia.cs`. That gives SPIKE-01 an exact scene checklist and gives Phase 3 a ready-made `uno-gfx` trait shape. [VERIFIED: files read]
5. **SkiaSharp is itself a P/Invoke wrapper over the same C API.** `SkiaSharp.dll` 4.156.1 references 945 `sk_*`/`gr_*` names, and `libSkiaSharp.dll` win-x64 exports 945. So SPIKE-01's real question is not "does the C API exist" but three narrower ones: which SkiaSharp members are pure managed code (matrix math, struct helpers) that Rust must reimplement, which use managed callbacks (streams, drawables), and whether the call sequences work from Rust. [VERIFIED: string scan + `llvm-objdump -p`]
6. **FerroUI's stable IDs are not stable.** `generate_api_model.py:418-420` assigns IDs as `index + 1` over sorted names, and its fingerprint hashes only names. SPIKE-08 must persist assigned IDs (an append-only lock) and fingerprint the whole ABI-relevant model, or it fails success criterion 4. [VERIFIED: file read]

**Primary recommendation:** Start with a Wave-0 bootstrap (create the repo, install the toolchains, set up the workspace skeleton and a CI shell). Then run SPIKE-01/04/05/06+07/08 and TOOL-04 in parallel. Run SPIKE-03 before SPIKE-02 on one shared WASM toolchain recipe, because SPIKE-03 isolates the EH and link question without .NET in the way. Finish with TOOL-05/06, then the gate record.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Skia C API binding (SPIKE-01) | Native core (`uno-skia-sys`/`uno-skia`) | Host (loads `libSkiaSharp`) | Every `unsafe` stays in one crate; the host owns library loading |
| .NET-hosted WASM link (SPIKE-02) | Build/toolchain (MSBuild relink) | Native core (staticlib) | .NET owns `emcc` and the module; Rust is one archive |
| Rust-owned WASM (SPIKE-03) | Build/toolchain (own emcc) | Browser JS glue (rAF, canvas) | Rust owns the module; JS only supplies the frame source and the GL context |
| Pump contract (SPIKE-04) | Host crate (`uno-host-winit` spike) | Core (`uno-host` contract) | The core never owns a loop (ARCHITECTURE §6) |
| Text oracle diff (SPIKE-05) | Tooling (C# oracle + Rust harness) | — | Evidence only; no runtime code |
| Object storage and lifetime (SPIKE-06/07) | Native core | C# test host (GC side of SPIKE-07) | The design decision lives in the core header |
| API model and generator (SPIKE-08) | Tooling (`tools/api-gen`) | Core (generated tables), C header | Model-first generation (ARCHITECTURE Pattern 1) |
| Uno baseline (TOOL-04) | External measurement (.NET publish + EventPipe) | — | Measures Uno, not the port |
| Size budget / image diff (TOOL-05/06) | CI (`tools/xtask`) | Reference renders (Uno C# capture tool) | CI gates; Uno supplies the reference pixels (D-11) |

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Code home and survivors
- **D-01:** Create the code repo at `X:\src\uno-rust` **now**, before the first spike. — **Reversibility:** costly — the remote, GitHub Actions workflows, git LFS objects and clone instructions all key off the path and remote; moving later means re-creating CI and LFS history.
- **D-02:** The workspace goes in with the **full proposed skeleton** from `ARCHITECTURE.md` §"Recommended Project Structure": `Cargo.toml`, `api/`, `tools/`, `crates/`, `apps/`, `tests/`, with only the directories Phase 1 needs populated. Later phases fill crates in place.
- **D-03:** **Keep every spike crate until Phase 2**, then prune what is not referenced. Nothing is deleted at the gate; the Phase 2 planner decides survivors by reference.
- **D-04:** **GitHub Actions from day one**, on `windows-latest` and `ubuntu-latest`, running the size-budget and image-diff jobs. The repo gets a GitHub remote immediately.

#### Gate rule and spike execution
- **D-05:** **No timebox.** A spike is proven or refuted on the merits. Each spike commits a **runnable reproduction + recorded output** (logs, traces, tables) **+ a short written verdict**, so a reviewer can re-run it.
- **D-06:** A **refuted spike exercises its roadmap fallback inside Phase 1** far enough to prove the fallback works (SPIKE-01 → `skia-safe`; SPIKE-02 → Rust-only milestone-one WASM). The gate record has a working path either way.
- **D-07:** Spikes run **in parallel where the machine allows**; WASM spikes are serialised (shared toolchain/emcc constraint). The gate record is written at the end.
- **D-08:** The gate decision record is **one `SPIKE-REPORT.md`** with a row per spike (question, repro path, evidence, verdict, fallback taken), **plus a separate ADR for each decision that reshapes later phases** — Skia binding, WASM scope, object storage, bidi source.

#### Baseline and reference artefacts
- **D-09:** TOOL-04 baseline is **Chefs + Gallery on Skia Desktop (Windows) only**. WASM baseline arrives with Phase 10. — **Reversibility:** costly — every later size/startup comparison and the size-budget CI thresholds derive from this table.
- **D-10:** Measure **two publish configurations**: default trimmed Release, and aggressive (trim + single-file, ReadyToRun off). Record exact flags and SDK versions with the numbers.
- **D-11:** **Uno's own Skia Desktop output is the reference** for the image-diff harness. The port is judged against Uno's actual pixels. — **Reversibility:** costly — the committed reference renders and the fidelity contract of every later golden test depend on this.
- **D-12:** Tolerance policy is a **per-pixel channel threshold plus a cap on the differing-pixel fraction** (absorbs antialiasing/font-hinting noise, catches real layout and colour drift). — **Reversibility:** costly — changing the threshold after golden sets exist forces a re-baseline of every stored reference.

#### Dependency approval
- **D-13:** **STACK.md is pre-approved wholesale** as the Phase 1 dependency set. `skia-safe` 0.159.0 and `harfbuzz-sys` (oracle only) are pre-approved so a refuted spike can switch without an approval round-trip.
- **D-14:** The **"What NOT to use" list in STACK.md is a strong default, overridable with a recorded reason** (not a hard block).
- **D-15:** A crate not in STACK.md may be used at **Claude's discretion, provided it is recorded in the gate report**.

#### Corpus, traces and gate record
- **D-16:** The SPIKE-05 corpus comes from **Uno's own `UnicodeText` tests plus ICU standard test data** (`BidiTest`, `LineBreakTest`, `GraphemeBreakTest`), with a small hand-authored scene set for Latin, Arabic, Devanagari, Thai, CJK and emoji.
- **D-17:** Startup and frame-time traces are captured with **`dotnet-trace` / EventPipe**, analysed in PerfView or SpeedScope, with trace files committed.
- **D-18 [informational]:** Reaffirmed, not reopened: **FerroUI is method only, never its object model** (PROJECT.md Key Decisions). It is Avalonia's model with WinUI bolted alongside — `FramePage`, selectors/`ControlTheme` instead of `TargetType` styles + `VisualStateManager`, panels without border/padding, `Visibility` as `bool`. WinUI/Uno templates would load and then not change state.

### Claude's Discretion
- Exact workspace contents per directory beyond what Phase 1 needs.
- Spike implementation approach within each spike's evidence bar.
- Unlisted dependency selection (recorded, per D-15).
- Choice of PerfView vs SpeedScope for trace analysis.

### Deferred Ideas (OUT OF SCOPE)
- WASM baseline (Chefs/Gallery in the browser) — Phase 10.
- Empty-app framework-size floor as a separate measurement — can be added to the size-budget CI later if app-vs-framework size needs separating.
- Perceptual image metric (SSIM/ΔE) — only if per-pixel + diff cap proves too brittle across machines.
</user_constraints>

**Conflict to note for the planner:** ROADMAP plan 01-08 says "publish Chefs and Gallery trimmed for Skia Desktop **and WASM**". D-09 limits TOOL-04 to Skia Desktop on Windows, and CONTEXT wins. The planner should keep the WASM baseline out of 01-08.

## Project Constraints (from CLAUDE.md and AGENTS.md)

- Rust only. C# exists only in milestone two. **Phase 1 exception:** C# is allowed for *tools and oracles* (the SPIKE-01 audit, SPIKE-02's host app, the SPIKE-05 oracle, SPIKE-07's GC side, TOOL-04/06 capture), because each of these measures Uno/.NET and none of them ships. Record this in the gate report.
- One upstream file maps to one Rust file, with no `todo!()`. This does not bind spike code, but spike crates kept for Phase 2 (D-03) must not contain `todo!()`.
- FerroUI is a reference only: method, API-model shape and C ABI design. Never its code or object model (D-18).
- Binary-size rules apply from the first file: no per-type startup registration, thin generics, fn pointers rather than stored closures, one type-erased observer, and optional subsystems behind features.
- **AGENTS.md:** Conventional Commits. **No push, force-push or PR without asking.** "Done" means it builds and the relevant tests pass, with results shown. No new dependencies without asking (D-13/D-15 pre-approve the STACK set; anything else goes in the gate report). Use git-lfs for large binaries. Match the existing test framework.
- **Tension with D-04:** D-04 requires a GitHub remote and Actions from day one, but AGENTS.md forbids pushing without asking. The planner must put a `checkpoint:human-verify` before the first `git push` and the `gh repo create`.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| SPIKE-01 | Skia C API coverage table and go/no-go | §SPIKE-01: IL-level audit recipe, `IDrawingSession` scene checklist, 44 headers at skia `b2cfee47`, 945 exports |
| SPIKE-02 | Rust staticlib into .NET 11 browser-wasm, both directions | §SPIKE-02: verified .NET 11 EH flags, `wasm-opt` 129, P/Invoke module naming rule, EH-mix probe |
| SPIKE-03 | Rust-owned `wasm32-unknown-emscripten` host, Skia frame from rAF | §SPIKE-03: link flags required by `libSkiaSharp.a` 6.0.2, the .NET pack emcc as "own emcc" |
| SPIKE-04 | `init`/`pump`/`next_wake`/`post` with winit, resize and modal loop | §SPIKE-04: winit #3272 (modal loop stalls `ControlFlow`), workaround candidates, measurable bar |
| SPIKE-05 | Shaping/line-break/bidi diff against Uno's HarfBuzz and ICU | §SPIKE-05: Uno's exact HarfBuzz call sequence, ICU entry points, `icu_properties` `unicode_bidi` feature |
| SPIKE-06 | Re-entrancy torture test, zero "already borrowed" | §SPIKE-06/07: two candidate stores, torture script, Miri |
| SPIKE-07 | Refcount header with external-root bit, weak slot, tracker hook, cross-language cycle freed | §SPIKE-06/07: C# GC side via P/Invoke, peg/unpeg protocol |
| SPIKE-08 | One model → Rust tables, C header, stable IDs | §SPIKE-08: FerroUI ID instability, append-only ID lock, full-model fingerprint |
| TOOL-04 | Trimmed published Uno app with startup/frame traces | §TOOL-04: Chefs/Gallery state (stale clones, TFMs), publish flags, startup-hook frame events |
| TOOL-05 | Size-budget CI | §TOOL-05/06: file-size budget, canary feature, `cargo bloat --crates` report |
| TOOL-06 | Headless image-diff harness | §TOOL-05/06: Uno headless + `SkiaBackend` software provider as reference generator, `png`-crate diff |
</phase_requirements>

## Standard Stack

The stack is already chosen and pre-approved (STACK.md, D-13). This table lists only what Phase 1 uses, with versions confirmed against crates.io and NuGet today.

### Core (Phase 1 usage)
| Library / Tool | Version | Purpose | Verified |
|---------|---------|---------|----------|
| Rust stable | 1.100.1 (pin in `rust-toolchain.toml`) | Desktop spikes, tools | [CITED: STACK.md registry read 2026-12-14] |
| Rust nightly (pinned date, `rust-src`) | a date in the 1.100 cycle; pick one that has `rust-src` | `-Zbuild-std` for WASM `panic=abort` | [ASSUMED] the date must be chosen at install |
| `bindgen` | 0.73.2 | `uno-skia-sys` generation (output checked in) | [VERIFIED: crates.io API] |
| `libloading` | 0.9.1 | Resolve `sk_*` from `libSkiaSharp.dll` | [VERIFIED: crates.io API] |
| `skia-safe` (fallback only) | =0.159.0 | SPIKE-01 no-go path (D-06) | [VERIFIED: crates.io API, 2026-12-13] |
| `winit` | =0.30.13 | SPIKE-04 host | [VERIFIED: crates.io API] |
| `glutin` / `glutin-winit` / `softbuffer` | 0.32.3 / 0.5.0 / 0.4.8 | SPIKE-04 surface (softbuffer is enough for the spike) | [CITED: STACK.md] |
| `windows-sys` | 0.101.0 | SPIKE-04 modal-loop workaround (`SetTimer`) | [CITED: STACK.md] |
| `harfrust` | 0.16.2 | SPIKE-05 shaper | [VERIFIED: crates.io API] |
| `icu_segmenter` / `icu_properties` / `icu_locale` | 2.4.0 | SPIKE-05 breaks, script, bidi class data | [VERIFIED: crates.io API] |
| `unicode-bidi` | 0.3.18 | SPIKE-05 bidi candidate | [VERIFIED: crates.io API, last release 2024-12-16] |
| `harfbuzz-sys` | 0.8.0 (`bundled`) | Dev-only oracle / escape hatch | [CITED: STACK.md] |
| `slotmap` | 1.1.1 | SPIKE-06 arena candidate; SPIKE-08 handle shape | [VERIFIED: crates.io API] |
| `cbindgen` | 0.29.4 | SPIKE-08 C header | [VERIFIED: crates.io API] |

### Supporting (discretionary, D-15: record in the gate report)
| Library / Tool | Version | Purpose | When |
|---------|---------|---------|-------------|
| `png` | 0.18.1 | TOOL-06 decode/encode, SPIKE-01 PNG output check | Image-diff harness. Do not pull in the whole `image` crate |
| `serde_json` (+`serde`) | 1.0.157 | SPIKE-05 oracle JSON, SPIKE-08 model I/O | Tools only, never in core crates |
| `cargo-bloat` (CLI tool, not a dep) | 0.12.1 | TOOL-05 per-crate report | CI only, on `ubuntu-latest` (ELF) |
| `dotnet-trace` (global tool) | 10.0.750501 | TOOL-04 EventPipe traces (D-17) | Baseline capture |
| `Mono.Cecil` or `System.Reflection.Metadata` (NuGet, tool-only) | — | SPIKE-01 IL audit of Uno and SkiaSharp assemblies | Audit tool only. `System.Reflection.Metadata` is in the BCL, so use it first |
| SkiaSharp / SkiaSharp.NativeAssets.Win32 / .WebAssembly | 4.159.0 (Uno pins 4.158.1) | Native `libSkiaSharp` for SPIKE-01/02/03 | [VERIFIED: NuGet flat container] |
| HarfBuzzSharp | 15.0.0.1 (Uno's pin; 15.0.0.100 is latest) | SPIKE-05 oracle | Oracle must use **Uno's pin** |
| Uno.icu-win | 77.4.1 (in local cache) | SPIKE-05 ICU oracle (`icuuc77.dll`, `icudt77.dll`) | [VERIFIED: local nuget cache listing] |

**Installation (Wave 0):**
```powershell
# Toolchains (human checkpoint: installs system tools)
winget install Rustlang.Rustup            # then: rustup toolchain install 1.100.1 ; rustup default 1.100.1
rustup toolchain install nightly-<DATE> --component rust-src
rustup target add wasm32-unknown-emscripten --toolchain nightly-<DATE>
rustup target add wasm32-unknown-emscripten   # stable, for the unwind comparison only
winget install LLVM.LLVM                   # libclang for bindgen; set LIBCLANG_PATH="C:\Program Files\LLVM\bin"
dotnet tool install -g dotnet-trace --version 10.0.750501
cargo install cargo-bloat --version 0.12.1 --locked     # CI/ubuntu only is enough
```

## Package Legitimacy Audit

`gsd-tools query package-legitimacy check --ecosystem crates` was run today.

| Package | Registry | Age | Downloads (wk) | Source Repo | Verdict | Disposition |
|---------|----------|-----|-----------|-------------|---------|-------------|
| harfrust | crates | since 2025-06 | 1.85M | github.com/harfbuzz/harfrust | OK | Approved (D-13) |
| unicode-bidi | crates | since 2015 | 10.9M | github.com/servo/unicode-bidi | OK | Approved (D-13) |
| icu_segmenter / icu_properties / icu_locale | crates | since 2021 | 2.2M / 26.3M / 2.2M | github.com/unicode-org/icu4x | OK | Approved |
| bindgen | crates | since 2014 | 9.8M | github.com/rust-lang/rust-bindgen | OK | Approved |
| libloading | crates | since 2015 | 15.3M | github.com/nagisa/rust_libloading | OK | Approved |
| winit / glutin / glutin-winit / softbuffer / raw-window-handle | crates | mature | 1.0–4.6M | github.com/rust-windowing/* | OK | Approved |
| skia-safe | crates | mature | 189k | github.com/rust-skia/rust-skia | OK | Approved (fallback) |
| harfbuzz-sys | crates | mature | 18k | (servo) | OK | Approved (dev-only oracle) |
| slotmap / cbindgen / roxmltree / fontique / skrifa | crates | mature | 0.5–4.6M | upstream repos | OK | Approved |
| png | crates | since 2015 | 11.6M | github.com/image-rs/image-png | OK | Discretionary (D-15), record |
| serde_json | crates | since 2015 | 41.3M | github.com/serde-rs/json | OK | Discretionary (D-15), record |
| cargo-bloat | crates (CLI) | since 2018 | 5.5k | github.com/RazrFalcon/cargo-bloat | OK | Tool only, record |

**Packages removed due to [SLOP] verdict:** none
**Packages flagged as suspicious [SUS]:** none
NuGet packages (SkiaSharp 4.159.0, HarfBuzzSharp 15.0.0.1, dotnet-trace 10.0.750501) are first-party Microsoft/.NET Foundation packages, and their versions were confirmed on the NuGet flat container. Uno.icu-win 77.4.1 is already in the local cache and Uno itself pins it.

## Architecture Patterns

### System Architecture Diagram (Phase 1 evidence flow)

```
                         ┌─────────────── Wave 0: X:\src\uno-rust bootstrap ───────────────┐
                         │ workspace skeleton · rust-toolchain.toml · global.json · CI shell│
                         └───────────────┬─────────────────────────────────────────────────┘
        ┌──────────────┬─────────────────┼───────────────┬──────────────┬───────────────┐
        ▼              ▼                 ▼               ▼              ▼               ▼
  SPIKE-01        SPIKE-04          SPIKE-05        SPIKE-06/07     SPIKE-08         TOOL-04
  Uno DLLs ──IL──► audit table      corpus ─┬─► C# oracle        torture test      api/sources
  (Composition.   (SK* → sk_*)      (UCD +  │  (HarfBuzzSharp     (2 stores)        ──► api-gen
   Skia, SkiaSharp)                  Uno)   │   + icuuc77)          │               ├► Rust tables
  bindgen headers ─► uno-skia-sys    │      └─► Rust harness      C# GC host        ├► uno.h
  libSkiaSharp.dll ─► raster scene ──┼──────────► JSON diff ◄──   (SPIKE-07)        └► ids.lock +
        │  (PNG)                     │                                               fingerprint
        │          winit pump host ──┘ (resize/modal log)                           Chefs/Gallery
        ▼                                                                           publish ×2 cfg
  uno-skia-sys ──────► SPIKE-03 (own emcc, rAF, Chrome) ──► SPIKE-02 (.NET 11 relink)   + traces
                              [serialised WASM lane, one toolchain recipe]
        │
        ▼
  TOOL-06: Uno headless (SkiaBackend Software) renders same scene ─► reference PNG + sidecar
           Rust scene PNG ─► xtask image-diff ─► pass/fail + diff.png
  TOOL-05: xtask size (apps/hello, dist profile) vs size-budget.toml ─► CI pass/fail (+ canary)
        │
        ▼
  01-10: SPIKE-REPORT.md (row per spike) + ADRs (Skia binding, WASM scope, storage, bidi)
```

### Recommended Project Structure (Phase 1 populated subset of D-02)
```
X:\src\uno-rust\
├── Cargo.toml                 # workspace; profiles: release, dist (opt-level="z", lto="fat", codegen-units=1, strip, panic="abort")
├── rust-toolchain.toml        # stable pin; WASM lane documents its nightly pin separately
├── global.json                # .NET SDK 11.0.101 pin (oracles, SPIKE-02 host, capture tools)
├── .gitattributes             # LFS: *.png, *.nettrace, *.a, *.dll
├── api/model/                 # SPIKE-08: uno-api.json, ids.lock, fingerprint
├── api/sources/               # SPIKE-08 inputs (IDL excerpts, hand overrides)
├── tools/xtask/               # size, image-diff, api drift check
├── tools/api-gen/             # SPIKE-08 generator
├── tools/oracles/             # C# oracles/capture: skia-audit, text-oracle, uno-capture, gc-host (one folder each)
├── crates/uno-skia-sys/       # SPIKE-01 (generated, checked in)
├── crates/uno-host/           # SPIKE-04 contract (no platform code)
├── spikes/                    # one dir per spike: crate(s) + README (verdict) + evidence/
│   ├── s01-skia-capi/  s02-dotnet-wasm/  s03-rust-wasm/  s04-winit-pump/
│   ├── s05-text/  s06-reentrancy/  s07-lifetime/  s08-api-model/
├── apps/hello/                # TOOL-05 size subject
├── baseline/                  # TOOL-04 numbers, flags, traces (LFS)
├── tests/golden/              # TOOL-06 reference PNG + .json sidecars (LFS)
├── SPIKE-REPORT.md  docs/adr/  # 01-10
└── .github/workflows/ci.yml   # windows-latest + ubuntu-latest
```
Spike crates stay outside `crates/` until Phase 2 decides which survive (D-03). The exceptions are `uno-skia-sys` and `uno-host`, which CONTEXT already names as survivors.

### Pattern: evidence-first spike directory (D-05)
Each `spikes/sNN-*/` contains `README.md` (question, exact command, toolchain versions, verdict), `run.ps1` or `run.sh` (the one command that reproduces the result), and `evidence/` (raw logs, tables, PNGs, traces). Plan 01-10 reads only these directories.

### Anti-Patterns to Avoid
- **Editing files under `C:\Program Files\dotnet\packs`** to make WASM link. This voids the "clean machine" criterion (Pitfall 12). The CI job is the clean-machine proof.
- **Grep-only SK* audit.** Grep finds type names, not calls. Use metadata/IL (see SPIKE-01).
- **Sorted-index IDs** (FerroUI's scheme). Inserting a type renumbers everything after it.
- **Comparing shaper output at font size.** Uno shapes at a fixed 512-unit scale and scales afterwards. Compare raw 512-scale integers, which should match exactly.
- **System fonts in golden renders.** Load fonts from committed files so Windows and Linux renders share inputs.

## Per-Spike Implementation Detail

### SPIKE-01 — Skia C API coverage (plan 01-01)

**Audit scope (verified file locations, Uno @ `2644c82a6f`):**
- `src/Uno.UI.Composition.Skia/**` (4,949 lines; 24 files `using SkiaSharp`; 83 distinct `SK*`/`GR*` identifiers) [VERIFIED: wc/grep]
- `src/Uno.UI.Composition.Skia/Composition/Uno/UnoSkiaApi.skia.cs:36-61`: direct P/Invokes, quoted verbatim: `sk_canvas_draw_picture`, `sk_canvas_draw_text_blob`, `sk_canvas_set_matrix`, `sk_picture_recorder_end_recording`, `sk_refcnt_safe_unref`, `sk_rrect_set_rect_radii`, `sk_textblob_builder_alloc_run_pos`, `sk_textblob_builder_make`, `sk_textblob_unref` [VERIFIED: file read]
- `src/AddIns/Uno.WinUI.Graphics2DSK/` (the `SKCanvasElement` app-facing surface). Audit it as a separate "app surface" column, not as paint code.
- Scene checklist = `src/Uno.UI.Composition.Drawing/IDrawingSession.cs` members: `SetMatrix, Concat, Translate, Scale, Save, Restore, RestoreToCount, SaveLayer (×3 overloads + SaveLayerMask), ClipRect, ClipRoundRect, ClipPath, Clear, DrawRect (color/shader), DrawRoundedRect, DrawRoundedRectBorder, DrawPath, DrawPaths, DrawGlyphRun, StrokeGlyphRun, DrawShadow, StrokePath, DrawLine, DrawImage (×2), DrawImageTiled, DrawImageNineSlice, DrawEffectBackdrop`, plus `IDrawingFactory`: `RenderOffscreen, CreateTexture (×2), CreateLinearGradientShader, CreateRadialGradientShader, CreateTintColorFilter, CreateColorMatrixColorFilter, CreateEffectFilter, CreateDropShadowFilter, CreateRecording, BeginPresent` [VERIFIED: IDrawingSession.cs/IDrawingFactory.cs member grep]

**Audit method (prescriptive):**
1. Build `Uno.UI.Composition.Skia` (or take it from the Uno.WinUI.Skia package matching the pin) and restore `SkiaSharp` 4.158.1 and 4.159.0.
2. A C# file-based tool (`dotnet run audit.cs` on SDK 11) using `System.Reflection.Metadata`:
   a. enumerates `MemberReference`s from Uno's assembly whose parent type lives in `SkiaSharp`/`HarfBuzzSharp`;
   b. for each referenced SkiaSharp method, walks its IL transitively (call/callvirt/newobj) inside `SkiaSharp.dll` until it reaches `SkiaApi` P/Invoke stubs (`sk_*`/`gr_*`). This gives a column "managed-only (reimplement in Rust)" versus "→ sk_x, sk_y".
3. Exports: `llvm-objdump -p libSkiaSharp.dll` (the binary is already on disk in the Emscripten pack at `...\Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64\11.0.0\tools\bin\llvm-objdump.exe`). It printed 945 `sk_`/`gr_` export rows for 4.156.1 win-x64 today. [VERIFIED]
4. Headers: `mono/skia` at the commit SkiaSharp `v4.159.0` pins, `b2cfee470d3dd16c94fdc84e68184795aead852e`, has 44 headers in `include/c` (`sk_canvas.h` … `sksg_invalidation_controller.h`). [VERIFIED: `gh api`]
5. Table columns: Uno call site (file:line) | SkiaSharp member | sk_* function(s) | exported (4.158.1 / 4.159.0) | in header | managed-only logic | callback needed | exercised in scene (Y/N) | gap/notes.

**Scene:** a Rust bin that uses `libloading` on `libSkiaSharp.dll` 4.159.0 win-x64, creates `sk_surface_new_raster`, draws one instance of each `IDrawingSession` operation (rounded-rect clip, rounded-rect border, drop-shadow image filter, path ops, linear/radial gradient, color-matrix filter, a `SaveLayer` with a color filter, nine-slice image, glyph run through `sk_textblob_builder_alloc_run_pos` with glyph IDs from `harfrust`, `sk_picture` record/replay), and writes a PNG. The same scene drawn by Uno's `SkiaDrawingSession` becomes TOOL-06's first reference (see TOOL-06), so SPIKE-01's "drawn in Uno's paint vocabulary" claim is checked by pixels, not by inspection.

**Go/no-go bar:** Go if every `IDrawingSession`/`IDrawingFactory` operation is drawn through the C API and every SkiaSharp member Uno calls maps either to exported `sk_*` functions or to managed-only logic of fewer than about 50 lines each. No-go if any operation needs C++ that is not exported (SkiaSharp would have needed a C shim). In that case exercise `skia-safe` =0.159.0 on the same scene (D-06) and record the reason.

**Risks:** `SKManagedStream`/`SKAbstractManagedStream` need the C API's `sk_managedstream_set_procs`-style callback table [ASSUMED name]. `SKMatrix44` is managed math. Note also that `bindgen` needs `libclang`, which is missing here (see Environment).

### SPIKE-02 — Rust into .NET 11 browser-wasm (plan 01-02)

**Verified toolchain facts (this machine):**
- .NET SDK 11.0.101, workload `wasm-tools 11.0.100/11.0.100`; runtime pack `Microsoft.NETCore.App.Runtime.Mono.browser-wasm/11.0.0`. [VERIFIED: `dotnet --list-sdks`, `dotnet workload list`]
- `BrowserWasmApp.targets:39-40`: `<_WasmDefaultFlags Condition="'$(WasmEnableExceptionHandling)' != 'false'">-fwasm-exceptions -s WASM_LEGACY_EXCEPTIONS=0</_WasmDefaultFlags>`, and `:4` `WasmEnableExceptionHandling` defaults to `true`. [VERIFIED: file read]
- Default runtime is Mono. `Sdk.targets:21-23` imports `BrowserWasmApp.CoreCLR.targets` only when `'$(UseMonoRuntime)' == 'false'`, and that path also uses `-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0` (`BrowserWasmApp.CoreCLR.targets:30`). Test Mono first and CoreCLR second. [VERIFIED]
- **P/Invoke module name = the `.a` file name without extension:** `WasmApp.Common.targets:764` `<_WasmPInvokeModules Include="%(_WasmNativeFileForLinking.FileName)" .../>`. So `NativeFileReference Include="libuno_spike.a"` means `[DllImport("libuno_spike")]`. [VERIFIED]
- Bundled Emscripten: pack labelled `6.0.2`, but `emscripten-version.txt` reads `"6.0.3"` and the ChangeLog head reads `6.0.3 (in development)`, revision `6ea9c28c38cdd40c1032fa04400c9d16230ee180`. So .NET's emcc is a post-6.0.2 dev commit, not a tagged emsdk release. Record this verbatim in the spike. [VERIFIED]
- Bundled `wasm-opt version 129`, clang `23.1.0`. `wasm-opt --help` lists `--enable-bulk-memory-opt` and `--translate-to-exnref`. [VERIFIED] The [#132858](https://github.com/dotnet/runtime/issues/132858) report cites Binaryen 117 on .NET 10 / 11-preview7. [CITED: issue page, open, untriaged]

**EH-mix probe run today (positive falsification attempt of "legacy vs exnref objects cannot share a module"):**
```
legacy.o:  3 catch_all, 2 delegate, 1 rethrow, 4 try          (-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=1)
main.o:    1 catch_all, 4 throw_ref, 6 try_table               (-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0)
link -O2 -sWASM_LEGACY_EXCEPTIONS=0 → x3.wasm: 7 catch_all, 3 throw_ref, 1 try, 10 try_table
$ node --experimental-wasm-exnref x3.js
exnref caught: from-legacy
$ node mix.js   (no flag, Node v24.4.1)
CompileError: WebAssembly.instantiate(): invalid value type 'exn', enable with --experimental-wasm-exnref
```
Conclusion: under V8, a module that mixes the two encodings links and unwinds across them. The no-flag failure is Node 24.4.1 lacking default exnref, and it also fails for the pure-exnref control, so it is unrelated to mixing. Not yet shown: Rust objects, Firefox and WebKit. Probe sources: `C:\Users\steve\AppData\Local\Temp\claude\s\786217425443\scratchpad\ehmix\`. [VERIFIED for C++/V8 only]

**Recipe (primary path A, no EH in Rust):**
```powershell
# Cargo.toml (spike crate): crate-type = ["staticlib"]; [profile.release] panic = "abort"
$env:RUSTFLAGS = "-Cpanic=abort"
cargo +nightly-<DATE> build -Zbuild-std=std,panic_abort --target wasm32-unknown-emscripten --release
# then verify: llvm-objdump -d libuno_spike.a | grep -c -E "\b(try|try_table|delegate|catch_all|throw_ref)\b"   → 0
```
FerroUI measured that stable Rust cannot build `-Cpanic=abort` for this target ("the crate core requires panic strategy unwind"), so `-Zbuild-std` is required for path A. [CITED: FerroUI docs/porting/browser-platform.md:37]

**Path B (if A is refused):** stable rustup std (`panic=unwind`, legacy EH) linked as-is. This relies on the mixing behaviour probed above. Record per-browser results. **Path C:** nightly `-Zbuild-std` with `-Cllvm-args=-wasm-use-legacy-eh=false` [ASSUMED: that rustc's LLVM accepts this flag; emscripten itself passes `-wasm-use-legacy-eh=0` per `tools/building.py:113-118`].

**Host app:** `dotnet new wasmbrowser` is not installed as a template (only `blazorwasm*` exist). Use `blazorwasm-empty` or a minimal `Microsoft.NET.Sdk.WebAssembly` csproj (`net11.0`, `WasmBuildNative=true`, `AllowUnsafeBlocks=true`). Add `NativeFileReference` for `libuno_spike.a` **and** reference SkiaSharp.NativeAssets.WebAssembly 4.159.0, so `libSkiaSharp.a/6.0.2/st,simd` is in the same link. Its targets select that variant for net11.0 and force `WasmBuildNative=true`. [VERIFIED: SkiaSharp .targets read, 4.156.1 copy]

**Both directions:** C#→Rust via `[DllImport("libuno_spike")]`. Rust→C# via a `delegate* unmanaged<…>` passed in at init (the HostServices-vtable shape), plus one `[UnmanagedCallersOnly]` export test. Rust→Skia by calling `sk_*` symbols from the same module. Pass bar (from Pitfall 12): P/Invoke call, callback into managed code, a Rust allocation freed by Rust after crossing, a Rust panic path (abort: the module traps with a message), all built by a CI job that runs only `dotnet workload install wasm-tools` + rustup, and run in Chrome headless (Edge also available locally). Firefox/WebKit via Playwright on ubuntu CI if feasible.

**Fallback (D-06):** if refuted, record exact failure text plus rustc/nightly date, emcc revision and SDK versions, set M1 WASM to Rust-only, and point at SPIKE-03 as the working path.

### SPIKE-03 — Rust-owned WASM (plan 01-03; recommend running before 01-02)

- **Use .NET's own emcc as "own emcc".** It is byte-identical to the toolchain that built `libSkiaSharp.a/6.0.2`'s consumer link, and it is installable on a clean CI machine through the same workload. Verified invocation today (Git Bash):
  ```bash
  R="C:/Program Files/dotnet/packs"; T="$R/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64/11.0.0/tools"
  export DOTNET_EMSCRIPTEN_LLVM_ROOT="$T/bin" DOTNET_EMSCRIPTEN_BINARYEN_ROOT="$T" DOTNET_EMSCRIPTEN_NODE_JS="$(cygpath -m "$(command -v node)")"
  export EM_CACHE="$R/Microsoft.NET.Runtime.Emscripten.6.0.2.Cache.win-x64/11.0.0/tools/emscripten/cache"
  PY="$R/Microsoft.NET.Runtime.Emscripten.6.0.2.Python.win-x64/11.0.0/tools/python.exe"
  "$PY" "$T/emscripten/em++.py" ...     # .bat wrappers fail under cmd quoting; call the .py through the pack's Python
  ```
  `.emscripten` reads `LLVM_ROOT`/`NODE_JS`/`BINARYEN_ROOT` from those `DOTNET_EMSCRIPTEN_*` variables and sets `FROZEN_CACHE`. [VERIFIED: config file read and successful compile/link today] On Linux CI the pack path differs (`~/.dotnet/packs/...linux-x64`). A standalone emsdk "6.0.2" is the alternative, but it is not the same commit (see SPIKE-02).
- **Rust as the linker:** set `[target.wasm32-unknown-emscripten] linker` to a small wrapper script that calls the pack's `em++.py`. Skia needs the C++ runtime. FerroUI uses `em++` for the same reason [CITED: FerroUI .cargo/config.toml].
- **Required link flags, from `libSkiaSharp.a` 6.0.2 contents:** `-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0` (the archive uses `try_table`/`throw_ref`: 42 `try_table`, 17 `throw_ref` counted in 4.156.1 `st,simd` [VERIFIED]), `-sSUPPORT_LONGJMP=wasm` [ASSUMED: needed for Skia's libpng/libjpeg sjlj], `-sUSE_WEBGL2=1 -sMAX_WEBGL_VERSION=2`, `-sALLOW_MEMORY_GROWTH=1`, a larger `-sSTACK_SIZE`, and either the four emdawnwebgpu JS libraries from the SkiaSharp package (`emdawnwebgpu_pkg/webgpu/src/library_webgpu*.js`, passed with `--js-library`) or proof that they are not needed. `libSkiaSharp.a` compiles `webgpu.cpp` in [VERIFIED: SkiaSharp .targets comments].
- **Frame source:** JS `requestAnimationFrame(ts => Module._uno_frame(ts))`, the WebGL2 context created in JS and registered via `GL.registerContext`, and Skia's GL interface via `gr_glinterface_create_native_interface` + `gr_direct_context_make_gl` [ASSUMED names; verify in `gr_context.h`]. A raster fallback through `sk_surface_new_raster` + `putImageData` is acceptable for "draws a Skia frame".
- **Pass bar:** Chrome headless shows N ≥ 60 consecutive frames with a changing value (screenshot pair or console counter), in the same module as a `-Zbuild-std panic=abort` Rust core. Record module size raw and gzip.

### SPIKE-04 — Tick-driven winit host (plan 01-04)

- **Known blocker:** [winit #3272](https://github.com/rust-windowing/winit/issues/3272) (open, milestone 0.32). On Windows the modal loop entered for resize, move and title-bar buttons ignores `ControlFlow::WaitUntil`/`Poll`, and posted/user events arrive only after the interaction ends. `WM_PAINT` (so `RedrawRequested`) keeps flowing. [CITED: issue page]
- **Contract mapping:** `ApplicationHandler::new_events/about_to_wait` → `core_pump(now)` then `set_control_flow(WaitUntil(now + core_next_wake()))`. `core_post` from any thread → `Mutex<VecDeque>` + `EventLoopProxy::send_event(Wake)`. `RedrawRequested` → `window_frame`. `Resized`/`ScaleFactorChanged` → `window_resize`.
- **Modal-loop workarounds to test, in order:** (1) in `RedrawRequested`, also call `core_pump`, and `request_redraw()` again while `core_next_wake()` is due (piggybacks on `WM_PAINT`); (2) a thread timer `SetTimer(NULL, 0, ms, Some(timer_proc))` via `windows-sys` whose proc calls `core_pump`. Modal loops dispatch thread timer callbacks [ASSUMED]. The issue thread suggests `SetTimer` targeting the stuck window wakes it [CITED]. Pick the first that passes and record it as the host's documented deviation.
- **Measurable bar:** an animated counter driven only by `DispatcherTimer`-style work through `core_post`/`next_wake` keeps advancing during a ≥3 s drag-resize and a ≥3 s title-bar hold. The log shows pump calls per 100 ms during the modal loop > 0 and frames rendered at the new size. Automate the drag with `SendMessage(hwnd, WM_SYSCOMMAND, SC_SIZE|WMSZ_BOTTOMRIGHT)` plus `SendInput` from a helper thread where possible, and add a manual `checkpoint:human-verify` for the visual check.
- `softbuffer` + Skia raster (`sk_surface_new_raster_direct` into the softbuffer slice) is enough here. GL via `glutin` is not needed to prove the pump.

### SPIKE-05 — Text fidelity (plan 01-05)

- **Oracle sequence must copy Uno's exactly** [VERIFIED: `Uno.UI.Composition.Skia/.../SkiaFont.cs:79-148`, `SkiaFontFace.cs:25,41-58`]: `HbFace` built from table callbacks; `font.SetScale(512, 512)` (`ShapeScale = 512`); `font.SetFunctionsOpenType()`; `buffer` filled with **UTF-16** text, `GuessSegmentProperties()`, then direction overridden; `Shape(buffer, features)`, where features come from `HarfBuzzShapingOptions.GetFeatures`: `liga=0` when ligatures are disabled, `kern=0`, `smcp=1` [VERIFIED: HarfBuzzShapingOptions.cs:10-46]. Output: glyph id, cluster, x/y advance, x/y offset at scale 512.
- **Cluster index pitfall:** Uno's clusters are UTF-16 offsets. `harfrust` buffers are built from Rust `&str`, so clusters are UTF-8 byte offsets [ASSUMED]. Normalise both to char (scalar) index before diffing.
- **ICU oracle:** P/Invoke `icuuc77.dll` from `Uno.icu-win` 77.4.1 (versioned symbols `ubrk_open_77` …). Uno uses only: `ubidi_close ubidi_countRuns ubidi_getLevels ubidi_getLogicalMap ubidi_getLogicalRun ubidi_getParaLevel ubidi_getVisualRun ubidi_open ubidi_setLine ubidi_setPara ubrk_close ubrk_first ubrk_next ubrk_open ubrk_setText uscript_getScript` [VERIFIED: grep of UnicodeText*.cs]. Have the oracle call `u_getUnicodeVersion` and record the value. ICU 77 is expected to be Unicode 16 and ICU4X 2.4 may be newer [ASSUMED], so filter the corpus to characters assigned in both versions.
- **Corpus:** `Given_UnicodeText.skia.cs` has only 3 test methods (93 lines) [VERIFIED], so the bulk comes from UCD test files at the oracle's Unicode version: `BidiTest.txt`, `BidiCharacterTest.txt`, `auxiliary/LineBreakTest.txt`, `GraphemeBreakTest.txt`, plus hand scenes per script. Fonts: commit OFL Noto (Sans, Arabic, Devanagari, Thai, CJK subset, Color Emoji) with SHA-256 recorded. Use the same bytes in both oracles.
- **Thai:** ICU uses dictionary breaking. In ICU4X choose the dictionary-based line segmenter constructor rather than LSTM/auto [ASSUMED API name], or Thai diffs will be noise.
- **Bidi:** `icu_properties` 2.4.0 has a `unicode_bidi` feature (adapter to the `unicode-bidi` crate) and a `harfbuzz_traits` feature [VERIFIED: docs.rs features page]. Compare levels and logical→visual maps against `ubidi_getLevels`/`ubidi_getLogicalMap`. Candidate ladder: `unicode-bidi` with ICU4X data → `harfbuzz-sys`-style C fallback is n/a for bidi → ICU4C via FFI (last resort; size). Record the decision in an ADR (D-08).
- **Pass bar:** shaping exact at scale 512 for the non-emoji corpus. Line, grapheme and bidi equal on every UCD line where both sides share the Unicode version. Every residual difference classified (version, tailoring, bug) in the evidence table.

### SPIKE-06 + SPIKE-07 — Re-entrancy and cross-collector lifetime (plan 01-06)

- **Candidates (Pitfall 6):** (a) arena + generational handles (`slotmap`) with borrow scopes that end before every callout; (b) intrusive refcount (`Rc`-like) with per-field `Cell`/`UnsafeCell` and a "no `&mut` across a callout" rule. Implement both minimally in `spikes/s06-reentrancy`.
- **Torture script (same for both):** property P1 changed-callback sets P2, P3, P4; P3's callback invalidates measure; the layout pass calls a `MeasureOverride` fn-pointer that sets a property on its parent and adds a child; the child's attach fires a "Loaded" callback that reads the parent. Assert: zero panics, identical callback-order log in (a) and (b), and the log matches a hand-written expected order. Run under `cargo +nightly miri test` for (b) [ASSUMED: Miri available as a nightly component on Windows].
- **SPIKE-07 header:** `strong: Cell<u32>`, `weak: Cell<u32>`, flags with `EXTERNALLY_ROOTED`/`PEGGED`, a `foreign: Option<(ud, release_fn)>` slot, and a process-wide `tracker_hook: Option<extern "C" fn(ud, enumerate_cb)>`. Cross-language proof: a Rust `cdylib` + a C# net11.0 console (P/Invoke). The C# wrapper holds a native handle. The native object holds a `GCHandle` to the wrapper as `Foreign`. When the native object is not in a live tree, the tracker hook lets the C# side downgrade its `GCHandle` to `Weak`. Then: drop external refs → `GC.Collect(); GC.WaitForPendingFinalizers(); GC.Collect()` → finalizer posts release to the "UI thread" queue → `core_pump` → assert native live count == 0 and the managed `WeakReference` is dead. Also run the negative control: without the hook, both stay alive.

### SPIKE-08 — API-model generation (plan 01-07)

- **FerroUI shape to copy, not its IDs:** `bindings/model/ferroui-api.json` top-level keys are `format, generated_by, abi_version, fingerprint, naming, abi, frame, signals, controls, classes, properties, events, enums` [VERIFIED: parsed today]. IDs: `type_ids = {name: index + 1 for index, name in enumerate(type_names)}` and `fingerprint = fnv1a("\n".join(["types"] + type_names + ["properties"] + property_names + ["events"] + event_names))` (`scripts/generate_api_model.py:418-420`) [VERIFIED]. Both break the success criterion: IDs shift on insert, and a property type change leaves the fingerprint unchanged.
- **Prescription:** `api/model/ids.lock` maps qualified name to a permanent ID (append-only; removal leaves a tombstone). The generator fails if an existing entry changes. The fingerprint is FNV-1a/xxhash over the canonical serialisation of every ABI-relevant field (names, kinds, value types, defaults, flags, methods, overridables), sorted. Tests: (1) re-run, byte-identical output; (2) add a type, old IDs unchanged and fingerprint changed; (3) change one property's value type, fingerprint changed; (4) reformat source whitespace, fingerprint unchanged.
- **Sources for ~20 types:** hand-transcribe from WinUI IDL under `X:\src\microsoft-ui-xaml` (145 `.idl` files; e.g. `src/dxaml/xcp/dxaml/idl/...`) and note what XamlOM (`src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model`, a C# model project) would provide mechanically. The source-of-truth finding (IDL vs XamlOM vs Uno stubs) is an explicit spike output for Phase 2. Include methods and overridable members (FerroUI has no `methods` key).
- Outputs: Rust `const` tables, `bindings/c/uno.h` (generated from the model, with `cbindgen` used only for the fixed generic surface), and a C test that compiles against the header (MSVC `cl` is available).

### TOOL-04 — Uno baseline (plan 01-08)

- **Clone state [VERIFIED]:** `X:\src\uno.chefs` at `06f4f804` (2026-01-30, `Uno.Sdk` 6.4.53, `net9.0-desktop`); remote HEAD is `d3591606da`. `X:\src\uno.gallery` at `54a08b15` (2026-04-01, `Uno.Sdk` 6.5.29, `net10.0-desktop`); remote HEAD is `e724bfda8d`. Latest stable `Uno.Sdk` on NuGet is 7.0.22. **Decision needed:** measure at updated upstream SHAs with their own pinned `Uno.Sdk` (recommended: faithful to "a published Uno app") and record SHA, Uno.Sdk, SkiaSharp and .NET SDK in the table. Both TFMs are installed locally (SDK 9.0.124, 10.0.116/400).
- **Publish commands (D-10), Windows x64:**
  ```powershell
  # default trimmed Release
  dotnet publish Chefs/Chefs.csproj -c Release -p:TargetFrameworkOverride=net9.0-desktop -r win-x64 --self-contained -p:PublishTrimmed=true
  # aggressive
  dotnet publish ... -p:PublishTrimmed=true -p:PublishSingleFile=true -p:PublishReadyToRun=false
  ```
  (Gallery: `-p:TargetFrameworkOverride=net10.0-desktop`.) Record total publish dir bytes, the largest 20 files, and the zip size.
- **Startup trace:** `dotnet-trace collect --profile cpu-sampling --duration 00:00:20 -o chefs-startup.nettrace -- <published exe>` (launch mode), ×5 cold runs after a reboot or file-cache flush, median reported.
- **Frame time and first frame:** Uno's internal `Tracing.Get(...)` providers (e.g. `FrameworkElement.TraceProvider`) are not EventPipe EventSources [VERIFIED: grep shows `IEventProvider`/`Tracing.Get`]. Recommended: a `DOTNET_STARTUP_HOOKS` assembly (app unmodified) that subscribes to `CompositionTarget.Rendering` [ASSUMED available on Uno Skia] and writes an `EventSource` event per frame plus one at first frame. `dotnet-trace --providers <that EventSource>` then captures frame intervals inside the same EventPipe trace (D-17). Analyse with SpeedScope (`dotnet-trace convert --format Speedscope`). Commit `.nettrace` via LFS.

### TOOL-05 + TOOL-06 — Size budget and image diff (plan 01-09)

- **TOOL-05:** `cargo xtask size` builds `apps/hello` with `--profile dist` for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`, reads the artifact's file size, and compares it with `size-budget.toml` (`[target] max_bytes`, `allow_growth_bytes`). Over budget means exit 1 with a message naming the delta. Canary: `apps/hello` feature `size-canary` adds a large retained static (e.g. 256 KiB `#[used]` table). A CI step runs `xtask size --features size-canary` and **expects failure** (the step inverts the exit code), which proves "fails a deliberately regressed build". Per-crate report: `cargo bloat --profile dist --crates -n 40` on ubuntu, uploaded as an artifact (informational, not gating).
- **TOOL-06 references (D-11):** a C# capture tool on `Uno.UI.Runtime.Headless` (`HeadlessHostBuilder.WithSize(w,h).WithScale(s)` [VERIFIED: HeadlessHostBuilder.cs]) with `SkiaBackend.CreateGraphicsProvider(GraphicsContextKind.Software)` and `SkiaBackend.CreateFontProvider(enableFallback: false)` [VERIFIED: SkiaBackend.cs] renders each scene via `RenderTargetBitmap` (headless keeps RTB alive [VERIFIED: HeadlessRenderer.cs comment]) and writes `name.png` + `name.json` sidecar `{scene, host:"uno-headless", backend:"skia-software", scale, dpi, theme, fonts:[{file, sha256}], uno_sha, skiasharp, os, cpu}`.
- **Diff:** `cargo xtask image-diff <candidate.png> <reference.png>` (crate `png`): RGBA8; a pixel differs if any channel |Δ| > T; fail if differing fraction > F; always write `diff.png` (reference greyed, differing pixels red) and print a summary. Store `T` and `F` in one checked-in policy file. Starting values: T=8/255 and F=0.1% [ASSUMED; tune on the SPIKE-01 scene before freezing, because D-12 says changing them later is costly].
- First golden: the SPIKE-01 scene drawn by Uno (reference) vs by the Rust C-API scene (candidate). CI runs the diff on `windows-latest` (same OS as the reference). On `ubuntu-latest` run it informationally until cross-OS raster differences are measured.

### Plan 01-10 — Gate record
`SPIKE-REPORT.md` (one row per spike: question, repro path, evidence path, verdict, fallback taken, toolchain versions), ADRs `docs/adr/0001-skia-binding.md`, `0002-wasm-scope.md`, `0003-object-storage.md`, `0004-bidi-source.md`, toolchain pins chosen from results, discretionary-dependency list (D-15), FerroUI take/do-not-take list, and the source-of-truth precedence rule (Pitfall 13).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Skia FFI declarations | Hand-written `extern "C"` for hundreds of functions | `bindgen` over `include/c` at the pinned commit, output checked in | Signature drift across milestones |
| IL call-graph for the audit | Regex over C# source | `System.Reflection.Metadata` (BCL) in a C# file-based tool | Source grep misses extension methods, implicit conversions and overloads |
| Shaping/breaking/bidi oracles | Re-deriving expected output by hand | HarfBuzzSharp 15.0.0.1 + ICU 77 via P/Invoke, UCD test files | They are what Uno actually runs |
| Trace capture | Custom timers | `dotnet-trace` / EventPipe + startup-hook EventSource | D-17; standard tooling |
| PNG I/O | A PNG codec | `png` crate | Trivially small, correct edge cases |
| Fixing the relink by patching the SDK | Swapping `wasm-opt` in `packs/` | Nothing (`wasm-opt` 129 already accepts the flag); if it fails, record and fall back | Clean-machine criterion |

## Common Pitfalls

### Pitfall A: Rust is not installed, and bindgen needs libclang
**What goes wrong:** Every Rust task fails at the first command. **How to avoid:** a Wave-0 install task with `checkpoint:human-verify` (installs system tools). Set `LIBCLANG_PATH`. **Warning sign:** `rustup: command not found` (observed today).

### Pitfall B: Validating on Chromium only
**What goes wrong:** Mixed-EH or exnref modules work in V8 but fail in Firefox or WebKit. Emscripten's own feature matrix puts exnref at Chrome 137 / Firefox 131 / Safari 18.4 [CITED: FerroUI browser-platform.md:78 quoting MDN data]. **How to avoid:** prefer path A (no EH in Rust), and run Playwright WebKit and Firefox on ubuntu CI.

### Pitfall C: Two different "6.0.2" Emscriptens
**What goes wrong:** A standalone emsdk 6.0.2 differs from .NET's pack (a 6.0.3-dev commit), and objects built by one misbehave in the other's link. **How to avoid:** use the pack's emcc for both WASM spikes, and record `emscripten-revision.txt`.

### Pitfall D: The winit modal loop starves the pump
**What goes wrong:** Timers and posted work freeze during resize (winit #3272). **How to avoid:** the SPIKE-04 bar measures pump calls *during* the modal loop, not only after it.

### Pitfall E: Text diff noise from mismatched inputs
**What goes wrong:** Different font bytes, Unicode versions, cluster units or Thai engine flood the diff with false differences. **How to avoid:** committed fonts with SHA, a recorded `u_getUnicodeVersion`, char-index clusters, and dictionary Thai.

### Pitfall F: Reference renders depend on system fonts or the GPU
**How to avoid:** Uno capture with the software context and `enableFallback:false`, fonts loaded from files, and full provenance in the sidecar.

### Pitfall G: Stale baseline apps
**What goes wrong:** Measuring the January 2026 Chefs clone on Uno.Sdk 6.4.53 produces a baseline nobody can reproduce or compare. **How to avoid:** fetch, pin SHAs, and record all versions.

### Pitfall H: Pushing without asking
**What goes wrong:** D-04 makes CI a day-one requirement, but AGENTS.md forbids pushing without approval. **How to avoid:** put an explicit approval checkpoint before `gh repo create` and the first push.

## Code Examples

### Skia via libloading (desktop, shared library)
```rust
// Source: pattern from STACK.md (libloading + generated sys); function names from mono/skia include/c [verify at bindgen time]
let lib = unsafe { libloading::Library::new("libSkiaSharp.dll")? };
let new_raster: libloading::Symbol<unsafe extern "C" fn(*const sk_imageinfo_t, usize, *const sk_surfaceprops_t) -> *mut sk_surface_t>
    = unsafe { lib.get(b"sk_surface_new_raster\0")? };
```

### Pump loop shape (from ARCHITECTURE §6.3)
```rust
fn about_to_wait(&mut self, el: &ActiveEventLoop) {
    core_pump(now_ns());
    match core_next_wake() {
        Some(0) => el.set_control_flow(ControlFlow::Poll),
        Some(ns) => el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + Duration::from_nanos(ns))),
        None => el.set_control_flow(ControlFlow::Wait),
    }
}
```

### .NET wasm host reference to the Rust archive
```xml
<!-- module name for DllImport = file name without extension (WasmApp.Common.targets:764) -->
<ItemGroup>
  <NativeFileReference Include="$(UnoSpikeLib)\libuno_spike.a" />
  <PackageReference Include="SkiaSharp.NativeAssets.WebAssembly" Version="4.159.0" />
</ItemGroup>
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Rust Emscripten unwinding via JS exceptions | wasm EH (legacy encoding) by default | Rust 1.93; JS-EH removed 1.98 [CITED: FerroUI doc quoting release notes] | Staticlibs carry EH instructions unless `panic=abort` + `-Zbuild-std` |
| .NET browser legacy EH | exnref (`WASM_LEGACY_EXCEPTIONS=0`) | .NET 11 [VERIFIED: targets] | Rust/legacy objects meet exnref; mixing worked in V8 probe |
| Uno paint code calls SkiaSharp everywhere | `IDrawingSession` backend seam (Skia, Managed, WebGpu backends) | Present at `2644c82a6f` [VERIFIED: directory listing] | The port's `uno-gfx` trait can mirror it |
| Binaryen 117 in .NET packs | Binaryen 129 in the 11.0.0 Emscripten pack | .NET 11 GA band [VERIFIED] | #132858 likely moot on 11.0.101 |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | `-Zbuild-std=std,panic_abort` on a nightly in the 1.100 cycle builds a staticlib for `wasm32-unknown-emscripten` with zero EH instructions | SPIKE-02/03 | Path A fails; fall back to path B (mixed EH) or C |
| A2 | rustc's LLVM accepts `-Cllvm-args=-wasm-use-legacy-eh=false` | SPIKE-02 path C | Path C unavailable |
| A3 | Mixed legacy/exnref modules behave in Firefox and WebKit as they did in V8 | SPIKE-02/03 | Path B is Chromium-only |
| A4 | `-sSUPPORT_LONGJMP=wasm` is required to link `libSkiaSharp.a` 6.0.2 | SPIKE-03 | Link errors that are quick to diagnose |
| A5 | `harfrust` clusters are UTF-8 byte offsets | SPIKE-05 | Diff normalisation wrong. Check on the first run |
| A6 | ICU 77 is Unicode 16 and ICU4X 2.4 is a newer Unicode | SPIKE-05 | Corpus filter wrong. The oracle records the real version |
| A7 | ICU4X offers a dictionary-only line segmenter constructor | SPIKE-05 | Thai diffs. Use the LSTM vs dictionary choice as evidence |
| A8 | A thread `SetTimer` callback fires inside the Windows modal loop | SPIKE-04 | Need `WM_PAINT` piggyback or a subclassed `WM_TIMER` |
| A9 | `CompositionTarget.Rendering` fires per frame on Uno Skia Desktop and a startup hook can subscribe | TOOL-04 | Need another frame signal (e.g. sample profile of the render loop) |
| A10 | Image-diff starting tolerance T=8/255, F=0.1% | TOOL-06 | Must be tuned before goldens multiply (D-12) |
| A11 | Miri runs on Windows nightly for the `Cell` design | SPIKE-06 | Run Miri on ubuntu CI instead |
| A12 | Names `sk_managedstream_set_procs`, `gr_glinterface_create_native_interface`, `gr_direct_context_make_gl` | SPIKE-01/03 | Cosmetic; bindgen output is authoritative |

## Open Questions (RESOLVED)

1. RESOLVED: **Which Chefs/Gallery and Uno.Sdk versions are "the baseline"?**
   - Known: the local clones are stale, upstream has moved, and the latest stable Uno.Sdk is 7.0.22.
   - Recommendation: fetch upstream HEAD, publish with each app's own pinned Uno.Sdk, record everything, and get owner sign-off since D-09 is costly to reverse.
   - Resolution: enacted by 01-10 (Task 1 pins the upstream SHA and Uno.Sdk; Task 2 human-check carries the owner sign-off).
2. RESOLVED: **The SkiaSharp version for SPIKE-01: 4.158.1 (Uno's pin) or 4.159.0 (STACK)?**
   - Recommendation: generate bindings from 4.159.0 and run the export audit against both, reporting any delta.
   - Resolution: enacted by 01-02 Task 3 (IL coverage audit against 4.158.1 and 4.159.0).
3. RESOLVED: **GitHub remote owner/name and visibility** for D-04.
   - Recommendation: ask at the push checkpoint (the active `gh` account is the user's).
   - Resolution: enacted by 01-01 Task 1 (checkpoint:decision collects owner/name/visibility).
4. RESOLVED: **Nightly date for `-Zbuild-std`.**
   - Recommendation: the newest nightly that has `rust-src` and reports `1.101.0-nightly` close to the 1.100.1 stable pin. Record it in the WASM lane README and in the ADR.
   - Resolution: enacted by 01-01 Task 1 (owner approves the nightly date) and recorded per 01-03/01-04.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| rustup/rustc/cargo | all Rust spikes, tools | ✗ | — | none: **install in Wave 0** |
| Rust nightly + rust-src | SPIKE-02/03 path A | ✗ | — | path B (stable, mixed EH) |
| libclang | bindgen (SPIKE-01) | ✗ | — | install LLVM via winget |
| MSVC toolset | Rust msvc target, C header test | ✓ | 14.51.36231 (VS 18 Professional) | — |
| Windows SDK | same | ✓ | 10.0.19041 / 22621 / 26100 | — |
| .NET SDK | oracles, SPIKE-02, TOOL-04 | ✓ | 7.0–11.0.101 (9.0.124 and 10.0.116/400 for Chefs/Gallery) | — |
| wasm-tools workload (net11 + net10) | SPIKE-02/03 | ✓ | 11.0.100 | — |
| Emscripten (.NET pack) | SPIKE-02/03 | ✓ | pack "6.0.2", version file "6.0.3" dev, rev 6ea9c28c; clang 23.1.0; wasm-opt 129 | standalone emsdk (not identical) |
| llvm-objdump / llvm-nm | audits, EH counts | ✓ | in Emscripten pack `tools/bin` | — |
| Node.js | emcc, probes | ✓ | v24.4.1 (exnref behind `--experimental-wasm-exnref`) | — |
| Chrome / Edge | WASM runtime checks | ✓ | installed | — |
| Firefox / WebKit | cross-browser EH | ✗ locally | — | Playwright on ubuntu CI |
| dotnet-trace | TOOL-04 | ✗ | — | `dotnet tool install -g dotnet-trace --version 10.0.750501` |
| git-lfs | goldens, traces, archives | ✓ | — | — |
| gh CLI | D-04 remote | ✓ | authenticated | — |
| Python | (pack ships its own) | ✓ | 3.9.13 system; pack Python used for emcc | — |
| `X:\src\uno-rust` | everything (D-01) | ✗ | — | create in Wave 0 |

**Missing dependencies with no fallback:** Rust toolchain, libclang (for bindgen), and the repo itself. These are Wave 0.
**Missing dependencies with fallback:** nightly (path B), Firefox/WebKit (CI Playwright), dotnet-trace (one-line install).

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | Rust built-in `cargo test` (no extra test crates); C# oracles/tools are console apps whose JSON/PNG output Rust tests consume (no C# test framework is introduced) |
| Config file | none yet; created in Wave 0 (`Cargo.toml` workspace, `.github/workflows/ci.yml`) |
| Quick run command | `cargo test -p <spike-crate>` |
| Full suite command | `cargo test --workspace && cargo xtask size && cargo xtask image-diff --all` |

### Phase Requirements → Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| SPIKE-01 | Every IDrawingSession op drawn via C API; PNG produced; audit table complete | integration | `cargo run -p s01-skia-capi -- --out evidence/scene.png` + `cargo xtask image-diff evidence/scene.png tests/golden/s01-scene.png` | ❌ Wave 0 |
| SPIKE-02 | Rust↔C# calls both ways in browser | e2e (headless Chrome) | `spikes/s02-dotnet-wasm/run.ps1` (publish + headless run, asserts console markers) | ❌ |
| SPIKE-03 | ≥60 rAF frames drawn by Skia | e2e (headless Chrome) | `spikes/s03-rust-wasm/run.ps1` | ❌ |
| SPIKE-04 | Pump continues during modal resize | integration + manual | `cargo run -p s04-winit-pump -- --auto-resize 3s` (asserts pump-count log) + human visual check | ❌ |
| SPIKE-05 | Shaping/break/bidi diff vs oracle | integration | `dotnet run --project tools/oracles/text-oracle -- corpus/ out/oracle.json` then `cargo test -p s05-text` | ❌ |
| SPIKE-06 | Torture test, zero borrow panics, equal order logs | unit | `cargo test -p s06-reentrancy` (+ `cargo +nightly miri test -p s06-reentrancy`) | ❌ |
| SPIKE-07 | Cycle freed both sides via tracker; negative control leaks | integration | `dotnet run --project tools/oracles/gc-host` (exit 0 = freed) | ❌ |
| SPIKE-08 | Stable IDs, fingerprint semantics, C header compiles | unit | `cargo test -p api-gen` (4 fingerprint/ID cases) + `cl /c tests/c/header_smoke.c` | ❌ |
| TOOL-04 | Baseline table + traces committed | manual-run, checked artefacts | `baseline/run.ps1` (publish ×2 configs ×2 apps, trace ×5); verify files exist | ❌ |
| TOOL-05 | Budget passes; canary fails | CI | `cargo xtask size` and `cargo xtask size --features size-canary` (expect exit 1) | ❌ |
| TOOL-06 | Diff passes on identical, fails on perturbed, writes diff.png | unit + CI | `cargo test -p xtask image_diff` | ❌ |

### Sampling Rate
- **Per task commit:** `cargo test -p <crate touched>`.
- **Per wave merge:** `cargo test --workspace` + `cargo xtask size` + `cargo xtask image-diff --all`.
- **Phase gate:** full suite green on `windows-latest` and `ubuntu-latest` CI, every `spikes/*/README.md` has a verdict, and `SPIKE-REPORT.md` is complete before `/gsd-verify-work`.

### Wave 0 Gaps
- [ ] Toolchain install (rustup stable 1.100.1, nightly + rust-src, wasm target, LLVM/libclang, dotnet-trace): human checkpoint
- [ ] `X:\src\uno-rust` repo: `git init`, LFS attributes, workspace skeleton (D-02), `rust-toolchain.toml`, `global.json`
- [ ] `.github/workflows/ci.yml` shell (windows-latest, ubuntu-latest; `permissions: contents: read`); push only after approval
- [ ] `tools/xtask` crate skeleton (size and image-diff subcommands come in 01-09, but the crate is shared)

## Security Domain

Spike/tooling phase: no network service, no user data, no auth. ASVS L1 applies only narrowly.

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2 Authentication | no | — |
| V3 Session Management | no | — |
| V4 Access Control | partly | GitHub Actions `permissions: contents: read`; no secrets in workflows |
| V5 Input Validation | yes | API-model JSON and corpus files parsed with `serde_json` and strict schemas; FFI entry points validate handles (generational IDs, SPIKE-07/08) |
| V6 Cryptography | no | SHA-256 only for provenance (use `sha2` or the OS tool; never hand-roll) |
| V10 Malicious code / supply chain | yes | Pin crate versions (`=` for skia-safe/winit), commit `Cargo.lock`, verify downloaded fonts/UCD files/emsdk by SHA-256, pin third-party Actions to commit SHAs |

### Known Threat Patterns for this stack
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Panic unwinding across `extern "C"` | Tampering/DoS | `catch_unwind` at every exported entry point (desktop); `panic=abort` on WASM; status codes |
| Use-after-free through stale ABI handle | Elevation | Generational handles return `STALE_HANDLE` |
| Untrusted downloaded archives/scripts (emsdk, fonts, UCD) | Tampering | Separate download dir, checksum verify, no execution from download dir |
| Compromised CI action | Tampering | SHA-pinned actions, minimal token permissions |

## Sources

### Primary (HIGH confidence)
- Local probes 2026-12-14: `dotnet --list-sdks`, `dotnet workload list`, `wasm-opt --version/--help`, `llvm-objdump -p libSkiaSharp.dll`, `llvm-objdump -d libSkiaSharp.a`, EH-mix compile/link/run, `vswhere`, crates.io API, NuGet flat container, `gh api` (mono/SkiaSharp tag `v4.159.0` → skia `b2cfee47`, 44 headers).
- Files read: `.NET packs/Microsoft.NET.Runtime.WebAssembly.Sdk/11.0.0/Sdk/{BrowserWasmApp.targets, BrowserWasmApp.CoreCLR.targets, Sdk.targets, WasmApp.Common.targets}`; Emscripten pack `tools/building.py`, `.emscripten`, `emscripten-version.txt`, `ChangeLog.md`; `SkiaSharp.NativeAssets.WebAssembly.targets` (4.156.1); Uno `UnoSkiaApi.skia.cs`, `IDrawingSession.cs`, `IDrawingFactory.cs`, `SkiaBackend.cs`, `HeadlessHostBuilder.cs`, `SkiaFont.cs`, `SkiaFontFace.cs`, `HarfBuzzShapingOptions.cs`, `UnicodeText.ICU.cs`, `Directory.Packages.props`; FerroUI `ferroui-api.json`, `scripts/generate_api_model.py`, `docs/porting/browser-platform.md`, `.cargo/config.toml`.
- docs.rs `icu_properties` 2.4.0 features page.

### Secondary (MEDIUM confidence)
- [dotnet/runtime #132858](https://github.com/dotnet/runtime/issues/132858): relink failure, open.
- [winit #3272](https://github.com/rust-windowing/winit/issues/3272): modal loop ignores ControlFlow, open, milestone 0.32.
- Project research: `.planning/research/STACK.md`, `ARCHITECTURE.md`, `PITFALLS.md`, `SUMMARY.md`.

### Tertiary (LOW confidence)
- Web search results on winit Windows modal-loop behaviour (used only to locate #3272).

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH. Versions were re-read from the registries today, and the legitimacy check passed for all.
- Environment: HIGH. Probed directly.
- WASM path: MEDIUM. The relink and EH-mix facts are verified for C++/V8. Rust and other browsers are unverified.
- Per-spike method: MEDIUM. Grounded in the upstream files read, but each spike's outcome is the unknown being tested.
- Pitfalls: MEDIUM-HIGH.

**Research date:** 2026-12-14
**Valid until:** 2027-01-14 (toolchains move monthly: skia-safe, nightly, the .NET servicing band)

---
phase: 01-spikes-baseline-and-tooling
plan: 11
subsystem: testing
tags: [image-diff, golden, png, uno-headless, skia-software, ci, adr, spike-report, gate]
status: complete

requires:
  - phase: 01-02
    provides: "spikes/s01-skia-capi (SCENE.md, run.ps1, evidence/scene.png), crates/uno-skia-sys"
  - phase: 01-01
    provides: "tools/xtask, .github/workflows/ci.yml (pinned action SHAs, contents: read), TOOLCHAIN.md approve-standing"
  - phase: 01-03..01-10
    provides: "spike READMEs with Verdict lines, baseline/BASELINE.md + results.json, size-budget.toml"
provides:
  - "cargo xtask image-diff <cand> <ref> [--out] [--measure] and --all [--measure] (tools/xtask/src/image_diff.rs)"
  - "image-diff-policy.toml frozen at T=4, F=0.0001 from measurement"
  - "tools/oracles/uno-capture: Uno.UI.Runtime.Headless + SkiaBackend software provider reference renderer"
  - "tests/golden/s01-scene.png + s01-scene.json (provenance sidecar, cell 46 excluded)"
  - "CI job image-diff (windows-latest gate, ubuntu-latest informational)"
  - "SPIKE-REPORT.md and docs/adr/0001-0004"
affects: [phase-02, phase-03, phase-10, ci, fidelity]

actuals:
  tokens: 24100
  tasks: 3
  commits: 3
plan_head_before: c88211ceb3b6bfa3d14204cb83001bfe6b16dadd
plan_head_after: 1dab2981f641bd9e50d30e5b32d415c9bcc81b1c

tech-stack:
  added: ["png =0.18.1 (tools/xtask only, discretionary D-15; transitive crc32fast, fdeflate, flate2, miniz_oxide, adler2, simd-adler32, bitflags)"]
  patterns:
    - "References come only from Uno's own rendering (uno-capture); the diff never writes a reference"
    - "Provenance sidecar per golden; --all exits 1 naming the first missing key"
    - "Excludes live in the sidecar (cell, device rect, reason) and are carried into SPIKE-REPORT as fidelity findings"
    - "uno-capture builds against local Uno project references and swaps in the Generic Uno.WinRT / Uno.Foundation / Uno.UI.Dispatching runtime assemblies after build"

key-files:
  created:
    - X:/src/uno-rust-wt/01-11/tools/xtask/src/image_diff.rs
    - X:/src/uno-rust-wt/01-11/image-diff-policy.toml
    - X:/src/uno-rust-wt/01-11/tools/oracles/uno-capture/UnoCapture.csproj
    - X:/src/uno-rust-wt/01-11/tools/oracles/uno-capture/Program.cs
    - X:/src/uno-rust-wt/01-11/tests/golden/s01-scene.png
    - X:/src/uno-rust-wt/01-11/tests/golden/s01-scene.json
    - X:/src/uno-rust-wt/01-11/SPIKE-REPORT.md
    - X:/src/uno-rust-wt/01-11/docs/adr/0001-skia-binding.md
    - X:/src/uno-rust-wt/01-11/docs/adr/0002-wasm-scope.md
    - X:/src/uno-rust-wt/01-11/docs/adr/0003-object-storage.md
    - X:/src/uno-rust-wt/01-11/docs/adr/0004-bidi-source.md
  modified:
    - X:/src/uno-rust-wt/01-11/tools/xtask/Cargo.toml
    - X:/src/uno-rust-wt/01-11/tools/xtask/src/main.rs
    - X:/src/uno-rust-wt/01-11/Cargo.lock
    - X:/src/uno-rust-wt/01-11/.github/workflows/ci.yml
    - X:/src/uno-rust-wt/01-11/spikes/s01-skia-capi/run.ps1

key-decisions:
  - "Tolerance frozen at channel_threshold=4, max_diff_fraction=0.0001 (measured max channel delta 2 over 1,032,192 px; 0 differing at T>=2)"
  - "Reference drawn via factory.BeginPresent on a 1024x1024 ISoftwareRenderTarget inside a running Uno headless app; the factory is minted from the registered SkiaBackend software provider (what negotiation does for a Software context)"
  - "Cell 31 blur uses Uno's public CreateEffectFilter(BlurEffectNode, bounds 16..96); pixels equal SCENE.md's uncropped blur"
  - "ADR 0001: libSkiaSharp C API; ADR 0002: Rust-owned WASM in M1 on EH path A, .NET-hosted open for M2 (Mono); ADR 0003: intrusive refcount + generational ABI handle table; ADR 0004: unicode-bidi + ICU4X data"

requirements-completed: [TOOL-06]

coverage:
  - id: D1
    description: "image-diff harness: threshold + cap policy, diff image always written, PASS/FAIL summary, SIZE MISMATCH, provenance-checked --all"
    requirement: TOOL-06
    verification:
      - kind: unit
        ref: "cargo test -p xtask image_diff (11 tests)"
        status: pass
      - kind: integration
        ref: "cargo xtask image-diff --all"
        status: pass
  - id: D2
    description: "Uno headless reference capture with provenance sidecar"
    requirement: TOOL-06
    verification:
      - kind: integration
        ref: "dotnet run --project tools/oracles/uno-capture -c Release -- --repo . --uno X:/src/uno"
        status: pass
  - id: D3
    description: "CI image-diff job on main (windows-latest gate, ubuntu-latest informational)"
    requirement: TOOL-06
    verification:
      - kind: other
        ref: "gh run list --workflow ci.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'"
        status: unknown
  - id: D4
    description: "SPIKE-REPORT.md (11 rows) and ADRs 0001-0004"
    verification:
      - kind: other
        ref: "Task 3 grep/test -e/test -d checks"
        status: pass
---

# Phase 1 Plan 11: Image-diff harness and gate record Summary

**`cargo xtask image-diff` compares the Rust C-API scene with a golden drawn by Uno's own headless Skia software backend (0 of 1,032,192 px differing at the frozen T=4, F=0.0001), wired into CI as a windows gate; SPIKE-REPORT.md and ADRs 0001-0004 record the Phase 1 gate.**

## Performance

- Started: 2026-12-15 (session start, about 13:00 local)
- Completed: 2026-12-15
- Tasks: 3 of 3 (CI run verification deferred to the orchestrator, see below)
- Files: 16 changed, 2,040 insertions

## Accomplishments

- `tools/xtask/src/image_diff.rs`: RGBA8 decode (`png` =0.18.1, 8192 px guard), strictly-greater-than-T
  pixel test, F cap over compared pixels, diff image (reference grey at half intensity, differing red,
  excluded blue), `IMAGE-DIFF cand=... ref=... differing=N/M (P%) T=t F=f RESULT=PASS|FAIL` line,
  `SIZE MISMATCH`, `--measure` histogram (max channel delta; differing at T=0..16), `--all` with sidecar
  provenance checks (12 keys plus `fonts[].file/sha256`, optional `exclude`). A small JSON reader avoids
  `serde_json` in xtask. 11 `image_diff` tests (12 in the crate) cover the five plan behaviours plus excludes,
  PNG round trip, policy parsing, sidecar key removal and `--all` exit codes.
- `tools/oracles/uno-capture`: net10.0 console app on `Uno.UI.Runtime.Headless` (`WithSize(1024,1024)`,
  `WithScale(1)`), `SkiaBackend.CreateGraphicsProvider(Software)` and `CreateFontProvider(enableFallback:
  false)` registered on the host builder; in `OnLaunched` it draws all 46 cells through `IDrawingFactory` /
  `IDrawingSession` (glyph run shaped by Uno's `IFont.Shape`), encodes with Uno's `IImageEncoderDecoder`,
  and writes the sidecar (`uno_sha` from git, `skiasharp` 4.158.1 from the loaded assembly).
- Policy frozen from measurement (histogram 0: 1,028,608, 1: 3,582, 2: 2), with the date, machine and
  margin rationale in `image-diff-policy.toml`.
- `image-diff` CI job added; s01 `run.ps1` learnt the linux-x64 native asset for the ubuntu job.
- `SPIKE-REPORT.md` (11 rows; verdicts equal each README `Verdict:` line) and ADRs 0001-0004, each with
  Status/Context/Decision/Consequences/Evidence.

## Task Commits (code repo `X:\src\uno-rust-wt\01-11`, branch `phase1/01-11`)

1. Task 1 (tracer): `7bbcb18` feat(xtask): image-diff harness and Uno headless reference capture
2. Task 2: `4c438bd` ci: image-diff gate with frozen tolerance policy
3. Task 3: `1dab298` docs: Phase 1 spike report and gate ADRs

Nothing pushed or merged; `main` untouched.

## Verification observed

- `cargo test -p xtask image_diff`: 11 passed. `cargo test --workspace`: 12 passed.
- Task 1 tracer: `cargo xtask image-diff spikes/s01-skia-capi/evidence/scene.png tests/golden/s01-scene.png
  --out target/image-diff/s01-scene.diff.png` printed the IMAGE-DIFF line and wrote a non-empty diff image
  (FAIL at the starting T=8/F=0.001 without excludes: only cell 46 was red).
- `cargo xtask image-diff --all`: `differing=0/1032192 (0.0000%) T=4 F=0.0001 RESULT=PASS`, exit 0.
- `grep -q skia-software tests/golden/s01-scene.json`: present; sidecar has all 12 keys.
- The Rust candidate regenerated with `run.ps1` is pixel-identical to the checked-in evidence; the run.ps1
  edit was re-run on Windows and still produces the scene.
- CI YAML parsed (Ruby YAML): jobs `size`, `image-diff`; `permissions: contents: read`; actions pinned to the
  same SHAs as the existing jobs (`setup-dotnet` SHA reused from `wasm-dotnet.yml`).
- Task 3 checks: 11 rows, all 8 verdicts match, every linked repro/evidence path exists, 4 ADRs with the
  four headings, all 8 spike directories present.

## Remaining for the orchestrator (Task 2 push + CI)

1. Merge `phase1/01-11` into `main` (after the baseline re-measure commit), push (approve-standing in
   TOOLCHAIN.md covers it).
2. Wait for the `ci` workflow and check `gh run list --workflow ci.yml --branch main --limit 1 --json
   conclusion --jq '.[0].conclusion'` is `success`. The ubuntu `image-diff` leg is `continue-on-error`, so
   it cannot fail the run.
3. If the **windows** `image-diff` leg fails: download the `image-diff-windows-latest` artifact and read
   the IMAGE-DIFF line. If it is a small antialiasing residual from the runner's CPU (different SIMD
   dispatch), that is a re-baseline: record the CI histogram (`cargo xtask image-diff --all --measure`)
   in `image-diff-policy.toml` with the reason before changing T or F; do not just raise them. If it is a
   setup failure (rustup, `dotnet nuget verify`, LFS), fix the step instead.

## Decisions Made

See `key-decisions` above. The tolerance pair is the one costly decision (D-12): T = measured max 2 +
margin 2, F = measured 0 + 0.01 % margin for isolated edge pixels on another CPU.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Uno Reference assemblies at runtime**
- Found during: Task 1
- Issue: project references to the Uno sources copy the *Reference* `Uno.WinRT`, `Uno.Foundation` and
  `Uno.UI.Dispatching` assemblies, so the headless host failed with `MissingMethodException`
  (`CoreDispatcher.set_DispatchOverride`).
- Fix: an after-build target in `UnoCapture.csproj` copies the Generic variants (already built by the
  Headless project reference), mirroring Uno's own runtime override packaging.
- Commit: `7bbcb18`

**2. [Rule 1 - Bug] Sidecar JSON `\u0027` escape**
- Found during: Task 1
- Issue: `System.Text.Json` escaped `'` as `\u0027`; the xtask JSON reader rejected it.
- Fix: the reader accepts `\uXXXX` (and `\t`, `\r`); the writer uses relaxed escaping. Unit test covers it.
- Commit: `7bbcb18`

**3. [Rule 3 - Blocking] Linux native asset for the ubuntu CI leg**
- Found during: Task 2
- Issue: `spikes/s01-skia-capi/run.ps1` fetched only the win-x64 `libSkiaSharp.dll`, so the ubuntu job could
  not produce a candidate. Not in the plan's Task 2 file list.
- Fix: on Linux it downloads `SkiaSharp.NativeAssets.Linux` 4.159.0 and extracts `linux-x64/libSkiaSharp.so`.
  Windows path unchanged (re-verified).
- Commit: `4c438bd`

**4. [Scope] Task 2 push not performed**
- Per the dispatch, CI runs on `main`, so the push and `gh run list` check are the orchestrator's (see
  "Remaining for the orchestrator").

**5. [Method] Reference drawn without RenderTargetBitmap**
- RESEARCH suggested `RenderTargetBitmap`; the plan asked for the public `IDrawingFactory`/`IDrawingSession`
  path into an offscreen software target. The tool mints the factory from the registered provider with a
  Software context and presents into its own `ISoftwareRenderTarget`, inside the running headless app.

**6. [Note] Commit-protocol branch allow-list**
- The worktree branch is `phase1/01-11` (assigned by the orchestrator), not `agent-*`; commits were made on it
  as instructed.

## Issues Encountered

- The shell had no `cargo` on PATH; `~/.cargo/bin` was prepended per command.
- `baseline/` was not touched; SPIKE-REPORT and ADRs cite `baseline/BASELINE.md` / `results.json` for the
  Chefs numbers instead of copying them, as instructed.

## Known Stubs

None.

## Threat Flags

None beyond the plan's register: T-01-25 (sidecar provenance enforced by `--all`, goldens in LFS),
T-01-26 (8192 px decode guard), T-01-27 (same pinned SHAs, `contents: read`), T-01-SC (`png` exact pin;
Uno built from the pinned local source).

## Next Phase Readiness

Phase 2 starts from SPIKE-REPORT.md and ADRs 0001-0004 once the orchestrator confirms the CI run on main.

## Self-Check: PASSED

- Files: all 11 created and 5 modified files present in the worktree.
- Commits `7bbcb18`, `4c438bd`, `1dab298` are ancestors of `phase1/01-11` HEAD; 3 commits since
  `c88211c`, no deletions.

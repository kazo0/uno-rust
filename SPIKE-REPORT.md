# Phase 1 gate decision record (D-08)

Written 2026-12-15 at the end of Phase 1 (plan 01-11). One row per gating spike and tool. The
verdict column copies each spike README's `Verdict:` line verbatim (first line); the README holds the
rest of the sentence, the method and the limits. The decisions that reshape later phases have their own
ADRs in [`docs/adr/`](docs/adr/).

## Results

| Requirement | Question | Repro (command and path) | Evidence | Verdict | Fallback taken (D-06) | Toolchain |
|-------------|----------|--------------------------|----------|---------|-----------------------|-----------|
| SPIKE-01 | Can a Rust core draw everything Uno's Skia backend draws through the C API libSkiaSharp already exports (one Skia instance shared with SkiaSharp)? | `pwsh -File spikes/s01-skia-capi/run.ps1`; audit `dotnet run tools/oracles/skia-audit/audit.cs`; path [`spikes/s01-skia-capi/run.ps1`](spikes/s01-skia-capi/run.ps1) | [`spikes/s01-skia-capi/evidence/`](spikes/s01-skia-capi/evidence/) (`scene.png`, `coverage.md`, `coverage.csv`, `exports-*.txt`) | Verdict: GO. Every `IDrawingSession`/`IDrawingFactory` operation is drawn through the C API | None (GO; `skia-safe` not built) | Rust 1.100.1; libSkiaSharp 4.159.0 win-x64; bindgen 0.73.2, mono/skia `b2cfee47`; SkiaSharp IL 4.158.1 + 4.159.0 |
| SPIKE-02 | Can a Rust staticlib live inside .NET 11's browser-wasm module, in the same link as `libSkiaSharp.a`, with calls both ways, on a clean machine? | `pwsh -File spikes/s02-dotnet-wasm/run.ps1`; path [`spikes/s02-dotnet-wasm/run.ps1`](spikes/s02-dotnet-wasm/run.ps1); CI `.github/workflows/wasm-dotnet.yml` | [`spikes/s02-dotnet-wasm/evidence/run.log`](spikes/s02-dotnet-wasm/evidence/run.log); CI run 49535141925 | Verdict: PROVEN — from a clean machine with no hand-edited SDK files, a Rust staticlib | None (PROVEN; path A, so B/C not tried) | nightly-2026-11-07 + `-Zbuild-std`, `panic=abort`; .NET SDK 11.0.101, `wasm-tools`; Emscripten pack 6.0.2 (`6ea9c28c`); wasm-opt 129; `SkiaSharp.NativeAssets.WebAssembly` 4.159.0 `st,simd` |
| SPIKE-03 | Can a Rust-owned `wasm32-unknown-emscripten` module, linked by .NET's emcc with `libSkiaSharp.a`, draw a Skia frame per requestAnimationFrame in a browser? | `pwsh -File spikes/s03-rust-wasm/run.ps1`; path [`spikes/s03-rust-wasm/run.ps1`](spikes/s03-rust-wasm/run.ps1) | [`spikes/s03-rust-wasm/evidence/`](spikes/s03-rust-wasm/evidence/) (`run.log`, two screenshots) | Verdict: PROVEN — a Rust-owned `wasm32-unknown-emscripten` module built with | None | nightly-2026-11-07 + `-Zbuild-std`; Emscripten pack 6.0.2 (`6ea9c28c`); Chrome 159 headless; libSkiaSharp.a 4.159.0 `st,simd` |
| SPIKE-04 | Does a host driven only by `uno-host`'s `init`/`pump`/`next_wake`/`post` keep running through drag-resize and the Windows modal loop? | `pwsh -File spikes/s04-winit-pump/run.ps1` (interactive desktop only); path [`spikes/s04-winit-pump/run.ps1`](spikes/s04-winit-pump/run.ps1) | [`spikes/s04-winit-pump/evidence/pump.log`](spikes/s04-winit-pump/evidence/pump.log) | Verdict: PROVEN, with one documented host deviation: a Win32 thread timer | None (the `SetTimer` workaround is a host deviation, not a roadmap fallback) | Rust 1.100.1; winit 0.30.13, softbuffer 0.4.8, windows-sys 0.101.0 |
| SPIKE-05 | Do Rust shaping, line breaking and bidi match Uno's HarfBuzz + ICU across Latin, Arabic, Devanagari, Thai, CJK and emoji, and which bidi source should the port use? | `pwsh -File spikes/s05-text/run.ps1` (oracle `tools/oracles/text-oracle`); path [`spikes/s05-text/run.ps1`](spikes/s05-text/run.ps1) | [`spikes/s05-text/evidence/`](spikes/s05-text/evidence/) (`diff.md`, `oracle.json`) | Verdict: PROVEN | None (`harfbuzz-sys` and ICU4C FFI not needed) | Rust 1.100.1; harfrust 0.16.2; ICU4X 2.4.0; unicode-bidi 0.3.18; oracle HarfBuzzSharp 15.0.0.1, ICU 77.4.1 |
| SPIKE-06 | Which object-storage design survives WinUI's re-entrant property and layout callbacks with zero "already borrowed" panics? | `cargo test --manifest-path spikes/s06-reentrancy/Cargo.toml` and `cargo +nightly-2026-11-07 miri test ...`; path [`spikes/s06-reentrancy/Cargo.toml`](spikes/s06-reentrancy/Cargo.toml) | [`spikes/s06-reentrancy/evidence/torture.log`](spikes/s06-reentrancy/evidence/torture.log) | Verdict: PROVEN | None | Rust 1.100.1; nightly-2026-11-07 (Miri); slotmap 1.1.1 |
| SPIKE-07 | Can a refcount header with an external-root bit, weak slot and tracker hook break a cycle spanning the Rust refcount and the .NET GC? | `pwsh -File spikes/s07-lifetime/run.ps1` (host `tools/oracles/gc-host`); path [`spikes/s07-lifetime/run.ps1`](spikes/s07-lifetime/run.ps1) | [`spikes/s07-lifetime/evidence/gc-host.log`](spikes/s07-lifetime/evidence/gc-host.log) | Verdict: PROVEN | None | Rust 1.100.1; slotmap 1.1.1; .NET 11.0.101 / runtime 11.0.1 CoreCLR, workstation GC |
| SPIKE-08 | Can one API model produce Rust tables, a C header and stable IDs for ~20 WinUI types, with a fingerprint that changes exactly when the model does? | `cargo test --manifest-path tools/api-gen/Cargo.toml` and `cargo run --manifest-path tools/api-gen/Cargo.toml -- check`; path [`tools/api-gen/Cargo.toml`](tools/api-gen/Cargo.toml), [`spikes/s08-api-model/README.md`](spikes/s08-api-model/README.md) | [`api/model/uno-api.json`](api/model/uno-api.json), [`api/model/ids.lock`](api/model/ids.lock), [`bindings/c/uno.h`](bindings/c/uno.h), [`bindings/c/uno_generic.h`](bindings/c/uno_generic.h) | Verdict: PROVEN | None | Rust 1.100.1; cbindgen 0.29.4; serde/serde_json 1; clang (LLVM 23.1.7) |
| TOOL-04 | What do published Uno apps cost on Skia Desktop (Windows x64): publish size, first frame, frame interval? | `pwsh -File baseline/run.ps1` (analysis `baseline/analyze.cs`); path [`baseline/run.ps1`](baseline/run.ps1) | [`baseline/BASELINE.md`](baseline/BASELINE.md), [`baseline/results.json`](baseline/results.json), [`baseline/traces/`](baseline/traces/) | MEASURED (Uno only; numbers live in `baseline/BASELINE.md` and `baseline/results.json`, not here) | Gallery trimmed publish did not complete (ILLink); Gallery recorded untrimmed as a size ceiling only. Chefs re-measure on Uno.Sdk 7.0.22 stopped on the same ILLink stall; Chefs stays at `d3591606` (Uno.Sdk 6.6.42); see [ADR 0001 addendum](docs/adr/0001-skia-binding.md). Gap-closure re-attempt (01-15): Gallery trimmed stalled again on a second machine with ILLink 10.0.16, 11.0.1 and 10.0.11 and with Uno.Sdk 7.1.0-dev.74, in ILLink's `TypeMapInfo` default-interface mapping ([dotnet/runtime #136766](https://github.com/dotnet/runtime/issues/136766)); **owner accepted override (option 1, 2026-12-16)**: Chefs on Uno 6.6 (`d3591606`) is the trimmed baseline; Gallery stays an untrimmed ceiling only ([`baseline/BASELINE.md`](baseline/BASELINE.md), "Owner escalation") | .NET SDK 11.0.101; dotnet-trace 10.0.750501; TraceEvent 4.0.2; app SHAs and Uno.Sdk per row in `results.json` |
| TOOL-05 | Does a size budget hold a minimal Rust app in CI and fail on growth? | `cargo xtask size` (and `--features size-canary`, which must exit 1); path [`tools/xtask/src/main.rs`](tools/xtask/src/main.rs) | [`size-budget.toml`](size-budget.toml) (measured bytes and CI run 49466537777 in its comments); `.github/workflows/ci.yml` job `size` | DELIVERED: budget passes and the canary fails, on windows-latest and ubuntu-latest | None | Rust 1.100.1, `--profile dist` (`opt-level="z"`, fat LTO, `panic=abort`, strip) |
| TOOL-06 | Does a headless harness compare a candidate render with Uno-made references, with host, DPI, theme and fonts recorded, and report a diff image? | `cargo xtask image-diff --all [--measure]`; reference capture `dotnet run --project tools/oracles/uno-capture -c Release -- --repo .`; paths [`tools/xtask/src/image_diff.rs`](tools/xtask/src/image_diff.rs), [`tools/oracles/uno-capture/Program.cs`](tools/oracles/uno-capture/Program.cs) | [`tests/golden/s01-scene.png`](tests/golden/s01-scene.png), [`tests/golden/s01-scene.json`](tests/golden/s01-scene.json), [`image-diff-policy.toml`](image-diff-policy.toml); `.github/workflows/ci.yml` job `image-diff` | DELIVERED: s01 scene RESULT=PASS, 0 / 1,032,192 px differing at T=4, F=0.0001 (local); CI gate on windows-latest | None | Rust 1.100.1; png 0.18.1; Uno `2644c82a6f` built locally (net10.0, Release), SkiaSharp 4.158.1 (Uno's pin) for the reference |

Notes on rows:

- SPIKE-03's `RUST_EH_COUNT=0` line was produced by a scanner that could not have counted anything
  (its README records the correction). SPIKE-02 measured 0 EH instructions with a fixed scanner and a
  positive control for the same nightly/`-Zbuild-std` recipe, which is the evidence relied on here.
- SPIKE-04 is an interactive test (it moves the real cursor) and is never run in CI.
- TOOL-04 method: two publish configurations (default trimmed Release, and aggressive: trimmed,
  single-file, ReadyToRun off; D-10), five warm runs each, startup and frame-interval traces from
  `dotnet-trace` / EventPipe (D-17), Skia Desktop on Windows x64 only (D-09; the WASM baseline moves to
  Phase 10). Chefs was measured at `d3591606` (Uno.Sdk 6.6.42, upstream HEAD on 2026-12-15). A re-measure
  at uno.chefs PR [#1781](https://github.com/unoplatform/uno.chefs/pull/1781) head `ff4a2a0f` (Uno.Sdk
  7.0.22) was started on 2026-12-15 and stopped because its trimmed publish stalled in ILLink 10.0.16 the
  same way Gallery's did (still in "Optimizing assemblies for size" after about 1 h, about 8 GB and
  growing); the committed Chefs rows are the `d3591606` numbers. Read the rows from the files, which are
  the only source for the numbers.

## Toolchain pins chosen from results

| Pin | Value | Justified by |
|-----|-------|--------------|
| Rust stable | `1.100.1` (`rust-toolchain.toml`) | Every native spike, TOOL-05 and TOOL-06 build and pass on it |
| Rust nightly | `nightly-2026-11-07` (`rustc 1.101.0-nightly c980177d8`), with `rust-src` | SPIKE-02 and SPIKE-03: `-Zbuild-std=std,panic_abort` is the only way to a Rust half with zero EH instructions; SPIKE-06: Miri |
| Emscripten | .NET's own pack `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk` 11.0.0, `emscripten-revision.txt` `6ea9c28c38cdd40c1032fa04400c9d16230ee180`, clang 23.1.0, wasm-opt 129; flags `-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0` | SPIKE-02 (.NET-hosted, clean CI machine) and SPIKE-03 (Rust-owned) both link with it; `dotnet/runtime` #132858 does not reproduce on this band |
| SkiaSharp / libSkiaSharp | `4.159.0` for the Rust side (desktop `NativeAssets.Win32`, browser `NativeAssets.WebAssembly` `6.0.2/st,simd`); Uno's pin `4.158.1` stays the reference renderer | SPIKE-01: 4.158.1 → 4.159.0 adds 35 exports (mesh only) and removes none, so the bump changes nothing Uno's paint reaches; TOOL-06: 4.158.1 reference vs 4.159.0 candidate differ by at most 2/255 per channel |
| .NET SDK | `11.0.101` (`global.json`) | SPIKE-02, SPIKE-07, TOOL-04, TOOL-06 oracles |

## Dependencies for owner approval

Everything below was actually used in Phase 1. Exact pins are in each crate's `Cargo.toml` / `Cargo.lock`.

**STACK-approved (D-13):**

| Dependency | Version | Used by |
|------------|---------|---------|
| `libloading` | 0.9.1 | `crates/uno-skia-sys` (dynamic `sk_*` resolution) |
| `bindgen` | 0.73.2 | `tools/skia-bindgen` (build-time only; output checked in) |
| `harfrust` | 0.16.2 | SPIKE-01 glyph run, SPIKE-05 shaper |
| `icu_segmenter`, `icu_properties` (`unicode_bidi` feature), `icu_locale` | 2.4.0 | SPIKE-05 |
| `unicode-bidi` | 0.3.18 | SPIKE-05 (the LOW-confidence STACK entry; now backed by measurement, ADR 0004) |
| `winit` | 0.30.13 | SPIKE-04 |
| `softbuffer` | 0.4.8 | SPIKE-04 |
| `slotmap` | 1.1.1 | SPIKE-06, SPIKE-07 |
| `cbindgen` (tool) | 0.29.4 | SPIKE-08 generic header |
| NuGet `SkiaSharp.NativeAssets.Win32` / `.WebAssembly` | 4.159.0 | SPIKE-01, SPIKE-02, SPIKE-03 (downloaded and `dotnet nuget verify`'d by the scripts) |
| NuGet `HarfBuzzSharp` (+ `NativeAssets.Win32`), `Uno.icu-win` | 15.0.0.1, 77.4.1 | SPIKE-05 oracle (Uno's own pins) |

**Discretionary (D-15), with reason:**

| Dependency | Version | Used by | Reason |
|------------|---------|---------|--------|
| `png` | 0.18.1 | `tools/xtask` (TOOL-06) | Decode/encode for the image diff; avoids the whole `image` crate. Pulls `crc32fast`, `fdeflate`, `flate2`, `miniz_oxide`, `adler2`, `simd-adler32`, `bitflags` transitively. Tool only |
| `serde` + `serde_json` | 1 | `tools/api-gen` (SPIKE-08), SPIKE-05 harness (oracle JSON) | Model and oracle JSON I/O. Tools and tests only, never in core crates |
| NuGet `SkiaSharp`, `SkiaSharp.Skottie`, `SkiaSharp.SceneGraph` (IL only) | 4.158.1, 4.159.0 | `tools/oracles/skia-audit` | Audit inputs for SPIKE-01's call walk; nothing ships |
| NuGet `Microsoft.Diagnostics.Tracing.TraceEvent` | 4.0.2 | `baseline/analyze.cs` | Reads the EventPipe traces for TOOL-04 |
| `dotnet-trace` (global tool) | 10.0.750501 | TOOL-04 | EventPipe capture (D-17) |
| Uno at `2644c82a6f` (local project references) | — | `tools/oracles/uno-capture` | The TOOL-06 reference renderer must be Uno itself (D-11); the pinned commit has no published packages, so the tool builds against the local checkout and swaps in the Generic runtime assemblies |

**"What NOT to use" overrides (D-14):** none. No `wasm-bindgen`, `tokio`, `rustybuzz`, `font-kit`,
`ttf-parser`, second Skia, `skia-safe` `textlayout`, `wasm32-unknown-unknown` or `panic=unwind` across the
ABI was used. SPIKE-04's host does not use `pump_app_events` / `run_app_on_demand`.

## C# in Phase 1

C# appears only in tools, oracles and test hosts; none of it ships and none of it is a core dependency:
`tools/oracles/skia-audit` (SPIKE-01 IL audit), `tools/oracles/text-oracle` (SPIKE-05 HarfBuzz/ICU oracle),
`tools/oracles/gc-host` (SPIKE-07 GC side), `tools/oracles/uno-capture` (TOOL-06 references),
`spikes/s02-dotnet-wasm/host` (SPIKE-02 browser host) and `baseline/analyze.cs` (TOOL-04). The C# projection
is milestone two.

## FerroUI: take / do not take (D-18)

- **Take:** the method (one upstream file to one Rust file, ported tests as the progress number), the
  shape of an API model that generates bindings and checks drift in CI, the C ABI design (generic,
  ID-addressed, small and fixed), and its WinUI-porting docs as reading.
- **Do not take:** its code, its object model (Avalonia's, with WinUI beside it: selectors/`ControlTheme`
  for styles, `Visibility` as `bool`, panels without border/padding), its ID scheme and its fingerprint.
  SPIKE-08 built this project's own model, IDs (`api/model/ids.lock`, append-only) and fingerprint from
  WinUI 3 sources.

## Source-of-truth precedence

1. WinUI 3 C++ at the pinned SHA (`microsoft-ui-xaml` `winui3/release/1.6-stable` `14364e6c`) wins.
2. Uno's C# (here `X:\src\uno` at `2644c82a6f`) covers edge cases and anything the C++ delegates to code
   that is not public; Uno's pixels are the image-diff reference (D-11).
3. FerroUI is method only, never behaviour.
4. Every deliberate deviation is logged with citations (WinUI file:line, Uno file:line, reason), per
   PITFALLS Pitfall 13.

## Fidelity findings

From the TOOL-06 image diff (Uno headless reference vs the Rust C-API scene):

| Finding | Kind | Detail |
|---------|------|--------|
| Cell 46 excluded | exclude | C-API-only probe (contrast in current SkSL); Uno's session cannot produce it, so the sidecar excludes device rect `[640, 640, 768, 768]`. Not a C-API gap |
| Cells 1-45 within 2/255 | match | Max per-channel delta 2 over 1,032,192 compared pixels (3,582 px at 1, 2 px at 2): antialiasing noise between SkiaSharp 4.158.1 and the libSkiaSharp 4.159.0 C API |
| Cell 30 nine-patch filter | settled | SPIKE-01 assumed `SKFilterMode.Nearest` for `DrawImageNinePatch`; the pixel match confirms it |
| Cell 31 backdrop blur | settled | Uno's public seam (`CreateEffectFilter(BlurEffectNode)`, crop to the bars square) gives the same pixels as SCENE.md's uncropped `CreateBlur(3, 3)` |
| Cell 39 (Uno bug, not a gap) | carried from SPIKE-01 | Uno's pre-m88 SkSL (Contrast, LinearTransfer, GammaTransfer, CrossFade) fails to compile on Skia m158/m159; `CreateEffectFilter` returns null and both renders paint only the bars |
| Cells 11, 40, 30 | Uno-as-written | Drop shadow filter yields only the shadow; nine-slice `centerHollow` clips in canvas space. Reproduced as written; Phase 3 decides whether WinUI agrees |

Text residuals classified `bug` (SPIKE-05): **none**. All residuals are `version` (ICU4X Unicode 18 vs
ICU 77's Unicode 16: 90 line-break, 1 grapheme, 1 bidi line) or `tailoring` (31 bidi lines, ICU's level
convention for explicit controls).

## What this reshapes (ROADMAP cross-cutting gates)

- **Skia binding** ([ADR 0001](docs/adr/0001-skia-binding.md)): SPIKE-01 is GO, so the libSkiaSharp C API
  via `uno-skia-sys` stays; the `skia-safe` swap does not happen.
- **WASM scope** ([ADR 0002](docs/adr/0002-wasm-scope.md)): SPIKE-02 is PROVEN, so the "milestone-one WASM
  is Rust-only" fallback is not forced; Phase 10 builds the Rust-owned host on SPIKE-03's recipe, and the
  .NET-hosted path is open for milestone two (Mono runtime).
- **Object storage** ([ADR 0003](docs/adr/0003-object-storage.md)): SPIKE-06 + SPIKE-07 pick the intrusive
  refcount design with a generational handle table at the ABI seam; Phase 2 builds on it.
- **Bidi source** ([ADR 0004](docs/adr/0004-bidi-source.md)): SPIKE-05 picks `unicode-bidi` with ICU4X
  property data; no ICU4C FFI.

## Spike crates

No spike crate is deleted at the gate (D-03). `spikes/s01-skia-capi` through `spikes/s08-api-model` all stay;
Phase 2 prunes what nothing references.

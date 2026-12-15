# ADR 0002: WebAssembly scope and exception-handling path

## Status

Accepted, 2026-12-15 (Phase 1 gate, plan 01-11). Evidence: SPIKE-02 (PROVEN) and SPIKE-03 (PROVEN).

## Context

Linking Rust into .NET's Emscripten-based browser runtime had never been done (PROJECT.md calls it the
riskiest single assumption). .NET 11 links with the exnref encoding (`-fwasm-exceptions
-sWASM_LEGACY_EXCEPTIONS=0`), and `libSkiaSharp.a` 6.0.2 contains `try_table`/`throw_ref`, while the Rust
standard library shipped by rustup carries legacy-EH `panic=unwind` code. ROADMAP's fallback for a SPIKE-02
failure was to make milestone-one WASM Rust-only (D-06). Phase 10 plans a Rust-owned browser host either way;
the question is whether the .NET-hosted path is also open, and which EH path both use.

## Decision

1. **Milestone one:** Phase 10 builds the **Rust-owned** browser host (`wasm32-unknown-emscripten`) on
   SPIKE-03's recipe. This is the planned scope, not a fallback: SPIKE-02 passed, so nothing is cut.
2. **EH path A for every Rust WASM build:** nightly `nightly-2026-11-07` with
   `-Zbuild-std=std,panic_abort` and `-Cpanic=abort`, giving a Rust half with zero EH instructions; link with
   .NET's own Emscripten pack (`Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk` 11.0.0, revision `6ea9c28c`) and
   `-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0`. Paths B (legacy-EH Rust objects) and C
   (`-wasm-use-legacy-eh=false`) are not used.
3. **Milestone two:** the .NET-hosted path is open: a Rust staticlib links into a net11.0 browser-wasm app
   through `NativeFileReference`, in the same link as `libSkiaSharp.a` 4.159.0, on the **Mono** runtime.

## Consequences

- The browser floor is .NET 11's exnref floor (Chrome/Edge 137+, Firefox 131+, Safari 18.4+); the Rust half
  adds no EH constraint of its own.
- A pinned nightly is part of the WASM toolchain until `-Zbuild-std` or a `panic=abort` std ships on stable.
- Panics abort the module (visible message on stderr, `runMain` rejects); nothing unwinds across `extern "C"`.

Open browser risks, carried to Phase 10 and milestone two:

- Only Chromium (Chrome 158/159 headless) was exercised; Firefox and WebKit are untested. Add a Playwright
  run on ubuntu CI in Phase 10.
- Single-threaded only (`st` Skia variant); the `mt` variant and `WasmEnableThreads` are untested.
- SPIKE-03 drew a raster frame (`putImageData`); the WebGL2 Ganesh path (`gr_glinterface_*`,
  `GL.registerContext`) is unproven.
- `-sSUPPORT_LONGJMP=wasm` was not needed because no image was decoded; re-add it before Skia's PNG/JPEG
  decoders run in the module.
- .NET AOT (`RunAOTCompilation`) was not exercised.
- **CoreCLR browser-wasm fails to link** with SkiaSharp 4.159.0 (`emwgpuDelete` undefined): SkiaSharp adds
  its emdawnwebgpu JS libraries before a Mono-only target. A SkiaSharp packaging gap, not a Rust one; it
  matters only if milestone two moves to CoreCLR in the browser.
- The final module sizes measured so far (3.6 MB .NET-hosted, 2.1 MB Rust-owned) include only the Skia
  objects the probes reach; a real paint path pulls in much more of the archive.

## Evidence

- [`spikes/s02-dotnet-wasm/README.md`](../../spikes/s02-dotnet-wasm/README.md),
  [`spikes/s02-dotnet-wasm/evidence/run.log`](../../spikes/s02-dotnet-wasm/evidence/run.log); clean-machine CI
  run 49535141925 (`.github/workflows/wasm-dotnet.yml`, ubuntu-latest, success).
- [`spikes/s03-rust-wasm/README.md`](../../spikes/s03-rust-wasm/README.md),
  [`spikes/s03-rust-wasm/evidence/`](../../spikes/s03-rust-wasm/evidence/) (120/120 distinct frames, screenshots).
  Its `RUST_EH_COUNT=0` line came from a scanner that did not count; SPIKE-02's fixed scanner (with a
  positive control) measured 0 for the same recipe.
- [`TOOLCHAIN.md`](../../TOOLCHAIN.md) (nightly date, Emscripten pack).
- [`SPIKE-REPORT.md`](../../SPIKE-REPORT.md), rows SPIKE-02 and SPIKE-03.

# SPIKE-02: Rust staticlib inside a .NET 11 browser-wasm app

**Question:** Can a Rust staticlib live inside .NET 11's browser-wasm module, in the same link as
`libSkiaSharp.a` 4.159.0, with calls crossing in both directions, built on a clean machine with no
hand-edited SDK files?

## Commands

```powershell
pwsh -File spikes/s02-dotnet-wasm/run.ps1
```

`run.ps1` (Windows and Linux):

1. `cargo build --release` in this directory: `rust-toolchain.toml` pins `nightly-2026-11-07`,
   `.cargo/config.toml` sets `-Zbuild-std=std,panic_abort`, `-Cpanic=abort`, target
   `wasm32-unknown-emscripten`. Output: `target/wasm32-unknown-emscripten/release/libuno_spike.a`.
   A staticlib needs no linker, so cargo never calls emcc.
2. `dotnet publish host -c Release` (clean `host/obj`, so the native relink always runs). `host/Host.csproj`
   is a plain `Microsoft.NET.Sdk.WebAssembly` `net11.0` app with `WasmBuildNative=true`,
   `NativeFileReference Include=".../libuno_spike.a"` and `PackageReference SkiaSharp.NativeAssets.WebAssembly 4.159.0`
   (whose `buildTransitive` targets add the `6.0.2/st,simd/libSkiaSharp.a` archive to the same link).
3. Records the relink facts (wasm-opt version and invocations, link line), and EH instruction counts for
   the staticlib and the final `dotnet.native.wasm` with the pack's `llvm-objdump -d`.
4. `serve.mjs` serves the published `wwwroot` on 127.0.0.1 and drives headless Chrome over the DevTools
   protocol: the normal page, then `?panic=1`.
5. Repeats the publish with `-p:UseMonoRuntime=false` (CoreCLR), recorded but not blocking.

Output: `evidence/run.log`. The CI job `.github/workflows/wasm-dotnet.yml` runs the same script on a
fresh `ubuntu-latest` runner that installs only the SDK from `global.json`, the `wasm-tools` workload and
the pinned nightly through rustup.

## Versions (local run, 2026-12-15, Windows 11)

| Tool | Version |
|------|---------|
| .NET SDK | 11.0.101 (`global.json`) |
| Workload | `wasm-tools` 11.0.100/11.0.100 |
| Runtime pack | `Microsoft.NETCore.App.Runtime.Mono.browser-wasm` 11.0.0 |
| Emscripten pack | `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64` 11.0.0; `emscripten-version.txt` = `"6.0.3"`; `emscripten-revision.txt` = `6ea9c28c38cdd40c1032fa04400c9d16230ee180` |
| clang (pack) | 23.1.0 (dotnet-llvm-project `ba8b85b327886a45b1574ba7b3a1cf8bd133a087`) |
| wasm-opt (pack) | `wasm-opt version 129` |
| Rust | `nightly-2026-11-07` = `rustc 1.101.0-nightly (c980177d8 2026-11-06)`, `rust-src`, `-Zbuild-std=std,panic_abort` |
| Skia | `SkiaSharp.NativeAssets.WebAssembly` 4.159.0, `libSkiaSharp.a/6.0.2/st,simd` |
| Chrome | 159.0.8154.59 (`--headless=new`, CDP) |
| Node | 24.4.1 (serve.mjs) |

## Path taken: A

Path A (nightly `-Zbuild-std` + `panic=abort`, no EH in the Rust half) linked on the first attempt.
Paths B (stable std, `panic=unwind`, legacy EH objects) and C (`-wasm-use-legacy-eh=false`) were not needed
and were not tried.

## Results (Mono, the default runtime)

From `evidence/run.log`:

```
ADD=5                       C# -> Rust: [DllImport("libuno_spike")] uno_spike_add(2, 3)
INIT=0  CALLBACK=OK         Rust -> C#: uno_spike_call_host(21) calls the HostVTable function pointer,
                            a delegate* unmanaged to an [UnmanagedCallersOnly] method, which returns 42
ALLOC_SUM=2016 FREE=0       a 64-byte Rust allocation is written and read by C#, then freed by Rust
ALLOC_LIVE=0                Rust's live-allocation table is empty after the free
DOUBLE_FREE=-1              a second free of the same pointer is rejected, not freed (T-01-08)
SKIA=1                      Rust calls sk_surface_new_raster / sk_surface_get_canvas / sk_canvas_clear /
                            sk_surface_unref, resolved from libSkiaSharp.a in the same module
PANIC_TRAPPED=[runMain] ExitStatus {"name":"ExitStatus","message":"undefined","status":1,"silent":true}
  stderr: UNO_PANIC: panicked at src\lib.rs:124:5: uno_spike_panic called on purpose
```

The panic: the crate is `panic=abort`, so nothing unwinds across `extern "C"`. The hook installed by
`uno_spike_init` prints the message on stderr (emscripten routes it to `console.error`), then `abort()`
ends the .NET runtime and `runMain()` rejects with `ExitStatus` status 1. `PANIC_RETURNED` and `DONE`
never print on the panic page.

C#-to-JS reporting uses `[JSImport("dom.setResult", "main.js")]` with `setModuleImports` in `main.js`.

## Relink and wasm-opt (dotnet/runtime #132858)

The native relink (`_BrowserWasmLinkDotNet`) ran with `emcc -O2 -fwasm-exceptions -s WASM_LEGACY_EXCEPTIONS=0`.
wasm-opt ran twice: once inside emcc's post-link (`wasm-opt --strip-target-features --post-emscripten -O2 ...
--enable-bulk-memory-opt ...`), and once in the SDK's `_RunWasmOptPostLink`. Both exited 0
(publish exit 0). The pack's Binaryen is 129, which accepts `--enable-bulk-memory-opt`, so #132858
(Binaryen 117 rejecting that flag) does not reproduce on the 11.0.0 packs. No wasm-opt swap or SDK edit.

## EH

| Object | try_table | throw_ref | try | catch | catch_all | delegate | rethrow | throw | control: call |
|--------|-----------|-----------|-----|-------|-----------|----------|---------|-------|---------------|
| `libuno_spike.a` (Rust + build-std std) | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 7649 |
| final `dotnet.native.wasm` (3,588,093 bytes) | 205 | 165 | 0 | 0 | 0 | 0 | 0 | 1 | 48510 |

The Rust half has no EH instructions, and the final module is exnref-only (no legacy `try`/`delegate`/`rethrow`),
so the EH-encoding question does not arise on path A. The browser floor is the exnref floor .NET 11 already
imposes (Chrome/Edge 137+, Firefox 131+, Safari 18.4+).

The `call` column is the scanner's control: `llvm-objdump` prints `<addr>: <bytes>\t<mnemonic>`, and the
script fails if it finds no `call` at all, so a format change cannot produce a false zero. SPIKE-03's
`run.ps1` matched mnemonics after a `|`, which this objdump never prints, and had no control, so its
`RUST_EH_COUNT=0` was not a measurement. This spike measures 0 for the same nightly/build-std recipe,
which supports SPIKE-03's claim independently.

Note: the final module is 3.6 MB because wasm-ld drops every Skia object the Rust probe does not reach;
a real paint path will pull in much more of the ~19 MB archive.

## CoreCLR (`-p:UseMonoRuntime=false`)

The CoreCLR publish fails at link, and not because of Rust:

```
wasm-ld : error : ...\libSkiaSharp.a\6.0.2\st,simd\libSkiaSharp.a(libemdawnwebgpu.webgpu.o): undefined symbol: emwgpuDelete
BrowserWasmApp.CoreCLR.targets(852,5): error MSB3073: The command "...emcc" ... exited with code 1.
```

Cause: SkiaSharp 4.159.0's `_SkiaSharpAddEmdawnwebgpuJsLibraries` adds the emdawnwebgpu `--js-library` files
`BeforeTargets="_BrowserWasmWriteRspForLinking"`, a target that exists only in the Mono
`BrowserWasmApp.targets` (`BrowserWasmApp.CoreCLR.targets` has no such target). On CoreCLR the JS libraries
never reach the link and `emwgpuDelete` (defined in `library_webgpu.js`) stays undefined. This is a
SkiaSharp-packaging gap for CoreCLR browser-wasm; it does not bear on the Rust staticlib question and is
not blocking for this spike. Carry it to ADR 0002 as a milestone-two risk if CoreCLR becomes the browser runtime.

## Clean machine (CI)

Run: <https://github.com/kazo0/uno-rust/actions/runs/49535141925> (`wasm-dotnet` / `s02`,
`ubuntu-latest`, 2026-12-15) — **success**, first attempt. The runner installed only the SDK from
`global.json` (11.0.101), the `wasm-tools` workload and the pinned nightly via `rustup toolchain
install`; nothing else, and no SDK file was edited.

From the job log:

- `rustc: rustc 1.101.0-nightly (c980177d8 2026-11-06)`, `dotnet: 11.0.101`,
  `workload: wasm-tools 11.0.101/11.0.100`, `node: v24.22.3`, `CHROME=Chrome/158.0.8127.88`
  (headless, `--no-sandbox`, driven over CDP).
- Emscripten pack: `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64`, same revision
  `6ea9c28c38cdd40c1032fa04400c9d16230ee180`; clang 23.1.0 (dotnet-llvm-project
  `3330cfa1dac6a75eea3a98170574fde003a95bcf`); wasm-opt 129. Note: the workload installed the
  WebAssembly SDK pack **11.0.1** on the runner (the local machine has 11.0.0) — same behaviour.
- `RUST_EH_COUNT=0` (control call=7622); final module `try_table=205 throw_ref=165`, legacy 0.
- All markers: `ADD=5 INIT=0 CALLBACK=OK ALLOC_SUM=2016 FREE=0 ALLOC_LIVE=0 DOUBLE_FREE=-1 SKIA=1 DONE`,
  and `PANIC_TRAPPED` on the `?panic=1` page.
- `dotnet/runtime #132858`: wasm-opt 129 accepted `--enable-bulk-memory-opt`, relink exit 0.
- CoreCLR publish failed exactly as locally (same `emwgpuDelete` undefined symbol), recorded,
  not blocking.

`evidence/run.log` (the local Windows run) and the publish logs are attached to the CI run as the
`s02-evidence` artifact.

## Verdict

Verdict: PROVEN — from a clean machine with no hand-edited SDK files, a Rust staticlib
(`libuno_spike.a`, nightly `-Zbuild-std` + `panic=abort`, zero EH instructions) links into a
net11.0 browser-wasm app through `NativeFileReference`, in the same emcc link as
`libSkiaSharp.a` 4.159.0 (`6.0.2/st,simd`), with calls crossing in both directions
(C# `[DllImport]` in, `HostVTable` function pointer out), an allocation crossing to C# and freed by
Rust, a Rust call into `sk_*` from the same module, and a Rust panic trapping the module with a
visible message. wasm-opt 129 handles the relink (`#132858` moot on this band). Milestone two can
host the Rust core inside a .NET WASM app on the Mono runtime.

## Open risks

- Only Chromium is exercised (Chrome 159 headless). Path A means no EH in Rust, so the only browser
  constraint is .NET 11's own exnref floor; Firefox/WebKit are not run here.
- Single-threaded only (`st` Skia variant, no `WasmEnableThreads`).
- AOT (`RunAOTCompilation`) is not exercised; the interpreter is the default.

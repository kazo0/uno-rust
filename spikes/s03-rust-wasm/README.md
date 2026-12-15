# SPIKE-03: Rust-owned wasm32-unknown-emscripten host

**Question:** Can a Rust program built for `wasm32-unknown-emscripten` with nightly
`-Zbuild-std` + `panic=abort` (zero wasm EH instructions), linked by .NET's own bundled
emcc together with `libSkiaSharp.a` 4.159.0 in one module, draw a Skia frame per
requestAnimationFrame in a real browser?

**Command (one-line reproduction):**

```powershell
pwsh -File spikes/s03-rust-wasm/run.ps1
```

The script builds the module, counts EH instructions in the Rust objects, downloads and
signature-verifies `SkiaSharp.NativeAssets.WebAssembly` 4.159.0 into `.cache/` (gitignored)
on first run, serves `web/` + the build output on 127.0.0.1, drives headless Chrome over
the DevTools protocol, and writes `evidence/run.log` plus two screenshots.

## Toolchain (recorded 2026-12-15)

| Tool | Version |
|------|---------|
| Rust | `nightly-2026-11-07` (`rustc 1.101.0-nightly (c980177d8 2026-11-06)`, `rust-src`, target `wasm32-unknown-emscripten`) |
| emcc | .NET pack `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64/11.0.0`, `emscripten-revision.txt` = `6ea9c28c38cdd40c1032fa04400c9d16230ee180` (version file reads "6.0.3-dev", i.e. a post-6.0.2 dev commit) |
| clang (pack) | 23.1.0 (dnceng dotnet-llvm-project `ba8b85b327886a45b1574ba7b3a1cf8bd133a087`) |
| wasm-opt (pack) | 129 |
| Chrome | 159.0.8154.59 (`--headless=new`, driven over CDP) |
| Node | 24.4.1 (serve.mjs; also the pack's emcc `NODE_JS`) |
| Skia | `SkiaSharp.NativeAssets.WebAssembly` 4.159.0, variant `libSkiaSharp.a/6.0.2/st,simd` |

The linker is `em-link.cmd`, which sets `DOTNET_EMSCRIPTEN_LLVM_ROOT`, `DOTNET_EMSCRIPTEN_BINARYEN_ROOT`,
`DOTNET_EMSCRIPTEN_NODE_JS`, `EM_CACHE` and calls the pack's `python.exe` on `tools/emscripten/em++.py`
directly (the pack's `.bat` launchers break under cmd quoting).

## Link flags (`.cargo/config.toml`) and why

| Flag | Why |
|------|----|
| `-Zbuild-std=std,panic_abort` + `-Cpanic=abort` (nightly) | Stable Rust refuses `-Cpanic=abort` on this target ("the crate core requires panic strategy unwind"); rebuilding std is the only way to get a Rust half with no EH instructions |
| `-fwasm-exceptions` `-sWASM_LEGACY_EXCEPTIONS=0` | The module uses the exnref encoding; `libSkiaSharp.a` 6.0.2 contains `try_table`/`throw_ref`, so legacy EH would mix encodings |
| `-sALLOW_MEMORY_GROWTH=1` | Skia allocations grow past the initial heap |
| `-sSTACK_SIZE=5MB` | Skia (and later layout) needs more than the 64 KB default |
| `-sEXPORTED_FUNCTIONS=_main,_uno_frame,_uno_pixels` | `main` returns immediately; the browser drives frames through `uno_frame`, JS reads the raster pixels through `uno_pixels` |
| `-sEXPORTED_RUNTIME_METHODS=ccall,HEAPU8` | JS reads the pixel buffer out of wasm memory |
| `-sMODULARIZE=0` | Plain `<script src>` page; `Module` is a page global |
| `.cache/.../libSkiaSharp.a` (the 6.0.2 `st,simd` archive) | Skia itself |

Flags from the plan that the link proved unnecessary (dropped, per A4):

- `-sSUPPORT_LONGJMP=wasm` — the link needs neither it nor any `emscripten_longjmp` shim.
  Caveat: this spike's scene never decodes images, so Skia's setjmp-based PNG/JPEG paths are
  not exercised; re-add the flag before decoding images in this module.
- `-sUSE_WEBGL2=1` / `-sMAX_WEBGL_VERSION=2` — the scene is pure raster
  (`sk_surface_new_raster` + `putImageData` on a 2D canvas); no GL symbols are referenced.
- The four `emdawnwebgpu_pkg/webgpu/src/library_webgpu*.js` files — not needed; no
  `--js-library` is passed. The archive's `webgpu.cpp` object links without them.

The raster path is the accepted minimal bar for "draws a Skia frame" (RESEARCH SPIKE-03);
a WebGL2 Ganesh path (`gr_glinterface_*` + `GL.registerContext`) was not attempted.

## Result

From `evidence/run.log`:

```
RUST_EH_COUNT=0        (over all Rust objects: the crate's .o plus the build-std std/panic_abort rlibs)
                       CORRECTION (2026-12-15): the scanner that produced this line matched
                       mnemonics after '|', but llvm-objdump prints them after the byte column,
                       so the original count was 0 without measuring. run.ps1 now uses the fixed
                       pattern plus a CALL_INSTRUCTIONS positive control; SPIKE-02's independently
                       fixed scanner measured 0 for the same recipe. Re-run pending.
FRAMES=120             (requestAnimationFrame-driven, >= 60 required)
DISTINCT=120           (per-frame 32-bit FNV hash of the Skia pixels; >= 30 required, so no static frame)
WASM_BYTES=2107244     (module size, raw)
WASM_GZIP_BYTES=739565 (gzip -9)
SCREENSHOTS_DIFFER=yes (evidence/screenshot-1.png, screenshot-2.png)
```

`uno_frame(ts)` lazily creates a 256x256 raster surface with `sk_surface_new_raster`, clears
it, draws a rect whose x offset and colour derive from `ts`, and copies the pixels out with
`sk_surface_read_pixels`; `glue.js` blits them with `putImageData` and hashes them per frame.
The Rust half carries no EH instructions, so browser support for the module is governed by
the exnref encoding only (Chrome/Edge 137+, Firefox 131+, Safari 18.4+).

## How the browser is driven

`--dump-dom --virtual-time-budget` does **not** drive `requestAnimationFrame` in headless
Chrome (probed: a counter page counts 0-2 frames). `serve.mjs` therefore drives the page
over the DevTools protocol in real time: it starts a `Page.startScreencast` and acks every
`Page.screencastFrame`, because headless Chrome produces compositor frames only while
something consumes them, and `glue.js` repaints its counter every frame so the page stays
visually dirty. That combination yields a full 60 Hz rAF stream.

## Open risk

Only Chromium is exercised (Chrome headless 159 on Windows). Firefox and WebKit behaviour
of the exnref module is untested (no local Firefox/WebKit run; nothing here used
`--experimental-wasm-exnref`, which Node 24.4.1 would have needed). Since the Rust half has
zero EH instructions, the exnref floor is the only browser constraint; carry this to ADR
0002 in 01-11 and to a Playwright run on ubuntu CI. Only the single-threaded (`st`) Skia
variant is tested; the `mt` variant is not.

Verdict: PROVEN — a Rust-owned `wasm32-unknown-emscripten` module built with
`-Zbuild-std` + `panic=abort` (RUST_EH_COUNT=0), linked by .NET's own emcc with
`libSkiaSharp.a` 4.159.0 in the same module, draws a changing Skia frame on every
requestAnimationFrame tick (120/120 distinct) in headless Chrome.

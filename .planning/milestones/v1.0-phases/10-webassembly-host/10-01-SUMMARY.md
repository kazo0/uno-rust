---
phase: 10-webassembly-host
plan: 01
status: complete
subsystem: wasm-host
tags: [emscripten, skia, static-link, browser, cdp, wasm]
requires:
  - phase: 10-webassembly-host
    provides: 10-08 shared SkiaDispatch adapter and Desktop capture controls
provides:
  - uno-gfx-skia target split (static-link on Emscripten, dynamic elsewhere)
  - tools/wasm/build.ps1 Pins, Adapter, Release, Diagnostic and Digest modes
  - crates/uno-host-wasm (BrowserHost + frozen browser export contract v1) and the adapter_smoke Node binary
  - catalog Emscripten entry, apps/catalog/web/index.html host slots and tools/wasm/test.mjs (link scenario)
affects: [10-02, 10-03, 10-04, 10-05, 10-06, 10-07]
tech-stack:
  added: []
  patterns: [target-selected link feature, signal bits instead of JS imports, generated Python linker launcher with link-arg log, build-id paired package manifest]
key-files:
  created:
    - crates/uno-host-wasm/Cargo.toml
    - crates/uno-host-wasm/src/lib.rs
    - crates/uno-host-wasm/src/bin/adapter_smoke.rs
    - tools/wasm/build.ps1
    - tools/wasm/test.mjs
    - apps/catalog/web/index.html
  modified:
    - crates/uno-gfx-skia/Cargo.toml
    - crates/uno-gfx-skia/src/skia_handles.rs
    - apps/catalog/Cargo.toml
    - apps/catalog/src/main.rs
    - Cargo.lock
    - TOOLCHAIN.md
key-decisions:
  - Dispatcher wake/request_frame only set signal bits; the page reads uno_signals() after every call into the module, so the Rust module links no JS import (sound because the build is single-threaded).
  - Link flags live in a generated per-mode launcher (target/wasm/<mode>/link), not in RUSTFLAGS; RUSTFLAGS stay exactly -Cpanic=abort.
  - Packages are paired to their build by UNO_WASM_BUILD_ID (printed by the binary, recorded in manifest.json) and to the tree by a source digest that includes working edits.
  - Rust crates use target-specific dependencies only; uno-capi's normal Emscripten graph contains no uno-skia-sys at all.
requirements-completed: []
completed: 2026-12-21
actuals:
  tokens: 31221
  tasks: 3
  commits: 4
plan_head_before: 3ecd63ce7513afe465ace1c73609b011744a4c28
plan_head_after: f49bf36fbb854e142aaf0d97d8d6780ba7cadd13
---

# Phase 10 Plan 01: Static Skia browser build, Node adapter smoke and HTTP boot summary

**The catalog binary now links one signature-verified static libSkiaSharp.a on single-threaded, unisolated Wasm and draws text and a JPEG in Chrome over ordinary HTTP. The production adapter passes draw, glyph, PNG, JPEG and invalid-input checks under Node, and Desktop still loads Skia dynamically with an identical Buttons capture.**

All three task rows pass at `f49bf36f`. APP-06 is not marked complete: 10-02 through 10-07 own the rest.

## Revision and commits

| Commit | Task | Message |
|---|---|---|
| `c65de1a7` | 10-01-1 | feat(gfx-skia): select static Skia on Emscripten and add pinned wasm Pins check |
| `752f283b` | 10-01-2 | feat(host-wasm): link one static Skia and prove draw, glyphs and codecs under Node |
| `ae3e3a90` | deviation | fix(gfx-skia): keep desktop_missing_path clock-free for core-purity |
| `f49bf36f` | 10-01-3 | feat(catalog): boot the catalog binary in the browser over ordinary HTTP |

Base `3ecd63ce`. Final evidence was rerun on a clean tree at `f49bf36f`.

## Verification (final runs at f49bf36f, Windows 11, Git Bash)

Environment: `PATH="$HOME/.cargo/bin:$PATH"`, `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`. The worktree had no `.cache`, so the Desktop DLL came from the main checkout's verified cache, as in 10-08.

| Row | Command | Exit | Elapsed | Result |
|---|---|---:|---:|---|
| 10-01-1 | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Pins -TimeoutSec 1200 && CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS="-Cpanic=abort" timeout -k 30s 1200s cargo +nightly-2026-11-07 build --locked --release --target wasm32-unknown-emscripten -Zbuild-std=std,panic_abort -p uno-gfx-skia --lib && timeout -k 30s 1200s cargo test --locked -p uno-gfx-skia` | 0 | 23 s | pack 11.0.1 rejected, static lib built, 39/39 native tests (7 suites) |
| 10-01-2 | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Adapter -TimeoutSec 1200 && timeout -k 30s 1200s cargo xtask skia-gate` | 0 | 111 s | `ADAPTER_SMOKE_OK groups=5`; skia-gate clean |
| 10-01-3 | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Release -TimeoutSec 1200 && node tools/wasm/test.mjs link --timeout-ms 90000 && timeout -k 30s 1200s cargo xtask core-purity` | 0 | 113 s | `LINK_OK assertions=27` (2.5 s scenario); core-purity clean |
| quick | `timeout -k 30s 300s cargo test --locked -p uno-host -p uno-dispatch -p uno-host-wasm` | 0 | 4 s | 41 passed |
| extra | `cargo clippy --locked --workspace --all-targets -- -D warnings` | 0 | 22 s (warm) | clean |
| extra (Desktop truth) | `cargo run --locked -p catalog -- --headless $dir/buttons.png --page Buttons --committed-fonts` and `UNO_BUTTONS_PNG=... cargo test -p uno-gfx-skia --lib desktop_buttons_pixels` | 0 | 39 s | marker found; PNG SHA-256 `b165702c…76fc`, identical to 10-08 |

Not run: the full workspace test gate, `cargo xtask size`, image-diff, the Ubuntu jobs and any non-Chromium browser. Those belong to the wave and phase gates.

### Task 10-01-1: target selection and Pins

- RED: before the split, the static library build failed with 180 `E0425` errors (`sys::sk_*` and `gr_*` not found under `dynamic`). Log: `target/wasm/evidence/red-gfx-static.log`.
- `uno-gfx-skia` selects `uno-skia-sys/static-link` only for `cfg(target_os = "emscripten")` and `dynamic` everywhere else. The sys crate stays behind it, and the lock is unchanged.
- Normal feature graphs (`target/wasm/evidence/tree-gfx-*.txt`, `target/wasm/evidence/trees/`):
  - Emscripten `uno-gfx-skia` and `catalog` → `uno-skia-sys feature "static-link"` only.
  - Desktop `uno-gfx-skia` and `catalog` → `feature "dynamic"` only.
  - `uno-capi` on Emscripten has no `uno-skia-sys` in its normal graph, so there is no second Skia.
  - The browser catalog graph contains no `uno-host-headless` or `uno-host-win32`; it does contain `uno-host-wasm`.
- `build.ps1 -Mode Pins` resolves the pins and records them in `target/wasm/pins/pins.json`:
  - `dotnet --version` 11.0.101, `dotnet workload --version` 11.0.100 and the RID from `dotnet --info`.
  - The workload set file gives `Microsoft.NET.Workload.Emscripten.Current` 11.0.100/11.0.100.
  - The manifest's `Microsoft.NET.Runtime.Emscripten.Sdk.net11` alias resolves to `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64` 11.0.0, revision `6ea9c28c38cdd40c1032fa04400c9d16230ee180`.
  - It also records the canonical driver (`…\11.0.0\tools\emscripten\em++.py`), the pack Python, Node, LLVM, Binaryen, objdump, nm and the cache paths.
  - Control (runs first): a copy of the resolved metadata with only the pack version changed to 11.0.1, whose revision file is identical, fails with `PACK_VERSION_MISMATCH` and no other reason. Pins never writes outside `target/wasm/pins`.

### Task 10-01-2: one static archive, Node smoke

- **Archive (T-10-01).** Downloaded SkiaSharp.NativeAssets.WebAssembly 4.159.0 from nuget.org into `.cache/nuget`.
  - `dotnet nuget verify --all` runs on every use, before extraction. Author signature: Microsoft Corporation. Repository signature: NuGet.org.
  - Only `6.0.2/st,simd/libSkiaSharp.a` is extracted. Its SHA-256 `f2d3ca6c…e124` is checked on every use.
  - Control: a copy with one byte flipped is rejected with `ARCHIVE_DIGEST_MISMATCH` before the real link.
- **Link.**
  - `build.ps1` generates `target/wasm/<mode>/link/em-link.py`, run by the pack's Python through an `.cmd` shim on Windows or a `.sh` shim on Linux.
  - Each launcher logs argv, expanded response files and the extra flags to `link-args.jsonl`.
  - The linker runs with a writable copy of the pack's cache in `target/wasm/emcache-6ea9c28c38cd`.
  - Flags: `-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0 -sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=5MB -sSUPPORT_LONGJMP=wasm -sMAX_WEBGL_VERSION=2`, then `-sENVIRONMENT=node -sEXIT_RUNTIME=1 -Wl,-Map=…` and the archive.
- **Link checks.**
  - Exactly one link invocation, driven by the canonical driver.
  - Exactly one `libSkiaSharp` input, which is the verified archive.
  - The link map's members come from that archive only.
  - No pthread, shared-memory or worker flags.
  - One nonshared 32-bit memory, parsed from the Wasm sections (min 405 pages).
- **EH scanner** (SPIKE-02's corrected regex, with a nonzero `call` count required on each side):

| Build | Rust rlibs scanned | Rust EH | Rust `call` control | Final legacy EH | Final exnref (`try_table` + `throw_ref`) | Final `call` control |
|---|---:|---:|---:|---:|---:|---:|
| Adapter | 87 | 0 | 107,609 | 0 | 318 (184 + 134) | 55,786 |
| Release | 91 | 0 | 110,853 | 0 | 318 (184 + 134) | 56,512 |

- **Smoke.** `adapter_smoke` (`required-features = ["adapter-smoke"]`, `test = false`, `bench = false`) runs once in Node with a 60 s cap. Output:
  - `ADAPTER_BUILD <id>`, matching the id `build.ps1` injected, which rules out a stale module.
  - One `ADAPTER_PASS` record per group:
    - `draw`: asymmetric 4×3 RGBA readback plus one host raster frame, 32×16.
    - `glyphs`: Open Sans "Uno" maps to glyph ids [56, 81, 82], with ink.
    - `png`: `square100.png` decodes to 100×100.
    - `jpeg`: `uno-overalls.jpg` decodes to 800×600, center BGRA [187, 124, 43, 255], identical to Desktop.
    - `invalid`: `InvalidImage.jpg` and a PNG with a broken signature both return `GfxError::Decode`.
  - Then `ADAPTER_OK 5` and exit 0.
- The same binary runs natively on Desktop with the same results: `target/wasm/evidence/adapter-smoke-desktop.log`.
- Evidence: `target/wasm/evidence/adapter/{adapter.log,manifest.json}`. Wasm is 10,835,297 bytes.

### Task 10-01-3: catalog over HTTP

- **Catalog crate.**
  - The Emscripten-only dependency is `uno-host-wasm = { path = "../../crates/uno-host-wasm", features = ["browser"] }`.
  - `uno-host-headless` is scoped to non-Emscripten targets.
  - The desktop CLI, `pages`, `settings` and `shell` are `cfg(not(target_os = "emscripten"))` until 10-05.
  - Feature forwarding: `browser-diagnostic = ["uno-host-wasm/diagnostic"]` selects the diagnostic scene (asymmetric quadrants) and the `uno_diagnostic_build` export.
- **Web entry.** It prints `UNO_BUILD <id>`, installs Open Sans, creates `BrowserHost` (1024×720 DIPs at `--scale` from `Module.arguments`) and sets a Canvas with two TextBlocks and the package JPEG through `BitmapImage::set_source`. It then retains the host and returns, and the runtime stays alive.
- **Export contract v1** (frozen; module docs in `crates/uno-host-wasm/src/lib.rs`):
  - `uno_host_abi_version`
  - `uno_frame(now_ms) -> i32`: pump, snapshot and present.
  - `uno_drain(now_ms) -> f64`: `-1` idle, `0` due, otherwise the remaining ms; `-2` on error.
  - `uno_signals() -> u32`: bit 1 wake, bit 2 frame.
  - `uno_visibility(u32)`
  - `uno_resize(w, h, scale) -> i32`
  - `uno_pixels_ptr`, `uno_pixels_len`, `uno_frame_width`, `uno_frame_height`
  - `uno_teardown`
  - `uno_diagnostic_build`, diagnostic packages only.
  - Times cross as f64 milliseconds; Rust converts to nanoseconds once. No absolute nanosecond value reaches JS.
- **index.html slots.** It defines `unoHost` before the glue: `dispatchSignals`, `wake`, `drain`, `schedule`, `requestFrame` (one-shot rAF), `frame`, `present`, `onVisibility`, `start` (postRun) and `teardown`.
  - `present` checks the pointer, length, dimensions and the current `HEAPU8` before copying.
  - The marker `<!-- uno:optional-scripts -->` is where `build.ps1` injects `surface.js`, `pump.js` and `input.js`, in that order, when they exist.
- **Release package** `target/wasm/release`, staged fresh from an allow-list. Build `24cdff18d76040dda41461f6c19fc329`, revision `f49bf36f`, source digest `5a8ebb24…d0e1`.

| File | Bytes | SHA-256 |
|---|---:|---|
| catalog.js | 62,270 | `dc08b3e75c5b0a4da315423d0fe57bd2ba60dc4bfb63b5ff6e95b1e146c2acdc` |
| catalog.wasm | 10,964,743 | `20734427dbe7cc0c3aa5e576a928dff504f29d2b8c735ee7b59bc64da5c2dac3` |
| index.html | 4,270 | `6cb17a21fe05484e04e76676a33ddb0adb24d9725f02812462dbe877d8d9a2fc` |
| NOTICES.txt | 133,964 | `bcee2dc76f1aa94fd0bbc6ea542271c35e8bc99fcddd2b4e30ec912587153532` |

`NOTICES.txt` contains:
- the project NOTICE and LICENSE;
- SkiaSharp's LICENSE and THIRD-PARTY-NOTICES from the verified nupkg;
- the Open Sans copyright and the SIL OFL 1.1 text;
- the `cargo metadata` crate list with licenses.

`manifest.json` records the build id, revision, source digest, exports, optional scripts, flags, pins, the Skia hash and the files. Link evidence (`link-args.jsonl`, `link.map`, `evidence.json`) is in `target/wasm/evidence/release/`, outside the package. The diagnostic package (`target/wasm/diagnostic`, build `ff4a2f48…`, 10,911,711-byte Wasm) also built and carries `uno_diagnostic_build`; the Release glue does not.

- **`test.mjs link`**: 27 assertions, Chrome 159.0.8154.108 headless. Report: `target/wasm/evidence/link/report.json`.
  - **Same build:** the package validates against its manifest and its source digest equals `build.ps1 -Mode Digest`. Otherwise the runner rebuilds Release, bounded at 1,200 s. A stale package was rebuilt automatically during development.
  - **Controls:**
    - A damaged package (one byte of catalog.js) is rejected with `PACKAGE_HASH_MISMATCH catalog.js`.
    - A missing-Wasm launch (404) aborts with "wasm streaming compile failed…" and presents 0 frames.
    - The server refuses a wrong Host (421), traversal including `%2e%2e` (404) and unlisted files (404).
  - **Page:**
    - `crossOriginIsolated === false` and the heap is not a SharedArrayBuffer.
    - ABI 1, no diagnostic export, frame 1024×720 at DPR 1.
    - `UNO_BUILD` matches the manifest.
  - **Frames:**
    - Frame 1 is nonblank (64+ colors, 737,280 opaque pixels) and the canvas SHA-256 equals the production readback.
    - A second requested frame arrives through rAF and the next direct `uno_frame` number continues the same host's count.
    - The CDP screenshot of the canvas region equals the readback, with 0 of 737,280 pixels differing.
  - **Heap growth:** `uno_resize(4096, 2048)` grows the heap from 26.6 MB to 87.0 MB and the canvas still equals the readback. 8192×8192 is rejected by the 128 MiB cap, with exactly one expected stderr line, and the size is restored.
  - **Visibility:** hide then show delivers a fresh frame.
  - **Workers:** none. Chrome's own `chrome-extension://` service workers are recorded and excluded.
  - **Console:** no errors.
  - **Screenshot:** `target/wasm/evidence/link/link-screenshot.png` shows the heading, caption and the JPEG.
- Every other scenario name dispatches to `tools/wasm/scenarios/<name>.mjs`. An unknown or missing scenario or module fails, as does a missing `--timeout-ms`.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 3 - Blocking] `cargo xtask core-purity` failed on a 10-08 test**
- **Found during:** Task 3 verify.
- **Issue:** `crates/uno-gfx-skia/src/skia_handles.rs` `desktop_missing_path` used `SystemTime`. The gate's test cutoff recognizes only a bare `#[cfg(test)]`, not `#[cfg(all(test, …))]`, so the gate failed at base `3ecd63ce`.
- **Fix:** a never-created per-process directory replaces the clock. The test still prints `DESKTOP_LIBRARY_LOAD_REJECTED`. The gate itself is unchanged.
- **Files:** `crates/uno-gfx-skia/src/skia_handles.rs`. **Commit:** `ae3e3a90`.

**2. [Rule 1 - Bug] Truncated PNG is not a decode failure**
- **Found during:** Task 2 (native smoke).
- **Issue:** Skia decodes the rows it has from a half-length PNG, so that input cannot serve as the corrupt-bytes control.
- **Fix:** the `invalid` group uses `InvalidImage.jpg` plus a PNG with a broken signature. Both return `GfxError::Decode`.
- **Commit:** `752f283b`.

**3. [Rule 3] Release mode first ran in task 3**
- **Issue:** Release/Diagnostic packaging was written in task 2, as the plan requires, but needs the catalog entry from task 3. Its first run exposed two catalog compile errors (`Panel::children` returns an `Option`; `append` returns an index), which were fixed in task 3.
- **Also:** `build.ps1` gained `-Mode Digest` in task 3 for the runner's same-build check. The plan does not list that file for task 3.
- **Commit:** `f49bf36f`.

### Design choices within the plan's latitude

- **No JS imports.** The plan names JS-facing `wake()`/`requestFrame()` callbacks. Instead, the Rust callbacks set signal bits and the page dispatches them to those slots after each call. That removes a `--js-library` and any undefined-symbol risk at link. 10-02 and 10-03 replace the slot functions, not the export contract.
- **Image delivery.** The browser image comes from `BitmapImage::set_source` with embedded package bytes, not an `ms-appx` asset loader. The manifest-backed loader is 10-04's.
- **EH scan scope.** The scan covers every rlib in the build, including build-std `std`/`core`/`panic_abort`. The binary crate's own object is not scanned separately; the final module's legacy count (0) covers it.
- **Emscripten cache.** The pack's `.emscripten` sets `FROZEN_CACHE` true. The writable copy is used as the contract requires, and no library had to be built into it.

## Findings for later plans

- **Glyph advances differ between Desktop and Wasm.** For the same Open Sans size-32 font, Desktop gives [23.328125, 19.625, 19.25] and the Wasm build gives [23.0, 20.0, 19.0], which looks like integer-rounded or hinted advances. Glyph ids match. This directly affects 10-04's exact font-metric requirement and 10-05's pixel pairs. The smoke checks only ids and positive advances, and no tolerance was changed.
- The pack's `emscripten-version.txt` reports `"6.0.3"` in both 11.0.0 and 11.0.1, although the pack id says 6.0.2. The revision pin is what's enforced.
- Release Wasm is 10,964,743 bytes uncompressed. The size baseline is 10-06's work and no claims are made.

## Outstanding and not verified

- **Linux/Ubuntu:** not run. The `.sh` launcher, `python3` fallback, `chmod` and Linux Chrome discovery are untested. Ubuntu CI, Playwright (Wave 0 item, untouched) and Firefox/WebKit remain open.
- **10-VALIDATION.md:** the Wave 0 "recheck scope in 10-01" checkbox was not edited. Scope as built: host crate `crates/uno-host-wasm` with the feature-gated `adapter_smoke` binary, the catalog→host path edge, two lock deltas (the `uno-host-wasm` package and catalog's dependency), `tools/wasm/build.ps1` and `test.mjs`, and no new fixtures (only tracked assets). No crate, npm package or toolchain was added. The SkiaSharp WebAssembly 4.159.0 native asset is recorded in TOOLCHAIN.md (owner-approved 2026-12-20).
- **Physical GPU, WebGL2 and real tab-visibility events:** out of scope (10-02 and 10-03). The link scenario calls the visibility slot directly.
- **APP-06** is not marked complete.

## Known Stubs

None. The diagnostic scene is feature-gated by design and is never in a public package.

## Self-Check: PASSED

- All created files exist: `crates/uno-host-wasm/{Cargo.toml,src/lib.rs,src/bin/adapter_smoke.rs}`, `tools/wasm/{build.ps1,test.mjs}` and `apps/catalog/web/index.html`.
- Commits `c65de1a7`, `752f283b`, `ae3e3a90` and `f49bf36f` are ancestors of HEAD (`git rev-list --count 3ecd63ce..f49bf36f` = 4).

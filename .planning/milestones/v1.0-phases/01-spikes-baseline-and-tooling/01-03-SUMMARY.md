---
phase: 01-spikes-baseline-and-tooling
plan: 03
subsystem: rendering
tags: [rust, wasm, emscripten, build-std, panic-abort, exception-handling, exnref, skia, libskiasharp, requestanimationframe, chrome-devtools-protocol, spike]
status: complete

requires:
  - phase: 01-01
    provides: "uno-rust repo, Rust 1.100.1 pin, nightly-2026-11-07 with rust-src + wasm32-unknown-emscripten, .NET 11.0.101 with the Emscripten 6.0.2 pack"
  - phase: 01-02
    provides: "crates/uno-skia-sys with the static-link feature (plain extern \"C\" bindings, 980 fns)"
provides:
  - "spikes/s03-rust-wasm: Rust-owned wasm32-unknown-emscripten module (nightly -Zbuild-std + panic=abort, RUST_EH_COUNT=0) linked by .NET's bundled emcc with libSkiaSharp.a 4.159.0 in one module"
  - "Exported uno_frame(ts) draws a ts-derived Skia raster frame; uno_pixels() exposes RGBA to putImageData"
  - "run.ps1 one-command reproduction: build, EH count, nupkg download + signature verify, loopback serve, CDP-driven headless Chrome run, sizes"
  - "SPIKE-03 verdict: PROVEN (120/120 rAF frames with distinct pixel hashes; 2,107,244 bytes raw, 739,565 gzip)"
affects: [01-10, 01-11, phase-10-wasm, ADR-0002-wasm-scope]

actuals:
  tokens: 7038     # chars/4 over the realized diff (28,153 chars, 14 files)
  tasks: 2
  commits: 2
plan_head_before: 9c37e8d
plan_head_after: ee3c4f4

tech-stack:
  added: ["nightly-2026-11-07 -Zbuild-std std,panic_abort (spike-local pin)", "SkiaSharp.NativeAssets.WebAssembly 4.159.0 (runtime asset, nupkg signature-verified)", "Node 24.4.1 built-in WebSocket + node:http for the CDP driver (no npm deps)"]
  patterns:
    - "em-link.cmd wrapper: rustc linker -> pack python -> tools/emscripten/em++.py (the pack's .bat launchers mis-quote under cmd)"
    - "Rust objects scanned for EH mnemonics; the crate's own .o is emitted explicitly with `cargo rustc -- --emit=obj=...` because the link step keeps no .o"
    - "Headless Chrome driven over CDP with Page.startScreencast + screencastFrameAck + a per-frame DOM repaint, because --dump-dom --virtual-time-budget does not drive requestAnimationFrame"
    - "Spike evidence: run.ps1 + evidence/run.log + two screenshots + README verdict line"

key-files:
  created:
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/Cargo.toml
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/Cargo.lock
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/rust-toolchain.toml
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/.cargo/config.toml
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/em-link.cmd
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/src/main.rs
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/web/index.html
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/web/glue.js
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/serve.mjs
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/run.ps1
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/README.md
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/evidence/run.log
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/evidence/screenshot-1.png
    - X:/src/uno-rust-wt/01-03/spikes/s03-rust-wasm/evidence/screenshot-2.png
  modified: []

key-decisions:
  - "SPIKE-03 Verdict PROVEN: a Rust module with zero EH instructions links with libSkiaSharp.a 4.159.0 under .NET's emcc and draws changing Skia frames from requestAnimationFrame in Chrome 159"
  - "A1 confirmed: nightly-2026-11-07 with -Zbuild-std std,panic_abort + -Cpanic=abort builds the staticlib; no path B (stable/unwind/mixed EH) was needed"
  - "A4 refined: -sSUPPORT_LONGJMP=wasm, -sUSE_WEBGL2/-sMAX_WEBGL_VERSION and the emdawnwebgpu --js-library files are all unnecessary for the raster scene; longjmp is untested at runtime (no image decode) and must be re-added before decoding images"
  - "The rAF frame source requires CDP: --dump-dom --virtual-time-budget yields 0-2 frames; a screencast with acks plus a per-frame repaint yields the full 60 Hz stream"
  - "Firefox and WebKit behaviour of the exnref module is an open risk; the module's browser floor is the exnref encoding (Chrome/Edge 137+, Firefox 131+, Safari 18.4+)"

patterns-established:
  - "WASM spike modules are built from a spike-local nightly pin and a linker wrapper that calls the .NET pack's em++.py directly"
  - "EH-instruction evidence is counted over Rust objects (crate .o + build-std rlibs), never over the final module (which contains Skia's try_table by design)"

requirements-completed: [SPIKE-03]

coverage:
  - id: D1
    description: "Rust bin for wasm32-unknown-emscripten built with -Zbuild-std + panic=abort has zero wasm EH instructions in its Rust objects"
    requirement: SPIKE-03
    verification:
      - kind: integration
        ref: "pwsh -File spikes/s03-rust-wasm/run.ps1 -> RUST_EH_COUNT=0 over all Rust objects"
        status: pass
    human_judgment: false
  - id: D2
    description: "requestAnimationFrame drives 120 frames, each with a distinct Skia pixel hash, in headless Chrome"
    requirement: SPIKE-03
    verification:
      - kind: e2e
        ref: "pwsh -File spikes/s03-rust-wasm/run.ps1 -> FRAMES=120 DISTINCT=120, screenshots differ"
        status: pass
    human_judgment: false
  - id: D3
    description: "libSkiaSharp.a 4.159.0 linked by .NET's bundled emcc into the same module; sizes recorded; README verdict line"
    requirement: SPIKE-03
    verification:
      - kind: other
        ref: "evidence/run.log WASM_BYTES=2107244 WASM_GZIP_BYTES=739565; grep -Eq '^Verdict: (PROVEN|REFUTED)' README.md"
        status: pass
    human_judgment: false

duration: 10min
completed: 2026-12-15
---

# Phase 1 Plan 03: Rust-owned WASM host (SPIKE-03) Summary

**A Rust `wasm32-unknown-emscripten` module built with nightly `-Zbuild-std` + `panic=abort` (RUST_EH_COUNT=0) links with libSkiaSharp.a 4.159.0 under .NET's own emcc and draws 120 requestAnimationFrame-driven Skia frames with distinct pixel hashes in headless Chrome. Verdict: PROVEN.**

## Performance

- **Duration:** about 10 min
- **Started:** 2026-12-15T05:29Z
- **Completed:** 2026-12-15T05:38Z
- **Tasks:** 2/2
- **Files:** 14 created in the code repo

## Accomplishments

- `spikes/s03-rust-wasm` builds a Rust-owned emscripten module from `nightly-2026-11-07` with `-Zbuild-std=std,panic_abort` and `-Cpanic=abort`; the EH scan over the crate's `.o` plus the build-std std/panic_abort rlibs reports `RUST_EH_COUNT=0`.
- `.NET's bundled emcc` (pack "6.0.2", revision `6ea9c28c38cdd40c1032fa04400c9d16230ee180`, clang 23.1.0) links the module through `em-link.cmd`, which calls the pack's `em++.py` with the pack's Python.
- `libSkiaSharp.a` 4.159.0 (`6.0.2/st,simd`) is downloaded from NuGet into `.cache/`, signature-verified with `dotnet nuget verify --all`, and linked into the same module. `uno_frame(ts)` draws a ts-derived rect on a 256x256 raster surface; `uno_pixels()` exposes the RGBA buffer.
- Headless Chrome 159 is driven over the DevTools protocol: 120 frames, 120 distinct per-frame FNV pixel hashes, two differing screenshots, module 2,107,244 bytes raw / 739,565 gzip.

## Task Commits

Branch `phase1/01-03` in `X:\src\uno-rust-wt\01-03`:

1. **Task 1: tracer** - `56b0190` feat(s03): Rust-owned emscripten tracer driven by requestAnimationFrame
2. **Task 2: Skia frames and verdict** - `ee3c4f4` feat(s03): Skia frames from requestAnimationFrame in a Rust-owned module

## Files Created/Modified

- `spikes/s03-rust-wasm/Cargo.toml` - standalone workspace bin; `panic=abort`; `uno-skia-sys` path dep with `static-link`
- `spikes/s03-rust-wasm/rust-toolchain.toml` - `nightly-2026-11-07`, `rust-src`, wasm32-unknown-emscripten
- `spikes/s03-rust-wasm/.cargo/config.toml` - build-std, target, linker, link flags, libSkiaSharp.a
- `spikes/s03-rust-wasm/em-link.cmd` - pack env vars + `em++.py` invocation
- `spikes/s03-rust-wasm/src/main.rs` - `uno_frame(ts)`, `uno_pixels()`
- `spikes/s03-rust-wasm/web/index.html`, `web/glue.js` - rAF loop, putImageData, per-frame FNV hash
- `spikes/s03-rust-wasm/serve.mjs` - loopback static server + CDP driver (screencast + acks)
- `spikes/s03-rust-wasm/run.ps1` - build, EH count, nupkg fetch/verify, Chrome run, sizes, exit gate
- `spikes/s03-rust-wasm/README.md` - question, command, versions, flags, sizes, open risk, `Verdict: PROVEN`
- `spikes/s03-rust-wasm/evidence/run.log`, `screenshot-1.png`, `screenshot-2.png`

## Decisions Made

See key-decisions in the frontmatter.

## Deviations from Plan

- Executed in worktree X:\src\uno-rust-wt\01-03 on branch phase1/01-03; merged to main by the orchestrator.

### Auto-fixed Issues

**1. [Rule 3 - Blocking] A bare `linker = "em-link.cmd"` was not found**
- **Found during:** Task 1 (first build). **Fix:** `linker = "./em-link.cmd"` in `.cargo/config.toml`. **Commit:** `56b0190`.

**2. [Rule 1 - Bug] Headless Chrome did not drive requestAnimationFrame**
- **Found during:** Task 1. `--dump-dom --virtual-time-budget` yields 0-2 rAF ticks (probed with a counter page), so `FRAMES` stayed 0. **Fix:** `serve.mjs` drives the page over the DevTools protocol in real time; `Page.startScreencast` with `Page.screencastFrameAck` keeps compositor frames coming, and `glue.js` repaints its counter every frame so the page stays dirty. 120 frames then arrive. The plan's "two Chrome `--screenshot` captures" became two CDP `Page.captureScreenshot` captures for the same reason. **Commit:** `56b0190` / `ee3c4f4`.

**3. [Rule 3 - Blocking] The crate's own object file is not kept after linking**
- **Found during:** Task 1 (EH scan found only build-std rlibs, 22 files). **Fix:** `run.ps1` emits the crate object explicitly with `cargo rustc --release -- --emit=obj=target/s03-crate.o` and scans it with the build-std rlibs; `EH_SCANNED_OBJECTS` is logged so a zero cannot come from an empty scan. **Commit:** `56b0190`.

**4. [Rule 1 - Bug] Initial marker `FRAMES=0` collided with the final marker**
- **Found during:** Task 1 (driver read the initial DOM as success). **Fix:** the initial and in-progress text is lowercase `frames=N`; only the final marker is `FRAMES=N`. **Commit:** `56b0190`.

### Plan-refinement (A4)

`-sSUPPORT_LONGJMP=wasm` was dropped after the link succeeded without it; `-sUSE_WEBGL2=1`, `-sMAX_WEBGL_VERSION=2` and the emdawnwebgpu `--js-library` files were never needed (raster-only scene). Recorded in README with the caveat that Skia's setjmp decoders are not exercised by this scene.

---

**Total deviations:** 4 auto-fixed (2 blocking, 2 bugs) plus one recorded assumption refinement (A4).
**Impact on plan:** no scope change; the rAF-over-CDP decision is the only notable method change and is documented in README.

## Issues Encountered

- Chrome headless produces compositor frames only while something consumes them; the screencast-ack loop is the mechanism that makes rAF a real 60 Hz source here.
- Firefox and WebKit are untested locally (no local run; Node 24.4.1 needs `--experimental-wasm-exnref`). Recorded as open risk in README for ADR 0002 / a Playwright run on ubuntu CI.

## User Setup Required

None beyond the already-installed toolchain. `.cache/` (nupkg + extracted archive) is gitignored; `run.ps1` re-downloads and verifies it on a fresh clone.

## Next Phase Readiness

- SPIKE-02 (01-04) can reuse this toolchain recipe: nightly `-Zbuild-std` + `panic=abort`, the pack's `em++.py` through a wrapper, and the libSkiaSharp.a 4.159.0 `6.0.2/st,simd` archive.
- 01-10/01-11 can cite `spikes/s03-rust-wasm/evidence/run.log` and README for the SPIKE-03 row and ADR 0002; carry the Firefox/WebKit exnref risk forward.

## Self-Check: PASSED

- Files exist: all 14 listed under key-files (verified in the worktree)
- Commits `56b0190` and `ee3c4f4` are ancestors of `phase1/01-03` HEAD
- Acceptance markers present in `evidence/run.log`: `RUST_EH_COUNT=0`, `FRAMES=120`, `DISTINCT=120`, `WASM_BYTES=2107244`, `WASM_GZIP_BYTES=739565`; README has a line starting `Verdict: PROVEN`

# Phase 10: WebAssembly Host - Research

**Researched** 2026-12-20 at `2e85472039d6a3287598d08260f8ac62add9b5a5`
**Domain** Rust-owned Emscripten catalog, Skia, browser interop and CI
**Confidence** MEDIUM overall. HIGH for repository findings and inspected binaries, MEDIUM for documented browser mechanisms, LOW for unexecuted integration choices.

<user_constraints>

## User Constraints

No Phase 10 CONTEXT was supplied. No local design decisions are locked by this report. This is planning only. Wait for Phase 8 verification before implementation. [VERIFIED: .planning/ROADMAP.md:663-686] The Phase 8 dependency applies independently to the Phase 9 and Phase 10 lanes.

</user_constraints>

## Summary

Build the existing catalog for the browser. First prove a real static Skia draw, text shaping and image decode through the production graphics adapter. Then connect the dispatcher and DOM, run the catalog and measure it. Keep the Mono relink as an independent CI check. [ASSUMED] This is the proposed sequence. All proposed paths, commands for future targets, test scenarios and acceptance details below are recommendations, not executed results.

[VERIFIED: .planning/phases/01-spikes-baseline-and-tooling/01-VERIFICATION.md:165-166] Both “SPIKE-02” and “SPIKE-03” are “SATISFIED”. [VERIFIED: docs/adr/0002-wasm-scope.md:18-26,35-59] The decision is “Rust-owned” with “EH path A” and the “Mono” link remains open. The spike established raster presentation and a **probe** staticlib. Full catalog linking, WebGL, input, browser parity and startup times still need proof. The ADR supersedes “WASM linking is unverified” in [VERIFIED: .claude/CLAUDE.md:18-19].

**Execution gate.** [VERIFIED: .planning/STATE.md:28-36] “Phase 8 has 55 of 61 summaries.” [VERIFIED: .planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/08-VERIFICATION.md:1-5] “status: gaps_found”. [VERIFIED: .planning/ROADMAP.md:585-603] The six unchecked plans match the missing summaries at this commit. Finish `08-47` grouped Lists and sticky headers, `08-57` oracle/input alignment, `08-58` accent and theme resources, `08-59` recapture and freeze all 65 sidecars, `08-60` residual pixel fixes, then `08-49` closed-phase CI and full gate. `08-61` is checked. Reconcile the current summaries, verification, CI and frozen case inventory after those land. Do not bless today’s candidates. Keep the runtime loader usable independently of Phase 9.

## Architectural Responsibility Map

[ASSUMED] Suggested ownership and dependencies, following the seven entries in [VERIFIED: .planning/ROADMAP.md:675-681].

| Plan | Primary owner | Collaborator and handoff | Needs |
|---|---|---|---|
| 10-01 | Build tooling and Rust browser host | Static graphics adapter, verified archive, deployable JS/Wasm and asset manifest | Phase 8 |
| 10-02 | Browser canvas host | Graphics adapter owns Ganesh/raster resources and recovery | 10-01 |
| 10-03 | Browser event loop | Rust dispatcher owns queue, deadlines and frame decisions | 10-01, integrate with 10-02 |
| 10-04 | DOM and host services | Core owns routing, selection, shaping and image loading | 10-02/03 |
| 10-05 | Catalog app | Desktop captures and browser driver share case definitions | 10-04 |
| 10-06 | CI measurement driver | Release package and pinned upstream app builds | 10-05 |
| 10-07 | CI Mono fixture | Core staticlib and SDK native relink | 10-01, independent of rendering |

<phase_requirements>

## Phase Requirements

| ID | Requirement | Evidence needed |
|---|---|---|
| APP-06 | “WASM host (Emscripten) — WebGL/software renderer, requestAnimationFrame frame source, gated on SPIKE-02/03.” [VERIFIED: .planning/REQUIREMENTS.md:126] | 10-01 through 10-04, 10-06 and 10-07. Include interaction, recovery, font metrics, measurements and Mono. |
| TOOL-03 | “Control catalog app running the ported Fluent theme on Skia Desktop, then WASM.” [VERIFIED: .planning/REQUIREMENTS.md:140,314-315] | 10-05. Require both the running shell and paired browser/desktop images. |

</phase_requirements>

## Project Constraints (from AGENTS.md)

[VERIFIED: supplied global instructions and .claude/CLAUDE.md:11-21] Match existing code, tests and style. Keep changes focused. Obtain approval for dependencies, project structure or target framework changes. Validate Desktop and WASM, report skipped and failing checks, use LFS for large binaries, Conventional Commits locally, no push or PR without approval. [VERIFIED: .planning/ROADMAP.md:10-13] Retain upstream test tracking, deviation records, size and image gates, and the ban on “`todo!()`, `unimplemented!()` stubs or unwaived `#[ignore]`”. WinUI is authoritative and Uno guides edge cases. Preserve Rust-only application scope and keep C# confined to the existing compatibility test pattern.

## Standard Stack

| Layer | Pin and reason |
|---|---|
| Rust | [VERIFIED: TOOLCHAIN.md:8-13, docs/adr/0002-wasm-scope.md:18-24] Keep desktop `1.100.1`. Explicitly select `nightly-2026-11-07`, `rust-src`, `wasm32-unknown-emscripten`, `-Zbuild-std=std,panic_abort`, `-Cpanic=abort` for **both** Wasm legs. Avoid workspace-wide flags. |
| Linker | [VERIFIED: TOOLCHAIN.md:27, spikes/s03-rust-wasm/.cargo/config.toml:9-23] Use SDK `11.0.101` with workload set `11.0.100` and .NET Emscripten `6.0.2` pack `11.0.0`, revision `6ea9c28c38cdd40c1032fa04400c9d16230ee180`. Retain `-fwasm-exceptions`, `-sWASM_LEGACY_EXCEPTIONS=0`, `-sALLOW_MEMORY_GROWTH=1`, `-sSTACK_SIZE=5MB`. Export only required entry points and heap access. |
| Skia | [VERIFIED: spikes/s03-rust-wasm/run.ps1:14-30] `SkiaSharp.NativeAssets.WebAssembly` `4.159.0`, `buildTransitive/netstandard1.0/libSkiaSharp.a/6.0.2/st,simd/libSkiaSharp.a`. Verify package signature before extraction and check cache integrity. Link once per final module. |
| Browser harness | [VERIFIED: spikes/s03-rust-wasm/serve.mjs:1-13,27,68-81,102-109,136-139] Node built-ins, CDP via `WebSocket`, `application/wasm`, real-time screencast and acknowledgements. Remove `--disable-gpu` on the WebGL leg. Use a disposable profile, loopback server and bounded timeouts. |

## Package Legitimacy Audit

[ASSUMED] No new external package needed for the initial Chromium gate. Reuse existing pins and browser APIs. Obtain owner approval for the roadmap host crate/workspace wiring before structural edits. [VERIFIED: docs/adr/0002-wasm-scope.md:35-41] “Add a Playwright run on ubuntu CI in Phase 10.” Plan an explicit approval and registry/provenance review before adding Playwright or its browser downloads. Until approved, run the existing style of Node/CDP probes on Ubuntu and track Firefox/WebKit and the ADR follow-up as open. No npm, Cargo or NuGet additions, installs or upgrades in this research.

## Environment Availability

[VERIFIED: read-only tool probes, 2026-12-20] Local Windows results. Recheck on fresh runners.

| Probe | Result |
|---|---|
| `rustup toolchain list`, `rustup component list --installed --toolchain nightly-2026-11-07`, `rustc +nightly-2026-11-07 -V` | `1.100.1`, `1.101.0-nightly (c980177d8 2026-11-06)`, `rust-src` and `rust-std-wasm32-unknown-emscripten` present |
| `dotnet --version`, `dotnet workload list` | `11.0.101`, `wasm-tools` and `wasm-tools-net10` both `11.0.101/11.0.100` |
| `Get-Content 'C:/Program Files/dotnet/packs/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64/*/tools/emscripten/emscripten-revision.txt'` | Both `11.0.0` and `11.0.1` report the pinned revision. Record actual SDK, pack and revision. Detect drift before accepting evidence. |
| `node -v`, `$PSVersionTable.PSVersion`, `(Get-Item 'C:/Program Files/Google/Chrome/Application/chrome.exe').VersionInfo.ProductVersion` | `v24.8.0`, `7.6.11`, `159.0.8154.108`. Browser version only. No live WebGL capability test. |

[VERIFIED: spikes/s02-dotnet-wasm/evidence/run.log:4-6,14-18 and installed microsoft.net.workload.emscripten.current manifests] The spike used SDK 11.0.101 with wasm-tools 11.0.100/11.0.100 and pack 11.0.0. Manifest 11.0.101 selects pack 11.0.1 despite identical revision files. [ASSUMED] Provision the browser and both Mono jobs using `dotnet workload install wasm-tools --version 11.0.100` in isolated SDK roots. Verify workload set, manifest, actual driver path, pack version and revision per 10-VALIDATION. [VERIFIED: installed Microsoft.NET.Runtime.WebAssembly.Sdk/11.0.0/Sdk/BrowserWasmApp.targets:385-395] The link invokes bare `emcc` with `@(EmscriptenEnvVars)`. The spike's compile path alone is insufficient evidence.

[VERIFIED: spikes/s03-rust-wasm/em-link.cmd:1-13, run.ps1:32-39] The Windows wrapper invokes `em++.py` through pack Python and sets LLVM, Binaryen, Node and cache paths. [ASSUMED] Resolve those under the selected SDK root and RID, including runner-local installations. Use a job-local writable cache based on the matching pack. Test quoting with spaces. Avoid SDK edits, hardcoded Windows launchers on Linux and reliance on configuration inside the excluded spikes. [VERIFIED: Cargo.toml:1-7] `exclude = ["spikes", "tools/oracles", "tools/skia-bindgen"]`.

## Architecture Patterns

### System Architecture Diagram

[ASSUMED] Proposed single-thread data flow.

```text
static assets → JS bootstrap → Emscripten module → fonts, services, Fluent catalog
DOM input → normalized event → window_input → content root → request frame
posted work → MessageChannel ┐
timer deadline → timeout ───┴→ pump → dirty? → one rAF → frame snapshot
                                 ↑                         ↓
visibility resume → recheck deadlines          replay → WebGL2 → flush
                                                    ↘ loss → raster → 2D canvas
restored context → new GPU resources → full redraw of the same content root
```

### 10-01 · Link the real catalog graph

[VERIFIED: apps/catalog/Cargo.toml:11-33, crates/uno-gfx-skia/Cargo.toml:10-12, crates/uno-skia-sys/src/lib.rs:14-35] The offline target tree below resolved `catalog → uno-host-headless → uno-gfx-skia → uno-skia-sys feature "dynamic"`. The binding explicitly rejects “features `dynamic` and `static-link` are exclusive”. [VERIFIED: crates/uno-gfx-skia/src/skia_handles.rs:20-30, skia_font.rs:12-65, skia_font_provider.rs:29-40, skia_image_decoder.rs:28-31] `SkiaSharp`, `sys::load(path)` and `locate_library()` are desktop assumptions. Switching flags alone leaves a table-versus-free-function mismatch.

[ASSUMED] Target-select the mutually exclusive dependencies in the graphics crate. Preserve desktop loading. Supply static equivalents of the methods actually used, generated from the existing bindings or forwarded through a narrow adapter. Cover factory, font provider, decoder, sessions, resource destruction and GL. Avoid a giant address table retaining unreachable Skia code. Keep raw Skia calls out of the host. [VERIFIED: tools/xtask/src/skia_gate.rs:77-83] Only `uno-gfx-skia` may have a normal/build edge to `uno-skia-sys`. [VERIFIED: tools/xtask/src/core_purity.rs:12-22] Keep the existing exclusions unchanged. Supply browser time from JS.

[VERIFIED: apps/catalog/src/main.rs:92-105,169-184, apps/catalog/src/settings.rs:93-109] The non-Windows branch reports “the window host is Windows-only; use --headless PATH”, and settings call `uno_host_headless::apply_system_settings`. [ASSUMED] Add an Emscripten entry in the existing catalog binary, gate desktop imports and headless CLI by target, and share the settings operation without filesystem or fake-service initialization. Mirror [VERIFIED: crates/uno-host-headless/src/headless_host.rs:269-276,409-441] `install_system_settings`, `notify_system_settings_changed`, `set_text_scale_factor`, `DispatcherQueue::create_on_current_thread`, `ContentRoot::new()`, window factory, decoder, scale and package loader. Return control to JS with state retained and runtime alive.

### 10-02 · Prove WebGL separately from software

[VERIFIED: spikes/s03-rust-wasm/evidence/run.log:14-20, spikes/s03-rust-wasm/web/glue.js:22-38] `FRAMES=120 DISTINCT=120`, `WASM_BYTES=2107244`, `WASM_GZIP_BYTES=739565` describe `putImageData` on a moving rectangle. [VERIFIED: docs/adr/0002-wasm-scope.md:40-43,56-59] The original EH counter was faulty. Exercise PNG/JPEG decode with `-sSUPPORT_LONGJMP=wasm` before relying on the full image path.

[VERIFIED: read-only NuGet archive inspection, 2026-12-20] Read the [pinned package](https://api.nuget.org/v3-flatcontainer/skiasharp.nativeassets.webassembly/4.159.0/skiasharp.nativeassets.webassembly.4.159.0.nupkg) into memory. The selected archive was 19,606,008 bytes, SHA-256 `f2d3ca6c9b60e2646c159ee67ab2838d2671ab3fc0719e8455c0b0f81a56e124`. Pack `llvm-nm --defined-only -` and `llvm-nm -C -A -` identified definitions for `gr_glinterface_create_native_interface`, `gr_glinterface_assemble_webgl_interface`, `gr_direct_context_make_gl`, `gr_backendrendertarget_new_gl`, `sk_surface_new_backend_render_target`, `gr_direct_context_abandon_context`, and `GrGLMakeNativeInterface()` in `gpu.GrGLMakeNativeInterface_webgl.o`. This establishes symbol availability only. Repeat against the signature-verified archive during execution.

[ASSUMED] Use `-sMAX_WEBGL_VERSION=2`, initialize context attributes for major version 2 with stencil and no MSAA initially, and create/make current through Emscripten so the canvas is registered exactly once. First try the archive's native WebGL interface and validate it. If necessary, try the explicit WebGL assembler with `emscripten_webgl_get_proc_address`. [VERIFIED: installed pack 11.0.0 tools/emscripten/system/include/emscripten/html5_webgl.h:53-55,98-106, src/settings.js:566-577,643] `emscripten_webgl_create_context`, `emscripten_webgl_make_context_current`, `var MAX_WEBGL_VERSION = 1;`. [CITED: [HTML5 API](https://emscripten.org/docs/api_reference/html5.h.html), [settings](https://emscripten.org/docs/tools_reference/settings_reference.html#max-webgl-version)]

[VERIFIED: crates/uno-gfx-skia/src/skia_gl_target.rs:58-82,126-209, crates/uno-host-win32/src/surfaces.rs:342-356] Desktop uses `gr_glinterface_assemble_gl_interface`, wraps a bottom-left framebuffer, clears, calls `replay_snapshot`, then `flush`. Normal drop calls `gr_direct_context_release_resources_and_abandon_context`. [ASSUMED] Reuse framebuffer wrapping with actual dimensions, sample count and stencil bits. On loss prevent default, suspend GL and call `gr_direct_context_abandon_context` before dropping GPU resources. Ensure normal cleanup cannot re-enter a lost context. Rebuild resources and invalidate fully after restoration. Recheck dimensions and DPR on resize and visibility resume. Never allocate a zero-size surface.

[VERIFIED: crates/uno-gfx-skia/src/skia_software_target.rs:79-87] `read_pixels` yields `RGBA_8888` with `UNPREMUL` semantics. [ASSUMED] Use a separate 2D canvas on failure, including failure after WebGL acquisition. Keep input on a stable container. Reacquire the heap view after any allocating call, bounds-check and copy into ImageData. [CITED: [canvas context modes](https://developer.mozilla.org/en-US/docs/Web/API/HTMLCanvasElement/getContext), [loss simulation](https://developer.mozilla.org/en-US/docs/Web/API/WEBGL_lose_context)]

### 10-03 · Event-driven pump

[VERIFIED: crates/uno-host/src/lib.rs:24-31,61-66,132-148,249-282, crates/uno-dispatch/src/dispatcher_queue.rs:183-198] The roadmap's request_wake maps to `HostCallbacks` fields `wake` and `request_frame`. `pump` returns `needs_frame` and `next_wake_ns`. `Some(0)` means work pending, a later value is an absolute deadline, `None` means idle. Late repeating timers fire once per pump. [VERIFIED: crates/uno-host-win32/src/element_host.rs:149-168, crates/uno-composition/src/frame_snapshot.rs:55-89] Use `composition_target::frame` then `replay` on the browser thread.

[ASSUMED] One queued MessageChannel task for immediate wakes, one replaceable timeout for the earliest future deadline, one outstanding rAF for dirty content. Callbacks set flags and schedule asynchronously. Clear pending flags before draining so reentrant posts survive. Pump before drawing, recheck deadlines after layout and yield between turns. Pass monotonic milliseconds as f64 and convert to nanoseconds once in Rust, clamping stale rAF timestamps against the last pump. Suspend presentation when hidden, cancel stale handles and request one fresh pump and redraw on resume. No polling, sleeps, render thread or shared heap. [CITED: [rAF timing and background suspension](https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame)]

### 10-04 · DOM, text and assets

- [VERIFIED: crates/uno-host/src/input_event.rs:90-130,254-309,457-484, crates/uno-host-win32/src/element_host.rs:107-119] Route validated `InputEvent` through `window_input`. Positions are window-relative DIPs and IME ranges use UTF-16. [ASSUMED] Convert client coordinates through the canvas rect into logical dimensions, apply DPR only to backing pixels, map pointer IDs/device/buttons/pressure and both wheel axes including delta modes. Forward `PointerCancel`, `PointerCaptureLost`, `Activated`, `Deactivated`, `Resize`, `ScaleChanged`. Map key codes to VirtualKey, modifiers and repeat. Let character input come from text events once. Respect handled status and browser shortcuts.
- [VERIFIED: crates/uno-host/src/services.rs:77-113] Wire `set_pointer_capture` and `set_ime_state` to DOM capture and a focusable visually hidden textarea positioned by the caret rectangle. [ASSUMED] Focus during user interaction, keep it out of normal tab order, mirror only necessary selection state. Translate `CompositionStart`, `CompositionUpdate`, `CompositionCommit`, `CompositionCancel` and `Character`. Correlate final input with composition end, handle cancel/blur, and prevent duplicate insertion. Copy borrowed text before returning. [CITED: [capture](https://developer.mozilla.org/en-US/docs/Web/API/Element/setPointerCapture), [composition end](https://developer.mozilla.org/en-US/docs/Web/API/Element/compositionend_event)]
- [VERIFIED: crates/uno-appmodel/src/clipboard.rs:31-53, crates/uno-element/src/text_editing/mod.rs:514-539] `clipboard_get` and `clipboard_set` are synchronous. Missing host text falls back to the app buffer. [ASSUMED] Bridge trusted copy/cut/paste events through an event-scoped plain-text buffer. Read paste data before routing one core command, write selection during copy/cut, and avoid also executing the shortcut on keydown. Do not delete on denied cut or replay stale clipboard content on denied paste. For async toolbar access use a user gesture and queue completion only if focus/selection are still valid. [CITED: [Clipboard API](https://developer.mozilla.org/en-US/docs/Web/API/Clipboard_API)]
- [VERIFIED: crates/uno-host-headless/src/headless_host.rs:44-70,214-218,239-245, crates/uno-text/src/unicode_text.rs:41, tests/assets/package/README.md:23-27,39-46] Bundle `spikes/s01-skia-capi/assets/OpenSans-Regular.ttf` first, then the six `spikes/s05-text/fonts/` faces in `COMMITTED_FONTS` order via `FontSource::committed(fonts)`. Resolve `ms-appx:///Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf` separately from `tests/assets/package`. [VERIFIED: Get-FileHash against tests/golden/catalog-buttons-light-ts100-100.json and package README] All seven SHA-256 values matched, as did Fluent `2573f53b71ebee599dfc94c60e1ea848d6d20e7e777d2c65d063822850e738b6`. [ASSUMED] Preserve notices. Use a manifest-backed asset loader with next-pump completions, no host paths. Await required fonts before layout. Count all shipped bytes, including fallback fonts. Test explicit missing-font failure and actual symbol glyphs.

### 10-05 · Same catalog and deterministic comparisons

[VERIFIED: apps/catalog/build.rs:8-26, crates/uno-theme-fluent/build.rs:32-64, apps/catalog/src/shell.rs:23-49,127-166, apps/catalog/src/pages.rs:15-78] Both page and Fluent sources use `include_str!`. Reuse `shell::startup`, `navigate`, `current_page` and the embedded page registry for live navigation. [VERIFIED: apps/catalog/tests/goldens_catalog.rs:31-98,158-201,266-280] Captures instead load a page alone at `(1024.0, 720.0)`, install Fluent and settings before activation, settle, send `Activated`, then `pump_frames(30)` and drive the indicated state. The matrix is 11 × 3 themes at 100%, 11 light at 150%, 3 dark at 200% and 6 state sheets × 3 themes. [VERIFIED: Get-ChildItem tests/golden/catalog-*] 65 PNG and 65 JSON files here. Re-read after 08-59.

[ASSUMED] Share that fixture and state driver, including exact event timestamps, transparent clear, and frozen case keys. Reset module/TLS state per case. Keep real rAF for live UI, inject deterministic time for captures. [VERIFIED: crates/uno-host-headless/src/headless_host.rs:32-35,521-563] `FRAME_STEP_NS` is `16_666_667`, and `session.clear(0)` precedes replay. Capture pre-compositor RGBA or PNG before WebGL invalidation, plus visible screenshots for orientation and blank-canvas checks. Preserve alpha and avoid lossy screenshots for diffs.

[VERIFIED: .github/workflows/ci.yml:189-201,222-250, tools/xtask/src/image_diff.rs:4-15,88-129, image-diff-policy.toml:22-23, image-diff-policy-gl.toml:34-35] Windows is the gating Desktop leg. `--all` uses the default policy and committed reference sidecars. Pair mode uses the **reference's** sibling JSON when present. Start with software `channel_threshold = 4`, `max_diff_fraction = 0.0001`, GL `channel_threshold = 6`, `max_diff_fraction = 0.0007`. [ASSUMED] First pass existing Uno-to-Desktop comparisons. Then use same-commit Desktop candidates as references in separate browser pairs. Stage matching validated sidecars alongside those references for approved exclusions, preserve provenance, and fail on missing pairs, masks or extra exclusions. Measure WebGL residuals across three runs under the unchanged limits. Report failures without changing policies.

### 10-06 · Measurements and the missing browser baseline

[VERIFIED: baseline/BASELINE.md:9-18,26-33, baseline/results.json:2-21] Phase 1 measured `net10.0-desktop`, Windows x64, “warm”, publish/ZIP bytes and first frame. [VERIFIED: .planning/phases/01-spikes-baseline-and-tooling/01-CONTEXT.md:31,120] “WASM baseline (Chefs/Gallery in the browser) — Phase 10.” Carry this into 10-06 alongside the mandatory catalog CI metrics. Desktop ZIP and spike gzip are invalid browser comparators. Leave historical results intact.

[VERIFIED: baseline/run.ps1:4-18,47-48, baseline/results.json:5-7,468-473] Pinned checkouts exist locally under `X:/src/uno-rust/baseline/.work/`. Read via `git show HEAD:<project>` at the recorded SHAs. [VERIFIED: uno.chefs@d3591606 Chefs/Chefs.csproj:9-13,96-99, uno.gallery@e724bfda Uno.Gallery/Uno.Gallery.csproj:8-16,127-132] Both declare `net10.0-browserwasm` and include `InterpreterAndAOT` settings. [ASSUMED] Use clean, isolated pinned checkouts, record actual trim/AOT/profile, workload and bootstrap settings, and discover entry/assets from publish output. Try these from each respective repo root. A successful publish and measurable first application frame remain open. Record blocked cells with logs and seek disposition before claiming baseline completion.

```powershell
dotnet publish Chefs/Chefs.csproj -c Release -f net10.0-browserwasm -p:TargetFrameworkOverride=net10.0-browserwasm
dotnet publish Uno.Gallery/Uno.Gallery.csproj -c Release -f net10.0-browserwasm -p:TargetFrameworkOverride=net10.0-browserwasm
```

[ASSUMED] Serve the real release package over loopback with deterministic gzip per asset. Record raw, gzip-9, and actual encoded body bytes by navigation/resource through first catalog presentation, plus complete package totals. Include HTML, JS, Wasm, fonts and data exactly once per package, account for retries separately. Mark navigation start, fetch end, compile start/end, instantiate start/resolve, runtime ready and first **nonblank catalog** submission. Observe the next rAF as a presentation proxy, never call it GPU scanout. Keep streaming startup intact for end-to-end measurements. In a separate instrumented sample use precompiled WebAssembly.Module and time only instantiation through the Emscripten hook. Label streaming combined durations separately. For upstream apps identify the runtime module and first app content independently of splash screens. [CITED: [Module.instantiateWasm](https://emscripten.org/docs/api_reference/module.html#Module.instantiateWasm), [encodedBodySize](https://developer.mozilla.org/en-US/docs/Web/API/PerformanceResourceTiming/encodedBodySize)]

[ASSUMED] Save raw runs and median/range over five fresh profiles per cell, label warm repeats separately. Record SHA, manifest hashes, runner, tool versions, backend, viewport and cache/compression conditions. Validate finite ordered timestamps, positive bytes and observed content. Attach JSON and a table beside the preserved Phase 1 results as CI artifacts, without performance claims or invented budgets.

### 10-07 · Keep the real core linking

[VERIFIED: .github/workflows/wasm-dotnet.yml:6-12,18-53, spikes/s02-dotnet-wasm/host/Host.csproj:5-18, spikes/s02-dotnet-wasm/host/Program.cs:17-24] Today's filtered workflow builds `libuno_spike.a` via `NativeFileReference`, `WasmBuildNative` and SkiaSharp. [VERIFIED: spikes/s02-dotnet-wasm/evidence/run.log:18-23,71] `RELINK_RAN=yes`, `RUST_EH_COUNT=0` with `control call=7649`, `RESULT=PASS`. [VERIFIED: spikes/s02-dotnet-wasm/run.ps1:102-145] Its final pass checks browser markers including the panic trap. Assert relink and EH explicitly in the new job. CoreCLR remains diagnostic.

[VERIFIED: crates/uno-capi/Cargo.toml:10-26, crates/uno-capi/src/exports.rs:400-464,535-540,585-605] `crate-type = ["rlib", "staticlib", "cdylib"]`. [ASSUMED] Select only staticlib via Cargo, use the emitted archive path from build output, and point a separate minimal Mono fixture at it. Import the actual archive stem. Verify `uno_api_fingerprint` against generated metadata, `uno_init`, `uno_create`, `uno_post_release` and `uno_pump` draining to idle. [VERIFIED: crates/uno-capi/src/host_contract.rs:596-616, crates/uno-capi/src/handles.rs:248-267] Trigger wake with `uno_post` and assert its callback runs exactly once on pump. `uno_post_release` just queues a handle. Keep the original spike's bidirectional and panic checks separate. Avoid linking two Rust standard libraries in one module. Require fresh native link, one Skia archive, nonzero scanner controls, zero Rust EH instructions and no legacy EH in the final module. Expand triggers to core, lockfile, toolchain, fixture and workflow changes. Keep clean Ubuntu evidence and error logs. A hosted catalog and projection stay outside this milestone.

## Don't Hand-Roll

[ASSUMED] Keep one Skia, the existing shaping stack, window input, dispatcher, Fluent resources and image comparator. Avoid a JS catalog clone, custom scheduler inside the core, second graphics library, parallel visual tolerance engine, or threaded web runtime. Use the SDK package and Node built-ins before introducing additional tooling.

## Common Pitfalls

[ASSUMED] A successful Cargo check misses final archive resolution. A green screenshot can hide automatic raster fallback, a stalled animation or an empty surface. A successful publish can dead-strip unused Rust objects. Require link logs, backend identity, changing pixels, actual callbacks and deliberate failure controls. Refresh heap views after memory growth. Never reuse a WebGL canvas for 2D, mix desktop and browser candidate directories, or accept a missing capture as zero difference.

## Code Examples

[VERIFIED: local read-only Cargo invocation] Reproduce the current normal dependency path. Confirm the opposite link feature after 10-01. Inspect the desktop target separately because test-only dependencies can enable dynamic loading.

```powershell
cargo +nightly-2026-11-07 tree --offline --locked --target wasm32-unknown-emscripten -p catalog -p uno-capi -e normal,features -i uno-skia-sys
```

[ASSUMED] Proposed build commands from the workspace root once 10-01 supplies the target linker, flags, exports and verified archive. Keep final JS/Skia arguments off the staticlib build. Pass the release profile and target explicitly. [VERIFIED: cargo +nightly-2026-11-07 rustc --help] `--crate-type <CRATE-TYPE>` selects the output type.

```powershell
$env:CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS = '-Cpanic=abort'
cargo +nightly-2026-11-07 rustc --locked -Zbuild-std=std,panic_abort --target wasm32-unknown-emscripten --release -p uno-capi --lib --crate-type staticlib --message-format=json
# Separate process with the full target flags from 10-01, including -Cpanic=abort
cargo +nightly-2026-11-07 build --locked -Zbuild-std=std,panic_abort --target wasm32-unknown-emscripten --release -p catalog
```

[ASSUMED] Example pair after staging Desktop PNG and companion JSON under the proposed reference root. Use the same stem for both rendering modes, selecting the policy explicitly.

```powershell
$stem = 'catalog-buttons-light-ts100-100'
cargo xtask image-diff "target/browser/software/$stem.png" "target/browser/desktop/$stem.png" --policy image-diff-policy.toml --out "target/browser/diff-sw-$stem.png"
cargo xtask image-diff "target/browser/webgl/$stem.png" "target/browser/desktop/$stem.png" --policy image-diff-policy-gl.toml --out "target/browser/diff-gl-$stem.png"
```

## Validation Architecture

### Test Framework

[VERIFIED: .planning/config.json:27,52-54, .github/workflows/ci.yml:37-83,222-240] `"nyquist_validation": true`. Retain Cargo integration tests, xtask and CI. [ASSUMED] Add browser scenarios to a Node/CDP runner derived from SPIKE-03. Commands marked **new** below are a proposed CLI contract, not present-day commands. Run from repository root. Fail on browser exceptions, missing assertions, timeouts, skipped required backends and mismatched artifact identities. Capture stderr, browser version, case manifest, machine-readable counters, diagnostic PNGs and diffs on failure.

| Property | Value |
|---|---|
| Framework and config | Cargo tests, workspace `Cargo.toml`, `image-diff-policy.toml`, `image-diff-policy-gl.toml`, Node built-in test runner and real browser |
| Quick run | `cargo test -p uno-host -p uno-dispatch` plus the changed scenario below |
| Full run | `cargo test --workspace --no-fail-fast` plus blocking desktop gates and each browser/Mono row below |
| Desktop prerequisites | LFS materialized, `pwsh -File tools/fetch-skia.ps1`, same commit and manifest as browser |

### Phase Requirements → Test Map

[ASSUMED] Each row is a proposed mandatory check. SC numbers refer to [VERIFIED: .planning/ROADMAP.md:668-671] the four Phase 10 success criteria.

| Plan / requirement | Type and command | Observable pass condition |
|---|---|---|
| 10-01 APP-06 SC1 | Link + package, **new** `pwsh -File tools/wasm/build.ps1 -Mode Adapter -TimeoutSec 1200` then Release and link per 10-VALIDATION, `cargo xtask skia-gate`, repeat target tree above | Decode fresh Desktop Buttons and reject a solid PNG. Require dynamic Desktop and static browser builds. Run standalone adapter_smoke under Node with five checked groups and terminal success, avoiding libtest subprocesses. Archive hash, compiler flags and link map recorded. Real factory draws, decodes PNG/JPEG and loads a font. Boot over ordinary HTTP without COOP/COEP. Assert crossOriginIsolated false, ordinary nonshared Wasm memory, no pthread flags, helper workers or secondary Skia. Fail a deliberately wrong archive. |
| 10-02 APP-06 SC1 | Browser, **new** `node tools/wasm/test.mjs surface` | Require WebGL2/Ganesh and forced raster separately. Check changing pixels on rAF, orientation, resize/DPR, nonblank content. Disable WebGL then simulate failure after acquisition. Force WEBGL_lose_context, verify fallback, restore on event, redraw and interact with preserved state. A skipped loss test or GL run reporting raster fails. |
| 10-03 APP-06 SC1 | Unit + browser, **new** `node tools/wasm/test.mjs pump`, `cargo xtask core-purity` | Burst posts coalesce, nested posts run later exactly once, earlier deadline replaces later, idle has no pump loop. Hide then show a real tab, observe visibility events, no timer catch-up storm, one resumed animation stream and responsive input. Check a heartbeat during interaction and no blocking waits. |
| 10-04 APP-06 SC2 | Browser + oracle, **new** `node tools/wasm/test.mjs input-fonts`, `cargo test -p uno-text --test shaping_corpus` | Click, drag outside, capture loss, touch/cancel, wheel, Tab/Shift+Tab, key repeat, shortcuts, selection, external clipboard, denied access, IME update/commit/cancel/blur and emoji at two DPRs. Assert resulting control values and focus, no double insertion. Compare font hashes, glyph IDs, UTF-16 clusters, advances, wrap points, baseline and icon coverage to Desktop. |
| 10-05 TOOL-03 SC3 | Desktop + real browser, `cargo test -p catalog --test catalog_pages --test catalog_a11y --test catalog_live_win32 --test golden_sidecars --test goldens_catalog`, **new** `node tools/wasm/test.mjs catalog --case ci --timeout-ms 5400000` | Windows suite, existing oracle gate and full matched set on both browser backends. Navigate all pages in live shell, toggle themes and text size. Emit pair reports per case. Corrupt one candidate to prove rejection. |
| 10-06 APP-06 SC4 | CI release, **new** `node tools/wasm/test.mjs measure` | Per-run timings, encoded download totals and comparable metadata retained alongside Phase 1. Reject missing assets, blank startup, invalid timing or mixed builds. Identify blocked upstream cells explicitly. No comparative claims. |
| 10-07 APP-06 SC4 | Clean Ubuntu relink, **new** `pwsh -File tools/wasm/check-dotnet.ps1 -Case All -TimeoutSec 3000`, existing `pwsh -File spikes/s02-dotnet-wasm/run.ps1` in disposable checkout | Link actual core and run Mono page in Chrome. Require real fingerprint, round trip, wake/pump, EH controls and fresh relink evidence. Keep native references and generated production P/Invokes in a fresh control build. Substitute a valid same-stem empty archive and require an unresolved imported `uno_*` symbol at native link. Preserve separate spike panic check. |

### Sampling Rate

- **Per task commit** [ASSUMED] Quick tests plus affected target build and scenario. During early work use a minimal production-adapter page until the catalog is wired.
- **Per wave merge** [ASSUMED] Run all available preceding rows, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask template-contract --check`, `cargo xtask size` and existing tracker and purity gates. Regenerate all Desktop candidates with CI's headless and hello golden commands before `cargo xtask image-diff --all`.
- **Phase gate** [ASSUMED] Full suite, mandatory Windows parity and Ubuntu browser/Mono runs, all seven rows and manual evidence before verification. Recheck after any toolchain, font or case change.

### Wave 0 Gaps

- [ ] [ASSUMED] Reconfirm Phase 8 closure, final matrix and dependency approvals. Define runner entry points and evidence schema before their consuming tasks. Each plan supplies its failing probe and passing implementation together.
- [ ] [ASSUMED] Establish a deterministic Desktop metrics export. [VERIFIED: crates/uno-text/tests/shaping_corpus.rs:1-3] “40/40 with no tolerance” applies to shaping. Require exact discrete results. Require exact layout comparisons, measure repeatability and escalate discrepancies with raw DIP deltas. Pixel thresholds do not specify a font metric tolerance.
- [ ] [ASSUMED] Prove Chromium WebGL availability on the selected CI machine. Log renderer including software-backed WebGL. Require a real GPU smoke check if the runner emulates GL. Manual checks cover physical IME candidates and caret placement, OS clipboard permissions, real tab resume and focus restoration. Synthetic composition alone is insufficient.
- [ ] [ASSUMED] Extend CI triggers, arrange same-commit Windows candidate transfer, separate cold measurements from capture mode and retain artifacts even on failure. Resolve pinned upstream publish failures independently.

## Security Domain

[VERIFIED: .planning/config.json:52-54] `"security_asvs_level": 1`, `"security_block_on": "high"`. [CITED: [OWASP ASVS](https://owasp.org/www-project-application-security-verification-standard/)] [ASSUMED] Apply input validation, web frontend, configuration and data protection checks to this static app. Validate lengths, bounds, Unicode, dimensions and pointer ownership before FFI. Allow-list packaged resources, reject traversal and avoid HTML injection. Keep CDP loopback-only and test hooks out of public builds. Use dummy passwords and synthetic clipboard values, redact text from diagnostics, and test denial paths. Verify package provenance and use read-only CI permissions. No authentication backend is proposed.

## State of the Art

[VERIFIED: SPIKE-REPORT.md:131-135, docs/adr/0002-wasm-scope.md:16-26] The selected route is one libSkiaSharp C API and Rust-owned Emscripten with a separate Mono compatibility check. Prior exploratory stack alternatives are superseded for this phase.

## Assumptions Log

| Assumption | Confidence | Confirmation |
|---|---|---|
| [ASSUMED] Proposed host layout, build commands and CDP driver are sufficient | MEDIUM | Approve structure, run 10-01 and 10-02 on clean runners |
| [ASSUMED] Browser font and GPU differences fit Desktop thresholds | LOW | Repeat exact metric checks and paired captures under unchanged policies |
| [ASSUMED] Both pinned upstream releases publish and expose meaningful browser timing boundaries | LOW | Test clean publishes and inspect startup traces in 10-06 |
| [ASSUMED] Current core staticlib relinks under the installed workload revision | LOW | Run 10-07 independently of the spike |

## Planning dispositions and outstanding execution checks

ADR 0002 remains in force. No Phase 10 implementation can begin until Phase 8 passes verification and the final inventory is frozen.

| Topic | Planning disposition | Evidence still required |
|---|---|---|
| Structure | 10-01 proposes a host crate, standalone smoke binary, local edges, lock delta, tooling and isolated Mono fixture. | Owner approval remains pending before structural edits. |
| Playwright | 10-05 keeps the Ubuntu Chromium, Firefox and WebKit runs mandatory. CDP can proceed independently once approved structure exists. | Separate owner approval for exact dependency, lock and downloads remains pending. Require provenance and actual engine reports for sign-off. |
| GPU | 10-02 and 10-05 require distinct raster and WebGL2 runs with context loss and recovery. | Record actual CI renderer. If emulated, repeat recovery and interaction on physical hardware. Missing evidence blocks completion. |
| Metrics | 10-04 requires exact discrete and numeric equality to Desktop. 10-05 keeps both existing pixel policies. | Capture repeats and raw differences. Escalate any mismatch for diagnosis without altering thresholds or exclusions. |
| Upstream publications | 10-06 attempts both pinned applications independently and keeps Phase 1 data intact. | Preserve failure logs and escalate blocked cells to the owner. No exception is approved. Incomplete evidence fails the gate. |

## Sources

- **Primary** [VERIFIED: repository and local probes] Line citations above are relative to the reviewed commit, with sibling filenames relative to the same source directory. Tool and archive probes are local observations. Phase 1 logs are historical evidence.
- **Secondary** [CITED: Emscripten, MDN and OWASP documentation linked inline] Current documentation explains mechanisms. Check version-sensitive flags against the actual pinned pack.
- **Unproven** [ASSUMED] Proposed harnesses, commands and runtime outcomes require implementation validation.

## Metadata

Research date 2026-12-20. Refresh at Phase 8 closure or before execution if pins or catalog fixtures change. No builds, test suites, browser sessions or package installations were run for this planning-only report.

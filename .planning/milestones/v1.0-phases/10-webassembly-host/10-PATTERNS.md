# Phase 10 WebAssembly Host - Pattern Map

**Mapped** 2026-12-20 at `f4c6ad7` · **Files analyzed** 50 proposed targets (33 new, 17 modified) · **Analogs found** 47/50 (22 exact, 18 role matches, 7 partial).

The roadmap assigns APP-06 to 10-01 through 10-04, 10-06 and 10-07, and TOOL-03 to 10-05. The accepted path is a Rust-owned, single-threaded Emscripten catalog plus a separate Mono relink check. SPIKE-02 passed. No rescope is due. Phase 8 verification still says `gaps_found` at this revision. Recheck closure and the final case inventory before execution. Phase 9 is independent.

## File Classification

Proposed file boundaries follow `10-RESEARCH.md` and `.planning/ROADMAP.md:663–686`. There is no Phase 10 CONTEXT. The roadmap names responsibilities, and the research suggests the CLI paths. Other new paths here are planning choices subject to structure and dependency approval. Paths are repository-relative. N means create, M means modify. Owners are plan suffixes in order of handoff. E means the same role and flow, R a role match, P a partial example and — a missing browser pattern. A match identifies code to reuse, without implying a successful browser run.

| Owner | New/modified file | Role | Data flow | Closest tracked analog | Match |
|---|---|---|---|---|---|
| 01 | M `Cargo.toml` | config | dependency resolution | `Cargo.toml:3,41,48–49` | E |
| 01 | M `Cargo.lock` | config | generated graph | `Cargo.lock:2162–2178` | E |
| 01 | N `crates/uno-host-wasm/Cargo.toml` | config | dependency resolution | `crates/uno-host-headless/Cargo.toml:1–24` | E |
| 01→04 | N `crates/uno-host-wasm/src/lib.rs` | component | event-driven | `crates/uno-host-win32/src/lib.rs:8–26` | R |
| 01→04 | N `crates/uno-host-wasm/src/host.rs` | controller | event-driven | `crates/uno-host-headless/src/headless_host.rs:409–446` | R |
| 01→05 | M `apps/catalog/Cargo.toml` | config | dependency resolution | `apps/catalog/Cargo.toml:22,31–37` | E |
| 01→05 | M `apps/catalog/src/main.rs` | controller | startup | `apps/catalog/src/main.rs:92–106,169–185` | R |
| 01 | M `apps/catalog/src/settings.rs` | service | event-driven | `crates/uno-host-headless/src/headless_host.rs:269–276` | E |
| 01 | M `crates/uno-gfx-skia/Cargo.toml` | config | dependency resolution | `apps/catalog/Cargo.toml:31–33` | R |
| 01 | M `crates/uno-gfx-skia/src/lib.rs` | provider | request-response | `crates/uno-gfx-skia/src/lib.rs:31–44` | R |
| 01 | M `crates/uno-gfx-skia/src/skia_handles.rs` | provider | FFI lifetime | `crates/uno-gfx-skia/src/skia_handles.rs:20–40,177–180` | R |
| 01→02 | N `crates/uno-gfx-skia/src/skia_static.rs` | adapter | FFI calls | `crates/uno-skia-sys/src/bindings_static.rs:2992,5896` | P |
| 01→02 | M `crates/uno-gfx-skia/src/skia_drawing_factory.rs` | provider | request-response | `crates/uno-gfx-skia/src/skia_drawing_factory.rs:37–54,69–83` | E |
| 01 | M `crates/uno-gfx-skia/src/skia_font_provider.rs` | provider | request-response | `crates/uno-gfx-skia/src/skia_font_provider.rs:28–41` | R |
| 01 | M `crates/uno-gfx-skia/src/skia_image_decoder.rs` | service | bytes → image | `crates/uno-gfx-skia/src/skia_image_decoder.rs:23–36` | E |
| 01 | M `crates/uno-gfx-skia/src/skia_font.rs` | adapter | font → metrics | `crates/uno-gfx-skia/src/skia_font.rs:49–51,65–67` | E |
| 01 | M `crates/uno-gfx-skia/src/skia_drawing_session.rs` | adapter | draw stream | `crates/uno-gfx-skia/src/skia_drawing_session.rs:56–63` | E |
| 01→04 | N `tools/wasm/build.ps1` | utility | batch / file I/O | `spikes/s03-rust-wasm/run.ps1:14–48` | R |
| 01 | N `tools/wasm/em-link.cmd` | utility | process launch | `spikes/s03-rust-wasm/em-link.cmd:8–13` | E |
| 01 | N `tools/wasm/em-link.sh` | utility | process launch | `spikes/s03-rust-wasm/em-link.cmd:8–13` | P |
| 01 | N `apps/catalog/web/index.html` | component | startup | `spikes/s03-rust-wasm/web/index.html:5–12` | E |
| 01→04→05 | N `apps/catalog/web/bootstrap.js` | controller | startup | `spikes/s03-rust-wasm/web/index.html:9` | R |
| 01 | N `tools/wasm/test.mjs` | test runner | HTTP / CDP | `spikes/s03-rust-wasm/serve.mjs:9–35,68–81,102–111,133–139` | R |
| 01 | N `tools/wasm/scenarios/link.mjs` | test | link / browser | `spikes/s03-rust-wasm/run.ps1:89–105` | P |
| 01→02→05 | N `crates/uno-host-wasm/src/surface.rs` | component | snapshot → pixels | `crates/uno-host-win32/src/surfaces.rs:342–356` | R |
| 01→02 | N `apps/catalog/web/surface.js` | component | rAF / presentation | `spikes/s03-rust-wasm/web/glue.js:22–38` | R |
| 02 | M `crates/uno-gfx-skia/src/skia_gl_target.rs` | adapter | GPU lifetime | `crates/uno-gfx-skia/src/skia_gl_target.rs:58–82,126–209` | R |
| 02 | N `tools/wasm/scenarios/surface.mjs` | test | loss / recovery | `spikes/s03-rust-wasm/web/glue.js:11–35` | P |
| 01→03→05 | N `crates/uno-host-wasm/src/pump.rs` | controller | event-driven | `crates/uno-host-win32/src/host.rs:297–310` | R |
| 01→03 | N `apps/catalog/web/pump.js` | service | deadline → task | — | — |
| 03 | N `tools/wasm/scenarios/pump.mjs` | test | event-driven | `crates/uno-dispatch/tests/dispatch.rs:394–410` | P |
| 04 | N `apps/catalog/web/input.js` | adapter | DOM → host | — | — |
| 04 | N `crates/uno-host-wasm/src/input.rs` | adapter | events → root | `crates/uno-host-win32/src/element_host.rs:107–119` | E |
| 04 | N `crates/uno-host-wasm/src/host_services.rs` | service | host callbacks | `crates/uno-host-win32/src/host_services.rs:403–419` | E |
| 04 | N `crates/uno-host-wasm/src/assets.rs` | provider | bytes / queued completion | `crates/uno-host-headless/src/headless_host.rs:47–70,239–262,280–299` | R |
| 04 | N `apps/catalog/tests/browser_metrics.rs` | test | Desktop → data | `crates/uno-text/tests/corpus_metrics.rs:72–94` | R |
| 04 | N `tools/wasm/scenarios/input-fonts.mjs` | test | input / parity | `crates/uno-host-headless/src/input.rs:198–206,322–369` | P |
| 05 | N `apps/catalog/src/browser.rs` | controller | startup / navigation | `apps/catalog/src/main.rs:92–102` | R |
| 05 | N `apps/catalog/src/capture.rs` | model / driver | cases → input | `apps/catalog/tests/goldens_catalog.rs:31–98,106–201` | E |
| 05 | M `apps/catalog/tests/goldens_catalog.rs` | test | cases → PNG | `apps/catalog/tests/goldens_catalog.rs:10–18,266–280` | E |
| 05 | N `tools/wasm/scenarios/catalog.mjs` | test | capture → diff | `tools/xtask/src/image_diff.rs:88–129` | P |
| 05→06 | M `.github/workflows/ci.yml` | config | CI artifacts | `.github/workflows/ci.yml:189–201,222–258` | E |
| 06 | N `tools/wasm/publish-baseline.ps1` | utility | batch / publish | `baseline/run.ps1:8–18,46–49` | R |
| 06 | N `tools/wasm/scenarios/measure.mjs` | test | browser → metrics | — | — |
| 07 | N `tools/wasm/check-dotnet.ps1` | utility | build / verify | `spikes/s02-dotnet-wasm/run.ps1:41–49,77–144` | E |
| 07 | N `tools/wasm/dotnet/Host.csproj` | config | native link | `spikes/s02-dotnet-wasm/host/Host.csproj:4–19` | E |
| 07 | N `tools/wasm/dotnet/Program.cs` | test | ABI round trip | `spikes/s02-dotnet-wasm/host/Program.cs:17–48` | E |
| 07 | N `tools/wasm/dotnet/wwwroot/index.html` | component | load / status | `spikes/s02-dotnet-wasm/host/wwwroot/index.html:6–9` | E |
| 07 | N `tools/wasm/dotnet/wwwroot/main.js` | controller | boot / markers | `spikes/s02-dotnet-wasm/host/wwwroot/main.js:24–30` | E |
| 07 | M `.github/workflows/wasm-dotnet.yml` | config | CI relink | `.github/workflows/wasm-dotnet.yml:6–15,18–53` | E |

Generated outputs stay outside the source list. Produce the deployable HTML, JS, Wasm, assets and hash manifest under a build output directory. Keep the link map, test builds, metrics JSON, table, logs, paired PNGs and diffs separate from that package. Preserve the tracked spike evidence, Phase 1 baseline, generated bindings, policies and oracle files.

## Pattern Assignments

### 10-01 · Package the real graphics path and establish the host interfaces

**Workspace and catalog.** The root already includes `crates/*`. Register the workspace dependency beside the other hosts, regenerate the lockfile once, and use the headless manifest's workspace imports and lints. The target split belongs in the catalog and graphics manifests. Make headless a non-Emscripten dependency, preserve Win32 and select the browser host with `cfg(target_os = "emscripten")`. Gate CLI parsing, file output and the non-Windows error branch. Retain the root, factory, queue and callbacks after startup returns to JS. Use a small platform module boundary like the Win32 crate. Keep pure logic testable on Desktop.

`apps/catalog/Cargo.toml:31–33`

```toml
[target.'cfg(windows)'.dependencies]
uno-host-win32.workspace = true
uno-composition.workspace = true
```

`crates/uno-host-win32/src/lib.rs:8–12`

```rust
#![cfg(windows)]

mod element_host;
mod host;
pub mod host_services;
```

`crates/uno-host-headless/src/headless_host.rs:429–431`

```rust
uno_element::window::install_window_factory();
install_image_decoder(factory.create_image_decoder());
uno_imaging::set_display_scale(f64::from(scale));
```

Use the root setup in `crates/uno-host-headless/src/headless_host.rs:409–431` with real browser callbacks, logical size, scale and stable window token. The settings dependency survives removing the CLI. Replace the headless-only call at `apps/catalog/src/settings.rs:109` with the same operations through the catalog's existing dependencies. Keep the palette and current-selection update.

`crates/uno-host-headless/src/headless_host.rs:273–275`

```rust
uno_styling::install_system_settings(settings);
uno_styling::notify_system_settings_changed();
uno_text::set_text_scale_factor(text_scale);
```

**Static dispatch.** The root disables sys defaults at `Cargo.toml:41`, but the graphics manifest explicitly enables dynamic. Select only `static-link` for Emscripten and only `dynamic` elsewhere. Compare normal target feature graphs separately from test dependencies. Keep the existing sys crate and generated bindings unchanged.

`crates/uno-gfx-skia/Cargo.toml:11–12`

```toml
uno-gfx.workspace = true
uno-skia-sys = { workspace = true, features = ["dynamic"] }
```

`crates/uno-skia-sys/src/lib.rs:14–15`

```rust
#[cfg(all(feature = "dynamic", feature = "static-link"))]
compile_error!("features `dynamic` and `static-link` are exclusive");
```

`crates/uno-gfx-skia/src/skia_handles.rs:26–30`

```rust
pub(crate) fn load(path: impl AsRef<OsStr>) -> Result<Arc<Self>, GfxError> {
    let path = path.as_ref();
    let sk = sys::load(path)
        .map_err(|e| GfxError::LibraryLoad(format!("{}: {e}", path.to_string_lossy())))?;
    Ok(Arc::new(Self { sk }))
```

`crates/uno-skia-sys/src/bindings_static.rs:2992`

```rust
pub fn sk_font_get_metrics(font: *const sk_font_t, metrics: *mut sk_fontmetrics_t) -> f32;
```

`crates/uno-gfx-skia/src/skia_font.rs:50`

```rust
lib.sk.sk_font_get_metrics(font.raw(), &mut metrics);
```

Introduce a private target-selected type behind `SkiaLibrary.sk`. Desktop retains the loaded table and its lifetime. For static builds forward the used method signatures to the free functions. Keep the adapter narrow so unused symbols can be stripped. Point the explicit `SkiaSharp` imports and return types in handles, font and drawing session at the shared type. Preserve `nn` and `GfxError` checks. Include destruction paths such as the following.

`crates/uno-gfx-skia/src/skia_handles.rs:179`

```rust
unsafe { self.lib.sk.sk_paint_delete(self.raw) };
```

Guard path-based constructors and both default lookups. Supply static factory and font-provider creation, reuse the factory's decoder backed by the same library, and keep the existing desktop APIs. Cover recording, sessions, images, filters and drop through that shared dispatch. Have 10-02 extend the adapter for WebGL. A flag change alone leaves `sys::load`, `locate_library` and the named table type unavailable on the static branch.

`crates/uno-gfx-skia/src/skia_image_decoder.rs:23–26`

```rust
impl SkiaImageDecoder {
    pub(crate) fn new(lib: Arc<SkiaLibrary>) -> Self {
        Self { lib }
    }
```

**Build and probe.** Use ADR 0002 lines 18–26 and 35–44 for both legs. Explicitly select `nightly-2026-11-07`, `rust-src`, `wasm32-unknown-emscripten`, `-Zbuild-std=std,panic_abort` and target-scoped `-Cpanic=abort`. Leave Desktop stable. Resolve the .NET 6.0.2 Emscripten pack per SDK root and RID, verify its revision against the pin, and use a job-local cache. Forward arguments and exit status on each OS. The Windows quoting workaround is specific to the pack. The spike's excluded directory does not configure workspace builds.

`spikes/s03-rust-wasm/em-link.cmd:12–13`

```bat
"%PY%" "%SDK%\emscripten\em++.py" %*
exit /b %ERRORLEVEL%
```

`spikes/s03-rust-wasm/.cargo/config.toml:13–17`

```toml
"-Cpanic=abort",
"-Clink-arg=-fwasm-exceptions",
"-Clink-arg=-sWASM_LEGACY_EXCEPTIONS=0",
"-Clink-arg=-sALLOW_MEMORY_GROWTH=1",
"-Clink-arg=-sSTACK_SIZE=5MB",
```

`spikes/s03-rust-wasm/run.ps1:23–24`

```powershell
& dotnet nuget verify --all $nupkg 2>&1 | Tee-Object -FilePath $log -Append
if ($LASTEXITCODE -ne 0) { Log 'NUPKG VERIFICATION FAILED'; exit 1 }
```

Verify the nupkg before extraction and check the cached archive digest from research §10-02. Link exactly one SkiaSharp 4.159.0 `6.0.2/st,simd/libSkiaSharp.a`. Add `-sSUPPORT_LONGJMP=wasm` before decoding and `-sMAX_WEBGL_VERSION=2` for 10-02. Set up exports and JS registration once, limited to required functions and heap access. Keep final app link flags out of the Mono staticlib build. Require real drawing, shaping, PNG and JPEG decoding over plain HTTP with nonshared memory, no isolation requirement or workers, and a negative archive test.

**Browser bootstrap and tests.** Set up the module before loading generated glue and await readiness. Keep a minimal production raster draw and single dispatcher turn functional in 10-01. Use the spike's entry shape without copying raw sys calls into the host.

`spikes/s03-rust-wasm/web/index.html:9`

```html
var Module = { onRuntimeInitialized: function () { startFrames(); } };
```

`spikes/s03-rust-wasm/src/main.rs:48–49`

```rust
#[unsafe(no_mangle)]
pub extern "C" fn uno_frame(ts: f64) -> u32 {
```

`spikes/s03-rust-wasm/serve.mjs:138–139`

```js
await send('Page.enable');
await send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
```

Use Node built-ins, loopback only, disposable profiles, Wasm MIME type, bounded waits and the frame acknowledgment at `spikes/s03-rust-wasm/serve.mjs:107–110`. Omit the spike's GPU-disable option on GL runs. Make `node tools/wasm/test.mjs <scenario>` dispatch to separate scenario modules with a fixed accepted name set. Reject exceptions, timeouts, missing assertions, mismatched builds and skipped mandatory backends. Record browser, renderer and failure evidence. Track the ADR's Ubuntu Playwright run and other engines separately pending approval. CDP covers Chromium only.

### 10-02 · Present one snapshot through two independently verified backends

**WebGL.** Create and make current one Emscripten WebGL2 context per GL canvas. Request stencil, start without MSAA and pass measured backing size, FBO, samples and stencil bits. The desktop constructor assembles desktop GL at `crates/uno-gfx-skia/src/skia_gl_target.rs:63–82`. Reuse validation, reference handling and Ganesh creation. Try the archive's native interface, then the WebGL assembler at `crates/uno-skia-sys/src/bindings_static.rs:1606` with the Emscripten resolver if needed.

`crates/uno-skia-sys/src/bindings_static.rs:1585`

```rust
pub fn gr_glinterface_create_native_interface() -> *const gr_glinterface_t;
```

`crates/uno-gfx-skia/src/skia_gl_target.rs:173–174`

```rust
sys::gr_surfaceorigin_t_BOTTOM_LEFT_GR_SURFACE_ORIGIN,
sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
```

`crates/uno-host-win32/src/surfaces.rs:353–355`

```rust
session.clear(background);
replay_snapshot(snapshot, session);
self.gl.flush();
```

Skip zero dimensions, cap allocations and rebuild on resize or DPR change. Snapshot replay already scales drawing at `crates/uno-composition/src/frame_snapshot.rs:55–60`. Check orientation with asymmetric pixels. Capture via `SkiaGlTarget::encode_png` before buffer discard (lines 93–123).

**Loss and raster.** Normal destruction releases GPU resources at `crates/uno-gfx-skia/src/skia_gl_target.rs:198–209`. On loss prevent default, stop GL work and abandon before dropping dependent resources. Guard normal release against running on a lost context and unref once. Preserve the live tree and event container, present raster on a separate 2D canvas, then recreate GPU state and redraw on restoration.

`crates/uno-skia-sys/src/bindings_static.rs:1509`

```rust
pub fn gr_direct_context_abandon_context(context: *mut gr_direct_context_t);
```

`crates/uno-gfx-skia/src/skia_software_target.rs:84–85`

```rust
colorType: sys::sk_colortype_t_RGBA_8888_SK_COLORTYPE,
alphaType: sys::sk_alphatype_t_UNPREMUL_SK_ALPHATYPE,
```

`spikes/s03-rust-wasm/web/glue.js:25–27`

```js
var bytes = Module.HEAPU8.subarray(ptr, ptr + w * h * 4);
img.data.set(bytes);
ctx.putImageData(img, 0, 0);
```

Use `read_pixels()` for straight RGBA. Refresh the heap view after allocations and check dimensions, byte length and range before copying. The spike proves raster only. In `surface` require changing nonblank pixels, forced raster, GL failure before and after acquisition, resize, loss via `WEBGL_lose_context`, restoration and preserved interaction. Fail a silent fallback on the GL leg. Record emulated GL and retain a real GPU smoke check.

### 10-03 · Translate dispatcher decisions into browser wakeups

`crates/uno-host/src/lib.rs:28–32`

```rust
pub struct HostCallbacks {
    pub ctx: *mut c_void,
    pub wake: extern "C" fn(*mut c_void),
    pub request_frame: extern "C" fn(*mut c_void),
}
```

`crates/uno-dispatch/src/dispatcher_queue.rs:183–188`

```rust
pub fn pump(&self, now_ns: u64) -> Result<PumpResult, DispatchError> {
    let due = self.with_dispatcher(|d| d.take_due(now_ns))?;
    let needs_frame = due.run();
    let next_wake_ns = self.with_dispatcher(|d| d.next_wake())?;
    Ok(PumpResult { needs_frame, next_wake_ns })
}
```

`crates/uno-host-win32/src/host.rs:303–308`

```rust
if result.needs_frame
    && let Some(window) = &self.window
{
    window.request_redraw();
}
arm_timer(now, result.next_wake_ns);
```

The drain releases its borrow before callbacks run. Preserve this property across JS calls, clear pending flags before draining and never pump synchronously inside a wake. The queue signals an empty-to-nonempty transition at `crates/uno-host/src/lib.rs:140–149`. Adding a timer at lines 218–225 just inserts it. Recheck `next_wake()` after input, pump and layout, including when an earlier deadline replaces a later one.

| Decision | Browser action |
|---|---|
| `Some(0)` or already due | Coalesce one MessageChannel turn, yielding between drains |
| Future absolute ns | Replace the single timeout using remaining time against the same monotonic clock |
| `None` | Cancel stale timeout and stay idle |
| `request_frame`, dirty layout or `needs_frame` | Ask the 10-02 surface for one rAF |
| Hidden → visible | Cancel stale handles, recheck size, scale and deadlines, pump and invalidate once |

Convert browser milliseconds once to nanoseconds, clamping stale frame timestamps. At rAF, pump before taking a fresh snapshot. Let 10-02 replay it. Avoid copying the Win32 render thread or headless run-until-idle loop. Late timers already skip missed ticks at `crates/uno-host/src/lib.rs:257–265`.

`crates/uno-host-win32/src/element_host.rs:167`

```rust
composition_target::frame(&self.root, &self.factory, now_ns).map_err(|e| e.to_string())
```

`crates/uno-dispatch/tests/dispatch.rs:405–410`

```rust
assert!(queue.try_enqueue(DispatcherQueuePriority::Low, record, ctx));
assert_eq!(queue.next_wake(), Some(0), "pending work");
queue.pump(0).unwrap();
assert_eq!(queue.next_wake(), Some(100_000_000));
timer.stop().unwrap();
assert_eq!(queue.next_wake(), None, "idle again");
```

Extend these assertions in `pump` with burst posts, nested posts exactly once on a later turn, earlier timers, idle counters and a real tab hide/show with one resumed stream and a responsive heartbeat.

### 10-04 · Route DOM events and supply assets

**Input and services.** Normalize client coordinates through the stable container rect into DIPs. Keep DPR in backing dimensions. Map device, ID, buttons, pressure, both wheel axes and delta modes, pointer capture/loss/cancel, activation, resize and scale. Validate finite dimensions, enum values, text lengths and UTF-16 ranges via `crates/uno-host/src/input_event.rs:315–457,491–502`. Use handled status to preserve browser shortcuts.

`crates/uno-host-headless/src/input.rs:199–202`

```rust
let mut event = InputEvent::new(kind, timestamp_ns)
    .with_pointer(self.pointer_id, self.device, x, y)
    .with_flags(flags)
    .with_wheel_delta(wheel_delta);
```

`crates/uno-host-win32/src/element_host.rs:112–117`

```rust
let result = window_input(&self.root, event).map_err(|e| e.to_string())?;
if matches!(event.kind, InputKind::Resize | InputKind::ScaleChanged)
    && event.scale.is_finite()
    && event.scale > 0.0
{
    uno_imaging::set_display_scale(event.scale);
```

`crates/uno-host-win32/src/host_services.rs:405–411`

```rust
size: HOST_SERVICES_SIZE,
abi_version: HOST_SERVICES_ABI_VERSION,
ctx: std::ptr::null_mut(),
request_frame: Some(request_frame),
set_cursor: Some(on_set_cursor),
set_pointer_capture: Some(on_pointer_capture),
set_ime_state: Some(on_set_ime_state),
```

`crates/uno-host-win32/src/ime.rs:487–489`

```rust
} => InputEvent::new(InputKind::CompositionUpdate, timestamp_ns)
    .with_text(text)
    .with_caret(*caret_start, *caret_len)
```

Follow `crates/uno-host-win32/src/key_map.rs:270–304,328` for VirtualKey, modifiers, repeat and separate character events. Use a focusable, visually hidden textarea outside the normal tab order at the IME caret. Correlate composition end and final text input. Emit one commit or cancel, handle blur, and copy borrowed text before returning. The callback contracts at `crates/uno-host/src/services.rs:89–113` include synchronous clipboard get/set. Stage trusted clipboard text for one command. On denial, block destructive cut or stale paste before routing. Avoid double execution from keydown. Recheck selection and focus on asynchronous completion.

`crates/uno-appmodel/src/clipboard.rs:44–46`

```rust
let Some(text) = uno_host::services::clipboard_get() else {
    return view;
};
```

**Two asset paths.** Package the ordered seven faces from `crates/uno-host-headless/src/headless_host.rs:47–55` (Open Sans, Noto Sans, Arabic, Devanagari, SC, Thai, Color Emoji). Verify hashes, notices and nonempty bytes before layout. The committed source silently skips empty faces at `crates/uno-text/src/font_source.rs:76–89`. Include the separate Fluent font under `tests/assets/package/Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf` at its matching package URI. Preserve scale variants and allow-list normalized package paths.

`crates/uno-host-headless/src/headless_host.rs:67–69`

```rust
reset_font_cache();
install_font_provider(Arc::new(provider));
install_font_source(FontSource::committed(fonts));
```

`crates/uno-host-headless/src/headless_host.rs:284–286`

```rust
install_asset_loader(AssetLoader::new(std::ptr::null_mut(), load_package_asset));
if !PACKAGE_FONTS_INSTALLED.with(|installed| installed.replace(true)) {
    install_package_bytes_provider(std::ptr::null_mut(), package_font_bytes);
```

`crates/uno-imaging/src/package_provider.rs:25`

```rust
pub type PackageBytesFn = fn(ctx: *mut c_void, path: &PackagePath) -> Option<&'static [u8]>;
```

`crates/uno-host-headless/src/headless_host.rs:251–254`

```rust
COMPLETIONS.with(|completions| completions.borrow_mut().push((request_id, result)));
if let Some(queue) = DispatcherQueue::get_for_current_thread() {
    queue.try_enqueue(DispatcherQueuePriority::Normal, complete_package_loads, std::ptr::null_mut());
}
```

The synchronous font lookup at `crates/uno-text/src/font_details_cache.rs:298–305` needs module-lifetime bytes for first layout. Images use `request_path(request_id)` and queued `complete_load` at `crates/uno-imaging/src/asset_loader.rs:196,220`. Preserve next-pump semantics without reading desktop files.

**Metrics and input evidence.** Use the same cases and settings in the Desktop export and browser probe. Keep the existing shaping and layout oracles intact.

`crates/uno-text/tests/corpus_metrics.rs:74–77`

```rust
reset_font_cache();
install_font_provider(provider());
let mut source = committed_source();
let scenes = load_scenes();
```

`crates/uno-text/tests/shaping_corpus.rs:120–123`

```rust
assert_eq!(
    actual.clusters[index], glyph.cluster_utf16,
    "{id}[{index}]: UTF-16 cluster"
);
```

Require matching hashes, glyph IDs, UTF-16 clusters, advances, wrap points, baseline and icon coverage. Start exact, measure repeatability before proposing a DIP tolerance. Exercise missing fonts, two DPRs, capture outside bounds, touch/cancel, wheel, keyboard traversal and repeat, focus and values, clipboard denial, composition, emoji and blur in `input-fonts`. Verify physical IME placement and OS permissions manually as well.

### 10-05 · Share catalog code and compare equivalent scenes

**Live app.** Keep the catalog as the only app binary. After services and fonts are ready, install `shell::startup()?` as content and navigate via `shell::navigate`. Verify `shell::current_page` after interaction. Reuse `apps/catalog/src/shell.rs:38–56,127–163`, the embedded registry and the Settings path. The build scripts already embed the page and Fluent sources (`apps/catalog/build.rs:21–26`, `crates/uno-theme-fluent/build.rs:64`). Exercise the ten families plus Settings, theme changes and text scaling through the live shell.

`apps/catalog/src/pages.rs:33–35`

```rust
pub fn all_pages() -> impl Iterator<Item = &'static str> {
    FAMILIES.iter().copied().chain(std::iter::once("Settings"))
}
```

`apps/catalog/src/main.rs:96–100`

```rust
host.set_content(shell::startup()?).map_err(|e| e.to_string())?;
shell::navigate(first_page(options))?;
if let Some(chosen) = &options.settings {
    settings::apply(chosen);
}
```

**Captures.** Extract the case matrix, stem, element targeting and state actions from the existing integration test into a shared Rust module using the path-import convention below. Use a small host interface for timing, input and capture. Keep filesystem assertions in the Desktop test and browser hooks in a test build only. Use a fresh module per case to isolate thread-local state. Keep one source for the cases and export the keys for the runner.

`apps/catalog/tests/goldens_catalog.rs:10–12`

```rust
#[path = "../src/pages.rs"]
#[allow(dead_code)]
mod pages;
```

`apps/catalog/tests/goldens_catalog.rs:107–110`

```rust
fn stem(page: &str, theme: &str, text_scale: u32, state: &str, scale: u32) -> String {
    let state = if state == "normal" { String::new() } else { format!("-{state}") };
    format!("catalog-{}-{theme}-ts{text_scale}{state}-{scale}", page.to_lowercase())
}
```

`apps/catalog/tests/goldens_catalog.rs:179–182`

```rust
settings::apply(&chosen);
let page_type = pages::page_type(case.page).unwrap_or_else(|| panic!("unknown page {}", case.page));
let root = activate_type(page_type).unwrap_or_else(|e| panic!("activate {}: {e}", case.page));
pages::load_into(&root, case.page).unwrap_or_else(|e| panic!("load {}: {e}", case.page));
```

`apps/catalog/tests/goldens_catalog.rs:192–196`

```rust
host.input(&InputEvent::new(InputKind::Activated, 0)).expect("window Activated");
host.pump_frames(30).expect("renders after activation");
if case.state != "normal" {
    drive_state(&mut host, &root_clone, case.page, case.state);
}
```

Render the page alone at 1024 × 720 DIPs. Install Fluent and pages, apply settings before activation, attach and settle, send window activation, then drive any requested state at the transformed control center and pump another 30 frames. Preserve `FRAME_STEP_NS = 16_666_667`, 1 ms input steps, transparent clear and bounded settling from `crates/uno-host-headless/src/headless_host.rs:30–42,523–563`. Live mode still uses real rAF. The current 33 + 11 + 3 + 18 cases correspond to 65 tracked PNGs and 65 JSON sidecars. Check exact stems after 08-59. The lower bounds at `apps/catalog/tests/goldens_catalog.rs:280` and `apps/catalog/tests/golden_sidecars.rs:29` alone cannot prove full coverage.

**Pairing.** Keep the existing Windows oracle gate. Transfer its same-commit catalog candidates and validated sidecars to the browser job. Attach the approved exclusions beside the Desktop references, preserve original provenance separately and reject missing or extra pairs or masks before invoking pair mode. A missing sidecar silently gets an empty exclusion list.

`.github/workflows/ci.yml:235–240`

```yaml
# The catalog page goldens (08-20): every page x theme x text scale x state candidate.
- name: Render the catalog golden candidates
  run: cargo test -p catalog --test goldens_catalog

- name: Image diff against the Uno goldens
  run: cargo xtask image-diff --all
```

`tools/xtask/src/image_diff.rs:119–124`

```rust
let exclude = std::fs::read_to_string(reference.with_extension("json"))
    .ok()
    .map(|text| check_sidecar(&text).map(|side| side.exclude))
    .transpose()
    .map_err(|e| format!("{}: {e}", reference.with_extension("json").display()))?
    .unwrap_or_default();
```

Use lossless pre-compositor output for the diffs, plus visible screenshots for blank or flipped presentation. Compare each browser candidate first, Desktop reference second. Use separate directories and explicit policies. Start with `image-diff-policy.toml:22–23` (4, 0.0001) and `image-diff-policy-gl.toml:34–35` (6, 0.0007). Measure WebGL repeatability and reject deliberate corruption. Keep `--all` for the original oracle comparisons.

### 10-06 · Measure release startup separately from captures

Reuse the upstream project map and the exact `app_sha` values in `baseline/results.json:5–11,471–476`. Publish isolated Chefs and Gallery checkouts for `net10.0-browserwasm`, recording the effective trim, AOT, SDK, workload and bootstrap settings. Preserve the historical Desktop results. Report blocked cells with logs. The Phase 1 Windows ZIPs and spike-only Wasm gzip are different measurements.

`baseline/run.ps1:46–49`

```powershell
$Apps = @{
    chefs   = @{ Url = 'https://github.com/unoplatform/uno.chefs'; Project = 'Chefs/Chefs.csproj' }
    gallery = @{ Url = 'https://github.com/unoplatform/uno.gallery'; Project = 'Uno.Gallery/Uno.Gallery.csproj' }
}
```

`spikes/s03-rust-wasm/run.ps1:93`

```powershell
$gzip = [int](& $node -e "const z=require('zlib'),fs=require('fs');process.stdout.write(String(z.gzipSync(fs.readFileSync(process.argv[1]),{level:9}).length))" $wasm)
```

Apply gzip level 9 per asset across HTML, JS, Wasm, fonts and data. Retain raw and compressed package totals and actual encoded bytes through first meaningful presentation, identifying retries separately. Use the production package, five fresh profiles per cell, separate warm repeats, raw runs, median and range. Capture navigation, fetch, compile, instantiate, ready, first nonblank application frame and next rAF as a presentation proxy. Preserve streaming for end-to-end runs. Use a separate instrumented precompiled module for isolated instantiate time. Exclude splash screens. Reject missing assets, mixed SHAs, nonpositive totals and inconsistent timing. Save JSON and a table alongside Phase 1 data in CI with hashes, runner, toolchain, viewport, backend and cache conditions. Publish no performance claim.

`.github/workflows/ci.yml:253–256`

```yaml
- uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
  if: always()
  with:
    name: image-diff-${{ matrix.os }}
```

### 10-07 · Exercise the real core in a separate Mono module

**Build.** `crates/uno-capi/Cargo.toml:10–26` already offers a staticlib. Use the pinned Rust recipe from 10-01 with `cargo rustc -p uno-capi --lib --crate-type staticlib --message-format=json` plus the target, build-std, locked and release flags. Read the emitted archive path. Exclude catalog JS and final Skia link arguments. Use an isolated net11.0 fixture with the real archive and matching DllImport stem. The spike names below are examples to replace. Let the SDK supply the single Skia archive. Keep the probe staticlib and its panic run in a separate module.

`spikes/s02-dotnet-wasm/host/Host.csproj:9`

```xml
<WasmBuildNative>true</WasmBuildNative>
```

`spikes/s02-dotnet-wasm/host/Host.csproj:16–18`

```xml
<NativeFileReference Include="$(UnoSpikeLib)libuno_spike.a" />
<!-- buildTransitive targets add the matching libSkiaSharp.a variant to the same link. -->
<PackageReference Include="SkiaSharp.NativeAssets.WebAssembly" Version="4.159.0" />
```

`spikes/s02-dotnet-wasm/host/Program.cs:26–30`

```csharp
[JSImport("dom.setResult", "main.js")] static partial void SetResult(string text);

// Rust-to-C#: called by uno_spike_call_host through the vtable's function pointer.
[UnmanagedCallersOnly]
static int OnHost(nint ctx, int x) => ctx == Ctx ? x * 2 : -2;
```

`spikes/s02-dotnet-wasm/host/wwwroot/index.html:6`

```html
<script type="module" src="./main.js"></script>
```

`spikes/s02-dotnet-wasm/host/wwwroot/main.js:29–30`

```js
setModuleImports('main.js', { dom: { setResult: (text) => { result.textContent = text; } } });
const code = await runMain();
```

**Round trip.** Read the expected fingerprint from `bindings/c/uno.h:5` at build time. Check `uno_api_fingerprint`, initialize the UI queue, create a real handle and queue its release. Use the actual signatures at `crates/uno-capi/src/exports.rs:400–421,431–464,535–543,598–603`. Keep context alive. The spike's vtable differs from the real callback parameters. Verify every status code and use the page's result text to report failures.

`crates/uno-capi/src/exports.rs:400–404`

```rust
pub extern "C" fn uno_init(
    wake: Option<extern "C" fn(*mut c_void)>,
    request_frame: Option<extern "C" fn(*mut c_void)>,
    ctx: *mut c_void,
) -> i32 {
```

`crates/uno-capi/src/host_contract.rs:603–606`

```rust
pub extern "C" fn uno_post(
    work: Option<extern "C" fn(*mut c_void)>,
    ctx: *mut c_void,
) -> i32 {
```

`crates/uno-capi/tests/host_contract.rs:491–495`

```rust
assert_eq!(unsafe { uno_pump(0, ptr::null_mut()) }, UNO_OK);
// SAFETY: `next` is a valid out pointer.
assert_eq!(unsafe { uno_next_wake(&mut next) }, UNO_OK);
assert_eq!(next, u64::MAX, "drained back to idle");
assert_eq!(state.load(Ordering::SeqCst), 1);
```

Only `uno_post` in this sequence proves the wake and subsequent work callback. `uno_post_release` just queues an owned handle (`crates/uno-capi/src/handles.rs:248–267`). Assert one wake, pending work, exactly one invocation on pump, drained release and idle even after another pump. C ABI idle is `u64::MAX` here. Reuse the terminal marker reader in `spikes/s02-dotnet-wasm/serve.mjs:118–132`.

**CI.** Expand the existing workflow's paths beyond the spike to core sources, bindings, manifests, lockfile, pins, fixture and tooling. Preserve read-only permissions, clean Ubuntu Mono and independent SPIKE-02 panic checks. Keep CoreCLR diagnostic. Require a fresh relink and failure with the real archive removed. Inspect link inputs, preserve tool versions, publish and browser logs even on failure. Use SPIKE-02's scanner. The SPIKE-03 counter was faulty.

`spikes/s02-dotnet-wasm/run.ps1:93`

```powershell
$relinkRan = $mono.Log -match '_BrowserWasmLinkDotNet:'
```

`spikes/s02-dotnet-wasm/run.ps1:117–118`

```powershell
$rust = EhCounts $staticlib
if ($rust.Calls -eq 0) { Fail "EH SCANNER CONTROL FAILED: 0 call instructions found in $staticlib" }
```

Require nonzero disassembly controls for both the Rust archive and final native module. Turn the logged counts at `spikes/s02-dotnet-wasm/run.ps1:111–125` into assertions for zero Rust EH and no legacy EH in the final module. Allow final exnref. This fixture has no dependency on the browser renderer or catalog and adds no projection.

## Shared Patterns

**Handoffs.** 10-01 → {10-02, 10-03, 10-07} in parallel. 10-02 and 10-03 join at 10-04 → 10-05 → 10-06. Require 10-07 independently for final verification.

| Owner | Write boundary and contract |
|---|---|
| 10-01 | Own manifests, lockfile, module declarations, bootstrap imports, linker flags, test runner and common evidence shape. Seed real raster and single-turn pump implementations so the two next branches compile separately. Agree on a frame request, timestamped snapshot callback and surface invalidation before branching. |
| 10-02 | Own surface JS/Rust, the sole outstanding rAF handle, physical backing size, GL adapter and fallback. Deliver timestamp to the pump callback and present its snapshot. Notify the pump on visibility changes. |
| 10-03 | Own pump JS/Rust, immediate tasks, timer, monotonic time, resume policy and frame demand. Invoke the surface request hook. No second rAF loop. |
| 10-07 | Own only the Mono fixture, relink script and dedicated workflow. Consume 10-01 pins read-only. Use isolated build outputs. |
| 10-04 onward | Integrate browser services and assets after both browser branches. Add shared capture adapters only after inputs work. 10-05 owns CI transfer, then hands the workflow to 10-06 for measurements. |

**Guardrails.** `tools/xtask/src/skia_gate.rs:77–87` reserves normal/build sys edges for `uno-gfx-skia`. `tools/xtask/src/core_purity.rs:12–22` excludes only the two existing hosts and sys. Leave both gates intact. Use host timestamps, no sleep, threads or polling. Preserve the existing workspace, tracking, stub, size, image and Windows gates. Follow upstream test and deviation rules. Check structure and dependency approval before execution. Bound all FFI transfers, reject traversal, use synthetic text, redact clipboard and composition data, and keep measurement and test hooks out of public artifacts.

## No Analog Found

| Proposed file | Missing implementation and fallback guidance |
|---|---|
| `apps/catalog/web/pump.js` | No browser deadline scheduler in the repo. Use research §10-03 with the queue contract above. SPIKE-03 continuously reschedules for a fixed frame count. |
| `apps/catalog/web/input.js` | No DOM capture, textarea composition or trusted clipboard bridge. Use research §10-04 against the Win32 event contracts and test in a real browser. |
| `tools/wasm/scenarios/measure.mjs` | No streaming browser startup measurement. Use research §10-06. The gzip and Desktop examples supply only individual pieces. |

Other partial matches also need proof, especially static forwarding, Linux pack launch, WebGL loss/recovery and browser parity. No existing spike demonstrates the full catalog on WebGL.

## Metadata

Mapped 2026-12-20. Inspected selected ranges in 81 tracked files across workspace configuration, catalog, hosts, dispatch, graphics, imaging, text, C ABI, spikes, xtask, baseline and CI. Analog paths checked with `git ls-files`. Planning only. No builds, installations, browser runs or test suites performed.

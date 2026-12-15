# Technology Stack

**Project:** Uno Platform Rust Port (WinUI-compatible XAML framework in Rust, Skia, desktop then WASM)
**Researched:** 2026-12-14
**Scope of this file:** Skia binding, text, windowing/hosting, event loop, C ABI, WASM. Not covered: property system, XAML compiler internals, controls (see ARCHITECTURE.md / FEATURES.md).

**Source note on confidence.** Version numbers were read straight from the registries (crates.io API, NuGet flat container, GitHub releases) on 2026-12-14, so they are HIGH. The `classify-confidence` seam rates every generic web provider LOW, because it cannot tell a registry query from a blog post. Where I list a claim as HIGH or MEDIUM below, it rests on a primary source (a registry, an upstream repo file, a local checkout). Claims that are my inference carry [I] and never exceed LOW or MEDIUM. HANDOFF tags are reused: [M] measured, [D] documented, [I] inferred, [U] unverified.

---

## Read This First: five findings that change the roadmap

1. **A single shared Skia is achievable, and the shipping artefacts already exist.** SkiaSharp 4.159.0 (Skia m159, released 2026-12-02) exposes a C API: 44 headers under `mono/skia/include/c`, about 997 `SK_C_API` functions, including Graphite, runtime effects, path ops, font variations and text blobs [M: counted via GitHub API]. Uno's own code touches about 70 distinct `SK*` types, and I found a C header for every one I looked at [M: grep of `X:\src\uno\src`; call-level coverage still [U]]. The WebAssembly NuGet package ships `libSkiaSharp.a` for emsdk 3.1.56 (.NET 9/10) and emsdk 6.0.2 (.NET 11), each in single-thread/multi-thread x SIMD/no-SIMD variants [M: opened the 4.159.0 nupkg].
2. **rust-skia cannot currently be linked into an Emscripten module built by a current Rust.** Rust 1.93 made wasm exception handling the default on `wasm32-unknown-emscripten`; 1.98 removed the way back [D: FerroUI `docs/porting/browser-platform.md`, Rust release notes]. rust-skia's prebuilt `libskia.a` uses the old setjmp/longjmp ABI, so linking fails ([rust-skia #1287](https://github.com/rust-skia/rust-skia/issues/1287), open since 2026-05-15). FerroUI works around it with a hand-written `emscripten_sjlj.cpp` bridge [M: read in FerroUI docs]. The C-API route avoids this entirely, because `libSkiaSharp.a` is built by SkiaSharp against the .NET SDK's own emsdk.
3. **.NET 11 moved its WASM runtime to the standardized `exnref` exception encoding** (dotnet/runtime [#129851](https://github.com/dotnet/runtime/pull/129851), merged 2026-06-26, 11.0-preview7). Rust's Emscripten target emits only the legacy encoding, and the draft to change it ([rust-lang/rust #151707](https://github.com/rust-lang/rust/pull/151707)) is stalled. **This is the real WASM risk in HANDOFF section 14, not "has anyone linked Rust into Uno WASM".** Mitigation to spike: build the Rust staticlib with `panic=abort` and `-Zbuild-std` so it contains no EH instructions [I].
4. **The "Rust and C# in one process" requirement forces a tick-driven core.** `winit`'s `pump_app_events`/`run_app_on_demand` do not work on iOS or the browser, and carry macOS caveats [D: docs.rs winit 0.30.13]. FerroUI's own C ABI has "no host-driven mode" on iOS or the browser [D: HANDOFF 6.3]. So the core must expose `tick`/`render`/`post_input` and never own a loop. `winit` becomes one client of that contract (the Rust-owned desktop host), not the foundation.
5. **Text shaping has a measurable oracle.** Uno shapes with HarfBuzzSharp 15.0.0.1 and breaks/bidis text with ICU 77.4.1, using only `ubrk_*`, `ubidi_*` and `uscript_*` [M: `Directory.Packages.props`, `UnicodeText.ICU.cs`]. `harfrust` 0.16.2 states it "matches HarfBuzz 15.2.0" [D]. Differential tests against Uno's output are cheap and should gate the text phase.

---

## Recommended Stack

### Toolchain

| Technology | Version | Purpose | Why | Confidence |
|------------|---------|---------|-----|------------|
| Rust stable | 1.100.1 (2026-11-27); pin in `rust-toolchain.toml`, edition 2024 | Everything | `parley` 0.14 needs 1.96+, `winit` 0.31 beta needs 1.85+. Emscripten needs 1.98+ in practice because the JS-exception ABI no longer exists [D]. FerroUI pins 1.99.0 for its browser build [M]. | HIGH |
| Rust nightly (pinned date) | only for `-Zbuild-std` | WASM staticlib with `panic=abort`; size builds | The stdlib shipped by rustup is built with `panic=unwind` (legacy wasm EH). Rebuilding it is the only way to remove EH instructions from the Rust half [I]. FerroUI already does this for its threads build [D]. | MEDIUM |
| Emscripten (emsdk) | **Whatever the host dictates**: 6.0.2 for .NET 11 main, 3.1.56 for .NET 9/10; 6.0.10+ if using `wasm-bindgen` | WASM link | Static libraries must match the host's emsdk and EH mode. The Uno bootstrapper docs say the same [D]. Rust's own floor is 4.0.0 [D]. | HIGH (versions), LOW (that Rust links cleanly against 6.0.2, see Spike 2) |
| cargo-ndk | 4.1.2 | Android builds | De facto wrapper over the NDK; rust-skia needs NDK r27d+, API 26+ [D] | MEDIUM |

### Skia binding (decision: the libSkiaSharp C API, gated by Spike 1; fallback is upstream `skia-safe`)

| Technology | Version | Purpose | Why | Confidence |
|------------|---------|---------|-----|------------|
| libSkiaSharp C API (`mono/skia` `include/c/*.h`) | SkiaSharp **4.159.0** (Skia m159); Uno currently pins 4.158.1 [M] | The one Skia instance in the process | The only route that shares Skia with SkiaSharp. Needed for `SKCanvasElement`-style app drawing (HANDOFF 5.4), a single ~19 MB `libSkiaSharp.a` in WASM instead of two, and one GPU context shared with C# code. Native binaries are redistributable from NuGet; no Skia build is needed. | MEDIUM |
| `bindgen` | 0.73.2 | Generate `skia-sys` from the C headers | Run it at bump time, check the output in, and review the diff per milestone bump. Use its dynamic-loading mode on desktop (symbols resolved from the already-loaded `libSkiaSharp`); plain `extern "C"` on iOS/WASM static links. | MEDIUM |
| `libloading` | 0.9.1 | Resolve `sk_*` from `libSkiaSharp.{dll,so,dylib}` | The host (C# or Rust) already loaded the library; Rust must not link a second copy. | MEDIUM |
| Own crate `uno-skia` | n/a | Safe wrapper over `skia-sys`: about 70 types (Canvas, Paint, Path, PathBuilder, Surface, Image, Shader, ImageFilter, Typeface, Font, TextBlob, Picture, RuntimeEffect, Codec, Data, and others) | Uno's whole Skia footprint is small: composition-Skia is 4,949 C# lines [M, HANDOFF 5.1]. Every `unsafe` lives here and nothing above it sees a raw pointer. This crate is also the seam that makes the fallback cheap. | MEDIUM |
| **Fallback:** `skia-safe` / `skia-bindings` | **0.159.0** (m159, 2026-12-13); MSRV 1.87 | Same role if Spike 1 finds gaps | Mature safe API, prebuilts for win/linux/mac/android/ios/`wasm32-unknown-emscripten` [D]. Releases track a Skia milestone monthly (0.153 to 0.159 in 3 months) with API breaks, and GitHub marks them all prerelease: pin with `=`. | HIGH (version), MEDIUM (fit) |

If you fall back to `skia-safe`, use:

```toml
skia-safe = { version = "=0.159.0", default-features = false,
              features = ["binary-cache", "gl", "jpeg", "webp"] }   # add vulkan / metal / d3d per host
```

Leave `textlayout`, `svg`, `skottie` and `pdf` off. `textlayout` brings SkParagraph, ICU and C++ HarfBuzz, which Uno does not use [M: Uno has its own `UnicodeText`]. Prebuilts exist for "most" feature combinations only, so each deviation risks a multi-hour source build (needs LLVM, Python, Ninja) [D].

### Text

| Technology | Version | Purpose | Why | Confidence |
|------------|---------|---------|-----|------------|
| `harfrust` | 0.16.2 (2026-11-27) | OpenType shaping | Linebender/Google port of HarfBuzz, "Matches HarfBuzz 15.2.0" [D]; Uno uses 15.0.0.1 [M]. Pure Rust, so no C++ in the Emscripten link and no `cc` build. Supersedes `rustybuzz` (last release 2024-11). | MEDIUM |
| `fontique` | 0.14.0 | Font enumeration, matching, fallback | The only maintained Rust fallback engine. Turn the `system` feature off for WASM (no system fonts: embed or fetch fonts). | MEDIUM |
| `skrifa` / `read-fonts` | 0.50.0 / 0.47.0 | Font metrics, variations, outlines | Part of `harfrust`'s and `parley`'s stack. Let Cargo resolve the pair; do not pin separately. | MEDIUM |
| `icu_segmenter`, `icu_properties`, `icu_locale` (ICU4X) | 2.4.0 | Line/word/grapheme breaks, script, locale | Maps one-to-one onto Uno's `ubrk_*` and `uscript_*` use [M]. Use `compiled_data` only for the components you call, because size is a design input. | MEDIUM |
| `unicode-bidi` | 0.3.18 (last release 2024-12) | Bidi (UAX #9) | **Gap.** ICU4X 2.4 has no bidi crate (`icu_bidi` does not exist on crates.io), and Uno uses `ubidi_*` [M]. `unicode-bidi` is the usual choice but is quiet. Treat it as a candidate and test it against ICU's output in Spike 5. | LOW |
| `parley` | 0.14.0 (MSRV 1.96) | Rich text layout, selection | **Do not make it the TextBlock engine.** Fidelity means reproducing Uno's/WinUI's line breaking, trimming and inline-element behaviour, so port `UnicodeText.cs` (3,247 lines + 607 ICU + 653 shaped text [M]) onto the primitives above. Keep Parley as a cross-check oracle and as a fallback for `TextBox` editing if porting that proves too costly. | MEDIUM |
| Skia (`sk_font`, `sk_textblob`, `sk_typeface`) | via `uno-skia` | Glyph rasterization and drawing | Shape in HarfRust, draw glyph IDs through `SkTextBlob`. Same split Uno uses (HarfBuzz shaping, Skia drawing) [M]. Do not use `swash` or `vello` for glyph raster. | MEDIUM |

### Windowing and hosting

The rule: **the core crate has no windowing dependency.** It sees native handles in the `raw-window-handle` 0.6.2 vocabulary (HWND, NSView, X11 window, Wayland surface, `ANativeWindow`, canvas id) and a `tick`/`render`/`post_input` surface. Host crates adapt each platform.

| Technology | Version | Purpose | Why | Confidence |
|------------|---------|---------|-----|------------|
| `winit` | **0.30.13** (stable, 2026-03-02) for milestone 1. `0.31.0-beta.5` (2026-12-08) is the migration target. | Rust-owned desktop host (Windows, macOS, X11, Wayland), Rust-owned Android/iOS later | Standard choice. Only 0.30 has an accesskit bridge today: `accesskit_winit` 0.34.3 depends on `winit ^0.30.5` [M: crates.io deps]. 0.31 is on its fifth beta in 13 months and adds `EventLoopProvider`, `create_proxy`, `safe_area` and IME updates, so migration is worth doing when it goes stable. Confine `winit` to one host crate so the move costs days, not weeks. | MEDIUM |
| `raw-window-handle` | 0.6.2 | Native-handle vocabulary across the ABI and hosts | Stable since 2024-05; every GL/Vulkan/Metal crate here uses it. | HIGH |
| `glutin` + `glutin-winit` | 0.32.3 + 0.5.0 | GL context for Ganesh on Windows/Linux (and macOS during M1) | What rust-skia's own examples use [D]. Both are slow-moving (2025-04 and 2024-06 releases). If they block you, write per-platform GL setup in the host crates, which is how Uno does it (`Win32GraphicsContext`, EGL contexts, HANDOFF 5.4). | MEDIUM |
| `softbuffer` | 0.4.8 | CPU raster fallback and CI | Pairs with Skia's raster surface. Use Skia's headless raster to PNG for pixel tests (HANDOFF 5.4 says Uno's headless host does the same). | MEDIUM |
| `accesskit` + `accesskit_winit` | 0.25.2 + 0.34.3 | UI Automation / NSAccessibility / AT-SPI bridge | Replaces `Win32Accessibility.cs` [M] for Rust-owned apps. Not needed until the automation phase. | MEDIUM |
| `objc2`, `raw-window-metal` | 0.6.5, 1.1.0 | CAMetalLayer for Skia Metal on macOS/iOS | Maintained successor to `objc`/`metal-rs` bindings. Needed only when going to Metal. | MEDIUM |
| `android-activity`, `jni` | 0.6.1, 0.22.5 | Rust-owned Android; JNI glue for .NET-hosted Android | When .NET owns the Activity, Rust receives `ANativeWindow*` over JNI and never touches `android-activity`. | MEDIUM |
| `windows-sys` | 0.101.0 | Win32 calls not covered by `winit` | `skia-safe` 0.159 depends on `windows` 0.101.0 [M], so stay on the same minor to avoid two copies. | MEDIUM |

GPU choice for milestone 1: **Skia Ganesh** (GL on Windows/Linux, WebGL2 in the browser). Uno's code uses `GRContext`, `GRGlInterface`, `GRVk*` and `GRMtl*` [M: grep], so that is the parity target. Graphite is present in both the Rust crate (`graphite` feature, m159) and the C API (`sk_graphite*.h`) and SkiaSharp announced it for 4.150 Preview 2 [D]. Defer it until Ganesh works; the `uno-skia` seam keeps the choice local.

### C ABI

| Technology | Version | Purpose | Why | Confidence |
|------------|---------|---------|-----|------------|
| `cbindgen` | 0.29.4 (2026-06-10) | Emit the C header for the small, fixed, generic ABI | The ABI is a property-bag/ID surface (`set_f64(handle, prop_id, v)`, `subscribe`, `frame`), which is what FerroUI measured at 141 functions in its model [M: HANDOFF 6.5]. cbindgen suits that. | HIGH |
| Own generator (`xtask`, reads the API model JSON) | n/a | Typed per-class bindings (Rust, C#, C++), stable IDs, fingerprint, drift check in CI | Per-class typed functions would be thousands of `extern "C"` symbols; FerroUI avoids that with IDs and generates typed wrappers from `ferroui-api.json` [D, M]. Copy the pattern, not the code (PROJECT.md). | MEDIUM |
| `csbindgen` | 1.9.8 (2026-05-20) | Raw C# P/Invoke layer for milestone 2 | Active, emits cdecl `DllImport` with function-pointer callbacks [D]. Use it for the ~100 raw functions only; the typed C# surface comes from the model generator. Re-check against `LibraryImport` source generation when milestone 2 starts. | MEDIUM |
| `slotmap` | 1.1.1 | Generational handles | `KeyData::as_ffi()` / `from_ffi()` gives exactly a 64-bit generational ID, which is what the ABI needs (use-after-free becomes a checked error, not UB). | MEDIUM |

Crate layout for the ABI crate: `crate-type = ["cdylib", "staticlib"]`. Desktop and Android load the `cdylib`; iOS and WASM link the `staticlib`. **One Rust staticlib per process**: each embeds `std`, so two collide at link time (mechanism [K], relevant when core and a Rust-hosted app are separate crates).

ABI design rules that come from the platforms, not taste:
- Scalars, pointers and `f64` only on the wire; no struct-by-value, no `i128`. Mono WASM's P/Invoke table needs a known signature per call ("CANNOT HANDLE COOKIE" in Uno's own blog [D]).
- Never unwind across the boundary: catch at every entry point and return a status code plus `uno_last_error()`.
- Callbacks are `extern "C" fn(ctx: *mut c_void, ...)`, not closures (matches the binary-size rules in PROJECT.md).

### Hosting inside a .NET-owned loop (design contract; all [I] unless tagged)

The core exports five things and calls one:

| Direction | Call | Meaning |
|-----------|------|---------|
| host to core | `uno_init(host_vtable)` | Registers callbacks below, once |
| host to core | `uno_post_input(window, event)` | Pointer, key, IME, size, scale, theme |
| host to core | `uno_tick(now_ns)` | Run dispatcher work, animations, layout; return "needs frame" and the next deadline |
| host to core | `uno_render(window, surface_token)` | Draw into a surface the host created (GL FBO, Metal drawable, Vulkan image, raster pixmap) |
| host to core | `uno_dispatcher_drain()` | Run queued UI-thread work |
| core to host | `host_vtable.wake(ctx)` / `request_frame(ctx)` | Thread-safe "call me on the UI thread" and "schedule a frame" |

| Platform | Who owns the loop | How the frame is driven | Surface source |
|----------|-------------------|-------------------------|----------------|
| Windows | .NET (Win32 pump) or `winit` | `WM_PAINT`/render thread calls `uno_render` | HWND via `raw-window-handle`; host creates GL/D3D/Vulkan context |
| macOS | .NET or `winit` (NSApplication) | `CVDisplayLink` | NSView + CAMetalLayer |
| Linux X11/Wayland | .NET or `winit` | Frame callback (Wayland) / timer (X11) | X11 window / `wl_surface` |
| Android | Java/.NET Activity | `Choreographer` | `ANativeWindow*` over JNI |
| iOS | UIKit/.NET | `CADisplayLink` | CAMetalLayer |
| Browser | The browser | `requestAnimationFrame` exported to `uno_tick` | Canvas element; WebGL2 context created by the host JS |

Do not call `winit`'s `pump_app_events` anywhere on the critical path. It is unavailable on iOS and web and "not a portable API" [D]. When the Rust app owns the process, use `winit::run_app` and route `about_to_wait`/`RedrawRequested` into the same `tick`/`render`.

### WebAssembly

| Technology | Version | Purpose | Why | Confidence |
|------------|---------|---------|-----|------------|
| Target `wasm32-unknown-emscripten` | Tier 2 (no host tools) [D] | The only target that can share a module with .NET's runtime | .NET's WASM runtime is Emscripten-based [D], and Uno links native `.a` files via `NativeFileReference` [D]. `wasm32-unknown-unknown` cannot join that module. | HIGH |
| `libSkiaSharp.a` from `SkiaSharp.NativeAssets.WebAssembly` 4.159.0 | emsdk 6.0.2 (net11) / 3.1.56 (net9-10), `st`/`mt` x `simd` | Skia in both host modes | Built for the .NET SDK's flags; it also bundles the `emdawnwebgpu` port for a later WebGPU path [M: nupkg contents]. For the Rust-owned (no .NET) browser build, link the same archive with your own `emcc`. | MEDIUM |
| Browser glue: `extern "C"` + an Emscripten JS library | n/a | Canvas, events, clipboard, IME | Works on emsdk 4.0+ and does not depend on `wasm-bindgen`. The `wasm-bindgen` Emscripten mode is **experimental** and needs Emscripten 6.0.10+ [D], newer than .NET's 6.0.2. Revisit `wasm-bindgen` 0.2.130 only if the hand-written glue gets large. FerroUI chose `wasm-bindgen` to reuse about 2,000 lines of Avalonia's TypeScript [D]; that reason does not apply here. | LOW |
| Fonts | embedded or fetched | WASM has no system fonts | Same as Uno's WASM build. | MEDIUM |

Do not use `winit` for the Emscripten target. Its web backend is the `wasm-bindgen`/`web-sys` one for `wasm32-unknown-unknown` [K; not confirmed against a doc]; FerroUI's workspace has no `winit` entry at all [M: grep of `Cargo.toml`].

Uno itself already has precedent for the link mechanism: a 2020 Uno blog post links a Rust `staticlib` (`wasm32-unknown-emscripten`, `*.bc` content) into an Uno WASM app and calls it through `DllImport` [D]. That is a toy (`rust_add`), pre-dates Rust's EH change, and says nothing about exceptions. It contradicts HANDOFF 6.7's "nothing does it" only for the trivial case.

### Supporting libraries

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| `roxmltree` | 0.21.3 | XAML parsing with source positions | Build-time compiler and runtime loader; FerroUI uses it [M]. Error codes need line/column. |
| `tracing` | 0.1.45 | Logging/spans | Behind a feature, off in size builds. |
| `smallvec`, `rustc-hash`, `bitflags` | 1.16.6, 2.1.4, 2.13.2 | Small collections, fast hashing, flag types | Property system and visual tree; keep generics thin per PROJECT.md. |
| `harfbuzz-sys` | 0.8.0 (`bundled`) | Real HarfBuzz as an oracle | Dev-dependency only, to diff against `harfrust` if Spike 5 finds divergence. |
| `ash` | 0.38.0 | Vulkan loader types | Only when adding Vulkan; `loaded` feature, nothing linked. |
| `cxx`, `uniffi` | n/a | Not used | See below. |

---

## Alternatives Considered

| Category | Recommended | Alternative | Why Not |
|----------|-------------|-------------|---------|
| Skia binding | libSkiaSharp C API via `uno-skia` | `skia-safe` 0.159.0 | Best ergonomics and prebuilts, but a second Skia in any process that also runs SkiaSharp (C# phase), a second ~19 MB archive in WASM, no GPU-context sharing with C# code, and rust-skia #1287 on Emscripten. Remains the fallback, and the right choice if milestone two is dropped. |
| Skia binding | libSkiaSharp C API | FerroUI's vendored `skia-bindings` | It is `skia-bindings` 0.153.3 (Skia m153) with one Graphite-on-Metal ownership patch [M: `FERROUI-PATCH.md`]. It is 6 milestones behind upstream, and the patch matters only to Graphite+Metal. PROJECT.md already scopes FerroUI to reference only. Take upstream if you go the rust-skia way; re-check the Metal issue then [U]. |
| Skia binding | Skia | `vello` 0.12.1 / `wgpu` 31.0.1 | FerroUI's second backend [M]. Not Skia, so not the same pixels as Uno; PROJECT.md fixes Skia as the renderer. |
| Shaping | `harfrust` | `rustybuzz` 0.20.1 | Last release 2024-11; HarfRust is its successor and shares the `read-fonts` stack. |
| Shaping | `harfrust` | `harfbuzz-sys` (C, bundled) | Exact upstream behaviour, but a C++ build in every target including Emscripten. Keep as test oracle and as the escape hatch if Spike 5 fails. |
| Shaping/layout | primitives + ported `UnicodeText` | `cosmic-text` 0.19.0 | Editor-oriented with its own font DB and cache; no Uno/WinUI behavioural match; I did not audit its internals [U]. |
| Shaping/layout | primitives + ported `UnicodeText` | Skia `textlayout` (SkParagraph) | Not what Uno does, drags in ICU data and C++ HarfBuzz. |
| Windowing | `winit` 0.30.13 | `sdl3` 0.23.0 | C dependency and a different event model; no accesskit bridge. Reasonable fallback if `winit` IME or Wayland behaviour blocks you. |
| Windowing | `winit` | Per-platform native hosts (FerroUI: `windows-sys`, `x11-dl`, `wayland-client` 0.31.15, `ash`) | Correct and complete but large; that is a port of Avalonia's native backends. In this project the per-platform hosts are what .NET supplies in milestone two, so do not build both. |
| Windowing | `winit` 0.30 | `winit` 0.31 beta now | Beta API churn, and the accesskit bridge is not released for it. Plan the move. |
| C ABI | `cbindgen` + model generator | `safer-ffi` (0.2.0-alpha.1), `interoptopus` 0.16.7, `uniffi`, `cxx` | These generate one binding per exported function, which is the wrong shape for an ID-addressed generic ABI, and `cxx` is C++ only. `interoptopus` is the best of them if the typed surface ever becomes small. |
| C# P/Invoke | `csbindgen` | hand-written `DllImport` | Only for ~100 raw functions; do not hand-write. |
| WASM glue | `extern "C"` + JS library | `wasm-bindgen` Emscripten mode | Experimental, needs emsdk 6.0.10+; FerroUI proves it works but with Rust 1.99 + emsdk 6.0.10 + a custom sjlj shim [D]. |

## What NOT to use

- **`textlayout` / `skottie` / `svg` / `pdf` features of `skia-safe`.** Size, ICU data, and Uno does its own.
- **A second Skia in any process that also loads SkiaSharp.** Valid on desktop, but it forfeits canvas interop and doubles memory.
- **`wasm32-unknown-unknown` for the .NET-hosted browser build.** It cannot link into .NET's module.
- **`pump_app_events` / `run_app_on_demand` as a hosting strategy.** Not available on iOS and web.
- **`tokio`/`async-std` in the core.** The core is single-threaded with a dispatcher the host drives; on Emscripten, Tokio needs a patched toolchain [D].
- **`panic = "unwind"` across the C ABI.** Catch at the boundary; build the WASM staticlib `panic=abort`.
- **Vendoring FerroUI's patched `skia-bindings`.** Stale, single-purpose patch.
- **`rustybuzz`, `font-kit`, `ttf-parser`.** Superseded or unmaintained (`rustybuzz` 2024-11, `font-kit` 2025-05, `ttf-parser` 2024-11, and skia-safe's own dev-deps avoid `ttf-parser` because of RUSTSEC-2026-0192 [D]).

---

## Dependencies on HANDOFF section 14 (items the stack choice rests on)

| HANDOFF section 14 item | What depends on it | State after this research |
|-------------------------|--------------------|---------------------------|
| "Whether `libSkiaSharp`'s C API covers every call Uno's paint code makes" | The whole Skia decision | **Partially answered.** ~70 `SK*` types in Uno's composition, hosts and `Uno.UI/UI/Xaml` [M]; headers exist for the families I checked (path/pathbuilder/pathop, typeface variations, runtime effect, font, textblob, surface, `gr_*` GL/Vulkan/Metal/D3D contexts). Not checked: every method. Includes callback streams (`SKManagedStream`) and `SKMatrix44`. **Spike 1 is a gate, not a formality.** |
| "Linking Rust into an Uno WebAssembly app" | WASM milestone, shared-Skia story | **Reframed.** Mechanism has a (toy) precedent [D]. New blocker: legacy vs `exnref` EH between Rust and .NET 11. Spike 2. |
| "No trimmed, published Uno app measured" | Every size-motivated choice (ICU4X data, HarfRust vs C HarfBuzz, feature flags, `panic=abort`) | **Unchanged.** All size-related picks here are provisional until the baseline exists. libSkiaSharp.a alone is ~19 MB per variant [M]. |
| "Uno's non-Skia (native view) renderers" / "Skia-only share of `Uno.UI`" | Nothing in this file | No effect. |
| "Whether C#/WinRT-style projection works off Windows" | `csbindgen` vs `LibraryImport`/generated projection | Deferred; choose at milestone two. |
| "Whether FerroUI control methods are reachable through its ABI" | Nothing: we generate our own ABI model | No effect. |
| HANDOFF 6.3: FerroUI ABI has no host-driven mode on iOS/browser | Hosting contract above | **Must differ from FerroUI**: tick-driven from the first commit. |
| HANDOFF 5.6: bootstrapper links `.a` by P/Invoke; Emscripten must match .NET's | WASM toolchain pin | Confirmed; see emsdk table above. |

Also relevant to the roadmap, not a stack item: the owner's rule "no new dependencies without asking" (PROJECT.md, AGENTS.md). The tables above are the ask; approve them as a set per phase rather than crate by crate.

## Gating spikes (in order)

1. **C API coverage (days).** `bindgen` over the 4.159.0 headers; render a headless raster scene with Uno's paint vocabulary (rounded-rect clip, image-filter shadow, path ops, `SKRuntimeEffect`, glyph run from `harfrust`) to PNG. Audit the full list of Uno `SK*` calls against exported symbols. Pass: go. Fail: switch `uno-skia` to `skia-safe` 0.159.0 and record why.
2. **Rust in .NET 11 WASM (days).** `panic=abort` + `-Zbuild-std` staticlib, `NativeFileReference` into a `net11.0` browser-wasm app that already carries `libSkiaSharp.a/6.0.2`; call Rust from C# and `sk_*` from Rust; run in Chrome, Firefox, Safari. Record EH encoding of each object (`wasm-objdump`/`llvm-objdump`). This decides whether milestone two on WASM is feasible without a Rust toolchain change.
3. **Rust-owned WASM (days).** Same Rust code plus `libSkiaSharp.a` linked by your own `emcc` (emsdk 6.0.2), no .NET. Confirms the single-Skia story works in both host modes.
4. **Tick-driven host (days).** `winit` 0.30.13 + glutin + the five-call contract; confirm resize and modal-loop behaviour on Windows (the known `pump_events` resize artefact on macOS is avoided by not using it).
5. **Text fidelity (week).** Corpus of Latin, Arabic, Devanagari, Thai, CJK and emoji strings; compare `harfrust` against HarfBuzzSharp, ICU4X against ICU 77 (line/word/grapheme), and `unicode-bidi` against `ubidi_*` on logical-to-visual maps. Decide bidi source here.

## Installation

```bash
# Toolchain
rustup toolchain install 1.100.1
rustup target add wasm32-unknown-emscripten aarch64-linux-android aarch64-apple-ios
cargo install cbindgen --version 0.29.4 --locked

# Core text and ABI (workspace Cargo.toml dependencies)
cargo add harfrust@0.16.2 fontique@0.14.0 icu_segmenter@2.4.0 icu_properties@2.4.0 icu_locale@2.4.0 \
          unicode-bidi@0.3.18 slotmap@1.1.1 roxmltree@0.21.3 smallvec@1.16.6 rustc-hash@2.1.4

# Skia seam (build-time, then check in generated output)
cargo add --build bindgen@0.73.2
cargo add libloading@0.9.1

# Rust-owned desktop host crate only
cargo add winit@=0.30.13 raw-window-handle@0.6.2 glutin@0.32.3 glutin-winit@0.5.0 softbuffer@0.4.8 \
          accesskit@0.25.2 accesskit_winit@0.34.3

# Fallback Skia (only if Spike 1 fails)
cargo add skia-safe@=0.159.0 --no-default-features --features binary-cache,gl,jpeg,webp

# C# side, milestone two
dotnet add package SkiaSharp --version 4.159.0
dotnet add package SkiaSharp.NativeAssets.WebAssembly --version 4.159.0
cargo install csbindgen --version 1.9.8   # used as a build-dependency, not a binary
```

Release profile for size builds (provisional, to be tuned against the Uno baseline): `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "abort"`.

## Sources

- crates.io registry API, queried 2026-12-14 (versions and dates above): skia-safe, skia-bindings, winit, raw-window-handle, parley, fontique, harfrust, skrifa, read-fonts, swash, cosmic-text, rustybuzz, cbindgen, csbindgen, interoptopus, safer-ffi, accesskit, accesskit_winit, glutin, glutin-winit, softbuffer, bindgen, libloading, slotmap, roxmltree. HIGH.
- NuGet flat container: SkiaSharp 4.159.0 (published 2026-12-02), HarfBuzzSharp 15.0.0.100; contents of `SkiaSharp.NativeAssets.WebAssembly` 4.159.0 opened locally. HIGH.
- [rust-skia README and skia-safe Cargo.toml](https://github.com/rust-skia/rust-skia) (Skia m159, targets, features); [rust-skia #1287](https://github.com/rust-skia/rust-skia/issues/1287) (Emscripten EH conflict, open). HIGH.
- [mono/skia `include/c`](https://github.com/mono/skia/tree/HEAD/include/c) (44 headers, counted via GitHub API); [SkiaSharp PR #4131](https://github.com/mono/SkiaSharp/pull/4131) (C API compiled into libSkiaSharp); [SkiaSharp 4.0 announcement](https://devblogs.microsoft.com/dotnet/skiasharp-4-0-stable/). MEDIUM.
- [winit 0.31 beta release notes](https://github.com/rust-windowing/winit/releases) and docs.rs pages for [`EventLoopExtPumpEvents`](https://docs.rs/winit/0.30.13/winit/platform/pump_events/trait.EventLoopExtPumpEvents.html) and [`EventLoopExtRunOnDemand`](https://docs.rs/winit/0.30.13/winit/platform/run_on_demand/trait.EventLoopExtRunOnDemand.html). MEDIUM.
- [Parley README](https://github.com/linebender/parley) and [HarfRust README](https://github.com/harfbuzz/harfrust) (stack layout, "Matches HarfBuzz 15.2.0"). MEDIUM.
- [Rust platform support: `wasm32-unknown-emscripten`](https://doc.rust-lang.org/nightly/rustc/platform-support/wasm-unknown-emscripten.html); [rust-lang/rust #149674](https://github.com/rust-lang/rust/issues/149674) (wasm-eh default, 1.93); [rust-lang/rust #151707](https://github.com/rust-lang/rust/pull/151707) (exnref draft); [wasm-bindgen Emscripten guide](https://wasm-bindgen.github.io/wasm-bindgen/reference/emscripten.html). MEDIUM.
- [dotnet/runtime #129851](https://github.com/dotnet/runtime/pull/129851) (exnref in .NET 11 browser) and `eng/Versions.props` (`EmsdkVersion` 6.0.2). MEDIUM.
- [Uno: C# interop with C/C++ and Rust in WebAssembly](https://platform.uno/blog/c-interop-with-c-c-and-rust-in-webassembly/) (2020) and [Uno bootstrapper module linking](https://platform.uno/docs/articles/external/uno.wasm.bootstrap/doc/features-module-linking.html). MEDIUM (old).
- Local, measured: `X:\src\uno\src\Directory.Packages.props` (SkiaSharp 4.158.1, HarfBuzzSharp 15.0.0.1, ICU 77.4.1); `Uno.UI/UI/Xaml/Documents/UnicodeText*.cs`; grep of `SK*`/`GR*` identifiers across Uno composition and runtime projects; `X:\src\FerroUI\Cargo.toml`, `.cargo/config.toml`, `external/rust-skia-bindings/FERROUI-PATCH.md`, `docs/porting/browser-platform.md`. HIGH for what they state.
- [Cysharp/csbindgen](https://github.com/Cysharp/csbindgen) README. MEDIUM.

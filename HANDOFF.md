# Uno Platform Rust port: context hand-off

Written 2026-12-13 for the agents starting the Uno Platform Rust port. It records what one
investigation session established about Uno, WinUI and FerroUI, so that work does not start from
zero. It is context, not a plan: the scope decisions in section 1 belong to the owner.

**How to trust what is here**

- Nothing was built, run or profiled. Every finding comes from reading source and docs in local
  clones, and from measuring file sizes and counting lines or matches.
- Each claim carries a status:
  - **[M]** measured this session from local files (sizes, line counts, grep counts);
  - **[D]** read from a document or source file, quoted or paraphrased;
  - **[I]** an inference from M and D facts, not checked directly;
  - **[U]** unverified, or explicitly not checked;
  - **[K]** general knowledge of the technology, not read from a file this session.
- Prose with no tag, mainly in sections 8.1, 9.2, 9.5 and 9.6, is design discussion from the
  session, not a finding.
- Grep counts are name matches. They show that something is mentioned, not that it behaves like
  its WinUI namesake.
- `conversation-extract.md`, beside this file, is the conversation's prose. It contains statements
  that were corrected later; section 13 lists them. This file holds the corrected versions.

---

## 1. Decisions the owner has not made yet

The session ended with the owner announcing "a full Uno Platform Rust port". These points were
never settled, and most of the findings below bear on one of them.

1. **Foundation.** Build on FerroUI (an existing Rust framework with Avalonia's object model and
   WinUI controls added), or write a new Rust framework with WinUI's object model?
   Sections 6, 9 and 11 are the evidence.
2. **Existing C# apps.** Must today's C#/XAML Uno apps keep running through a C# projection over
   the Rust core, or are apps on the port written in Rust only? Section 8 is the cost of the
   projection.
3. **Source of truth for control logic.** 923 files in `Uno.UI` are marked as derived from WinUI's
   C++. Port from Uno's C#, or from Microsoft's C++ with Uno's C# as a guide? Sections 4 and 5.
4. **Scope.** Which of these are in: `Uno.UI` (framework), the composition projects, the
   `Uno.UI.Runtime.*` hosts, `Uno.UWP`/`Uno.WinRT` (the non-UI `Windows.*` APIs), the XAML
   generator, Hot Reload and dev tooling, Toolkit, Themes, Extensions?
5. **Platforms.** The owner's primary targets are WebAssembly and Skia Desktop. Which hosts are in
   the first milestone?
6. **Skia binding.** `rust-skia`, FerroUI's vendored bindings (`external/rust-skia-bindings`), or
   the C API exported by SkiaSharp's native library. This matters only if C# and Rust must share
   one Skia instance (decision 2).
7. **XAML.** Compiled to Rust at build time, loaded at run time, or both. FerroUI does both
   (section 6.6).

---

## 2. What the owner wants, in their words

The goal sharpened over the session. In order:

- "can we think of a way, inspired by ferroui to have other language capabilities like writing uno
  apps in rust"
- "i was thinking the other way, where we would be able to not use .NET since it causes bloat and
  slowdown"
- "what im most interested in is the abillity to shrink the app or reduce how much managed code
  runs at startup, during layout or during binding."
- "isn't there already that layer implemented in a non-managed way of C++ in the winui repo anyway?
  Why not start there?"
- Their CEO asked whether Uno Platform can "support ferroui", meaning Toolkit, Themes and
  Extensions running on it (section 11).
- Finally: "I am starting a full Uno Platform Rust port with a new swarm of agents tomorrow".

So the success criteria implied so far are: smaller apps, and less managed code running at
startup, during layout and during binding. Section 7 has the measurements that bear on those.

---

## 3. Local sources

| What | Path | Revision | Licence |
|---|---|---|---|
| Uno Platform | `X:\src\uno` | `2644c82a6f` (2026-12-09) | Apache-2.0 (`License.md`) |
| WinUI 3 source | `X:\src\microsoft-ui-xaml` | branch `winui3/release/1.6-stable`, `14364e6c` (2024-11-12) | MIT (`LICENSE`) |
| FerroUI | `X:\src\FerroUI` | `ef5a56e4e` on `main`, version 0.6.0 | MIT (`LICENSE`); derived from Avalonia; FerroBoard and parts of FerroRibbon are Apache-2.0 |
| Uno Toolkit | `X:\src\uno.toolkit.ui` | `cb5f0ff0` (2026-12-01) | [U] not read |
| Uno Themes | `X:\src\uno.themes` | `de39e0fd` (2026-11-23) | [U] not read |
| Uno Extensions | `X:\src\uno.extensions` | `01989a215` (2026-12-03) | [U] not read |
| Sample apps | `X:\src\uno.chefs`, `X:\src\uno.gallery` | not inspected | |

Notes:

- The WinUI clone is two years old. FerroUI pins a newer one for its own ports: branch
  `winui3/main`, commit `7e4b0c2096be402f51cc8f7d203ebf67cff183d0` [D:
  `FerroUI/docs/porting/winui-calculator-gaps.md`].
- Upstream URLs: `github.com/unoplatform/uno`, `github.com/microsoft/microsoft-ui-xaml`,
  `github.com/wieslawsoltes/FerroUI`.
- The owner's standing rules for agents are in `C:\Users\steve\.agents\AGENTS.md`. Read them; they
  cover commits, pushing, dependencies and what "done" means.
- Uno documentation is available through the Uno Docs MCP server
  (`uno_platform_docs_search`, `uno_platform_docs_fetch`).

---

## 4. The three architectures

| | Where UI logic runs | Relationship to WinUI's C++ | Platforms |
|---|---|---|---|
| WinUI 3 | Microsoft's native C++ (`Microsoft.UI.Xaml.dll`) | It is the original | Windows only |
| WinUI 3 from C# | Same native core | C# is a generated projection over the WinRT ABI | Windows only |
| Uno Platform | C# (`Uno.UI`) | Reimplements the same API; much control code translated from the C++ | Windows, Linux, macOS, Android, iOS, WebAssembly |
| FerroUI | Rust | Avalonia's design ported to Rust; WinUI controls ported from the C++ as extra types | Same list as Uno |

### 4.1 WinUI 3

- **Native core.** Layout, the property system, controls and rendering are C++ built on DirectX,
  DirectComposition and DirectWrite [K].
- **WinRT ABI.** Every object is a COM-style object: interfaces, reference counting, activation,
  `HSTRING`, apartment threading. A `.winmd` metadata file describes every type [K].
- **Projections.** C++/WinRT generates header-only C++ wrappers that compile to direct interface
  calls. C#/WinRT generates the `Microsoft.UI.Xaml.*` C# classes, and each call marshals to the
  native object. The core does not know which language is calling [K].
- **It composes, it does not draw the frame.** The core builds a tree of composition visuals and
  hands it to the Windows compositor, which renders and runs animations. That compositor ships in
  the Windows App SDK; its source is not in the repo as far as this session could tell [U].
- A C++ WinUI app contains no .NET. In C#, every call marshals and every app object the framework
  touches needs a wrapper [K].

### 4.2 Uno Platform (Skia targets)

Three layers, all C# except the bottom:

| Layer | Projects | Language |
|---|---|---|
| 1. Framework: property system, layout, styling, XAML, controls | `src/Uno.UI` | C# |
| 2. Composition: visual tree and paint logic, implementing `Microsoft.UI.Composition` | `src/Uno.UI.Composition`, `.Skia`, `.Managed` | C# |
| 3. Platform hosts: window, GPU surface, frame pacing, input, clipboard, accessibility | `src/Uno.UI.Runtime.*` | C#, calling platform APIs by P/Invoke or JavaScript interop |
| Rasterizing and text shaping | Skia through SkiaSharp, HarfBuzz through HarfBuzzSharp | Native C++ |

- `Microsoft.UI.Xaml.Controls.Button` in Uno is a real managed class with the logic in it, not a
  wrapper around a handle [D].
- On the Windows App SDK target Uno steps aside: the app compiles against real WinUI. This is why
  Uno's API must match WinUI's exactly, and why libraries written for Uno also build for Windows
  (section 11) [D].
- Section 5 has the sizes and file-level detail.

### 4.3 FerroUI

- A Rust port of Avalonia's architecture, file by file with upstream's tests, plus WinUI 3 controls
  and a WinUI theme ported from Microsoft's C++ and XAML [D].
- It does not sit on WinUI's C++. Its WinUI controls are Rust reimplementations that run on
  FerroUI's own property system and layout and draw through Skia [D].
- One optional Windows-only crate, `ferroui-winui`, calls the real WinUI ABI, and only to host
  FerroUI content inside a real WinUI 3 app (`SwapChainPanel`, input forwarding, automation peers).
  It generates Rust bindings for 132 interfaces from `.winmd` [D: `docs/porting/winui.md`].
- Section 6 has the detail.

---

## 5. Uno in detail

### 5.1 Source size [M]

Line counts from `X:\src\uno\src`, generated stubs excluded:

| Project | C# files | Lines |
|---|---|---|
| `Uno.UI` | 2,824 | 492,902 |
| `Uno.UI.Composition` | 285 | 23,330 |
| `Uno.UI.Composition.Managed` | 33 | 13,544 |
| `Uno.UI.Composition.Skia` | 29 | 4,949 |
| `Uno.Foundation` | 206 | 14,263 |

- The three composition projects total about 42,000 lines against about 493,000 for `Uno.UI`, so
  roughly 8% and 92% of the two layers.
- **Caveat:** the `Uno.UI` count includes per-platform files (Android, iOS, WebAssembly-native and
  so on). The Skia-only share was not measured [U].
- **Not counted:** `Uno.UWP` / `Uno.WinRT` (the non-UI `Windows.*` APIs). Its assembly is 4.6 MB in
  the WebAssembly build of section 7.3, so it is not small [U for lines].

### 5.2 WinUI lineage [M]

923 files under `src/Uno.UI` contain a "MUX Reference" marker naming the WinUI C++ source they were
translated from. Those files are the candidates for decision 3 in section 1.

### 5.3 Composition layer [M/D]

- `Uno.UI.Composition` implements `Visual`, `ContainerVisual`, `SpriteVisual`, `ShapeVisual`,
  brushes and animations. Each type has a `.skia.cs` half that paints through SkiaSharp. There are
  53 `.skia.cs` files, including damage tracking (`Visual.Damage.skia.cs`).
- Text shaping lives in `Uno.UI.Composition.Managed` and uses HarfBuzzSharp.
- A sample of composition types that WinUI's core uses, checked against Uno:
  - **Implemented in Uno:** `SpriteVisual`, `ShapeVisual`, `CompositionSurfaceBrush`,
    `CompositionNineGridBrush`, `CompositionMaskBrush`, `CompositionEffectBrush`,
    `CompositionBackdropBrush`, `ExpressionAnimation`, `KeyFrameAnimation`.
  - **Generated stubs only:** `CompositionDrawingSurface`, `CompositionGraphicsDevice`,
    `CompositionVirtualDrawingSurface`, `DropShadow`.
  - A file existing says nothing about how complete it is [U].
- Layer 1 talks to layer 2 only through the `Microsoft.UI.Composition` API, which is retained and
  narrow: create a visual, set properties, attach children [D/I].

### 5.4 Platform hosts [M: file names]

| Host project | What it supplies (files seen) |
|---|---|
| `Uno.UI.Runtime.Win32` (and `.Win32.Support`) | `Win32GraphicsContext`, `Win32VulkanGraphicsContext`, `Win32RenderPacer`, `Win32WindowWrapper.RenderThread.cs`, `Win32Accessibility.cs` (UI Automation bridge) |
| `Uno.UI.Runtime.X11` | EGL, OpenGL, Vulkan and software contexts |
| `Uno.UI.Runtime.Wayland` (and `.Wayland.Scanner`) | EGL context, `WaylandFrameScheduler` |
| `Uno.UI.Runtime.MacOS` | not listed in detail |
| `Uno.UI.Runtime.Android` | GL, Vulkan and software contexts, `ChoreographerFramePacer` |
| `Uno.UI.Runtime.AppleUIKit` | `AppleMetalGraphicsContext` |
| `Uno.UI.Runtime.WebAssembly.Browser` | `WebGlBrowserRenderer`, `SoftwareBrowserRenderer`, `RenderWorker` |
| `Uno.UI.Runtime.Linux.FrameBuffer` (and `Uno.UI.Runtime.Linux`) | DRM and software renderers |
| `Uno.UI.Runtime.Headless` | `HeadlessRenderer`, `HeadlessSwapChain` |

- GPU setup and frame pacing are already outside the compositor. The Win32 host has a render
  thread and the browser host has a render worker.
- App code can also draw through SkiaSharp (`SKCanvasElement`), into the same Skia instance the
  host created [D].
- The headless host can render a scene with no desktop, which makes image-comparison tests
  possible for a port [I].

### 5.5 Tests in the Uno repo [M: project names]

`Uno.UI.RuntimeTests`, `Uno.UI.UnitTests`, `Uno.UI.TestComparer`, `Uno.UI.Tests.ViewLibrary`,
`Uno.ReferenceImplComparer.Tests`, `Uno.Analyzers.Tests`, `Uno.HotReload.Tests`, and the dev-server
test projects. Their size and how they run were not inspected [U]. FerroUI's rule of porting
upstream tests with each file (section 12) depends on knowing these.

### 5.6 Facts from Uno's docs [D]

- **Native element hosting on Skia:** `Win32NativeWindow`, `X11NativeWindow`, `MacOSNativeView`
  and `BrowserHtmlElement` can be set as `ContentControl.Content`
  (`features/using-skia-hosting-native-controls.md`).
- **Native AOT:** Skia Desktop supports it, improved in Uno 6.6
  (`features/using-skia-desktop.md`).
- **WebAssembly static linking:** the Uno bootstrapper links Emscripten `.a` files into the app
  and they are called by P/Invoke. The Emscripten version must match the .NET runtime's
  (`external/uno.wasm.bootstrap/doc/features-module-linking.md`).

### 5.7 Not inspected [U]

- Uno's XAML source generator (it emits C#). A port needs an equivalent that emits Rust, or a
  run-time loader.
- Hot Reload and Hot Design. Both assume managed code.
- Uno's non-Skia (native view) renderers.

---

## 6. FerroUI in detail

FerroUI is the nearest prior art: one maintainer ported a C# XAML framework to Rust with agents,
and documented the method. All paths in this section are under `X:\src\FerroUI`.

### 6.1 Size of the project [M/D]

- 124 directories under `src/` (roughly one crate each) and 14,297 `.rs` files.
- Port coverage, from `docs/porting/TRACKING.md`: 39 upstream projects in scope hold 36,188
  members; 30,292 have a counterpart, 67 are missing, 5,829 are waived with a reason. That is
  99.8% of what is in scope and 81.0% of everything upstream (37,382 members). The doc states that
  both numbers match **names, not behaviour**.
- The README quotes slightly different totals (30,354 present, 5,856 waived). Use TRACKING.md.
- Version 0.6.0. Its own docs say it is verified in CI and virtual machines, not on real devices,
  and the API may change in 0.7 [D].

### 6.2 Object model: Avalonia's, with WinUI added beside it [D]

From `docs/porting/winui-controls.md`:

- WinUI's `Page` is named `FramePage`, because `Page` was taken.
- `NumberBox` exists beside `NumericUpDown`, and `AutoSuggestBox` beside `AutoCompleteBox`.
- Panels have no `BorderThickness`, `BorderBrush`, `CornerRadius` or `Padding`. The WinUI XAML
  importer wraps such a panel in a `Border`.
- Visibility is a `bool`.
- Styling uses selectors and control themes.

**Styling and templates, measured [M]:**

- `src/FerroUI.Themes.WinUI/Controls/Button.xaml` is a
  `<ControlTheme x:Key="DefaultButtonStyle" TargetType="Button">`. Its template has one named
  part, `PART_ContentPresenter`. States are selectors such as
  `^:pointerover /template/ ContentPresenter#PART_ContentPresenter`, `^:pressed ...`,
  `^:disabled ...`.
- Of 209 WinUI theme XAML files: 118 use `<ControlTheme`, 85 use `<Style Selector=`, 1 uses
  `VisualStateManager`, and none use `<Style TargetType=`.
- A `VisualStateManager` file exists (`visual_state/visual_state_manager.rs`), and 18 Rust files
  reference `go_to_state`, among them `pivot.rs`, `breadcrumb_bar_item.rs`, `pager_control.rs` and
  the ItemsView item container.
- `docs/porting/winui-calculator-gaps.md` lists `VisualStateManager`, `AdaptiveTrigger` and
  `StateTrigger` as gaps found by the Windows Calculator port (item XAML-02). Its status table was
  not read, so how complete they are is unknown [U].
- Most built-in controls appear to signal state through pseudo-classes instead [I, from the
  theme counts above].

**Consequence [I]:** a WinUI or Uno control template that relies on WinUI's part names and
`VisualState` names would load in FerroUI and then not change state for most controls. The
importer was never run on such a file, so this is unconfirmed.

### 6.3 C ABI [D: `docs/c-abi.md`, M: header and model]

- Crate `ferroui-capi`; header `src/FerroUI.CApi/include/ferroui.h` declares 631 distinct
  `ferro_*` names (most are per-type ID functions, `ferro_type_*`).
- Handles are 64-bit; classes, properties and events are addressed by stable numeric IDs.
- Scalar access is generic: `ferro_set_f64(handle, propertyId, value)`, `ferro_subscribe`, and so
  on. There is no typed function per control in C; bindings generate those.
- **Frames and signal slots** (§12 to §14): one batched buffer for structural changes, and
  shared-memory slots for values that change, instead of a call per property.
- **Their overhead numbers** (§15.4; `cargo bench -p ferroui-capi --bench call_overhead` on their
  Mac, median of five runs), a control written in Rust against the same control through the ABI:

  | Operation | In Rust | Through the ABI |
  |---|---|---|
  | Measure and arrange 1,000 elements in a stack panel | 60.2 µs | 70.1 µs |
  | Render 1,000 elements (a filled rounded rectangle each) | 25.0 µs | 38.9 µs |
  | Write a number property that affects measure | 30.9 ns | 26.9 ns |
  | Read it | 7.2 ns | 7.4 ns |

  That is about 10 ns extra per element for layout callbacks. §8 and §13 have the general call
  overhead.
- **§10, what the ABI is not:** no compiled markup through the ABI; no batch write call (a frame is
  the batch); mobile and the browser start through their own hosts; **iOS and the browser have no
  host-driven mode**.
- **§18, markup:** `ferro_markup_load(text, length)` and `ferro_markup_find(root, name, length)`,
  only when the library is built with the `markup` feature (off by default).
- **§19, host-driven mode:** `ferro_app_init_hosted`, `ferro_app_pump`,
  `ferro_view_create(parent, FERRO_VIEW_HWND | FERRO_VIEW_NSVIEW | FERRO_VIEW_X11)`,
  `ferro_view_native_handle`. This lets FerroUI live inside another app's window.

### 6.4 Controls written in another language (§15) [D]

- `ferro_class_register(name, length, base)` on one of four bases: `FERRO_BASE_CONTROL`, `_PANEL`,
  `_DECORATOR`, `_CONTENT_CONTROL`.
- Callbacks: `ferro_class_on_create`, `_on_measure`, `_on_arrange`, `_on_render`, `_on_pointer`,
  `_on_key`, `_on_property_changed`, `_on_attached`, `_on_detached`, `_on_apply_template`, plus
  `ferro_class_set_data`.
- `ferro_property_register(owner, name, length, kind, default_number, default_text, flags)`: kinds
  are 64-bit integer, 64-bit float, bool and text only. Flags: affects measure, arrange or render,
  inherits, attached.
- `ferro_template_part(object, name, length)`, `ferro_panel_child_count`, `ferro_panel_child`,
  `ferro_layout_result`.
- **Limits:** at most 64 registered classes per process (a fixed pool of constructors). No items
  control base and no templated-control-without-content base yet. Text input, focus and automation
  peers are not forwarded to the foreign class; the base handles them.

### 6.5 API model and bindings [M: `bindings/model/ferroui-api.json`]

- Top-level keys: `format`, `generated_by`, `abi_version`, `fingerprint`, `naming`, `abi`, `frame`,
  `signals`, `controls`, `classes`, `properties`, `events`, `enums`.
- 543 classes (357 creatable), 152 enums, 103 events, 1,153 property names with 1,803 declarations
  (1,377 styled, 235 attached, 191 direct).
- Declarations by value kind: bool 390, parsed 342, enum 272, number 230, **unsupported 145**,
  object 141, string 109, content 91, integer 83.
- `abi.functions` lists 141 functions.
- **There is no `methods` key.** Whether control methods are reachable some other way was not
  checked [U].
- Eight bindings are generated from the model, one script each: Osprey, C++, Go, Dart, C#, Python,
  Swift, Zig. CI fails when they drift [D: `bindings/README.md`, `docs/bindings-design.md`].
- The C# binding (`bindings/csharp/full/FerroUI.cs`, 1.2 MB) is fluent value-type wrappers over a
  handle: `Button.Create().Content("Click me")`, `button.OnClick(sender => ...)`. It does not
  expose `Microsoft.UI.Xaml` names or `DependencyProperty` fields, and it has no wrappers for the
  host-driven or view functions [M: grep].

### 6.6 XAML [D]

- **Compiled:** a Rust build script turns markup into Rust source. Rust applications only.
- **Run time:** the loader of §18.
- **WinUI XAML importer:** crate `ferroui-markup-xaml-winui`, function `migrate_winui_xaml`
  (`docs/porting/winui-controls.md` §10.6). It rewrites a WinUI document into FerroUI's XAML, keeps
  `{x:Bind}`, `x:Phase`, `x:Load`, `x:DeferLoadStrategy` and `x:DefaultBindMode` and compiles them
  (`docs/porting/x-bind.md`). `{x:Bind ViewModel.Name}` compiles to a typed Rust accessor, so it
  needs a Rust view-model type. The importer reports what it cannot map with codes `WXAML0001` to `WXAML2007`
  and source positions.
- They ported the WinUI Gallery this way; every page with a native example is still marked
  `partial`.
- Nothing was found for Uno Toolkit controls, Uno.Extensions navigation, MVUX, or Uno's
  platform-conditional XAML prefixes (`win:`, `skia:`, `wasm:`) [M: grep; importer not run].

### 6.7 Browser target [M/D]

- The browser platform builds for `wasm32-unknown-emscripten`, with `wasm-bindgen` glue merged by
  the linker (`.cargo/config.toml`, `CHANGELOG.md`). One helper crate builds for
  `wasm32-unknown-unknown`.
- Uno's .NET WebAssembly runtime is also Emscripten-based, so linking Rust into an Uno app is
  possible in principle (section 5.6). Nothing in either repo does it [U].

### 6.8 Binary size [D: `docs/binary-size.md`, their measurements]

`dist` profile: fat LTO, symbols stripped.

| Build | Windows | macOS |
|---|---|---|
| Hello world, WinUI theme | 71.5 MB | 51.1 MB |
| ControlCatalog | about 150 MB | about 118 MB |
| C hello world on the C ABI, full library | not given | 36.7 MB |
| Same, library built with only the classes used | not given | 20.4 MB |

- Compiling only the theme parts an app uses took the compiled WinUI theme code from 12.4 MB to
  6.4 MB.
- The issue that prompted the doc reported the Rust catalog as larger than the upstream C#
  gallery.
- They attribute the size to the framework itself: the property system instantiated per value
  type, compiled themes, and Skia.
- Specific costs named in `docs/porting/PORTING-GUIDE.md`: Rx-style observers instantiated per
  value type cost about 1.4 MB of hello world; per-class vtables about 1.4 MB; unwind tables are
  about a sixth of what loads.

### 6.9 Other things in the repo [D]

- Headless platform with the real renderer and a VNC server (`ferroui-headless-vnc`), plus an MCP
  mode for agents (`docs/mcp.md`, `docs/porting/headless-vnc.md`).
- A render loop on its own thread (`docs/porting/render-thread.md`).
- FerroRibbon and FerroBoard are Rust ports of .NET projects; their notices cite Uno-derived code.

---

## 7. Size and speed evidence

These are the only numbers the session produced. They are the baseline a port will be judged
against, and none of them is a trimmed, published app.

### 7.1 Uno framework assemblies, untrimmed [M]

From `%USERPROFILE%\.nuget\packages\uno.winui\7.1.0-dev.701\lib\net11.0`:

| Assembly | Size |
|---|---|
| `Uno.UI.dll` | 11.69 MB |
| `Uno.UI.FluentTheme.dll` | 4.11 MB |
| `Uno.UI.Composition.Drawing.dll` | 0.67 MB |
| `Uno.UI.Composition.dll` | 0.46 MB |
| `Uno.UI.Extras.dll` | 0.30 MB |
| `Uno.UI.Composition.Managed.dll` | 0.21 MB |
| `Uno.Xaml.dll` | 0.20 MB |
| **Total** | **17.6 MB** |

Also: `libSkiaSharp.dll` win-x64 is 12.53 MB; the .NET shared runtime 9.0.23 is 74.0 MB before
trimming.

### 7.2 WinUI native binaries [M]

From `microsoft.windowsappsdk.winui\2.3.9`, x64:

| Binary | Size |
|---|---|
| `Microsoft.ui.xaml.dll` (native) | 14.61 MB |
| `Microsoft.UI.Xaml.Controls.dll` (native) | 6.62 MB |
| `Microsoft.UI.Xaml.Phone.dll` (native) | 1.05 MB |
| **Native framework total** | **22.3 MB** |
| `Microsoft.WinUI.dll` (the C# projection) | 7.00 MB |

WinUI's total excludes its compositor, which ships separately. Uno's 17.6 MB includes its
compositor and theme. Not like for like.

### 7.3 One WebAssembly build [M]

A Debug, untrimmed, uncompressed `net10.0-browserwasm` build of an Uno "recommended" template app,
327 files, found at:

`X:\src\studio.live-exact-text-edits\src\uno.roslyn.adhoc.Tests\bin\Debug\net10.0\uno-recommended-AD3E8953\src\recommended\recommended\bin\Debug\net10.0-browserwasm\wwwroot\_framework`


| Group | Files | Size |
|---|---|---|
| Uno framework and Uno libraries | 73 | 31.6 MB |
| `dotnet.native.wasm` (runtime plus native code, including Skia) | 1 | 28.6 MB |
| .NET base libraries | 173 | 19.4 MB |
| Uno dev tooling (Hot Reload, Hot Design; debug only) | 18 | 10.1 MB |
| App and other packages | 48 | 8.4 MB |
| ICU data, runtime JS, other | 14 | 4.6 MB |
| **Total** | 327 | **102.6 MB** |

Largest files: `dotnet.native.wasm` 28.6, `Uno.UI.wasm` 11.7, the app 5.8,
`System.Private.CoreLib.wasm` 4.6, `Uno.WinRT.wasm` 4.6, `Uno.UI.FluentTheme.wasm` 4.1,
`System.Private.Xml.wasm` 3.0.

### 7.4 What these numbers mean for a Rust port

- **A native framework is not automatically smaller.** FerroUI's hello world is 71.5 MB on
  Windows; WinUI's native framework is 22.3 MB; Uno's managed framework is 17.6 MB untrimmed. A
  port translates the property system, controls and themes; it does not delete them.
- **Size has to be designed in from the first file.** FerroUI's binary-size rules
  (`docs/porting/PORTING-GUIDE.md`, "Binary size: what a port costs") were written after measuring.
  The rules include: nothing registered for every type at start-up; thin generic
  layers over one non-generic core; function pointers instead of stored closures; virtual methods
  only where something overrides them; one type-erased observer instead of an observer pipeline
  per value type; generated markup that calls shared helpers; optional subsystems behind Cargo
  features.
- **Shipping only what an app uses was FerroUI's largest win:** 36.7 MB to 20.4 MB by linking only
  the classes used, 12.4 MB to 6.4 MB by compiling only the theme parts used.
- **If C# apps remain, .NET remains.** In the build of 7.3, the runtime, native code and base
  libraries are nearly half the payload, and a native core does not touch them. A C# app on a
  native core carries the native framework, a projection assembly and the .NET runtime.
- **Where a native core helps at run time [I]:** template expansion, layout and the property
  system would run without garbage collection or boxing in the framework.
- **No baseline exists yet [U].** No trimmed, published Uno app was measured, and no startup or
  frame-time trace was taken on Uno or FerroUI. Without one, the port's size and speed claims
  cannot be checked. `X:\src\uno.chefs` and `X:\src\uno.gallery` are available for it.

---

## 8. What a C# projection over a native core costs

Relevant only if existing C# apps must keep running (decision 2). The app's own code, view models,
custom controls, converters and data templates stay in C#, so the native core calls back into C#
constantly; the boundary runs both ways.

### 8.1 The six problems

1. **Subclassing.** Apps derive from `Control`, `Panel`, `UserControl`, `Page` and override
   `MeasureOverride`, `ArrangeOverride`, `OnApplyTemplate`. Each override is a native-to-C#
   callback in the middle of a layout pass.
2. **Lifetime.** A C# wrapper keeps its native object alive, and the native object holds C# event
   handlers and data. That makes cycles between a garbage collector and reference counting.
3. **Binding to C# objects.** `{Binding}` against a view model needs the native engine to read
   managed properties and observe `INotifyPropertyChanged`. `x:Bind` is easier: it is generated
   code that sets native properties.
4. **Managed values in native storage.** Custom dependency properties and `DataContext` hold
   arbitrary C# objects, so the native property store must carry GC handles.
5. **Chatty calls.** Every property set from C# crosses the boundary.
6. **Tooling and ecosystem.** Hot Reload, Hot Design and framework debugging assume managed code.

### 8.2 How WinUI solves each [D: checked against the local WinUI clone]

| Problem | WinUI's mechanism |
|---|---|
| Subclassing | Each overridable class has an "overrides" interface, such as `IFrameworkElementOverrides` with `MeasureOverride` and `ArrangeOverride`. The subclass implements it; the framework object is created with the subclass as its outer object and calls that interface. |
| Lifetime cycles | A reference-tracking protocol: `IReferenceTracker`, with `ReferenceTrackerManager` in `src/dxaml/xcp/components/lifetime`. It lets the framework and a garbage collector walk each other's references. C++ apps do not need the collector half. |
| Binding to app objects | App types describe themselves through WinRT interfaces: `IXamlMetadataProvider` lists a type's properties, `ICustomPropertyProvider` reads them at run time, and `INotifyPropertyChanged` is itself a WinRT interface. |
| App values in native storage | Any value is an `IInspectable` pointer, so the property store holds app objects like its own. |
| XAML | The XAML compiler emits code in the app's language (`.g.cs`, or generated headers and `.cpp`) and generates the app's `IXamlMetadataProvider`. |

So WinUI's answer is that app types become WinRT objects too. The price is an object model that
crosses languages, a code generator per language, and garbage-collector integration for managed
languages.

### 8.3 The two existing object models for the boundary

- **WinRT** (WinUI): complete, but needs a WinRT-style runtime on every platform. Whether
  C#/WinRT-style projection works off Windows was not checked [U].
- **Handles, IDs and callbacks** (FerroUI): small and portable, but today it covers scalars,
  four subclassable bases and 64 classes (section 6.4).

---

## 9. Options examined, and what was found

Recorded so the swarm does not re-derive them. None was built.

### 9.1 Embed FerroUI views inside an Uno app

- **Skia Desktop:** plausible. FerroUI's host-driven mode gives a native child window handle, and
  Uno's native element hosting accepts `Win32NativeWindow`, `X11NativeWindow` and
  `MacOSNativeView`. About five hand-written `LibraryImport`s are needed, since the generated C#
  binding does not wrap those calls. `FerroUI.Bindings` defines `Button`, `TextBlock` and `Window`,
  which clash with `Microsoft.UI.Xaml.Controls` names. Open question: who owns the child window's
  bounds [U].
- **WebAssembly:** not available; the ABI has no host-driven mode in the browser.
- **Verdict:** a demo, not a product path. Two frameworks, two themes, two copies of Skia, two
  focus and accessibility trees in one process.

### 9.2 A C ABI over Uno, written in C#, with a Rust binding on top

- An API model generated from Uno's assemblies by a Roslyn tool; a few dozen
  `[UnmanagedCallersOnly]` exports addressed by ID; handles as `GCHandle`s; a generated Rust crate.
- Either .NET hosts and Rust is a library (desktop and WebAssembly), or Rust hosts and Uno is a
  Native AOT shared library (desktop only).
- **Rejected by the owner:** it keeps .NET in the process, which is the opposite of the goal.
- The API-model idea survives on its own merits: one machine-readable description of the whole
  surface, with stable IDs and a fingerprint, that generators, docs and agents all read.

### 9.3 Adopt FerroUI as the native core, with Uno as a C# projection over it

Would need: a C# projection with WinUI names and semantics; subclassing beyond four bases and 64
classes; binding to C# objects; templates and item virtualization driven from C#; XAML tooling
that targets the projection; and WinUI parity for everything FerroUI has not ported.

- **The fundamental catch:** the object-model mismatch of section 6.2. Uno's value is behaving
  like WinUI, and each mismatch is a potential behaviour bug in someone's app.
- **Also:** the core would belong to another maintainer, at version 0.6.
- **More plausible** as "WinUI-style apps with no .NET" than as a way to keep existing Uno apps
  working.

### 9.4 Port WinUI's C++ core to other platforms

- **It cannot be built outside Microsoft** [D]. `src/README.md` in the local clone: "although the
  source code for WinUI 3 is available in this repository it cannot be compiled by non-Microsoft
  developers at this time." `src/nuget.config` clears all feeds and points at an internal Azure
  DevOps feed (`WinUI.Dependencies`). `packages.config` includes internal packages
  (`Microsoft.UI.DCPP.Dependencies.Minimal`, `Microsoft.Internal.WinUILocalizationResources`,
  `MUXCustomBuildTasks`). The build is 146 `.vcxproj` files under `src/dxaml` and 5 under
  `src/controls`, with no CMake. This is the 1.6-stable branch; newer branches were not checked [U].
- **Size of the core** [M]: 5,372 `.cpp` and `.h` files under `src/dxaml`. Under
  `src/dxaml/xcp`: `core` 1,392 files, `dxaml` 2,656, `components` 920, `pal` 71, `plat` 70. The
  `pal` and `plat` layers have only `win` implementations. Controls are separate, in
  `src/controls`.
- **Windows graphics dependency, by files that use each** [M]:

  | Dependency | Files |
  |---|---|
  | Composition visuals and compositor | 208 |
  | Direct2D | 54 |
  | DirectWrite | 50 |
  | WIC (image decoding) | 35 |
  | DirectComposition devices and surfaces | 16 |
  | Direct3D 11 | 15 |
  | `ContentIsland` | 28 |
  | `InputPointerSource` | 13 |

  These overlap, so the graphics dependency sits in a few hundred of 5,372 files. Those are the
  hard files, but they are not most of the code.
- **What every file assumes:** `HRESULT`, `HSTRING`, COM activation and Windows headers, so a
  WinRT-style runtime and a non-Microsoft compiler build are needed on each platform.
- **What replaces each Windows dependency** [I]:
  - Composition: a compositor on Skia. Uno's is the existing one, in C# (section 5.3).
  - Direct2D: the core draws text, shapes and masks itself into composition surfaces. Those
    surface types are the ones Uno only has stubs for.
  - DirectWrite: HarfBuzz plus a font layer.
  - WIC: Skia's codecs.
  - UI Automation and the text input framework: a bridge per platform.
  - `ContentIsland` and `InputPointerSource`: Uno has classes for both, in C#.
- **What carries over as plain logic:** the property system, layout, the XAML parser, styling and
  control behaviour. That is the material Uno translated to C# and FerroUI translated to Rust.
- **Value to a Rust port:** it is the original and it is MIT-licensed, so it is the best reference
  for behaviour even though it cannot be compiled or adopted as is.

### 9.5 Move only Uno's compositor to native code first

- About 42,000 lines; the boundary already exists (`Microsoft.UI.Composition`); apps rarely
  subclass `Visual`.
- Removes a P/Invoke per Skia draw call during the paint walk and allows drawing on a render
  thread.
- **Cross-platform shape:** portable source with no OS or GPU calls; hosts keep creating surfaces
  and pacing frames; draw into the host's Skia instance. Building against the C API that
  `libSkiaSharp` exports gives one Skia in the process, because a C# `SKSurface.Handle` is then a
  pointer the native code can use. Whether that C API covers every call Uno's paint code makes was
  not checked [U]. Static libraries are required for iOS and WebAssembly.
- **Callbacks that stay:** custom-drawn visuals that call app paint code, animation-completed
  events, hit testing.
- **Threading:** the UI thread mutates and commits, a render thread draws a snapshot, and a
  single-threaded mode is still needed for WebAssembly builds without threads.
- **Limit:** it is a rendering change. It does not shrink the app or reduce managed work at
  startup, layout or binding, which is what the owner asked for. About 92% of the two layers stays
  in C#.

### 9.6 Moving layer 1 in stages, behind a projection

Order from fewest to most app callbacks: text layout and shaping; the layout engine for built-in
panels; the property system and styling; the controls. Each stage shrinks the managed framework
and adds projection surface. The last stage is the WinUI architecture with all of section 8.

### 9.7 Language choice, as discussed

- **C++:** Skia's API is C++, and WinUI's control logic could be lifted directly.
- **Rust:** memory safety across half a million lines of UI code, and FerroUI as worked prior art.
  The owner has chosen Rust.

---

## 10. Ideas from FerroUI worth carrying into the port

1. **A language-neutral API model** with stable IDs and a fingerprint, generated and checked in
   CI. The `.winmd` plays this role for WinUI.
2. **A small C ABI addressed by ID,** with frames and signal slots for batching.
3. **Host-driven embedding** of the framework inside another app's window.
4. **Library-by-use builds and theme trimming** (section 7.4).
5. **Controls in another language through callbacks,** with the limits of section 6.4 as the
   starting point to exceed.
6. **Per-member port tracking generated from source** (section 12).

Uno already has its own answers for C# Markup, `x:Bind`, Hot Reload, Hot Design, an App MCP, XAML
resource trimming and a headless host, so those were not counted as gaps.

---

## 11. Toolkit, Themes and Extensions

### 11.1 They are written against the WinUI API, not Uno internals [M]

All three also build for Windows App SDK (`net10.0-windows10.0.19041`; Toolkit also `net8.0-`).

| | Toolkit | Themes | Extensions |
|---|---|---|---|
| C# files counted | 187 | 91 | about 1,240 under `src` (tests included) |
| XAML files | 49 | 127 | 5 |
| `using Uno.UI.*` | 6 hits in 5 files | 0 | 1 file |
| `DependencyProperty.Register*` calls | 243 in 45 files | 40 in 10 | 31 in 10 |
| `OnApplyTemplate` / `GetTemplateChild` | 63 hits, 19 files | 3 hits, 2 files | 2 hits, 1 file |
| `MeasureOverride` / `ArrangeOverride` | 11 hits, 5 files | 0 | not counted |
| `VisualStateManager.GoToState` | 44 hits, 12 files | 5 hits, 1 file | 6 hits, 3 files |
| `VisualTreeHelper.` | 39 hits, 16 files | 0 | 12 hits, 10 files |
| Composition API | 0 | 0 | not counted |
| XAML `ControlTemplate` | 216 in 37 files | 410 in 79 | 8 in 2 |
| XAML `VisualState` | 532 in 29 files | 1,420 in 77 | 22 in 2 |
| XAML `ThemeResource` | 1,007 in 29 files | 3,589 in 88 | 0 |
| XAML `x:Bind` | 0 | 0 | 0 |
| XAML files with platform prefixes (`win:`, `skia:` and so on) | 4 | 35 | 0 |

- **Toolkit base classes:** `ContentControl` 13, `DependencyObject` 5, `Control` 4,
  `FrameworkElement` 2, `ItemsControl` 2, `Panel` 2, `MarkupExtension` 2, `Grid` 1,
  `ToggleButton` 1.
- **Toolkit conditionals:** 106 files have an `#if IS_WINUI` namespace switch. 13 files, inside
  that set, also have platform or Uno-only code (`HAS_UNO`, `__SKIA__`, `__ANDROID__`,
  `__IOS__`, `__WASM__`).
- **Extensions:** a grep for `using Microsoft.UI.Xaml` in `.cs` files finds nine projects, each
  through one global-usings file: `Navigation.UI`, `Reactive.UI`, `Hosting.UI`, `Core.UI`, `Authentication.UI`,
  `Storage.UI`, `Maui.UI`, `Maui.WinUI.Runtime.Skia`, `Navigation.Toolkit`. Their non-test
  projects hold about 250 C# files, mostly `Navigation.UI` (73) and `Reactive.UI` (72).
  `Localization.UI` and `Http.UI` are UI-facing by name but fall outside the nine, and usings
  declared in project files were not checked. The other
  packages (Hosting, Configuration, Http, Serialization, Logging, Localization, Storage,
  Authentication, Validation, the Reactive core, the Navigation core) look like plain .NET [I].
- **Counting caveat:** sample and test exclusions were by file-name pattern and did not always
  take effect for Extensions.

### 11.2 A Themes template, as an example of the contract [M]

`src/library/Uno.Material/Styles/Controls/v2/AppBarButton.xaml` names the parts `Root`,
`ContentRoot`, `ContentViewbox`, `ContentPresenter`, `IconPresenter` and
`AppBarButtonInnerBorder`, and the visual states `Normal`, `PointerOver`, `Pressed` and `Disabled`
in the group `CommonStates`. It also uses the `Ripple` control from Uno.Material.

Themes works by replacing control templates and relying on WinUI's part and state names. Any core
that these libraries run on must honour that contract control by control.

### 11.3 Why they do not run on FerroUI as it is

- **Templates:** section 6.2. FerroUI's controls mostly signal state with pseudo-classes and use
  different part names.
- **C API:** section 6.4 and 6.5. Four subclassable bases and 64 classes, against Toolkit's bases
  above plus every app `Page` and `UserControl`; custom properties limited to four scalar kinds;
  no methods in the API model; 145 unsupported property declarations.
- **Browser:** no host-driven mode in the ABI.
- **Therefore:** running them on FerroUI means a third C# implementation of `Microsoft.UI.Xaml`
  with FerroUI underneath, which is option 9.3.

### 11.4 What this means for a Rust port of Uno

- These libraries are C# and XAML. In a port they either run through a C# projection
  (decision 2) or are ported too (decision 4).
- Their XAML is the larger asset: 127 Themes files with 410 control templates. A port that keeps
  WinUI's `Style`, `ControlTemplate`, `VisualStateManager`, `ThemeResource` and template part
  names can consume that XAML; one that does not must rewrite it [I].
- A cheap test that was proposed and not run: put Material's `Button.xaml` through FerroUI's
  importer and read the diagnostics.

---

## 12. FerroUI's porting method

FerroUI's maintainer ran this kind of port with cloud agents and wrote the process down. These
files are worth reading before designing the swarm's own rules. They are that project's rules, not
the owner's: do not adopt its delivery rules (commit identity, attribution lines, the ban on the
upstream name) without the owner deciding so.

All under `X:\src\FerroUI\docs\porting` unless noted.

| File | What a porting swarm gets from it |
|---|---|
| `PORTING-GUIDE.md` (441 lines) | The ground rules: one upstream file to one Rust file, same members and edge cases, upstream unit tests ported with the code; nothing stubbed with `todo!()`; where `unsafe` is allowed. Also the path and naming map from C# to Rust, and the class model and property macros. |
| `PORTING-GUIDE.md`, "Scope: product behavior, not runtime emulation" | Do not recreate the CLR or BCL in Rust (`Nullable<T>`, `IEnumerable`, LINQ, `Task`, reflection, delegates). Use `Option`, `Result`, traits, iterators, `Rc`/`Weak`, RAII. Resolve ownership cycles directly. UTF-16 offsets may need a bridge but do not justify a `System.String` clone. |
| `PORTING-GUIDE.md`, "API shape: .NET names, Rust types" | Control, member, event and interface names stay close to .NET, and XAML names never change; the types underneath are idiomatic Rust (`Duration`, std collections). |
| `PORTING-GUIDE.md`, "Binary size: what a port costs" | The size rules summarised in section 7.4. Only part of the list was read. |
| `TRACKING.md` (1,523 lines) and `tracking/*.md` (40 files) | Per-project, per-file, per-member status generated by tools: `scripts/api-extract` (Roslyn) writes `data/upstream-api.json`; `scripts/port-status/port_status.py` scans the Rust tree and writes the tracking pages. Hand-edited inputs: `data/path-overrides.toml`, `data/member-waivers.toml`. A `--check` mode fails when the pages are stale. |
| `REMAINING.md` | What is left, by project, including tests and samples. |
| `TESTS.md` | How upstream tests are counted against ported tests. |
| `DEVIATIONS.md` (1,897 lines) | The register of every deliberate difference from upstream, by subsystem. |
| `CRITICAL-PATH.md` | The subsystems the framework cannot work without, each with a status. Only the first rows were read, and the doc does not call the table an order. They are: class model and property system, dispatcher, collections, logical tree, styling and resources, visual tree, layout, routed events and input, media, drawing and compositor, fonts and text layout, data binding, animation, Skia backend, HarfBuzz, platforms, controls, XAML front end and emitter, themes, desktop entry point, then a control catalog as the validation app. |
| `CLOUD-WORKERS.md` (65 lines) | The standing brief each agent reads: what to read first, setup, the verification commands to run, what a pull request must state (files ported, tests added, exact test result lines, deviations, seams, new `unsafe`, what could not be verified). |
| `CONTINUATION.md` (1,002 lines) | Dated hand-over notes between sessions. |
| `waiver-audit.md` | Why members were waived. |
| `winui-controls.md`, `winui-theme.md`, `winui-composition.md`, `winui.md`, `x-bind.md` | How WinUI controls, the WinUI theme, composition and `x:Bind` were ported to Rust from Microsoft's sources, with the C++ file each control came from. Directly relevant to any Uno control that carries a "MUX Reference" marker. |
| `X:\src\FerroUI\docs\binary-size.md` | The measurements behind the size rules. |
| `X:\src\FerroUI\docs\c-abi.md`, `docs\bindings-design.md` | The ABI and binding design of section 6. |

Design choices in FerroUI's code that a Rust port of a C# class hierarchy has to make one way or
another [D: named in PORTING-GUIDE.md]: the class model (`ferro_class!`, `type_system.rs`, a root
vtable in `ferro_object.rs`, `Subclassable::build_vtable`), the property store
(`property_store/`, `ferro_properties!`), per-crate type registration (`register_types.rs`), and
markup metadata generated by `scripts/generate_markup_types.py`.

---

## 13. Corrections to the conversation extract

`conversation-extract.md` is chronological, so it contains these statements that were later
overturned. The right-hand column is what stands.

| Said early | What stands |
|---|---|
| Toolkit and Extensions "reach into `Uno.UI` internals" | They build for Windows App SDK and are written against the WinUI API. `using Uno.UI.*` appears in 5 Toolkit files, 0 Themes files and 1 Extensions file. |
| Whether the WinUI repo builds outside Microsoft "wasn't checked" | Its own README says it cannot (1.6-stable branch). Newer branches unchecked. |
| Porting WinUI's C++ is "closer to rewriting the bottom half of the framework" | The Windows graphics dependency sits in a few hundred of 5,372 files. |
| "167 files include Direct3D, DirectComposition, DirectWrite, Direct2D or WIC headers" | Superseded by the per-interface counts in section 9.4. |
| "I did not check what Uno offers" for headless rendering | Uno has `Uno.UI.Runtime.Headless`. |
| FerroUI is a port of "about 30,000 members" (README: 30,354 present, 5,856 waived) | TRACKING.md: 30,292 of 36,188 in scope, 5,829 waived, 67 missing; matched by name, not behaviour. |
| The API model "marks callbacks, collections and templates as unsupported" | Measured: 145 of 1,803 property declarations are `unsupported` and 141 are `object`; the model has no `methods` key. |
| §18 of `c-abi.md` only skimmed | Read: `ferro_markup_load` and `ferro_markup_find`, behind the `markup` feature. |

---

## 14. Not done, not verified

- No build of Uno, FerroUI or WinUI. No test run. No profiler trace.
- No trimmed, published Uno app measured for size on WebAssembly or Skia Desktop. No startup or
  frame-time numbers for Uno or FerroUI.
- The Skia-only share of `Uno.UI`'s 492,902 lines. The line count of `Uno.UWP`.
- Uno's XAML source generator, Hot Reload, Hot Design and non-Skia renderers.
- The size, structure and runner of Uno's test projects.
- How complete Uno's composition types are, including `ExpressionAnimation`, which 31 WinUI files
  use.
- Whether `libSkiaSharp`'s C API covers every call Uno's paint code makes.
- Whether FerroUI control methods are reachable through its ABI.
- FerroUI's WinUI XAML importer was never run, on a Uno page or on a Themes style.
- Whether newer WinUI branches build externally; whether the Windows compositor's source is
  public; whether C#/WinRT-style projection works off Windows.
- Linking Rust into an Uno WebAssembly app; embedding a FerroUI view in an Uno Skia Desktop app.
- The licences of Toolkit, Themes and Extensions were not read.

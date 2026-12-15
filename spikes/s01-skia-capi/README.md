# SPIKE-01: does libSkiaSharp's C API cover Uno's paint code?

**Question.** Can a Rust core draw everything Uno's Skia backend draws by calling the C API that
`libSkiaSharp` already exports (one Skia instance shared with SkiaSharp), or does some call need C++
that only SkiaSharp's managed layer or an unexported symbol provides?

Verdict: GO. Every `IDrawingSession`/`IDrawingFactory` operation is drawn through the C API
(0 NOT-DRAWABLE cells), and every SkiaSharp member Uno's paint code reaches resolves to C functions
exported by both libSkiaSharp 4.158.1 and 4.159.0, or to small managed-only logic (largest 436 IL
bytes, a `switch`).

## Reproduce

From the repo root (PowerShell 7, .NET SDK 11.0.101, Rust 1.100.1):

```powershell
pwsh -File spikes/s01-skia-capi/run.ps1                     # scene -> evidence/scene.png, then a 1024x1024 sk_codec check
dotnet run tools/oracles/skia-audit/audit.cs -- --out spikes/s01-skia-capi/evidence   # coverage.csv/.md, exports-*.txt
```

`run.ps1` downloads `SkiaSharp.NativeAssets.Win32` 4.159.0 from nuget.org into `.cache/nuget/`, checks it with
`dotnet nuget verify --all`, extracts `runtimes/win-x64/native/libSkiaSharp.dll` and sets `UNO_SKIA_LIB`.
The audit downloads and verifies its packages the same way. It needs the two Uno assemblies built at the
pinned commit:

```powershell
cd X:\src\uno\src   # commit 2644c82a6f5ab02a9693c756fb7183c38c9b3217 (2026-12-09)
dotnet build Uno.UI.Composition.Skia/Uno.UI.Composition.Skia.csproj -c Release -f net10.0
dotnet build AddIns/Uno.WinUI.Graphics2DSK/Uno.WinUI.Graphics2DSK.Crossruntime.csproj -c Release -f net10.0
```

(Built that way on 2026-12-15, SDK 11.0.101 under Uno's `global.json`; the audit reads the PDBs for file:line.)

Bindings: `crates/uno-skia-sys/HEADERS.md` (bindgen 0.73.2, mono/skia `b2cfee47`).

## Versions

| Item | Version |
|------|---------|
| libSkiaSharp (scene) | `SkiaSharp.NativeAssets.Win32` 4.159.0, win-x64 |
| Audited SkiaSharp IL | `SkiaSharp`, `SkiaSharp.Skottie`, `SkiaSharp.SceneGraph` 4.158.1 (Uno's pin) and 4.159.0, `lib/net10.0` |
| HarfBuzzSharp | 15.0.0.1 (Uno's pin) |
| Headers | mono/skia `b2cfee470d3dd16c94fdc84e68184795aead852e`: `include/c` (44) + `include/xamarin/sk_*.h` (5) |
| Uno | `X:\src\uno` at `2644c82a6f`, `Uno.UI.Composition.Skia` + `Uno.WinUI.Graphics2DSK`, Release net10.0 |
| Exports | `llvm-objdump -p` from `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64` 11.0.0 |
| Rust | 1.100.1; `bindgen` =0.73.2, `libloading` =0.9.1, `harfrust` =0.16.2 |
| Font | `Uno.Fonts.OpenSans` 2.9.4 `OpenSans-Regular.ttf` |

## Counts

| Measure | Value |
|---------|-------|
| Scene cells drawn through the C API | 46 (45 from SCENE.md plus a C-API-only probe) |
| `grep -c "NOT DRAWABLE" SCENE.md` | **0** |
| Coverage rows (call sites) | 1120: 1083 paint (`Uno.UI.Composition.Skia`), 37 app surface (`Uno.WinUI.Graphics2DSK`); 41 of them are HarfBuzzSharp |
| Distinct members | 372: 339 SkiaSharp/Skottie/SceneGraph (incl. the 9 direct P/Invokes), 33 HarfBuzzSharp |
| Distinct C functions reached (4.159.0 IL) | 252 |
| Members reaching a function not exported in 4.158.1 / 4.159.0 | 0 / 0 |
| Members reaching a function missing from the headers | 0 |
| Members not resolved in the SkiaSharp assemblies | 0 |
| Managed-only SkiaSharp members | 107; largest 436 IL bytes (`SkiaExtensions.ToGlSizedFormat`, a switch), then 382 (`SKImageInfo.RowBytes`); none over 512 |
| Members needing a callback table | 11 (see below) |
| Direct P/Invokes in `UnoSkiaApi.skia.cs` | 9, all exported in both versions; 4 are called in this build (`sk_canvas_set_matrix`, `sk_canvas_draw_picture`, `sk_picture_recorder_end_recording`, `sk_refcnt_safe_unref`), 5 are declared only |

**Export delta 4.158.1 to 4.159.0** (win-x64): 990 to 1025 exports (945 to 980 `sk_`/`gr_`).
4.159.0 adds 35 symbols and removes none: `sk_canvas_draw_mesh` and the `sk_mesh_*` /
`sk_meshspecification_*` families. Uno's paint code reaches none of them, so the pin bump changes nothing
for the port. All 980 functions bound by `uno-skia-sys` are exported by 4.159.0, and every `sk_`/`gr_`
export is bound.

## Findings

1. **The C API is enough.** Every Uno paint operation maps onto exported `sk_*`/`gr_*` functions: canvas
   state and 4x4 matrices (`sk_canvas_set_matrix`, `sk_canvas_concat`, `sk_canvas_get_matrix`), layers
   including backdrop layers (`sk_canvas_save_layer_rec`), round-rect/path clips, text blobs with positioned
   glyph runs, picture record/replay, image filters, colour filters, gradients, two-point conical gradients,
   nine-patch, image shaders, raster-direct surfaces for software present, PNG encode and codec decode.
2. **SkiaSharp's own C layer is needed too.** `SKPaint` uses `sk_compatpaint_*` and `SKManagedStream` uses
   `sk_managedstream_*`, which live in mono/skia `include/xamarin`, not `include/c`. They are exported from
   the same library; `uno-skia-sys` now binds both directories (980 functions). The port's own paint does not
   need `sk_compatpaint`; it uses `sk_paint` directly, as the scene does.
3. **Callbacks.** 11 members take or install native callbacks: GL/Vulkan proc-address delegates
   (`gr_glinterface_assemble_*`, `gr_vk_extensions_init`), `SKBitmap.InstallPixels` (release proc),
   `SKManagedStream` (stream procs installed once with `sk_managedstream_set_procs` from its static constructor,
   which the call walk does not see; the symbol is exported) and Skottie loading through it. Each has a C entry
   point taking plain function pointers, which fits the `extern "C" fn(ctx, ...)` rule. `GRGlInterface.Create()`
   also calls `Kernel32!GetProcAddress` / `libEGL!eglGetProcAddress`; those are platform calls, not Skia.
4. **Uno bug, not a C-API gap: Uno's runtime-effect SkSL does not compile on Skia m159.** The Contrast,
   LinearTransfer, GammaTransfer and CrossFade effects in `SkiaEffectFuser.cs` use pre-m88 SkSL
   (`uniform shader input`, `half4 main()`, `sample(input)`). `sk_runtimeeffect_make_for_shader` rejects it
   (cell 39 log). The audit shows `SKRuntimeEffect.CreateShader` only copies the string into that same function,
   so Uno on SkiaSharp 4.158.1/4.159.0 fails identically: `CreateEffectFilter` returns null and the brush paints
   nothing. Cell 46 draws the same contrast as a current-SkSL colour-filter effect through the C API.
5. **Behaviours the scene reproduces as written** (flagged for 01-11 and Phase 3, not gaps):
   `CreateDropShadowFilter` yields only the shadow (no merge with the source); `DrawImageNineSlice` with
   `centerHollow` clips the centre slice in canvas space, not destination space; `SKCanvas.Flush` reaches only
   `gr_direct_context_*`, so a raster present has nothing to flush.

## Notes on method

- The IL walk is a transitive closure over call/callvirt/newobj/ldftn inside the SkiaSharp assemblies, with
  virtual calls followed into the receiver's override. It is an upper bound (for example `SKPaint.Reset()`
  lists font functions reachable from the compat paint's lazily created font).
- "exercised in scene" marks rows whose C functions all appear in `src/main.rs` (the implementation of
  SCENE.md), rather than matching SCENE.md text.
- The scene's nine-patch call assumes SkiaSharp passes `SKFilterMode.Nearest`; the audit resolves functions,
  not argument values. 01-11's pixel comparison against Uno's own render settles it.
- `run.ps1 -Out evidence/tracer.png` now writes the full scene; `evidence/tracer.png` in git is Task 1's
  one-rectangle tracer output, kept as the first evidence.
- No skia-safe fallback was built: the verdict is GO, and D-06 asks for the fallback only on NO-GO.

Evidence: `evidence/scene.png`, `evidence/coverage.md` (per member), `evidence/coverage.csv` (per call site,
sorted by SkiaSharp member then call site), `evidence/exports-4.158.1.txt`, `evidence/exports-4.159.0.txt`.

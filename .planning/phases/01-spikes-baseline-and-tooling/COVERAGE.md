# Phase 01 — API Coverage Declaration

The api-coverage detector returned `detected: true` on two signals. Both are false positives:

| Matched term | Snippet source | Why it is not an API integration |
|--------------|----------------|----------------------------------|
| `sdk` | 01-10 must_haves: ".NET SDK ... versions" recorded in BASELINE.md | The .NET SDK is the build toolchain being version-recorded, not a service being integrated |
| `api` | 01-06/01-09 text: "API model", text output diffed | "API model" is the project's own generated ABI description (SPIKE-08); nothing external is called |

## The one external surface in scope

Phase 1 does bind one external library surface: the **libSkiaSharp C API** (`mono/skia` `include/c`, 945 exported `sk_*`/`gr_*` functions). Its coverage matrix is a deliverable of the phase itself, not a gap:

- **In scope:** every SkiaSharp member and direct `sk_*` P/Invoke that Uno's paint code reaches (`Uno.UI.Composition.Skia`, `UnoSkiaApi.skia.cs`, `Uno.WinUI.Graphics2DSK` as the app-surface column), each resolved to exported functions or marked managed-only — `spikes/s01-skia-capi/evidence/coverage.md`, produced by plan 01-02 Task 3.
- **Out of scope, with reason:** exports Uno never reaches (for example Skottie/SkSG `sksg_*`, PDF and SVG document functions). The port's fidelity target is Uno's paint vocabulary (`IDrawingSession`/`IDrawingFactory`); unreferenced exports have no consumer. They stay listed in `exports-4.158.1.txt` / `exports-4.159.0.txt`, so a later phase can extend coverage by adding rows.

The other native libraries touched (HarfBuzzSharp, ICU 77 in the text oracle; the .NET WASM runtime in SPIKE-02) are used only as test oracles or link targets in spikes, with the exact entry points enumerated in their plans (01-06, 01-04).

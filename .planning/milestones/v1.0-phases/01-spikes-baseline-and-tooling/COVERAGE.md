# Phase 01 — API Coverage Declaration

The api-coverage detector returned `detected: true` on two signals. Both are false positives:

| Matched term | Snippet source | Why it is not an API integration |
|--------------|----------------|----------------------------------|
| `sdk` | 01-10 must_haves: ".NET SDK ... versions" recorded in BASELINE.md | The .NET SDK is the build toolchain being version-recorded, not a service being integrated |
| `api` | 01-06/01-09 text: "API model", text output diffed | "API model" is the project's own generated ABI description (SPIKE-08); nothing external is called |

## Coverage matrix

Phase 1 binds one external library surface, the **libSkiaSharp C API** (`mono/skia` `include/c`, 945 exported `sk_*`/`gr_*` functions); its call-site-level coverage matrix is a deliverable of the phase itself (`spikes/s01-skia-capi/evidence/coverage.md`, plan 01-02 Task 3). Capability-level decisions:

| capability | decision | reason |
|---|---|---|
| libSkiaSharp C API (`sk_*`/`gr_*`) | INTEGRATE | every Uno paint call site resolved in `spikes/s01-skia-capi/evidence/coverage.md` (SPIKE-01) |
| Skia exports Uno never reaches | OPT-OUT | not in Uno's paint vocabulary (Skottie/SkSG `sksg_*`, PDF, SVG) |
| HarfBuzzSharp | OPT-OUT | test oracle only in SPIKE-05; not a shipped dependency |
| ICU 77 (`icuuc77`) | OPT-OUT | text oracle only in SPIKE-05; not a shipped dependency |
| .NET WASM runtime | OPT-OUT | link target only in SPIKE-02; not integrated |

In scope for the C API: every SkiaSharp member and direct `sk_*` P/Invoke that Uno's paint code reaches (`Uno.UI.Composition.Skia`, `UnoSkiaApi.skia.cs`, `Uno.WinUI.Graphics2DSK` as the app-surface column), each resolved to exported functions or marked managed-only. Out-of-scope exports stay listed in `exports-4.158.1.txt` / `exports-4.159.0.txt`, so a later phase can extend coverage by adding rows. The other native libraries touched are used only as test oracles or link targets in spikes, with the exact entry points enumerated in their plans (01-06, 01-04).

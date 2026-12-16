# Layout oracle

Committed expected layout numbers produced by **Uno at the pin** (`2644c82a6f`), never by the Rust
implementation (D-02). Rust tests read these files and compare the recorded values after casting to
`f32` (D-01). Where Uno and WinUI C++ logic disagree by a sub-pixel amount, the Rust test asserts the
WinUI value and records the mismatch in `tracking/deviations/` (D-02).

## Rule: numbers are never hand-edited

Every file here is generated. Edit a scene under `tools/oracles/layout-oracle/Scenes/`, then regenerate:

```powershell
pwsh -NoProfile -File tools/oracles/layout-oracle/run.ps1 -Scene <name>
```

The default scales are `1.00,1.25,1.50,1.75` (D-03; pass `-Scales` to override). The oracle is
byte-stable: re-running must leave `git diff --exit-code -- tests/oracle/layout` clean. The
`uno_sha` field is the checkout's `git rev-parse HEAD`; the checkout must be at the pinned
`2644c82a6f5ab02a9693c756fb7183c38c9b3217` (D-19).

Scenes are discovered by reflection over `Scenes/*.cs`: adding a scene is adding one C# file that
implements `ILayoutScene`, never editing `Program.cs`.

## File name

`<scene>@<scale formatted 0.00>.json`, e.g. `smoke-border-margin@1.25.json`.

## Schema

Keys are written sorted (ordinal) and the file ends with a newline. Numbers are JSON doubles written
with round-trip precision (`"R"`-equivalent); compare as `f32` in Rust.

```json
{
  "fonts": [
    { "file": "spikes/s01-skia-capi/assets/OpenSans-Regular.ttf", "sha256": "<hex>" }
  ],
  "nodes": [
    {
      "actual_offset": [78, 42],
      "desired": [54, 22],
      "layout_slot": [3, 2, 197, 98],
      "name": "child",
      "render_size": [51, 20]
    }
  ],
  "scale": 1.25,
  "scene": "smoke-border-margin",
  "source": "phase3-smoke",
  "uno_sha": "2644c82a6f5ab02a9693c756fb7183c38c9b3217",
  "window": [200, 100]
}
```

| Field | Meaning |
|-------|---------|
| `scene` | Scene `Name` (matches the file-name stem). |
| `source` | Upstream citation for the scene's numbers, or `phase3-smoke`. |
| `uno_sha` | HEAD of the Uno checkout that produced the values. |
| `scale` | Rasterization scale (`RawPixelsPerViewPixel`). |
| `window` | Logical window size in DIPs; constant across scales (raw pixels = logical * scale). |
| `fonts` | Every committed font the oracle loaded, with `sha256` (D-08; never system fonts). |
| `nodes` | Every `FrameworkElement` with a non-empty `Name`, in depth-first tree order. |
| `desired` | `DesiredSize` `[w, h]`. |
| `layout_slot` | `LayoutInformation.GetLayoutSlot` `[x, y, w, h]` (the slot the parent gave the element). |
| `render_size` | `RenderSize` `[w, h]`. |
| `actual_offset` | `ActualOffset` `[x, y]` (alignment/margin-applied position inside the slot). |

## CLI

```text
dotnet run --project tools/oracles/layout-oracle -c Release -- \
  --scene <name> --scale <s> --out tests/oracle/layout --repo . [--uno X:/src/uno]
```

Unknown arguments or an unknown scene exit with code 3 (the known scenes are listed). The oracle
builds against the local Uno checkout (`X:\src\uno` by default), like `tools/oracles/uno-capture`.

---
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: unknown
---

# 261220-p2b · Managed ListView inline group headers

**Review candidate only.** The patch targets one file in Uno's managed
ItemsStackPanel layout. No Rust, catalog, tracked capture code, reference,
sidecar, mask or policy changes. No candidate image was used.

## Reproduce from the uno-rust root

Use PowerShell 7.3+, Git, tar, the local Uno repository, hydrated repo fonts
and the existing .NET toolchain and package cache. The script only reads the
upstream Git objects. Use a fresh name for each new export.

```powershell
$q = '.planning/quick/261220-p2b-repair-grouped-headers-in-an-isolated-pi'
& "$q/Review.ps1" -CheckOnly -Name p2b-verify
& "$q/Review.ps1" -Name p2b-review
```

The first command archives only the touched file. The second archives the
full tree. Both validate the pinned source blob, run `git apply --check`
and `git apply` with `--unidiff-zero --directory=target/<name>/uno`, then
check the result blob. Zero context keeps the nested patch free of
whitespace-only context markers. Git hashes use normalized line endings.
For an already prepared isolated export the build and run can be repeated
with `-Name p2b -ReuseExport`. This checks the patched file only. Use a fresh
export to audit the rest of the tree.

The full command builds a disposable capture copy and runs two diagnostic
scenes. For the implementation run the expanded commands were

```powershell
$env:DOTNET_PROCESSOR_COUNT = '3'
$dir = 'target/p2b'
dotnet build "$dir/capture" -c Release -m:1 -p:UnoSrc="$PWD/$dir/uno/src" -p:RestoreDisableParallel=true -p:NuGetAudit=false -p:UseSharedCompilation=false -p:RunAnalyzers=false
foreach ($scene in 'headers','catalog') {
    dotnet "$dir/capture/bin/Release/net10.0/win-x64/UnoCapture.dll" --scene $scene --page Lists --repo "$dir/review" --uno "$PWD/$dir/uno"
}
```

The source export, build outputs, logs and diagnostics are under
`target/p2b/` in the implementation worktree. Review `review-build.log`,
`headers.log`, `catalog.log` and `review/tests/golden/*.png`. The diagnostic
copy replaces the sidecar write with assertions after bitmap encoding.
It loads a byte copy of Lists.xaml and keeps the catalog's own data and
resource setup. No Git identity is assigned to the archive. The enclosing
worktree's HEAD would be incorrect as a renderer revision.

## Basis and scope

WinUI `14364e6c301e881c5e2b6b9c39503343c66e53eb`, under
`src/dxaml/xcp/dxaml/lib/`

- `ModernCollectionBasePanel_CacheManager_Partial.cpp:135–153` requires a
  group style and a collection view with groups.
- `ModernCollectionBasePanel_Partial.cpp:1170–1193` generates and prepares
  a distinct header, measures it and uses its desired size.
- `ItemsControl_Partial.cpp:2031–2084` supplies the actual group object
  before the template, selector and container style.

Uno `2644c82a6f5ab02a9693c756fb7183c38c9b3217` provides the factory in
`Controls/ListView/ListView.cs:25` and the display-section mapping in
`Controls/ItemsControl/ItemsControl.cs:1646`. Its item walker skips empty
sections. The patch walks an additional layout-only row in each display
section, including empty groups unless hidden. It uses a separate temporary
header cache during remeasure and removes unused views. The normal AddView,
line measurement and arrangement paths determine size and position. Item
indices stay flat. The layout accounts for headers in extent estimates,
scroll seeds and traversal while excluding them from item lookup.

Only managed ListView with inline ItemsStackPanel placement is targeted.
Sticky pinning, adjacent placement, other panels and GridView are outside
this fix. Tests cover settled Skia headless layout. Large scroll jumps,
drag reorder, live collection mutation, explicit selectors and custom
container styles were not independently exercised. No WebAssembly build
or full upstream suite was run.

## Provenance

- uno-rust harness base `4a16e1be2ef8006a57e32a582aec18bb1ce3b297`
- Uno file `src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs`
- Base Git blob `d872628c2695ab2a791886b20e84685ee3d360c0`
- Patched Git blob `2c7cd63632a0f7053bdd7ea3bd3eaf566b4fdd1b`
- Patch SHA-256 `5D34FF0DD30C34FC31B3F3D48F35050B42314B8CA1491F3F21B916B847280B21`
- Clean application and built source both SHA-256 `91180257908E8526E81C1CD47D50525D18188F90DF847FC082129655E0107870`
- SDK 11.0.101, net10.0, win-x64, Release, headless Skia software
- Loaded copy and export Uno.UI.dll SHA-256 `3B57D9F00881840E62DA6F79CDDC00E28FC65F3E0DA9118EAB0113ECBFBCE6B7` in this run. Builds in other directories may differ.

## Verification

The initial build started before the diagnostic source was added and
failed at capture compilation with CS0103. Rebuilding with the probe in
place succeeded. Final Uno.UI and complete capture builds each had zero
warnings and zero errors. The final independent clean-file check used
`-CheckOnly -Name p2b-final-check`, and the build used the prepared
`-Name p2b -ReuseExport` tree. No package references changed.

The initial Uno.UI build from the export supplied a control DLL
(`target/p2b/baseline.dll`, SHA-256
`DF9A29BB72950F07815A174AE6CD393992F5AF5BB4BB4B93DA17FDB32CF56E28`).
Running the identical probe in a copied output folder with this DLL in
place of Uno.UI.dll failed the row-count assertion as expected. The
catalog reported 3 groups, 0 headers and 6 items. The independent first
list reported 5 groups, 0 headers and 3 items. Both patched scenes passed
twice more in separate processes with stable diagnostic PNG hashes.

| Patched control | Groups | Headers | Items |
| --- | ---: | ---: | ---: |
| Independent, leading / middle / trailing empties | 5 | 5 | 3 |
| Same data, HidesIfEmpty | 5 | 2 | 3 |
| All empty | 2 | 2 | 0 |
| All empty, HidesIfEmpty | 2 | 0 | 0 |
| Grouped view without a style | 5 | 0 | 3 |
| Flat source with a style | 0 | 0 | 2 |
| Lists light 100% | 3 | 3 | 6 |

After a width change the independent controls still passed. Assertions
check row order, positive nonoverlapping bounds, reference identity of
content and group DataContext on both header and TextBlock, the assigned
template, bound text, nonempty rendered label area and ContainerFromIndex
for ordinary items.

| Catalog label | Local header x,y,w,h (DIPs) | Following item y positions | Nontransparent pixels in label bounds |
| --- | --- | --- | ---: |
| Fruits | 0,0,420,45 | 49,89 | 274 |
| Vegetables | 0,129,420,45 | 178,218 | 660 |
| Grains | 0,258,420,45 | 307,347 | 344 |

- Independent PNG SHA-256 `EA62E89FAE078A0B4911BA3E66DC493A0C10BDB748B2EBA9DE85D689E9A732C5`
- Lists diagnostic PNG SHA-256 `F485F9E17EB806715C15741D490E56E041ED1F5825653248E7A2F4EB8C7D6512`

Independent review is pending. Any subsequent five-pair regeneration
needs a separate provenance-aware capture step identifying the Uno base,
reviewed patch and actual renderer build. This probe emits no sidecars.

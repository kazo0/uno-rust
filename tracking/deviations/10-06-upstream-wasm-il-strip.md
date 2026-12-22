kind: behaviour
files: tools/wasm/publish-baseline.ps1, tools/wasm/scenarios/measure.mjs
upstream: uno.chefs@d3591606dae2e5f4892ab4872a8dd94c2fc9e211 Chefs/Chefs.csproj, uno.gallery@e724bfda8d59ac72398d6bfb7865d0e298e21354 Uno.Gallery/Uno.Gallery.csproj
reason: Measurement-only. The pinned upstream apps cannot publish for net10.0-browserwasm with the validated toolchain unless the wasm Sdk's post-AOT IL strip is disabled, so their isolated measurement publishes pass -p:WasmStripILAfterAOT=false.
evidence: target/wasm/upstream/logs (failing attempts with WasmApp.Common.targets(697) "…_dll_compiled_methods.txt doesn't exist", then passing attempts with the override); node tools/wasm/test.mjs measure --case upstream exit 0 with 5 + 5 validated cold runs; 10-06-SUMMARY.md "Deviation: upstream wasm IL strip".

Owner disposition 2026-12-21: option 2, override the wasm Sdk for the Chefs and Gallery
upstream publications, inside the already-validated toolchain (SDK 11.0.101, workload set
11.0.100, Emscripten 6.0.2 pack 11.0.0). No newer SDK band or workload set.

What was overridden. The wasm Sdk property `WasmStripILAfterAOT`, from its default `true`
(set by `Microsoft.NET.Runtime.WebAssembly.Sdk` 10.0.15, BrowserWasmApp.targets:45 and
WasmApp.Common.targets:189) to `false`. The Sdk version itself is unchanged at 10.0.15.

Why not a version pin. The validated workload set 11.0.100 resolves
`Microsoft.NET.Runtime.WebAssembly.Sdk.net10` to 10.0.15 only. The 10.0.16 pack on this
machine belongs to workload manifest 11.0.101, a different workload set, which CI's
`dotnet workload install wasm-tools --version 11.0.100` would not provide. Its ILStrip and
AOT targets are also unchanged from 10.0.15 (the only WasmApp.Common.targets difference is
the ReadWasmProps UsingTask), so a version pin would not have addressed the cause.

Cause. With `WasmStripILAfterAOT=true` the MonoAOTCompiler writes one
trimming-eligible-methods token file per assembly and ILStrip requires one per assembly.
For assemblies with no eligible methods (Chefs: 8 of 151, all `*.Abstractions` and
configuration-extension assemblies; Gallery: CommunityToolkit and logging assemblies) no
token file is written and ILStrip fails. Reproduced on two fresh isolated checkouts per app.

Scope. Applied only on the publish command line of the disposable upstream checkouts under
`target/wasm/upstream/checkouts/`. The upstream sources are not edited, and this
repository's own build (tools/wasm/build.ps1, the catalog package) is untouched. Every
publish record carries `measurement_overrides`, and the publish-record validator rejects a
record whose override list is missing or different.

Effect on the measurement. The managed assemblies keep their IL bodies after AOT, so the
upstream transfer sizes are upper bounds compared with an IL-stripped publish of the same
apps. The upstream rows are labelled with the override in the 10-06 report.

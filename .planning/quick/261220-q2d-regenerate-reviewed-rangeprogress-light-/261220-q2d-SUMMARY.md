---
status: complete
task: 261220-q2d
---

# Regenerate reviewed RangeProgress Light and Dark references

Plan `1953645f` preceded the work. Commit `f1a749104ba6e8e9eefa311c76f2b6941f4fb418`
contains the reproduction script and the five approved reference pairs.
The owner and independent reviewer limited approval to these cases.

## Reproduction

From the repository root on the capture machine, use PowerShell 7.6,
Git LFS, tar, the existing .NET SDK and package cache, and a fresh name.

```powershell
$q = '.planning/quick/261220-q2d-regenerate-reviewed-rangeprogress-light-'
pwsh -NoProfile -File "$q/Regenerate.ps1" -Name q2d -Install
```

This command ran end to end. Omit `-Install` for verification only. The
script verifies HEAD at `X:/src/uno` and uses that path for the harness's
`--uno` Git lookup. It builds from a fresh archive under `target/q2d/uno`
with only the reviewed ownership patch applied. Both source files matched
the pn1 Git blobs before and after application. The unchanged harness,
package assets, page, seven fonts and original references came from
uno-rust `99a0f3ccbca67c55f0cbc4c50bd56980117a4adc`. The patch blob
`cd49a5b047ceb95e636d130775b30dc31f257d4e` at this revision matches
the patch commit. The capture tree `2e403459e37001ce2a85f858e5e689db933105a3`
and RangeProgress XAML blob `c7ba4b8f41c61ab953e79642a55b13c3c5d1bbf2`
match the review at `8577de41`.

## Build and renderer

Release headless Skia software built with SDK 11.0.101, net10.0 win-x64,
SkiaSharp 4.158.1, `-m:1` and `DOTNET_PROCESSOR_COUNT=2`. The build
reported zero warnings and zero errors. A read-only startup hook recorded
the actual Uno.UI assembly location and SHA-256 in each of 14 processes.
Every load matched the fresh build and its copy beside UnoCapture.

- Both `uno_sha` and `uno_renderer.base_sha` retain `2644c82a6f5ab02a9693c756fb7183c38c9b3217`.
- Patch commit `c241b7702959d892000fc419eedbe611d734b746`.
- Patch SHA-256 `aed37b94eb673601dfe9e5c673afd83d2f130d030858c16c1403577f42d69ad5`.
- Loaded Uno.UI.dll SHA-256 `2cfac3b5ef10494fb2b5cac14d88b1d8cf7c53660ba2d547232a5a8816af6c55`.
- UnoCapture.dll SHA-256 `07a65e8d429ef9c103da8fa60b225edd99ee8d3e83d8bc382bc65f05883bd001`.

## Output checks

Two passes used the same build with fresh processes and separate
`first` and `second` directories. All seven raw sidecars matched across
passes and matched the originals after LF normalization. Only the five
approved sidecars received the generated `uno_renderer` object. The
diagnostics, ten settled storyboards, capture conditions and two measured
ring exclusions stayed intact. Both passes and the installed files
agreed byte for byte on all five PNG and JSON pairs.

| Case | PNG bytes | PNG SHA-256 | Installed JSON SHA-256 |
| --- | ---: | --- | --- |
| dark-ts100 | 11009 | `80a164783a9aef7c4947c1a6a2f51c24710942c10b03e6b0ea3dd547f219c984` | `a25067240b13ec5caf8f72a95d41d91aa1493df67aa0b2b9cd3e8af060fada57` |
| dark-ts100-pointerover | 11019 | `9afef390fcf2593798374a3f3ee14cf6d6c46b4e5a742ea91206c4904e08fa13` | `8b80321fac7758b3c2de6b61e1cd5122e939d19eb69d2025a79034ffb5bf3278` |
| light-ts100 | 10430 | `c4ee4c13631da3930bcb76a77e947b008f845943a565945e8cfe946e5dd7f28e` | `388873fcc99a4d0813a9794843cce99d53c92403d0418c9acd49cb3cf43de0ae` |
| light-ts100-pointerover | 10446 | `76c4230812a49eb15ac990dde71dac144e5eb4fa2c999903fdc3ff4949f0ac16` | `cf596455440fb25155c49b9f8c9072104e0a749a56d5389c2bb0486ff49d22c1` |
| light-ts150 | 11994 | `66809052ef3117120a01c2eb7c1a13ebb710f9ab549618c157bb3ea17bbc6549` | `2b0e7ea1c6662f56891b26d720b864dfb9e3beeb95ad027f55f6cbf66b22376e` |

Every PNG matched the pn1 review. Independent RGBA comparison over the
entire 1024 by 720 image, including the ring regions, counted 3,565
changed pixels per normal sheet and 2,818 per pointerover sheet above.
Both High Contrast controls had zero changes and remained uninstalled.
Their original PNG SHA-256 values were
`1aa006b9a10c3ead3da93c570d5a299ac4dcc04fb47e332fd65708494858b911`
(normal) and `982b3c8144b2e7a77654b6cb0140552c83e4a8254291e10d74d7febbc0730d78`
(pointerover).

## Verification and limits

- `cargo test --locked -j 2 -p catalog --test golden_sidecars --test progress_ring_bounds` passed all five sidecar tests and one ring test with one test thread, debug info and incremental compilation off, and the existing cached 4.159.0 Skia DLL.
- Strict Git LFS pointer validation passed. Original and staged PNG SHA-256 values and byte sizes matched their pointers. Staged JSON blobs matched installed bytes. Scope and `git diff --cached --check` passed.
- No changes to upstream, shared planning state, harness, policy, guards, Rust or other references. No Rust candidate informed the captures. The task did not include a WebAssembly build, workspace suite or Rust image comparison.
- Both capture passes share one fresh build. Different build paths can change the DLL hash and therefore the sidecar hashes. The script checks the archived OS and CPU fields as well as the capture inputs.

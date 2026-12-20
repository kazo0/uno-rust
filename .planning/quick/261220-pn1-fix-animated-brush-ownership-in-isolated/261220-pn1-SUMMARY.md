---
phase: quick-261220-pn1
plan: 01
status: complete
subsystem: catalog
tags: [uno-headless, animation, brushes, rangeprogress]
---

# 261220-pn1 · Animated brush ownership review candidate

**Ready for independent review.** Both Release builds passed with zero warnings
and errors. All 28 diagnostic captures passed. Only five Light/Dark sheets
changed. The two High Contrast sheets stayed byte-identical. No official
regeneration, tracked harness, reference, sample, mask, policy, Rust or
upstream edits. No Rust candidate was used.

## Why these two changes

At WinUI `14364e6c301e881c5e2b6b9c39503343c66e53eb`, under
`src/dxaml/xcp/core`, both `animation/Timeline.cpp:540-562` and
`core/elements/TargetPropertyPath.cpp:418-432` reach
`dll/xcpcore.cpp:2299-2354`. The first step of a multipart path reads
the actual value, clones a supported brush or general transform unless
already cloned, and installs the copy on the owner before descending.

At Uno `2644c82a6f5ab02a9693c756fb7183c38c9b3217`, the p04 trace
found that the qualified inherited Fill on Rectangle reads a SolidColorBrush
but reports null metadata type. The type gate therefore skipped the clone.
The patch checks the first binding item with a successor, a dependency object
owner and an actual cloneable Brush or GeneralTransform. It reuses Uno's
IsClone guard, Clone implementation and binding item setter. The next binding
item follows the replacement through Uno's existing change notification.
A leaf alone never needs isolation. At this pin only SolidColorBrush
implements IShareableDependencyObject in Uno.UI.

Timeline.Begin already calls this helper. Setter.ApplyValue now calls it
after refreshing the path and before either a theme binding or a direct
write. Otherwise the UpdatingError setter can write to the shared object
before an Error animation starts. No property-name, control, palette or
resource exceptions appear in the patch.

## Reproduction

From this repo's root, use PowerShell 7.3+, Git, tar, the existing .NET
SDK and package cache, hydrated fonts, and Python with the existing Pillow.
Choose fresh output names. The first command only verifies patch application.

```powershell
$q = '.planning/quick/261220-pn1-fix-animated-brush-ownership-in-isolated'
& "$q/Review.ps1" -CheckOnly -Name pn1-verify
& "$q/Review.ps1" -Name pn1-review
```

The script extracts a Git archive from X:/src/uno, validates the source blobs,
checks and applies the zero-context patch under the ignored export only,
and verifies the result blobs. It builds the baseline before application
and the patched renderer afterward. The disposable harness copy adds
post-encoding checks and replaces the enclosing repository's Git lookup
with diagnostic base, patch and loaded Uno.UI hash fields. Both variants
use that same harness, swapping only Uno.UI.dll between them.

The implementation run used `target/pn1`. I ran the fresh archive and
baseline build first, then ran the script from patch application onward
against that export. I also ran the complete check-only command with
`-Name pn1-check` and reran the final comparator on all outputs.
The combined full command above packages those steps for a fresh run.
Logs are in `base-build.log`, `patched-build.log`, `dev.log` and the
per-run logs. PNGs and diagnostic JSON are in `baseline-1`, `baseline-2`,
`patched-1` and `patched-2` under that ignored directory.

```powershell
$env:DOTNET_PROCESSOR_COUNT = '2'
$d = 'target/pn1'
dotnet build "$d/capture" -c Release -m:1 -p:UnoSrc="$PWD/$d/uno/src" -p:RestoreDisableParallel=true -p:NuGetAudit=false -p:UseSharedCompilation=false -p:RunAnalyzers=false
python "$q/compare.py" $d (Get-FileHash "$q/ownership.patch").Hash
```

## Verification

Two fresh processes per sidecar per renderer, using its theme, text scale
and state. All baseline PNGs reproduced the original bytes. Both repeats
per variant produced identical PNGs. After accounting for the explicit
diagnostic provenance, all metadata matched, including ten settled
storyboards, ring bounds, exclusions, fonts and palette. The scene's input,
settlement, frame sampling and timing code were unchanged.

| Sheet | Differing RGBA pixels out of 737,280 | Patched diagnostic PNG SHA-256 |
| --- | ---: | --- |
| Light 100% normal | 3,565 | `c4ee4c13631da3930bcb76a77e947b008f845943a565945e8cfe946e5dd7f28e` |
| Light 150% normal | 3,565 | `66809052ef3117120a01c2eb7c1a13ebb710f9ab549618c157bb3ea17bbc6549` |
| Light 100% pointerover | 2,818 | `76c4230812a49eb15ac990dde71dac144e5eb4fa2c999903fdc3ff4949f0ac16` |
| Dark 100% normal | 3,565 | `80a164783a9aef7c4947c1a6a2f51c24710942c10b03e6b0ea3dd547f219c984` |
| Dark 100% pointerover | 2,818 | `9afef390fcf2593798374a3f3ee14cf6d6c46b4e5a742ea91206c4904e08fa13` |
| High Contrast 100% normal | 0 | `1aa006b9a10c3ead3da93c570d5a299ac4dcc04fb47e332fd65708494858b911` |
| High Contrast 100% pointerover | 0 | `982b3c8144b2e7a77654b6cb0140552c83e4a8254291e10d74d7febbc0730d78` |

Full-image differences include 235 ring-row pixels on each changed sheet.
The remaining changed rows were the enabled sliders (561 and 1,017),
determinate (480), moving (432) and Error (840). Pointerover left the
first slider unchanged and changed 246 moving pixels. Paused stayed put.

| Theme | Original normal / Error / Paused | Patched normal / Error / Paused |
| --- | --- | --- |
| Light | all #FF9D5D00 | #FF005A9E / #FFC42B1C / #FF9D5D00 |
| Dark | all #FFFCE100 | #FF76B9ED / #FFFF99A4 / #FFFCE100 |
| High Contrast | #FF1AEBFF / #FFFFFF00 / #FFFFFFFF | unchanged |

The probe found the actual Determinate, Indeterminate, Error and Paused
states. Light/Dark bar, ring and slider foregrounds retained the accent
alias. Only the two targeted rectangle fills split off. Track and inner
thumb identities followed their normal, hover and disabled resources.
The probe then reused the template's qualified Shape.Fill and
SolidColorBrush.Color path on two rectangles sharing a brush with an
untargeted sibling. Reversing SkipToFill reversed the shared result on
the baseline. Both patched orders preserved independent endpoints,
opacity and the sibling's original brush and color. Another animation
reused the same clone. Entering UpdatingError on the previously normal
bar separately reproduced the baseline shared write and verified
private Fill ownership with the patch.

## Provenance and limits

- Harness base `5e0f8c05d67ee2c84224068277a922d8d8baeb82`, capture tree `2e403459e37001ce2a85f858e5e689db933105a3`, RangeProgress XAML blob `c7ba4b8f41c61ab953e79642a55b13c3c5d1bbf2`.
- Plan commit `53da933e`. Patch and controls commit `c241b7702959d892000fc419eedbe611d734b746`.
- `src/Uno.UI/DataBinding/BindingPath.cs` Git blob `d3b52cc6c8d3e13569445ede1f420f971a4a7f28` → `69fa3c6d36c12e8f2050340b050dd1191ef9cf02`.
- `src/Uno.UI/UI/Xaml/Setter.cs` Git blob `7d0caa9d5644b1e98a39d1e68e8b0b62856d6436` → `17b3bc5f015f291660d5e5fc5b6fd4736590a838`.
- Patch SHA-256 `AED37B94EB673601DFE9E5C673AFD83D2F130D030858C16C1403577F42D69AD5`.
- Baseline Uno.UI.dll SHA-256 `79C547FE33DCA2BB4A9B60F9E86B9977B37E16490E43566404339601323A95EC`.
- Patched Uno.UI.dll SHA-256 `DE8CE9BD1F85F10C93769FADCC3F47E280FDC7A1FD7E9C51102A0499C70F29A9`.
- Diagnostic UnoCapture.dll SHA-256 `6604E427EDB6D883349CD82F046157CD6666FB6CF5481AAEF478C1E053C6F22E`.

SDK 11.0.101, net10.0, win-x64, Release headless Skia software.
DLL hashes can vary across build paths. No native WinUI capture,
WebAssembly build, full upstream suite or other catalog pages were run.
The helper now follows WinUI's first-hop rule in place of scanning deeper
items. Deeper paths, theme switches and other controls remain untested.
Independent review and any official five-pair regeneration are separate.

---
status: complete
task: 261220-pn2
---

# Regenerate the five reviewed Lists references

Commit `41fec49365d29b957249737e31d58c923655916f` contains the script and five
PNG/JSON pairs. Owner approval and the independent review apply only to these
five Lists captures. The parent owns Rust comparisons and shared planning.

## Reproduction

Run from the repository root on the capture machine with PowerShell 7.6,
Git LFS, tar, the existing .NET and NuGet caches, and a fresh directory name.

```powershell
$q = '.planning/quick/261220-pn2-regenerate-reviewed-lists-references-wit'
pwsh -NoProfile -File "$q/Regenerate.ps1" -Name pn2-repro -Install
```

Omit `-Install` to verify without writing tracked files. Every invocation
requires a new export. The script checks the upstream HEAD and archives
the pinned commit. It verifies the reviewed patch digest and Git identity,
applies only that patch, and verifies the source blobs. The harness, package
assets, Lists.xaml, seven fonts and old references come from a separate
archive of uno-rust `5e0f8c05d67ee2c84224068277a922d8d8baeb82`.
The script checks the original metadata exactly after LF normalization,
allowing only the observed header and scrollbar counts below. It deliberately
fails if other fields such as OS or CPU differ.

## Renderer and provenance

- Uno base in both `uno_sha` and `uno_renderer.base_sha` is `2644c82a6f5ab02a9693c756fb7183c38c9b3217`. The unmodified harness used `--uno X:/src/uno` for Git identity.
- `uno_renderer.patch_commit` is `80b7effddce800f9b46924445c1ecf318cc04b94`.
- `uno_renderer.patch_sha256` is `5d34ff0dd30c34fc31b3f3d48f35050b42314b8ca1491f3f21b916b847280b21`.
- `VirtualizingPanelLayout.managed.cs` changed from Git blob `d872628c2695ab2a791886b20e84685ee3d360c0` to `2c7cd63632a0f7053bdd7ea3bd3eaf566b4fdd1b`. Patched source SHA-256 was `91180257908e8526e81c1cd47d50525d18188f90df847fc082129655e0107870`.
- `uno_renderer.uno_ui_dll_sha256` is `2ef1c15527cdd36caa4a7f0330e6e053930c4824b6e37d5121e692a52bc7aed2`. A read-only .NET startup hook observed the loaded assembly location and hashed that file in each process. All ten paths resolved to the clean harness output and matched the freshly built export DLL. Different build paths may change this digest and hence the JSON hashes.
- SDK 11.0.101, net10.0 win-x64, Release, headless Skia software, SkiaSharp 4.158.1, `-m:1`, `DOTNET_PROCESSOR_COUNT=2`. The official build and the separate bounds probe build passed with zero warnings and zero errors.

## Capture checks

Executed the script in stages during development using one fresh
`target/pn2/uno` export. The first attempt stopped before installation
on an unexpected scaled storyboard count. The separate diagnostic copy
traced the extra `ScrollingIndicatorStates/NoIndicator` to the vertical
scrollbar under `ListView/GroupedListView` at 150% and 200% only.
The additional headers make the grouped content scroll at those scales.
The final check requires that exact state and accepts the harness's observed
`SettledStoryboards` change from 3 to 4 only there. At 100% it remained 2.
A temporary probe rerun used an incorrect output path and stopped at the
directory-exists check. The corrected probe passed for all five cases.

Final passes used fresh processes and separate `firstC` and `secondC`
directories under `target/pn2`. Both came from the untouched official harness.
The `measureC` probe supplied bounds and storyboard traces only. No Rust
candidate, diagnostic image or manual edit contributed to the references.
All five raw JSON hashes matched across passes. The script appended only
the generated `uno_renderer` object and emitted LF JSON. All ten final
files matched byte for byte across passes and after installation.

Each sidecar now reports three groups, three headers (previously zero),
six grouped containers and empty exclusions. Every other non-provenance
field apart from the two storyboard counts stayed identical. The table
counts any ARGB change against the archived 08-59 reference across all
737,280 pixels, with right and bottom exclusive. No thresholds or masks
were applied. There were zero changes outside each measured rectangle.

| Case | Grouped viewport | Changed pixels | PNG bytes |
| --- | --- | ---: | ---: |
| dark-ts100 | (408,240)–(828,640) | 6,573 | 17,848 |
| dark-ts200 | (408,268)–(828,668) | 10,010 | 26,728 |
| highcontrast-ts100 | (408,240)–(828,640) | 85,667 | 23,966 |
| light-ts100 | (408,240)–(828,640) | 6,573 | 17,459 |
| light-ts150 | (408,254)–(828,654) | 8,393 | 22,415 |

### SHA-256 for `tests/golden/catalog-lists-<case>-100`

| Case | PNG | JSON |
| --- | --- | --- |
| dark-ts100 | `9ad3e20a91e3ae102b5e7251c7d179978ee93f950b813622748136dee675c0a3` | `0465bdd07aeee60ed3ed33595774fee01c3610b9f9f9f3d36841830d55d253cb` |
| dark-ts200 | `692d15d2e67de380d41e0837c8e60ed5e5ae75401e89da2e72d51f0e360c62e2` | `040e4f875e52decb4b659a73f5ffe073ecaba866b22cededf24a044920c6b402` |
| highcontrast-ts100 | `a4478dbb167a477e1acd227cfb256c825b8234a20c5f7a0f0e5454a3e5fe2c2d` | `5c3daa529afb8bf349121b878aaf434af00342cbbdef6c297b6e79be09ba0f20` |
| light-ts100 | `f485f9e17eb806715c15741d490e56e041ed1f5825653248e7a2f4eb8c7d6512` | `d0d6143bf5e56aede2dcf750745b32fe2d78d6eb0c0708e68738cc8a8722536c` |
| light-ts150 | `91e73976a7a6736c27ce15c7c99415a2a8f018d11dbdcb5e012421f273fe749f` | `77b6927ee7e67022b8d63bb94ca094d4f8b64945129ed06ce018cca309439882` |

## Verification

- `cargo test --locked -j 2 -p catalog --test golden_sidecars --test progress_ring_bounds` passed 5 + 1 tests with one test thread, debug info and incremental compilation off, and the existing cached 4.159.0 Skia DLL.
- All five staged Git LFS v1 pointers passed `git lfs pointer --check --strict --stdin` and matched their file SHA-256 and byte size. Each staged JSON blob matched the installed file. Original PNG hashes also matched the archived revision's pointers.
- The recorded guard blob `03b17e9fc9d51b382e170bf8874c96b9bac63254` still matches. The policy blob `663dfb1856b64574c904801eece7142a701f7989` is unchanged from `238bbb3`. Both existing RangeProgress exclusions remain intact. No other references, masks, thresholds, harness, catalog, upstream checkout or dependency changes.
- Staged scope and `git diff --cached --check` passed. The final script combines the exercised stages. A second full export and build was not run. No WebAssembly, Rust candidate comparison or workspace gate was run in this capture task.

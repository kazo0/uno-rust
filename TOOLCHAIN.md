# Toolchain

Installed on the development machine (Windows 11 Pro) on 2026-12-15. CI installs
the stable pin from `rust-toolchain.toml`.

## Rust

| Toolchain | `rustc -vV` | Components / targets |
|-----------|-------------|----------------------|
| stable `1.100.1` (pinned in `rust-toolchain.toml`) | `rustc 1.100.1 (20ddd0171 2026-11-25)`, commit `20ddd01716a87c0fcf06ae4752d85a4abc15bcdf`, LLVM 23.1.5 | profile minimal, clippy, rustfmt; target `wasm32-unknown-emscripten` |
| nightly **`nightly-2026-11-07`** | `rustc 1.101.0-nightly (c980177d8 2026-11-06)`, commit `c980177d81d16f843a500905ac98c0cf3af1fd8d`, LLVM 23.1.5 | profile minimal, rust-src, miri; target `wasm32-unknown-emscripten` |

Nightly choice: the newest nightly reporting `1.101.0-nightly` with `rust-src`.
The dist manifests show `2026-11-07` is the last 1.101 nightly; `2026-11-08`
already reports `1.102.0-nightly`. Use it only for `-Zbuild-std` and Miri:
`cargo +nightly-2026-11-07 ...`.

rustup 1.29.3 (winget `Rustlang.Rustup`). An unpinned `nightly` toolchain
(`1.102.0-nightly`, 2026-12-14) was also installed while resolving the date; nothing uses it.

## Other tools

| Tool | Version | Notes |
|------|---------|-------|
| LLVM / libclang | 23.1.7 (winget `LLVM.LLVM` MSI, extracted user-scope) | user env `LIBCLANG_PATH=%USERPROFILE%\LLVM\LLVM\bin` (for bindgen); also on user `PATH` |
| .NET SDK | 11.0.101 | pinned by `global.json` |
| Emscripten (.NET pack) | `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64` 11.0.0, `emscripten-revision.txt` = `6ea9c28c38cdd40c1032fa04400c9d16230ee180` | use this pack's emcc for both WASM spikes |
| dotnet-trace | 10.0.750501+ad724c4b85e7ae775e42f393c6e95a7557a57954 | global tool |
| cbindgen | 0.29.4 | `cargo install --locked` |
| cargo-bloat | 0.12.1 | CI (ubuntu) only |
| git-lfs | 3.4.0 | |
| MSVC | VS 18 Professional, toolset 14.52.37025 | see the known gap below |

The 14.51->14.52 toolset change grew apps/hello dist by 0 bytes (measured 2026-12-18 by rebuilding f44d992; see `size-budget.toml`).

## Local gap resolved: MSVC desktop CRT libraries

The original VS 18 install had only the `onecore` CRT libraries
(`VC\Tools\MSVC\<toolset>\lib\onecore\x64`), so a plain `cargo build` failed
with `LNK1104: cannot open file 'msvcrt.lib'`. The owner installed the
"MSVC v14.51 x64/x86 build tools" component
(`Microsoft.VisualStudio.Component.VC.Tools.x86.x64`) on 2026-12-15;
`VC\Tools\MSVC\14.52.37025\lib\x64\msvcrt.lib` now exists and a plain build
links with no `LIB` override.

Do NOT set `LIB` to the onecore folder: it replaces the search path and would
keep the linker off the desktop libraries.

## Approvals

Recorded from the owner's answer to plan 01-01 Task 1 (checkpoint:decision):

- Option: **approve-standing** — installs approved, nightly date approved, GitHub remote approved, and a STANDING push approval for Phase 1 CI runs on main (plans 01-04 and 01-11 may push to main for CI without a per-push prompt).
- GitHub remote: owner/name **kazo0/uno-rust**, visibility **public**.
- Nightly: **the newest nightly that reports `1.101.0-nightly`** and has `rust-src` (resolve the concrete date at install; record it in TOOLCHAIN.md).

Resolved nightly date: `nightly-2026-11-07`.

Recorded from the owner's answer to plan 06-01 Task 1 (checkpoint:decision, D-15), 2026-12-18:

- Option: **approve-roxmltree** — `roxmltree = "=0.21.3"` added to `[workspace.dependencies]` (exact pin) as the XML tokenizer for `crates/uno-xaml`. It supplies elements, attributes, text and byte ranges only; XAML semantics (`using:`, property elements, content properties, conditional namespaces, `x:` directives) live in `uno-xaml`.

Recorded for Phase 10 plan 10-01 (owner-approved 2026-12-20; the owner approved the packages the plan names):

- No crate, npm package or toolchain was added. The browser build uses the existing pins: `nightly-2026-11-07` with `rust-src`, SDK `11.0.101`, workload set `11.0.100` and the `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.<rid>` pack `11.0.0` (revision `6ea9c28c38cdd40c1032fa04400c9d16230ee180`). `tools/wasm/build.ps1 -Mode Pins` checks all of them and rejects pack `11.0.1`, which carries the same revision file.
- Native asset **SkiaSharp.NativeAssets.WebAssembly `4.159.0`** (owner-approved 2026-12-20), fetched by `tools/wasm/build.ps1` into `.cache/nuget/` from `https://api.nuget.org/v3-flatcontainer/skiasharp.nativeassets.webassembly/4.159.0/skiasharp.nativeassets.webassembly.4.159.0.nupkg`. Provenance: `dotnet nuget verify --all` passes on every use (author signature `CN=Microsoft Corporation`, SHA-256 `9A1B131BEE0605433056A4EA3815478A8E177961A968C6C0027C1093D1FEB630`; repository signature `CN=NuGet.org Repository by Microsoft`), before extraction. Only `buildTransitive/netstandard1.0/libSkiaSharp.a/6.0.2/st,simd/libSkiaSharp.a` is extracted and it must hash to `f2d3ca6c9b60e2646c159ee67ab2838d2671ab3fc0719e8455c0b0f81a56e124` on every use.

Recorded for Phase 10 plan 10-05 (CI-only Playwright, owner-approved 2026-12-20 per `10-VALIDATION.md`; Ubuntu `wasm-browser` job only, never installed locally):

- npm **`playwright` `1.66.1`** (exact pin in `tools/wasm/package.json`, lockfile v3 `tools/wasm/package-lock.json`), whose only dependency is **`playwright-core` `1.66.1`**. Checked 2026-12-21 against `registry.npmjs.org`: repository `git+https://github.com/microsoft/playwright.git`; maintainers include `microsoft1es <npmjs@microsoft.com>` and `microsoft-oss-releases`; `playwright@1.66.1` publishes an npm SLSA v1 provenance attestation. Integrity: `playwright` `sha512-dc9JMi1mUPTn0lNKkxLZQBFbFV3pU2xJjjCKx6mNi20ipII36WjWGsf+Yh/J7HrL5dxl4QtR3G892K/FLabMPw==`, `playwright-core` `sha512-lP5efAl+gYWinAxY57w9Nmrx84KG5xTxwNkMp+wygEFVXHLLjSIoVqRqW0DgJlLcTdr4qOKjyiyMb3tLHxJBAg==` (tarball SHA-256 `278b23535e0c0047aba3e773dc6733320afcc029d045664ee56b6e0d272ec743`).
- Browser revisions (from `playwright-core@1.66.1/browsers.json`): **Firefox `1589`** (162.0.1) and **WebKit `2413`** (27.2). The job installs only these two engines, with `npm ci --ignore-scripts` outside the source tree, `npm audit signatures`, an exact-version check and a revision check before use. Chromium stays on the runner's Chrome over Node/CDP. The Firefox and WebKit archives are not hashed; this is an accepted exception, because the lockfile fixes the revision, the download uses TLS from Playwright's own hosts, and the job has a read-only token and no secrets.

Recorded for Phase 10 plan 10-13 (owner-approved 2026-12-25; CI-only, `wasm-upstream` job):

- .NET workload **`wasm-tools-net10`** at workload set `11.0.100`, installed beside `wasm-tools` (added in `57abcc81`). Chefs and Gallery target `net10.0-browserwasm`, which the .NET 11 SDK builds only with this workload; without it restore stops with `NETSDK1147`. No local build of this repository needs it.

Recorded for Phase 19 plans 19-03 and 19-11. On 2027-01-01 the owner approved
the package set in [STACK.md](.planning/research/STACK.md#dependencies-to-approve-as-one-set),
as recorded in [OWNER-RETURN.md](.planning/OWNER-RETURN.md).

- The exact pins are `accesskit = "=0.25.2"` for the shared tree and
  `accesskit_windows = "=0.35.3"` for the Windows adapter. Both offer MIT or
  Apache-2.0. See [NOTICE](NOTICE) for the Chromium attribution.
- Plan 19-03 added both packages, the local `uno-accessibility` crate and three
  transitive packages to `Cargo.lock`. The tree uses `uuid` 1.30.1. The adapter
  brings in `accesskit_consumer` 0.39.3 and `static_assertions` 1.1.0 and reuses
  existing `hashbrown`, `windows` and `windows-core` entries. Plan 19-11 adds only
  catalog test dependencies on the local crate and both pins, with the adapter
  limited to Windows.

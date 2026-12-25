---
phase: "10"
slug: "webassembly-host"
status: validated
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-20"
---

# Phase 10 — WebAssembly host validation

## Test infrastructure

| Property | Value |
|---|---|
| Existing tests | Cargo integration tests, xtask gates and the Phase 1 browser probes |
| Configuration | Workspace `Cargo.toml`, `image-diff-policy.toml` and `image-diff-policy-gl.toml` |
| Quick check | `cargo test --locked -p uno-host -p uno-dispatch` |
| Workspace check | `cargo test --locked --workspace --no-fail-fast` and the existing CI gates |
| Browser checks | Run a release package over ordinary HTTP without cross-origin isolation. Exercise forced raster and WebGL2 separately. Record browser, renderer, build revision, asset hashes and failure diagnostics. |

On 2026-12-20 the quick check passed 36 tests at `f4c6ad7`. The following dependency check exposed the current browser build blocker.

```powershell
cargo +nightly-2026-11-07 tree --offline --locked --target wasm32-unknown-emscripten -p catalog -p uno-capi -e normal,features -i uno-skia-sys
```

The planning snapshot selected `uno-skia-sys/dynamic` through `uno-host-headless`. Repeat the tree probe after 10-01, separating the normal browser catalog, core and native Desktop graphs. Browser graphics must select only static-link. Desktop must retain dynamic loading. The ABI archive must never pull in a second Skia.

## Wave 0 requirements

- [x] Read the latest `08-VERIFICATION.md` in `.planning/phases/08-controls-wave-2-interactive-controls-and-the-catalog/`. Require passed verification, completed 08-49, Windows image evidence and the final frozen inventory after 08-59 and residual fixes. At planning time verification says `gaps_found`. Check 08-57 through 08-60 against current summaries and freeze the exact stem, PNG, sidecar and exclusion hashes. Do not accept a lower bound or today's open cases. Verified at `612b1c69` (08-VERIFICATION passed at `414cbb0c`, 08-49 and 08-57 through 08-60 complete, golden tree `5d62c0a5e8c1ba42621e38f60902aef4bbf31b3f`); the 65-row frozen table and digest are in [10-08-SUMMARY.md](10-08-SUMMARY.md).
- [x] On 2026-12-20 the owner approved the planned Rust browser host crate and CI-only Playwright. Keep `crates/uno-host-wasm` under the existing workspace glob with the planned feature-gated adapter smoke target and required local Cargo links. Retain the pinned SDK and Skia versions. No additional package, framework or purity exception was approved.
- [ ] Restrict Playwright to Ubuntu CI for Firefox and WebKit under ADR 0002. Before adding the CI tooling or downloading browsers, verify provenance, registry ownership, pin, lock integrity and browser revisions. Keep local verification on built-in Node/CDP. CDP alone cannot close the ADR.
- [ ] Materialize LFS and existing SDK prerequisites, verify pinned tools, establish the Windows interactive and Ubuntu browser environments, and run `pwsh -File tools/fetch-skia.ps1` for Desktop. Use the toolchain below. Treat a missing required environment as blocked. Run the first failing test before implementing each behavior and retain the diagnostic.
- [ ] Record the structure decision in 10-08 and recheck scope in 10-01 and 10-07. Establish the runner in 10-01-3 before consumers. The owner of each new scenario creates its failing probe with the first task. 10-04-3 creates the metrics export and 10-05-2 creates shared capture and transfer validation. These remain pending until execution.

## Dependency and source audit

Phase 8 verification gates all work. Phase 9 is independent. Reconcile intervening changes to shared catalog and CI files before edits, preserving the runtime loader. No compiled XAML dependency.

Use the execution order below and the PLAN file lists for ownership. They supersede the original seven-plan proposals in 10-RESEARCH and 10-PATTERNS. The five adapter source files and Desktop controls moved to 10-08. Their target selection, static build, standalone smoke and browser package stay in 10-01. All research dispositions and approval gates still apply.

| Wave | Plan | Needs | Writes and handoff |
|---|---|---|---|
| 1 | 10-08 | Verified Phase 8 and explicit structure approval | Shared dispatch, default constructors and Desktop capture controls |
| 2 | 10-01 | 10-08 | Static target selection, pinned build, standalone Node smoke, HTTP package, CDP runner and working frame and wake interfaces |
| 3 | 10-02 | 10-01 | Host library, graphics adapter, surface.js and surface scenario. Owns rAF |
| 3 | 10-03 | 10-01 | Catalog entry, pump.js and pump scenario. Owns scheduling |
| 3 | 10-07 | 10-01 | Separate fixture, check-dotnet.ps1 and wasm-dotnet workflow. Pins consumed read-only |
| 4 | 10-04 | 10-02 and 10-03 | Join live browser branches, input, assets and metrics |
| 5 | 10-05 | 10-04 | Shell, shared deterministic cases, Windows handoff and Ubuntu parity |
| 6 | 10-06 | 10-05 | Release measurement jobs and baseline report |

Use per-plan target, cache, output and profile directories. Never share mutable artifacts between parallel plans. The final phase gate requires both 10-06 and 10-07.

| Source | Coverage | Plans | Planning status |
|---|---|---|---|
| GOAL SC1 | Same core and catalog, one static Skia, one thread, WebGL2, fallback, rAF, tab and context recovery | 08, 01, 02, 03, 05 | Covered |
| GOAL SC2 | Input, composition, clipboard, font metrics | 04, 05 | Covered |
| GOAL SC3 | Same-revision Desktop comparisons | 05 | Covered |
| GOAL SC4 | Transfer, instantiation, first frame, production Mono link | 06, 07 | Covered |
| REQ APP-06 | Rust-owned Emscripten host and SPIKE-02/03 decisions | 08, 01–04, 06, 07 | Covered |
| REQ TOOL-03 | Live ported Fluent catalog on Desktop then Wasm | 05 | Covered |
| RESEARCH | Pins, graph and dispatch adapter, recovery, bounded host events, bundled fonts, CI transfer, baseline and EH controls | 01–08 | Covered. Host and CI-only Playwright approved |
| CONTEXT | No Phase 10 CONTEXT supplied | All | No additional decisions |

## Build and runner contract

Run from the workspace root with Git Bash on Windows or Bash on Ubuntu, GNU timeout first on PATH, Node with built-in WebSocket, PowerShell 7 and the existing toolchain. Capture native exit codes before logging. Failed child processes, timeouts, zero required assertions, skipped tests, unexpected console errors, missing reports and wrong builds fail. Every negative control must trigger its designated assertion, with the positive run green. A generic exception, timeout or infrastructure failure cannot satisfy a negative test.

1. Keep native Rust 1.100.1. For both Wasm legs use `nightly-2026-11-07`, rust-src, `--locked --release --target wasm32-unknown-emscripten -Zbuild-std=std,panic_abort` and target-only `-Cpanic=abort`. Pair SDK `11.0.101` with workload set `11.0.100` as in `spikes/s02-dotnet-wasm/evidence/run.log` lines 4–6 and 14–18. In the Ubuntu browser job and both independent Mono jobs provision an isolated writable SDK root with `dotnet workload install wasm-tools --version 11.0.100` after approval. Check `dotnet --version`, `dotnet workload --version`, `dotnet workload list` and the resolved manifest. Require the exact set and wasm-tools `11.0.100/11.0.100`. A matching feature band alone is insufficient. Require `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.<rid>/11.0.0` under that root. Manifest 11.0.101 selects 11.0.1 with the same revision. Verify revision `6ea9c28c38cdd40c1032fa04400c9d16230ee180` and log actual versions. Stop on drift. Adapt the SPIKE-03 Python launcher to Windows and Linux with paths containing spaces, local writable cache and generated launchers under target. Keep SDK files and global flags untouched.
2. Run `dotnet nuget verify --all` on SkiaSharp.NativeAssets.WebAssembly 4.159.0 before extraction. Require `buildTransitive/netstandard1.0/libSkiaSharp.a/6.0.2/st,simd/libSkiaSharp.a` SHA-256 `f2d3ca6c9b60e2646c159ee67ab2838d2671ab3fc0719e8455c0b0f81a56e124` also on cache hits. Inspect defined symbols and the final link map and response inputs for a single archive. Use `-fwasm-exceptions -sWASM_LEGACY_EXCEPTIONS=0` at final link, with `-sALLOW_MEMORY_GROWTH=1 -sSTACK_SIZE=5MB -sSUPPORT_LONGJMP=wasm -sMAX_WEBGL_VERSION=2` on the Rust host before decoding. Keep the application flags out of Mono archive production. Reject pthreads and shared memory. Use SPIKE-02's corrected instruction scanner on Rust object code and final Wasm with nonzero disassembled calls in each, zero Rust EH and zero final legacy EH. Record final exnref separately.
3. `build.ps1` implements Pins, Adapter, Release and Diagnostic modes. Pins returns immutable path and version information. Adapter builds the standalone feature-gated adapter_smoke binary with the same abort settings. Use `tests/assets/package/Assets/square100.png`, `tests/assets/package/Assets/Formats/uno-overalls.jpg` and `tests/assets/images/InvalidImage.jpg` in 10-01-2. Node runs the emitted glue in one process with a 60 s cap, five distinct assertion records, final `ADAPTER_OK 5` and exit 0. Exclude smoke assets and Node-only link options from browser builds. Stage fresh `target/wasm/release` and separate diagnostic outputs via an explicit allow-list. Record SHA, source digest including working edits, build ID, compiler flags, module and asset hashes, byte lengths and notices. A public build contains no test routes, fixtures, scripted time or capture exports. Use a build-specific manifest and fail any stale pairing. Never ship reports, maps or test controls.
4. `test.mjs` accepts only link, surface, pump, input-fonts, catalog and measure with the exact cases in the table. Use independent scenario modules under `tools/wasm/scenarios/` except inline link. Unknown or missing scenarios fail. Without a case run all implemented cases in that scenario, excluding recursive CI aggregation. Dispatch the offline checks listed below before any package setup. Route cases to the owning scenario module so 10-05 needs no runner edit. For live probes rebuild required release and diagnostic outputs from the current tree before probing unless validated same-build inputs are supplied. Bound each build to 1,200 seconds separately. `--timeout-ms` bounds the complete scenario after build. Limit navigation to 60 seconds, individual waits to 15 seconds and each capture to 30 seconds. Apply parent wall limits and kill descendant processes on timeout. Dispose sockets, profiles and browsers on every exit.
5. Use loopback-only HTTP and CDP, a disposable profile, explicit local Host validation, normalized path allow-list, Wasm MIME, no COOP/COEP or credentials. Require crossOriginIsolated false, one nonshared memory and no workers for catalog. Use real foreground/background events, acknowledge screencast frames and leave GPU enabled for GL. Log actual renderer, browser, DPR, dimensions and frame identity. Retain redacted JSON, stdout, stderr, counters and safe diagnostic images, including failure output. Use synthetic text only. Guard buffer ownership, pointer ranges, finite coordinates and checked products before FFI. Cap each side at 8192 pixels and RGBA storage at 128 MiB before allocation. Suspend on zero dimensions.
6. Version the agreed slots in 10-01. Browser timestamps are monotonic milliseconds. Rust computes nanoseconds once. Drain returns dirty plus immediate, idle or remaining milliseconds mapped from the queue's absolute deadline. No 64-bit absolute nanosecond values pass via JS Number. A frame callback pumps before taking the snapshot, then rechecks deadlines. Supply working defaults so either Wave 3 browser branch runs on 10-01 alone. Require surface and pump slots after integration.
7. For every CI job use least privilege, isolated outputs, no retained credentials, existing pinned actions and artifact upload on failure. Limit jobs to 120 minutes, except the paired CI browser matrix at 150 minutes and the separate Mono jobs at 60 minutes. A missed deadline is a failed result. No pushes or manual workflow dispatch without authorization.

### Link evidence

- Record the canonical Emscripten driver invoked by the Rust launcher. For Mono, correlate the fresh `_BrowserWasmLinkDotNet` invocation and response files with the resolved `emcc` in that target's environment. On Ubuntu use a temporary MSBuild hook immediately before the target, running `command -v emcc` and `readlink -f` via Exec with the same `@(EmscriptenEnvVars)` as the link. Supply the hook from the isolated job output via `CustomAfterMicrosoftCommonTargets` for both fixture and spike. Retain only safe path and invocation evidence. Require the canonical driver under the verified RID pack's `11.0.0/tools/emscripten` and its matching revision. A discovered installation or the spike's compile line alone cannot prove linker selection.
- In 10-07-2 require matching generated `pinvoke-table.h` production entries in both builds. Keep all native references, replace only the Rust archive in an isolated fresh build with a valid zero-member archive of identical basename and require native link failure naming an unresolved imported `uno_*` symbol. Missing input, missing table, restore failure or cached output fails the control.

### Focused feedback

The first command in 10-05-2/3, 10-06-1/2/3 and 10-07-1/2/3 is a 30-second offline check. Use the real validators with a known-good fixture and one defect per copy, asserting specific rejection reasons and nonzero assertion counts. Run without builds, downloads, browser launches or publishes, including on a cold checkout. Exclude fixtures from real reports. Always retain the subsequent full gates and their separate evidence requirements.

## Per-task verification map

All task IDs match the PLAN task names. The reserved supply-chain threat `T-10-SC` applies to every row in addition to the unique plan threats shown. Commands below describe execution after implementation. Planning checks cover Bash syntax, injected command failures, missing Desktop markers and current Cargo target shapes. The existing image-diff tool also rejected a synthetic XOR candidate under both policies with exit 1 and 256/256 differing pixels, preserving one masked pixel. Its unchanged control passed with 0/256. Future targets and live scenarios remain unvalidated.

| Task ID | Plan | Wave | Requirement | Threat Ref | Test Type | Automated Command | Required evidence | Status |
|---|---|---|---|---|---|---|---|---|
| 10-08-1 | 10-08 | 1 | APP-06 | T-10-22, T-10-23 | Desktop dispatch | `timeout -k 30s 1200s cargo test --locked -p uno-gfx-skia --test draw_ops --test fonts --test images --test record_replay && mkdir -p target && dir=$(mktemp -d target/dispatch.XXXXXXXX) && timeout -k 10s 120s cargo test --locked -p uno-gfx-skia --lib desktop_missing_path -- --show-output > "$dir/probe.log" && grep -Fx DESKTOP_LIBRARY_LOAD_REJECTED "$dir/probe.log"` | Native drawing, text, images and replay, missing-path LibraryLoad marker | Pass (CI 51727200568, `8827d295`); missing-path marker (local, `87169613`, 2026-12-25) |
| 10-08-2 | 10-08 | 1 | APP-06 | T-10-22, T-10-23 | Desktop pixels | `timeout -k 30s 1200s cargo test --locked -p uno-gfx-skia && mkdir -p target && dir=$(mktemp -d target/buttons.XXXXXXXX) && timeout -k 30s 1200s cargo run --locked -p catalog -- --headless "$dir/buttons.png" --page Buttons --committed-fonts && capture=$(node -p 'require("node:path").resolve(process.argv[1])' "$dir/buttons.png") && UNO_BUTTONS_PNG="$capture" timeout -k 10s 120s cargo test --locked -p uno-gfx-skia --lib desktop_buttons_pixels -- --show-output > "$dir/probe.log" && grep -Fx BUTTONS_NONUNIFORM_BLANK_REJECTED "$dir/probe.log"` | Dynamic draw, decoded nonuniform Buttons, valid solid PNG rejected | Pass (CI 51727200568, `8827d295`); Buttons capture leg (local, `87169613`, 2026-12-25) |
| 10-01-1 | 10-01 | 2 | APP-06 | T-10-01, T-10-02, T-10-03 | Graphics build | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Pins -TimeoutSec 1200 && CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS="-Cpanic=abort" timeout -k 30s 1200s cargo +nightly-2026-11-07 build --locked --release --target wasm32-unknown-emscripten -Zbuild-std=std,panic_abort -p uno-gfx-skia --lib && timeout -k 30s 1200s cargo test --locked -p uno-gfx-skia` | Pack drift rejected, static library build and native regression suite, opposite feature graphs | Pass (CI 51727200568, `8827d295`); standalone `--lib` build and opposite feature graphs (local, `87169613`, 2026-12-25) |
| 10-01-2 | 10-01 | 2 | APP-06 | T-10-01, T-10-02, T-10-03 | Node / link | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Adapter -TimeoutSec 1200 && timeout -k 30s 1200s cargo xtask skia-gate` | Pinned pack, single-process smoke, five records, terminal marker, wrong archive rejected | Pass (local, `87169613`, 2026-12-25: `ADAPTER_SMOKE_OK groups=5`); skia-gate in CI 51727200568, `8827d295` |
| 10-01-3 | 10-01 | 2 | APP-06 | T-10-01, T-10-02, T-10-03 | Browser / HTTP | `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Release -TimeoutSec 1200 && node tools/wasm/test.mjs link --timeout-ms 90000 && timeout -k 30s 1200s cargo xtask core-purity` | Ordinary HTTP, two frames, broken package rejected | Pass, 32 assertions (CI 51727200568, `8827d295`) |
| 10-02-1 | 10-02 | 3 | APP-06 | T-10-04, T-10-05 | Browser / GPU | `node tools/wasm/test.mjs surface --case cadence --timeout-ms 300000` | Four backend and DPR cells, 30 submissions each | Pass, software WebGL (CI 51727200568, `8827d295`) |
| 10-02-2 | 10-02 | 3 | APP-06 | T-10-04, T-10-05 | Browser / GPU | `node tools/wasm/test.mjs surface --timeout-ms 300000` | Two loss cycles, recovery and wrong-renderer rejection | Pass, 168 assertions (CI 51727200568, `8827d295`) |
| 10-03-1 | 10-03 | 3 | APP-06 | T-10-07, T-10-08 | Dispatcher | `node tools/wasm/test.mjs pump --case post --timeout-ms 90000 && timeout -k 30s 1200s cargo test --locked -p uno-host -p uno-dispatch` | 32 posts then one nested post, duplicate rejected | Pass (CI 51727200568, `8827d295`) |
| 10-03-2 | 10-03 | 3 | APP-06 | T-10-07, T-10-08 | Dispatcher | `node tools/wasm/test.mjs pump --timeout-ms 180000 && timeout -k 30s 1200s cargo xtask core-purity` | Deadline replacement, 500 ms idle, tab recovery | Pass, 70 assertions, Chromium only (CI 51727200568, `8827d295`) |
| 10-04-1 | 10-04 | 4 | APP-06 | T-10-10, T-10-11, T-10-12 | Input / font | `node tools/wasm/test.mjs input-fonts --case routing --timeout-ms 240000 && node tools/wasm/test.mjs surface --timeout-ms 300000 && node tools/wasm/test.mjs pump --timeout-ms 180000` | Four routing cells plus joined surface and pump | Pass (CI 51727200568, `8827d295`) |
| 10-04-2 | 10-04 | 4 | APP-06 | T-10-10, T-10-11, T-10-12 | Input / font | `node tools/wasm/test.mjs input-fonts --case editing --timeout-ms 240000` | IME and clipboard once, denial and blur preserve state | Pass, synthetic IME and headless clipboard (CI 51727200568, `8827d295`) |
| 10-04-3 | 10-04 | 4 | APP-06 | T-10-10, T-10-11, T-10-12 | Input / font | `timeout -k 30s 1200s cargo test --locked -p uno-text --test shaping_corpus --test corpus_metrics && timeout -k 30s 1200s cargo test --locked -p catalog --test browser_metrics && node tools/wasm/test.mjs input-fonts --timeout-ms 300000` | Three repeats, exact glyph and layout corpus, missing fonts fail | Pass, 295 assertions (CI 51727200568, `8827d295`) |
| 10-05-1 | 10-05 | 5 | TOOL-03 | T-10-13, T-10-14, T-10-15 | Catalog / CI | `timeout -k 30s 1200s cargo test --locked -p catalog --test catalog_pages --test catalog_a11y --test catalog_live_win32 && node tools/wasm/test.mjs catalog --case live --timeout-ms 300000` | Windows and both browser renderers visit every page | Pass, `live` 344 (CI 51727200568, `8827d295`) |
| 10-05-2 | 10-05 | 5 | TOOL-03 | T-10-13, T-10-14, T-10-15 | Catalog / CI | `node tools/wasm/test.mjs catalog --case artifacts --timeout-ms 30000 && node tools/wasm/test.mjs catalog --case pairs --timeout-ms 3600000` | Artifact rejections, N raster and 3N GL pairs, mask rejections and both XOR controls with exit 1 and differing == compared > 0 | Pass, `artifacts` 30 and `pairs` 559 (CI 51727200568, `8827d295`). Contract changed by the owner on 2026-12-21: strict policies against measured browser references, plus a bounded residual against Windows |
| 10-05-3 | 10-05 | 5 | TOOL-03 | T-10-13, T-10-14, T-10-15 | Catalog / CI | `node tools/wasm/test.mjs catalog --case reports --timeout-ms 30000 && node tools/wasm/test.mjs catalog --case ci --timeout-ms 5400000` | Report controls, pinned pack, Windows transfer, CDP and approved Playwright | Pass, three engines; hide and return NOT_COVERED on Firefox and WebKit (CI 51727200568, `8827d295`) |
| 10-06-1 | 10-06 | 6 | APP-06 | T-10-16, T-10-17 | Measurement | `node tools/wasm/test.mjs measure --case samples --timeout-ms 30000 && node tools/wasm/test.mjs measure --case catalog --timeout-ms 900000` | Sample controls, five cold runs per mode, blanks rejected | Pass, 31 (CI 51727200568, `8827d295`); `samples` 13 (local, `87169613`, 2026-12-25) |
| 10-06-2 | 10-06 | 6 | APP-06 | T-10-16, T-10-17 | Measurement | `node tools/wasm/test.mjs measure --case provenance --timeout-ms 30000 && node tools/wasm/test.mjs measure --case upstream --timeout-ms 3600000` | Provenance controls, both pinned publishes attempted, mixed SHA rejected | Pass, `upstream` 25 (CI 51727200568, `8827d295`); `provenance` 13 (local, `87169613`, 2026-12-25). `upstream` runs only in CI since `1961bfb7` and has not run on that commit yet |
| 10-06-3 | 10-06 | 6 | APP-06 | T-10-16, T-10-17 | Measurement | `node tools/wasm/test.mjs measure --case completeness --timeout-ms 30000 && node tools/wasm/test.mjs measure --case report --timeout-ms 60000` | Completeness controls, recomputed medians and range, missing sample fails | Pass, `report` 4 (CI 51727200568, `8827d295`); `completeness` 14 (local, `87169613`, 2026-12-25) |
| 10-07-1 | 10-07 | 3 | APP-06 | T-10-19, T-10-20 | Mono ABI | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case PinsEvidence -TimeoutSec 30 && pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case Fingerprint -TimeoutSec 1800` | Pack drift rejected, actual Mono driver, production table, real fingerprint and wrong-value control | Pass (CI 51727200604, `8827d295`) |
| 10-07-2 | 10-07 | 3 | APP-06 | T-10-19, T-10-20 | Mono ABI | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case LinkEvidence -TimeoutSec 30 && pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case Contract -TimeoutSec 2400 && timeout -k 30s 1200s cargo test --locked -p uno-capi --test host_contract` | Wake once, idle twice, scanner controls, matched tables and unresolved production symbol with empty archive | Pass (CI 51727200604, `8827d295`); `host_contract` 25 (CI 51727200568, `8827d295`) |
| 10-07-3 | 10-07 | 3 | APP-06 | T-10-19, T-10-20 | Mono ABI | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case ReportEvidence -TimeoutSec 30 && pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case All -TimeoutSec 3000` | Fresh pinned Ubuntu jobs, independent panic trap, incomplete reports rejected | Pass (CI 51727200604, `8827d295`) |

## Sampling rate

- Per task run `timeout -k 30s 300s cargo test --locked -p uno-host -p uno-dispatch` and the exact row. Aim for warm focused feedback in five minutes. Record observed elapsed time separately from full gates. Apply a 120-minute outer limit per row. Timeouts and skips block sign-off.
- Per wave rerun completed rows affected by the merge and the workspace sequence below. Run on Desktop with the Windows-specific jobs on Windows. Keep existing CI's size, canary, Miri, C ABI, platform, tracker and oracle gates. For upstream ports preserve file provenance, tests and deviations under repository conventions.
- Before final verification repeat every row on the same clean revision, including both terminal lanes, the Windows sequence and physical checks. Rebuild after toolchain, policy, asset or matrix changes. Report failures even when another leg passes.

### Workspace gate

Run the existing workflow commands with Bash pipefail and a 60-minute outer deadline. Require a nonempty fresh test log and every expected suite. Preserve additional closed phases if CI has advanced.

```bash
set -eo pipefail
cargo build --locked --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo test --locked --workspace --no-fail-fast 2>&1 | tee target/test.log
cargo xtask port-status --check --test-log target/test.log --closed-phase phase1 --closed-phase phase2 --closed-phase phase3 --closed-phase phase4 --closed-phase phase5 --closed-phase phase6 --closed-phase phase7 --closed-phase phase8
cargo xtask stub-gate
cargo xtask skia-gate
cargo xtask core-purity
cargo xtask template-contract --check
cargo xtask xaml-strict
cargo xtask corpus-unknowns --check
cargo run -p api-gen -- check
cargo xtask size
```

### Windows references and browser pairs

10-05-2 runs the following sequence in a clean Windows output directory before local pair checks. In CI the Windows job runs it once and transfers only verified references. The Ubuntu browser job must refuse to regenerate the Windows reference set locally. Cap the sequence at 60 minutes.

```bash
set -e
cargo test --locked -p catalog --test catalog_pages --test catalog_a11y --test catalog_live_win32 --test golden_sidecars --test browser_metrics
cargo test -p uno-host-headless --tests -- golden
cargo test -p hello --test combined -- golden
cargo test -p catalog --test goldens_catalog
cargo xtask image-diff --all
```

Require exact equality among the frozen Phase 8 stem set, shared matrix, Windows candidates, provenance sidecars and each browser set. The planning count is 65 (33 + 11 + 3 + 18). A changed count needs a verified replacement inventory. Bind the transfer to workflow run, commit, source, policy and font hashes. Validate each sibling JSON and exclusions against frozen originals. Keep original provenance separate from the Windows capture manifest. Stage Windows PNGs with the validated companion JSON in `target/browser/desktop`. Refuse missing, extra, duplicate, unsafe or wholly masked references before pair mode.

For every validated stem and repeat, stage fresh browser candidates separately, keep each resulting diff and check exit codes. Limit each pair command to 120 seconds. Keep masks and thresholds unchanged. Software uses T=4 and F=0.0001. GL uses T=6 and F=0.0007. No measure-only flags. For each policy, make an isolated lossless RGBA8 copy of a verified Windows reference as a negative candidate. XOR each unmasked RGB channel with `0x80`, preserving alpha, masked pixels and the original sidecar exclusions. The absolute change is always 128. Compare the copy to the unchanged reference with the same pair command, separate diff output and no changes to the positive sets. Capture the child exit before logging. Require exit 1 and a measured `IMAGE-DIFF` line for that pair and policy with `RESULT=FAIL` and `differing=N/M` where `differing == compared > 0`. Reject zero counts, missing measurements, size mismatch, timeout, usage and I/O errors as control evidence.

```bash
set -eu
timeout -k 10s 120s cargo xtask image-diff "target/browser/software/$stem.png" "target/browser/desktop/$stem.png" --policy image-diff-policy.toml --out "target/browser/diff-sw-$stem.png"
timeout -k 10s 120s cargo xtask image-diff "target/browser/webgl/$stem.png" "target/browser/desktop/$stem.png" --policy image-diff-policy-gl.toml --out "target/browser/diff-gl-$stem.png"
```

Use exact font metrics and discrete results. Preserve repeatability samples and diagnose all deviations. No tolerance or exclusion changes are authorized.

## Manual-only verifications

| Behavior | Requirement | Steps and evidence |
|---|---|---|
| Native composition and clipboard prompts | APP-06 | Use a real IME to position candidates, commit once, cancel and blur. Allow and deny clipboard access using dummy text. Record the browser, OS and outcome. |
| Physical GPU and tab recovery | APP-06 | When CI uses emulated GL, exercise a physical GPU. Change focus, hide and restore the tab during animation, then check the current selection, frame delivery and input. |

## Validation sign-off

- [x] Map all 21 planned tasks to commands and explicit prerequisites. Bash syntax and current Cargo target shapes were checked at planning time. No scenario has been executed.
- [ ] Verify sampling continuity, prerequisite coverage, bounded commands and observed feedback latency.
- [ ] Review the Windows, browser and Mono evidence, including failure controls and manual checks.
- [x] Update the validation status and compliance fields after review.

**Planning note.** Independent plan review passed at `c964eb89` for eight plans, 21 tasks and six waves. Phase 8 verification remains a prerequisite.

## Validation audit result, 2026-12-25

All 21 rows have passing evidence, but `nyquist_compliant` stays `false`, because these limits remain:

- The Node adapter smoke, the Buttons capture leg, the standalone `--lib` build, the feature-graph comparison and the offline `measure` cases (`samples`, `provenance`, `completeness`) run only by hand. No CI job runs them.
- WebGL on a physical GPU, a real IME and the OS clipboard are manual checks. The owner passed them at `4019e2b9`. Quick task 261224-q85 changed focus, clipboard keys, the IME textarea, resize and frame requests afterwards; only the automated checks cover those changes.
- Hide and return is not covered on Firefox and WebKit.
- Regenerating the Linux browser references is a manual dispatch, last run at `a21a6649`.

## Validation Audit 2026-12-25

| Metric | Count |
|---|---|
| Gaps found | 4 |
| Resolved | 4 |
| Escalated | 0 |

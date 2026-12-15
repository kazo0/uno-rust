---
phase: 01-spikes-baseline-and-tooling
plan: "04"
subsystem: wasm-dotnet-link
tags: [spike, wasm, emscripten, dotnet, ffi, ci]
requires:
  - "01-01 (repo, CI conventions, crates/uno-skia-sys, nightly pin)"
  - "01-03 (SPIKE-03 WASM toolchain recipe, serve.mjs CDP driver)"
provides:
  - "SPIKE-02 verdict: Rust staticlib PROVEN inside .NET 11 browser-wasm (Mono runtime)"
  - "Reusable recipe: nightly -Zbuild-std + panic=abort staticlib -> NativeFileReference relink"
  - ".github/workflows/wasm-dotnet.yml clean-machine CI job"
affects:
  - "ADR 0002 (WASM scope, 01-11): milestone two can host the Rust core inside a .NET WASM app"
  - "SPIKE-REPORT.md row SPIKE-02 (01-11)"
tech-stack:
  added: []
  patterns:
    - "staticlib crate-type + [unstable] build-std = [std, panic_abort] + -Cpanic=abort (path A)"
    - "[DllImport] to Rust in, HostVTable function pointer to [UnmanagedCallersOnly] out"
    - "CDP-driven headless-Chrome harness over the published wwwroot (rAF-free page, marker polling)"
key-files:
  created:
    - "spikes/s02-dotnet-wasm/Cargo.toml"
    - "spikes/s02-dotnet-wasm/rust-toolchain.toml"
    - "spikes/s02-dotnet-wasm/.cargo/config.toml"
    - "spikes/s02-dotnet-wasm/src/lib.rs"
    - "spikes/s02-dotnet-wasm/host/Host.csproj"
    - "spikes/s02-dotnet-wasm/host/Program.cs"
    - "spikes/s02-dotnet-wasm/host/wwwroot/index.html"
    - "spikes/s02-dotnet-wasm/host/wwwroot/main.js"
    - "spikes/s02-dotnet-wasm/serve.mjs"
    - "spikes/s02-dotnet-wasm/run.ps1"
    - "spikes/s02-dotnet-wasm/README.md"
    - "spikes/s02-dotnet-wasm/evidence/run.log"
    - "spikes/s02-dotnet-wasm/Cargo.lock"
    - ".github/workflows/wasm-dotnet.yml"
  modified: []
decisions:
  - "Path A (build-std + panic=abort) linked on the first attempt; paths B/C never needed"
  - "Panic evidence model: hook prints to stderr -> console.error, abort -> runMain rejects with ExitStatus 1; main.js captures both into PANIC_TRAPPED="
  - "CoreCLR failure diagnosed as a SkiaSharp 4.159.0 packaging gap (js-library target hooks a Mono-only SDK target), not a Rust problem"
metrics:
  duration: "6h 28m (05:39Z-12:07Z, includes the blocked-push human checkpoint)"
  completed: "2026-12-15"
actuals:
  tasks: 3
  commits: 5
  commits_list:
    - "2e52169 feat(s02): Rust staticlib linked into a .NET 11 wasm app"
    - "cbc5851 feat(s02): two-way calls, ownership, Skia and panic behaviour in .NET 11 wasm"
    - "4ee0aac ci(s02): clean-machine .NET 11 wasm link job"
    - "800f978 docs(s02): verdict — Rust staticlib proven inside .NET 11 browser-wasm"
    - "(64003a1 between commits 3 and 4 is the orchestrator's s03 scanner fix, not this plan)"
  plan_head_before: "d5235ec989731190fab72f39aea2c4dc3f319020"
  plan_head_after: "800f978"
status: complete
---

# Phase 01 Plan 04: SPIKE-02 — Rust staticlib inside .NET 11 browser-wasm Summary

Rust staticlib linked into a .NET 11 net11.0 browser-wasm app together with libSkiaSharp.a 4.159.0, with two-way calls, cross-language allocation ownership, a Rust-to-Skia call and a panic trap — proven on a clean CI runner.

## What Was Built

- `spikes/s02-dotnet-wasm`: crate `uno_spike` (`crate-type = ["staticlib"]`, `rust-toolchain.toml` pinning `nightly-2026-11-07`, `.cargo/config.toml` with `-Zbuild-std=std,panic_abort` + `-Cpanic=abort`), exporting `uno_spike_add`, `uno_spike_init`, `uno_spike_call_host`, `uno_spike_alloc`, `uno_spike_free`, `uno_spike_live_allocs`, `uno_spike_skia_probe`, `uno_spike_panic`, and `struct HostVTable`.
- `host/`: `Microsoft.NET.Sdk.WebAssembly` net11.0 app with `WasmBuildNative=true`, `NativeFileReference` to `libuno_spike.a` and `PackageReference SkiaSharp.NativeAssets.WebAssembly 4.159.0`; C# reaches Rust via `[DllImport("libuno_spike")]`, Rust reaches C# via a `delegate* unmanaged<nint, int, int>` to an `[UnmanagedCallersOnly]` method.
- `serve.mjs`: loopback server + CDP headless-Chrome driver (adapted from 01-03; marker polling, console capture, Linux `--no-sandbox`).
- `run.ps1` (Windows + Linux): build, publish, EH counts with a call-count control, relink/wasm-opt facts, normal + panic page runs, CoreCLR section.
- `.github/workflows/wasm-dotnet.yml`: `ubuntu-latest` job, actions pinned to commit SHAs (`checkout@3d3c42e5`, `setup-dotnet@0f4a354d`, `upload-artifact@cf430e03`), `permissions: contents: read`, installs only the SDK from `global.json`, the `wasm-tools` workload and the pinned nightly via rustup.

## Evidence

- CI (clean machine): [run 49535141925](https://github.com/kazo0/uno-rust/actions/runs/49535141925) — **success, first attempt**; second run [49535812333](https://github.com/kazo0/uno-rust/actions/runs/49535812333) (triggered by the README commit) — also success.
- Markers (local and CI): `ADD=5 INIT=0 CALLBACK=OK ALLOC_SUM=2016 FREE=0 ALLOC_LIVE=0 DOUBLE_FREE=-1 SKIA=1 DONE`, `PANIC_TRAPPED=[runMain] ExitStatus {"status":1,...} stderr: UNO_PANIC: panicked ... uno_spike_panic called on purpose`.
- EH: `RUST_EH_COUNT=0` (scanner control: 7,622–7,649 `call` instructions found); final `dotnet.native.wasm` exnref-only (`try_table=205 throw_ref=165`, legacy `try/catch/delegate/rethrow=0`).
- Relink: wasm-opt 129 ran inside emcc's post-link and in the SDK's `_RunWasmOptPostLink`, both exit 0, `--enable-bulk-memory-opt` accepted — dotnet/runtime #132858 does not reproduce on the 11.0.0/11.0.1 packs.
- Verdict: **PROVEN** — path A, no SDK file edited. Full record in `spikes/s02-dotnet-wasm/README.md`.

## Deviations from Plan

- Executed directly on uno-rust main (no worktree) because Task 3 pushes to main for CI under the owner's standing approval.
- Task 3 split into two commits (`ci(s02)` then `docs(s02)`): the README needs the CI run URL, which only exists after the first push.
- [Rule 3 - Blocking] Push blocked twice: Git Credential Manager hung with no visible prompt, then the gh token lacked `workflow` scope for pushing a workflow file. Returned a `checkpoint:human-action`; the owner refreshed gh auth (`workflow` scope added), then the push (including 13 LFS objects, 44 MB) succeeded.
- [Rule 1 - Bug, cross-plan] Found that SPIKE-03's EH scanner never matched anything: its regex looked for mnemonics after `|`, but this llvm-objdump prints them after a tab, and it had no positive control — so s03's `RUST_EH_COUNT=0` was unverified. This plan's scanner matches after the tab with a call-count control and measures 0 for the same nightly/build-std recipe, independently supporting s03's claim. Reported to the orchestrator; fixed for s03 in commit 64003a1 (orchestrator, not this plan).
- `spikes/s02-dotnet-wasm/Cargo.lock` is generated (path-only deps) but was not in `files_modified`; committed as part of the docs commit since the standalone-workspace convention in 01-01/01-03 checks it in.
- `--dump-dom --virtual-time-budget` replaced by the CDP driver from 01-03, per that plan's finding that virtual time does not drive the page; this spike's page is rAF-free but still needs real console/DOM observation.
- The panic marker required a design choice beyond the plan's wording: a Rust abort surfaces in .NET as `runMain()` rejecting with `ExitStatus {"status":1,"silent":true}`, so `main.js` records that plus the panic hook's stderr line as `PANIC_TRAPPED=`.

## Known Stubs

None.

## Open Questions for Later Plans

1. **CoreCLR browser-wasm cannot link SkiaSharp 4.159.0** (both Windows and Linux): `wasm-ld: undefined symbol: emwgpuDelete` — SkiaSharp's `_SkiaSharpAddEmdawnwebgpuJsLibraries` runs `BeforeTargets="_BrowserWasmWriteRspForLinking"`, which exists only in the Mono `BrowserWasmApp.targets`. ADR 0002 (01-11) should carry this as a milestone-two risk if CoreCLR becomes the browser runtime; tracking upstream (SkiaSharp) is the fix, not our code.
2. **The final wasm drops unreferenced Skia objects** (3.6 MB vs the ~19 MB archive) because only `sk_surface_new_raster` is called. A real paint path pulls in much more; size conclusions must wait for TOOL-04/05 style measurement.
3. Only Chromium exercised (Chrome 159 Windows, 158 CI ubuntu). Path A means no EH in Rust, so the browser floor is .NET 11's own exnref floor; Firefox/WebKit remain untested (recorded in README as an open risk for ADR 0002, same as SPIKE-03).
4. CI runner installed WebAssembly SDK pack **11.0.1** via the workload (local machine has 11.0.0) — same behaviour, but version drift between the local pack and what `wasm-tools` installs is worth watching.
5. Single-threaded only (`st` Skia variant, no `WasmEnableThreads`); AOT (`RunAOTCompilation`) not exercised.

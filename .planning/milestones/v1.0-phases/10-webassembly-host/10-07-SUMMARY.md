---
phase: 10-webassembly-host
plan: 07
status: complete
subsystem: wasm-host
tags: [mono, browser-wasm, emscripten, uno-capi, skia, cdp, ci]
requires:
  - phase: 10-webassembly-host
    provides: 10-01 build.ps1 Pins mode, pin tables and the SPIKE-02 instruction scanner
provides:
  - tools/wasm/check-dotnet.ps1 with PinsEvidence, LinkEvidence, ReportEvidence, Fingerprint, Contract, All and Spike cases
  - tools/wasm/dotnet test-only net11.0 browser-wasm Mono fixture linking the real uno-capi staticlib with one pinned Skia
  - wasm-dotnet workflow with independent production and s02 Ubuntu jobs
affects: [10-06, phase-10-verification]
actuals:
  tokens: 15700
  tasks: 3
  commits: 3
plan_head_before: 08c3c0b94ef42703d4851e98f698bc463e6c0559
plan_head_after: 2300f894c0140314b7c86e1f6d265c8c6ca7d166
tech-stack:
  added: []
  patterns: [validators loaded from build.ps1 by AST so the pins have one definition, MSBuild CustomAfterMicrosoftCommonTargets hook tracing emcc in the link environment, same-stem empty-archive negative relink]
key-files:
  created:
    - tools/wasm/check-dotnet.ps1
    - tools/wasm/dotnet/Host.csproj
    - tools/wasm/dotnet/Program.cs
    - tools/wasm/dotnet/wwwroot/index.html
    - tools/wasm/dotnet/wwwroot/main.js
  modified:
    - .github/workflows/wasm-dotnet.yml
key-decisions:
  - check-dotnet.ps1 loads Invoke-Bounded, Get-PinMetadata, Test-PinMetadata, Test-SkiaArchive, Get-InstructionCounts and the $Pin/$Skia/$ScanPattern tables from build.ps1 by parsing it, and runs build.ps1 -Mode Pins as a child, so build.ps1 is not edited and nothing is copied.
  - The link-time emcc is captured by an MSBuild hook BeforeTargets=_BrowserWasmLinkDotNet that runs `where emcc` (Windows) or `command -v` plus `readlink -f` (Linux) with @(EmscriptenEnvVars). The spike gets the same hook through environment-variable properties, without edits.
  - The browser driver is SPIKE-02's serve.mjs, run with the pinned Emscripten Node pack (v24.18.1), not the Node on PATH.
  - The wrong-fingerprint control runs the same published module with `?expect=<value xor 1>`, so the build-time constant from uno.h is never edited.
requirements-completed: [APP-06]
completed: 2026-12-21
---

# Phase 10 Plan 07: Production uno-capi in a fresh Mono relink summary

**The real `uno-capi` staticlib is built fresh with the pinned nightly and linked by .NET 11's pinned Emscripten into a fresh net11.0 browser-wasm Mono module, together with exactly one pinned Skia. Chromium runs it: managed code reads the production fingerprint, draws through Skia and exercises wake, pump and release over the real ABI. A same-name empty archive fails the link on an unresolved `uno_api_fingerprint`.** Every local row passes at `2300f894`. Neither Ubuntu CI job has run yet (see Outstanding).

## Revision and commits

| Commit | Task | Message |
|---|---|---|
| `14fd02e3` | 10-07-1 | feat(wasm): load the production uno-capi fingerprint from a fresh Mono relink |
| `1f826b1b` | 10-07-2 | feat(wasm): prove wake, pump, release and EH behaviour through the Mono fixture |
| `2300f894` | 10-07-3 | ci(wasm): run the production Mono relink and SPIKE-02 as independent clean jobs |

Base `08c3c0b9`. All final evidence comes from a clean tree at `2300f894` (`report.json` `dirty=false`).

## Verification (final runs at 2300f894, Windows 11, Git Bash)

Environment: `PATH="$HOME/.cargo/bin:$PATH"`. SDK 11.0.101, workload set 11.0.100, pack `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64/11.0.0` (revision `6ea9c28c…0180`), Chrome 159.0.8154.108, pack Node v24.18.1. Full log: `target/wasm-dotnet/final-gates.log`.

| Row | Command | Exit | Elapsed | Result |
|---|---|---:|---:|---|
| 10-07-1 | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case PinsEvidence -TimeoutSec 30` | 0 | <1 s | `PINS_EVIDENCE_OK assertions=5` |
| 10-07-1 | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case Fingerprint -TimeoutSec 1800` | 0 | 94 s | `CHECK_DOTNET_OK case=Fingerprint` |
| 10-07-2 | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case LinkEvidence -TimeoutSec 30` | 0 | <1 s | `LINK_EVIDENCE_OK assertions=7` |
| 10-07-2 | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case Contract -TimeoutSec 2400` | 0 | 122 s | `CHECK_DOTNET_OK case=Contract` |
| 10-07-2 | `timeout -k 30s 1200s cargo test --locked -p uno-capi --test host_contract` | 0 | <1 s (warm) | 24 passed |
| 10-07-3 | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case ReportEvidence -TimeoutSec 30` | 0 | <1 s | `REPORT_EVIDENCE_OK assertions=6` |
| 10-07-3 | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case All -TimeoutSec 3000` | 0 | 120 s | offline 5+7+6, then one fresh build; `REPORT_OK`, `CHECK_DOTNET_OK case=All` |
| 10-07-3 (spike job, local) | `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case Spike -TimeoutSec 3000` | 0 | 73 s | `SPIKE_OK … panic=trapped`; run at `1f826b1b` plus the uncommitted task 3 edits, which are now `2300f894` |
| quick | `timeout -k 30s 300s cargo test --locked -p uno-host -p uno-dispatch` | 0 | 1 s | 36 passed |

The Spike case rewrites the tracked `spikes/s02-dotnet-wasm/evidence/run.log`. I restored that file with `git checkout -- <file>` after the local run. The run's own copy is `target/wasm-dotnet/spike/run.log`.

### Task 10-07-1: fingerprint from a fresh Mono relink

- **RED.** Before the task, the row command failed because `tools/wasm/check-dotnet.ps1` did not exist. The first real Fingerprint run then failed with `The property 'Sha256' cannot be found`: PowerShell variable names are case-insensitive, so a local `$skia` shadowed `$Skia` for the imported `Test-SkiaArchive`. I renamed it to `$skiaInputs`. I did not run the gsd `tdd-red-evidence` classifier, because its formats (JUnit, pytest and so on) do not cover a PowerShell marker script. These checks are not a supported report format.
- **PinsEvidence** builds a throwaway pack tree under `target/wasm-dotnet/offline/pins` and checks the records with build.ps1's `Test-PinMetadata` plus `Test-MonoToolchain`.
  - The matching record is accepted.
  - Pack 11.0.1 with the same revision is rejected for `PACK_VERSION_MISMATCH`. The control asserts that no revision reason fires.
  - A wrong workload set is rejected for `WORKLOAD_SET_MISMATCH` only.
  - An alternate emsdk driver is rejected for `DRIVER_PATH_MISMATCH` only.
  - An empty trace is rejected for `DRIVER_EVIDENCE_MISSING` only.
- **Staticlib.** The command is `cargo +nightly-2026-11-07 rustc --locked -Zbuild-std=std,panic_abort --target wasm32-unknown-emscripten --release -p uno-capi --lib --crate-type staticlib --message-format=json`.
  - Only `CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUSTFLAGS=-Cpanic=abort` is set, with a fresh `CARGO_TARGET_DIR` per case. No app JS or link flags are passed.
  - The checks require exactly one `compiler-artifact` for `uno_capi` with one `.a`, and `fresh=false`.
  - `llvm-nm` must show every consumed `uno_*` export defined.
  - Archive `libuno_capi.a`: 30,482,084 bytes, SHA-256 `4dd67b6b028d942adfc1b5190f8c0dbca91d57eea59a107278d71943e77a7ec1`, 81 defined `uno_*` exports. The SHA is identical across all runs. Messages are in `cargo-messages.json`.
- **Fixture.** The project is copied into a fresh `target/wasm-dotnet/<case>/positive/project`. The fixture refuses a copied `bin`/`obj`.
  - Settings: `WasmBuildNative` true, threads and AOT false, Mono, `WasmAllowUndefinedSymbols=false`.
  - `NativeFileReference` points at the emitted archive, so the DllImport stem is `libuno_capi`. The only package is `SkiaSharp.NativeAssets.WebAssembly` 4.159.0.
  - An MSBuild target extracts `UNO_API_FINGERPRINT` and `UNO_TYPE_BORDER` from `bindings/c/uno.h` at build time.
- **Relink checks.**
  - `_BrowserWasmLinkDotNet:` ran with "Linking with emcc", and the log has no skip line.
  - `emcc-link.rsp` holds exactly this archive and exactly one `libSkiaSharp.a`. That archive passes build.ps1's `Test-SkiaArchive` (SHA `f2d3ca6c…e124`).
  - `dotnet nuget verify --all` passes on the restored nupkg (Author and Repository signatures).
  - `pinvoke-table.h` has a `libuno_capi_imports` block with all 8 consumed entries.
  - The final module is the one `dotnet.js` names: `dotnet.native.nv7ubg7pst.wasm`, 12,156,295 bytes, SHA-256 `635e0714…ae44`.
- **Driver.** The hook resolved `C:\Program Files\dotnet\packs\Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64\11.0.0\tools\emscripten\emcc`, then `emcc.bat`. It is in the canonical RID pack 11.0.0, the revision file next to it matches, and the SDK root matches pins.json.
- **Browser.** The `run=positive` page reports:
  - `FINGERPRINT=0xc042c12c987b86b1 EXPECTED=0xc042c12c987b86b1 FINGERPRINT_OK`
  - `SKIA_PIXEL=204080ff SKIA_OK`: a real `sk_surface_new_raster_direct` + `sk_canvas_clear` over managed pixels.
  - `EXIT=0 DONE`: the runMain status, appended by main.js.
- **Wrong-value control.** `?expect=c042c12c987b86b0` gives `EXPECT_OVERRIDE … FINGERPRINT_MISMATCH … EXIT=3 DONE`. The check requires that `FINGERPRINT_OK` and `EXIT=0` are absent.
- **Tracer gate.** I re-ran the row end-to-end after the commit (exit 0) before starting task 2.

### Task 10-07-2: wake, work delivery, release and EH

- **RED.** `-Case LinkEvidence` and `-Case Contract` did not exist (ValidateSet rejected them) before this task.
- **Program.cs** uses `[DllImport("libuno_capi")]` with the real scalar signatures and static `[UnmanagedCallersOnly]` callbacks. The ctx is a rooted `GCHandle` token: every callback checks it equals the live token and counts foreign calls. The handle is freed only after all synchronous callbacks finish.
- **Observed sequence** (`report.json` `contract`):
  - `uno_init(wake, request_frame, ctx)=0`.
  - `uno_create(UNO_TYPE_BORDER=2)` returns a handle, and `uno_post_release` succeeds. `RELEASE_QUEUED wakes=0`, so release alone does not wake.
  - `uno_post(work, ctx)` gives exactly 1 wake (measured from after the release), 0 work, and `uno_next_wake=0`.
  - `uno_pump(0, &next)` runs work once. A later `uno_release(handle)` returns `-5` (`UNO_ERR_STALE_HANDLE`), so the pump drained the queued release. `pump_next=u64::MAX`.
  - Idle: `uno_next_wake=u64::MAX`. A second pump reports `u64::MAX` again with unchanged counts (wakes 1, work 1, frames 0) and no foreign-ctx calls.
- **EH scan.** This is build.ps1's `Get-InstructionCounts`, SPIKE-02's corrected regex.
  - Archive: 107,693 calls, 0 Rust EH.
  - Final module: 114,051 calls, 0 legacy EH, exnref 370 (try_table 205 + throw_ref 165, throw 1).
  - Empty disassembly is rejected (`scanned=1`, no failures required).
- **LinkEvidence** (offline, short fixtures):
  - The valid control trace is accepted.
  - Absent imports → `NEG_IMPORTS_ABSENT`.
  - Missing file → `NEG_INPUT_MISSING` only.
  - Unrelated undefined symbol (`emwgpuDelete`) → `NEG_NO_PRODUCTION_UNDEFINED` only.
  - Successful relink → `NEG_RELINK_SUCCEEDED`.
  - Real archive linked → `NEG_REAL_ARCHIVE_LINKED` only.
  - A table-parser isolation check also passes.
- **Same-stem empty-archive control.**
  - The pinned `llvm-ar rcs` created a new `negative-archive/libuno_capi.a`. `llvm-ar t` exits 0 with 0 members. SHA `f3f1ba33…99bb` differs from the production archive.
  - A fresh copy in `negative/` publishes with only `UnoCapiArchive` changed.
  - The regenerated table has the same 8 `libuno_capi` entries.
  - The rsp names the empty archive and not the real one, and the hook shows the pinned emcc again.
  - `_BrowserWasmLinkDotNet` ran and failed with `wasm-ld : error : …dotnet.native.wasm.lto.o: undefined symbol: uno_api_fingerprint`, plus `uno_create`, `uno_init` and the other production entries.
  - Positive and intentional-failure logs are in separate directories: `positive-publish.log` and `negative-publish.log`.

### Task 10-07-3: CI jobs, All and report validation

- **RED.** `ReportEvidence`, `All` and `Spike` were not accepted cases before this task.
- **ReportEvidence.** A complete synthetic report is accepted. A missing relink marker, callback, scanner count or negative-link record, and a mismatched revision, are each rejected for exactly their own reason.
- **All** runs the three offline checks first, then one fresh build shared by Fingerprint and Contract. It then applies `Test-Report` to the `report.json` it just wrote (`REPORT_OK`).
- **Spike.**
  - Runs `spikes/s02-dotnet-wasm/run.ps1` unchanged. The trace hook arrives through `CustomAfterMicrosoftCommonTargets` and `UnoEmccTraceFile` environment variables, which MSBuild reads as properties. The pinned Node pack is put first on PATH.
  - Requires `RESULT=PASS`, `RELINK_RAN=yes`, `RUST_EH_COUNT=0`, zero legacy EH, `[mono] DONE`, `[mono-panic] PANIC_CALL` and `PANIC_TRAPPED=`.
  - Checks the same pins and link-time driver.
  - Records the CoreCLR line as a diagnostic only. It is still `PUBLISH FAILED (not blocking)`: `emwgpuDelete` is undefined in libSkiaSharp's webgpu object, as in the original spike.
- **Workflow** (`.github/workflows/wasm-dotnet.yml`):
  - Two independent `ubuntu-latest` jobs, `production` and `s02`, each capped at 60 minutes, with `contents: read`.
  - Uses the existing SHA-pinned checkout, setup-dotnet and upload-artifact actions, with `persist-credentials: false` and LFS.
  - The isolated SDK root comes from `DOTNET_INSTALL_DIR=${{ runner.temp }}/dotnet` with global.json. `dotnet workload install wasm-tools --version 11.0.100` replaces the unversioned step and logs `--version`, `workload --version` and `workload list`.
  - Rust: the pinned nightly with `rust-src` and the `wasm32-unknown-emscripten` target for production; the spike's own `rust-toolchain.toml` for s02.
  - Triggers: push to main and pull requests on crates, bindings, api model, api-gen, every Cargo.toml, the lock, global.json, rust-toolchain.toml, TOOLCHAIN.md, tools/wasm, the spike and the workflow. Manual dispatch is kept.
  - Evidence is uploaded with `if: always()` under labels that include the run id and attempt.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 1 - Bug] PowerShell case-insensitive variable shadowing**
- **Found during:** Task 1, first real run.
- **Issue:** the local `$skia` hid the imported `$Skia` table from `Test-SkiaArchive`.
- **Fix:** renamed it to `$skiaInputs`.
- **Commit:** `14fd02e3`.

**2. [Rule 1 - Bug] Reason lists wrapped in an extra array**
- **Found during:** Task 1, PinsEvidence.
- **Issue:** `@(fn)` around a function returning `, $list` printed the list type instead of the reasons. The `-like` filter still matched, so the bug was hidden.
- **Fix:** reasons are cast with `[string[]]` and every control prints its actual reasons.
- **Commit:** `14fd02e3`.

**3. [Rule 3 - Blocking] SPIKE-02 driver needs a query string**
- **Issue:** with serve.mjs, a page URL with no query never produced `#result` in 60 s, while `/?x=1` and `/?expect=…` loaded. The cause was not investigated, because serve.mjs is the spike's file and was not edited.
- **Fix:** check-dotnet always navigates to `/?run=positive` or `/?run=mismatch&expect=…`.

**4. [Rule 2 - Supply chain] Restored nupkg verification**
- **Issue:** the fixture restores SkiaSharp.NativeAssets.WebAssembly 4.159.0 through NuGet. That is the approved package, but it lands in the global packages folder, not 10-01's `.cache`.
- **Fix:** check-dotnet runs `dotnet nuget verify --all` on that restored nupkg, in addition to the archive SHA pin.
- **Commit:** `14fd02e3`.

### Design choices within the plan's latitude

- **Pins are not duplicated.** build.ps1 is not modified. Its functions and pin tables are loaded by parsing the file, and Pins mode runs as a child that writes `target/wasm/pins/pins.json`.
- **Extra Spike case.** `-Case Spike` is not among the plan's named cases. It is how the "apply the pack and linker trace checks to SPIKE-02 without editing the spike" requirement is met.
- **One browser load covers both cases.** Fingerprint and Contract share one page load, so a contract failure also fails Fingerprint (exit 3). The Contract case additionally asserts the contract markers, the scanner and the negative link.

**Total deviations:** 4 auto-fixed (2 Rule 1, 1 Rule 2, 1 Rule 3). **Impact:** none on scope. The plan's `files_modified` are the only tracked changes.

## Outstanding and missing evidence

- **No Ubuntu CI run.** Neither `production` nor `s02` has run on GitHub: pushing and dispatching need authorization. Nothing below has executed:
  - the Linux hook branch (`command -v` / `readlink -f`);
  - Linux Chrome discovery;
  - `dotnet workload install wasm-tools --version 11.0.100` on a clean runner;
  - the `.sh` Pins path.

  The plan's sign-off ("both run IDs, same-revision logs") is still open, and SC4 cannot close on these local results alone.
- **"Required" status** is a branch-protection setting in GitHub, so the owner must make the `production` and `s02` checks required.
- **TOOLCHAIN.md** was not edited (it is not in this plan's files). No new package or tool was added. The fixture reuses SkiaSharp.NativeAssets.WebAssembly 4.159.0 and the pinned SDK pack and Node pack.
- **10-VALIDATION.md** Wave 0 "recheck scope in 10-07": not ticked here, because the planning docs belong to the orchestrator. Scope as built:
  - one test-only fixture under `tools/wasm/dotnet` (copied to `target/` per run, never built in place);
  - `tools/wasm/check-dotnet.ps1`;
  - the workflow.
  - No crate, manifest, lock, build.ps1, runner, catalog or spike file changed.
- **`where emcc`** lists the extensionless `emcc` before `emcc.bat`. Both are in the same pinned directory, and cmd executes `emcc.bat`. The validator accepts either name, but only from that directory.
- **APP-06** is listed as `requirements-completed` because the plan names it. Other Phase 10 plans share it, and the orchestrator's ready-ids gate decides whether it is marked.

## Known Stubs

None.

## Threat Flags

None beyond the plan's register. The fixture serves only on loopback through the spike driver, and the expect override exists only in this test fixture.

## Self-Check: PASSED

- All created files exist: `tools/wasm/check-dotnet.ps1`, `tools/wasm/dotnet/{Host.csproj,Program.cs,wwwroot/index.html,wwwroot/main.js}`; modified `.github/workflows/wasm-dotnet.yml`.
- Commits `14fd02e3`, `1f826b1b` and `2300f894` are ancestors of HEAD (`git rev-list --count 08c3c0b9..2300f894` = 3).

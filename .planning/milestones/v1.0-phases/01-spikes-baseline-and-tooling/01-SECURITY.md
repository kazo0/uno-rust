---
phase: "01"
slug: "spikes-baseline-and-tooling"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-15"
---

# Phase 01 — Security

> Per-phase security contract: threat register, accepted risks, and audit trail.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| local repo → GitHub | code and workflow leave the machine on push | source, CI config, golden PNGs (LFS) |
| GitHub Actions runner → third-party actions | action code runs with the workflow token | workflow token (read-only) |
| internet → toolchain installers and NuGet/nupkg downloads | rustup, LLVM, cargo crates, SkiaSharp headers/nupkgs, fonts, UCD files | downloaded artefacts, SHA-256 pins |
| Rust → libSkiaSharp / icuuc77 / .NET host | raw FFI and C ABI calls | pointers, lengths, handles, fn pointers |
| helper/finalizer thread → UI thread | posted work crosses threads | owned ctx pointers, generational handles |
| PNG files → decoder | golden and candidate images are parsed | untrusted image bytes |
| source JSON → api-gen | hand-edited model input parsed by tooling | API model JSON |

---

## Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation | Status |
|-----------|----------|-----------|----------|-------------|------------|--------|
| T-01-01 | Tampering | .github/workflows/ci.yml third-party actions | high | mitigate | Pin every action to a 40-hex commit SHA; acceptance criterion greps for it | closed |
| T-01-02 | Elevation of Privilege | CI GITHUB_TOKEN | medium | mitigate | `permissions: contents: read` at workflow level; no secrets referenced | closed |
| T-01-03 | Information Disclosure | first push | medium | mitigate | Push only after Task 1 approval with explicit visibility; .gitignore excludes build output and local caches | closed |
| T-01-SC (01-01) | Tampering | cargo install cargo-bloat/cbindgen, winget installs | high | mitigate | Versions pinned with --locked; crates passed the RESEARCH Package Legitimacy Audit (no [ASSUMED]/[SUS]); system installs gated by the blocking-human Task 1 | closed |
| T-01-04 | Tampering | downloaded headers and SkiaSharp nupkg | medium | mitigate | Headers pinned to a commit with SHA-256 in HEADERS.md; nupkg signature checked with `dotnet nuget verify --all`; downloads live in `.cache/`, never executed | closed |
| T-01-05 | Denial of Service | FFI misuse (null surface, bad lengths) | low | mitigate | All unsafe calls in one module; every returned pointer null-checked before use | closed |
| T-01-SC (01-02) | Tampering | cargo deps bindgen, libloading, harfrust, skia-safe | high | mitigate | Exact `=` pins; all passed the RESEARCH Package Legitimacy Audit; Cargo.lock committed | closed |
| T-01-06 | Tampering | SkiaSharp.NativeAssets.WebAssembly nupkg | medium | mitigate | `dotnet nuget verify --all` before extraction; extracted into `.cache/`, not executed directly | closed |
| T-01-07 | Information Disclosure | serve.mjs | low | mitigate | Bind to 127.0.0.1 only; serve only `web/` and the build output dir; reject `..` in paths | closed |
| T-01-SC (01-03) | Tampering | cargo deps (uno-skia-sys path dep only) | low | accept | No new registry crates in this plan beyond those already audited | closed — accepted risk |
| T-01-08 | Tampering | uno_spike_free(ptr, len) | medium | mitigate | Rust frees only pointers it allocated (tracked in the live-allocation table); unknown pointer returns an error code instead of freeing | closed |
| T-01-09 | Denial of Service | panic across the ABI | medium | mitigate | panic=abort with a panic hook message; no unwinding crosses `extern "C"` | closed |
| T-01-10 | Tampering | wasm-dotnet.yml actions | high | mitigate | Actions pinned to commit SHAs; `permissions: contents: read`; no secrets | closed |
| T-01-SC (01-04) | Tampering | NuGet SkiaSharp.NativeAssets.WebAssembly, rustup | medium | mitigate | First-party NuGet package pinned to 4.159.0 (signature verified by NuGet restore); toolchain pinned by date | closed |
| T-01-11 | Tampering | Poster queue | low | mitigate | Mutex-guarded VecDeque; work runs only on the pumping thread; ctx pointers are owned by the caller and documented as such | closed |
| T-01-12 | Denial of Service | SendInput automation | low | accept | Local interactive spike only, bounded to the spike window's rect and a fixed duration; never run in CI | closed — accepted risk |
| T-01-SC (01-05) | Tampering | winit, softbuffer, windows-sys | medium | mitigate | Exact `=` pins; all passed the RESEARCH Package Legitimacy Audit; Cargo.lock committed | closed |
| T-01-13 | Tampering | downloaded fonts and UCD files | medium | mitigate | Downloaded into `.cache/` first, SHA-256 recorded in FONTS.md/MANIFEST.md, fonts checked for a TrueType/OpenType header; nothing downloaded is executed | closed |
| T-01-14 | Denial of Service | oracle P/Invoke buffers | low | mitigate | Lengths passed explicitly; ICU UErrorCode checked after every call | closed |
| T-01-SC (01-06) | Tampering | harfrust, icu_*, unicode-bidi, serde_json; HarfBuzzSharp NuGet | high | mitigate | Exact pins; all crates passed the RESEARCH Package Legitimacy Audit; HarfBuzzSharp is Uno's own pin | closed |
| T-01-15 | Elevation of Privilege | RcStore UnsafeCell aliasing | medium | mitigate | Miri run over the full test suite; UB fails the gate | closed |
| T-01-16 | Tampering | stale handle use | low | mitigate | Arena handles are generational; a stale handle returns None, tested by the handle-survives case's negative counterpart | closed |
| T-01-SC (01-07) | Tampering | slotmap | low | mitigate | Exact pin; passed the RESEARCH Package Legitimacy Audit | closed |
| T-01-17 | Elevation of Privilege | stale handle use-after-free | high | mitigate | Generational handles; every export returns STALE_HANDLE for released handles; tested in header.rs | closed |
| T-01-18 | Tampering | finalizer-thread race | high | mitigate | Finalizer only calls the thread-safe `uno_post_release`; frees happen in `uno_pump` on the UI thread | closed |
| T-01-19 | Denial of Service | panic across the ABI | medium | mitigate | Every export catches panics and returns status 2; tested | closed |
| T-01-SC (01-08) | Tampering | slotmap | low | mitigate | Exact pin; passed the RESEARCH Package Legitimacy Audit | closed |
| T-01-20 | Tampering | ids.lock | medium | mitigate | Append-only rule enforced by the generator (refuses changed entries); `api-gen check` in tests catches drift | closed |
| T-01-21 | Tampering | uno_type_name buffer | medium | mitigate | Length-checked copy; returns an error status when the buffer is too small or the ID is unknown | closed |
| T-01-22 | Denial of Service | malformed source JSON | low | mitigate | serde strict structs (deny unknown fields); generator exits non-zero with the parse location | closed |
| T-01-SC (01-09) | Tampering | serde, serde_json, cbindgen | low | mitigate | Mature crates from the audit/discretionary list (D-15, recorded); Cargo.lock committed | closed |
| T-01-23 | Tampering | cloned Chefs/Gallery sources | low | accept | First-party unoplatform repos pinned by SHA; cloned into gitignored `baseline/.work/` | closed — accepted risk |
| T-01-24 | Information Disclosure | committed traces | low | mitigate | Traces contain process and stack data only; run with no credentials in the environment; review that no user paths beyond the repo appear before commit | closed |
| T-01-SC (01-10) | Tampering | NuGet TraceEvent, dotnet-trace | low | mitigate | First-party Microsoft packages pinned to exact versions | closed |
| T-01-25 | Tampering | golden references | medium | mitigate | References produced only by uno-capture with a provenance sidecar; `--all` rejects goldens without full provenance; goldens in LFS reviewed in commits | closed |
| T-01-26 | Denial of Service | PNG decode of huge images | low | mitigate | Reject images larger than 8192x8192 before allocating | closed |
| T-01-27 | Tampering | ci.yml image-diff job | high | mitigate | Same SHA-pinned actions and `contents: read` as 01-01 | closed |
| T-01-SC (01-11) | Tampering | png crate, Uno packages | low | mitigate | `png` exact pin, in the RESEARCH audit (discretionary, recorded); Uno built from the pinned local source or first-party packages | closed |
| T-01-28 | Tampering | baseline/results.json cell integrity | medium | mitigate | Publish stamps keyed on app SHA, SDK and argument list; runs and trace files discarded whenever a publish is redone or the cell's SHA/SDK differ; per-run app_sha/dotnet_sdk/traced_publish_utc (WR-09) | closed |
| T-01-29 | Denial of Service | dotnet publish / ILLink child process | medium | mitigate | `-PublishTimeoutMinutes` and `-PublishMaxWorkingSetGB` caps, `--disable-build-servers`, `taskkill /T /F` of the tree plus any matching ILLink; smoke case A asserts no survivor | closed |
| T-01-30 | Tampering | smoke.ps1 against committed baseline data | low | mitigate | Refuses to start on a dirty results.json/traces; backs up and restores results.json in `finally`; deletes only chefs-untrimmed traces; asserts a clean `git status` at the end | closed |
| T-01-31 | Information Disclosure | failure records written to results.json | low | mitigate | `$env:USERPROFILE` replaced by `%USERPROFILE%` in the ILLink command line, stage and samples before writing | closed |
| T-01-SC (01-12) | Tampering | NuGet / dotnet tools | low | mitigate | No package or tool added; dotnet-trace 10.0.750501 and TraceEvent 4.0.2 pins unchanged | closed |
| T-01-32 | Repudiation | SPIKE-REPORT.md / ADR 0001 provenance claims | medium | mitigate | Every SHA, SDK version and stall figure is copied from results.json, BASELINE.md or HANDOFF-MACHINE-MOVE.md; grep gates check the corrected values; the false sentence is gated to absent | closed |
| T-01-SC (01-13) | Tampering | packages and tools | low | accept | Documentation only; nothing is installed or downloaded | closed — accepted risk |
| T-01-33 | Tampering | `Icu.Breaks` reading unpinned, GC-relocatable memory (corrupted SPIKE-05 evidence or an access violation) | medium | mitigate | Iterator lifetime moved inside `fixed`; evidence regenerated and diffed against the committed files; structural grep gates on the pinned block | closed |
| T-01-SC (01-14) | Tampering | NuGet HarfBuzzSharp 15.0.0.1, Uno.icu-win 77.4.1 | low | mitigate | No package added or bumped; existing pins unchanged | closed |
| T-01-34 | Denial of Service | Gallery ILLink pass (hours of CPU, tens of GB) | medium | mitigate | run.ps1 caps: 90 min unmitigated, 60 min per rung, 32 GB working set; one publish at a time; no rung re-run after its cap; escalation instead of retry | closed |
| T-01-35 | Information Disclosure | committed traces and failure records | low | mitigate | Scan speedscope JSON and results.json for `C:\Users\` before commit; run.ps1 redacts USERPROFILE in ILLink command lines and samples (01-12); diagnostic `.nettrace` files stay in gitignored baseline/.work | closed |
| T-01-36 | Repudiation | adopted mitigation or machine change hidden behind the numbers | medium | mitigate | extra_publish_args, publish_command, illink_version, cpu, os, ram_gb recorded per cell; BASELINE.md attempts table, deviation paragraph and per-machine provenance; D-09 owner sign-off item names both | closed |
| T-01-37 | Tampering | cloned Gallery sources at e724bfda | low | accept | First-party unoplatform repo pinned by SHA, cloned into gitignored baseline/.work; same exposure as the 01-10 measurement | closed — accepted risk |
| T-01-SC (01-15) | Tampering | NuGet Microsoft.NET.ILLink.Tasks 11.0.1 / 10.0.11 | low | mitigate | First-party Microsoft packages, exact versions, already present in the local NuGet cache; version confirmed from the running ILLink path | closed |

*Status: open · closed · open — below high threshold (non-blocking)*
*Severity: critical > high > medium > low — only open threats at or above workflow.security_block_on count toward threats_open*
*Disposition: mitigate (implementation required) · accept (documented risk) · transfer (third-party)*

---

## Accepted Risks Log

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| AR-01 | T-01-12 | SendInput automation is a local interactive spike only, bounded to the spike window rect and fixed duration; never run in CI | plan 01-05 disposition: accept | 2026-12-14 |
| AR-02 | T-01-23 | First-party unoplatform Chefs/Gallery repos pinned by SHA and cloned into gitignored `baseline/.work/` | plan 01-10 disposition: accept | 2026-12-14 |
| AR-03 | T-01-SC (01-03) | No new registry crates beyond those already audited in prior plans; path dependency only | plan 01-03 disposition: accept | 2026-12-14 |
| AR-04 | T-01-SC (01-13) | Documentation only; nothing is installed or downloaded | plan 01-13 disposition: accept | 2026-12-15 |
| AR-05 | T-01-37 | First-party unoplatform repo pinned by SHA, cloned into gitignored baseline/.work; same exposure as the 01-10 measurement | plan 01-15 disposition: accept | 2026-12-15 |

*Accepted risks do not resurface in future audit runs.*

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-15 | 38 | 38 | 0 | claude-code (execute-phase verify:post, ASVS L1) |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-15

## Security Audit 2026-12-16

| Metric | Count |
|---|---|
| Threats found | 52 |
| Closed | 52 |
| Open | 0 |

---
phase: "10"
slug: "webassembly-host"
status: verified
# threats_open = count of OPEN threats at or above workflow.security_block_on severity (the blocking gate)
threats_open: 0
asvs_level: 1
created: "2026-12-25"
---

# Phase 10 — Security

> Threat register, accepted risks and audit trail for the WebAssembly host.

Line numbers are those of `8827d295`. The register covers the 13 phase plans and the three quick tasks that fixed review and audit findings.

---

## Trust Boundaries

| Boundary | Description | Data Crossing |
|----------|-------------|---------------|
| Web page to the wasm module | DOM events, composition and clipboard through `input.js` | Key, pointer, IME and clipboard data |
| Package files to the host | Fonts, images and scripts named in the manifest | Package bytes |
| Browser graphics to the host | Canvas sizes, WebGL context loss | Sizes, context generations |
| Test runner to local HTTP and CDP | Loopback server and browser control | Requests from local processes |
| Third-party downloads to the build | SkiaSharp archive, workload packs, Playwright, Chefs and Gallery sources | Code and binaries that run at build time |
| CI job to CI job, and CI to the repository | References, measurements and evidence | Artifacts checked by digest and entry name |

---

## Threat Register

### Phase plans

| Threat ID | Category | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|
| T-10-01 | T | pack and Skia archive | high | mitigate | `build.ps1` 133-136, 227-232, 246-247, 260-261, 268-283 | closed |
| T-10-02 | E | CDP and static server | high | mitigate | `test.mjs` 214-237, 325-330, controls 498-501; `playwright.mjs` 69-82 | closed |
| T-10-03 | D | host memory | high | mitigate | `uno-host-wasm/src/lib.rs` 46-48, 101-117; `skia_image_decoder.rs` 40-49; `adapter_smoke.rs` 157-174 | closed |
| T-10-SC | Tampering | Supply chain | high | mitigate | `build.ps1` 29-37, 219-264, 527; `ci.yml` 381-401, 430-443; `playwright.mjs` 246-248. `Cargo.lock` gained only `uno-host-wasm`. Plan 10-13 added the `wasm-tools-net10` workload without a recorded approval; the owner approved it on 2026-12-25 (TOOLCHAIN.md) | closed |
| T-10-04 | D | canvas allocation | high | mitigate | `uno-host-wasm/src/lib.rs` 101-117, 239, 371; `surface.mjs` 270-285 | closed |
| T-10-05 | T | lost GPU handles | high | mitigate | `skia_gl_target.rs` 153-166, 221, 277, 287-295; `surface.mjs` 363-367 | closed |
| T-10-07 | D | wake and timer queue | high | mitigate | `pump.js` 47-61, 91-105, 129-138, 154-164; `pump.mjs` 256, 269, 513, 533 | closed |
| T-10-08 | T | time conversion | medium | mitigate | `uno-host-wasm/src/lib.rs` 80-87, 301-305; `pump.js` 38-45 | closed |
| T-10-10 | T | JS input and FFI | high | mitigate | `uno-host-wasm/src/input.rs` 111-113, 148-259, 471-496, 700-732; `input.js` 142-151 | closed |
| T-10-11 | I | composition and clipboard | high | mitigate | `input.js` 183-238; `input.rs` 691-694, 747-775; `input-fonts.mjs` 393-403 | closed |
| T-10-12 | E | package lookup | high | mitigate | `uno-host-wasm/src/assets.rs` 238-249, 268-278, 307-318 | closed |
| T-10-13 | T | reference transfer | high | mitigate | `catalog.mjs` 353-454, 501-533, 733-750; `ci.yml` 406-425 | closed |
| T-10-14 | E | capture hooks | high | mitigate | `build.ps1` 314-321, 740, 761; `browser.rs` 73-88; `capture.rs` 103-105 | closed |
| T-10-15 | S | browser reports | medium | mitigate | `catalog.mjs` 1060-1112, 1146-1171; `playwright.mjs` 170-180, 212-216 | closed |
| T-10-16 | E | upstream publish | high | mitigate | Pins, credential-free checkout and tree kill in `publish-baseline.ps1`. The audit found that a local build passed on the caller's environment; `1961bfb7` makes the script refuse to run outside GitHub Actions (T-eeu-01) | closed |
| T-10-17 | T | measurement attribution | high | mitigate | `measure.mjs` 92-145, 895-899, 932-1013, controls 193-220, 1122-1165 | closed |
| T-10-19 | T | native link provenance | high | mitigate | `check-dotnet.ps1` 181-208, 258-281, 332-456, 539-559; `build.ps1` 474-519 | closed |
| T-10-20 | E | callback lifetime | high | mitigate | `tools/wasm/dotnet/Program.cs` 17-25, 37-48, 122-124, 145-155, 172-177 | closed |
| T-10-22 | E | Native dispatch | high | mitigate | `skia_handles.rs` 247-280, 1348; `uno-skia-sys/src/lib.rs` 33-36 | closed |
| T-10-23 | T | Capture evidence | medium | mitigate | `uno-gfx-skia/src/lib.rs` 89-110, 171-227 | closed |
| T-10-24 | Tampering | build.ps1 Invoke-Pins drift control | medium | mitigate | `build.ps1` 169-184 | closed |
| T-10-25 | Elevation of privilege | ci.yml edits | medium | mitigate | `09794d1a`; action SHAs unchanged | closed |
| T-10-26 | Repudiation | pushes to the public repo | medium | mitigate | Three pushes to `main`: two in the 10-09 scope, and `68b5e1a3` on 2026-12-22 15:34 UTC after the owner's instruction "push everything we have so far" (15:32 UTC). 10-11-SUMMARY does not mention that push; it is recorded here | closed |
| T-10-29 | Repudiation | pushes and run evidence | medium | mitigate | GitHub activity matches the summaries; no force-push | closed |
| T-10-30 | Information disclosure | CI logs and artifacts | low | accept | Accepted risk R-10-1 | closed |
| T-10-27 | Tampering | goldens and policies during CI triage | high | mitigate | Policies, `tests/golden` and `tests/golden-browser` unchanged since `f35fe550` | closed |
| T-10-28 | Tampering | Windows reference transfer | high | mitigate | `ci.yml` 406-425 | closed |
| T-10-31 | Tampering | self-fulfilling references (regenerate to pass) | high | mitigate | `ci.yml` 462, 468-490, 507; `catalog.mjs` 949; owner approval in 10-12-SUMMARY | closed |
| T-10-32 | Tampering | artifact extraction (zip slip, foreign files) | high | mitigate | `browser-refs.mjs` 140-185. The check before extraction was a manual step; the audit repeated it on the live artifact (digest matches, 392 entries, none refused) | closed |
| T-10-33 | Spoofing | Windows set on a Linux runner | medium | mitigate | `browser-refs.mjs` 18-25; `catalog.mjs` 577-590 | closed |
| T-10-34 | Tampering | IL-strip probe contaminating measurements | medium | mitigate | `ci.yml` 662-679; `measure.mjs` 610-613, 860-880 | closed |
| T-10-35 | Repudiation | 7-day artifact retention | low | mitigate | 10-13-SUMMARY; `tracking/deviations/10-06-upstream-wasm-il-strip.md` | closed |
| T-10-36 | Tampering | goldens and policies during final triage | high | mitigate | As T-10-27 | closed |

T-10-06, 09, 18 and 21 were never assigned. T-10-SC appears in all 13 plans.

### Quick tasks 261224-q85, 261224-q86 and 261225-eeu

| Threat ID | Category | Component | Severity | Disposition | Evidence | Status |
|---|---|---|---|---|---|---|
| T-q85-01 | T | `clipboardKey` (CR-01) | high | mitigate | `input.js` 206-212; `input-fonts.mjs` 625-634 | closed |
| T-q85-02 | D | frame-request flag (WR-01) | high | mitigate | `composition_target.rs` 201; `uno-host-wasm/src/lib.rs` 571-577, 1383-1454 | closed |
| T-q85-03 | D | `BrowserHost::resize` (WR-02) | medium | mitigate | `uno-host-wasm/src/lib.rs` 370-386, 1515-1527 | closed |
| T-q85-04 | I | hidden textarea (IN-03) | medium | mitigate | `input.js` 183-202 | closed |
| T-q85-05 | I | failed-start message (IN-02) | low | mitigate | `index.html` 104-109 | closed |
| T-q85-06 | S | synthetic key and input events (WR-05) | low | accept | Accepted risk R-10-2 | closed |
| T-q85-SC | T | package installs | low | accept | Accepted risk R-10-3 | closed |
| T-q86-01 | T | artifact fetch in ci.yml | high | mitigate | `ci.yml` 230-235, 406-425, 542-561, 638-657; `catalog.mjs` 364-373 | closed |
| T-q86-02 | T | `Get-SourceDigest`, `Invoke-Package`, `packageFor` | high | mitigate | `build.ps1` 670-687, 733-735, 791; `test.mjs` 161-184, 616-623 | closed |
| T-q86-03 | I | `serve` without the name pattern | medium | mitigate | `test.mjs` 196-239, 498-501; `measure.mjs` 221-240 | closed |
| T-q86-04 | D | timeouts and leftover processes | medium | mitigate | `build.ps1` 23-67; `test.mjs` 269-308, 644-655; a limit on every CI job | closed |
| T-q86-05 | R | engine and measurement reports | medium | mitigate | `playwright.mjs` 212-216; `measure.mjs` 451-454, 1010-1013, 1178-1190 | closed |
| T-q86-06 | T | Playwright browser archives | low | accept | Accepted risk R-10-4 | closed |
| T-q86-SC | T | package installs | low | accept | Accepted risk R-10-3 | closed |
| T-eeu-01 | I | `publish-baseline.ps1` on a developer machine | high | mitigate | `publish-baseline.ps1` 39-42; `provenance.publisher_outside_ci_refused`, which failed before the check existed | closed |
| T-eeu-02 | T | earlier publish and raw samples on a local `--case upstream` | low | mitigate | `measure.mjs` `caseUpstream`; checked with seeded files | closed |
| T-eeu-03 | S | `GITHUB_ACTIONS=true` set by hand on a developer machine | low | accept | Accepted risk R-10-5 | closed |
| T-eeu-04 | D | the new control does not run in CI, so a later edit could remove the check unnoticed | low | accept | Accepted risk R-10-6 | closed |
| T-eeu-SC | T | package installs | low | accept | Accepted risk R-10-3 | closed |

---

## Accepted Risks Log

Each was a planned `accept`. The owner sees them in the pull request that closes the phase.

| Risk ID | Threat Ref | Rationale | Accepted By | Date |
|---------|------------|-----------|-------------|------|
| R-10-1 | T-10-30 | CI jobs use read-only tokens; artifacts hold renders and logs, no secrets | Plan 10-10 | 2026-12-22 |
| R-10-2 | T-q85-06 | A script that can send synthetic input already runs in the page | Plan 261224-q85 | 2026-12-24 |
| R-10-3 | T-q85-SC, T-q86-SC, T-eeu-SC | These tasks add no package | Their plans | 2026-12-25 |
| R-10-4 | T-q86-06 | The Firefox and WebKit archives are not hashed; the lockfile fixes the revision, and the job has no secrets (TOOLCHAIN.md) | Plan 261224-q86 | 2026-12-24 |
| R-10-5 | T-eeu-03 | `GITHUB_ACTIONS` can be set by hand; the check stops accidents, not intent | Plan 261225-eeu | 2026-12-25 |
| R-10-6 | T-eeu-04 | No CI job runs the control for the CI-only check | Plan 261225-eeu | 2026-12-25 |

## Noted outside the register

- `baseline/run.ps1` (Phase 1, run by hand on Windows) also clones and publishes Chefs and Gallery with the caller's environment. Open for the owner's decision.
- `spikes/s02-dotnet-wasm/serve.mjs` binds to loopback but has no Host check, starts Chrome with `--remote-allow-origins=*` and leaves its profile in the temporary folder.
- Admins can merge without the code-owner review and without the browser, size and Mono jobs, which are not required checks.

---

## Security Audit Trail

| Audit Date | Threats Total | Closed | Open | Run By |
|------------|---------------|--------|------|--------|
| 2026-12-25 | 47 | 40 | 7 (1 at or above high: T-10-16) | gsd-security-auditor on `8827d295` |
| 2026-12-25 | 52 | 52 | 0 | Orchestrator, after `1961bfb7`, the owner's workload approval and this log |

---

## Sign-Off

- [x] All threats have a disposition (mitigate / accept / transfer)
- [x] Accepted risks documented in Accepted Risks Log
- [x] `threats_open: 0` confirmed
- [x] `status: verified` set in frontmatter

**Approval:** verified 2026-12-25

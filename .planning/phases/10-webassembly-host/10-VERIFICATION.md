---
phase: 10-webassembly-host
verified: 2026-12-22T01:45:00Z
revision: 1dcfd06f2f860efe3b85c4526588e82ab808c24a
source_revision: 1dcfd06f2f860efe3b85c4526588e82ab808c24a
status: gaps_found
score: 2/4 roadmap success criteria verified
covered_files: [".github/workflows/ci.yml",".github/workflows/wasm-dotnet.yml",".planning/phases/10-webassembly-host/10-01-PLAN.md",".planning/phases/10-webassembly-host/10-01-SUMMARY.md",".planning/phases/10-webassembly-host/10-02-PLAN.md",".planning/phases/10-webassembly-host/10-02-SUMMARY.md",".planning/phases/10-webassembly-host/10-03-PLAN.md",".planning/phases/10-webassembly-host/10-03-SUMMARY.md",".planning/phases/10-webassembly-host/10-04-PLAN.md",".planning/phases/10-webassembly-host/10-04-SUMMARY.md",".planning/phases/10-webassembly-host/10-05-PLAN.md",".planning/phases/10-webassembly-host/10-05-SUMMARY.md",".planning/phases/10-webassembly-host/10-06-PLAN.md",".planning/phases/10-webassembly-host/10-06-SUMMARY.md",".planning/phases/10-webassembly-host/10-07-PLAN.md",".planning/phases/10-webassembly-host/10-07-SUMMARY.md",".planning/phases/10-webassembly-host/10-08-PLAN.md",".planning/phases/10-webassembly-host/10-08-SUMMARY.md","Cargo.lock","TOOLCHAIN.md","apps/catalog/Cargo.toml","apps/catalog/src/browser.rs","apps/catalog/src/capture.rs","apps/catalog/src/main.rs","apps/catalog/src/settings.rs","apps/catalog/tests/browser_metrics.rs","apps/catalog/tests/goldens_catalog.rs","apps/catalog/web/index.html","apps/catalog/web/input.js","apps/catalog/web/pump.js","apps/catalog/web/surface.js","crates/uno-gfx-skia/Cargo.toml","crates/uno-gfx-skia/src/lib.rs","crates/uno-gfx-skia/src/skia_drawing_session.rs","crates/uno-gfx-skia/src/skia_font.rs","crates/uno-gfx-skia/src/skia_font_provider.rs","crates/uno-gfx-skia/src/skia_gl_target.rs","crates/uno-gfx-skia/src/skia_handles.rs","crates/uno-host-wasm/Cargo.toml","crates/uno-host-wasm/src/assets.rs","crates/uno-host-wasm/src/bin/adapter_smoke.rs","crates/uno-host-wasm/src/corpus.rs","crates/uno-host-wasm/src/input.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-wasm/tests/editing.rs","crates/uno-host-wasm/tests/input.rs","crates/uno-host-win32/src/host.rs","crates/uno-styling/src/framework_theming.rs","docs/adr/0002-wasm-scope.md","image-diff-policy-browser.toml","tests/golden-browser/manifest.json","tools/wasm/build.ps1","tools/wasm/check-dotnet.ps1","tools/wasm/dotnet/Host.csproj","tools/wasm/dotnet/Program.cs","tools/wasm/dotnet/wwwroot/index.html","tools/wasm/dotnet/wwwroot/main.js","tools/wasm/package-lock.json","tools/wasm/package.json","tools/wasm/playwright.mjs","tools/wasm/publish-baseline.ps1","tools/wasm/scenarios/browser-refs.mjs","tools/wasm/scenarios/catalog.mjs","tools/wasm/scenarios/input-fonts.mjs","tools/wasm/scenarios/measure.mjs","tools/wasm/scenarios/pump.mjs","tools/wasm/scenarios/surface.mjs","tools/wasm/test.mjs","tracking/deviations/10-06-upstream-wasm-il-strip.md"]
covered_digest: "v4:sha256:9711d1d26e0b234abd4f4aafa18a60dc2979c74231d1a69486bafc92868f7453"
behavior_unverified: 0
overrides_applied: 0
owner_decisions_accepted:
  - "SC3 option 1 (2026-12-21): measured browser reference set per backend under the unchanged strict policies; browser-vs-Windows kept as a bounded text-residual check."
  - "10-06 option 2 (2026-12-21): WasmStripILAfterAOT=false for the upstream Chefs/Gallery measurement publishes only (tracking/deviations/10-06-upstream-wasm-il-strip.md)."
gaps:
  - truth: "SC3 / TOOL-03 CI leg: the Ubuntu wasm-browser job transfers same-run Windows references, runs the catalog on Chromium, Firefox and WebKit, and rejects invalid evidence, missing coverage and deliberate pixel corruption (10-05 must-have 3; ADR 0002 engine requirement)"
    status: failed
    reason: "ci.yml has been an invalid workflow since 5c0cacd1 (10-05-3). GitHub creates zero jobs for it: runs 50896326772 (26f8a187) and 50945347713 (1dcfd06f) both end 'failure' with 0 jobs and 'This run likely failed because of a workflow file issue'. The wasm-browser job has never executed. Most likely cause: line 329 sets job-level env UNO_PLAYWRIGHT_DIR to ${{ runner.temp }}, and the runner context is not available in jobs.<id>.env. Steps that use runner.temp at step level (lines 342 and 528) are valid. Even with the YAML fixed, the job's first gate (build.ps1 -Mode Pins) fails on a clean Ubuntu runner (see the SC4 gap)."
    artifacts:
      - path: ".github/workflows/ci.yml"
        issue: "Line 329: `UNO_PLAYWRIGHT_DIR: ${{ runner.temp }}/playwright` at job level. The whole workflow is rejected, so the pre-existing size, miri, capi and image-diff jobs have not run since 40ff9c88 either."
      - path: "tools/wasm/build.ps1"
        issue: "The Pins negative control (lines 164-173) fails on Linux. The wasm-browser 'Pins' step would hit it."
    missing:
      - "Make ci.yml valid: move UNO_PLAYWRIGHT_DIR to step env or derive it from $RUNNER_TEMP inside the step. Lint with actionlint before pushing."
      - "A green wasm-browser run on main at the phase revision with the Chromium, Firefox and WebKit engine reports, the same-run transfer, the XOR/missing-engine negative controls, and the measured browser references reproduced on Ubuntu Chrome. 10-05-SUMMARY marks the references as machine-specific and unmeasured off the authoring machine."
  - truth: "SC4: transfer size, instantiate time and time to first frame are recorded in CI next to the Phase 1 baseline, and the core staticlib keeps linking against the .NET WASM runtime in CI"
    status: failed
    reason: "Both halves are claimed for CI, and neither has passed there. (a) wasm-measure and wasm-upstream live in the invalid ci.yml and have never run. The 10-06 numbers exist only in the local target/ tree and in 10-06-SUMMARY. Nothing is committed under baseline/ and no CI artifact exists. (b) wasm-dotnet ran and FAILED on both pushes, 50896329436 (26f8a187) and 50945350199 (1dcfd06f), in both jobs (production and s02), at build.ps1 -Mode Pins with PINS_CONTROL_FAILED: 'pack 11.0.1 was not rejected for PACK_VERSION_MISMATCH alone'. The CI pins.log reads: reasons=[PACK_VERSION_MISMATCH: 11.0.1 != 11.0.0; PACK_MISSING: .../packs/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64/11.0.1]. Test-PinMetadata (build.ps1:129) adds PACK_MISSING when the 11.0.1 directory does not exist. That directory is absent on a clean runner, but this dev machine has both 11.0.0 and 11.0.1 under C:/Program Files/dotnet/packs/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64, so the control passed only locally. The 10-07 Mono relink contract therefore passed locally but has never reached the relink step in CI, and the SPIKE-02 job that passed in Phase 1 (run 49535141925) is now red."
    artifacts:
      - path: "tools/wasm/build.ps1"
        issue: "The Invoke-Pins drift control (lines 164-173) depends on whether the machine has the 11.0.1 pack installed. It must be self-contained, like check-dotnet.ps1's offline pins tree."
      - path: ".github/workflows/ci.yml"
        issue: "The wasm-measure and wasm-upstream jobs never ran (the workflow is invalid)."
      - path: ".github/workflows/wasm-dotnet.yml"
        issue: "production and s02 are both red at 1dcfd06f."
    missing:
      - "Fix the Pins control so it rejects 11.0.1 for PACK_VERSION_MISMATCH with or without the 11.0.1 directory present. Options: build a throwaway pack tree, or ignore PACK_MISSING/DIR/DRIVER reasons that follow from the version substitution. Keep the 'no revision reason fires' assertion."
      - "Green wasm-dotnet production and s02 runs at the phase revision (the 10-07 sign-off asks for both run IDs and same-revision logs)."
      - "Green wasm-measure and wasm-upstream runs with retained artifacts (catalog series, upstream records with the option-2 override, baseline report beside the Phase 1 evidence). This also confirms the Linux IL-strip behaviour that 10-06 left open."
human_verification:
  - test: "Physical-GPU WebGL2: open the Release catalog with ?backend=webgl on real GPU hardware. Animate, hide and restore the tab, force a context loss (WEBGL_lose_context) and restore, resize, navigate."
    expected: "Backend recorded before and after. Selection, focus and frame delivery survive. Raster presents during the loss, and WebGL resumes on the same root."
    why_human: "Every automated WebGL run used WARP (software). 10-02 and 10-VALIDATION manual row 2 leave this open."
  - test: "Physical IME and OS clipboard: in a real browser, compose CJK text in the catalog TextBox at 100% and 200% scale (commit, cancel, blur), then allow and deny clipboard permission prompts with dummy text."
    expected: "One commit or cancel per composition. Blur closes the composition once. Denial preserves state. Note where the candidate window appears."
    why_human: "Headless Chrome uses CDP IME and an in-process clipboard. 10-04 and 10-05 record that the Fluent TextBox can report the fallback caret rect (0,0,1,1), so candidates may open at the window origin."
  - test: "F3 re-check: resize the browser window, move it across monitors with different DPR, and zoom."
    expected: "The catalog fills the viewport and re-rasterizes at the new DPR."
    why_human: "Fixed at 93665b7a with the automated chain green, but the owner has not re-checked it (10-05-SUMMARY 'Remaining for the owner's re-check')."
---

# Phase 10 verification report

**Gaps found · 2/4 roadmap criteria verified** at `1dcfd06f`, from a fresh worktree on branch `verify/phase10`. Everything Phase 10 built works locally in Chromium on Windows. The browser host, surface, pump, input, fonts, catalog parity, measurements and Mono relink all have passing local evidence. Two criteria depend on CI, and none of Phase 10's CI evidence exists:

- **`ci.yml` is invalid** and GitHub creates no jobs for it. This has been true since the 10-05 browser job was added.
- **`wasm-dotnet` fails** on both of its jobs, on both pushes. A Pins negative control assumes that the developer machine's extra 11.0.1 pack is present.

The two owner decisions (SC3 option 1, 10-06 option 2) are accepted as given and are not counted as gaps.

## Goal achievement

| Roadmap criterion | Verdict | Evidence |
| --- | --- | --- |
| SC1 · Rust-owned `wasm32-unknown-emscripten` module, single thread, no COOP/COEP, one Skia, WebGL with software fallback at rAF cadence, recovers from backgrounding and GPU loss | **VERIFIED** (Chromium, WARP). Human item for physical GPU. | One static Skia selected on Emscripten (`uno-gfx-skia` `SkiaDispatch` adapter, 10-08 and 10-01; `cargo xtask skia-gate` clean). `build.ps1:471` rejects `-pthread`, `USE_PTHREADS`, `SHARED_MEMORY` and `WASM_WORKERS` link inputs. `test.mjs:389-439` asserts `crossOriginIsolated === false` and a non-shared heap. `surface.js` is the single `requestAnimationFrame` owner (line 83), handles `webglcontextlost` and `webglcontextrestored` (lines 152-181), and presents raster from the same root on loss. Raster is the default backend and WebGL2 is opt-in with `?backend=webgl`. Locally: surface 168, pump 70 (real second-tab `visibilitychange`) and live catalog 334 (selection and focus kept after a hidden tab and a context loss). |
| SC2 · Pointer, keyboard, clipboard and IME through a hidden input; bundled font metrics within tolerance of Desktop | **VERIFIED** (CDP input). Human items for physical IME and OS clipboard. | `input.js` hidden textarea with `compositionstart/update/end` and the trusted clipboard bridge. `uno-host-wasm/src/input.rs` validated routing into `set_ime_state`. `assets.rs` uses `FontSource::committed` with a SHA-256 check before first layout. `input-fonts` passed 268 assertions on raster and WebGL2 at DPR 1 and 2, with exact Desktop shaping, layout and baselines (stricter than "within tolerance"). Open: Ubuntu metrics export not run, and a possible fallback IME caret rect (see Human verification). |
| SC3 · Browser golden images match Desktop within tolerance; catalog ran on Desktop then WASM (TOOL-03) | **FAILED** (partial). Local parity met; the CI leg is broken. | Locally, under owner option 1: pairs 562 (65/65 raster and 195/195 WebGL2 browser-reference pairs at 0 differing px; 260/260 bounded browser-vs-Windows pairs); `image-diff --all` 84/84. The 10-05 must-have "CI rejects invalid evidence, missing coverage and deliberate pixel corruption" and the ADR 0002 Firefox/WebKit requirement depend on `wasm-browser`, and that job has never run because the workflow is invalid. See gap 1. |
| SC4 · Transfer, instantiate and TTFF recorded **in CI** next to the Phase 1 baseline; staticlib keeps linking against the .NET WASM runtime **in CI** | **FAILED** | Locally: catalog 27,240,296 B on the wire, TTFF 2,226 ms (raster) and 2,318 ms (WebGL2), instantiate 3 ms. Chefs and Gallery measured under option 2. Mono relink contract passes. In CI: `wasm-measure` and `wasm-upstream` have never run, and `wasm-dotnet` production and s02 fail at Pins on both pushes. See gap 2. |

**Requirements.** APP-06 is marked Complete in REQUIREMENTS.md. Its CI legs (Mono relink, measurement) are part of SC4, which failed, so APP-06 is **BLOCKED** until gap 2 closes. TOOL-03 is still Pending: the Desktop leg passed (Phase 8) and the local browser leg passed, but the CI and multi-engine leg is not demonstrated. No orphaned requirements.

## CI status at `1dcfd06f` (checked with `gh run list` and `gh run view`, read-only)

| Workflow / job | Run | Result | Failing step / reason |
| --- | --- | --- | --- |
| `ci.yml` (all jobs: size, miri, capi, image-diff, **wasm-browser**, **wasm-measure**, **wasm-upstream**) | 50945347713 | **Failed, 0 jobs created** | "This run likely failed because of a workflow file issue". Same at 26f8a187 (50896326772). Likely cause: job-level `${{ runner.temp }}` at `ci.yml:329`, added in 5c0cacd1. |
| `wasm-dotnet` / production | 50945350199 | **Failed** | "Production Mono relink…": `PINS_FAILED` from `PINS_CONTROL_FAILED`. Offline PinsEvidence passed first (`PINS_EVIDENCE_OK assertions=5`), so the failing control is build.ps1's own. |
| `wasm-dotnet` / s02 | 50945350199 | **Failed** | Same Pins control. The SPIKE-02 job was green in Phase 1 (49535141925). |
| Previous `wasm-dotnet` (26f8a187) | 50896329436 | **Failed** | Identical cause. Artifact `check.log`: `PINS_CONTROL pack=11.0.1 rejected=True reasons=[PACK_VERSION_MISMATCH…; PACK_MISSING: …/11.0.1]`. |
| Last `ci.yml` run that executed (40ff9c88, before the 10-05 browser job) | 50834797827 | Failed (not caused by Phase 10) | size (windows): `OVER BUDGET by 2490880 bytes`. size (ubuntu): clippy dead-code in `hello` bin. capi (both OS): C harness link. The same failures were already present at 612b1c69, before Phase 10. |

**Not run in CI at all:** Chromium on Ubuntu, Playwright Firefox and WebKit engine reports, the same-run Windows to Ubuntu reference transfer, the Linux `.sh` launcher and Chrome discovery, Linux catalog measurements, the upstream publishes on linux-x64, and the Mono relink past Pins.

## Artifacts and wiring

`gsd-tools verify.artifacts` and `verify.key-links` passed on all 8 plans except two pattern misses. Both come from the 10-05 refactor, which moved the browser entry into `apps/catalog/src/browser.rs` and the wake plumbing into `uno-host-wasm`. I traced both by hand and both are wired:

- 10-01 link `main.rs → uno-host-wasm`: `main.rs:202-211` has `mod browser; fn main() { browser::main() }` on Emscripten, and `browser.rs` references `uno_host_wasm` 5 times.
- 10-03 artifact `main.rs contains wake`: `uno-host-wasm/src/lib.rs` `signal_wake` (line 61), `delay_ms` (91), `uno_drain` (850), consumed by `pump.js`, which uses `MessageChannel` plus one replaceable `setTimeout`.

## Spot checks run by the verifier

| Check | Command | Result |
| --- | --- | --- |
| Browser report verifier controls | `node tools/wasm/test.mjs catalog --case reports --timeout-ms 30000` | `CATALOG_OK assertions=7` |
| Transfer validator controls | `node tools/wasm/test.mjs catalog --case artifacts --timeout-ms 30000` | `CATALOG_OK assertions=24` |
| Measurement sample, provenance and completeness controls | `node tools/wasm/test.mjs measure --case samples\|provenance\|completeness` | `MEASURE_OK` 13 / 11 / 11 |
| CI Pins failure reproduced from artifacts | `gh run download` of the s02 and production artifacts | Confirmed `PACK_MISSING` for 11.0.1 on the runner. Locally both `11.0.0` and `11.0.1` exist under `C:/Program Files/dotnet/packs/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64`, which masks the bug. |
| Debt markers in Phase 10 files | grep `TBD\|FIXME\|XXX\|todo!\|unimplemented!\|TODO\|HACK` | None |

The workspace gate (4773 passed / 0 failed / 1 ignored) and `image-diff --all` 84/84 were reported by the orchestrator at this revision. I did not rerun them.

## Human verification required (after the gaps close)

1. **Physical-GPU WebGL2.** Exercise loss and restore, tab hide and show, resize and navigation on real hardware, and record the backend. All WebGL evidence so far is WARP.
2. **Physical IME and OS clipboard.** Composition commit, cancel and blur at 100% and 200%. Allow and deny clipboard prompts. Note where the candidate window opens: the summaries report the Fluent TextBox caret rect can fall back to (0,0,1,1).
3. **F3 re-check.** Responsive window resize, DPR change across monitors, and zoom.

## Gaps summary (grouped for gap-closure planning)

Both gaps come from the same root: Phase 10's CI was written but never run before the phase was submitted, so two Linux-only defects went unnoticed.

- **GC-1 · Fix the CI plumbing** (small, one plan):
  - `ci.yml:329`: move the `runner.temp` use out of job-level env, then lint with actionlint.
  - `build.ps1` Invoke-Pins: make the 11.0.1 drift control independent of installed packs.
  - Push, then confirm that `wasm-dotnet` (production and s02), `wasm-browser`, `wasm-measure` and `wasm-upstream` all run.
- **GC-2 · Get the CI evidence green** (may expose real work):
  - The measured browser references (Windows Chrome 159 with WARP, AMD EPYC) may not reproduce on Ubuntu Chrome, especially WebGL on a different GL stack. If they do not, the documented review path needs a per-runner reference set (10-05-SUMMARY "Findings"). The policy must not be loosened.
  - Firefox and WebKit have never run this package.
  - The IL-strip override behaviour on linux-x64 is unconfirmed.

**Separate from Phase 10:** `ci.yml` has been red on `main` since at least 2026-12-20. Windows is over the size budget by 2,490,880 bytes, the `hello` bin fails clippy dead-code on Ubuntu, and the capi C harness fails to link on both OSes. These predate Phase 10, but they break the roadmap's cross-cutting gate ("size-budget CI … stay green"). They should get their own quick task. After GC-1 they will show up again as red jobs in the same workflow.

---

_Verified: 2026-12-22T01:45:00Z_
_Verifier: Claude (gsd-verifier)_

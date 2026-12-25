---
phase: 10-webassembly-host
plan: 11
subsystem: wasm-ci
tags: [wasm, ci, github-actions, gap-closure, browser-references, playwright]
status: complete
requires: ["10-10"]
provides:
  - "wasm-browser runs end to end on Ubuntu: Pins, same-run Windows reference transfer, Desktop metrics, Chromium CDP link/surface/pump/input-fonts/catalog live/pairs, Firefox and WebKit engine reports, missing-engine control"
  - "REFERENCES_REPRODUCE per backend, measured on two separate Ubuntu runs"
affects: [10-12, 10-13]
tech-stack:
  added: []
  patterns: ["Linux-only engine opt-ins for GPU-less runners (Chrome SwiftShader, Firefox webgl.force-enabled plus MOZ_WEBGL_FORCE_EGL)", "ci case records every engine before failing"]
key-files:
  created: []
  modified:
    - tools/wasm/build.ps1
    - tools/wasm/test.mjs
    - tools/wasm/scenarios/catalog.mjs
    - tools/wasm/playwright.mjs
    - crates/uno-host-wasm/src/lib.rs
    - .github/workflows/ci.yml
decisions:
  - "Ubuntu Chrome WebGL runs on SwiftShader (--use-angle=swiftshader --enable-unsafe-swiftshader, Linux only); the Windows launch flags behind the measured references are unchanged"
  - "The Desktop font metrics export is produced on the Ubuntu runner itself (fetch-skia + cargo test -p catalog --test browser_metrics), not transferred"
  - "Headless Firefox creates WebGL contexts through EGL on Linux (MOZ_WEBGL_FORCE_EGL=1), because its default GLX path needs an X display; no driver package is installed for it"
  - "REFERENCE_DECISION is per-runner-linux (owner, 2026-12-22); 10-12 generates and reviews the set"
metrics:
  completed: 2026-12-22
actuals:
  tokens: 5300   # chars/4 over the plan's 11 fix commits; probe files excluded
  tasks: 2
  commits: 3     # measured over this continuation only; the 10 earlier fix commits are listed under Tasks
plan_head_before: 6537ae988c29a3c9eff805f4c1c5f66e32647f2e
plan_head_after: 1f3a8e205f8536300914ea8bd20d3753454f21dd
---

# Phase 10 Plan 11: GC-2 first contact, the Ubuntu wasm-browser job Summary

The Ubuntu wasm-browser job now runs end to end, and Firefox and WebKit both pass on raster and WebGL. Every Linux defect is fixed at the root. One failure remains, the browser-reference question on WebGL (class b), so the job is still red until 10-12 adds the Linux reference set. Raster reproduces the Windows-measured browser references pixel-exactly on Ubuntu. WebGL (SwiftShader) does not, although it is deterministic across repeats and across runs.

The last Linux defect was Firefox WebGL. Headless Firefox creates its WebGL context through GLX, which needs an X display, and the job runs none. An earlier version of this summary blamed a missing GL driver. That was wrong: Mesa was installed all along.

## Runs

| Run | Ref / head | wasm-browser | First failure (fail-fast until 69033219) |
|-----|------------|--------------|-------------------------------------------|
| [50963944999](https://github.com/kazo0/uno-rust/actions/runs/50963944999) | main 8b93598b (10-10 push) | failure | ci.chromium.link (LINK_FAILED, cargo metadata --offline) |
| [50971026742](https://github.com/kazo0/uno-rust/actions/runs/50971026742) | gc/phase10-ci dbb74067 | failure | surface cadence.webgl@1.backend: raster |
| [50981584528](https://github.com/kazo0/uno-rust/actions/runs/50981584528) | gc/phase10-ci 67beda10 | failure | input-fonts fonts.desktop_export_present |
| [50991310095](https://github.com/kazo0/uno-rust/actions/runs/50991310095) | gc/phase10-ci 7ed7be29 | failure | catalog pairs: `git rev-parse HEAD~1 failed` |
| [51004797425](https://github.com/kazo0/uno-rust/actions/runs/51004797425) | gc/phase10-ci a7504bed | failure | pairs.webgl.windows_bounded_all_pass (engines never ran) |
| [51021118910](https://github.com/kazo0/uno-rust/actions/runs/51021118910) | gc/phase10-ci 69033219 | failure | pairs (b); firefox webgl; webkit INVALID_ENUM; REPORT_UNKNOWN |
| [51040888239](https://github.com/kazo0/uno-rust/actions/runs/51040888239) | gc/phase10-ci b3699b8a | failure | pairs (b); firefox webgl |
| [51059563388](https://github.com/kazo0/uno-rust/actions/runs/51059563388) | gc/phase10-ci 17bf006e | failure | pairs (b); firefox webgl |
| [51076380508](https://github.com/kazo0/uno-rust/actions/runs/51076380508) | gc/phase10-ci 83c0a022 | failure | pairs (b); firefox webgl (the Mesa step installed 0 packages) |
| [51097331528](https://github.com/kazo0/uno-rust/actions/runs/51097331528) | main 68b5e1a3 | failure | pairs (b); firefox webgl |
| [51134767410](https://github.com/kazo0/uno-rust/actions/runs/51134767410) | PR [#1](https://github.com/kazo0/uno-rust/pull/1), aa37bdd7 | failure | pairs (b); firefox webgl |
| [51177222818](https://github.com/kazo0/uno-rust/actions/runs/51177222818) | gc/phase10-ci 8efb1f57 | n/a | temporary ff-probe workflow, not ci.yml (see "Firefox WebGL diagnosis") |
| [51178016883](https://github.com/kazo0/uno-rust/actions/runs/51178016883) | gc/phase10-ci 1f3a8e20 | failure | **latest:** pairs (b) only |

Pushes were made only to `gc/phase10-ci` (fast-forward from 8b93598b to 1f3a8e20), with `gh workflow run ci.yml --ref gc/phase10-ci` dispatches. This plan pushed nothing to `main` and no other branch, and never force-pushed.

Latest run 51178016883, wasm-browser job 158103101926. Every step before the matrix succeeded: Pins, Check the resolved Emscripten pack, Fetch the Windows catalog references (same run), Install and verify Playwright 1.66.1, Browser report verifier controls (offline), Transfer validator controls (offline), Fetch and verify libSkiaSharp (Desktop metrics) and Desktop font metrics export. The Browser matrix step failed for class (b) only. The size, capi, miri and image-diff jobs passed. wasm-measure and wasm-upstream were skipped because they need wasm-browser.

## Classification (every failing assertion seen)

| Run | Assertion | Class | Root cause | Resolution |
|-----|-----------|-------|------------|------------|
| 50963944999 | ci.chromium.link (LINK_FAILED) | (a) | `New-Notices` ran `cargo metadata --locked --offline`; metadata reads every package in the workspace resolve, and a clean runner had fetched only what the wasm build compiled (`crc32fast`) | fixed in dbb74067 (drop `--offline`, keep `--locked`) |
| 50971026742 | surface cadence.webgl@1.backend (raster) | (a) | Chrome 137+ creates no WebGL context without a GPU unless SwiftShader is opted into | fixed in 67beda10 (Linux-only `--use-angle=swiftshader --enable-unsafe-swiftshader`) |
| 50981584528 | input-fonts fonts.desktop_export_present | (a) | nothing in the Ubuntu job wrote `target/wasm/evidence/input-fonts/desktop-metrics.json` | fixed in 7ed7be29 (fetch-skia + `cargo test --locked -p catalog --test browser_metrics` before the matrix) |
| 50991310095 | catalog pairs aborted (`git rev-parse HEAD~1`) | (a) | stale-SHA transfer control needs a parent commit; checkout depth 1 | fixed in a7504bed (`fetch-depth: 2`) |
| 51004797425 | Firefox, WebKit and the missing-engine control never ran | (a) | `caseCi` threw on the first failed Chromium scenario | fixed in 69033219 (record each ci.* check, run every engine and the control, fail at the end) |
| 51021118910 | ci.missing_engine_rejected, final matrix: REPORT_UNKNOWN cdp-catalog-live.report.json | (a) | engine reports were validated in the directory that also holds the cdp-* report copies | fixed in 2c8891a9 (reports/engines/; presence of every engine checked before contents) |
| 51021118910 | webkit.webgl.no_console_errors (INVALID_ENUM, WEBGL_debug_renderer_info not enabled) | (a) | Emscripten lists the extension in GL_EXTENSIONS without enabling it; Skia queries UNMASKED_RENDERER_WEBGL | fixed in 5483dad1 (enable the extension on the context before Ganesh setup) |
| 51021118910 .. 51134767410 | firefox.webgl.backend (actual=raster) | (a) | Headless Firefox on Linux creates WebGL contexts through GLX, and GLX opens an X display. The job has no `DISPLAY`, so Firefox gave up before reaching Mesa: `WebGL creation failed: * tryNativeGL () * Exhausted GL driver options. (FEATURE_FAILURE_WEBGL_EXHAUSTED_DRIVERS)`. `webgl.force-enabled` (b3699b8a) is still needed for the blocklist; the Mesa step (83c0a022) installed nothing | fixed in a23cb2c0 (`MOZ_WEBGL_FORCE_EGL=1` for Firefox on Linux; Mesa step removed) |
| 51004797425 .. 51178016883 | pairs.webgl.windows_bounded_all_pass | (b) | Ubuntu Chrome WebGL (SwiftShader) differs from the Windows Chrome WARP references by 1 to 4 px outside the measured residual on 11 stems | recorded, not patched |
| 51021118910 .. 51134767410 | ci.engine_matrix_complete (REPORT_FAILED firefox/webgl) | (a) | follows from the Firefox row | fixed in a23cb2c0 |

### Firefox WebGL diagnosis

Probe run 51177222818 used the same image (ubuntu-26.04 / 20261214.36.1), the same Playwright install and Firefox 162.0.1. Each row changes one thing from the failing launch.

| Launch | WebGL2 context |
|--------|----------------|
| A: as in the failing job (headless, `webgl.force-enabled`, no `DISPLAY`) | none, the same error as in CI |
| B: A under `xvfb-run`, still headless | created, llvmpipe |
| C: A with `MOZ_WEBGL_FORCE_EGL=1`, still no `DISPLAY` | created, llvmpipe |
| D: C without `webgl.force-enabled` | none, `AllowWebgl2:false restricts context creation on this system` |
| E: headed under `xvfb-run` | created, llvmpipe |
| G: `webgl.forbid-hardware` instead of `webgl.force-enabled` | none, the same `AllowWebgl2:false` |
| X: A with `DISPLAY` pointing at a listener that only counts connections | none; the count went from 2 to 3 during `getContext` |
| WebKit, no `DISPLAY` | created |

- B shows the missing display is the cause, and X shows the `getContext` call itself trying to reach an X server.
- Mesa works on the runner without a display: outside the browsers, an EGL surfaceless context reports `llvmpipe (LLVM 22.1.2, 256 bits)`, `OpenGL ES 3.2 Mesa 26.2.4`.
- Why headless Firefox picks GLX comes from reading the Firefox 162.0.1 source; the result of its own GPU test was not captured at run time. `gfxPlatformGtk` enables EGL only when Firefox's GPU test process reports it, `GLContextProviderLinux::CreateHeadless` otherwise uses GLX, and the GLX path returns without a failure id, hence the empty `tryNativeGL ()`.
- C, the committed fix, keeps the run headless, changes no sandbox or security setting and adds no package. In the probe, B, C and E also drew, lost and restored the context correctly.
- Not collected: `about:support` timed out under Playwright, and the step that listed loaded GL libraries was skipped. The probe run is red because its variants step returned the exit status of a final `grep` that matched nothing, after every variant had reported; that also skipped the library step.

The Mesa install step is gone. `libegl1` and `libegl-mesa0` come with `playwright install --with-deps`, and `libgl1-mesa-dri` was already installed when that step ran.

Per-engine outcome, latest run 51178016883:

| Check | Result |
|-------|--------|
| ci.chromium.link / surface / pump / input-fonts / catalog-live | PASS (LINK_OK 27, SURFACE_OK 168, PUMP_OK 70, INPUT-FONTS_OK 268, CATALOG_OK 334) |
| ci.chromium.catalog-pairs | FAIL, class (b) only: `pairs.webgl.windows_bounded_all_pass` (162/195) is the one failed check of 557 |
| ci.firefox | PASS: raster ok (55 assertions), webgl ok (57), each with its own backend active (`actual_backend` raster and webgl) |
| ci.webkit | PASS: raster ok (55), webgl ok (57) |
| ci.missing_engine_rejected | PASS: `REPORT_ENGINE_MISSING webkit` |
| ci.engine_matrix_complete | PASS: ACCEPTED |

Note (10-REVIEW WR-T8, fixed in quick 261224-q86): hide and return is not covered on Firefox and WebKit. The page never became hidden there, so the `tab.same_page` pass in each backend tested nothing.

Browser versions (engine reports): Chromium `Chrome/159.0.8154.58` (the references were measured on 159.0.8154.108 on Windows), Firefox `firefox 162.0.1` (Playwright 1.66.1, revision 1589), WebKit `webkit 27.2` (revision 2413).

## Reference reproduction (pairs report `wasm/evidence/catalog/reports/cdp-catalog-pairs.report.json`)

| Backend | Renderer on Ubuntu | vs tests/golden-browser (strict policy) | Bounded vs same-run Windows capture | Repeats | Controls |
|---------|--------------------|-------------------------------------------|---------------------------------------|---------|----------|
| raster | wasm Skia raster | 65/65 PASS, **0** stems with any differing pixel (max 0) | 65/65 within residual | n/a | XOR software and browser-raster: exit 1 |
| webgl | `ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)` | 195/195 PASS under the GL policy, but 81/195 have differing pixels (max **84** px, sum 2,988); the Windows run B had max 0 | **162/195**: 11 stems x 3 repeats fail with `NON_TEXT_DIFF` 1 to 4 px outside the measured residual (counts all within the x1.10 growth limit) | `pairs.webgl.repeats_identical` PASS | XOR gl and browser-webgl: exit 1 |

The bounded failures by stem (same in every repeat): commandslayout-light-ts150 (1 px), dropdowns-light-ts100-pointerover (1), flyoutsdialogs-light-ts100-pointerover (1), lists-light-ts150 (1), textinput-dark-ts200 (2), textinput-light-ts150 (3), toggles-dark-ts100 (4), toggles-dark-ts100-checked (4), toggles-light-ts100 (3), toggles-light-ts100-checked (3), toggles-light-ts150 (3).

Cross-run determinism on Ubuntu: runs 51004797425, 51040888239 and 51059563388 give identical results for all 260 pairs (differing counts) and all 260 bounded entries. Run 51178016883 gives the same 162/195 with the same failure detail as run 51134767410. Every transfer and browser-set control in pairs rejected for its own reason (sidecar removed, mask changed, stale SHA, stale Skia, stale policy, digest, residual digest, missing stem, and the four XOR copies).

REFERENCES_REPRODUCE raster=yes (run 51059563388)
REFERENCES_REPRODUCE webgl=no (run 51059563388)

## Policies and goldens

`git diff --quiet f35fe550 -- image-diff-policy-browser.toml image-diff-policy.toml image-diff-policy-gl.toml tests/golden tests/golden-browser` exits 0. No control was skipped, softened or reordered. The ci-case change only stops one failure from hiding the others, and the job still fails.

## Tasks

| Task | Name | Commits | Files |
|------|------|---------|-------|
| 1 (tracer) | Drive wasm-browser end to end; fix Linux defects; classify | dbb74067, 67beda10, 7ed7be29, a7504bed, 69033219, 2c8891a9, 5483dad1, b3699b8a, 17bf006e, 83c0a022, a23cb2c0 (probe added in 8efb1f57, removed in 1f3a8e20) | build.ps1, test.mjs, catalog.mjs, playwright.mjs, uno-host-wasm/src/lib.rs, ci.yml |
| 2 (checkpoint:decision) | Owner decides how SC3's browser references are met on Ubuntu | recorded in this summary: per-runner-linux | |

Tracer gate: Task 1's `<verify>` re-runs locally (offline cases, policy/golden diff, REFERENCES_REPRODUCE lines). The owner decision (Task 2) followed it.

## Deviations from Plan

1. **[Rule 3 - Blocking] Files outside the plan's list.** The fixes touched `tools/wasm/build.ps1` (dbb74067) and `crates/uno-host-wasm/src/lib.rs` (5483dad1) because those are where the root causes were. Neither change affects pixels. The second only enables a debug-info extension that Chrome already honoured, so the Chromium WebGL pairs are unchanged against run 51004797425.
2. **[Rule 2 - Evidence completeness] ci case no longer fail-fast** (69033219). Without it, a Chromium failure hid ci.firefox, ci.webkit and ci.missing_engine_rejected, which the acceptance criteria require.
3. **[Rule 4, then Rule 1] Firefox WebGL.** The plan stopped here for approval of a Mesa package, on the wrong theory that the runner had no GL driver. The owner approved it, and 83c0a022 installed nothing and fixed nothing. Probing found the real cause, and a23cb2c0 fixed it without a package and removed the step.
4. **[Diagnosis] Temporary files.** `.github/workflows/ff-probe.yml` and `tools/wasm/ff-probe.mjs` existed for one run and are not in the final tree.

## Known Stubs

None.

## Reference decision

Chosen option: **per-runner-linux**. Owner's words (relayed by the coordinator, 2026-12-22): "REFERENCE_DECISION per-runner-linux. Write that exact machine line into 10-11-SUMMARY.md. Generating and reviewing the Linux set is 10-12's work, so don't do it here."

Assumption delta: **promote**. The runner profile becomes the reference set's identity, using a platform-keyed directory map in `browser-refs.mjs` (win32 keeps `tests/golden-browser`, linux gets `tests/golden-browser-linux`, and no existing file moves). Rationale: Ubuntu raster already matches the Windows set exactly, but Ubuntu WebGL (SwiftShader) differs from it deterministically. A pixel-exact comparison has to be keyed by the machine that renders, and an ad-hoc second path beside the single REF_DIR constant would not express that. Generation and review are 10-12's work; nothing was generated here.

REFERENCE_DECISION per-runner-linux

The webgl-vs-Windows bounded failures (class b) are expected to stay red until 10-12 adds the Linux set.

## Self-Check (Task 1): PASSED

- FOUND: all 9 task commits on HEAD; `origin/gc/phase10-ci` = 17bf006e
- Task 1 `<verify>`: `CATALOG_OK assertions=7`, `CATALOG_OK assertions=24`, the policy/golden diff exits 0, 2 REFERENCES_REPRODUCE lines

## Self-Check: PASSED

Final check of the whole plan, 2026-12-22.

- Task 1 `<verify>` at 1f3a8e20 exits 0: `CATALOG_OK assertions=7`, `CATALOG_OK assertions=24`, no policy or golden change since f35fe550, 2 REFERENCES_REPRODUCE lines
- All 10 earlier fix commits plus 8efb1f57, a23cb2c0 and 1f3a8e20 are ancestors of HEAD; no `ff-probe` file is tracked
- Run 51178016883 ran at 1f3a8e20. Its log shows PASS for ci.firefox, ci.webkit, ci.engine_matrix_complete, ci.missing_engine_rejected and the five other ci.chromium scenarios. The only FAIL is ci.chromium.catalog-pairs, and its report has one failed check, `pairs.webgl.windows_bounded_all_pass`
- Exactly one REFERENCE_DECISION machine line
- Not proven here: a green wasm-browser job, and wasm-measure and wasm-upstream, which wait for it (10-12)

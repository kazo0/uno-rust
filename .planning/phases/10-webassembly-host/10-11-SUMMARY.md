---
phase: 10-webassembly-host
plan: 11
subsystem: wasm-ci
tags: [wasm, ci, github-actions, gap-closure, browser-references, playwright]
status: checkpoint
requires: ["10-10"]
provides:
  - "wasm-browser runs end to end on Ubuntu: Pins, same-run Windows reference transfer, Desktop metrics, Chromium CDP link/surface/pump/input-fonts/catalog live/pairs, Firefox and WebKit engine reports, missing-engine control"
  - "REFERENCES_REPRODUCE per backend, measured on two separate Ubuntu runs"
affects: [10-12, 10-13]
tech-stack:
  added: []
  patterns: ["Linux-only engine opt-ins for GPU-less runners (Chrome SwiftShader, Firefox webgl.force-enabled)", "ci case records every engine before failing"]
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
  - "Firefox WebGL on the runner needs a native GL driver (Mesa); installing one is a new dependency and goes to the owner"
metrics:
  completed: null
---

# Phase 10 Plan 11: GC-2 first contact, the Ubuntu wasm-browser job (checkpoint record)

The Ubuntu wasm-browser job now runs end to end. Nine Linux defects were fixed at the root. Two failures remain open. The first is the browser-reference question on WebGL (class b). The second is Firefox WebGL, which needs a native GL driver on the runner, a new dependency that needs the owner's approval. Raster reproduces the Windows-measured browser references pixel-exactly on Ubuntu. WebGL (SwiftShader) does not, although it is deterministic across repeats and across runs.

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
| [51059563388](https://github.com/kazo0/uno-rust/actions/runs/51059563388) | gc/phase10-ci 17bf006e | failure | **latest:** pairs (b); firefox webgl (no GL driver) |

Pushes were made only to `gc/phase10-ci` (fast-forward from 8b93598b to 17bf006e), with `gh workflow run ci.yml --ref gc/phase10-ci` dispatches. No push to `main`, no force-push, and no other branch.

Latest run 51059563388, wasm-browser job 157680505792. These steps all succeeded: Pins, Check the resolved Emscripten pack, Fetch the Windows catalog references (same run), Install and verify Playwright 1.66.1, Browser report verifier controls (offline), Transfer validator controls (offline), Fetch and verify libSkiaSharp (Desktop metrics) and Desktop font metrics export. The Browser matrix step failed, for the two open reasons below.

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
| 51021118910 .. 51059563388 | firefox.webgl.backend (actual=raster) | (a), **open** | Firefox: `WebGL creation failed: * tryNativeGL () * Exhausted GL driver options. (FEATURE_FAILURE_WEBGL_EXHAUSTED_DRIVERS)`. There is no native GL driver on the runner. `webgl.force-enabled` (b3699b8a) lifts the blocklist but cannot supply a driver; 17bf006e records the reason | **needs owner approval**: a Mesa software GL package on the runner is a new dependency (see checkpoint) |
| 51004797425, 51040888239, 51059563388 | pairs.webgl.windows_bounded_all_pass | (b) | Ubuntu Chrome WebGL (SwiftShader) differs from the Windows Chrome WARP references by 1 to 4 px outside the measured residual on 11 stems | recorded, not patched |
| 51021118910 .. 51059563388 | ci.engine_matrix_complete (REPORT_FAILED firefox/webgl) | follows from the Firefox row | n/a | n/a |

Per-engine outcome, latest run 51059563388:

| Check | Result |
|-------|--------|
| ci.chromium.link / surface / pump / input-fonts / catalog-live | PASS (LINK_OK 27, SURFACE_OK 168, PUMP_OK 70, INPUT-FONTS_OK 268, CATALOG_OK 334) |
| ci.chromium.catalog-pairs | FAIL, class (b) only: pairs.webgl.windows_bounded_all_pass |
| ci.firefox | FAIL: raster ok (55 assertions); webgl no context (no GL driver) |
| ci.webkit | PASS: raster ok (55), webgl ok (57) |
| ci.missing_engine_rejected | PASS: `REPORT_ENGINE_MISSING webkit` |
| ci.engine_matrix_complete | FAIL: `REPORT_FAILED firefox/webgl` |

Browser versions (engine reports): Chromium `Chrome/159.0.8154.58` (the references were measured on 159.0.8154.108 on Windows), Firefox `firefox 162.0.1` (Playwright 1.66.1, revision 1589), WebKit `webkit 27.2` (revision 2413).

## Reference reproduction (pairs report `wasm/evidence/catalog/reports/cdp-catalog-pairs.report.json`)

| Backend | Renderer on Ubuntu | vs tests/golden-browser (strict policy) | Bounded vs same-run Windows capture | Repeats | Controls |
|---------|--------------------|-------------------------------------------|---------------------------------------|---------|----------|
| raster | wasm Skia raster | 65/65 PASS, **0** stems with any differing pixel (max 0) | 65/65 within residual | n/a | XOR software and browser-raster: exit 1 |
| webgl | `ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)` | 195/195 PASS under the GL policy, but 81/195 have differing pixels (max **84** px, sum 2,988); the Windows run B had max 0 | **162/195**: 11 stems x 3 repeats fail with `NON_TEXT_DIFF` 1 to 4 px outside the measured residual (counts all within the x1.10 growth limit) | `pairs.webgl.repeats_identical` PASS | XOR gl and browser-webgl: exit 1 |

The bounded failures by stem (same in every repeat): commandslayout-light-ts150 (1 px), dropdowns-light-ts100-pointerover (1), flyoutsdialogs-light-ts100-pointerover (1), lists-light-ts150 (1), textinput-dark-ts200 (2), textinput-light-ts150 (3), toggles-dark-ts100 (4), toggles-dark-ts100-checked (4), toggles-light-ts100 (3), toggles-light-ts100-checked (3), toggles-light-ts150 (3).

Cross-run determinism on Ubuntu: runs 51004797425, 51040888239 and 51059563388 give identical results for all 260 pairs (differing counts) and all 260 bounded entries. Every transfer and browser-set control in pairs rejected for its own reason (sidecar removed, mask changed, stale SHA, stale Skia, stale policy, digest, residual digest, missing stem, and the four XOR copies).

REFERENCES_REPRODUCE raster=yes (run 51059563388)
REFERENCES_REPRODUCE webgl=no (run 51059563388)

## Policies and goldens

`git diff --quiet f35fe550 -- image-diff-policy-browser.toml image-diff-policy.toml image-diff-policy-gl.toml tests/golden tests/golden-browser` exits 0. No control was skipped, softened or reordered. The ci-case change only stops one failure from hiding the others, and the job still fails.

## Tasks

| Task | Name | Commits | Files |
|------|------|---------|-------|
| 1 (tracer) | Drive wasm-browser end to end; fix Linux defects; classify | dbb74067, 67beda10, 7ed7be29, a7504bed, 69033219, 2c8891a9, 5483dad1, b3699b8a, 17bf006e | build.ps1, test.mjs, catalog.mjs, playwright.mjs, uno-host-wasm/src/lib.rs, ci.yml |
| 2 (checkpoint:decision) | Owner decides how SC3's browser references are met on Ubuntu | pending | |

Tracer gate: Task 1's `<verify>` re-runs locally (offline cases, policy/golden diff, REFERENCES_REPRODUCE lines). The remaining work is the owner decision, so no expansion happens before it.

## Deviations from Plan

1. **[Rule 3 - Blocking] Files outside the plan's list.** The fixes touched `tools/wasm/build.ps1` (dbb74067) and `crates/uno-host-wasm/src/lib.rs` (5483dad1) because those are where the root causes were. Neither change affects pixels. The second only enables a debug-info extension that Chrome already honoured, so the Chromium WebGL pairs are unchanged against run 51004797425.
2. **[Rule 2 - Evidence completeness] ci case no longer fail-fast** (69033219). Without it, a Chromium failure hid ci.firefox, ci.webkit and ci.missing_engine_rejected, which the acceptance criteria require.
3. **[Rule 4 - stopped] Firefox WebGL.** After one fix attempt (b3699b8a) and one diagnostic (17bf006e), the remaining fix is a system package install. The no-new-dependencies rule applies, so it goes to the owner with the reference decision.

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

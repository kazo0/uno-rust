---
phase: 10-webassembly-host
plan: 05
status: checkpoint
subsystem: wasm-host
tags: [wasm, browser, catalog, fluent, goldens, image-diff, ci, playwright, cdp]
requires:
  - phase: 10-webassembly-host
    provides: 10-04 joined browser host (surface.js, pump.js, input.js, committed fonts, metrics export)
provides:
  - apps/catalog/src/browser.rs (production Fluent shell entry; diagnostic shell identities and golden-case capture)
  - apps/catalog/src/capture.rs (the frozen 65-case matrix and state driver shared by Desktop and browser)
  - BrowserHost case clock (case_settle, case_frames, case_activate, case_pointer) and the root visual background clear
  - tools/wasm/scenarios/catalog.mjs (live, artifacts, pairs, reports, ci)
  - .github/workflows/ci.yml Windows reference export (image-diff) and the blocking wasm-browser job
  - tools/wasm/playwright.mjs and the CI-only Playwright 1.66.1 pin (package.json, package-lock.json)
affects: [10-06]
tech-stack:
  added: ["playwright 1.66.1 (npm; CI-only, Ubuntu wasm-browser job; owner-approved 2026-12-20)"]
  patterns: [one case driver over a small host trait, fake-clock captures into a separate buffer, document-start Module.arguments injection for diagnostic packages only, same-run artifact transfer bound to run, SHA, source, policies and fonts]
key-files:
  created:
    - apps/catalog/src/browser.rs
    - apps/catalog/src/capture.rs
    - tools/wasm/scenarios/catalog.mjs
    - tools/wasm/playwright.mjs
    - tools/wasm/package.json
    - tools/wasm/package-lock.json
    - tools/wasm/scenarios/browser-refs.mjs
    - image-diff-policy-browser.toml
    - tests/golden-browser/ (manifest.json; raster/ and webgl/ references with sidecars; raster-residual/ and webgl-residual/ masks; PNGs in git-lfs)
  modified:
    - apps/catalog/src/main.rs
    - apps/catalog/src/settings.rs
    - apps/catalog/tests/goldens_catalog.rs
    - crates/uno-host-wasm/src/lib.rs
    - crates/uno-host-wasm/Cargo.toml
    - crates/uno-gfx-skia/src/skia_font.rs
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-host-win32/src/host.rs
    - tools/wasm/build.ps1
    - tools/wasm/test.mjs
    - .github/workflows/ci.yml
    - TOOLCHAIN.md
key-decisions:
  - "Default browser backend stays raster; WebGL2 stays opt-in with ?backend=webgl (carry-forward 1; reasons in the body)."
  - "Browser text uses the Windows edging (grayscale antialias). Linux and macOS Desktop keep Uno's subpixel edging (carry-forward 2)."
  - "Live browser frames clear to WinUI's root visual background. GetRootVisualBackground moved from the Win32 host into framework_theming, and both hosts call it. Deterministic case frames keep the headless host's transparent clear."
  - "Browser cases run the unchanged Desktop golden driver through a CaseHost trait. On Desktop, BrowserHost and HeadlessHost produce byte-identical pixels for the same case."
  - "Diagnostic packages get --scene and --case through a CDP document-start script that appends to Module.arguments. Release accepts only --scale, and build.ps1 refuses uno_shell_ and uno_case_ exports in Release glue."
  - "SC3 (owner decision 2026-12-21, option 1): browser candidates are compared with a measured browser reference set per backend under the unchanged strict policies; the browser-vs-Windows pairs stay as a bounded check (no differing pixel outside the measured text residual dilated by 1 px, count at most measured + 10 %), with the margin in image-diff-policy-browser.toml."
  - "F1 (after the failed human check): BrowserHost installs FixedSystemSettings::light() at creation, before any content is built — the same D-02 host step the headless and Win32 hosts already take — so the Fluent accent brushes resolve before the first frame. The defect was deterministic (no provider in the live browser shell), not a race; frozen-case rendering and all references are unchanged."
  - "F3 (after the owner's re-check): the live browser window follows the viewport — surface.js owns one _uno_resize call driven by a ResizeObserver on the host element (plus the resolution matchMedia and a per-frame DPR check; under CDP emulation a DPR-only change fires no event at all), while --case mode pins the frozen captures' fixed 1024x720 window (no observer, host element pinned) so responsive resizing can never perturb case captures."
requirements-completed: []
completed: 2026-12-21
actuals:
  tokens: 77184
  tasks: 3
  commits: 24
plan_head_before: 40ff9c8879c25c788419092b6137a08de061cc6b
plan_head_after: d8fc805fcac0511e04a5df06eb9332f7878284b
coverage:
  - id: D1
    description: "Release and Diagnostic shell on raster and WebGL2. Real clicks visit all 10 families and Settings; theme light/dark/high contrast; text 100/150/200 %; TextBox editing; selection and focus survive a hidden tab and a WebGL loss and restore; no test exports in Release"
    requirement: TOOL-03
    verification:
      - kind: e2e
        ref: "node tools/wasm/test.mjs catalog --case live --timeout-ms 300000"
        status: pass
      - kind: integration
        ref: "timeout -k 30s 1200s cargo test --locked -p catalog --test catalog_pages --test catalog_a11y --test catalog_live_win32"
        status: pass
    human_judgment: false
  - id: D2
    description: "SC3 under owner option 1: every frozen case matches the measured browser reference under the unchanged software and GL policies, and stays within the measured text residual (+ margin) of the same-run Windows capture"
    requirement: TOOL-03
    verification:
      - kind: e2e
        ref: "node tools/wasm/test.mjs catalog --case pairs --timeout-ms 3600000"
        status: pass
      - kind: unit
        ref: "node tools/wasm/test.mjs catalog --case artifacts --timeout-ms 30000"
        status: pass
    human_judgment: false
    rationale: "Strict browser-vs-Windows equality is not possible (FreeType vs DirectWrite glyphs; 0/260 under the strict policies at e57ccd25). Owner chose option 1. Verification run B at 99599e63: 65/65 raster and 195/195 WebGL2 pairs pass against the references (0 differing pixels), and 260/260 browser-vs-Windows pairs are within the bounded check, with residual counts equal to the measured ones. Local Windows Chrome only; CI not run."
  - id: D3
    description: "Transfer validator, report verifier and pixel controls reject bad evidence"
    requirement: TOOL-03
    verification:
      - kind: unit
        ref: "node tools/wasm/test.mjs catalog --case artifacts --timeout-ms 30000"
        status: pass
      - kind: unit
        ref: "node tools/wasm/test.mjs catalog --case reports --timeout-ms 30000"
        status: pass
    human_judgment: false
  - id: D4
    description: "Ubuntu wasm-browser CI job with same-run Windows transfer and Chromium, Firefox and WebKit engine reports"
    requirement: TOOL-03
    verification:
      - kind: e2e
        ref: "node tools/wasm/test.mjs catalog --case ci --timeout-ms 5400000"
        status: fail
    human_judgment: false
    rationale: "Not run. It needs a push, so no CI run exists. Locally it fails at once with CI_INPUTS_MISSING, as designed."
  - id: D5
    description: "Release shell on Desktop and in a physical browser: theme, scale, real text entry, navigation after restore (Task 1 human check)"
    requirement: TOOL-03
    verification: []
    human_judgment: true
    rationale: "PASSED 2026-12-21. F1 (light-theme accent resources transparent on first launch) was root-caused as deterministic — BrowserHost installed no system-settings provider; fixed at 490deef5 (RED da7f3382), reproduced (0 accent-fill pixels) and verified fixed (1,857) in Edge 159 headless. Owner re-check in their own browser after the fixed Release build (56ad66d1): Accent button and HyperlinkButton render correctly on first launch in Light theme. F2 (non-blocking, slowness) deferred to 10-06. F3 (canvas does not follow window resize) recorded and fixed separately; see 'Task 1 human check result' and 'F1 fix after the failed human check'."
---

# Phase 10 Plan 05: Live Fluent catalog in the browser, paired Windows captures and the CI browser matrix summary

**The production browser package now runs the same Fluent catalog shell, pages and settings as Desktop, on raster and on WebGL2.**
- Real clicks visit all eleven registered pages, switch the theme and text scale, and edit a TextBox.
- After a hidden tab and after a WebGL context loss, the shell keeps its selection and focus.

**SC3: met locally under the owner's option 1 decision (2026-12-21).**
- Strict equality with the Windows captures is not possible: 0 of 260 browser pairs passed the unchanged policies at `e57ccd25`. Every difference is a text pixel: the browser's Skia rasterizes glyphs with FreeType, Windows' with DirectWrite.
- The browser is now compared with a measured browser reference set (raster and WebGL2) under the **unchanged** strict policies: on a fresh verification run, 65/65 raster and 195/195 WebGL2 pairs pass with 0 differing pixels.
- The browser-vs-Windows pairs remain a bounded check: no differing pixel outside the measured text residual, and no growth past the measured count + 10 %. All 260 pass; the counts on the fresh run equal the measured ones exactly.
- Not yet shown on CI (Ubuntu Chrome, Firefox, WebKit).

**CI:** the transfer and engine-matrix jobs are written, and their offline controls pass. The CI run has not happened.

This plan is `autonomous: false`. All automated work is done, including the F1 fix from the failed human check (deterministic root cause, fixed at `490deef5`, full chain green; the owner's re-check then PASSED) and the F3 fix from the re-check that followed (the responsive window, `93665b7a` + follow-ups, full chain green). What remains for a human is the owner's re-check of the responsive window in their own browser (see "F3 fix after the owner's re-check"). TOOL-03 is not marked complete.

## Revision and commits

Base `40ff9c88`, branch `worktree-agent-a66f48b677746c8e3`. 24 commits plus this SUMMARY commit; `git rev-list --count 40ff9c88..d8fc805f` = 24.

| Commit | Task | Message |
|---|---|---|
| `987395df` | 10-05-1 RED | test(10-05): add failing live catalog shell scenario |
| `6205a41e` | 10-05-1 GREEN (tracer) | feat(10-05): run the production Fluent catalog shell in the browser |
| `4aeda8be` | 10-05-2 RED | test(10-05): add failing shared capture driver, transfer validator and pair scenario |
| `be4808c0` | 10-05-2 GREEN | feat(10-05): render the frozen golden cases in the browser on the Desktop case clock |
| `33d7a389` | 10-05-3 RED | test(10-05): add failing CI engine-report verifier and browser matrix case |
| `5c0cacd1` | 10-05-3 GREEN | feat(10-05): transfer same-run Windows references to a blocking Ubuntu browser job |
| `6dc3027e` | deviation 1 RED | test(10-05): add failing test for the browser host's root visual background |
| `ea411816` | deviation 1 | fix(10-05): clear browser frames to the root visual background like the Win32 host |
| `98152b0f` | deviation 2 | fix(10-05): give every CDP page a viewport that holds the whole host |
| `e57ccd25` | deviation 3 | fix(10-05): compare the visible case page with the readback over the root background |
| `f853c4c0` | docs | docs(10-05): record the live catalog, paired captures and CI matrix plan at its human check |
| `4b900092` | SC3 option 1 RED | test(10-05): require measured browser references and a bounded Windows residual |
| `99599e63` | SC3 option 1 GREEN | feat(10-05): add the measured browser reference set and the bounded Windows residual policy |
| `0de0a96e` | docs (checkpoint) | docs(10-05): record the SC3 browser reference decision and its verification |
| `97cfab14` | docs (checkpoint) | docs(10-05): record the failed Task 1 human check with findings |
| `86c6a72c` | docs (checkpoint) | docs(10-05): broaden F1 to light-theme accent resources on first launch |
| `da7f3382` | F1 RED | test(10-05): capture the browser live shell's unresolved first-launch accent resources |
| `490deef5` | F1 GREEN | fix(10-05): install a system-settings provider in BrowserHost before content is built |
| `5b77e5d4` | docs (F1) | docs(10-05): record the F1 root cause, fix and full-chain verification |
| `9ce9b579` | F3 RED | test(10-05): require the browser surface to follow viewport and DPR changes |
| `93665b7a` | F3 GREEN | fix(10-05): make the live browser window follow the viewport and DPR |
| `09d1ebba` | F3 follow-up | fix(10-05): bound live target points by the page viewport, not the fixed window |
| `d8fc805f` | F3 follow-up | fix(10-05): pin the case-mode host element to the frozen captures' window |

## SC3 decision: measured browser references (owner option 1)

The owner chose option 1 on 2026-12-21: a separate, measured browser reference set and policy. `image-diff-policy.toml`, `image-diff-policy-gl.toml` and every file in `tests/golden/` are byte-unchanged (`git diff 40ff9c88..HEAD -- image-diff-policy.toml image-diff-policy-gl.toml tests/golden` is empty).

**New files**
- `tests/golden-browser/manifest.json`: the binding (static Skia archive SHA-256, the 8 committed font hashes, the SHA-256 of both strict policy files, the browser policy's values), the generation record, and per backend every entry: PNG and sidecar SHA-256, the frozen exclusions, the measured residual (mask PNG SHA-256, count, compared pixels, threshold).
- `tests/golden-browser/{raster,webgl}/<stem>.png|.json`: 65 references per backend. Each sidecar carries the 12 provenance keys image-diff requires, with host `uno-rust-browser`, the backend, and the **frozen** exclusions, so image-diff applies the same masks as for the Windows references.
- `tests/golden-browser/{raster,webgl}-residual/<stem>.png`: the pixels that differed from the same-run Windows capture at measurement time (white = residual).
- PNGs are stored like every golden: `*.png filter=lfs` (260 files in `git lfs ls-files`). The set is 4.3 MB. It sits outside `tests/golden/`, so the Desktop oracle walkers (`--all`, sidecar tests) never see it.
- `image-diff-policy-browser.toml`: `residual_growth_fraction = 0.10` and `residual_dilation_px = 1`, with the reasons and the measurement. `cargo xtask image-diff` does not read it.
- `tools/wasm/scenarios/browser-refs.mjs`: the binding, validator, residual rule and bounded check.

**What `catalog --case pairs` now checks**
1. Windows oracle gate, staging and the transfer validator, as before.
2. The browser set validates against the current binding and the frozen inventory, and was generated by **another** Windows run than this one.
3. Controls, all before the positive pairs, each failing for its own reason:
   - Windows transfer copies: removed sidecar, changed mask, stale SHA (as before).
   - Browser set copies: removed sidecar (`BROWSER_SIDECAR_MISSING`), changed mask (`BROWSER_MASK`), stale Skia archive and stale policy (`BROWSER_STALE`), flipped PNG byte (`BROWSER_DIGEST`), flipped residual byte (`BROWSER_RESIDUAL_DIGEST`), dropped stem (`BROWSER_MISSING`).
   - XOR 0x80 copies, each exit 1 with `differing=735232/735232`: Windows reference under both policies, browser raster reference (software policy), browser WebGL reference (GL policy).
   - Bounded check on real data: one pixel flipped far from any text in a real raster candidate gives `NON_TEXT_DIFF 1 px outside the measured residual (first at 1022,718)`; halving the measured count gives `RESIDUAL_GREW 1184 > 651 (measured 592)`.
4. Every browser candidate against its browser reference with `cargo xtask image-diff --policy` (strict, unchanged).
5. Every browser candidate against the same-run Windows capture under the bounded check. The check's residual rule equals image-diff's: one pair per backend is cross-checked (raster 3800/737280 and WebGL 3230/737280 from both).

The offline `artifacts` case gained 12 assertions (24 in total): the browser validator on a miniature set (accepted; removed sidecar, mask, stale binding, digest, unlisted file, missing raster set, unsafe path all rejected) and the bounded check on synthetic images (residual accepted, non-text pixel rejected, growth rejected, frozen exclusion respected).

**Measured residual (generation run A) and margin**

| Backend | Cases | Residual vs Windows, per case | Fraction of compared pixels |
|---|---:|---|---|
| raster (T=4) | 65 | 1,150 .. 7,940 px | 0.156 % .. 1.077 % |
| WebGL2 (T=6) | 65 | 1,077 .. 7,314 px | 0.146 % .. 0.992 % |

Margin (`image-diff-policy-browser.toml`): a pair fails if any differing pixel lies more than 1 px from the measured residual, or if the count exceeds the measured count × 1.10. Reasoning: the residual is deterministic (run B reproduced every count exactly), 10 % covers small glyph-edge movement after a font or Skia rebuild, and 1 px lets a glyph edge pixel move without letting any non-text change through.

**Not self-fulfilling: generate once, verify fresh**
- **Run A (generation):** `node tools/wasm/test.mjs catalog --case references --timeout-ms 3600000` at `4b900092`: exit 0, 1,775 s, 535 assertions. Fresh Windows oracle (run `local-4b9000925b04-1797861379702`), Diagnostic build `98ff9ab1`, Chrome 159.0.8154.108, WARP. The three WebGL repeats were byte-identical, so both backends got a set. Committed as `99599e63`.
- **Run B (verification):** the final chain at `99599e63`, a new oracle run (`local-99599e63f6e5-1797863954338`), a rebuilt Diagnostic package and a fresh module per case. Against the references: 65/65 raster and 195/195 WebGL2 pass, maximum 0 differing pixels. Against Windows: 260/260 within bounds, 0 pixels outside the residual, every count equal to the measured one.

**Updating the browser references (review path)**
1. Regenerate: `node tools/wasm/test.mjs catalog --case references --timeout-ms 3600000` (needs Windows; it runs the oracle first and refuses to run without it). It rewrites `tests/golden-browser/` and writes `target/wasm/evidence/catalog/reference-update.json`: the generation record, the previous record, and per backend and case the number of pixels that changed against the previous reference.
2. Review: the update report, `git diff --stat tests/golden-browser`, the manifest diff (binding, residual counts) and any residual growth; changes to `image-diff-policy-browser.toml` values need the same review and a regeneration (the manifest binds them).
3. Accept only after a fresh `node tools/wasm/test.mjs catalog --case pairs --timeout-ms 3600000` passes on a separate run.

## Verification (final chain at `99599e63`, clean tree, Windows 11, Git Bash, Chrome 159.0.8154.108 headless=new)

Environment:
- `PATH="$HOME/.cargo/bin:$PATH"`.
- `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`.
- LFS assets materialized.

Logs are in `target/wasm/evidence/final/` (`chain.txt` plus one log per step; `pairs.json`). The run of 09:25 to 10:05 executed these steps in order:

| Step | Command | Exit | Elapsed | Result |
|---|---|---:|---:|---|
| native | `timeout -k 30s 1200s cargo test --locked -p uno-host-wasm -p uno-host -p uno-dispatch -p uno-gfx-skia` | 0 | 6 s (warm) | 105 passed, 0 failed |
| gates | `cargo xtask core-purity && cargo xtask skia-gate` | 0 | 1 s | clean |
| 10-01 regression | `node tools/wasm/test.mjs link --timeout-ms 90000` | 0 | 146 s (Release rebuild) | `LINK_OK assertions=27` |
| 10-02 regression | `node tools/wasm/test.mjs surface --timeout-ms 300000` | 0 | 150 s (Diagnostic rebuild) | `SURFACE_OK assertions=156` |
| 10-03 regression | `node tools/wasm/test.mjs pump --timeout-ms 180000` | 0 | 7 s | `PUMP_OK assertions=70` |
| 10-05-2 offline | `node tools/wasm/test.mjs catalog --case artifacts --timeout-ms 30000` | 0 | 1 s | `CATALOG_OK assertions=24` |
| 10-05-3 offline | `node tools/wasm/test.mjs catalog --case reports --timeout-ms 30000` | 0 | <1 s | `CATALOG_OK assertions=7` |
| **10-05-1** | `node tools/wasm/test.mjs catalog --case live --timeout-ms 300000` | **0** | 494 s | `CATALOG_OK assertions=334` |
| **10-05-2** | `node tools/wasm/test.mjs catalog --case pairs --timeout-ms 3600000` | **0** | 1,517 s | `CATALOG_OK assertions=562` (oracle 5/5, controls, 260 reference pairs, 260 bounded Windows pairs) |
| 10-04 regression | `node tools/wasm/test.mjs input-fonts --timeout-ms 300000` | 0 | 28 s | `INPUT-FONTS_OK assertions=268` |
| **10-05-3** | `node tools/wasm/test.mjs catalog --case ci --timeout-ms 5400000` | **1** | 0 s | `CI_INPUTS_MISSING` (no CI run; see "Not done") |

Before the SC3 decision, the same chain at `e57ccd25` had `pairs` exit 1 (`pairs.raster.all_pass 0/65`, strict browser-vs-Windows) with every other row passing; that evidence is in `target/wasm/evidence/final-e57ccd25/`.

Also run:
- **Task 1 verify, first half:** `timeout -k 30s 1200s cargo test --locked -p catalog --test catalog_pages --test catalog_a11y --test catalog_live_win32` passed at `6205a41e`: 21 + 10 + 3 tests in 10 m 43 s. These suites passed again as oracle step 1 in the final pairs run.
- **Lint:** `cargo clippy --locked --workspace --all-targets -- -D warnings` was clean after the last Rust change (`ea411816`). Nightly `cargo check` for the Emscripten catalog was clean in both Release and `browser-diagnostic` builds.
- **Desktop parity:** all 65 Desktop catalog candidates in `target/golden-candidates/` are byte-identical (SHA-256) to a baseline taken at `40ff9c88` before any change. The capture refactor, the edging change (Windows only takes the Windows branch) and the move of the root background function did not change any Desktop pixel. `cargo xtask image-diff --all` (oracle step 5) also passed.

Not run:
- the full workspace gate (`cargo test --workspace`, `port-status`, `size`, `api-gen check`) on the final tree;
- Ubuntu, Firefox, WebKit and a physical GPU.

### Task 10-05-1: the live Fluent shell

The browser entry is now `apps/catalog/src/browser.rs`. Startup runs in this order:
1. Verify the committed fonts (`assets::install_from_fs`).
2. Create `BrowserHost` (1024×720 DIPs at the page DPR).
3. Set `shell::startup()` as content.
4. Call `shell::navigate(FAMILIES[0])`.
5. Retain the host for the live pump.

`settings::apply` calls `install_system_settings`, `notify_system_settings_changed` and `set_text_scale_factor` directly. So `pages`, `settings` and `shell` build for the browser without `uno-host-headless`. The earlier Release text/JPEG scene is gone. The 10-02/03/04 diagnostic scene is now in Diagnostic packages only, and stays their default.

The `live` scenario runs four times: Diagnostic then Release, on raster and on WebGL2.
- The Diagnostic run reads target points and identities from the `uno_shell_*` exports.
- The Release run replays the same points.

Both runs require a visible change of at least 1,500 px per navigation or theme step, and at least 100 px per focus or typing step. Results:
- **Pages.** Every registered page was visited on both backends: 0..10, that is Buttons through TabView plus Settings. In each Diagnostic run, `uno_shell_page`, which matches `shell::current_page()`'s registered type against `pages::page_type`, equalled the clicked target after every step, and so did `uno_shell_selected`.
- **Theme.** Dark changed 500,187 px, HighContrast 717,986 px and Light 719,123 px. Each value of `uno_shell_settings` matched (10/20/0).
- **Text scale.** Text at 150 % changed 15.4k px, 200 % changed 22.9k px and 100 % changed 20.3k px, with settings 1/2/0.
- **Editing.** CDP `Input.insertText` "Uno" into `TextEmpty` gave `uno_shell_text_len` = 3.
- **Recovery.** After selecting Lists, a real second tab hid the page during the selection animation, and the page was brought back.
  - Page, selection and focus identity were unchanged: page 4, selected 4, same focus id on raster and WebGL.
  - On WebGL, `WEBGL_lose_context` switched to raster; on restore it returned to WebGL. Page, selection and focus were unchanged through both transitions.
  - After recovery: navigate to TextInput, focus, type "ab" (`text_len` 2), navigate to Buttons.
- **Same pixels in both builds.** For every step, the Release screenshot hash equals the Diagnostic one: raster start `3723ddaa…` to end `5098bc7b…`, WebGL `60ddb818…` to `41e0a33f…`.
- **Controls.**
  - Release exposes no `_uno_(diag|probe|shell|case)` or `_uno_diagnostic_build` function. The page checks this, and `build.ps1` refuses such exports at link.
  - A blank start (fewer than 16 colours) or a step with no visible change fails.
  - No console errors other than the expected `WebGL context lost`.
- **Evidence.** `target/wasm/evidence/catalog/{report.json, live.*.png, live-points.json}`. The final copy is `target/wasm/evidence/final/live-report.json`.

**Tracer gate.** Before Task 2, the Task 1 `<verify>` was rerun end to end on the Task 1 tree. The live run (334 assertions) and the three Windows suites both passed.

### Task 10-05-2: deterministic captures against the Windows oracle

**Shared driver.** `apps/catalog/src/capture.rs` holds:
- the frozen matrix (65 stems), `stem`, `state_input`, `centre`, `drive_state` and `run_case`;
- a `CaseHost` trait with six methods: `set_content`, `run_until_idle`, `activate`, `pump_frames`, `hover` and `tap`.

`goldens_catalog.rs` imports it with `#[path]` and implements `CaseHost` for `HeadlessHost` through its own `Mouse`. All Desktop assertions are kept.

**Browser case clock.** `BrowserHost` (`crates/uno-host-wasm/src/lib.rs`) gains the headless host's fake clock:
- a frame at the current clock, then +16,666,667 ns per frame;
- +1 ms per synthetic mouse event;
- `Activated` at time 0;
- input routed without a pump;
- settling bounded at 600 frames;
- a transparent clear.

New test `browser_host_case_matches_headless_capture`: on Desktop, BrowserHost and HeadlessHost give byte-identical pixels for four cases (pointer-over, focused TextBox, checked HighContrast toggle, Lists at 200 %). So any browser difference can only come from the browser's Skia build or GPU path, not from the driver.

**Capture.** A Diagnostic package started with `--case <stem> --backend raster|webgl` runs the case synchronously in `main`, before the page drives any frame, in a fresh module per case (one page navigation each).
- The last frame's straight RGBA, read before the WebGL buffer is discarded, is copied into a separate buffer that `uno_case_*` exposes.
- `--case list` prints the 65 keys; the runner requires them to equal the frozen set.
- Unknown keys and any other argument are refused.
- The runner writes lossless RGBA PNGs to `target/browser/software/` and `target/browser/webgl-{1,2,3}/`.
- Visible screenshots are a separate check: the first case of each backend and repeat must show the readback, composited over the root background, to within 2 % of pixels. Measured: 0 px changed on raster and WebGL.

**Windows oracle gate** (10-VALIDATION sequence, in the same run). All five steps passed at `e57ccd25`:

| Step | Command | Exit | Elapsed |
|---|---|---:|---:|
| 1 | catalog pages, a11y, live_win32, golden_sidecars and browser_metrics | 0 | 646 s |
| 2 | `cargo test -p uno-host-headless --tests -- golden` | 0 | 1 s (warm) |
| 3 | `cargo test -p hello --test combined -- golden` | 0 | 1 s |
| 4 | `cargo test -p catalog --test goldens_catalog` | 0 | 478 s |
| 5 | `cargo xtask image-diff --all` | 0 | 19 s |

**Staging.** The fresh candidates (newer than the oracle start) go to `target/browser/desktop/` with copies of their frozen `tests/golden` sidecars. `windows-manifest.json` binds them to:
- run `local-e57ccd251338-1797852406405`;
- the SHA;
- the Diagnostic source digest;
- both policy hashes;
- the eight committed font hashes;
- per entry: the PNG SHA-256, the sidecar SHA-256 and the exclusions.

**Controls, all before the positive pairs, each failing for its own reason:**
- **Offline (`artifacts`, miniature inventory).** A valid set is accepted. Each of the following is rejected with the reason shown:

  | Change | Rejection |
  |---|---|
  | run id | `TRANSFER_RUN_ID` |
  | SHA | `TRANSFER_SHA` |
  | PNG digest | `TRANSFER_DIGEST` |
  | sidecar | `TRANSFER_SIDECAR` |
  | mask | `TRANSFER_MASK` |
  | duplicate stem | `TRANSFER_DUPLICATE` |
  | `../` path | `TRANSFER_UNSAFE_PATH` |
  | missing stem | `TRANSFER_MISSING` |
  | policy | `TRANSFER_POLICY` |
  | whole-image mask in the manifest | `TRANSFER_MASK` |
  | wholly masked original | `TRANSFER_WHOLLY_MASKED` |

- **On copies of the real staged set:**
  - removed sidecar: `TRANSFER_SIDECAR_MISSING`;
  - changed mask: `TRANSFER_MASK`;
  - stale SHA (`HEAD~1`): `TRANSFER_SHA`.
- **XOR 0x80 pixel controls** on an isolated copy of the verified `catalog-rangeprogress-dark-ts100-100` reference, which has an exclusion rect:
  - Software policy (T=4, F=0.0001): exit 1, `differing=735232/735232`, `RESULT=FAIL`.
  - GL policy (T=6, F=0.0007): exit 1, `735232/735232`, `FAIL`.
  - 2,048 masked pixels were preserved and not compared. Alpha and the original reference and sidecar are unchanged.

**Strict browser-vs-Windows pairs (at `e57ccd25`, before the SC3 decision).** Each pair was `cargo xtask image-diff <browser>.png <windows>.png --policy <toml> --out <diff>`, with a 120 s cap per pair and the exit code captured. Policies and masks unchanged. These pairs are now the bounded check described in "SC3 decision"; their measured residuals are the numbers below.

| Backend | Pairs | Pass | Exit 1 (measured FAIL) | Differing fraction (min / median / max) | Limit |
|---|---:|---:|---:|---|---|
| raster (software policy) | 65 | **0** | 65 | 0.156 % / 0.392 % / 1.077 % | 0.01 % |
| WebGL2 ×3 (GL policy) | 195 | **0** | 195 | 0.146 % / 0.325 % / 0.992 % | 0.07 % |

- The WebGL repeats were identical in all 65 cases, so the worst residual equals every repeat. WebGL renderer: ANGLE / Microsoft Basic Render Driver (WARP), as in 10-02.
- Best raster case: `catalog-rangeprogress-light-ts100-100`, 1,150 px. Worst: `catalog-textinput-light-ts150-100`, 7,940 px.
- Full results: `target/wasm/evidence/final-e57ccd25/pairs.json`.
- Diff images: `target/browser/diff-{software-1,gl-1,gl-2,gl-3}/`.

**Diagnosis (no tolerance or exclusion changed).** Every diff image shows red only on text glyphs, plus a few corner pixels of two button outlines. Fills, borders, icons and layout are exact. `--measure` on `catalog-buttons-light-ts100-100` raster:
- 731,575 px have max delta 0;
- the tail reaches deltas of 128 to 255;
- T=4 still leaves 0.563 %, and T=16 leaves 0.182 %.

So this is glyph-shape rasterization, not antialiasing noise:
- In the browser, Skia's custom font manager (FreeType) rasterizes the committed faces.
- On Windows, `sk_fontmgr_create_default` uses DirectWrite.

10-04 already made glyph advances, shaping, layout and metrics identical. The coverage masks differ by design of the two scalers. The Windows edging fix (carry-forward 2) brings the edging mode into line, but it cannot make FreeType and DirectWrite draw the same pixels.

**Owner decision (2026-12-21): option 1**, implemented in "SC3 decision" above. The options offered were:
1. A browser-specific reference set or policy, approved and measured.
2. Text masks for browser pairs.
3. Rendering Windows Desktop text through FreeType too. That would break Desktop-vs-Uno parity, because Uno on Windows uses DirectWrite.
4. Accepting SC3 as "matches except glyph rasterization", with the measured residuals.

### Task 10-05-3: same-run transfer and the browser matrix in CI (implemented, not run)

**`image-diff` job (Windows leg, blocking):**
- Records the oracle start.
- Runs the catalog oracle suites (pages, a11y, live_win32, golden_sidecars, browser_metrics) with the existing golden steps and `image-diff --all`.
- Only after these pass, runs `stageTransfer` (from `catalog.mjs`). It stages and validates the fresh candidates for `${run_id}-${run_attempt}`.
- Uploads `catalog-windows-references-<run>-<attempt>` with the SHA-pinned `upload-artifact` (v7.0.2).
- The job now has `timeout-minutes: 120`.

**New `wasm-browser` job.** It runs on Ubuntu, `needs: image-diff`, is blocking, has a 150 min timeout and `permissions: actions: read, contents: read`. Its steps:
1. Checkout without persisted credentials.
2. SDK from `global.json` (11.0.101) in a job-local root, then `dotnet workload install wasm-tools --version 11.0.100`.
3. Stable and `nightly-2026-11-07` (rust-src, `wasm32-unknown-emscripten`).
4. `build.ps1 -Mode Pins`, then a `jq` check for:
   - SDK 11.0.101 and workload set 11.0.100;
   - `Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64` at 11.0.0;
   - revision `6ea9c28c…`.

   A drifted pack fails even when the revision matches; Pins' own control covers that.
5. Same-run transfer with built-in `gh`, `jq`, `sha256sum` and `unzip`:
   - exactly one artifact of the expected name in this run, not expired;
   - the zip's SHA-256 must equal the API's recorded `digest`;
   - every entry must match `^(catalog-[a-z0-9-]+\.(png|json)|windows-manifest\.json)$` before extraction (filter checked locally against good, traversal, nested and uppercase names).
6. Playwright install, outside the source tree:
   - `npm ci --ignore-scripts`;
   - `npm audit signatures`;
   - exact version check 1.66.1;
   - `playwright install --with-deps firefox webkit`;
   - revision check: Firefox 1589, WebKit 2413.
7. Offline `reports` and `artifacts` controls.
8. `catalog --case ci`.
9. Evidence upload on every outcome, then the Release package uploaded separately for 10-06.

The informational Ubuntu Desktop leg of `image-diff` is unchanged.

**`catalog --case ci`:**
- Refuses to start without the transferred references and the verified Playwright install.
- Runs `link`, `surface`, `pump`, `input-fonts`, `catalog live` and `catalog pairs` (with `UNO_WINDOWS_REFERENCES`, never regenerating them) on Chromium over CDP.
- Writes a Chromium engine report from the live run's per-backend assertions.
- Runs `tools/wasm/playwright.mjs` for Firefox and WebKit, on the Release package with the recorded live points.
- Removes the WebKit report from a copy and requires `REPORT_ENGINE_MISSING webkit`.
- Validates the complete matrix: three engines, two backends each, matching revision and Windows run, nonzero assertions, actual backend equal to the requested one.

**`reports` offline controls** (7 assertions):
- A complete synthetic matrix is accepted.
- Each of the following is rejected for its own reason:
  - missing chromium, firefox or webkit;
  - missing `firefox/webgl`;
  - stale Windows run;
  - a backend marked `skipped` (`REPORT_FAILED`).

**Playwright provenance** (in `TOOLCHAIN.md`). Exact pin `playwright` 1.66.1, whose only dependency is `playwright-core` 1.66.1:
- registry `registry.npmjs.org`, repository `microsoft/playwright`, Microsoft maintainers;
- SLSA v1 provenance attestation on `playwright@1.66.1`;
- lockfile v3 with both `sha512` integrities; `playwright-core` tarball SHA-256 `278b2353…ec743`;
- browser revisions Firefox 1589 (162.0.1) and WebKit 2413 (27.2).

Nothing was installed locally: `npm install --package-lock-only --ignore-scripts` resolved metadata only, in the scratchpad.

**Not validated:**
- The workflow itself has not run. That needs a push, and none was made or authorized.
- `playwright.mjs` was checked only with `node --check`.
- The CI staging export (`stageTransfer`) was run locally and printed `WINDOWS_REFERENCES_OK … entries=65`.
- YAML parses (Python `yaml.safe_load`).

## Carry-forward decisions

1. **Default backend: raster.** WebGL2 stays opt-in with `?backend=webgl`. Reasons:
   - Raster is the configuration the 10-01 link gate pins (canvas equals readback, 0 px).
   - Raster is the only path checked against the stricter software policy.
   - WebGL2 has run only on WARP; there is no physical-GPU evidence yet (open human checks in 10-02 and here).
   - Both paths share the same fallback machinery and pass the same live scenario. On WARP, the WebGL pair residuals are not closer to Windows than raster: the medians are 0.325 % and 0.392 %, and the cause, glyph rasterization, is the same.
   - Revisit once 10-06 measures first-frame cost and a physical GPU has been checked.
2. **Text edging fixed at the root.** `SkiaFont` chose edging with `cfg!(windows)`, so the browser drew text with SubpixelAntialias.
   - `text_edging(std::env::consts::OS)` now returns Antialias for `windows` and `emscripten`, and SubpixelAntialias elsewhere. Unit test: `browser_text_edging_matches_windows`.
   - Deviation from Uno, recorded in the code: Uno's `TextEdging` is subpixel everywhere except Windows, including WASM.
   - No threshold or oracle asset was touched.
   - The pairs above were run with this fix in place. The remaining residual is glyph rasterization (see "Diagnosis" above).
3. **Known core gaps (from 10-04), not hidden.**
   - *Button release outside still clicks.* Not exercised by `live`, which uses only in-place clicks, so it is not asserted either way. Still open.
   - *TextBox IME caret rect is the placeholder (0, 0, 1, 1).* `live` uses `Input.insertText` (no composition) and does not depend on it. A physical IME will open candidates at the window origin. This is part of the owner's checkpoint.
   - *Async clipboard for toolbar or context-menu actions is not built.* The catalog shell has no toolbar copy or paste, and `live` does not use the clipboard. Context-menu paste outside a trusted event still reads only the core's local clipboard. Still open.
4. **Merged content preserved.**
   - `build.ps1`: one export list grew; the Release refusal now also covers `uno_shell_` and `uno_case_`.
   - `test.mjs`: one viewport line added.
   - `main.rs`: the 10-02/03/04 diagnostic code moved verbatim to `browser.rs`.
   - `surface.js`, `pump.js`, `input.js`: unchanged.
   - Diagnostic exports stay out of Release: checked at build and by `live`.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 1 - Bug] Browser frames cleared to transparent, so dark and high-contrast pages showed the white page behind**
- **Found during:** the final chain (the link screenshot mismatched, then the visible dark case read white text on white).
- **Issue:** The Win32 host clears to WinUI's `GetRootVisualBackground`; the browser host cleared to 0.
- **Fix:**
  - `root_visual_background()` moved from `uno-host-win32/src/host.rs` into `uno-styling/src/framework_theming.rs`, the FrameworkTheming.cpp port. The Win32 host calls it, with unchanged behaviour.
  - Live raster and WebGL frames clear to it.
  - Case frames keep the transparent clear the golden candidates use.
- **Files:**
  - `crates/uno-host-wasm/Cargo.toml`: `uno-styling` moves from dev to normal dependency. It is a workspace crate, and `Cargo.lock` is unchanged.
  - The three source files above.
- **Commits:** `6dc3027e` (RED: `live_frames_clear_to_the_root_visual_background` failed with `[0,0,0,0]`), `ea411816`.

**2. [Rule 1 - Test environment] The CDP viewport was 705 px tall**
- **Issue:** `--window-size=1100,800` under headless=new gives `innerHeight` 705, so screenshots of the 720 px host lost the bottom 15 rows. The old all-white scene hid this; the shell's pane border at x=320 exposed it (15 px mismatch).
- **Fix:** `launchBrowser` sets a 1100×800 viewport at DPR 1; DPR-2 scenarios still override it.
- **File:** `tools/wasm/test.mjs`. **Commit:** `98152b0f`.

**3. [Rule 1 - Test] The visible case check composited over white**
- **Fix:** Composite over the case theme's root background instead.
- **Commit:** `e57ccd25`.

**4. [Rule 3 - Blocking] Files outside the task lists**
- `tools/wasm/build.ps1`: shell and case exports, and the Release refusal.
- `crates/uno-gfx-skia/src/skia_font.rs`: the edging carry-forward.
- `TOOLCHAIN.md`: provenance, as the plan requires.
- The deviation 1 and 2 files listed above.

**5. [Rule 1 - Bug] The live browser shell painted light-theme accent resources transparent on first launch (F1, the failed Task 1 human check)**
- **Found during:** the owner's Task 1 human check; root-caused and fixed after the checkpoint.
- **Issue:** `BrowserHost::new` installed no `SystemSettingsProvider`, so `SystemAccentColor*` resolved to nothing and the Fluent Light accent brushes (`AccentFillColorDefaultBrush` → `{ThemeResource SystemAccentColorDark1}`) painted transparent; only the Settings page's `settings::apply` re-resolve "fixed" it. Deterministic — the author's frozen-case path always applied settings first, which is why their captures were correct.
- **Fix:** install `FixedSystemSettings::light()` at host creation (the headless and Win32 hosts' existing D-02 step), plus the regression test `accent_theme_resources_resolve_before_the_first_frame`. Details and evidence in "F1 fix after the failed human check".
- **Files:** `crates/uno-host-wasm/src/lib.rs`.
- **Commits:** `da7f3382` (RED), `490deef5` (GREEN).

**6. [Rule 1 - Bug] The live browser window never resized (F3, the owner's re-check finding)**
- **Found during:** the owner's re-check, after the F1 fix; fixed on the coordinator's instruction in the same worktree.
- **Issue:** `surface.js` called `_uno_resize(1024, 720, dpr)` once with hardcoded dimensions and never again; the host element was a fixed 1024x720 CSS box, so the content sat top-left of a larger window and ignored DPR changes.
- **Fix:** responsive host element + observer-driven `_uno_resize` (details and evidence in "F3 fix after the owner's re-check"), with `--case` mode pinned to the frozen captures' fixed window.
- **Files:** `apps/catalog/web/{index.html,surface.js}`, `tools/wasm/{test.mjs, scenarios/{surface,pump,input-fonts,catalog}.mjs}`.
- **Commits:** `9ce9b579` (RED), `93665b7a` (GREEN), `09d1ebba`, `d8fc805f` (follow-ups found by the chain).

### Process notes

- **Task 1 RED.** The Diagnostic module refused `--scene shell` (exit, no first frame). Log: `target/wasm/evidence/catalog/red-live.log`.
- **Task 2 RED.** The shared driver did not compile against `BrowserHost` (no case clock): 10 errors, in `red-capture.log`.
- **Task 3 RED.** `ci` failed with `CI_INPUTS_MISSING`, in `red-ci.log`.
- **JUnit RED records** were not produced with `gsd_run check tdd-red-evidence`. The RED evidence is the logs above and the committed RED tests.
- **Splitting `catalog.mjs` across task commits.** The file grows across all three tasks. Task 2's commit carries only its cases. Task 3's RED commit adds `reports` and `ci`.
- **Development switch.** `UNO_PAIRS_REUSE_CANDIDATES=1` reuses existing Windows candidates without the oracle. Such a run records it and always fails `pairs.oracle_ran`, so it cannot pass the gate. It was used once to debug the visible check and is not part of any evidence above.

## Findings for later plans

- **Size (10-06).** Release `catalog.wasm` is now 19,901,333 bytes (was 12,383,401) because the shell brings the Fluent theme, the XAML loader and the pages into the public build. `catalog.data` is unchanged at 45,187,959 bytes. Diagnostic Wasm is 20,042,799 bytes. Release build `3b66b039…`, revision `e57ccd25`.
- **Frame demand after input.** During the 4 s quiet windows in `live`, the page kept presenting about 200 frames per step on both backends. On Desktop, BrowserHost settles in 8 frames after startup with no input (probe, not committed). The browser source of the continued frames, whether a hover or focus transition, an `Activated` focus visual or something else, was not identified. 10-06 should measure idle CPU after interaction.
- **WebGL on WARP is deterministic.** Three repeats were byte-identical for every case, on both the generation and the verification run.
- **Browser references are machine-specific until shown otherwise.** They were generated with Windows Chrome 159 on an AMD EPYC CPU and WARP. The CI `wasm-browser` job compares Ubuntu Chrome output with them; whether raster (CPU SIMD) and WebGL (a different GL stack) reproduce them there is unmeasured. If they do not, the CI job fails on `browser_reference_all_pass` and the set needs a per-runner measurement through the review path, not a looser policy.
- **Sidecar cosmetic:** the browser sidecars' `cpu` value keeps the trailing spaces Node reports for this CPU model.

## Not done / not verified

- **SC3:** met locally under owner option 1 (see "SC3 decision"); strict browser-vs-Windows equality remains impossible (FreeType vs DirectWrite) and is recorded as the bounded residual. Not yet shown on CI or on any other machine.
- **CI:** not run (no push). No Windows artifact, no Ubuntu run, no Firefox or WebKit engine report exists, so the ADR 0002 engine requirement is not demonstrated. The 10-01 Linux launcher path is still untested.
- **Ubuntu Desktop, Firefox, WebKit, physical GPU:** not run.
- **Full workspace test gate** on the final tree: not run. The native suites and gates above, workspace clippy and the Windows oracle sequence ran.
- **Human check (Task 1):** first run **FAILED 2026-12-21** (F1); after the F1 fix the owner's re-check **PASSED** (see "Task 1 human check result"). F3 (the canvas never resizing), found in that same re-check, is fixed (`93665b7a` + follow-ups, see "F3 fix after the owner's re-check") with the full chain green, but the owner has not yet re-checked the responsive window in their own browser. F2 (slowness) is deferred to 10-06.
- **TOOL-03:** not marked complete.

## Task 1 human check result — FAILED, then PASSED after the F1 fix (2026-12-21)

The owner ran the release package (build `cfc0b5b8`, revision `99599e63`) served over loopback HTTP, Desktop side-by-side, on their Windows machine in their own Chromium-based browser (Edge; exact version not recorded — the fix should capture it). Screenshots of Light and Dark Buttons pages and comparisons with `tests/golden/catalog-buttons-light-ts100-100.png` and the measured `tests/golden-browser/raster` reference back each finding.

**F1 — blocking: Light-theme accent resources paint white/invisible on the owner's browser, at least on first launch.**
- Owner's browser (Chromium-based, Edge), Light theme, first launch, Buttons page: the Accent button renders as a white/outline button (no blue fill, no visible label) and the "Uno Platform" hyperlink text is absent (empty space left of "Disabled link"). Owner reports the Accent button is at least wrong "not on first launch" — i.e. it corrects after something (theme change, navigation) forces a re-resolve.
- Dark theme on first launch renders both correctly.
- Both symptoms are accent-resource-driven content (AccentButton background, hyperlink foreground); the Accent *button* in Light rendered correctly in the author's captures. That pattern points at light-theme accent **resource resolution at startup** (resolved lazily/late, corrected by the next theme re-resolution) rather than a paint path or a glyph-antialiasing difference.
- The Windows reference and the measured browser reference (author's machine, Chrome 159 + WARP) both show the correct Light-theme rendering; the author's verification run saw 0 differing pixels.
- So the defect is machine-specific. Root-cause the startup theme-resource resolution for Light accent brushes in the browser backend — first-launch vs post-re-resolve is the key repro axis; do not loosen `image-diff-policy-browser.toml` or regenerate references to hide it.
- This confirms the summary's warning that browser references are machine-specific: the measured-reference gate cannot catch a regression it inherits from the authoring machine. After fixing F1, regenerate the browser reference set through the documented review path on the fixed tree.

**F2 — non-blocking: the browser catalog is very slow.**
- Matches the recorded open finding: about 200 frames/s presented during quiet windows after input, plus a software-raster default backend and a 45 MB `catalog.data` + ~20 MB wasm first load.
- Feed into 10-06 (measure idle CPU after interaction) and reconsider the default backend (`?backend=webgl`) once 10-06 data exists.

The remaining checklist items (text entry, recovery behaviour) were not re-exercised by the owner after F1 surfaced; Task 1 stays open until F1 is fixed and the shell is re-checked.

**Re-check verdict (2026-12-21, owner, own browser, fixed Release build `56ad66d1` at `490deef5`): PASSED.** The Accent button and the "Uno Platform" hyperlink render correctly on first launch in Light theme. F1 is closed. F2 stays deferred to 10-06; F3 (canvas resize) was found during the same session and fixed separately (see the F3 section).

## F1 fix after the failed human check (2026-12-21)

**F1 is fixed at the root.** The defect was deterministic, not a startup race and not machine-specific.

**Reproduction (the owner's browser, headless).** The worktree holds the owner's exact Release package (build `cfc0b5b8`, revision `99599e63`; code-identical to the checkpoint tree — the two later commits are docs only). A scratchpad CDP script (same launch flags and decoder as `tools/wasm/test.mjs`) served it over loopback HTTP to `msedge.exe` headless (Edge 159.0.4402.72), waited for the live shell's settled first-launch Light Buttons page, screenshotted the host region and counted `SystemAccentColorDark1` (0xFF005A9E, the Light `AccentFillColorDefaultBrush` fill, measured in the committed reference) pixels with tolerance 8:
- **Pre-fix: 0 accent-fill pixels** (reference: 1,819). F1 reproduced on the first frame — the Accent button has no fill and the hyperlink foreground is transparent. Evidence: `target/wasm/evidence/f1-repro/edge-first-launch-light-buttons.png`.
- **Post-fix (build `287cdc92`, revision `490deef5`): 1,857 pixels** — the fill paints (the surplus over 1,819 is the NavigationView's selected-item accent, which the page-alone reference does not contain). Evidence: `target/wasm/evidence/f1-repro/edge-post-fix.txt`.

**Root cause.** `BrowserHost::new` (`crates/uno-host-wasm/src/lib.rs:237`) was the only host that created no `SystemSettingsProvider`. `system_resource` (`crates/uno-styling/src/framework_theming.rs:729-734`) resolves nothing when no provider is installed (D-02: the core reads no OS state), and `SystemAccentColor*` has no built-in fallback, so the live browser shell's first launch left the Fluent Light accent brushes (`AccentFillColorDefaultBrush` → `{ThemeResource SystemAccentColorDark1}`, `Common_themeresources_any.xaml`) unresolved — `set_theme_resource_with_scope` recorded them unresolved and the `SolidColorBrush` kept its default (transparent) color. It "corrected itself" only when the Settings page ran `settings::apply` (`apps/catalog/src/settings.rs:106-107`), whose `notify_system_settings_changed` re-resolves the recorded references and writes the accent colors into the theme dictionaries — exactly the owner's "not on first launch". The author's captures never saw it because every one went through the frozen-case path, which applies the case settings before the page loads (`apps/catalog/src/capture.rs:210`). Desktop was unaffected because the Win32 host applies platform settings at init, before `make_app` (`crates/uno-host-win32/src/host.rs:951`), and the headless host installs a fixed light provider in `new` (`crates/uno-host-headless/src/headless_host.rs:411-413`).

**Fix (TDD, commits `da7f3382` RED → `490deef5` GREEN).** `BrowserHost::new` installs `FixedSystemSettings::light()` at creation, the same D-02 step the headless and Win32 hosts already take, so accent resources resolve before any content is built. An app can still replace the provider later (the catalog's Settings page does). Regression test `accent_theme_resources_resolve_before_the_first_frame` (`crates/uno-host-wasm/src/lib.rs`): a live `{ThemeResource SystemAccentColorDark1}` reference on a brush must resolve and paint (0xFF005A9E) through the host's first frame without the test installing a provider. Upstream semantics: `winui@14364e6c src/dxaml/xcp/components/theming/FrameworkTheming.cpp` — the theming seam is host-driven and initialized before content. Desktop behaviour is unchanged (the Win32 host still replaces the provider with the OS-read one at init).

**Verification (final chain rerun on the fixed tree, logs in `target/wasm/evidence/f1-fix/`).**

| Step | Command | Exit | Result |
|---|---|---:|---|
| native | `cargo test --locked -p uno-host-wasm -p uno-host -p uno-dispatch -p uno-gfx-skia` | 0 | 106 passed (105 + the new regression test) |
| gates | `cargo xtask core-purity && cargo xtask skia-gate` | 0 | clean |
| lint | `cargo clippy --locked --workspace --all-targets -- -D warnings` | 0 | clean |
| 10-01 | `link --timeout-ms 90000` | 0 | `LINK_OK assertions=27` (Release rebuilt at `490deef5`) |
| 10-02 | `surface --timeout-ms 300000` | 0 | `SURFACE_OK assertions=156` |
| 10-03 | `pump --timeout-ms 180000` | 0 | `PUMP_OK assertions=70` |
| 10-05-2 offline | `catalog --case artifacts` / `--case reports` | 0 | 24 / 7 assertions |
| **10-05-1** | `catalog --case live --timeout-ms 300000` | **0** | `CATALOG_OK assertions=334` |
| **10-05-2** | `catalog --case pairs --timeout-ms 3600000` | **0** | `CATALOG_OK assertions=562` (oracle 5/5; 65/65 raster and 195/195 WebGL2 browser-reference pairs, 0 differing pixels; 260/260 bounded Windows pairs) |
| 10-04 | `input-fonts --timeout-ms 300000` | 0 | `INPUT-FONTS_OK assertions=268` (after regenerating `desktop-metrics.json` at the fixed revision: `cargo test -p catalog --test browser_metrics`) |

- **Desktop goldens byte-identical:** oracle step 5 `cargo xtask image-diff --all` exit 0 inside the pairs run.
- **Browser references NOT regenerated:** the fix does not change the frozen-case path (the case settings are still applied before the page loads; the only delta is that the same default values now resolve during dictionary install instead of at the case's `apply`). Confirmed empirically by pairs: all 260 browser-reference pairs pass with 0 differing pixels against the committed `tests/golden-browser/` set. No file in `tests/golden/`, `tests/golden-browser/` or any `image-diff-policy*.toml` was touched.
- The first `input-fonts` run failed its `fonts.desktop_same_revision` control because `target/wasm/evidence/input-fonts/desktop-metrics.json` was stale from the author's `99599e63` chain; regenerating it with `browser_metrics` on the fixed tree (3 passed) resolved it. Not a code defect.

**Task 1's F1 finding is closed by the owner's re-check** (fixed Release build `56ad66d1` at `490deef5`: the Accent button and hyperlink render correctly on first launch in Light theme). F2 (slowness) stays deferred to 10-06. F3, found in the same re-check, is fixed below and awaits its own owner re-check.

## F3 fix after the owner's re-check (2026-12-21)

**F3 (non-blocking, fixed on request): the browser canvas never resized.** The owner saw the 1024x720 content stuck at the top-left of a larger window: `surface.js` called `Module._uno_resize(1024, 720, dpr)` exactly once with hardcoded dimensions, and nothing called it again on a window resize or DPR change — even though `BrowserHost::resize` (`crates/uno-host-wasm/src/lib.rs:366-380`) fully supports it (sets the content-root size and rasterization scale, reallocates the backing store, asks for a frame).

**Fix (TDD, RED `9ce9b579` → GREEN `93665b7a` + follow-ups `09d1ebba`, `d8fc805f`).**
- `apps/catalog/web/index.html`: `#uno-host` and `#uno-canvas` fill the window instead of the fixed 1024x720 box.
- `apps/catalog/web/surface.js`: `requery()` reads the host element's CSS size as well as the DPR and owns the one `_uno_resize` call with the actual viewport DIPs. A `ResizeObserver` on the host element (window `resize` fallback) drives it; the existing resolution `matchMedia` stays for real-browser DPR changes; and a per-frame DPR check is the safety net — measured: under CDP `Emulation.setDeviceMetricsOverride` a deviceScaleFactor-only change fires **neither** the media query nor the observer, so the check on every presented frame is what makes DPR changes observable under emulation (in a real browser a DPR change is paired with a resize event the observer catches). No timers are added (the `visibility.surface_adds_no_timer` grep still passes).
- **Case captures stay pinned (the critical constraint):** `--case` mode (detected from `Module.arguments`) keeps the frozen 1024x720 window — no observer is installed and the host element is pinned back to the fixed 1024x720 CSS box. The first pairs run caught why pinning the element matters: with only the observer skipped, the 100%-sized element CSS-stretched the 1024x720 case canvas over the 1100x800 viewport and the visible-case check failed with 35,371/737,280 differing pixels; after the element pin it is 0 (verified directly on `catalog-buttons-dark-ts100-100` before the rerun).
- **Runner viewports:** surface, pump's DPR step, input-fonts and link pin their CDP viewport to the fixed 1024x720 window their assertions describe; the live catalog run keeps the 1100x800 viewport (the shell now renders responsively at 1100x800) and its boot check asserts the frame matches the page viewport at the current DPR instead of the old fixed size. The live target-point bounds check now uses the page viewport (the Settings item legitimately lands at y=776 in the taller window; the first live run failed the old `y < 720` bound).

**Verification (final tree `d8fc805f`; logs in `target/wasm/evidence/f1-fix/`).** No Rust source changed for F3, so the F1 chain's native suites (106 passed), `core-purity`/`skia-gate` and workspace clippy results remain valid for this tree. The only page change after the link/pump/input-fonts/live runs is the case-mode pin, dead code in those modes, so their results stand; surface and pairs were rerun fresh.

| Step | Command | Exit | Result |
|---|---|---:|---|
| RED | `surface --case resize` (pre-fix page) | 1 | `resize.viewport_follows` FAIL: the frame stays 1024x720 after a viewport change (`surface-red.log`) |
| surface | `surface --timeout-ms 300000` | 0 | `SURFACE_OK assertions=168` (156 existing + 12 new; all seven prior cases unchanged at the pinned viewport) |
| 10-01 | `link --timeout-ms 90000` | 0 | `LINK_OK assertions=27` |
| 10-03 | `pump --timeout-ms 180000` | 0 | `PUMP_OK assertions=70` (DPR step pinned to 1024x720) |
| 10-04 | `input-fonts --timeout-ms 300000` | 0 | `INPUT-FONTS_OK assertions=268` (desktop-metrics regenerated at the moving revision, as before) |
| 10-05-2 offline | `catalog --case artifacts` / `--case reports` | 0 | 24 / 7 assertions |
| **10-05-1** | `catalog --case live --timeout-ms 300000` | **0** | `CATALOG_OK assertions=334` (after the target-bounds fix; the responsive shell renders at 1100x800) |
| **10-05-2** | `catalog --case pairs --timeout-ms 3600000` | **0** | `CATALOG_OK assertions=562` — oracle 5/5 (incl. `image-diff --all`: Desktop goldens byte-identical), every visible-case check 0 differing pixels, 65/65 raster and 195/195 WebGL2 browser-reference pairs byte-identical, 260/260 bounded Windows pairs |

- **Browser references NOT regenerated:** the frozen-case capture path is byte-identical (all 260 reference pairs pass with 0 differing pixels), so no review-path regeneration is needed. No golden, reference or policy file was touched.
- **F1 re-confirmed on the F3 Release package** (build `b893a1f4`): first-launch Light accent fill present — 1,857 accent-fill pixels in Edge 159 headless (`target/wasm/evidence/f1-repro/edge-post-f3.txt`).

**Remaining for the owner's re-check:** the responsive window itself (resize the browser window, move it across monitors of different DPR, zoom), plus the Task 1 checklist items and F2 (slowness, deferred to 10-06). The CI Playwright engines replay the recorded live points at the same 1100x800 viewport, so the recorded coordinates remain valid there.

## Known Stubs

None. Diagnostic code paths (`--scene`, `--case`, `uno_shell_*`, `uno_case_*`) exist only in `browser-diagnostic` builds, and Release refuses them at build time.

## Threat Flags

None beyond the plan's register:
- **T-10-13:** the transfer is bound to run, SHA, source digest, policies, fonts, PNG and sidecar digests and the exclusions; missing, extra, duplicate, unsafe and stale inputs are refused.
- **T-10-14:** diagnostic entry points are excluded from Release at build and checked by `live`; `--case` accepts only exact matrix keys.
- **T-10-15:** reports correlate the actual backend, per-engine counts and negative controls.
- **T-10-SC:** Playwright is pinned exactly, with lock integrity, signature and provenance checks and revision checks, and is CI-only.
- **CI surface:** the new `wasm-browser` job holds `actions: read` and `contents: read` and uses the run token only to read this run's artifact.

## Self-Check: PASSED

- Files exist:
  - `apps/catalog/src/{browser.rs,capture.rs}`
  - `tools/wasm/scenarios/catalog.mjs`
  - `tools/wasm/{playwright.mjs,package.json,package-lock.json}`
  - `tools/wasm/scenarios/browser-refs.mjs`, `image-diff-policy-browser.toml`, `tests/golden-browser/manifest.json` (and 260 LFS PNGs, 130 sidecars)
  - F1 evidence: `target/wasm/evidence/f1-repro/edge-first-launch-light-buttons.png`, `target/wasm/evidence/f1-repro/edge-post-fix.txt`, chain logs in `target/wasm/evidence/f1-fix/`
  - F3 evidence: `target/wasm/evidence/f1-fix/surface-red.log` (RED), `surface-final.log`, `live-f3b.log`, `pairs-f3b.log`
- Commits `987395df`, `6205a41e`, `4aeda8be`, `be4808c0`, `33d7a389`, `5c0cacd1`, `6dc3027e`, `ea411816`, `98152b0f`, `e57ccd25`, `f853c4c0`, `4b900092`, `99599e63`, `0de0a96e`, `97cfab14`, `86c6a72c`, `da7f3382`, `490deef5`, `5b77e5d4`, `9ce9b579`, `93665b7a`, `09d1ebba` and `d8fc805f` are ancestors of HEAD (`git rev-list --count 40ff9c88..d8fc805f` = 24).

---
phase: 10-webassembly-host
plan: 04
status: complete
subsystem: wasm-host
tags: [wasm, browser, input, ime, clipboard, fonts, typography, cdp, skia]
requires:
  - phase: 10-webassembly-host
    provides: 10-01 export contract v1 and packages, 10-02 surface.js (single rAF owner), 10-03 pump.js (wake, timers)
provides:
  - crates/uno-host-wasm/src/input.rs (validated pointer, wheel, key, window, text, composition and clipboard boundary, browser HostServices)
  - apps/catalog/web/input.js (DOM capture, hidden caret textarea, composition and trusted clipboard bridge)
  - crates/uno-host-wasm/src/assets.rs (committed font set and package images, SHA-256 verified before first layout, manifest-only ms-appx lookups, next-pump image completion)
  - crates/uno-host-wasm/src/corpus.rs (shared typography metrics export, `corpus` feature)
  - apps/catalog/tests/browser_metrics.rs (SHA-tagged Desktop metrics export)
  - tools/wasm/scenarios/input-fonts.mjs (routing, editing, fonts)
affects: [10-05, 10-06, 10-07]
tech-stack:
  added: []
  patterns: [host services record state the page applies after each module call, one owned scrubbed UTF-16 staging buffer, one-event clipboard scope, Emscripten preload package verified by SHA-256 at startup, one metrics exporter run on both sides with exact JSON equality]
key-files:
  created:
    - crates/uno-host-wasm/src/input.rs
    - crates/uno-host-wasm/src/assets.rs
    - crates/uno-host-wasm/src/corpus.rs
    - crates/uno-host-wasm/tests/input.rs
    - crates/uno-host-wasm/tests/editing.rs
    - apps/catalog/web/input.js
    - apps/catalog/tests/browser_metrics.rs
    - tools/wasm/scenarios/input-fonts.mjs
  modified:
    - crates/uno-host-wasm/src/lib.rs
    - crates/uno-host-wasm/Cargo.toml
    - crates/uno-gfx-skia/src/skia_font.rs
    - crates/uno-gfx-skia/src/skia_handles.rs
    - apps/catalog/src/main.rs
    - apps/catalog/Cargo.toml
    - tools/wasm/build.ps1
    - tools/wasm/test.mjs
    - tools/wasm/scenarios/surface.mjs
    - Cargo.lock
key-decisions:
  - "Timer clock (10-03 carry-forward): BrowserHost::input advances the dispatcher clock to the event's time and pumps due work before routing, so timers started by input count from the input."
  - "Glyph advances (10-01 carry-forward): the browser's FreeType scaler rounds hinted advances under Skia's default kNormal hinting; Windows' DirectWrite scaler reports design advances. SkiaFont now sets linear metrics, so both report 23.328125/19.625/19.25. Desktop Buttons and TextInput captures are byte-identical before and after."
  - "Pointer, key and text input each request one frame (the core reports no render invalidation); frames continue while storyboards or brush transitions run; window activation alone requests none."
  - "Text crosses only through a hidden textarea: non-composed beforeinput insertText becomes one Character, composition events become Start/Update and exactly one Commit or Cancel; the trailing input event is ignored, so both final orders commit once. A composition still open at blur is cancelled; Chrome itself commits it on blur, and that single commit is forwarded."
  - "Clipboard: Ctrl+C/X/V keydowns are not routed; the trusted copy/cut/paste event runs the Ctrl command inside a one-event clipboard scope. Outside a scope the host clipboard is empty and writes are dropped, so the core's older local clipboard is never pasted from a denied event."
  - "Fonts ship as an Emscripten preload package (catalog.data, 45,187,959 bytes): the eight committed faces plus three package images, read once into module-lifetime bytes. Startup verifies every face's SHA-256 before layout; build.ps1 reads the same list and hashes from assets.rs."
  - "The shared metrics exporter is a `corpus` feature of uno-host-wasm, used by the catalog Desktop test as a workspace dev-dependency instead of a #[path] import (it needs serde_json, which stays out of the Release graph)."
requirements-completed: [APP-06]
completed: 2026-12-21
duration: 74 min
actuals:
  tokens: 38500
  tasks: 3
  commits: 7
plan_head_before: 928a9dfd260f8ed58260970986b21a1b166c5bb8
plan_head_after: ae442383a33bd4ca99c33936c222381c82104fcd
coverage:
  - id: D1
    description: "Mouse, touch and pen taps click a real Fluent Button once each and paint; capture survives an outside drag and releases; touch cancel releases without a click; the wheel scrolls in the DOM direction; Tab/Shift+Tab move focus; repeat routes; browser shortcuts stay with the browser; invalid packets change nothing — raster and WebGL2 at DPR 1 and 2, natural and offset/scaled host rects"
    requirement: "APP-06"
    verification:
      - kind: e2e
        ref: "node tools/wasm/test.mjs input-fonts --case routing --timeout-ms 240000"
        status: pass
      - kind: integration
        ref: "crates/uno-host-wasm/tests/input.rs"
        status: pass
    human_judgment: false
  - id: D2
    description: "Plain text, a typed key, emoji and IME composition insert once; cancel and blur close compositions once; both final event orders commit once; malformed, oversized and lone-surrogate transfers are refused; trusted copy/cut/paste through one event-scoped buffer; denied, untrusted and focus-elsewhere pastes change nothing; no payload in the console — raster and WebGL2"
    requirement: "APP-06"
    verification:
      - kind: e2e
        ref: "node tools/wasm/test.mjs input-fonts --case editing --timeout-ms 240000"
        status: pass
      - kind: integration
        ref: "crates/uno-host-wasm/tests/editing.rs"
        status: pass
    human_judgment: false
  - id: D3
    description: "Committed font package: eight faces verified by SHA-256 before layout, missing or corrupt faces rejected, manifest accounts for every shipped byte; browser shaping (40 cases), layout (80), baselines, Skia metrics, Fluent symbols and fallback equal the Desktop export exactly, three repeats each, raster and WebGL2 at DPR 1 and 2"
    requirement: "APP-06"
    verification:
      - kind: unit
        ref: "timeout -k 30s 1200s cargo test --locked -p uno-text --test shaping_corpus --test corpus_metrics"
        status: pass
      - kind: integration
        ref: "timeout -k 30s 1200s cargo test --locked -p catalog --test browser_metrics"
        status: pass
      - kind: e2e
        ref: "node tools/wasm/test.mjs input-fonts --timeout-ms 300000"
        status: pass
    human_judgment: false
  - id: D4
    description: "Physical IME candidate placement, commit, cancel and blur at two scales, and real OS clipboard allow/deny prompts (the plan's human-check)"
    requirement: "APP-06"
    verification: []
    human_judgment: true
    rationale: "Not run: needs a physical IME and OS clipboard prompts; headless Chrome uses CDP IME and its own in-process clipboard."
---

# Phase 10 Plan 04: Browser input, text and committed fonts summary

**DOM pointer, wheel, keyboard, IME and clipboard events now operate real Fluent controls in the browser exactly once, through a validated boundary, on raster and WebGL2 at DPR 1 and 2. The browser ships the committed Desktop font set, checks every face's SHA-256 before the first layout, and its shaping, layout, baselines, Skia metrics, symbols and fallback equal the Desktop export byte for byte.**

The 10-01 glyph-advance finding is fixed at its cause: FreeType's hinted advances in the browser versus DirectWrite's design advances on Windows. Skia fonts now use linear metrics, and the Desktop captures are unchanged. The 10-03 timer-clock finding is also fixed: input advances the dispatcher clock to the event time before routing.

APP-06 is copied from the plan's frontmatter as the workflow requires. It is shared with 10-05 through 10-07, and the ready-ids gate holds it until those plans finish.

## Revision and commits

| Commit | Task | Message |
|---|---|---|
| `958947ff` | 10-04-1 RED | test(10-04): add failing browser input boundary tests |
| `7e48b3b4` | 10-04-1 GREEN (tracer) | feat(10-04): route DOM pointer, wheel and key input into real controls |
| `9f767326` | 10-04-2 RED | test(10-04): add failing composition, text and clipboard boundary tests |
| `587262c5` | 10-04-2 GREEN | feat(10-04): commit composition, text and clipboard commands exactly once |
| `a5ff8c91` | 10-04-3 RED | test(10-04): add failing committed-font and Desktop metrics export tests |
| `b2af450c` | 10-04-3 GREEN | feat(10-04): ship the committed Desktop font set and match Desktop typography exactly |
| `ae442383` | deviation | test(10-04): accept the frame-time loss report in the surface loss cycle |

Base `928a9dfd`. All final evidence was rerun on the clean tree at `ae442383`.

## Verification (final runs at ae442383, Windows 11, Git Bash, Chrome 159 headless=new)

Environment:
- `PATH="$HOME/.cargo/bin:$PATH"`.
- `UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`, the main checkout's verified Desktop DLL, as in 10-01 to 10-03.
- LFS fonts and images were materialized; `build.ps1` refuses git-lfs pointers.

| Row | Command | Exit | Elapsed | Result |
|---|---|---:|---:|---|
| 10-04-1 | `node tools/wasm/test.mjs input-fonts --case routing --timeout-ms 240000` | 0 | 150 s (Diagnostic rebuild) | `INPUT-FONTS_OK assertions=174` |
| 10-04-1 (joined) | `node tools/wasm/test.mjs surface --timeout-ms 300000` | 0 | 15 s | `SURFACE_OK assertions=156` |
| 10-04-1 (joined) | `node tools/wasm/test.mjs pump --timeout-ms 180000` | 0 | 7 s | `PUMP_OK assertions=70` |
| 10-04-2 | `node tools/wasm/test.mjs input-fonts --case editing --timeout-ms 240000` | 0 | 4 s | `INPUT-FONTS_OK assertions=64` |
| 10-04-3 | `timeout -k 30s 1200s cargo test --locked -p uno-text --test shaping_corpus --test corpus_metrics` | 0 | 1 s (warm) | 2 + 2 passed |
| 10-04-3 | `timeout -k 30s 1200s cargo test --locked -p catalog --test browser_metrics` | 0 | 7 s | 3 passed; Desktop export written |
| 10-04-3 | `node tools/wasm/test.mjs input-fonts --timeout-ms 300000` (all three cases) | 0 | 29 s | `INPUT-FONTS_OK assertions=268` |
| regression | `node tools/wasm/test.mjs link --timeout-ms 90000` | 0 | 120 s (Release rebuild) | `LINK_OK assertions=27` |
| native | `timeout -k 30s 1200s cargo test --locked -p uno-host-wasm -p uno-host -p uno-dispatch -p uno-gfx-skia` | 0 | 2 s (warm) | all passed (uno-host-wasm: 10 lib, 7 editing, 10 input) |
| lint | `cargo clippy --locked --workspace --all-targets -- -D warnings` | 0 | warm | clean |
| gates | `cargo xtask core-purity`, `cargo xtask skia-gate` | 0, 0 | <1 s | clean |

Also run during the work:
- `cargo clippy -p uno-host-wasm --all-targets --features diagnostic -D warnings`: clean.
- The Desktop captures `cargo run -p catalog -- --headless … --page Buttons` and `--page TextInput` were taken before and after the linear-metrics change and are byte-identical:
  - Buttons: SHA-256 `b165702c…76fc`, the 10-01 value.
  - TextInput: `826d2e5c…1dff`.

Evidence, gitignored, under `target/wasm/evidence/`:
- `input-fonts/report.json`
- `input-fonts/desktop-metrics.json`, tagged with revision `ae442383` and metrics SHA-256 `1d3bb74c…d743`
- `surface/`, `pump/`, `link/`

Packages:
- Diagnostic build `4ba35500…`: Wasm 19,934,517 bytes.
- Release build `28e2d421…`, revision `ae442383`:
  - `catalog.wasm` 12,383,401 bytes.
  - `catalog.data` 45,187,959 bytes.
  - `input.js` 15,478 bytes.
  - `optional_scripts` = surface.js, pump.js, input.js.

**First full run (`b2af450c`), recorded honestly:** `surface` failed once, on `loss.diagnostics` (see deviation 4). `link` failed `package.same_build` because I edited `surface.mjs` while the Release build was running. Both passed on the final tree.

### TDD gate compliance

Each task has a separate `test(...)` commit before its `feat(...)` commit. RED was captured as JUnit with `cargo +nightly-2026-11-07 test … -- -Z unstable-options --format junit` and classified with `gsd_run check tdd-red-evidence`; all three verdicts were `RED_EVIDENCE_OK`. Records are in `.gsd/tdd-evidence/10-04/`, which is ignored.

| RED | Target | Semantic assessment |
|---|---|---|
| red-1 | `mouse_pen_and_touch_taps_click_once_each` (10 tests) | All compiled, ran and failed in their bodies: the stub refused every packet. |
| red-2 | `composition_commits_once_and_cancel_changes_nothing` (7 tests) | All failed on value, IME and clipboard assertions against the stub. |
| red-3 | `the_committed_set_is_complete_and_any_missing_or_corrupt_face_is_rejected` (3 tests) | All failed on planned assertions: empty set, zero digest, empty export. |

Tracer gate (10-04-1): its `<verify>` (routing, surface, pump) was rerun on the task 1 tree before task 2 started, and all three passed.

### Task 10-04-1: routing, four cells

The four cells are raster@1, raster@2, webgl@1 and webgl@2. Each cell runs twice: once with the host at its natural rect, and once with the host offset by 37/23 CSS px and scaled to 0.75 by a CSS transform.

Each layout asserts:
- **Taps.** Mouse, touch and pen each produce exactly one Click, one capture and one release, and a new presented frame.
- **Capture outside.** Capture is held through a move outside the host: both the DOM `hasPointerCapture` and the core request.
- **Outside release.** Releasing outside releases capture; no `lostpointercapture` fallback is needed.
- **Touch cancel.** Cancelling a touch releases capture with no click.
- **Wheel.** The wheel scrolls down for positive `deltaY` and back up.
- **Focus.** Tab goes from DiagButton to DiagText, and Shift+Tab goes back.
- **Repeat.** A repeated keydown routes once per event.
- **Shortcuts.** F12 is never sent to the core.

Each cell also checks invalid packets. 16 of them are refused with `-1` and change nothing: clicks, focus, scroll and capture stay the same, and refusals are counted. They are:
- an unknown kind or device;
- NaN or ∞ coordinates;
- pressure 7, twist 400, or unknown button bits;
- a bad wheel delta mode, or a NaN wheel delta;
- a NaN or negative time;
- key 0, key 300, a wrong key kind, or bad modifiers;
- a bad window kind.

Native tests (`tests/input.rs`) check:
- the field mapping (flags, update kind, Win32 wheel signs);
- 15 malformed pointer packets and 5 malformed key packets;
- one click per device;
- the capture and cancel pairs;
- wheel direction, Tab order, and rejection of a bad time.

### Task 10-04-2: editing, both renderers

Event counts per renderer (redacted, identical for raster and WebGL2):

| Counter | Count |
|---|---:|
| chars | 3 |
| starts | 5 |
| updates | 8 |
| commits | 4 |
| cancels | 1 |
| copies | 1 |
| cuts | 1 |
| pastes | 2 |
| denied | 3 |
| untrusted | 1 |
| clipboardKeys | 4 |

The scenario asserts:
- **Focus.** Focus came from a user gesture, so the textarea is the active element and the IME is enabled.
- **Plain text and keys.** `Input.insertText` inserted once. A typed key (keydown routed, character via beforeinput) inserted once. An emoji inserted once.
- **Composition.** Text stays uncommitted while the composition is open. Exactly one start and one commit happen. The IME generation advances as the caret moves.
- **Cancel.** An emptied composition cancels with the text unchanged.
- **Blur.** Blur closes the open composition exactly once. Chrome commits it, recorded as `browser-commit`.
- **Event orders.** Both synthetic final orders (compositionend then input, and input then compositionend) commit exactly once.
- **Malformed input.** All of these are refused with no change:
  - a mismatched length, a lone surrogate, a caret past the end, or a caret that splits a pair;
  - a bad kind or time, or an empty character;
  - a staging buffer over 1 MiB, or a paste over 1 MiB;
  - copy with staged text, or an unknown command.
- **Clipboard.**
  - Ctrl+A selects all. Copy keeps the text. Cut removes it and paste restores it.
  - Copy and paste use Chrome's own headless clipboard. I checked separately that the OS clipboard was not touched.
  - Pastes that are denied (no `text/plain`, or no `clipboardData`), a cut whose preflight fails, and an untrusted synthetic paste are counted and change neither the value nor the selection. This holds even though the core still has the earlier copy in its local clipboard.
  - A paste while the Button has focus leaves the text unchanged.
- **No payloads.** No text payload appears in any console line.

### Task 10-04-3: fonts

- **Package.** `build.ps1` reads the face list and SHA-256s from `assets.rs`. It refuses LFS pointers and hash mismatches, and preloads everything under `/package`:
  - Open Sans;
  - Noto Sans, Arabic, Devanagari, SC-VF, Thai and Color Emoji;
  - `Uno.Fonts.Fluent/Fonts/uno-fluentui-assets.ttf`;
  - three package images.
- **Manifest and notices.**
  - The manifest lists `data_files` and `package_files` (path, source, bytes, SHA-256).
  - The runner checks that the 8 faces match the Desktop export's `fonts` section and that the listed bytes sum to the size of `catalog.data`.
  - `NOTICES.txt` adds the six Noto OFL texts and the Uno.Fonts.Fluent Apache-2.0 statement.
- **Startup.** `assets::install_from_fs` verifies all eight faces, then installs the provider and `FontSource::committed` with the seven text faces in the headless host's order. Only then does the scene lay out.
- **Exact equality.** At raster and WebGL2 × DPR 1 and 2, with 3 repeats each, the browser JSON equals the Desktop JSON exactly. It covers:
  - fonts: 8 faces;
  - shaping: 40 cases;
  - layout: 80 entries;
  - Skia metrics: 7 faces;
  - symbols: 5 glyphs;
  - fallback: 6 entries.

  The same export over the app's live, warm font state also showed zero deltas in all four cells.
- **Controls.**
  - Native: removing any one of the 8 faces is rejected with `FONT_MISSING <path>`. A corrupt or empty face is rejected. A missing package directory fails before anything is installed.
  - Browser: a package copy with one byte flipped inside Open Sans (located from the packager metadata) logs `catalog: assets: FONT_HASH_MISMATCH Fonts/OpenSans-Regular.ttf …` and presents 0 frames at width 0.
- **Lookups.** Only exact manifest entries resolve. A listed scale-150 variant resolves; an unlisted scale-200 variant, `..` (raw or `%2e%2e`), `%2F` and `%5C`, an external `https://` URL, a host, and a drive path do not.
- **Image requests** complete on the next dispatcher pump, never inside the request, and only once.

How the remaining differences were diagnosed (raw deltas, no tolerance changed):
- **Open Sans 32 "Uno" advances.** Browser `[23, 20, 19]` against Desktop `[23.328125, 19.625, 19.25]`: FreeType rounds hinted advances. Fixed with linear metrics.
- **Six lone-surrogate layout entries.** Line height differed by 0.0029, and `high-between` width by 0.125. The cause was the first Desktop export: it ran without the package, so U+FFFD resolved the `ms-appx:///…uno-fluentui-assets.ttf` family to Open Sans through the default chain. The real Desktop hosts and the browser resolve the Fluent font and fall back to Noto Sans. The Desktop test now uses the headless host's own `install_committed_fonts` and `install_package_loader`.

## Deviations from Plan

### Auto-fixed issues

**1. [Rule 1 - Bug] Input produced no frame**
- **Found during:** Task 1.
- **Issue:** Visual-state changes such as pressed, focus and pointer-over do not dirty layout, and the core reports no render invalidation. A tap changed state but never presented.
- **Fix:**
  - `input()` raises the frame signal for pointer, key and text events.
  - `frame()` keeps requesting frames while `has_active_timelines` or brush transitions are running.
  - `uno-anim` is a new workspace dependency of uno-host-wasm.
  - There is a `ponytail:` note to switch to render invalidation when the core reports it.
- **Commit:** `7e48b3b4`.

**2. [Rule 1 - Bug] Window activation broke the pump's one-frame resume**
- **Found during:** Task 1, the pump rerun.
- **Issue:** `bringToFront` fires window `focus`, which became Activated and then an extra frame (`visibility.one_fresh_frame` saw 2 frames).
- **Fix:** Activated and Deactivated only request a frame when the tree needs one.
- **Commit:** `7e48b3b4`.

**3. [Rule 1 - Bug] The Desktop export did not use the Desktop environment**
- **Found during:** Task 3.
- **Issue:** See the lone-surrogate diagnosis above.
- **Fix:** Use the headless host's fonts and package root.
- **Commit:** `b2af450c`.

**4. [Rule 1 - Test race] surface `loss.diagnostics`**
- **Found during:** the final run.
- **Issue:** One run reported a loss as `WebGL frame failed: the WebGL context is lost`. A rAF frame met the lost context before `webglcontextlost` was dispatched, which is the designed fallback path in 10-02.
- **Fix:** The assertion still requires exactly two loss reports and now accepts both wordings.
- **Files:** `tools/wasm/scenarios/surface.mjs` (10-02's file).
- **Commit:** `ae442383`.

**5. [Rule 3 - Blocking] Files outside `files_modified`**
- `crates/uno-host-wasm/Cargo.toml`:
  - adds `uno-anim`;
  - adds dev-dependencies `uno-meta`, `uno-styling`, `uno-theme-fluent` and `uno-xaml`;
  - adds a `corpus` feature with optional `serde_json`; `diagnostic` implies `corpus`.
- `Cargo.lock`: dependency lists only. No new package; all are workspace crates or already-locked crates.
- `crates/uno-host-wasm/src/corpus.rs`, `tests/input.rs` and `tests/editing.rs`.
- `crates/uno-gfx-skia/src/skia_font.rs` and `skia_handles.rs`: the linear-metrics fix.
- `apps/catalog/Cargo.toml`: non-Emscripten dev-dependencies `uno-host-wasm` (feature `corpus`), `uno-gfx` and `uno-gfx-skia`; the last two were previously Windows-only.
- `tools/wasm/test.mjs`: `data_files` in the package allow-list, and the `.data` MIME type.

### Design choices within the plan's latitude

- **Corpus fixture location.** It is in `corpus.rs` behind the `corpus` feature and shared through a workspace dev-dependency, not a `#[path]` import of `assets.rs`. This keeps `serde_json` out of the Release graph.
- **Package delivery.** Fonts and images use Emscripten `--preload-file` (`catalog.data`), not `include_bytes!`. That makes a runtime hash check and a missing or corrupt face control possible, and keeps the Wasm small: Release Wasm went from 12,485,339 to 12,383,401 bytes because Open Sans is no longer embedded.
- **Diagnostic scene.**
  - It gains the Fluent theme, a Button (560,380 160×40), a TextBox (560,440 300×36) and a ScrollViewer (560,500 300×150, content 900 high) in the green quadrant, clear of every surface probe.
  - It adds diagnostic exports: `uno_diag_clicks`, `_focus`, `_scroll`, `_text_len`, `_text_hash`, `_selection`, `_metrics`.
  - The text is read only as a length and a hash, never logged.
- **Release scene.** It is unchanged: it still sets the JPEG from embedded bytes. Browser image loading through the new package loader is proven natively only (see Outstanding).

## Findings for later plans

- **Edging (10-05 goldens).** `SkiaFont` uses `ANTIALIAS` edging only under `cfg!(windows)`, so the browser draws text with `SUBPIXEL_ANTIALIAS`, like Linux Desktop. Pixel parity with Windows Desktop goldens will differ at text edges.
- **Core gaps (not the host):**
  - Button `IsPressed` is not tracked during captured moves (`button.rs`, deviation 06-09), so a release outside still clicks. This is recorded per cell and not asserted.
  - The Fluent TextBox reports the fallback IME caret (0, 0, 1, 1) from `on_caret_rect`. The textarea is placed where the core says, so candidate windows open at the window origin until the core reports a real caret.
- **Wheel under DPR emulation.** With CDP's DPR-2 emulation, the DOM `deltaY` is half of the requested value (60 instead of 120), so the scroll is half as far. This comes from the browser emulation; the host's mapping is consistent.
- **Toolbar clipboard not implemented.** The async `navigator.clipboard` path for toolbar actions, with re-checks before a queued completion, is not implemented: there is no toolbar in scope. 10-05's catalog shell needs it for any toolbar or context-menu copy and paste. The core's context-menu paste outside a trusted event currently reads only the core's local clipboard.
- **Size (10-06).**
  - Release now ships 45,187,959 bytes of `catalog.data`: the CJK variable face is 17.8 MB and Color Emoji is 25.3 MB.
  - The Diagnostic Wasm is about 19.9 MB because the Fluent theme and XAML loader are in the scene.

## Outstanding and not verified

- **Human check:** physical IME (candidate placement, commit, cancel and blur at two scales) and real OS clipboard allow and deny prompts. Not run.
- **Not run:** Ubuntu/Linux, Firefox and WebKit, and the plan's required Ubuntu export of the same Desktop metrics.
- **Images:** loading through `ms-appx` in the browser (next-pump completion, scale variants) is verified natively only.
- **Async clipboard:** the toolbar path is not implemented (see Findings).

## Known Stubs

None. The diagnostic exports and the Fluent controls exist only in Diagnostic packages; `build.ps1` rejects `uno_diag_` in Release glue.

## Threat Flags

None beyond the plan's register:
- **T-10-10:** every DOM field, ID, enum, UTF-16 range and coordinate is validated; staging is bounded and owned.
- **T-10-11:** clipboard access needs a trusted event and a one-event scope; buffers are scrubbed; stale and denied completions are refused; no payload is logged.
- **T-10-12:** lookups resolve only exact manifest entries, after URI checks.
- **T-10-SC:** no package was added.

## Self-Check: PASSED

- Created files exist:
  - `crates/uno-host-wasm/src/{input.rs,assets.rs,corpus.rs}`
  - `crates/uno-host-wasm/tests/{input.rs,editing.rs}`
  - `apps/catalog/web/input.js`
  - `apps/catalog/tests/browser_metrics.rs`
  - `tools/wasm/scenarios/input-fonts.mjs`
- Commits `958947ff`, `7e48b3b4`, `9f767326`, `587262c5`, `a5ff8c91`, `b2af450c` and `ae442383` are ancestors of HEAD (`git rev-list --count 928a9dfd..ae442383` = 7).

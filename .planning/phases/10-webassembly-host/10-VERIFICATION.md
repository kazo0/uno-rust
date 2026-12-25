---
phase: 10-webassembly-host
verified: 2026-12-25T15:50:00Z
revision: dcb05cf0
source_revision: 8827d295c0d1b25df3f8b523db60e58d553f4bdb
status: passed
score: 3/4 roadmap success criteria verified
covered_files: [".github/workflows/ci.yml",".github/workflows/wasm-dotnet.yml",".planning/phases/10-webassembly-host/10-01-PLAN.md",".planning/phases/10-webassembly-host/10-01-SUMMARY.md",".planning/phases/10-webassembly-host/10-02-PLAN.md",".planning/phases/10-webassembly-host/10-02-SUMMARY.md",".planning/phases/10-webassembly-host/10-03-PLAN.md",".planning/phases/10-webassembly-host/10-03-SUMMARY.md",".planning/phases/10-webassembly-host/10-04-PLAN.md",".planning/phases/10-webassembly-host/10-04-SUMMARY.md",".planning/phases/10-webassembly-host/10-05-PLAN.md",".planning/phases/10-webassembly-host/10-05-SUMMARY.md",".planning/phases/10-webassembly-host/10-06-PLAN.md",".planning/phases/10-webassembly-host/10-06-SUMMARY.md",".planning/phases/10-webassembly-host/10-07-PLAN.md",".planning/phases/10-webassembly-host/10-07-SUMMARY.md",".planning/phases/10-webassembly-host/10-08-PLAN.md",".planning/phases/10-webassembly-host/10-08-SUMMARY.md",".planning/phases/10-webassembly-host/10-09-PLAN.md",".planning/phases/10-webassembly-host/10-09-SUMMARY.md",".planning/phases/10-webassembly-host/10-10-PLAN.md",".planning/phases/10-webassembly-host/10-10-SUMMARY.md",".planning/phases/10-webassembly-host/10-11-PLAN.md",".planning/phases/10-webassembly-host/10-11-SUMMARY.md",".planning/phases/10-webassembly-host/10-12-PLAN.md",".planning/phases/10-webassembly-host/10-12-SUMMARY.md",".planning/phases/10-webassembly-host/10-13-PLAN.md",".planning/phases/10-webassembly-host/10-13-SUMMARY.md","Cargo.lock","TOOLCHAIN.md","apps/catalog/Cargo.toml","apps/catalog/src/browser.rs","apps/catalog/src/capture.rs","apps/catalog/src/main.rs","apps/catalog/src/settings.rs","apps/catalog/tests/browser_metrics.rs","apps/catalog/tests/catalog_focus.rs","apps/catalog/tests/catalog_pages.rs","apps/catalog/tests/goldens_catalog.rs","apps/catalog/web/index.html","apps/catalog/web/input.js","apps/catalog/web/pump.js","apps/catalog/web/surface.js","baseline/results.json","crates/uno-element/src/composition_target.rs","crates/uno-element/src/text_editing/text_box.rs","crates/uno-element/src/text_input.rs","crates/uno-gfx-skia/Cargo.toml","crates/uno-gfx-skia/src/lib.rs","crates/uno-gfx-skia/src/skia_drawing_session.rs","crates/uno-gfx-skia/src/skia_font.rs","crates/uno-gfx-skia/src/skia_font_provider.rs","crates/uno-gfx-skia/src/skia_gl_target.rs","crates/uno-gfx-skia/src/skia_handles.rs","crates/uno-host-wasm/Cargo.toml","crates/uno-host-wasm/src/assets.rs","crates/uno-host-wasm/src/bin/adapter_smoke.rs","crates/uno-host-wasm/src/corpus.rs","crates/uno-host-wasm/src/input.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-wasm/tests/editing.rs","crates/uno-host-wasm/tests/input.rs","crates/uno-host-win32/src/host.rs","crates/uno-props/src/visual_sync.rs","crates/uno-styling/src/framework_theming.rs","docs/adr/0002-wasm-scope.md","image-diff-policy-browser.toml","image-diff-policy-gl.toml","image-diff-policy.toml","tests/golden-browser-linux/manifest.json","tests/golden-browser/manifest.json","tools/wasm/build.ps1","tools/wasm/check-dotnet.ps1","tools/wasm/dotnet/Host.csproj","tools/wasm/dotnet/Program.cs","tools/wasm/dotnet/wwwroot/index.html","tools/wasm/dotnet/wwwroot/main.js","tools/wasm/package-lock.json","tools/wasm/package.json","tools/wasm/playwright.mjs","tools/wasm/publish-baseline.ps1","tools/wasm/scenarios/browser-refs.mjs","tools/wasm/scenarios/catalog.mjs","tools/wasm/scenarios/input-fonts.mjs","tools/wasm/scenarios/measure.mjs","tools/wasm/scenarios/pump.mjs","tools/wasm/scenarios/surface.mjs","tools/wasm/test.mjs","tracking/deviations/10-06-upstream-wasm-il-strip.md"]
covered_digest: "v4:sha256:b0a91d9579e539ba121a7858f9b40f520ac365d78f1cc514cfd70fabb6c83414"
behavior_unverified: 1
overrides_applied: 0
owner_decisions_accepted:
  - "SC3 option 1 (2026-12-21): measured browser references per backend under the unchanged strict policies; browser against Windows kept as a bounded text-residual check."
  - "A Linux browser reference set per backend; images approved by the owner on 2026-12-22."
  - "10-06 option 2 (2026-12-21): IL strip disabled for the upstream Chefs and Gallery measurement publishes only."
  - "Upstream apps are built only in CI (2026-12-25)."
  - "The wasm-tools-net10 workload is approved (2026-12-25)."
re_verification:
  previous_status: gaps_found
  previous_score: 2/4
  gaps_closed:
    - "SC3 / TOOL-03 CI leg: ci run 51727200568 at 8827d295"
    - "SC4: ci run 51727200568 and wasm-dotnet run 51727200604 at 8827d295"
  human_items_closed:
    - "Physical-GPU WebGL2 (10-UAT test 1, owner, 4019e2b9)"
    - "Resize, DPR and zoom (10-UAT test 3, owner, 4019e2b9)"
  human_items_reopened:
    - "The native IME half of 10-UAT test 2: its code changed after the owner's check"
  gaps_remaining: []
  regressions: []
behavior_unverified_items:
  - truth: "SC2: IME input through the hidden textarea works in the browser (one commit or cancel per composition)"
    test: "Compose CJK text with a real operating-system IME on a build of 8827d295 or later"
    expected: "One commit or cancel per composition, no lost or doubled text; the candidate window opens near the caret when the box already had text"
    why_human: "Quick task 261224-q85 changed compositionend, beforeinput and key handling after the owner's check. The automated tests drive Chrome's synthetic IME, which does not reproduce a native IME's event order."
human_verification:
  - test: "On a build of 8827d295 or later, open TextInput in the catalog. In the first, empty TextBox compose a CJK word with the operating-system IME, commit it, and at once compose a second. Then cancel one with Escape, press Backspace and Enter right after a commit, and leave the box during a composition."
    expected: "Each composition commits or cancels once. Backspace and Enter act once. No text is lost or doubled. Report where the candidate window opens for the first and for the second composition. The first is expected at the window's top-left corner (known limit), the second near the caret, up to one edit behind."
    why_human: "Synthetic IME events do not reproduce a native IME, and the owner's pass at 4019e2b9 predates the changed code."
advisory:
  - finding: "The caret position the browser gets is one edit behind. In a TextBox that was empty it is the fallback (0, 0, 1, 1), so the IME candidate window is told to open at the window's top-left corner."
    category: other
    reason: "A core timing limit, not a missing browser feature. Not in deferred-items.md; the phase documents describe it too broadly."
    evidence_status: "reproduced on the CI Release package of 8827d295; cause inferred from source"
  - finding: "A right-click on a TextBox opens an app menu with no visible commands, while the browser's own menu is now suppressed."
    category: other
    reason: "Cause unknown and Desktop not compared. Not in deferred-items.md."
    evidence_status: "screenshot on the CI Release package of 8827d295; also seen in 10-REVIEW"
---

# Phase 10: WebAssembly Host verification report

**Phase goal:** The same core and the same catalog run in a browser from a Rust-owned wasm module with one Skia, a requestAnimationFrame frame source and no threads required.
**Verified:** 2026-12-25T15:50:00Z
**Status:** human_needed
**Re-verification:** yes, after gap closure (previous result: gaps_found, 2/4, at `1dcfd06f`)

Both old gaps are closed by CI runs on `main` at `8827d295`. I found no failed criterion. One item needs the owner: a short repeat of the native IME check, because the code behind it changed after the owner passed it.

## Goal achievement

### Observable truths

| # | Roadmap criterion | Status | Evidence |
| --- | --- | --- | --- |
| 1 | Rust-owned module, one thread, one Skia, WebGL with software fallback, rAF cadence, recovery | VERIFIED | CI link 32, surface 168, pump 70 and live catalog 344 assertions, 0 failures. Owner check on a physical GPU. |
| 2 | Pointer, keyboard, clipboard and IME input; font metrics within tolerance of Desktop | PRESENT_BEHAVIOR_UNVERIFIED (native IME only) | CI input-fonts 295 assertions, 0 failures. Everything except a native IME is covered at the current revision. |
| 3 | Browser images match Desktop within tolerance (TOOL-03) | VERIFIED under owner option 1 | CI pairs 559 assertions, 0 failures. 260/260 match the browser references exactly, and 260/260 are inside the bounded check against Windows. |
| 4 | Size and times recorded in CI beside the Phase 1 baseline, no claim; staticlib links against .NET in CI | VERIFIED | `wasm-measure`, `wasm-upstream`, `production` and `s02` all succeeded at `8827d295`. |

**Score:** 3/4 verified (1 present, behavior-unverified)

### SC1: module, rendering and recovery

- `crossOriginIsolated` is false, the heap is not shared, and there are no workers.
- Raster and WebGL each delivered 30 distinct frame callbacks at DPR 1 and 2.
- Two context-loss and restore cycles kept the same visual tree. The idle Buttons page draws 0 frames.
- CI's WebGL renderer is SwiftShader, which is software. The owner's check used ANGLE Metal on an Apple M2 (Edge 159).
- Limit: hiding and showing the tab is proven in Chromium only. The Firefox and WebKit reports say `NOT_COVERED` ("the page never became hidden").

### SC2: input and text

- Pointer, keyboard, trusted clipboard events, denial, composition, cancel, blur and font metrics pass on both backends in CI.
- I also ran 40 synthetic compositions, some without pauses, on the owner-checked package and on the `8827d295` package. Each committed once on both, and no text was lost.
- The status is held back only by the native IME path (see "Human verification required").
- Two limits, neither of which I class as a failed criterion, are under "Untracked limits".

### SC3: images

- Browser references: 65/65 raster and 195/195 WebGL, 0 differing pixels.
- Difference from Windows per image: raster 0.156 % to 1.077 %, WebGL 0.146 % to 0.988 %.
- **None of the 260 images passes the strict Desktop limits** (0.01 % raster, 0.07 % WebGL). The criterion is met only under owner option 1.
- The three policies and `tests/golden` are unchanged since `f35fe550`.
- Firefox 162.0.1 and WebKit 27.2 passed 110 assertions each. A missing engine is rejected, and the four deliberate pixel corruptions fail as they should.

### SC4: measurements and the .NET link

Medians of five cold runs, gzip 9, Chrome 159.0.8154.58:

| Series | Gzip bytes | First content | Instantiate |
| --- | --- | --- | --- |
| Catalog raster | 27,250,501 | 1,373 ms | 161 ms |
| Catalog WebGL | 27,250,501 | 1,641 ms | 158 ms |
| Chefs | 26,214,871 | 3,166 ms | 217 ms |
| Gallery | 34,488,944 | 3,122 ms | 170 ms |

- The catalog and the upstream apps ran in different CI jobs, so these rows do not support a comparison. The report itself says that it makes no claim.
- `production` relinked the Rust library into the Mono runtime, ran it in a browser and passed `CHECK_DOTNET_OK case=All`.
- `s02` ended `SPIKE_OK`. Its CoreCLR publish fails, and that is recorded as not blocking.

## Closure of the previous report

| Old item | State | Evidence |
| --- | --- | --- |
| Gap: SC3 CI leg | Closed | `ci` run 51727200568, all 10 jobs succeeded at `8827d295`. The Windows references came from the same run. |
| Gap: SC4 | Closed | The same run, plus `wasm-dotnet` run 51727200604. The Pins control now rejects 11.0.1 for the version mismatch. |
| Sub-item: lint `ci.yml` with actionlint | Not done | 10-13 says so. GitHub accepting and running the workflow is the evidence instead. |
| Human: physical GPU | Closed | 10-UAT test 1, passed by the owner. |
| Human: IME and clipboard | Clipboard closed, IME reopened | 10-UAT test 2 passed at `4019e2b9`, before the IME code changed. |
| Human: resize, DPR, zoom | Closed | 10-UAT test 3, passed by the owner. |

The owner did not report the backend during and after the context loss, where the candidate window opened, or whether a second monitor was used. The slow first load the owner saw was fixed later and was not re-checked on that Mac.

## Does quick task 261224-q85 reopen the owner's checks?

| Owner check | Repeat? | Reason |
| --- | --- | --- |
| Physical GPU | No | The Skia GL target and the context-loss code did not change. The frame-request change does not depend on the backend and is covered in CI. |
| Clipboard | No | Ctrl+C, X and V keep their path. The new Shift+Insert path is tested on the page in CI. |
| Resize, DPR, zoom | No | Closing popups on resize has new tests, and the surface run covers resize and DPR. The DPR change is one missing parenthesis. |
| Native IME | **Yes** | `compositionend` now clears the textarea later, `beforeinput` now sends Backspace and Enter, and keys without a code are handled. A native IME drives exactly these events, and no test here uses one. |

Focus at start and the context-menu suppression are new behaviour with their own CI checks. The owner's checks did not cover them.

## Required artifacts and key links

`verify.artifacts` and `verify.key-links` pass for all 13 plans except two pattern misses. The previous report traced both by hand to moved code: the 10-01 link to `uno_host_wasm` (now in `apps/catalog/src/browser.rs`) and the 10-03 `wake` pattern (now in `crates/uno-host-wasm/src/lib.rs`).

## Checks run by the verifier

| Check | Result |
| --- | --- |
| `measure` samples, completeness, provenance on this branch | 13, 14 and 13 assertions pass |
| `catalog` reports and artifacts | 7 and 30 pass |
| `check-dotnet` PinsEvidence, LinkEvidence, ReportEvidence | 5, 7 and 6 pass |
| Synthetic composition on two Release packages | Pass on both |
| Caret position on the CI Release package | One edit behind; the fallback when the box was empty before the edit |

The workspace test (4882 passed, 0 failed, 1 ignored at `8827d295`) is a log I read, not a run of mine.

## Requirements coverage

| Requirement | Status | Note |
| --- | --- | --- |
| APP-06 | Needs human | Everything is evidenced except the native IME repeat. REQUIREMENTS.md already marks it Complete. |
| TOOL-03 | Satisfied under owner option 1 | REQUIREMENTS.md still says Pending. That is a closing step, not a gap. |

No orphaned requirements.

## Anti-patterns

No unresolved debt marker and no disabled test in the Phase 10 files. The only `TBD` match among files changed since the previous report is a test string in `tools/xtask/src/plan_gate.rs:535`.

## Human verification required

### 1. Native IME on the current build

**Test:** use a build of `8827d295` or later. In the first, empty TextBox on TextInput, compose a CJK word with the operating-system IME, commit it, and at once compose a second. Cancel one with Escape. Press Backspace and Enter right after a commit. Leave the box during a composition.

**Expected:** each composition commits or cancels once, Backspace and Enter act once, and no text is lost or doubled. Report where the candidate window opens for the first and the second composition.

**Why human:** synthetic IME events do not reproduce a native IME, and the owner's pass predates the changed code.

### Checks deferred by the plans

| Plan | Check | Outcome |
| --- | --- | --- |
| 10-02 | Loss, restore, resize and navigation on a physical GPU | Passed, 10-UAT test 1. Backend after the loss not reported. |
| 10-03 | Hide and show the final catalog | Passed, 10-UAT test 1 |
| 10-04 | Physical IME and clipboard prompts | Clipboard passed. **IME open, item 1 above.** |
| 10-05 | Release shell on Desktop and in a browser | Passed on re-check, 10-05-SUMMARY |

## Untracked limits

Neither limit below is in `deferred-items.md`. Both should be added.

1. **The caret position for the IME is one edit behind.** In a box that already has text the error is one character or so. In an empty box the core reports `(0, 0, 1, 1)`, so the browser is told to place candidates at the window's top-left corner. That covers the first composition in an empty box, and one started after a single typed character. Caret moves with the arrow keys report the right position.
   - From the source, the core reports the caret before the new text has been laid out and does not report it again afterwards. The Win32 host uses the same report, so Desktop is probably affected too. I did not run it there.
   - 10-04-SUMMARY, 10-05-SUMMARY and a comment in `crates/uno-host-wasm/tests/editing.rs` say that the Fluent TextBox reports the fallback, without this condition. That is too broad.
   - The CI check `composition.ime_followed_caret` tests only that a new report arrived, not that the position is right.
2. **The TextBox context menu looks empty.** A right-click opens a small box with no visible commands. The cause is unknown and Desktop was not compared. The browser's own menu is now suppressed, so there is no visible mouse route to copy or paste. By source, a paste from the app's menu would read the app's own clipboard, not the system one (10-04 records this as not implemented).

## What a reader could be misled about

- "Matches Desktop" means owner option 1, not the strict Desktop limits.
- Raster is the default backend. WebGL needs `?backend=webgl`. Plans 10-05 and 10-06 kept that default; I found no owner decision on it.
- CI proves WebGL on a software renderer only.
- This branch changes `publish-baseline.ps1`, `measure.mjs` and `TOOLCHAIN.md`. It is not pushed and has no CI run, so `wasm-upstream` has not yet run with the new CI-only check. A pull request will run it.
- The browser, measurement and .NET jobs are not required checks on GitHub, so a later pull request can merge with them red.
- On-screen keyboard support was added but never tried on a phone.
- A button still clicks when the pointer is released outside it. 10-04 and 10-05 record this as an open core defect.
- 10-VALIDATION.md still says `nyquist_compliant: false`.

## Gaps summary

No gaps. The phase can close when the native IME item is answered. If the owner does not accept the candidate position in an empty box, it becomes a gap in the core text input code.

---

_Verified: 2026-12-25T15:50:00Z_
_Verifier: Claude (gsd-verifier)_

## After this report: the human item is closed

The owner repeated the native IME check on 2026-12-25 and passed it (10-UAT test 4). That was the only item holding SC2, so all four criteria are met and the status is `passed`. The text above is the report as written before that check.

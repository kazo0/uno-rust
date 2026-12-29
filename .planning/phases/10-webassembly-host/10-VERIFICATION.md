---
phase: 10-webassembly-host
verified: 2026-12-29T14:15:24Z
revision: 7945ad94
status: human_needed
score: 3/4 roadmap success criteria verified
covered_files: [".github/workflows/ci.yml",".github/workflows/wasm-dotnet.yml",".planning/phases/10-webassembly-host/10-01-PLAN.md",".planning/phases/10-webassembly-host/10-01-SUMMARY.md",".planning/phases/10-webassembly-host/10-02-PLAN.md",".planning/phases/10-webassembly-host/10-02-SUMMARY.md",".planning/phases/10-webassembly-host/10-03-PLAN.md",".planning/phases/10-webassembly-host/10-03-SUMMARY.md",".planning/phases/10-webassembly-host/10-04-PLAN.md",".planning/phases/10-webassembly-host/10-04-SUMMARY.md",".planning/phases/10-webassembly-host/10-05-PLAN.md",".planning/phases/10-webassembly-host/10-05-SUMMARY.md",".planning/phases/10-webassembly-host/10-06-PLAN.md",".planning/phases/10-webassembly-host/10-06-SUMMARY.md",".planning/phases/10-webassembly-host/10-07-PLAN.md",".planning/phases/10-webassembly-host/10-07-SUMMARY.md",".planning/phases/10-webassembly-host/10-08-PLAN.md",".planning/phases/10-webassembly-host/10-08-SUMMARY.md",".planning/phases/10-webassembly-host/10-09-PLAN.md",".planning/phases/10-webassembly-host/10-09-SUMMARY.md",".planning/phases/10-webassembly-host/10-10-PLAN.md",".planning/phases/10-webassembly-host/10-10-SUMMARY.md",".planning/phases/10-webassembly-host/10-11-PLAN.md",".planning/phases/10-webassembly-host/10-11-SUMMARY.md",".planning/phases/10-webassembly-host/10-12-PLAN.md",".planning/phases/10-webassembly-host/10-12-SUMMARY.md",".planning/phases/10-webassembly-host/10-13-PLAN.md",".planning/phases/10-webassembly-host/10-13-SUMMARY.md","Cargo.lock","TOOLCHAIN.md","apps/catalog/Cargo.toml","apps/catalog/src/browser.rs","apps/catalog/src/capture.rs","apps/catalog/src/main.rs","apps/catalog/src/settings.rs","apps/catalog/tests/browser_metrics.rs","apps/catalog/tests/catalog_focus.rs","apps/catalog/tests/catalog_pages.rs","apps/catalog/tests/goldens_catalog.rs","apps/catalog/web/index.html","apps/catalog/web/input.js","apps/catalog/web/pump.js","apps/catalog/web/surface.js","baseline/results.json","crates/uno-element/src/composition_target.rs","crates/uno-element/src/text_editing/text_box.rs","crates/uno-element/src/text_input.rs","crates/uno-gfx-skia/Cargo.toml","crates/uno-gfx-skia/src/lib.rs","crates/uno-gfx-skia/src/skia_drawing_session.rs","crates/uno-gfx-skia/src/skia_font.rs","crates/uno-gfx-skia/src/skia_font_provider.rs","crates/uno-gfx-skia/src/skia_gl_target.rs","crates/uno-gfx-skia/src/skia_handles.rs","crates/uno-host-wasm/Cargo.toml","crates/uno-host-wasm/src/assets.rs","crates/uno-host-wasm/src/bin/adapter_smoke.rs","crates/uno-host-wasm/src/corpus.rs","crates/uno-host-wasm/src/input.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-wasm/tests/editing.rs","crates/uno-host-wasm/tests/input.rs","crates/uno-host-win32/src/host.rs","crates/uno-props/src/visual_sync.rs","crates/uno-styling/src/framework_theming.rs","docs/adr/0002-wasm-scope.md","image-diff-policy-browser.toml","image-diff-policy-gl.toml","image-diff-policy.toml","tests/golden-browser-linux/manifest.json","tests/golden-browser/manifest.json","tools/wasm/build.ps1","tools/wasm/check-dotnet.ps1","tools/wasm/dotnet/Host.csproj","tools/wasm/dotnet/Program.cs","tools/wasm/dotnet/wwwroot/index.html","tools/wasm/dotnet/wwwroot/main.js","tools/wasm/package-lock.json","tools/wasm/package.json","tools/wasm/playwright.mjs","tools/wasm/publish-baseline.ps1","tools/wasm/scenarios/browser-refs.mjs","tools/wasm/scenarios/catalog.mjs","tools/wasm/scenarios/input-fonts.mjs","tools/wasm/scenarios/measure.mjs","tools/wasm/scenarios/pump.mjs","tools/wasm/scenarios/surface.mjs","tools/wasm/test.mjs","tracking/deviations/10-06-upstream-wasm-il-strip.md"]
covered_digest: "v4:sha256:18d20308e5cf6bfe8f84f62e1da9e5ec88060d780136b45c8a741a2c3d197b51"
behavior_unverified: 1
overrides_applied: 0
owner_decisions_accepted:
  - "SC3 option 1 (2026-12-21): measured browser references per backend under the unchanged strict policies; browser against Windows kept as a bounded text-residual check."
  - "A Linux browser reference set per backend; images approved by the owner on 2026-12-22."
  - "10-06 option 2 (2026-12-21): IL strip disabled for the upstream Chefs and Gallery measurement publishes only."
  - "Upstream apps are built only in CI (2026-12-25)."
  - "The wasm-tools-net10 workload is approved (2026-12-25)."
re_verification:
  previous_status: passed
  previous_score: "3/4 in the report of 2026-12-25; 4/4 after the owner passed the native IME check on the same day (10-UAT test 4)"
  previous_revision: dcb05cf0
  reason: "Regression re-check before v1.0 is closed. 15 of the 63 covered source files changed after the last report."
  gaps_closed: []
  human_items_reopened:
    - "The native IME check (10-UAT test 4). The owner passed it at dcb05cf0; 11-10, 261228-g44 and 261228-k81 then changed the composition code of the core. The report of 2026-12-25 reopened test 2 for the same reason."
  gaps_remaining: []
  regressions: []
behavior_unverified_items:
  - truth: "SC2: IME input through the hidden textarea works in the browser (one commit or cancel per composition)"
    test: "Compose CJK text with a real operating-system IME in the browser catalog, on a build of 7945ad94 or later"
    expected: "One commit or cancel per composition, no lost or doubled text; Ctrl+Z afterwards takes the committed word back"
    why_human: "The code that takes the composition events changed after the owner's check. The automated tests drive Chrome's synthetic IME, which does not reproduce a native IME's event order, and tracking/deviations/11-10-text-composition-events.md says that none of the new code has run against a real IME."
human_verification:
  - test: "On a build of 7945ad94 or later, open TextInput in the browser catalog. In the first, empty TextBox compose a CJK word with the operating-system IME, commit it, and at once compose a second. Then cancel one with Escape, press Backspace and Enter right after a commit, press Ctrl+Z, and leave the box during a composition."
    expected: "Each composition commits or cancels once. Backspace, Enter and Ctrl+Z act once. No text is lost or doubled. Report where the candidate window opens for the first and for the second composition. The first is expected at the window's top-left corner (known limit), the second near the caret, up to one edit behind."
    why_human: "Synthetic IME events do not reproduce a native IME, and the owner's pass at dcb05cf0 predates the changed code."
advisory:
  - finding: "The caret position the browser gets is one edit behind. In a TextBox that was empty it is the fallback (0, 0, 1, 1), so the IME candidate window is told to open at the window's top-left corner."
    category: other
    reason: "Known limit, recorded in deferred-items.md. Not measured again at 7945ad94."
    evidence_status: "reproduced on the CI Release package of 8827d295; cause inferred from source"
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: human_needed
---

# Phase 10: WebAssembly Host verification report

**Phase goal:** The same core and the same catalog run in a browser from a Rust-owned wasm module with one Skia, a requestAnimationFrame frame source and no threads required.
**Verified:** 2026-12-29T14:15:24Z at `7945ad94`
**Status:** human_needed
**Re-verification:** yes, a regression re-check. The previous result was `passed` at `dcb05cf0`.

No criterion failed, and CI is green on `7945ad94`. But one truth changed its state: **the owner's native IME check no longer covers the code that ships.** He passed it on 2026-12-25; the composition code of the core was changed on 2026-12-27 and later. The report of 2026-12-25 reopened the same check for the same reason, so I hold it to that rule again.

It is close to check 3 of Phase 11 (Japanese IME), which the owner moved to v2 on 2026-12-29. That decision was about the checks of Phase 11. Whether it also covers this one is his to say.

## How this was checked

Nothing was built or run for this report. I read the code that changed since `dcb05cf0` and the evidence files that CI uploaded for `7945ad94`: `ci` run 52421487658 and `wasm-dotnet` run 52421487590.

## Goal achievement

### Observable truths

| # | Roadmap criterion | Status | Evidence at `7945ad94` |
| --- | --- | --- | --- |
| 1 | Rust-owned module, one thread, one Skia, WebGL with software fallback, rAF cadence, recovery | VERIFIED | CI link 32, surface 168, pump 70 and live catalog 344 assertions, 0 failures. The owner's check on a physical GPU still counts, see below. |
| 2 | Pointer, keyboard, clipboard and IME input; font metrics within tolerance of Desktop | PRESENT_BEHAVIOR_UNVERIFIED (native IME only) | CI input-fonts 296 assertions, 0 failures. Everything except a native IME is covered. |
| 3 | Browser images match Desktop within tolerance (TOOL-03) | VERIFIED under owner option 1 | CI pairs 559 assertions, 0 failures. 260 of 260 match the browser references exactly, and 260 of 260 are inside the bounded check against Windows. |
| 4 | Size and times recorded in CI beside the Phase 1 baseline, no claim; staticlib links against .NET in CI | VERIFIED | `wasm-measure`, `wasm-upstream`, `production` and `s02` succeeded. |

**Score:** 3/4 verified (1 present, behavior-unverified)

### SC1: module, rendering and recovery

- Raster and WebGL each delivered 30 distinct frame callbacks at DPR 1 and 2, with at most one callback outstanding.
- Two context-loss and restore cycles kept the same visual tree, with raster shown in between and no stale GL calls.
- The idle Buttons page draws 0 frames in all four live runs. The changed frame order (Loaded after layout, first tick of new timelines) and the scroll bars that wait to hide did not break that.
- CI's WebGL renderer is SwiftShader, which is software. The owner's check used ANGLE Metal on an Apple M2 (Edge 159).
- Limit: hiding and showing the tab is proven in Chromium only. The Firefox and WebKit reports still say `NOT_COVERED` ("the page never became hidden").

### SC2: input and text

**Changed since the owner's IME check:**

| Change | Where |
| --- | --- |
| The composition is raised as three events, may be ended by a handler or by any other change of the text, and is refused by a read-only box (11-10) | `on_composition_started`, `on_composition_updated` and `on_composition_committed` in `text_box.rs`; `dispatch_composition` and the new `abandon_composition` in `text_input.rs` |
| A commit is a step of the undo history (261228-g44) | `apply_model_op` in `text_box.rs` |
| Which Ctrl and Alt keys the box takes (261228-k81) | `on_key_down` in `text_box.rs` |

The browser side of a composition did not change. In `input.js` only Shift+Delete is new: the browser now cuts, so the text reaches the system clipboard.

**What CI shows:** on both backends one synthetic composition commits once, one cancels without a change, leaving the box closes it once, and both event orders (`end` before `input` and the reverse) give the text once. That makes a fault unlikely. It does not replace the real IME: a point that differs from Uno is that the browser's own composition goes on when the core has ended it (deviation 11-10, point 8).

Pointer, keyboard, trusted clipboard events, denial and font metrics pass on both backends.

### SC3: images

- Browser references: 65/65 raster and 195/195 WebGL, 0 differing pixels.
- Difference from Windows per image: raster 0.156 % to 1.077 %, WebGL 0.146 % to 0.988 %. No pixel is outside the measured text residual.
- **None of the 260 images passes the strict Desktop limits** (0.01 % raster, 0.07 % WebGL). The criterion is met only under owner option 1.
- The three policies, `tests/golden` and both browser reference sets are unchanged since `dcb05cf0`.
- Firefox 162.0.1 and WebKit 27.2 passed 110 assertions each. A missing engine is rejected.

### SC4: measurements and the .NET link

Medians of five cold runs, gzip 9, Chrome 159.0.8154.58, from the report that CI wrote for `7945ad94`:

| Series | Gzip bytes | First content | Instantiate |
| --- | --- | --- | --- |
| Catalog raster | 27,349,142 | 1,113 ms | 138 ms |
| Catalog WebGL | 27,349,142 | 1,490 ms | 141 ms |
| Chefs | 26,215,067 | 3,512 ms | 265 ms |
| Gallery | 34,489,206 | 3,483 ms | 207 ms |

- The catalog and the upstream apps ran in different CI jobs, so these rows do not support a comparison. The report itself says that it makes no claim, and it carries the Phase 1 baseline as an unchanged copy.
- `production` relinked the Rust library into the Mono runtime, ran it in a browser and ended `CHECK_DOTNET_OK case=All` for `7945ad94`.
- `s02` ended `SPIKE_OK`. Its CoreCLR publish fails, and that is recorded as not blocking.

## Do the owner's other checks still hold?

| Owner check | Repeat? | Reason |
| --- | --- | --- |
| Physical GPU | No | Nothing in `crates/uno-gfx-skia`, `surface.js` or `pump.js` changed. |
| Clipboard | No | The owner's check was about the browser's permission prompts, and that page code did not change. The core part did (261228-k81), and CI covers it with trusted events on a real TextBox, on both backends: copy, cut, paste and denial act once (`editing.*.clipboard.*`), and so do Shift+Insert, Shift+Delete and Ctrl+Insert. |
| Resize, DPR, zoom | No | The surface run covers resize and DPR, and the code in the page did not change. |
| Native IME | **Yes** | See SC2. |

## Required artifacts and key links

`verify.artifacts` and `verify.key-links` pass for all 13 plans except the two pattern misses that were traced to moved code before: the 10-01 link to `uno_host_wasm` (now in `apps/catalog/src/browser.rs`) and the 10-03 `wake` pattern (now in `crates/uno-host-wasm/src/lib.rs`).

## Requirements coverage

| Requirement | Status | Note |
| --- | --- | --- |
| APP-06 | Needs human | Everything is evidenced except the repeat of the native IME check. REQUIREMENTS.md marks it Complete. |
| TOOL-03 | Satisfied under owner option 1 | REQUIREMENTS.md marks it Complete. |

No orphaned requirements.

## Anti-patterns

No unresolved debt marker and no disabled test in the covered files.

## Human verification required

### 1. Native IME on the current build

**Test:** use a build of `7945ad94` or later. In the first, empty TextBox on TextInput, compose a CJK word with the operating-system IME, commit it, and at once compose a second. Cancel one with Escape. Press Backspace and Enter right after a commit, then Ctrl+Z. Leave the box during a composition.

**Expected:** each composition commits or cancels once, the keys act once, and no text is lost or doubled. Report where the candidate window opens for the first and the second composition.

**Why human:** synthetic IME events do not reproduce a native IME, and the owner's pass predates the changed code.

### Checks deferred by the plans

| Plan | Check | Outcome |
| --- | --- | --- |
| 10-02 | Loss, restore, resize and navigation on a physical GPU | Passed, 10-UAT test 1. Backend after the loss not reported. |
| 10-03 | Hide and show the final catalog | Passed, 10-UAT test 1 |
| 10-04 | Physical IME and clipboard prompts | Clipboard passed. IME passed at `dcb05cf0` (10-UAT test 4). **Open again, item 1 above.** |
| 10-05 | Release shell on Desktop and in a browser | Passed on re-check, 10-05-SUMMARY |

## Known limits

- **Caret position for the IME, one edit behind.** Recorded in `deferred-items.md`; not measured again.
- **The TextBox context menu is no longer empty.** 261227-vgp fixed it (`text_context_menu.rs`, 45 tests). `deferred-items.md` still lists it as open.
- By source at `8827d295`, a paste from the app's menu reads the app's own clipboard and not the system one. A copy outside a clipboard event is moved to APP-13.
- "Matches Desktop" means owner option 1, not the strict Desktop limits.
- Raster is the default backend. WebGL needs `?backend=webgl`.
- On-screen keyboard support was added but never tried on a phone.
- 10-VALIDATION.md is partial, as the milestone audit says.

## Gaps summary

No gaps. The phase can close when the native IME item is answered, or when the owner decides to defer it.

## History

| Date | Revision | Status | What was open |
| --- | --- | --- | --- |
| 2026-12-21 | `1dcfd06f` | gaps_found, 2/4 | The CI legs of SC3 and SC4, and three human checks |
| 2026-12-25 | `dcb05cf0` | human_needed, 3/4 | The repeat of the native IME check, after 261224-q85 changed its code |
| 2026-12-25 | `dcb05cf0` | passed | The owner passed that check (10-UAT test 4) |
| 2026-12-29 | `7945ad94` | human_needed, 3/4 | The native IME check again, after 11-10, 261228-g44 and 261228-k81 changed its code |

---

_Verified: 2026-12-29T14:15:24Z_
_Verifier: Claude (gsd-verifier)_

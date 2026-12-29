---
phase: 10-webassembly-host
reviewed: 2026-12-24T22:00:00Z
revision: 9f985562
depth: standard
files_reviewed: 49
files_reviewed_list:
  - .github/workflows/ci.yml
  - .github/workflows/plan-gate.yml
  - .github/workflows/wasm-dotnet.yml
  - apps/catalog/Cargo.toml
  - apps/catalog/src/browser.rs
  - apps/catalog/src/capture.rs
  - apps/catalog/src/main.rs
  - apps/catalog/src/settings.rs
  - apps/catalog/tests/browser_metrics.rs
  - apps/catalog/tests/goldens_catalog.rs
  - apps/catalog/web/index.html
  - apps/catalog/web/input.js
  - apps/catalog/web/pump.js
  - apps/catalog/web/surface.js
  - crates/uno-anim/src/time_manager.rs
  - crates/uno-gfx-skia/Cargo.toml
  - crates/uno-gfx-skia/src/lib.rs
  - crates/uno-gfx-skia/src/skia_drawing_session.rs
  - crates/uno-gfx-skia/src/skia_font.rs
  - crates/uno-gfx-skia/src/skia_font_provider.rs
  - crates/uno-gfx-skia/src/skia_gl_target.rs
  - crates/uno-gfx-skia/src/skia_handles.rs
  - crates/uno-host-wasm/Cargo.toml
  - crates/uno-host-wasm/src/assets.rs
  - crates/uno-host-wasm/src/bin/adapter_smoke.rs
  - crates/uno-host-wasm/src/corpus.rs
  - crates/uno-host-wasm/src/input.rs
  - crates/uno-host-wasm/src/lib.rs
  - crates/uno-host-wasm/tests/editing.rs
  - crates/uno-host-wasm/tests/input.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-styling/src/framework_theming.rs
  - image-diff-policy-browser.toml
  - tools/wasm/build.ps1
  - tools/wasm/check-dotnet.ps1
  - tools/wasm/dotnet/Host.csproj
  - tools/wasm/dotnet/Program.cs
  - tools/wasm/dotnet/wwwroot/index.html
  - tools/wasm/dotnet/wwwroot/main.js
  - tools/wasm/package.json
  - tools/wasm/playwright.mjs
  - tools/wasm/publish-baseline.ps1
  - tools/wasm/scenarios/browser-refs.mjs
  - tools/wasm/scenarios/catalog.mjs
  - tools/wasm/scenarios/input-fonts.mjs
  - tools/wasm/scenarios/measure.mjs
  - tools/wasm/scenarios/pump.mjs
  - tools/wasm/scenarios/surface.mjs
  - tools/wasm/test.mjs
findings:
  critical: 1
  warning: 16
  info: 11
  total: 28
status: issues_found
---

Two reviewers worked in parallel. Part 1 covers the runtime code, part 2 the build scripts, tests and CI.

<!-- Part 1 -->

# Phase 10: Code Review Report (runtime half)

**Reviewed:** 2026-12-24
**Depth:** standard
**Files Reviewed:** 22 (parts changed since `2e854720`, plus the core functions they call)
**Status:** issues_found

## Summary

The unsafe and export layer held up. I found no defect in:

- the staging and result buffers, and the heap views the page takes over them;
- the `HOST` borrow handling;
- WebGL loss, abandon and restore;
- the clock clamping;
- the numeric checks on values from the page.

The defects are where the page and the core meet: which keys reach the core, which core changes ask for a frame, and which window events the browser host does not deliver.

**How findings were checked.** Every finding was traced in source at `9f985562`. Some were also run in headless Chrome 159 against packages already in `target/wasm`. Nothing was built.

- *Release package* (revision `4019e2b9`): its page scripts are identical to HEAD, and the only later change under `crates/` or `apps/` is `assets.rs`. Used for WR-02, WR-03, WR-04 and WR-05.
- *Diagnostic package* (revision `417dc9da`): older, but `input.js` and `pump.js` are identical to HEAD. Used for CR-01, WR-04, IN-02 and IN-03.

WR-01 was not run. It rests on source only.

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: Shift+Insert pastes twice, and the first paste is the core's stale clipboard

**File:** `apps/catalog/web/input.js:194-199` (also `:277-285`)
**Classification:** BLOCKER
**Issue:** `clipboardKey` withholds only Ctrl/Cmd + C, X and V from the core. Shift+Insert is the browser's other paste shortcut, and it takes both routes:

1. The key goes to the core. `text_box.rs:1730` and `password_box.rs:977` call `paste_clipboard`. No clipboard scope is open, so `on_clipboard_get` returns 0 (`input.rs:664-674`). `Clipboard::get_content` then falls back to the core's own buffer, which holds the last in-app copy.
2. That branch returns "not handled", so `preventDefault` is not called. The browser fires its trusted `paste` event, and `uno_clipboard_command` pastes the real clipboard text.

This breaks the rule stated at `input.js:18-23` and `:209`: never the core's older local clipboard.

**Scenario:** copy "x" in a TextBox, copy "y" in another program, then press Shift+Insert in the TextBox. Both "x" and "y" are inserted. In a PasswordBox the extra text is hidden by the mask.
**Observed:** with "ab" copied from a TextBox holding "ab", End then Shift+Insert gave length 6. The correct length is 4.
**Fix:** treat the Insert shortcuts as clipboard keys, so only the trusted event runs the command:

```js
input.clipboardKey = function (kind, e) {
  var c = e.code, ctrl = e.ctrlKey || e.metaKey;
  var clip = !e.altKey && ((ctrl && (c === 'KeyC' || c === 'KeyX' || c === 'KeyV'))
    || (c === 'Insert' && (ctrl !== e.shiftKey)));  // Ctrl+Insert copies, Shift+Insert pastes
  if (!clip) return false;
  if (kind === K.KEY_DOWN) input.stats.clipboardKeys++;
  return true;
};
```

Add a Shift+Insert case to the `input-fonts` clipboard checks.

## Warnings

### WR-01: Changes that only affect rendering never reach the screen when a timer or posted work makes them

**File:** `crates/uno-host-wasm/src/lib.rs:311` and `:569-573` (also `:339`, `:363`)
**Classification:** WARNING
**Issue:** `drain` asks for a frame only when a host timer callback asked for one, layout is pending, an animation tick is due, or a brush transition runs. `UIElement::invalidate_render` (`ui_element.rs:841`) only sets dirty flags. It signals no host, and nothing in `needs_another_frame` reads those flags. `DispatcherTimer` ticks never set `needs_frame` either (`dispatcher_timer.rs`, `on_host_timer`). Win32 hides this because it redraws continuously.

**Scenarios:**
- **Animated GIF in an `Image`.** `animation_tick` (`image.rs:421-452`) advances the frame and calls only `invalidate_render`. On an idle page the timer keeps firing, but the picture stays on one frame until some input arrives. GIF is part of LAYT-09.
- **`ImageBrush` whose image arrives after the frame.** `notify_brush_changed` only invalidates rendering, so the background stays empty.
- **App code.** A `DispatcherTimer` that changes `Opacity`, a brush colour or a render transform shows nothing.

**Relation to known items:** the `261223-iv2` summary records throttled pointer replay, Rendering subscribers and phased work. This is a different and wider gap. `frame_at` also misses `sync_remains` and `key_tips_changed`, because `composition_target::frame` drops the result of `prepare_frame` (`composition_target.rs:223`).

**Fix:** have the core report render invalidation once per clean-to-dirty change, and include it in `needs_another_frame`. The `ponytail:` note at `input.rs:349` already names this as the upgrade. Also return `prepare_frame`'s flag from `composition_target::frame` and raise `SIGNAL_FRAME` from it. Add a host test in which a timer changes only `Opacity`.

### WR-02: Resizing the browser window leaves dropdowns and flyouts open

**File:** `crates/uno-host-wasm/src/lib.rs:370-384`
**Classification:** WARNING
**Issue:** `BrowserHost::resize` calls `root.set_size` directly. The WinUI rule that a window size change closes open light-dismiss popups (`Popup::OnXamlRootChanged`) lives in the `InputKind::Resize` branch of `window_input` (`input_manager.rs:360-373`). Win32 sends that event; the browser host never does.
**Observed:** a ComboBox opened on the Dropdowns page at 1024x720 was still open after the viewport changed to 800x640.
**Fix:** validate the size, then route `InputEvent::new(InputKind::Resize, now).with_size(w, h)` and, when the scale changed, `ScaleChanged` through `window_input`. Keep `set_display_scale` and the target reset.

### WR-03: The keyboard does nothing until the user clicks or taps the app

**File:** `apps/catalog/web/input.js:242-247`, `:299-324`
**Classification:** WARNING
**Issue:** key listeners are on `#uno-host`, and the only focusable element inside it is the hidden textarea with `tabIndex = -1`. The only call that focuses it is in `onDown`. After load, focus is on `<body>`, and Tab cannot reach the textarea, so a keyboard-only user cannot operate the app. `start` also never sends `Activated` when the page already has focus. The core then does not give the first control its initial focus, as it does on Desktop.
**Observed:** four Tab presses after load produced four document `keydown` events and no `uno_input_key` call.
**Fix:** at the end of `host.start`, call `sink.focus({ preventScroll: true })`, and send `ACTIVATED` when `document.hasFocus()`. The textarea can stay out of the tab order. If the app will be embedded in a larger page, make the host element focusable and forward its focus instead.

### WR-04: Right-click opens the browser's context menu on top of the app's flyout

**File:** `apps/catalog/web/input.js:299-321`
**Classification:** WARNING
**Issue:** no `contextmenu` listener exists, and preventing `pointerdown` does not stop that event. A right-click on a TextBox opens the control's context flyout and the browser menu together. Upstream prevents it (`WebAssemblyWindowWrapper.ts:82`, uno@2644c82a6f).
**Observed:** `contextmenu` arrived with `defaultPrevented === false` while the core's flyout opened.
**Fix:** add `listen(parent, 'contextmenu', function (e) { e.preventDefault(); });` in `host.start`.

### WR-05: Editing keys from on-screen keyboards are dropped

**File:** `apps/catalog/web/input.js:157-162`, `:277-281`
**Classification:** WARNING
**Issue:** two paths lose these keys:
- `key()` maps `e.code` only and returns when it is empty. The upstream file named in the `input.rs` port header falls back to `e.key` in that case, for soft keyboards (`BrowserKeyboardInputSource.cs:53-55`).
- `onBeforeInput` calls `preventDefault` on every non-composition input type but acts only on `insertText`. `deleteContentBackward`, `insertLineBreak` and `insertParagraph` are cancelled and never forwarded. Upstream handles the two line-break types for Android.

Touch is in scope for this host, and a tap focuses the textarea, which opens the on-screen keyboard.
**Observed:** Backspace, Enter and ArrowLeft key events with an empty `code` sent nothing to the module. The same ArrowLeft with a `code` was sent. This was simulated in desktop Chrome, not run on a phone.
**Fix:** when `e.code` is empty and `e.key.length > 1`, map the named key. In `onBeforeInput`, turn `deleteContentBackward` into a Backspace key pair and the line-break types into an Enter pair, unless a routed `keydown` already covered them.

## Info

### IN-01: Unclosed parenthesis in the DPR media query

**File:** `apps/catalog/web/surface.js:130`
**Issue:** the query string is built as `(resolution: 1dppx`, without the closing `)`. Chrome repairs it (`matchMedia(...).media` returned the closed form), so it works today only through parser error recovery.
**Fix:** `'(resolution: ' + s.dpr + 'dppx)'`.

### IN-02: A failed startup leaves a blank page that keeps running

**File:** `apps/catalog/src/browser.rs:125-128`, `apps/catalog/web/index.html` (`postRun`)
**Issue:** when `start` fails (for example on a font hash mismatch), `exit(1)` does not stop `postRun`, so `unoHost.start()` still runs without a host. The user sees a white page, and the console repeats `uno: drain failed -2`. Observed by passing an argument the older diagnostic package refuses.
**Fix:** in `postRun`, start the slots only when a host exists (for example `_uno_surface_backend() !== 0`). Otherwise show a short error message in `#uno-host`.

### IN-03: Committed IME text stays in the hidden textarea

**File:** `apps/catalog/web/input.js:174-183`
**Issue:** Chrome fires the last `input` event before `compositionend`. `onInput` skips it because `composing` is still true, and `onCompositionEnd` does not call `rest()`. The committed text therefore stays in the DOM until blur, including text composed into a PasswordBox. Observed: the textarea held the composed character with a collapsed caret after the commit. Copy still worked in Chrome in that state, so this is not a clipboard failure there.
**Fix:** call `rest()` after `compositionend`, for example in a zero-delay task guarded by `!input.composing`.

## Not confirmed

These are not counted above.

- **Copy after an IME commit in Safari or Firefox.** The comment at `input.js:132` says the textarea must hold a selection for copy events to fire. IN-03 breaks that state. Chrome fired the event anyway; the other engines were not tried.
- **Blank TextBox context flyout.** In the Release package, right-clicking the "Filled" TextBox showed an empty flyout box with no visible commands. A forced extra frame did not change it, so it is not a missed redraw. I did not compare Desktop or look for the cause, which would be outside these files.
- **Key layout.** `VK` maps the physical key, so on AZERTY the key labelled A reaches the core as Q, and Ctrl+A does not select all. Upstream maps the same way, so this is a difference from Win32, not a port error. Not tried on a real layout.

---

_Reviewed: 2026-12-24_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

<!-- Part 2 -->

# Phase 10: Code Review Report

**Reviewed:** 2026-12-24T21:48:20Z
**Depth:** standard
**Files Reviewed:** 27 (tooling half; the runtime Rust and browser code are in the other review)
**Status:** issues_found

## Summary

No critical findings. Eleven warnings and eight info items, all confirmed. One further item could not be confirmed and is listed separately at the end, outside the counts.

The warnings fall into four groups:

- **Stale output accepted as current:** WR-T1, WR-T5, WR-T9, WR-T10.
- **Checks that pass without testing, or could:** WR-T8 is happening in CI today. WR-T3 is latent.
- **Published numbers:** WR-T4. The first cold run of every measured series includes the test server's own compression time.
- **Robustness and cleanup:** WR-T2, WR-T6, WR-T7, WR-T11.

Severity mapping: Critical = BLOCKER, Warning = WARNING, Info = no action required before shipping.

**How findings were confirmed.** All come from reading the source. These also have direct evidence:

| Finding | Evidence |
|---|---|
| WR-T4 | Raw records of CI run 51347495688 |
| WR-T6 | Leftover directories counted on this machine; lock reproduced with headless Chrome in the scratchpad |
| WR-T7 | A `spawnSync` timeout reproduced with a surviving grandchild |
| WR-T8 | Firefox and WebKit reports of the same CI run |
| WR-T10 | Reproduced in a throwaway git repository |

No build and no project test was run. No repository file was changed.

**Looked at, no finding:** expression injection and token permissions in the three workflows (`pull_request`, read-only token, PR text passed through `env`), the artifact entry allow-lists, and the Host and path checks of both local servers.

**Outside the 27 files, for the launcher:** `.github/CODEOWNERS` covers `/tests/golden-browser/` but not `/tests/golden-browser-linux/`, so a change to the Linux reference set does not ask for the owner's review.

## Narrative Findings (AI reviewer)

## Warnings

### WR-T1: The package's source digest is taken after compilation, so an edit during the build is recorded as built

**File:** `tools/wasm/build.ps1:772` (compile at 727, package files read at 718)

**Issue:** This is the issue already known to the launcher. `Get-SourceDigest` and `git rev-parse HEAD` run when the manifest is written.

Scenario: start `build.ps1 -Mode Release`, then save a change to a `.rs` file after cargo has read it. The manifest records the digest of the edited tree over code compiled from the old one. Every later scenario finds `manifest.source_digest === currentDigest()` and tests the old module as if it were current.

When a scenario triggers the build itself, `test.mjs:152`, `pump.mjs:355`, `surface.mjs:134` and `input-fonts.mjs` compare against a digest taken before the build, so that run fails. The next run accepts the package. `catalog.mjs` does not compare at all (WR-T9).

**Rating:** Warning, not Critical. It needs an edit during a local build, and CI builds from a clean checkout that nothing edits.

**Fix:** Take the digest and revision at the top of `Invoke-Package`, and compare again at staging. Moving the capture alone is not enough: later runs would rebuild, but the run that triggered the build would lose its current detection, because both digests would then be from before the edit.

```powershell
# top of Invoke-Package, before Get-PackageFiles
$sourceDigest = Get-SourceDigest
$revision = git -C $Repo rev-parse HEAD
# ... build ...
# just before the manifest is written
if ((Get-SourceDigest) -ne $sourceDigest) { throw 'SOURCE_CHANGED_DURING_BUILD: rebuild from a settled tree' }
# manifest: revision = $revision; source_digest = $sourceDigest
```

### WR-T2: "Re-run failed jobs" cannot recover the WebAssembly job chain

**File:** `.github/workflows/ci.yml:397-401`, `529-533`, `623-627` (names set at 290, 298, 343, 495, 562)

**Issue:** Artifact names contain `github.run_attempt`, and each consumer looks for the name with its own attempt number.

Scenario: `image-diff` passes on attempt 1 and uploads `catalog-windows-references-<run>-1`, then `wasm-browser` fails on a transient download. "Re-run failed jobs" starts attempt 2 without running `image-diff` again. `wasm-browser` asks for `...-2`, gets `total_count` 0 and fails. The same applies to `wasm-measure` and `wasm-upstream`. Only a full re-run works. It fails closed, so no wrong result is accepted.

**Fix:** Have each producer publish its artifact name (and the Windows run id) as a job output, and read `needs.<job>.outputs.<name>` in the consumer instead of rebuilding it from `github.run_attempt`.

### WR-T3: The exception-handling scan ignores disassembler failures

**File:** `tools/wasm/build.ps1:393-409` and `490-501`

**Issue:** `Get-InstructionCounts` never checks objdump's exit code and never reads its error output. `Test-FinalLink` prints `failed=N` but rejects only `scanned -eq 0`.

Scenario: objdump crashes partway through one Rust library, or produces nothing for ten of them. The partial file counts as scanned, the empty ones land in `failed`, and the gate still reports `RUST_EH_COUNT=0`. `check-dotnet.ps1:336` rejects a non-empty `failed` list for the same function.

This is latent. The current local evidence shows `failed=0` for both packages (91 and 95 libraries scanned), so making it strict breaks nothing today.

**Fix:**

```powershell
# Get-InstructionCounts, after the final WaitForExit()
if ($p.ExitCode -ne 0) { throw "OBJDUMP_FAILED: $file exit $($p.ExitCode): $($errTask.Result)" }
# Test-FinalLink
if ($rust.failed.Count -or $final.failed.Count) { throw "EH_SCANNER_EMPTY: $(@($rust.failed + $final.failed) -join ', ')" }
```

### WR-T4: The first cold run of every measured series includes the test server's own gzip time

**File:** `tools/wasm/test.mjs:168-175,193`; `tools/wasm/scenarios/measure.mjs:445,691,705-708,906`

**Issue:** Both servers compress at gzip level 9 on first request and cache the result per server. A new server is created for each backend and each upstream app, so run 1 always pays for compression and runs 2 to 5 do not.

First content per run, in ms, from CI run 51347495688:

| Series | Run 1 | Runs 2 to 5 |
|---|---|---|
| Catalog raster | 3,830 | 1,790 to 2,023 |
| Catalog WebGL | 3,981 | 2,213 to 2,233 |
| Chefs | 8,748 | 3,718 to 3,849 |
| Gallery | 8,016 | 3,657 to 3,752 |

Catalog instantiation shows the same pattern (1,929 and 1,998 against 113 to 135), because it is streaming. Compressing the local Release package's `catalog.wasm` and `catalog.data` at level 9 takes about 1.6 s here, close to the catalog gap. The upstream compression time was not measured separately.

The medians barely move. The upper end of every published first-content range, and of the catalog instantiation range, is mostly the test server and not the app.

**Fix:** Compress every allow-listed file before `listen()` in both servers, then re-measure or note the defect next to the published ranges.

### WR-T5: The measurement report can present leftover samples as current

**File:** `tools/wasm/scenarios/measure.mjs:441-442, 899-901, 971-991, 1048-1053`

**Issue:** Three gaps combine:

- `raw/` is created but never cleared. The comment at 899-900 says the raw run count is asserted before measuring so leftovers cannot hide a blocked app; no such check exists.
- `generateReport` looks at a `blocked` record only when a series has zero runs (974-977). `markdownReport` never prints `blocked`.
- With no expected revision, each series is compared only with its own first run (981), so raster samples from one build and WebGL samples from another pass together.

Scenario: a good local `upstream` run leaves five Chefs samples. In the next run the Chefs publish times out and that case fails. `--case report` then finds the five old samples, ignores the blocked record and writes them as measured.

CI starts from a clean runner, so this mainly affects local reports. It is more serious than the recorded cosmetic "Revision null".

**Fix:** Delete the case's own `raw/catalog-*` or `raw/upstream-*` files at the start of the case. In `generateReport`, throw if any required app has a blocked record, even when samples exist, and require one `revision` and `module_sha256` across all catalog series.

### WR-T6: Every browser scenario can leave its Chrome profile behind on Windows

**File:** `tools/wasm/test.mjs:257-258` (kill at 239-243)

**Issue:** Cleanup runs `taskkill` and then calls `rmSync` five times with no delay, swallowing the error. Chrome's files are still locked at that moment, so all five attempts fail within milliseconds.

There are 492 `uno-cdp-*` directories in this machine's `%TEMP%`, dated 21 to 24 December; the three newest are 6 to 7 MB each. In a reproduction of the same launch, kill and five-try sequence, 6 of 6 profiles stayed with `EPERM` on every try. Runs killed by an outer timeout (WR-T7) also skip cleanup.

**Fix:** Wait between tries. A 200 ms pause succeeded on the first retry in the reproduction, and so did waiting for Chrome's `exit` event.

Do not rely on `rmSync`'s own `maxRetries`/`retryDelay` options: with Node 24.8.0 they returned `EPERM` after 2 ms without waiting.

```js
const pause = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
resources.push(() => {
  for (let i = 0; i < 25; i++) {
    try { rmSync(profile, { recursive: true, force: true }); return; } catch { pause(200); }
  }
  console.warn(`profile not removed: ${profile}`);
});
```

### WR-T7: Outer timeouts kill only the direct child and leave the rest running

**File:** `tools/wasm/test.mjs:93-96`; `tools/wasm/scenarios/catalog.mjs:643`; `tools/wasm/scenarios/measure.mjs:882-884`; `tools/wasm/build.ps1:38`

**Issue:** These calls use `spawnSync` with `timeout` and `SIGKILL`, which ends `pwsh` or `node` but not what they started. A small reproduction (`pwsh` starting a child, 4 s timeout) left the child running.

The outer limit is reachable. `build.ps1` gives each process the full `-TimeoutSec`, while callers allow `BUILD_S + 60` for the whole script. Two slow steps can exceed that while neither exceeds its own limit.

Scenario: a slow build hits the outer limit. The scenario reports a timeout while cargo and emcc keep running, hold the target-directory lock and write into the output the next run validates. For `catalog --case ci`, the orphan is a child scenario's Chrome and its profile.

**Fix:** Give `build.ps1` one deadline and pass each step the time remaining, as `check-dotnet.ps1:47` does with `Get-Remaining`, so its own tree kill always fires first. In the callers, use `spawn` with `killTree` on timeout.

### WR-T8: The hide-and-return check passes on Firefox and WebKit without the page ever being hidden

**File:** `tools/wasm/playwright.mjs:201,210` (claim at 12-13)

**Issue:** If the page does not become hidden, line 201 turns that into a note and continues. `tab.same_page` then compares an undisturbed page with itself and passes.

This is what happens in CI. In run 51347495688, both engine reports contain "second page did not hide the first (engine behaviour)" twice, once per backend, and all four `tab.same_page` checks are `ok: true` with `changed=0`. The file header still says the driver "hides the page and returns". Suspend and resume are therefore untested on these two engines, while the reports show a pass.

**Fix:** Record the check as not covered when the page did not hide, and keep it out of the passed assertions:

```js
const hid = await waitFor(page, 'document.visibilityState === "hidden"', 'hidden').then(() => true, () => false);
// ... return to the page ...
if (hid) check('tab.same_page', /* as today */);
else log.push(`${engine}: hide/return NOT COVERED on ${backend}`);
```

Correct the header, and list the gap wherever the phase claims engine coverage.

### WR-T9: Five copies of the package-freshness logic have drifted apart

**File:** `tools/wasm/scenarios/catalog.mjs:82-101`; `surface.mjs:117-134`; `input-fonts.mjs:45-50`; compare `test.mjs:134-154` and `pump.mjs:335-355`

**Issue:** Two copies behave wrongly in ways the others do not:

- **`--package DIR` is silently ignored** by `surface`, `input-fonts` and `catalog`. `test.mjs:6,581` advertises it for every scenario. Scenario: `test.mjs catalog --package D:\candidate` passes or fails on `target/wasm/...`, and the candidate is never opened.
- **`catalog.mjs packageFor` never compares the digest after a rebuild.** If a file changes during that build, the case runs on a package that matches neither tree and nothing reports it. This includes `--case references`, which writes the reference set that gets committed.

**Fix:** Move one `packageFor(ctx, kind)` into `test.mjs`, expose it on `ctx`, and use it in all scenarios. It should honour `opts.packageDir` and always assert that the final digest matches.

### WR-T10: A failing `git diff` makes a modified tree look clean

**File:** `tools/wasm/build.ps1:653-665`

**Issue:** `Get-SourceDigest` ignores git's exit codes. PowerShell does not stop on a failing native command here, so a failed `git diff HEAD` contributes an empty string.

Reproduced in a throwaway repository with a required clean filter that fails: git printed `fatal: a.bin: clean filter 't' failed`, the script exited 0, and the digest was identical to that of the clean commit. With a working filter the digest differed.

Realistic trigger: the repository tracks `*.png`, `*.ttf`, `*.a` and other files through Git LFS. If the LFS filter cannot run and such a file is modified, a package built earlier from the clean commit is accepted as current. If every git call fails, the function throws, so only a partial failure is silent.

**Fix:** Check `$LASTEXITCODE` after each of the three git calls and throw `SOURCE_DIGEST_GIT_FAILED`.

### WR-T11: Three CI jobs have no timeout and now run on pull requests

**File:** `.github/workflows/ci.yml:28` (`size`), `156` (`miri`), `177` (`capi`)

**Issue:** The jobs predate this phase, but Phase 10 added the `pull_request` trigger. A pull request with a test that never returns now holds up to four runners (`size` runs on two systems) for GitHub's six-hour default. The other jobs in the three workflows all set a limit.

**Fix:** Add a job-level `timeout-minutes` to each, sized from recent run times with some headroom.

## Info

### IN-T1: Playwright's browser binaries are downloaded without a digest check

**File:** `.github/workflows/ci.yml:426-430`

**Issue:** The npm package is fixed by the lockfile, but the Firefox and WebKit archives are not hashed by this workflow. The revision check reads `browsers.json` from that same npm package, and line 430 checks only directory names, so neither says anything about the downloaded bytes. This is Info because the job has a read-only token and no secrets, and the revision is fixed.

**Fix:** Record a SHA-256 of each installed browser directory and compare it with a committed value, or note this as an accepted exception to the "pinned digest" rule.

### IN-T2: Several assertions cannot fail

**File:** `tools/wasm/scenarios/measure.mjs:221,664,863`; `catalog.mjs:849,1169`; `surface.mjs:255`

**Issue:** They add to the assertion count without testing anything:

- `measure.mjs:664` and `catalog.mjs:849` pass the literal `true`.
- `measure.mjs:221` checks that earlier assertions exist.
- `measure.mjs:863` validates an upstream record against hashes taken from the same record.
- `surface.mjs:255` compares a set built from one repeated value with the frame count.
- `catalog.mjs:1169` writes the requested backend name as `actual_backend` instead of the observed one.

**Fix:** Turn the literals into `report.fact`, feed the controls real bad input, and record the observed backend.

### IN-T3: `--timeout-ms` is not the limit it says it is

**File:** `tools/wasm/test.mjs:602-605`

**Issue:** The build allowance (`BUILD_S + 180` s) is always added, even when nothing is built, so a scenario given 60 s can run for more than 20 minutes. The timer also cannot fire while a `spawnSync` call is blocking.

**Fix:** Build in `prepare`, which already has its own limit, and apply `--timeout-ms` alone to `run`.

### IN-T4: The Desktop metrics export is tied to the commit only

**File:** `tools/wasm/scenarios/input-fonts.mjs:470`; `apps/catalog/tests/browser_metrics.rs:89-97`

**Issue:** The export is matched by HEAD revision, not by source digest. After a local change to text layout, an export made earlier at the same commit is still accepted, so the browser is compared with old Desktop numbers.

**Fix:** Store the source digest in the export and compare that.

### IN-T5: A publish timeout discards its log, and other failures are mislabelled

**File:** `tools/wasm/publish-baseline.ps1:137-142,181`

**Issue:** On timeout the script throws before writing the captured output, so the log says only "timeout after N minutes" when the output is needed most. Line 181 labels any failure without its own record as `stage = 'checkout'`, including ones that happen after a successful publish.

**Fix:** Write both output tasks to the log before throwing, and keep a `$stage` variable that is updated at each step.

### IN-T6: A crash in the engine-matrix check can hide the real failures

**File:** `tools/wasm/scenarios/catalog.mjs:1181`

**Issue:** `rmSync(join(injected, 'webkit.json'))` has no `force`. If the WebKit driver exits before writing its report, this throws `ENOENT` and the collected list of failures at the end is never shown.

**Fix:** Add `{ force: true }`.

### IN-T7: The package can be built with no images

**File:** `tools/wasm/build.ps1:633-636`

**Issue:** The font and image lists come from regular expressions over `assets.rs`. The script requires exactly eight fonts, but has no minimum for images. If a reformat stops the image pattern from matching, packaging succeeds without them.

**Fix:** Throw if no image entry matches.

### IN-T8: The web scripts are still treated as optional

**File:** `tools/wasm/build.ps1:615-617,745-750`

**Category:** necessity

**Issue:** `surface.js`, `pump.js` and `input.js` are skipped silently when missing. That was useful while plans 10-02 to 10-04 added them one at a time. All three are now committed in `apps/catalog/web`, and `surface.mjs:135`, `pump.mjs:356` and `input-fonts.mjs:546` each require theirs. The remaining effect is that a package missing one still builds and prints `PACKAGE_OK`.

**Fix:** Copy the three files unconditionally and let a missing one fail the build.

## Not confirmed

Not counted above.

- **The recorded SDK may not be the one that published the upstream apps** (`tools/wasm/publish-baseline.ps1:113-116`, publish directory at 129). `dotnet --version` runs in the caller's directory, where this repository's `global.json` asks for 11.0.101 with `latestFeature`. The publish runs in the app's directory. Neither upstream `global.json` pins an SDK version, so the newest installed release is used there. On this machine both should resolve to 11.0.101. They would differ on a machine that also has a newer major version. Reading the version with `$src` as the working directory removes the question.

---

_Reviewed: 2026-12-24T21:48:20Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

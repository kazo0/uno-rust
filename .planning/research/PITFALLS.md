# Pitfalls Research

**Domain:** Adding Linux, macOS, Android and iOS hosts and screen reader bridges to an existing Rust UI framework that draws everything itself (v2.0 "Every platform")
**Researched:** 2026-12-29
**Confidence:** HIGH for what is in this repo and in Uno's history; MEDIUM for the parts of Linux, macOS and iOS that nobody has tried with this code yet

## How to read this file

Phase numbers do not exist yet. This file uses the owner's order:
**Step 1** v1.0 faults that every host would copy, **Step 2** shared host layer, **Step 3** Linux and macOS, **Step 4** Android, **Step 5** iOS.

Source tags: **[repo]** code or planning files here. **[trial]** the phone and Mac trials. **[uno hash]** a fix in Uno's own host projects, read at `2644c82a6f`; it proves that the fault happened to a team with the same design. **[doc]** official page, listed at the end. **[inference]** my conclusion, not tested.
In tables, a number in brackets is the step that must deal with the row. CO-nn is a row in `v1.0-CARRYOVER.md`. Nothing was built or run for this research.

## Critical Pitfalls

### Pitfall 1: The text contract only pushes, but every new platform also pulls

**What goes wrong:** The Windows IME sends text to the core and asks for little back. The other systems ask questions and rewrite text that is already committed: what is around the caret, what is selected, where is this range on screen, replace this range. If each host invents its own copy of the text to answer, the copy and the TextBox drift apart. Known results in Uno: text applied twice ("HelloHello") [uno bd3df08182], a passive autocorrect region treated as an IME session so the TextBox became read-only [uno e15cd8e005], Backspace dead on some Samsung keyboards [uno 128c0c0a13], a stray space on caret moves from iOS autocorrect [uno 4c1cfd9e43].

**Why it happens:** `HostServices` has only `set_ime_state(enabled, caret, scope)`, and `InputEvent` has only composition start, update, commit and cancel (`crates/uno-host/src/services.rs`, `input_event.rs`) [repo, HIGH]. There is no surrounding text, no selection, no rectangle for a range, and no "replace range". Android `InputConnection`, `UITextInput`, `NSTextInputClient`, Wayland `text-input-v3` and AT-SPI text all need them. Also, CO-01: the IME gets the caret of one edit ago.

**How to avoid:**
- Step 1 fixes CO-01. Step 2 adds one text-input contract: read text, selection, composing range and rectangle for range; write "replace range", "set composing range", "delete around caret", batch begin and end. All offsets in UTF-16, with one rule for `\r` and `\n` (Uno's Android layer converts them).
- Write one platform-neutral state machine, like the pure `ImeState` in `crates/uno-host-win32/src/ime.rs`. Hosts only translate.
- **Check:** one conformance suite replays recorded traces through it: double apply, passive autocorrect region, delete-surrounding instead of a Backspace key, replacement of a committed word, dead key, Korean and Japanese composition, emoji (surrogate pair), password field. Each host adds traces from a real keyboard. Step 2 is not done until Windows and browser run on the new contract and pass.

**Warning signs:** A host file holds its own `String` of the text. A fix starts with "ignore the next change". An IME works in TextBox but not in NumberBox or AutoSuggestBox (CO-168: no tests today).

**Phase to address:** Step 1 (caret), Step 2 (contract), then Steps 3, 4, 5. **Confidence:** HIGH

---

### Pitfall 2: One lost frame stops the window for good

**What goes wrong:** The host marks "a frame is in flight" and waits for an answer. One path never answers, so the window freezes while the app still runs. Uno had this on macOS (a nil drawable left the flag set; one test took down a 60-minute job) [uno 3759cbf999, 3d9731b874], on iOS (pausing the display link raced with a request) [uno 06e3bccb40], and on Android (the first-frame gate was not released after the activity was recreated) [uno 78e770fa4e]. The Android trial also lost the "next animation frame" request when it bypassed `frame` [trial].

**Why it happens here:** In `render_thread.rs` the only results are Presented and Failed. If `create_target` fails, the thread sends Failed and exits, so later submits get no answer [repo, HIGH]. CO-68 (blank window), CO-69, CO-72 (continuous mode stops on an empty frame) and CO-73 (wakes every second) are the same area. A phone or a Mac adds normal cases that are neither: no drawable now, surface gone, app in background.

**How to avoid:**
- Step 1 fixes CO-68, CO-69, CO-72 and CO-73 on Windows. Step 2 moves frame gating out of `host.rs` into one scheduler with four outcomes: presented, skipped (try again), surface lost (wait for a new one), failed (fall back or report). Every submit gets exactly one outcome.
- Pace by the platform: Choreographer, `CADisplayLink`, Wayland frame callback. Do not count on `present` to block: MAILBOX gave 150-260 presents per second in Uno [uno 8f58403d82], and an unpaced macOS thread blocks up to about 1 s in `nextDrawable` [uno f0b23321f0].
- **Check:** a fault-injection target returns "no drawable" N times, then "surface lost", then recovers. The test asserts that a frame arrives after recovery, that at most one frame is in flight, and that an idle page makes 0 wakes in 5 s.

**Warning signs:** The picture moves only when the mouse moves or the window is resized. A test ends by timeout and not by an assert.

**Phase to address:** Step 1 and Step 2; each host proves it in Steps 3, 4, 5. **Confidence:** HIGH

---

### Pitfall 3: The surface or the app goes away while the render thread uses it

**What goes wrong:** Crashes on rotation, on Home, on window close and at exit. On Android the surface is invalid once `surfaceDestroyed` returns. On iOS the system refuses GPU work from the background. Uno examples: crash when native objects died before the render thread stopped [uno 0cf51d311c], a closed iOS window whose display link kept calling into Skia [uno 69316b4d9f], a Vulkan device destroyed before its backend [uno 4f1debff0e].

**Why it happens here:** A Windows window keeps its surface for life, so v1.0 has no pause, resume, "surface lost" or low-memory message [repo, HIGH]. CO-70 already destroys the window before the render thread stops. CO-65, CO-66 and CO-161 mean that the core cannot be started a second time cleanly in one process, but Android can recreate the activity, and `android_main` can run again in the same process [doc, HIGH].

**How to avoid:**
- Step 1: CO-65, CO-66, CO-70, CO-161. Step 2: life cycle messages in the shared layer: pause, resume, surface lost, new surface, low memory.
- Rules: the surface callback returns only after the render thread has confirmed that it let go. The Skia context is made, used and freed on one thread with its GPU context current; if the GPU context is already lost, call `abandon()` and do not free GPU objects.
- iOS: on background stop the link, finish the current frame, commit, call `waitUntilScheduled()`. Apple returns `notPermitted` for later command buffers [doc, HIGH].
- Rotation: handle size, scale and insets as one change. On large Android screens orientation locks are ignored at target API 36 [doc, HIGH], so "portrait only" is not a way out.
- **Check:** a device script does 50 cycles each of Home and return, rotate, and lock and unlock, plus one forced activity recreation. It asserts the same process id where expected, no tombstone, no Metal command buffer error, and a fresh frame after each cycle. A desktop test starts and stops the core 10 times in one process.

**Warning signs:** Crashes only at exit. "Works unless I rotate". A `configChanges` list that grows to hide recreation.

**Phase to address:** Step 1, Step 2, then Steps 4 and 5; window close in Step 3. **Confidence:** HIGH

---

### Pitfall 4: The system calls back while the core is busy, or on another thread

**What goes wrong:** Input disappears or the app panics. In the Win32 host `with_core` uses `try_borrow_mut` and silently skips the work if the core is already borrowed; one such loss was already a review finding (06-REVIEW WR-09) [repo, HIGH]. The Android trial used `borrow_mut()` in callbacks, which panics instead [trial].

**Why it happens:** UIKit, AppKit and JNI call back synchronously far more than Win32: `becomeFirstResponder` asks for text, a resize runs inside a layout call, a screen reader asks for a node in the middle of a focus change. Some calls are on other threads: AccessKit's Linux adapter always calls its handlers from another thread [doc, HIGH]. With `android-activity`, `android_main` has its own thread, while `InputConnection` and TalkBack calls arrive on the Java side [doc for the first part; inference for the second]. The core is `Rc` and thread-local, so an answer from another thread is not possible. UIKit and AppKit views may only be used on the main thread, so on Apple systems the simplest place for the core is the main thread [inference].

**How to avoid:**
- Decide in Step 2: input that arrives while the core is busy goes in a queue and is never dropped. Questions that need an answer now are answered from a snapshot made at the end of each tick.
- Decide at the start of Step 4 which thread owns the core. The Java main thread removes a whole class of cross-thread text and TalkBack calls, but long core work then risks a "not responding" dialog; the trial saw that dialog once.
- **Check:** a counter of dropped events that every host test asserts to be 0. A test host that calls back into the shared layer from inside each `HostServices` entry. `Send` bounds only on the snapshot type, so that a cross-thread core access does not compile.

**Warning signs:** `try_borrow_mut` with an empty else branch. Sleeps or "post it again" in host code.

**Phase to address:** Step 2; proven in Steps 3, 4, 5. **Confidence:** HIGH

---

### Pitfall 5: The screen reader tree is slow, old, or points at the wrong control

**What goes wrong:** Four separate faults, all seen in Uno:
- *Slow without a client:* off-screen checks per arranged element cost 52.6 ms per layout, 1.8 ms after the fix [uno 93a38ef317]; bounds events on layout cost 386 ms, 148 ms after removal [uno 5936beeaad].
- *Old:* the tree could be read but never updated because nobody switched the notifications on [uno 0b9ed76898]; bounds ignored scrolling and scale changes [uno 0af09bef81, 2300282db8].
- *Wrong control:* ids were given again after a rebuild, so an action hit another element [uno 289f1c3802]. Recycled list containers keep an old identity unless items are keyed by item peer.
- *Dead:* one peer that failed stopped the whole bridge [uno 0733db6b4d].

**Why it happens here:** No host has a bridge, and v1.0 ported the peers but never ran them against a real client [repo, HIGH]. The Narrator check was not done. Lists show only realised items, so a naive tree says "8 items" for 1,000. ComboBox does the opposite and realises everything (CO-76).

**How to avoid:**
- Build one shared projection from peers to nodes, once: ids that are never reused, item peers as keys for list items, failures caught per node, passwords always masked, updates in batches at the end of a tick. The bridges only translate it.
- Send the events too. Only 22 source files use the event sink today [repo], so many changes are silent. Go through the list: focus move, page change, flyout open and close, text change, selection, value.
- Start it on the first question from a client, through the existing `listener_exists` gate in `automation_event_sink.rs`.
- Prove the shared part on the first bridge before the second begins. Windows has the richest peer mapping and an available machine; the roadmap should say where the Windows and browser bridges sit in the order.
- **Check (automatic):** with no client, frame time on the list page changes by less than measurement noise and 0 nodes are built. A dump of the tree is compared after scroll, scale change, item insert and page change. A list test asserts position and set size for a 1,000-item list, and that ids stay the same through recycling. One peer that fails on purpose does not empty the tree. A recorded event list for focus move, page change, flyout open and close, and text change is compared on every host.
- **Check (by hand):** the hands-on list in Pitfall 10, with Narrator, Orca, VoiceOver and TalkBack.

**Warning signs:** The reader says nothing after a page change. It reads the item that was there before the scroll. Layout gets slower when a password manager or a test tool is running.

**Phase to address:** Step 2 (shared projection and ids), then each host. Do not leave it for the end of a step. **Confidence:** HIGH

---

### Pitfall 6: Android runs out of thread-local keys after the first page

**What goes wrong:** The app starts, draws, then aborts with "out of TLS keys" when a second page loads more controls [trial, HIGH].

**Why it happens:** Rust's Android targets use emulated thread-locals without native support [doc, HIGH]. Each `thread_local!` takes a key when it is first used, and a process has 128 keys, shared with Android's own code. The trial counted 234 thread-local statics in the core crates; about 600 lines with `thread_local!` exist in the repo. Every new control adds some. Windows, Linux and Apple systems do not show the fault.

**How to avoid:** There are three ways, and the choice is needed before Step 4 is planned:
1. Pinned nightly with `-Zbuild-std` and `-Zhas-thread-local=yes`, plus the NDK's `libclang_rt.builtins`. Worked in the trial. The browser build already uses a pinned nightly.
2. Stable Rust, with all thread-locals folded into a few structs. A large, mechanical change in the core; if chosen, it belongs in Step 2 at the latest.
3. Native thread-locals with a minimum of API 29. Not tested.

**Check:** a CI job on an emulator opens every catalog page in one process. A build or a first-page test does not catch this. With option 2, an `xtask` check also fails on a new `thread_local!` outside the allowed files.

**Warning signs:** An abort with no Rust panic text after navigation. A new control "breaks" an unrelated page on Android only.

**Phase to address:** decision in Step 2, build and check in the first plan of Step 4. **Confidence:** HIGH for the fault, MEDIUM for option 3

---

### Pitfall 7: "Android without Java" works for drawing and then stops

**What goes wrong:** The trial drew at about 61 fps with no Java at all, so the plan may assume that this continues. Then the soft keyboard, TalkBack, window insets and the back gesture all turn out to need Java objects [trial and doc, HIGH].

**Why it happens:**
- `NativeActivity` has no input method support [doc]. Google says never to rely on key events from a soft keyboard [doc, HIGH]. So letters, Backspace and autocorrect do not arrive as keys on many keyboards.
- `AccessibilityNodeProvider` and `InputConnection` are Java classes that must be extended. That needs compiled Java code (dex) in the app; JNI calls alone are not enough (own knowledge, HIGH).
- At target API 36, `KEYCODE_BACK` is no longer dispatched and there is no way out of edge-to-edge drawing [doc, HIGH]. A pure native app gets no Back unless it opts out in the manifest for now, and it draws under the system bars. The trial already drew under the gesture bar.

**How to avoid:** Get the owner's yes or no to a small Java or Kotlin part before Step 4 is planned. If yes: one Activity and one View, with a fixed list of JNI entry points and no logic. AccessKit's Android crate has an `embedded-dex` feature; what it needs from the app was not verified, so check it in phase research.
**Check:** on the target device: type with Gboard with autocorrect on, and with one other keyboard; Backspace over a committed word; back gesture closes a flyout first; TalkBack reads a page; the top bar is not under the status bar.

**Warning signs:** The text demo is shown with a hardware keyboard or `adb shell input text`. The manifest targets API 34, as in the trial.

**Phase to address:** owner decision before Step 4; first text plan in Step 4. **Confidence:** HIGH

---

### Pitfall 8: Taking the shared layer out of the Win32 host breaks the only good host

**What goes wrong:** Windows gets small regressions (lost capture, wrong scale, IME position) that the tests do not see, and the "shared" layer is really Windows with another name.

**Why it happens here:** `host.rs` (1,254 lines) mixes winit code, core state, timers and frame gating in thread-locals that allow one window per thread. `uno-host-win32` takes shared code from `uno-host-headless`, which is the wrong direction [repo, HIGH]. The browser host has its own frame loop, and the Android trial wrote a third one. The clipboard and link start on Windows have no automatic test (CO-145), and the hands-on window checks of v1.0 were never done.

**How to avoid:**
- First do the open hands-on checks on Windows, before the refactor, so that there is a known good state to compare with.
- Move code in commits that only move, then change behaviour in separate commits. Do not mix with Step 1 fixes.
- Take the shape from the two existing users (Windows and browser) plus the trial branches, not from guesses about later platforms. A contract lands in Step 2 only if something in that step uses it: reconversion (IMM32) or TSF (TREE-12) on Windows for reading text, the Windows screen reader bridge for the shared projection, a headless fault target for the scheduler and the life cycle messages. Anything else lands with the first host that needs it, and the C interface only grows at the end.
- Fix the scale path here (CO-54, CO-71), because Wayland and macOS change scale at run time and phones start with an unusual one.
- **Check:** `cargo tree -p uno-host-win32` shows no `uno-host-headless` outside dev-dependencies. No `winit` or Win32 type in the shared crate. All Win32 suites, goldens and size budgets pass unchanged; no golden or threshold is edited. The hands-on Windows list is repeated on the final commit. The browser host uses the same scheduler at the end of the step.

**Warning signs:** `cfg(windows)` in the shared crate. A flag that only one host sets. The step ends and only Windows uses the result.

**Phase to address:** Step 2. **Confidence:** HIGH

---

### Pitfall 9: Pixel tests fail on the new systems and someone widens the tolerance

**What goes wrong:** Tests fail on macOS, Android or arm64 for reasons that are not faults. The quick fix is a wider tolerance, and then real faults pass on Windows too.

**Why it happens here [repo, HIGH]:**
- Skia uses DirectWrite, FreeType or CoreText for glyphs, so the same font file gives different pixels.
- `skia_font.rs` uses Antialias edges on Windows and in the browser but SubpixelAntialias everywhere else, so text edges cannot match the Windows pictures on the new hosts.
- The OpenGL limits come from one laptop (CO-136). 91 tests compare exact pixel values.

**The two macOS failures [inference, not tested]:** they probably have different causes. `composition_underline_golden` measures the bounds of drawn text, so the text rasteriser is the first suspect. `ellipse_stroke_edge_does_not_bleed_fill` has no text at all and compares exact edge values, so arm64 arithmetic or the Skia build is the first suspect. Both pass on x64 Linux and Windows.

**How to avoid:**
- Separate the causes before any change: run both tests on the free `ubuntu-24.04-arm` runner. If only the ellipse fails there, it is the processor and not macOS.
- Do not touch the two tests until the cause is known. After that the choice is a fix, an own reference value for that platform, or a rewritten test; the last two need the owner's approval.
- Reuse the browser method: its own reference set per platform, plus a limit on the difference from Windows. New sets are the owner's decision. Keep the Windows sets and limits as they are.
- Fix CO-140 first: `image-diff --all` ignores `--policy` and stops at the first missing picture.
- **Check:** each platform job prints its reference set, limits, GPU name and font hash. A deliberate 1-pixel shift fails on every platform.

**Warning signs:** A commit that changes a tolerance and a platform in one go. A reference set made on an emulator and used for devices.

**Phase to address:** CO-140 and the arm64 test in Step 1; reference sets in Steps 3, 4, 5. **Confidence:** HIGH for the mechanism, LOW for the cause of each failure

---

### Pitfall 10: A step is called done before a person used it on a real device

**What goes wrong:** All tests are green and the platform is not usable. v1.0 had this: phases marked "passed" too early, ported tests that used another setup than real apps, and one root cause fixed once per symptom [repo, `RETROSPECTIVE.md`, HIGH]. Hands-on checks for window and mouse, touch, Japanese IME, Narrator, catalog look and browser IME are still open.

**Why it happens:** Injected events skip exactly the layer that is new here: the keyboard, the IME, the compositor, the screen reader. Uno found many of its accessibility faults only with a real Orca run [uno 0af09bef81].

**How to avoid:**
- Each host step has a short written hands-on list as an exit criterion, with name, date, device, OS version and commit: type with an IME, autocorrect or dead key; two fingers; rotate or change monitor; clipboard with another app; screen reader through one page, one list and one text box; theme change while running; five minutes idle.
- Verification is about one commit. Repeat it on the last commit of the step.
- Put the risky, never tried part of each step first: iOS typing, clipboard and two fingers were not in the trial.
- Fix a fault in shared code where all hosts pass, and say in the summary which other hosts were checked.
- Keep one list of open points. v1.0 had about 60 files.
- **Check:** the step's VERIFICATION file has the filled list with the commit hash equal to the merged one.

**Warning signs:** "Not tested on a device" in a summary of a finished plan. The hands-on list moves to the next step.

**Phase to address:** every step. **Confidence:** HIGH

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Copy `uno-host-win32` for each platform | Fast first window | CO-65 to CO-73 fixed five times | Never |
| Hidden native text field as the iOS or Android text source | Keyboard works in a day | Two copies of the text; Uno needed a long series of sync fixes [uno 46543edc02, 088225cbb8, 931cc3dec5] | Only as a trial, thrown away |
| Copy Uno's macOS text client | Known code | It ignores `replacementRange`, returns nil for text ranges, and outside an IME reads one UTF-16 unit per key, which loses dead keys and emoji [uno source] | Never; use it as a list of cases |
| X11 through XWayland instead of real Wayland | One Linux host | Blurry at fractional scale; Wayland is in scope by decision | Only as run-time fallback |
| Large `configChanges` list to stop activity recreation | Rotation works | The process can still be killed and restored; the fault returns in the field | Yes, together with one forced recreation test |
| `enableOnBackInvokedCallback="false"` | Old Back key works | Google calls it temporary | First Android plan only |
| CPU drawing as the default on Android | No GPU faults | The trial saw a "not responding" dialog | Emulator fallback only |
| Skip Linux or macOS entries in `size-budget.toml` | No approval needed | Growth is not seen | Until the first measured release build, then the owner approves a number |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach (step) |
|-------------|----------------|-------------------------|
| Wayland configure | Acknowledge at once and draw later. Weston ends the connection [uno 85e72fc041] | Send `ack_configure` only with the frame that uses that size (3) |
| Wayland hidden window | Wait for frame callbacks; none come, so animations never complete [uno b82120685a] | One-shot timer while hidden; test a minimised window with a running Storyboard (3) |
| Wayland decorations | Assume that the compositor draws the title bar. The protocol is optional; GNOME does not offer it (MEDIUM, own knowledge) | Client-side title bar and resize edges; test on GNOME and on KDE or Sway (3) |
| Wayland fractional scale | Round the scale to a whole number, or relayout only the root (CO-54) | `wp_fractional_scale_v1` with a viewport; compare pictures at 125 % and 150 % and after a move to another monitor (3) |
| Wayland text input | Batch in the wrong order, or switch off and on during composition, which cancels it [uno 106c7b9898, 09025df330] | Apply all changes at `done`; check the serial; replay recorded sessions (3) |
| Wayland clipboard | Set it without focus or without a valid serial [uno d8d345e350] | Keep it pending until focus; note that `clipboard_get` is synchronous in `HostServices` and needs a time limit (2, 3) |
| X11 input methods | Trust the environment variables. They can name an IME that is not running [uno a82f051e18] | Ask D-Bus which service runs, IBus or Fcitx; do it without blocking start; caret in root window pixels (3) |
| X11 keyboard and mouse | Auto-repeat seen as release and press [uno ac564bba37]; pointer id of the wrong device broke NavigationView [uno b6ba75ee3f]; an X error ends the process [uno ba0313d7d1] | Detectable auto-repeat; master pointer id; own error handler (3) |
| Keyboard layouts | Shortcuts by physical key; Ctrl+1 fails on AZERTY [uno 17a356be86] | Map by layout with fallback to other levels; test AZERTY and a Cyrillic layout (3) |
| macOS Cmd | Control is hard-coded for editing keys and accelerator priority in `text_editing/mod.rs:101`, `text_box.rs:1637` and `1793`, `password_box.rs:915` [repo, HIGH], so Cmd+C would do nothing | One "platform command key" in shared code, as Uno's `PlatformCommandModifier`; Step 2, because three controls copy the test |
| macOS Option, dead keys, marked text | Option treated as Alt: types and also starts access keys (see CO-06) | Text comes only from `interpretKeyEvents`; marked text goes through the shared contract with its `replacementRange`; test Option+E then E, Option+L on a German layout, and Japanese (1, 3) |
| macOS responder | System beep on arrow keys [uno 7aeffeb529]; Cmd+Q and Cmd+W do nothing | Implement `doCommandBySelector`; app menu with Quit and Close (3) |
| Metal drawable | Take the drawable at frame start and keep it. The pool has 2-3 | Draw in an own texture, take the drawable only to present; size from the drawable, not the layout; `contentsScale` on monitor change [uno 8ad470b894, 576f22a095] (3, 5) |
| Skia on GLES | `assemble_gl_interface` fails on GLES | `assemble_interface`; already found in the trial (4) |
| Skia library name | `locate_library` gives macOS the Linux name, and a missing symbol is seen only when it is called (CO-74) | Names for macOS and iOS; check all needed symbols at start, with a test that uses a cut-down library (1) |
| iOS keyboard | Page stays under the keyboard; no `occluded rect` in `HostServices` | Add insets and keyboard area in Step 2; update when the keyboard changes size, not only when it opens [uno 926aa2f0ae] (5) |
| iOS size | Size reported before the scale gives a first frame of 0 x 0 [uno 1f6d7fdbe3] | One message with size, scale and insets (2) |
| iOS life cycle | App-level callbacks only. Apple: in "the next major release following iOS 26" an app built with the latest SDK must use scenes or "won't launch" [doc] | Scene manifest and scene delegate from the first commit (5) |
| VoiceOver and TalkBack focus | Screen reader focus and keyboard focus made the same thing, which loops or opens the keyboard | Two separate states with a guard; test: swipe over a TextBox does not open the keyboard (4, 5) |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Loop that asks "is an animation active" (2, 4) | Battery use; phone gets warm | Use `next_tick_ns()`; held animations count as active today. Stop indeterminate progress when it is off screen. Check: 0 frames in 5 s on an idle page | Any page with a finished, held animation [trial] |
| Page build in one tick (4, 5) | 100-480 ms with no response on an iPhone 14 [trial] | Measure per page on the phone; set a target with the owner; load in parts only where the measurement says so | Large catalog pages |
| ComboBox makes all items (CO-76) (1, before 4) | 1,000 items take 0.2 s and 2,000 take 1.1 s on a desktop release build | Fix before Step 4; it is a large item | Some hundred items on a phone |
| Accessibility work with no client (2) | Slow layout everywhere | Pitfall 5 | Any long list |
| Per-item screen reader events during a fling (4, 5) | Reader talks late; frames drop | Join structure changes into one per tick [uno 5b8ae3a09b] | Fast scroll with TalkBack |
| GPU memory kept in background (4) | App is killed while hidden; the trial used 404 MB with GPU | Free the Skia cache on pause and on low memory; check with `dumpsys meminfo` | Phones with little memory |
| Desktop numbers used for phones (4, 5) | Slow frames are found late, as in v1.0 | Frame time check on the phone in the first plan of Steps 4 and 5 | Text-heavy or right-to-left pages |
| High refresh rate forgotten (5) | 60 Hz on a 120 Hz iPhone | `CADisableMinimumFrameDurationOnPhone`; ask for the range | Pro iPhones |

## CI and Release Traps

| Trap | Symptoms | Prevention |
|------|----------|------------|
| Full test run on every system (3) | Queue: 5 macOS jobs at once at most [doc]. The size job here already takes up to 110 minutes | On pull requests, new systems run only tests that touch the platform, as Uno does [uno 85c38cf306, 123f2c407e]; full run each night |
| Many small emulator jobs (4) | Uno: 4-5 minutes of setup for about 5 minutes of tests [uno a1bf388cb6] | One emulator job per pull request; split only when it nears its time limit |
| Android emulator on macOS runners (4) | It cannot start: no nested virtualisation on arm64 [doc] | Use Linux runners, which have hardware acceleration |
| Emulator as proof for the GPU (4) | Emulator drivers report false features [uno 9583cd24a7] | Emulator for logic, start-up, 16 KB pages and thread keys; device for speed and pictures |
| A job that dies without a reason (3, 4, 5) | "exit code 255" [uno e1453484d3] | Time limit per test, crash log and full device log as artifact, clear message when the emulator is lost |
| Accessibility tests that wait for idle (4) | Random failures on Android [uno 8517508634] | Wait for the expected record with a time limit |
| "Run it again" as the answer to a flaky test (all) | Real races stay (see Pitfall 2) | A retry is counted and reported; a test that needed it twice gets a row in the one open list |
| macOS runner limits (1) | 3 cores, 7 GB memory, 14 GB disk [doc]; a workspace test build may not fit | Measure once in Step 1; build only the crates of that host |
| Optional job red, merge still possible (1) | CO-132 | Decide per job: required, or nightly with an owner. No third kind |

**Store and packaging rules [doc, HIGH unless marked] (Android 4, iOS 5, macOS 3):**
- *Android 16 KB pages:* new apps and updates that target API 35 or higher need it on 64-bit; from 1 February 2027 updates without it cannot be released. NDK r28 and later align by default; `libSkiaSharp.so` 4.159.0 (64-bit) is aligned [trial]. **Check in CI:** `llvm-objdump -p` shows `2**14` for every `.so`, `zipalign -c -P 16 -v 4` passes, and the app starts on a 16 KB emulator image. The trial phone uses 4 KB pages, so it proves nothing here.
- *Android target:* Google Play asks for API 36 since 31 August 2026. The trial used 34. Start with 36, because it changes Back, insets and orientation.
- *iOS library:* a loose `.dylib` is rejected; it must be a framework in the app. SkiaSharp 4.159.0 ships `libSkiaSharp.framework`, a dynamic library with a minimum of iOS 15.0 [read from the package]. So the app needs iOS 15 or later, must embed and sign the framework, and must load it by its framework path. **Check:** Xcode validation of an archive, not only a run from Xcode.
- *App size:* the trial APK was about 29 MB for one processor type. Skia alone is 10.0 MB on Android arm64, 6.6 MB on iOS and 16.1 MB on macOS [package listing]. Ship an app bundle, not one APK with all types. Record a size per platform from the first release build; the limit itself is the owner's decision.
- *iOS privacy manifest:* the package has no `PrivacyInfo.xcprivacy`. Whether Skia or our code calls a listed API is not checked: phase research in Step 5.
- *macOS:* app outside the store needs signing, hardened runtime and notarisation. The Skia library must be signed with the same identity (MEDIUM).

## Security Mistakes

| Mistake | Risk | Prevention |
|---------|------|------------|
| Signing keys in jobs that run on pull requests of a public repo (before the first signed build) | Stolen certificate or upload key | No workflow uses `secrets.` today; keep it so. Pull requests use the Android debug key and the iOS simulator. Signing only from `main` or a tag, in a GitHub environment with a required reviewer [doc]. **Check:** a CI test fails if `secrets.` appears outside the release workflow |
| `pull_request_target` with checkout of the pull request (1) | Foreign code runs with secrets | Do not use it [doc]. Same CI test |
| The owner's Mac or phone as self-hosted runner (3, 4, 5) | Foreign code on a private machine. GitHub: "should almost never be used for public repositories" | Device tests are started by hand by the owner |
| Certificates, profiles or team id in the repo (before the first signed build) | Cannot be taken back from history | `.gitignore` for `*.p12`, `*.mobileprovision`, `*.keystore`, `*.jks`; secret scanning on; team id from a local file |
| Password in debug output (CO-81) (1) | On phones the log is collected by support tools | Fix in Step 1; test that no log line has the typed text |
| Password in the screen reader tree or the text pull (2) | Real text is given to any client. Uno wrote the mask back over the real password [uno 0b9ed76898] | Shared layer gives only the mask and length, and refuses "read text" to the IME; one test per bridge |
| Links that skip the Launcher check (CO-75) (1) | App opens any address type through the system | Fix in Step 1; every host uses the one checked path |
| Unsafe JNI and Objective-C callbacks that panic (4, 5) | Crash or undefined behaviour | Catch at every entry, as the C interface does; test one panic per host |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Desktop scroll by whole items under a finger (CO-15, CO-155) (1) | List jumps | One pixel-based path; fix in Step 1, test by finger |
| Click runs although the finger left the button (CO-62) (1) | Wrong action by touch | Fix in Step 1 |
| NavigationView at phone width: page title cut, back arrow over the menu button [trial]; long pane title over the content (CO-106); narrow and top modes not complete (CO-101, CO-105) (before 4) | First page looks broken | Fix before Step 4; add a 390-pixel-wide picture test |
| No pinch zoom (CO-110) (4) | Expected on phones | Decide scope; two fingers must at least not break scroll |
| Keyboard opens for a read-only TextBox, or flickers between two boxes (4, 5) | Screen jumps [uno e50cc2c940] | Decide show or hide once per tick, after the focus is final |
| Theme change at run time not complete (CO-42, CO-43) (1) | Phones switch at sunset | Fix in Step 1; hands-on list |
| Missing characters after the first fallback range (CO-11) (1) | Squares in Chinese or Japanese text | Fix in Step 1; new systems have other fallback fonts |
| No custom selection handles or copy menu for touch (4, 5) | Text cannot be copied on a phone | Name it as a requirement or as out of scope; do not leave it silent |

## "Looks Done But Isn't" Checklist

- [ ] **Text input:** often shown with a hardware keyboard. Verify with Gboard autocorrect, a Samsung keyboard if one is available, iOS autocorrect and dictation, Pinyin, Japanese, Korean
- [ ] **IME popup:** verify its place after scroll, on a second monitor, in an empty TextBox (CO-01) and at 150 %
- [ ] **Rendering:** verify after lock and unlock, after an hour in the background, and with a window fully covered
- [ ] **Two windows (desktop):** the Win32 state holds one window per thread. Verify that closing one does not stop the other, or write "one window" as a limit
- [ ] **Screen reader:** verify that focus is spoken after a page change, that a list says "3 of 1,000", that a flyout takes and returns focus, and that a changed text is spoken
- [ ] **Virtualised list:** verify that a reader can swipe past the last visible item
- [ ] **Clipboard:** verify with another app in both directions, also after our app has closed (X11 and Wayland lose the content)
- [ ] **Linux:** verify on a real GNOME and a real KDE or Sway session. WSLg is not enough: Uno needed special cases for it [uno 583386ac83]
- [ ] **No GPU:** verify that software drawing starts and says so. Uno fell to it in silence [uno 8f8381225d]
- [ ] **Start again:** verify Android with "Don't keep activities"
- [ ] **Settings:** LocalSettings is in memory only (CO-159). Verify that a value is there after the system kills the app
- [ ] **XAML prefixes:** platform prefixes always count as Desktop (CO-156). Verify one per platform
- [ ] **Release build:** verify the signed, stripped release build, not the debug build
- [ ] **Ported tests:** 280 tests are marked not applicable for reasons that are no longer true (CO-166). Check the list when a host starts

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| 1 Text contract too small | HIGH after two hosts exist | Stop host work; extend the contract; move all hosts; the C interface may only be extended at the end |
| 2 Frozen window | LOW with one scheduler, HIGH with five | Add the missing outcome and a fault test; run on all hosts |
| 3 Surface crash | MEDIUM | Add the wait in the callback; run the 50-cycle script |
| 4 Lost events | MEDIUM | Turn on the counter; replace skip with queue |
| 5 Reader tree | HIGH if ids are wrong, LOW if only events are missing | Change the id source once in the shared layer; repeat all hands-on lists |
| 6 Thread keys | LOW with nightly, HIGH with folding | Use nightly to continue; plan the folding apart |
| 7 No Java | MEDIUM | Add the small Activity; keep the native part |
| 8 Broken Windows host | LOW if commits only move code | Find the commit with `git bisect`; revert it |
| 9 Tolerance widened | MEDIUM | Restore the old limit from history; run all pictures again; sort by cause |
| 10 Done too early | MEDIUM | Open the step again; do the hands-on list on the current commit |
| Signing key leaked | HIGH | Revoke the certificate, reset the Play upload key, look at the last builds |

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| 1 Text contract | Step 1 caret, Step 2 contract | Trace suite passes on Windows and browser; each host adds its own traces |
| 2 Lost frame | Step 1 faults, Step 2 scheduler | Fault-injection test; 0 idle wakes |
| 3 Surface and life cycle | Step 1 teardown, Step 2 messages, Steps 4 and 5 | 10 starts in one process; 50-cycle device script |
| 4 Callbacks into a busy core | Step 2 | Dropped-event counter is 0; re-entry test host |
| 5 Screen reader tree | Step 2 shared projection, one bridge per host | Tree dumps, 1,000-item list, no cost without client, hands-on list |
| 6 Thread keys | Step 2 decision, Step 4 first plan | All catalog pages in one process on an emulator |
| 7 No Java | Owner decision before Step 4 | Gboard, TalkBack, Back and insets on a device |
| 8 Host refactor | Step 2 | `cargo tree`, unchanged goldens and budgets, Windows hands-on list before and after |
| 9 Pixel tests | Step 1 tool and arm64 run, Steps 3 to 5 sets | 1-pixel shift fails everywhere; Windows limits unchanged |
| 10 Done too early | Every step | VERIFICATION with device, date and merged commit |
| Cmd and Option keys | Step 2 command key, Step 3 macOS | Cmd+C, V, X, A, Z in TextBox, PasswordBox and NumberBox |
| Wayland and X11 details | Step 3 | Hands-on on GNOME plus KDE or Sway; replayed protocol sessions |
| 16 KB pages, API 36 | Step 4 first plan | `llvm-objdump`, `zipalign`, 16 KB emulator |
| Framework, scenes | Step 5 first plan | Archive validation; start with the newest SDK |
| Signing secrets | Before the first signed build | CI test on `secrets.` and `pull_request_target` |

**Phases that need their own research:** Step 2 (text contract across five systems; thread that owns the core on Android), Step 3 Linux (Wayland decorations and input methods), Step 4 (Java part, thread-locals), Step 5 (`UITextInput`, privacy manifest). Step 1 needs none.

**New dependencies:** this file recommends none. Candidates and their versions belong in `STACK.md` and need the owner's approval as a set.

## Questions Only the Owner Can Answer

1. Is a store release part of v2.0, or only builds on own devices? This decides signing, notarisation and store checks.
2. Is a small Java or Kotlin part allowed in the Android host? Without it there is no soft keyboard text and no TalkBack.
3. Android thread-locals: pinned nightly Rust, or a large change in the core on stable Rust? What is the lowest Android version? (iOS cannot go below 15 with the present Skia package.)
4. Where do the Windows and browser screen reader bridges go in the fixed order (Windows in Step 2 would prove the shared part), and may the bridges use the AccessKit crates or must we write our own?
5. Who does the hands-on checks with Narrator, Orca, VoiceOver, TalkBack and the input methods, and can a step wait for them?
6. Which Linux desktops must pass, and is there a real Linux machine? WSL is not enough for Wayland.
7. Are separate reference pictures per platform approved, and which new CI jobs must pass before a merge?

## Sources

**This repo:** `PROJECT.md`, `RETROSPECTIVE.md`, `v1.0-CARRYOVER.md`, `crates/uno-host*`, `crates/uno-gfx-skia`, `crates/uno-element/src/automation` and `text_editing`, `.github/workflows`, `size-budget.toml`, branch `origin/spike/android`, and the trial notes in the milestone brief.
**Uno:** `git log` and source of the macOS, X11, Wayland, Android and Apple UIKit Skia hosts at `2644c82a6f`. Commits are cited in the text; dates run to 2026-12-09.
**SkiaSharp 4.159.0** native packages from NuGet, opened and listed (not run).

**Official pages, read 2026-12-29:**
- [Android 16 KB page sizes](https://developer.android.com/guide/practices/page-sizes), [Play target API](https://developer.android.com/google/play/requirements/target-sdk), [changes at target API 36](https://developer.android.com/about/versions/16/behavior-changes-16), [soft keyboards and key events](https://developer.android.com/training/keyboard-input/commands)
- [Rust Android target base](https://raw.githubusercontent.com/rust-lang/rust/HEAD/compiler/rustc_target/src/spec/base/android.rs), [android-activity](https://docs.rs/android-activity), [accesskit_unix](https://docs.rs/accesskit_unix)
- [Metal in the background](https://developer.apple.com/documentation/metal/preparing-your-metal-app-to-run-in-the-background), [TN3187 scene life cycle](https://developer.apple.com/documentation/technotes/tn3187-migrating-to-the-uikit-scene-based-life-cycle), [TN2435 embedded frameworks](https://developer.apple.com/library/archive/technotes/tn2435/_index.html), [App Store upcoming requirements](https://developer.apple.com/news/upcoming-requirements/)
- [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), [Actions limits](https://docs.github.com/en/actions/reference/limits), [secure use of Actions](https://docs.github.com/en/actions/reference/security/secure-use)

**Not verified:** the cause of the two macOS test failures; native thread-locals at API 29; what `accesskit_android` needs from the app; GNOME decoration behaviour in current versions; Metal behaviour on hosted macOS runners; whether a privacy manifest is needed.

---
*Pitfalls research for: platform hosts and screen reader bridges, v2.0*
*Researched: 2026-12-29*

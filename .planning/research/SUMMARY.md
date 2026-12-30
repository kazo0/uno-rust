# Project Research Summary

**Project:** Uno Platform Rust Port, milestone v2.0 "Every platform"
**Domain:** Platform hosts (Linux, macOS, Android, iOS) and screen reader bridges for an existing Rust UI core
**Researched:** 2026-12-29
**Confidence:** HIGH for the code, the versions and the faults; MEDIUM for the plan; LOW for sizes and for what CI can do on each system

Details are in `STACK.md`, `FEATURES.md`, `ARCHITECTURE.md` and `PITFALLS.md`. `CO-nn` is an item of `v1.0-CARRYOVER.md`.
Ids with a star (like APP-15*) are proposals of `FEATURES.md`. "Checked" means: I read the code, the lock file or the package
myself for this summary. Nothing was built or run.

## Executive Summary

v2.0 brings the same core and the same catalog to four new systems. The controls exist. What is missing is everything around them:
one place that drives frames and survives a lost surface, a text contract that a phone keyboard can ask questions of, system
settings and services, and a bridge to screen readers. Uno's own history shows that these are the parts that break, not the drawing.

The approach is: fix the faults in the code that every host will share, then take one driver (`uno-host-common`) out of the browser
and Windows hosts, then add one thin crate per system. `winit` 0.30.13 stays for the three desktops. Phones get their own thin host:
a small Java Activity on Android, a UIKit view on iOS. Drawing uses GL on Linux, Metal on Apple systems and GLES on Android, all
through the SkiaSharp 4.159.0 libraries. AccessKit carries one shared accessibility tree to the five native systems. The browser gets our own
ARIA layer from the same tree. I propose 21 phases, 12 to 32, in the owner's order, with about 5 to 10 plans each.

The main risks are a text contract that is too small, a frame that is lost and stops the window for good, and a phase that is
called done before a person used it. The answers are: one contract with one recorded test suite, used by Windows and the
browser first; one frame scheduler with a fault test; and a short hands-on list on a real device at the end of every host phase.
Five decisions of the owner change the shape of the roadmap most: AccessKit, a Java part on Android, the thread-local
build on Android, store releases, and right-to-left scripts. All open decisions are in the last section.

## Where the four files disagree

### The four points that were asked

| Point | Answer | Proof (checked) |
|---|---|---|
| **objc2 0.5 or 0.6** | **0.6.5, with the 0.3.2 framework crates** (STACK is right). ARCHITECTURE wants 0.5 to avoid two copies, but two copies cannot be avoided. The price is three crates that are not locked today: `objc2-ui-kit` 0.3.2, `objc2-metal` 0.3.2 and `block2` 0.6.2. | `Cargo.lock` holds both `objc2` 0.5.3 (used by `winit`) and 0.6.5 (used by `softbuffer`, `glutin`, `fontique`). The manifests of `accesskit_macos` and `accesskit_ios` ask for 0.5. Their constructors take `*mut c_void`, so only raw pointers cross between the lines. |
| **Where the accessibility work goes** | Shared tree **and** the Windows bridge: last phase of step 2. Browser ARIA: beside step 3. Linux and macOS bridges: second phase of each host. Android and iOS: the same. | Windows proves the shared part on the machine where the work is done, and only then can the Narrator check pass. The bridge does not need the winit crate: `accesskit_windows` has a plain `Adapter::handle_wm_getobject`, and our `wndproc_hook.rs` already replaces the window procedure. Not tried together yet. The owner must confirm the place (decision 1). |
| **Which of the 61 items come first** | **20 in step 1, 18 in step 2, 22 before Android, 1 is not code.** See the next table. | Read against the code and against what each host copies. |
| **Skia on iOS** | **Dynamic.** ADR 0001 expects a static link, but the package has none. Keep the `dynamic` feature and add a note to the ADR. | The device and simulator files in the NuGet package are Mach-O type 6 (dynamic library), install name `@rpath/libSkiaSharp.framework/libSkiaSharp`, minimum iOS 15.0. `uno-gfx-skia/Cargo.toml` already picks `dynamic` for everything but the browser. How the iOS trial loaded it is not known. |

### The 61 items

FEATURES puts 50 of them before the first host and 11 before Android. That would make step 1 very large. I moved an item later when no host
copies it or when the shared layer is the place where it is fixed.

| Group | Items | Why |
|---|---|---|
| **Step 1, named by the owner** (13) | CO-03, CO-04, CO-05, CO-15, CO-41, CO-62, CO-77, CO-78, CO-87, CO-110, CO-155, CO-156, CO-158 | Rests of v1.0 requirements, the three memory and hang faults, the touch faults |
| **Step 1, needed before code moves** (7) | CO-01, CO-02, CO-68, CO-69, CO-70, CO-72, CO-74 | The caret goes into the text contract. The drawing faults sit in the files that become shared. The Mac CI job needs CO-74 |
| **Step 2, fixed inside the shared layer** (18) | CO-06, CO-11, CO-12, CO-13, CO-42, CO-43, CO-45, CO-54, CO-63, CO-65, CO-66, CO-71, CO-73, CO-75, CO-81, CO-159, CO-161, CO-168 | Scale, start and stop, theme, fonts, links and saved settings all get one home there. Every host needs them on day one |
| **Before Android only** (22) | CO-07, CO-08, CO-16, CO-27, CO-30, CO-31, CO-32, CO-35, CO-47, CO-48, CO-52, CO-55, CO-57, CO-76, CO-84, CO-85, CO-101, CO-106, CO-107, CO-119, CO-157, CO-160 | They behave on Linux and macOS as on Windows today. Phones make them worse: narrow width, touch, little memory |
| **Not code** (1) | CO-152 | The macOS id is given when the requirements are written |

This differs from the sources in two ways. PITFALLS wants CO-11, CO-42, CO-43, CO-65, CO-66, CO-73, CO-75, CO-81 and CO-161 in step 1; I put
them in step 2, still before any new host. It also starts CO-76 in step 1; I put it before Android, which it allows. FEATURES wants the crash items (CO-16, CO-30, CO-47, CO-48, CO-52, CO-55, CO-84, CO-85) and four
text items (CO-07, CO-08, CO-157, CO-168) first; only CO-168 stays before the desktop hosts. The owner should confirm this (decision 2).

### Other disagreements

| Point | Files | Answer |
|---|---|---|
| Text contract | STACK, FEATURES and PITFALLS extend `HostServices`; ARCHITECTURE reads text from the core after each frame | **ARCHITECTURE.** Plain functions in `uno-element`; the C interface follows in the C# milestone. Today a grown table would switch off clipboard and launcher for older C hosts (`services.rs:309`, checked). Fix the two sizes in step 1 anyway, because "write a file" (CO-159) does need a new table entry |
| How the reader tree is updated | STACK: from events; ARCHITECTURE: rebuild after a frame | **Rebuild after a frame, only while a reader is on.** The core reports no focus change today (`automation_peer.rs:312`, checked). Announcements still need an event. Measure on a list of 1,000 items |
| AccessKit glue on desktop | ARCHITECTURE: `accesskit_winit`; STACK: the plain adapters | **Plain adapters.** They do not tie us to a winit version, and on Windows we avoid a second window procedure and the rule that the window must still be hidden (checked) |
| X11 input methods | STACK: XIM through winit; FEATURES: XIM is an anti-feature; PITFALLS: ask D-Bus | **Test winit's XIM first**, with IBus and Fcitx. If it fails, port Uno's D-Bus code. Uno declares XIM functions but never calls them (checked), so D-Bus is the proven way. Reserve plans for it |
| `zbus` version | FEATURES: 6.10.0; STACK: 5.19.0 | **5.19.0.** The manifest of `accesskit_unix` asks for 5.19 (checked) |
| Typing on macOS | ARCHITECTURE: winit first; STACK: own text view | **Own text view.** winit ignores the replacement range and reports no selection (checked in its source). Try it early, not at the end |
| Typing on iOS | FEATURES: a hidden native text field, as Uno does; PITFALLS: never; STACK: own `UITextInput` | **Own `UITextInput` view** on the shared text state. A hidden field is a second copy of the text |
| Java or Kotlin | STACK: Java; others: either | **Plain Java**, no Gradle, no AndroidX. Use AccessKit's plain Android `Adapter` from our own view, without its `embedded-dex` feature |
| Thread of the core on Android | ARCHITECTURE: main thread; PITFALLS: decide in step 4 | **Main thread**, drawing on a render thread. Keyboard and TalkBack need an answer in the same call |
| Frame pacing on macOS | STACK: let `nextDrawable` wait; PITFALLS: do not count on that | One frame in flight, drawable taken only to present. Measure in phase 22; add a display link if it stalls |
| Title bar on Wayland | STACK: winit's frame without title text; FEATURES: draw our own | **winit's frame.** It works on GNOME; the title bar has buttons but no text. The default frame brings `ttf-parser`, which v1.0 ruled out |
| `VisibilityChanged` | FEATURES: missing; ARCHITECTURE: exists, but no host can raise it | ARCHITECTURE is right (`window.rs:295` is private, checked) |
| `image-diff` faults (CO-140) | PITFALLS: step 1; FEATURES: with the desktop hosts | **Step 1.** The Mac and arm64 test runs need the tool |
| Free Mac runners | ARCHITECTURE: HIGH; STACK: LOW | Same page of GitHub. Treat as MEDIUM and see it in the first job |

## Key Findings

### Recommended Stack

Details and the full approval table: `STACK.md`. Nothing here moves winit to 0.31, which is still beta.

**Core technologies:**
- `winit` =0.30.13: window, loop and keyboard on Windows, Linux and macOS. Already locked
- SkiaSharp native packages 4.159.0: one Skia on every system. macOS 12, iOS 15 and glibc 2.27 are the floor they set
- `glutin` =0.32.3 and `softbuffer` =0.4.8: GL and software drawing on Linux. No Vulkan
- AccessKit (`accesskit` =0.25.2 and five adapters): one tree for all native readers. The Android and iOS parts are young
- `objc2` =0.6.5 with 0.3.2 framework crates: Apple systems without Objective-C files
- `jni` =0.22.5, `cargo-ndk` 4.1.2, a pinned nightly compiler and a small Java part: Android
- `zbus` =5.19.0, `arboard` =3.7.0, `smithay-clipboard` =0.7.3: Linux settings and clipboard

**Cost:** 69 crates that are not locked today, 62 of them for Linux, 51 of those through AT-SPI and D-Bus. The Linux size budget has
362,934 bytes left, and the measured binary has no window host in it yet.

### Expected Features

**Must have (table stakes):**
- A window that never stays blank, with GPU first and software as fallback; no frames when idle or hidden
- Pointer, keyboard, one input method that works for Japanese, clipboard text, links and saved settings on every host
- Dark mode, contrast, text scale, system fonts and scale changes while running
- Cmd instead of Ctrl on Apple systems (the controls ask for Control directly today)
- On phones: safe area, on-screen keyboard, back, two-finger zoom, text selection by touch, and a catalog that fits 360 px
- A screen reader that reads and operates every catalog page, also on Windows and in the browser

**Should have (differentiators):**
- A screen reader on Wayland and trackpad pinch on macOS and Linux. Uno has neither

**Defer:** several windows, drag and drop (TREE-10), file dialogs, native views (APP-10), Vulkan (CO-162), iPad windows, autofill, Look Up, loupe

### Architecture Approach

One driver, many loops. The core and input run on the main thread everywhere. Drawing runs on a render thread, except in the browser.

**Major components:**
1. `uno-host-common` (new): `HostDriver`, frame scheduler, render thread with attach and detach, services, Metal surface, `a11y` behind a feature
2. `uno-host-winit` (new): loop, key map, pointer map, GL and software surfaces for the three desktops
3. `uno-host-linux`, `-macos`, `-android`, `-ios` (new): only what the system itself needs
4. `uno-gfx-skia/src/skia_metal_target.rs` (new): Skia on Metal, for macOS and iOS
5. `uno-element` and `uno-appmodel` (changed): frame status, text state and edits, caret after layout, safe area, input pane, back

### Critical Pitfalls

The numbers are those of `PITFALLS.md`.

- **1: The text contract only pushes.** Phones, macOS and Wayland also ask and replace text. One contract, one suite of recorded traces, first on Windows and browser
- **2: One lost frame stops the window.** After a failed surface the render thread ends, and the next frame waits for ever (checked). Give every frame exactly one of four results: presented, skipped, surface lost, failed
- **3: The surface goes away while it is used.** `detach()` returns only when the render thread has let go. Test: 50 cycles of Home, rotate and lock on the device
- **4: Input is lost when the system calls back while the core is busy.** `with_core` skips the work today (checked). Queue it, count it, and test for 0
- **5: The reader tree is slow, old or points at the wrong control.** Ids are never used again, no work without a reader, one broken peer does not stop the rest
- **6: Android ends with "out of TLS keys" on the second page.** Decide the build before phase 29. The CI test must open every page in one process
- **10: A phase is called done too early.** Every host phase ends with a hands-on list: device, date, commit

## Implications for Roadmap

The step is the owner's fixed order. "Plans" is a rough guess (LOW). Phases 25 to 28 belong to step 4 but need no phone, so they can run
beside step 3. A device check at the end of a phase is part of the phase.

| Phase | Step | Name | Depends on | Can run beside | Plans | Own research |
|---|---|---|---|---|---|---|
| 12 | 1 | Drawing faults, start faults and Mac CI | - | 13, 14 | 10 | no |
| 13 | 1 | Touch and scrolling | - | 12, 14 | 7 | no |
| 14 | 1 | Text, keys and theme animations | - (CO-01 after the frame status of 12) | 12, 13 | 8 | no |
| 15 | 2 | One host driver | 12, 14 | 13, 25, 28 | 9 | no |
| 16 | 2 | Shared desktop loop | 15 | 25, 28 | 5 | no |
| 17 | 2 | Text contract, keys and precise scrolling | 14, 16 | 18, 19, 25, 28 | 8 | **yes** |
| 18 | 2 | System settings, services and fonts | 16 | 17, 19, 25, 28 | 9 | no |
| 19 | 2 | Screen reader core and Windows bridge | 16 | 17, 18, 25, 28 | 8 | **yes** |
| 20 | 3 | Linux window, drawing and input | 17, 18 | 22, 24 to 28 | 8 | **yes** |
| 21 | 3 | Linux typing, services and Orca | 19, 20 | 22 to 28 | 8 | **yes**, short |
| 22 | 3 | macOS window with Metal | 17, 18 | 20, 21, 24 to 28 | 8 | **yes**, short |
| 23 | 3 | macOS typing, services and VoiceOver | 19, 22 | 20, 21, 24 to 28 | 7 | **yes** |
| 24 | 3 | Browser services and ARIA | 18, 19 | 20 to 23, 25 to 28 | 8 | **yes** |
| 25 | 4 | Phone width and long lists | 13 | 15 to 24, 26 to 28 | 9 | no |
| 26 | 4 | Phone behaviour in the core | 17 | 18 to 25, 27, 28 | 7 | **yes**, short |
| 27 | 4 | Touch editing and popups | 13, 17 | 18 to 26, 28 | 8 | no |
| 28 | 4 | App faults that end or hang the app | 12 | 15 to 27 | 5 | no |
| 29 | 4 | Android host | 18, 25, 26, 28, end of step 3 | - | 9 | **yes** |
| 30 | 4 | Android typing, services and TalkBack | 17, 19, 27, 29 | - | 8 | **yes** |
| 31 | 5 | iOS host | 22, 26, 29 | 30 | 8 | **yes**, short |
| 32 | 5 | iOS typing, services and VoiceOver | 19, 27, 30, 31 | - | 8 | **yes** |

Phases 17 to 19 wait for 16, because 16 moves the Windows files that they change. Phase 12 is at the limit: if planning gives more than
ten plans, make the Mac and arm64 jobs, the two failing tests and CO-140 a phase of their own.

### Phase 12: Drawing faults, start faults and Mac CI
**Goal:** The code that will become shared never leaves a blank window, and the core is tested on macOS and arm64.
**Rationale:** A fault fixed here is fixed once. Afterwards the move in phase 15 is only a move.
**Delivers:** A core that says what it needs next (`FrameStatus`); a render thread that can lose and regain its surface; software drawing when the GPU
fails; input that is queued and not dropped; a check of the Skia version at start and the file names for macOS, Android and iOS; the one-line GLES change with the
desktop GL tests; two fixed sizes in the C contract; a macOS job, an arm64 job, and the cause of the two failing tests.
**Items:** CO-68, CO-69, CO-70, CO-72, CO-74, CO-77, CO-78, CO-87, CO-140. APP-15*.
**By hand, first:** checks 1 and 5 on Windows, so that a good state is on record before the refactor.
**Avoids:** pitfalls 2 and 3, and wider picture tolerances.

### Phase 13: Touch and scrolling
**Goal:** A finger scrolls lists by pixels, a click can be taken back, and two fingers zoom.
**Rationale:** Touch is wrong today in every list. Zoom builds on the scroll fix.
**Delivers:** One scroll path by pixels, also for FlipView; a button that does not click outside; zoom in ScrollViewer with `Given_ScrollViewer_Zoom.cs`.
**Items:** CO-15, CO-155, CO-62, CO-110. TREE-13b*, rests of LAYT-05, CTRL-01 and CTRL-02.
**By hand:** check 2 on a Windows touch screen; if there is none, on the Pixel in phase 29.

### Phase 14: Text, keys and theme animations
**Goal:** The open rests of ANIM-03, TREE-06, CTRL-02 and XAML-03 are closed, and the input method gets the right caret.
**Rationale:** The text contract of phase 17 stands on the caret fix.
**Delivers:** The caret sent after layout; theme animations in a Storyboard (37 uses in nine Fluent files); access keys that click; XAML prefixes per platform.
**Items:** CO-01, CO-02, CO-03, CO-04, CO-05, CO-41, CO-156, CO-158.
**By hand:** check 3 (Japanese on Windows) and the browser input method check of phase 10.

### Phase 15: One host driver
**Goal:** Windows, browser and headless run on one driver with one frame scheduler.
**Rationale:** Every new host needs the same clock, queue, size and life cycle code. Today it exists three times.
**Delivers:** `uno-host-common`, first with browser and headless, then Windows; four results per frame; one message for size and scale; visibility, pause,
resume and low memory; a core that starts and stops 10 times in one process; no wake-up in 5 s on an idle page.
**Items:** CO-54, CO-63, CO-65, CO-66, CO-71, CO-73, CO-161. APP-16* (host part), APP-17e*.
**Avoids:** pitfalls 2, 3 and 4. Commits either move code or change behaviour, never both. No golden, limit or budget changes.

### Phase 16: Shared desktop loop
**Goal:** The window loop of Windows works for any desktop, and Windows behaves as before.
**Rationale:** Linux and macOS use the same loop. Taking it out before they start avoids two copies.
**Delivers:** `uno-host-winit` with a table of plain functions per desktop; `uno-host-win32` no longer needs `uno-host-headless`; app entry points for any desktop;
an agreed shape for the pointer map.
**Items:** none of the 61.
**By hand:** check 1 again, a real graphics card, and two monitors with different scales.

### Phase 17: Text contract, keys and precise scrolling
**Goal:** Any system can ask for text, selection and place, and can replace a range, with one rule for all.
**Rationale:** This is the most expensive thing to change later. Windows and the browser move onto it first.
**Delivers:** Text state and edit functions; password boxes that accept a phone keyboard and never give away the text; input scopes; a suite of recorded
keyboard traces; one command key (Cmd or Ctrl) for all controls; one-to-one trackpad scrolling.
**Items:** CO-06, CO-81, CO-168. TREE-11a*, TREE-13a*, TREE-14*.
**Avoids:** pitfall 1. **Limit:** Windows and the browser only push text today. The half that asks and replaces is proven by the recorded traces in a test host;
its first real user is phase 23. Windows reconversion (TREE-12) stays out.
**Research:** how the five systems ask for text.

### Phase 18: System settings, services and fonts
**Goal:** Theme, contrast, text scale, language, clipboard, links, saved settings and fonts have one shared path.
**Rationale:** Each host then only connects its system. Windows is the first user of every part.
**Delivers:** Theme changes at run time that reach every control; a clipboard read that can wait; one checked way to open links; settings saved to disk; right
fallback fonts; the app language used for line breaks.
**Items:** CO-11, CO-12, CO-13, CO-42, CO-43, CO-45, CO-75, CO-93, CO-124, CO-159. APP-17a*, 17b*, 17c*, 17d*, 17f*.

### Phase 19: Screen reader core and Windows bridge
**Goal:** Narrator reads and operates every catalog page.
**Rationale:** The shared part is proven once, on the machine at hand, before four other bridges use it.
**Delivers:** One tree from the automation peers with stable ids; actions back into the core; focus and announcements; text positions in text boxes; a UIA test
client in CI; proof that nothing is built when no reader is on.
**Items:** none of the 61. A11Y-03a*, A11Y-03b*.
**By hand:** check 4 (Narrator). **Avoids:** pitfall 5.
**Research:** WinUI peers to AccessKit roles, and AccessKit together with our window procedure.

### Phase 20: Linux window, drawing and input
**Goal:** The catalog runs on X11 and Wayland with mouse, touch and keyboard.
**Rationale:** Window and drawing come before typing and services, so problems of the compositor show early.
**Delivers:** `uno-host-linux`; GL and software; the pointer map; scale of 125 % and 150 %; a window that closes and animates also when hidden; CI on both
window systems; own reference pictures; a measured size.
**Items:** CO-109, CO-136. APP-09.
**Research:** hidden Wayland windows, frames, a compositor for CI.

### Phase 21: Linux typing, services and Orca
**Goal:** Japanese typing, clipboard, dark mode and Orca work on GNOME and on KDE.
**Rationale:** D-Bus serves settings, input methods and Orca, so they belong together.
**Delivers:** Input methods on X11 and Wayland (two plans in reserve for the D-Bus way); clipboard for both; settings from the portal; AT-SPI on both window systems; a build to hand out.
**Items:** CO-145. TREE-11b*, A11Y-03c*.
**By hand:** a real GNOME and a real KDE session. WSL is not enough.

### Phase 22: macOS window with Metal
**Goal:** The catalog runs on the M2 with Metal, trackpad and Cmd shortcuts.
**Rationale:** Metal is shared with iOS, so it is built here first. The Skia part can start after phase 12.
**Delivers:** Skia on Metal; `uno-host-macos`; app menu with Quit, Close and Hide; full screen; key names in tooltips; own reference pictures.
**Items:** CO-108. APP-14*.
**Research:** pacing, and whether hosted Mac runners have Metal.

### Phase 23: macOS typing, services and VoiceOver
**Goal:** Accents, Japanese typing, system settings and VoiceOver work.
**Rationale:** Same split as Linux.
**Delivers:** An own text view with `NSTextInputClient`; clipboard, links and app data; settings while running; the VoiceOver bridge; an `.app` with the Skia library inside.
**Items:** none of the 61. TREE-11c*, A11Y-03d*.
**Research:** the text view over winit's view. Make it the first plan.

### Phase 24: Browser services and ARIA
**Goal:** The browser build has the same services as the other hosts, and a screen reader can use it.
**Rationale:** It needs only the shared parts, so it fills time beside Linux and macOS.
**Delivers:** Launcher, saved data, theme, contrast, scale and copy; hidden ARIA elements from the shared tree; a safe size check for screenshots on 32-bit systems.
**Items:** CO-79. APP-13, A11Y-03g*.
**Research:** ARIA from our tree, and whether `accesskit` compiles for the browser target.

### Phase 25: Phone width and long lists
**Goal:** The catalog is usable at 360 px, and long lists and pages open fast.
**Rationale:** Both faults were seen on the phones, and both can be fixed and tested on Windows.
**Delivers:** Narrow NavigationView with nested items; whole titles; states inside an inline UserControl; a ComboBox that makes only the items it shows; right items in a
zoomed page; page build times measured and improved; pictures at 360, 390 and 412 px.
**Items:** CO-27, CO-35, CO-57, CO-76, CO-101, CO-106, CO-119, CO-169.

### Phase 26: Phone behaviour in the core
**Goal:** Safe area, on-screen keyboard, back and life cycle work in tests, without a phone.
**Rationale:** Uno's tests set these values by hand. The phone hosts then only report them.
**Delivers:** `VisibleBounds`, `InputPane`, back request and the four life cycle events, with Uno's tests; a phone browser as the first real user.
**Items:** CO-99. LAYT-12a*, LAYT-12b*, TREE-16*, APP-16* (events).
**Research:** WinUI's `InputPaneProcessor` and `BackButtonIntegration`.

### Phase 27: Touch editing and popups
**Goal:** Text in a TextBox can be selected and copied by finger, and popups behave on a phone.
**Rationale:** The small text menu uses the popup code, so its faults come along.
**Delivers:** Grippers and the small text menu in TextBox; double click and Shift+click; the right look of a selection; flyout mode faults fixed; the dark layer
behind popups.
**Items:** CO-07, CO-08, CO-31, CO-32, CO-92, CO-107, CO-157, CO-160. TREE-15*.

### Phase 28: App faults that end or hang the app
**Goal:** Handlers of an app and bad numbers can no longer end, hang or fill up the app.
**Rationale:** The files differ from those of the other phone phases, so this small phase can fill any free time after phase 12.
**Delivers:** A limit for handlers that call each other; safe values for dashes, effects, sizes and item widths; brush lists that are cleaned up; one test per fault.
**Items:** CO-16, CO-30, CO-47, CO-48, CO-52, CO-55, CO-84, CO-85.

### Phase 29: Android host
**Goal:** The catalog runs on the Pixel, survives rotation, Home and lock, and respects insets and back.
**Rationale:** First phone. It takes all shared parts and adds the Java shell.
**Delivers:** The build with thread-locals; one Activity and one View in Java; EGL with attach and detach; touch; insets and back for API 36; an emulator job that opens
every page in one process and also runs with 16 KB pages; a debug APK.
**Items:** none of the 61. APP-07.
**By hand:** 50 cycles of Home, rotate and lock; frame times on the device.
**Research:** Java part and its build, NDK r30, back and insets at API 36.

### Phase 30: Android typing, services and TalkBack
**Goal:** Gboard, dark mode, font size and TalkBack work on the Pixel.
**Rationale:** Typing and TalkBack both need the View of phase 29.
**Delivers:** `InputConnection` on the shared text contract, own traces from real keyboards, clipboard, links, settings, the TalkBack bridge.
**Items:** none of the 61. TREE-11d*, A11Y-03e*.
**Research:** `InputConnection` with autocorrect, and AccessKit's plain Android adapter.

### Phase 31: iOS host
**Goal:** The catalog runs on the iPhone at 60 fps with scenes, safe area and two fingers.
**Rationale:** It takes Metal from phase 22 and the phone behaviour from phase 26.
**Delivers:** `uno-host-ios` with a scene from the first commit; Metal view and display link; stop in the background; the embedded and signed Skia framework; a simulator job.
**Items:** none of the 61. APP-08.
**Research:** read the iOS trial branch on the Mac first; scenes; the framework at run time.

### Phase 32: iOS typing, services and VoiceOver
**Goal:** Typing with autocorrect, dictation and Japanese, the clipboard, and VoiceOver work on the iPhone.
**Rationale:** The trial tested none of these, so they get their own phase and not the end of another.
**Delivers:** An own `UITextInput` view, keyboard area, a clipboard that asks only at paste, settings, the VoiceOver bridge, the last hands-on list of the milestone.
**Items:** none of the 61. TREE-11e*, A11Y-03f*.
**Research:** `UITextInput`, the young `accesskit_ios`, the privacy manifest.

### Phase Ordering Rationale

- **Faults, then the move, then new hosts.** The blank window fault is in the file that moves.
- **Browser and headless move first**, because they have the most tests without a window. Windows follows.
- **Every shared contract has a user in its own phase:** Windows and the browser. The one exception is the asking half of the text contract,
  which only a test host uses until phase 23.
- **Each host is split in two:** first window, drawing and pointer; then typing, services and reader. Each half can be shown and checked.
- **Phone work without a phone comes early** (25 to 28), so that phases 29 and 31 hold only Android and iOS work.
- **No phase sets its own picture limits or size budgets.** It measures and asks.

Every item of the 61 is in exactly one phase, and CO-152 is in the requirements step. The 11 items that FEATURES ties to a host are placed
too: CO-79 (24), CO-92 (27), CO-93 (18), CO-99 (26), CO-108 (22), CO-109 (20), CO-124 (18), CO-136 (20), CO-140 (12), CO-145 (21), CO-169 (25).
The other 99 wait.

### Research Flags

Phases that need their own research: **17, 19, 20, 23, 24, 29, 30, 32**. A short check is enough for **21, 22, 26, 31**.

Phases with known patterns (skip research): **12, 13, 14, 15, 16, 18, 25, 27, 28**. The cause and the file are known, and the WinUI and Uno sources are at hand.

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | Versions, licences and binaries were read at the source; I checked the disputed ones again. How well AccessKit fits on phones is MEDIUM |
| Features | HIGH / MEDIUM | HIGH for what Uno, WinUI and this repo do. MEDIUM for what users expect. Sizes are LOW |
| Architecture | HIGH / MEDIUM | HIGH for the code today. MEDIUM for the new layout, which nobody has built |
| Pitfalls | HIGH | Based on this code and on fixes in Uno's history. The cause of the two Mac test failures is LOW |

**Overall confidence:** MEDIUM to HIGH. The order is solid. The number of plans is a guess.

### Gaps to Address

Things to test early. They are not decisions.

- **The iOS trial branch** is only on the Mac. Read it before phase 22 (Metal) and phase 31 (Skia loading, view). Push it if the owner agrees
- **The two Mac test failures:** run both on arm64 Linux first (phase 12). Only then talk about a fix or an own reference
- **Metal on hosted Mac runners** (22) and **the Android emulator on Linux runners** (29): nobody has tried. The first job only prints what it finds
- **AccessKit with our window procedure** (19), and `accesskit` compiled for the browser (24)
- **winit's XIM with IBus and Fcitx**, and a buffer swap on a hidden Wayland window (20, 21)
- **The macOS text view** over winit's view (23)
- **Size:** what the desktop host, AccessKit and `zbus` add on Linux (20, 21)
- **Cost of rebuilding the reader tree** on a long page (19)
- **NDK r30:** the Android trial used r28c. Repeat its build once (29)
- **Android text details** outside a composition: the traces of real keyboards decide them (30)

## Sources

### Primary (HIGH confidence)
- This repo at `0ccc4219`: `render_thread.rs`, `host.rs`, `wndproc_hook.rs`, `services.rs`, `host_contract.rs`, `composition_target.rs`, `text_box.rs`, `password_box.rs`, `window.rs`, `Cargo.lock`, ADR 0001, `size-budget.toml`
- Crate sources: `winit` 0.30.13, `accesskit_windows` 0.35.3, `accesskit_macos` 0.27.3, `accesskit_ios` 0.3.0, `accesskit_unix` 0.24.2, `accesskit_android` 0.10.0
- NuGet packages SkiaSharp 4.159.0 for iOS and macOS, file headers read; crates.io for the disputed versions
- Uno at `2644c82a6f` (input method and accessibility code); the Android trial on `origin/spike/android`
- `.planning/PROJECT.md`, `v1.0-CARRYOVER.md`, `v1.0-REQUIREMENTS.md`, and the four research files with their own source lists

### Secondary (MEDIUM confidence)
- [Android 16 behaviour changes](https://developer.android.com/about/versions/16/behavior-changes-16), [Apple TN3187](https://developer.apple.com/documentation/technotes/tn3187-migrating-to-the-uikit-scene-based-life-cycle), [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners), read by the researchers

### Tertiary (LOW confidence)
- Plan counts and sizes; Metal on hosted runners; the cause of the two Mac test failures

*Research completed: 2026-12-29. Ready for roadmap: yes, once decisions 1 to 12 below are answered or their defaults accepted.*

## Decisions for the owner

### These block the roadmap

The answer changes the number, order or size of phases, or is needed to write the requirements.

| # | Question | Recommended answer | If nothing is decided |
|---|---|---|---|
| 1 | Where do the Windows and browser screen reader bridges go in the fixed order? | Windows at the end of step 2 (phase 19), browser beside step 3 (phase 24) | They have no phase. The Narrator check stays open, and Linux becomes the first test of the shared part |
| 2 | Is the new sort of the 61 items fine: 20 in step 1, 18 in step 2, 22 before Android? | Yes | The list of FEATURES stands, and step 1 grows by about 30 items |
| 3 | AccessKit, or our own bridges? On Windows AccessKit leaves out Scroll, Grid, ItemContainer and Drag, which our peers have. | AccessKit everywhere for v2.0. An own Windows provider later, if exact UIA parity is needed | Phase 19 cannot be planned. Own bridges mean porting about 30,000 lines of Uno and several more phases |
| 4 | Thread-locals on Android: the pinned nightly compiler, or a large change in the core on stable Rust? | Nightly. It worked in the trial, and the browser build uses it already | Phase 29 is blocked. The stable way needs its own phase in step 2 |
| 5 | Is a small Java part allowed in the Android host? | Yes, plain Java, without Gradle and AndroidX | No on-screen typing, no TalkBack and no back gesture. Phases 29 and 30 lose their goal |
| 6 | Are store releases part of v2.0, or only builds on own devices? Is there a paid Apple Developer account? | Own devices only, signed for development. Stores, TestFlight and notarisation later | The plan has no store work. If it is wanted later, it is an extra phase with signing keys and store checks |
| 7 | Several windows, iPad, file dialogs, drag and drop: in v2.0? | No to all. One window that can change its size | The same: they stay out. Several windows would change the core |
| 8 | Which scripts must work? | Typing in Japanese, Chinese and Korean. Arabic and Hebrew are shown, but the right-to-left faults (CO-58 to CO-61) wait | The same. If Arabic or Hebrew is named, one more phase comes before Android |
| 9 | Keep the `Windows.*` APIs that WinUI 3 does not offer (life cycle events, `VisibleBounds`, `BackRequested`)? | Yes, as Uno does | Phase 26 has no API to build, and the phone hosts wait |
| 10 | Is text selection by touch in TextBox in scope? | Yes. Without it nobody can copy text on a phone | It is a silent gap. Phase 27 shrinks by about two plans |
| 11 | The requirement ids: APP-14 for macOS (CO-152) and the other proposed ids? | Take them as in FEATURES | The requirements have no id for macOS |
| 12 | May Vulkan (CO-162, the rest of APP-03) wait past v2.0? | Yes. GLES gave about 61 fps on the phone | It waits, and APP-03 stays partial |

### These can wait until a phase is planned

| # | Question | Decide before | Recommended answer | If nothing is decided |
|---|---|---|---|---|
| 13 | Who does the hands-on checks (Narrator, Orca, VoiceOver, TalkBack, input methods), and may a phase wait for them? | 12 | The owner, with a short written list per phase. A host phase is not done without it | Phases close untested, as in v1.0 |
| 14 | Which CI jobs must pass before a merge? (CO-132) | 12 | Build and core tests on every system. Full picture runs each night. **Decided so by the owner, 2026-12-29** | New jobs can be red without anybody stopping |
| 15 | The two failing tests on the Mac: fix, own reference value, or rewritten test? | end of 12 | Find the cause first, then decide on the evidence | Both tests stay red on the Mac. No tolerance changes |
| 16 | How far does very large phone text scale? | 18 | Stop where WinUI stops. The limit still has to be looked up | Follow WinUI |
| 17 | Approve the dependency set of `STACK.md`? | 19 for AccessKit, 21 for the Linux crates (51 through AT-SPI and D-Bus), 22 for `objc2`, 29 for `jni` | Approve as one set, behind Cargo features | The phase that needs a crate cannot start |
| 18 | Which Linux desktops must pass, and is there a real Linux machine? | 20 | GNOME and KDE, on an old laptop or a virtual machine | Linux stays "tested in CI only" |
| 19 | Are own reference pictures per system approved? | 20 | Yes, through the review the browser uses. Windows pictures and limits stay | Picture tests cannot run on new systems |
| 20 | Size budgets for the new targets, and a larger one for Linux? | end of 20 | Measure first, then approve a number. Keep the 5 % rule | The Linux size job may turn red and stay red |
| 21 | Is a Wayland title bar without title text fine on GNOME? | 20 | Yes for now | winit's default brings back `ttf-parser` |
| 22 | Lowest versions: macOS 12, iOS 15, Android 8 (API 26)? Intel Macs, 32-bit Android? | 22, 29, 31 | These three, and no to both. Skia sets the Apple ones. Target API 36 on Android | The same values are used |
| 23 | Does the Mac app get an Edit menu? | 22 | No. Quit, Close and Hide with the app name | No Edit menu |
| 24 | Text scale in the browser: always 1.0 as in Uno, or follow the browser? | 24 | Keep 1.0 | 1.0 |
| 25 | How fast must a page open on a phone? The iPhone took 100 to 480 ms. | 25 | Measure per page first, then set one number | Times are recorded, but no test fails |

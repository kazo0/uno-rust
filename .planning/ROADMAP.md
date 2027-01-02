# Roadmap: Uno Platform Rust Port

## Milestones

- ✅ **v1.0 Rust core on Windows and the web** - Phases 1-11 (shipped 2026-12-29)
- 🚧 **v2.0 Every platform** - Phases 12-32 (in progress)

## v2.0 — Every platform

v2.0 brings the same core and the same control catalog to Linux, macOS, Android and iOS, usable by touch, keyboard, input methods
and screen readers. The order is fixed by the owner:

1. **Phases 12-14:** repair the faults of v1.0 that every new host would copy.
2. **Phases 15-19:** take one shared host layer out of the Windows and browser hosts. Windows and the browser use every part first.
3. **Phases 20-24:** Linux, macOS and the rest of the browser host.
4. **Phases 25-30:** what phones need from the core, then Android. Phases 25 to 28 need no phone and can run beside step 3.
5. **Phases 31-32:** iOS.

Each new host takes two phases: first window, drawing and pointer, then typing, services and screen reader.

**Conditions for every phase:**

- A phase with something to see or hear is done only after a person checked it on a real device, with date, device and commit
  written down. The owner gets a short list for each phase.
- No golden, tolerance or size budget changes without the owner. A new platform gets its own approved pictures.
- New crates come from the table in `research/STACK.md`. AccessKit is approved. The owner approves the others as a set before the
  phase that needs them.
- The rules of v1.0 stay: no `todo!()`, upstream tests come with the code, and each deviation is written down.

"CO-nn" is an item of [research/v1.0-CARRYOVER.md](research/v1.0-CARRYOVER.md). What each phase delivers in detail, and why, is in
[research/SUMMARY.md](research/SUMMARY.md). "Check 1" to "check 5" are the hands-on checks at the end of the carry-over file.

## Phases

<details>
<summary>✅ v1.0 Rust core on Windows and the web (Phases 1-11) - SHIPPED 2026-12-29</summary>

- [x] Phase 1: Spikes, Baseline and Tooling (15/15 plans) - completed 2026-12-15
- [x] Phase 2: Object Model and API Model (21/21 plans) - completed 2026-12-16
- [x] Phase 3: Layout, Composition, Text and First Pixels (30/30 plans) - completed 2026-12-17
- [x] Phase 4: Styling, Templating, Animation and Binding (18/18 plans) - completed 2026-12-18
- [x] Phase 5: Input, Focus, Gestures and Popups (30/30 plans) - completed 2026-12-18
- [x] Phase 6: XAML Loader, Fluent Theme and Readiness Gate (14/14 plans) - completed 2026-12-19
- [x] Phase 7: Controls Wave 1 - Primitives, Scrolling and Items Machinery (41/41 plans) - completed 2026-12-19
- [x] Phase 8: Controls Wave 2 - Interactive Controls and the Catalog (64/64 plans) - completed 2026-12-20
- [x] Phase 9: XAML Compiler and Theme Trimming (29/29 plans) - completed 2026-12-26
- [x] Phase 10: WebAssembly Host (13/13 plans) - completed 2026-12-25
- [x] Phase 11: Popup, Event and Lost-Edit Fixes (18/18 plans) - completed 2026-12-27

Full details: [milestones/v1.0-ROADMAP.md](milestones/v1.0-ROADMAP.md). What was open at the close:
[research/v1.0-CARRYOVER.md](research/v1.0-CARRYOVER.md).

</details>

- [x] **Phase 12: Drawing Faults, Start Faults and Mac CI** - The window never stays blank, and the core is tested on macOS and arm64 (completed 2026-12-30)
- [x] **Phase 12.1: Animated Images One Frame at a Time** - An animated image holds one picture in memory, as in WinUI, and has no limit on its length (completed 2026-12-31)
- [ ] **Phase 13: Touch and Scrolling** - A finger scrolls by pixels, a click can be taken back, two fingers zoom
- [ ] **Phase 14: Text, Keys and Theme Animations** - The caret, accelerators, access keys, theme animations and XAML prefixes work as in WinUI
- [ ] **Phase 15: One Host Driver** - Windows, browser and headless run on one driver with one frame scheduler
- [ ] **Phase 16: Shared Desktop Loop** - The window loop of Windows can be used by any desktop
- [ ] **Phase 17: Text Contract, Keys and Precise Scrolling** - Any system can ask for text and replace it, by one contract
- [ ] **Phase 18: System Settings, Services and Fonts** - Theme, clipboard, links, saved settings and fonts have one shared path
- [ ] **Phase 19: Screen Reader Core and Windows Bridge** - Narrator reads and operates every catalog page
- [ ] **Phase 20: Linux Window, Drawing and Input** - The catalog runs on X11 and Wayland
- [ ] **Phase 21: Linux Typing, Services and Orca** - Input methods, clipboard, settings and Orca work on GNOME and KDE
- [ ] **Phase 22: macOS Window with Metal** - The catalog runs on the Mac with Metal, trackpad and Cmd shortcuts
- [ ] **Phase 23: macOS Typing, Services and VoiceOver** - Accents, input methods, system settings and VoiceOver work
- [ ] **Phase 24: Browser Services and ARIA** - The browser build has the same services, and a screen reader can use it
- [ ] **Phase 25: Phone Width and Long Lists** - The catalog is usable at 360 px, and long lists and pages open fast
- [ ] **Phase 26: Phone Behaviour in the Core** - Safe area, on-screen keyboard, back and life cycle work without a phone
- [ ] **Phase 27: Touch Editing and Popups** - Text can be selected by finger, and flyouts behave on a phone
- [ ] **Phase 28: App Faults That End or Hang the App** - Handlers and bad numbers of an app can no longer end or hang it
- [ ] **Phase 29: Android Host** - The catalog runs on the Pixel and survives rotation, Home and lock
- [ ] **Phase 30: Android Typing, Services and TalkBack** - On-screen keyboard, settings, clipboard and TalkBack work on the Pixel
- [ ] **Phase 31: iOS Host** - The catalog runs on the iPhone at about 60 fps
- [ ] **Phase 32: iOS Typing, Services and VoiceOver** - On-screen keyboard, settings, clipboard and VoiceOver work on the iPhone

## Phase Details

### Phase 12: Drawing Faults, Start Faults and Mac CI
**Goal**: The code that all hosts will share never leaves a blank window, and the core is tested on macOS and arm64 Linux.
**Depends on**: Nothing
**Requirements**: APP-15, APP-16, TOOL-07
**Carried over**: CO-68, CO-69, CO-70, CO-72, CO-74, CO-77, CO-78, CO-87, CO-140
**Can run beside**: Phase 13, Phase 14
**Own research**: No
**Decided**: build and core tests must pass on every system before a merge; the full picture comparison runs each night (owner, 2026-12-29)
**Decided**: the two tests that fail on the Mac are repaired by correcting the cause or the test, in plan 12-10 (owner, 2026-12-29)
**Note**: If planning gives more than ten plans, the Mac and arm64 jobs, the two failing tests and CO-140 become a phase of their own.
**Success Criteria** (what must be TRUE):
  1. When a test makes the GPU surface fail or takes it away, the catalog window shows its page again, on a new surface or in software, and one empty frame does not stop the next ones.
  2. A Skia library of a wrong version, or one that lacks a function, is reported at start with a message that names the fault, before the first frame.
  3. A gradient with too few positions, an animated image that is too large and a visual inside itself each give an error or a safe picture, and the app goes on drawing.
  4. CI runs the core tests on macOS and arm64 Linux and they pass; the cause of the two failing tests is written down, and no tolerance is wider without the owner.
  5. A person does check 1 (window and mouse) and check 5 (look of the catalog) on Windows, so that a good state is on record before the host code moves.
**Plans**: 10/10 plans complete

Plans:
**Wave 1**
- [x] 12-01-PLAN.md — The surface fails and the window shows its page in software (CO-68), tracer (wave 1)
- [x] 12-02-PLAN.md — Check of the Skia library at start, library for macOS and arm64 Linux (CO-74) (wave 1)
- [x] 12-03-PLAN.md — Checks for gradients and for all frames of an animated image (CO-77, CO-78) (wave 1)
- [x] 12-04-PLAN.md — Frame status of the core, two fixed sizes in the C contract (wave 1)
- [x] 12-05-PLAN.md — `image-diff --all` passes and stops only for the right reason (CO-140) (wave 1)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 12-06-PLAN.md — GL once more, no GL configuration, close order, empty frame (CO-68, CO-69, CO-70, CO-72) (wave 2)
- [x] 12-07-PLAN.md — No visual inside itself (CO-87) (wave 2)
- [x] 12-08-PLAN.md — The test jobs on macOS and arm64 Linux (wave 2)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 12-10-PLAN.md — The two fixes for macOS: Skia's native colour type, the underline against the text advance (wave 3)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 12-09-PLAN.md — Record of the two Mac tests, checks 1 and 5 by the owner (wave 4)

### Phase 12.1: Animated Images One Frame at a Time (INSERTED)
**Goal**: An animated image is decoded one frame at a time, as WinUI does, so its memory does not grow with its length.
**Depends on**: Phase 12
**Requirements**: LAYT-14
**Carried over**: the rest of CO-78
**Can run beside**: Phase 13, Phase 14
**Own research**: No
**Decided**: decode on the UI thread and measure it; decoding in the background, as WinUI does, comes only if the measurement calls for it (owner, 2026-12-29). The limit of 512 MB for all frames together (`MAX_ANIMATION_PIXELS`) stays until this phase is done.
**Upstream**: WinUI `src/dxaml/xcp/components/imaging/WicAnimatedGifDecoder.cpp` and `AsyncImageDecoder.cpp`. Uno decodes all frames at load and keeps them.
**Success Criteria** (what must be TRUE):
  1. An animated image of 1920 x 1080 with 100 frames plays. It holds the current picture and at most one saved picture for each element that shows it, and not all frames.
  2. Each frame of the animated test images has the same pixels as before, also with `DecodePixelWidth`, with frames that go back to an earlier picture, after skipped frames and after a loop.
  3. Two Images with the same source and different start times both play, and neither decodes from the first frame again for each tick.
  4. `MAX_ANIMATION_PIXELS` and its deviation record are gone; the limit for a single picture stays.
  5. The time that one frame of a large image takes on the UI thread is measured and written down, with a decision about decoding in the background.
**Plans**: 6/6 plans complete

Plans:
**Wave 1**
- [x] 12.1-01-PLAN.md — One frame at a time from the file to the `Image`, tracer; the old loop as reference for the pixels (wave 1)

**Wave 2** *(blocked on Wave 1 completion)*
- [x] 12.1-06-PLAN.md — Callers that need only the first picture ask for it (wave 2)

**Wave 3** *(blocked on Wave 2 completion)*
- [x] 12.1-02-PLAN.md — The list of all frames goes: scaling, release, brushes, two Images (wave 3)

**Wave 4** *(blocked on Wave 3 completion)*
- [x] 12.1-03-PLAN.md — Missed frames, a bad frame while playing, five deviation records (wave 4)

**Wave 5** *(blocked on Wave 4 completion)*
- [x] 12.1-04-PLAN.md — Two limits go, 1920 x 1080 with 100 frames, frame time on Windows, faster scaling (CO-78) (wave 5)

**Wave 6** *(blocked on Wave 5 completion)*
- [x] 12.1-05-PLAN.md — Frame time in a browser, decision, checks by the owner (wave 6)

### Phase 13: Touch and Scrolling
**Goal**: A finger scrolls every list by the right distance, a click can be taken back, and two fingers zoom.
**Depends on**: Nothing
**Requirements**: LAYT-05, CTRL-01, TREE-13, TREE-14
**Carried over**: CO-15, CO-62, CO-110, CO-155
**Can run beside**: Phase 12, Phase 14, Phase 15
**Own research**: No
**Success Criteria** (what must be TRUE):
  1. A long ListBox moves exactly as far as the finger, also when it scrolls by items, and a scroll bar arrow or a click on the track moves it by the right distance.
  2. One swipe moves a FlipView by one page.
  3. A Button does not click when the finger or the mouse is let go outside it.
  4. Two fingers zoom a ScrollViewer around the point between them, and the ported upstream tests for scrolling and zoom pass.
  5. A person does check 2 (touch) and tries points 1 to 4 on a Windows touch screen or, if there is none, on a phone in the browser build.
**Plans**: 11/11 plans executed in 7 waves

**Wave 1**
- [x] 13-01-PLAN.md — A finger moves lists of items in pixels, tracer
- [x] 13-02-PLAN.md — A click of a finger can be taken back

**Wave 2** *(blocked on Wave 1)*
- [x] 13-03-PLAN.md — Fling, arrows, track and chaining
- [x] 13-04-PLAN.md — Two fingers, one manipulation

**Wave 3** *(blocked on Wave 2)*
- [x] 13-05-PLAN.md — One swipe turns one page
- [x] 13-06-PLAN.md — Pinch zoom and hit testing in zoomed content

**Wave 4** *(blocked on Wave 3)*
- [x] 13-07-PLAN.md — The order of the scroll events

**Wave 5** *(blocked on Wave 4)*
- [x] 13-08-PLAN.md — Zoom snap points and inertia
- [x] 13-09-PLAN.md — The page "Touch", proof, CI

**Wave 6** *(blocked on Wave 5)*
- [x] 13-10-PLAN.md — Package for a phone, server for the own network, host tests, the owner's check

**Wave 7** *(closes the gap of the verification)*
- [x] 13-11-PLAN.md — The release of a finger stops where the finger is kept; nine upstream tests of touch scrolling; three records

**Cross-cutting constraints**
- No golden, tolerance, policy or budget change; no new crate; no push
- The state between 13-04 and 13-06 is not shown to anyone: the old zoom maths can be reached there

### Phase 14: Text, Keys and Theme Animations
**Goal**: The open rests of text editing, accelerators, theme animations and XAML prefixes are closed, and an input method gets the right caret.
**Depends on**: Nothing
**Requirements**: TREE-15, CTRL-02, TREE-06, ANIM-03, XAML-03
**Carried over**: CO-01, CO-02, CO-03, CO-04, CO-05, CO-41, CO-156, CO-158
**Can run beside**: Phase 12, Phase 13. The plan for CO-01 starts after the frame status of Phase 12 exists.
**Own research**: No
**Success Criteria** (what must be TRUE):
  1. After pasting several lines the caret stands behind the pasted text, and setting `SelectedText` selects the new text.
  2. The caret is as tall as the text at text scale 100 and 150, and the window of the input method opens at the caret after the current edit, also in an empty TextBox.
  3. An accelerator of the app on Ctrl+Left, Ctrl+Home, Ctrl+Back or Ctrl+Delete runs while a TextBox has the focus, and an access key clicks a Button.
  4. Tooltips and other Fluent parts fade in and out, and a XAML part with a platform prefix shows only on that platform, with the loader and with the compiler.
  5. A person types Japanese on Windows (check 3) and in the browser (the open check of phase 10) and sees a tooltip fade.
**Plans**: 9/10 plans executed in 6 waves

**Wave 1**
- [x] 14-01-PLAN.md — The input method gets the caret after the edit, and the caret is as tall as the text, tracer (phase 15 needs only this plan)
- [x] 14-02-PLAN.md — The target platform decides XAML prefixes, in the loader and in the compiler
- [x] 14-03-PLAN.md — A hidden layer for generated animations and layout transitions

**Wave 2** *(blocked on Wave 1)*
- [x] 14-04-PLAN.md — Caret after a paste, `SelectedText` stays selected
- [x] 14-05-PLAN.md — Generated timelines, visual states, modes and clock

**Wave 3** *(blocked on Wave 2)*
- [x] 14-07-PLAN.md — Accelerators of the app come before the text box, an access key clicks
- [x] 14-10-PLAN.md — Bound offsets and the close of the tooltip

**Wave 4** *(blocked on Wave 3)*
- [x] 14-06-PLAN.md — Storyboards accept theme animations, in one step

**Wave 5** *(blocked on Wave 4)*
- [x] 14-08-PLAN.md — Proof for each Fluent control, the ComboBox opens with its animation, upstream tests that waited

**Wave 6** *(blocked on Wave 5)*
- [ ] 14-09-PLAN.md — The owner's check

**Cross-cutting constraints**
- No golden, tolerance, policy or budget change; no new crate; a red picture stops for the owner
- A test that is red before each fix; 14-03 and 14-05 measure the size before their first change

### Phase 15: One Host Driver
**Goal**: Windows, browser and headless run on one host driver with one frame scheduler, which can pause, resume, end and start again.
**Depends on**: Phase 12, Phase 14 (only plans 14-01 and 14-02)
**Requirements**: HOST-01, HOST-02, HOST-03
**Carried over**: CO-54, CO-63, CO-65, CO-66, CO-71, CO-73, CO-161
**From phase 12** (12-VERIFICATION.md): in a run that does not draw continuously, a failed first frame is asked for again; and the clean-up of a context that the driver itself lost (`abandon`) has never run on a real driver, see criterion 6
**Can run beside**: Phase 13, Phase 25, Phase 28
**Own research**: No
**Success Criteria** (what must be TRUE):
  1. The catalog runs on the shared driver on Windows, in the browser and headless, with the same pictures, limits and tests as before.
  2. The app is started, hidden, resumed and ended ten times in one process, and each start shows a working page.
  3. A hidden or idle catalog draws no frame and does not wake up for five seconds.
  4. When the display scale changes, all elements are laid out again at the new scale, and the app gets `DisplayInformation.DpiChanged`.
  5. A person uses the catalog on Windows and in the browser, minimises and restores it and changes the display scale, and finds nothing worse than in Phase 12.
  6. The Windows host asks the graphics driver whether the GL context was reset. After a real reset the page comes back, also when neither Skia nor SwapBuffers reported an error (owner, 2026-12-30).
**Plans**: 10/11 plans executed in 8 waves

**Wave 1**

- [x] 15-01-PLAN.md - `HostDriver` in uno-element with the headless host on it; idle and hidden on a test clock
- [x] 15-02-PLAN.md - Two queues one after the other on one thread, and the upstream timer tests; CO-63, CO-65 in part
- [x] 15-03-PLAN.md - The Windows host asks GL about a reset; test windows take no focus

**Wave 2**

- [x] 15-10-PLAN.md - Threads and roots may end in any order; the rest of CO-65, CO-66, CO-161 in part

**Wave 3**

- [x] 15-04-PLAN.md - The end of an app: nothing calls the old one any more

**Wave 4**

- [x] 15-11-PLAN.md - Nothing keeps the old app alive, and ten starts headless with the catalog

**Wave 5**

- [x] 15-05-PLAN.md - A change of the display scale and `DpiChanged`; CO-54, CO-71

**Wave 6**

- [x] 15-06-PLAN.md - The browser on the driver, the idle case, ten starts on one page (needs 14-02)
- [x] 15-07-PLAN.md - Windows on the driver without continuous drawing; CO-73

**Wave 7**

- [x] 15-08-PLAN.md - Windows starts ten times in one process

**Wave 8**

- [ ] 15-09-PLAN.md - All checks on one commit, then the owner's check

### Phase 16: Shared Desktop Loop
**Goal**: The window loop of Windows works for any desktop, and Windows behaves as before.
**Depends on**: Phase 15
**Requirements**: HOST-04
**Carried over**: None
**Can run beside**: Phase 25, Phase 28
**Own research**: No
**Success Criteria** (what must be TRUE):
  1. Catalog and hello start on Windows from one entry point, and CI builds the same loop and entry point for Linux and macOS without a change to them.
  2. All Windows tests, pictures, limits and size budgets pass unchanged, and the Windows host no longer needs the headless host.
  3. A person does check 1 again on Windows with a real graphics card and moves the window between two monitors with different scales.
**Plans**: 13 plans, one per wave in this order, because `Cargo.lock` and `host.rs` are shared.

- [x] 16-01-PLAN.md — Smallest loop in `uno-host-winit` opens the Windows window; it compiles on Linux and macOS in CI
- [x] 16-02-PLAN.md — The Windows host no longer needs the headless host; new small crate `uno-host-common`
- [x] 16-03-PLAN.md — Surfaces, pacer, keys and render thread move
- [x] 16-04-PLAN.md — Services, settings, keys and timer go through the table
- [x] 16-12-PLAN.md — Scale, GPU surface and window questions go through the table
- [ ] 16-05-PLAN.md — `host.rs` and `element_host.rs` move, nothing else; CI run
- [ ] 16-06-PLAN.md — One entry point on all desktops; both Linux sizes are reported; CI run
- [ ] 16-07-PLAN.md — A run ends in `exiting`; app id and name
- [ ] 16-08-PLAN.md — Visibility, late scale, keys, place for the pointer
- [ ] 16-09-PLAN.md — Calls around each job, GL resize, refresh interval
- [ ] 16-13-PLAN.md — `--software`, order of surfaces, report of surface and device
- [ ] 16-10-PLAN.md — "No drawable now"; one frame now with a time limit
- [ ] 16-11-PLAN.md — Full run, CI and the owner's check

Constraints of all plans: a commit moves code or changes behaviour, never both; 84 pictures byte for byte; the live tests stay as they are; at most 12,000 bytes together; no change to goldens, tolerances, policies or size budgets.

### Phase 17: Text Contract, Keys and Precise Scrolling
**Goal**: Any system can ask for text, selection and place and can replace a range, with one rule for all, and shortcuts and trackpads follow the system.
**Depends on**: Phase 14, Phase 16
**Requirements**: TREE-16, TREE-17, TREE-18, TREE-19
**Carried over**: CO-06, CO-81, CO-168
**Can run beside**: Phase 18, Phase 19, Phase 25, Phase 28
**Own research**: Yes. How the five systems ask for text.
**Success Criteria** (what must be TRUE):
  1. One suite of recorded keyboard traces gives the right text, selection and character places in TextBox, NumberBox and AutoSuggestBox. A test host uses the half that asks and replaces; its first real user is Phase 23.
  2. A password box takes text from the traces of an on-screen keyboard, and its text never appears in an answer to the system or a reader, or in a log.
  3. The shortcuts of the controls use Cmd when the system is an Apple one and Ctrl elsewhere, and Alt or Option with a letter follows the system.
  4. Trackpad scrolling moves the content one to one with the fingers.
  5. A person types Japanese on Windows and in the browser, both now on the new contract, and scrolls with a trackpad. The candidate window follows the caret inside a composition too; since phase 14 it stays at the start of it (14, D-10).
**Plans**: TBD

### Phase 18: System Settings, Services and Fonts
**Goal**: Theme, contrast, text scale, language, clipboard, links, saved settings and fonts have one shared path, with Windows as its first user.
**Depends on**: Phase 16
**Requirements**: APP-17, APP-18, APP-19, APP-20, REND-06
**Carried over**: CO-11, CO-12, CO-13, CO-42, CO-43, CO-45, CO-75, CO-93, CO-124, CO-159
**Can run beside**: Phase 17, Phase 19, Phase 25, Phase 26, Phase 27, Phase 28
**Own research**: No
**Owner decides**: before the phase, how far very large text scales
**Success Criteria** (what must be TRUE):
  1. Dark mode, contrast, text scale, accent colour, animations and language follow the system at start and while the catalog runs, also in controls that were out of the tree during the change.
  2. Text goes both ways between the catalog and another app, a paste can wait for its text, and the app hears when the clipboard changes.
  3. Every link opens through `Launcher`, and an address that is not allowed is refused in every control.
  4. A setting and a file in the app data folders are still there after a restart.
  5. A person checks points 1 to 4 on Windows and sees Latin, Arabic, Hebrew, Japanese, Chinese and Korean text and emoji in the fonts of the system, with line breaks for the app language.
**Plans**: TBD

### Phase 19: Screen Reader Core and Windows Bridge
**Goal**: One accessibility tree comes from the automation peers, and Narrator reads and operates every catalog page.
**Depends on**: Phase 16
**Requirements**: A11Y-04, A11Y-05
**Carried over**: None
**Can run beside**: Phase 17, Phase 18, Phase 25, Phase 26, Phase 27, Phase 28
**Own research**: Yes. Which AccessKit roles fit the WinUI peers, and AccessKit together with our window procedure.
**Success Criteria** (what must be TRUE):
  1. A UI Automation client in CI reads every catalog page through the system, gets the same ids for the same controls, and can press, choose and enter text.
  2. A test shows that no tree is built while no reader is on, and the cost for a list of 1,000 items is measured and written down.
  3. Narrator says each focus change, each announcement and the place of the caret in a text box.
  4. A person reads and operates every catalog page with Narrator, including the flyouts and menus of check 4.
**Plans**: TBD

### Phase 20: Linux Window, Drawing and Input
**Goal**: The catalog runs on Linux under X11 and Wayland with mouse, touch and keyboard.
**Depends on**: Phase 17, Phase 18
**Requirements**: APP-09
**Carried over**: CO-109, CO-136
**Can run beside**: Phase 22, Phase 23, Phase 24, Phase 25, Phase 26, Phase 27, Phase 28
**Own research**: Yes. Hidden Wayland windows, window frames, and a compositor for CI.
**Owner decides**: before the phase, the Linux machine and desktops, the Linux window crates, own pictures for Linux, and a Wayland title bar without text; at its end, the size budget
**Success Criteria** (what must be TRUE):
  1. Every catalog page opens under X11 and under Wayland and works with mouse, touch and keyboard, with a hand pointer over links.
  2. Text and lines are sharp at 125 % and 150 %.
  3. The catalog draws on the GPU, and it shows the same pages in software when there is no GPU.
  4. CI runs the catalog on both window systems against pictures of its own that the owner approved, and the size of the app is measured.
  5. A person uses the catalog in a real GNOME and a real KDE session, also hides, shows and closes the window.
**Plans**: TBD

### Phase 21: Linux Typing, Services and Orca
**Goal**: Input methods, clipboard, links, system settings and Orca work on GNOME and on KDE.
**Depends on**: Phase 19, Phase 20
**Requirements**: TREE-20, APP-21, A11Y-06
**Carried over**: CO-145
**Can run beside**: Phase 22, Phase 23, Phase 24, Phase 25, Phase 26, Phase 27, Phase 28
**Own research**: Yes, short. Test the X11 input method of winit with IBus and Fcitx first.
**Owner decides**: before the phase, the crates for D-Bus and the clipboard
**Success Criteria** (what must be TRUE):
  1. A user types Japanese, Chinese and Korean with IBus and with Fcitx, on X11 and on Wayland, and the list of words opens at the caret.
  2. Text goes both ways between the catalog and another app, links open in the browser of the system, and settings are still there after a restart.
  3. When the user changes dark mode, contrast or text size in GNOME or KDE, the running catalog follows.
  4. With Orca, a user reads and operates every catalog page, under X11 and Wayland.
  5. A person checks points 1 to 4 in a real GNOME and a real KDE session. WSL is not enough.
**Plans**: TBD

### Phase 22: macOS Window with Metal
**Goal**: The catalog runs on the Mac with Metal, trackpad, full screen, an app menu and Cmd shortcuts.
**Depends on**: Phase 17, Phase 18
**Requirements**: APP-14
**Carried over**: CO-108, CO-152
**Can run beside**: Phase 20, Phase 21, Phase 24, Phase 25, Phase 26, Phase 27, Phase 28
**Own research**: Yes, short. Frame pacing, and whether the Mac machines of GitHub have Metal. Read the iOS trial branch on the Mac first.
**Owner decides**: before the phase, the `objc2` crates, own pictures for macOS, and whether the app gets an Edit menu
**Success Criteria** (what must be TRUE):
  1. Every catalog page opens on the Mac, drawn with Metal, and matches pictures of its own that the owner approved.
  2. The trackpad scrolls the content one to one, and the window can change its size and go to full screen and back without a blank or stretched frame.
  3. The app menu has Quit, Close and Hide, Cmd shortcuts work in the controls, and tooltips show the names of the Mac keys.
  4. A person uses the catalog on the Mac with trackpad and keyboard and checks points 1 to 3.
**Plans**: TBD

### Phase 23: macOS Typing, Services and VoiceOver
**Goal**: Accents, input methods, system settings, clipboard and VoiceOver work on the Mac.
**Depends on**: Phase 19, Phase 22
**Requirements**: TREE-21, APP-22, A11Y-07
**Carried over**: None
**Can run beside**: Phase 20, Phase 21, Phase 24, Phase 25, Phase 26, Phase 27, Phase 28
**Own research**: Yes. An own text view over the view of winit; make it the first plan.
**Success Criteria** (what must be TRUE):
  1. A user types Japanese, Chinese and Korean, dead keys and accents of a held key, and puts in emoji from the panel of the system.
  2. Settings are followed while the catalog runs, text goes both ways through the clipboard, links open, and app data is still there after a restart.
  3. With VoiceOver, a user reads and operates every catalog page.
  4. The build gives an `.app` with the Skia library inside, and it starts on another Mac of the owner.
  5. A person checks points 1 to 4 on the Mac.
**Plans**: TBD

### Phase 24: Browser Services and ARIA
**Goal**: The browser build has the same services as the other hosts, and a screen reader can use it.
**Depends on**: Phase 18, Phase 19
**Requirements**: APP-13, A11Y-08
**Carried over**: CO-79
**Can run beside**: Phase 20, Phase 21, Phase 22, Phase 23, Phase 25, Phase 26, Phase 27, Phase 28
**Own research**: Yes. ARIA from our tree, and whether `accesskit` builds for the browser.
**Success Criteria** (what must be TRUE):
  1. A link opens in a new tab through the launcher, and saved settings are still there after the page is loaded again.
  2. The running catalog follows dark mode, high contrast and display scale of the system. Text scale stays 1.0, as in Uno.
  3. A button in the app copies text without a copy key, and a screenshot that is too large gives an error and no crash.
  4. With a screen reader, a user reads and operates every catalog page in the browser.
  5. A person checks points 1 to 4 and types Japanese in the browser once more.
**Plans**: TBD

### Phase 25: Phone Width and Long Lists
**Goal**: Every catalog page is usable at 360 px width, and long lists and pages open fast.
**Depends on**: Phase 13
**Requirements**: CTRL-06, CTRL-07
**Carried over**: CO-27, CO-35, CO-57, CO-76, CO-101, CO-106, CO-119, CO-169
**Can run beside**: Phase 15 to Phase 24, Phase 26, Phase 27, Phase 28
**Own research**: No
**Owner decides**: after the first measurement, how long a catalog page may take to open
**Success Criteria** (what must be TRUE):
  1. At 360, 390 and 412 px every catalog page shows its whole title and a menu button that nothing covers.
  2. The narrow pane shows nested items, a click on the expand arrow does not choose the item, and visual states inside an inline UserControl are seen.
  3. A ComboBox with a long list makes only the items it shows, and a zoomed page makes the right items. The items of ListView and GridView show that the pointer is over them or pressed (found in phase 13).
  4. CI measures the time to open each catalog page and fails when it is above the number of the owner.
  5. A person goes through all catalog pages in a narrow window.
**Plans**: TBD
**UI hint**: yes

### Phase 26: Phone Behaviour in the Core
**Goal**: Safe area, on-screen keyboard, back and life cycle work in the core and in tests, so that the phone hosts only report them.
**Depends on**: Phase 17
**Requirements**: LAYT-12, LAYT-13, TREE-22, APP-23
**Carried over**: CO-99
**Can run beside**: Phase 18 to Phase 25, Phase 27, Phase 28
**Own research**: Yes, short. `InputPaneProcessor` and `BackButtonIntegration` of WinUI.
**Success Criteria** (what must be TRUE):
  1. With a notch, system bars and rounded corners set by a test, content and popups stay clear of them through `VisibleBounds`.
  2. While the keyboard area is open, the focused box, dialogs and flyouts stay visible, and the app reads `InputPane.OccludedRect`.
  3. A back request first closes a popup, ComboBox, dialog or pane, then reaches the app, then leaves it, and cached pages come back as they were.
  4. An app gets `EnteredBackground`, `Suspending`, `Resuming`, `LeavingBackground` and `Window.VisibilityChanged` in the order of Uno.
  5. A person opens the browser build on a phone and types in a box at the bottom of a page: the box stays visible above the on-screen keyboard.
**Plans**: TBD

### Phase 27: Touch Editing and Popups
**Goal**: Text in a TextBox can be selected and copied by finger, and flyouts keep their mode and show their dark layer.
**Depends on**: Phase 13, Phase 17
**Requirements**: TREE-23, CTRL-08
**Carried over**: CO-07, CO-08, CO-31, CO-32, CO-92, CO-107, CO-157, CO-160
**Can run beside**: Phase 18 to Phase 26, Phase 28, Phase 29
**Own research**: No
**Success Criteria** (what must be TRUE):
  1. A user selects text in a TextBox by finger, moves both grippers, and copies, cuts and pastes from the small menu.
  2. Double click selects a word, triple click a paragraph, Shift with click selects a range, and selected text has the colours of WinUI, with and without the focus.
  3. A flyout that is shown again, also in another window, keeps its own mode and works on the right window.
  4. `LightDismissOverlayMode="On"` draws the dark layer behind a popup.
  5. A person tries points 1, 2 and 4 on a Windows touch screen or, if there is none, on a phone in the browser build.
**Plans**: TBD
**UI hint**: yes

### Phase 28: App Faults That End or Hang the App
**Goal**: Handlers of an app and bad numbers can no longer end, hang or fill up the app.
**Depends on**: Phase 12
**Requirements**: OBJM-10
**Carried over**: CO-16, CO-30, CO-47, CO-48, CO-52, CO-55, CO-84, CO-85
**Can run beside**: Phase 15 to Phase 27
**Own research**: No
**Success Criteria** (what must be TRUE):
  1. Handlers that call each other without end, for example `Opened` and `Closed`, are stopped with a clear error, and the app can still be used.
  2. A handler that changes its own control again, or sets the first `ItemTemplate` during measure, does not end the app.
  3. Numbers that are not finite, very small or far too large in dashes, effects, sizes and item widths neither hang the app nor use up its memory.
  4. An app that uses one shared brush for a long time does not grow in memory.
**Plans**: 10/10 plans implemented in 5 waves. Plans 28-06, 28-09 and 28-10 await CI. The owner checks in 28-10 remain open.

**Wave 1**
- [x] 28-01-PLAN.md — One guard and its report stop handlers that undo each other, also through property changes, tracer
- [x] 28-02-PLAN.md — Dashes, number sizes in effects, list of dependents of a shared brush

**Wave 2** *(blocked on Wave 1)*
- [x] 28-03-PLAN.md — Listeners of the framework are never refused; measured limits, cost and size

**Wave 3** *(blocked on Wave 2)*
- [x] 28-04-PLAN.md — ItemsRepeater takes changes during its layout; debug check for open borrows
- [x] 28-05-PLAN.md — A layout cycle is reported and the window is drawn; limit for the depth
- [x] 28-06-PLAN.md — WinUI's number checks, sizes that are not finite, memory of the wrap grid
- [x] 28-07-PLAN.md — Limits for Loaded, x:Bind, selection and collections

**Wave 4** *(blocked on Wave 3)*
- [x] 28-08-PLAN.md — All other pairs of controls, nested Loaded, the C interface
- [x] 28-09-PLAN.md — Handlers that are called directly

**Wave 5** *(blocked on Wave 4)*
- [x] 28-10-PLAN.md — Measurement in Chrome, example program, the owner's check

**Cross-cutting constraints**
- No golden, tolerance, policy or budget change; no new crate; tests that force a stop begin with `runaway_`
- `tool_tip.rs`, `scroll_viewer.rs` and the hosts stay untouched; after the merge with phase 14 two lines of `tool_tip.rs` use the function for the framework

### Phase 29: Android Host
**Goal**: The catalog runs on the Pixel, survives rotation, Home and lock, and respects system bars and back.
**Depends on**: Phase 18, Phase 20, Phase 21, Phase 22, Phase 23, Phase 24, Phase 25, Phase 26, Phase 28
**Requirements**: APP-07
**Carried over**: None
**Can run beside**: Phase 27, if it is still open
**Own research**: Yes. The Java part and its build, NDK r30, back and insets at API 36.
**Owner decides**: before the phase, the `jni` crate and own pictures for Android; at its end, the size budget
**Success Criteria** (what must be TRUE):
  1. A debug APK opens every catalog page by touch in one process, on the Pixel and in a CI emulator, also with 16 KB pages.
  2. The catalog shows the same page after each of 50 rounds of Home, rotation and lock.
  3. Scrolling and animations run at about 60 fps on the Pixel, as in the trial, with the frame times written down.
  4. Content stays clear of the camera and the system bars, and back closes a popup first, then goes back a page, then leaves the app.
  5. A person checks points 1 to 4 on the Pixel, also with two fingers.
**Plans**: TBD

### Phase 30: Android Typing, Services and TalkBack
**Goal**: The on-screen keyboard, system settings, clipboard, links, app data and TalkBack work on the Pixel.
**Depends on**: Phase 17, Phase 19, Phase 27, Phase 29
**Requirements**: TREE-24, APP-24, A11Y-09
**Carried over**: None
**Can run beside**: Phase 31
**Own research**: Yes. `InputConnection` with autocorrect, and the plain Android adapter of AccessKit.
**Success Criteria** (what must be TRUE):
  1. A user types with the on-screen keyboard, with autocorrect, swipe and Japanese, Chinese and Korean input, and the box stays visible above the keyboard.
  2. A password box takes text from the on-screen keyboard, and the keyboard offers no words for it.
  3. Dark mode, font size and language are followed while the catalog runs, text goes both ways through the clipboard, links open, and app data is still there after a restart.
  4. With TalkBack, a user reads and operates every catalog page.
  5. A person checks points 1 to 4 on the Pixel.
**Plans**: TBD

### Phase 31: iOS Host
**Goal**: The catalog runs on the iPhone at about 60 fps with scenes, safe area and two fingers.
**Depends on**: Phase 22, Phase 26, Phase 29
**Requirements**: APP-08
**Carried over**: None
**Can run beside**: Phase 30
**Own research**: Yes, short. Read the iOS trial branch on the Mac first; scenes; the Skia framework at run time.
**Owner decides**: before the phase, own pictures for iOS; at its end, the size budget
**Success Criteria** (what must be TRUE):
  1. The app starts on the iPhone in a scene and opens every catalog page by touch, and a CI job does the same in the simulator.
  2. Scrolling and animations run at about 60 fps on the iPhone, as in the trial, with the frame times written down.
  3. Content stays clear of the notch and the rounded corners, also after rotation, and two fingers zoom.
  4. In the background the app draws nothing, and it comes back with the same page.
  5. A person checks points 1 to 4 on the iPhone.
**Plans**: TBD

### Phase 32: iOS Typing, Services and VoiceOver
**Goal**: The on-screen keyboard, dictation, system settings, clipboard, links, app data and VoiceOver work on the iPhone.
**Depends on**: Phase 19, Phase 27, Phase 30, Phase 31
**Requirements**: TREE-25, APP-25, A11Y-10
**Carried over**: None
**Can run beside**: None
**Own research**: Yes. `UITextInput`, the young iOS adapter of AccessKit, and the privacy manifest.
**Success Criteria** (what must be TRUE):
  1. A user types with the on-screen keyboard, with autocorrect, dictation and Japanese, Chinese and Korean input, and the box stays visible above the keyboard.
  2. The system asks about the clipboard only when the user pastes, and text goes both ways between the catalog and another app.
  3. Dark mode, contrast and text size are followed while the catalog runs, links open, and app data is still there after a restart.
  4. With VoiceOver, a user reads and operates every catalog page.
  5. A person checks points 1 to 4 on the iPhone, as the last hands-on list of the milestone.
**Plans**: TBD

## Progress

Phases run in the order of their numbers. "Can run beside" says which ones may run at the same time.

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 12. Drawing Faults, Start Faults and Mac CI | v2.0 | 10/10 | Complete    | 2026-12-30 |
| 12.1. Animated Images One Frame at a Time | v2.0 | 6/6 | Complete    | 2026-12-31 |
| 13. Touch and Scrolling | v2.0 | 11/11 | In Progress | - |
| 14. Text, Keys and Theme Animations | v2.0 | 9/10 | In Progress | - |
| 15. One Host Driver | v2.0 | 10/11 | In Progress | - |
| 16. Shared Desktop Loop | v2.0 | 2/13 | In Progress | - |
| 17. Text Contract, Keys and Precise Scrolling | v2.0 | 0/TBD | Not started | - |
| 18. System Settings, Services and Fonts | v2.0 | 0/TBD | Not started | - |
| 19. Screen Reader Core and Windows Bridge | v2.0 | 0/TBD | Not started | - |
| 20. Linux Window, Drawing and Input | v2.0 | 0/TBD | Not started | - |
| 21. Linux Typing, Services and Orca | v2.0 | 0/TBD | Not started | - |
| 22. macOS Window with Metal | v2.0 | 0/TBD | Not started | - |
| 23. macOS Typing, Services and VoiceOver | v2.0 | 0/TBD | Not started | - |
| 24. Browser Services and ARIA | v2.0 | 0/TBD | Not started | - |
| 25. Phone Width and Long Lists | v2.0 | 0/TBD | Not started | - |
| 26. Phone Behaviour in the Core | v2.0 | 0/TBD | Not started | - |
| 27. Touch Editing and Popups | v2.0 | 0/TBD | Not started | - |
| 28. App Faults That End or Hang the App | v2.0 | 10/10 | In Progress | - |
| 29. Android Host | v2.0 | 0/TBD | Not started | - |
| 30. Android Typing, Services and TalkBack | v2.0 | 0/TBD | Not started | - |
| 31. iOS Host | v2.0 | 0/TBD | Not started | - |
| 32. iOS Typing, Services and VoiceOver | v2.0 | 0/TBD | Not started | - |

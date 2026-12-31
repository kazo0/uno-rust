# Requirements: Uno Platform Rust Port, v2.0 Every platform

**Defined:** 2026-12-29
**Core Value:** WinUI behavioural fidelity. The port behaves like WinUI/Uno, verified by ported upstream tests and a control catalog.

`CO-nn` is an item of `research/v1.0-CARRYOVER.md`. Requirements of v1.0 are in `milestones/v1.0-REQUIREMENTS.md`. New ids continue
its numbering; `HOST` is new. TREE-11 (input methods) and A11Y-03 (screen readers) of the old v2 list are split into one id per platform below.

"The catalog" is the control catalog app. "A person checks" means: on a real device, with date, device and commit written down.

## v2.0 Requirements

### Open rests of v1.0

- [ ] **LAYT-05**: A user can scroll any list by finger, by scroll bar arrow and by track, and it moves by the right distance in pixels, also when the list scrolls by items; FlipView swipes one page. (CO-15, CO-155)
- [ ] **CTRL-01**: The scroll primitives of Tier 1 (ScrollViewer, ScrollBar, the managed presenter) share that one path by pixels, with the upstream tests ported. (CO-15)
- [ ] **CTRL-02**: In a TextBox, the caret is right after pasting several lines, and setting `SelectedText` selects the new text. (CO-03, CO-04)
- [ ] **TREE-06**: An accelerator of the app on Ctrl with a caret key runs while a TextBox has the focus, and an access key clicks a Button. (CO-05, CO-158)
- [ ] **ANIM-03**: Theme animations in a Storyboard run, so tooltips and other Fluent parts fade as in WinUI. (CO-41)
- [ ] **XAML-03**: XAML with platform prefixes picks the part for the platform it runs on, in the loader and in the compiler. (CO-156)

### Safety and tests

- [x] **APP-15**: A window never stays blank: when the GPU surface fails or is lost, it is made again or drawing goes on in software, and a wrong Skia library is reported at start. (CO-68, CO-69, CO-70, CO-72, CO-74)
- [x] **APP-16**: A gradient with too few positions, an animated image that is too large and a visual inside itself can no longer read foreign memory, use up all memory or hang the frame. (CO-77, CO-78, CO-87)
- [x] **LAYT-14**: An animated image is decoded one frame at a time, as in WinUI: its memory does not grow with the number of frames, and a long one plays. (rest of CO-78)
- [ ] **OBJM-10**: Handlers of an app that call each other, and numbers that are not finite or far too large, no longer end, hang or fill up the app. (CO-16, CO-30, CO-47, CO-48, CO-52, CO-55, CO-84, CO-85)
- [x] **TOOL-07**: The core tests run in CI on macOS and on arm64 Linux and pass. The cause of the two tests that fail on the Mac is known, and no tolerance was widened without the owner. (CO-140)

### Shared host layer (HOST)

- [ ] **HOST-01**: Windows, browser and headless run on one host driver with one frame scheduler, with the same pictures, limits and tests as before.
- [ ] **HOST-02**: A host can pause, resume, hide and end the app and start it again in the same process; a hidden or idle app draws no frames and does not wake up. (CO-63, CO-65, CO-66, CO-73, CO-161)
- [ ] **HOST-03**: When the display scale changes, all elements are laid out again, and the app gets `DisplayInformation.DpiChanged`. (CO-54, CO-71)
- [ ] **HOST-04**: Windows runs on a desktop loop that Linux and macOS can use unchanged, and catalog and hello start on any desktop from the same entry point.

### Text, keys and pointer

- [ ] **TREE-13**: A Button does not click when the finger or mouse is let go outside it. (CO-62)
- [ ] **TREE-14**: A user can zoom a ScrollViewer with two fingers around the point between them. (CO-110)
- [ ] **TREE-15**: The caret has the right height, and the input method gets its place after the current edit, also in an empty TextBox. (CO-01, CO-02)
- [ ] **TREE-16**: A host can ask for the text, selection and place of characters around the caret and can replace a range, by one contract with one suite of recorded keyboard traces. (CO-168)
- [ ] **TREE-17**: A password box takes text from an on-screen keyboard and never gives its text to the system, a reader or a log. (CO-81)
- [ ] **TREE-18**: Shortcuts of the controls use Cmd on Apple systems and Ctrl elsewhere, and Alt or Option with a letter follows the system. (CO-06)
- [ ] **TREE-19**: Trackpad scrolling moves the content one to one with the fingers.
- [ ] **TREE-20**: On Linux, a user can type Japanese, Chinese and Korean with IBus or Fcitx, on X11 and Wayland.
- [ ] **TREE-21**: On macOS, a user can type Japanese, Chinese and Korean, dead keys and held-key accents, and use the emoji panel.
- [ ] **TREE-22**: A back request first closes a popup, ComboBox, dialog or pane, then reaches the app, then leaves it. Cached pages come back as they were. (CO-99)
- [ ] **TREE-23**: A user can select text in a TextBox by finger, with grippers and a small menu, and by double click and Shift with click. (CO-07, CO-08, CO-92, CO-157)
- [ ] **TREE-24**: On Android, a user can type with the on-screen keyboard, with autocorrect, swipe and Japanese, Chinese and Korean input.
- [ ] **TREE-25**: On iOS, a user can type with the on-screen keyboard, with autocorrect, dictation and Japanese, Chinese and Korean input.

### Layout and controls on phones

- [ ] **LAYT-12**: Content and popups can stay clear of the notch, system bars and rounded corners through `VisibleBounds`.
- [ ] **LAYT-13**: While the on-screen keyboard is open, the focused box, dialogs and flyouts stay visible, and the app can read `InputPane.OccludedRect`.
- [ ] **CTRL-06**: Every catalog page is usable at 360 px width: whole titles, a menu button that nothing covers, and nested items in the narrow pane. (CO-27, CO-35, CO-57, CO-101, CO-106)
- [ ] **CTRL-07**: Long lists stay fast: a ComboBox makes only the items it shows, a zoomed page makes the right items, and the time to open each catalog page is measured in CI against a number the owner has set. (CO-76, CO-119, CO-169)
- [ ] **CTRL-08**: Flyouts keep their mode and window when shown again, and `LightDismissOverlayMode="On"` draws the dark layer. (CO-31, CO-32, CO-107, CO-160)

### Settings, services and fonts

- [ ] **APP-17**: Dark mode, contrast, text scale, accent colour, animations and language follow the system at start and while running, in every control, also those out of the tree. (CO-42, CO-43, CO-45)
- [ ] **APP-18**: An app can copy and paste text, wait for a paste and hear about changes, through one contract on every host.
- [ ] **APP-19**: Every link goes through `Launcher` and its check of the address. (CO-75)
- [ ] **APP-20**: Settings and files in the app data folders are still there after a restart. (CO-159)
- [ ] **APP-23**: An app gets `EnteredBackground`, `Suspending`, `Resuming`, `LeavingBackground` and `Window.VisibilityChanged` in Uno's order.
- [ ] **REND-06**: Text in Latin, Arabic, Hebrew, Japanese, Chinese and Korean and emoji shows with the fonts of the system, and line breaks follow the app language. (CO-11, CO-12, CO-13, CO-93, CO-124)

### Hosts

- [ ] **APP-09**: The catalog runs on Linux under X11 and Wayland with mouse, touch and keyboard, sharp at 125 % and 150 %, on the GPU and in software. (CO-109, CO-136)
- [ ] **APP-21**: On Linux, settings, clipboard, links and app data work on GNOME and KDE. (CO-145)
- [ ] **APP-14**: The catalog runs on macOS with Metal, trackpad, full screen, an app menu and Cmd shortcuts. (CO-108, CO-152)
- [ ] **APP-22**: On macOS, settings, clipboard, links and app data work, and the build gives an `.app` that starts on another Mac of the owner.
- [ ] **APP-13**: The browser host has launcher, app data, display information, system theme, high contrast, and copy outside a clipboard event. Text scale stays 1.0, as in Uno. (CO-79)
- [ ] **APP-07**: The catalog runs on Android at the speed of the trial (about 60 fps on the Pixel), survives rotation, Home and lock, and opens every page in one process, also with 16 KB pages.
- [ ] **APP-24**: On Android, settings, clipboard, links and app data work.
- [ ] **APP-08**: The catalog runs on iOS at the speed of the trial (about 60 fps on the iPhone), with scenes, safe area and two fingers, and stops drawing in the background.
- [ ] **APP-25**: On iOS, settings, clipboard, links and app data work, and the system asks about the clipboard only when the user pastes.

### Screen readers

- [ ] **A11Y-04**: One accessibility tree with stable ids comes from the automation peers, takes actions back, and costs nothing while no reader is on.
- [ ] **A11Y-05**: With Narrator on Windows, a user can read and operate every catalog page.
- [ ] **A11Y-06**: The same with Orca on Linux, under X11 and Wayland.
- [ ] **A11Y-07**: The same with VoiceOver on macOS.
- [ ] **A11Y-08**: The same with a screen reader in the browser.
- [ ] **A11Y-09**: The same with TalkBack on Android.
- [ ] **A11Y-10**: The same with VoiceOver on iOS.

## Conditions for every phase

- A phase with something to see or hear is done only after a person checked it. The owner gets a short list for each phase.
- No golden, tolerance or size budget changes without the owner. A new platform gets its own approved pictures.
- New crates come from the table in `research/STACK.md`. AccessKit is approved; the owner approves the others as a set before the phase that needs them.

## Future Requirements

Known, not in this milestone.

- **PROJ-01**, **ABI-06**: the C# projection and what it needs from the C interface. The milestone after v2.0.
- **APP-26**: Delivery through stores, TestFlight and notarisation.
- **APP-27**: File dialogs.
- **APP-28**: Several windows on Linux and macOS, and iPad windows.
- **APP-03** rest: Vulkan. (CO-162)
- **TREE-10** drag and drop, **TREE-12** text services on Windows.
- **LAYT-15**: The right-to-left faults CO-58 to CO-61. Arabic and Hebrew are shown, as today.
- **CTRL-05** other controls, **LAYT-11**, **ANIM-05**, **REND-04**, **REND-05**, **APP-10**, **APP-11**, **APP-12**: as described in `milestones/v1.0-REQUIREMENTS.md`.
- The other 99 carry-over items, sorted in `research/FEATURES.md`, "Can wait".

## Out of Scope

The exclusions of v1.0 stay. New ones:

| Feature | Reason |
|---|---|
| Apple or Material look for controls | The port behaves and looks like WinUI. |
| Native text, date or time controls drawn over ours | A second layer above Skia with its own look and tests. |
| Drawing to a Linux screen without a desktop | No input method and no reader there. |
| Intel Macs, 32-bit Android, systems older than macOS 12, iOS 15 or Android 8 | Skia sets the Apple limits; no device to test on. |
| Several windows on phones | Uno has one. |
| An own Windows UI Automation provider | AccessKit is enough for v2.0. It leaves out Scroll, Grid, ItemContainer and Drag; look at it again if exact parity is needed. |

## Traceability

Which phase closes which requirement. Each requirement has exactly one phase.

| Requirement | Phase | Status |
|-------------|-------|--------|
| APP-15 | Phase 12 | Complete |
| APP-16 | Phase 12 | Complete |
| TOOL-07 | Phase 12 | Complete |
| LAYT-14 | Phase 12.1 | Complete |
| LAYT-05 | Phase 13 | Pending |
| CTRL-01 | Phase 13 | Pending |
| TREE-13 | Phase 13 | Pending |
| TREE-14 | Phase 13 | Pending |
| CTRL-02 | Phase 14 | Pending |
| TREE-06 | Phase 14 | Pending |
| ANIM-03 | Phase 14 | Pending |
| XAML-03 | Phase 14 | Pending |
| TREE-15 | Phase 14 | Pending |
| HOST-01 | Phase 15 | Pending |
| HOST-02 | Phase 15 | Pending |
| HOST-03 | Phase 15 | Pending |
| HOST-04 | Phase 16 | Pending |
| TREE-16 | Phase 17 | Pending |
| TREE-17 | Phase 17 | Pending |
| TREE-18 | Phase 17 | Pending |
| TREE-19 | Phase 17 | Pending |
| APP-17 | Phase 18 | Pending |
| APP-18 | Phase 18 | Pending |
| APP-19 | Phase 18 | Pending |
| APP-20 | Phase 18 | Pending |
| REND-06 | Phase 18 | Pending |
| A11Y-04 | Phase 19 | Pending |
| A11Y-05 | Phase 19 | Pending |
| APP-09 | Phase 20 | Pending |
| TREE-20 | Phase 21 | Pending |
| APP-21 | Phase 21 | Pending |
| A11Y-06 | Phase 21 | Pending |
| APP-14 | Phase 22 | Pending |
| TREE-21 | Phase 23 | Pending |
| APP-22 | Phase 23 | Pending |
| A11Y-07 | Phase 23 | Pending |
| APP-13 | Phase 24 | Pending |
| A11Y-08 | Phase 24 | Pending |
| CTRL-06 | Phase 25 | Pending |
| CTRL-07 | Phase 25 | Pending |
| TREE-22 | Phase 26 | Pending |
| LAYT-12 | Phase 26 | Pending |
| LAYT-13 | Phase 26 | Pending |
| APP-23 | Phase 26 | Pending |
| TREE-23 | Phase 27 | Pending |
| CTRL-08 | Phase 27 | Pending |
| OBJM-10 | Phase 28 | Pending |
| APP-07 | Phase 29 | Pending |
| TREE-24 | Phase 30 | Pending |
| APP-24 | Phase 30 | Pending |
| A11Y-09 | Phase 30 | Pending |
| APP-08 | Phase 31 | Pending |
| TREE-25 | Phase 32 | Pending |
| APP-25 | Phase 32 | Pending |
| A11Y-10 | Phase 32 | Pending |

**Coverage:**
- v2.0 requirements: 55 total
- Mapped to phases: 55
- Unmapped: 0

| Phase | Requirements |
|-------|--------------|
| Phase 12 | 3 |
| Phase 12.1 | 1 |
| Phase 13 | 4 |
| Phase 14 | 5 |
| Phase 15 | 3 |
| Phase 16 | 1 |
| Phase 17 | 4 |
| Phase 18 | 5 |
| Phase 19 | 2 |
| Phase 20 | 1 |
| Phase 21 | 3 |
| Phase 22 | 1 |
| Phase 23 | 3 |
| Phase 24 | 2 |
| Phase 25 | 2 |
| Phase 26 | 4 |
| Phase 27 | 2 |
| Phase 28 | 1 |
| Phase 29 | 1 |
| Phase 30 | 3 |
| Phase 31 | 1 |
| Phase 32 | 3 |

---
*Requirements defined: 2026-12-29*

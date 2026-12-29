# Feature Research

**Domain:** a WinUI/Uno UI framework in Rust, new hosts for Linux, macOS, Android and iOS
**Milestone:** v2.0 "Every platform"
**Researched:** 2026-12-29 (this repo at `0ccc4219`, Uno at `2644c82a6f`, WinUI at `14364e6c`)
**Confidence:** HIGH for what Uno, WinUI and this repo do (read in the source). MEDIUM for what users expect. LOW for sizes, which are rough guesses, and for what CI can do on each system, which nobody has tried.

This file covers only what is new: hosts, input, services and accessibility. The controls exist already.

## How to read this file

- **Kind:** T = table stakes, D = differentiator. Anti-features have their own table.
- **Size:** S is up to a day, M a few days, L a week or more.
- **Check:** A = automated test with the headless host. C = CI job on that system. H = by hand on a device.
- **API source:** W = in WinUI 3 C++. U = a `Windows.*` API from UWP that Uno keeps. N = only in Uno, or our own.
- **Ids:** APP-07, APP-08, APP-09, APP-13, TREE-10, TREE-11 and A11Y-03 exist. Ids marked * are proposals. APP-14 and later, TREE-13 and later, and LAYT-12 are free today.
- `CO-nn` is an item of `v1.0-CARRYOVER.md`.

Correction to the brief: at the pinned commit Uno's host projects are named `src/Uno.UI.Runtime.{X11,Wayland,Linux,MacOS,Android,AppleUIKit,Win32,WebAssembly.Browser}`, without `Skia` in the name. Services for phones and browser are in `src/Uno.WinRT`.

## What shapes the scope

1. **The host contract is too small for a phone.** `HostServices` and `InputEvent` in `crates/uno-host` have nothing for: suspend and resume, safe area, on-screen keyboard, back, change of theme or text scale, text around the caret, precise scrolling, pinch, writing a file, accessibility. If each host adds its own way, the work is done four times. (HIGH)
2. **The core lacks the API behind it too.** There is no `Suspending`/`Resuming`, `InputPane`, `VisibleBounds` or `SystemNavigationManager` in our code. These parts can be written and tested on Windows with the headless host, before any phone work. (HIGH)
3. **Ctrl is fixed in the code.** `text_box.rs`, `keyboard.rs`, `selector.rs`, `combo_box.rs` and `scroll_content_presenter_managed.rs` ask for Control. On a Mac, Cmd+C would do nothing. (HIGH)
4. **Uno has gaps that we should not copy.** Its Wayland host has no screen reader support: the AT-SPI code is only in the X11 project, not in the shared Linux project. Its macOS host does not handle the trackpad pinch: no `magnify` in the C# or Objective-C sources. (HIGH, searched twice)
5. **Several of these APIs are not WinUI 3.** `Suspending` and its three sister events stand in WinUI's IDL behind `Feature_UwpSupportApi`. `VisibleBounds` and `SystemNavigationManager` are UWP. `VisibleBoundsPadding` is Uno's own. WinUI C++ gives the model for the on-screen keyboard (`InputPaneProcessor.cpp`, `BringIntoViewHandler.cpp`) and for closing popups with back (`BackButtonIntegration`). (HIGH)

## Feature Landscape

### Table stakes that all hosts share

Build these once, in the core and the shared host layer. Every host then only connects them.

| Id | Feature | Size | API | Depends on | Check |
|---|---|---|---|---|---|
| APP-15* | **Drawing never leaves a blank window.** GPU first, software when it fails. A lost surface is made again | M | N | CO-68, CO-69, CO-70, CO-72, CO-74 | A: a surface factory that fails. H |
| APP-16* | **Life cycle and visibility.** `EnteredBackground`, `Suspending`, `Resuming`, `LeavingBackground`, `Window.VisibilityChanged`. No frames while hidden, none while idle | M | U | CO-63, CO-65, CO-66, CO-73, CO-161 | A: order of events. H: battery on phones |
| LAYT-12a* | **Safe area.** The host reports insets, the core gives `VisibleBounds`, and content and popups can avoid the notch and the gesture bar | M | U, N | Window size event (exists) | A: port `Given_VisibleBoundsPadding.cs` (1 test). H |
| LAYT-12b* | **On-screen keyboard.** `InputPane` with `OccludedRect`. The focused box scrolls into view with 20 px margin; ContentDialog, AutoSuggestBox and flyouts stay above the keyboard | L | W, U | BringIntoView (exists), CO-01 | A: port `Given_InputPane.cs` (19 tests; they set `OccludedRect`, so no phone is needed). H |
| TREE-11a* | **Input method contract.** Correct caret place, text around the caret, selection from outside, delete around the caret, kind of keyboard from `InputScope`, return key | L | W, N | CO-01, CO-02, CO-03, CO-168 | A: feed event sequences. H per system |
| TREE-13a* | **Precise scrolling.** Trackpad deltas move the content one to one, without wheel steps; the fling suits the system | M | N | Wheel events (exist) | A. H on Mac and Linux laptop |
| TREE-13b* | **Two-finger zoom** in ScrollViewer around the centre of the fingers | L | W, N | CO-110, CO-119, CO-15 | A: two simulated pointers, `Given_ScrollViewer_Zoom.cs`. H |
| TREE-14* | **Command key.** One place says Cmd on Apple, Ctrl elsewhere. Uno: `DeviceTargetHelper.PlatformCommandModifier`. On Apple systems Option, not Cmd, moves by word. Also for Mac and iPhone browsers | M | N | CO-05, CO-06 | A: run the shortcut tests with both keys |
| TREE-15* | **Text selection by touch in TextBox:** grippers and the small text menu. TextBlock has grippers, TextBox does not | L | W | CO-31, CO-92, CO-157, CO-160 | A. H |
| TREE-16* | **Back request.** First close popup, ComboBox, dialog or pane; then `BackRequested`; then leave the app | M | W, U | Popups, Frame (exist) | A: port `Given_BackButtonIntegration.cs` (7 tests). H |
| APP-17a* | **System settings** at start and on change: light or dark, high contrast, text scale, accent colour, animations on or off, language | M | U | CO-42, CO-43, CO-45, CO-54, CO-93 | A: change them in the headless host. H |
| APP-17b* | **Clipboard text**, with a read that can wait and the event for a change | M | U | Clipboard (exists, text only) | A: `Given_Clipboard.cs`. C or H, see CO-145 |
| APP-17c* | **Links.** All links go through `Launcher` and its check of the address | S | U | CO-75 | A: `Given_Launcher.cs`. H |
| APP-17d* | **App data that stays.** Settings are saved; local, roaming, cache and temp folders per system | M | U | CO-159, a new "write file" call for the host | A: write, restart, read. H |
| APP-17e* | **Display information.** Scale, orientation and their change events | S | U | CO-54, CO-71 | A. H: rotate, second monitor |
| APP-17f* | **Fonts of the system.** Default font, fallback for Chinese, Japanese, Arabic and emoji | M | N | CO-11, CO-12, CO-13, CO-124 | C: page with many scripts per system. H |
| A11Y-03a* | **Shared part of screen reader support.** Role, name, state, value and actions from the automation peer tree; stable ids; one stream of changes; work only while a reader is on | L | N | Peer tree and event sink (exist) | A: compare the mapped tree with a stored one for each catalog page |

"Role, name, state" in one shared place is how Uno does it (`SkiaAccessibilityBase`). Our hook is ready: `automation/automation_event_sink.rs`. (HIGH)

### Linux (APP-09, TREE-11b*, A11Y-03c*)

| Feature | User expects | Uno does | Here | Kind | Size | Needs | Check |
|---|---|---|---|---|---|---|---|
| Window on X11 | Move, resize, minimise, title, icon | Own EGL/GLX, Vulkan, software | Nothing | T | L | APP-15* | C: Xvfb with software drawing. H |
| Window on Wayland | Same, and sharp at 125 % and 150 % | Used when `WAYLAND_DISPLAY` is set, else X11. Fractional scale | Nothing | T | L | APP-15*, CO-54 | C: headless compositor. H |
| Title bar on Wayland | A frame also on GNOME | Draws its own title bar and resize border when the desktop gives none | Nothing | T | M | Wayland window | H: GNOME and KDE |
| Mouse, wheel, touch | Smooth wheel, right cursor | XInput2; Wayland axis and touch. No pen on Wayland | Core ready | T | M | TREE-13a* | A, H |
| Trackpad pinch | Zoom | Nothing on Wayland | Nothing | D | M | TREE-13b* | H |
| Keyboard layouts | Own layout, dead keys, key repeat | xkb | Core ready | T | M | CO-05, CO-06 | C: fixed layouts. H |
| Input methods | IBus and Fcitx for Chinese, Japanese, Korean | X11: IBus or Fcitx over D-Bus. Wayland: `text-input-v3` | Nothing | T | L | TREE-11, D-Bus | C: fake D-Bus service, `Given_Wayland_ImeSession.skia.cs`. H |
| Clipboard | Copy between apps | X11 selections, Wayland data device, rich formats | Nothing | T | M | APP-17b* | C: two processes. H |
| Links, app data | Default browser; XDG folders | `xdg-open`; `XDG_DATA_HOME`, `XDG_CACHE_HOME` | Nothing | T | S | APP-17c*, APP-17d* | C |
| Dark, contrast, accent, text scale | Follow the desktop, also live | XDG Settings portal: `color-scheme`, `contrast`, `accent-color`; GNOME text scale | Always light | T | M | APP-17a*, D-Bus | C: fake portal. H |
| Screen reader (Orca) | Reads and operates the app | AT-SPI on X11 only, active only while a reader is on | Nothing | T | L | A11Y-03a*, D-Bus | C: read the tree over D-Bus, `Given_AtspiRoleMap.cs`. H: Orca |
| The same on Wayland | The same | **Nothing** | Nothing | T | S after X11 | Put the bridge in the shared Linux part | as above |
| File dialogs, drag and drop | Common in desktop apps | Portal; XDND; Wayland data device | Nothing | D | M, L | TREE-10 | H |

On Wayland an app cannot know its place on the screen. Positions given to a reader must be relative to the window. (MEDIUM)

### macOS (proposed APP-14*, TREE-11c*, A11Y-03d*)

| Feature | User expects | Uno does | Here | Kind | Size | Needs | Check |
|---|---|---|---|---|---|---|---|
| Window with Metal | Sharp, smooth, full screen with the green button, Escape leaves it | AppKit window, Metal and a software view | Metal tried on iOS (about 101 lines) | T | L | APP-15*, CO-74 | C: build, start, software picture. H |
| App menu | Cmd+Q, Cmd+W, Cmd+H, menu with the app name | Default menu with Cmd+Q and Cmd+W only | Nothing | T | S | Window | H |
| Close and quit | Red button closes the window | Closes the app with the window | Nothing | T | S | APP-16* | H |
| Cmd shortcuts | Cmd+C, V, X, A, Z; Option+arrow by word; Cmd+arrow to the line end | The same: Option by word, Cmd+arrow to the line end (`TextViewEditor.cs`) | Ctrl only | T | M | TREE-14* | A, H |
| Trackpad scrolling | One to one with inertia from the system | Precise deltas, one to one | Wheel steps only | T | M | TREE-13a* | H |
| Trackpad pinch | Zoom | **Nothing** | Nothing | D | S | TREE-13b* | H |
| Input methods, accents, emoji panel | Japanese; hold a key for accents | `NSTextInputClient` | Nothing | T | M | TREE-11 | A: call the methods in the process. H |
| Clipboard, links, app data | As usual | `NSPasteboard`, `NSWorkspace`, user folder | Nothing | T | M | APP-17b* to APP-17d* | C, H |
| Dark, contrast, accent, text size | Follow System Settings live | All four | Nothing | T | M | APP-17a* | H |
| Retina and second monitor | Sharp after a move | Yes | CO-54, CO-71 | T | S | APP-17e* | H |
| VoiceOver | Reads and operates the app | `NSAccessibility` elements, made only when a client asks | Nothing | T | L | A11Y-03a* | C: call the protocol in the process; a real client needs a system permission, so CI is unsure. H |
| Several windows | Normal for a Mac | Yes | One window | D | L | CO-32, owner decision | H |
| File dialogs, drag and drop, global menu | Common | Yes; menu only as above | Nothing | D | M, L | TREE-10 | H |

Two core tests fail on the Mac today: `composition_underline_golden` and `ellipse_stroke_edge_does_not_bleed_fill`. Find the cause before the host. A new tolerance is a decision for the owner, not a quick fix. (HIGH, from the brief)

### Android (APP-07, TREE-11d*, A11Y-03e*)

| Feature | User expects | Uno does | Here | Kind | Size | Needs | Check |
|---|---|---|---|---|---|---|---|
| Activity and surface | Starts fast, survives rotation and app switch | Java activity; the window outlives the activity. Vulkan, then GLES, then software | Trial: about 61 fps with GLES, no Java | T | L | APP-15*, APP-16*, CO-70 | C: emulator start. H |
| Suspend and resume | Text and page still there | Stop gives `EnteredBackground` then `Suspending`; resume gives `Resuming` | Nothing | T | M | APP-16*, APP-17d* | A, H: "Don't keep activities" |
| Edge to edge | Nothing under the status bar, notch or gesture bar | System bars and cutout to `VisibleBounds`; icon colour follows the theme | Page draws under the bar | T | M | LAYT-12a* | A, H |
| Back button and gesture | Closes a popup, then goes back, then leaves | A callback that is on only while something wants back | Nothing | T | M | TREE-16*, CO-99 | A, H |
| On-screen keyboard | Right layout; box stays visible | `InputConnection`, layout from `InputScope`, action key, insets | Nothing | T | L | LAYT-12b*, TREE-11, JNI | A, H: Gboard, Japanese, swipe typing |
| Touch and two fingers | Scroll, fling, zoom, hold for menu | All pointers | One finger scrolls too far in lists | T | with core | CO-15, CO-62, CO-110 | A, H |
| Text selection | Handles and small bar | Yes | Not in TextBox | T | with core | TREE-15* | H |
| Clipboard, links | As usual | Text, HTML, URI; intents | Nothing | T | M | APP-17b*, APP-17c* | C, H |
| Dark, font size, contrast, animations | Follow the system | All, contrast from the secure setting; accent from Android 12 on | Nothing | T | M | APP-17a* | C: set by `adb`. H |
| System fonts | Own script shows | System list | Not tried | T | S | APP-17f* | H |
| Phone width | Titles whole, pane usable | Same controls | Title cut, back arrow over the menu button (seen on iOS) | T | M | CO-101, CO-106 | A: 360 and 412 px wide pictures |
| TalkBack | Explore by touch, double tap, scroll | `ExploreByTouchHelper` | Nothing | T | L | A11Y-03a*, JNI | C: node dump on emulator, `Given_MobileAccessibilityTree.skia.cs`. H |
| Keyboard, mouse, stylus | Works | Hover, buttons, Ctrl | Core ready | D | S | | H, no stylus here |
| Autofill, Material You accent, preview of the back gesture | Nice | First two; the third not seen | Nothing | D | M | | H |

Platform rule: an app that targets Android 16 (API 36) cannot leave edge to edge, no longer gets `onBackPressed` or `KEYCODE_BACK`, and on screens of 600 dp and more must accept every size and orientation. Only edge to edge has no way out. For back there is a temporary opt-out in the manifest, and for large screens one that ends with API 37. So plan safe area as a must, and the new back callback from the start. (MEDIUM, [Android page](https://developer.android.com/about/versions/16/behavior-changes-16))

The trial without Java has no on-screen keyboard, no insets and no TalkBack. A small Java or Kotlin activity with JNI is needed. (HIGH)

### iOS (APP-08, TREE-11e*, A11Y-03f*)

| Feature | User expects | Uno does | Here | Kind | Size | Needs | Check |
|---|---|---|---|---|---|---|---|
| App with scenes and Metal | Starts, 60 fps | Scene life cycle, Metal, display link | Trial: 58 to 60 fps | T | L | APP-14* (Metal), APP-15* | C: simulator build and start. H |
| Page change | Feels instant | Not measured | 100 to 480 ms | T | M | CO-76, faster page loading | A: time in CI. H |
| Suspend and resume | State kept | Background, foreground to the four events; popups close when the app loses focus | Nothing | T | M | APP-16* | A, H |
| Notch, home bar, rotation | Nothing hidden | Safe area to `VisibleBounds`; popups close on rotation | Page title cut | T | M | LAYT-12a*, CO-106 | A, H |
| On-screen keyboard | Right layout, return key, box visible | Hidden native text field takes the input; frame to `InputPane` | Not tried | T | L | LAYT-12b*, TREE-11 | A, H: Japanese, autocorrect, dictation |
| Touch and two fingers | Scroll with iOS feel, zoom | Each touch is a pointer; iOS fling curve | One finger | T | with core | CO-15, CO-62, CO-110 | A, H |
| Text selection | Loupe, handles, menu | Native loupe, moving the caret with the space bar | Not in TextBox | T, loupe D | with core | TREE-15* | H |
| Clipboard | No question before the user pastes | Asks only whether text exists, reads it at paste | Not tried | T | S | APP-17b* | H: watch for the system question |
| Dark, contrast, text size | Follow the system | All three; no accent | Nothing | T | M | APP-17a* | C: simulator settings. H |
| System fonts | Own script shows | System list | Not tried | T | S | APP-17f* | H |
| VoiceOver | Swipe, double tap, scroll, two-finger Z to go back | `UIAccessibilityElement` for each peer | Nothing | T | L | A11Y-03a* | C: UI test on simulator, `Given_SkiaIOSAccessibilityElement.skia.cs`. H |
| Look Up, Share, Scan Text; hardware keyboard | Nice | Yes | Nothing | D | S each | TREE-15* | H |
| iPad with several windows | Split view | Only with a scene manifest | Nothing | D | L | Owner decision | No iPad here |

Platform rule: Apple says that in the release after iOS 26 an app built with the newest SDK must use scenes, "otherwise, your app won't launch". One scene is enough. (MEDIUM, [TN3187](https://developer.apple.com/documentation/technotes/tn3187-migrating-to-the-uikit-scene-based-life-cycle.md))

### Still missing on Windows and in the browser

| Feature | Uno does | Here | Kind | Size | Id | Check |
|---|---|---|---|---|---|---|
| Windows: UI Automation | Full provider set | Nothing | T | L | A11Y-03b* | C: a UIA client reads the tree, `Given_Win32Accessibility.cs`. H: Narrator, hands-on check 4 |
| Windows: hidden or minimised window | Reports it | No `VisibilityChanged` | T | S | APP-16* | A, H |
| Windows: scale change | Tells the app | CO-54, CO-71 | T | S | APP-17e* | H: two monitors |
| Browser: links, app data | Opens a tab; saves settings and folders in the browser | Nothing | T | M | APP-13 | C: browser test, reload and read |
| Browser: dark, contrast | `prefers-color-scheme`, `prefers-contrast`, forced colours | Nothing | T | S | APP-13 | C: browser can emulate them |
| Browser: scale and orientation | Yes | Scale is read, the app is not told | T | S | APP-13 | C |
| Browser: text scale | Always 1.0 | Nothing | see owner questions | S | APP-13 | C |
| Browser: copy outside a clipboard event | `navigator.clipboard`, with a fallback | Only inside the event | T | S | APP-13 | C, H: Safari |
| Browser: phone keyboard and back | `visualViewport`; history event to `BackRequested` | Nothing | T | M | LAYT-12b*, TREE-16* | H: phone browser |
| Browser: ARIA | Hidden page structure, live regions, a button that turns it on | Nothing | T | L | A11Y-03g* | C: check the page structure. H: Narrator or NVDA |

### Differentiators

| Feature | Value | Size | Note |
|---|---|---|---|
| Screen reader on Wayland | Uno has none; new Linux desktops use Wayland | S after X11 | Counted as table stakes above, because the owner wants every platform |
| Trackpad pinch on macOS and Linux | Mac users expect it; Uno has none | S, M | Cheap once TREE-13b* exists |
| File dialogs | Desktop apps need them soon | M per system | Good first addition after v2.0 |
| Drag and drop (TREE-10) | Desktop habit | L | Core part first |
| Several windows on macOS and Linux | Desktop habit | L | Changes the core; owner decision |
| Autofill, Look Up, Share, Scan Text, loupe | Feels native on a phone | S to M each | After typing works well |
| Pen pressure on macOS and Android | Drawing apps | S | Events carry pressure already; no pen here to test |

### Anti-Features

| Feature | Why asked for | Why it hurts | Instead |
|---|---|---|---|
| Apple or Material look for controls | "Feels native" | Breaks the core value: behave like WinUI | Fluent everywhere; follow the system in input, keys, fling and settings |
| Native date, time or text controls drawn over ours | Less work | Second layer above Skia, other look, other tests | Our controls. A hidden native text field for input on iOS is fine, as in Uno |
| Web view, media, native views (APP-10) | Apps use them | Own project per system | Keep in APP-10 |
| Drawing straight to the Linux screen without a desktop | Uno has it for kiosks | Own input, no input method, no reader | X11 and Wayland |
| Old X11 input method protocol (XIM) | Old apps use it | Uno does not use it; IBus and Fcitx cover the need | D-Bus, else plain keys |
| Several windows on phones | Android and iPad allow it | Uno has only one on Android ([#8341](https://github.com/unoplatform/uno/issues/8341)) | One window that can change its size |
| Always taking the back gesture | Easy to write | Breaks the way out of the app and Android's preview | Take back only while something wants it |
| Reading the clipboard at start or focus | Paste button knows its state | iOS asks the user each time | Ask only whether text exists |
| Asking the system in a loop for theme or clipboard changes | Simple | Battery | System events |
| Building the reader tree always | Simple | Slow on long lists | Start when a reader is on |
| Loosening a picture tolerance so a new host passes | Quick green CI | Hides real faults | Own approved pictures per system (CO-136) |

## Feature Dependencies

```
First: v1.0 faults (below)
    └──> Shared host layer (APP-15*) + larger host contract
             ├──> Life cycle (APP-16*) ──> Android, iOS
             ├──> System settings and services (APP-17*) ──> all hosts, browser (APP-13)
             ├──> Command key (TREE-14*) ──> macOS, iOS, browsers on Apple systems
             ├──> Precise scrolling (TREE-13a*) ──> macOS, Wayland
             └──> Shared reader part (A11Y-03a*) ──> Windows first ──> all other bridges

CO-01 caret place ──> input method contract (TREE-11) ──> every input method
Safe area (LAYT-12a*) + on-screen keyboard (LAYT-12b*) ──> Android ──> iOS, phone browser
CO-15 ──> CO-110 two fingers ──> CO-119 viewport while zoomed
D-Bus ──> Linux settings, X11 input methods, Linux reader
macOS Metal, clipboard, settings, reader ideas ──> iOS
Java/Kotlin activity ──> Android keyboard, insets, back, TalkBack
```

- **Extend the host contract once, before the first new host.** It is append-only, so a later change is possible, but each host then has to be touched again.
- **Do Windows UI Automation first.** It proves the shared reader part on the machine where the work is done, and it lets hands-on check 4 pass. The other bridges then differ only at the system end.
- **On-screen keyboard and safe area do not need a phone.** Uno's tests set the covered area by hand. Do them before Android.
- **D-Bus serves three Linux features.** Decide on it once.

### Dependencies that need approval

The choice belongs to STACK.md. These facts matter for the features (crates.io, read 2026-12-29).

| Crate | Version | Licence | Last update | Would replace |
|---|---|---|---|---|
| `zbus` | 6.10.0 | MIT | 2026-12-29 | Own D-Bus code for settings, IBus/Fcitx and AT-SPI |
| `accesskit` | 0.25.2 | MIT or Apache-2.0 | 2026-10-25 | Own shared tree in A11Y-03a* |
| `accesskit_windows`, `_macos`, `_unix` | 0.35.3, 0.27.3, 0.24.2 | MIT or Apache-2.0 | 2026-12-06 | Own UIA, NSAccessibility and AT-SPI code |
| `accesskit_android`, `_ios` | 0.10.0, 0.3.0 | MIT or Apache-2.0 | 2026-12-06 | Own TalkBack and VoiceOver code |
| `objc2` | 0.6.5 | MIT | 2026-10-05 | Own Objective-C calls |

AccessKit has no crate for the browser (`accesskit_web` does not exist), and its Android and iOS parts are young. `accesskit_winit` helps only where winit owns the window. I did not check whether AccessKit covers all WinUI patterns and events. That check should come before the decision.

## Sort of the carry-over list

All 171 items, each once: 61 before the hosts, 11 with a host, 99 can wait.

**The rule.** An item comes first if (a) it sits in code or a contract that every new host uses, (b) it closes a v1.0 requirement that is met only in part, (c) it can end, hang or fill up the app, (d) it is a touch fault, or (e) it spoils text, theme or scale that a new host shows on day one. An item can wait if it behaves on the new hosts just as it does on Windows today. That is why some rows wait although the list says "All" or "Phones": a new host does not make them worse and does not copy them.

**What the owner decided and what I propose.** The owner put into the first phase: the open rests of ANIM-03, TREE-06, LAYT-05, CTRL-01, CTRL-02 and XAML-03 (CO-03, CO-04, CO-05, CO-15, CO-41, CO-155, CO-156, CO-158), the three memory and hang faults (CO-77, CO-78, CO-87) and the touch faults (CO-62, CO-110). The other items of the 61 are my proposal.

One exception to (b): APP-03 is also met only in part, because Vulkan is missing (CO-162). The owner's list for v2.0 leaves it out, so it waits here. See the owner questions.

### Must be fixed before the hosts

"First" gates Linux and macOS. "Android" can run beside the desktop hosts but must be done before Android.

| Theme | Items | Gates | Why |
|---|---|---|---|
| Typing and caret | CO-01, CO-02, CO-03, CO-04, CO-07, CO-08, CO-157, CO-168 | First | Every input method uses them. CO-03 and CO-04 are the open rest of CTRL-02 |
| Keys | CO-05, CO-06, CO-158 | First | Option on a Mac types letters; TREE-06 is open |
| Fonts | CO-11, CO-12, CO-13 | First | Each system has other fonts |
| Scale and theme | CO-42, CO-43, CO-45, CO-54, CO-71 | First | Second monitor, rotation, dark mode while running |
| Theme animations | CO-41 | First | ANIM-03 is open; larger than its row says, plan it as L |
| Drawing and host loop | CO-68, CO-69, CO-70, CO-72, CO-73, CO-74 | First | This code moves into the shared host layer |
| Start, stop, timers | CO-63, CO-65, CO-66, CO-161 | First | Phones stop and start apps |
| Crash, hang, memory | CO-16, CO-30, CO-47, CO-48, CO-52, CO-55, CO-77, CO-78, CO-84, CO-85, CO-87 | First | CO-77, CO-78 and CO-87 are the three the owner named |
| Services and safety | CO-75, CO-81, CO-159 | First | Links, passwords in phone logs, settings that stay |
| Platform names | CO-152, CO-156 | First | An id for macOS; own XAML prefix per host (XAML-03) |
| Touch | CO-15, CO-62, CO-110, CO-155 | First | The owner put the touch faults into the first phase; CO-15 and CO-155 are one fix |
| Zoomed pages | CO-119 | Android | Wrong items in a zoomed list; directly after CO-110 |
| Long lists | CO-76 | Android | 2000 items take 1.1 s on a PC |
| Phone width | CO-27, CO-35, CO-57, CO-101, CO-106 | Android | Narrow navigation, states for narrow windows, rotation while a page is cached |
| Popups | CO-31, CO-32, CO-107, CO-160 | Android | The small text menu uses this code; CO-32 is half of CO-160 |

### Belongs to one host or to its phase

| Items | Where | Note |
|---|---|---|
| CO-108, CO-109, CO-124, CO-136, CO-140, CO-145 | Linux and macOS | Key names, link cursor, default font, own picture tolerance, `image-diff` that honours it, tests for clipboard and links |
| CO-92, CO-99, CO-169 | Android, then iOS | Text menu, cached pages with back, accessibility checks that scroll |
| CO-93 | First host that reports the language | Core and host together |
| CO-79 | Browser and 32-bit Android | The browser is a 32-bit system today |

### Can wait

| Theme | Items | Why it can wait |
|---|---|---|
| Text details | CO-09, CO-10, CO-14, CO-91, CO-94, CO-95, CO-148 | Rare, or a feature of its own. Spell check (CO-95) belongs near APP-11. 64 px minimum (CO-10) fits every phone |
| Lists and keys | CO-17, CO-18, CO-19, CO-20, CO-21, CO-22, CO-23, CO-24, CO-83, CO-96, CO-97, CO-100, CO-149, CO-166, CO-167 | Same on Windows today; plan them as one block. Users of a hardware keyboard notice them |
| NavigationView, TabView | CO-25, CO-26, CO-28, CO-29, CO-102, CO-103, CO-104, CO-105, CO-170 | Details; the top pane (CO-105) is not the phone layout |
| Popups, commands | CO-33, CO-34 | Rare |
| XAML | CO-36, CO-37, CO-38, CO-39, CO-40, CO-86, CO-112, CO-113, CO-114, CO-115, CO-116, CO-117, CO-118, CO-163, CO-165 | Independent of the host. Take CO-116 early if errors in templates cost time on phones |
| Drawing, layout, style | CO-44, CO-46, CO-49, CO-50, CO-51, CO-53, CO-56, CO-111, CO-120, CO-121, CO-122, CO-123 | Same picture on every system. CO-123 touches contrast themes; take it with the Windows contrast check |
| Right to left | CO-58, CO-59, CO-60, CO-61 | One block with a comparison to WinUI; earlier if the owner names Arabic or Hebrew |
| Timers and numbers | CO-64, CO-67 | Rare |
| Small security points | CO-80, CO-82 | Rated low |
| Other parts | CO-98, CO-162 | More controls; Vulkan. Vulkan is the open rest of APP-03, but GLES gave about 61 fps on the phone, so nothing needs it now |
| C interface | CO-88, CO-89, CO-90, CO-125, CO-126, CO-127, CO-128, CO-164 | For the C# milestone |
| Tools, CI, records | CO-129, CO-130, CO-131, CO-132, CO-133, CO-134, CO-135, CO-137, CO-138, CO-139, CO-141, CO-142, CO-143, CO-144, CO-146, CO-147, CO-150, CO-151, CO-153, CO-154, CO-171 | No effect on users. CO-129 and CO-150 before the next measurement; CO-154 has unread findings about the Windows host, so read those before the shared layer is cut out |

### Hands-on checks

| Check | When |
|---|---|
| 1 real window and mouse, 5 look of the catalog | End of the first phase, on Windows |
| 2 touch, 3 Japanese input, and the phase 5 row that repeats them | After the touch and caret fixes; a Windows touch screen is needed for 2, else the Pixel |
| 4 Narrator | After A11Y-03b* |
| Browser input method, phase 10 | After CO-01; repeat with APP-13 |
| Real graphics card and two monitors, phase 3 | After CO-54, CO-71 and the shared host layer |

## MVP Definition

### Launch with v2.0

- [ ] The 61 items above, in two steps
- [ ] The shared table stakes, tested with the headless host before the first new host
- [ ] For each of the four hosts: window, drawing with fallback, life cycle, pointer, keyboard, one input method that works for Japanese, clipboard text, links, saved settings, dark mode, contrast, text scale, fonts, scale
- [ ] On phones also: safe area, on-screen keyboard, back, two-finger zoom, text selection by touch, catalog at 360 px width
- [ ] A screen reader reads and operates every catalog page on each host, also on Windows and in the browser
- [ ] APP-13

### Add if there is time

- [ ] Trackpad pinch on macOS and Linux, once two-finger zoom works
- [ ] Loupe, Look Up, Share; autofill, once typing is solid
- [ ] File dialogs, once a sample app needs them
- [ ] The keyboard faults in lists, as one block

### Later

- [ ] Several windows, drag and drop (TREE-10), native views and web view (APP-10), RichEditBox and spell check (APP-11), Vulkan, iPad windows

## Feature Prioritization Matrix

| Feature | User value | Cost | Priority |
|---|---|---|---|
| v1.0 faults, "First" | HIGH | HIGH | P1 |
| Larger host contract, drawing fallback, life cycle | HIGH | MEDIUM | P1 |
| Input method contract and one bridge per system | HIGH | HIGH | P1 |
| Safe area and on-screen keyboard | HIGH | HIGH | P1 |
| Two-finger zoom, precise scrolling | HIGH | HIGH | P1 |
| Command key | HIGH | MEDIUM | P1 |
| System settings, clipboard, links, app data | HIGH | MEDIUM | P1 |
| Back request | HIGH | MEDIUM | P1 |
| Shared reader part and one bridge per system | HIGH | HIGH | P1 |
| Text selection by touch in TextBox | HIGH | HIGH | P1 |
| Trackpad pinch | MEDIUM | LOW | P2 |
| File dialogs | MEDIUM | MEDIUM | P2 |
| Text extras of iOS and Android | MEDIUM | MEDIUM | P2 |
| Several windows | MEDIUM | HIGH | P3, unless the owner says otherwise |
| Drag and drop | MEDIUM | HIGH | P3 |

## How we verify each kind of feature

| Kind | Automated | By hand | Will the automated part work? |
|---|---|---|---|
| Core behaviour (keyboard area, back, life cycle, zoom, settings) | Headless tests, ported from Uno | Once per phone | HIGH |
| Window and drawing on Linux | CI with a virtual X server and a headless Wayland compositor, software drawing | GPU, GNOME, KDE | LOW |
| macOS | CI on a Mac runner: build, core tests, start | Mac M2: trackpad, VoiceOver, Japanese | LOW |
| Android | CI: build and emulator, node dump | Pixel 10 Pro: Gboard, TalkBack, speed | LOW |
| iOS | CI: simulator build and UI test | iPhone 14: keyboard, VoiceOver, speed | LOW |
| Screen readers | Two checks always: dump the tree through the system's own API, and compare | A person listens to every catalog page once per host | LOW for CI |

## Competitor Feature Analysis

Uno is the reference, not a rival. WinUI has no hosts outside Windows. These are the places where we should differ from Uno.

| Feature | Uno | Our approach |
|---|---|---|
| Reader on Wayland | None | AT-SPI in the shared Linux part, so X11 and Wayland both have it |
| Trackpad pinch | None on macOS and Wayland | Same zoom code as two fingers |
| Mac menu | Cmd+Q and Cmd+W only | Add Hide and the app name; Edit menu only if the owner wants it |
| Reader code | One large bridge per system over a common base | Keep more in the common part, with stored trees as tests |
| Phone text | Input through a native text field on iOS, `InputConnection` on Android | The same |

## Open questions

Only the owner can answer these:

1. **macOS id:** is APP-14 fine, and are the other proposed ids?
2. **`Windows.*` APIs that WinUI 3 does not offer** (life cycle events, `VisibleBounds`, `BackRequested`): keep them as Uno does? I recommend yes, phones cannot work without them.
3. **AccessKit or own bridges**, and is `zbus` allowed for Linux?
4. **Android:** is a small Java or Kotlin activity in the repo fine? Which Android version is the oldest?
5. **Oldest iOS and macOS.** Is iPad in scope? There is none to test on.
6. **Linux by hand:** which machine? WSL is not enough for Orca, IBus, GNOME and KDE. A virtual machine or an old laptop would do.
7. **Several windows** on macOS and Linux: v2.0 or later? I recommend later.
8. **Which scripts must work:** Japanese only, or also Chinese, Korean, Arabic and Hebrew? Arabic or Hebrew moves CO-58 to CO-61 forward.
9. **Text scale in the browser:** Uno always says 1.0. Keep that, or follow the font size of the browser?
10. **Phones with very large text:** does the text scale stop where WinUI stops, or follow the phone? I did not check the limits.
11. **Installable test builds only, or also the stores?**
12. **Vulkan (CO-162, the open rest of APP-03):** may it wait past v2.0? I recommend yes.

Gaps in this research: I did not run anything. I did not use the tool's plan and cache steps for the web questions; the searches were done directly. I did not check AccessKit's coverage of patterns, or how other frameworks do the same things.

## Sources

- **HIGH, source read:** Uno at `2644c82a6f`: the host projects named above, `src/Uno.WinRT`, `InputPane.cs`, `ScrollContentPresenter.Managed.cs`, `DeviceTargetHelper`, and the test files named in the tables. WinUI at `14364e6c`: `microsoft.ui.xaml.coretypes2.idl:731-738`, `InputPaneProcessor.cpp`, `BringIntoViewHandler.cpp:14`, files that use `BackButtonIntegration`. This repo: `uno-host`, `uno-host-win32`, `uno-host-wasm`, `uno-host-headless`, `uno-element`, `uno-appmodel`.
- **HIGH, project records:** `v1.0-CARRYOVER.md`, `v1.0-REQUIREMENTS.md`, `PROJECT.md`, and the results of the Android and iOS trials. The iOS branch itself was not readable from here.
- **Official pages, read 2026-12-29:** [Android 16 behaviour changes](https://developer.android.com/about/versions/16/behavior-changes-16), [Apple TN3187](https://developer.apple.com/documentation/technotes/tn3187-migrating-to-the-uikit-scene-based-life-cycle.md). MEDIUM: found by search, then read on the maker's own page.
- **crates.io**, read 2026-12-29, for versions, licences and dates. HIGH for the numbers, not for how well the crates fit.
- **LOW:** sizes, and what users expect where no source is named (general knowledge).

---
*Feature research for: Uno Platform Rust port, v2.0 "Every platform"*
*Researched: 2026-12-29*

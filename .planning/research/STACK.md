# Stack Research

**Domain:** Platform hosts (Linux, macOS, Android, iOS) and screen reader bridges for an existing Rust UI core
**Researched:** 2026-12-29
**Confidence:** HIGH for versions, binaries and what the code uses; MEDIUM for fit on real devices, because nothing was built

Only what is **new** for v2.0. What v1.0 uses (Skia C API, HarfRust, ICU4X, fontique, wasm tools) stays as it is.

Marks: **[R]** read today in a registry, package or upstream source. **[C]** read in this repo or in Uno at `2644c82a6f`.
**[T]** result of a trial. **[I]** my conclusion. **[K]** general knowledge, not checked.
Versions come straight from the registries, not from web search. Facts that rest on one web page are marked LOW in Sources.

## Recommended Stack

1. **Desktop: keep `winit` 0.30.13** for Windows, Linux (X11 and Wayland) and macOS. Do not move to 0.31 yet; it is still beta.
2. **Phones: no `winit`.** Android gets a small Java Activity and View over JNI. iOS gets its own `UIView` through `objc2`.
3. **GPU: GL on Linux, Metal on macOS and iOS, GLES on Android. No Vulkan.** Software drawing stays as the fallback on desktop.
4. **Skia: the SkiaSharp 4.159.0 packages cover every target.** All are dynamic libraries. There is no static one for iOS.
5. **Screen readers: AccessKit on all five native platforms**, fed by one mapping from the automation peers. The browser has
   no AccessKit adapter, so it gets our own ARIA layer from the same tree.
6. **Cost:** 69 crates that are not in `Cargo.lock` today, of which 62 are for Linux (51 of them come with AT-SPI and D-Bus).
   iOS needs 7, macOS 6, Windows 5, Android 4 (they overlap). All have permissive licences. [R, resolved with `cargo tree`]
   The approved desktop crates also become real weight: they compile 79 crates on Linux and 43 on macOS, which no build there does today.

## Corrections to earlier research

| Earlier statement | What is true now |
|---|---|
| ADR 0001 and v1 STACK: iOS links Skia statically with plain `extern "C"` | The iOS package holds only a **dynamic framework**. Use the existing `dynamic` feature, as on desktop. [R] |
| v1 STACK: `accesskit_winit` is the bridge, so winit 0.31 must wait for it | The per-platform adapters take an `HWND`, `NSView` or `UIView` and do not need winit. We skip `accesskit_winit`. [R] |
| v1 STACK: `android-activity` for Android | Not needed. It cannot give an `InputConnection`, and .NET will own the Activity later. [R, I] |
| `ARCHITECTURE.md` of v2: use the objc2 0.5 line to avoid two copies | Two copies exist either way: `softbuffer`, `glutin` and `fontique` use 0.6.5; `winit` and AccessKit use 0.5.3. Write **our** code on 0.6.5. [C: `Cargo.lock`] |
| Web search results: AccessKit has a web adapter | Its README lists web under **planned** adapters, and there is no such crate. [R] |

## Windowing

### What the Win32 host really takes from winit [C: `host.rs`, `key_map.rs`, `surfaces.rs`, `wndproc_hook.rs`]

- **Used:** window creation (title, size, position), the event loop with wake-up events and timed waits, keyboard events with
  text and modifiers, resize, scale, focus, redraw and close events, and the raw window handle.
- **Bypassed with own Win32 code:** pointer, touch and pen (`WM_POINTER`), input methods (IMM32), cursors, theme and contrast,
  clipboard, launcher, display information, and a `SetTimer` workaround for the modal resize loop.

So winit is a window, a loop and a keyboard map. That is also what Linux and macOS need. Linux and macOS additionally need a
**new** map from winit pointer events to `InputEvent`, because no code uses winit's pointer events today.

| Platform | Choice | Why | Confidence |
|---|---|---|---|
| Windows | winit 0.30.13, no change | Works and is tested | HIGH |
| Linux | winit 0.30.13, features `rwh_06`, `x11`, `wayland`, `wayland-dlopen`, `wayland-csd-adwaita-notitle` | One code path for X11 and Wayland, including window borders on GNOME. Uno's own hosts are 16,104 lines (X11) and 11,450 lines (Wayland) [C]. Already in `Cargo.lock`. | HIGH |
| macOS | winit 0.30.13 for window and loop, plus **our own text view** (see Text input) | Same shared code as Linux. winit's text part is too thin on macOS, so bypass it there, as the Win32 host does. | MEDIUM |
| Android | own Java Activity + `SurfaceView` + JNI | winit has no text input there: `set_ime_cursor_area` is empty and it only shows the keyboard [R: 0.30.13 source] | HIGH |
| iOS | own `UIView` with `CAMetalLayer` | winit has only `UIKeyInput` (insert and delete), no `UITextInput`, in 0.30.13 and in 0.31 beta 5 [R] | HIGH |

**Why `-notitle` and not winit's default window borders:** the default draws the title with `ttf-parser` 0.25.1. That crate is unmaintained and has
no fixed version ([RUSTSEC-2026-0192](https://github.com/rustsec/advisory-db/blob/main/crates/ttf-parser/RUSTSEC-2026-0192.md); a notice, not a known hole), and v1.0
ruled it out. `-notitle` drops it and three more crates. The price: on GNOME under Wayland the title bar shows its buttons but no text. [R]

### winit 0.30 or 0.31?

Stay on 0.30.13. Version 0.31 has been in beta since 2025-11-16 (beta 5: 2026-12-08), and beta 3, 4 and 5 all changed the API.
The released `glutin-winit` 0.5.0 needs winit 0.30; only its main branch follows the beta.

What 0.31 would bring: clipboard on X11, Wayland, macOS and Windows, "delete surrounding text" from input methods, pen input,
safe area, and a fix for Wayland input methods that stop when the seat changes. **Plan the move when 0.31.0 is stable.** It would
then replace both Linux clipboard crates. Keep winit types inside one crate so the move stays small.

## GPU surfaces and Skia

| Platform | Surface | Skia entry point | Fallback |
|---|---|---|---|
| Linux X11 | `glutin` 0.32.3 (GLX, then EGL) | `gr_glinterface_assemble_interface` | `softbuffer` 0.4.8 |
| Linux Wayland | `glutin` 0.32.3 (EGL) | same | `softbuffer` 0.4.8 (shared memory) |
| macOS | `CAMetalLayer` on winit's `NSView` | `gr_direct_context_make_metal`, `gr_backendrendertarget_new_metal` | `softbuffer` 0.4.8 |
| iOS | `CAMetalLayer` as the view's layer | same; the trial needed about 101 lines [T] | none needed; Metal is always there |
| Android | EGL + GLES 3, own FFI declarations as in the trial | `gr_glinterface_assemble_interface` [T] | raster into `ANativeWindow`, for emergencies only: the menu took 188 ms per frame on the phone [T] |

- **One small change unlocks GLES:** use `assemble_interface` (it detects GL or GLES) instead of `assemble_gl_interface`. Run the
  desktop GL image tests when applying it. [T]
- **Metal is present in the binaries:** the macOS and iOS libraries export both functions, and our bindings already declare them. [R, C]
- **Metal pacing:** let `nextDrawable` wait on the render thread, as buffer swap does today. No display link crate. On iOS use
  `CADisplayLink`, because the tick is on the main thread. [I]
- **Wayland pacing risk:** a buffer swap with interval 1 can block while the window is hidden, and then closing hangs too (see
  CO-70). Use interval 0 and winit's `pre_present_notify` on Wayland. [K, test this]
- **Vulkan: no.** GLES gives about 61 fps on the Pixel. Vulkan needs a loader crate, swapchain code and its own image references
  on every platform (CO-162 rates it L).
- **Fall back at run time** when a GL configuration or surface fails (CO-68, CO-69). Fix it once in the shared layer first.

### Skia binaries: SkiaSharp 4.159.0 [R: packages opened today]

All are on nuget.org at 4.159.0, MIT, with a third-party notice file that must ship with the app. Every one exports all functions
the renderer uses; I compared the export tables with the calls in `uno-gfx-skia`.

| Package `SkiaSharp.NativeAssets.*` | File | Size | Minimum system |
|---|---|---|---|
| `Linux` | `runtimes/linux-x64`, `linux-arm64` `/native/libSkiaSharp.so` | 12.5 / 12.4 MB | glibc 2.27, system `libfontconfig.so.1` |
| `macOS` | `runtimes/osx/native/libSkiaSharp.dylib` (arm64 + x64 in one file) | 16.1 MB | macOS 12.0 |
| `Android` | `runtimes/android-arm64`, `android-x64` `/native/libSkiaSharp.so` | 10.0 / 10.7 MB | API 21, 16 KB pages supported |
| `iOS` | `runtimes/ios/native/libSkiaSharp.framework` (arm64) | 6.6 MB | iOS 15.0 |
| `iOS` simulator | `runtimes/iossimulator/native/libSkiaSharp.framework` (arm64 + x64) | 14.2 MB | iOS 15.0 |

Hashes to pin (SHA-256 of the library file):

```text
linux-x64      2e7e68d51818b3264128f63b6f5b73ccc2fe148d36ed50f40822d6a5488a6f89
linux-arm64    3ec4d3067c18a326a90e46cfed50ad192edb563480dc0cbad97d05e4e69493a1
osx            78b4d961f9d66cd48d303c46b41bebf247e8dd094a801b7dbdc91c7b28a6213f
android-arm64  0d7285886c46a9de09d59929fbc5060e69b3b398c0570445fd72d0108df96e56   (same as the trial)
android-x64    6150100e5beb04efc8ccc4cbad2f8f000b743b8b7f7c6117462009d5f2dc0c16   (same as the trial)
ios            914e5ecdc7d75903b1c9ae5e3d0d817edada1c826bb4bb6b449a45dbf7e549f2
iossimulator   f79b1853c1e534d8c0340ea6e6e446623cbbdded187b2aad922ef22c9a5e3c49
```

What changes in the repo:
- `tools/fetch-skia.ps1`: add the macOS, Android, iOS and linux-arm64 entries. Today it knows win-x64 and linux-x64 only.
- `uno-skia-sys::locate_library`: add the macOS name, and accept a bare name. Android must load `libSkiaSharp.so` by name [T].
  iOS loads the framework inside the app bundle. Loading an embedded, signed framework at run time is allowed on iOS. [K]
- Call `sk_version_get_milestone` at load and stop with a clear error on a mismatch (CO-74). The function is in our bindings.
- Skip `Linux.NoDependencies`. It only drops fontconfig, which system fonts need anyway.

**Fonts need no new crate.** `fontique` 0.14.0 already has CoreText, fontconfig and Android backends behind the `system-fonts`
feature. Glyph edges differ per system, so each platform needs its own image references.

## Text input

| Platform | Use | What is missing in the ready-made part | Confidence |
|---|---|---|---|
| X11 | winit's XIM support (works with IBus and Fcitx through their XIM bridges) | no surrounding text, no clauses | MEDIUM |
| Wayland | winit's `text-input-v3` | "Delete surrounding text" is ignored in 0.30.13 [R] | MEDIUM |
| macOS | own `NSView` that implements `NSTextInputClient`, about the size of the Win32 `ime.rs` | see below | MEDIUM |
| Android | own Java `BaseInputConnection` + `InputMethodManager` | everything | HIGH |
| iOS | own `UITextInput` view | everything | HIGH |

- **Linux:** start with winit. Test Chinese, Japanese and Korean with IBus on GNOME and Fcitx 5 on KDE. Uno talks to IBus and Fcitx
  directly over D-Bus on X11 (about 970 lines [C]). If XIM fails the test, port that code onto `zbus`, which AT-SPI brings anyway.
- **macOS:** winit 0.30.13 ignores the replacement range, reports no selection and returns no surrounding text [R: `view.rs`].
  So the accent menu (hold a key), reconversion and dictation cannot work correctly [I]. Put a child view over winit's view and
  make it first responder while a text box has the focus. SDL works this way [K]. Try it early with a small test.
- **Android: raw NDK without Java is not enough.** `InputConnection` and `AccessibilityNodeProvider` are Java types the system calls
  into, so the app must contain compiled Java. JNI alone cannot define classes.
- **Contract:** `set_ime_state` carries on/off, caret and input scope only. Phones and macOS also need text, selection and rectangles
  of a range. Extend `HostServices` at the end of the table once, for all three.

## Clipboard, launcher, settings and paths

| Service | Linux | macOS | Android | iOS |
|---|---|---|---|---|
| Clipboard | `arboard` 3.7.0 on X11, `smithay-clipboard` 0.7.3 on Wayland | `NSPasteboard` | `ClipboardManager` | `UIPasteboard` |
| Launcher | `xdg-open` process, as Uno does | `NSWorkspace` | `Intent.ACTION_VIEW` | `UIApplication.openURL` |
| Theme, contrast, accent | settings portal over `zbus` | `NSAppearance`, `NSWorkspace` | `Configuration.uiMode` | `UITraitCollection` |
| Text size | portal, GNOME key `text-scaling-factor` [K] | none | `Configuration.fontScale` | content size category |
| App data | `XDG_DATA_HOME` or `~/.local/share`, std only | `NSFileManager` | `Context.getFilesDir()` | `NSFileManager` |

- Only Linux needs crates here. On Apple and Android each service is a few calls through `objc2` or JNI.
- **Why two clipboard crates on Linux:** `arboard` alone needs a data-control protocol on Wayland that not every compositor has [R: its
  README]. I found no proof that GNOME has it. `smithay-clipboard` uses the normal protocol on winit's connection.
- Launchers must apply the same address check as `Launcher` (CO-75).

## Screen readers

### Recommendation: AccessKit, with one shared tree builder

Write **one** crate or module that turns automation peers into `accesskit::TreeUpdate`. Each native host hands it to the AccessKit adapter
of its platform. The browser host turns the same `TreeUpdate` into hidden ARIA elements.

| Platform | Adapter | System interface | Maturity |
|---|---|---|---|
| Windows | `accesskit_windows` 0.35.3 | UI Automation | good; test the mapping here first, with Narrator on the dev machine |
| macOS | `accesskit_macos` 0.27.3 | NSAccessibility | good |
| Linux | `accesskit_unix` 0.24.2 | AT-SPI over D-Bus | good; largest dependency |
| Android | `accesskit_android` 0.10.0 | AccessibilityNodeProvider | younger |
| iOS | `accesskit_ios` 0.3.0 | UIAccessibility | **youngest**: text inputs came with 0.3.0 on 2026-12-06 |
| Browser | none; own ARIA code | ARIA | own work; Uno's is about 8,400 lines C# and TypeScript [C] |

**Why not our own bridges:** Uno's accessibility code is about 30,000 lines over six platforms, plus 4,500 shared [C, counted]. AccessKit reduces ours to one
mapping plus thin glue. The adapters are released together, most recently on 2026-12-06, and are widely used.

**What we lose.** AccessKit pushes a tree; WinUI is asked by the system. On Windows, `accesskit_windows` 0.35.3 offers Invoke, Toggle, Value,
RangeValue, ScrollItem, SelectionItem, Selection, Text, ExpandCollapse and Window [R: `node.rs`]. Our peers also have **Scroll, Grid, GridItem,
ItemContainer and Drag**, which it does not offer. It also does not report access keys, accelerator keys, item status, UIA landmarks or
the UIA heading level (headings go out as an ARIA role). AccessKit has no rich text. Reading and operating the catalog should work [I]; an
automated comparison with WinUI's UIA tree will not match.

**When to write our own UIA provider:** if exact UIA parity on Windows becomes a requirement. The peers are already UIA-shaped, and Uno's
provider is about 5,500 lines [C]. Do Windows only; the other platforms have no WinUI behaviour to copy.

**Integration rules**
- Use the plain adapters (`Adapter` or `SubclassingAdapter`), not `accesskit_winit`.
- Build the tree only when a screen reader is active. Update from the `AutomationEventSinkFns` events the core already raises.
- Handlers may run on another thread (Linux). They post a request and wake the core; they never touch a peer directly.
- Android: use the low-level `Adapter` from our own Java view. Do not use the `embedded-dex` feature; it ships compiled Java from the crate.
- Give every peer a stable number for as long as it lives. AccessKit needs stable node ids.
- Text boxes need `TextRun` nodes with character positions, or VoiceOver and TalkBack cannot move by character.

## Dependencies to approve as one set

All versions were read on crates.io today. "New" means crates that are not in `Cargo.lock` yet, with everything they pull in.

| # | Crate | Version | Licence | Last release | New crates | Replaces | Platforms |
|---|---|---|---|---|---|---|---|
| 1 | `accesskit` | 0.25.2 | MIT or Apache-2.0 | 2026-10-25 | 2 (with `uuid`) | own tree format | all, also browser |
| 2 | `accesskit_windows` | 0.35.3 | MIT or Apache-2.0 | 2026-12-06 | 5 in total | ~5,500 lines of Uno UIA code | Windows |
| 3 | `accesskit_macos` | 0.27.3 | MIT or Apache-2.0 | 2026-12-06 | 4 in total | ~2,900 lines (UNOAccessibility) | macOS |
| 4 | `accesskit_unix` | 0.24.2 | MIT or Apache-2.0 | 2026-12-06 | **51 in total**, incl. `zbus` | ~3,600 lines (AtspiServer) | Linux |
| 5 | `accesskit_android` | 0.10.0 | MIT or Apache-2.0 | 2026-12-06 | 4 in total | ~5,500 lines (ExploreByTouchHelper) | Android |
| 6 | `accesskit_ios` | 0.3.0 | MIT or Apache-2.0 | 2026-12-06 | 4 in total | ~3,800 lines | iOS |
| 7 | `zbus` | **5.19.0** | MIT | 2026-08-09 | 0 beyond #4 | own D-Bus code (theme, input methods) | Linux |
| 8 | `arboard`, no default features | 3.7.0 | MIT or Apache-2.0 | 2026-10-15 | 5 | own X11 selection code | Linux |
| 9 | `smithay-clipboard` | 0.7.3 | MIT | 2025-11-02 | 6 (a second `smithay-client-toolkit`) | own `wl_data_device` code | Linux |
| 10 | `objc2` | 0.6.5 | MIT | 2026-10-05 | 0 | Objective-C sources | macOS, iOS |
| 11 | `objc2-foundation` | 0.3.2 | MIT | 2025-10-04 | 0 | same | macOS, iOS |
| 12 | `objc2-app-kit`, `objc2-quartz-core` | 0.3.2 | Zlib, Apache-2.0 or MIT | 2025-10-04 | 0 | same | macOS; quartz-core also iOS |
| 13 | `objc2-ui-kit` | 0.3.2 | Zlib, Apache-2.0 or MIT | 2025-10-04 | 1 | same | iOS |
| 14 | `objc2-metal` | 0.3.2 | Zlib, Apache-2.0 or MIT | 2025-10-04 | 1 | same | macOS, iOS |
| 15 | `block2` | 0.6.2 | MIT | 2025-10-04 | 1 | hand-made blocks | macOS, iOS |
| 16 | `jni` | 0.22.5 | MIT or Apache-2.0 | 2026-12-15 | 0 | hand-written JNI tables | Android |

**Already approved, but compiled on Linux and macOS for the first time:** in total 79 crates on Linux (winit alone 64, `softbuffer` 48, `glutin` 18,
with overlap) and 43 on macOS. All are in `Cargo.lock` already. They are `winit` =0.30.13 (Apache-2.0, 2026-03-02), `softbuffer` =0.4.8 (2025-12-13), `glutin` =0.32.3
(Apache-2.0, 2025-04-30), `glutin-winit` =0.5.0 (MIT, 2024-06-08), `raw-window-handle` =0.6.2, `fontique` =0.14.0 with `system`.

**Not crates, but also to approve**

| Item | Version | Licence | Use |
|---|---|---|---|
| SkiaSharp native packages for macOS, Android, iOS | 4.159.0 (2026-12-02) | MIT + notices | Skia per platform |
| `cargo-ndk` | 4.1.2 (2025-08-09) | Apache-2.0 or MIT | Android build; the trial used it |
| Android NDK | r30 LTS, 30.0.16248370 | Google SDK terms | latest LTS and on the Ubuntu runner. The trial used r28c, so repeat its build once |
| Java source in the Android host | JDK 21 | n/a | Activity, view, input and accessibility classes |
| `ReactiveCircus/android-emulator-runner` | v2.38.0 (2026-07-05), pinned by commit | Apache-2.0 | CI only |

**Rules for the set**
- **Hold back brand-new D-Bus releases.** `zbus` 5.19.1 and 5.19.2 appeared yesterday and today, so pin 5.19.0. It still resolves
  `zbus_macros` 5.19.2 and `zvariant` 5.15.2 (today); set these back in the lock file. Do not take `zbus` 6: `accesskit_unix` needs 5.19.
- **Turn default features off for the `objc2-*` framework crates** and list the classes used. With defaults, UIKit pulls 9 new crates instead of 3.
- **Watch the Linux size budget.** `apps/hello` may be 7,621,622 bytes there and measured 7,258,688, so 362,934 are left. That measurement has no
  window host in it: the winit, `softbuffer` and `glutin` code is Windows-only today. The desktop host **and** AT-SPI with D-Bus will both add to it. I measured
  neither. Put accessibility and D-Bus behind Cargo features of the hosts, measure each step, and bring any new budget to the owner.
- Add AccessKit's Chromium notice (BSD) and the Skia notice files to `NOTICE`. `skia-gate` forbids none of these crates. [C]

## Installation

Workspace pins, once approved. Each host crate takes them under its own `[target.'cfg(...)'.dependencies]`.

```toml
accesskit = "=0.25.2"
accesskit_windows = "=0.35.3"
accesskit_macos = "=0.27.3"
accesskit_unix = "=0.24.2"
accesskit_android = "=0.10.0"
accesskit_ios = "=0.3.0"
zbus = { version = "=5.19.0", default-features = false, features = ["async-io"] }
arboard = { version = "=3.7.0", default-features = false }
smithay-clipboard = "=0.7.3"
jni = "=0.22.5"
objc2 = "=0.6.5"
block2 = "=0.6.2"
# Start with these features and add classes as the code needs them.
objc2-foundation = { version = "=0.3.2", default-features = false, features = ["std", "NSString", "NSAttributedString", "NSArray", "NSGeometry", "NSRange", "NSURL", "NSFileManager"] }
objc2-app-kit = { version = "=0.3.2", default-features = false, features = ["std", "NSView", "NSResponder", "NSEvent", "NSTextInputClient", "NSPasteboard", "NSWorkspace", "NSAppearance"] }
objc2-ui-kit = { version = "=0.3.2", default-features = false, features = ["std", "UIApplication", "UIWindow", "UIView", "UIViewController", "UIResponder", "UITextInput", "UITextInputTraits", "UIPasteboard", "UITouch", "UIEvent", "UITraitCollection"] }
objc2-quartz-core = { version = "=0.3.2", default-features = false, features = ["std", "CALayer", "CAMetalLayer", "CADisplayLink", "objc2-metal"] }
objc2-metal = { version = "=0.3.2", default-features = false, features = ["std", "MTLDevice", "MTLCommandQueue", "MTLCommandBuffer", "MTLDrawable", "MTLTexture"] }
```

The existing `winit = "=0.30.13"` entry changes to `default-features = false` with the five features named under Windowing. They affect only Linux.

## Packaging, signing and toolchain

| Platform | Package | Signing | Notes |
|---|---|---|---|
| Linux | plain folder or `tar.gz` with the binary and `libSkiaSharp.so` | none | Flatpak, deb and AppImage later. Build on the oldest system to support |
| macOS | `.app`, library in `Contents/Frameworks` | `codesign`, then `notarytool` for others to run it | re-sign Microsoft's library with our identity [K] |
| Android | APK with `aapt2`, `javac`, `d8`, `zipalign -P 16`, `apksigner` | debug key now, upload key later | no Gradle and no AndroidX. The trial script lacks only `javac` and `d8`. The Play Store wants an AAB: later |
| iOS | `.app` with the framework in `Frameworks/` | development certificate and profile | `codesign`, `xcrun simctl`, `xcrun devicectl`; no Xcode project needed to start [K] |

- Put these steps in `cargo xtask` or the existing PowerShell scripts. Do not add `cargo-bundle`, `cargo-packager`, `cargo-apk` or `xbuild`.
- **Rust targets, all shipped by rustup for 1.100.1** [R]: `aarch64-apple-darwin` and `aarch64-unknown-linux-gnu` (tier 1); `aarch64-apple-ios`,
  `aarch64-apple-ios-sim`, `aarch64-linux-android` and `x86_64-linux-android` (tier 2).
- **Set minimum versions explicitly:** macOS 12.0 and iOS 15.0 (the Skia libraries decide this), Android API 26 (as in the trial).
- **Android thread-locals:** the stock target still gives each `thread_local!` its own system key [R: rustc `base/android.rs`]; Android allows 128 and
  the core has about 234 [T]. Use the pinned `nightly-2026-11-07` with `-Zhas-thread-local=yes` and `-Zbuild-std`; the browser build uses the same
  nightly. The stable alternative is to merge the statics in the core. That is a core change; decide it before the Android phase.

## CI (GitHub Actions)

Standard runners are free and unlimited for public repositories, including macOS arm64 and Linux arm64 (GitHub docs; LOW, one page).
This repo is public.

| Job | Runner | How |
|---|---|---|
| Linux X11 | `ubuntu-26.04` | `xvfb` is on the image; Mesa's software GL from apt |
| Linux Wayland | `ubuntu-26.04` | headless compositor from apt. Prefer `sway`, because `text-input-v3` is needed; check this first [K] |
| Linux arm64 | `ubuntu-26.04-arm` | build and core tests |
| macOS | `macos-26` (arm64, 3 cores, 7 GB, Xcode 26.6) | core tests, raster images, window start |
| iOS simulator | `macos-26` | iOS 26.5 simulators are on the image; no signing identity needed |
| Android | `ubuntu-26.04` x64 | emulator with KVM, `x86_64` build. It cannot run on the arm64 Mac runners: no nested virtualization (GitHub docs; LOW) |

- Pin runner names instead of `-latest`, so images do not change on their own.
- **Metal on hosted Macs is not proven.** Let the first job only create a Metal device and print its name. Until that passes, compare
  software images in CI and check Metal on the M2. Never loosen a tolerance for it.
- **Screen reader checks without a screen reader, and without new dependencies:** a UIA client from PowerShell on Windows, an AT-SPI
  client in a private D-Bus session on Linux, `uiautomator dump` on Android, and the accessibility tree over CDP in Chromium. VoiceOver, TalkBack,
  Narrator and Orca themselves stay manual checks on devices.
- Real devices (iPhone 14, Pixel 10 Pro) stay manual. The Android emulator uses software GLES, so it says nothing about speed.

## What NOT to add

| Avoid | Why | Instead |
|---|---|---|
| `winit` 0.31 beta | API changes in each beta; no released `glutin-winit` | 0.30.13, then 0.31.0 stable |
| `winit`, `android-activity`, `ndk`, `ndk-sys` on phones | no real text input; .NET owns the loop later; `ndk` last released 2024-04 | own Activity or View, a few FFI lines |
| `accesskit_winit` | ties accessibility to the winit version | platform adapters |
| `accesskit_xplat` 0.2.3 | one author's wrapper over the same adapters; needs `winit-core` 0.31 beta and `android-activity` | platform adapters |
| `ash`, Vulkan, `wgpu`, ANGLE | second GPU path with no measured need | GL, GLES, Metal |
| `ashpd` | brings `zbus` 6 beside 5 | direct portal calls with `zbus` 5.19 |
| `open`, `webbrowser`, `dirs`, `dark-light` | each replaces a few lines | std, `objc2`, JNI, `zbus` |
| `x11rb`, `wayland-client` as direct dependencies | winit and the clipboard crates cover them | only if winit's X11 or Wayland part fails a test |
| Kotlin, Gradle, AndroidX | build weight; framework classes are enough | plain Java, `javac`, `d8` |
| Xcode project, Swift, Objective-C sources | second language and build | `objc2` |
| A second Skia, or a static Skia for iOS | ADR 0001; and there is no such package | the framework from NuGet |
| `tokio` | `accesskit_unix` works with its default `async-io` | default features |

## Alternatives considered

| Recommended | Alternative | When to take it |
|---|---|---|
| winit + own text view on macOS | Own AppKit host with `objc2` (Uno's `UNOWindow.m`: 2,136 lines) | if the child text view conflicts with winit's focus or key handling |
| winit's XIM on X11 | Direct IBus and Fcitx over D-Bus | if the CJK test fails |
| AccessKit on Windows | Own UIA provider with `windows` 0.62.2 (already locked by `fontique`) | if exact UIA parity is required |
| `arboard` + `smithay-clipboard` | winit 0.31's clipboard | when 0.31 is stable |
| Nightly thread-local flag | Fewer statics in the core | if phone builds must use stable Rust |

## Version compatibility

| Item | Works with | Note |
|---|---|---|
| `accesskit_*` adapters | `accesskit` 0.25.x | update them only as a set |
| `accesskit_unix` 0.24.2 | `zbus` 5.19, `atspi` 0.29 | not `zbus` 6 or `atspi` 0.30 |
| `accesskit_macos`, `accesskit_ios` | `objc2` 0.5 inside | pass raw pointers across; the update is open as [AccessKit issue 616](https://github.com/AccessKit/accesskit/issues/616) |
| `accesskit_android` 0.10.0 | `jni` 0.22 | same `jni` version as ours |
| `glutin-winit` 0.5.0 | `winit` 0.30 | blocks 0.31 until its next release |
| `libSkiaSharp` 4.159.0 | bindings generated for 4.159.0 | check the milestone at load |

## Open points

**For the owner**
1. **Is AccessKit's reduced UI Automation tree enough on Windows for v2.0?** It drops Scroll, Grid, ItemContainer and Drag, although our peers have
   them. This is the one recommendation that trades against "behaves like WinUI". I assume yes for v2.0. If no, we write our own Windows
   provider and use AccessKit on the other four.
2. Approve the dependency set above, in particular the 51 crates that AT-SPI and D-Bus bring on Linux?
3. Is a small Java part in the Android host allowed? Without it there is no keyboard text and no TalkBack.
4. Is there a paid Apple Developer account, and must v2.0 be installable by others (notarized app, TestFlight), or only on own devices?
5. Are macOS 12, iOS 15 and Android 8 (API 26) acceptable minimum versions? Must Intel Macs and 32-bit Android be supported? I assume no for both.
6. May phone builds use the pinned nightly compiler, or should the core's thread-locals be merged?

**To test early in the phases**
- The text view over winit's view on macOS.
- The Android emulator job and the Metal device check in CI.
- XIM with IBus and Fcitx, and buffer swap on a hidden Wayland window.
- The size that the desktop host, AccessKit and `zbus` add to a Linux binary.
- `accesskit` in the browser build. It resolves for `wasm32-unknown-emscripten` with only `uuid`, but I did not compile it.
- What the iOS trial used for loading Skia and for its view. That branch is only on the Mac, so I could not read it.

## Sources

- crates.io API and NuGet flat container, 2026-12-29: all versions, dates, licences. HIGH.
- SkiaSharp 4.159.0 packages opened with `llvm-readobj`, `llvm-objdump` and `llvm-nm`: files, minimum versions, exports. HIGH.
- `cargo tree` on a scratch manifest, compared with this repo's `Cargo.lock`: dependency counts. HIGH.
- Crate sources: `winit` 0.30.13, `accesskit_windows` 0.35.3, `accesskit_android` 0.10.0, `accesskit_ios` 0.3.0, `fontique` 0.14.0. HIGH.
- [winit 0.31 changelog](https://github.com/rust-windowing/winit/blob/v0.31.0-beta.5/winit/src/changelog/v0.31.md), [glutin](https://github.com/rust-windowing/glutin), [AccessKit README](https://github.com/AccessKit/accesskit), [AccessKit issue 616](https://github.com/AccessKit/accesskit/issues/616). HIGH.
- [Runner images](https://github.com/actions/runner-images), read through the GitHub API: labels, Xcode, simulators, NDK builds, `xvfb`. HIGH.
- [GitHub-hosted runners](https://docs.github.com/en/actions/reference/runners/github-hosted-runners): free use, cores and memory, no nested virtualization. LOW (one page, read by a small model). Nothing found on Metal.
- [RustSec advisory for `ttf-parser`](https://github.com/rustsec/advisory-db/tree/main/crates/ttf-parser). HIGH.
- NDK build 30.0.16248370: listed on the Ubuntu 26.04 image, HIGH. That r30 is the LTS: [NDK downloads](https://developer.android.com/ndk/downloads), LOW (one page).
- [Rust platform support](https://github.com/rust-lang/rust/blob/HEAD/src/doc/rustc/src/platform-support.md) and [Android target base](https://github.com/rust-lang/rust/blob/HEAD/compiler/rustc_target/src/spec/base/android.rs). HIGH.
- This repo: host crates, `Cargo.lock`, `size-budget.toml`, `v1.0-CARRYOVER.md`; Android trial on `origin/spike/android`; Uno at `2644c82a6f`. HIGH.

---
*Stack research for: platform hosts and screen reader bridges*
*Researched: 2026-12-29*

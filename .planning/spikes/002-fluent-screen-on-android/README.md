---
spike: 002
idea: android-host
name: fluent-screen-on-android
type: standard
validates: "Given an APK with no Java code, when it launches, then the Fluent catalog appears and responds to touch, rotation and backgrounding"
verdict: VALIDATED
related: [001, 003]
tags: [android, nativeactivity, raster, touch]
---

# Spike 002: The Fluent catalog on an Android screen

## What This Validates
The real catalog shell, not a test rectangle, shows in an installed app, with touch and the basic lifecycle.

## Research
| Approach | Pros | Cons | Status |
|---|---|---|---|
| `NativeActivity`, raw NDK FFI | No Java, Gradle or new crates | No IME text, accessibility or insets without JNI | Chosen for the spike |
| `android-activity` + `winit` | Common in Rust | New crates; owns the loop, while the core is host-driven | Not tried |
| Small Java/Kotlin Activity + JNI | IME, TalkBack and insets are Java APIs; also how .NET would host it | Needs a Java build step | Expected for the real host; not tried |

## How to Run
`pwsh -File run.ps1 -Install` (add `-Abi arm64-v8a` for a phone, `-Serial` to choose a device). The APK is
`out/uno-spike.apk`. The GPU path needs `../003-gpu-gles-on-android/gles.patch`; `-Cpu` asks for CPU drawing. Real phone: see `../004-phone-performance`.

## What to Expect
The Buttons page; the menu button opens the pane; tapping an item changes the page.

## Observability
`adb logcat -s unospike:V`: setup steps, surface sizes, touches, frame times, GL probes and panics.

## Investigation Trail
1. Reused `BrowserHost` from `uno-host-wasm` as the frame driver and the catalog's own `shell.rs`/`pages.rs`.
   Everything runs on the activity's UI thread; Choreographer drives frames.
2. `aapt2 -A` on Windows writes backslashes in asset names, so Android cannot find them; `jar` adds them instead.
3. Tap, HOME and return, and rotation all worked with the same element tree.

## Results
**VALIDATED on the emulator** (`Android_Phone_API_36`, Android 16, x86_64, 1080x2400 at density 420), raster path.
- `evidence/raster-portrait.png`: launch, menu opened by touch, page changed by touch, after HOME and return.
- `evidence/raster-landscape.png`: rotated.
- Cold start 1.4 to 1.7 s. Debug-signed APK about 29 MB for one ABI, including two large Noto fonts.
- Emulator frame times (20 to 45 ms draw at full resolution) are software-rendered; do not use them to judge a phone.

**The arm64 APK builds and is aligned but has not run on hardware.**

Not covered: on-screen keyboard and text input, TalkBack, safe-area insets (the page draws under the gesture bar),
system fonts, dark-mode and font-scale settings, multi-touch, scroll feel, process death and state restore.

Seen, not Android-specific: at phone width the page title is clipped on the left ("uttons"), and the Windows
render at that size shows the same. ProgressRing is blank on Windows too (known gap: Uno draws it with Lottie).

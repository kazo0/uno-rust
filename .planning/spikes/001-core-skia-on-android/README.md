---
spike: 001
idea: android-host
name: core-skia-on-android
type: standard
validates: "Given the NDK and Rust's Android targets, when the unmodified core renders catalog pages off screen on Android, then they match the Windows renders"
verdict: VALIDATED
related: [002, 003]
tags: [android, skia, tls, build]
---

# Spike 001: Core and Skia on Android

## What This Validates
The existing crates, unmodified, compile for Android, load `libSkiaSharp.so` and render the same pages as Windows.

## Research
- NDK r28c (28.2.13676358) was already in the Android SDK. Installed: `cargo-ndk` 4.1.2 and the
  `aarch64-linux-android` / `x86_64-linux-android` targets for Rust 1.100.1.
- `SkiaSharp.NativeAssets.Android` 4.159.0 (nuget.org, signature verified): both 64-bit libraries export all
  183 C functions the core's Skia adapter uses, and are 16 KB page aligned. SHA-256:
  arm64 `0d7285886c46a9de09d59929fbc5060e69b3b398c0570445fd72d0108df96e56`,
  x64 `6150100e5beb04efc8ccc4cbad2f8f000b743b8b7f7c6117462009d5f2dc0c16`.
- Thread-locals: Rust issue background in [rust-lang/rust#117873](https://github.com/rust-lang/rust/pull/117873).

## How to Run
Build with `002-fluent-screen-on-android/run.ps1` (it also builds the `headless` binary). Push `headless`,
`libSkiaSharp.so` and `out/assets/package` to `/data/local/tmp/uno`, then
`UNO_SKIA_LIB=$PWD/libSkiaSharp.so ./headless package and`. Run the Windows build of the same binary with
prefix `win`, and compare with `compare.py` (both in the 002 folder).

## Investigation Trail
1. `cargo ndk -t x86_64 -t arm64-v8a -P 26 build -p catalog -p uno-host-wasm -p uno-capi` on stable 1.100.1:
   both ABIs build and link with no source change.
2. On the emulator (Android 16, x86_64) the first page rendered, then the process aborted:
   `fatal runtime error: out of TLS keys`.
3. Cause: Rust's stock Android targets give every `thread_local!` its own pthread key. The device reports
   `PTHREAD_KEYS_MAX` = 128 per process (shared with libc and ART); a source count finds 234 statics in
   the core crates (135 in `uno-element`).
4. `-Zhas-thread-local=yes` with a rebuilt std (`-Zbuild-std`, the pinned `nightly-2026-11-07` the browser build
   already uses) puts them all behind one key. It needs compiler-rt's `__emutls_get_address`; rustc links with
   `-nodefaultlibs`, so `build.rs` names the NDK's `libclang_rt.builtins` archive.
5. All six renders then completed.

## Results
**VALIDATED, with one required build change.** `evidence/compare.txt` has the numbers and
`evidence/windows-vs-android.png` one pair: identical layout by eye; 0.4% to 1.9% of pixels differ, 0.6% or
fewer by more than 16/255. In the one mask checked (`evidence/diff-mask.png`, desktop Buttons) the differences
are the edges of text and icons and the anti-aliasing of some rounded corners; nothing is shifted. The cause was
not isolated. Android will likely need its own image baselines or tolerance.

**Decision for the Android phase:** keep the nightly flag plus `-Zbuild-std`, or stay on stable by moving the
core's thread-locals into far fewer statics. Not tested: native ELF TLS with a minimum of Android 10 (API 29).

`load_default` / `locate_library` need an existing file path; an Android host should load `libSkiaSharp.so` by name.

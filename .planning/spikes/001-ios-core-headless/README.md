---
spike: 001
idea: ios-host
name: ios-core-headless
type: standard
validates: "Given the untouched core, when built for iOS on stable Rust, then every catalog page renders in an iOS process"
verdict: VALIDATED
related: [002, 003]
tags: [ios, skia, tls]
---

# Spike 001: the core on iOS, no window

## What This Validates
The repo's `catalog` binary, unmodified, builds for iOS and renders all 11 pages inside an iOS 27.2 simulator process.

## Research
- `SkiaSharp.NativeAssets.iOS` 4.159.0 (SHA-256 `e6c441c44247dca671c889b14c7f1f83a87495d8e491f3030c622c51b1cbe5e1`) ships a **dynamic framework**, not a `.a`: arm64 for devices (6.3 MB), arm64 + x86_64 for the simulator, minimum iOS 15. So the core's default `dynamic` loading works on iOS. The stack notes in `.claude/CLAUDE.md` say iOS links statically; that is not needed.
- All 151 `sk_*`/`gr_*` functions found in `uno-gfx-skia` are exported by it, and so are the Metal entry points.

## How to Run
```sh
cargo build --release -p catalog --target aarch64-apple-ios-sim
SIMCTL_CHILD_UNO_SKIA_LIB=<nupkg>/runtimes/iossimulator/native/libSkiaSharp.framework/libSkiaSharp \
  xcrun simctl spawn <udid> target/aarch64-apple-ios-sim/release/catalog --headless out.png --page Buttons
```

## Results
Both `aarch64-apple-ios` and `aarch64-apple-ios-sim` build with Rust 1.100.1 and no source change. All 11 pages rendered (`buttons-ios-simulator.png`). Android's thread-local key crash did not appear here or on the device (003), so no nightly flag is needed.

# Spike Manifest

## Ideas

### android-host
Can the Rust core and Skia build for Android and draw one real screen? A trial run before the platform
milestone (SEED-261222-h7f), in parallel with Phase 10. It touches nothing outside `.planning/spikes/`.

**Requirements:**

- The one shared Skia stays `libSkiaSharp` (ADR 0001): use the `SkiaSharp.NativeAssets.Android` binary at the pinned 4.159.0.
- No new crates without the owner's approval; the spike uses raw NDK FFI only.

## Spikes

| # | Idea | Name | Type | Validates | Verdict | Tags |
|---|------|------|------|-----------|---------|------|
| 001 | android-host | core-skia-on-android | standard | Given the NDK and Rust's Android targets, when the unmodified core renders catalog pages off screen on Android, then they match the Windows renders | VALIDATED, with one required build change (thread-local keys) | android, skia, tls, build |
| 002 | android-host | fluent-screen-on-android | standard | Given an APK with no Java code, when it launches, then the Fluent catalog appears and responds to touch, rotation and backgrounding | VALIDATED on the emulator | android, nativeactivity, raster, touch |
| 003 | android-host | gpu-gles-on-android | standard | Given an EGL/GLES 3 window surface, when Skia draws the same frame on the GPU path, then it presents correctly | VALIDATED on the emulator, with a one-line core change (`gles.patch`, not applied) | android, gles, egl, skia |
| 004 | android-host | phone-performance | standard | Given the spike APK on a real phone, when the catalog is used, then it is responsive; if not, the cause is known | PARTIAL: runs, but slow; main causes found (per-frame right-to-left lookup in the core, CPU drawing) | android, performance, flow-direction, gles |

---
spike: 004
idea: android-host
name: phone-performance
type: standard
validates: "Given the spike APK on a real phone, when the catalog is used, then it is responsive; if not, the cause is known"
verdict: PARTIAL
related: [001, 002, 003]
tags: [android, performance, flow-direction, animation, gles]
---

# Spike 004: Why it is slow on a real phone

## How to Run
- Core cost, on any machine: `headless PACKAGE_DIR bench` (002's `src/headless.rs`; needs `UNO_SKIA_LIB`).
- Phone build: apply `../003-gpu-gles-on-android/gles.patch` and `no-rtl-experiment.patch` from the repository root,
  then `../002-fluent-screen-on-android/run.ps1 -Abi arm64-v8a`. It draws on the GPU; `-Cpu` asks for CPU drawing.

## Results
The first build runs on a Pixel 10 Pro (arm64, Android 17, PowerVR, 1080x2410) with CPU and GPU drawing, with no crash
or GL error, but it is slow. Medians on the phone (both modes measured with the same APK, one run each):

| | CPU | GPU |
|---|---|---|
| Cold start | 555 ms | 562 ms |
| Scrolling, per frame / shown per second (SurfaceFlinger) | 27.9 ms / 31 | 15.3 ms / 61 |
| Menu open, per frame | 188 ms (two samples) | about 20 ms |
| Memory (PSS) | 294 MB | 404 MB |
| "Not responding" dialog | once, input starved with the menu open | none |

GPU times are CPU-side only. Swipes were injected with `adb`; profiling and screenshots ran during the test.

### 1. The core looks for right-to-left layout on every element, every frame (all platforms)
A simpleperf profile while scrolling (CPU mode) put 54% of samples under `BrowserHost::frame_at` ->
`composition_target::frame` -> `prepare_frame` -> `element_transform_matrix` -> `get_value` -> `inherited_walk`
-> `type_info`. `type_info`, a binary search, was the largest self time at about 24%. (The symbols come from a rebuild
whose code differs in layout by up to 76 bytes; the names are the same with the addresses shifted by 72 bytes.)

`sync_subtree` visits every element each frame. `flow_direction_transform` (`uno-element/src/ui_element.rs`) then reads
the inherited `FlowDirection` of the element and of its parent, each a walk towards the root. For a `TextBlock` it
also multiplies every ancestor's matrix, and each of those repeats both walks.

`headless bench`, Windows release build, a frame in which nothing changed and nothing is rasterised:

| Page | Today | `no-rtl-experiment.patch` |
|---|---|---|
| Buttons | 2.8 ms | 0.7 ms |
| TextInput | 7.6 ms | 1.5 ms |

The patch turns mirroring off, so it is a measurement and **not a fix**: it breaks right-to-left. A real fix keeps the
behaviour, for example by carrying the direction and the accumulated matrix down the tree in `sync_subtree`, or by
skipping the work until some element sets `FlowDirection`, and must pass the existing FlowDirection tests.

### 2. CPU drawing is too slow at phone resolution
Opening the menu spends its time in Skia (`sk_canvas_draw_picture`, 64% of samples); probably the blurred pane.
GPU drawing needs `gles.patch` and should be the default on Android.

### 3. The app does not go idle after an animation
- `needs_another_frame` (`uno-host-wasm/src/lib.rs`) asks `has_active_timelines()`, which stays true for an animation
  that only holds its final value. `next_tick_ns()` is the check that goes idle. The spike's GPU loop now uses it: 0 CPU
  ticks in the 8 s after scrolling TextInput, on the emulator. The browser host shares this code, so it probably redraws
  forever too; not checked in a browser.
- After leaving RangeProgress, `next_tick_ns()` also stays set: the indeterminate ProgressBar keeps animating off screen.
  Not fixed or investigated.

### Not Android-specific, seen on the phone
Content cut off at the right edge, a back arrow over the menu icon, truncated landscape menu labels, and TabView's "+"
missing until rotation. Not investigated.

## Not measured
The patched build on a phone (checked on the emulator only: launch, menu, page change, scroll, idle, HOME and return);
GPU completion time; a GPU-mode profile; 16 KB pages (this phone uses 4 KB).

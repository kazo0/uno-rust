---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 23
subsystem: imaging
status: complete
tags: [image, bitmap-image, image-brush, surface-release, bitmap-cache, CTRL-01]
requires: [07-04, 07-12]
provides:
  - uno-imaging subscription model (subscribe / Subscription::applied / dispose) with held surfaces
  - pending_image_releases (release delay, MaxUndisplayedImageBytes, layout-pass end hooks)
  - Uno bitmap cache (EnableBitmapImageCache, IgnoreImageCache, LRU 100, failed-load eviction)
  - BitmapImage::dispose / is_opened / image_data / released_pixel_size / source_version
  - ImageBrush::drawn_surface, Image::current_surface
affects: [uno-element image, image_brush, live_tree, composition_target; uno-imaging bitmap_image, image_source, asset_loader]
tech-stack:
  added: []
  patterns:
    - "A source opens only while subscribed; subscribers hold what they draw until they draw the replacement"
    - "Release waits in BTreeMaps keyed by sequence (O(log n) start), timer on pump time, check posted to the dispatcher"
key-files:
  created:
    - crates/uno-imaging/src/image_data.rs
    - crates/uno-imaging/src/pending_image_releases.rs
    - crates/uno-element/tests/image_release.rs
    - tracking/deviations/07-23-image-surface-release.md
  modified:
    - crates/uno-imaging/src/image_source.rs
    - crates/uno-imaging/src/bitmap_image.rs
    - crates/uno-imaging/src/asset_loader.rs
    - crates/uno-imaging/src/lib.rs
    - crates/uno-element/src/image.rs
    - crates/uno-element/src/image_brush.rs
    - crates/uno-element/src/brush_paint.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/tests/image.rs
    - crates/uno-imaging/tests/support/mod.rs
    - crates/uno-appmodel/tests/appmodel.rs
decisions:
  - "Image subscribes on live-tree enter (WinUI decodes once the element is live), not at Uno's OnLoaded, which the port raises on a later pump"
  - "Stream opens decode from a posted work item, so SetSourceAsync completes on the delivery (Uno decodes on a worker thread and applies from a dispatched continuation)"
  - "The release check is always posted to the DispatcherQueue (Uno's no-window branch); prepare_frame still calls on_layout_pass_starting/completed"
  - "A brush's subscription ends when the brush is dropped; a dropped source releases the surfaces it owns"
  - "Bitmap cache on by default (Uno FeatureConfiguration); key adds display scale"
metrics:
  duration: ~3h
  completed: 2026-12-19
actuals:
  tokens: 46000
  tasks: 3
  commits: 3
plan_head_before: 4e73e54d016deef15c358bd2a88cd0db75f82959
plan_head_after: c79ad20fcc96460446c7da9a083f08f5e0c24140
---

# Phase 07 Plan 23: Image Surface Release Summary

Uno's decoded-pixel lifetime (#25114, #25596) ported into `uno-imaging`: sources open only while an `Image` in the live tree or an `ImageBrush` subscribes, keep what each subscriber still draws until it draws the replacement, and release undisplayed pixels after a pump-time delay, over a byte limit, or after the layout pass; URI loads share Uno's bitmap cache.

## What was built

- **`image_data.rs`**: `ImageData` (Empty / Error / Surface{shared}) and `ImageSurface` (frames releasable, size and decoded byte count kept).
- **`pending_image_releases.rs`**: port of `PendingImageReleases` plus `FeatureConfiguration.Image.MaxUndisplayedImageBytes` and the release delay (WinUI's 1 s). Times come from `DispatcherQueue::now_ns`; the delay runs on a `DispatcherQueueTimer`.
- **`image_source.rs`**: port of `ImageSource.crossruntime.cs`: `subscribe` / `Subscription` (applied, dispose, drop), held surfaces with `left_with`, `keep_replaced`, `release_unheld`, `schedule_release_unused`, `open` / `complete` / `on_opened` with stale-delivery cut-off, `invalidate_source`, `dispose`, `force_load`, invalidated handlers.
- **`bitmap_image.rs`**: opens through the subscription core; `Publish` sets `PixelWidth`/`PixelHeight` through `set_value_internal` (handlers can supersede the open) and raises `ImageOpened` once per source version; bitmap cache with shared results; stream opens posted; `dispose`, `is_opened`, `image_data`, `released_pixel_size`, `cached_entry_for_testing`.
- **`image.rs`**: subscribes on enter, unsubscribes on leave but keeps the surface it draws, applies deliveries at measure, sizes from the released pixel size while the source opens again.
- **`image_brush.rs`**: subscribes on `ImageSource` set, draws what was delivered, raises `ImageOpened`/`ImageFailed` per delivery, repaints owners on the source's invalidation.

## Tests

`crates/uno-element/tests/image_release.rs`: 47 tests, all passing.

- Given_Image_Release: 44 rows ported (1 in Task 1, 43 in Task 2). The RenderTargetBitmap race row is n/a. The 5 GC rows and 3 http rows were already n/a.
- Given_Image: `When_Image_Never_In_Tree_Then_Source_Not_Opened`, `When_Source_Shown_Again_While_It_Opens_Again_Then_AutoSized_Image_Keeps_Its_Size`.
- Given_BitmapImage: `When_IgnoreImageCache_Then_Not_Added_To_Cache`.

Verification run:
- `cargo test -p uno-element --test image_release --test image`: 47 + 35 passed
- `cargo test -p uno-imaging`: passed
- `cargo test --workspace --exclude xtask`: no failures
- `cargo clippy -p uno-element -p uno-imaging --all-targets -- -D warnings`: clean
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0
- `cargo xtask port-status --check --closed-phase 07-23`: exit 0, no `awaiting:07-23` row left

A mutation check (turning off `release_unheld` on apply and `keep_replaced` on subscribe) made 11 of the release tests fail, so they do catch regressions.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Existing tests assumed a source opens without a subscriber**
- **Found during:** Tasks 1 and 3
- **Issue:** `uno-imaging` bitmap tests and appmodel's `when_loaded_from_app_data_local_folder` set `UriSource` and waited for `ImageOpened` with nothing displaying the bitmap.
- **Fix:** the test support (and the appmodel test) now subscribe, which stands in for the Image that Uno's test uses.
- **Files:** crates/uno-imaging/tests/support/mod.rs, crates/uno-appmodel/tests/appmodel.rs
- **Commits:** 92f4910, c79ad20

**2. [Rule 1 - Bug] Changed behaviour broke 03-22 plan tests**
- `release_on_unload_drops_the_image_frames` asserted the old interim behaviour, where an unloaded Image dropped its frames. It is replaced by `release_on_unload_keeps_the_drawn_surface_and_opens_once`: Uno keeps the drawn surface off the tree.
- `when_exif_rotated_from_stream` no longer asserts that the source is open as soon as `set_source` returns, because the decode is now posted.
- **Commits:** 92f4910, ed14bad

**3. [Rule 2] A freed source releases what it owns**
- Found while porting `When_Rendered_Brush_ImageSource_Replaced`. `SourceCore::drop` now releases its own surfaces, so a surface object that outlives its source does not keep frames alive.
- **Commit:** ed14bad

### Adapted rows (ported, expectation changed; see tracking/deviations/07-23-image-surface-release.md)

- `When_Requester_Cancelled_After_Decode` and `When_Stream_Load_Superseded_After_Decode`: the port decodes on the UI thread, so a superseded open drops its response or skips its decode. Uno instead releases a surface it already built. The tests assert that nothing of the superseded open is kept and that nothing is raised.
- `When_Brush_Open_Handler_Throws`: a Rust handler cannot throw. The test asserts that a dropped brush ends its subscription and that the pixels are then released.
- `When_Listener_*` (WriteableBitmap in Uno): there is no WriteableBitmap, so the test opens a stream again on a BitmapImage, which runs the same ImageSource notification path.
- The "server" is a gated host loader (`Gated/*.png`) instead of loopback HTTP, and "GC collected" is a deterministic drop.

## Known Stubs

None.

## Threat Flags

None. No new network, file or auth surface: loads still go only through the host loader. Threat T-07-29 is mitigated: release is refcounted per held surface, it never frees a surface that a subscriber holds, and the load/unload cycle tests check decoded-frame liveness through weak references.

## Self-Check: PASSED

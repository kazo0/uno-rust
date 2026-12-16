---
phase: 03-layout-composition-text-and-first-pixels
plan: 10
subsystem: imaging
tags: [uno-imaging, bitmap-image, ms-appx, dpi-qualifiers, asset-loader, animated-gif, layt-09, d-10, d-18, t-03-21, t-03-22, t-03-23]

requires:
  - phase: 03
    provides: 03-05 uno-gfx Image/ImageFrames/ImageEncoderDecoder, SkiaImageDecoder with header-first caps, tests/assets/images fixtures
  - phase: 03
    provides: 03-01 uno-imaging skeleton crate and core-purity/stub-gate/port-status gates
  - phase: 02
    provides: DependencyObject/ClassVTable/Value property store, uno-types Uri parser

provides:
  - uno-imaging ms_appx::{resolve, scale_candidates, PackagePath, ResolveError, KNOWN_SCALES} root-confined resolver shared with fonts (D-10)
  - uno-imaging AssetLoader/install_asset_loader/complete_load/LoadError non-blocking host loader contract and install_image_decoder/set_display_scale
  - uno-imaging ImageSource/BitmapSource/BitmapImage classes (UriSource, DecodePixel*, PixelWidth/Height, ImageOpened/ImageFailed, frame_at)
  - uno-imaging AnimatedFrames::frame_at pure host-time frame stepping (100 ms zero-duration minimum, loop counts)
  - tests/assets/package test package (unqualified + scale-150 file + scale-200 folder PNGs) and BitmapImage upstream inventories

affects: [03-13, 03-22, 03-23]

actuals:
  tokens: 21800
  tasks: 3
  commits: 6
  plan_head_before: 1e1a755326e9d31e215fcea5ae8788807da419f7
  plan_head_after: 1fd99ab37ac2de2337b52b4c1019257a5600d04e

tech-stack:
  added: []
  patterns:
    - "Host I/O is an extern \"C\" fn pointer + opaque ctx installed per UI thread; complete_load runs on the UI thread and a synchronous host may re-enter it from inside load"
    - "Scale-candidate walk advances on LoadError::NotFound completions; the core never probes the file system"
    - "Read-only computed DP values (PixelWidth/PixelHeight) are supplied by the ClassVTable default_value hook"
    - "BitmapImage direct events use the DependencyObject event-list slot with copied handler snapshots (no borrow held across handler calls)"
    - "Pure time-to-frame stepping lives in AnimatedFrames so hosts supply elapsed time (D-18)"

key-files:
  created:
    - crates/uno-imaging/src/ms_appx.rs
    - crates/uno-imaging/src/asset_loader.rs
    - crates/uno-imaging/src/image_source.rs
    - crates/uno-imaging/src/bitmap_image.rs
    - crates/uno-imaging/src/animated_frames.rs
    - crates/uno-imaging/tests/support/mod.rs
    - crates/uno-imaging/tests/bitmap_image.rs
    - crates/uno-imaging/tests/ms_appx.rs
    - tests/assets/package/README.md
    - tests/assets/package/Assets/uno-overalls.png
    - tests/assets/package/Assets/uno-overalls.scale-150.png
    - tests/assets/package/Assets/scale-200/logo.png
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs.json
  modified:
    - crates/uno-imaging/src/lib.rs
    - crates/uno-imaging/Cargo.toml
    - Cargo.lock
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs.json

key-decisions:
  - "ms_appx::resolve takes the raw URI string and percent-decodes before segment checks; any `..` segment is rejected even when it would stay inside the package (plan behavior), as are backslashes, drive letters (`:`), UNC shapes, non-empty hosts and non-ms-appx schemes"
  - "scale_candidates ports Uno BitmapImage.KnownScales descending matching probes, then non-matching larger-scale fallback, then the unqualified path; each probe tries `name.scale-NNN.ext` first then `scale-NNN/name.ext` (the folder layout required by the plan behavior and Uno MRT resource candidates)"
  - "UriSource lives in BitmapImage class data because uno-props Value has no Uri variant (Windows.Foundation.Uri is an API-model class, not a DependencyObject); uri_source()/absolute_uri() are the accessors"
  - "Display scale is a thread-local set by the host (set_display_scale, default 1.0) so the core never queries a display (D-18)"
  - "ImageOpened/ImageFailed handlers are extern \"C\" fn pointers with ctx/release on the DependencyObject event-list slot; ImageFailed passes an ImageFailedEventArgs struct (clippy improper_ctypes_definitions rejects &str in extern fn types)"
  - "Decoded frames are shared as Rc<ImageFrames> (the frames themselves are Arc<dyn Image>, as planned); ImageFrames is not Send/Sync so Rc is the honest handle on the single UI thread"
  - "DecodePixelWidth/Height scaling follows Uno SkiaImageDecoder.ComputeTargetDimensions (integer truncation, 1 px minimum; Logical uses display scale with round-half-to-even); the resize runs in uno-imaging because ImageEncoderDecoder has no target-size method"
  - "AnimatedFrames::frame_at maps host-supplied elapsed_ns: half-open frame intervals, loop_count None = infinite, Some(0) = play once, Some(n) = n repeats then the last frame stays; zero-duration frames become 100 ms (Uno SkiaImageDecoder.cs:94)"
  - "http(s) and other non-ms-appx sources raise ImageFailed as unsupported (edge-probe assumption; 3 Uno RuntimeTests rows recorded n/a for owner visibility)"

patterns-established:
  - "BitmapImage load flow: set_uri_source -> normalize -> resolve -> scale_candidates -> loader request -> complete_load -> decoder -> ImageOpened/ImageFailed; a generation counter drops stale completions"
  - "Thread-local host environment (AssetLoader, ImageEncoderDecoder, display scale) installed per UI thread; tests install a recording/serving loader and Skia decoder in tests/support/mod.rs"

requirements-completed: [LAYT-09]

coverage:
  - id: D1
    description: "Root-confined ms-appx:/// resolver rejecting traversal, percent-encoded dots, backslashes, drive letters, UNC shapes, other hosts and other schemes; normalizes ./; scale candidates in Uno KnownScales order with fallback"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-imaging/tests/ms_appx.rs (15 rejects_* tests, normalizes_single_dot_segment, ignores_font_family_fragment, scale_candidates_at_* and scale_100/150/200 end-to-end tests)"
        status: pass
      - kind: other
        ref: "cargo test -p uno-imaging --test ms_appx (25 passed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Non-blocking host AssetLoader contract: the core never reads files; complete_load delivers bytes or LoadError on the UI thread and a NotFound completion advances the candidate walk"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-imaging/tests/bitmap_image.rs#ms_appx_png_opens, #ms_appx_missing_file_raises_image_failed"
        status: pass
      - kind: other
        ref: "git grep -nF -e 'std::fs' -e 'File::open' -e 'read_to' -- crates/uno-imaging/src (exit 1, no match); cargo xtask core-purity (exit 0)"
        status: pass
    human_judgment: false
  - id: D3
    description: "BitmapImage class: UriSource normalization (AbsoluteUri), ImageOpened/ImageFailed, PNG/JPEG/WebP/GIF decode via uno-gfx ImageEncoderDecoder, header caps and decode errors surface as ImageFailed, DecodePixelWidth/Height/Type sizing"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-imaging/tests/bitmap_image.rs#jpeg_opens_with_sk_codec_size, #webp_opens_with_sk_codec_size, #gif_opens_with_sk_codec_size, #invalid_image_raises_image_failed, #too_large_header_raises_image_failed_without_decoding, #decode_pixel_width_scales_height_by_aspect_ratio, #decode_pixel_type_logical_scales_by_display_scale, #when_uri, #when_uri_string"
        status: pass
    human_judgment: false
  - id: D4
    description: "AnimatedFrames::frame_at steps GIF frames from caller-supplied time with sk_codec durations, 100 ms zero-duration minimum and loop counts; no clock read in core"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-imaging/tests/bitmap_image.rs#frame_at_steps_and_loops, #frame_at_zero_duration_uses_100ms_minimum, #frame_at_animated_gif_matches_decoded_durations"
        status: pass
    human_judgment: false
  - id: D5
    description: "Both Uno Given_BitmapImage inventories captured with dispositions; port-status --check exits 0"
    requirement: LAYT-09
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0); UnitTests inventory 2 ported; RuntimeTests inventory 1 awaiting:03-22:image-element, 3 n/a http"
        status: pass
    human_judgment: false

duration: 6 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [10]: ms-appx BitmapImage Loading, DPI Qualifiers and Animated Frames Summary

**Root-confined `ms-appx:///` resolver with Uno DPI scale-qualifier candidates, a non-blocking host AssetLoader, `BitmapImage` decoding PNG/JPEG/WebP/GIF through the Skia seam with Uno decode sizing and failure semantics, and pure host-time animated GIF frame stepping**

## Performance

- **Duration:** 6 min
- **Started:** 2026-12-16T21:40:31Z
- **Completed:** 2026-12-16T21:46:29Z
- **Tasks:** 3 (6 commits: 3 implementations, 2 TDD RED test commits, 1 pre-existing tracking fix)
- **Files modified:** 18 files (2149 insertions, 4 deletions)

## Accomplishments

- `uno-imaging` now resolves `ms-appx:///` URIs to a root-confined `PackagePath`: percent-decoded before checks, rejecting `..` anywhere, backslashes (raw or `%5c`), drive letters, UNC shapes, non-empty hosts and non-`ms-appx` schemes. 15 rejection tests plus normalization and font-fragment (`#Name`) acceptance.
- `scale_candidates(path, scale)` ports Uno `BitmapImage.cs` `KnownScales` (`100..500`): matching scales descending, then non-matching larger scales as fallback, then the unqualified path; each probe tries `name.scale-NNN.ext` then `scale-NNN/name.ext`.
- Host loader contract (`AssetLoader` = `extern "C" fn` + ctx, `install_asset_loader`, `complete_load(request_id, Result<Arc<[u8]>, LoadError>)`) keeps all I/O out of the core (D-18, T-03-23). `NotFound` completions advance the candidate walk; synchronous hosts (headless, tests) re-enter `complete_load` from inside `load`.
- `ImageSource`/`BitmapSource`/`BitmapImage` classes (TYPE_BITMAPIMAGE = 791) with `UriSource` normalization (`AbsoluteUri`), read-only `PixelWidth`/`PixelHeight` via the `default_value` hook, and `ImageOpened`/`ImageFailed` handlers on the `DependencyObject` event-list slot. Decode runs through the installed `&dyn ImageEncoderDecoder` (tests use `SkiaDrawingFactory::create_image_decoder`).
- `DecodePixelWidth`/`Height`/`Type` sizing follows Uno `SkiaImageDecoder.ComputeTargetDimensions` (aspect-ratio truncation, 1 px minimum; Logical uses display scale with round-half-to-even).
- `AnimatedFrames::frame_at(elapsed_ns)` maps caller time to frame indices from sk_codec durations (zero-duration → 100 ms, Uno `SkiaImageDecoder.cs:94`), with `None` infinite, `Some(0)` play once and `Some(n)` n-repeat loop counts.
- Test package `tests/assets/package/` generated through `uno-gfx-skia` PNG encoding with distinct colours/sizes (README records provenance); upstream `Given_BitmapImage` UnitTests ported (2/2) and RuntimeTests inventoried (1 awaiting 03-22, 3 n/a http).
- All gates green: `cargo test -p uno-imaging` (39 tests), `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask skia-gate`, `cargo xtask core-purity`, `cargo xtask port-status --check`.

## Task Commits

1. **Task 1 (tracer): ms-appx BitmapImage loading through a host loader** - `bc045ba` (feat)
2. **Task 2 RED: failing tests for ms-appx root confinement and DPI qualifiers** - `f622748` (test)
3. **Task 2 GREEN: root-confined ms-appx resolution with scale qualifiers** - `41e9340` (feat)
4. **Task 3 RED: failing tests for formats, decode sizing and GIF frame stepping** - `121ad73` (test)
5. **Tracking fix: re-disposition completed 03-06 awaiting entries** - `5a37372` (fix)
6. **Task 3 GREEN: decode sizing, failures and animated GIF frame stepping** - `1fd99ab` (feat)

**Plan metadata:** committed separately as `docs(03-10): complete ... plan` (by the orchestrator).

## Files Created/Modified

- `crates/uno-imaging/src/ms_appx.rs` - `resolve`, `scale_candidates`, `PackagePath`, `ResolveError`, `KNOWN_SCALES`
- `crates/uno-imaging/src/asset_loader.rs` - `AssetLoader`, `LoadError`, `complete_load`, install/uninstall, `set_display_scale`, pending-request registry
- `crates/uno-imaging/src/image_source.rs` - `ImageSource`/`BitmapSource` vtables, `try_create_uri_from_string`, `normalize_ms_resource_files_uri`
- `crates/uno-imaging/src/bitmap_image.rs` - `BitmapImage` class, events, load flow, decode sizing, bilinear `PixelImage` scaling, `frame_at`
- `crates/uno-imaging/src/animated_frames.rs` - `AnimatedFrames::frame_at`, `MIN_FRAME_DURATION_MS`
- `crates/uno-imaging/src/lib.rs` - module exports and corrected Port-of header (replaces the `Image*.cpp` glob)
- `crates/uno-imaging/Cargo.toml`, `Cargo.lock` - `uno-skia-sys` dev-dependency for test library discovery
- `crates/uno-imaging/tests/{support/mod.rs,bitmap_image.rs,ms_appx.rs}` - 39 integration tests
- `tests/assets/package/{README.md,Assets/uno-overalls.png,Assets/uno-overalls.scale-150.png,Assets/scale-200/logo.png}` - generated test package
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs.json` - 2 ported
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs.json` - 1 awaiting, 3 n/a
- `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs.json` - stale 03-06 awaiting entries re-dispositioned

## Decisions Made

- **`..` rejected even inside the package** (`ms-appx:///Assets/sub/../a.png`) — the plan's simplest-safe-rule choice, recorded as requested.
- **URI resolution takes the raw string** so `..` is rejected before RFC 3986 dot-segment removal could silently hide it (the `uno-types::Uri` parser normalizes `..` away).
- **Scale candidates cover both Uno layouts** (`name.scale-NNN.ext` from `BitmapImage.GetScaledPath` and `scale-NNN/name.ext` from Uno's MRT resource candidates); the plan behavior `Assets/scale-200/logo.png` requires the folder layout.
- **Query/fragment stripped** before path resolution so font URIs (`ms-appx:///Fonts/X.ttf#Name`, D-10) resolve to the font file.
- **`UriSource` stored in class data** because `Value` has no `Uri` variant; `uri_source()`/`absolute_uri()` expose it. `DecodePixel*` and read-only `PixelWidth`/`PixelHeight` use the DP store.
- **Display scale is host-installed** (`set_display_scale`, default 1.0) — no display query in the core (D-18).
- **`ImageFailedEventArgs` struct** instead of `&str` in the `extern "C"` handler type (clippy `improper_ctypes_definitions`).
- **`Rc<ImageFrames>` for the decoded-frames handle** (the frames themselves are `Arc<dyn Image>`, as planned); `ImageFrames` is not `Send`/`Sync`, so `Rc` is the honest UI-thread handle (clippy `arc_with_non_send_sync`).
- **Animated frame semantics**: half-open intervals, `Some(n)` = n repeats after the first play, last frame held once loops are exhausted; zero duration clamped to 100 ms.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added `uno-skia-sys` dev-dependency to `uno-imaging`**
- **Found during:** Task 1
- **Issue:** Integration tests need `uno_skia_sys::locate_library()` to load libSkiaSharp, as the `uno-gfx-skia` tests do.
- **Fix:** Added `uno-skia-sys.workspace = true` under `[dev-dependencies]` (test-only; allowed by `skia-gate`, which rejects only normal/build edges).
- **Files modified:** `crates/uno-imaging/Cargo.toml`, `Cargo.lock`
- **Verification:** `cargo xtask skia-gate` exit 0; tests pass.
- **Committed in:** `bc045ba`

**2. [Rule 1 - Test adaptation] Task 1 tests updated for the scale-candidate walk**
- **Found during:** Task 2
- **Issue:** Once the scale-150 fixture exists, `Assets/uno-overalls.png` resolves to `Assets/uno-overalls.scale-150.png` at 100% too (Uno `FindApplicableScale(false)` probes larger scales as fallback), so Task 1's "one request for the unqualified asset" no longer holds. The plan's "at scale 1.0 the unqualified file is requested" needs a path with no qualified variants.
- **Fix:** `ms_appx_png_opens` now asserts the candidate walk starts at `scale-100` and the fallback opens the scale-150 fixture (48x36); `scale_100_requests_unqualified_file` uses `Assets/scale-200/logo.png` (no qualified variants) and asserts the unqualified path is requested.
- **Files modified:** `crates/uno-imaging/tests/bitmap_image.rs`, `crates/uno-imaging/tests/ms_appx.rs`
- **Verification:** `cargo test -p uno-imaging` (39 passed).
- **Committed in:** `41e9340`

**3. [Rule 3 - Blocking] Pre-existing `port-status --check` violation from completed plan 03-06**
- **Found during:** Task 3 verification
- **Issue:** `Given_FrameworkElement_Layouting.cs.json` still marked `When_LayoutUpdated` and `When_LayoutUpdated_Should_Not_Keep_Elements_Alive` as `awaiting:03-06:layout-updated` after `03-06-SUMMARY.md` existed, so `cargo xtask port-status --check` exited 1 in the wave-4 base (`1e1a755`).
- **Fix:** Re-dispositioned both to `n/a:uno-only` (matching the file's other Uno-only rows): they are Uno runtime-harness tests (legacy lifecycle counts, GC weak reference) and 03-06's LayoutUpdated mechanism is covered by its `layout_manager.rs` tests.
- **Files modified:** `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkElement_Layouting.cs.json`
- **Verification:** `cargo xtask port-status --check --test-log target/workspace-test.log` exit 0.
- **Committed in:** `5a37372`

**4. [Rule 1 - Lint] `ImageFailed` handler payload as `ImageFailedEventArgs`**
- **Found during:** Task 1 clippy
- **Issue:** `extern "C" fn(..., &str)` triggered `improper_ctypes_definitions` (`-D warnings`).
- **Fix:** Defined `ImageFailedEventArgs { error_message }` and pass `&ImageFailedEventArgs`, mirroring the existing routed-event args pattern.
- **Files modified:** `crates/uno-imaging/src/bitmap_image.rs`, `crates/uno-imaging/src/lib.rs`, `crates/uno-imaging/tests/support/mod.rs`
- **Verification:** `cargo clippy --workspace --all-targets -- -D warnings` exit 0.
- **Committed in:** `bc045ba`

**5. [Rule 1 - Lint] `Rc<ImageFrames>` instead of `Arc<ImageFrames>`**
- **Found during:** Task 1 clippy
- **Issue:** `Arc::new(ImageFrames)` triggered `clippy::arc_with_non_send_sync` because `ImageFrames` (holding `Arc<dyn Image>`) is not `Send`/`Sync`.
- **Fix:** The shared frames handle is `Rc<ImageFrames>`; the frames inside remain `Arc<dyn Image>` as planned.
- **Files modified:** `crates/uno-imaging/src/bitmap_image.rs`
- **Verification:** clippy exit 0; tests pass.
- **Committed in:** `bc045ba`

---

**Total deviations:** 5 auto-fixed (3 blocking, 2 lint/test adaptations)
**Impact on plan:** No scope creep; every planned behavior has a passing test. One small unrelated tracking fix was needed to make the plan's `port-status --check` gate green.

## TDD Gate Compliance

Plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active.

- **Task 1 (tracer):** tests and implementation landed together in `bc045ba` (the tests referenced the new types). The tracer feedback gate re-ran the automated `<verify>` (`cargo test -p uno-imaging --test bitmap_image && cargo xtask core-purity`) — passed, so no human checkpoint was raised and execution expanded.
- **Task 2 (`tdd="true"`):** RED `f622748` added `tests/ms_appx.rs` and the updated `tests/bitmap_image.rs` before the API existed (compile-failing RED: missing `scale_candidates` and `ResolveError` variants); GREEN `41e9340` implemented the hardened resolver, scale candidates and loader walk; 25 + 2 tests pass.
- **Task 3 (`tdd="true"`):** RED `121ad73` added the format/failure/decode-size/frame-stepping/upstream-URI tests before `AnimatedFrames` existed (compile-failing RED: unresolved `AnimatedFrames` import); GREEN `1fd99ab` implemented `AnimatedFrames`, decode sizing and inventories; 14 + 25 tests pass.

## Upstream Test Dispositions (owner visibility)

- `src/Uno.UI.UnitTests/BitmapImageTests/Given_BitmapImage.cs`: `When_Uri` and `When_UriString` **ported** (`when_uri`, `when_uri_string` in `tests/bitmap_image.rs`).
- `src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Imaging/Given_BitmapImage.cs`:
  - `When_IgnoreImageCache_Then_Not_Added_To_Cache` — `awaiting:03-22:image-element` (needs the Image control and the BitmapImage cache, which is not in this plan; 03-22 re-dispositions).
  - `When_Shared_Download_And_First_Requester_Cancelled`, `When_Only_Requester_Cancelled_Then_Same_Uri_Reopened`, `When_Shared_Download_Failed_Then_Same_Uri_Reopened` — `n/a:http UriSource out of Phase 3 scope (RESEARCH V4)` (http sources are rejected with ImageFailed this phase).

## Known Fidelity Residuals

- **Decode-size resampling filter:** `DecodePixelWidth`/`DecodePixelHeight` scaling is a bilinear resample in `uno-imaging` because the `uno-gfx` `ImageEncoderDecoder` trait has no target-size entry point; Uno uses Skia `SKBitmap.ScalePixels` with Catmull-Rom cubic. Decoded pixel dimensions and aspect-ratio rounding match Uno; resampled pixel values differ slightly. A Skia scaled-decode path can replace it when the decoder trait gains target dimensions.
- **EXIF orientation:** the 03-05 `SkiaImageDecoder` does not apply EXIF orientation (Uno does); fixtures in this phase have no EXIF rotation.
- **http(s)/stream sources:** rejected with `ImageFailed` (edge-probe assumption for LAYT-09; RESEARCH V4 scopes this phase to `ms-appx:///`).

## Known Stubs

None.

## Threat Flags

None - the three threat-register items were mitigated: T-03-21 (percent-decode then reject `..`/backslash/drive/UNC/host/scheme; 15 `rejects_*` tests; only normalized `PackagePath` values reach the host loader), T-03-22 (03-05 header caps surface as `ImageFailed`; `too_large_header_raises_image_failed_without_decoding`), T-03-23 (host loader contract; `git grep` gate finds no fs/file-read calls in `crates/uno-imaging/src`; `core-purity` exit 0).

## Issues Encountered

- `libSkiaSharp` was not present in the fresh worktree; ran `pwsh -NoProfile -File tools/fetch-skia.ps1` (gitignored `.cache/nuget`), same as prior plans.
- `cargo xtask port-status --capture` still rejects the pre-existing `float_types.rs` header annotation; temporarily normalized and restored for the capture run, as plans 03-04/03-06 did (no diff committed).
- The `uno-imaging/src/lib.rs` skeleton header's `Image*.cpp` glob was replaced with real WinUI paths (`imagesource.cpp`, `imagebase.cpp`), which also unblocks future captures.

## Next Phase Readiness

- **03-13 (fonts):** `uno_imaging::ms_appx::resolve(&str)` returns a `PackagePath` (`as_str()`), ignores `#Family` fragments, and rejects traversal; the installed `AssetLoader` + `complete_load` request contract is shared.
- **03-22 (Image/ImageBrush):** `BitmapImage::class_vtable()` / `ImageSource::class_vtable()` / `BitmapSource::class_vtable()` are public for `activation.rs`; `image_frames()` returns `Option<Rc<ImageFrames>>`, `frame_at(image, elapsed_ns)` maps host time, `add_image_opened_handler`/`add_image_failed_handler` return `ImageHandlerToken` for forwarding, `install_asset_loader` + `install_image_decoder` + `set_display_scale` are the host setup; the headless loader can serve `tests/assets/package` and join only `PackagePath` values.
- **03-23 (Win32 host):** install an `AssetLoader` rooted at the executable/`--package-root`, post `complete_load` through the dispatcher, and set `set_display_scale` from the window scale.
- `cargo test --workspace --no-fail-fast`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask stub-gate`, `cargo xtask skia-gate`, `cargo xtask core-purity` and `cargo xtask port-status --check` all exit 0.

## Self-Check: PASSED

- All created/modified files exist on disk (`crates/uno-imaging/src/{ms_appx,asset_loader,image_source,bitmap_image,animated_frames}.rs`, `crates/uno-imaging/tests/{support/mod.rs,bitmap_image.rs,ms_appx.rs}`, `tests/assets/package/{README.md,Assets/uno-overalls.png,Assets/uno-overalls.scale-150.png,Assets/scale-200/logo.png}`, both `tracking/upstream-tests/.../Given_BitmapImage.cs.json`).
- Commits `bc045ba`, `f622748`, `41e9340`, `121ad73`, `5a37372`, `1fd99ab` are ancestors of HEAD (`git rev-list --count 1e1a755..HEAD` = 6).
- Test listings: `cargo test -p uno-imaging -- --list` lists `jpeg`, `webp`, `gif`, `invalid`, `too_large`, `decode_pixel_width`, `frame_at` tests plus 15 `rejects_*` and `scale_100/150/200` tests.
- Both BitmapImage tracker files contain no `"undecided"`; `cargo xtask port-status --check` exit 0.
- `git grep -nF -e 'std::fs' -e 'File::open' -e 'read_to' -- crates/uno-imaging/src` exit 1 (no match).

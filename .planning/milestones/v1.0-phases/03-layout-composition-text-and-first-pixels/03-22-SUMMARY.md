---
phase: 03-layout-composition-text-and-first-pixels
plan: 22
subsystem: imaging
tags: [image, image-brush, tile-brush, stretch, nine-grid, gif, webp, dpi-qualifiers, golden, d-02, d-18, layt-09, layt-08, t-03-48, t-03-49]

requires:
  - phase: 03
    provides: 03-10 BitmapImage pipeline (ms_appx resolver, AssetLoader, AnimatedFrames); 03-20 brush_paint owner links; 03-21 shapes and the Path fill path

provides:
  - uno_element::Image (TYPE_IMAGE 7): Source/Stretch/NineGrid, ImageOpened/ImageFailed, Uno's AdjustSize/MeasureSource layout, release on leaving the live tree, host-time frame timer for animated sources
  - uno_element::ImageBrush + abstract TileBrush (788/846): Fill/Center defaults, stretch + alignment placement, RelativeTransform, owner repaint when the source opens
  - brush_paint Paint::Image (ImagePaint) drawn through a matrix inside the shape clip (Border, Panel, shape fills)
  - HeadlessHost default package-root asset loader (tests/assets/package) + with_package_root, Skia decoder install, display scale
  - uno_imaging::request_path (safe path lookup for forbid(unsafe) hosts); DispatcherQueue::now_ns (core host time)
  - image-stretch layout oracle (4 scales) and images-basic Uno goldens (100%, 150%)

affects: [03-23 combined criterion-3 scene (images and ImageBrush available), phase 7 (layout clip, image surface release, EXIF orientation dispositions)]

actuals:
  tokens: 46000
  tasks: 3
  commits: 3
  plan_head_before: 4e3943c7f041850a41b2d1d7397fa1a48dc3ad4c
  plan_head_after: 77d3d2fda2720dcb8495ec3a19f6f6be9fbaf6b6

tech-stack:
  added: []
  patterns:
    - "Source events reach an element through a thread-local link id -> Weak table (extern \"C\" handler, release fn removes the link); the element only marks itself pending and invalidates measure; the next measure takes the data and raises the element's event (Uno TryProcessPendingSource)"
    - "Animated sources: a DispatcherQueueTimer re-armed to the next frame boundary; each tick reads DispatcherQueue::now_ns (the pump time), never a clock"
    - "Hosts complete asset loads on the next pump (thread-local completion queue + one posted drain), so images open asynchronously yet deterministically"
    - "Oracle scenes with async content implement IAsyncLayoutScene.StartAsync; capture scenes override ElementSceneBase.WhenContentReady"

key-files:
  created:
    - crates/uno-element/src/image.rs
    - crates/uno-element/src/image_brush.rs
    - crates/uno-element/tests/image.rs
    - crates/uno-host-headless/tests/goldens_images.rs
    - tools/oracles/layout-oracle/Scenes/ImageScenes.cs
    - tools/oracles/uno-capture/Scenes/ImagesScene.cs
    - tests/oracle/layout/image-stretch@{1.00,1.25,1.50,1.75}.json
    - tests/golden/images-basic-{100,150}.{png,json}
    - tests/assets/package/Assets/{colored-ellipse.jpg,square100.png,image with space in path.png,test_image_100_150.png,rect.png,when_alpha_blending.png}
    - tests/assets/package/Assets/Formats/{uno-overalls.jpg,uno-overalls.webp,uno-overalls.gif,animated.gif,animated.webp}
    - tracking/deviations/03-22-images.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/{Given_Image,Given_ImageSource,Given_Image_Release}.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_ImageBrush.cs.json
  modified:
    - crates/uno-element/src/brush_paint.rs
    - crates/uno-element/src/shapes/shape.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/live_tree.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/support/mod.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/tests/support/mod.rs
    - crates/uno-imaging/src/asset_loader.rs
    - crates/uno-imaging/src/image_source.rs
    - crates/uno-imaging/src/lib.rs
    - crates/uno-dispatch/src/dispatcher_queue.rs
    - crates/uno-host/src/lib.rs
    - tools/oracles/layout-oracle/{ILayoutScene.cs,Program.cs,LayoutOracle.csproj}
    - tools/oracles/uno-capture/{Scenes/ElementSceneBase.cs,UnoCapture.csproj}
    - tests/assets/package/README.md
    - tracking/upstream-tests (Given_Path, Given_BitmapImage: awaiting:03-22 sweep)

key-decisions:
  - "Image layout follows Uno (the oracle and golden reference): natural size = decoded pixel size, not WinUI's pixel size divided by the resource qualifier scale; the plan's 'divided by the rasterization scale' matches neither and was not used (D-02 record)"
  - "Images open asynchronously in the hosts: the headless and test loaders complete each request on the next pump, so the first layout measures 0x0 as the plan requires"
  - "NineGrid is drawn as WinUI's nine-slice; Uno's Skia Image does not implement it, so the golden excludes that image"
  - "ImageBrush ignores Brush.Transform and applies RelativeTransform in bounds-relative units, as Uno's CompositionSurfaceBrush does"
  - "Given_Image_Release is mostly Uno's decoded-pixel release machinery (#25114); the port keeps the source's frames and drops only the Image's reference on unload, so those tests are awaiting:phase7:image-surface-release, not ported"

requirements-completed: [LAYT-09]

coverage:
  - id: D1
    description: "An ms-appx PNG Image measures 0x0 before the asynchronous load completes, opens, re-measures to the Uno image-stretch oracle (None/Fill/Uniform/UniformToFill, fixed and auto slots, explicit Width/Height) at 100/125/150/175% and draws the asset's pixels"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#image_png_opens_and_matches_oracle, #stretch_modes_draw_at_the_arranged_size"
        status: pass
    human_judgment: false
  - id: D2
    description: "JPEG, WebP and GIF open and draw; a missing source raises ImageFailed and measures 0x0; the scale-150 asset is requested and drawn at 150%"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#jpeg_opens_and_draws, #webp_opens_and_draws, #gif_opens_and_draws, #image_failed_raises_and_measures_zero, #scale_150_asset_is_requested_and_drawn"
        status: pass
    human_judgment: false
  - id: D3
    description: "Animated GIF/WebP frames advance only with the host clock (DispatcherQueue::now_ns); no core clock read (D-18)"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#gif_advances_with_clock, #when_animated_web_p_changes_frames"
        status: pass
      - kind: other
        ref: "cargo xtask core-purity (exit 0)"
        status: pass
    human_judgment: false
  - id: D4
    description: "ImageBrush on Border/Rectangle/Path: Stretch and AlignmentX placement, owner repaint when the image opens, TileBrush defaults and base type; Image release on unload"
    requirement: LAYT-08
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#image_brush_on_border_aligns_left_and_repaints_on_open, #when_stretch, #when_path_geometry_figures_not_filled_image_brush, #when_tile_brush_defaults_preserved, #when_reparented_to_tile_brush, #release_on_unload_drops_the_image_frames"
        status: pass
    human_judgment: false
  - id: D5
    description: "images-basic golden matches Uno at 100% and 150% outside two documented exclusions; all 15 goldens pass; port-status --check passes with no awaiting:03-22 entries left"
    requirement: LAYT-09
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-headless --test goldens_images; cargo xtask image-diff --all (15 PASS, 0 FAIL)"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --test-log target/test.log (exit 0); grep -rn awaiting:03-22 tracking | wc -l == 0"
        status: pass
    human_judgment: false

duration: 35 min
completed: 2026-12-17
status: complete
---

# Phase [03] Plan [22]: Image, ImageBrush and the images golden Summary

**Image and ImageBrush now load `ms-appx` assets asynchronously through the host loader, lay out like Uno at four scales, animate GIF/WebP frames from host time, pick the scale-150 asset, and render the images-basic scene like Uno at 100% and 150%.**

## Performance

- **Duration:** ~35 min (2026-12-17T01:02Z to 01:36Z)
- **Tasks:** 3 (3 commits)
- **Files:** 51 changed (4296 insertions, 22 deletions), including LFS PNG fixtures and goldens

## Accomplishments

- **Image** (`image.rs`): Source, Stretch (default Uniform), NineGrid. The element subscribes to its BitmapImage. A source open marks it pending; the next measure takes the frames and raises `ImageOpened`. `ImageFailed` works the same way. Measure is Uno's `AdjustSize`, arrange is `MeasureSource`, and the image draws at the layout-rounded container size with linear sampling under a scale (Uno's `CompositionSurfaceBrush` path). Leaving the live tree drops the image's frames and stops its animation. A multi-frame source runs a `DispatcherQueueTimer` re-armed to the next frame boundary from `DispatcherQueue::now_ns`.
- **ImageBrush / TileBrush** (`image_brush.rs`): defaults Fill/Center, Uno's `GetArrangedImageRect` placement, RelativeTransform, `ImageOpened`/`ImageFailed` on the brush, and owner repaint through `notify_brush_changed`. `brush_paint` gains `Paint::Image`. Border, Panel and shape fills draw it inside their clip.
- **Hosts:** `HeadlessHost::new` installs the Skia decoder, the display scale and a package-root loader for `tests/assets/package`. `with_package_root` changes the root. The loader reads only canonical paths under the canonical root (T-03-48) and completes each load on the next pump. `uno_imaging::request_path` lets a `forbid(unsafe)` host read the requested path without the raw pointer.
- **Oracle:** the `image-stretch` scene was captured from Uno at 4 scales. The layout oracle gained `IAsyncLayoutScene` (start the decodes, lay out until every image opened) and copies the test package beside the executable.
- **Tests:** 29 in `tests/image.rs`. They cover the plan behaviours plus the translated suites: Given_ImageSource 5/5, Given_ImageBrush 3/8, Given_Image 9/41, and `Given_Path.When_PathGeometry_Figures_Not_Filled_ImageBrush`.
- **Golden:** `images-basic` (260x180) was captured from Uno at 1.0 and 1.5. It has the PNG scale-150 asset, JPEG Uniform, WebP UniformToFill, GIF Fill, a NineGrid image, a rounded Border with a Uniform/Left ImageBrush, a Rectangle with an UniformToFill ImageBrush, and a Uniform tall image. Outside the exclusions, 4 pixels differ at 100% and 8 at 150%, all inside the lossy WebP image.

## Task Commits

1. **Task 1 (tracer): Image element over the BitmapImage pipeline** - `fa026f3` (feat). Tracer gate: re-ran `cargo test -p uno-element --test image image_png`, 1 passed, then expanded.
2. **Task 2: stretch modes, GIF animation, DPI assets and ImageBrush** - `07b2191` (feat)
3. **Task 3: images golden at 100% and 150%** - `77d3d2f` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Test SlotPanel never walked its children**
- **Found during:** Task 1
- **Issue:** `live_tree::children_of` reads `for_each_child` from the object's own class only. The test-support `slot_panel` vtable did not set it, so its children never entered the live tree and a child invalidated after the first layout was never re-measured. Image re-measure on open exposed this.
- **Fix:** `slot_panel_for_each_child` in `crates/uno-element/tests/support/mod.rs`. All shape and layout tests still pass. The production lookup, which does not inherit `for_each_child`, is unchanged.
- **Commit:** `fa026f3`

**2. [Rule 1 - Bug] Source strings with spaces failed to parse**
- **Found during:** Task 2 (`When_Path_Contains_Space`)
- **Fix:** `ImageSource::try_create_uri_from_string` escapes spaces as `%20`, as .NET's `Uri` does. The ms-appx resolver decodes them again.
- **Commit:** `07b2191`

**3. [Rule 1 - Bug] TLS teardown panic when a source outlives the link table**
- **Fix:** `release_link` uses `try_with` (image and image brush).
- **Commit:** `fa026f3`

**4. [Rule 3 - Blocking] Host time and safe path access for the core and the headless host**
- `uno_host::Dispatcher::now_ns` / `DispatcherQueue::now_ns`: the frame timer needs the pump time, and timer ticks carry no time.
- `uno_imaging::request_path`: the headless host is `forbid(unsafe_code)` and cannot read the loader's raw path pointer. `PendingAsset::Bytes` now stores its path.
- **Commit:** `fa026f3`

**5. [Rule 3 - Blocking] Uno oracle and capture hosts could not resolve DPI-qualified images**
- `PlatformImageHelpers.GetScaledPath` asks `DisplayInformation` for `AppWindow.MainWindowId`, which neither window-less host registers. Both scenes register it through Uno's `CreateForWindowIdForTests` seam, which reports 100%. The test package's only qualified variant (scale-150) is picked at every scale either way, through the larger-scale fallback.
- The layout oracle never raises Loaded, and an Uno Image decodes only once loaded. `ImageStretchScene.StartAsync` calls `InitializeImageSource` the way `OnLoaded` does, then lays out until every image raised `ImageOpened`.
- **Commit:** `fa026f3`, `77d3d2f`

**6. [Rule 3 - Blocking] port-status capture header normalization (temporary, not committed)**
- I dropped the same pre-existing header lines as 03-19..03-21 for the capture run, then restored them with `git checkout --`. I also reverted the unrelated rewrites of `Given_ContentPresenter.cs.json` and the unit-test `Given_Grid.cs.json`.

### Plan notes

- **Natural size:** the plan's truth says "pixel size divided by the rasterization scale". Uno uses the pixel size. WinUI divides by the resolved resource's qualifier scale. The port follows Uno because the oracle and goldens are Uno's, and this is recorded under D-02 in `tracking/deviations/03-22-images.md`.
- **WinUI overrides:** 8 desired sizes (the MeasureCore available-size floor at 125%/175%, the same rule as 03-21) and 1 half-pixel offset assert the WinUI value.
- **Golden exclusions:** the NineGrid image (Uno's Skia Image ignores NineGrid), and the 5 DIP overflow strip of the UniformToFill WebP image. The layout clip is computed (`LayoutStorage.needs_clip`) but not yet applied to visuals anywhere; that work is tracked as `awaiting:phase7:layout-clip`.
- **TDD:** the plan type is `execute`, so the plan-level TDD gate is not active. Task 2's tests landed with the implementation, the same convention as 03-19..03-21.
- **GIF in the golden:** `uno-overalls.gif` has a single frame, so frame 0 is the whole image and no timer runs. That keeps `run_until_idle` idle.

### Tracker dispositions

- Ported: Given_ImageSource 5/5. Given_ImageBrush `When_Reparented_To_TileBrush`, `When_TileBrush_Defaults_Preserved` and `When_Stretch` (all 8 DataRows). Given_Image `When_Fixed_Height_And_Stretch_Uniform`, `When_Path_Contains_Space`, `When_Image_Source_Nullify`, `When_BitmapImage_Should_Have_Correct_Event_Sequence`, `When_ImageFailed`, `When_Alpha_Blending`, `When_StaticWebP_Loads`, `When_AnimatedWebP_Loads` and `When_AnimatedWebP_Changes_Frames`. Given_Path `When_PathGeometry_Figures_Not_Filled_ImageBrush`.
- `awaiting:phase7:image-surface-release`:
  - most of Given_Image_Release (Uno's decoded-pixel release machinery)
  - two Given_Image source re-open tests
  - `Given_BitmapImage.When_IgnoreImageCache_Then_Not_Added_To_Cache` (Uno's BitmapImage cache; re-dispositioned from `awaiting:03-22:image-element`)
- `awaiting:phase7:exif-orientation`: the four EXIF tests.
- `awaiting:phase6:xaml`: XAML-relative URI tests.
- `awaiting:phase6:ms-appdata`: the AppData test.
- `awaiting:phase10:package-assets`: transitive assets.
- `awaiting:phase4:binding`: TargetNullValue.
- `awaiting:phase7:panel-border-painting`: When_Parent_Has_BorderThickness.
- n/a with a reason:
  - SVG (outside LAYT-09)
  - http
  - Uno-only MonochromeColor
  - tests ignored upstream
  - Given_Image_Release GC-collection tests (they assert .NET garbage collection)
- No `awaiting:03-22` entries remain (`grep -rn awaiting:03-22 tracking` is empty).

## Issues Encountered

- `~/.cargo/bin` was missing from PATH in some shells, so I prefixed it.
- libSkiaSharp was copied from the main checkout's gitignored `.cache/nuget`, as in earlier plans.
- The goldens were captured with the local Uno checkout at the pin (`2644c82a6f`): `dotnet run --project tools/oracles/uno-capture -c Release -- --scene images-basic --scale {1,1.5}`. The oracle came from `tools/oracles/layout-oracle/run.ps1 -Scene image-stretch`.

## Deferred Issues

- `live_tree::children_of` and other `for_each_child` readers do not walk the base vtable chain. Every production panel sets the hook, but a subclass that omits it silently has no children. This is out of scope here and is noted for the owner.
- An Image whose source never opens keeps its link entries until the source is freed. This is bounded: one entry per handler.

## Known Stubs

None.

## Threat Flags

None. T-03-48: the headless loader joins only `request_path` values, which are `PackagePath` output from the 03-10 resolver and never contain `..`. It then canonicalizes the joined path and refuses any path outside the canonical root (`read_package_file`). T-03-49: frame durations come from `AnimatedFrames`, which applies the 100 ms zero-duration minimum (03-10), and the frame cap is 03-05's. The timer is re-armed once per frame boundary and stops when a finite loop count ends.

## Next Phase Readiness

- 03-23: Image and ImageBrush are available for the combined criterion-3 scene. The Win32 host must install an `AssetLoader` (completing on its pump), `install_image_decoder` and `set_display_scale`, as `HeadlessHost::new` now does.
- Gates:
  - `cargo test --workspace --no-fail-fast`: exit 0, 1014 tests passed.
  - `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
  - `cargo xtask port-status --check --test-log target/test.log`: exit 0.
  - `cargo xtask image-diff --all`: 15 PASS.
  - `core-purity`, `stub-gate` and `skia-gate`: exit 0.

## Self-Check: PASSED

- Created files exist on disk: `image.rs`, `image_brush.rs`, `tests/image.rs`, `goldens_images.rs`, `ImageScenes.cs`, `ImagesScene.cs`, the 4 oracle JSONs, the 4 golden files, the deviation record and the 4 new tracker JSONs.
- Commits `fa026f3`, `07b2191` and `77d3d2f` are ancestors of HEAD (`git rev-list --count 4e3943c..HEAD == 3`).
- Acceptance checks:
  - `ls tests/oracle/layout/image-stretch@*.json | wc -l == 4`.
  - The image test list includes `image_png_opens_and_matches_oracle`, the `stretch` tests, `jpeg`, `webp`, `gif_advances_with_clock`, `image_failed`, `scale_150_asset`, `image_brush` and `release`.
  - The four tracker files contain no `undecided`.
  - image-diff lists images-basic-100 and images-basic-150 as PASS.

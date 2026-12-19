---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 04
subsystem: controls
tags: [image, shapes, automation-peer, exif, imaging, skia, uno-element, uno-imaging]

requires:
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-01 on_create_automation_peer slot, FrameworkElementAutomationPeer, window_root_children
  - phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
    provides: 07-12 test queue (Given_Image rows tagged awaiting:07-04)
provides:
  - ImageAutomationPeer (class name "Image", control type Image) from Image's on_create_automation_peer
  - EXIF orientation applied to decoded JPEG frames in uno-imaging (natural size is the upright one)
  - BitmapImage::set_source (SetSource/SetSourceAsync over the stream's bytes)
  - Skia session draws in-process images (oriented / decode-size-scaled frames) instead of skipping them
  - WinUI evidence that shapes have no peer, recorded in shape.rs and asserted
affects: [07-23, 08-02]

actuals:
  tokens: 7100
  tasks: 3
  commits: 3
plan_head_before: 5539108288ea416a731e710dccb312a7002a69cc
plan_head_after: f4313def0ab76fec1b0d12bf3c0d5a1d76e7f7c4

tech-stack:
  added: []
  patterns:
    - "Control peer as a child module of the control file (src/image/image_automation_peer.rs), not registered for activation (owner-required constructor)"
    - "In-process gfx images (any `uno_gfx::Image` that is not a SkiaImage) are uploaded from their pixels at draw time"

key-files:
  created:
    - crates/uno-element/src/image/image_automation_peer.rs
    - crates/uno-imaging/src/exif_orientation.rs
    - tests/assets/package/Assets/my500x200.jpg
    - tests/assets/package/Assets/testimage_exif_rotated.jpg
    - tests/assets/package/Assets/testimage_exif_rotated_different_dimensions.jpg
  modified:
    - crates/uno-element/src/image.rs
    - crates/uno-element/src/shapes/shape.rs
    - crates/uno-element/tests/image.rs
    - crates/uno-element/tests/shapes.rs
    - crates/uno-imaging/src/bitmap_image.rs
    - crates/uno-imaging/src/lib.rs
    - crates/uno-gfx-skia/src/skia_drawing_session.rs
    - tests/assets/package/README.md
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Image.cs.json

key-decisions:
  - "ImageAutomationPeer installs only GetClassNameCore/GetAutomationControlTypeCore: WinUI's GetNameCore/GetFullDescriptionCore fall back to the source's title/description, which only CSvgImageSource provides (imagesource.h:157 returns null); with no SVG source the FE results stand"
  - "EXIF orientation is parsed in uno-imaging (bounds-checked APP1/TIFF walk, malformed = 1) and applied to the decoded frames before the decode-pixel scale, so PixelWidth/PixelHeight and the Image natural size are the upright ones"
  - "The Skia drawing session uploads non-SkiaImage images from their pixels instead of silently skipping them (root cause: oriented and DecodePixelWidth-scaled frames were invisible)"
  - "Shapes get no peer: WinUI's Shape_Partial.cpp has no OnCreateAutomationPeer and UIElement::OnCreateAutomationPeerImpl returns S_FALSE"
  - "Image and shapes have no Fluent template, so no template contract file is added (CTRL-04 checklist)"

patterns-established:
  - "Host-read streams enter the core as bytes (BitmapImage::set_source), as ms-appdata files do through read_file"

requirements-completed: [CTRL-01, CTRL-04, A11Y-01]

coverage:
  - id: D1
    description: "Image yields an ImageAutomationPeer (class Image, control type Image, Name from AutomationProperties) reached by the window-root peer walk"
    requirement: "A11Y-01"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#image_peer_is_reached_from_the_window_root"
        status: pass
    human_judgment: false
  - id: D2
    description: "EXIF orientation applied on decode; the four Given_Image exif rows ported and passing; T-07-05 truncated/malformed EXIF falls back to 1"
    requirement: "CTRL-01"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#when_exif_rotated_ms_appx"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#when_exif_rotated_ms_appx_unequal_dimensions"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#when_exif_rotated_ms_app_data"
        status: pass
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#when_exif_rotated_from_stream"
        status: pass
      - kind: unit
        ref: "crates/uno-imaging/src/exif_orientation.rs#truncated_or_malformed_exif_is_orientation_one"
        status: pass
    human_judgment: false
  - id: D3
    description: "Image inside a bordered Grid paints inside the border with each colour band in place (When_Parent_Has_BorderThickness)"
    requirement: "CTRL-01"
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/image.rs#when_parent_has_border_thickness"
        status: pass
    human_judgment: false
  - id: D4
    description: "Shapes create no peer, as in WinUI; Given_Ellipse/Given_Path/Given_Rectangle captured and fully ported"
    requirement: "CTRL-04"
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/shapes.rs#shapes_have_no_automation_peer"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check --closed-phase 07-04 (no 07-04 violation)"
        status: pass
    human_judgment: false

duration: 75 min
completed: 2026-12-19
status: complete
---

# Phase 7 Plan 04: Image and shapes peers, EXIF orientation Summary

**Image returns WinUI's ImageAutomationPeer through the peer walk, JPEG sources are EXIF-oriented on decode so the four exif rows and the bordered-Grid row pass, and shapes are confirmed (from WinUI source) to have no peer.**

## Performance

- **Duration:** about 75 min
- **Completed:** 2026-12-19
- **Tasks:** 3
- **Files modified:** 14 (3 of them binary test assets)

## Accomplishments
- `ImageAutomationPeer` (port of ImageAutomationPeer_Partial.cpp / Image_Partial.cpp) as a child module of `image.rs`, filled into Image's `on_create_automation_peer`.
- `exif_orientation.rs` in uno-imaging: Uno's `TryReadExifOrientation` and `ApplyExifOrientation`, with every read bounds-checked (T-07-05). `decode_frames` orients the frames before the DecodePixelWidth/Height scale.
- `BitmapImage::set_source(bytes)`: `SetSource`/`SetSourceAsync` with the stream read by the host.
- `skia_drawing_session.rs`: `draw_image`, `draw_image_tiled` and `draw_image_nine_slice` upload in-process images instead of returning early.
- Five Given_Image rows ported and flipped to `ported`: `When_Exif_Rotated_MsAppx`, `When_Exif_Rotated_MsAppx_Unequal_Dimensions`, `When_Exif_Rotated_MsAppData`, `When_Exif_Rotated_From_Stream`, `When_Parent_Has_BorderThickness`. The two image-surface-release rows stay `awaiting:07-23`.
- `shape.rs` header records the WinUI evidence for having no peer; `shapes_have_no_automation_peer` asserts it.

## Task Commits

1. **Task 1: Tracer, ImageAutomationPeer through the walk** - `660a622` (feat)
2. **Task 2: EXIF orientation and the Image panel-border row** - `18009b0` (feat)
3. **Task 3: Shapes peers and the shapes upstream test files** - `f4313de` (test)

## Verification

- `cargo test -p uno-element -p uno-gfx-skia -p uno-imaging -p uno-appmodel`: all 81 test binaries ok, 0 failures.
- `cargo test -p uno-element --test image`: 35 passed. `--test shapes`: 52 passed.
- Negative check: with orientation forced to 1, all four exif rows fail.
- `cargo clippy -p uno-imaging -p uno-element -p uno-gfx-skia --all-targets -- -D warnings`: clean.
- `cargo xtask stub-gate`, `cargo xtask core-purity`: exit 0.
- `cargo xtask port-status --check --closed-phase 07-04`: **exit 1**, but only because of 2 rows that were already failing before this plan: `Given_ItemsControl.cs.json` `Check_Creation_Count_ItemsSource_{Before,After}_Load` are `awaiting:07-07`, and 07-07 is complete. That is out of scope here and belongs to the 07-07 owner. No row owned by 07-04 is still open, and every ported row has an asserting Rust test.

## CTRL-04 checklist
- Peer: Image yes (ImageAutomationPeer). Shapes none, per WinUI (evidence in shape.rs).
- Template contract: not applicable. Image and shapes have no Fluent template, so no contract file was added.
- Ported tests: Given_Image rows owned by 07-04 are done. Given_Ellipse, Given_Path and Given_Rectangle were already captured, and every row is ported.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] The Skia session skipped every image that was not a `SkiaImage`**
- **Found during:** Task 2
- **Issue:** `draw_image`, `draw_image_tiled` and `draw_image_nine_slice` returned early for any `uno_gfx::Image` that was not a `SkiaImage`. Oriented frames drew nothing, and neither did the frames uno-imaging already produced for `DecodePixelWidth`/`DecodePixelHeight`, which were silently invisible before this plan.
- **Fix:** A `skia_image` helper uploads such images from `read_pixels()` at draw time. A `ponytail:` comment notes that this uploads on every draw.
- **Files modified:** `crates/uno-gfx-skia/src/skia_drawing_session.rs` (outside the plan's file list)
- **Commit:** `18009b0`

**2. [Rule 3 - Blocking] `When_Exif_Rotated_From_Stream` needs `SetSourceAsync`**
- **Found during:** Task 2
- **Issue:** BitmapImage had no stream source.
- **Fix:** Added `BitmapImage::set_source(&[u8])`, a port of Uno `BitmapSource.SetSourceCore` + `ForceLoad` that decodes and raises its event before returning. The core has no stream type, so the host passes the bytes.
- **Commit:** `18009b0`

**3. Panel-border row needed no behaviour fix**
- `When_Parent_Has_BorderThickness` passed as soon as it was ported. Grid border painting already exists in `panel.rs`, so the reason in the old disposition was out of date.

**4. Test adaptation**
- The exif rows top-left align the Image in a 200x200 window and sample within its `RenderSize`. Uno screenshots the element itself, so only the image's own pixels matter in both.

### Formatting
- The Task 2 commit includes a rustfmt-only reflow of `image_automation_peer.rs`, which was created in Task 1.

## Known Stubs
None.

## Threat Flags
None. The EXIF parser is the trust boundary the threat model already lists (T-07-05), and it is mitigated: every read is bounds-checked, the IFD offset and entry count are checked against the segment, malformed input gives 1, and a truncation test covers it.

## Self-Check: PASSED
- Files exist: `crates/uno-element/src/image/image_automation_peer.rs`, `crates/uno-imaging/src/exif_orientation.rs`, the 3 assets.
- Commits 660a622, 18009b0, f4313de are ancestors of HEAD.

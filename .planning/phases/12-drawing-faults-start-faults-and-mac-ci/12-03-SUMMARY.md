---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 03
subsystem: drawing-seam
tags: [skia, gradient, gif, animated-image, input-validation, limits]

requires: []
provides:
  - "GfxError::InvalidGradient: a gradient without colours, or with positions of another number than its colours, is an error before Skia is called (CO-77)"
  - "MAX_ANIMATION_PIXELS: 128 Mi pixels for all frames of an image together, tested in check_image_caps (CO-78)"
affects: [12-09]

actuals:
  tokens: 4500
  tasks: 2
  commits: 4
  plan_head_before: bc49c8e6e337a68d33eed45db32722a7aeff68d9
  plan_head_after: 8ba5a057c5c39adecc178e0ed6365224d5d379b1

tech-stack:
  added: []
  patterns: []

key-files:
  created:
    - tracking/deviations/12-03-animation-limit.md
  modified:
    - crates/uno-gfx/src/lib.rs
    - crates/uno-gfx/src/drawing_factory.rs
    - crates/uno-gfx/src/image_encoder_decoder.rs
    - crates/uno-gfx-skia/src/skia_drawing_factory.rs
    - crates/uno-gfx-skia/tests/draw_ops.rs
    - crates/uno-gfx-skia/tests/images.rs
    - crates/uno-imaging/tests/bitmap_image.rs

key-decisions:
  - "The limit for all frames is one constant and one comparison in check_image_caps; decoding one frame at a time would remove both"

patterns-established: []

requirements-completed: []

coverage:
  - id: D1
    description: "A gradient with a wrong number of positions, or without colours, gives an error for linear, radial, radial with a moved origin and radial with a zero radius"
    requirement: APP-16
    verification:
      - kind: unit
        ref: "cargo test -p uno-gfx-skia --test draw_ops gradient"
        status: pass
    human_judgment: false
  - id: D2
    description: "An animated image whose frames together have more than 128 Mi pixels gives an error from its header; 800 x 600 with 140 frames is accepted"
    requirement: APP-16
    verification:
      - kind: unit
        ref: "cargo test -p uno-gfx-skia --test images too_large"
        status: pass
      - kind: integration
        ref: "cargo test -p uno-imaging --test bitmap_image decode_pixel_width_too_large_for_all_frames_raises_image_failed"
        status: pass
    human_judgment: false

duration: 5min
completed: 2026-12-30
status: complete
---

# Phase 12 Plan 03: Gradients and animated images are checked first Summary

**A gradient whose positions do not match its colours is now an error before Skia sees a pointer, and an animated image is refused when its frames together have more than 128 Mi pixels (512 MB).**

## Performance

- **Duration:** about 5 min
- **Started:** 2026-12-30T00:17:24Z
- **Completed:** 2026-12-30T00:21:32Z (last code commit and checks)
- **Tasks:** 2 of 2
- **Files:** 1 created, 7 modified

## Accomplishments

- `check_gradient` is the first line of both gradient methods. No call into Skia comes before it, and a radial gradient with a zero radius, which paints the last colour only, follows the same rule.
- `check_image_caps` compares width x height x frames with `MAX_ANIMATION_PIXELS`. The decoder and the scaled copy use this function already and did not change.
- No frame is dropped: above the limit the whole image fails with `TooLarge`, which `BitmapImage` reports as `ImageFailed`.

## Task Commits

1. **Task 1, red:** `17f2b0ec` test(12-03): add tests for gradients with a wrong number of positions
2. **Task 1, green:** `bbb6d474` fix(12-03): reject a gradient whose positions do not match its colours (CO-77)
3. **Task 2, red:** `5414e364` test(12-03): add tests for the frames of an animated image together
4. **Task 2, green:** `8ba5a057` fix(12-03): limit the frames of an animated image together (CO-78)

The red commits also declare the new names (`InvalidGradient`, `MAX_ANIMATION_PIXELS`) without using them, so that the tests compile and fail on their assertion.

## Red and green

### Task 1

Red, `4 passed; 3 failed`. The four values are linear, radial, radial with a moved origin, and radial with a zero radius:

| Case | Result before the fix |
|---|---|
| two colours, one position | `[None, None, None, None]`: every call returned `Ok` |
| two colours, three positions | `[None, None, None, None]` |
| no colours | `[Some(NullHandle("sk_shader")), Some(NullHandle("sk_shader")), Some(NullHandle("sk_shader")), None]` |

The case with one position passes a part of a longer array, so for the linear and the two centred radial calls the red run read past the list but not past memory of the test. With a moved origin the factory copies the positions first, so there the red run did read past a heap buffer of one value, unnoticed: the fault of CO-77 itself. The two cases for lists that are right (equal numbers; no positions) were green before and after.

### Task 2

Red:

| Test | Result before the fix |
|---|---|
| `too_large_animation_is_rejected_by_the_sum_of_its_frames` | 1024 x 1024 with 129 frames: `Ok(())` |
| `too_large_animation_file_is_rejected_from_the_header` | a GIF of 129 frames: `Ok((1024, 1024, 129))` |
| `decode_pixel_width_too_large_for_all_frames_raises_image_failed` | `ImageOpened` was raised once; the test program took 16.15 s. The scaled frames come to about 512 MB by calculation; the memory was not measured |

The last one uses `animated.gif` (480 x 480). The test works out the smallest width over the limit from the number of frames in the file.

## Verify results

| Command | Result |
|---|---|
| `cargo test -p uno-gfx-skia --test draw_ops gradient` | exit 0, `7 passed; 0 failed` |
| `cargo test -p uno-gfx-skia --test images too_large` | exit 0, `3 passed; 0 failed` |
| `cargo test -p uno-gfx -p uno-gfx-skia -p uno-imaging --no-fail-fast` | exit 0: 3, 8, 13, 8, 2, 11, 5, 6, 16 and 25 passed, 0 failed |
| `cargo clippy -p uno-gfx -p uno-gfx-skia -p uno-imaging --all-targets -- -D warnings` | exit 0, no warning |
| `cargo test -p uno-element --test image --test brushes` | exit 0: 38 and 37 passed, 0 failed |
| Cargo.lock | unchanged |

`cargo xtask port-status` was not run: it needs the log of a full test run.

## Decisions Made

None beyond the plan. The owner's choice between this limit and decoding one frame at a time stays open for plan 12-09.

## Deviations from Plan

**1. One file outside the list:** `crates/uno-gfx/src/drawing_factory.rs`. The plan asks for the rule in the doc of the two trait methods, and the trait is in this file, not in `lib.rs`. Only comments changed. No other plan of this wave owns it.

**2. Two commits per task** (red, then green), because both tasks have `tdd="true"`. The red evidence is above and was judged by reading. `gsd_run check tdd-red-evidence` was not run: the formats that its reference lists do not include the output of `cargo test`.

STATE.md and ROADMAP.md are left to the orchestrator.

## Issues Encountered

None.

## Known Stubs

None.

## Open points for later plans

- APP-16 stays open: CO-87 (a visual inside itself) belongs to another plan.
- For the owner's decision in 12-09:
  - The limit is for one set of frames. With `DecodePixelWidth` or `DecodePixelHeight` the frames of the file and the scaled frames exist at the same time, so one image can need up to 1 GB for a moment. Uno scales in a second pass too, but frees each frame as it goes.
  - The limit is for one image, not for all images of an app. 512 MB can be too much for a phone or a browser tab, where a failed allocation ends the app.
- That 800 x 600 with 140 frames is accepted is proven on the header of a made file and on the function. No real file of that size was played.

## Next Phase Readiness

Nothing here blocks another plan of the wave.

## Self-Check: PASSED

The created files exist, the four commits are in the history of the branch, and Cargo.lock is unchanged.

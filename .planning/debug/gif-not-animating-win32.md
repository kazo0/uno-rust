---
status: diagnosed
trigger: "gif-not-animating-win32: GIF frames advance in the live Win32 window"
created: 2026-12-16
updated: 2026-12-16
audit_acknowledged:
  milestone: v1.0
  at: 2026-12-29
  status: diagnosed
---

## Current Focus

hypothesis: CONFIRMED - the hello scene's GIF (uno-overalls.gif) has exactly one frame, so there is nothing to animate; the animation pipeline is never engaged.
test: parsed the GIF block structure; read set_frames gating (frames.len() > 1)
expecting: n/a
next_action: return diagnosis (find_root_cause_only)
bug_class: Bohrbug (deterministic; data/test-expectation, not code)

## Symptoms

expected: `cargo run -p hello` (software context) shows uno-overalls.gif animating, including during drag/resize.
actual: GIF shows but stays on one frame.
errors: none
reproduction: UAT Test 2; `cargo run -p hello`
started: discovered during UAT

## Eliminated

- hypothesis: sk_codec decoder exposes only one frame for animated GIFs
  evidence: SkiaImageDecoder::decode iterates codec.frame_count() frames; animated.gif (33 frames) decodes to >1 frames (crates/uno-element/tests/image.rs gif_advances_with_clock asserts frames.len() > 1).
  timestamp: 2026-12-16
- hypothesis: frame timer never fires / host never pumps timers
  evidence: Win32 Core::pump runs on about_to_wait, ResumeTimeReached and the SetTimer thread timer; dispatcher take_due fires due timers; animation_tick sets frame_index and invalidate_render; continuous:true redraws every presented frame and commit re-records render_dirty elements. Not reachable here anyway because no timer is created for a 1-frame source.
  timestamp: 2026-12-16

## Evidence

- timestamp: 2026-12-16
  checked: apps/hello/src/scene.rs:187-191
  found: comment reads "PNG ..., JPEG, WebP (Uniform) and GIF (single frame) Images"; the GIF placed is ms-appx:///Assets/Formats/uno-overalls.gif
  implication: the scene author knew the GIF is a still image
- timestamp: 2026-12-16
  checked: GIF block parse of tests/assets/package/Assets/Formats/uno-overalls.gif vs animated.gif
  found: uno-overalls.gif = 1 image descriptor, no Graphics Control Extension, no NETSCAPE loop block; animated.gif = 33 frames + NETSCAPE loop
  implication: uno-overalls.gif cannot animate in any implementation
- timestamp: 2026-12-16
  checked: byte compare with Uno SamplesApp Assets/Formats/uno-overalls.gif @2644c82a6f
  found: identical
  implication: the same file is static in Uno too; the port matches Uno
- timestamp: 2026-12-16
  checked: crates/uno-element/src/image.rs set_frames (line ~330)
  found: animation only starts when frames.frames().len() > 1
  implication: for uno-overalls.gif no DispatcherQueueTimer is created, by design (matches Uno AnimatedImageFrameProvider only for multi-frame)
- timestamp: 2026-12-16
  checked: .planning/phases/03-.../03-22-SUMMARY.md:195
  found: "uno-overalls.gif has a single frame, so frame 0 is the whole image and no timer runs."
  implication: documented decision; UAT Test 2 expectation conflicts with the scene's content

## Resolution

root_cause: UAT Test 2 expects the hello scene's GIF to animate, but the scene places ms-appx:///Assets/Formats/uno-overalls.gif, which is a single-frame GIF (1 image descriptor, no loop extension; byte-identical to Uno's sample asset). Image::set_frames starts the frame timer only for >1 frames, so nothing animates. The animated fixture (animated.gif, 33 frames) exists in the package but is not in the hello scene. Not a runtime bug in the animation pipeline.
fix:
verification:
files_changed: []

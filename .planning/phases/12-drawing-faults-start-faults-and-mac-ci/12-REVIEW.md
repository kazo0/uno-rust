---
phase: 12-drawing-faults-start-faults-and-mac-ci
reviewed: 2026-12-30T01:10:00Z
depth: standard
files_reviewed: 41
files_reviewed_list:
  - .github/workflows/ci.yml
  - Cargo.toml
  - apps/catalog/Cargo.toml
  - apps/catalog/tests/surface_loss_win32.rs
  - apps/hello/src/main.rs
  - crates/uno-capi/src/composition_exports.rs
  - crates/uno-capi/src/host_contract.rs
  - crates/uno-capi/tests/composition.rs
  - crates/uno-capi/tests/host_contract.rs
  - crates/uno-composition/src/visual_collection.rs
  - crates/uno-composition/tests/commit.rs
  - crates/uno-composition/tests/damage.rs
  - crates/uno-composition/tests/visuals.rs
  - crates/uno-element/src/composition_target.rs
  - crates/uno-element/src/focus_rect.rs
  - crates/uno-element/src/lib.rs
  - crates/uno-element/tests/panels_composition.rs
  - crates/uno-element/tests/rendering.rs
  - crates/uno-gfx-skia/src/skia_drawing_factory.rs
  - crates/uno-gfx-skia/src/skia_gl_target.rs
  - crates/uno-gfx-skia/src/skia_handles.rs
  - crates/uno-gfx-skia/tests/draw_ops.rs
  - crates/uno-gfx-skia/tests/images.rs
  - crates/uno-gfx/src/drawing_factory.rs
  - crates/uno-gfx/src/image_encoder_decoder.rs
  - crates/uno-gfx/src/lib.rs
  - crates/uno-host-wasm/src/input.rs
  - crates/uno-host-wasm/src/lib.rs
  - crates/uno-host-win32/Cargo.toml
  - crates/uno-host-win32/README.md
  - crates/uno-host-win32/examples/scene.rs
  - crates/uno-host-win32/src/host.rs
  - crates/uno-host-win32/src/lib.rs
  - crates/uno-host-win32/src/render_thread.rs
  - crates/uno-host-win32/src/surfaces.rs
  - crates/uno-host-win32/tests/render_thread.rs
  - crates/uno-host/src/services.rs
  - crates/uno-imaging/tests/bitmap_image.rs
  - crates/uno-skia-sys/src/lib.rs
  - tools/fetch-skia.ps1
  - tools/xtask/src/image_diff.rs
findings:
  critical: 0
  warning: 5
  info: 2
  total: 7
  necessity: 0
status: issues_found
---

# Phase 12: Code Review Report

**Reviewed:** 2026-12-30T01:10:00Z
**Depth:** standard, with callers and the glutin 0.32.3 and softbuffer 0.4.8 sources where a change depends on them
**Files Reviewed:** 41 (`git diff ci/required-tests..efd11f04`; the three deviation records were read as context)
**Status:** issues_found

## Summary

No use after free and no BLOCKER was found. The faults left are in the Win32 host's walk over the surfaces: a new surface
can stay blank, a bounded run can go on without end, and a file error is taken for a lost surface. The picture comparison
also passes when a reference picture is gone.

Everything here was found by reading. Nothing was built or run, because a test run was using the checkout.

Traced without a finding:

- **Lifetime and threads.** A target is made and dropped on the render thread. `detach` runs only with no job in flight, because the event is sent after the job and `in_flight` is cleared first. `run_with_input` ends the thread before it lets go of the window, also after an error of the event loop. GL parts that were attached but never taken are dropped with the `RenderThread`, still before the window.
- **Spinning.** The walk ends in software, in a pause of 16 ms to 1 s, or at the end of the run.
- **C ABI sizes.** `HOST_SERVICES_PHASE6_SIZE` and `INPUT_EVENT_V1_SIZE` equal the structure sizes on 64-bit and wasm32 (no padding at the end), and the assertions guard an added field.
- **Skia library.** Every `sk_*` and `gr_*` function that uno-gfx-skia calls is in the checked list. The version is read only when both version functions exist.
- **Image limits.** The product stays at 2^36 or less, and the path for `DecodePixelWidth` applies the same check to the scaled size.
- **Moved visuals.** In the cases read (old parent before or after the new one, a swap, a parent and child that change places), a link that is still wanted comes back in the same pass.
- **CI.** The new `if:` conditions do not hide a failure: the job stays red when `Tests` fails.

## Warnings

### WR-01: A new surface stays blank when the frame callback says "nothing changed"

**File:** `crates/uno-host-win32/src/host.rs:535-543` (with 456-459 and 60-61)
**Issue:** `FrameCallback` may return `None` "when nothing changed". After a fault, `change_surface` attaches a new surface and only asks for a redraw. The snapshot of the failed job is gone.

State: `continuous: false`, and a callback that returns `None` for an unchanged tree. The GL target fails on its first job, or a later present fails. The host goes to the next surface and calls the callback, which returns `None`. `pending` is false, so `redraw` returns and nothing asks again. The new surface has never drawn, and the window stays blank until the app changes something by itself.

This is the failure the phase is meant to remove. No embedder in the repository triggers it today: all of them return a picture for each successful call. It is in the public contract, though, and phases 15 and 16 move this code to all hosts.

**Fix:** Keep the last snapshot until its frame is presented and submit it again on a new surface, or tell the callback that it must draw:

```rust
pub struct FrameInfo {
    // ...
    /// The surface is new and empty: return a picture even when nothing changed.
    pub surface_is_new: bool,
}
// in redraw():
let info = FrameInfo { /* ... */ surface_is_new: self.surface_frames == 0 };
```

Add a scenario to `surface_loss_win32` with `continuous: false` and a callback that returns `None` after its first picture.

### WR-02: A run with `max_frames` never ends when the frame callback always fails

**File:** `crates/uno-host-win32/src/host.rs:536-543`, `apps/hello/src/main.rs:166-171`
**Issue:** `next_step` says that a bounded run "must not hang", but that rule covers only surfaces. When the callback gives no picture, `redraw` calls `retry_later` for good, whether `max_frames` is set or not.

State: `hello --frames 3` with content whose layout does not settle. `ElementHost::frame` returns an error in each call. hello stores it in `failure` and returns `None`. `presented` stays 0, the host tries again about once a second, and the process never exits. hello reads `failure` only after `run_with_input` returns, so the error is never printed. The CI step `Win32 window capture of the combined scene` would run into the 120 minute limit of its job and show no reason. The run hung before this phase too, but the new pause is where it can be ended.

**Fix:** End a bounded run after a number of empty frames in a row, with an error:

```rust
if pending || self.config.continuous {
    if self.config.max_frames.is_some() && self.failures >= MAX_EMPTY_FRAMES {
        self.failed = Some("the app gave no picture".to_string());
        // redraw() has to report the end, as on_render_event does, so that the handler calls el.exit().
        return true;
    }
    self.retry_later();
}
```

### WR-03: A capture file that cannot be written is taken for a lost surface

**File:** `crates/uno-host-win32/src/render_thread.rs:315-318`, `crates/uno-host-win32/src/host.rs:421-434`
**Issue:** `run_job` returns an error of `std::fs::write` as the error of the job. The host now answers each failed job by replacing the surface.

- **The file is locked for a moment** (a picture viewer or a virus scanner) on the first frame of `catalog --gl --max-frames 60 --capture x.png`. The host prints `GL context unavailable (write x.png: ...)`, goes to software for good, and ends with exit code 0. The capture that should prove GL was drawn in software. Before this phase the run ended with the write error.
- **The path cannot be written** in `catalog --capture bad\x.png` without `--max-frames`. The write comes before `present`, so no frame is ever shown. The host makes the software surface again once a second, and the window stays blank.

**Fix:** Keep the file error apart from the errors of the target. Present the frame all the same, and report the capture as a fault of its own that ends a bounded run:

```rust
target.present()?;
// The picture was encoded before the present; only the write comes here.
if let Err(error) = write_captures(...) {
    return Ok(Outcome::PresentedWithoutCapture(error)); // no surface step in the host
}
```

### WR-04: After a failed job, `hello --capture-before` captures the frame after the colour change

**File:** `crates/uno-host-win32/src/host.rs:548-552`, `apps/hello/src/main.rs:152` and `213`
**Issue:** `capture_at` now counts presented frames, while hello changes the colour in call number N of its frame callback and asks for the capture of frame N-1. The two counts agree only when every job is presented.

State: `hello --gl --recolor-at 2 --capture-before before.png`, and `GlSurface::new` fails on the render thread. Call 1 becomes the failed job. Call 2 changes the colour and becomes presented frame 1, which is the frame that `capture_at` asks for. `before.png` shows the new colour, and the run ends with exit code 0. The old count (submitted frames) matched the calls. The surface that fails while its parts are made on the UI thread costs no job and does not show this.

**Fix:** Count the frame in hello as the host does. Either put `presented` into `FrameInfo` and compare `recolor_at` with `info.presented + 1`, or let `capture_at` count callback pictures again and keep the request until the job with that number is presented.

### WR-05: `image-diff --all` passes when a reference picture is missing

**File:** `tools/xtask/src/image_diff.rs:421-432`
**Issue:** The list of comparisons comes from the `*.png` files in `tests/golden`. A sidecar without its picture is not looked at.

Input: `tests/golden/catalog-buttons-light-ts100-100.png` is deleted or lost in a merge, and its `.json` stays. `--all` compares the other 83 pictures, prints `83 golden(s), 0 failed`, and ends with exit code 0. That page is no longer checked. `apps/catalog/tests/golden_sidecars.rs` does not notice either, because it counts the `.json` files. `--compare-dirs` in the same file already treats a missing side as a failure.

**Fix:** Take the union of the names of `*.png` and `*.json`, and print a FAIL line for a name without a picture:

```rust
.filter(|p| p.extension().is_some_and(|x| x == "png" || x == "json"))
.map(|p| p.with_extension("png"))
.collect::<BTreeSet<_>>();
// in the loop, before decode(reference):
if !reference.is_file() {
    print(format!("IMAGE-DIFF ref={} REFERENCE missing policy={} RESULT=FAIL", reference.display(), policy.name));
    failed += 1;
    continue;
}
```

## Info

### IN-01: The comparison of `s01-scene` does not test the current code

**File:** `tests/golden/s01-scene.json:3`, `tools/xtask/src/image_diff.rs:516-531`
**Issue:** The candidate of this reference is `spikes/s01-skia-capi/evidence/scene.png`, a file in the repository. No step renders it again, and the age check leaves out files outside `target/` on purpose. The line says PASS however the renderer draws, and it counts as one of the 84 passes.
**Fix:** Render the scene into `target/golden-candidates`, or print such lines as `not rendered in this run` and leave them out of the count.

### IN-02: `fetch-skia.ps1` keeps a library for the wrong processor

**File:** `tools/fetch-skia.ps1:44-45`, `tools/fetch-skia.ps1:24`
**Issue:** The x64 and the arm64 Linux library go to the same path, and an existing file is not replaced. The old script put the x64 file there on every Linux system. On an arm64 Linux checkout where it has run, or in one checkout used from both kinds of container, the new script keeps the x64 file and prints its path, and the load then fails. CI starts from an empty cache and is not affected.

The script also stops now on Windows on Arm (`Windows Arm64`), where it used to fetch the x64 library, which works there with an x64 toolchain.
**Fix:** Extract the file each time, or compare its length with that of the entry in the package. Add `Windows Arm64` to the x64 line if that setup is wanted.

---

_Reviewed: 2026-12-30T01:10:00Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

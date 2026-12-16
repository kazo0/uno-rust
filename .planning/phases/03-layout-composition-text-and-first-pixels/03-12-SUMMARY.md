---
phase: 03-layout-composition-text-and-first-pixels
plan: 12
subsystem: rendering
tags: [composition, border, headless-host, golden, image-diff, determinism, element-visual, d-07, d-13, d-14, app-04, rend-01, layt-02, t-03-27, t-03-28]

requires:
  - phase: 03
    provides: 03-07 lean composition objects, visuals, damage and Send FrameSnapshot; 03-08 composition API model and two-variant C ABI handles
  - phase: 03
    provides: 03-03 uno-gfx DrawingSession/CommandRecorder/RenderRecord and uno-gfx-skia backend
  - phase: 03
    provides: 03-06 update_layout loop and 03-09 Border/StackPanel/Canvas layout

provides:
  - ClassVTable::record slot and per-element render state (visual, render-dirty, rendered border thickness)
  - UIElement-owned ContainerVisual with layout sync; composition_target::frame(root, factory, now_ns) pipeline (layout -> sync -> record -> commit)
  - Border record hook painting background + rounded border ring like Uno's BorderVisual
  - uno-host-headless: HeadlessHost (fake clock, single-threaded pump/replay/PNG), golden::render_scene
  - ElementCompositionPreview::get_element_visual and uno_element_get_visual C export
  - border-basic Uno goldens at 100% and 150% (0 differing pixels), CI image-diff job switched to headless candidates

affects: [03-15 panels golden, 03-16 text golden, 03-19 transforms/clips, 03-20 brushes, 03-21 shapes, 03-22 images, 03-23 combined scene, milestone-two C# projection]

actuals:
  tokens: 27262
  tasks: 3
  commits: 3
  plan_head_before: a6c8f8c53768ba2e2c229b26c2f12fc8bd5f2483
  plan_head_after: fc517cecbf448f7cb962bd832aeef739e3dc1f0b

tech-stack:
  added: []
  patterns:
    - "ClassVTable::record = fn(&DependencyObject, &mut dyn DrawingSession): the frame pass re-records only render-dirty elements into their visual's content record"
    - "Per-element render state lives in a DependencyObject render_state slot (mirroring layout_state), so the element owns its visual (Uno's UIElement._visual) and releases it with the element"
    - "composition_target::frame(root, factory, now_ns): update_layout -> visual tree sync (children mirror live tree order) -> record dirty elements -> Compositor::commit; reads no clock (D-18)"
    - "HeadlessHost drives DispatcherQueue::pump(clock_ns) with a 16_666_667 ns fake clock and replays the Send snapshot on the pumping thread (D-07), clearing the raster target each frame"
    - "Border record mirrors BorderVisual: pre-paint clip to the outer rrect, background clipped to its own rrect (AA coverage squared), border ring via draw_rounded_rect_border, painted thickness captured at property-set scale"
    - "SkiaSoftwareTarget uses BGRA_8888 premul (SkiaSharp's Windows PlatformColorType) so premultiplied rounding matches Uno's golden PNGs"

key-files:
  created:
    - crates/uno-element/src/composition_target.rs
    - crates/uno-element/src/element_composition_preview.rs
    - crates/uno-host-headless/src/headless_host.rs
    - crates/uno-host-headless/src/golden.rs
    - crates/uno-host-headless/tests/goldens_border.rs
    - crates/uno-host-headless/tests/deterministic.rs
    - crates/uno-host-headless/tests/support/mod.rs
    - crates/uno-element/tests/visual_sync.rs
    - tools/oracles/uno-capture/Scenes/BorderScene.cs
    - tests/golden/border-basic-100.png
    - tests/golden/border-basic-100.json
    - tests/golden/border-basic-150.png
    - tests/golden/border-basic-150.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_BorderVisual.cs.json
  modified:
    - crates/uno-props/src/class_vtable.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/border.rs
    - crates/uno-element/src/content_root.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-gfx-skia/src/skia_software_target.rs
    - crates/uno-host-headless/Cargo.toml
    - crates/uno-host-headless/src/lib.rs
    - crates/uno-capi/src/composition_exports.rs
    - crates/uno-capi/tests/composition.rs
    - bindings/c/uno_generic.h
    - crates/uno-composition/tests/damage.rs
    - .github/workflows/ci.yml
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_{Compositor,ContainerVisual,ShapeVisual,VisualCollection,Visual_Damage}.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_{Border,Canvas_Measurement}.cs.json

key-decisions:
  - "Element visuals are owned by the element through a new DependencyObject render_state slot (like layout_state), so GetElementVisual returns the same visual across calls and the visual dies with the element; no address-keyed table or leak"
  - "Border's painted BorderThickness is the layout-rounded value captured when BorderThickness/UseLayoutRounding changed (Uno BorderHelper.UpdateBorderThickness), while layout rounds at measure/arrange time; this matches Uno's 150% golden where the painted border is 4 DIP and the laid-out inner rect uses 3.3333"
  - "Border's record reproduces BorderVisual's pre-painting outer-rrect clip and background self-clip (AA coverage squared) — required for 0-pixel diffs against Uno"
  - "SkiaSoftwareTarget draws on a BGRA_8888 premul surface (SkiaSharp's PlatformColorType on Windows) and converts on readback; RGBA_8888 surfaces differed by 1 premul unit at low alpha, amplified past tolerance by PNG un-premultiplication"
  - "run_until_idle defines idle as no posted work, no pending timers and clean layout, bounded by a 600-frame budget returning HostError::NotIdle (T-03-28)"
  - "Existing BorderVisual clip semantics for children (_childClipCausedByCornerRadius) are not applied yet; the golden scene's child is inset by its margin so the pixels are unaffected (tracked as awaiting:03-19:corner-radius-clipping)"

patterns-established:
  - "Golden scenes: C# scene in tools/oracles/uno-capture/Scenes, goldens via `dotnet run --project tools/oracles/uno-capture -c Release -- --scene <name> --scale <s>`, Rust builder in tests/support, candidate via uno_host_headless::render_scene"
  - "Headless rendering tests build a TestRoot, call composition_target::frame, replay into SkiaDrawingFactory::create_software_target and inspect pixels"

requirements-completed: [APP-04, REND-01, LAYT-02]

coverage:
  - id: D1
    description: "Border tree renders headlessly within tolerance of Uno's pixels at 100% and 150% (0 differing pixels); headless host drives a fake clock and writes deterministic PNGs"
    requirement: APP-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-host-headless --test goldens_border; cargo xtask image-diff --all (border-basic-100 and -150 PASS, 0 differing)"
        status: pass
      - kind: other
        ref: "git grep -n -e Instant -e SystemTime -- crates/uno-host-headless/src (exit 1); cargo xtask core-purity; cargo xtask skia-gate"
        status: pass
    human_judgment: false
  - id: D2
    description: "Frames are deterministic (byte-identical PNGs across fresh hosts), change-proportional (no-change records zero, background change records one, margin move re-records nothing and damages old+new bounds), and GetElementVisual works in Rust and C"
    requirement: REND-01
    verification:
      - kind: integration
        ref: "crates/uno-host-headless/tests/deterministic.rs#border_basic_renders_byte_identical_pngs_in_fresh_hosts; crates/uno-element/tests/visual_sync.rs (6 tests); crates/uno-capi/tests/composition.rs#element_get_visual_returns_the_elements_visual_and_rejects_non_elements"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0); cargo xtask capi-header-check; cargo xtask capi-harness"
        status: pass
    human_judgment: false
  - id: D3
    description: "Border paints Background, BorderBrush, BorderThickness and CornerRadius like Uno's border visual (rounded rect + ring, InnerBorderEdge default); CornerRadius anti-aliasing and null-border tests ported from Uno"
    requirement: LAYT-02
    verification:
      - kind: integration
        ref: "crates/uno-element/tests/visual_sync.rs#when_corner_radius_anti_aliasing, #when_non_empty_null_border; tests/golden/border-basic-{100,150}.png vs Uno capture"
        status: pass
      - kind: other
        ref: "tracking/upstream-tests Given_Border.cs.json, Given_Visual_Damage.cs.json, Given_BorderVisual.cs.json dispositioned; no awaiting:03-12 entries remain"
        status: pass
    human_judgment: false
  - id: D4
    description: "CI image-diff job fetches libSkiaSharp, renders headless golden candidates, runs cargo xtask image-diff --all, keeps ubuntu informational and uploads candidates"
    requirement: APP-04
    verification:
      - kind: other
        ref: ".github/workflows/ci.yml image-diff job; grep -c 's01-skia-capi/run.ps1' == 0; grep -c uno-host-headless == 1; cargo test -p uno-host-headless --tests -- golden; cargo xtask image-diff --all"
        status: pass
    human_judgment: false

duration: 85 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [12]: Element Visuals, Frame Pipeline and Headless Golden Rendering Summary

**Elements own composition visuals, `frame()` turns layout into a committed snapshot, Border paints like Uno's BorderVisual, and the headless host renders border-basic at 100% and 150% with zero differing pixels against the Uno goldens**

## Performance

- **Duration:** ~85 min
- **Completed:** 2026-12-16
- **Tasks:** 3 (3 task commits)
- **Files modified:** 36 files (2016 insertions, 60 deletions; plus binary goldens)

## Accomplishments

- `ClassVTable::record` (`RecordFn = fn(&DependencyObject, &mut dyn DrawingSession)`) and a per-element `render_state` slot in `DependencyObject` hold the element's `ContainerVisual`, render-dirty flag and Uno's captured border thickness. `UIElement::visual` creates/syncs the visual (arrange offset, render size, visibility, opacity); `UIElement::invalidate_render` marks it dirty.
- `composition_target::frame(root, factory, now_ns)` runs `update_layout`, synchronises visuals (children mirror the live tree order), re-records render-dirty elements through the `record` slot into their visual's content, and commits a `FrameSnapshot`. It reads no clock; `layout_is_clean` lets hosts decide when to stop.
- `Border`'s `record` hook ports `BorderVisual.RebuildPathsAndCornerClip`/`Paint`: inner/outer corner radii via `CornerRadius.GetRadii`, background rounded rect (InnerBorderEdge default, offset by border thickness), rounded border ring via `draw_rounded_rect_border`, plus BorderVisual's pre-paint outer-rrect clip and background self-clip so antialiased coverage matches Uno. Background/BorderBrush/BorderThickness/CornerRadius/BackgroundSizing changes invalidate render; size changes mark render-dirty during sync.
- `uno-host-headless`: `HeadlessHost::new/set_content/run_until_idle/pixels/write_png` drives `DispatcherQueue::pump` with a 16_666_667 ns fake clock, replays each snapshot on the pumping thread into a Skia raster target (cleared each frame), and writes PNGs; `golden::render_scene` writes `target/golden-candidates/<name>-<pct>.png`. `run_until_idle` is bounded by 600 frames (`HostError::NotIdle`, T-03-28).
- `ElementCompositionPreview::get_element_visual` and the `uno_element_get_visual` C export return the element's visual (new handle owning a strong ref; `UNO_ERR_TYPE_MISMATCH` for non-UIElement/composition handles).
- `border-basic` Uno goldens captured at 1.00 and 1.50 with `tools/oracles/uno-capture` (`BorderScene.cs`); the headless candidates match with 0 differing pixels (`image-diff --all`: 3 goldens, 0 failed). The `s01-scene` golden still passes.
- CI's image-diff job now runs `tools/fetch-skia.ps1`, `cargo test -p uno-host-headless --tests -- golden`, then `cargo xtask image-diff --all`, and uploads `target/golden-candidates/*.png`.
- Tracker: captured `Given_BorderVisual.cs.json`; swept every `awaiting:03-12:*` entry (41 tests) to `ported` or a reasoned later-plan/n-a disposition; ported `When_CornerRadius_AntiAliasing`, `When_Non_Empty_Null_Border` and the two `Given_Visual_Damage` move tests.

## Task Commits

1. **Task 1 (tracer): element visuals, frame pipeline and headless golden rendering** - `1ca17c7` (feat)
2. **Task 2: deterministic frames, selective re-record and GetElementVisual** - `03de00e` (feat)
3. **Task 3: CI renders headless golden candidates before image-diff** - `fc517ce` (ci)

**Plan metadata:** committed separately as `docs(03-12): complete ... plan`

## Files Created/Modified

- `crates/uno-props/src/class_vtable.rs` - `RecordFn`, `ClassVTable::record`, `find_record`
- `crates/uno-props/src/dependency_object.rs` - per-object `render_state` slot and accessors (drained on release)
- `crates/uno-element/src/ui_element.rs` - element visual ownership, layout sync, `invalidate_render`, render-dirty/thickness helpers
- `crates/uno-element/src/border.rs` - border record hook (radii, background, ring, clips) and render invalidation
- `crates/uno-element/src/composition_target.rs` - frame pipeline, visual tree sync, selective record, counters
- `crates/uno-element/src/content_root.rs` - root composition visual and recorded element/visual counters
- `crates/uno-element/src/element_composition_preview.rs` - `get_element_visual`
- `crates/uno-element/src/lib.rs` - module wiring and exports
- `crates/uno-gfx-skia/src/skia_software_target.rs` - BGRA_8888 premul raster surface (SkiaSharp PlatformColorType)
- `crates/uno-host-headless/src/{lib,headless_host,golden}.rs`, `tests/{goldens_border,deterministic,support/mod}.rs` - headless host, golden helper and tests
- `crates/uno-element/tests/visual_sync.rs` - selective re-record, damage, GetElementVisual and ported Border tests
- `crates/uno-composition/tests/damage.rs` - two ported Given_Visual_Damage tests
- `crates/uno-capi/src/composition_exports.rs`, `tests/composition.rs`, `bindings/c/uno_generic.h` - `uno_element_get_visual` and its test
- `tools/oracles/uno-capture/Scenes/BorderScene.cs`, `tests/golden/border-basic-{100,150}.{png,json}` - Uno golden scene and goldens
- `.github/workflows/ci.yml` - image-diff job switch
- `tracking/upstream-tests/...` - Given_BorderVisual inventory plus the `awaiting:03-12` sweep

## Decisions Made

- **Element owns its visual through `render_state`:** mirrors Uno's `UIElement._visual`; guarantees `GetElementVisual` returns one object per element and releases the visual with the element (verified by `live_objects` in the C ABI test after warming up the thread-local shared compositor).
- **Painted border thickness captured at property-set scale:** Uno's `BorderHelper.UpdateBorderThickness` layout-rounds at the scale in effect when `BorderThickness`/`UseLayoutRounding` changes. At 150% the border-basic scene was built before the window existed (scale 1.0), so Uno paints 4 DIP while layout uses 3.3333 DIP; the record hook reproduces this (verified by a probe scene setting thickness after load, which painted 3.3333 DIP).
- **BorderVisual clip semantics:** the pre-paint outer-rrect clip and the background's self-clip square the antialiased coverage; without them the goldens differed by 50-75 pixels. Reproduced in the record hook.
- **BGRA_8888 software target:** RGBA_8888 surfaces differed from Uno's golden by one premultiplied unit at low alpha, amplified to >T=4 by PNG un-premultiplication (17-25 pixels); BGRA_8888 (SkiaSharp's Windows `PlatformColorType`) yields 0 differing pixels at both scales.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added a per-object `render_state` slot to `DependencyObject`**
- **Found during:** Task 1 (visual ownership)
- **Issue:** Elements had no place to own a visual (class_data is used by Border/ContentControl, layout_state by LayoutStorage) and a thread-local address table would leak visuals or reuse stale entries; `get_element_visual` must return the same object across calls.
- **Fix:** Added `render_state: RefCell<Option<Box<dyn Any>>>` with `with_render_state`/`render_state`/`render_state_mut` accessors, drained in `Owner::drain_owned` (mirrors `layout_state`).
- **Files modified:** `crates/uno-props/src/dependency_object.rs`
- **Verification:** `cargo test -p uno-capi` `live_objects` baseline check; `cargo test --workspace` passes.
- **Committed in:** `1ca17c7` (Task 1)

**2. [Rule 2 - Missing Critical] Border record reproduces BorderVisual's clips and captured thickness**
- **Found during:** Task 1 (golden image-diff)
- **Issue:** A naive rounded-rect + ring record differed from Uno's golden by 75/24000 and 114/54000 pixels: Uno clips the background to its own rounded rect and the whole visual to the outer rounded rect (squaring AA coverage), and paints the thickness rounded when the property was set.
- **Fix:** Added the pre-paint outer clip, background self-clip, and cached rendered border thickness in the element render state; `border_property_changed` updates it on BorderThickness/UseLayoutRounding changes.
- **Files modified:** `crates/uno-element/src/border.rs`, `crates/uno-element/src/ui_element.rs`
- **Verification:** `cargo xtask image-diff --all` reports 0 differing pixels for border-basic-100 and border-basic-150.
- **Committed in:** `1ca17c7` (Task 1)

**3. [Rule 1 - Bug] Software target color type BGRA_8888**
- **Found during:** Task 1 (remaining 17-25 pixel diffs, all low-alpha premul rounding)
- **Issue:** `SkiaSoftwareTarget` used RGBA_8888 premul; SkiaSharp's Windows `PlatformColorType` is BGRA_8888, and the two raster pipelines round premultiplied RGB differently at low coverage, which un-premultiplication amplifies past the tolerance.
- **Fix:** Draw on a BGRA_8888 premul surface (readback still converts to RGBA8 for `pixels()`).
- **Files modified:** `crates/uno-gfx-skia/src/skia_software_target.rs`
- **Verification:** `cargo xtask image-diff --all` 0 differing pixels; `cargo xtask skia-gate` passes.
- **Committed in:** `1ca17c7` (Task 1)

**4. [Rule 3 - Blocking] ContentRoot gained the root composition visual and recorded counters**
- **Found during:** Task 1/2 (`frame` root visual; `recorded_element_count` on the content root per plan; "commits zero re-recorded visuals" behavior)
- **Issue:** `ContentRoot` (in `content_root.rs`, not in the plan's file list) had no field for the root composition visual or the test counters.
- **Fix:** Added `composition_root` (`ContainerVisual`, lazily created) and `recorded_element_count`/`recorded_visual_count` with accessors.
- **Files modified:** `crates/uno-element/src/content_root.rs`, `crates/uno-element/src/composition_target.rs`
- **Verification:** `visual_sync.rs` selective re-record tests.
- **Committed in:** `1ca17c7` (Task 1), `03de00e` (Task 2)

**5. [Rule 3 - Blocking] Swept a stale `awaiting:03-11` tracker entry so `port-status --check` passes**
- **Found during:** Task 2 (`cargo xtask port-status --check`)
- **Issue:** `Given_Compositor.cs.json` still had `When_Skia_Backend_Then_IsSoftwareRenderer_Populated: awaiting:03-11`, and `03-11-SUMMARY.md` exists (pre-existing from plan 03-07).
- **Fix:** Re-dispositioned it `n/a:uno-internal-software-renderer-flag` (`Compositor.IsSoftwareRenderer` is Uno-internal, not a WinUI public API).
- **Files modified:** `tracking/upstream-tests/.../Given_Compositor.cs.json`
- **Verification:** `cargo xtask port-status --check --test-log target/test.log` exits 0.
- **Committed in:** `03de00e` (Task 2)

**6. [Rule 3 - Blocking] Temporary normalization for tracker capture**
- **Found during:** Task 2 (`cargo xtask port-status --capture`)
- **Issue:** Pre-existing header path defects (`crates/uno-types/src/float_types.rs` trailing annotation) fail capture path validation (recorded by plans 03-04/03-07/03-08/03-09).
- **Fix:** Temporarily dropped the annotation, ran capture, restored the file with `git checkout --`; no diff committed. Recommend a follow-up fix.
- **Files modified:** none committed.
- **Verification:** capture exited 0 and wrote only `Given_BorderVisual.cs.json`.
- **Committed in:** n/a (no diff)

### Plan notes

- `activation.rs` needed no change: `ElementCompositionPreview` is a static class (not activatable), and Border was already registered in `VTABLES`.
- The `Border` `record` hook paints the border ring before children (composition's per-visual record precedes child visuals), whereas Uno paints background → children → border ring. The border-basic child is inset by its margin so pixels are identical; child clipping by corner radius (`_childClipCausedByCornerRadius`) is not yet applied (dispositioned `awaiting:03-19:corner-radius-clipping`).
- The C ABI test verifies `uno_element_get_visual`'s size equals a fresh element's render size (0x0) and that both handles share one visual object; the after-layout size equality is verified in `visual_sync.rs` (`get_element_visual_is_stable_and_tracks_render_size`) since the ABI has no layout entry point yet.

## TDD Gate Compliance

The plan type is `execute` (`workflow.tdd_mode` false), so the plan-level TDD gate is not active.

- **Task 2 (`tdd="true"`):** Tests were written against the new API and passed with the implementation in `03de00e`; no separate compiling RED commit was produced (the tests reference `ElementCompositionPreview`, the counters and the new export).

## Issues Encountered

- Golden generation required the local Uno checkout at `X:\src\uno` (2644c82a6f) and .NET SDK 11; `dotnet run --project tools/oracles/uno-capture -c Release -- --scene border-basic --scale {1,1.5}` wrote the goldens. CI never runs the capture.
- `libSkiaSharp` was not in the fresh worktree; copied the main checkout's gitignored `.cache/nuget` payload so tests could load Skia.
- SkiaSharp's `PlatformColorType` on Windows is BGRA; cross-OS golden parity stays informational on ubuntu CI (03-23 measures it).

## Edge-probe assumption recorded (APP-04)

- `run_until_idle` defines "idle" as no posted work, no pending timers and clean layout, bounded by a 600-frame budget returning `HostError::NotIdle`; animated content (GIF, plan 03-22) uses an explicit frame count instead. No upstream contract exists.

## Known Stubs

None.

## Threat Flags

None — T-03-27 (goldens come only from `uno-capture` with provenance sidecars; `image-diff-policy.toml` unchanged) and T-03-28 (`run_until_idle` bounded by a frame budget returning `HostError::NotIdle`) are mitigated. No new network, auth, file-access or schema surface.

## User Setup Required

None — `tools/fetch-skia.ps1` provides libSkiaSharp; the `border-basic` goldens are committed.

## Next Phase Readiness

- Every later golden-producing plan can add a `Scenes/<Name>Scene.cs` in `uno-capture`, a Rust builder in `tests/support`, and a `goldens_*.rs` test whose name contains `golden`; CI renders and diffs them automatically.
- `composition_target::frame` and `UIElement::visual` are ready for element content in later plans (TextBlock, shapes, images, transforms/clips via `Visual::set_clip`).
- Open follow-up (not this plan): child clipping by Border corner radius, border-ring-above-children ordering, and the pre-existing `port-status --capture` header path defects.
- All gates pass: `cargo test --workspace --no-fail-fast`, `cargo xtask image-diff --all` (3 goldens, 0 failed), `cargo xtask port-status --check`, `cargo xtask core-purity`, `cargo xtask skia-gate`, `cargo xtask stub-gate`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask capi-header-check`, `cargo xtask capi-harness`.

---

## Self-Check: PASSED

- All created files exist on disk (composition_target, element_composition_preview, headless host, golden helper, three test files, BorderScene.cs, four border-basic golden files, Given_BorderVisual inventory, SUMMARY).
- Commits `1ca17c7`, `03de00e`, `fc517ce` are ancestors of HEAD (`git rev-list --count a6c8f8c..HEAD == 3`).
- Verification: `cargo test --workspace --no-fail-fast`, `cargo xtask image-diff --all` (3 goldens, 0 failed), `cargo xtask port-status --check`, `cargo xtask core-purity`, `cargo xtask skia-gate`, `cargo xtask stub-gate`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo xtask capi-header-check`, `cargo xtask capi-harness` all exit 0.
- Acceptance: `deterministic --list` lists `border_basic_renders_byte_identical_pngs_in_fresh_hosts`; `visual_sync --list` lists `no_change`, `background_change`, `margin_change`, `get_element_visual`; `git grep -n -e Instant -e SystemTime -- crates/uno-host-headless/src` exits 1; CI `s01-skia-capi/run.ps1` count 0, `uno-host-headless` count 1.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-16*

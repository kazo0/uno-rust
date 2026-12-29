---
phase: 03-layout-composition-text-and-first-pixels
plan: 02
subsystem: oracle-tooling
tags: [layout-oracle, uno-capture, scene-registry, headless, committed-fonts, d-02, d-03, d-08, d-14, layt-01, rend-03]

requires:
  - phase: 01-spikes-baseline-and-tooling
    provides: SPIKE-01 committed font OpenSans and SCENE.md golden, image-diff harness (TOOL-06)
  - phase: 03
    provides: 03-01 crate graph and static gates (context only; this plan is C# tooling)

provides:
  - tools/oracles/layout-oracle (ILayoutScene reflection registry, --scene/--scale/--out/--repo, committed-font provider, sorted-key JSON writer with provenance)
  - tests/oracle/layout/README.md and smoke-border-margin@{1.00,1.25,1.50,1.75}.json
  - tools/oracles/uno-capture scene registry (ICaptureScene/CaptureContext, --scene/--scale, S01Scene default)
  - tools/oracles/uno-capture/Scenes/ElementSceneBase.cs for element-tree golden scenes at device pixels

affects: [03-04, 03-09, 03-12, 03-14, 03-16, all golden layout and image plans]

actuals:
  tokens: 22075
  tasks: 2
  commits: 2
  plan_head_before: 22ae9cbb8b18dd7818cf9cadf20cc01c38d220b8
  plan_head_after: 6564684ba38eb126b2bb0727bd6b2c4e68352c6e

tech-stack:
  added: []
  patterns:
    - "Oracle scenes are discovered by reflection from Scenes/*.cs; adding a scene is adding one C# file"
    - "Layout oracle records every named FrameworkElement in tree order with DesiredSize, LayoutSlot, RenderSize, ActualOffset and provenance"
    - "Both oracles resolve fonts only from committed files and record sha256 per output (D-08)"
    - "Expected numbers come from Uno at the pin; regeneration is byte-stable and never hand-edited (D-02, T-03-03)"

key-files:
  created:
    - tools/oracles/layout-oracle/LayoutOracle.csproj
    - tools/oracles/layout-oracle/Program.cs
    - tools/oracles/layout-oracle/ILayoutScene.cs
    - tools/oracles/layout-oracle/Scenes/SmokeScenes.cs
    - tools/oracles/layout-oracle/run.ps1
    - tests/oracle/layout/README.md
    - tests/oracle/layout/smoke-border-margin@1.00.json
    - tests/oracle/layout/smoke-border-margin@1.25.json
    - tests/oracle/layout/smoke-border-margin@1.50.json
    - tests/oracle/layout/smoke-border-margin@1.75.json
    - tools/oracles/uno-capture/ICaptureScene.cs
    - tools/oracles/uno-capture/CommittedFontProvider.cs
    - tools/oracles/uno-capture/Scenes/S01Scene.cs
    - tools/oracles/uno-capture/Scenes/ElementSceneBase.cs
  modified:
    - tools/oracles/uno-capture/Program.cs

key-decisions:
  - "Layout oracle drives the CoreWindow ContentRoot/VisualTree/RootScale directly (reflection) instead of creating a Window, because the pinned Uno headless Window ctor raises XamlRoot.Changed before XamlRootMap registration"
  - "The JSON window field is the logical size; the headless raw pixel size is logical * scale so only layout rounding differs across the four files"
  - "ElementSceneBase pre-seeds DisplayInformation for the next WindowId with a headless extension carrying raw size/scale, then uses the real headless Window and RenderTargetBitmap at device pixels"
  - "Both oracles use a committed-only font provider (OpenSans + SPIKE-05 Noto set), never system fonts"
  - "The smoke scene root Border has fractional BorderThickness (3.3,1.7,0,0) so the child LayoutSlot x is layout-rounded differently per scale"

patterns-established:
  - "Uno oracle scene contract: ILayoutScene (layout JSON) and ICaptureScene (golden PNG) discovered by reflection"
  - "Byte-stable oracle regeneration verified by re-running and git diff --exit-code"

requirements-completed: [LAYT-01, REND-03]

coverage:
  - id: D1
    description: "Uno headless layout oracle with reflection scene registry, four-scale run script, sorted-key JSON with provenance, and README schema"
    requirement: LAYT-01
    verification:
      - kind: other
        ref: "pwsh -NoProfile -File tools/oracles/layout-oracle/run.ps1 -Scene smoke-border-margin && git diff --exit-code -- tests/oracle/layout"
        status: pass
      - kind: other
        ref: "dotnet run --project tools/oracles/layout-oracle -c Release -- --scene nope (exit 3, lists smoke-border-margin)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Four committed smoke-border-margin JSON files at 1.00/1.25/1.50/1.75 with scale, child node, and scale-visible layout rounding"
    requirement: LAYT-01
    verification:
      - kind: other
        ref: "ls tests/oracle/layout/smoke-border-margin@*.json | wc -l == 4; child layout_slot x = 3, 3.2, 3.333, 3.429"
        status: pass
    human_judgment: false
  - id: D3
    description: "uno-capture scene registry (--scene/--scale, reflection discovery, S01Scene default) with s01-scene output unchanged"
    requirement: REND-03
    verification:
      - kind: other
        ref: "dotnet run --project tools/oracles/uno-capture -c Release -- --repo . ; output byte-identical to pre-refactor run (cpu provenance differs only because of this machine); cargo xtask image-diff --all PASS"
        status: pass
      - kind: other
        ref: "dotnet run --project tools/oracles/uno-capture -c Release -- --scene nope (exit 3, lists s01-scene)"
        status: pass
    human_judgment: false
  - id: D4
    description: "ElementSceneBase renders a UIElement tree as window content and writes <Name>-<round(scale*100)>.png plus provenance sidecar"
    requirement: REND-03
    verification:
      - kind: other
        ref: "throwaway ElementSceneBase scene at scale 1.5 captured 300x150 PNG with expected pixels and sidecar (candidate target/golden-candidates/tmp-verify-150.png); removed after verification"
        status: pass
    human_judgment: false

duration: 15 min
completed: 2026-12-16
status: complete
---

# Phase [03] Plan [02]: Uno Layout Oracle and uno-capture Scene Registry Summary

**A reflection-discovered Uno layout oracle that emits byte-stable four-scale expected layout JSON, plus an uno-capture scene registry with an ElementSceneBase for device-pixel golden element scenes**

## Performance

- **Duration:** 15 min
- **Started:** 2026-12-16T20:00:00Z (approximate; first task commit 20:09:20Z)
- **Completed:** 2026-12-16T20:14:31Z
- **Tasks:** 2
- **Files modified:** 15 files (1813 insertions, 495 deletions)

## Accomplishments

- `tools/oracles/layout-oracle` lays out a scene in Uno's headless host at `--scale`, walks the visual tree and writes `tests/oracle/layout/<scene>@<scale>.json` with sorted keys, round-trip doubles, `uno_sha`, logical window size, committed fonts with sha256, and per-named-element `desired`/`layout_slot`/`render_size`/`actual_offset`. Scenes are found by reflection from `Scenes/*.cs`; unknown scenes exit 3 listing known names.
- `smoke-border-margin` is committed at 1.00/1.25/1.50/1.75; the child's layout slot x differs per scale (3, 3.2, 3.333, 3.429) and re-running leaves the files byte-identical.
- `tools/oracles/uno-capture` is now a scene registry: `ICaptureScene`/`CaptureContext`, `--scene` (default `s01-scene`), `--scale`, reflection discovery. `S01Scene` carries the existing SCENE.md capture with output identical to the pre-refactor run.
- `ElementSceneBase` renders a UIElement tree as window content on the headless host and writes `tests/golden/<Name>-<round(scale*100)>.png` plus a sidecar whose candidate is `target/golden-candidates/<stem>.png`. Verified with a throwaway scene at scale 1.5 (300x150 PNG, correct pixels), then removed.
- Both oracles resolve fonts only from committed files (OpenSans + SPIKE-05 Noto set) and record their sha256.

## Task Commits

1. **Task 1: Layout oracle with a four-scale smoke scene (tracer)** - `6624117` (test)
2. **Task 2: uno-capture scene registry with element-tree scenes** - `6564684` (test)

**Plan metadata:** committed separately as `docs(03-02): complete ... plan`

## Files Created/Modified

- `tools/oracles/layout-oracle/LayoutOracle.csproj` - oracle project against the local Uno checkout
- `tools/oracles/layout-oracle/ILayoutScene.cs` - scene contract (Name, Source, WindowSize, Build)
- `tools/oracles/layout-oracle/Program.cs` - CLI, reflection registry, headless layout, JSON writer, committed font provider
- `tools/oracles/layout-oracle/Scenes/SmokeScenes.cs` - `smoke-border-margin`
- `tools/oracles/layout-oracle/run.ps1` - runs the four scales into `tests/oracle/layout`
- `tests/oracle/layout/README.md` - schema, regeneration command, no-hand-edit rule
- `tests/oracle/layout/smoke-border-margin@*.json` - four committed expected-layout files
- `tools/oracles/uno-capture/ICaptureScene.cs` - scene contract and `CaptureContext`
- `tools/oracles/uno-capture/CommittedFontProvider.cs` - committed-only font resolution
- `tools/oracles/uno-capture/Scenes/S01Scene.cs` - the existing SCENE.md scene, unchanged output
- `tools/oracles/uno-capture/Scenes/ElementSceneBase.cs` - element-tree capture base
- `tools/oracles/uno-capture/Program.cs` - `--scene`/`--scale` registry runner

## Decisions Made

- The layout oracle drives the CoreWindow ContentRoot/VisualTree/RootScale directly (via reflection) rather than creating a `Window`; see Deviations.
- The layout JSON `window` is the logical size; the headless raw pixel size is `logical * scale`, keeping the only per-scale difference to layout rounding (D-03).
- `ElementSceneBase` uses `RenderTargetBitmap` at device pixels and waits for layout, one dispatcher idle and one rendered frame (2 s timeout fallback).
- The smoke scene's root Border carries a fractional `BorderThickness` so the child's `LayoutSlot` x is scale-rounded and visible in the data.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Headless `Window` creation throws at the pinned Uno commit**
- **Found during:** Task 1 and Task 2
- **Issue:** `HeadlessWindowWrapper` publishes its geometry before `XamlRootMap.Register`, so the first `XamlRoot.Changed` resolves `DisplayInformation` through `XamlRootMap` and throws "The XamlRoot is not associated with a HeadlessWindowWrapper instance."
- **Fix:** Layout oracle drives the CoreWindow ContentRoot/VisualTree/RootScale directly (no Window). ElementSceneBase pre-seeds `DisplayInformation` for the next `WindowId` via the internal test seam with an uninitialized `HeadlessWindowWrapper` extension carrying raw size/scale, then uses the real headless Window and `RenderTargetBitmap`. No change to the Uno checkout.
- **Files modified:** `tools/oracles/layout-oracle/Program.cs`, `tools/oracles/uno-capture/Scenes/ElementSceneBase.cs`
- **Verification:** Layout oracle produced all four JSON files; throwaway element scene captured a 300x150 PNG with expected pixels.
- **Committed in:** `6624117`, `6564684`

**2. [Rule 1 - Bug] Smoke scene needed a scale-visible child `layout_slot` x**
- **Found during:** Task 1 (acceptance criteria check)
- **Issue:** `LayoutInformation.GetLayoutSlot` returns the parent-given slot (the full inner rect); with a zero-thickness root Border the child's `layout_slot` is `[0,0,200,100]` at every scale, so the acceptance criterion "child layout_slot x differs between at least two files" could not hold.
- **Fix:** Gave the root Border `BorderThickness = (3.3, 1.7, 0, 0)`, which is layout-rounded per scale and flows into the child's slot.
- **Files modified:** `tools/oracles/layout-oracle/Scenes/SmokeScenes.cs`, four smoke JSONs
- **Verification:** Child `layout_slot` x = 3, 3.2, 3.333, 3.429 across the four files.
- **Committed in:** `6624117`

**3. [Rule 2 - Missing Critical] Committed-only fonts in uno-capture**
- **Found during:** Task 2
- **Issue:** The plan's file list had no font-provider file, but D-08 and truth #5 require every oracle run to load fonts only from committed files and record them per output.
- **Fix:** Added `CommittedFontProvider.cs` (same committed-only resolution as the layout oracle) and used it for the host and element-scene sidecars.
- **Files modified:** `tools/oracles/uno-capture/CommittedFontProvider.cs`, `tools/oracles/uno-capture/Program.cs`, `tools/oracles/uno-capture/Scenes/ElementSceneBase.cs`
- **Verification:** Element-scene sidecar lists all seven committed fonts with sha256; S01 output unchanged.
- **Committed in:** `6564684`

**4. [Rule 3 - Blocking] `ICaptureScene.Capture` returns `Task` instead of `void`**
- **Found during:** Task 2
- **Issue:** ElementSceneBase must await layout, a rendered frame and `RenderTargetBitmap` on the dispatcher thread; a synchronous `void` signature would force blocking the UI thread.
- **Fix:** `Task Capture(CaptureContext ctx)`; `CaptureApp.OnLaunched` awaits it before `Exit()`.
- **Files modified:** `tools/oracles/uno-capture/ICaptureScene.cs`, `Program.cs`, `Scenes/S01Scene.cs`, `Scenes/ElementSceneBase.cs`
- **Verification:** Default S01 run and throwaway element scene both complete and exit 0.
- **Committed in:** `6564684`

---

**Total deviations:** 4 auto-fixed (2 blocking, 1 bug, 1 missing critical)
**Impact on plan:** All were required to make the oracles work at the pinned Uno commit and to satisfy D-08; no scope creep.

## Issues Encountered

- Task 2's literal verify `git diff --exit-code -- tests/golden` reports only the machine-specific `cpu` provenance line: the committed `s01-scene.json` was generated on an Intel machine, this machine reports `AMD64 ... AuthenticAMD`. The refactored `S01Scene` output was compared byte-for-byte against the pre-refactor run on this machine and is identical; the committed sidecar was restored so `tests/golden` is clean. `cargo xtask image-diff --all` passes (`differing=0/1032192 RESULT=PASS`).

## Known Stubs

None.

## User Setup Required

None - oracles build against the local Uno checkout at `X:\src\uno` (pin `2644c82a6f`); CI never runs them.

## Next Phase Readiness

- `tests/oracle/layout/README.md` documents the JSON contract for plans 03-04, 03-09, 03-14 and 03-16; new scenes go in `tools/oracles/layout-oracle/Scenes/` and are regenerated with `run.ps1 -Scene <name>`.
- `tools/oracles/uno-capture` can add golden scenes by deriving from `ElementSceneBase` in a new file under `Scenes/`; no element scene is committed yet (candidates start in plan 03-12).
- Note for later golden scenes: the pinned Uno headless Window needs the DisplayInformation pre-seed already implemented in `ElementSceneBase.PrepareHeadlessWindow`.

## Self-Check: PASSED

- All 15 created/modified files exist on disk (verified with `[ -f ]`).
- Task commits `6624117` and `6564684` are ancestors of HEAD.
- Task 1 verify passed (`run.ps1` + `git diff --exit-code -- tests/oracle/layout`).
- Task 2 verify: default capture exit 0, output identical to pre-refactor baseline on this machine, `cargo xtask image-diff --all` PASS; only the machine-specific `cpu` sidecar line differs from the committed file (documented above).

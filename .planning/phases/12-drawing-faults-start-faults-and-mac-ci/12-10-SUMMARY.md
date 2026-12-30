---
phase: 12-drawing-faults-start-faults-and-mac-ci
plan: 10
status: complete
subsystem: drawing
tags: [skia, software-target, macos, text, tests]
requires:
  - phase: 12
    provides: "12-MAC-FINDINGS.md (the two causes) and the CI jobs on macos-26 and ubuntu-26.04-arm (plan 12-08)"
provides:
  - "a software target in the native colour order of Skia on every system except the browser"
  - "a test that forces both orders and checks every readout and the PNG"
  - "an underline test against the text advance, exact at both ends"
affects: [12-09, macOS host, Android host, iOS host]
actuals:
  tokens: 2800
  tasks: 2
  commits: 2
  plan_head_before: 8f440524c86f071958c7c780d209bd5959a8281f
  plan_head_after: 0aa743f9a73a8869fa7078d244b46d5c1c4cbf4e
tech-stack:
  added: []
  patterns:
    - "`cfg!` in place of `#[cfg]` when one system does not call a Skia function: the entry in skia_functions! stays in use everywhere and gives no warning"
key-files:
  created: []
  modified:
    - crates/uno-gfx-skia/src/skia_software_target.rs
    - crates/uno-gfx-skia/src/skia_handles.rs
    - crates/uno-host-headless/tests/text_input.rs
    - .planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-10-PLAN.md
key-decisions:
  - "The browser keeps BGRA for now. This is not approved: it waits for the owner"
  - "The start of the underline is 18.8125 and not 18.816, because the text engine rounds each letter to 512 units"
requirements-completed: []
duration: about 20 min (second executor only)
completed: 2026-12-29
---

# Phase 12 Plan 10: The two tests that fail on macOS Summary

**The software target now draws in Skia's native colour order on every system except the browser, and the underline test compares with the text advance. All Windows and browser pictures are unchanged. macOS itself is not proven yet: only CI can do that.**

Two executors worked on this plan. The first wrote and tested both tasks and stopped at the browser result. The second committed task 2, made the variant of task 1 and ran all verify commands on it.

## Open decision: the colour order in the browser (waits for the owner)

The plan wanted the native order everywhere. In the browser that is RGBA, and there the pictures then fail the checks. The code now keeps BGRA in the browser, as before this plan. **The owner has not decided this.**

| Choice | What it means |
| --- | --- |
| BGRA in the browser (in the code now) | No picture changes. The browser is an exception: it blends with Skia's other code, unlike the other systems and unlike Uno, which uses the native order (`SKImageInfo.PlatformColorType`). |
| RGBA in the browser | The same rule for all systems. The browser references and the measured differences from Windows must be made again, and only the owner may approve that (D-04). In the code it is one condition in `SkiaSoftwareTarget::new`. |

## Commits

| Commit | What |
| --- | --- |
| `7f96ccb4` | Task 2: the underline test, and the corrected number in the plan |
| `0aa743f9` | Task 1: the native colour order, except in the browser |

## Task 1: the software target

### Tried first: the native order everywhere

These numbers are from the first executor. This version was not committed.

- Windows: all pictures identical byte by byte, size 6,944,256 before and after, tests passed.
- Browser, software pages against the browser references: **3 of 65 pages exceed the policy**. At most 73 pixels may differ by more than 4 units.

  | Page | Pixels more than 4 units off |
  | --- | --- |
  | `catalog-buttons-light-ts150-100` | 208 |
  | `catalog-buttons-light-ts100-pointerover-100` | 155 |
  | `catalog-buttons-light-ts100-100` | 152 |

- Browser, software pages against Windows: **32 of 65 pages fail** the bounded check. The worst has 44 pixels outside the measured area (`catalog-buttons-dark-ts200-100`).
- The run of `pairs` stopped at `pairs.control.windows_residual_growth_rejected` with "NON_TEXT_DIFF 4 px outside the measured residual (first at 50,178)". With the old code all 65 pages passed both checks.

### The variant that is committed

- `new` takes the order from `sk_colortype_get_default_8888`, and BGRA on Emscripten. A comment gives the reason.
- The function is in `skia_functions!`. The desktop checks it at load. The call is compiled for the browser too, so the list is right there and gives no warning.
- The readouts, the PNG encoder and the image code did not change.

**Red sign on Windows,** with a constructor that ignores its argument:

```
assertion `left == right` failed: colour type of the surface
  left: 6
 right: 4
```

6 is BGRA and 4 is RGBA.

## Task 2: the underline test

The first column with ink must be the start of the run rounded down. The last column must be its end rounded up, minus one. There is no tolerance.

**The number in the plan was wrong.** The plan asked for a start of 18.816. That is the unrounded value of the outlines. The text engine rounds each letter to 512 units, as Uno does: 287 + 315 = 602, times 16 / 512 = 18.8125. The plan is corrected.

**The two trials** were done by the first executor, not repeated and not committed. Both failed on the first column, as they should:

| Left edge moved by one pixel | Values compared | Message |
| --- | --- | --- |
| to the left | left 17, right 18 | the run is 18.812 to 36.344, the underline has ink in columns 17 to 36 |
| to the right | left 19, right 18 | the run is 18.812 to 36.344, the underline has ink in columns 19 to 36 |

## Results of the verify commands

All were run by the second executor on the committed code.

| Command | Result |
| --- | --- |
| Tests of `uno-gfx-skia` and `uno-skia-sys`; `shapes`, `image`, `brushes` of `uno-element` | pass; `ellipse_stroke_edge_does_not_bleed_fill` is unchanged and passes |
| Golden commands and the window capture, compared with a set made on `8f440524` | pass; 85 pictures, all identical byte by byte |
| `cargo check` for `wasm32-unknown-emscripten` | pass, no warning |
| `node tools/wasm/test.mjs catalog --case pairs` | pass as a whole, 564 checks, 673 s |
| `cargo xtask size` | pass; 6,944,256 before and after, limit 7,119,974 |
| `cargo test -p uno-host-headless --test text_input` | pass, 4 of 4 |
| Clippy, `stub-gate`, `skia-gate`, `core-purity` | pass, no warning |
| No change in `uno-text`, `uno-element`, `tests`, policies and size budget | pass |

The browser in detail:

| Backend | Against the browser references | Largest number of differing pixels of a page | Against Windows |
| --- | --- | --- | --- |
| Software | 65 of 65 pass | 0 (limit 73) | 65 of 65 pass |
| WebGL | 195 of 195 pass | 0 | 195 of 195 pass |

## Deviations from Plan

1. **The browser does not use the native order.** The first point under `must_haves` is therefore true for all systems except the browser. See the open decision above.
2. **18.8125 in place of 18.816**, and the plan file is changed for it. The orchestrator gave this correction.
3. **Task 2 was committed before task 1.**

No golden, reference, tolerance, policy or size budget changed. No package was added.

## Not proven yet

- Both tests on macOS with SkiaSharp 4.159.0, and that no other test there becomes red now that macOS draws in RGBA: `tests (macos-26)`.
- The library's own order on Linux x64 and arm64 (BGRA) and on macOS (RGBA): the new test `target_has_the_native_order_of_the_library` in CI.
- Identical pictures on Linux: `image-diff (ubuntu-latest)`, to be compared with run 52654139617 as the plan says.
- The Linux browser references: `wasm-browser`.

TOOL-07 stays open until CI has run.

## Self-Check: PASSED

- The changed files and both commits exist.
- Every verify command of both tasks passes on the tree of `0aa743f9`.

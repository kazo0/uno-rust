---
phase: 12-drawing-faults-start-faults-and-mac-ci
verified: 2026-12-30T06:41:17Z
status: human_needed
score: 31/35 must-haves verified
covered_files: [".github/workflows/ci.yml",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-01-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-01-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-02-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-02-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-03-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-03-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-04-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-04-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-05-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-05-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-06-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-06-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-07-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-07-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-08-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-08-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-09-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-10-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-10-SUMMARY.md","Cargo.lock","Cargo.toml","apps/catalog/Cargo.toml","apps/catalog/tests/surface_loss_win32.rs","apps/hello/src/main.rs","crates/uno-capi/src/composition_exports.rs","crates/uno-capi/src/host_contract.rs","crates/uno-capi/tests/composition.rs","crates/uno-capi/tests/host_contract.rs","crates/uno-composition/src/visual_collection.rs","crates/uno-composition/tests/commit.rs","crates/uno-composition/tests/damage.rs","crates/uno-composition/tests/visuals.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/focus_rect.rs","crates/uno-element/src/lib.rs","crates/uno-element/tests/panels_composition.rs","crates/uno-element/tests/rendering.rs","crates/uno-gfx-skia/src/skia_drawing_factory.rs","crates/uno-gfx-skia/src/skia_gl_target.rs","crates/uno-gfx-skia/src/skia_handles.rs","crates/uno-gfx-skia/src/skia_software_target.rs","crates/uno-gfx-skia/tests/draw_ops.rs","crates/uno-gfx-skia/tests/images.rs","crates/uno-gfx/src/drawing_factory.rs","crates/uno-gfx/src/image_encoder_decoder.rs","crates/uno-gfx/src/lib.rs","crates/uno-host-headless/tests/text_input.rs","crates/uno-host-wasm/src/input.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-win32/Cargo.toml","crates/uno-host-win32/README.md","crates/uno-host-win32/examples/scene.rs","crates/uno-host-win32/src/host.rs","crates/uno-host-win32/src/lib.rs","crates/uno-host-win32/src/render_thread.rs","crates/uno-host-win32/src/surfaces.rs","crates/uno-host-win32/tests/element_host.rs","crates/uno-host-win32/tests/render_thread.rs","crates/uno-host/src/services.rs","crates/uno-imaging/tests/bitmap_image.rs","crates/uno-skia-sys/src/lib.rs","tools/fetch-skia.ps1","tools/xtask/src/image_diff.rs","tracking/deviations/12-03-animation-limit.md","tracking/deviations/12-06-lost-surface.md","tracking/deviations/12-07-one-parent-per-visual.md"]
covered_digest: "v4:sha256:915b2eabe8747c7b63508fff2994f1311de84e59edf570bd4b67286fd3460b3f"
behavior_unverified: 2
overrides_applied: 0
decision_coverage:
  honored: 9
  total: 9
  not_honored: []
behavior_unverified_items:
  - truth: "A GPU surface that is lost after it has presented is made once more on the same window; if that fails too, the page is drawn in software (CO-68), with a real graphics driver"
    test: "Points 4 and 5 of 12-OWNER-CHECKS.md"
    expected: "The page stays or comes back in the same window and the mouse works"
    why_human: "Only stand-ins for GL were lost in tests. No run of the Win32 host in this phase had OpenGL 2.0 or newer, so the second GL surface with the kept configuration, the abandon of a lost context and software after a hardware GL surface never ran."
  - truth: "A person can see software drawing after a real GL surface on the same window, with one command"
    test: "cargo test -p catalog --test surface_loss_win32 -- --scenario driver"
    expected: "After about two seconds the page stays, now drawn in software"
    why_human: "The command exists, but here it ends with `There is no GPU here ... This run proves nothing.`"
human_verification:
  - test: "Point 1 of 12-OWNER-CHECKS.md (check 1): window and mouse, page FlyoutsDialogs, theme change with open popups, scroll bar"
    expected: "Each popup opens at the same place and inside the window, takes each theme at once; the scroll bar appears and goes away"
    why_human: "Needs eyes and a mouse (criterion 5)"
  - test: "Point 2 of 12-OWNER-CHECKS.md (check 5): look of the catalog in a wide and in a narrow window"
    expected: "Back arrow above the menu button (wide) or beside it (narrow); nothing lies over something else"
    why_human: "Look (criterion 5)"
  - test: "Point 3 of 12-OWNER-CHECKS.md: hello --gl with a capture, then image-diff with the GL policy, on a PC with a graphics card"
    expected: "RESULT=PASS, and no line about the software context"
    why_human: "The desktop GL path never ran on OpenGL 2.0 or newer in this phase, also not the new call gr_glinterface_assemble_interface"
  - test: "Point 4 of 12-OWNER-CHECKS.md: --scenario driver, then --scenario driver-again"
    expected: "The page stays in software, or comes back with GL; the mouse works"
    why_human: "Needs a real graphics driver"
  - test: "Point 5 of 12-OWNER-CHECKS.md: catalog --gl and Win+Ctrl+Shift+B. A window that stays blank is 'not ok', also when no line is printed"
    expected: "The page comes back"
    why_human: "Needs a real graphics driver. The host notices a loss only when Skia or SwapBuffers reports an error"
  - test: "unverified-prohibition, human review recommended: read the table 'Prohibitions' below, above all the row of plan 02"
    expected: "The owner agrees with the eight findings"
    why_human: "The plans mark all eight as unverified; the findings here are not binding"
---

# Phase 12: Drawing Faults, Start Faults and Mac CI Verification Report

**Phase Goal:** The code that all hosts will share never leaves a blank window, and the core is tested on macOS and arm64 Linux.
**Verified:** 2026-12-30T06:41:17Z, HEAD `c343eec9` (code of `bc44b1a0`; the diff between them outside `.planning` is empty)
**Status:** human_needed
**Re-verification:** No, initial verification

**In short:** no gap found in the code. Criteria 1 to 4 hold by tests that were run again here and by CI. Criterion 5 is open: nobody has done the checks.
The desktop GL path of this phase has never run on a real graphics driver.

## Goal Achievement

### Observable Truths

Truths of the plans that only repeat a criterion are merged into it.

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | **Criterion 1.** When a test makes the GPU surface fail or takes it away, the catalog shows its page again; one empty frame does not stop the next ones | ✓ VERIFIED | Injected faults only, no real driver. `surface_loss_win32`, run here: 8 of 8 scenarios. `creation_fails`, `lost_then_software`, `lost_then_again` and `empty_frames` each read 100 of 100 points from the real window, 9 colours, 0 differ. Pauses after empty frames 16, 32, 64 ms |
| 2 | **Criterion 2.** A wrong Skia library is reported at start, before the first frame | ✓ VERIFIED | Run here: `catalog` and `hello` with SkiaSharp 4.158.1: `<path>: version 158.0, expected 159.0`, exit 1; `catalog` with 3.119.2: `version 119.0`; both with the full path of `kernel32.dll`: `missing sk_version_get_milestone, ...`, exit 1. The check runs in `ElementHost::new`, before the window |
| 3 | **Criterion 3.** Gradient, animated image and visual inside itself give an error or a safe picture, and the app goes on | ✓ VERIFIED | Run here: 5 gradient error and spacing tests, 3 + 2 `too_large` tests, 5 `insert_refuses*` tests, of which 3 also commit a frame after the refusal, 2 tests of the C functions. All callers of the gradient functions (composition brush, linear and radial XAML brush) turn the error into "no paint" (`.ok()`) |
| 4 | **Criterion 4.** CI runs the core tests on macOS and arm64 Linux and they pass; causes written down; no tolerance wider | ✓ VERIFIED | CI run [52684202873](https://github.com/kazo0/uno-rust/actions/runs/52684202873) on `bc44b1a0`: 18 of 18 jobs. Counted in the logs: 5,940 passed, 0 failed on macOS and on arm64; the same tests pass on macOS as on x64 Linux. `12-MAC-TESTS.md` agrees with the `before` logs. No change in `shapes.rs`, `tests/`, the policies or the budget |
| 5 | **Criterion 5.** A person does checks 1 and 5 on Windows, on record | ? UNCERTAIN | Needs a person. All five rows of `12-OWNER-CHECKS.md` say `TO FILL` |
| 6 | The render thread lives until the host drops it (12-01) | ✓ VERIFIED | `render_thread` tests, 16 passed here, with errors and panics in creation, replay and drop |
| 7 | Each job gives exactly one event (12-01) | ✓ VERIFIED | `ten_jobs_give_ten_events_in_order`, `present_failure_is_one_event_and_the_next_job_runs`, `job_without_a_target_fails` |
| 8 | A run that fell back to software says so on stderr (12-01) | ✓ VERIFIED | The window test compares all `GL ` lines; `hello --gl` here prints `GL context unavailable (OpenGL version '1.1.0' ...)` |
| 9 | The fetch script gets the right library on four systems and checks each package (12-02) | ✓ VERIFIED | The step is green on all four systems in CI, and the tests load the file. macOS: pinned SHA-256; others: `dotnet nuget verify` |
| 10 | A gradient without positions is evenly spaced; one without colours is an error (12-03) | ✓ VERIFIED | `gradient_without_positions_spaces_the_colors_evenly`, `gradient_without_colors_is_an_error` |
| 11 | 800 x 600 with 140 frames still plays (12-03) | ✓ VERIFIED | The limit, the only thing that changed, accepts it, also from the header of a made file. No real file of that size was played |
| 12 | The core says in one call when it needs a frame (12-04) | ✓ VERIFIED | 6 `frame_status` tests passed here |
| 13 | The browser host uses it and asks for the same frames (12-04) | ✓ VERIFIED | Same five conditions as the removed function; `wasm-browser` green |
| 14 | The C functions answer as before; two sizes stay valid when a structure grows (12-04) | ✓ VERIFIED | Fixed sizes 160 and 104 with tests and compile-time assertions |
| 15 | `image-diff --all` uses and names the policy; unknown argument is an error (12-05) | ✓ VERIFIED | 12 `image_diff_all*` tests passed here |
| 16 | A missing picture is one FAIL line and the run goes on (12-05) | ✓ VERIFIED | `image_diff_all_goes_on_after_a_missing_picture`, and the sidecar case |
| 17 | An old picture, and the reference as its own candidate, each fail (12-05) | ✓ VERIFIED | Two tests; `ci.yml:379` sets `UNO_ORACLE_STARTED` |
| 18 | A lost GPU surface is made once more on the same window, then software (12-06), with a real driver | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | `next_step`, `attach_gl` and `create_gl_parts(known)` are there and wired; the walk is tested with stand-ins. Never run on real GL |
| 19 | No fitting GL configuration gives software and does not end the app (12-06) | ✓ VERIFIED | `pick_config_of_nothing_is_none`; the same error path ran here with `hello --gl`, exit 0. The empty list itself did not occur in a window |
| 20 | The render thread drops its surface before the host touches the window (12-06) | ✓ VERIFIED | Scenario `close_order`: same window procedure at present and at drop |
| 21 | The retry does not use a full processor core (12-06) | ✓ VERIFIED | `retry_delay_*` tests (at most 70 tries in 60 s) and the measured pauses |
| 22 | A person can see software after real GL with one command (12-06) | ⚠️ PRESENT_BEHAVIOR_UNVERIFIED | The command is there; here: `There is no GPU here`, exit 1 |
| 23 | A visual with a parent is refused; after removal it can go in again (12-07) | ✓ VERIFIED | `insert_refuses_a_visual_with_a_parent`, `insert_refuses_no_visual_that_lost_its_parent` |
| 24 | A refused insert changes nothing (12-07) | ✓ VERIFIED | The tests compare lists, order and parents for all four inserts. `insert_at` is the only place that adds a child |
| 25 | Moved elements show in the right place; goldens match (12-07) | ✓ VERIFIED | 3 move tests here; gate log: 84 lines `RESULT=PASS`, 0 FAIL; `image-diff` green in CI |
| 26 | The C functions report a refused insert (12-07) | ✓ VERIFIED | Status and last error in 2 C tests |
| 27 | A failing step `Tests` keeps the job red and no longer hides the later results (12-08) | ✓ VERIFIED | Seen in run [52654139617](https://github.com/kazo0/uno-rust/actions/runs/52654139617): `Tests` failed on macOS, the six later checks ran, the job was red |
| 28 | The size job and the picture job are as before (12-08) | ✓ VERIFIED | The diff of `ci.yml` touches only the two test jobs |
| 29 | The owner's decisions on the two tests and on animated images are written down with date (12-09) | ✓ VERIFIED | `12-MAC-TESTS.md`, end of `12-OWNER-CHECKS.md` |
| 30 | Real GPU, lost surface, and software after GL are on record or named as not done (12-09) | ? UNCERTAIN | Needs a person. The table says `TO FILL`, so neither is the case |
| 31 | The software target has the native colour type, except in the browser; same byte order for callers (12-10) | ✓ VERIFIED | `target_has_the_native_order_of_the_library` passes here and in the macOS, arm64 and x64 Linux logs. Browser: owner, 2026-12-30 |
| 32 | A target forced to RGBA gives the same bytes in all three readouts (12-10) | ✓ VERIFIED | `readouts_do_not_depend_on_the_surface_order` passed here |
| 33 | The pictures on Windows did not change (12-10) | ✓ VERIFIED | The native order on Windows is BGRA as before, so the same code draws; goldens pass. The byte comparison of 85 pictures is from the summary. For Linux it was repeated here: 299 of 299 files equal |
| 34 | The underline test fails one pixel too early or too late (12-10) | ✓ VERIFIED | It asserts the exact first and last column. The two trials are from the summary |
| 35 | `ellipse_stroke_edge_does_not_bleed_fill` is unchanged (12-10) | ✓ VERIFIED | Empty diff of `shapes.rs` |

**Score:** 31/35 verified (2 present but never run on a real driver, 2 wait for a person)

### Required Artifacts

| Artifact | Expected | Status | Details |
|---|---|---|---|
| `apps/catalog/tests/surface_loss_win32.rs` | Named by plan 12-01 | ✓ VERIFIED | Real window, own process per scenario |
| `crates/uno-host-win32/src/render_thread.rs` | Named by plan 12-01 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-host-win32/src/host.rs` | Named by plan 12-01 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-gfx-skia/src/skia_handles.rs` | Named by plan 12-02 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-skia-sys/src/lib.rs` | Named by plan 12-02 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `tools/fetch-skia.ps1` | Named by plan 12-02 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-gfx/src/image_encoder_decoder.rs` | Named by plan 12-03 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `tracking/deviations/12-03-animation-limit.md` | Named by plan 12-03 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-element/src/composition_target.rs` | Named by plan 12-04 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `tools/xtask/src/image_diff.rs` | Named by plan 12-05 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-host-win32/src/host.rs` | Named by plan 12-06 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-host-win32/src/surfaces.rs` | Named by plan 12-06 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `tracking/deviations/12-06-lost-surface.md` | Named by plan 12-06 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-composition/src/visual_collection.rs` | Named by plan 12-07 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `.github/workflows/ci.yml` | Named by plan 12-08 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `12-MAC-TESTS.md` | Named by plan 12-09 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `12-OWNER-CHECKS.md` | Named by plan 12-09 | ✓ VERIFIED | The list is there; its results are empty |
| `crates/uno-gfx-skia/src/skia_software_target.rs` | Named by plan 12-10 | ✓ VERIFIED | Exists, has the expected content, is in use |
| `crates/uno-host-headless/tests/text_input.rs` | Named by plan 12-10 | ✓ VERIFIED | Exists, has the expected content, is in use |

**Artifacts:** 19/19 verified

### Key Link Verification

| From | To | Via | Status | Details |
|---|---|---|---|---|
| `crates/uno-host-win32/src/host.rs` | `crates/uno-host-win32/src/render_thread.rs` | a Failed event makes the host call detach and then attach with RasterTarget | ✓ WIRED | Pattern found |
| `apps/catalog/tests/surface_loss_win32.rs` | `crates/uno-host-win32/src/host.rs` | HostConfig.gl_target | ✓ WIRED | Pattern found |
| `tools/fetch-skia.ps1` | `crates/uno-skia-sys/src/lib.rs` | the script writes to the path that locate_library reads | ✓ WIRED | Pattern found |
| `crates/uno-gfx-skia/src/skia_drawing_factory.rs` | `crates/uno-gfx/src/lib.rs` | GfxError::InvalidGradient | ✓ WIRED | Pattern found |
| `crates/uno-host-wasm/src/lib.rs` | `crates/uno-element/src/composition_target.rs` | frame_status replaces needs_another_frame | ✓ WIRED | Pattern found |
| `.github/workflows/ci.yml` | `tools/xtask/src/image_diff.rs` | the job image-diff sets UNO_ORACLE_STARTED before it renders | ✓ WIRED | Pattern found |
| `crates/uno-host-win32/src/host.rs` | `crates/uno-host-win32/src/surfaces.rs` | one function makes GL parts for start and for the second attempt | ✓ WIRED | Pattern found |
| `apps/catalog/tests/surface_loss_win32.rs` | `crates/uno-host-win32/src/host.rs` | HostConfig.gl_target: attempt 1 wraps the real target, attempt 2 fails | ✓ WIRED | Pattern found |
| `crates/uno-capi/src/composition_exports.rs` | `crates/uno-composition/src/visual_collection.rs` | VisualCollectionError becomes UNO_ERR_INVALID_ARGUMENT | ✓ WIRED | Pattern found |
| `crates/uno-element/src/composition_target.rs` | `crates/uno-composition/src/visual_collection.rs` | reconcile_children detaches a moved visual from its old parent before it inserts it | ✓ WIRED | Pattern found |
| `.github/workflows/ci.yml` | `tools/fetch-skia.ps1` | the step that fetches libSkiaSharp | ✓ WIRED | Pattern found |
| `12-OWNER-CHECKS.md` | `apps/catalog/tests/surface_loss_win32.rs` | the commands of the scenarios driver and driver-again | ✓ WIRED | Pattern found |
| `crates/uno-gfx-skia/src/skia_software_target.rs` | `crates/uno-gfx-skia/src/skia_handles.rs` | the entry in skia_functions!, which the browser build needs and the desktop checks at load | ✓ WIRED | Pattern found |

**Wiring:** 13/13 connections verified

Checked by hand: `ElementHost::new` loads the library
through `SkiaLibrary::load`; faults of a job, of the copy to the window and of the start all go through `change_surface`; the browser host calls
`frame_status` in two places of `lib.rs` and one of `input.rs`.

The list of Skia functions that is checked at load covers every call in product code. One function is called but not listed, `sk_pixmap_get_info`; its
only call is in a test.

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|---|---|---|---|
| Window after a fault | Pixels of the page | Snapshot of the catalog, read back from the window with `GetPixel` | ✓ FLOWING |
| Version in the message | Milestone and increment | The loaded library | ✓ FLOWING |

### Behavioral Spot-Checks

Run for this report on Windows 11 (OpenGL 1.1 only).

| Behavior | Command | Result | Status |
|---|---|---|---|
| Lost surface | `cargo test -p catalog --test surface_loss_win32` | 8 of 8 scenarios | ✓ PASS |
| Render thread | `cargo test -p uno-host-win32 --test render_thread` | 16 passed | ✓ PASS |
| Steps and pauses | `cargo test -p uno-host-win32 --lib -- next_step retry_delay ...` | 19 passed | ✓ PASS |
| Wrong library | `catalog --max-frames 2`, `hello --frames 2` with `UNO_SKIA_LIB` | message and exit 1 | ✓ PASS |
| GL falls back | `hello --gl --frames 3` | fall back line, exit 0 | ✓ PASS |
| Real driver | `--scenario driver`, `driver-again` | `There is no GPU here`, exit 1 | ? SKIP |
| The other targeted tests of the table above | one `cargo test` per row | 48 passed, 0 failed | ✓ PASS |

Read, not run again: `suite.log` of the local gate (5,990 passed, 0 failed, 1 ignored), clippy, size (176,230 bytes below the limit).

### Probe Execution

Not applicable: no plan names a probe script.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|---|---|---|---|
| APP-15 | 01, 02, 04, 06, 09 | ? NEEDS HUMAN | Truths 1, 2, 6 to 8, 19 to 21 hold; 18, 22 and 30 need a real graphics card |
| APP-16 | 03, 07, 09 | ✓ SATISFIED | Truths 3, 10, 23 to 26. The rest of CO-78 is LAYT-14 in phase 12.1 |
| TOOL-07 | 02, 05, 08, 09, 10 | ✓ SATISFIED | Truths 4, 9, 15 to 17, 27, 28, 31 to 35 |

`REQUIREMENTS.md` gives phase 12 exactly these three IDs. None is orphaned, and no plan names another one.

### Prohibitions

All eight are `verification: unverified` in the plans. The findings are not binding; human review is recommended.

| Plan | Must not | Finding |
|---|---|---|
| 01, 06 | Report a software run as a GPU run | Held. A test compares the stderr lines; the driver scenarios exit 1 without a GPU (seen here) |
| 02 | Skip the package check where `dotnet nuget verify` is missing | Held. macOS needs a pinned SHA-256 or the script stops (read). Elsewhere a missing `dotnet` stops it: the same statement with a command that does not exist was run here in PowerShell 5 and ended before the next step. No test in the repository covers this |
| 03 | Drop frames of an animated image silently | Held. The image fails with `TooLarge` or `ImageFailed` (tests) |
| 05 | Change a policy, reference or exclude entry | Held. No such file in the diff |
| 08 | Skip or loosen a test or job | Held. No `#[ignore]` or `continue-on-error` added; macOS and Linux pass the same tests |
| 09 | Record a check that no person did | Held so far: all rows say `TO FILL`. Look again when they are filled. The other half (choose for the owner about a failure on arm64 with another cause) did not come up: arm64 had 0 failures before and after |
| 10 | Change `shapes.rs`, a golden, reference, tolerance, policy or budget | Held. Empty diff |

### Decision Coverage

All trackable CONTEXT.md decisions are honored by shipped artifacts (9 of 9).

### Test Quality Audit

| Test File | Linked Req | Skipped | Circular | Assertion Level | Verdict |
|---|---|---|---|---|---|
| `surface_loss_win32.rs` | APP-15 | 0 | No: window against the capture, and at least 3 colours | Behavioral | Good; proves nothing about a GPU |
| `render_thread.rs`, `host.rs` unit tests | APP-15 | 0 | No | Behavioral | Good |
| `skia_handles.rs` unit tests | APP-15 | 0 | No | Value | Good; real old versions tried by hand here |
| `draw_ops.rs`, `images.rs`, `bitmap_image.rs` | APP-16 | 0 | No | Value | Good |
| `visuals.rs`, `composition.rs`, `panels_composition.rs` | APP-16 | 0 | No | Behavioral | Good |
| `text_input.rs` underline | TOOL-07 | 0 | Partly: the expected column comes from the port's own text engine | Value | Accepted: this is the owner's decision of 2026-12-29 |

**Disabled tests on requirements:** 0. **Blocking circular tests:** 0. **Weak assertions:** 0.

### Anti-Patterns Found

No `TBD`, `FIXME`, `XXX`, `TODO`, `HACK`, `todo!()` or `#[ignore]` in the 48 changed files. No stub. The two warnings come from reading the code, not from a run.

| File | Finding | Severity | Impact |
|---|---|---|---|
| `crates/uno-host-win32/src/host.rs`, `empty_frame` | In a run that is **not** continuous, a frame that failed looks like "nothing changed". If the first frame of `run_application` fails, nothing asks again and the window stays blank until the next input. The plan covers continuous runs only, and all apps here are continuous | ⚠️ Warning | Settle it before phases 15 and 16 move this code |
| `crates/uno-host-win32/src/surfaces.rs`, `present` | A loss is noticed only through an error of Skia or SwapBuffers. The host does not ask the driver whether the context was reset. If a driver reports success after a reset, the window could stay blank without a line | ⚠️ Warning | Only point 5 of the owner's list can show it |
| `crates/uno-skia-sys/src/lib.rs`, `locate_library` | When `UNO_SKIA_LIB` names no file, it is ignored without a word and the cached library is used. Old behaviour, and the library that loads is checked | ℹ️ Info | A typing error in the variable goes unnoticed |
| `.github/workflows/ci.yml:121` | The comment still says "Two known tests fail on macOS" | ℹ️ Info | Out of date |
| Branch protection of `main` | `tests` and `tests-compiled` for macOS and arm64 are not required checks yet | ℹ️ Info | Planned after the merge (D-03); the rule "every system before a merge" holds only then |
| Animated images | All frames stay in memory, up to 512 MB; phase 12.1 (LAYT-14) changes that. With `DecodePixelWidth` an image can need up to 1 GB for a moment | ℹ️ Info | Goes away with phase 12.1 |

## Human Verification Required

The full steps are in `12-OWNER-CHECKS.md`, for commit `bc44b1a0`. Points 3 to 5 need a PC with a real graphics card, at the machine and not over remote desktop.

### 1. Window and mouse (check 1)

**Test:** Point 1 of `12-OWNER-CHECKS.md`: page FlyoutsDialogs, theme change with open popups, scroll bar.
**Expected:** Popups open at the same place and inside the window and take each theme at once; the scroll bar comes and goes.
**Why human:** Needs eyes and a mouse (criterion 5).

### 2. Look of the catalog (check 5)

**Test:** Point 2: a few pages in a wide and in a narrow window.
**Expected:** Wide: back arrow above the menu button. Narrow: beside it. Nothing overlaps.
**Why human:** It is about the look (criterion 5).

### 3. Drawing with the graphics card

**Test:** Point 3: `hello --gl` with a capture, then `image-diff` with the GL policy.
**Expected:** `RESULT=PASS` and no fall back line. If this is not ok or not done, plan 12-09 asks for a gap plan that takes the new GL interface call back out.
**Why human:** Needs a real graphics driver.

### 4. Software after the graphics card

**Test:** Point 4: `--scenario driver`, then `--scenario driver-again`.
**Expected:** The page stays or comes back, and the mouse works.
**Why human:** Needs a real graphics driver. This covers truths 18 and 22.

### 5. A real loss

**Test:** Point 5: `catalog --gl`, then Win+Ctrl+Shift+B.
**Expected:** The page comes back. A window that stays blank is "not ok", also when no line is printed. Write "ok, surface not lost" only when the page is there.
**Why human:** Needs a real graphics driver.

### 6. Prohibitions

**Test:** Read the table "Prohibitions" above.
**Expected:** The owner agrees with the eight findings.
**Why human:** The plans mark them as unverified, so the findings here are not binding.

## Gaps Summary

No gap. Two warnings are about paths that no criterion of this phase covers. The phase can close when the owner's results are in `12-OWNER-CHECKS.md` and plan
12-09 has its summary. This report must then be renewed, because that summary is part of what it covers.

---

_Verified: 2026-12-30T06:41:17Z_
_Verifier: Claude (gsd-verifier)_

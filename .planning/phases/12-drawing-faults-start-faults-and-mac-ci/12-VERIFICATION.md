---
phase: 12-drawing-faults-start-faults-and-mac-ci
verified: 2026-12-30T15:23:56Z
status: passed
score: 35/35 must-haves verified
covered_files: [".github/workflows/ci.yml",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-01-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-01-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-02-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-02-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-03-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-03-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-04-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-04-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-05-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-05-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-06-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-06-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-07-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-07-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-08-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-08-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-09-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-09-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-10-PLAN.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-10-SUMMARY.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-MAC-TESTS.md",".planning/phases/12-drawing-faults-start-faults-and-mac-ci/12-OWNER-CHECKS.md","Cargo.lock","Cargo.toml","apps/catalog/Cargo.toml","apps/catalog/tests/surface_loss_win32.rs","apps/hello/src/main.rs","crates/uno-capi/src/composition_exports.rs","crates/uno-capi/src/host_contract.rs","crates/uno-capi/tests/composition.rs","crates/uno-capi/tests/host_contract.rs","crates/uno-composition/src/visual_collection.rs","crates/uno-composition/tests/commit.rs","crates/uno-composition/tests/damage.rs","crates/uno-composition/tests/visuals.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/focus_rect.rs","crates/uno-element/src/lib.rs","crates/uno-element/tests/panels_composition.rs","crates/uno-element/tests/rendering.rs","crates/uno-gfx-skia/src/skia_drawing_factory.rs","crates/uno-gfx-skia/src/skia_gl_target.rs","crates/uno-gfx-skia/src/skia_handles.rs","crates/uno-gfx-skia/src/skia_software_target.rs","crates/uno-gfx-skia/tests/draw_ops.rs","crates/uno-gfx-skia/tests/images.rs","crates/uno-gfx/src/drawing_factory.rs","crates/uno-gfx/src/image_encoder_decoder.rs","crates/uno-gfx/src/lib.rs","crates/uno-host-headless/tests/text_input.rs","crates/uno-host-wasm/src/input.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-win32/Cargo.toml","crates/uno-host-win32/README.md","crates/uno-host-win32/examples/scene.rs","crates/uno-host-win32/src/host.rs","crates/uno-host-win32/src/lib.rs","crates/uno-host-win32/src/render_thread.rs","crates/uno-host-win32/src/surfaces.rs","crates/uno-host-win32/tests/element_host.rs","crates/uno-host-win32/tests/render_thread.rs","crates/uno-host/src/services.rs","crates/uno-imaging/tests/bitmap_image.rs","crates/uno-skia-sys/src/lib.rs","tools/fetch-skia.ps1","tools/xtask/src/image_diff.rs","tracking/deviations/12-03-animation-limit.md","tracking/deviations/12-06-lost-surface.md","tracking/deviations/12-07-one-parent-per-visual.md"]
covered_digest: "v4:sha256:0ab4844ee6c8090f58f0a0d2906c67dd3c3f3bcea113bee176277f370660a628"
behavior_unverified: 0
overrides_applied: 0
decision_coverage:
  honored: 9
  total: 9
  not_honored: []
re_verification:
  previous_status: human_needed
  previous_score: 31/35
  gaps_closed: []
  human_items_closed:
    - "Point 1 of 12-OWNER-CHECKS.md: window and mouse"
    - "Point 2: look of the catalog"
    - "Point 3: drawing with the graphics card"
    - "Point 4: software after the graphics card, and GL once more"
    - "Point 5: done; the driver did not take the surface away, so this stays as a note"
    - "Prohibitions: the owner agrees with the findings (2026-12-30)"
  gaps_remaining: []
  regressions: []
human_verification: []
---

# Phase 12: Drawing Faults, Start Faults and Mac CI Verification Report

**Phase Goal:** The code that all hosts will share never leaves a blank window, and the core is tested on macOS and arm64 Linux.
**Verified:** 2026-12-30T15:23:56Z, HEAD `dc077100` (code of `fdac4e3a`; the diff between them outside `.planning` is empty)
**Status:** passed
**Re-verification:** Yes, after the owner's checks. The first report was on the code of `bc44b1a0`.

**In short:** no gap, and all five criteria hold. The owner's five points are answered, and on 2026-12-30 the owner agreed with the findings on the
eight prohibitions.

**Not proven, and not required by a criterion:** that the window recovers when the graphics driver itself takes the surface away. See "Point 5" below.

## What changed since the first report

| Change | Effect |
|---|---|
| `apps/catalog/tests/surface_loss_win32.rs` (`fdac4e3a`) | The two scenarios for a person pass the input on to the page. The eight automatic scenarios still use `count_input`, as before |
| `.github/workflows/ci.yml` | A comment only |
| Program code | No change. So the truths that rest on it hold as they did; a selection of the tests was run again |

## Goal Achievement

### Observable Truths

Truths of the plans that only repeat a criterion are merged into it. "First report" marks a run on the same program code that was not repeated today.

| # | Truth | Status | Evidence |
|---|---|---|---|
| 1 | **Criterion 1.** When a test makes the GPU surface fail or takes it away, the catalog shows its page again; one empty frame does not stop the next ones | ✓ VERIFIED | `surface_loss_win32` run again on `fdac4e3a`: 8 of 8 scenarios. `creation_fails`, `lost_then_software`, `lost_then_again` and `empty_frames` each read 100 of 100 points from the real window, 9 colours, 0 differ. Pauses after empty frames 16, 32, 64 ms. On a real graphics card: truth 18 |
| 2 | **Criterion 2.** A wrong Skia library is reported at start, before the first frame | ✓ VERIFIED | First report: `catalog` and `hello` with SkiaSharp 4.158.1: `<path>: version 158.0, expected 159.0`, exit 1; `catalog` with 3.119.2: `version 119.0`; both with the full path of `kernel32.dll`: `missing sk_version_get_milestone, ...`, exit 1. The check runs in `ElementHost::new`, before the window |
| 3 | **Criterion 3.** Gradient, animated image and visual inside itself give an error or a safe picture, and the app goes on | ✓ VERIFIED | Run again: 7 gradient tests, 5 `insert_refuses*` tests. First report: 3 + 2 `too_large` tests, 2 tests of the C functions. All callers of the gradient functions turn the error into "no paint" (`.ok()`) |
| 4 | **Criterion 4.** CI runs the core tests on macOS and arm64 Linux and they pass; causes written down; no tolerance wider | ✓ VERIFIED | Push run [52755869043](https://github.com/kazo0/uno-rust/actions/runs/52755869043) on `main` at `1040d1ab`: 16 jobs green, `size` skipped. Counted in its logs: 5,940 passed, 0 failed, 1 ignored on macOS and the same on arm64 Linux. Earlier, on `bc44b1a0`: [52684202873](https://github.com/kazo0/uno-rust/actions/runs/52684202873), 18 of 18. Causes are in `12-MAC-TESTS.md`. No change in `shapes.rs`, `tests/`, the policies or the budget |
| 5 | **Criterion 5.** A person does checks 1 and 5 on Windows, on record | ✓ VERIFIED | `12-OWNER-CHECKS.md`, points 1 and 2: ok, 2026-12-30, on a laptop with an Intel Iris Xe, commit `9c3fab9d`, which has the program of `bc44b1a0`. The owner: "check 1 and 2 are good". They gave no details per step |
| 6 | The render thread lives until the host drops it (12-01) | ✓ VERIFIED | `render_thread` run again: 16 passed, with errors and panics in creation, replay and drop |
| 7 | Each job gives exactly one event (12-01) | ✓ VERIFIED | `ten_jobs_give_ten_events_in_order`, `present_failure_is_one_event_and_the_next_job_runs`, `job_without_a_target_fails` |
| 8 | A run that fell back to software says so on stderr (12-01) | ✓ VERIFIED | The window test compares all `GL ` lines, run again. First report: `hello --gl` prints `GL context unavailable (OpenGL version '1.1.0' ...)` |
| 9 | The fetch script gets the right library on four systems and checks each package (12-02) | ✓ VERIFIED | The step is green on all four systems in CI, and the tests load the file. macOS: pinned SHA-256; others: `dotnet nuget verify` |
| 10 | A gradient without positions is evenly spaced; one without colours is an error (12-03) | ✓ VERIFIED | `gradient_without_positions_spaces_the_colors_evenly`, `gradient_without_colors_is_an_error`, run again |
| 11 | 800 x 600 with 140 frames still plays (12-03) | ✓ VERIFIED | The limit, the only thing that changed, accepts it, also from the header of a made file. No real file of that size was played |
| 12 | The core says in one call when it needs a frame (12-04) | ✓ VERIFIED | 6 `frame_status` tests (first report) |
| 13 | The browser host uses it and asks for the same frames (12-04) | ✓ VERIFIED | Same five conditions as the removed function; `wasm-browser` green on `main` |
| 14 | The C functions answer as before; two sizes stay valid when a structure grows (12-04) | ✓ VERIFIED | Fixed sizes 160 and 104 with tests and compile-time assertions |
| 15 | `image-diff --all` uses and names the policy; unknown argument is an error (12-05) | ✓ VERIFIED | 12 `image_diff_all*` tests, run again |
| 16 | A missing picture is one FAIL line and the run goes on (12-05) | ✓ VERIFIED | `image_diff_all_goes_on_after_a_missing_picture`, and the sidecar case |
| 17 | An old picture, and the reference as its own candidate, each fail (12-05) | ✓ VERIFIED | Two tests; `ci.yml` sets `UNO_ORACLE_STARTED` |
| 18 | A lost GPU surface is made once more on the same window, then software (12-06), with a real driver | ✓ VERIFIED | The owner's record of point 4, not a run of this report: `driver-again` and `driver` on an Intel Iris Xe, "good" and "good now", exit 0 with the expected lines. In `driver-again` exit 0 is only possible when the driver gave a second GL surface (`check_driver`), made with the kept configuration. The steps themselves: 13 `next_step*` and `retry_delay*` tests, run again. **Limit:** the test causes the loss; see "Point 5" |
| 19 | No fitting GL configuration gives software and does not end the app (12-06) | ✓ VERIFIED | `pick_config_of_nothing_is_none`; first report: the same error path with `hello --gl`, exit 0. The empty list itself did not occur in a window |
| 20 | The render thread drops its surface before the host touches the window (12-06) | ✓ VERIFIED | Scenario `close_order`, run again: same window procedure at present and at drop |
| 21 | The retry does not use a full processor core (12-06) | ✓ VERIFIED | `retry_delay_*` tests (at most 70 tries in 60 s) and the measured pauses, run again |
| 22 | A person can see software after real GL with one command (12-06) | ✓ VERIFIED | The owner did it with `--scenario driver`, second try. The first try found a fault of the test window (no click worked); the old code agrees with that: `count_input` dropped every event |
| 23 | A visual with a parent is refused; after removal it can go in again (12-07) | ✓ VERIFIED | `insert_refuses_a_visual_with_a_parent`, `insert_refuses_no_visual_that_lost_its_parent`, run again |
| 24 | A refused insert changes nothing (12-07) | ✓ VERIFIED | The tests compare lists, order and parents for all four inserts. `insert_at` is the only place that adds a child |
| 25 | Moved elements show in the right place; goldens match (12-07) | ✓ VERIFIED | First report: 3 move tests, 84 lines `RESULT=PASS`. `image-diff` green on `main`, on Windows and Linux |
| 26 | The C functions report a refused insert (12-07) | ✓ VERIFIED | Status and last error in 2 C tests; `capi` green on `main` |
| 27 | A failing step `Tests` keeps the job red and no longer hides the later results (12-08) | ✓ VERIFIED | Seen in run [52654139617](https://github.com/kazo0/uno-rust/actions/runs/52654139617): `Tests` failed on macOS, the six later checks ran, the job was red |
| 28 | The size job and the picture job are as before (12-08) | ✓ VERIFIED | The diff of `ci.yml` touches only the two test jobs |
| 29 | The owner's decisions on the two tests and on animated images are written down with date (12-09) | ✓ VERIFIED | `12-MAC-TESTS.md`, end of `12-OWNER-CHECKS.md` |
| 30 | Real GPU, lost surface, and software after GL are on record or named as not done (12-09) | ✓ VERIFIED | Points 3 and 4 are on record with date, device and commit. Point 5 says in plain words that nobody has seen a real loss |
| 31 | The software target has the native colour type, except in the browser; same byte order for callers (12-10) | ✓ VERIFIED | `target_has_the_native_order_of_the_library` passed in CI on macOS, arm64 and x64 Linux. Browser: owner, 2026-12-30 |
| 32 | A target forced to RGBA gives the same bytes in all three readouts (12-10) | ✓ VERIFIED | `readouts_do_not_depend_on_the_surface_order` (first report) |
| 33 | The pictures on Windows did not change (12-10) | ✓ VERIFIED | The native order on Windows is BGRA as before; goldens pass, also on `main`. The byte comparison of 85 pictures is from the summary. For Linux the first report repeated it: 299 of 299 files equal |
| 34 | The underline test fails one pixel too early or too late (12-10) | ✓ VERIFIED | It asserts the exact first and last column. The two trials are from the summary |
| 35 | `ellipse_stroke_edge_does_not_bleed_fill` is unchanged (12-10) | ✓ VERIFIED | Empty diff of `shapes.rs` |

**Score:** 35/35 truths verified (0 present, behavior-unverified)

### The open items of the first report

| Item | Judgment | Why |
|---|---|---|
| Point 1, window and mouse | Closed | The owner's word, with date, device and commit. No details per step, so the record shows the overall result only |
| Point 2, look | Closed | The same |
| Point 3, graphics card | Closed | An agent ran it on the owner's laptop, the owner set the text size, and the tool judged: `PASS`, 28 of 157,932 pixels. The policy file has the same 28 (0.0177 %) for this scale and driver from 2026-12-17, before this phase. So the new GL interface call of plan 12-02 works on this driver. The two `FAIL` runs before are on record with their cause, a text size of 114 % |
| Point 4, software after GL, and GL again | Closed | Truths 18 and 22 |
| Point 5, a real loss | Closed as done, with a note | See below |
| Prohibitions | Closed | The owner, asked about the findings on 2026-12-30: "Yes, I agree" |

**Points 1 and 2 are not done again: accepted.** Plan 12-09 asks for that when a check leads to a change of the code. The change is only in a test file that
is not part of the catalog, and the diff of everything else is empty. The executor decided this, not the owner.

### Point 5: why it is a note, not a gap and not a human item

The owner pressed the keys, the page stayed, and the program noticed no loss.

- **No criterion asks for it.** Criterion 1 says "When **a test** makes the GPU surface fail or takes it away". Criterion 5 names checks 1 and 5 only. The truth of
  plan 12-09 allows "named as not done", and the record does name it. So nothing failed, and it is not a gap.
- **A person cannot do more here.** The check was done as written. Whether the keys take the surface away depends on the driver, and this one did not
  do it, as far as the program could see.
- **What stays unproven:**
  1. That the host notices a loss by the driver. It relies on an error of Skia or SwapBuffers. By reading: the GL context is made without the option that
     makes a driver report a reset, so a silent reset is possible.
  2. The clean-up of a context that is really lost (`abandon` in `surfaces.rs`). Point 4 did not run it either: the test reports the error before it calls the
     real `present`, so the context was still good.
- **Where it goes:** the owner decided on 2026-12-30 that phase 15 must solve it. It is a success criterion there (ROADMAP.md).

The goal says "never leaves a blank window". For faults that the host is told about, that is shown. For a loss that the driver does not report, it is not.

### Advisory (New Scope, Unevidenced)

None. The two warnings below are from the first report and block nothing.

### Required Artifacts

All 19 artifacts of the first report are still there and in use. Those that changed or are new since then:

| Artifact | Expected | Status | Details |
|---|---|---|---|
| `apps/catalog/tests/surface_loss_win32.rs` | Named by plans 12-01 and 12-06 | ✓ VERIFIED | Same input code as in the catalog's `main.rs`, only for the scenarios for a person. Clippy with `-D warnings` is clean |
| `.github/workflows/ci.yml` | Named by plan 12-08 | ✓ VERIFIED | Comment only |
| `12-MAC-TESTS.md` | Named by plan 12-09 | ✓ VERIFIED | `Open decision: none` |
| `12-OWNER-CHECKS.md` | Named by plan 12-09 | ✓ VERIFIED | Five results with date, device and commit; no `TO FILL` left |

The other 15, with unchanged content: `render_thread.rs`, `host.rs` (named twice) and `surfaces.rs` of the Win32 host, `skia_handles.rs`, `skia_software_target.rs`,
`uno-skia-sys/src/lib.rs`, `fetch-skia.ps1`, `image_encoder_decoder.rs`, `composition_target.rs`, `image_diff.rs`, `visual_collection.rs`,
`text_input.rs`, and the deviation notes 12-03 and 12-06.

**Artifacts:** 19/19 verified

### Key Link Verification

| From | To | Via | Status | Details |
|---|---|---|---|---|
| `apps/catalog/tests/surface_loss_win32.rs` | `crates/uno-host-win32/src/host.rs` | `HostConfig.gl_target`: attempt 1 wraps the real target, attempt 2 fails | ✓ WIRED | Read again |
| `crates/uno-host-win32/src/host.rs` | `crates/uno-host-win32/src/surfaces.rs` | `create_gl_parts` for the start and for the second attempt | ✓ WIRED | Read again; the second call gets the kept configuration |
| `12-OWNER-CHECKS.md` | `apps/catalog/tests/surface_loss_win32.rs` | the commands of the scenarios `driver` and `driver-again` | ✓ WIRED | The owner ran both |
| The other 10 links of the first report | | | ✓ WIRED | The files on both sides are unchanged, or only a comment changed |

**Wiring:** 13/13 connections verified

### Data-Flow Trace (Level 4)

| Artifact | Data | Source | Status |
|---|---|---|---|
| Window after a fault | Pixels of the page | Snapshot of the catalog, read back from the window with `GetPixel` | ✓ FLOWING |
| Version in the message | Milestone and increment | The loaded library | ✓ FLOWING |

### Behavioral Spot-Checks

Run for this report on Windows 11 (OpenGL 1.1 only), on the code of `fdac4e3a`.

| Behavior | Command | Result | Status |
|---|---|---|---|
| Lost surface | `cargo test -p catalog --test surface_loss_win32` | 8 of 8 scenarios, exit 0 | ✓ PASS |
| Changed file, lints | `cargo clippy -p catalog --test surface_loss_win32 -- -D warnings` | clean | ✓ PASS |
| Steps and pauses | `cargo test -p uno-host-win32 --lib -- next_step retry_delay` | 13 passed | ✓ PASS |
| Render thread | `cargo test -p uno-host-win32 --test render_thread` | 16 passed | ✓ PASS |
| Refused inserts | `cargo test -p uno-composition --test visuals insert_refuses` | 5 passed | ✓ PASS |
| Gradients | `cargo test -p uno-gfx-skia --test draw_ops gradient` | 7 passed | ✓ PASS |
| Picture gate | `cargo test -p xtask image_diff_all` | 12 passed | ✓ PASS |
| No GPU is said | `--scenario driver`, `driver-again` | `There is no GPU here`, exit 1 for both | ✓ PASS |
| Real driver | the same two scenarios | cannot run here; done by the owner, truth 18 | ? SKIP |

### Probe Execution

Not applicable: no plan names a probe script.

### Requirements Coverage

| Requirement | Source Plans | Status | Evidence |
|---|---|---|---|
| APP-15 | 01, 02, 04, 06, 09 | ✓ SATISFIED | Truths 1, 2, 6 to 8, 18 to 22, 30. Note: a loss that only the driver knows about is not proven ("Point 5") |
| APP-16 | 03, 07, 09 | ✓ SATISFIED | Truths 3, 10, 23 to 26. The rest of CO-78 is LAYT-14 in phase 12.1 |
| TOOL-07 | 02, 05, 08, 09, 10 | ✓ SATISFIED | Truths 4, 9, 15 to 17, 27, 28, 31 to 35 |

`REQUIREMENTS.md` gives phase 12 exactly these three IDs. None is orphaned, and no plan names another one.

### Prohibitions

All eight are `verification: unverified` in the plans. **The owner agreed with the findings on 2026-12-30.** They read a short form of this table, with the missing test of plan 02 named.

| Plan | Must not | Finding |
|---|---|---|
| 01, 06 | Report a software run as a GPU run | Held. A test compares the stderr lines; the driver scenarios exit 1 without a GPU (seen again) |
| 02 | Skip the package check where `dotnet nuget verify` is missing | Held. macOS needs a pinned SHA-256 or the script stops (read). Elsewhere a missing `dotnet` stops it: the first report ran the same statement with a command that does not exist in PowerShell 5, and it ended before the next step. No test in the repository covers this |
| 03 | Drop frames of an animated image silently | Held. The image fails with `TooLarge` or `ImageFailed` (tests) |
| 05 | Change a policy, reference or exclude entry | Held. No such file in the diff of the phase |
| 08 | Skip or loosen a test or job | Held. No `#[ignore]` or `continue-on-error` added; macOS and Linux pass the same tests |
| 09 | Record a check that no person did, or choose for the owner about a failure on arm64 | Held, looked at again with the filled table. Points 1, 2, 4 and 5 are recorded as the owner's answers, with quotes. Point 3 was run by an agent, and the record says so. Failed tries are on record too. The repository cannot prove who gave the answers. arm64 had no failure, so there was nothing to choose |
| 10 | Change `shapes.rs`, a golden, reference, tolerance, policy or budget | Held. Empty diff |

Plan 12-09 also has the rule that no test changes. `fdac4e3a` changes one, and the summary names it as a deviation. It loosens nothing: the automatic
scenarios are as before.

### Decision Coverage

All trackable CONTEXT.md decisions are honored by shipped artifacts (9 of 9).

### Test Quality Audit

| Test File | Linked Req | Skipped | Circular | Assertion Level | Verdict |
|---|---|---|---|---|---|
| `surface_loss_win32.rs` | APP-15 | 0 | No: window against the capture, and at least 3 colours | Behavioral | Good. The automatic part proves nothing about a GPU; the part for a person does, for a loss that the test causes |
| `render_thread.rs`, `host.rs` unit tests | APP-15 | 0 | No | Behavioral | Good |
| `skia_handles.rs` unit tests | APP-15 | 0 | No | Value | Good; real old versions tried by hand in the first report |
| `draw_ops.rs`, `images.rs`, `bitmap_image.rs` | APP-16 | 0 | No | Value | Good |
| `visuals.rs`, `composition.rs`, `panels_composition.rs` | APP-16 | 0 | No | Behavioral | Good |
| `text_input.rs` underline | TOOL-07 | 0 | Partly: the expected column comes from the port's own text engine | Value | Accepted: this is the owner's decision of 2026-12-29 |

**Disabled tests on requirements:** 0. **Blocking circular tests:** 0. **Weak assertions:** 0.

### Anti-Patterns Found

No `TBD`, `FIXME`, `XXX`, `TODO`, `HACK`, `todo!()` or `#[ignore]` added by the phase. No stub. The two warnings come from reading the code, not from a run.

| File | Finding | Severity | Impact |
|---|---|---|---|
| `crates/uno-host-win32/src/host.rs`, `empty_frame` | In a run that is **not** continuous, a frame that failed looks like "nothing changed". If the first frame of `run_application` fails, nothing asks again and the window stays blank until the next input. The plan covers continuous runs only, and all apps here are continuous | ⚠️ Warning | Noted under phase 15 in ROADMAP.md |
| `crates/uno-host-win32/src/surfaces.rs`, `present` | A loss is noticed only through an error of Skia or SwapBuffers. Point 5 did not settle this | ⚠️ Warning | Noted under phase 15 in ROADMAP.md |
| `fdac4e3a` | Not through CI yet | ℹ️ Info | A test for Windows only; on other systems the file is an empty `main`. Tests and clippy pass locally |
| Branch protection of `main` | `tests` and `tests-compiled` for macOS and arm64 are not required checks (read from GitHub today) | ℹ️ Info | Planned after the merge (D-03), waits for the owner. The rule "every system before a merge" holds only then |
| `tracking/deviations/12-06-lost-surface.md` | The last paragraph says that software after a real GL driver "was not proven when this was written" | ℹ️ Info | Still true as a sentence; point 4 is the proof now |
| `crates/uno-skia-sys/src/lib.rs`, `locate_library` | When `UNO_SKIA_LIB` names no file, it is ignored without a word and the cached library is used. Old behaviour, and the library that loads is checked | ℹ️ Info | A typing error in the variable goes unnoticed |
| Animated images | All frames stay in memory, up to 512 MB; phase 12.1 (LAYT-14) changes that. With `DecodePixelWidth` an image can need up to 1 GB for a moment | ℹ️ Info | Goes away with phase 12.1 |

## Human Verification Required

None. The owner's five points and the prohibitions are answered.

## Gaps Summary

No gap. The owner's five points and the question on the prohibitions are answered, and the plan has its summary.

---

_Verified: 2026-12-30T15:23:56Z_
_Verifier: Claude (gsd-verifier)_

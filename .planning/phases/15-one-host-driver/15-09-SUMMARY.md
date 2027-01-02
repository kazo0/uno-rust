---
phase: 15-one-host-driver
plan: "09"
subsystem: hosting
status: human_needed
completed_tasks: 1
tested_commit: 560e0c00780206af76659ce9f15ffa92780bc6b2
requirements: [HOST-01, HOST-02, HOST-03]
requirements-completed: []
tags: [host-driver, catalog, verification]
---

# Plan 15-09 — Checks across all three hosts

**Open on 2027-01-02.** The Windows session could read zero of the 100 sample points from each window. Eleven scenarios failed locally. [Windows CI](https://github.com/kazo0/uno-rust/actions/runs/53285852509/job/165019021387) passed the unfiltered workspace run on the same code, including all 15 Windows scenarios. The owner has yet to perform the six hands-on checks. The phase remains open under the owner's decision of 2027-01-01.

## Task 1 — Automated checks at `560e0c00`

| Check | Result |
|---|---|
| Workspace build and Clippy with all targets and warnings denied | Passed on Windows |
| `cargo test --workspace --no-fail-fast -- --skip synthetic_touch_and_pen_streams_arrive_as_input_events` | Exit 101. Standard Rust harnesses reported 6,691 passes, one ignored doctest in control_template.rs and one filtered desktop injection test. The custom Windows harness separately reported 4 passes and 11 failures. |
| `port-status --check` | Passed with that test log and closed phases 1 through 9 |
| `stub-gate`, `core-purity`, `skia-gate` | Passed |
| `image-diff --all` | 83 fresh comparisons and one stored comparison, zero failures |
| Compiled Fluent and catalog | 558 Fluent tests passed. The local compiled catalog run exited 1 at the same 11 screen reads after 115 standard passes. The two remaining targets passed separately (4 top navigation, 2 touch page). Compiled Clippy passed. |
| Linux cross-target Clippy | Passed on x86_64-unknown-linux-gnu with one existing manifest warning for the unused uno-host-headless dependency in uno-host-win32. |
| Windows release builds of catalog and the scene example | Both passed. |
| `browser_metrics` | 3 passed |
| Release WebAssembly package and catalog measurement | 8 files, 20,291,714 wasm bytes. 31 assertions passed. |
| Browser input-fonts, pump and surface | 363, 249 and 168 assertions passed, respectively |
| Browser catalog pairs | 564 assertions passed. All 65 raster and 195 WebGL comparisons passed against browser references and the Windows bounds. |
| `cargo xtask size` | 7,019,520 bytes, 100,454 below the fixed maximum |
| Plan gate | Passed with all eleven plan IDs against main |

The desktop injection test is filtered locally because it sends real input. The Windows CI job ran the unfiltered suite with pipefail and succeeded. The screen failure also occurred before the review fixes. Only `surface_loss_win32` failed in the local workspace. Its four passes were `no_picture`, `nothing_changed`, `bad_capture` and `ten_empty_runs`. The eleven failures were `creation_fails`, `lost_then_software`, `lost_then_again`, `reset_reported`, `empty_frames`, `close_order`, `ten_starts`, `first_frame_fails`, `delayed_animation`, `idle` and `idle_minimised`. The last two recorded unchanged frame and wake counts over five seconds before failing the screen check. Point 6 in [the checklist](15-OWNER-CHECKS.md) reruns the full harness.

The capture of `hello --gl` passed the GL image policy with **0 of 70,236 pixels different** at 100%. The renderer fell back to software because this session offers OpenGL 1.1.0 and it requires 2.0. **Point 5 is required** on a graphics card. The reset scenario logged injected status `0x8254` and entered recovery. A physical reset remains untested here.

The local preparation ran `git lfs pull`, the source comparison against the tested commit and `tools/fetch-skia.ps1`. Both requests to the temporary server on 127.0.0.1 returned 200. The response for `/catalog.wasm` matched the release file and had type `application/wasm`. The server was stopped. The change from `18665065` leaves the three golden directories, Cargo.lock and size-budget.toml unchanged.

## Windows size

The same dist build of `hello` measured **7,011,840 bytes** on main at `18665065` and **7,019,520** at `560e0c00`. The increase is **7,680 bytes** of the 27,000 allowed. The fixed maximum is 7,119,974. An initial baseline run used a separate Cargo target directory. The size tool still read the old binary in the default directory and reported 7,468,032. Rebuilding in the default directory confirmed the fresh baseline also measured in the separate directory.

These figures come from the plan summaries at their respective bases. Several plans ran in parallel and main advanced between runs. Use the comparison above for the net phase cost.

| Plan | Bytes attributed | Measurement |
|---|---:|---|
| 15-01 | +1,024 | Shared driver and headless host |
| 15-02 | +512 | Queue and timers |
| 15-03 | +2,560 | GL reset query |
| 15-04 | +4,608 | End of the app, linked in 15-08 |
| 15-05 | +1,024 | Display scale |
| 15-06 | 0 | Browser changes. The separate wasm increase of 13,292 exceeded its 10,000-byte plan limit by 3,292. The owner approved per-plan overages within the fixed total on 2027-01-01. |
| 15-07 | +2,048 | Windows host |
| 15-08 | 0 additional | The 8,192-byte link step comprises 4,608 in 15-04 and 3,584 in 15-11. |
| 15-09 | 0 | Documentation only |
| 15-10 | 0 | Initial cleanup changes, before review |
| 15-11 | +2,048 | −1,536 initially and +3,584 at link time |
| Review fixes | −5,632 | 7,025,152 → 7,020,544 → 7,019,520. The final teardown fixes left that measurement unchanged. |

## Task 2 — Owner verification pending

All six points in [15-OWNER-CHECKS.md](15-OWNER-CHECKS.md) remain **not done**. The result cells are blank. Record the owner's words, date, device type and commit when supplied. Only then add the actual reset outcome to [the deviation](../../../tracking/deviations/15-03-asks-for-a-reset.md). A lack of driver telemetry after a successful real trial has the interpretation in D-08. No trial has been reported.

## Carryover and review

The [carryover list](../../research/v1.0-CARRYOVER.md) records CO-54, CO-63, CO-65, CO-66, CO-71, CO-73 and CO-161, including the original red run for CO-66. Phase 24 owns image reloading after scale changes (CO-176). The C interface still reports another frame throughout a delay (CO-177) and needs a timestamp contract for input after idle (CO-178).

The [security audit](15-SECURITY.md) found no blocking threat at this commit. Late thread teardown can retain the tree until process exit if framework storage has already been destroyed. A normal close still releases it. App-owned thread-local destructors must respect their own lifetime ordering. Phase 28 tracks recursive scale changes in plan 28-09.

## Self-Check: OWNER VERIFICATION PENDING

The local screen failures remain visible alongside the successful Windows CI result. No human outcome, physical GPU result or completed requirement is inferred from an automated check.

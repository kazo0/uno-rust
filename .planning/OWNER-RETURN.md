# For the owner's return

The owner is away from 2027-01-01 to about 2027-01-22. Work goes on. Hands-on checks and open decisions are collected here, one row for each phase. A phase with an open check is merged, but not done.

## Approved on 2027-01-01 ("yes to all")

1. Push each phase, open its PR and merge it into `main` once all required checks are green, without the code-owner review.
2. Finish phases 13, 14, 15 and 28, then go on through the roadmap while hands-on checks are open. No check counts as done.
3. The packages and tools in `research/STACK.md`, as one set.
4. The recommended answers 16 to 25 in `research/SUMMARY.md`.
5. One plan may go over its own size limit if the total budget (`max_bytes`) still holds. The total is never raised.
6. Build and run the catalog on the Mac in its own folder, without installing anything or changing settings.
7. The four questions of phase 14: keep all three behaviours, and agreed.

New reference pictures, a higher size budget and packages outside the set still wait for the owner.

## Checks by hand

| Phase | List | State |
|---|---|---|
| 13 | `phases/13-touch-and-scrolling/13-OWNER-CHECKS.md` | open, about ten minutes, a Windows touch screen or a phone is needed |
| 14 | `phases/14-text-keys-and-theme-animations/14-OWNER-CHECKS.md` | open, about ten minutes, a Japanese input method is needed |
| 15 | `phases/15-one-host-driver/15-OWNER-CHECKS.md` | Open. Use commit `560e0c00` on a local Windows desktop with a graphics card and a browser. |
| 16 | `phases/16-shared-desktop-loop/16-03-SUMMARY.md` | Open. Verify 30-frame display timing on a connected Windows desktop and move the window between monitors with different scales. [Windows CI](https://github.com/kazo0/uno-rust/actions/runs/53338029612/job/165183747957) passed all 15 surface scenarios and pointer injection. |
| 28 | `phases/28-app-faults-that-end-or-hang-the-app/28-OWNER-CHECKS.md` | Open. Try the ten faults on Windows, repeat them, optionally run the Chrome measurement and close the example normally. |

## Decisions

| Phase | Question | Recommendation | Where |
|---|---|---|---|
| 13 | The glide of a flicked list ends with the list and does not go on in the page | Keep it | 13-OWNER-CHECKS.md, decision 1 |
| 13 | Plan 13-07 changed two files outside its list | Agree | 13-OWNER-CHECKS.md, decision 2 |
| 13 | The findings on 29 "must not" rules and on the three larger faults of the review | Agree | 13-OWNER-CHECKS.md, decision 3 |
| 15 | If a thread ends before the app closes or a retained root loses access to framework tables, the framework can retain objects until process exit. This prevents late release callbacks from aborting the process. | Accept T-15-11 | 15-SECURITY.md, accepted risks |
| 16 | Nine choices for the shared desktop loop, D-03 to D-11: a new crate `uno-host-winit`, one entry point, a new option `--software`, and others | Keep them. The Linux window feature adds 1,664,424 bytes. The default build has 59,950 bytes free under its limit. | 16-CONTEXT.md and 16-06-SUMMARY.md |
| 28 | A line whose dashes are finer than a thousandth of its thickness is drawn solid; in Uno it can take Skia minutes | Keep it | tracking/deviations/28-02-dashes-too-fine-to-see.md |
| 28 | Above a cost limit the ends of a dashed line are not trimmed, so half a pixel of a dash can show behind a flat end | Keep it | tracking/deviations/28-02-no-cut-of-many-dashes.md |
| 28 | Keep the collection guard that can also stop a finite batch of more than 2,500 queued changes when observers respond to each change? | Keep it to bound memory while the queue doubles | 28-OWNER-CHECKS.md, open decision from 28-07 |
| 28 | The 100-binding chain used 200 of 300 handler levels and 560,480 of 655,360 bytes in debug. The median event cost rose 11% against a 10% target. Should the original half-limit reserve and event-cost targets still apply? | Keep the hard limits. Review the framework reserve separately and repeat the benchmark on an idle machine before changing its target. | 28-SECURITY.md, T-28-36 |
| all | The size limit of `hello` on Windows, 7,119,974 bytes. 100,454 are free after phase 15, and the plans of phases 16 to 28 may use more than that if each takes its full limit. Until you answer, phone parts go behind a feature and the total stays. | A new number, with the measured sizes of the merged phases | size-budget.toml, `cargo xtask size` |

## Found on the way

- The items of ListView and GridView draw no look for the pointer over them and none while pressed (13-10, older than phase 13). It is a gap against WinUI. Planned with phase 25.
- The tests in `surface_loss_win32` compare a window with the screen. Since 2027-01-01, 11:54, no program on the Windows PC can read the screen in the session of the agents: a test run of plan 28-06 on the old code very likely filled the memory, and Windows ended `dwm.exe`. Signing in again or a restart should bring it back. Then run `cargo test -p catalog --test surface_loss_win32` once.

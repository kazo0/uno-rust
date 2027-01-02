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
| 25 | `phases/25-phone-width-and-long-lists/25-03-SUMMARY.md` | Open. Check the default focus ring at the 15 stops without a system overlay and the four partially off-screen stops. At 1024 px with the pane open, check the long button, Lists and TabView Add. Lists needs 852 px of content width and can overflow between 900 and about 1170 px. Check the grouped list arrows at 150% and, at 390 px, Add at 150% and Add and Pinned at 200%. A page moved from a wide root to a narrow window can retain its wide state when no trigger matches. |
| 28 | `phases/28-app-faults-that-end-or-hang-the-app/28-OWNER-CHECKS.md` | Open. Try the ten faults on Windows, repeat them, optionally run the Chrome measurement and close the example normally. |

## Decisions

| Phase | Question | Recommendation | Where |
|---|---|---|---|
| 13 | The glide of a flicked list ends with the list and does not go on in the page | Keep it | 13-OWNER-CHECKS.md, decision 1 |
| 13 | Plan 13-07 changed two files outside its list | Agree | 13-OWNER-CHECKS.md, decision 2 |
| 13 | The findings on 29 "must not" rules and on the three larger faults of the review | Agree | 13-OWNER-CHECKS.md, decision 3 |
| 15 | If a thread ends before the app closes or a retained root loses access to framework tables, the framework can retain objects until process exit. This prevents late release callbacks from aborting the process. | Accept T-15-11 | 15-SECURITY.md, accepted risks |
| 25 | The choices of the research, D-03 to D-12, including the extra viewport update after a listener or ancestor moves | Keep D-05. The first menu opening showed 10 of 10 items. The largest increase in minimum page time was 0.99% across 21 pairs per page. | 25-CONTEXT.md, 25-04-SUMMARY.md and `tracking/deviations/25-04-viewport-after-transform.md` |
| 25 | The number `max_ms` for how long a page may take to open; pictures at a width of 390 px, yes or no | Measured numbers come with the phase | 25-CONTEXT.md |
| 28 | A line whose dashes are finer than a thousandth of its thickness is drawn solid; in Uno it can take Skia minutes | Keep it | tracking/deviations/28-02-dashes-too-fine-to-see.md |
| 28 | Above a cost limit the ends of a dashed line are not trimmed, so half a pixel of a dash can show behind a flat end | Keep it | tracking/deviations/28-02-no-cut-of-many-dashes.md |
| 28 | Keep the collection guard that can also stop a finite batch of more than 2,500 queued changes when observers respond to each change? | Keep it to bound memory while the queue doubles | 28-OWNER-CHECKS.md, open decision from 28-07 |
| 28 | The 100-binding chain used 200 of 300 handler levels and 560,480 of 655,360 bytes in debug. The median event cost rose 11% against a 10% target. Should the original half-limit reserve and event-cost targets still apply? | Keep the hard limits. Review the framework reserve separately and repeat the benchmark on an idle machine before changing its target. | 28-SECURITY.md, T-28-36 |
| all | The size limit of `hello` on Windows, 7,119,974 bytes. 100,454 are free after phase 15, and the plans of phases 16 to 28 may use more than that if each takes its full limit. Until you answer, phone parts go behind a feature and the total stays. | A new number, with the measured sizes of the merged phases | size-budget.toml, `cargo xtask size` |

## Found on the way

- Plan 25-02 implements ListView and GridView hover and press feedback from 13-10. Check short taps, scrolling and recycled rows on a touch device in 25-09. The pressed item and selection mark keep their size (D-10).
- The tests in `surface_loss_win32` compare a window with the screen. Since 2027-01-01, 11:54, no program on the Windows PC can read the screen in the session of the agents: a test run of plan 28-06 on the old code very likely filled the memory, and Windows ended `dwm.exe`. Signing in again or a restart should bring it back. Then run `cargo test -p catalog --test surface_loss_win32` once.

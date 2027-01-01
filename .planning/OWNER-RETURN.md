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

## Decisions

| Phase | Question | Recommendation | Where |
|---|---|---|---|
| 13 | The glide of a flicked list ends with the list and does not go on in the page | Keep it | 13-OWNER-CHECKS.md, decision 1 |
| 13 | Plan 13-07 changed two files outside its list | Agree | 13-OWNER-CHECKS.md, decision 2 |
| 13 | The findings on 29 "must not" rules and on the three larger faults of the review | Agree | 13-OWNER-CHECKS.md, decision 3 |
| 19 | Ten choices for the reader core, D-06 to D-15: ids of list items, dots for a password, a tree at most each 100 ms, PowerShell as the client in CI, and others | Keep them | 19-CONTEXT.md |
| 19 | May `windows` 0.62.2 and `accesskit_consumer` become packages of our own, for tests only? Other packages bring both already | Yes | 19-CONTEXT.md, D-14 |
| 19 | Screen reader support on by default in every app? It needs about 165,000 bytes more budget; now only the catalog has it | Your choice | 19-CONTEXT.md, D-07 |
| 19 | May two crashes be reported to the AccessKit project? | Yes | 19-CONTEXT.md, D-17 |

## Found on the way

- The items of ListView and GridView draw no look for the pointer over them and none while pressed (13-10, older than phase 13). It is a gap against WinUI. Planned with phase 25.

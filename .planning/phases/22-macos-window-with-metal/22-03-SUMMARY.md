---
phase: 22-macos-window-with-metal
plan: 03
subsystem: infra
tags: [macos, metal, ci, probe, swift, cametallayer]

requires: []
provides:
  - "The workflow macos-window: no required check, read rights only, no secret; 22-04 and 22-08 go on with it"
  - "tools/macos/probe.swift, which also runs by hand on a real Mac"
  - "Answers to A2, A3, A4, A5, A8 and A15, from two sets of 20 rounds on hosted Macs"
affects: [22-04, 22-06, 22-07, 22-08, 22-09]

actuals:
  tokens: 7981
  tasks: 2
  commits: 7
  plan_head_before: e19ff62b3027e0312ccf961139396965926d04a2
  plan_head_after: 3750f37dec97476b887c3ae644391be1d71f75ac

tech-stack:
  added: []
  patterns:
    - "What was drawn in a window on a hosted Mac is checked with screencapture; the presented time is 0 there for every picture"
    - "In a flipped view the upper left corner of a layer is contentsGravity bottomLeft"

key-files:
  created:
    - .github/workflows/macos-window.yml
    - tools/macos/probe.swift
    - tools/macos/README.md
  modified: []

key-decisions:
  - "The word for the transaction way is cannot tell, by the rule written before the runs; the way stays and is built behind its switch (D-08)"
  - "The limit of the wait in a resize is 250 ms: the longest wait was 162 ms, twice that is above the cap"
  - "The set of 20 was run a second time, because in the first one the probe held the picture at the wrong corner"

patterns-established: []

requirements: [APP-14]
requirements-completed: []

duration: about 45min
completed: 2027-01-01
status: complete
---

# Phase 22 Plan 03: Probe of the hosted Mac Summary

**A window with Metal works on a hosted `macos-26` machine, and so do screenshots, full screen and keys from our own queue. The time at which a picture was shown is always 0 there, so the rule for the transaction way gives "cannot tell".**

## The runs

| Run | Commit | What | Use |
|---|---|---|---|
| [53181869869](https://github.com/kazo0/uno-rust/actions/runs/53181869869) | `e6dc3623` | 1 machine, parts `machine` and `frames` | the first window |
| [53182161035](https://github.com/kazo0/uno-rust/actions/runs/53182161035) | `84719906` | 1 machine, all eight parts | check of the program |
| [53182468372](https://github.com/kazo0/uno-rust/actions/runs/53182468372) | `3ef3a2c9` | 1 machine, a drawable that is kept | check of the program |
| [53182747657](https://github.com/kazo0/uno-rust/actions/runs/53182747657) | `e119daa9` | **set 1**: 10 machines, 20 rounds | all numbers but the corner of the pin |
| [53183849722](https://github.com/kazo0/uno-rust/actions/runs/53183849722) | `85e261a4` | 1 machine, upper edge and corners | found the fault |
| [53184139230](https://github.com/kazo0/uno-rust/actions/runs/53184139230) | `244ac1d5` | **set 2**: 10 machines, 20 rounds | the set that counts |

All six were green, no part hung, and each of the 40 rounds of both sets printed all eight lines.

**Why there are two sets.** The plan allows a second one only after a fault of the probe. The fault: the pin held the lower left corner and not the upper left one (see "Finding for 22-04"). It was found because a late picture in set 1 left 6 pixels free at the right and none below. Nothing was chosen between the sets: where both measured the same thing, the worse number counts.

## Answers

Set 1 is run 53182747657, set 2 is run 53184139230.

| Assumption | Rule | Numbers | Answer | What follows |
|---|---|---|---|---|
| **A2** a window gets drawables | count the calls of `nextDrawable` that gave none | 0 of 9,200 in set 1, 0 of 9,200 in set 2. Also 0 while the window was covered and after `orderOut`. Middle value 0.1 ms, longest 169.4 ms (set 1) and 182.1 ms (set 2) | **yes** | 22-04 and 22-06 can test with a real layer. Nil comes only from a fake or from drawables that the test holds. `nextDrawable` does not tell that a window is hidden; only the occlusion state does |
| A2, second half: when pictures are shown | `presentedTime` above 0 | 0 of 9,200 in each set. Each handler was called, each with the time 0. A drawable that was kept for half a second had no time either (40 of 40 rounds) | **cannot be measured on a hosted Mac** | see "Notes for the next plans", 22-06 |
| **A3** screenshot from a step | the file exists and the frame is in it | 320 of 320 pictures in each set while the window grew, 20 of 20 of the whole screen in each set | **yes** | 22-08 may use `screencapture`, of a window and of the whole screen |
| A3, wheel | not asked | | | reason in the plan |
| **A4** widest strip with the pin | pixels at the right and the lower edge, 50 steps of 6 by 4 points | set 2: 4 of 160 pictures had a strip, the widest **12 by 8 pixels**, two steps. Set 1: 8 of 160, 6 pixels at the right. At rest: none in 40 of 40 | **a strip is there now and then** | the page colour behind the picture (22-06) is needed; the owner judges by hand |
| **A5** the transaction way | the rule of the plan, applied by a script | steps with a time above 0: 0 of 50 in each of the 20 rounds, for the pin **and** for the transaction. "holds" in 0 rounds, "does not hold" in 0 rounds, in both sets | **cannot tell** | `RESIZE_IN_TRANSACTION` stays false; 22-06 builds the way behind its switch (D-08) |
| **A8** longest wait in the callback | from the order to the finished frame | pin: 125.7 ms (set 1), 118.6 ms (set 2). Transaction: 24.8 ms (set 1), **162 ms** (set 2). Above 100 ms: 3 of 4,000 steps; the callback gave up on 2 of them (`late`), the third began its wait a little later than its frame. 95 % took at most 5.3 ms | **100 ms is too short now and then** | twice 162 ms is more than the cap, so 22-04 takes **250 ms** |
| **A15** the scale | `backingScaleFactor` | 100 % in 40 of 40 rounds | **yes, 1.0** | 22-08 compares the window with the half at 100 % |

**The transaction way, beside the rule.** The rule looks only at `presentedTime`, and that says nothing here, so the word stays "cannot tell". But the screenshots do say something: with the transaction the pictures arrived. 159 of 160 pictures in set 2 were filled to the edge while the window grew, one had a strip of 4 pixels below; in set 1 it was 160 of 160. At rest the last picture was there in 40 of 40 rounds. So the report that this way "shows nothing" is not what a hosted Mac did when the main thread called `present()`. This is no "holds". The screenshots start directly after a step, so they are not taken at evenly spread moments.

### The other parts

| Part | Numbers, the same in both sets unless said |
|---|---|
| `machine` | "Apple Paravirtual device", macOS 26.7.3, one screen of 1024 by 768 points, 60 Hz, title bar 32. Free area 1024 by 674 in the first round of each machine and 1024 by 677 in the second |
| `machine`, the window of 1024 by 720 | **It does not fit.** AppKit made it lower by itself: 642 high in the first round, 645 in the second. Width 1024 fits |
| `frames` | 120 frames with a timer at 60 Hz. Distance between two starts, middle value of a round: 16.7 to 23.8 ms; within 10 % of 16.7 ms in only 7 of 20 rounds in each set. Mean 16.8 to 31.4 ms. The drawing took 0.2 ms in most rounds, so `Thread.sleep` wakes late, not the layer |
| `queue`, not activated | the event left the queue, the **menu item got its key, the view did not** (40 of 40) |
| `queue`, activated | the view got its key and the menu item its action (40 of 40) |
| `fullscreen` | in and out worked in 40 of 40, 0.5 to 0.8 s each way, once 1.8 s. Only two sizes each way: in 400 by 332, then 1024 by 768; out 1024 by 736, then 400 by 300. The last drawable had the size of the view in 80 of 80 |
| any part | no error of a command buffer, no drawable with another size than asked |

**Two rounds on one machine** differ much in the longest wait, for example 4.6 and 125.7 ms with the pin (set 1, machine 8) and 4.3 and 162 ms with the transaction (set 2, machine 3). These are single stops of a shared machine. The slower one counts, as the plan says.

## Finding for 22-04: the upper left corner is `bottomLeft`

`contentsGravity` of a layer counts "top" as the largest y. In a flipped view, and winit's view is one, y grows downwards, so `topLeft` holds the **lower** left corner. Measured in the flipped view of the probe, with a picture of 300 by 225 in a layer of 400 by 300, 20 of 20 rounds of set 2. It was not measured with winit itself; that winit 0.30.13 answers `isFlipped` with true was read in its `view.rs`, lines 159 to 162.

| `contentsGravity` | free at the right | below | above |
|---|---|---|---|
| `topLeft` | 100 | 0 | 75 |
| `bottomLeft` | 100 | 75 | 0 |

D-08 wants the picture at the upper left corner. So the sublayer in winit's view needs `bottomLeft`, or a layer whose geometry is not flipped. 22-04 and 22-RESEARCH say "top left": as a picture that is right, as the name of the constant it is wrong. With the wrong one, the whole page would jump down and up during a resize.

## Notes for the next plans

- **22-04:** `bottomLeft`, see above. `wait_on_resize` = 250 ms. Start the live programs with `--activate`.
- **22-06, the corner:** the scenario `resize` reads the picture from the texture, so it cannot see a wrong gravity. Only a screenshot can, with a picture that is smaller than the layer, as `corners` of the probe does it.
- **22-06:** two criteria cannot be met on a hosted Mac as they are written, because `presentedTime` is always 0 there:
  - Task 2, "`presentedTime` above 0 for at least 48 of the 50 steps". A way that works: a screenshot after a step that is at rest.
  - Task 3, the line `pace` "from the presented times". The starts of the frames can be measured. But with a plain sleep their middle value was within 10 % in 7 of 20 rounds only, so the limit would be red by chance. A sharper timer was not tried.
  - The probe can give the real answer on a real Mac in about 5 s, without any right: `./probe pin transaction`. That is the owner's Mac (D-06), which this plan did not use. If the presented times are there, the rule of the plan can be applied.
- **22-07:** both kinds of keys arrive through the queue when the app is active. `sendEvent:` by hand is not needed.
- **22-08:** the lane takes **642** as the height for the window and for its headless partner, at 100 %. The 26 pictures keep 1024 by 720. A screenshot works. 642 has no room to spare: the free area was 3 points smaller in the first process of every machine than in the second, and the cause is not known. So the lane should read the size that it got and stop when it is another one.
- **Workflow:** the probe now runs only by `workflow_dispatch`, which works when the file is on main. Until 22-04 adds a job, a run on a pull request has only a skipped job.

## Tasks

| Task | Commits |
|---|---|
| 1, tracer: a workflow that opens a window | `e6dc3623`, `84719906`, `3ef3a2c9` |
| 2: twenty rounds and the answers | `e119daa9`, `85e261a4`, `244ac1d5`, `3750f37d` |

The tracer was checked before Task 2: both commands of its `<verify>` gave 0 on `3ef3a2c9`, and the log had one line for each part. Both commands of Task 2 gave 0 for set 2.

## Deviations from Plan

**1. [Rule 1 - Bug] The pin held the wrong corner.** Found in set 1, fixed in `244ac1d5`, set 2 run. See above.

**2. [Rule 2] The probe asks a little more than the table of the plan.** All of it is in lines that the plan names:
- pictures while the window grows, not only at rest: at rest there is never a strip, so A4 would have no number
- the upper edge, and the corner of both gravities
- a drawable that is kept, to know that the time 0 is not a fault of the handler
- the distance between the starts of the frames
- a window of 1024 by 720, to see what AppKit does with it
- a picture of the whole screen, which 22-08 wants

**3. 695 lines and not 300.** The eight parts and the reading of the screenshots need them. It is no part of a product and is not built by cargo.

**4. Runs of `ci` were cancelled** for the commits of this branch, as the task said. They only change the probe.

**5. The workspace checks were not run.** The plan builds no Rust. `git diff --stat e19ff62b` has four files: the workflow, `probe.swift`, its README and this summary. So no test, size, picture or `Cargo.lock` can change.

**6. STATE.md, ROADMAP.md and REQUIREMENTS.md were not changed**, and no requirement was ticked, as the task said.

## Threats

| Threat | Result |
|---|---|
| T-22-09 | `pull_request`, `contents: read`, no secret, no kept credentials; the command of Task 1 gives 0 |
| T-22-10 | only the pinned checkout, nothing is downloaded, no artifact is made |
| T-22-11 | the lines have the name of the GPU, the version of macOS, sizes, times and counts. Screenshots stay on the machine and are deleted after reading |
| T-22-12 | two jobs at a time, 8 minutes for a set; now only by hand |

## Not checked

- Nothing was run on a real Mac: no 120 Hz, no scale of 200 %, no hand on the edge.
- Whether Skia draws right on this device (A1): the probe clears a texture and copies it. That is 22-02.
- The start by hand of the workflow: GitHub offers it only for a file on main.

## Known Stubs

None.

## Self-Check: PASSED

- The three files exist, and the seven commits are on the branch.
- The logs of both sets have 20 lines each for `pin` and for `transaction`.
- The word for A5 comes from a script that applies the rule of the plan to each round.
- No personal data in the diff: searched for names, addresses and user folders.

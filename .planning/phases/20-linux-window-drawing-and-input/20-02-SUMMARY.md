---
phase: 20-linux-window-drawing-and-input
plan: 02
subsystem: infra
status: complete
tags: [ci, linux, xvfb, openbox, sway, mutter, wayland, x11, touch]

requires: []
provides:
  - "tools/linux/display.sh: one command in Xvfb with openbox, or in sway, at a scale"
  - "tools/linux/mutter.sh and mutter_input.py: one command in mutter, with mouse, keys and touch"
  - "tools/linux/probe.sh: 20 starts of a display, with a table"
  - ".github/workflows/linux-window.yml: the lanes, started by a push to phase-20/**"
  - "Answers to A1 to A5 of the research; A6 stays open for 20-09"
affects: [20-03, 20-05, 20-06, 20-07, 20-08, 20-09]

tech-stack:
  added: []
  patterns:
    - "Input devices exist before the program starts; a lane waits for an answer, never for a fixed time"

key-files:
  created:
    - .github/workflows/linux-window.yml
    - tools/linux/README.md
    - tools/linux/install.sh
    - tools/linux/display.sh
    - tools/linux/mutter.sh
    - tools/linux/mutter_input.py
    - tools/linux/probe.sh
    - tools/linux/probe_window.py
    - tools/linux/sway_pointer.py
  modified: []

key-decisions:
  - "sway_pointer.py is an extra file: sway has no mouse without a device, and no package gives one that stays"
  - "mutter has one input session for a whole run; every caller passes its words on to it"
  - "20-03 gets desktop GL 4.6 through EGL on both systems"

actuals:
  tokens: 10300
  tasks: 3
  commits: 11
plan_head_before: 311b16ebcea972ce4d219aeb11fed751ab9bf946
plan_head_after: 14e2f7f6d5bba9a5bb128f0aa58e0e52866362a5
completed: 2027-01-01
duration: about 1 h, most of it waiting for CI
---

# Phase 20 Plan 02: Xvfb, sway and mutter on a machine of CI Summary

**Three displays without a screen on `ubuntu-26.04`, each with 100 %, 125 % and 150 %, mouse, wheel and keys, and
touch in mutter. Each worked in 20 of 20 starts on the last commit.**

## The result

[Run 53188320488](https://github.com/kazo0/uno-rust/actions/runs/53188320488), the last code commit:

| Lane | 100 % | 125 % | 150 % | hide and show | first line of the program, median | in all, median |
|---|---|---|---|---|---|---|
| x11 | 5 of 5 | 5 of 5 | 5 of 5 | 5 of 5 | 0.3 s | 0.6 to 0.7 s |
| sway | 5 of 5 | 5 of 5 | 5 of 5 | 5 of 5 | 0.2 s | 0.4 to 0.5 s |
| mutter | 5 of 5 | 5 of 5 | 5 of 5 | 5 of 5 | 0.7 to 0.8 s | 0.9 s, hide and show 4.5 s |

[Run 53188038906](https://github.com/kazo0/uno-rust/actions/runs/53188038906), one commit earlier with the same
scripts, had 20 of 20, 20 of 20 and 40 of 40. Its numbers are in the README. x11 and sway had no failed start
since their probe was finished (run 53183500167): 132 of 132 each. Both lanes may be made to block.

## The questions of the research

| | Answer | Line of the log |
|---|---|---|
| A1 | sway runs without a screen and gives 125 % and 150 %. Shown with GTK; winit follows in 20-03 | `window 400x300 scale 1.25`, `picture 500x375` |
| A2 | mutter sends touch, with one finger. It needs PipeWire running. There is no "cancel" | `touch-begin 213.602,180.773`, `touch-end 229.75,180.773` |
| A3 | `gdctl` takes 1.25 without a setting; mutter 50.1 has none for it any more | `window 400x300 scale 1.25` |
| A4 | The program draws its title bar | `mutter offers zxdg_decoration_manager_v1: no` |
| A5 | Desktop GL 4.6 and GLES 3.2 through EGL in all three, and through GLX in x11 | `OpenGL core profile version: 4.6 (Core Profile) Mesa 26.2.4-1ubuntu1~26.04.1` |
| A6 | Open. It needs pictures of the app; 20-09 answers it | - |

## The red runs and their causes

| Run | What was red | Cause and fix |
|---|---|---|
| 53182050424 | x11, sway: no event | PyGObject gives `None` as the event; the program asks the controller now. A hidden X11 window is not found again, so its number is asked once |
| 53183217432 | sway: no motion | sway sends only "enter" when the pointer jumps into a window, and GTK keeps that one. In this run a time was negative too: the clock of the machine went back. The probe uses `/proc/uptime` |
| 53183704286 | mutter: first move and first finger lost | mutter makes a device with its first event; the devices are made before the program now |
| 53184031893, 53185150188, 53185690249 | mutter: click lost now and then | see below |
| 53186096432 | mutter: 0 of 40 | made the same fault happen each time, with one move only |

**The lost click.** I first blamed the opening effect of mutter and waited for it; one run was green by luck and the
next had 16 of 20. The Wayland messages of 40 starts showed the cause: the first move of a *new* mouse makes the
window hear "enter", "leave" and "enter" within about 20 ms, 0.14 s after the window opened and also 4 s after it. Each
start opened a second session, and so a second mouse. Now `mutter.sh` keeps the only session: 0 of 40 became 40 of 40.

## Deviations from Plan

**1. [Rule 3 - Blocking] One file more: tools/linux/sway_pointer.py.** sway offers a window a mouse only while a
mouse device exists, and its headless backend has none. No package gives one that stays. The file speaks the Wayland
protocol with the standard library of Python, 73 lines. It also turns the wheel, because `swaymsg` sends 1 where
the protocol wants 120 for a notch (read in the source of sway 1.11, not measured).

**2. [Rule 3 - Blocking] mutter needs PipeWire** for the place of a finger, so install.sh installs it and mutter.sh starts it.

**3. mutter_input.py has two parts.** `serve` is started by mutter.sh. Without an argument it reads words from its standard
input, as the plan says, and passes them on. There is no word for cancel, because the interface has none.

**4. More commits and pushes than tasks.** 11 commits, 11 pushes, as a lane can be tried only in CI.

## Not applicable

The checks of the workspace, clippy, the pictures and the size were not run: the plan changes no Rust code. `git diff
--exit-code --stat BASE -- . ':!tools/linux' ':!.github/workflows/linux-window.yml' ':!.planning'` is empty. No golden,
policy, budget, crate or other workflow changed.

## What the pushes started

Only `linux-window`. `ci` and `wasm-dotnet` listen to pushes to main and to pull requests, `plan-gate` to pull requests only.
No pull request was opened. The first push also carried the six documents of phase 20 that were on the local main and not
yet on GitHub (7b408887 to 311b16eb).

## For the next plans

- **20-03:** desktop GL through EGL. sway says scale 2 in the first frame, then 1.25. A window floats there with
  and without an app_id: sway takes a missing one as an empty name (`sway/criteria.c`).
- **20-05:** in sway use `sway_pointer.py wheel 1`, not `press button5`. A jump into a window gives "enter" and no motion.
- **20-06:** sway 1.11 never tells a window that it is suspended (the word is nowhere in its source); mutter does after about 3 seconds.
- **20-08:** wait until the app has heard a move before a click. A minimised window may come back at 0,0 in mutter
  without GNOME Shell, unless it was maximised before. Show it with Alt and Tab (`key 56 15`).
- **20-07:** x11 and sway reached 20 of 20 and may block. Two of 30 installations stood still for minutes in
  the download; the second try worked (the README counts 27, one run earlier). `timeout-minutes` has to leave room for that.

## Threat Flags

| Flag | File | Description |
|------|------|-------------|
| threat_flag: local socket | tools/linux/mutter_input.py | `serve` opens a Unix socket through which a caller types and clicks. It is in the private folder of the run (mode 700), and both scripts refuse to run outside of CI |

## Not checked

- The times were measured with `WAYLAND_DEBUG=client` on, which probe.sh keeps so that a failed start shows its messages.

- winit itself in any of the three, two fingers, and any picture of mutter.
- `workflow_dispatch`, which works only when the file is on main.

## Known Stubs

None.

## Self-Check: PASSED

The nine files exist, the 11 commits are on the branch, and every automated check of the three tasks was run with the
last commit: syntax, the grep over the workflow, two green lanes, touch in the log of mutter, six answers in the
README, no folder of a user, and no other file changed. mutter.sh and install.sh end with 2 outside of CI.

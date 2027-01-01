# A window on Linux without a screen

These scripts run a program in a real X server or a real Wayland compositor on a machine of CI
(`ubuntu-26.04`). Nothing here is needed on a PC, and nothing here builds Rust.
The workflow is `.github/workflows/linux-window.yml`. A push to a branch named `phase-20/...` starts it.

| File | What it does |
|---|---|
| `install.sh LANE` | installs the packages of `x11`, `sway` or `mutter` and prints their versions; CI only |
| `display.sh LANE SCALE -- COMMAND` | runs one command in Xvfb with openbox (`x11`) or in `sway` |
| `mutter.sh SCALE -- COMMAND` | runs one command in mutter, the compositor of GNOME, on a private bus; CI only |
| `mutter_input.py` | mouse, keys and fingers for mutter, as words on its standard input |
| `sway_pointer.py` | the mouse that sway needs to have one at all, and its wheel |
| `probe.sh LANE RUNS` | starts a display again and again with a small window in it, and measures |
| `probe_window.py` | that window: it prints its size, its scale and each event |

## Start a program in a lane

```sh
bash tools/linux/install.sh sway
bash tools/linux/display.sh sway 1.25 -- target/debug/catalog --page Buttons
bash tools/linux/mutter.sh 1.5 -- target/debug/catalog --page Buttons
```

The screen has 1920 x 1200 pixels at each scale. The exit code is the one of the command. The log of
the display goes to the file in `UNO_LINUX_LOG`, else to `target/linux/LANE.log`.

## Input

The commands that `probe.sh` uses, and that work:

| | x11 | sway | mutter (words for `mutter_input.py`) |
|---|---|---|---|
| Move | `xdotool mousemove --window ID X Y` | `swaymsg seat - cursor set X Y`, in units of the scale | `move X Y`, in pixels of the screen |
| Click | `xdotool click 1` | `swaymsg seat - cursor press button1`, then `release button1` | `click` |
| Wheel, one notch down | `xdotool click 5` | `sway_pointer.py wheel 1` | `wheel 1` |
| The key A | `xdotool key a` | `wtype a` | `key 30`, the number of evdev |
| Touch | - | - | `touch down 0 X Y`, `touch move 0 X Y`, `touch up 0` |
| Hide | `xdotool windowminimize ID` | `swaymsg '[app_id="NAME"] move scratchpad'` | `key 125 35` (Super and H) |
| Show | `xdotool windowactivate ID` | `swaymsg '[app_id="NAME"] scratchpad show'` | `key 56 15` (Alt and Tab) |
| Picture | `xwd -silent -id ID` | `grim -g "X,Y WxH"` | only through PipeWire, not done |

What is easy to get wrong:

- **sway has no mouse and no keyboard by itself.** A window is offered them only while such a device
  exists, and the headless backend has none. `display.sh` keeps one of each alive for the whole run.
- **The wheel of `swaymsg` is no notch.** `press button5` gives a window 1 where the protocol wants 120
  (read in the source of sway 1.11, `sway/commands/seat/cursor.c`). Use `sway_pointer.py wheel`.
- **A pointer that jumps into a window may send only "enter" and no "motion"** (sway). A program that
  waits for a motion needs a second move.
- **sway 1.11 does not tell a window that it is hidden.** It only takes the focus away. Ask
  `swaymsg -t get_tree` for `visible`. mutter says "suspended" about 3 seconds after the window was hidden.
- **mutter makes a device with its first event, and a window misses that event.** `mutter.sh` makes the
  mouse, the keyboard and the touch screen before it starts the command.
- **mutter draws a new window smaller for a quarter of a second.** Clicks were lost in that time.
  `probe.sh` waits until the mouse finds the same point of the window twice.
- **mutter without GNOME Shell shows a window again at the place 0,0** after it was minimised, because its
  small built-in effect moves the picture there. A window that was maximised first is not affected.
- **The interface of mutter has no "cancel" for a finger.** A session that ends with a finger on the screen
  ends mutter 50.1 with a failed assertion; `mutter_input.py` lifts all fingers at its end.

## Rules for a script

- `set -euo pipefail`. The X11 display removes `WAYLAND_DISPLAY` and `WAYLAND_SOCKET`, the Wayland ones
  remove `DISPLAY`.
- Wait for a socket, an answer or a line of the program, for 20 seconds at most. Never a fixed pause.
- `apt-get` has a limit and three tries. Once a mirror stood still for seven minutes, so the limits are short.
- One private folder below `RUNNER_TEMP` is the `XDG_RUNTIME_DIR` of the run.
- A trap ends the display, and the exit code is the one of the command.
- Software GL: `LIBGL_ALWAYS_SOFTWARE=1`, and sway itself draws with `WLR_RENDERER=pixman`.
- No second try of a start: a start that fails has a cause.
- Measure with `/proc/uptime`. The time of day went back during a run on a new machine.
- Never print the environment.

## How often it works

20 starts of each display in
[run 53184831220](https://github.com/kazo0/uno-rust/actions/runs/53184831220) on 2027-01-01. Each start
opens the window, waits for the right size and scale, moves the mouse in, clicks, turns the wheel and types
one letter; x11 and sway also take a picture, mutter also gets a finger. The times count from the start of
the display; "in all" ends when the display is gone. The first number is the median, the second the longest.

| x11 (Xvfb 21.1.22, openbox 3.6.1) | worked | first line of the program | in all |
|---|---|---|---|
| 100 % | 5 of 5 | 0.3 s (0.3 s) | 0.6 s (0.7 s) |
| 125 % | 5 of 5 | 0.3 s (0.3 s) | 0.6 s (0.6 s) |
| 150 % | 5 of 5 | 0.3 s (0.3 s) | 0.6 s (0.7 s) |
| hide and show | 5 of 5 | 0.3 s (0.3 s) | 0.7 s (0.7 s) |

| sway 1.11 | worked | first line of the program | in all |
|---|---|---|---|
| 100 % | 5 of 5 | 0.2 s (0.3 s) | 0.4 s (0.4 s) |
| 125 % | 5 of 5 | 0.2 s (0.2 s) | 0.4 s (0.4 s) |
| 150 % | 5 of 5 | 0.2 s (0.2 s) | 0.4 s (0.4 s) |
| hide and show | 5 of 5 | 0.2 s (0.2 s) | 0.4 s (0.4 s) |

| mutter 50.1 | worked | first line of the program | in all |
|---|---|---|---|
| 100 % | 5 of 5 | 0.9 s (1.0 s) | 1.2 s (1.4 s) |
| 125 % | 5 of 5 | 0.9 s (0.9 s) | 1.2 s (1.2 s) |
| 150 % | 5 of 5 | 0.9 s (0.9 s) | 1.2 s (1.2 s) |
| hide and show | 5 of 5 | 0.9 s (0.9 s) | 4.5 s (4.9 s) |

The installation took 14 to 29 seconds.

## The kind of GL

The same in all three displays, through EGL, and in x11 also through GLX: **desktop GL 4.6** (core profile)
and GLES 3.2, Mesa 26.2.4, renderer `llvmpipe (LLVM 22.1.2, 256 bits)`. This is what the machine offers
(`eglinfo -B`, `glxinfo -B`); no program of ours has drawn with it yet.

## The open questions of the research

| Question | Answer |
|---|---|
| A1 Does sway run without a screen and give 125 % and 150 %? | Yes. The window hears 1.25 and 1.5 through `wp_fractional_scale_manager_v1`, and its picture has 500 x 375 and 600 x 450 pixels. Its first frame still says 2, the next whole number. Shown with GTK 4; winit follows in 20-03. |
| A2 Does mutter send touch without a user session? | Yes: `touch-begin`, `touch-move` and `touch-end` arrive. It needs a running PipeWire, because a finger has its place in a screen cast. Shown with one finger. There is no "cancel". |
| A3 Does mutter offer 125 % without a setting? | Yes. `gdctl set --scale 1.25` is enough; mutter 50.1 has no setting for it any more. |
| A4 Does the program draw its title bar under mutter? | Yes, mutter does not offer `zxdg_decoration_manager_v1`. It offers `wp_fractional_scale_manager_v1` and `wp_viewporter`. sway offers all three. |
| A5 Does desktop GL 3.3 or newer come through EGL? | Yes, 4.6 on X11 and on Wayland, so 20-03 gets desktop GL. GLES 3.2 is there too. |
| A6 Are Mesa's pictures the same between two runs? | Open. It needs pictures of the app; 20-09 answers it. |

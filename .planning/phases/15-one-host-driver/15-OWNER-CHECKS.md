# Checks by the owner: one host driver

**Commit to check** `560e0c00`
It has all plans of phase 15 and the fixes of the reviews. What comes after it in phase 15 is documents.

Six points, about ten minutes and the time of the builds. Do them **at the machine itself**, on a PC with a real graphics card, not through remote desktop:
there Windows gives only a software OpenGL, and the scale of the display is that of the other PC.

Write "ok", "not ok" with what you saw, or "not done" for each point.

## Preparation

In PowerShell 7, in the folder of the repository, on a branch that has the commit:

```powershell
git lfs pull
git diff --stat 560e0c00 HEAD -- . ':!.planning' ':!tracking' ':!.github'
pwsh -File tools/fetch-skia.ps1
cargo build --release -p catalog
cargo build --release -p uno-host-win32 --example scene
pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Release -TimeoutSec 3600
```

- The `git diff` line must print nothing. Then the code is that of `560e0c00`. If the branch has more phases by now, keep this page open in a browser and go
  to the commit itself: `git switch --detach 560e0c00`.
- The builds take a while. The last one must end with a line that begins with `PACKAGE_OK`. It needs .NET SDK 11.0.101 with its Emscripten workload, and the
  Rust nightly that the script names.

## 1. Windows, use

```powershell
cargo run --release -p catalog -- --page TextInput
```

1. Click into a text box, type, scroll the page.
2. Page **Dropdowns**: open a list and choose something.
3. Page **RangeProgress**: drag the window by its title, and change its size at an edge, while the ring turns.
4. Minimise the window for ten seconds and restore it.

Expected: every change comes at once. The ring also turns while you drag. The page is there after the restore.

## 2. Windows, scale of the display

The same window. Go to **Settings**, **System**, **Display**, **Scale**, choose another value, look at the window, and go back to the old value. With two
monitors of different scales, drag the window from one to the other instead, and change its size there.

Expected: text and lines are sharp, and nothing keeps its old size or place.

**Known, not a fault:** the line around a box can stay a little thinner or thicker than on a page that is opened new, as in Uno. Pictures are not loaded again
for the new scale; phase 24 does that.

## 3. Restart of the graphics driver

The result is pending. Once the owner reports it, add the outcome to [the reset record](../../../tracking/deviations/15-03-asks-for-a-reset.md).

First this command. It opens a small window that closes by itself:

```powershell
cargo run --release -p uno-host-win32 --example scene -- --gl --frames 5
```

Copy the line `reset of the graphics driver: ...`. It names the function that the program asks, or says `none`.

Then:

```powershell
cargo run --release -p catalog -- --gl --page RangeProgress
```

Save your work in other programs. Press **Win+Ctrl+Shift+B** once. The screen goes dark for a moment, often with a beep. Wait ten seconds, then click another
page. Copy the lines in PowerShell that begin with `GL` or with `no robust GL context`, or say that there was none.

Expected: the page is there and works. How to read the lines:

| Lines | Means |
|---|---|
| `GL surface lost (the graphics driver reports a reset, status 0x....); making it again` | ok. The driver reported the reset, and the program asked |
| `GL surface lost` with another reason | ok. Skia or the window noticed it first; the page came back as in phase 12 |
| `GL surface lost`, then `GL context unavailable` with `falling back to the software context` | ok. The reset was seen, and the page came back without the graphics card |
| no line, and the page is there | ok. The driver kept the context or reported nothing; please say so |
| no line, and the page is gone or stands still | not ok |
| `no robust GL context` at the start | the driver refuses the kind of context that can tell about a reset. Go on, and copy the line |
| `falling back to the software context` at the start, before you pressed the keys | **not done**: there is no OpenGL here |

If the window hangs and cannot be closed, say so, and end it in the Task Manager. Nobody expects it any more, but no real driver has shown it yet.

## 4. Browser

```powershell
python -m http.server 8151 --bind 127.0.0.1 --directory target/wasm/release
```

The command needs Python 3 and does not end by itself: leave it running. Open `http://127.0.0.1:8151/` in Chrome or Edge.

1. Click, type and scroll, as in point 1.
2. Page **RangeProgress**: go to another tab for ten seconds and back. Minimise the browser and restore it.
3. Zoom with Ctrl and plus, twice, then Ctrl and 0.

Expected: as in points 1 and 2. Press Ctrl+C in PowerShell at the end to stop the small server.

## 5. Drawing with the graphics card

Only when 15-09-SUMMARY.md says that no agent could compare this picture. A tool gives the result, not the eye.

```powershell
cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png
cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png --policy image-diff-policy-gl.toml
```

Expected: the second command prints a line with `RESULT=PASS`. Copy this line.

- The display scale must be **100 %**. At 150 %, compare with `tests/golden/combined-basic-150.png`. At any other scale the result is `SIZE MISMATCH`, which
  says nothing.
- The text size of Windows must be **100 %** (Settings, Accessibility, Text size).
- If the first command prints `falling back to the software context`, the point is **not done**, also with `PASS`.

## 6. What the window really shows

One command. It opens and closes small windows by itself for about two minutes. Do not lock the PC in that time, and do not cover the windows.

```powershell
cargo test -p catalog --test surface_loss_win32
```

Expected: 15 lines that begin with `test surface_loss::` and end with `ok`, and no line with `FAILED`. Lines with `GL surface lost (... (injected))` are part of the
test.

The test reads its window from the screen. On the PC of the project no program could read the screen on 2027-01-01, because nobody was connected to the
desktop. So 11 of its 15 parts ended there with `only 0 of 100 points of the window were readable`, also with the program from before the fixes of the review. If you see that message, the point is **not done**.

## Results

Result is one of: ok, not ok (with what you saw), not done. Only the owner's answer goes in here. For the device write only its kind, for example "laptop, Intel
graphics": this file is public, so no names, no folders and no name of a PC. `git rev-parse --short HEAD` gives the commit.

| Point | Expected | Result | Date | Device | Commit |
|---|---|---|---|---|---|
| 1. Windows, use | Every change at once; the ring turns during the drag; the page is there after the restore | | | | |
| 2. Windows, scale | Text and lines are sharp; nothing keeps its old size or place | | | | |
| 3. Graphics driver: the line of `scene` | The name of a function | | | | |
| 3. Graphics driver: after the keys | The page is there and works; the lines that begin with `GL`, or "none" | | | | |
| 4. Browser | As in points 1 and 2 | | | | |
| 5. Graphics card | `RESULT=PASS`, without the line about the fall back | | | | |
| 6. What the window shows | 15 times `ok` | | | | |

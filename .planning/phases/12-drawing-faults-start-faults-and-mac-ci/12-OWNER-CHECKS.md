# Checks by the owner on Windows

**Commit to check:** `bc44b1a0`, branch `phase-12/planning`. It is the last commit of phase 12 that changes code.

Five points. Do them **at the machine itself**, on a PC with a real graphics card. Remote desktop has no graphics driver, so points 3 to 5 prove
nothing there.

## Preparation

In PowerShell 7, in the folder of the repository:

```powershell
git fetch origin
git checkout phase-12/planning
git pull --ff-only
git lfs pull
git diff --stat bc44b1a0 HEAD -- . ':!.planning' ':!.github'
pwsh -File tools/fetch-skia.ps1
```

- The `git diff` line must print nothing. Then the code is that of `bc44b1a0`, also when newer notes are on the branch.
- The last line downloads the Skia library and prints its path. It needs the .NET SDK.
- The first `cargo run` builds everything and takes a while.

## 1. Window and mouse

```powershell
cargo run -p catalog -- --page FlyoutsDialogs
```

Do not choose a theme on the Settings page of the catalog. Until the next change in Windows it would hide the theme of Windows.

**Place and choice**

1. Make the window small, so that "Show flyout" and "Show menu" are near its bottom or right edge.
2. Open "Show flyout" twice, then "Show menu" twice.
3. In the menu choose "Word wrap" or "Large", then open it again. ("Open" does nothing that you can see.)

Expected: each popup opens at the same place both times and inside the window. The tick has moved to what you chose.

**Theme**

A flyout, a menu and a tooltip close when the window loses the focus, as in WinUI. A click in Windows Settings therefore closes them before the theme
changes. So this part has two steps.

1. Click "Show dialog". The dialog stays open. Switch Windows Settings between Light, Dark and a contrast theme.
2. Go back to a normal theme, not a contrast theme. Start the script below in a second PowerShell window and click into the catalog. The script changes
   the app theme ten times, every 3 seconds, and ends with your own theme. Meanwhile open "Show flyout", then "Show menu". Then hold the mouse still over
   the menu button at the top left until its tooltip shows ("Close Navigation" or "Open Navigation"). A tooltip closes by itself after 5 seconds.

```powershell
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
$old = (Get-ItemProperty $key).AppsUseLightTheme
if ($null -eq $old) { $old = 1 }
$user32 = Add-Type -PassThru -Name User32 -Namespace Win32 -MemberDefinition '[DllImport("user32.dll")] public static extern bool SendNotifyMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);'
function Set-AppTheme($light) {
    Set-ItemProperty $key AppsUseLightTheme $light -Type DWord
    [void]$user32::SendNotifyMessage([IntPtr]0xffff, 0x1A, [IntPtr]::Zero, [IntPtr]::Zero)
}
try { 1..10 | ForEach-Object { Start-Sleep 3; Set-AppTheme (($old + $_) % 2) } } finally { Set-AppTheme $old }
```

The script as a whole has not been run yet; its parts have, except the change of the theme. If the catalog does not change its theme, say so in the
result.

Expected: the open dialog, flyout, menu and tooltip take each theme at once, without a flash of the old colours.

**Scroll bar**

1. Go to the page CommandsLayout and make the window lower until the page can scroll.
2. Move the mouse over the page, drag the scroll bar, then keep the mouse still beside the bar.

Expected: the bar appears when the mouse moves, and goes away about 2 seconds after the last move.

## 2. Look of the catalog

Same program. Look at a few pages, first in a wide window (it starts wide enough), then in a narrow one. Narrow means less than 641 px wide at 100 %
display scale.

Expected:

- Wide: the back arrow is above the menu button, in a row of its own. The items of the pane therefore start 40 px lower than without it.
- Narrow: the back arrow is beside the menu button.
- Nothing lies over something else.

## 3. Drawing with the graphics card

Set the display scale of Windows to **100 %** first. The picture has the size of the real window.

```powershell
cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-100.png
cargo xtask image-diff target/w32-gl-100.png tests/golden/combined-basic-100.png --policy image-diff-policy-gl.toml
```

Expected: the second command prints a line with `RESULT=PASS`.

- If the first command prints `GL context unavailable (...); falling back to the software context`, the point is **not done**, even with `PASS`.
- At a scale of 150 %, compare with `tests/golden/combined-basic-150.png`. At any other scale the result is `SIZE MISMATCH`, which says nothing.

## 4. Software after the graphics card, in the same window

```powershell
cargo test -p catalog --test surface_loss_win32 -- --scenario driver
```

A window with the page Toggles opens. After 120 frames, about two seconds, the program loses the surface on purpose. Move the mouse over the page,
click some switches and change the size of the window. Then close it.

Expected: the page stays in the window and the mouse still works. Here these two lines are right:

```
GL surface lost (frame 120 refused (injected)); making it again
GL context unavailable (surface refused (injected)); falling back to the software context
```

Then the same with:

```powershell
cargo test -p catalog --test surface_loss_win32 -- --scenario driver-again
```

Expected: the page stays or comes back, now drawn by the graphics card again. Only the line `GL surface lost ...` is printed.

If a run prints `There is no GPU here`, the point is **not done**.

## 5. A real loss

```powershell
cargo run -p catalog -- --gl
```

When the page shows, press **Win+Ctrl+Shift+B**. This resets the graphics driver; the screen goes black for a moment.

Expected: the page comes back and the mouse works. Look at the PowerShell window as well:

- `GL surface lost (...); making it again`: the surface was really lost. This is the full check.
- No line: your driver kept the surface. Write "ok, surface not lost".
- `falling back to the software context` at the start, before you press the keys: **not done**.

## Results

Result is one of: ok, not ok (with what you saw), not done.

| Point | Result | Date | Device and graphics card | Commit |
|---|---|---|---|---|
| 1. Window and mouse | TO FILL | TO FILL | TO FILL | TO FILL |
| 2. Look of the catalog | TO FILL | TO FILL | TO FILL | TO FILL |
| 3. Drawing with the graphics card | TO FILL | TO FILL | TO FILL | TO FILL |
| 4. Software after the graphics card | TO FILL | TO FILL | TO FILL | TO FILL |
| 5. A real loss | TO FILL | TO FILL | TO FILL | TO FILL |

If a check leads to a change of the code, points 1 and 2 are done again on the new commit.

## Decided already, nothing to do

- **Animated images** (owner, 2026-12-29): frames are decoded one at a time, as WinUI does, in the small phase 12.1 right after this one. Until then the
  limit of 128 Mi pixels (512 MB) for all frames together stays.
- **The two tests that failed on macOS:** decided, repaired and green. See 12-MAC-TESTS.md; no decision is open there.

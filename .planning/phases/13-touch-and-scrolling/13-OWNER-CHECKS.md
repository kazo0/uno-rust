# Checks by the owner: touch and scrolling

**Commit to check:** `e46f5213`. It has phase 14 and all fixes of the reviews in it. What comes after it in phase 13 is documents.

Five points, and a sixth on Windows, at most ten minutes and the time of the builds, on a Windows touch screen **or** on a phone. One device is enough.
Three decisions stand at the end. They need no device.

## Preparation

In PowerShell 7, in the folder of the repository, on a branch that has the commit:

```powershell
git lfs pull
git diff --stat e46f5213 HEAD -- . ':!.planning' ':!tracking' ':!.github'
```

The `git diff` line must print nothing. Then the code is that of `e46f5213`. If `main` has more phases by now, go to the commit itself: `git switch --detach e46f5213`.

### Windows with a touch screen

```powershell
pwsh -File tools/fetch-skia.ps1
cargo run --release -p catalog --features touch-page -- --page Touch --gl
```

### Phone

The build takes some minutes and needs the tools of `tools/wasm/build.ps1` (.NET SDK 11.0.101 with its Emscripten workload, and the Rust nightly
that the script names).

```powershell
pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Touch
ipconfig
node tools/wasm/serve-lan.mjs --address ADDRESS
```

- ADDRESS is the IPv4 address of the PC in the network that the phone is in too. `ipconfig` shows it.
- Windows asks once whether Node may be reached: allow it for **private networks only**.
- On the phone open `http://ADDRESS:8080/` in a private tab. The page "Touch" opens by itself.
- Press Ctrl+C when you are done. The server also ends by itself after 30 minutes.
- Windows keeps the rule for Node in its firewall. To take it away: **Windows Security**, **Firewall & network protection**, **Allow an app through
  firewall**, **Change settings**, choose "Node.js JavaScript Runtime", **Remove**. The way with the USB cable below needs no rule.

The server takes only a private address. If it says `ADDRESS_REFUSED`, the PC has no such address in this network. Then, or when the phone finds
nothing because the network keeps devices apart, an Android phone with a USB cable works too:

```powershell
adb reverse tcp:8080 tcp:8080
node tools/wasm/serve-lan.mjs --address 127.0.0.1
```

and on the phone `http://127.0.0.1:8080/`.

If the keyboard of the phone opens at a touch, close it, go on, and say so. It is a finding for a later phase.

## The points

To reach the lower parts, drag the page at a line of text between two parts.

1. **Menu.** Hold a finger for about a second on "Hold me (plain page)" at the top, lift it, tap an item. Then the same on "Hold me (inside a
   ScrollViewer)" at the bottom, but hold it there for **about two seconds**.
2. **List.** Drag it slowly. Then flick it. On Windows also click an arrow and the track of its scroll bar with the mouse:
   an arrow moves it by 16 pixels, which is less than half a row, the track by a page.
3. **Pages.** Swipe five times slowly, each time over **more than half** of the page, and five times fast. Swipe back when you are at the last page.
4. **Button.** Press it, slide off **to the side**, let go. Then press, slide off to the side and back on, let go.
5. **Zoom.** Put two fingers on a number and spread them. Lift one finger and move the other. Then spread two fingers fast and lift **both at once**.
   Tap a button in the zoomed picture.

6. **Button and Slider, Windows touch screen only, please do it first.** Tap the button of point 4 five times. Then page **RangeProgress**: drag the thumb of a
   Slider with the finger, to both ends. No test here could use a real finger on Windows, and a fix of the review touches exactly this.

If you like: a pinch while one finger rests, or a second finger put down while the first one drags.

## Known, no need to report

- Zoom: at its limits it stops hard. When only the last finger moves on, the picture glides and the zoom stands. A picture that is smaller than its
  area jumps to the middle at the first step. With one finger on a list and one beside it nothing zooms.
- The first 10 pixels of a drag or a pinch do not count, so a row or a number can stand a few pixels beside the finger.
- A slow swipe over less than half of a page turns no page. A drag over more than one page turns more.
- Button: when you slide up or down instead of to the side, the page moves. That is right.
- Scroll bar, with the mouse: an arrow stops when the mouse slides off it and keeps its pressed look. That is right.

## Results

Result is one of: ok, not ok (with what you saw), not done. Only the owner's answer goes in here; a test does not count.

| Point | Expected | Result | Date | Device | Commit |
|---|---|---|---|---|---|
| 1. Menu, plain page | It opens during the hold and stays open; the item runs: the text at the top changes | TO FILL | TO FILL | TO FILL | TO FILL |
| 1. Menu, inside a ScrollViewer | The same | TO FILL | TO FILL | TO FILL | TO FILL |
| 2. List, with a finger | The row stays under the finger; after a flick it glides and stops | TO FILL | TO FILL | TO FILL | TO FILL |
| 2. List, with the mouse (Windows only) | The arrow moves it by 16 pixels, less than half a row; the track by a page | TO FILL | TO FILL | TO FILL | TO FILL |
| 3. Pages | Always one page for one swipe | TO FILL | TO FILL | TO FILL | TO FILL |
| 4. Button | Beside it: at rest at once, and the count stays. Back on it: pressed again, and it counts one | TO FILL | TO FILL | TO FILL | TO FILL |
| 5. Zoom, slowly | The number stays between the fingers; the finger that is left goes on moving the picture; the text at the top names the button you tapped | TO FILL | TO FILL | TO FILL | TO FILL |
| 5. Zoom, fast | It goes on a little and slows down. Say whether it seems to creep near the largest or smallest size | TO FILL | TO FILL | TO FILL | TO FILL |
| 6. Button and Slider (Windows only) | Each tap counts one. The thumb follows the finger until it lifts | TO FILL | TO FILL | TO FILL | TO FILL |

## Decisions

No device is needed. Nothing is decided yet: a recommendation is not an answer.

1. **The glide of a list.** When a flicked list comes to its end, its glide ends there too. The page around it does not take over the rest; the next
   finger moves it. Uno has an upstream test that asks for this, and the port passes it. The plan had said the opposite.
   *Recommendation: keep it.*
2. **Two files outside the list of plan 13-07.** The plan said to stop before a file outside its list changes. It changed two without a stop:
   `scroll_viewer_scroll_chaining.rs` and `scroll_viewer_snap_points.rs` (`13-07-SUMMARY.md`, deviation 2). Without the first, a release that reaches an outer
   ScrollViewer moves it without the event that says so. The second got the offsets handed over, which the ScrollViewer does not have yet at that moment.
   *Recommendation: agree.*
3. **The findings.** The plans have 27 rules of the kind "must not" without a test. `13-VERIFICATION.md`, "Prohibitions", has the finding for each: 25 are kept,
   and two were touched on purpose, both to be as in WinUI. `ChangeView` on zoomed content sees another range of snap points (plan 05), and the view of a ScrollViewer
   cuts off taps on content outside it, also without zoom (plan 06). The review had three larger faults, all repaired (`13-REVIEW-FIX.md`): a second finger on an
   inner list ended the gesture of the page (WR-01), a cancel from inside an event was lost (WR-02), and so was a finger that Windows takes away (WR-03). Point 6 above is the
   check for the last one.
   *Recommendation: agree, and look at point 6 first.*

| Decision | Recommendation | Answer | Date |
|---|---|---|---|
| 1. The glide of a list ends with the list | Keep it | TO FILL | TO FILL |
| 2. Two files outside the list of plan 13-07 | Agree | TO FILL | TO FILL |
| 3. The findings on the 27 rules, and WR-01, WR-02, WR-03 | Agree | TO FILL | TO FILL |

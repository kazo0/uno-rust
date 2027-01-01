# Checks by the owner: Japanese input, keys and movement

**Commit to check:** `49dc3797`, the last change to the program in phase 14. What comes after it is documents.

Five points, about ten minutes and the time of the builds. Do them **at the machine itself**, not over a remote desktop.

Write "ok", "not ok" with what you saw, or "not done" for each point. The table "Results" at the end has a row for each.

## Preparation

### 1. The code

In PowerShell 7, in the folder of the phase 14 checkout (branch `phase-14/planning`):

```powershell
git lfs pull
git diff --stat 49dc3797 HEAD -- . ':!.planning' ':!tracking' ':!.github'
pwsh -NoProfile -File tools/fetch-skia.ps1
git rev-parse --short HEAD
```

- The `git diff` line must print nothing. Then the code is that of `49dc3797`.
- The last line prints the commit for the table.

### 2. The Japanese keyboard

1. Open Windows **Settings**, **Time & language**, **Language & region**.
2. Click **Add a language**, choose **Japanese**, click **Next**.
3. Take the tick away at **Set as my Windows display language**, if it is there. Click **Install** and wait until it is done.

How to switch:

- **Windows key + Space** changes between your keyboard and the Japanese one.
- With the Japanese one, the taskbar shows **A** or **あ** near the clock. Click it until it shows **あ**. That is Hiragana, and points 1 and 2 need it.

After the checks you can remove it again: the same page of Settings, the three dots beside **Japanese**, **Remove**.

## 1. Japanese on Windows

```powershell
cargo run -p catalog --release
```

The first run builds for some minutes, then a window with the title "uno-rust catalog" opens. Leave it open for points 3, 4 and 5.

The words here are examples. The second Space may already change a word to its next spelling, and that is fine. What counts is the place of the small
window, and that each word is there once.

1. Click **TextInput** in the list at the left. Click into the first text box, **Empty** (it shows "Type here"). Switch to **あ**.
2. Type `kanji`, then press Space twice. Expected: the word (for example 漢字) stands in the box, and a small window with other spellings opens at the word, not in a corner
   of the window or the screen.
3. Press Enter. Expected: the word is there once, and the small window is gone.
4. Go on at once: type `nihon`, Space twice, Enter. Expected: the small window opens at the second word. The box shows 漢字日本.
5. Go on at once: type `sushi`, Space twice, Enter. Expected: the same at the third word. The box shows 漢字日本寿司.
6. Type `inu`, Space twice, and do **not** press Enter. Press Escape until the word is gone. With Microsoft's Japanese keyboard that is usually twice:
   the first Escape may only go back to Hiragana (いぬ). A third one can be needed. Expected: the word is gone, the small window is closed, and the
   box still shows 漢字日本寿司.
7. Go on at once: type `yama`, Space twice, Enter. Expected: the small window opens at the end of the text, and 山 is there once: 漢字日本寿司山.
8. Type `neko`, Space twice, and do **not** press Enter. Click into the second text box, **Filled**. Expected: the unfinished word is gone from the
   first box, the small window closes, and "Filled" still shows only "Hello, Uno".
9. Type `inu`, Space, Enter in "Filled". Expected: 犬 is there once, and nothing of the word from step 8.

**Known, not a fault:** the small window stays where the word began while you type on. It does not follow the cursor inside one word.

## 2. Japanese in the browser

```powershell
pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Release -TimeoutSec 3600
python -m http.server 8124 --bind 127.0.0.1 --directory target/wasm/release
```

The first command takes some minutes and must end with a line that begins with `PACKAGE_OK`. It needs .NET SDK 11.0.101 with its Emscripten workload,
and the Rust nightly that the script names. The second command needs Python 3 and does not end by itself: leave it running.

Open `http://127.0.0.1:8124/` in Chrome or Edge.

1. Do steps 1 to 9 of point 1 here. Expected: the same. One thing may differ in step 8: the browser may finish the word itself when you click. Then it
   stands **once** in the first box. Nothing of it may come into "Filled".
2. Click into "Empty", at the end of the text. Type `kanji`, Space, Enter, and at once press Backspace. Expected: only the last character is gone.
3. Press Enter. Expected: nothing changes.
4. Press Ctrl+Z once. Expected: what you typed last goes away in one step. That can be the whole text, because words typed without a break are one
   step. Press Ctrl+Y once. Expected: it comes back, and nothing is there twice.

Leave the page open for point 3. After that, press Ctrl+C in the PowerShell window to stop the small server.

## 3. The tooltip, on Windows and in the browser

Do this in the window of the catalog, and then in the browser.

1. Rest the pointer on the menu button at the top left (three lines, above "Buttons") for about a second. Expected: a small label, "Close Navigation" or
   "Open Navigation", **fades in**. It does not appear at once.
2. Move the pointer away. Expected: the label **fades out**. It does not vanish at once.

Each fade is short, about a sixth of a second. Do it a few times.

## 4. Keys, on Windows

Switch back to your own keyboard first (Windows key + Space). Page **TextInput**, text box **Filled**. Press each key once.

1. Click into the box and press Ctrl+A. Type `Hello`. Expected: the box shows `Hello`.
2. Press Ctrl+A, Ctrl+C, End, Ctrl+V. Expected: `HelloHello`.
3. Press Ctrl+Z. Expected: `Hello`. Press Ctrl+Y. Expected: `HelloHello`.
4. Press Ctrl+A, Ctrl+X. Expected: the box is empty. Press Ctrl+V. Expected: `HelloHello`, once.
5. Press Ctrl+A and type `one two three`. Press Ctrl+Left. Expected: the cursor jumps before `three`.
6. Press Ctrl+Backspace. Expected: `one three`.
7. Press Ctrl+Left and then Ctrl+Delete. Expected: `three`.

Keys with Alt cannot be tried here: the catalog has none. Tests cover them.

## 5. Movement, on Windows

1. Page **Dropdowns**. Click the box under **Selected** (it shows "Medium"). Expected: the list opens **downward** out of the box, in about a quarter of a
   second. "Medium" in the box turns paler.
2. Press Escape. Expected: the list closes at once, and "Medium" is dark again. Closing has no movement; that is right.
3. Drag the lower edge of the window up, until it is just below the box under **Nothing selected** (it shows "Pick a size"). Click this box. Expected: the
   list opens **upward**, and the text in the box turns paler.
4. Press Escape and make the window large again. Page **Toggles**, at the bottom, the left one of the three switches. Press on its round knob, drag it half
   way and let go. Expected: the knob **slides** to one of the two ends. It does not jump.
5. Click the switch in the middle once. Expected: its knob slides to the other end.
6. Page **RangeProgress**, the four thin lines under **ProgressBar**. Expected: the second one moves from left to right, again and again. The other three
   stand still; the third is red, the fourth yellow or brown.

Two movements of this phase cannot be seen in the catalog, so they are not in the list. Its tabs cannot be dragged. The first, third and fourth line on
RangeProgress slide to their length when the page opens, but this is as good as over in the first picture of the page. Tests cover both.

## Questions

Nothing to try here; only an answer. "Keep" is the recommendation for 1 to 3.

| Question | Answer | Date |
|---|---|---|
| 1. Alt with the access key of a Button clicks it also when it is behind an open ContentDialog. WinUI's code does the same. Keep it, or block it? | Keep | 2027-01-01 |
| 2. With Ctrl+C, X, V and Insert in a text box the box acts, and a shortcut of the app on the same key runs as well. Uno does the same. Keep it, or only the box? | Keep | 2027-01-01 |
| 3. The bar of a ProgressBar slides to its length for 200 ms each time its page opens, as in WinUI. Keep it, or show it at its length at once? | Keep | 2027-01-01 |
| 4. 17 rules of the kind "must not" have no test; the verifier read the code for each and found it kept. Two fixes of the review cannot be seen in the catalog: a pressed element keeps its middle when another animation takes over (WR-02), and a state change whose animation cannot begin still ends (T-14-14). Agreed? | Agreed | 2027-01-01 |

## Results

Result is one of: ok, not ok (with what you saw), not done. Only the owner's answer goes in here. For the device, write only the kind, for example
"Windows desktop PC"; for the browser, add its name.

| Point | Expected | Result | Date | Device | Commit |
|---|---|---|---|---|---|
| 1. Japanese on Windows (TextInput) | The small window opens at each word; each word is there once; the word cancelled with Escape is gone and the text before it is unchanged; the unfinished word is gone and does not come into the second box | TO FILL | TO FILL | TO FILL | TO FILL |
| 2. Japanese in the browser (TextInput) | The same; the unfinished word is gone, or stands once in the first box; Escape, Backspace, Enter and Ctrl+Z act once; no text is doubled | TO FILL | TO FILL | TO FILL | TO FILL |
| 3. Tooltip on Windows | It fades in and fades out | TO FILL | TO FILL | TO FILL | TO FILL |
| 3. Tooltip in the browser | It fades in and fades out | TO FILL | TO FILL | TO FILL | TO FILL |
| 4. Keys on Windows | Each key acts once | TO FILL | TO FILL | TO FILL | TO FILL |
| 5. Movement on Windows | The list opens downward and upward and closes at once; the knobs slide; one line moves and three stand still | TO FILL | TO FILL | TO FILL | TO FILL |

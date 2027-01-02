# App fault recovery on Windows

**Commit to check** `f71f90ed` or a later commit with the same code. Allow about ten minutes after the builds. Use a locally connected Windows desktop.

## Preparation

From the repository root in PowerShell 7, with Skia and the repository fonts already available.

```powershell
git rev-parse --short HEAD
git diff --stat f71f90ed HEAD -- apps crates tools/wasm
cargo run --release -p catalog --example app_faults
```

The diff should be empty. Record the actual commit, date and device in the table. The example stays open until the window closes. The browser command can run in a second terminal.

## 1. Try all ten buttons

After **each** press, check the result below. Then press **Still alive** once, type in the box and move the window. The count should rise by one, typing should still work and the window should follow the pointer. The newest error is first. The list keeps the last three and numbers them across the whole session.

| Button | Expected |
| --- | --- |
| ToolTip | One new ToolTip error. No tooltip stays open. |
| AppBar | One new CommandBar error. |
| Scroll again | One new ScrollViewer error. The coloured strip scrolls. |
| Size changed | One new layout error. Press again to stop, with no further error. |
| Loaded | One new Loaded error. Press again to stop adding elements, with no further error. |
| Selection | One new SelectionChanged error. The list shows two items. |
| Template | No new error. Three blue rows form one block. |
| Dashes | No new error. Both blue lines are solid. |
| Numbers | No new error. The message reports that Width was refused. The blue bar keeps its width. |
| Brush | No new error. The message shows the live Rust heap before and after 10,000 shapes, and at most one brush entry. |

## 2. Change the order

Try all ten in reverse order, then ToolTip again. Expect the same results. Press Brush five more times. Compare the change **within** each press. The first use can allocate storage, but the increase should not grow on each press. The rest of the window can allocate between presses.

## 3. Chrome, optional

Skip this point if the package needs a build or the check would take more than two minutes.

```powershell
node tools/wasm/test.mjs measure --case nesting --timeout-ms 300000
```

The last line should start with `MEASURE_OK`. Record “not done” if skipped.

## 4. Close

Close the window normally. PowerShell should return to its prompt immediately.

## Results

Only the owner's observations belong here. Use “ok”, “not ok” with what happened, or “not done”.

| Point | Expected | Result | Date | Device | Commit |
| --- | --- | --- | --- | --- | --- |
| 1 | Ten results as listed, counter, typing and moving still work | TO FILL | TO FILL | TO FILL | TO FILL |
| 2 | Same in reverse and on repeat, bounded brush growth | TO FILL | TO FILL | TO FILL | TO FILL |
| 3 | MEASURE_OK, optional | TO FILL | TO FILL | TO FILL | TO FILL |
| 4 | Process exits on close | TO FILL | TO FILL | TO FILL | TO FILL |

## Open decision from 28-07

Should the collection guard keep its second limit? It also stops a finite batch of more than 2,500 queued changes to one collection if another observer answers every change with another edit. The recommendation is to keep it. A loop that doubles the queue can exhaust memory before the ordinary round limit.

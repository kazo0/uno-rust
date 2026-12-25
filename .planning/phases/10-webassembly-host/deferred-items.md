# Phase 10 deferred items

Defects found while executing plans that did not cause them.

| Found in | Item | Evidence |
|---|---|---|
| 10-12 | The TextBox caret is too short, on Desktop and in the browser. It is 16 px tall at text scales 100 and 150; the Uno goldens show 19 px and 26 px. Fixing it needs a reviewed regeneration of both browser reference sets. | `catalog-textinput-light-ts100-100` and `-ts150-100`, column x=35. Desktop differs from the Uno golden by 4 px and 11 px there, under the policy limit of 73 px. |
| 10-VERIFICATION | The caret position given to the input method is one edit behind. In a TextBox that was empty it is the fallback (0, 0, 1, 1), so the candidate window is told to open at the window's top-left corner. The cause appears to be in the core, so Desktop is probably affected; not run there. | 10-VERIFICATION, 2026-12-25. `composition.ime_followed_caret` checks only that a new report arrived. |
| 10-VERIFICATION | A right-click on a TextBox opens a menu with no visible commands. The browser's own menu is suppressed since `8c9dc817`, so there is no visible way to copy or paste with the mouse. Cause unknown; Desktop not compared. | 10-VERIFICATION and 10-REVIEW ("Not confirmed"). |
| 10-04, 10-05 | A button still clicks when the pointer is released outside it. | 10-04-SUMMARY, 10-05-SUMMARY. |
| 10-SECURITY | `baseline/run.ps1` builds Chefs and Gallery with the caller's environment, as `publish-baseline.ps1` did before 261225-eeu. It is a manual Windows tool that no CI job runs. | 10-SECURITY, "Noted outside the register". |
| 10-VALIDATION | No CI job runs the Node adapter smoke, the Buttons capture leg or the offline `measure` cases. | 10-VALIDATION, audit result. |

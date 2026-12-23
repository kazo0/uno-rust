# Phase 10 deferred items

Defects found while executing plans that did not cause them.

| Found in | Item | Evidence |
|---|---|---|
| 10-12 | The TextBox caret is too short, on Desktop and in the browser. It is 16 px tall at text scales 100 and 150; the Uno goldens show 19 px and 26 px. Fixing it needs a reviewed regeneration of both browser reference sets. | `catalog-textinput-light-ts100-100` and `-ts150-100`, column x=35. Desktop differs from the Uno golden by 4 px and 11 px there, under the policy limit of 73 px. |

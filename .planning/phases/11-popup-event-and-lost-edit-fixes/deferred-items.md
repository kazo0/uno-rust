# Phase 11 deferred items

Defects found while executing plans that did not cause them.

| Found in | Item | Evidence |
|---|---|---|
| 11-17 | ToolTip and CommandBar/AppBar still nest without a limit when handlers of `Opened` and `Closed` set `IsOpen` in turn. It is the class of T-11-30 and T-11-31. The orchestrator decided not to fix it in this phase. | 11-17-SUMMARY, "Open points": a temporary probe, since deleted, reached its limit of 20 calls for both. |

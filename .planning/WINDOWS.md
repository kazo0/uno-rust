---
schema_version: 1
open_count: 2
waived_count: 0
fixed_count: 0
total_count: 2
last_updated: 2026-12-16T23:38:36.382Z
---

# Broken Windows Ledger

> Cross-phase defect register. With `workflow.windows_enforce` enabled, `/gsd-ship` blocks while `open_count > 0`.
> Waive with `gsd-tools windows waive <id> "<reason>"` (reason required).
> Mark fixed with `gsd-tools windows fixed <id>`.

| id | phase | kind | file | line | description | status | reason | recorded_at | resolved_at |
|----|-------|------|------|------|-------------|--------|--------|-------------|-------------|
| 1 | 03 | deviation | tests/golden/transforms-clips-100.json |  | 03-19: WinUI one-layer opacity vs Uno per-paint opacity; overlap rect excluded in sidecar (D-02) | open |  | 2026-12-16T23:38:35.985Z |  |
| 2 | 03 | deviation | tests/golden/transforms-clips-150.json |  | 03-19: same opacity overlap exclusion at 150% (D-02) | open |  | 2026-12-16T23:38:36.382Z |  |

````json
[
  {
    "id": 1,
    "kind": "deviation",
    "phase": "03",
    "file": "tests/golden/transforms-clips-100.json",
    "line": null,
    "description": "03-19: WinUI one-layer opacity vs Uno per-paint opacity; overlap rect excluded in sidecar (D-02)",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-12-16T23:38:35.985Z",
    "resolved_at": null,
    "milestone": null
  },
  {
    "id": 2,
    "kind": "deviation",
    "phase": "03",
    "file": "tests/golden/transforms-clips-150.json",
    "line": null,
    "description": "03-19: same opacity overlap exclusion at 150% (D-02)",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-12-16T23:38:36.382Z",
    "resolved_at": null,
    "milestone": null
  }
]
````

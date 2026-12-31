---
schema_version: 1
open_count: 3
waived_count: 1
fixed_count: 1
total_count: 5
last_updated: 2026-12-31T15:02:11.417Z
---

# Broken Windows Ledger

> Cross-phase defect register. With `workflow.windows_enforce` enabled, `/gsd-ship` blocks while `open_count > 0`.
> Waive with `gsd-tools windows waive <id> "<reason>"` (reason required).
> Mark fixed with `gsd-tools windows fixed <id>`.

| id | phase | kind | file | line | description | status | reason | recorded_at | resolved_at |
|----|-------|------|------|------|-------------|--------|--------|-------------|-------------|
| 1 | 03 | deviation | tests/golden/transforms-clips-100.json |  | 03-19: WinUI one-layer opacity vs Uno per-paint opacity; overlap rect excluded in sidecar (D-02) | open |  | 2026-12-16T23:38:35.985Z |  |
| 2 | 03 | deviation | tests/golden/transforms-clips-150.json |  | 03-19: same opacity overlap exclusion at 150% (D-02) | open |  | 2026-12-16T23:38:36.382Z |  |
| 3 | 10 | unrun-verify | .github/workflows/ci.yml |  | 10-06: the wasm-measure and wasm-upstream CI jobs are written and locally controlled but have not run (no push authorized) | open |  | 2026-12-21T22:48:41.006Z |  |
| 4 | 10 | deviation | tools/wasm/publish-baseline.ps1 |  | 10-06: both pinned upstream net10.0-browserwasm publishes blocked (their pinned WebAssembly.Sdk 10.0.15 misses IL-strip token files); owner disposition pending | fixed |  | 2026-12-21T22:48:41.438Z | 2026-12-22T01:04:00.446Z |
| 5 | 12.1 | unrun-verify | crates/uno-host-win32/examples/animated_image.rs |  | 12.1-04: the frame times in a live window (at least 100 GIF frames in 10 s, software and --gl) are not measured; the remote session had no display connected. Plan 12.1-05 repeats it | waived | Left out by the owner on 2026-12-31; the time in a window on Windows is still not measured | 2026-12-30T20:31:48.002Z | 2026-12-31T15:02:11.417Z |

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
  },
  {
    "id": 3,
    "kind": "unrun-verify",
    "phase": "10",
    "file": ".github/workflows/ci.yml",
    "line": null,
    "description": "10-06: the wasm-measure and wasm-upstream CI jobs are written and locally controlled but have not run (no push authorized)",
    "status": "open",
    "reason": "",
    "recorded_at": "2026-12-21T22:48:41.006Z",
    "resolved_at": null,
    "milestone": null
  },
  {
    "id": 4,
    "kind": "deviation",
    "phase": "10",
    "file": "tools/wasm/publish-baseline.ps1",
    "line": null,
    "description": "10-06: both pinned upstream net10.0-browserwasm publishes blocked (their pinned WebAssembly.Sdk 10.0.15 misses IL-strip token files); owner disposition pending",
    "status": "fixed",
    "reason": "",
    "recorded_at": "2026-12-21T22:48:41.438Z",
    "resolved_at": "2026-12-22T01:04:00.446Z",
    "milestone": null
  },
  {
    "id": 5,
    "kind": "unrun-verify",
    "phase": "12.1",
    "file": "crates/uno-host-win32/examples/animated_image.rs",
    "line": null,
    "description": "12.1-04: the frame times in a live window (at least 100 GIF frames in 10 s, software and --gl) are not measured; the remote session had no display connected. Plan 12.1-05 repeats it",
    "status": "waived",
    "reason": "Left out by the owner on 2026-12-31; the time in a window on Windows is still not measured",
    "recorded_at": "2026-12-30T20:31:48.002Z",
    "resolved_at": "2026-12-31T15:02:11.417Z",
    "milestone": "v2.0"
  }
]
````

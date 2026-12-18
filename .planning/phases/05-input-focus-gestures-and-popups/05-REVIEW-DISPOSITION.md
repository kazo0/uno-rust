---
phase: 05
review: 05-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: open
    title: "Flyout closes when a descendant of the placement target leaves the live tree"
  - id: CR-02
    severity: critical
    disposition: open
    title: "`set_root_visual` accepts an element already live as another window's root"
  - id: WR-01
    severity: warning
    disposition: open
    title: "Internally-owned `OverlayInputPassThroughElement` is never cleared on close"
  - id: WR-02
    severity: warning
    disposition: open
    title: "Transient pass-through element resolves through `most_recent_root_state` before the popup opens"
  - id: WR-03
    severity: warning
    disposition: open
    title: "`ShowAtWithOptions` overwrites a configured `ShowMode` with `Standard`"
  - id: WR-04
    severity: warning
    disposition: open
    title: "Re-setting the same root visual unloads and reloads it"
  - id: WR-05
    severity: warning
    disposition: open
    title: "`uno_window_create` silently truncates finite f64 width/height/scale to f32"
  - id: IN-01
    severity: info
    disposition: open
    title: "Duplicated wire discriminant/flag constants across crates"
  - id: IN-02
    severity: info
    disposition: open
    title: "Stale `#[allow(dead_code)]` on `popup_of`"
  - id: IN-03
    severity: info
    disposition: open
    title: "`is_open` set before `Popup::set_is_open` can fail"
  - id: IN-04
    severity: info
    disposition: open
    title: "`uno_window_destroy` discards `set_root_visual(None)` error"
  - id: IN-05
    severity: info
    disposition: open
    title: "`with_recognizer` loses the recognizer if the closure unwinds"
  - id: IN-06
    severity: info
    disposition: open
    title: "`element_root_bounds` duplicated in four element modules"
open: 13
total: 13
recorded: 2026-12-18T16:22:32.519Z
---

# Phase 05: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | open | - |
| CR-02 | critical | open | - |
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - (not in the current review) |
| IN-06 | info | open | - (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.

---
phase: 05
review: 05-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: open
    title: "`uno_host_services_install` reads the whole table before checking its `size`"
  - id: WR-02
    severity: warning
    disposition: open
    title: "`uno_window_destroy` never leaves the window's live tree"
  - id: WR-03
    severity: warning
    disposition: open
    title: "Negative `Resize` dimensions are accepted, then panic `f32::clamp` in `ShowAt`"
  - id: WR-04
    severity: warning
    disposition: open
    title: "ToolTipService wipes every root's registrations when a second content root registers"
  - id: WR-05
    severity: warning
    disposition: open
    title: "`FlyoutBase::on_pointer_moved` dismisses flyouts in other windows"
  - id: IN-01
    severity: info
    disposition: open
    title: "Access-key input truncates the host key code to `u16`"
  - id: IN-02
    severity: info
    disposition: open
    title: "Surrogate pair straddling the 6-unit access-key limit becomes U+FFFD"
  - id: IN-03
    severity: info
    disposition: open
    title: "`ime::apply_state` can overflow `i32` on extreme (finite) scales"
  - id: IN-04
    severity: info
    disposition: open
    title: "ToolTipService ignores `DispatcherTimer` start/interval errors"
  - id: IN-05
    severity: info
    disposition: open
    title: "`with_recognizer` loses the recognizer if the closure unwinds"
  - id: IN-06
    severity: info
    disposition: open
    title: "`element_root_bounds` duplicated in four element modules"
open: 11
total: 11
recorded: 2026-12-18T07:24:44.591Z
---

# Phase 05: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - |
| IN-06 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.

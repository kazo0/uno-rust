---
phase: 05
review: 05-REVIEW.md
titles: json
findings:
  - id: WR-01
    severity: warning
    disposition: open
    title: "`ShowAtWithOptions` still overwrites a configured `ShowMode` with `Standard` (prior WR-03, still open)"
  - id: WR-02
    severity: warning
    disposition: open
    title: "`ContentRoot::drop` is a no-op when the dispatcher queue drops first, stranding the tree live"
  - id: WR-03
    severity: warning
    disposition: open
    title: "`ContentRoot::drop` guards only `ROOT_REGISTRY` and runs user handlers / other thread-locals from a destructor"
  - id: WR-04
    severity: warning
    disposition: open
    title: "Transient flyout keeps the previous root's pass-through element when reshown on another root"
  - id: IN-01
    severity: info
    disposition: open
    title: "`uno_window_create` reports scale underflow with an out-of-range message"
  - id: CR-01
    severity: critical
    disposition: fixed
    title: "Flyout closes when a descendant of the placement target leaves the live tree"
  - id: CR-02
    severity: critical
    disposition: fixed
    title: "`set_root_visual` accepts an element already live as another window's root"
  - id: WR-05
    severity: warning
    disposition: fixed
    title: "`uno_window_create` silently truncates finite f64 width/height/scale to f32"
  - id: IN-02
    severity: info
    disposition: fixed
    title: "Stale `#[allow(dead_code)]` on `popup_of`"
  - id: IN-03
    severity: info
    disposition: fixed
    title: "`is_open` set before `Popup::set_is_open` can fail"
  - id: IN-04
    severity: info
    disposition: fixed
    title: "`uno_window_destroy` discards `set_root_visual(None)` error"
  - id: IN-05
    severity: info
    disposition: deferred
    title: "`with_recognizer` loses the recognizer if the closure unwinds"
  - id: IN-06
    severity: info
    disposition: deferred
    title: "`element_root_bounds` duplicated in four element modules"
open: 5
total: 13
recorded: 2026-12-18T21:42:21.906Z
---

# Phase 05: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| IN-01 | info | open | - |
| CR-01 | critical | fixed | 05-29-SUMMARY.md (e1acdf5) (not in the current review) |
| CR-02 | critical | fixed | 05-28-SUMMARY.md (fcd56a2) (not in the current review) |
| WR-05 | warning | fixed | 05-28-SUMMARY.md (af99793) (not in the current review) |
| IN-02 | info | fixed | 05-29-SUMMARY.md (fec4199) (not in the current review) |
| IN-03 | info | fixed | 05-29-SUMMARY.md (fec4199) (not in the current review) |
| IN-04 | info | fixed | 05-28-SUMMARY.md (af99793) (not in the current review) |
| IN-05 | info | deferred | not in the current review's file set; a panicking closure is already a bug and the C ABI guard catches the unwind; gesture_input.rs:267 (not in the current review) |
| IN-06 | info | deferred | refactor across flyout_base, key_tip_manager, popup, popup_root and tool_tip with no behaviour change; outside the gap-closure scope (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.

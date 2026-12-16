---
phase: 02
review: 02-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: open
    title: "ContentControl/UserControl content takes any UIElement as a child with no parent or cycle check, so an element can become its own ancestor"
  - id: CR-02
    severity: critical
    disposition: open
    title: "Posted releases from one UI thread can be drained by another thread and release an unrelated object"
  - id: WR-01
    severity: warning
    disposition: open
    title: "`uno_set_foreign` calls the host's release callback when the set fails"
  - id: WR-02
    severity: warning
    disposition: open
    title: "Releasing a handle drops its subscriptions but leaves the observers registered on the object"
  - id: WR-03
    severity: warning
    disposition: open
    title: "ObservableVector drops removed items while its `items` borrow is held, so a re-entrant release callback panics"
  - id: WR-04
    severity: warning
    disposition: open
    title: "Dropping an older `DispatcherQueue` tears down the thread's newer queue"
  - id: WR-05
    severity: warning
    disposition: open
    title: "Calling `uno_init` again stops Loaded/Unloaded for good and can stop unrelated timers"
  - id: WR-06
    severity: warning
    disposition: open
    title: "Timer due-time arithmetic overflows for large intervals"
  - id: WR-07
    severity: warning
    disposition: open
    title: "DispatcherTimer Tick calls handlers that an earlier handler in the same tick removed or stopped"
  - id: WR-08
    severity: warning
    disposition: open
    title: "Struct defaults are extracted in C++ initializer order but read in alphabetical field order"
  - id: WR-09
    severity: warning
    disposition: open
    title: "Text formatting family lookup uses exact type equality, so TextElement subclasses never match"
  - id: WR-10
    severity: warning
    disposition: open
    title: "`UIElementCollection::clear` skips the live-owner dispatcher check"
  - id: WR-11
    severity: warning
    disposition: open
    title: "`UIElementCollection::replace_all` rejects lists that include the current children"
  - id: WR-12
    severity: warning
    disposition: open
    title: "`uno_set_struct` silently coerces out-of-range and fractional components"
  - id: WR-13
    severity: warning
    disposition: open
    title: "`uno_register_property` accepts any value kind and flags, and an unknown owner reports the wrong status code"
  - id: WR-14
    severity: warning
    disposition: open
    title: "CI jobs have no timeout, and the workflow never gates a pull request"
  - id: WR-15
    severity: warning
    disposition: open
    title: "`Duration::add` and `subtract` can overflow"
  - id: IN-01
    severity: info
    disposition: open
    title: "`map_meta_error` is never called"
  - id: IN-02
    severity: info
    disposition: open
    title: "Two separate `DependencyObject` vtables"
  - id: IN-03
    severity: info
    disposition: open
    title: "`port-status` keys test results by short name, so a same-named passing test can hide a failing one"
  - id: IN-04
    severity: info
    disposition: open
    title: "`struct_from_fields` has no GridLength or Duration arm"
  - id: IN-05
    severity: info
    disposition: open
    title: "The C harness wrapper truncates the exit code to `u8`"
  - id: IN-06
    severity: info
    disposition: open
    title: "The two namescope table types are identical"
open: 23
total: 23
recorded: 2026-12-16T05:43:49.607Z
---

# Phase 02: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | open | - |
| CR-02 | critical | open | - |
| WR-01 | warning | open | - |
| WR-02 | warning | open | - |
| WR-03 | warning | open | - |
| WR-04 | warning | open | - |
| WR-05 | warning | open | - |
| WR-06 | warning | open | - |
| WR-07 | warning | open | - |
| WR-08 | warning | open | - |
| WR-09 | warning | open | - |
| WR-10 | warning | open | - |
| WR-11 | warning | open | - |
| WR-12 | warning | open | - |
| WR-13 | warning | open | - |
| WR-14 | warning | open | - |
| WR-15 | warning | open | - |
| IN-01 | info | open | - |
| IN-02 | info | open | - |
| IN-03 | info | open | - |
| IN-04 | info | open | - |
| IN-05 | info | open | - |
| IN-06 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.

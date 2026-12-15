---
phase: 01
review: 01-REVIEW.md
titles: json
findings:
  - id: CR-01
    severity: critical
    disposition: open
    title: "ICU break iterator keeps a pointer to an unpinned managed string"
  - id: WR-01
    severity: warning
    disposition: open
    title: "CI never runs the tests or drift check of the permanent tooling outside the root workspace"
  - id: WR-02
    severity: warning
    disposition: open
    title: "wasm-dotnet path filter misses the crate and SDK pin the spike depends on"
  - id: WR-03
    severity: warning
    disposition: open
    title: "No job timeouts, and the CDP driver can hang forever"
  - id: WR-04
    severity: warning
    disposition: open
    title: "`xtask size` measures `<root>/target` even when Cargo builds somewhere else"
  - id: WR-05
    severity: warning
    disposition: open
    title: "image-diff accepts sidecar exclusions that hide the whole image"
  - id: WR-06
    severity: warning
    disposition: open
    title: "`uno_skia_sys::load` is a safe function that runs arbitrary library initialisers"
  - id: WR-07
    severity: warning
    disposition: open
    title: "skia-bindgen stamps a hard-coded commit regardless of the headers it was given"
  - id: WR-08
    severity: warning
    disposition: open
    title: "ID permanence relies on hand-edits never deleting a tombstoned lock entry"
  - id: WR-09
    severity: warning
    disposition: open
    title: "baseline/run.ps1 aggregates runs from different SHAs or publishes into one result"
  - id: WR-10
    severity: warning
    disposition: open
    title: "`run.ps1 -Backend skia-safe` cannot work"
  - id: WR-11
    severity: warning
    disposition: open
    title: "The skia audit claims an upper bound but resolves virtual calls only against the root receiver"
  - id: WR-12
    severity: warning
    disposition: open
    title: "s07 has a process-global release queue over thread-local object tables"
  - id: WR-13
    severity: warning
    disposition: open
    title: "The EH-instruction scanners can still report a false zero"
  - id: WR-14
    severity: warning
    disposition: open
    title: "The uno-host contract is not actually C-ABI shaped, and posted work cannot request a frame"
  - id: WR-15
    severity: warning
    disposition: open
    title: "The NuGet signature check pins no signer, and cached extracted binaries are never re-verified"
  - id: IN-01
    severity: info
    disposition: open
    title: "The `max_bytes` doc overstates validation, and `allow_growth_bytes` is never read"
  - id: IN-02
    severity: info
    disposition: open
    title: "Negative status macros in `uno_generic.h` are not parenthesised"
  - id: IN-03
    severity: info
    disposition: open
    title: "api-gen does not detect collisions in generated constant names"
  - id: IN-04
    severity: info
    disposition: open
    title: "`add_timer` and the reschedule overflow on huge intervals"
  - id: IN-05
    severity: info
    disposition: open
    title: "The frame hook assumes `NativeDispatcherPriority.High == 0` and spams failures"
  - id: IN-06
    severity: info
    disposition: open
    title: "The s06 rc design allows UB through its safe trait methods"
  - id: IN-07
    severity: info
    disposition: open
    title: "Tests write evidence into the source tree"
  - id: IN-08
    severity: info
    disposition: open
    title: "CI runs only after code reaches `main`"
  - id: IN-09
    severity: info
    disposition: open
    title: "`git ls-remote` failure is not checked"
  - id: IN-10
    severity: info
    disposition: open
    title: "Dead return value, and hard-coded residual class in s05"
  - id: IN-11
    severity: info
    disposition: open
    title: "The golden provenance records the Uno SHA but not whether the working tree was dirty"
open: 27
total: 27
recorded: 2026-12-15T19:35:12.721Z
---

# Phase 01: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| CR-01 | critical | open | - |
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
| IN-07 | info | open | - |
| IN-08 | info | open | - |
| IN-09 | info | open | - |
| IN-10 | info | open | - |
| IN-11 | info | open | - |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.

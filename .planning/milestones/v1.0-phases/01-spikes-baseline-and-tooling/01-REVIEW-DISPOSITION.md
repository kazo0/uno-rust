---
phase: 01
review: 01-REVIEW.md
titles: json
findings:
  - id: IN-13
    severity: info
    disposition: open
    title: "The sign-off places all Gallery trimmed attempts on the EPYC machine"
  - id: IN-14
    severity: info
    disposition: open
    title: "The sign-off does not say where it is recorded"
  - id: CR-01
    severity: critical
    disposition: open
    title: "A failed trace run after a redone publish leaves stale runs that are later mixed with the new build"
  - id: WR-01
    severity: warning
    disposition: open
    title: "Rewriting a cell drops the hand-written caveats in results.json"
  - id: WR-02
    severity: warning
    disposition: open
    title: "Read-Results parses timestamps, so a rewrite changes hand-written evidence"
  - id: WR-03
    severity: warning
    disposition: open
    title: "The publish stamp leaves out inputs that change the build, including a dirty clone"
  - id: WR-04
    severity: warning
    disposition: open
    title: "Frame-interval aggregates include the CPU-sampling run 1, which first-frame excludes"
  - id: WR-05
    severity: warning
    disposition: open
    title: "The `*_runs_2_to_n` fields are filled from run 1 when only one run exists"
  - id: WR-06
    severity: warning
    disposition: open
    title: "ADR 0001's addendum contradicts its own gap-closure paragraph and the BASELINE"
  - id: WR-07
    severity: warning
    disposition: open
    title: "The text oracle writes the Unicode version into `icu_version`"
  - id: WR-08
    severity: warning
    disposition: open
    title: "Bidi `visual` reverses surrogate pairs inside RTL runs"
  - id: WR-09
    severity: warning
    disposition: open
    title: "The SPIKE-05 evidence predates the CR-01 oracle fix and was never regenerated"
  - id: WR-10
    severity: warning
    disposition: open
    title: "The profile-path scrub is case-sensitive and covers only backslash JSON paths"
  - id: IN-01
    severity: info
    disposition: open
    title: "`UbidiDefaultRtl` has the wrong value and is unused"
  - id: IN-02
    severity: info
    disposition: open
    title: "SkiaSharp, HarfBuzzSharp and Uno.WinUI versions are null for single-file publishes"
  - id: IN-03
    severity: info
    disposition: open
    title: "The owner decision is dated after the commit that records it"
  - id: IN-04
    severity: info
    disposition: open
    title: "BASELINE attempt counts and the escalation wording are loose"
  - id: IN-05
    severity: info
    disposition: open
    title: "`publish_command` duplicates `Get-PublishArgs` and misstates the untrimmed environment"
  - id: IN-06
    severity: info
    disposition: open
    title: "A stale `analysis-part.json` can be reused, and the speedscope path is recorded even when conversion failed"
  - id: IN-07
    severity: info
    disposition: open
    title: "The CPU name is not trimmed"
  - id: IN-08
    severity: info
    disposition: open
    title: "Phantom requirement: the `ICU_PROBE` mode has no caller"
  - id: IN-09
    severity: info
    disposition: open
    title: "Already defended elsewhere: matching ILLink by command line"
  - id: IN-10
    severity: info
    disposition: open
    title: "smoke.ps1 skips two documented guarantees, and Case A depends on timing"
  - id: IN-11
    severity: info
    disposition: open
    title: "Concurrent runs for the same app share the clone and the `bin`/`obj` directories without a lock"
  - id: IN-12
    severity: info
    disposition: open
    title: "`GraphemeAvailable` treats any ICU error as \"data missing\""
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
open: 30
total: 30
recorded: 2026-12-16T00:51:33.171Z
---

# Phase 01: Code Review Disposition

| Finding | Severity | Disposition | Source |
|---------|----------|-------------|--------|
| IN-13 | info | open | - |
| IN-14 | info | open | - |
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
| IN-12 | info | open | - |
| WR-11 | warning | open | - (not in the current review) |
| WR-12 | warning | open | - (not in the current review) |
| WR-13 | warning | open | - (not in the current review) |
| WR-14 | warning | open | - (not in the current review) |
| WR-15 | warning | open | - (not in the current review) |

Dispositions: `open` (recorded, not yet triaged), `fixed`, `skipped`, `deferred`.
Set `deferred` by hand and put the reason in the Source cell; both are preserved. A `|` in the reason is kept as prose and escaped on the next run.
Re-running the gate keeps every row it can. A row the current review no longer reports is kept and its Source cell flagged, so a finding does not leave this record silently. ONE exception: when a finding id is REUSED by a different finding, the earlier decision cannot keep a row — the id is taken — and it is dropped. A RECORDED decision (anything but `open`) is named on the console when that happens; a row still at `open` is replaced silently, because `open` records no decision to lose.

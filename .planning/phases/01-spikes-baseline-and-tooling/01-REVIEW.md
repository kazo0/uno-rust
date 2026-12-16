---
phase: 01-spikes-baseline-and-tooling
reviewed: 2026-12-15T00:00:00Z
re_reviewed: 2026-12-15T00:00:00Z
re_review_scope: baseline/BASELINE.md (diff 59caf607..1980415)
depth: standard
files_reviewed: 8
files_reviewed_list:
  - SPIKE-REPORT.md
  - baseline/BASELINE.md
  - baseline/frame-hook/BaselinePublish.props
  - baseline/results.json
  - baseline/run.ps1
  - baseline/smoke.ps1
  - docs/adr/0001-skia-binding.md
  - tools/oracles/text-oracle/Program.cs
findings:
  critical: 1
  warning: 10
  info: 14
  total: 25
  necessity: 2
status: issues_found
---

## Incremental re-review: `baseline/BASELINE.md` (commit 1980415)

**Change:** the "Owner review needed (D-09)" paragraph (now line 435) is retitled "Owner sign-off
(D-09, confirmed 2026-12-16)" and records the owner's confirmation of the two-machine provenance.
Nothing else in the file changed. The sign-off itself matches `01-UAT.md` test 1 (passed) and
closes the human item in `01-VERIFICATION.md:201`.

**Prior findings on this file:**

| ID | State | Current location |
|----|-------|------------------|
| WR-04 | **Still stands.** The table still reports p50/p95 over all 5 runs and max 345.3 / 156.1 ms from the CPU-sampling run 1, and line 44 still calls the interval "steady-state". Caption (38-39) is accurate about "any run" but the fix is in `run.ps1`. | `BASELINE.md:30-39, 44` |
| IN-03 | **Still stands, widened.** The new paragraph adds two more "2026-12-16" dates (435, 438-439). Commit 1980415 that records them is 2026-12-15 19:50 -0500, as is 735d477. All occurrences: 19, 35, 214, 399, 431, 435, 438, 439. | as listed |
| IN-04 | **Still stands.** "6 attempts on 2 machines" (34, 216, 431) still counts attempt 5, which failed at restore; line 17 still says "two ILLink versions" (three were used, line 191/401); options 2-5 (227-249) still read as open after the line-214 decision. | `BASELINE.md:17, 34, 216, 222-249, 431` |

WR-06 (ADR anchor to "Gallery trimmed publish: not completed") is in the ADR, not this file; the
BASELINE heading is still "Gallery trimmed publish: attempts", so that finding is unchanged.

### IN-13: The sign-off places all Gallery trimmed attempts on the EPYC machine

**File:** `baseline/BASELINE.md:439-440`
**Issue:** "the AMD EPYC gap-closure machine for the Gallery trimmed attempts". Attempt 1 ran on the
01-10 laptop (`BASELINE.md:151, 386`); only attempts 2-6 ran on the EPYC machine (`:399`). The
sentence that the owner signed is therefore looser than the provenance tables it confirms.
**Fix:** "the 01-10 laptop for Chefs, gallery-untrimmed and Gallery trimmed attempt 1; the AMD EPYC
gap-closure machine for attempts 2-6".

### IN-14: The sign-off does not say where it is recorded

**File:** `baseline/BASELINE.md:435-439`
**Issue:** The option-1 decision points to `01-VERIFICATION.md` (line 214); the new two-machine
confirmation cites nothing. Its record is `01-UAT.md` test 1. Since BASELINE is the D-09
"costly to reverse" source, the sign-off should be traceable from it.
**Fix:** Append "(recorded in `.planning/phases/01-spikes-baseline-and-tooling/01-UAT.md`, test 1)".

---

# Phase 1: Code Review Report

**Reviewed:** 2026-12-15
**Depth:** standard
**Files Reviewed:** 8
**Status:** issues_found

## Summary

Reviewed the TOOL-04 baseline harness (`run.ps1`, `smoke.ps1`, `BaselinePublish.props`), the
committed data (`results.json`) and its write-ups (`BASELINE.md`, `SPIKE-REPORT.md`, ADR 0001), and
the SPIKE-05 text oracle.

The main problem is in `run.ps1`. WR-09 says a cell holds runs from one build only, but the
script keeps that promise only in memory. If a trace run fails after a publish is redone, the old
runs stay in `results.json`. The next invocation then appends to them, so runs from two builds end
up in one cell (CR-01). The stamp that decides whether a publish can be reused also leaves out
inputs that change the build, including the state of the clone's working tree. That gap was hit
in practice when `global.json` was overridden for the Uno.Sdk 7.1 attempts (WR-03). Any rewrite
of a cell silently drops the hand-written caveats in `results.json`, among them the note that marks
the Gallery row as a ceiling and not the D-10 figure (WR-01).

The frame-interval aggregates include the CPU-sampling run 1, which the first-frame aggregate
excludes. This inflates the reported Gallery frame max about 3x (WR-04).

ADR 0001's addendum contradicts the gap-closure evidence it now contains (WR-06). The text oracle
labels the Unicode version as the ICU version, and that wrong label has reached the SPIKE-05
evidence (WR-07). The oracle's committed `oracle.json` was produced before the CR-01 use-after-unpin
fix and was never regenerated (WR-09).

## Narrative Findings (AI reviewer)

## Critical Issues

### CR-01: A failed trace run after a redone publish leaves stale runs that are later mixed with the new build

**File:** `baseline/run.ps1:475-489, 495-540, 620`
**Issue:** When `$resetReason` is set (publish redone by `-Force`, changed arguments, and so on),
the script deletes the cell's trace files (482-484) and starts `$runList` empty. It does not write
`results.json` until the very end (620). If `dotnet-trace` or `analyze.cs` throws during the loop
(518, 536), `results.json` keeps the old cell, whose runs point to trace files that have just been
deleted.

On the next invocation `Test-PublishCurrent` passes, because the new stamps are current. The
stored `app_sha` and `dotnet_sdk` still match after `-Force`, an argument change or a
`Traced.targets` change, so `$resetReason` is `$null`. The script therefore reuses the old build's
runs (488) and appends new-build runs after them. That is the build mixing WR-09 was meant to
prevent, and the merged cell refers to traces that no longer exist. The runs already carry
`traced_publish_utc`, but nothing compares it.

**Fix:** Reuse only the runs that belong to the current traced build, and save the reset as soon as
it happens.
```powershell
$tracedFinished = $tracedStamp['finished_utc']
$storedRuns = @($storedRuns | Where-Object { "$($_['traced_publish_utc'])" -eq "$tracedFinished" })
# and when $resetReason is set, persist immediately:
if ($resetReason -and $stored) {
    $results[$cell]['runs'] = @(); $results[$cell]['status'] = 'reset'
    $results | ConvertTo-Json -Depth 20 | Set-Content $ResultsPath -Encoding utf8
}
```
This also needs `Read-Results` to keep dates as strings (WR-02); otherwise the comparison is
between a `DateTime` and a string.

## Warnings

### WR-01: Rewriting a cell drops the hand-written caveats in results.json

**File:** `baseline/run.ps1:403-421, 573-608` (data: `baseline/results.json:227, 466, 697, 2358, 2374`)
**Issue:** Both write paths build `$results[$cell]` from scratch. Several keys exist only because
they were added by hand, and any later run deletes them:
- `gallery-untrimmed.note` ("FALLBACK SIZE CEILING, not the D-10 default-trimmed figure"). This is
  the only machine-readable guard against using that row as the trimmed baseline.
- `gallery-default.comparability_note`.
- `chefs-*.publish_command_note`.
- `gallery-aggressive.reason`.

`BASELINE.md` states that every later size comparison derives from this file ("costly to reverse").
**Fix:** Copy unknown or annotation keys from `$stored` forward, for example
`foreach ($k in 'note','comparability_note','publish_command_note') { if ($stored -and $stored[$k]) { $results[$cell][$k] = $stored[$k] } }`.
Alternatively, have `run.ps1` write the caveat itself for the `untrimmed` config.

### WR-02: Read-Results parses timestamps, so a rewrite changes hand-written evidence

**File:** `baseline/run.ps1:297`
**Issue:** `ConvertFrom-Json -AsHashtable` is called without `-DateKind String`. `Read-Stamp` (84),
the failure path (395) and `smoke.ps1:36` all pass that switch. Without it, every ISO string becomes
a `DateTime` and is re-serialized in the current machine's time zone and format. For example,
`previous_attempts[0].publish_started_local` `"2026-12-15T08:34:41-05:00"` would be rewritten with
the host's offset on any machine that is not on UTC-5. Every `utc` field also round-trips through
`DateTime`.
**Fix:** `ConvertFrom-Json -AsHashtable -DateKind String`.

### WR-03: The publish stamp leaves out inputs that change the build, including a dirty clone

**File:** `baseline/run.ps1:87-94, 268-280, 330-334`
**Issue:** A publish is reused when the SHA, the SDK and the argument string match. None of the
following is part of that key, and section 1 never checks or resets the working tree:
- `BaselinePublish.props`, `Traced.targets` and `Traced.Descriptor.xml`. Their contents change the
  trim, but only their paths appear in the arguments.
- The hook DLL, which is rebuilt on every invocation.
- Local changes in the clone.

That last case happened: attempts 5 and 6 overrode `global.json` in `.work/gallery` while
`app_sha` still recorded `e724bfda` (`results.json:1279, 2351`). A cell can therefore reuse a
publish built from modified sources, or append runs across such a change, while its provenance
claims pristine upstream.
**Fix:**
- Refuse to run on a dirty clone, or record the dirty state:
  `if (git -C $src status --porcelain) { throw "clone $src has local changes" }`.
  An explicit `-AllowDirty` switch that writes `dirty: true` into the stamp and the cell covers the
  override case.
- Add a hash of the files in `frame-hook/` and the Uno.Sdk value to the stamp.

### WR-04: Frame-interval aggregates include the CPU-sampling run 1, which first-frame excludes

**File:** `baseline/run.ps1:569-571, 605-607`; `baseline/BASELINE.md:36-39`
**Issue:** First frame is reported for runs 2..N only, because run 1 is the cold and
CPU-sampling run. `frame_p50_median_ms`, `frame_p95_median_ms` and `frame_max_ms` are taken over
all runs, run 1 included. The reported maxima come from the profiled run:
- gallery-untrimmed: max 156.1 ms comes from run 1. Runs 2-5 peak at 55.5 ms (`results.json:585`
  vs `604`).
- chefs-default: 345.3 ms comes from run 1, against 307.3 ms for runs 2-5.

The table presents these as steady-state figures.
**Fix:** Aggregate the frame metrics over `$tail`, as first frame already is, and report run 1
separately: `$p50s = @($tail | ForEach-Object { $_['frame_p50_ms'] } ...)`. Then regenerate the
BASELINE table.

### WR-05: The `*_runs_2_to_n` fields are filled from run 1 when only one run exists

**File:** `baseline/run.ps1:566-567, 602-604`
**Issue:** `if ($tail.Count -eq 0) { $tail = @($runList) }` puts run 1, the profiled
first-after-publish run, into fields whose names promise runs 2..N. The smoke `-Runs 1` cases
produce this, and so would any partial cell.
**Fix:** Leave the fields `$null` when `$tail` is empty. Do not fall back to run 1.

### WR-06: ADR 0001's addendum contradicts its own gap-closure paragraph and the BASELINE

**File:** `docs/adr/0001-skia-binding.md:38, 43, 47, 61-64`
**Issue:**
- Line 43 says "All three runs used ILLink 10.0.16". The paragraph at 51-57 then adds runs with
  ILLink 11.0.1 and 10.0.11.
- Line 38 says "Uno 7 trimmed publishes stall in ILLink 10.0.16", and line 61 says "The stall
  follows Uno 7 with ILLink 10.0.16". The evidence shows the stall does not depend on the ILLink
  version (`BASELINE.md:191`).
- Lines 63-64 say the re-attempt "is tracked" in BASELINE. It has been decided (option 1).
- Line 47 links to the section "Gallery trimmed publish: not completed". That heading is now
  "Gallery trimmed publish: attempts".
**Fix:**
- Reword 38/61 to "Uno 7 trimmed publishes stall in ILLink (10.0.11, 10.0.16, 11.0.1)".
- Scope line 43 to the table rows.
- Replace 63-64 with the owner decision.
- Fix the anchor.

### WR-07: The text oracle writes the Unicode version into `icu_version`

**File:** `tools/oracles/text-oracle/Program.cs:90`
**Issue:** `IcuVersion = oracle.UnicodeVersion` stores `u_getUnicodeVersion` ("16.0.0.0") under
`ucd.icu_version`. The ICU library is 77. The wrong label has reached the evidence:
`spikes/s05-text/evidence/diff.md:5` reads "ICU 16.0.0.0 (oracle)".
**Fix:** Import `u_getVersion_77` and write its result to `IcuVersion`, or rename the field to
`unicode_version`. Then regenerate `oracle.json` and `diff.md`.

### WR-08: Bidi `visual` reverses surrogate pairs inside RTL runs

**File:** `tools/oracles/text-oracle/Program.cs:390-398`
**Issue:** `ubidi_getVisualMap` maps UTF-16 code units. Inside an RTL run the two halves of a
surrogate pair come out in reverse order. `map.Select(li => text[li])` then builds a string with a
low surrogate before its high surrogate: invalid UTF-16 and a wrong visual string. The current
corpus has no non-BMP character inside an RTL run (checked), so this is latent. The first emoji
inside Arabic text will produce a wrong oracle, or a serializer failure.
**Fix:** Build the visual order with `ubidi_writeReordered(..., UBIDI_DO_MIRRORING=0)`, which keeps
surrogate pairs together. Alternatively, rebuild per code point by mapping each code point's lead
unit and copying the whole rune.

### WR-09: The SPIKE-05 evidence predates the CR-01 oracle fix and was never regenerated

**File:** `tools/oracles/text-oracle/Program.cs:343-363`
**Issue:** Commit `9f58d36` (2026-12-15 16:02) moved the ICU break iteration inside the
`fixed` scope, because the iterator was reading unpinned string memory. The committed
`spikes/s05-text/evidence/oracle.json` comes from `a738085` (00:11 that day), produced by the
unsafe code. The PROVEN verdict in `SPIKE-REPORT.md:16` therefore rests on output from the
version with the bug. The output is probably identical, because a GC move during that window is
unlikely, but nobody checked.
**Fix:** Re-run `spikes/s05-text/run.ps1`. Commit the regenerated `oracle.json` and `diff.md`, or
record that the regenerated output is byte-identical.

### WR-10: The profile-path scrub is case-sensitive and covers only backslash JSON paths

**File:** `baseline/run.ps1:393-394`
**Issue:** The repository is public, and the comment promises that no local user name reaches the
committed file. `String.Replace` is ordinal and case-sensitive, and it matches only the
JSON-escaped backslash form. A lowercase `c:\users\<name>` from a process command line or an
MSBuild log line (`stage`), or a `C:/Users/<name>` form, passes through unchanged into
`results.json`.
**Fix:**
```powershell
$prof = [regex]::Escape(($env:USERPROFILE | ConvertTo-Json).Trim('"'))
$json = [regex]::Replace($json, $prof, '%USERPROFILE%', 'IgnoreCase')
$json = [regex]::Replace($json, [regex]::Escape($env:USERPROFILE.Replace('\','/')), '%USERPROFILE%', 'IgnoreCase')
```

## Info

### IN-01: `UbidiDefaultRtl` has the wrong value and is unused

**File:** `tools/oracles/text-oracle/Program.cs:240`
**Issue:** ICU's `UBIDI_DEFAULT_RTL` is `0xFF`, not `0x7F`. Nothing references the constant.
**Fix:** Delete it, or set it to `0xFF`.

### IN-02: SkiaSharp, HarfBuzzSharp and Uno.WinUI versions are null for single-file publishes

**File:** `baseline/run.ps1:448-458` (data: `results.json:244-246`)
**Issue:** `-p:PublishSingleFile=true` bundles `*.deps.json` into the executable, so
`Get-DepsVersion` returns `$null` for every aggressive cell.
**Fix:** Read the versions from the traced or untrimmed output, or from
`obj/project.assets.json`.

### IN-03: The owner decision is dated after the commit that records it

**File:** `baseline/BASELINE.md:19, 214`; `SPIKE-REPORT.md:20`; `docs/adr/0001-skia-binding.md:57`
**Issue:** These files say "2026-12-16". Commit `735d477`, which records the decision, is dated
2026-12-15 19:10 -0500, and every other date in these files is local time.
**Fix:** Use 2026-12-15, or mark the date as UTC.

### IN-04: BASELINE attempt counts and the escalation wording are loose

**File:** `baseline/BASELINE.md:17, 34, 222-250`
**Issue:**
- "ILLink stalls (6 attempts)" counts attempt 5, which failed at restore and never reached ILLink.
- "With two ILLink versions" means two override versions; three ILLink versions were tried in
  total.
- The escalation options 2-5 still read as open after the decision.
**Fix:** Say "5 reached ILLink", list all three versions, and label options 2-5 as "not chosen".

### IN-05: `publish_command` duplicates `Get-PublishArgs` and misstates the untrimmed environment

**File:** `baseline/run.ps1:368`
**Issue:** The recorded command is assembled separately from the real argument list, so the two
can drift apart. For `untrimmed` it records `PublishTrimmed=False (env)`, but no environment
variable is set in that case.
**Fix:** Derive the command from `$sizeArgs`, with `$OutDir` made relative. Write the env prefix
only when the variable is actually set.

### IN-06: A stale `analysis-part.json` can be reused, and the speedscope path is recorded even when conversion failed

**File:** `baseline/run.ps1:529-547`
**Issue:** The part file is never deleted before `analyze.cs` runs. A failed speedscope conversion
only produces a warning, but `speedscope` is still written into the run.
**Fix:** `Remove-Item $partPath -ErrorAction SilentlyContinue` before the analysis. Store `$null`
for `speedscope` when the conversion fails.

### IN-07: The CPU name is not trimmed

**File:** `baseline/run.ps1:365` (data: `results.json:708`)
**Fix:** `.Name.Trim()`.

### IN-08: Phantom requirement: the `ICU_PROBE` mode has no caller

**File:** `tools/oracles/text-oracle/Program.cs:28-33`
**Category:** necessity
**Issue:** Nothing in the repository sets `ICU_PROBE` (`spikes/s05-text/run.ps1` does not), and
the same facts are already in the main output (`unicode_version`, `grapheme_available`). It looks
like a leftover from bring-up; whether it is still wanted is a judgment call.
**Fix:** Remove it, or document it in the usage line.

### IN-09: Already defended elsewhere: matching ILLink by command line

**File:** `baseline/run.ps1:113-117`
**Category:** necessity
**Issue:** Publishes run with `--disable-build-servers`, so ILLink is always a descendant of the
root process and the tree walk finds it. The code's own comment, and the recorded
`illink_cmdline` (`results.json:730`, which holds only an `.rsp` under %TEMP%), show that the
command line does not name `$src` or `obj`. The `$src`/`$projObj` match therefore adds nothing in
the observed setup, and it could catch another publish of the same app (see IN-11).
**Fix:** Drop the command-line arm, or keep it only as a fallback for when the tree walk finds no
ILLink.

### IN-10: smoke.ps1 skips two documented guarantees, and Case A depends on timing

**File:** `baseline/smoke.ps1:58-109`
**Issue:**
- No case covers "a failure never overwrites a measured cell".
- No case covers a reset caused by changed arguments or SDK (via `-ExtraPublishArgs`).
- No case covers the CR-01 path.
- Case A assumes the publish takes longer than 3 s.
**Fix:**
- Add a Case E: run with `-PublishTimeoutMinutes 0.05` against the measured cell and assert it is
  unchanged.
- Add a Case F with `-ExtraPublishArgs '-p:Foo=1'`, asserting a reset.

### IN-11: Concurrent runs for the same app share the clone and the `bin`/`obj` directories without a lock

**File:** `baseline/run.ps1:158-162, 315`
**Issue:** Two configurations of one app, run at the same time, delete each other's `bin`/`obj`.
The kill logic can also terminate the other run's ILLink.
**Fix:** Take a lock file per app (`.work/<app>.lock`), or state in BASELINE that runs must be
sequential.

### IN-12: `GraphemeAvailable` treats any ICU error as "data missing"

**File:** `tools/oracles/text-oracle/Program.cs:324-335`
**Issue:** Any `InvalidOperationException` disables the grapheme category silently. The comment,
however, says only `U_FILE_ACCESS_ERROR` (4) is expected.
**Fix:** Have `Check` throw a typed exception that carries the status, and return false only when
the status is 4.

---

_Reviewed: 2026-12-15_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

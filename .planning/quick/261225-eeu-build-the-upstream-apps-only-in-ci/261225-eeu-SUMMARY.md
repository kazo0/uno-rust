---
phase: quick-261225-eeu
plan: 01
status: complete
subsystem: wasm-tooling
tags: [wasm, security, ci]
requirements: [APP-06]
requires: []
provides: [CI_ONLY check in publish-baseline.ps1, control provenance.publisher_outside_ci_refused, wasm-tools-net10 approval record]
affects: [measure scenario, wasm-upstream job]
key-files:
  created: []
  modified:
    - tools/wasm/publish-baseline.ps1
    - tools/wasm/scenarios/measure.mjs
    - TOOLCHAIN.md
key-decisions:
  - "D-01 (owner, 2026-12-25): publish-baseline.ps1 refuses to build Chefs and Gallery outside GitHub Actions; no environment filtering and no override switch."
  - "D-02 (owner, 2026-12-25): the wasm-tools-net10 workload at set 11.0.100 is approved for the wasm-upstream CI job only."
actuals:
  tokens: 1630
  tasks: 2
  commits: 2
plan_head_before: b59d86cdb15a5c3fe5ff1cade1629b829951d542
plan_head_after: 287cd540553225ea252e00421fb42b8bd5e54741
metrics:
  completed: 2026-12-25
---

# Quick task 261225-eeu: Build the upstream apps only in CI Summary

Outside GitHub Actions, `publish-baseline.ps1` and `measure --case upstream` now stop with `CI_ONLY` before they fetch, build or delete anything (the test harness still writes its own `report.json`). This closes T-10-16 for that script. The approved `wasm-tools-net10` workload is recorded in `TOOLCHAIN.md`.

## Commits

| Task | Commit | Files |
|---|---|---|
| 1. Refuse outside CI | `1961bfb7` | `tools/wasm/publish-baseline.ps1`, `tools/wasm/scenarios/measure.mjs` |
| 2. Record the workload | `287cd540` | `TOOLCHAIN.md` |

## Undo proof

The new control ran before the script had the check. The case exited 1 with these lines (the worktree path is shortened to `...`):

```
PASS provenance.publisher_recorded_failure_exits_1 exit=1 reason=GIT_FAILED (exit 128): git -c credential.helper= fetch --depth 1 origin d3591606dae2e5f4892ab4872a8dd94c2fc9e211 fatal: transport 'https' not allowed
PASS provenance.publisher_unexpected_failure_exits_1 exit=1 reason=n/a PUBLISH_BASELINE_PARTIAL failed=1: chefs: unexpected: Unable to clear content of '...\target\wasm\evidence\measure\publisher-control\records\chefs.json' because it is a directory. Clear-Content is only supported on files.
FAIL provenance.publisher_outside_ci_refused exit=1 fatal: transport 'https' not allowed
```

With the check, the third line is:

```
PASS provenance.publisher_outside_ci_refused exit=1 CI_ONLY: publish-baseline.ps1 runs only in GitHub Actions: it builds third-party apps, whose build code could read the secrets in this environment.
```

## Checks

| Check | Result |
|---|---|
| `measure --case provenance` | OK, 13 assertions (12 before) |
| `measure --case samples` | OK, 13 assertions |
| `measure --case completeness` | OK, 14 assertions |
| `measure --case upstream` without `GITHUB_ACTIONS` | exit 1, `MEASURE_FAILED CI_ONLY`; both seeded files survive |
| `measure --case upstream` with `UNO_UPSTREAM_REUSE_PUBLISH=1`, no earlier publish | passes the check, then stops with `UPSTREAM_RECORDS_MISSING` |
| `TOOLCHAIN.md` greps | all match |
| Changed files | only the three planned ones; no pin, publish argument, limit or recorded command changed |

No clone or publish ran on this machine. No cargo command ran, because no Rust file changed.

**Not checked:** that the `wasm-upstream` job still publishes. Only the first CI run after the merge can show that.

## Deviations from Plan

None. The reuse check in the table above is extra.

## Open points

- **For the owner: `baseline/run.ps1` has the same exposure.** That Phase 1 Windows desktop tool also clones Chefs and Gallery and publishes them with the caller's whole environment. No CI job runs it. The decision of 2026-12-25 does not name it, so it is unchanged.
- The new control runs only locally, because no CI job runs the `provenance` case (accepted as T-eeu-04).

## Self-Check: PASSED

- The three modified files exist and are committed; both commits are ancestors of HEAD.
- Two commits since `b59d86cd`, measured with `git rev-list --count`. Neither deletes a file.

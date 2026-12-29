---
phase: 10-webassembly-host
plan: 09
subsystem: wasm-ci
tags: [wasm, ci, pins, github-actions, gap-closure]
status: complete
requires: []
provides:
  - "Pins drift control independent of installed 11.0.1 pack"
  - "ci.yml parseable by GitHub (no job-level runner context)"
  - "Owner push decision for 10-10..10-13"
affects: [10-10, 10-11, 10-12, 10-13]
tech-stack:
  added: []
  patterns: ["synthetic negative-control directory under target/", "runner-derived env exported via GITHUB_ENV in a step"]
key-files:
  created: []
  modified: [tools/wasm/build.ps1, .github/workflows/ci.yml]
decisions:
  - "Pins drift control uses a synthetic target/wasm/pins/control/<PackId>/11.0.1 directory recreated every run"
  - "UNO_PLAYWRIGHT_DIR is exported from a step via GITHUB_ENV, since job-level env cannot use the runner context"
  - "Owner chose branch-then-main: test runs on gc/phase10-ci via dispatch; main pushed only at 10-10 Task 1 and 10-13 Task 1"
metrics:
  completed: 2026-12-21
actuals:
  tokens: 600
  tasks: 3
  commits: 3
plan_head_before: 7e1c32e48f9b7ced6db869ae82840f03f41a1513
plan_head_after: 519cef987d788766394d4776f3e2c737d481c8d9
---

# Phase 10 Plan 09: Gap closure GC-1, local half Summary

The Pins 11.0.1 drift control now uses a synthetic, per-run pack directory, so clean runners no longer hit PACK_MISSING / PINS_CONTROL_FAILED. ci.yml's wasm-browser job now exports UNO_PLAYWRIGHT_DIR from a step instead of job-level `runner.temp`, so GitHub can create the workflow's jobs.

## Tasks

| Task | Name | Commit | Files |
|------|------|--------|-------|
| 1 | Pins drift control against a synthetic 11.0.1 directory (tracer) | ba61ddbd | tools/wasm/build.ps1 |
| 2 | ci.yml job-level context fix and a context audit of both workflows | 09794d1a | .github/workflows/ci.yml |
| 3 | Owner approves the GC push scope and the lint choice (checkpoint:decision) | n/a | this SUMMARY |

## Evidence (local, Windows, win-x64)

- `pwsh -NoProfile -File tools/wasm/build.ps1 -Mode Pins -TimeoutSec 1200`: exit 0.
- `target/wasm/pins/pins.log`:
  - `PINS_CONTROL pack=11.0.1 rejected=True reasons=[PACK_VERSION_MISMATCH: 11.0.1 != 11.0.0; PACK_VERSION_MISMATCH: directory X:\src\uno-rust\.claude\worktrees\agent-a90a8152eb618dbfe\target\wasm\pins\control\Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64\11.0.1]`
  - `PINS_OK sdk=11.0.101 workload=11.0.100 pack=Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.win-x64/11.0.0 revision=6ea9c28c38cdd40c1032fa04400c9d16230ee180`
- The control-line grep prints 1; `grep -c PACK_MISSING pins.log` prints 0; the `Split-Path -Parent $meta.PackDir` grep prints 0.
- `pwsh -NoProfile -File tools/wasm/check-dotnet.ps1 -Case PinsEvidence`: `PINS_EVIDENCE_OK assertions=5`.
- Workflow context gate (ci.yml + wasm-dotnet.yml): 0. `runner.temp` count in ci.yml: 2. The `UNO_PLAYWRIGHT_DIR=$RUNNER_TEMP/playwright` grep prints 1. The `$GITHUB_ENV` grep prints 2. The permissions/contents/actions diff grep prints 0.
- Audit: the only invalid job-level context was ci.yml's wasm-browser `UNO_PLAYWRIGHT_DIR` entry. The job-level `github.workspace` uses are allowed. wasm-dotnet.yml uses `runner.temp` only in step env.
- PyYAML and PowerShell ConvertFrom-Yaml both parse ci.yml. Only GitHub's own parser can confirm the workflow is valid; that check is 10-10 Task 1.

Not proven here: the clean-runner Pins result (no 11.0.1 pack installed). This machine has 11.0.1 installed, but the control no longer reads the installed tree, so the result does not depend on it. CI confirmation is 10-10.

## Push decision

Owner choice: **branch-then-main** (option 1).

Approved push scope:
- Test runs go to branch `gc/phase10-ci` via `gh workflow run` dispatch.
- `main` is pushed only twice: once at 10-10 Task 1 and once at 10-13 Task 1, each after the local gate is green.
- Any other push to `main` needs a new owner decision.
- actionlint was not run (not downloaded, not added to the repo or CI).

Nothing was pushed in this plan.

## Deviations from Plan

None in behaviour. One follow-up comment-only commit adds the literal path `target/wasm/pins/control` to the control comment, so the plan's artifact check (`contains: "pins/control"`) matches.

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: tools/wasm/build.ps1 (contains `pins/control`)
- FOUND: .github/workflows/ci.yml (contains `GITHUB_ENV`)
- FOUND: ba61ddbd (ancestor of HEAD)
- FOUND: 09794d1a (ancestor of HEAD)
- FOUND: 519cef98 (ancestor of HEAD)

---
phase: quick-261224-ltw
plan: 01
subsystem: wasm-host
tags: [wasm, startup, sha256, fonts, wasm-opt]
status: complete

requires:
  - phase: 10-webassembly-host
    provides: the committed-font check that runs before the first layout
provides:
  - "The font check hashes each 64-byte block in its own function, so the browser runs it in optimised code"
  - "Known SHA-256 digests around the padding boundary"
affects: [10-webassembly-host]

actuals:
  tokens: 1283
  tasks: 2
  commits: 1
plan_head_before: 699e2fd3fba8264f26fa4f25aef0c9482c697c57
plan_head_after: 2e20af75335146d1da69875bb96c2fb0849972f9

tech-stack:
  added: []
  patterns: ["Hot wasm loops go in a function with at least two call sites, so wasm-opt keeps it separate"]

key-files:
  created: []
  modified: [crates/uno-host-wasm/src/assets.rs]

key-decisions:
  - "Keep the block hash separate with two call sites; #[inline(never)] alone does not stop wasm-opt"

requirements: [APP-06]

metrics:
  duration: 37 min
  completed: 2026-12-24
---

# Quick task 261224-ltw: Hash the bundled fonts in short calls Summary

**The median first frame on a cold load of the release catalog fell from 1888 ms to 465 ms, because each SHA-256 block is now hashed in its own short call.**

Commit `2e20af75`, one source file: `crates/uno-host-wasm/src/assets.rs`.

## What changed

- The body of the block loop moved into a private `#[inline(never)] fn compress`. The only edit inside it is `= h` to `= *h`, because the state is now a reference.
- `sha256` calls it from two loops, one for the whole blocks and one for the padding blocks.
- A comment says why the function needs two call sites.
- A new test checks the plan's nine digests. It passed on the old `sha256` before the change and on the new one after it.
- `verify`, the error strings, the font table and the signature of `sha256` are unchanged.

## Measurements

Ten cold loads in one session, alternating before and after, each with a new headless Chrome profile and no build running. The profiler was on (1 ms sampling) for both packages. Times are in ms. "First frame" is `unoHost.surface.frames[0].t`, counted from navigation.

| Load | Before: first frame | Before: hash (11604) | After: first frame | After: hash (6806 + 11605) | After: block function alone (6806) |
|---|---|---|---|---|---|
| 1 | 2019 | 1706.9 | 465 | 162.6 | 151.8 |
| 2 | 1939 | 1662.8 | 465 | 157.2 | 148.0 |
| 3 | 1888 | 1588.7 | 439 | 157.7 | 148.5 |
| 4 | 1846 | 1554.1 | 438 | 159.1 | 148.6 |
| 5 | 1860 | 1567.2 | 473 | 155.5 | 144.6 |
| **Median** | **1888** | **1588.7** | **465** | **157.7** | **148.5** |

Functions 11604 and 11605 also do other startup work, so both hash columns slightly overstate the hash time.

One extra load of each package ran first, to check that the probe found the functions. Those two are not in the table: before 2198 ms, after 464 ms.

## Module scan (`hashfn.py`)

| Package | Revision | Hash function | Size | Direct calls | `catalog.wasm` |
|---|---|---|---|---|---|
| Before (`X:/src/uno-rust/target/wasm-owner-check`) | 4019e2b9 | 11604 | 31,140 bytes | none (inlined into startup) | 19,905,151 bytes |
| After (`target/wasm-after-ltw` in the worktree) | 2e20af75 | 6806 | 941 bytes | 2, both from 11605 | 19,905,244 bytes |

The measured package is build `6d1afb5119dd43779214d88d178b5239`. The scenarios rebuilt the release package from the same commit (build `a2b38823119e4412be6f8daf8009836f`).

## Verification

| Step | Result |
|---|---|
| New test on the old `sha256` | pass |
| `cargo test -p uno-host-wasm`, `-p catalog --test browser_metrics`, clippy on the crate | exit 0 |
| Release package build | exit 0 |
| `browser_metrics`, run again on the commit | exit 0, 3 passed |
| `test.mjs catalog --case live --rebuild` | exit 0, 342 assertions |
| `test.mjs input-fonts` | exit 0, 268 assertions, including rejection of a corrupt font before any frame |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask stub-gate`, `core-purity` | exit 0, exit 0 |
| `cargo xtask size-report --check` | exit 0 |
| `cargo xtask size` | exit 0, 331,366 bytes under budget |
| `cargo xtask size --features size-canary` | exit 1 as required, over budget by 192,922 bytes |
| `cargo test --workspace --no-fail-fast` | exit 0: 4871 passed, 0 failed, 1 ignored (an existing doc test in `uno-element`) |
| `cargo xtask port-status --check`, phases 1 to 9 closed | exit 0 |
| Diff against the merge base, without `.planning` | only `assets.rs` |

Every check in the plan was run. Left to the orchestrator, as the task asked: the ROADMAP and STATE updates, marking APP-06, and the commit of this file.

The logs (`target/measure.log`, `target/v-*.log`, `target/test.log`) and the measured package are in the ignored `target` folder of the worktree `X:/src/uno-rust/.claude/worktrees/agent-acff46e414dea41dd`. They go away with it.

## Deviations from Plan

None in the code or the checks.

One slip in the setup: a stray command of mine waited for input for about 11 minutes and left an empty `target.env` in the checkout. A normal stop had no effect, so I force-stopped that shell and its `cat` process (both mine), and deleted the file before the commit and the package build.

## Known Stubs

None.

## Self-Check: PASSED

- `crates/uno-host-wasm/src/assets.rs` has `compress` and its two call sites.
- `2e20af75` is in the branch history and changes one file.
- `target/wasm-after-ltw/manifest.json` names revision `2e20af75`.
- `target/measure.log` holds the ten loads.

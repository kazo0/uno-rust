---
phase: 10-webassembly-host
plan: 10
subsystem: wasm-ci
tags: [wasm, ci, github-actions, gap-closure, mono-relink]
status: complete
requires: ["10-09"]
provides:
  - "ci.yml creates jobs again on push to main (gap 1 closed)"
  - "wasm-dotnet production and s02 green on main at 8b93598b (gap 2 closed, APP-06 SC4 link leg)"
affects: [10-11, 10-13]
tech-stack:
  added: []
  patterns: []
key-files:
  created: []
  modified: []
decisions:
  - "No tools/wasm fix was needed: the 10-09 changes alone took both wasm-dotnet jobs through Pins, the Mono relink, the browser run and the EH scan on a clean runner"
metrics:
  completed: 2026-12-21
actuals:
  tokens: 1500
  tasks: 1
  commits: 0
plan_head_before: 8b93598b9ea8fb67393cb3c0a4fdb91d1557c1bd
plan_head_after: 8b93598b9ea8fb67393cb3c0a4fdb91d1557c1bd
---

# Phase 10 Plan 10: GC-1 exit in CI Summary

The 10-09 fixes, pushed unchanged, make GitHub create the ci.yml jobs again. Both wasm-dotnet jobs (production and s02) pass on a clean Ubuntu runner past Pins and through the Mono relink, first on `gc/phase10-ci` and then on `main` at the same SHA, 8b93598b.

## Pushes (within the 10-09 approved scope)

| Ref | From | To | Kind |
|-----|------|----|------|
| `gc/phase10-ci` | (new) | 8b93598b9ea8fb67393cb3c0a4fdb91d1557c1bd | new branch |
| `main` | 1dcfd06f | 8b93598b9ea8fb67393cb3c0a4fdb91d1557c1bd | fast-forward, the single 10-10 main push |

No force-push and no other branches. The next approved main push is 10-13 Task 1.

## Branch runs (`gc/phase10-ci`, workflow_dispatch, head 8b93598b)

| Workflow | Run ID | Result |
|----------|--------|--------|
| wasm-dotnet | [50962708385](https://github.com/kazo0/uno-rust/actions/runs/50962708385) | success: production success, s02 success |
| ci.yml | [50962705064](https://github.com/kazo0/uno-rust/actions/runs/50962705064) | 7 jobs created (gap 1). At the time of writing: miri success; size (ubuntu), capi (windows), capi (ubuntu) failure (pre-existing, out of scope); image-diff x2 and size (windows) still running |

## Main runs (push, head 8b93598b9ea8fb67393cb3c0a4fdb91d1557c1bd = origin/main)

| Workflow | Run ID | Result |
|----------|--------|--------|
| wasm-dotnet | [50963944407](https://github.com/kazo0/uno-rust/actions/runs/50963944407) | **success**: production success, s02 success |
| ci | [50963944999](https://github.com/kazo0/uno-rust/actions/runs/50963944999) | jobs created (7 at first poll). miri success; size (ubuntu), capi (windows), capi (ubuntu) failure (pre-existing, out of scope); image-diff x2 and size (windows) still running. wasm-browser, wasm-measure and wasm-upstream are downstream of image-diff and belong to 10-11 |

## PINS_CONTROL (main production artifact `wasm-dotnet-production-50963944407-1`, `target/wasm/pins/pins.log`)

```
PINS_CONTROL pack=11.0.1 rejected=True reasons=[PACK_VERSION_MISMATCH: 11.0.1 != 11.0.0; PACK_VERSION_MISMATCH: directory /home/runner/work/uno-rust/uno-rust/target/wasm/pins/control/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64/11.0.1]
```

`grep -c PACK_MISSING pins.log` prints 0, in both the branch and the main artifact. The branch artifact also has `PINS_OK sdk=11.0.101 workload=11.0.100 pack=Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64/11.0.0 revision=6ea9c28c38cdd40c1032fa04400c9d16230ee180`.

## Past Pins: the production job log (branch run 50962708385)

```
PINS_EVIDENCE_OK assertions=5
LINK_EVIDENCE_OK assertions=7
REPORT_EVIDENCE_OK assertions=6
RELINK_OK native=dotnet.native.uoqg3el61m.wasm bytes=12154840 emcc=/home/runner/work/_temp/dotnet/packs/Microsoft.NET.Runtime.Emscripten.6.0.2.Sdk.linux-x64/11.0.0/Sdk/../tools/emscripten/emcc table=[uno_api_fingerprint,uno_create,uno_init,uno_next_wake,uno_post,uno_post_release,uno_pump,uno_release]
BROWSER_OK fingerprint=0xc042c12c987b86b1 chrome=Chrome/159.0.8154.58 mismatch_control=rejected
CONTRACT_OK {...}
EH_SCAN_OK {"archive_calls":107708,"rust_eh":0,"final_calls":114051,"final_legacy_eh":0,"final_exnref":370,...}
NEGATIVE_LINK_OK symbol=uno_api_fingerprint ...
CHECK_DOTNET_OK case=All revision=8b93598b9ea8fb67393cb3c0a4fdb91d1557c1bd elapsed_s=154.4
```

## Verify

The plan's `<automated>` command printed `success,success` and exited 0 (wasm-dotnet run 50963944407 at origin/main, ci.yml run 50963944999 with more than 0 jobs).

## Tasks

| Task | Name | Commit | Files |
|------|------|--------|-------|
| 1 (tracer) | Push GC-1 fixes; ci.yml creates jobs; wasm-dotnet production and s02 green on main | none (no code change needed) | none |

Tracer gate: verify re-run end-to-end on main and passed; there is no expansion task in this plan.

## Deviations from Plan

None. No `fix(10-10):` commit was needed because both wasm-dotnet jobs passed on the first dispatch.

## Known Stubs

None.

## Self-Check: PASSED

- FOUND: 8b93598b on origin/main (verify's headSha comparison)
- FOUND: wasm-dotnet main run 50963944407, success,success
- FOUND: ci.yml main run 50963944999, jobs > 0

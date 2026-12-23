---
phase: 10-webassembly-host
plan: 12
status: complete
subsystem: wasm-ci
tags: [wasm, ci, github-actions, gap-closure, browser-references, goldens]
requires:
  - phase: 10-webassembly-host
    provides: "10-11: wasm-browser running end to end on Ubuntu, and REFERENCE_DECISION per-runner-linux"
provides:
  - "browser-refs.mjs platform map: win32 uses tests/golden-browser, linux uses tests/golden-browser-linux, anything else is refused"
  - "ci.yml dispatch input browser_references=regenerate, which measures the Linux set against the run's own Windows references and uploads it"
  - "tests/golden-browser-linux: 65 raster and 65 WebGL references, approved by the owner on 2026-12-22"
affects: [10-13]
tech-stack:
  added: []
  patterns: ["reference sets keyed by the runner platform that rendered them", "reference generation only by explicit workflow_dispatch input"]
key-files:
  created:
    - tests/golden-browser-linux/ (manifest.json; raster/ and webgl/ with sidecars; raster-residual/ and webgl-residual/)
  modified:
    - tools/wasm/scenarios/browser-refs.mjs
    - tools/wasm/scenarios/catalog.mjs
    - .github/workflows/ci.yml
key-decisions:
  - "The platform is resolved on use (refDir()), not when the module loads, so cases that need no references still run on a platform without a set"
requirements-completed: []
coverage:
  - id: D1
    description: "Platform-keyed reference directory with offline controls (map, unsupported platform, one directory per platform, missing manifest)"
    requirement: TOOL-03
    verification:
      - kind: unit
        ref: "node tools/wasm/test.mjs catalog --case artifacts --timeout-ms 30000"
        status: pass
    human_judgment: false
  - id: D2
    description: "Dispatch-only generation of the Linux set on CI"
    requirement: TOOL-03
    verification:
      - kind: e2e
        ref: "https://github.com/kazo0/uno-rust/actions/runs/51197808988"
        status: pass
    human_judgment: false
  - id: D3
    description: "The measured Linux reference set"
    requirement: TOOL-03
    verification:
      - kind: integration
        ref: "validateBrowserRefs on tests/golden-browser-linux with the locally computed binding"
        status: pass
    human_judgment: true
    rationale: "The review path requires the owner to look at the set before it is pushed (Task 3)"
actuals:
  tokens: 3200   # chars/4 over the code and workflow diff; the generated reference set is excluded
  tasks: 3
  commits: 5     # measured before the closing docs commit
plan_head_before: a3e41df5d5a2ea52b458743ef4a14ceed9041f2c
plan_head_after: 618f2ee6debfd8262080c632a768b78d4b204562
duration: 1h 30m
completed: 2026-12-22
---

# Phase 10 Plan 12: Linux browser reference set Summary

**Ubuntu now has its own measured browser reference set, generated on CI by explicit dispatch and approved by the owner. A `pairs` run against it on a separate run is still pending.**

DECISION_APPLIED per-runner-linux

## Commits

| Commit | Task | Message | Pushed |
|---|---|---|---|
| `ebf7c6c3` | 1 RED | test(10-12): add failing controls for the platform-keyed browser references | yes, `gc/phase10-ci` |
| `a21a6649` | 1 GREEN | feat(10-12): key browser references by runner platform and generate the Linux set on dispatch | yes, `gc/phase10-ci` |
| `e5089849` | 2 | test(10-12): add the measured Linux browser reference set (run 51197808988) | held for the review; goes out with the PR branch |

The only push was a fast-forward of `gc/phase10-ci` from 1f3a8e20 to a21a6649.

## Task 1: platform map and dispatch-only generation

- `refDir(platform)` in `browser-refs.mjs` looks up a frozen map. Any platform other than win32 or linux throws `BROWSER_REFS_UNSUPPORTED_PLATFORM`.
- `pairs` checks that the resolved directory has a manifest and otherwise fails with `BROWSER_REFS_MISSING`, just before the existing validation.
- `ci.yml` has the `browser_references` input (none or regenerate). A regenerate run replaces the Browser matrix with Regenerate, Stage and Upload, skips the Release package upload, and skips `wasm-measure`. `wasm-upstream` is skipped with it because it needs `wasm-measure`.

RED evidence:
- **Result:** `catalog --case artifacts` exited 1 on `FAIL artifacts.browser_refs_win32_dir browserRefs.refDir is not a function`, after 20 existing passes. The log is `target/wasm/evidence/catalog/red-10-12.log` (untracked).
- **Assessment:** it is an assertion in the target control, not a load failure, because the control uses a namespace import. `Report.check` stops at the first failure, so only the first of the six new controls showed red.
- **Two other controls checked by breaking the code after GREEN:** mapping a third platform to `tests/golden-browser` failed `browser_refs_one_dir_per_platform`, and forcing the presence check to pass failed `browser_refs_missing_manifest_rejected`.
- **Not run:** the GSD classifier (`check tdd-red-evidence`), because this runner writes none of its supported report formats.

| Criterion | Check | Result |
|---|---|---|
| Task verify | the plan's `<automated>` commands, per-runner-linux branch | PASS |
| More than 24 assertions | `catalog --case artifacts` | PASS, `CATALOG_OK assertions=30` (local and on Ubuntu) |
| Reports unchanged | `catalog --case reports` | PASS, `CATALOG_OK assertions=7` |
| Map names the Linux set | `grep -c "golden-browser-linux"` in browser-refs.mjs | PASS, 2 |
| `== 'regenerate'` guards | `grep -c` in ci.yml | PASS, 3 |
| `!= 'regenerate'` guards | `grep -c` in ci.yml | PASS, 3 |
| One staged upload path | `grep -c 'runner.temp }}/browser-references-linux'` | PASS, 1 |
| Policies and goldens unchanged | `git diff --quiet f35fe550 -- <3 policies> tests/golden tests/golden-browser` | PASS, exit 0 |
| RED and GREEN separate | `git log` | PASS |

The workflow was also parsed and compared with its previous version. Only `wasm-browser` steps and the `wasm-measure` condition changed, permissions are the same, and every earlier step is still there in the same order.

## Task 2: generation, transfer and validation

Generation run: [51197808988](https://github.com/kazo0/uno-rust/actions/runs/51197808988), `workflow_dispatch` with `browser_references=regenerate`, attempt 1, at a21a6649. The run concluded `success`.

| wasm-browser step | Conclusion |
|---|---|
| Setup steps through "Desktop font metrics export" | success |
| Browser matrix | skipped (intended) |
| Regenerate the Linux browser references | success, 546 s, `CATALOG_OK assertions=530` |
| Stage the Linux browser references | success |
| Upload the Linux browser references | success |
| Evidence upload | success |
| Release package upload | skipped (intended) |
| Job | success |

The size, capi, miri and image-diff jobs passed. wasm-measure and wasm-upstream were skipped.

| Generation record | Value |
|---|---|
| Chrome | 159.0.8154.58 |
| CPU | AMD EPYC 9V74 80-Core Processor |
| Revision | a21a66492103a47a0dc384330816b8c8e709e424 |
| windows_run_id | 51197808988-1 |
| WebGL | deterministic: 3 repeats byte-identical |

Transfer checks, all before extraction:
- One artifact named `browser-references-linux-51197808988-1` (ID 17612446067), not expired.
- The zip's SHA-256 equals the API digest: `c4f34a68e6292f5f5c614e0a649320d459445bb232bd604e3f480b6d2ad94ca6`.
- `unzip -Z1` lists 392 entries, with 0 allow-list rejections, 0 duplicates and 0 symlinks.

`validateBrowserRefs` accepted the set in its final location. The binding was computed locally, with the Skia archive hash taken from the committed Windows manifest, not from the download.

| Criterion | Check | Result |
|---|---|---|
| Task verify | the plan's `<automated>` commands | PASS, `65,65,true` |
| LFS files | `git lfs ls-files`, golden-browser-linux count | PASS, 260 |
| LFS filter on the new path | `git check-attr filter` | PASS, lfs |
| Run, steps, digest and entry count recorded | this section | PASS |
| Existing sets and policies unchanged | `git diff --quiet f35fe550 -- ...` | PASS, exit 0 |

## The set compared with tests/golden-browser

Residual against the same-run Windows capture, per case:

| Backend | Linux min..max | Windows set min..max |
|---|---|---|
| raster | 1,150..7,940 px | 1,150..7,940 px |
| WebGL2 | 1,077..7,285 px | 1,077..7,314 px |

Pixels that differ from the Windows-rendered set:

| Backend | Stems with any difference | Most pixels in one stem | Stems over the policy threshold | Most pixels over it in one stem |
|---|---|---|---|---|
| raster | 0 of 65 (PNG files identical) | 0 | 0 | 0 |
| WebGL2 | 59 of 65 | 1,837 | 27 (T=6) | 84 (sum 996) |

- **Most pixels of any size:** commandslayout-light-ts150 (1,837), textinput-light-ts150 (1,835), textinput-light-ts100-focused (1,551), textinput-light-ts100 (1,519), commandslayout-light-ts100 (1,394). At most one pixel in each is over the threshold.
- **Most pixels over the threshold:** the settings page at 84 (highcontrast, dark, light ts100, light ts150), then toggles-highcontrast (74) and toggles-highcontrast-checked (72).
- **Match with 10-11:** 27 stems, at most 84 px and a sum of 996 are what 10-11 measured (81 of 195 pairs, 84 px, 2,988 over three repeats).
- **Repeatability across runs:** all 260 captures from run 51178016883 (65 raster, 3 x 65 WebGL) are byte-identical to this set. That run used the same rendering code before the set existed. It is not the fresh `pairs` run that the review path asks for.

What I saw in the images:
- Five WebGL pairs, side by side: buttons-light-ts100, commandslayout-light-ts150, textinput-light-ts150, settings-highcontrast-ts100 and toggles-highcontrast-ts100. I found no visible difference in layout, colour, text or icons at normal size.
- buttons-light-ts100: the Accent button is filled blue with a white label, and the "Uno Platform" link is visible, on raster and WebGL. F1 has not come back.
- At 16x, the settings and toggles differences are single antialiasing pixels on the radio-button rings. The recorded deltas of 255 there are pixels at alpha 64 on Windows and fully transparent on Linux, so the visible step is smaller than the number suggests.

## Finding outside this plan: the TextBox caret is too short

In the textinput scenes the caret is 16 px tall at text scale 100 and at 150. In the Uno goldens it is 19 px and 26 px. The Desktop port's own captures also show 16 px, and so do both browser sets, so this is a defect in the port and not in the Linux set. Desktop `image-diff` does not catch it: the short caret is the only difference from the Uno golden in those two scenes, 4 px and 11 px, and the limit is 73 px (0.01 %). Both browser reference sets record the short caret, so fixing it will need a reviewed regeneration of both. Not fixed here; logged in `deferred-items.md`.

## Owner review

**Approved** by the owner on 2026-12-22, relayed by the coordinator. GSD auto mode was not applied.

- **Owner's words:** "images approved, open a pr".
- **Shown before the verdict:** three side-by-side pairs (buttons light 100, textinput light 150, settings high contrast 100), the per-backend differences and the caret finding.
- **TextBox caret:** the defect was disclosed before the approval. It is not part of this plan and stays in `deferred-items.md` as its own later task.

**Review path step 3 is pending:** a fresh `pairs` run against this set, on a separate run. The orchestrator is opening a pull request, so the first separate run will be that PR's CI run. 10-13 records the result.

The reference commit is `e5089849`, not HEAD, because this summary was committed after it. Use the hash wherever the plan's Task 3 says HEAD. `reference-update.json` has no before-and-after counts, because no Linux set existed before. The comparison above stands in for it.

## Deviations from Plan

None. The plan's `ci.yml` line numbers were out of date, so the steps were located by name.

The tracer gate for Task 1 was its `<verify>`, run again after the GREEN commit and before the push. It passed.

The push also carried the commits already in this worktree's base (1f3a8e20 to a3e41df5), which change only `.planning`.

## Not proven

- **A full `pairs` run on either platform since the change.** The Browser matrix was skipped in the only run. That Windows still uses `tests/golden-browser` rests on the offline control and on reading every use of the resolved directory in `catalog.mjs`.

- **A passing `pairs` run against this set.** That is 10-13, on a separate run.
- **Push and pull-request behaviour after this change.** Neither event has run with it. The input is empty there, so by the expressions the Browser matrix runs and regeneration cannot. I checked that by reading them. 10-13 should confirm it.
- **`BROWSER_REFS_MISSING` in a real Ubuntu `pairs` run.** The offline control covers the function that `pairs` calls. Until the set is pushed, any normal Ubuntu run of this code, on push, pull request or dispatch, is expected to fail with this reason.

## Known Stubs

None.

## Self-Check: PASSED

Run again on 2026-12-22 after the approval, at 618f2ee6:

- Task 1 `<verify>` exits 0: `CATALOG_OK assertions=30`, then 2 and 3 from the two greps. `catalog --case reports` prints `CATALOG_OK assertions=7`.
- Task 2 `<verify>` exits 0: `65,65,true`. `git lfs ls-files` lists 260 files under tests/golden-browser-linux.
- The three policy files, tests/golden and tests/golden-browser are unchanged since f35fe550.
- ebf7c6c3, a21a6649 and e5089849 are ancestors of HEAD. `e5089849` touches only tests/golden-browser-linux, and the set has not changed since.
- STATE.md and ROADMAP.md are unchanged by this plan.

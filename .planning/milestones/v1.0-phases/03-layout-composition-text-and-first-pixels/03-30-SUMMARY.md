---
phase: 03-layout-composition-text-and-first-pixels
plan: 30
subsystem: infra
tags: [image-diff, xtask, skia-ganesh, gl, tolerance-policy, tool-06, app-03, g-03-4]

requires:
  - phase: 03-layout-composition-text-and-first-pixels
    provides: "cargo xtask image-diff with T/F policy (TOOL-06); hello --gl capture path (G-03-1 fix); diagnosis of G-03-4"
provides:
  - "--policy <file> option for image-diff pair mode (default and --all unchanged)"
  - "image-diff-policy-gl.toml: frozen GPU-vs-CPU tolerance (T=6, F=0.0007) with its measurement record"
  - "README GL vs headless section with measured GL-vs-golden figures and passing command"
affects: [03-verify, gsd-verify-work]

actuals:
  tokens: 2760
  tasks: 3
  commits: 2
  plan_head_before: 5618fc7586219a787e7d133de42f03b305c17bc7
  plan_head_after: 5dcf0ac194ea9d21b709c3823b239763f7c38f1d

tech-stack:
  added: []
  patterns:
    - "Separate frozen image-diff policy file for a non-CPU rasterizer, selected per comparison via --policy"

key-files:
  created:
    - image-diff-policy-gl.toml
  modified:
    - tools/xtask/src/image_diff.rs
    - crates/uno-host-win32/README.md

key-decisions:
  - "GL tolerance derived by the plan's fixed rule from the worst of the 100%/150% GPU measurements: T=4 worst 0.000712 x2 > 0.001, T=5 0.000541 x2 > 0.001, T=6 0.000342 x2 = 0.000683 -> T=6, F=0.0007"
  - "image-diff-policy.toml (CPU-vs-CPU T=4 F=0.0001) left byte-for-byte unchanged; --all stays on it"
  - "GPU-machine PASS re-run at 100% and 150% with the GL policy is pending UAT (human check in Task 3 verify)"

patterns-established:
  - "Per-backend tolerance file named with --policy; load_policy_file prefixes the path actually read"

requirements-completed: [APP-03, TOOL-06]

coverage:
  - id: D1
    description: "cargo xtask image-diff pair mode accepts --policy <file>; default image-diff-policy.toml and --all behaviour unchanged"
    requirement: TOOL-06
    verification:
      - kind: unit
        ref: "tools/xtask/src/image_diff.rs#image_diff_policy_flag_selects_the_file; cargo test -p xtask image_diff (12 passed)"
        status: pass
      - kind: integration
        ref: "cargo xtask image-diff target/golden-candidates/combined-basic-150.png tests/golden/combined-basic-150.png --policy image-diff-policy.toml (T=4 F=0.0001 RESULT=PASS) && cargo xtask image-diff --all (17 golden(s), 0 failed)"
        status: pass
    human_judgment: false
  - id: D2
    description: "image-diff-policy-gl.toml frozen with the GPU measurement record; parses and the headless candidate passes with it"
    requirement: TOOL-06
    verification:
      - kind: other
        ref: "grep -v '^#' image-diff-policy-gl.toml | grep -c 'channel_threshold\\|max_diff_fraction' == 2; git diff --quiet -- image-diff-policy.toml"
        status: pass
      - kind: integration
        ref: "cargo xtask image-diff target/golden-candidates/combined-basic-100.png tests/golden/combined-basic-100.png --policy image-diff-policy-gl.toml (T=6 F=0.0007 RESULT=PASS)"
        status: pass
    human_judgment: false
  - id: D3
    description: "README 'GL vs headless' records the measured GPU figures (100%: 50/70236 at T=4; 150%: 64/157932 at T=4) and the passing --policy image-diff-policy-gl.toml commands"
    requirement: APP-03
    verification:
      - kind: other
        ref: "grep -c 'image-diff-policy-gl' crates/uno-host-win32/README.md == 3; grep -c 'Not yet measured' crates/uno-host-win32/README.md == 0"
        status: pass
    human_judgment: false
  - id: D4
    description: "GPU-machine UAT test 4 re-run: hello --gl captures at 100% and 150% pass image-diff against the Uno combined-basic goldens with --policy image-diff-policy-gl.toml"
    requirement: APP-03
    verification: []
    human_judgment: true
    rationale: "Requires the physical GPU machine (Ganesh GL); this dev box exposes only GDI Generic OpenGL 1.1 and falls back to software"

duration: 11 min
completed: 2026-12-17
status: complete
---

# Phase 03 Plan 30: GL image-diff tolerance (G-03-4) Summary

**Added `--policy` to `image-diff`, froze a measured Ganesh-GL tolerance (T=6, F=0.0007) from GPU captures at 100% and 150%, and recorded the GL-vs-golden figures in the Win32 host README.**

## Performance

- **Duration:** 11 min
- **Started:** 2026-12-17T16:47:38Z
- **Completed:** 2026-12-17T16:59:27Z
- **Tasks:** 3 (Task 2 was a human-action checkpoint: GPU measurement supplied by the user)
- **Files modified:** 3 (1 created, 2 modified)

## Accomplishments
- `cargo xtask image-diff <cand> <ref> --policy <file>` selects a per-comparison policy file; no `--policy` and `--all` keep using `image-diff-policy.toml`, which is unchanged.
- `image-diff-policy-gl.toml` freezes T=6, F=0.0007 derived by the plan's fixed rule from the GPU measurements (worst T=4 fraction 0.000712 x 2 > 0.001; T=5 still > 0.001; T=6 gives 0.000342 x 2 = 0.000683 -> 0.0007), with the full measurement record in its header.
- README "GL vs headless" records the GPU figures (100%: 50/70,236 at T=4; 150%: 64/157,932 at T=4, reproducing G-03-4), the diff-PNG finding (edges/borders/text only), and the passing `--policy image-diff-policy-gl.toml` commands.

## Task Commits

Each task was committed atomically:

1. **Task 1: `--policy <file>` option for image-diff pair mode** - `4f23ca9` (feat)
2. **Task 2: Measure GL vs the Uno golden on the GPU machine** - human-action checkpoint, no commit (measurements supplied by user)
3. **Task 3: Freeze the GL tolerance and record the figures** - `5dcf0ac` (feat)

**Plan metadata:** committed separately as `docs(03-30): complete GL image-diff tolerance plan`.

## Files Created/Modified
- `tools/xtask/src/image_diff.rs` - `--policy` arm in pair mode, `load_policy_file` naming the file read, neutral `load_policy` error, usage/doc update, unit test `image_diff_policy_flag_selects_the_file`.
- `image-diff-policy-gl.toml` - frozen GPU tolerance (T=6, F=0.0007) with measurement and derivation record.
- `crates/uno-host-win32/README.md` - "GL vs headless" section replaced with measured figures and passing commands.

## Decisions Made
- Tolerance derivation followed the plan's fixed rule exactly; the CPU policy was not touched.
- `--all` deliberately stays on `image-diff-policy.toml` (goldens are CPU-raster candidates).

## Deviations from Plan

None - plan executed exactly as written.

Note: Task 1's verification commands need `UNO_SKIA_LIB` pointing at the cached `libSkiaSharp.dll` in this fresh worktree (no `.cache/nuget` here); no code change was needed.

## Issues Encountered
None.

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- **Pending UAT (human):** on the GPU machine re-run UAT test 4 at 100% and 150%: `cargo run -p hello -- --gl --frames 3 --committed-fonts --capture target/w32-gl-<pct>.png` then `cargo xtask image-diff target/w32-gl-<pct>.png tests/golden/combined-basic-<pct>.png --policy image-diff-policy-gl.toml`; both should print RESULT=PASS. The frozen values are derived from the user's measurements and the diff-PNG pattern confirmed the rasterizer-noise hypothesis; the PASS re-run itself has not yet been performed.
- CPU tolerance and CI `--all` gate are untouched.

---
*Phase: 03-layout-composition-text-and-first-pixels*
*Completed: 2026-12-17*

## Self-Check: PASSED

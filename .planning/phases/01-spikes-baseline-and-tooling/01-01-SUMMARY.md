---
phase: 01-spikes-baseline-and-tooling
plan: 01
subsystem: infra
tags: [rust, rustup, cargo, xtask, size-budget, github-actions, git-lfs, cbindgen]

requires: []
provides:
  - "X:\\src\\uno-rust repo (branch main, remote origin = github.com/kazo0/uno-rust, public)"
  - "Toolchains: stable 1.100.1 (pinned), nightly-2026-11-07 (1.101.0-nightly, rust-src, miri), wasm32-unknown-emscripten on both"
  - "LLVM 23.1.7 with user LIBCLANG_PATH, dotnet-trace 10.0.750501, cbindgen 0.29.4"
  - "cargo xtask size (exit 0/1/2/3) against size-budget.toml; apps/hello with size-canary feature"
  - "CI ci.yml: windows-latest + ubuntu-latest size gate, inverted canary step, cargo-bloat artifact"
affects: [01-02, 01-03, 01-04, 01-05, 01-06, 01-07, 01-08, 01-09, 01-10, 01-11]

actuals:
  tokens: 3700
  tasks: 3
  commits: 3
plan_head_before: "none (empty repo X:\\src\\uno-rust; root commit 8412885)"
plan_head_after: 529555792c107b265115fac62d64b6ad2374e89b

tech-stack:
  added: [rustup 1.29.3, rust 1.100.1, nightly-2026-11-07, LLVM 23.1.7, dotnet-trace 10.0.750501, cbindgen 0.29.4, cargo-bloat 0.12.1 (CI only)]
  patterns:
    - "Root workspace = tools/xtask + apps/hello only; spikes/crates excluded with own [workspace] + Cargo.lock"
    - "dist profile (opt-level z, fat LTO, cgu 1, strip, abort) is the size-measured profile"
    - "xtask is std-only, hand-parsed budget file; missing budget entry exits 2, never passes"
    - "Third-party actions pinned to 40-hex SHAs with tag comment; workflow permissions contents: read"

key-files:
  created:
    - X:/src/uno-rust/Cargo.toml
    - X:/src/uno-rust/rust-toolchain.toml
    - X:/src/uno-rust/.cargo/config.toml
    - X:/src/uno-rust/.gitignore
    - X:/src/uno-rust/.gitattributes
    - X:/src/uno-rust/global.json
    - X:/src/uno-rust/README.md
    - X:/src/uno-rust/TOOLCHAIN.md
    - X:/src/uno-rust/size-budget.toml
    - X:/src/uno-rust/apps/hello/src/main.rs
    - X:/src/uno-rust/tools/xtask/src/main.rs
    - X:/src/uno-rust/.github/workflows/ci.yml
  modified: []

key-decisions:
  - "Nightly pin is nightly-2026-11-07 (rustc 1.101.0-nightly c980177d8): last 1.101 nightly; 2026-11-08 already reports 1.102"
  - "Size budgets: windows max 174080 (measured 108544, same locally and on windows-latest); linux max 347448 (ubuntu CI measured 281912)"
  - "CI actions pinned to checkout v7.0.1 / upload-artifact v7.0.2 SHAs rather than v4 (v4 runs on deprecated Node 20)"
  - "Local machine lacks MSVC desktop CRT libs (only onecore); builds use a per-shell LIB=...\\lib\\onecore\\x64 workaround until the VS x64 build-tools component is added"

patterns-established:
  - "Budget changes carry the measured value and CI run id in the commit body"

requirements-completed: [TOOL-05]

coverage:
  - id: D1
    description: "cargo xtask size passes on apps/hello and fails (exit 1, OVER BUDGET by N) with size-canary; exits 2 on a target with no budget entry"
    requirement: TOOL-05
    verification:
      - kind: integration
        ref: "cargo xtask size; cargo xtask size --features size-canary (exit 1); cargo xtask size --target x86_64-unknown-freebsd (exit 2)"
        status: pass
      - kind: unit
        ref: "tools/xtask/src/main.rs#tests::reads_only_the_named_table"
        status: pass
    human_judgment: false
  - id: D2
    description: "CI size gate green on windows-latest and ubuntu-latest, canary proven red on both, bloat.txt artifact uploaded"
    requirement: TOOL-05
    verification:
      - kind: other
        ref: "gh run view 49466760460 (conclusion success; artifact bloat)"
        status: pass
    human_judgment: false

duration: 13min
completed: 2026-12-15
status: complete
---

# Phase 1 Plan 01: Bootstrap uno-rust Summary

**`X:\src\uno-rust` exists with pinned Rust 1.100.1 and nightly-2026-11-07. A std-only `cargo xtask size` gates `apps/hello` against `size-budget.toml`, and CI on github.com/kazo0/uno-rust passes on windows-latest and ubuntu-latest, with the 256 KiB canary rejected on both.**

## Performance

- **Duration:** 13 min
- **Started:** 2026-12-15T04:43:39Z
- **Completed:** 2026-12-15T04:56:17Z
- **Tasks:** 3 (Task 1 answered by the owner up front; Tasks 2 and 3 executed)
- **Files created:** 14 in the code repo

## Accomplishments

- Installed: rustup 1.29.3, stable 1.100.1 (minimal, clippy, rustfmt), nightly-2026-11-07 (rust-src, miri), `wasm32-unknown-emscripten` on both toolchains, LLVM 23.1.7 with user `LIBCLANG_PATH`, dotnet-trace 10.0.750501, cbindgen 0.29.4.
- Workspace and `cargo xtask size`: exit 0 within budget, 1 over budget, 2 when the target has no budget entry, 3 on error. The canary adds 268,800 bytes on Windows and 264,984 on Linux.
- CI run [49466760460](https://github.com/kazo0/uno-rust/actions/runs/49466760460) is green on both OSes. The canary failed with `OVER BUDGET by 203264` (Windows) and `199448` (Linux), and the `bloat` artifact uploaded (std is 206.6 KiB of .text).

## Task Commits (code repo X:\src\uno-rust)

1. **Task 1: owner approvals**: no commit. Answered in the dispatch and recorded verbatim in TOOLCHAIN.md "Approvals".
2. **Task 2: toolchain, workspace, xtask size, budget**: `8412885` (chore)
3. **Task 3: skeleton, LFS, global.json, CI, remote**: `f0b0f82` (ci), then `5295557` (ci: Linux budget from the first ubuntu CI run)

## Decisions Made

See key-decisions in the frontmatter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] MSVC desktop CRT libraries missing on this machine**
- **Found during:** Task 2 (first `cargo test`)
- **Issue:** VS 18 toolset 14.51.36231 has only `lib\onecore\x64`. Every link fails with `LNK1104: cannot open file 'msvcrt.lib'`; the background cbindgen install failed the same way.
- **Fix:** Set `LIB` per shell to the onecore x64 dir (no system change, nothing in the repo depends on it). The CI windows-latest build gives a byte-identical hello (108544), so the budget is unaffected. Documented in TOOLCHAIN.md "Known local gap".
- **Follow-up for the owner:** add the VS component `Microsoft.VisualStudio.Component.VC.Tools.x86.x64`. This is outside the approved install list, so I did not install it. Until it is installed, every later plan's cargo commands need the `LIB` export.

**2. [Rule 1 - Bug] Canary static hit `long_running_const_eval`**
- **Found during:** Task 2. **Fix:** `#[allow(long_running_const_eval)]` on the bounded 256 Ki-iteration fill. **Commit:** `8412885`

**3. [Rule 2 - Correctness] Actions pinned to v7 SHAs, not v4**
- The plan said to resolve the `v4` tags. The current majors are checkout v7.0.1 and upload-artifact v7.0.2, and v4 runs on Node 20, which GitHub has deprecated. Both are still pinned to 40-hex commit SHAs (T-01-01 is met). **Commit:** `f0b0f82`

**4. [Rule 1 - Bug] cargo-bloat needs symbols but the dist profile strips them**
- The bloat step runs with `CARGO_PROFILE_DIST_STRIP=false` for the report only. **Commit:** `f0b0f82`

**5. Toolchain install step:** CI uses `rustup toolchain install && rustup show`, because rustup 1.28+ no longer auto-installs on `rustup show`.

**6. Linux budget follow-up:** the first CI run failed as designed. The 1 MiB placeholder let the 546,896-byte canary pass. The Linux entry was set to 281912 + 65536 = 347448, with the run id in the commit body. **Commit:** `5295557`

---

**Total deviations:** 6, all auto-fixed. **Impact:** no scope change. The missing MSVC libs are a machine-level gap the owner should close.

## Issues Encountered

- An unpinned `nightly` (1.102.0-nightly 2026-12-14) is also installed. It came from the first step of resolving the date, and nothing uses it.

## User Setup Required

- Optional but recommended: add the VS 18 "MSVC v14.51 x64/x86 build tools" component so plain `cargo build` links without the `LIB` export.

## Next Phase Readiness

- All Phase 1 plans can build in `X:\src\uno-rust`. Plans 01-04 and 01-11 have standing push approval for CI on main.
- Blocker for any executor on this machine: export the onecore `LIB` (see TOOLCHAIN.md) before cargo commands.

## Self-Check: PASSED

- Files exist: Cargo.toml, rust-toolchain.toml, tools/xtask/src/main.rs, size-budget.toml, .github/workflows/ci.yml, TOOLCHAIN.md (all in X:/src/uno-rust)
- Commits in X:/src/uno-rust main: 8412885, f0b0f82, 5295557, all pushed to origin/main
- Latest ci.yml run on main: 49466760460, conclusion success, both matrix jobs success, bloat artifact present

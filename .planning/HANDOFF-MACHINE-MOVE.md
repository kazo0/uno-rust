# Machine move handoff — 2026-12-15

Written before moving development off this laptop (Windows 11, `X:\` drive). Everything
below is what to copy, what to recreate, and how to resume Phase 1.

## Repositories and where they live

| What | Path | Remote | How it moves |
|------|------|--------|--------------|
| Code + planning repo (GSD project) | `X:\src\uno-rust` — code, `.planning/`, `.claude/CLAUDE.md`, `HANDOFF.md` | `https://github.com/kazo0/uno-rust` (public) | Clone on the new machine; `git lfs install && git lfs pull`. Nothing else to copy. |
| Former planning-only repo | `X:\src\uno-rust-port-handoff` (local git only) | **none** | Superseded: its `.planning/`, `.claude/CLAUDE.md` and `HANDOFF.md` were copied into `X:\src\uno-rust` and pushed on 2026-12-15. `conversation-extract.md` was not carried over. |
| 01-11 worktree | `X:\src\uno-rust-wt\01-11` (branch `phase1/01-11`) | merged into `main` and pushed | Removed on the old machine (`git worktree remove`); nothing unique in it. |
| Uno source pin (input to `tools/oracles/uno-capture`) | `X:\src\uno` @ `2644c82a6f5ab02a9693c756fb7183c38c9b3217` | `https://github.com/unoplatform/uno` | Re-clone at the pin on the new machine (see setup). |

Git LFS tracks `baseline/traces/*`, `tests/golden/*.png`. Verify with `git lfs ls-files` and
`git lfs fsck` after cloning.

### Not in git — recreate on the new machine, do not try to copy

- `X:\src\uno-rust\baseline\.work\` (gitignored): the cloned `uno.chefs` / `uno.gallery`
  sources and the `out/` publishes. Large; `baseline/run.ps1` recreates it.
- `X:\src\uno-rust\.cache\` (gitignored): `libSkiaSharp.dll` downloaded by
  `spikes/s01-skia-capi/run.ps1` (NuGet, verified).
- `target/` build directories and the `~/.nuget/packages` cache (restored on demand).
- `X:\src\uno.chefs`, `X:\src\uno.gallery`: never measured (Pitfall G), not needed.

## State at move time

- **Code repo `main` = `c222773`** (merge of `phase1/01-11` on top of `c88211c` = 01-10), pushed to origin.
  - `7bbcb18` feat(xtask): image-diff harness and Uno headless reference capture
  - `4c438bd` ci: image-diff gate with frozen tolerance policy
  - `1dab298` docs: Phase 1 spike report and gate ADRs
  - CI run for `c222773`: run id **49619220544** (`gh run view 49619220544`).
    Status at handoff time is recorded at the bottom of this file.
- **Phase 1 plan status:** 01-01 … 01-10 complete; **01-11 executed, merged, pushed; CI check
  + SUMMARY/ROADMAP/STATE commits + phase verification/completion still to finish** (see checklist).
- **Re-measure of Chefs at uno.chefs PR #1781 head `ff4a2a0f`** (`Uno.Sdk 7.0.22`):
  see "Re-measure" below — status at handoff time is recorded at the bottom of this file.
- Planning artifacts (`.planning/`, `.claude/CLAUDE.md`, `HANDOFF.md`) live in this repo as of 2026-12-15 and are pushed with `main`.

## New machine setup checklist

From `X:\src\uno-rust\TOOLCHAIN.md` and the CI workflows:

1. Tools: git + git-lfs, PowerShell 7, .NET SDK **11.0.101** (pinned by `global.json`), rustup
   with stable **1.100.1** (pinned by `rust-toolchain.toml`, target `wasm32-unknown-emscripten`)
   and nightly **2026-11-07** (`rust-src`, `miri`), LLVM/libclang (user env `LIBCLANG_PATH`),
   Visual Studio MSVC v14.51 x64/x86 build tools **with desktop CRT libs** (`lib\x64\msvcrt.lib`;
   see TOOLCHAIN.md "Local gap resolved"), `dotnet-trace` 10.0.750501 (global tool), `cbindgen`
   0.29.4, `gh` CLI authenticated with `repo` and `workflow` scopes (the `workflow` scope is
   required to push `.github/workflows/ci.yml`).
2. `git clone https://github.com/kazo0/uno-rust.git X:\src\uno-rust`, then
   `git lfs install && git lfs pull`. That single clone includes the code and `.planning/`.
3. `git clone https://github.com/unoplatform/uno.git X:\src\uno`, checkout
   `2644c82a6f5ab02a9693c756fb7183c38c9b3217`. Build the Uno projects the capture tool uses
   (see `tools/oracles/uno-capture/UnoCapture.csproj` and 01-11-SUMMARY deviations: the csproj
   builds against local Uno sources and a post-build step swaps in the runtime assemblies).
4. `gsd_run` lives at `C:\Users\<user>\.claude-personal\gsd-core\bin\gsd_run` — add that
   directory to `PATH` in the shell used for GSD commands.
5. Sanity check: `cargo test --workspace`, then `cargo xtask image-diff --all` (first run
   fetches `libSkiaSharp` through `spikes/s01-skia-capi/run.ps1`).

## Continuation checklist on the new machine

1. **Confirm CI is green** for `c222773`:
   `gh run list --workflow ci.yml --branch main --limit 1 --json conclusion --jq '.[0].conclusion'`
   → `success`. The ubuntu `image-diff` job is informational (`continue-on-error: true`).
   If the windows `image-diff` job failed, download the `image-diff-windows-latest` artifact;
   a small residual from the runner CPU is a re-baseline (`cargo xtask image-diff --all --measure`,
   record result + reason in `image-diff-policy.toml`), a setup failure (rustup, nuget verify,
   LFS) is a CI fix.
2. **Finish Phase 1** through GSD: `/gsd-progress --next` (or the verify-phase flow in
   `/gsd-execute-phase 1`). Phase 1 has human-verification items: open a chefs/gallery
   `.speedscope.json` in speedscope.app, launch a published exe, accept the pinned SHAs (D-09).
4. **Re-measure Chefs** if it did not finish here (see below), then re-derive the size-budget
   numbers from the new rows if they move.
5. **Phase 2** planning: `/gsd-plan-phase 2`.

## Re-measure: Chefs at uno.chefs PR #1781 head `ff4a2a0f` (Uno.Sdk 7.0.22)

Goal: re-measure `chefs` `default` and `aggressive` at `ff4a2a0faa90f2b9243dde331e71ce32e6246833`
(5 warm traced runs each), replace the Chefs rows in `baseline/results.json` and
`baseline/BASELINE.md` (and the 01-10 summary table / provenance SHA), replacing the old
`d3591606` (Uno.Sdk 6.6.42) rows and their 20 trace files.

How (the script is incremental — it **keeps existing runs** for a cell and only appends):

```powershell
# 1. Reset the two Chefs cells and their traces (old SHA):
#    remove keys chefs-default and chefs-aggressive from baseline/results.json
#    git rm baseline/traces/chefs-* (or delete after the reset)
# 2. Publish + trace, one config at a time:
pwsh -File baseline/run.ps1 -App chefs -Config default    -Sha ff4a2a0faa90f2b9243dde331e71ce32e6246833 -Runs 5
pwsh -File baseline/run.ps1 -App chefs -Config aggressive -Sha ff4a2a0faa90f2b9243dde331e71ce32e6246833 -Runs 5
# 3. Update BASELINE.md rows/provenance, commit in the code repo, push.
```

Tip: if timing runs must wait for an idle machine, run the first pass with `-Runs 0`
(publishes and caches `baseline/.work/out/chefs-<config>` and `-traced`, writes an empty cell),
then run the same command with `-Runs 5` on an idle machine — it skips the cached publishes
and only traces.

**Finding from this attempt (2026-12-15):** the trimmed publish of Chefs on **Uno.Sdk 7.0.22**
(stable 7.0) hit the same pathological ILLink 10.0.16 behaviour as Gallery on 7.0.0-dev.87 —
still in "Optimizing assemblies for size" after ~1 h, working set ~8 GB and growing. So the
cause is **Uno 7 + ILLink 10.0.16**, not the prerelease SDK specifically (the earlier
hypothesis in 01-10's Open Question 1). Record this in ADR 0001 / the size-budget note.
Both configs need that ILLink pass, and each has a size build and a traced build, so budget
hours per config (or investigate the ILLink cause first).

## Status at handoff time (fill in right before leaving)

- [x] CI run 49619220544 for `c222773`: **success** (`size` windows/ubuntu success, `image-diff`
      windows success, `image-diff` ubuntu failure — informational, `continue-on-error: true`,
      expected until cross-OS raster noise is measured). 01-11 SUMMARY + ROADMAP committed (`064ae2c`).
- [x] Re-measure: **not completed, stopped on the old machine.** Chefs `default` at `ff4a2a0f` (Uno.Sdk 7.0.22) was killed in ILLink after ~1 h 25 min (started 12:52, stopped ~14:20 EST), working set ~9.5 GB and still growing; `aggressive` not attempted. `baseline/results.json` and the 20 `baseline/traces/chefs-*` files were restored to the committed `d3591606` (Uno.Sdk 6.6.42) baseline, so `main` still holds the old Chefs rows. Redo per the "Re-measure" section above. Also recorded in SPIKE-REPORT.md and ADR 0001.
- [x] Old machine processes stopped (ILLink, `run.ps1`, dotnet publish, MSBuild nodes)
- [x] Code repo `main` clean (`git status`), pushed
- [x] Planning artifacts merged into `X:\src\uno-rust` and pushed (no separate folder to copy)

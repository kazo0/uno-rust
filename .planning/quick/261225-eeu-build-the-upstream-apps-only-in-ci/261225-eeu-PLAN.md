---
phase: quick-261225-eeu
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - tools/wasm/publish-baseline.ps1
  - tools/wasm/scenarios/measure.mjs
  - TOOLCHAIN.md
autonomous: true
requirements: [APP-06]

estimate:
  tokens: 25000
  raw_tokens: 25000
  tasks: 2
  confidence: low

must_haves:
  truths:
    - "Outside GitHub Actions, publish-baseline.ps1 prints a CI_ONLY reason and exits 1 before it creates a folder or starts a process"
    - "Outside GitHub Actions, measure --case upstream fails with the CI_ONLY reason and deletes no earlier publish or raw sample"
    - "An offline control fails when the check is removed from the script"
    - "In GitHub Actions the script and the upstream case do what they did before; ci.yml is unchanged"
    - "TOOLCHAIN.md records the approved wasm-tools-net10 workload with its date, reason and CI-only use"
  artifacts:
    - path: "tools/wasm/publish-baseline.ps1"
      provides: "the CI_ONLY check and the reason for it in the header"
    - path: "tools/wasm/scenarios/measure.mjs"
      provides: "the early refusal in caseUpstream and the control provenance.publisher_outside_ci_refused"
    - path: "TOOLCHAIN.md"
      provides: "the approval record for wasm-tools-net10 at set 11.0.100"
  key_links:
    - from: "tools/wasm/scenarios/measure.mjs"
      to: "tools/wasm/publish-baseline.ps1"
      via: "caseProvenance runs the script with GITHUB_ACTIONS empty and expects CI_ONLY"
---

<objective>
Make `publish-baseline.ps1` refuse to build Chefs and Gallery outside CI, and record the approved CI workload.

Purpose: the script runs `dotnet publish` on third-party code with the caller's whole environment. On a developer machine, that code can read the secrets there (T-10-16). The CI job has no secrets, and gives its read-only token only to a later step.
Output: one check in the script, one early refusal in `measure --case upstream`, one offline control and one TOOLCHAIN.md entry.

Out of scope: filtering the environment, an override switch, and any change to measurements, publish arguments, pins, limits, goldens, policies, budgets or `ci.yml`.

Also out of scope: `baseline/run.ps1`. That Phase 1 Windows desktop tool also clones these two apps and publishes them with the caller's environment, and no CI job runs it. The owner's decision does not name it, so do not edit it. Repeat this in the SUMMARY as an open point for the owner.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@tools/wasm/publish-baseline.ps1

## Owner decisions, 2026-12-25

- D-01: the script refuses to build these apps outside CI. No environment filtering and no override switch.
- D-02: the `wasm-tools-net10` workload at set `11.0.100`, added to the `wasm-upstream` job in 57abcc81, is approved for CI only. Record it in TOOLCHAIN.md.

## Facts from the code

- The check tests `GITHUB_ACTIONS`, not `CI`, because developer tools often set `CI`.
- `ci.yml` runs the script twice, both times inside GitHub Actions: through `measure --case upstream`, and directly in the IL-strip probe step.
- `caseUpstream` clears the raw samples and deletes `target/wasm/upstream` before it starts the script. CI needs that order, so the script's own check comes too late to protect those files.
- `UNO_UPSTREAM_REUSE_PUBLISH=1` measures an existing publish. It neither starts the script nor deletes the publish folder, so it stays allowed locally. It is not an override: it builds nothing.
- With the check absent and `GIT_ALLOW_PROTOCOL=file`, the script still exits 1, with `GIT_FAILED`. The exit code alone therefore proves nothing about the check.
- CI does not run the `provenance` case. The new control runs only when someone runs it locally.

Baseline on 4cabcdc6, on this machine:

| Command | Result |
|---|---|
| `measure --case provenance` | OK, 12 assertions |
| `measure --case samples` | OK, 13 assertions |
| `measure --case completeness` | OK, 14 assertions |
| `measure --case upstream`, no `GITHUB_ACTIONS`, git limited to `file` | exit 1 with `RECORD_OVERRIDES null`; both seeded files deleted |

## Safety rules for this machine

- Never print the environment (`env`, `set`, `Get-ChildItem env:`). It holds secrets.
- Never run a real clone or publish. Set `GIT_ALLOW_PROTOCOL=file` on every local command that could reach the script.
- Do not run the script directly, and do not run `--case upstream` with `GITHUB_ACTIONS=true`. The provenance controls set that value themselves, together with `GIT_ALLOW_PROTOCOL=file`.

Run commands from the checkout root in Git Bash. `target/` is ignored by git, so put logs there.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: Refuse outside CI, in the script and in the upstream case</name>
  <files>tools/wasm/publish-baseline.ps1, tools/wasm/scenarios/measure.mjs</files>
  <read_first>publish-baseline.ps1 lines 1-53 and 219-223; measure.mjs lines 20-26 (case list), 689-704 (publisher controls) and 858-872 (`caseUpstream`)</read_first>
  <behavior>
    - The script with GITHUB_ACTIONS empty: exit 1, stdout contains CI_ONLY, OutRoot does not exist
    - The two existing publisher controls with GITHUB_ACTIONS set to true: same results as before
    - `measure --case upstream` without GITHUB_ACTIONS: MEASURE_FAILED CI_ONLY, and earlier files survive
  </behavior>
  <action>
Start with the control, per D-01. In `caseProvenance`, after the final `rmSync(outRoot, ...)`, run the script once more with the same arguments as the two controls above it and the env values `GIT_ALLOW_PROTOCOL: 'file'` and `GITHUB_ACTIONS: ''`. Add one check, `provenance.publisher_outside_ci_refused`: status 1, stdout includes `CI_ONLY`, and `outRoot` does not exist. Put the exit code and the last stdout line in the detail. Add `GITHUB_ACTIONS: 'true'` to the env of the two existing controls. Before you touch the script, run the provenance case with `GIT_ALLOW_PROTOCOL=file`: the two existing controls must pass and the new one must fail. This is the undo proof, because the script has no check yet. Keep the three result lines for the SUMMARY.

In publish-baseline.ps1, directly after the `Set-StrictMode` line, add the check: when `$env:GITHUB_ACTIONS` is not `true`, write one line with `Write-Host` that starts with `CI_ONLY:` and says why, then `exit 1`. Use `Write-Host` and `exit`, as the end of the script does, so the reason reaches stdout as plain text. Add no parameter and no switch.

In the script header, state that it runs only in GitHub Actions, because the apps' MSBuild targets and NuGet packages run with the caller's whole environment, and a developer machine holds secrets. Change the `.EXAMPLE` so it says the command runs only in CI.

In `caseUpstream`, make the first statement throw an error that starts with `CI_ONLY:` and names the script, when `GITHUB_ACTIONS` is not `true` and `UNO_UPSTREAM_REUSE_PUBLISH` is not `1`. It must come before `clearRaw`. Keep it to one or two lines. In the case list at the top of the file, say that `upstream` runs only in CI.

Leave the `commands` array in `upstreamRun` and the text written to `publish.log` alone. They are recorded data, not help text.

Commit both files as `fix(quick-261225-eeu): ...`, ending with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
  </action>
  <verify>
    <automated>pids=; rc=0; for c in provenance samples completeness; do GIT_ALLOW_PROTOCOL=file node tools/wasm/test.mjs measure --case $c --timeout-ms 60000 > target/eeu-$c.log 2>&1 & pids="$pids $!"; done; for p in $pids; do wait $p || rc=1; done; grep -hE '^(FAIL|MEASURE_)|publisher_' target/eeu-provenance.log target/eeu-samples.log target/eeu-completeness.log; test $rc -eq 0</automated>
    <automated>U=target/wasm/upstream; R=target/wasm/evidence/measure/raw; mkdir -p $U $R; touch $U/eeu-keep $R/upstream-eeu-keep.json; env -u GITHUB_ACTIONS -u UNO_UPSTREAM_REUSE_PUBLISH GIT_ALLOW_PROTOCOL=file node tools/wasm/test.mjs measure --case upstream --timeout-ms 60000 > target/eeu-upstream.log 2>&1; code=$?; cat target/eeu-upstream.log; test $code -eq 1 && grep -q '^MEASURE_FAILED CI_ONLY' target/eeu-upstream.log && test -f $U/eeu-keep && test -f $R/upstream-eeu-keep.json; ok=$?; rm -f $U/eeu-keep $R/upstream-eeu-keep.json; test $ok -eq 0</automated>
  </verify>
  <done>The three offline cases exit 0, with 13 assertions in provenance. The local upstream case exits 1 with `MEASURE_FAILED CI_ONLY` and both seeded files survive (at the baseline it deleted them). The new control failed before the check was added.</done>
</task>

<task type="auto">
  <name>Task 2: Record the approved workload in TOOLCHAIN.md</name>
  <files>TOOLCHAIN.md</files>
  <read_first>TOOLCHAIN.md, the "Recorded for Phase 10 plan 10-01" and "10-05" entries; .github/workflows/ci.yml lines 624-631</read_first>
  <action>
Per D-02, append one entry after the 10-05 entry, in the same style: a "Recorded for Phase 10 plan 10-13" line with "owner-approved 2026-12-25" and "CI-only, `wasm-upstream` job", then one bullet. The bullet names the .NET workload `wasm-tools-net10` at workload set `11.0.100`, installed beside `wasm-tools`. The reason: Chefs and Gallery target `net10.0-browserwasm`, which the .NET 11 SDK builds only with this workload; without it restore stops with `NETSDK1147`. Name commit `57abcc81`.

Do not write "never installed locally", as the 10-05 entry does. According to the message of 57abcc81, the machine behind the 10-06 numbers has both workloads. Say instead that no local build of this repository needs it.

Leave the other entries alone. Commit as `docs(quick-261225-eeu): ...` with the same `Co-Authored-By` line.
  </action>
  <verify>
    <automated>grep -q 'plan 10-13.*2026-12-25' TOOLCHAIN.md && grep -q 'wasm-tools-net10.*11\.0\.100' TOOLCHAIN.md && grep -q 'NETSDK1147' TOOLCHAIN.md</automated>
  </verify>
  <done>TOOLCHAIN.md has the entry with the date, workload, set, reason and CI-only use. No existing line changed.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| public Chefs and Gallery repositories to the machine that builds them | their MSBuild targets and NuGet packages run as code with the environment of the caller |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-eeu-01 | I | `publish-baseline.ps1` on a developer machine (closes T-10-16 for this script) | high | mitigate | The script exits with `CI_ONLY` before any folder, clone or process; `provenance.publisher_outside_ci_refused` fails if the check is removed |
| T-eeu-02 | T | earlier publish and raw samples on a local `--case upstream` | low | mitigate | `caseUpstream` refuses before its first delete; Task 1 checks it with seeded files |
| T-eeu-03 | S | `GITHUB_ACTIONS=true` set by hand on a developer machine | low | accept | The check stops accidents, not intent; someone who sets the value could also edit the script |
| T-eeu-04 | D | the new control does not run in CI, so a later edit could remove the check unnoticed | low | accept | `ci.yml` is out of scope; the control is in the default local `measure` cases |
| T-eeu-SC | T | package installs | low | accept | This plan installs nothing; the workload it records is already in CI, pinned to a set and approved by the owner |
</threat_model>

<verification>
After both commits:

1. `git diff --stat $(git merge-base HEAD main) -- tools TOOLCHAIN.md .github baseline` lists only `publish-baseline.ps1`, `measure.mjs` and `TOOLCHAIN.md`.
2. `git diff $(git merge-base HEAD main) -- tools TOOLCHAIN.md` has no changed pin, publish argument, limit or recorded command.
3. `git status --short -- tools TOOLCHAIN.md .github baseline` prints nothing.

No cargo command is needed: no Rust file changes. The first CI run after the merge shows that `wasm-upstream` still publishes. That cannot be checked locally, so say so in the SUMMARY.
</verification>

<success_criteria>
- Outside GitHub Actions, neither the script nor `measure --case upstream` builds, fetches or deletes anything, and both give the `CI_ONLY` reason.
- The new control is proven to fail without the check.
- The workload approval is recorded, and only the three listed files changed.
</success_criteria>

<output>
Create `.planning/quick/261225-eeu-build-the-upstream-apps-only-in-ci/261225-eeu-SUMMARY.md` when done, with the undo proof lines and the open point about `baseline/run.ps1`.

With `status: complete` in its frontmatter, the plan gate needs the exact heading `## Self-Check: PASSED`. Do not commit planning documents.
</output>

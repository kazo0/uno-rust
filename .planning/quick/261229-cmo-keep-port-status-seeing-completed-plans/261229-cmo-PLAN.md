---
phase: quick-261229-cmo
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - tools/xtask/src/port_status.rs
  - tools/xtask/src/plan_gate.rs
  - CONTRIBUTING.md
autonomous: true
requirements: [TOOL-02]

estimate:
  tokens: 20000
  raw_tokens: 20000
  tasks: 2
  confidence: low

must_haves:
  truths:
    - "`port-status --check` reports an `awaiting:<plan>` row when the SUMMARY of that plan is under `.planning/milestones/<version>-phases/`, as it does for `.planning/phases/`"
    - "A missing `.planning/phases` or `.planning/milestones` folder yields no ids and no error"
    - "A PR that only moves SUMMARY.md files, byte for byte, gets no finding from the plan gate for them"
    - "A SUMMARY.md that is added, copied, edited, or moved and edited is still judged"
    - "A plan of a closed milestone does not resolve as the plan of a new code change"
  artifacts:
    - path: "tools/xtask/src/port_status.rs"
      provides: "completed plan ids from the active and the archived phase folders"
      contains: "awaiting_a_plan_of_a_closed_milestone_is_a_violation"
    - path: "tools/xtask/src/plan_gate.rs"
      provides: "the plan gate without findings for moved, unchanged summaries"
      contains: "moved_summary_is_judged_only_when_edited"
    - path: "CONTRIBUTING.md"
      provides: "the rule for contributors"
  key_links:
    - from: "tools/xtask/src/port_status.rs"
      to: ".planning/milestones"
      via: "completed_plan_ids reads each folder whose name ends in -phases"
      pattern: "planning/milestones"
    - from: "tools/xtask/src/plan_gate.rs"
      to: ".planning/milestones"
      via: "collect leaves out the exact renames that git reports"
      pattern: "find-renames=100%"
---

<objective>
The two tracking checks keep working when a milestone is closed and its phase folders move to `.planning/milestones/v1.0-phases/`.

Purpose: after the move, `port-status --check` would silently stop reporting `awaiting:<plan>` rows that name a completed plan. No such row exists today, so this is preventive. The plan gate has the opposite fault: it would fail the PR that closes v1.0.
Output: one changed function and one more git call in xtask, a test for each, one sentence in CONTRIBUTING.md.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@tools/xtask/src/plan_gate.rs

Line numbers are those at 7945ad94.

## Decisions on the plan gate

| Question | Decision |
|---|---|
| `is_plan_file` (plan_gate.rs 299-308) resolves ids only under `phases/` and `quick/` | **Leave it.** New code must not cite a plan of a closed milestone. The closing PR itself is not affected: `.planning/**` is exempt, so the move needs no plan, and its code commits cite 261229-cmo, which stays in `.planning/quick/` |
| A PR that moves SUMMARY.md files to the archive | **Must be handled.** The diff runs with `--no-renames`, so each moved file is an added file and is judged again. Measured at 7945ad94 with a simulated archive commit: 293 summaries moved, exit code 1, 3 findings: 01-04, 05-27 and 10-08. They are complete but have no `Self-Check: PASSED` heading, because they are older than the rule |
| How | One more `git diff` that lists exact renames. With the same simulated commit it finds all 293. The present diff keeps `--no-renames`: its comment (line 138) says why |

Not chosen: editing the three old summaries (it rewrites history to please a tool), and an exemption for the archive folder (a new or edited summary there would not be judged).

**Limit for the person who closes the milestone:** do not use the option `--archive-quick` in the PR that carries this change. It moves `.planning/quick/` too, and then the id 261229-cmo of its code commits no longer resolves. It is off by default. The move must also be committed without edits to the summaries.

The workflow plan-gate.yml builds the gate from the merge of the PR, so the fix works in the same PR as the move.

## Rules for this work

- `export PATH="$HOME/.cargo/bin:$PATH"`. Failing test first, then the code.
- No new dependency; no toml file and no `Cargo.lock` changes. No new helper type or function outside the tests.
- NEVER run `cargo fmt`: the repo is not in rustfmt's layout. Match the lines around you.
- NEVER run `cargo xtask port-status` without `--test-log`: it starts the full suite.
- No `git stash`, no push. Never print environment variables wholesale. Do not move any `.planning` folder; do not touch `.planning/ui-reviews/`, STATE.md, ROADMAP or REQUIREMENTS.
- Conventional Commits with the scope `261229-cmo`, each ending with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`. Commit this PLAN.md too: the gate resolves the id in the head tree.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: Read completed plans from the archived phase folders too</name>
  <files>tools/xtask/src/port_status.rs</files>
  <read_first>
    - port_status.rs 684-725 (`completed_plan_ids`), 955-965 (its only use), 1140-1175 (`fixture`, `inventory`), 1847-1883 (the test to put the new one next to)
  </read_first>
  <behavior>
    - `awaiting_a_plan_of_a_closed_milestone_is_a_violation`: the fixture of `awaiting_a_completed_plan_is_a_violation`, but the SUMMARY is `.planning/milestones/v1.0-phases/02-x/02-13-SUMMARY.md` and there is no `.planning/phases` folder. Exactly one violation, and it contains 02-13. Before the change it fails with no violation.
    - The present test stays as it is and passes. It has no milestones folder, so the two tests together cover a missing folder on each side.
  </behavior>
  <action>
    Write the test and see it fail. Share the fixture between the two tests through one small test function that takes the fixture name and the path of the SUMMARY, so the file list is not written twice.

    In `completed_plan_ids` build a list of parent folders: `.planning/phases`, and each entry of `.planning/milestones` whose name ends in `-phases`. Put one loop over that list around the present body. A parent that cannot be read is skipped with `continue`; the early return goes away. Compare the name as a string: `Path::ends_with` compares whole components and would never match.

    Update the doc comment: both places, and that a missing folder adds nothing. Commit.
  </action>
  <verify>
    <automated>cargo test -p xtask awaiting_a</automated>
  </verify>
  <done>
    The new test failed before the change and passes after it; the present test is unchanged in what it asserts. Committed.
  </done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: The plan gate does not judge a summary that only moved</name>
  <files>tools/xtask/src/plan_gate.rs, CONTRIBUTING.md</files>
  <read_first>
    - plan_gate.rs 1-17, 94-162 (`git`, `nul_list`, `collect`), 242-250, 438-449 (`one_finding`)
    - port_status.rs 1140-1153 and 1192-1215, for how the tests make a folder and a git repo
    - CONTRIBUTING.md 198-199
  </read_first>
  <behavior>
    `moved_summary_is_judged_only_when_edited` runs `collect` and then `evaluate` on a real git repo in a temp folder, because `evaluate` alone never sees the diff. Every summary is complete, has no self-check and has its own id in the text, so that no two are equal by accident.
    - First commit: 10-11 and 10-12 in `.planning/phases/10-x/`, and 09-01 in `.planning/phases/09-y/`.
    - Second commit: the folder `10-x` moves to `.planning/milestones/v1.0-phases/10-x`; 10-12 also gets one more line; 09-01 stays, and an exact copy of it is added as `.planning/phases/09-y/09-02-SUMMARY.md`.
    - Result: two findings, one for 10-12 (moved and edited) and one for 09-02 (a copy is a new file). None for 10-11. Before the change there are three.
  </behavior>
  <action>
    Write the test and see it fail with three findings. Use the module's own `git` function for the repo; pass the user name and email with `-c`, as `git_repo` in port_status.rs does. Do not make the helpers of port_status.rs public for this. Name the temp folder with the process id, as the other tests do, and remove an old one first.

    In `collect`, before the loop over the diff, get the list of moved summaries through `git` and `nul_list`: `diff --name-only -z --find-renames=100% --diff-filter=R`, from the merge base to the head, limited to the pathspec `.planning/*SUMMARY.md`. For a rename, git prints the new path. The pathspec makes sure that the old file was a summary too. Add to the condition that fills `summaries` that the path is not in this list. `changed` still gets every path. A comment says why: closing a milestone moves summaries that are older than the rule.

    Change nothing in the present `--no-renames` diff, in `is_plan_file` or in `check_tokens`.

    Docs: in the module comment (lines 12-13) and in CONTRIBUTING.md (after line 199) say that a summary that only moves, without a change, is not judged again. In the comment of `is_plan_file` add that the plans of a closed milestone, under `.planning/milestones/`, do not resolve on purpose.

    Commit, then run the checks. The third command below builds the archive commit of v1.0 in a temp object store and runs the gate on it. It changes nothing in the repo.
  </action>
  <verify>
    <automated>cargo test -p xtask</automated>
    <automated>cargo clippy -p xtask --all-targets -- -D warnings</automated>
    <automated>( set -e; S=$(mktemp -d); mkdir "$S/obj"; export GIT_ALTERNATE_OBJECT_DIRECTORIES="$(cygpath -m "$(git rev-parse --path-format=absolute --git-common-dir)/objects")" GIT_OBJECT_DIRECTORY="$(cygpath -m "$S/obj")" GIT_INDEX_FILE="$(cygpath -m "$S/idx")"; git read-tree HEAD; git read-tree --prefix=.planning/milestones/v1.0-phases/ HEAD:.planning/phases; git rm -r -q --cached .planning/phases; C=$(git commit-tree "$(git write-tree)" -p HEAD -m "chore: archive v1.0"); cargo xtask plan-gate --base HEAD --head "$C" )</automated>
    Third command: at 7945ad94 it exits 1 with 3 findings. Expected: exit 0, 0 findings, more than 1400 changed files.
    <automated>test -z "$(git diff --name-only 7945ad94 -- '*.toml' Cargo.lock crates apps tracking .planning/phases)"</automated>
  </verify>
  <done>
    The test failed with three findings before the change and passes after it. The gate passes on the simulated archive of v1.0. Committed.
  </done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|---|---|
| pull request to plan gate | paths and text of a PR decide if the gate passes |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|---|---|---|---|---|---|
| T-cmo-01 | Repudiation | plan_gate.rs `collect` | medium | mitigate | A PR hides an unchecked summary as a move. Only exact renames from one summary path to another are left out; an edit or a copy is judged. Test in Task 2. |
| T-cmo-02 | Tampering | git arguments | low | accept | The new call uses only fixed text and commit hashes that `rev-parse` and `merge-base` returned, without a shell. |
| T-cmo-SC | Tampering | package installs | high | mitigate | The plan installs nothing. `Cargo.lock` and all toml files must not change (last verify command). |
</threat_model>

<verification>
- All commands in the `<verify>` blocks pass.
- The summary shows both tests failing before the change.
- Left to the orchestrator, after the real archive commit: `cargo xtask plan-gate --base origin/main --head HEAD` reports 0 findings. It needs the scope `261229-cmo` on the code commits, or `Plan: 261229-cmo` in the PR description.
</verification>

<success_criteria>
- `port-status --check` sees the completed plans of open and closed milestones.
- The PR that closes v1.0 passes the plan gate without a change to an old summary.
- New, copied and edited summaries are judged as before.
</success_criteria>

<output>
Create `.planning/quick/261229-cmo-keep-port-status-seeing-completed-plans/261229-cmo-SUMMARY.md` when done. The plan gate wants a heading `Self-Check: PASSED` in it if its status is `complete`.
</output>

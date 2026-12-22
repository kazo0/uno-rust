---
phase: quick-261222-epk
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - tools/xtask/src/plan_gate.rs
  - tools/xtask/src/main.rs
  - .github/workflows/plan-gate.yml
  - .github/workflows/ci.yml
  - .github/pull_request_template.md
  - .github/CODEOWNERS
  - AGENTS.md
  - CONTRIBUTING.md
  - .claude/CLAUDE.md
autonomous: true
requirements: []

must_haves:
  truths:
    - "A PR that changes code and names no plan, in its description or in its commits, fails the plan-gate check with a message that says how to fix it"
    - "A PR whose description has a `Plan: <id>` line for a plan in its own tree passes, whatever its commit scopes are"
    - "A PR that only touches exempt paths passes the plan-reference rule without a plan"
    - "A PR that adds or edits a SUMMARY.md claiming `status: complete` without a whole-plan passing self-check fails"
    - "A missing or unreadable base or head exits 3, never 0"
    - "ci.yml runs on pull requests; a newer push cancels the older PR run and never a main or manually dispatched run"
    - "A contributor without an AI agent can satisfy the gate by following CONTRIBUTING.md alone"
  artifacts:
    - path: "tools/xtask/src/plan_gate.rs"
      provides: "the gate: pure decision logic, git collection, unit tests"
    - path: ".github/workflows/plan-gate.yml"
      provides: "the `plan-gate` PR check"
    - path: ".github/pull_request_template.md"
      provides: "the `Plan:` line contributors fill in"
    - path: ".github/CODEOWNERS"
      provides: "owner review of the gate, workflows, goldens and budgets"
    - path: "AGENTS.md"
      provides: "tool-neutral agent rules that point to CONTRIBUTING.md"
  key_links:
    - from: "tools/xtask/src/main.rs"
      to: "tools/xtask/src/plan_gate.rs"
      via: "the `plan-gate` match arm"
    - from: ".github/workflows/plan-gate.yml"
      to: "tools/xtask/src/plan_gate.rs"
      via: "cargo xtask plan-gate, PR body in PLAN_GATE_PR_BODY"
    - from: "tools/xtask/src/plan_gate.rs"
      to: ".github/pull_request_template.md"
      via: "include_str! in a test proving the untouched template is not a plan reference"
---

<objective>
Enforce the GSD plan workflow on pull requests: every PR that changes code names a plan, and the plan exists.

Purpose: 615 of 891 code-touching commits carry no plan ID and nothing checks PRs today, so the workflow is a convention only. The link is made at PR level because component scopes such as `feat(element)` are the established commit style.
Output: `cargo xtask plan-gate`, its workflow, a PR trigger on ci.yml, PR template, CODEOWNERS, AGENTS.md, and matching CONTRIBUTING.md and .claude/CLAUDE.md text.
</objective>

<context>
@.planning/STATE.md
@CONTRIBUTING.md
@tools/xtask/src/main.rs
@tools/xtask/src/stub_gate.rs

Measured while planning, no need to rediscover:

- `cargo` is not on PATH in Bash. Start with `export PATH="$HOME/.cargo/bin:$PATH"`.
- A cold `cargo build --locked -p xtask` takes 35 s here. xtask links no Skia, so the workflow needs only checkout and the pinned toolchain: no .NET SDK, no `fetch-skia.ps1`, no LFS.
- Plan files in the tree are only `.planning/phases/<phase>/NN-NN-PLAN.md` and `.planning/quick/<id>-<slug>/<id>-PLAN.md`. No decimal phases exist yet, but GSD's phase insertion creates them (`10.1-01`), so accept that form.
- Quick ids appear in commit scopes both bare (`docs(261220-svc)`) and prefixed (`docs(quick-261220-syz)`).
- `.planning/research/SUMMARY.md` has no frontmatter. Some older SUMMARY files have no `status`. Neither is a finding.
- ci.yml's scripts use only `git rev-parse HEAD` and `HEAD~1` (wasm-browser checks out depth 2) plus `github.run_id` and `github.run_attempt`. On a PR merge checkout these resolve and every job of a run sees the same commit. No job reads `github.event.*`.
- wasm-dotnet.yml already has a path-filtered `pull_request` trigger. Leave it alone.
- The working tree has an unrelated modified `.planning/milestone.lock` and untracked `.planning/ui-reviews/`. Do not stage them. Add files by name.

Commit scope for every commit of this task: `quick-261222-epk`, so the gate passes on its own change.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: plan-gate end to end (xtask command, PR template, PR workflow)</name>
  <files>tools/xtask/src/plan_gate.rs, tools/xtask/src/main.rs, .github/pull_request_template.md, .github/workflows/plan-gate.yml</files>
  <read_first>tools/xtask/src/stub_gate.rs for the module shape. .github/workflows/ci.yml lines 1-35 for the action SHAs and the toolchain step.</read_first>
  <behavior>
    Unit tests on the pure functions, no fixture repo. Names all start under `plan_gate::tests`.

    Exempt paths
    - exempt: `.planning/STATE.md`, `docs/adr/0001-skia-binding.md`, `CONTRIBUTING.md`, `.github/pull_request_template.md`, `LICENSE`, `NOTICE`
    - not exempt: `crates/a/README.md`, `.github/workflows/ci.yml`, `.github/CODEOWNERS`, `.github/x/y.md`, `.claude/CLAUDE.md`, `Cargo.toml`, `docs.rs`, `crates/a/LICENSE`

    Plan ids
    - valid: `10-11`, `10.1-01`, `261222-epk`. Invalid: `10`, `10-1`, `utf-16`, `261222-EPK`, `261222-epkk`, empty

    PR description
    - `Plan: 10-11`, `plan: 10-11, 261222-epk`, `- **Plan:** 10-11` with a CRLF ending, and `Plan: quick-261222-epk` all yield their ids
    - an id inside an HTML comment, including an unterminated one, yields nothing
    - the shipped template file, unedited, yields no ids and no malformed tokens
    - `Plan: TBD` and `Plan: 10-11 1012` report the malformed token instead of ignoring it

    Decision
    - only exempt files changed, no plan anywhere: pass
    - a `docs(...)` commit that touches `crates/` with no plan: fail, because labels never exempt
    - code changed, body names a resolving plan, commits have component scopes: pass
    - code changed, no body plan, every code commit has a resolving id in its scope or a `Plan:` trailer: pass
    - same with one unscoped code commit: one finding, for that commit only
    - an unscoped commit that touches only exempt files: no finding
    - an id that does not resolve, from the body or from a commit: fail
    - a code file in the PR diff that no non-merge commit touches, no body plan: fail (it came in through a merge commit)

    SUMMARY files
    - `status: complete` with `## Self-Check: PASSED`, or the `Self-check` casing: pass
    - `status: complete` with no such heading, with only `## Self-Check (Task 1): PASSED`, or with a `## Self-Check: FAILED` heading: fail, even when every changed file is exempt
    - `status: checkpoint`, no `status`, or no frontmatter: not judged
    - a `status: complete` line in the text below the frontmatter: not judged

    Arguments
    - a missing `--base` or `--head`, an unknown flag, and a revision that starts with `-`: Err, which main.rs maps to exit 3
  </behavior>
  <action>
Write the tests first, then the module.

Create tools/xtask/src/plan_gate.rs with a module doc in the style of stub_gate.rs: what it checks, the exempt paths, the exit codes (0 clean, 1 findings, 3 usage or git error), and that the PR description comes from the environment variable PLAN_GATE_PR_BODY. Expose `run(args, root) -> Result<ExitCode, String>` for `--base <rev> --head <rev>`. No new dependency: no regex crate, parse by hand.

Keep two halves. `collect` runs git and returns plain data: PR description, changed files, non-merge commits (sha, message, files), the `.planning` paths in the head tree, and the text of each changed SUMMARY. `evaluate` takes that data and returns the findings as strings, with no I/O.

Git collection:
- Reject a revision that starts with `-`. Resolve each with `rev-parse --verify <rev>^{commit}` and use only the resulting SHAs afterwards. Fail when the repository is shallow or `merge-base` finds nothing. Every git call that cannot start or exits nonzero is an Err. Never treat empty output of a failed command as "no changes".
- Changed files: `diff --name-status --no-renames -z <merge-base> <head>`. `--no-renames` matters: a code file moved into docs/ must still show its deleted code path.
- Commits: `rev-list --no-merges <base>..<head>`, not from the merge base, so commits that came in by merging the base branch are not judged. Per commit, take the message with `show -s --format=%B` and the files with `diff-tree --root --no-commit-id --name-only --no-renames -r -z`.
- Head tree: `ls-tree -r -z --name-only <head> -- .planning`. SUMMARY text: `show <head>:<path>` for every changed, not deleted path under `.planning/` whose file name ends in `SUMMARY.md`.
- An unset PLAN_GATE_PR_BODY is an empty description. Non-UTF-8 content in it is an Err.

Rules in `evaluate`:
- Exempt: `.planning/**`, `docs/**`, a root-level `*.md`, `.github/*.md` directly in that directory, root `LICENSE` and `NOTICE`. Nothing else, and never because of a commit label.
- Plan references in text: strip HTML comments first (an unterminated comment runs to the end), then take lines that start with `Plan:` in any case, after optional list and bold markers. Split the value on commas and whitespace, drop backticks and an optional `quick-` prefix. Every token must be a plan id. Another token is a finding. An empty value is no reference.
- Id forms: two or more digits, optional `.` and digits, `-`, two or more digits; or six digits, `-`, three characters of a-z0-9.
- Commit ids: comma-separated tokens in the conventional-commit scope of the subject that are ids (other scope tokens are ignored), plus `Plan:` lines in the message body through the same parser as the description.
- An id resolves only to `.planning/phases/<dir>/<id>-PLAN.md` or `.planning/quick/<id>-<slug>/<id>-PLAN.md` in the head tree.
- When any changed file is not exempt: a description with a `Plan:` reference covers the whole PR and only its ids are checked. Otherwise every commit that touches a non-exempt file needs an id, and all its ids must resolve. A non-exempt changed file that no listed commit touches is a finding too, because a merge commit introduced it.
- The SUMMARY rule always runs, also for a PR with only exempt files. Read `status` from the frontmatter block only. The passing heading, after its `#` marks and ignoring case, is exactly `Self-Check: PASSED`. A whole-plan `Self-Check: FAILED` heading fails.

Each finding says what is wrong and how to fix it. Examples of the fix text: run /gsd-quick (or write a small PLAN.md by hand, see CONTRIBUTING.md, "Working with plans"), then add `Plan: <id>` to the PR description; for an id that does not resolve, commit the PLAN.md or merge the base branch when the plan is newer than your branch; for a SUMMARY, finish the self-check or set the status back to `checkpoint`. Print paths, commit subjects and tokens with Debug formatting: they come from forks, and a raw newline could start a workflow command in the Actions log. Also print one line with the number of changed files, non-exempt files and commits, so a pass on an empty range is visible.

main.rs: add the module, the match arm, the module-doc line and the usage entry.

.github/pull_request_template.md: short. A `Plan:` line whose only content is an HTML comment explaining the id forms and pointing to CONTRIBUTING.md, then what changed, upstream source ported (files and revision, or "none"), verification evidence (commands and results), and one checkbox confirming that no golden, sidecar, threshold or size budget was loosened to make a check pass.

.github/workflows/plan-gate.yml: workflow and job both named `plan-gate`, with a comment that the job name is a required-check name and must not change. Trigger `pull_request` only, types opened, synchronize, reopened, edited. Do not use the variant of that trigger that runs with the base repository's token. Top-level permissions `contents: read`. Concurrency group per PR number with cancel-in-progress true, so an older description never reports last. Job on ubuntu-latest, timeout 15 minutes, bash. Steps: checkout with the exact SHA and version comment ci.yml uses, `fetch-depth: 0`, `persist-credentials: false`, no LFS; the same pinned toolchain step as ci.yml; then the gate. Pass `github.base_ref`, `github.event.pull_request.head.sha` and `github.event.pull_request.body` through the step's `env` (the body as PLAN_GATE_PR_BODY). The `run` line contains no expression, only quoted shell variables: base is `origin/` plus the base ref variable, head is the head SHA variable. Comment why base is the fetched branch and not the event's base SHA: that one can be older than a base commit already merged into the PR, which would make the gate judge the base branch's own commits.

Commit as `feat(quick-261222-epk): ...`.
  </action>
  <verify>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; cargo test --locked -p xtask plan_gate && test "$(cargo test --locked -q -p xtask plan_gate -- --list | grep -c ': test$')" -ge 15 && cargo clippy --locked -p xtask --all-targets -- -D warnings && cargo xtask stub-gate # [HEAD=0 EXPECT>=15 @68b5e1a3]</automated>
    <fails_when>Nonzero exit; any test `FAILED`; fewer than 15 plan_gate tests listed; a clippy `error:` line; or a stub-gate finding.</fails_when>
    <automated>export PATH="$HOME/.cargo/bin:$PATH"; cargo build --locked -q -p xtask || exit 9; g(){ PLAN_GATE_PR_BODY="$2" cargo xtask plan-gate --base "$3" --head "$4"; got=$?; echo "$3..$4 want=$1 got=$got"; test "$got" -eq "$1"; }; g 0 '' 499224cf 83c0a022 && g 0 '' '7e1c32e4^' 7e1c32e4 && g 1 '' 0840ecd5 991cb118 && g 0 'Plan: 261220-syz' 0840ecd5 991cb118 && g 1 'Plan: 99-99' 0840ecd5 991cb118 && g 1 '' 991cb118 c281410a && g 3 '' no-such-rev 83c0a022</automated>
    <fails_when>Nonzero exit, or the last `want=` line printed differs from its `got=`. The seven ranges are, in order: ten code commits scoped `10-11` with a checkpoint SUMMARY; a planning-only commit; two code commits with component scopes (the output must name bb3e2085 and 991cb118 and not 547f075d); the same range covered by the description; the same range with an id that does not exist; a complete SUMMARY without a self-check; an unknown revision.</fails_when>
    <automated>python -c "import yaml; d=yaml.safe_load(open('.github/workflows/plan-gate.yml',encoding='utf-8')); c=yaml.safe_load(open('.github/workflows/ci.yml',encoding='utf-8')); on=d[True]; assert list(on)==['pull_request'], on; assert sorted(on['pull_request']['types'])==['edited','opened','reopened','synchronize']; assert d['permissions']=={'contents':'read'}; assert list(d['jobs'])==['plan-gate']; j=d['jobs']['plan-gate']; assert j.get('name','plan-gate')=='plan-gate'; co=[s for s in j['steps'] if 'uses' in s]; assert [s['uses'] for s in co]==[c['jobs']['size']['steps'][0]['uses']]; assert co[0]['with']['fetch-depth']==0 and co[0]['with']['persist-credentials'] is False; assert all('$'+'{{' not in s.get('run','') for s in j['steps']); assert any('PLAN_GATE_PR_BODY' in s.get('env',{}) for s in j['steps']); print('ok')"</automated>
    <fails_when>An `AssertionError`, a YAML parse error, a missing file, or no `ok` line.</fails_when>
  </verify>
  <done>`cargo xtask plan-gate` gives the expected exit code on all seven real history cases, its tests pass, and the workflow runs the same command without putting PR-controlled text into a shell line.</done>
</task>

<task type="auto">
  <name>Task 2: run CI on pull requests and require owner review of the gate</name>
  <files>.github/workflows/ci.yml, .github/CODEOWNERS</files>
  <action>
ci.yml: add a `pull_request` trigger with no filters between `push` and `workflow_dispatch`, and a top-level `concurrency` block after `permissions`. The group is `ci-` plus the PR number, falling back to `github.run_id` outside a PR. cancel-in-progress is true only when `github.event_name` is `pull_request`. Comment why the fallback is the run id and not the ref: GitHub drops the pending run of a shared group even when cancel-in-progress is false, so a ref-based group could drop a main run. Change nothing under `jobs`: plans 10-11 to 10-13 are editing them.

.github/CODEOWNERS: assign @kazo0 to `/.planning/`, `/tests/golden/`, `/tests/golden-browser/`, `/image-diff-policy*.toml`, `/size-budget.toml`, `/.github/`, `/tools/xtask/`, `/.claude/`, `/AGENTS.md`, and also `/.cargo/`, because `.cargo/config.toml` defines the `cargo xtask` alias and a PR could redirect it past the gate. Head comment: a PR runs its own copy of the gate and the workflows, so changes to them need the owner; and CODEOWNERS only blocks a merge when the branch rules require code owner review.

Commit as `ci(quick-261222-epk): ...`.
  </action>
  <verify>
    <automated>python -c "import yaml,subprocess; new=yaml.safe_load(open('.github/workflows/ci.yml',encoding='utf-8')); old=yaml.safe_load(subprocess.check_output(['git','show','68b5e1a3:.github/workflows/ci.yml']).decode('utf-8')); assert new['jobs']==old['jobs']; assert set(new[True])=={'push','pull_request','workflow_dispatch'}; assert new[True]['push']=={'branches':['main']}; k=new['concurrency']; assert 'pull_request.number' in k['group'] and 'github.run_id' in k['group'], k; assert 'github.event_name' in str(k['cancel-in-progress']) and 'pull_request' in str(k['cancel-in-progress']), k; rows=dict((l.split()[0],l.split()[1:]) for l in open('.github/CODEOWNERS',encoding='utf-8') if l.strip() and not l.startswith('#')); want=['/.planning/','/tests/golden/','/tests/golden-browser/','/image-diff-policy*.toml','/size-budget.toml','/.github/','/tools/xtask/','/.claude/','/AGENTS.md','/.cargo/']; assert sorted(rows)==sorted(want), rows; assert all(v==['@kazo0'] for v in rows.values()); print('ok')"</automated>
    <fails_when>An `AssertionError` (a changed job, a missing trigger, a concurrency key without the run-id fallback, or a missing or extra CODEOWNERS path), a YAML parse error, or no `ok` line.</fails_when>
  </verify>
  <done>ci.yml runs on PRs with its jobs unchanged, superseded PR runs are cancelled, and main or dispatched runs never share a group.</done>
</task>

<task type="auto">
  <name>Task 3: document the workflow for contributors and agents</name>
  <files>CONTRIBUTING.md, AGENTS.md, .claude/CLAUDE.md</files>
  <action>
CONTRIBUTING.md, plain direct prose in the file's existing style:
- Replace the "A note on `.planning/`" section with "Working with plans". It says the directory is versioned and part of every code change: a PR that touches anything outside the exempt paths names its plan. List the exempt paths exactly as the gate has them.
- Installing GSD Core: `npx @opengsd/gsd-core@latest --claude --global` for Claude Code, and `npx @opengsd/gsd-core@latest` for the installer's runtime menu. It needs Node.js 24 or newer. Link https://github.com/open-gsd/gsd-core. The commands are then `/gsd-quick` and so on. Mention that the Claude Code plugin install names them `/gsd-core:gsd-quick`. These come from the installed 1.25.0 README and docs/how-to/install-on-your-runtime.md. Do not add a marketplace command: that document calls the listing pending.
- Which command: `/gsd-quick "<what you want to do>"` for unplanned work, `/gsd-execute-phase <N>` for work already planned in the roadmap. Then put `Plan: <id>` in the PR description. Alternative without a description line: the id in the scope of every code commit, or a `Plan:` trailer. Show one phase id and one quick id.
- Without an AI agent: pick an id (date as YYMMDD, a dash, three characters of a-z0-9), create `.planning/quick/<id>-<slug>/<id>-PLAN.md` with a small complete example to copy (frontmatter with `quick`, `type: execute`, then what changes, which upstream file it follows, how it is verified), commit it in the same PR, add the `Plan:` line. A SUMMARY.md is optional for the gate. If you add one with `status: complete`, it needs a `## Self-Check: PASSED` heading that covers the whole plan.
- Editing the PR description re-runs the check. Re-running the old job from the Actions page does not help, because it reuses the old description.
- In "The gates" list add `cargo xtask plan-gate --base origin/main --head HEAD`. Say that it reads commits and not the working tree, and that locally the description comes from the PLAN_GATE_PR_BODY environment variable.
- In "Commit and PR conventions" add one bullet for the `Plan:` line that links to the new section. Change nothing else.

AGENTS.md at the root, at most about 40 lines, for any coding agent: start with a plan and put its id in the PR; the hard rules in one line each (one upstream file to one Rust file, tests ported in the same change, no stubs, never change a golden, sidecar, threshold or budget to make a check pass, no new dependency without asking, no push or PR without asking, done means built and tested); then links to CONTRIBUTING.md for the rules and the gate commands and to .claude/CLAUDE.md for the stack and constraints. Point to those files, do not copy their sections.

.claude/CLAUDE.md: change only the `gsd_run` bullet (line 238), which names another user's profile path. New text: `gsd_run` is not on PATH, define it in the shell as a function that runs `node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/gsd-core/bin/gsd-tools.cjs" "$@"`. That expression also covers a non-default config directory, and the shipped `gsd_run` script does nothing more than call that file. The next bullet's `gsd_run query ...` commands then work unchanged.

Commit as `docs(quick-261222-epk): ...`.
  </action>
  <verify>
    <automated>test "$(grep -c '^## Working with plans' CONTRIBUTING.md)" -eq 1 && test "$(grep -c 'xtask plan-gate' CONTRIBUTING.md)" -ge 1 && test "$(grep -c '@opengsd/gsd-core@latest' CONTRIBUTING.md)" -ge 1 # [HEAD=0 EXPECT>=1 @68b5e1a3]</automated>
    <fails_when>Nonzero exit: the section, the gate command or the install command is missing.</fails_when>
    <automated>test "$(grep -c 'should not need to touch' CONTRIBUTING.md)" -eq 0 && test "$(grep -c 'claude-personal' .claude/CLAUDE.md)" -eq 0 # [HEAD=1 EXPECT==0 @68b5e1a3]</automated>
    <fails_when>Nonzero exit: the contradicting note or the other user's path is still there.</fails_when>
    <automated>test "$(git diff --numstat 68b5e1a3 -- .claude/CLAUDE.md | cut -f1,2 | tr '\t' ' ')" = "1 1" && test -s AGENTS.md && test "$(wc -l < AGENTS.md)" -le 60 && for f in CONTRIBUTING.md .claude/CLAUDE.md; do grep -q "$f" AGENTS.md || exit 1; done && node "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/gsd-core/bin/gsd-tools.cjs" query progress > /dev/null</automated>
    <fails_when>Nonzero exit: more than the one line of CLAUDE.md changed, AGENTS.md is missing, too long or lacks a pointer, or the documented tool path does not run.</fails_when>
  </verify>
  <done>A new contributor can get from a clone to a passing plan-gate with CONTRIBUTING.md alone, with or without an agent, and no document contradicts the gate.</done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| fork to workflow | PR description, branch names, commit messages and file paths are attacker-controlled text |
| PR to its own gate | the check builds and runs the PR's version of the workflow and of xtask |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-261222-epk-01 | Elevation of privilege | plan-gate.yml | high | mitigate | `pull_request` only, `contents: read`, no secrets, no persisted credentials. PR text goes through `env`; the YAML check in Task 1 fails on any expression in a `run` line |
| T-261222-epk-02 | Tampering | plan_gate.rs git calls | medium | mitigate | no shell; a revision starting with `-` is rejected; only resolved SHAs are used afterwards |
| T-261222-epk-03 | Tampering | Actions log | low | mitigate | untrusted strings printed with Debug formatting, so a newline cannot start a workflow command |
| T-261222-epk-04 | Spoofing | plan reference | medium | mitigate | HTML comments stripped, ids must resolve in the head tree, labels never exempt, `--no-renames` exposes moved code, merge-only changes are findings |
| T-261222-epk-05 | Tampering | gate, workflows, cargo alias | high | mitigate | CODEOWNERS on `/.github/`, `/tools/xtask/`, `/.cargo/`; effective only once branch rules require code owner review, which the orchestrator raises with the owner |
| T-261222-epk-06 | Tampering | crates that xtask builds against | medium | accept | a PR could alter the gate through a dependency's build script. The change is visible in review, and the token is read-only |
| T-261222-epk-07 | Denial of service | ci.yml on PRs | low | mitigate | superseded PR runs are cancelled; description edits trigger only plan-gate |

No package installs in this task.
</threat_model>

<verification>
After the SUMMARY is committed, the gate must pass on this task's own commits with no description:

`export PATH="$HOME/.cargo/bin:$PATH"; cargo xtask plan-gate --base 68b5e1a3 --head HEAD` exits 0. Exit 1 here means a commit lacks the `quick-261222-epk` scope, this PLAN.md is not committed, or the SUMMARY claims `status: complete` without `## Self-Check: PASSED`.

`cargo test --locked -p xtask` passes as a whole. The two workflows cannot run until they are pushed, and pushing is out of scope: record in the SUMMARY that their first run on a real PR is unverified.
</verification>

<success_criteria>
- All seven real-history cases return their expected exit code, in both directions.
- ci.yml differs from its base only in triggers and concurrency.
- No new dependency; Cargo.lock unchanged.
- ROADMAP.md, Phase 10 files and GitHub settings untouched; nothing pushed.
</success_criteria>

<output>
Create `.planning/quick/261222-epk-enforce-the-gsd-plan-workflow-on-pull-re/261222-epk-SUMMARY.md` with `status: complete` in the frontmatter and a `## Self-Check: PASSED` heading once every check above holds.
</output>

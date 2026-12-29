---
phase: quick-261229-owo
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - .github/workflows/ci.yml
  - CONTRIBUTING.md
  - README.md
autonomous: true
requirements: [TOOL-05]

must_haves:
  truths:
    - "A pull request runs clippy, the source gates and all tests in the jobs tests and tests-compiled, on Windows and Linux"
    - "The size check runs each night and on manual dispatch, not on a pull request or a push"
    - "The whole ci workflow, with the full picture comparison, runs each night on main"
    - "Every step of the old size job exists unchanged in one of the three jobs, and no other job changed"
  artifacts:
    - path: ".github/workflows/ci.yml"
      provides: "Jobs tests, tests-compiled and size, and the nightly schedule"
  key_links:
    - from: "tests: Tests step"
      to: "tests: Port status check and porting-* upload"
      via: "target/test.log in the same job"
---

# Quick task 261229-owo: Split the tests from the size job and run the size check each night

**Why:** Owner decision of 2026-12-29: build and core tests must pass on every system before a merge; the full picture
comparison and the size check run each night. Today the job `size` holds both, takes 89 minutes on Windows and 65 on
Linux, and is not a required check.

## Task 1: Split the job in `ci.yml`

Move the steps without changing them (same name, `run`, `if`, `with`) and in the same order. Their comments move along.

| Job | Steps | Runs on | Timeout |
|---|---|---|---|
| `tests` | all steps of `size` except those in the two rows below; includes `Free disk space after the tests`, `Port status check` and the `porting-*` upload, which today sits after the canary | every event | 130 |
| `tests-compiled` | setup steps, then `Compiled Fluent theme and loader parity` | every event | 60 |
| `size` | checkout, toolchain, then `size-report --check`, `Size budget`, `Size canary`, the bloat report and its upload | `schedule`, `workflow_dispatch` | 45 |

- The setup steps are checkout, `Free disk space`, setup-dotnet, toolchain and `Fetch and verify libSkiaSharp`.
  `tests-compiled` needs all of them: its tests render through `uno-host-headless`, which loads Skia.
- `size` needs no Skia, .NET or disk step. `cargo xtask size` and `size-report` only build with the `dist` profile and
  read the files; no `build.rs` uses Skia, and the apps load it at run time. The disk was full because of the test programs.
- `tests` and `tests-compiled` keep `CARGO_PROFILE_DEV_DEBUG` and `CARGO_INCREMENTAL` with their comment. `size` drops both.
- `size` gets one `if` on the job: `github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'`.
- All three jobs use the matrix key `os` alone, as a list with one system per line, so that phase 12 adds a system by
  adding a line. Do not use `include` or a second key: that changes the check names (`tests (windows-latest)`).
- Put a comment at `tests` and `tests-compiled`: the job name is a required-check name, do not change it.
- Timeout comments: the new jobs have never run, so say where the numbers come from. Longest sum of these steps in the
  old `size` job, last 40 runs (2026-12-29): `tests` 95 minutes, `tests-compiled` 30, `size` 14. The last two now also
  build from nothing, which is why their margin is larger.

Add the nightly run to `on:`: `schedule` with `cron: '23 5 * * *'` (UTC; 00:23 for the owner). Add `schedule` to the
comment that says when `browser_references` is empty.

Checked for the schedule event, no change needed: the concurrency group falls back to `run_id` and cancels nothing; an
empty input makes `inputs.browser_references != 'regenerate'` true, as on a push; the regenerate steps also ask for
`workflow_dispatch`, so they are skipped.

Do not touch the other jobs, any test, threshold, reference or budget. No new action, permission, failure reporter or
second workflow.

**Check** (from the repository root in Git Bash; it fails on the current file and passes on a correct split). It parses
the YAML and compares it with the commit before this task:

```bash
python - <<'E'
import subprocess, yaml
new = yaml.safe_load(open('.github/workflows/ci.yml', encoding='utf-8'))
old = yaml.safe_load(subprocess.check_output(['git', 'show', 'b12e66b7:.github/workflows/ci.yml']))
SPLIT = {'tests', 'tests-compiled', 'size'}
SETUP = ('actions/checkout@', 'actions/setup-dotnet@', 'rustup toolchain install', 'sudo rm -rf', 'fetch-skia.ps1')
SIZE = ('size-report --check', 'cargo xtask size', 'cargo bloat', "'bloat'")
setup = lambda s: any(k in str(s) for k in SETUP)
jobs, was = new['jobs'], old['jobs'].pop('size')
assert {k: v for k, v in jobs.items() if k not in SPLIT} == old['jobs'], 'another job changed'
have = [(j, s) for j in SPLIT for s in jobs[j]['steps']]
for s in was['steps']:
    where = sorted(j for j, t in have if t == s)
    want = ['size'] if any(k in str(s) for k in SIZE) else ['tests-compiled'] if '--features compiled' in str(s) else ['tests']
    assert where == want or (setup(s) and 'tests' in where), (where, s)
assert all(s in was['steps'] for _, s in have), 'a step is new or changed'
for j in SPLIT:
    assert jobs[j]['strategy'] == was['strategy'] and jobs[j]['defaults'] == was['defaults'], j
    assert jobs[j].get('env') == (None if j == 'size' else was['env']), j
assert 'if' not in jobs['tests'] and 'if' not in jobs['tests-compiled']
assert jobs['size']['if'] == "github.event_name == 'schedule' || github.event_name == 'workflow_dispatch'"
on, on_old = new.pop(True), old.pop(True)  # PyYAML reads the key `on` as True
assert len(on.pop('schedule')) == 1 and on == on_old
assert {k: v for k, v in new.items() if k != 'jobs'} == {k: v for k, v in old.items() if k != 'jobs'}
print('OK', {j: len(jobs[j]['steps']) for j in sorted(SPLIT)})
E
```

Expected: `OK {'size': 7, 'tests': 21, 'tests-compiled': 6}`.

Commit: `ci(261229-owo): split the tests from the size job and run ci each night`.

## Task 2: Correct the two sentences that become untrue

- `CONTRIBUTING.md`, "The gates": "Every change passes the same gates CI runs" is no longer true for the size check. Say
  that it runs each night on `main` and not on pull requests, and that `cargo xtask size` runs it locally.
- `README.md`, "How fidelity is proven", bullet **Size**: `xtask size` enforces the budget each night.

Change nothing else in these files.

**Check:** `git diff b12e66b7 -- README.md CONTRIBUTING.md` shows only these two places. Then, with everything committed
(the gate reads commits, and this plan must be in the branch), `cargo xtask plan-gate --base origin/main --head HEAD`
passes. No local test run: no Rust code changes.

Commit: `docs(261229-owo): say that the size check runs each night`.

## After the executor (orchestrator)

1. Push, then `gh workflow run ci.yml --ref <branch>`. All three jobs pass on both systems. In both `size` jobs, `Size
   budget` passes and the canary step passes, which means that the canary exited 1 (`OVER BUDGET` is in the log).
2. In the run of the pull request, `size` is skipped and `tests` and `tests-compiled` run on both systems.
3. After the merge, add the required checks `tests (windows-latest)`, `tests (ubuntu-latest)`,
   `tests-compiled (windows-latest)` and `tests-compiled (ubuntu-latest)` to the branch protection of `main`. Not before:
   a pull request whose workflow does not have these jobs could never merge.
4. A schedule only starts from `main`, so the first night after the merge proves it:
   `gh run list --workflow ci.yml --event schedule`.

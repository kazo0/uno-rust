# Rules for coding agents

uno-rust is a Rust port of Uno Platform's UI framework. The goal is WinUI behavioural
fidelity, checked by ported upstream tests and golden images.

## Start with a plan

Every change outside the exempt paths belongs to a plan in `.planning/`, and the pull request
names it with a `Plan: <id>` line. Create or pick the plan before you edit code.
[CONTRIBUTING.md, "Working with plans"](CONTRIBUTING.md#working-with-plans) has the commands,
the exempt paths and the way to do it by hand. `cargo xtask plan-gate` checks it.

## Hard rules

- One upstream file becomes one Rust file.
- Port the upstream tests in the same change as the code.
- No stubs: port a part completely or leave it unstarted.
- Never change a golden, sidecar, threshold or size budget to make a check pass.
- No new dependency without asking.
- No push and no pull request without asking.
- Done means it builds and the relevant tests pass. Report what you ran.

## Where the details are

- [CONTRIBUTING.md](CONTRIBUTING.md): setup, porting rules, gate commands, commit and PR
  conventions.
- [.claude/CLAUDE.md](.claude/CLAUDE.md): technology stack, constraints and the reasons
  behind them.

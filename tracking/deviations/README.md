# Deviations register (D-13, Pitfall 13)

Every place the port knowingly departs from the pinned upstream is recorded here. One file
per deviation, named `<plan>-<slug>.md` (for example `02-09-no-coercion-level.md`). Per-file
naming keeps parallel plans from editing one shared register file.

## Format

```markdown
kind: pin
files: crates/uno-props/src/dependency_object.rs
upstream: winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp:1230
reason: one or two sentences explaining why the Rust code differs from upstream
evidence: the test, measurement or upstream file that justifies the choice
```

Fields, one per line:

- `kind:` one of `pin` (a different upstream commit), `default-value` (D-04 disagreement
  between WinUI C++ and Uno), `ordering` (callback/event ordering difference),
  `behaviour` (observable behaviour difference), `test` (a test not ported or ported with a
  changed expectation).
- `files:` the Rust file path(s) the deviation applies to, comma-separated, relative to the
  repository root. `cargo xtask port-status --check` uses this line to allow a non-pin SHA
  for those files; without it, an unpinned SHA fails the gate.
- `upstream:` the pinned source reference, `repo@sha path:line`.
- `reason:` why the deviation exists.
- `evidence:` the proof — a passing test, a measured value, or the upstream line that
  motivates it.

Default-value disagreements found by the 02-08 check go in `02-08-default-values.md`.

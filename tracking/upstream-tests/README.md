# Upstream test inventories

One JSON file per cited upstream test file, at
`tracking/upstream-tests/<repo>/<path>.json` (for example
`tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs.json`).

## Layout

```json
{
  "repo": "uno",
  "sha": "2644c82a6f",
  "path": "src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyObject.cs",
  "blob": "<git object id of the file at that commit>",
  "tests": [
    {
      "disposition": "awaiting:phase3:host",
      "name": "When_Set_Parent"
    }
  ]
}
```

- The files are **generated** by `cargo xtask port-status --capture` from the pinned upstream
  blob (`git show <sha>:<path>`); do not hand-edit the test list or the metadata.
- **Dispositions are hand-edited** after capture. Valid values are `ported`,
  `awaiting:<phase-or-plan>:<reason>`, `n/a:<reason>` and `undecided`; see `tracking/README.md`
  for the vocabulary and when to use each.
- `--capture` keeps existing dispositions when it re-runs, adds new upstream tests as
  `undecided`, and drops tests that no longer exist at the pinned commit. Running it twice on
  an unchanged tree produces byte-identical files (sorted tests, sorted keys, trailing newline).
- CI never reads upstream clones: `--check` validates only against these checked-in files
  (Pitfall 8). Re-run `--capture` locally after editing a header's `Tests:` line.

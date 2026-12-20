# Quick 261220-nye · Correct stale pinned source citations

Repair the 32 listed `Port of:` occurrences from `target/nvy-missing-input.txt` for Phase 9 tracker capture.

1. Compare the Rust implementations and tests with the WinUI `14364e6c` and Uno `2644c82a6f` trees. Identify the specific files implementing each behavior and record partial or absent matches.
2. Correct only the listed comment paths, grouping commits by area. Preserve coverage, notes, tests, dispositions and executable code.
3. Verify each replacement blob with `git cat-file`, compare changed lines to the input, run `git diff --check` and summarize the evidence. Integrated builds and tracker checks belong to the parent task.

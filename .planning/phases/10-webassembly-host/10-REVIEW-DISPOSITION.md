---
phase: 10-webassembly-host
review: 10-REVIEW.md
dispositioned: 2026-12-24
---

# Phase 10 — Code Review Disposition Ledger

One row per finding in `10-REVIEW.md`. Default disposition is `open`; a finding is `fixed` only when a commit on `main` resolves it and a check covers it.

| ID | Severity | Summary | Disposition | Evidence |
|----|----------|---------|-------------|----------|
| CR-01 | critical | Shift+Insert pastes twice, and the first paste is the core's stale clipboard | open | |
| WR-01 | warning | Changes that only affect rendering never reach the screen when a timer or posted work makes them | open | |
| WR-02 | warning | Resizing the browser window leaves dropdowns and flyouts open | open | |
| WR-03 | warning | The keyboard does nothing until the user clicks or taps the app | open | |
| WR-04 | warning | Right-click opens the browser's context menu on top of the app's flyout | open | |
| WR-05 | warning | Editing keys from on-screen keyboards are dropped | open | |
| IN-01 | info | Unclosed parenthesis in the DPR media query | open | |
| IN-02 | info | A failed startup leaves a blank page that keeps running | open | |
| IN-03 | info | Committed IME text stays in the hidden textarea | open | |
| WR-T1 | warning | The package's source digest is taken after compilation, so an edit during the build is recorded as built | open | |
| WR-T2 | warning | "Re-run failed jobs" cannot recover the WebAssembly job chain | open | |
| WR-T3 | warning | The exception-handling scan ignores disassembler failures | open | |
| WR-T4 | warning | The first cold run of every measured series includes the test server's own gzip time | open | |
| WR-T5 | warning | The measurement report can present leftover samples as current | open | |
| WR-T6 | warning | Every browser scenario can leave its Chrome profile behind on Windows | open | |
| WR-T7 | warning | Outer timeouts kill only the direct child and leave the rest running | open | |
| WR-T8 | warning | The hide-and-return check passes on Firefox and WebKit without the page ever being hidden | open | |
| WR-T9 | warning | Five copies of the package-freshness logic have drifted apart | open | |
| WR-T10 | warning | A failing `git diff` makes a modified tree look clean | open | |
| WR-T11 | warning | Three CI jobs have no timeout and now run on pull requests | open | |
| IN-T1 | info | Playwright's browser binaries are downloaded without a digest check | open | |
| IN-T2 | info | Several assertions cannot fail | open | |
| IN-T3 | info | `--timeout-ms` is not the limit it says it is | open | |
| IN-T4 | info | The Desktop metrics export is tied to the commit only | open | |
| IN-T5 | info | A publish timeout discards its log, and other failures are mislabelled | open | |
| IN-T6 | info | A crash in the engine-matrix check can hide the real failures | open | |
| IN-T7 | info | The package can be built with no images | open | |
| IN-T8 | info | The web scripts are still treated as optional | open | |

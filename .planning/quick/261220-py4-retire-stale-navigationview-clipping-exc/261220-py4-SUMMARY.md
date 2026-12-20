---
phase: quick-261220-py4
plan: 01
status: complete
subsystem: catalog
tags: [navigationview, accessibility]
---

# NavigationView pane toggle clipping

Commit `9d364aec` removed the U+E700 entry from `CLIPPED_GAPS`. Future clipping of the menu icon will fail the existing all-page check at 100%, 150% or 200% text scale. The closed compact pane still clips the Home and Mail labels by design.

## Evidence

- Before the change, lines 76–94 of the parent run in `X:/src/uno-rust/target/merged-08-60-originals-tests.log` showed seven passes and one failure. The stale-gap assertion in `text_scales_leave_no_clipped_text_on_any_page` named only the hamburger glyph.
- Commit `a9456daa` bound the fallback icon to the toggle's font size. Its regression test checks an initial size of 16 and a change to 14.
- The independent [Uno measurements](../261220-p3n-measure-navigation-and-command-icon-layo/261220-p3n-SUMMARY.md#toggle-and-ellipsis) recorded a 16×16 DIP U+E700 TextBlock and matching icon bounds at 100% and 150%. The inner TextBlock had text scaling disabled.

## Verification

Compared the committed Rust file with `e693cc85` after removing lines 354–359 from the baseline. Every other line matched. `git diff --check` passed.

`cargo test --locked -p catalog --test catalog_a11y` built in 3m 04s and passed all 8 tests in 78.13s, with 0 failed, ignored or filtered out. The run used the worktree's `target/261220-py4`, two jobs, incremental compilation and debug info disabled, test optimization level 1 and the parent's SkiaSharp 4.159.0 DLL. Workspace verification belongs to the parent run.

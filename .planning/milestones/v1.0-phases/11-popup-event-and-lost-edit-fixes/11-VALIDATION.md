---
phase: 11
slug: popup-event-and-lost-edit-fixes
status: validated
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-26
---

# Phase 11 — Validation Strategy

> Which test proves which task, and how often it runs.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (Rust 1.100.1), xtask gates |
| **Config file** | Cargo.toml (workspace), image-diff-policy.toml |
| **Quick run command** | `cargo test -p <crate> --test <name>`, as listed per task |
| **Full suite command** | `cargo test --workspace --no-fail-fast`, `cargo test -p uno-theme-fluent --features compiled`, and `cargo test -p catalog --features compiled` with the four compiled test targets of ci.yml |
| **Gates** | clippy with `-D warnings`, core-purity, stub-gate, xaml-check, port-status with the log of the full run, image-diff --all |

Shell setup for every command: `export PATH="$HOME/.cargo/bin:$PATH"` and `export UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll`.

## Sampling Rate

- **After every task commit:** the commands of its `<verify>` block.
- **After every plan:** the gates in its last task.
- **After every wave:** the orchestrator runs the full suite on the merged branch, then port-status with that log.
- **Before `/gsd:verify-work`:** the full suite, port-status and image-diff are green.

Several test targets are empty without `--features compiled` (compiled_popups, compiled_theme_flip, compiled_reachability). A run counts only if the named test appears with `... ok`.

The records below the commands in the plans say what was checked at plan time. `[VALIDATED: bash -n exit 0]` means that the line parses, nothing more: no test, build or gate was run for it. `[UNVALIDATABLE: ...]` names the task that creates the missing target; `cargo metadata` showed which targets exist.

## Per-Task Verification Map

File Exists: yes = the target is in the tree today; new = the task writes it first, as a failing test. Command column: arguments of `cargo test`.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 11-01-1 | 01 | 1 | TREE-08 | T-11-01, T-11-02 | Placement settles; a handler may hide the flyout | integration | `-p catalog --test popup_lifecycle` and `-p uno-element --test flyout` | new, yes | green |
| 11-01-2 | 01 | 1 | CTRL-02 | T-11-01 | Sub-menu placement settles | integration | `-p uno-element --test flyouts` and `-p catalog --features compiled --test compiled_popups` | yes | green |
| 11-02-1 | 02 | 1 | CTRL-01 | T-11-03 | A handler may change the tree | integration | `-p uno-element --test context_requested --test keyboard` | new, yes | green |
| 11-02-2 | 02 | 1 | CTRL-01, CTRL-02 | T-11-03, T-11-05 | Password menu unchanged; one flyout per request | integration | `-p uno-element --test context_requested --test text_input --test automation` | new, yes | green |
| 11-02-3 | 02 | 1 | CTRL-02 | T-11-04 | The timer dies with its element | integration | `-p uno-element --test context_requested --test gestures --test selectors` | new, yes | green |
| 11-03-1 | 03 | 1 | CTRL-02 | T-11-06, T-11-07 | A registration dies with its owner | integration | `-p uno-element --test tool_tip` | yes | green |
| 11-03-2 | 03 | 1 | CTRL-02, CTRL-04 | T-11-08 | A wrong value kind is refused | integration | `-p uno-xaml --test resources` and `-p uno-capi --test capi` | yes | green |
| 11-04-1 | 04 | 2 | RES-05, A11Y-02 | T-11-09, T-11-11 | Popups readable in high contrast | integration, pixels | `-p catalog --test popup_lifecycle` and `-p uno-element --test popup_theme` | new | green |
| 11-04-2 | 04 | 2 | TREE-08, RES-05 | T-11-10 | No handler is left on the target | integration | `-p uno-element --test popup_theme --test flyouts` | new, yes | green |
| 11-04-3 | 04 | 2 | TREE-08 | T-11-09 | Closing during a size change is safe | integration, pixels | `-p uno-element --test tool_tip` and `-p catalog --features compiled --test compiled_theme_flip` | yes | green |
| 11-05-1 | 05 | 2 | CTRL-02 | T-11-12, T-11-13 | Other selectors still refuse foreign values | integration | `-p uno-element --test combo_box_editable --test selectors` | new, yes | green |
| 11-05-2 | 05 | 2 | CTRL-02 | T-11-12 | One commit per close | integration | `-p uno-element --test combo_box_editable --test dropdowns` | new, yes | green |
| 11-06-1 | 06 | 2 | CTRL-01 | T-11-14 | Rows assert what upstream asserts | ported | `-p uno-element --test context_requested_rows` | new | green |
| 11-06-2 | 06 | 2 | CTRL-01 | T-11-14 | same | ported | `-p uno-element --test context_requested_input --test gestures` | new, yes | green |
| 11-06-3 | 06 | 2 | CTRL-02 | T-11-14 | same | ported | `-p uno-element --test button` and `-p uno-theme-fluent --test keyboard_accelerator_pages` | yes | green |
| 11-07-1 | 07 | 3 | TREE-03, CTRL-01 | T-11-15 | A handler may disable or remove the control | integration | `-p uno-element --test property_events` | new | green |
| 11-07-2 | 07 | 3 | TREE-03 | T-11-15, T-11-16 | One raise per element and change; Handled stops it below and for the tooltip | integration | `-p uno-element --test property_events --test inheritance` | new, yes | green |
| 11-07-3 | 07 | 3 | TREE-03 | T-11-16 | same | ported | `-p uno-element --test items_repeater --test dropdowns --test content_controls` | yes | green |
| 11-08-1 | 08 | 3 | CTRL-02 | T-11-18 | An app's tooltip is never replaced | integration | `-p uno-element --test navigation_tooltips` | new | green |
| 11-08-2 | 08 | 3 | CTRL-04 | T-11-17 | The trimmed theme has the style | compiler, pixels | `-p uno-xamlc --test theme_units --test created_controls` and `-p catalog --features compiled --test compiled_popups` | yes | green |
| 11-08-3 | 08 | 3 | CTRL-02, CTRL-04 | T-11-17 | A compiled tooltip opens as in the loader | integration | `-p uno-xamlc --test parity` | yes | green |
| 11-09-1 | 09 | 3 | RES-05 | T-11-19 | A reason was confirmed by a run | ported | `-p uno-theme-fluent --test popup_theme_pages` | new | green |
| 11-09-2 | 09 | 3 | TREE-08, CTRL-02 | T-11-19 | same | ported | `-p uno-theme-fluent --test flyout_pages` and `-p uno-xaml --test loader` | new, yes | green |
| 11-10-1 | 10 | 4 | CTRL-02 | T-11-20, T-11-21 | No password in arguments or messages | integration | `-p uno-element --test text_events` | new | green |
| 11-10-2 | 10 | 4 | CTRL-02 | T-11-20 | One end per composition | integration, ported | `-p uno-element --test text_events --test text_input` | new, yes | green |
| 11-11-1 | 11 | 4 | CTRL-02 | T-11-22, T-11-23, T-11-24 | An edit is written once, never lost | integration | `-p uno-element --test lost_edits --test binding` | new, yes | green |
| 11-11-2 | 11 | 4 | CTRL-02 | T-11-22 | same, with x:Bind | integration | `-p uno-xamlc --test xbind` | yes | green |
| 11-11-3 | 11 | 4 | CTRL-02 | T-11-22, T-11-23 | same | integration | `-p uno-element --test lost_edits --test combo_box_editable` | new | green |
| 11-12-1 | 12 | 4 | CTRL-04, A11Y-02 | T-11-25 | A peer without its presenter answers with an error | integration | `-p uno-element --test automation_popups --test flyout` | new, yes | green |
| 11-12-2 | 12 | 4 | CTRL-04, A11Y-02 | T-11-25 | same | integration | `-p uno-element --test automation_popups --test flyouts` and `-p catalog --test catalog_a11y` | new, yes | green |
| 11-13-1 | 13 | 5 | TREE-03 | T-11-26 | A subscription is not taken for a raise | source scan | `-p uno-element --test event_inventory` | new | green |
| 11-13-2 | 13 | 5 | TREE-03, CTRL-04 | T-11-27 | Typed handlers get their arguments | integration | `-p uno-xaml --test loader_events` and `-p uno-xamlc --test events` | yes | green |
| 11-14-1 | 14 | 6 | all seven | T-11-28 | Both builds agree on every open | pixels | `-p catalog --features compiled --test compiled_popups` and `-p uno-capi --test capi` | yes | green |
| 11-14-2 | 14 | 6 | all seven | T-11-28 | A tick names its test | records | the grep and gates in its verify block | n/a | green |
| 11-15-1 | 15 | 7 | CTRL-01, CTRL-02 | T-11-32 | No other Grid gets a wrong size unseen | integration, pixels | `-p uno-element --test panels_grid`, the golden renders in both builds, and image-diff | yes | green |
| 11-15-2 | 15 | 7 | CTRL-01, CTRL-02 | T-11-32 | An invisible element takes no click | integration | `-p uno-theme-fluent --test flyout_mouse` and `-p catalog --test popup_lifecycle`, each with and without `--features compiled` | new, yes | green |
| 11-16-1 | 16 | 7 | CTRL-01, CTRL-02 | T-11-33, T-11-34 | A template without the parts is accepted | integration, ported | `-p uno-theme-fluent --test navigation_fluent`, with and without `--features compiled` | yes | green |
| 11-16-2 | 16 | 7 | CTRL-01, CTRL-02 | T-11-33 | same | integration, pixels | `-p uno-theme-fluent --test navigation_fluent`, `-p catalog --test catalog_a11y --test catalog_focus --test catalog_live_win32`, the golden renders in both builds, and image-diff | yes | green |
| 11-17-1 | 17 | 7 | CTRL-01, CTRL-02, RES-05 | T-11-35 | A hold still needs its time and place | integration, ported | `-p uno-input`, `-p uno-element --test context_requested_input` and `-p uno-theme-fluent --test popup_theme_pages` | yes | green |
| 11-17-2 | 17 | 7 | CTRL-02 | T-11-29 | A handler may change the repeater | integration | `-p uno-element --test lost_edits --test items_repeater` | yes | green |
| 11-17-3 | 17 | 7 | CTRL-02, TREE-08 | T-11-30, T-11-31 | Handlers come to an end | integration | `-p uno-element --test lost_edits --test combo_box_editable` | yes | green |
| 11-18-1 | 18 | 8 | CTRL-01 | T-11-38 | A queued event is not taken for a replay | integration | `-p uno-element --test scroll_viewer` | yes | green |
| 11-18-2 | 18 | 8 | CTRL-01, CTRL-02 | T-11-36, T-11-37 | The hide leaves nothing running | integration, pixels | `-p uno-theme-fluent --test scroll_indicators --test flyout_mouse`, with and without `--features compiled` | new, yes | green |
| 11-18-3 | 18 | 8 | CTRL-01 | - | n/a | integration | `-p catalog --test catalog_pages` | yes | green |
| 11-18-4 | 18 | 8 | CTRL-01, CTRL-02 | T-11-41 | A string that does not convert is recorded | integration | `-p uno-theme-fluent --test theme_resource_strings`, both builds, and `-p uno-styling --test theme_resource` | new, yes | green |

*Status: pending, green, red or flaky. Green: the full gate at `8cdb5064` on 2026-12-27 (5563 passed, 0 failed; compiled 381 passed, 0 failed; image-diff, port-status and size pass). The manual checks and the browser job are not part of it.*

## Success Criteria

| Criterion | Tasks |
|---|---|
| 1. Placement | 11-01-1, 11-01-2, 11-04-3, 11-14-1 |
| 2. Themes | 11-04-1, 11-04-2, 11-09-1, 11-14-1, 11-17-1 (ComboBox row) |
| 3. Tooltips | 11-03-1, 11-03-2, 11-08-1 to 11-08-3, 11-16-1, 11-16-2 |
| 4. Context requests | 11-02-1 to 11-02-3, 11-06-1 to 11-06-3, 11-15-1, 11-15-2, 11-17-1 |
| 5. Events | 11-05-1, 11-05-2, 11-07-1 to 11-07-3, 11-10-1, 11-10-2, 11-13-1, 11-13-2 |
| 6. NumberBox and peers | 11-11-1 to 11-11-3, 11-12-1, 11-12-2 |

## Wave 0 Requirements

Existing infrastructure covers all phase requirements. No framework or dependency is added. Each new test file is written by the task that needs it, before the fix, and must fail first (D-04).

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Flyouts, menus and tooltips in a live window | TREE-08, A11Y-02 | The audit saw the gaps in a headless host only | Start the Desktop catalog, page FlyoutsDialogs. Open both flyouts twice, near an edge as well. Change the Windows theme and high contrast while one is open and after it closed. |
| Browser references after the Grid and NavigationView changes | CTRL-01, CTRL-02 | The references are rendered in the browser job of CI, not in a plan | After the merge of wave 7, before CTRL-01 and CTRL-02 are ticked: the browser job passes, with `node tools/wasm/test.mjs catalog --case references`. If an image differs, only the owner may approve it. |
| Composition events with a real IME | CTRL-02 | Tests feed the text input client directly | In the catalog's TextInput page, compose and commit Japanese text, and cancel once. The text must be right; the events have tests. |

They belong to the end-of-phase check, not to a checkpoint in a plan.

## Validation Sign-Off

- [x] All tasks have an automated verify
- [x] No three tasks in a row without one
- [x] Wave 0 covers all missing references
- [x] No watch-mode flags
- [x] Commands are targeted; the full suite is the orchestrator's
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** automated part done 2026-12-27; the browser job of CI and the manual checks are open

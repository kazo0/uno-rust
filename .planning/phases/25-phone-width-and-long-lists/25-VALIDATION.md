---
phase: "25"
slug: "phone-width-and-long-lists"
status: draft
nyquist_compliant: true
wave_0_complete: false
created: "2027-01-01"
---

# Phase 25 — Validation Strategy

> From `25-RESEARCH.md`, "Validation Architecture", with the corrections of the planner. One row for each task.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1 |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | the test binaries that the task names |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |

## Sampling Rate

- **After every task commit:** the commands of the task, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan:** the full suite, `port-status` with the test log, `image-diff --all`, `stub-gate`, `core-purity`, `skia-gate`, `size`, `size-report --check`, the wasm adapter build. Plans 25-03 and 25-05 also run `xaml-check` and the compiled catalog
- **Before `/gsd:verify-work`:** the same on the last code commit, CI green on all systems, one run of the job `page-open`

## Waves and Limits

| Plan | Wave | Start | Size limit, bytes |
|------|------|-------|-------------------|
| 25-01 | 1 | at once | 1,024 |
| 25-02 | 1 | at once | 4,096 |
| 25-03 | 1 | at once | 512 |
| 25-04 | 2 | after phases 15 and 28 | 2,560 |
| 25-05 | 2 | after phases 15 and 28 | 512 |
| 25-06 | 2 | after phases 15 and 28 | 5,120 |
| 25-07 | 2 | after phases 15 and 28 | 4,608 |
| 25-08 | 3 | after 25-04, 25-05, 25-06 | 6,144 |
| 25-09 | 4 | after all | 0 |
| sum | | | 24,576 |

The size on Windows moves in steps of 512 bytes, so each limit is a multiple of 512.

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 25-01-01 | 01 | 1 | CTRL-07 | T-25-01, T-25-02 | The work of the registry grows with the number of controls, not with its square; a dead entry is never found | unit, integration | `cargo test -p uno-element --test namescope_cost --test namescope` | no, Task 1 makes it | pending |
| 25-01-02 | 01 | 1 | CTRL-07 | T-25-03 | A limit that is no number, infinite, zero or below is an error | unit, program | `cargo test -p catalog --test page_open`; `cargo run --release -p catalog --example page_open -- --check` without a limit (0), with a small one (1) and with a wrong file (2) | no, Task 2 makes it | pending |
| 25-01-03 | 01 | 1 | CTRL-07 | T-25-04, T-25-SC | The job has `contents: read` and no secret | check, workspace | greps on `ci.yml` (plan); all checks at the end of a plan | no, Task 3 makes the job | pending |
| 25-02-01 | 02 | 1 | CTRL-07 | T-25-06 | One state for each group; no look for a list that is read only | integration, pixels | `cargo test -p uno-element --test list_view_item_states`; two tests in `lists_fluent` | no, Task 1 makes it | pending |
| 25-02-02 | 02 | 1 | CTRL-07 | T-25-06 | | pixels | tests in `list_view_item_states` and `lists_fluent` (plan) | no, Task 2 makes them | pending |
| 25-02-03 | 02 | 1 | CTRL-07 | T-25-05, T-25-06, T-25-SC | A timer of an item that is gone or reused does nothing | integration, workspace | thirteen ported and seven own tests by name (plan); all checks at the end of a plan | no, Task 3 makes them | pending |
| 25-03-01 | 03 | 1 | CTRL-06 | T-25-07 | A state whose target is missing costs its setter, not the page | integration | `cargo test -p uno-xaml`; `cargo test -p catalog --test phone_width`, also with `--features compiled` | no, Task 1 makes it | pending |
| 25-03-02 | 03 | 1 | CTRL-06 | T-25-07, T-25-08 | Generated pages equal their source | integration, pixels | `cargo test -p catalog --test phone_width --test goldens_catalog` in both builds; `cargo xtask xaml-check`; `image-diff --compare-dirs`; `cmp` of the shell with FlyoutsDialogs | no, Task 2 makes the cases | pending |
| 25-03-03 | 03 | 1 | CTRL-06, CTRL-07 | T-25-SC | | integration, workspace | `cargo test -p catalog --test catalog_a11y`; all checks at the end of a plan | yes, cases new | pending |
| 25-04-01 | 04 | 2 | CTRL-06, CTRL-07 | T-25-09, T-25-10 | At most one extra walk in a frame; a note keeps no element alive | integration | `cargo test -p uno-element --test effective_viewport --test layout_limits`; `cargo test -p uno-theme-fluent --test navigation_phone` | no, Task 1 makes them | pending |
| 25-04-02 | 04 | 2 | CTRL-07 | T-25-09, T-25-SC | | integration, workspace | ten ported tests in `effective_viewport` (plan); all checks at the end of a plan | no, Task 2 makes them | pending |
| 25-05-01 | 05 | 2 | CTRL-06 | T-25-11 | A name is found in its own component only | integration, compiler | `cargo test -p uno-element --test namescope`; `cargo test -p uno-xamlc`; `cargo test -p uno-xaml --test loader`; `cargo xtask xaml-check` | no, Task 1 makes the cases | pending |
| 25-05-02 | 05 | 2 | CTRL-06 | T-25-12, T-25-SC | Reused containers do not make a layout cycle | integration, workspace | `cargo test -p uno-element --test size_changed_on_enter --test commands --test flyouts`; all checks at the end of a plan | no, Task 2 makes it | pending |
| 25-06-01 | 06 | 2 | CTRL-06 | T-25-13 | A click on the arrow runs no action of the item | integration | tests in `navigation_view` and `navigation_fluent` (plan) | yes, cases new | pending |
| 25-06-02 | 06 | 2 | CTRL-06 | T-25-14, T-25-SC | A source that holds itself does not hang the search | integration, workspace | tests in `navigation_view` and `navigation_fluent` (plan); all checks at the end of a plan | yes, cases new | pending |
| 25-07-01 | 07 | 2 | CTRL-07 | T-25-15 | Fewer than 30 of 500 items are made | integration | tests in `lists_fluent` (plan), loader and `--features compiled`; four in `dropdowns` | yes, cases new | pending |
| 25-07-02 | 07 | 2 | CTRL-07 | T-25-15 | An index is checked against the count before scrolling | integration | tests in `lists_fluent` (plan), both builds; `cargo test -p uno-element --test dropdowns --test combo_box_editable` | yes, cases new | pending |
| 25-07-03 | 07 | 2 | CTRL-07 | T-25-16, T-25-17, T-25-SC | No height makes all items; items may change while the list is open | integration, workspace | tests in `lists_fluent` (plan), both builds; all checks at the end of a plan | yes, cases new | pending |
| 25-08-01 | 08 | 3 | CTRL-06 | T-25-18, T-25-20 | Only an item of this menu is invoked; a late callback for an item that is gone does nothing | integration | tests in `navigation_fluent` and `navigation_view` (plan) | yes, cases new | pending |
| 25-08-02 | 08 | 3 | CTRL-06 | T-25-18, T-25-19, T-25-SC | The items may change while the flyout is open | integration, workspace | tests in `navigation_fluent` (plan); all checks at the end of a plan | yes, cases new | pending |
| 25-09-01 | 09 | 4 | CTRL-06, CTRL-07 | T-25-SC | No package, golden or budget changed in the phase | workspace | all checks at the end of a plan, with the size of the phase | yes | pending |
| 25-09-02 | 09 | 4 | CTRL-06, CTRL-07 | T-25-22 | No name of a person or a PC in the list | check | greps on `25-OWNER-CHECKS.md` (plan) | no, Task 2 makes it | pending |
| 25-09-03 | 09 | 4 | CTRL-06, CTRL-07 | T-25-21 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 2 makes the list | pending |

## Decisions and the plans that carry them

| Decision | Plans | Decision | Plans |
|---|---|---|---|
| D-01 | 25-03, 25-06 | D-09 | 25-01, 25-09 |
| D-02 | 25-01, 25-09 | D-10 | 25-02 |
| D-03 | 25-07 | D-11 | 25-06, 25-08 |
| D-04 | 25-01 | D-12 | all; 25-04 to 25-08 wait |
| D-05 | 25-04 | D-90, D-91 | all |
| D-06 | 25-05 | D-92 | all with code |
| D-07 | 25-03 | D-93 | 25-09 |
| D-08 | 25-03, 25-09 | D-94 | 25-01 to 25-08 |

## Success criteria of the roadmap

| Criterion | Proven by |
|---|---|
| 1, title and menu button at 360, 390 and 412 px | 25-03 Task 1, 25-06 Task 1 (a long PaneTitle) |
| 2, nested items, arrow, states in an inline UserControl | 25-06, 25-08, 25-05 Task 1 |
| 3, ComboBox, zoomed page, looks of list items | 25-07, 25-04 Task 2, 25-02 |
| 4, time of each page in CI | 25-01; it compares from the day the owner sets the number |
| 5, a person goes through all pages | 25-09 Task 3, only the owner |

## Wave 0 Requirements

- [ ] `crates/uno-element/tests/namescope_cost.rs` and the counter that it reads (25-01)
- [ ] `apps/catalog/tests/page_open.rs` (25-01)
- [ ] `crates/uno-element/tests/list_view_item_states.rs` (25-02)
- [ ] `apps/catalog/tests/phone_width.rs`, all pages at three widths (25-03)
- [ ] `crates/uno-theme-fluent/tests/navigation_phone.rs` (25-04)
- [ ] `crates/uno-element/tests/size_changed_on_enter.rs` (25-05)

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Every page is usable in a narrow window or on a phone | CTRL-06 | Needs eyes and a hand | `25-OWNER-CHECKS.md` of plan 25-09 |
| The number for the time to open a page | CTRL-07 | The number is the owner's (D-02) | `25-OWNER-CHECKS.md`, point 1 |

**Approval:** pending

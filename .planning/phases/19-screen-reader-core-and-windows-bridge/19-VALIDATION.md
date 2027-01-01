---
phase: "19"
slug: "screen-reader-core-and-windows-bridge"
status: draft
nyquist_compliant: true
wave_0_complete: false
created: "2027-01-01"
---

# Phase 19 — Validation Strategy

> From `19-RESEARCH.md`, "Validation Architecture", and the plans 19-01 to 19-14. The client in CI is PowerShell (D-14), not Rust as the research had it.

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test`, Rust 1.100.1; for the client Windows PowerShell 5.1, which each Windows has |
| **Config file** | none; set `UNO_SKIA_LIB` or run `tools/fetch-skia.ps1` |
| **Quick run command** | `cargo test -p uno-accessibility` |
| **Full suite command** | `cargo test --workspace --no-fail-fast` |

## Sampling Rate

- **After every task commit:** the command of the task, and `cargo clippy -p <crate> --all-targets -- -D warnings`
- **After every plan:** the full suite, `port-status` with the test log, `cargo xtask stub-gate`, `core-purity`, `skia-gate`, `size`
- **Before `/gsd:verify-work`:** `cargo xtask image-diff --all`, the wasm build, CI green on all systems, and in the log of `tests (windows-latest)` the lines `test client_<case> ... ok` for the 19 cases of 19-08. CI runs without `--nocapture`, so the `UIA_OK` lines of the client do not show there; the tests check them

## Per-Task Verification Map

"Ends" = clippy, all tests, `port-status` with the test log, the gates, and `cargo xtask size`.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 19-01-01 | 01 | 1 | A11Y-04 | T-19-10, T-19-11, T-19-12 | No peer is dropped while the map is borrowed; a used address never finds another element | unit, integration | `cargo test -p uno-element --lib framework_element_automation_peer`; `--test automation --test automation_popups --test automation_tier2 --test host_driver`; `cargo test -p uno-theme-fluent --test control_release` | yes, cases new | pending |
| 19-01-02 | 01 | 1 | A11Y-05 | T-19-13 | Nothing is built or logged without a listener | integration | `cargo test -p uno-element --test automation --test layout_controls` | yes, cases new | pending |
| 19-01-03 | 01 | 1 | A11Y-04 | T-19-13, T-19-SC | InfoBar and Expander make no peer without a listener | integration, workspace | `cargo test -p uno-element --test layout_controls --test automation`; ends; the wasm adapter build | yes, cases new | pending |
| 19-02-01 | 02 | 1 | A11Y-04 | T-19-14 | Asking for a place makes no container | integration | `cargo test -p uno-element --test automation_sets --test selectors --test automation` | no, Task 1 makes it | pending |
| 19-02-02 | 02 | 1 | A11Y-04 | T-19-14 | The same | integration | `cargo test -p uno-element --test automation_sets --test tab_view --test dropdowns` | no, Task 1 makes it | pending |
| 19-02-03 | 02 | 1 | A11Y-04 | T-19-15, T-19-SC | Asking twice sets nothing the second time | integration, workspace | `cargo test -p uno-element --test automation_sets --test commands`; ends; the wasm adapter build | no, Task 1 makes it | pending |
| 19-03-01 | 03 | 1 | A11Y-04 | T-19-01, T-19-04, T-19-05, T-19-SC | A wrong tree is not given out; an old id reaches nobody | end to end, headless; the adapter on Windows | `cargo test -p uno-accessibility --test tree`; `git grep` for the packages that D-14 keeps out, also in the table form | no, Task 1 makes it | pending |
| 19-03-02 | 03 | 1 | A11Y-04 | T-19-02, T-19-06 | A password box gives only what its peer gives; a NaN is left out | unit, headless | `cargo test -p uno-accessibility --test roles --test tree` | no, Task 2 makes it | pending |
| 19-03-03 | 03 | 1 | A11Y-04 | T-19-01, T-19-03, T-19-SC | No text of the app in a fault; each rule has a wrong tree | headless, workspace | `cargo test -p uno-accessibility`; `cargo tree -p hello`; ends | no, Task 3 makes it | pending |
| 19-04-01 | 04 | 2 | A11Y-04 | T-19-20, T-19-25 | No borrow is held while a handler runs | headless | `cargo test -p uno-accessibility --test actions` | no, Task 1 makes it | pending |
| 19-04-02 | 04 | 2 | A11Y-04 | T-19-22, T-19-23 | Wrong data, NaN and a text over the limit change nothing | headless | `cargo test -p uno-accessibility --test actions` | no, Task 1 makes it | pending |
| 19-04-03 | 04 | 2 | A11Y-04 | T-19-20, T-19-21, T-19-22, T-19-24, T-19-SC | Hidden, disabled, dead and behind a dialog refuse; 10,000 random requests end nothing; nothing is logged | headless, workspace | `cargo test -p uno-accessibility`; ends | no, Task 1 makes it | pending |
| 19-05-01 | 05 | 2 | A11Y-04 | T-19-30 | An id never names two rows | headless | `cargo test -p uno-accessibility --test lists --test tree` | no, Task 1 makes it | pending |
| 19-05-02 | 05 | 2 | A11Y-04 | T-19-31, T-19-34, T-19-85 | At most ten trees in a second; a refused first tree is tried again, ten times at most; a dropped tree gets no event | unit, headless | `cargo test -p uno-accessibility --lib`; `--test schedule --test tree`; `git grep` for a clock | no, Task 2 makes them | pending |
| 19-05-03 | 05 | 2 | A11Y-05 | T-19-32, T-19-33, T-19-SC | 16 messages wait; no value of a property is kept | headless, workspace | `cargo test -p uno-accessibility`; ends | no, Task 3 makes it | pending |
| 19-06-01 | 06 | 3 | A11Y-04, A11Y-05 | T-19-42, T-19-43, T-19-44 | Wrong runs are not given out; a wrong index changes nothing | headless; the adapter on Windows | `cargo test -p uno-accessibility --test text --test check --test lists --test actions --test schedule` | no, Task 1 makes it | pending |
| 19-06-02 | 06 | 3 | A11Y-05 | T-19-40, T-19-41, T-19-45, T-19-SC | The marked word is in no string after 12 steps | headless, workspace | `cargo test -p uno-accessibility`; `cargo test -p catalog --test accessibility_tree`; ends | no, Task 1 makes it | pending |
| 19-07-01 | 07 | 5 | A11Y-05 | T-19-52, T-19-56, T-19-SC | An action runs only on the UI thread; the window is hidden until the adapter answers | end to end with a window message; child processes with the real loop | `cargo test -p uno-host-win32 --features accessibility --lib accessibility`; `cargo test -p catalog --test accessibility_win32`; `cargo tree -p catalog`; `cargo tree -p hello` | no, Task 1 makes them | pending |
| 19-07-02 | 07 | 5 | A11Y-05 | T-19-50, T-19-51, T-19-53, T-19-55, T-19-84 | Questions and focus changes inside a handler are not lost; 300 actions and the end of the window end nothing; a silent reader is one log line without text | window; child processes | `cargo test -p uno-host-win32 --features accessibility`; `cargo test -p catalog --test accessibility_win32`; `cargo test -p uno-host-win32`; `cargo clippy -p uno-host-win32 --all-targets -- -D warnings` | no, Task 1 makes them | pending |
| 19-07-03 | 07 | 5 | A11Y-04 | T-19-54, T-19-SC | The README says what is missing without the feature | check, measured, workspace | `grep` for the sentence and the size; ends; `cargo xtask image-diff --all` | yes | pending |
| 19-08-01 | 08 | 6 | A11Y-04, A11Y-05 | T-19-63, T-19-64 | A case that could not run is red | window, foreign client | `cargo test -p catalog --test uia_win32 -- --nocapture`, last line `UIA_OK pages 11`; one place in the script waits | no, Task 1 makes it | pending |
| 19-08-02 | 08 | 6 | A11Y-04, A11Y-05 | T-19-61 | The client sees no password | window, foreign client | `cargo test -p catalog --test uia_win32 -- --nocapture` | no, Task 1 makes it | pending |
| 19-08-03 | 08 | 6 | A11Y-05 | T-19-60, T-19-62, T-19-SC | Reading during a resize and during the end hangs nothing; keys go only to our window | window, foreign client, workspace | the same file ten times in a row; ends; the 19 names `client_...` as passing tests in target/test.log; `git grep` for the packages that D-14 keeps out | no, Task 1 makes it | pending |
| 19-09-01 | 09 | 3 | A11Y-04 | T-19-SC | None of its own | headless, tracker | `cargo test -p uno-accessibility --test upstream`; `git grep` for the old id in the tracker | no, Task 1 makes it | pending |
| 19-09-02 | 09 | 3 | A11Y-05 | T-19-70, T-19-72 | The record has no recipe | check, workspace | `grep` for the record; ends | no, Task 2 makes it | pending |
| 19-10-01 | 10 | 2 | A11Y-04 | T-19-80, T-19-81 | Tab and combo box make no peer without a listener, and the right listener still hears them | integration | `cargo test -p uno-element --test automation_on_demand --test tab_view --test dropdowns` | no, Task 1 makes it | pending |
| 19-10-02 | 10 | 2 | A11Y-04 | T-19-80, T-19-SC | A new place that makes a peer without asking is red | source test, workspace | `cargo test -p uno-element --test automation_on_demand`; ends; the wasm adapter build | no, Task 1 makes it | pending |
| 19-11-01 | 11 | 2 | A11Y-04 | T-19-82 | No page and no popup gives a tree that AccessKit refuses | headless; the adapter on Windows | `cargo test -p catalog --test accessibility_tree -- --nocapture`; `cargo test -p uno-accessibility` | no, Task 1 makes it | pending |
| 19-11-02 | 11 | 2 | A11Y-04 | T-19-SC | Licence and approval are in the repo; hello has no AccessKit | check, workspace | `grep` in NOTICE and TOOLCHAIN.md; `cargo tree -p hello`; ends | yes | pending |
| 19-12-01 | 12 | 4 | A11Y-04 | T-19-35 | No peer without a reader, except the header of an Expander | headless | `cargo test -p uno-accessibility --test cost` | no, Task 1 makes it | pending |
| 19-12-02 | 12 | 4 | A11Y-04 | T-19-86, T-19-SC | Each peer is asked once in a build | headless, measured, workspace | `cargo test -p uno-accessibility`; `cargo test -p uno-accessibility --release --test cost -- --ignored --nocapture`; ends | no, Task 1 makes it | pending |
| 19-13-01 | 13 | 1 | A11Y-05 | T-19-83, T-19-87 | The question for the text of a password box has no answer | unit, integration | `cargo test -p uno-element --lib text_snapshot`; `--test text_input --test text_block` | no, Task 1 makes it | pending |
| 19-13-02 | 13 | 1 | A11Y-05 | T-19-SC | None of its own | integration, tracker, workspace | `cargo test -p uno-element --test text_block_automation`; ends; the wasm adapter build | yes, cases new | pending |
| 19-14-01 | 14 | 7 | A11Y-05 | T-19-SC | None of its own | check, workspace | `grep` for the pages and the link; ends; `cargo xtask size-report --check`; `cargo xtask image-diff --all`; the wasm adapter build | no, Task 1 makes it | pending |
| 19-14-02 | 14 | 7 | A11Y-05 | T-19-71 | Only the owner's own answer is recorded | person | none: `checkpoint:human-verify`, gate `blocking-human` | no, Task 1 makes the list | pending |

## Wave 0 Requirements

No framework has to be installed. Each helper is made by the first task that needs it:

- [ ] `crates/uno-accessibility/tests/support/mod.rs`: show content, build a tree, find a node, hand a tree to the adapter (19-03 Task 1)
- [ ] `FrameworkElementAutomationPeer::peer_count` (19-01 Task 1)
- [ ] `apps/catalog/tests/accessibility_win32.rs`: a target without a harness that starts itself once for each scenario, because winit allows one event loop in a process (19-07 Task 1)
- [ ] `tools/uia/client.ps1` with `Wait-Until`, and the Rust side that ends both programs (19-08 Task 1)

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| What Narrator says on the 11 pages, in flyouts, menus and the dialog, at the caret, for a message and for a place in a list | A11Y-05 | Nobody but a person hears it, and no interface tells what it said | 19-14 Task 2, `19-OWNER-CHECKS.md` |
| The frame of Narrator at 150 % | A11Y-05 | The CI machine has 100 %; the headless tests check the numbers at 150 % | the same, point 7 |

## Not proven by any test

| What | Why | Where it is written down |
|---|---|---|
| A `SetValue` with a broken text, and an error of UI Automation while an event is raised, do not end the app | They do end it, inside AccessKit | `tracking/deviations/19-09-clients-can-end-the-app.md` |
| AccessKit never fails for a tree that our checker takes | The adapter is asked in tests with all pages and the texts of 19-06; the checker has the rules that we found in its source | 19-03, 19-06, 19-11 |
| Narrator goes past the last row that was made | Only heard by a person | `19-OWNER-CHECKS.md` |

**Approval:** pending

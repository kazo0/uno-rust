---
phase: 09-xaml-compiler-and-theme-trimming
plan: "23"
subsystem: catalog
tags: [catalog, events, code-behind, size, goldens, security, validation]
requires:
  - phase: "09-19"
    provides: EventConnector, load_component_with_events and XamlReader::load_into_with_events
  - phase: "09-17"
    provides: compiled_popups and the by-use theme fixes
  - phase: "09-22"
    provides: x:Bind on Loading
provides:
  - Checked="OnChoiceChecked" on the Settings page, connected by generated code and by the loader
  - Final theme size record and one full gate run of the finished phase
  - Phase security, validation and deferred records for all 26 plans
affects: ["10"]
actuals:
  tokens: 18176
  tasks: 3
  commits: 5
  plan_head_before: dbfdbbf46a8788739400dd01b6b5a376da1d36d4
  plan_head_after: ea095c21940245046e8daae9df8737a8e7eec3ea
tech-stack:
  added: []
  patterns:
    - One shared handler function, reached from code-behind in the compiled build and from a connector in the loader build
key-files:
  created:
    - apps/catalog/pages/Settings.xaml.rs
  modified:
    - apps/catalog/pages/Settings.xaml
    - apps/catalog/src/settings.rs
    - apps/catalog/src/pages.rs
    - apps/catalog/src/generated/settings.rs
    - apps/catalog/tests/catalog_pages.rs
    - apps/catalog/tests/compiled_reachability.rs
    - apps/catalog/tests/compiled_theme_flip.rs
    - apps/catalog/tests/compiled_popups.rs
    - crates/uno-theme-fluent/tests/generic_system_resources.rs
    - tools/xtask/src/xaml_gen.rs
    - baseline/theme-size-09.json
key-decisions:
  - The handler finds its choice from the sender's Name, so both builds call the same function.
  - The connector stays in settings.rs, and the plan's add_handler check now covers settings::wire only (orchestrator decision).
requirements-completed: [XAML-05, XAML-06, BIND-03]
coverage:
  - id: D1
    description: The compiled catalog applies the Settings choices through generated event wiring, and opening the page applies nothing
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "apps/catalog/tests/compiled_reachability.rs#the_compiled_settings_page_applies_its_choices_and_nothing_when_it_opens"
        status: pass
    human_judgment: false
  - id: D2
    description: The loader build handles the same attribute and refuses any other handler name with a position
    requirement: XAML-06
    verification:
      - kind: integration
        ref: "apps/catalog/tests/catalog_pages.rs#settings_page_radio_buttons_apply_the_settings, #opening_the_settings_page_applies_nothing"
        status: pass
      - kind: unit
        ref: "apps/catalog/src/settings.rs#a_page_may_name_only_the_settings_handler"
        status: pass
    human_judgment: false
  - id: D3
    description: Every phase gate passes on one clean commit, with no reference, policy, threshold or budget changed
    verification:
      - kind: integration
        ref: "The table under Verification, at e6f2b28c"
        status: pass
    human_judgment: false
  - id: D4
    description: The browser catalog handles the attribute through the loader build
    verification: []
    human_judgment: true
    rationale: Only the wasm-browser CI job runs it, and nothing was pushed.
duration: 35 min
completed: 2026-12-26
status: complete
---

# Phase 9 Plan 23: Catalog Event Attribute and Final Evidence Summary

**The Settings page names its handler in XAML, and choosing a theme or a text scale works in the compiled and in the loader build. Every Phase 9 gate that can run on this PC passes on one clean commit, `e6f2b28c`.**

## Open

- **Browser catalog:** not checked. Only the `wasm-browser` CI job runs it, and nothing was pushed.
- **T-9-08 (medium) and T-9-34 (low):** still open, below the blocking severity. Only the owner can accept them or ask for a lint.
- **x:Bind edit lost when its page leaves the tree (09-26):** now in `deferred-items.md`. The owner has to schedule it.

## Implementation

- The six radio buttons have `Checked="OnChoiceChecked"`. Nothing else in the file changed.
- `settings::choice_checked` finds the choice from the sender's `Name` and skips a setting that is already current.
- **Compiled build:** generated code calls `on_choice_checked` in `pages/Settings.xaml.rs`, which calls that function.
- **Loader build:** `settings::connect_event` connects the same function and returns false for every other name.
- `settings::wire` only checks the two buttons of the current settings. It adds no handler.

## Test-first record

With the handlers removed from `wire` and no attribute yet, both builds failed because the choice was not applied:

| Test | Failure |
|---|---|
| `settings_page_radio_buttons_apply_the_settings` (loader) | the theme was Light, not Dark |
| `the_compiled_settings_page_applies_its_choices_and_nothing_when_it_opens` | the theme was Dark, not Light |

Two behaviours could not fail that way. Each was proved by breaking the code for one run:

| Behaviour | Temporary change | Failure |
|---|---|---|
| Opening the page applies nothing | no check for an unchanged setting | text scale 1.5, not 1.25, in both builds |
| Other handler names are refused | the connector accepts any name | the page loaded |

The refusal test first expected column 91, which was a miscount. It now computes the column.

## Tests changed

- **New:** the two tests named above for opening the page and for the compiled build, and the connector test in `settings.rs`, which runs in every test binary that mounts that file.
- **Edited:** `compiled_theme_flip.rs`, `compiled_popups.rs` and `generic_system_resources.rs` load the pages with the connector. The last one now loads into a Page it creates. No assertion changed.

## Sizes

| Catalog build | Before the gap closure | Record before this plan (09-21) | Final record |
|---|---|---|---|
| Theme units by use | 10,704,384 bytes (58 units) | 10,621,952 (59) | 10,624,512 (59) |
| Whole theme | 11,198,976 bytes (112 units) | 11,095,552 (112) | 11,099,136 (112) |

The by-use build is 474,624 bytes smaller than the whole-theme build. `hello` is 6,793,216 bytes, with a limit of 7,119,974.

## Verification

Everything ran at `e6f2b28c` with a clean tree. The later commits change only planning files. `api-gen check` ran after them.

| Check | Result |
|---|---|
| `cargo xtask size-report --check`, `cargo xtask size` | exit 0 each |
| Golden renders: headless, hello, catalog loader, catalog compiled | exit 0; 9, 2, 14 and 14 passed; 84 candidates and 65 compiled ones |
| Compiled renders against loader renders | exit 0: 65 images compared, 0 failed |
| `cargo xtask image-diff --all` against the Uno goldens | exit 0: 84 images compared, 0 failed |
| Full workspace suite with doc tests | exit 0: 5,019 passed, 0 failed, 1 ignored, none flaky |
| `port-status --check` with that log and phases 1 to 9 closed | exit 0 |
| `compiled_theme_flip`, `compiled_reachability`, `compiled_popups` | exit 0: 11 passed |
| `cargo test -p uno-theme-fluent --features compiled` | exit 0: 185 passed |
| `whole-theme` variants, not in CI: `theme_units`, `compiled_reachability` | exit 0: 22 and 6 passed |
| `xaml-check`, `stub-gate`, `core-purity`, `xaml-strict` | exit 0 each |
| `skia-gate`, `template-contract --check`, `corpus-unknowns --check`, `capi-header-check`, `api-gen check` | exit 0 each |
| Clippy with `-D warnings`: workspace, and the catalog with `compiled` | exit 0 each |
| Diff of goldens, browser references, image policies, size budget and `Cargo.lock` since `e40ea090` | empty |

The suite ran through the orchestrator's script, which runs the same test binaries side by side. `port-status` read its log.

**Not run here:** the browser job, any Emscripten build of the changed loader path, the size canary, the Miri job, the C ABI harness and its readiness gate, and Linux.

## Phase records

- **09-SECURITY.md:** 64 threats: 60 closed, 2 accepted by their own plans (T-9-05, T-9-52) and 2 open below the blocking severity. `threats_open` is 0 and the status is `verified`. The new audit-trail row says that this was not an independent audit.
- **09-VALIDATION.md:** rows for 09-17 to 09-26, and CI results for the older ones. The sign-off and the status are left to the validate step.
- **deferred-items.md:** the x:Bind edit from 09-26, the event timing difference from 09-19, and the items this gap closure left out.

## Commits

1. `18165705` test: failing tests, handlers removed from `wire`
2. `d3c1c28e` feat: the event attribute in both builds (Task 1)
3. `d6ab9dde` docs: the corrected check in the plan
4. `e6f2b28c` chore: the final size record (Task 2)
5. `ea095c21` docs: the phase records (Task 3)

## Deviations from Plan

**1. A check in the plan was wrong and was corrected.** Task 1 required no `add_handler` in `settings.rs`, but the connector the plan puts there has to add the handler. The count was 1, so work stopped after Task 1. The orchestrator decided that the check covers `settings::wire` only, 0 now and 1 before, and expects exactly 1 in the file. This was not an owner approval, and the code did not change. Task 1 had been committed before the stop.

**2. One more deferred item than planned:** the event timing difference that 09-19 found but could not fix.

**3. Validation rows for this plan too.** The plan's text asks for 09-17 to 09-26, and its check includes 09-23.

## Known Stubs

None. No new threat surface.

## Self-Check: PASSED

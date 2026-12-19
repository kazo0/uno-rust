---
phase: 07-controls-wave-1-primitives-scrolling-and-items-machinery
plan: 02
subsystem: ui
tags: [template-contract, fluent-theme, xtask, ci, ctrl-04]

requires:
  - phase: 06-xaml-loader-fluent-theme-and-readiness-gate
    provides: embedded Fluent corpus (`uno-theme-fluent::install()`), 06-09 Button-specific `template_contract.rs`, `crates/uno-element/src/button.rs`
provides:
  - data-driven template-contract suite over `crates/uno-theme-fluent/tests/contract/*.json`
  - `Button.json` as the first contract data file (parts, CommonStates, focus style_setters, cites)
  - `cargo xtask template-contract --extract <Control>` (local, pinned git blobs) and `--check` (CI shape gate)
  - `docs/porting/control-module.md` per-control checklist and the CI `template-contract --check` step
affects: [phase-07 controls, phase-08 controls, control catalog]

actuals:
  tokens: 37711
  tasks: 3
  commits: 3
  plan_head_before: 603332a57fecdcda7d12c6fc314da31c7c8de3c0
  plan_head_after: d8b97e07b8f51859c1b1f92a413e3f9a26a67400

tech-stack:
  added: []
  patterns:
    - "contract JSON per control: type, style_key, framework_keys, parts[], states[], style_setters[], notes; every entry carries a `winui@14364e6c <path>:<line>` or `uno@2644c82a6f <path>:<line>` cite"
    - "template-contract --extract/--check split mirrors port-status --capture/--check: upstream reads are local-only via git show <pin>:<path>, CI checks JSON shape only"
    - "suite collects every per-file failure and reports them together, naming the contract file"

key-files:
  created:
    - crates/uno-theme-fluent/tests/contract/Button.json
    - tools/xtask/src/template_contract.rs
    - docs/porting/control-module.md
  modified:
    - crates/uno-theme-fluent/tests/template_contract.rs
    - crates/uno-theme-fluent/Cargo.toml
    - Cargo.lock
    - tools/xtask/src/main.rs
    - .github/workflows/ci.yml

key-decisions:
  - "Contract JSON carries an optional `framework_keys` list to preserve 06-09's unresolved-theme-key assertion"
  - "State-change check cycles from the last listed state so an empty default state (Normal) is compared against a state that set values"
  - "Button's ContentPresenter part is cited from Uno's Fluent XAML (`:173`): Button_Partial.cpp does not look the part up in C++, it exists only in the template"
  - "serde_json and uno-anim added as dev-dependencies of uno-theme-fluent (already pinned workspace crates; no new external dependency)"

patterns-established:
  - "Adding a control's template contract is adding one JSON file under tests/contract/; no Rust edit, so control plans never collide on the suite"
  - "Per-control checklist: module header, family vtables, on_create_automation_peer slot + peer location, TemplateSettings via set_value_internal, parts via get_template_child, GoToState names, Phase 5 input seams, contract JSON, port-status capture, deviations"

requirements-completed: [CTRL-04]

coverage:
  - id: D1
    description: "Data-driven template-contract suite: discovers tests/contract/*.json, activates the type, applies its real Fluent style, asserts parts/types, states in groups, state changes, style setters; vacuous or uncited contracts fail"
    requirement: CTRL-04
    verification:
      - kind: integration
        ref: "cargo test -p uno-theme-fluent --test template_contract"
        status: pass
    human_judgment: false
  - id: D2
    description: "cargo xtask template-contract --extract <Control> (pinned git show sources, one-sided name flags) and --check (CI schema validation, exit 1 with `path: problem`)"
    requirement: CTRL-04
    verification:
      - kind: unit
        ref: "cargo test -p xtask template_contract"
        status: pass
      - kind: other
        ref: "cargo xtask template-contract --check"
        status: pass
    human_judgment: false
  - id: D3
    description: "docs/porting/control-module.md checklist and CI `cargo xtask template-contract --check` step next to the stub gate"
    requirement: CTRL-04
    verification:
      - kind: other
        ref: "grep acceptance checks: template-contract --check in ci.yml (1); checklist keywords (7); cargo xtask template-contract --check exits 0"
        status: pass
    human_judgment: false

duration: 3min
completed: 2026-12-19
status: complete
---

# Phase 07 Plan 02: Data-driven template-contract suite and control-module checklist Summary

**The Button-specific template-contract test became a JSON-driven suite over `tests/contract/*.json`, with a local `xtask template-contract --extract/--check` tool, a CI shape gate and the per-control module checklist every Phase 7/8 control plan follows.**

## Performance

- **Duration:** 3 min
- **Started:** 2026-12-19T06:41:05Z
- **Completed:** 2026-12-19T06:44:02Z
- **Tasks:** 3
- **Files modified:** 8

## Accomplishments

- `crates/uno-theme-fluent/tests/template_contract.rs` now discovers every `tests/contract/*.json`, activates the named type, applies its real Fluent style from the embedded corpus, and asserts parts exist with their type, listed states exist in their `VisualStateGroup`, going to each state changes at least one setter/storyboard target value, the style targets the type and is the implicit style's base, its setters resolve with only the listed framework keys unresolved, and `style_setters` hold their expected values. Failures are collected per file and reported together naming the JSON file.
- `tests/contract/Button.json` is the first contract data file (ContentPresenter part, CommonStates Normal/PointerOver/Pressed/Disabled, UseSystemFocusVisuals and FocusVisualMargin `style_setters`, `framework_keys`), each entry cited to `winui@14364e6c` or `uno@2644c82a6f`; the pointer-driven Button state test from 06-09 is kept.
- `cargo xtask template-contract --extract <Control> [--winui DIR] [--uno DIR] [--core <path>]` reads the pinned C++ and Fluent XAML through `git show <pin>:<path>`, prints candidate parts/states with line citations and flags names present in only one source; `--check` validates every contract's shape for CI without reading upstream clones; unknown arguments exit 3.
- `docs/porting/control-module.md` records the per-control checklist (module header, family vtables, `on_create_automation_peer` slot and peer file location, `TemplateSettings` via `set_value_internal`, exact part names via `get_template_child`, `GoToState` names, Phase 5 input/focus seams, contract JSON, `port-status --capture`, deviations) and CI runs `cargo xtask template-contract --check` next to the stub gate.

## Task Commits

1. **Task 1: Tracer — Button contract moves into `contract/Button.json` and the suite runs it from data** - `d24bcf1` (test)
2. **Task 2: `cargo xtask template-contract --extract <Control>` and `--check`** - `5364c58` (feat)
3. **Task 3: Per-control module checklist and CI wiring** - `d8b97e0` (docs)

**Plan metadata:** (this SUMMARY commit)

## Files Created/Modified

- `crates/uno-theme-fluent/tests/template_contract.rs` — data-driven suite over `tests/contract/*.json` plus the kept Button pointer-input state test
- `crates/uno-theme-fluent/tests/contract/Button.json` — first contract data file
- `crates/uno-theme-fluent/Cargo.toml`, `Cargo.lock` — `serde_json` and `uno-anim` dev-dependencies (workspace crates already pinned)
- `tools/xtask/src/template_contract.rs` — `--extract`/`--check` tool and unit tests
- `tools/xtask/src/main.rs` — `template-contract` dispatch arm and usage text
- `docs/porting/control-module.md` — per-control module checklist
- `.github/workflows/ci.yml` — `cargo xtask template-contract --check` step

## Decisions Made

- Kept 06-09's unresolved-theme-key assertion by making `framework_keys` an optional contract field.
- The state-change check pre-applies the last listed state so the first (empty `Normal`) state is compared against a state that set values; single-state groups compare against the base state.
- Button's `ContentPresenter` part is cited from Uno's Fluent XAML (`Button_themeresources.xaml:173`) because `Button_Partial.cpp` never looks the part up in C++; the contract schema accepts either cite prefix.
- `serde_json` and `uno-anim` were added as dev-dependencies of `uno-theme-fluent` (already pinned workspace members; no new external crate) so the suite can parse JSON and walk storyboard timelines.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Added workspace crates to `uno-theme-fluent` dev-dependencies**
- **Found during:** Task 1 (data-driven contract suite)
- **Issue:** The suite had to parse contract JSON and inspect storyboard timelines; `uno-theme-fluent` had neither `serde_json` nor `uno-anim` in `[dev-dependencies]`.
- **Fix:** Added `serde_json.workspace = true` and `uno-anim.workspace = true` to `crates/uno-theme-fluent/Cargo.toml` (both already workspace-pinned; `Cargo.lock` gained the dependency edges only).
- **Files modified:** `crates/uno-theme-fluent/Cargo.toml`, `Cargo.lock`
- **Verification:** `cargo test -p uno-theme-fluent --test template_contract` passes; no new external crate added (D-18 respected).
- **Committed in:** `d24bcf1` (Task 1 commit)

---

**Total deviations:** 1 auto-fixed (1 blocking)
**Impact on plan:** No scope change; only the test crate's dev-dependency edges changed.

## Issues Encountered

None — the 06-09 Fluent corpus, `Button`, VSM and activation seams were present and worked as the plan expected.

## User Setup Required

None - no external service configuration required.

## Threat Flags

None. Threat mitigations in the plan's register are satisfied: `--extract` reads only `git show <pin>:<path>` blobs (T-07-03), CI runs `--check` only, and no package was installed (T-07-SC).

## Next Phase Readiness

- Every later control plan adds one `tests/contract/<Control>.json`; no Rust edit to the suite is needed.
- The checklist in `docs/porting/control-module.md` is the shared reference for Phase 7/8 control plans.
- No blockers.

## Self-Check: PASSED

- Files: all four key files exist on disk
- Commits: d24bcf1, 5364c58, d8b97e0 are ancestors of HEAD

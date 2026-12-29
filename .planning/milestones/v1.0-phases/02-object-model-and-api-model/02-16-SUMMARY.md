---
phase: 02-object-model-and-api-model
plan: "16"
subsystem: object-model
tags: [uno-element, namescope, find-name, tree-02, user-control, template-namescope]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-13"
    provides: element tree (UIElement/FrameworkElement/UserControl/Canvas), weak parent links, UIElementCollection

provides:
  - crates/uno-element/src/namescope/name_scope_root.rs — per-thread NameScopeRoot keyed by (owner, NameScopeType), weak owner keys pruned on owner death, template-member map
  - crates/uno-element/src/namescope/name_scope_table.rs — NameScopeTable trait, exact case-sensitive lookup, duplicate-name rule
  - crates/uno-element/src/namescope/name_scope_table_entry.rs — weak entry (OBJM-09)
  - crates/uno-element/src/namescope/standard_name_scope_table.rs — page/UserControl table
  - crates/uno-element/src/namescope/template_name_scope_table.rs — per-template-instance table
  - crates/uno-element/src/namescope/template_namescope.rs — TemplateNamescope helper for Phase 4 template expansion
  - crates/uno-element/src/namescope/mod.rs — register_name, unregister_name, ensure_name_scope, remove_name_scope, scope_count, NameScopeError, find_name
  - crates/uno-element/src/framework_element.rs — FrameworkElement::find_name
  - crates/uno-element/src/user_control.rs — UserControl creation ensures its standard namescope table

affects: [phase-4, phase-6]

actuals:
  tokens: 11371   # chars/4 over the realized diff (45,483 chars)
  tasks: 2
  commits: 2      # measured: git rev-list --count 8d413cde519ec5e4c302d3470a704fd679ce0786..6328a59323ce7ccaa375653d12a1515d9817b89e
plan_head_before: 8d413cde519ec5e4c302d3470a704fd679ce0786
plan_head_after: 6328a59323ce7ccaa375653d12a1515d9817b89e

tech-stack:
  added: []
  patterns:
    - "Thread-local NameScopeRoot keyed by owner address + weak owner reference; dead-owner tables pruned on every operation"
    - "Namescope tables store weak entries only; a name never keeps its element alive"
    - "FindName: template member (not a standard owner) resolves via its templated parent's template table; otherwise walk parents to the nearest standard namescope owner"
    - "UserControl creation ensures its standard table, making it a namescope boundary"

key-files:
  created:
    - crates/uno-element/src/namescope/mod.rs
    - crates/uno-element/src/namescope/name_scope_root.rs
    - crates/uno-element/src/namescope/name_scope_table.rs
    - crates/uno-element/src/namescope/name_scope_table_entry.rs
    - crates/uno-element/src/namescope/standard_name_scope_table.rs
    - crates/uno-element/src/namescope/template_name_scope_table.rs
    - crates/uno-element/src/namescope/template_namescope.rs
    - crates/uno-element/tests/namescope.rs
    - tracking/deviations/02-16-duplicate-name-error.md
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json
  modified:
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/user_control.rs
    - crates/uno-element/src/lib.rs

key-decisions:
  - "A standard namescope owner is an element with a standard table: register_name/ensure_name_scope create one, and UserControl creation ensures one so it is always a boundary (WinUI's parser sets IsStandardNameScopeOwner)"
  - "Duplicate registration in one scope returns NameScopeError::DuplicateName (WinUI's AG_E_PARSER_DUPLICATE_NAME message); WinUI's table itself silently overwrites, so this is recorded in tracking/deviations/02-16-duplicate-name-error.md. Same element re-registration and dead-entry replacement succeed"
  - "TemplateNameScopeTable owns a per-instance BTreeMap until TemplateContent arrives in Phase 4 (WinUI shares a string->index list in CTemplateContent); isolation and lookup behaviour are identical"
  - "TemplateNamescope::register_name marks the element as a template member of its owner (templated parent), the Phase 2 stand-in for template expansion's GetTemplatedParent + IsTemplateNamescopeMember; Phase 4 expansion will mark every instantiated member"
  - "A UserControl that is also a template member keeps its own standard scope (WinUI's GetAdjustedReferenceObjectAndNamescopeType case-1 exception)"
  - "The Tests: citations for the Uno inventories were added in Task 2 together with --capture so Task 1's port-status --check passed"

patterns-established:
  - "Per-thread registries key by owner address with a Weak<DependencyObject> guard and prune dead owners on every operation"
  - "One Rust file per upstream namescope file, headers citing winui@14364e6c / uno@2644c82a6f"

requirements-completed: [TREE-02]

coverage:
  - id: D1
    description: "Standard page namescope resolves names from descendants via FrameworkElement::find_name; empty/unknown/case-sensitive names return None; Uno When_SimpleElement ported"
    requirement: TREE-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/namescope.rs#tracer_page_scope_resolves_from_descendant, #find_name_empty_unknown_and_case_sensitive, #when_simple_element"
        status: pass
    human_judgment: false
  - id: D2
    description: "Template namescopes are per templated parent (two instances keep separate tables) and isolated from the page scope (T-02-35)"
    requirement: TREE-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/namescope.rs#template_instances_keep_separate_tables, #template_scope_is_isolated_from_page_scope"
        status: pass
    human_judgment: false
  - id: D3
    description: "A UserControl is a namescope boundary: its names resolve via it and not via the outer page, and inner names do not shadow page names"
    requirement: TREE-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/namescope.rs#user_control_scope_is_a_namescope_boundary"
        status: pass
    human_judgment: false
  - id: D4
    description: "Duplicate names in one scope error; weak registrations free elements; unregister/re-register works; owner tables are pruned on owner death (T-02-36)"
    requirement: TREE-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/namescope.rs#duplicate_name_in_one_scope_returns_error, #weak_registrations_do_not_keep_elements_alive, #unregister_then_reregister, #owner_tables_pruned_when_owners_die"
        status: pass
    human_judgment: false
  - id: D5
    description: "Upstream inventories triaged; port-status, stub-gate, clippy and workspace tests green"
    requirement: TREE-02
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; framework_element.rs 1/3 ported 1/1 passing, namescope/mod.rs 0/2); cargo xtask stub-gate; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace"
        status: pass
    human_judgment: false

duration: 2 min
started: 2026-12-16T05:27:44Z
completed: 2026-12-16T05:29:45Z
status: complete
---

# Phase 2 Plan 16: Name scopes and FindName Summary

**Per-scope namescope tables (page/UserControl standard scopes, per-templated-parent template scopes) with weak registrations, owner-death pruning, and `FrameworkElement::find_name` resolving per WinUI's adjusted-namescope rule.**

## Performance

- **Duration:** 2 min
- **Started:** 2026-12-16T05:27:44Z
- **Completed:** 2026-12-16T05:29:45Z
- **Tasks:** 2/2
- **Files modified:** 14 changed (11 created), +935/-5
- **Tests:** `cargo test -p uno-element --test namescope`: 10 passed; `cargo test --workspace`: all passed

## Accomplishments

- `namescope` module with one Rust file per WinUI namescope file: `NameScopeRoot`, `NameScopeTable`, `NameScopeTableEntry` (weak), `StandardNameScopeTable`, `TemplateNameScopeTable`, `TemplateNamescope`.
- Per-thread `NameScopeRoot` keyed by owner address with a weak owner reference; tables of dead owners are pruned on every operation (T-02-36). Registrations hold elements weakly, so a name never keeps an element alive.
- `register_name`, `unregister_name`, `ensure_name_scope`, `remove_name_scope`, `scope_count`, `NameScopeError`; `FrameworkElement::find_name` walks parents to the nearest standard namescope owner, and a template member resolves through its templated parent's template table only (T-02-35).
- `UserControl` creation ensures its standard namescope table, making it a scope boundary even when empty.
- Inventories: `Given_Namescope.cs` 2 `awaiting:phase6:xaml`; `Given_FindName.cs` 1 ported (`when_simple_element`, adapted to the Phase 2 registration API) / 2 `awaiting:phase5:flyout`.

## Task Commits

1. **Task 1: Tracer — register a name in a page scope and find it from a descendant** - `03117e2` (feat)
2. **Task 2: Template and UserControl scopes, duplicates, weak registrations, ported Uno tests** - `6328a59` (feat)

**Plan metadata:** SUMMARY commit follows.

_Note: Task 2 was `tdd="true"`: tests were written first and observed failing to compile on the missing `TemplateNamescope` API (RED), then implemented to green; the plan's single task commit message was used._

## Files Created/Modified

- `crates/uno-element/src/namescope/`: `mod.rs`, `name_scope_root.rs`, `name_scope_table.rs`, `name_scope_table_entry.rs`, `standard_name_scope_table.rs`, `template_name_scope_table.rs`, `template_namescope.rs`
- `crates/uno-element/src/framework_element.rs` - `FrameworkElement::find_name`, header citations for FindNameImpl/xcpcore_namescope/IFrameworkElement
- `crates/uno-element/src/user_control.rs` - ensures its standard namescope table at creation
- `crates/uno-element/src/lib.rs` - `pub mod namescope` and re-exports
- `crates/uno-element/tests/namescope.rs` - 10 tests (tracer, template instances, isolation, UserControl boundary, duplicate, weak, unregister/re-register, pruning, empty/case, ported `when_simple_element`)
- `tracking/deviations/02-16-duplicate-name-error.md`
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_Namescope.cs.json`
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs.json`

## Decisions Made

- Duplicate names in one scope return `NameScopeError::DuplicateName` (message matching WinUI's `AG_E_PARSER_DUPLICATE_NAME`) as the plan requires, although WinUI's table itself silently overwrites; deviation recorded.
- `TemplateNameScopeTable` owns a per-instance sorted map until `TemplateContent` (shared name-index list) lands in Phase 4; isolation and lookup behaviour match WinUI.
- `TemplateNamescope::register_name` marks the element as a member of its templated parent, standing in for template expansion's member marking until Phase 4.
- A UserControl that is also a template member keeps its standard scope (WinUI's case-1 exception in `GetAdjustedReferenceObjectAndNamescopeType`).

## Deviations from Plan

### Plan-directed deviations from upstream (no auto-fix)

**1. [Rule 2 - Plan vs WinUI] Duplicate name registration returns an error instead of overwriting**
- **Found during:** Task 2
- **Issue:** The plan requires a duplicate registration in one scope to return the WinUI error; WinUI's `NameScopeTable::RegisterName` silently overwrites (and `AG_E_PARSER_DUPLICATE_NAME` is only raised if `SetNamedObject` fails).
- **Fix:** `register_in_map` returns `NameScopeError::DuplicateName` when a live different element already holds the name; same-element re-registration and dead-entry replacement succeed. Recorded in `tracking/deviations/02-16-duplicate-name-error.md`.
- **Files modified:** `crates/uno-element/src/namescope/name_scope_table.rs`, `standard_name_scope_table.rs`, `template_name_scope_table.rs`
- **Verification:** `duplicate_name_in_one_scope_returns_error`
- **Committed in:** `6328a59`

**2. [Phase-scoped adaptation] Template namescope storage and member marking**
- **Found during:** Task 2
- **Issue:** WinUI's `TemplateNameScopeTable` indexes into a shared name list owned by `CTemplateContent`, and template expansion marks every member with its templated parent. Neither `TemplateContent` nor template expansion exists in Phase 2.
- **Fix:** Each `TemplateNameScopeTable` owns its name map; `TemplateNamescope::register_name` records the templated-parent association for registered elements. Phase 4 replaces both when template expansion lands. Documented in module docs and decisions.
- **Committed in:** `6328a59`

**Total deviations:** 0 auto-fixed; 2 plan-directed/phase-scoped deviations documented.
**Impact on plan:** None beyond the explicitly planned scope; Phase 4 and Phase 6 can build on the registration API unchanged.

## Issues Encountered

- Task 1's `port-status --check` would fail on `Tests:` citations whose inventories are only captured in Task 2; the citations were added in Task 2 with `--capture`. No functional impact.

## Known Stubs

None.

## Threat Flags

None beyond the plan's register: T-02-35 mitigated by per-instance template tables plus isolation tests (`template_scope_is_isolated_from_page_scope`); T-02-36 mitigated by weak entries, owner-keyed tables pruned on owner death, and live-object/scope-count tests.

## Verification

- `cargo test -p uno-element --test namescope`: 10 passed
- `cargo test -p uno-element`: all suites passed
- `cargo test --workspace`: all passed, 0 failed
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo xtask stub-gate`: exit 0
- `cargo xtask port-status --check`: exit 0 (`framework_element.rs` 1/3 tests ported, 1/1 passing; `namescope/mod.rs` 0/2 awaiting; no `undecided`)
- Acceptance: `standard_name_scope_table.rs` header cites `winui@14364e6c src/dxaml/xcp/components/namescope/lib/StandardNameScopeTable.cpp`; `framework_element.rs` contains `pub fn find_name(`; `-- --list` shows `template_instances`, `user_control_scope`, `duplicate`, `weak` tests.

---

*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: all created source, test, inventory and deviation files listed above.
- Commits exist on this branch: `03117e2`, `6328a59` (both ancestors of HEAD before this SUMMARY commit).
- Both inventories have no `undecided` disposition.

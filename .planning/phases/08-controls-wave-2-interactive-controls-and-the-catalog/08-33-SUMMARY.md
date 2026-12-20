---
phase: 08-controls-wave-2-interactive-controls-and-the-catalog
plan: 33
subsystem: controls
tags: [listview, gridview, grouping, header-items, group-style-selector, automation-peers, gap-closure, G10]

requires:
  - phase: 08-28
    provides: serialized API model / overrides.json edits (no edit needed here)
provides:
  - ListViewBaseHeaderItem / ListViewHeaderItem / GridViewHeaderItem containers (activatable by name)
  - code-built generic.xaml default styles for ListViewHeaderItem and GridViewHeaderItem
  - ListViewBaseHeaderItem / ListViewHeaderItem / GridViewHeaderItem automation peers
  - GroupStyleSelector (SelectGroupStyleCore overridable) consulted by ItemsControl::get_group_style
affects: [08-51, 08-47]

actuals:
  tokens: 11700
  tasks: 2
  commits: 3
plan_head_before: a1186ebc035329bf8944e218e5c70b948a368f66
plan_head_after: 6b24f8c8945e33ceded74f5e7cae19ecc245ba65

tech-stack:
  added: []
  patterns:
    - "Header containers follow the selector_item.rs shape: state in ControlData::extra, class handlers via add_handler_record"
    - "GroupStyleSelector follows style_selector.rs: function-pointer overrides table + optional ctx object"

key-files:
  created:
    - crates/uno-element/src/selectors/list_view_base_header_item.rs
    - crates/uno-element/src/selectors/list_view_header_item.rs
    - crates/uno-element/src/selectors/grid_view_header_item.rs
    - crates/uno-element/src/selectors/list_view_base_header_item_automation_peer.rs
    - crates/uno-element/src/selectors/list_view_header_item_automation_peer.rs
    - crates/uno-element/src/selectors/grid_view_header_item_automation_peer.rs
    - crates/uno-element/src/group_style_selector.rs
    - tracking/deviations/08-33-header-items-generic-style.md
  modified:
    - crates/uno-element/src/selectors/mod.rs
    - crates/uno-element/src/items_control.rs
    - crates/uno-element/src/selectors/list_view_base.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/tests/collections.rs

key-decisions:
  - "No API-model edit: the three header types, their three peers and GroupStyleSelector.SelectGroupStyle were already in uno-api.json since the XamlOM extraction (ids 283/333/334, 92/107/108, 287, method 1399); adding them again would have broken append-only ids"
  - "Header default styles come from WinUI generic.xaml (:9413-9481), not the Fluent corpus; code-built in the framework generic dictionary like Thumb (07-16 precedent)"
  - "Three upstream peer files -> three Rust peer files (one upstream file to one Rust file)"
  - "ItemsControl::get_group_style now takes the group object (WinUI GetGroupStyle(pGroup, level)); ListViewBase passes CollectionViewGroup.group"

requirements-completed: [CTRL-02]

coverage:
  - id: D1
    description: "ListViewHeaderItem/GridViewHeaderItem get the generic.xaml default style (StackPanel template, named ContentPresenter, Padding setter), activate by name, and create their peers (class name, Group control type, level 1, no children without parent); parent held weakly"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/collections.rs#list_view_header_item_gets_default_style_and_peer"
        status: pass
    human_judgment: false
  - id: D2
    description: "GroupStyleSelector.SelectGroupStyle(group, level) chooses the group style; unset or null falls back to the GroupStyle collection rule (last entry for deeper levels)"
    requirement: CTRL-02
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/collections.rs#group_style_selector_chooses_style_per_level"
        status: pass
    human_judgment: false

duration: 22min
completed: 2026-12-20
status: complete
---

# Phase 08 Plan 33: Group header containers and GroupStyleSelector Summary

**ListViewBaseHeaderItem/ListViewHeaderItem/GridViewHeaderItem ported with their three automation peers and code-built generic.xaml default styles, plus GroupStyleSelector wired into ItemsControl's GetGroupStyle (gap G10, first part).**

## Performance

- **Duration:** 22 min
- **Started:** 2026-12-20 (epoch 1797756653)
- **Tasks:** 2 of 2
- **Files:** 8 created, 6 modified

## Accomplishments

- `ListViewBaseHeaderItem` (ListViewBaseHeaderItem_Partial.cpp): weak `SetParent`/`GetParent`, `m_IsPressed`/`m_IsPointerOver`, `ChangeVisualState` (CommonStates + FocusStates), `OnApplyTemplate`, focus and pointer handlers.
- `ListViewHeaderItem` and `GridViewHeaderItem`: `OnCreateAutomationPeer` and the generic.xaml default styles, registered for activation by name (283, 333, 334).
- Peers: `ListViewBaseHeaderItemAutomationPeer` (class name, `Group` control type, level 1 default, children ownership rule) and the two per-type peers (class names).
- `GroupStyleSelector` with the `SelectGroupStyleCore` overridable; `ItemsControl::get_group_style(group, level)` follows WinUI's a/b lookup; `set_group_style_selector` added; activation by name (287).

## Task Commits

1. **Task 1 (tracer): header containers** - `d3ddac5` (feat)
2. **Task 2 RED: GroupStyleSelector test** - `dc4758a` (test)
3. **Task 2 GREEN: GroupStyleSelector** - `6b24f8c` (feat)

## Verification

- `cargo run -p api-gen -- check` -> exit 0 (no drift)
- `cargo test -p uno-element --test collections` -> 41 passed; `--test selectors` -> 56 passed; `--test data_templates` -> 53 passed
- `cargo xtask capi-header-check` -> ok (exit 0); `cargo xtask stub-gate` -> exit 0; `cargo xtask core-purity` -> exit 0
- `cargo clippy -p uno-element --all-targets` -> no warnings
- Tracer gate: Task 1 `<verify>` re-run end to end before Task 2 -> passed
- Acceptance: `ls crates/uno-element/src/selectors/*header_item*.rs | wc -l` -> 6 (>=3); `cargo test ... -- --list | grep -c group_style_selector_chooses_style_per_level` -> 1
- Acceptance `grep -c '"ListViewHeaderItem"\|"GridViewHeaderItem"\|"ListViewBaseHeaderItem"' api/model/uno-api.json` -> 0 (see deviation 1); the qualified-name grep returns 6

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] API model already contained the types; no `add_type` patch**
- **Found during:** Task 1
- **Issue:** The plan assumed the header types were missing from the API model. They have been in `uno-api.json` since the XamlOM extraction (`24e0ad6`), under qualified names (`Microsoft.UI.Xaml.Controls.ListViewHeaderItem` id 334, etc.). The bare-name acceptance grep therefore reads 0 by construction; adding `add_type` patches would duplicate types and break the append-only ids (T-08-44).
- **Fix:** No edit to overrides.json/ids.lock/uno-api.json/generated.rs; the Rust types bind to the existing `TYPE_*` constants. `api-gen check` passes with no drift.
- **Files modified:** none (planned files left untouched)

**2. [Rule 2 - Fidelity] Default styles from generic.xaml, code-built**
- **Found during:** Task 1
- **Issue:** Neither the Fluent corpus nor Uno's FluentTheme has a ListViewHeaderItem/GridViewHeaderItem style; WinUI's is in generic.xaml (:9413-9481), Uno's in Generic.xaml. generic.xaml is not vendored.
- **Fix:** Built the styles in code in the framework generic dictionary (Thumb precedent). The `{ListView|GridView}HeaderItem*` theme keys stay unresolved until generic.xaml's theme dictionaries are vendored. Recorded in `tracking/deviations/08-33-header-items-generic-style.md`.
- **Commit:** d3ddac5

**3. [Scope] Group-cache-dependent header members deferred to 08-51/08-47**
- **Found during:** Task 1
- **Issue:** `GetGroupBounds`, sticky-header coercion, layout-transition notifications, the `ListViewBase` group callbacks (focus/key/tap) and the peer's group item children / bounding rect / computed PositionInSet/SizeOfSet need the MCBP group cache and grouped generation, which the plan assigns to 08-51 and 08-47. SemanticZoom-only paths (Invoke pattern, released-Handled marking) need SemanticZoom.
- **Fix:** Not stubbed; the slots fall back to FrameworkElementAutomationPeer behaviour and the callbacks are not raised. Documented in the file headers and the deviation file.

**4. [Rule 3 - Blocking] `type_registry.rs` and `uno-meta/generated.rs` unchanged**
- XAML type resolution already reads the metadata tables, and activation goes through `selectors::vtables()` / `activation.rs`, so registration happened there.

**Total deviations:** 4 (1 plan-premise correction, 1 fidelity choice, 1 deferral to named later plans, 1 file-list correction). **Impact:** must-haves met; no public API ids added or changed.

## Known Stubs

None. Deferred members are recorded in `tracking/deviations/08-33-header-items-generic-style.md` with their owning plans (08-51, 08-47).

## Next Phase Readiness

08-51 can add `IndexFromHeader`/group information on the MCBP and fill in the peer's PositionInSet/SizeOfSet/children and `GetGroupBounds`; 08-47 can realize headers with `ListViewHeaderItem::create()`, `ListViewBaseHeaderItem::set_parent` and `ListViewBase::configure_group_header`.

## Self-Check: PASSED

- All 8 created files exist; commits d3ddac5, dc4758a, 6b24f8c are ancestors of HEAD.

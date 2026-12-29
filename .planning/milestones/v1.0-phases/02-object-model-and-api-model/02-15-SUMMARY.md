---
phase: 02-object-model-and-api-model
plan: "15"
subsystem: object-model
tags: [uno-props, uno-element, attached-properties, inherited-properties, text-formatting, theming, objm-04, objm-05]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-10"
    provides: precedence stack (Default/Inherited/BuiltInStyle/Style/Local + animation modifier), base_value_source, one callout path
  - phase: 02-object-model-and-api-model
    plan: "02-13"
    provides: weak parent link, ClassVTable::for_each_child, live-tree Enter/Leave

provides:
  - crates/uno-props/src/inherited_properties.rs — get_value_inherited walk (same-DP and family), inherited defaults, O(n) descendant propagation, parent-change re-evaluation
  - crates/uno-props/src/text_formatting.rs — TextFamily mapping table and corresponding_property across Control/TextBlock/TextElement/ContentPresenter
  - crates/uno-props/src/theming.rs — Theme, effective_theme, notify_theme_changed walk, per-object theme listeners, on_requested_theme_changed, apply_enter_theme
  - crates/uno-props/src/property_system.rs — inherited read routing, attached target_type validation, propagation on update, RequestedTheme theme trigger
  - crates/uno-element/src/live_tree.rs — Enter applies the parent's effective theme synchronously
  - crates/uno-props/tests/attached.rs — 8 attached/ported tests
  - crates/uno-element/tests/inheritance.rs — 17 tests (DataContext/FlowDirection/font/foreground/theme/matrix/ported Uno/10k-deep/re-entrancy)

affects: [phase-3, phase-4, phase-6]

actuals:
  tokens: 22254   # chars/4 over the realized diff (89,019 chars)
  tasks: 3
  commits: 3      # measured: git rev-list --count 8d413cde..1d78cfea
plan_head_before: 8d413cde519ec5e4c302d3470a704fd679ce0786
plan_head_after: 1d78cfea37c920c6a6711171ff5e273d57f750a2

tech-stack:
  added: []
  patterns:
    - "Inherited properties resolve lazily on read by walking parent() to the first ancestor of the declaring type (or family-corresponding DP) whose value is not default; style-set values count as not default"
    - "Change propagation snapshots descendants pre-order before the mutation with the ancestor value carried down (O(n)); a shadowing local value skips its whole subtree; callouts run after the node's own callouts with no borrow held"
    - "Parent-link changes re-evaluate only inherited properties set on the old/new ancestor chain, so tree building with no inherited values costs nothing"
    - "Text formatting family: one TextFamily slot maps each owner's font/foreground DP; corresponding_property picks the element's own DP for the family"
    - "Effective theme is per-object state (not a DP); the theme walk is iterative pre-order, RequestedTheme overrides the incoming theme per element, and the walk guard stops re-entry"

key-files:
  created:
    - crates/uno-props/src/inherited_properties.rs
    - crates/uno-props/src/text_formatting.rs
    - crates/uno-props/src/theming.rs
    - crates/uno-props/tests/attached.rs
    - crates/uno-element/tests/inheritance.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.AttachedPropagation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs.json
  modified:
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/lib.rs
    - crates/uno-element/src/live_tree.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.ManualPropagation.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.TypeDefaultValue.cs.json
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.Weak.cs.json

key-decisions:
  - "Inherited defaults come from the property's registered/generated default (resolve_default); GetDefaultInheritedPropertyValue's values for the modelled properties equal the model defaults (FontSize 11, Foreground/FontFamily null, FlowDirection LeftToRight, DataContext null)"
  - "Inherited attached properties (custom RegisterAttached + Inherits) skip the declaring-type check in the walk because their target type is 0; built-in attached properties validate the model target_type on set/get (Grid.Row targets FrameworkElement, Canvas.Left targets UIElement)"
  - "Text family mapping mirrors InheritedProperties.cpp:502 for Control, TextBlock, TextElement and ContentPresenter; default family values match across owners"
  - "RequestedTheme change triggers the theme walk from property_system.rs dispatch_change (after metadata/class callbacks, before observers); clearing RequestedTheme falls back to the parent's effective theme or the Light base theme"
  - "Propagation carries the ancestor value down the pre-order walk instead of re-reading each descendant (O(n) on 10k-deep chains); a mutation epoch detects re-entrant callbacks and falls back to re-reading only then"
  - "Uno tests depending on IsEnabled propagation are n/a:uno-is-enabled-propagation (Control.IsEnabled is not an inherited DP in XamlOM; WinUI propagates it outside DP inheritance); Uno auto-parenting tests are n/a:uno-auto-parenting"

patterns-established:
  - "Parent-change inherited notification lives in DependencyObject::set_parent and is limited to inherited properties present on the old/new ancestor chains"
  - "Per-object theme state lives in a dedicated DependencyObject slot (like the event list); listeners are plain fn pointers with ctx and tokens"

requirements-completed: [OBJM-04, OBJM-05]

coverage:
  - id: D1
    description: "Same-DP inherited properties (DataContext, FlowDirection, Language) resolve lazily on read through ancestors and notify descendants pre-order when changed; local values shadow and clear back"
    requirement: OBJM-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/inheritance.rs#tracer_data_context_set_on_root_is_effective_on_grandchild_and_notifies, #flow_direction_inherited_and_local_shadows, #when_data_context_inherited_and_parent_changed, #when_data_context_inherited_and_child_removed"
        status: pass
    human_judgment: false
  - id: D2
    description: "Attached properties store/read/clear/notify through the same precedence path and validate the model target_type; custom attached properties accept any object"
    requirement: OBJM-04
    verification:
      - kind: unit
        ref: "crates/uno-props/tests/attached.rs (8 tests: grid_row_on_canvas_stores_reads_clears_and_notifies, attached_target_type_violation_is_refused, attached_style_and_local_precedence, attached_custom_property_without_target_type_is_allowed_on_any_type, when_register_attached_without_metadata_then_value_type_default, ...)"
        status: pass
    human_judgment: false
  - id: D3
    description: "Cross-DP text formatting family: Control.FontSize/Foreground inherit into a descendant TextBlock's own DP, shadow locally, and propagate on the corresponding DP"
    requirement: OBJM-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/inheritance.rs#font_size_cross_dp_inherits_from_control_to_textblock, #foreground_inherits_across_control_and_textblock"
        status: pass
    human_judgment: false
  - id: D4
    description: "SC-1 matrix extended with an inherited property: default -> inherited -> style -> local -> animated and clears in reverse with the exact callback log"
    requirement: OBJM-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/inheritance.rs#matrix_inherited_property_precedence_and_callbacks"
        status: pass
    human_judgment: false
  - id: D5
    description: "RequestedTheme is not inherited; its change walks the subtree setting effective theme (descendant override kept), notifies theme listeners pre-order once each, and Enter applies the parent's theme synchronously"
    requirement: OBJM-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/inheritance.rs#theme_requested_theme_is_not_inherited_but_walks_the_subtree, #theme_enter_applies_parent_theme_synchronously, #theme_change_notifies_listeners_pre_order_once"
        status: pass
    human_judgment: false
  - id: D6
    description: "Threat model: 10k-deep propagation on a 256 KiB stack and a re-entrant callback changing an ancestor without a borrow panic"
    requirement: OBJM-05
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/inheritance.rs#propagation_on_10k_deep_chain_runs_on_a_256_kib_stack, #propagation_callback_may_change_an_ancestor_without_a_borrow_panic"
        status: pass
    human_judgment: false
  - id: D7
    description: "Uno inventories ported/dispositioned; no awaiting:02-15 remains; port-status, stub-gate and workspace clippy green"
    requirement: OBJM-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check (exit 0); cargo xtask stub-gate (exit 0); cargo clippy --workspace --all-targets -- -D warnings (exit 0); cargo test --workspace (all green)"
        status: pass
    human_judgment: false

duration: 6 min
started: 2026-12-16T05:28:46Z
completed: 2026-12-16T05:34:06Z
status: complete
---

# Phase 2 Plan 15: Attached properties, inheritance and the RequestedTheme theme walk Summary

**Attached properties validate the model's target_type and share the precedence store; DataContext/FlowDirection inherit lazily through an ancestor walk with pre-order descendant propagation; the font/foreground text family crosses owner types; and RequestedTheme spreads through a per-object theme walk applied on change and on Enter. 25 new tests pass, including the SC-1 matrix with inherited cases.**

## Performance

- **Duration:** about 6 min
- **Started:** 2026-12-16T05:28:46Z
- **Completed:** 2026-12-16T05:34:06Z
- **Tasks:** 3/3
- **Files modified:** 15 (7 created, 8 modified), +1899/-26

## Accomplishments

- `inherited_properties.rs`: `GetValueInherited` walk with declaring-type/family check, non-default check and inherited-default fallback; `get_value`/`try_get_value`/`base_value_source`/`get_animation_base_value` route inherited properties through it.
- Change propagation: descendants are snapshotted pre-order before the mutation with the ancestor value carried down (O(n), 10k-deep chain on a 256 KiB stack); a local value on a descendant shadows its subtree; callouts fire after the node's own callouts with no borrow held; a re-entrant callback changing an ancestor is safe.
- Parent-link changes (`DependencyObject::set_parent`) re-evaluate the inherited properties set on the old or new ancestor chain, so attaching a child to a valued ancestor (and detaching it) notifies the moved subtree; a tree with no inherited values pays nothing.
- `text_formatting.rs`: `TextFamily` slots for CharacterSpacing, FontFamily, FontSize, FontStretch, FontStyle, FontWeight and Foreground across Control, TextBlock, TextElement and ContentPresenter, with `corresponding_property` mirroring `GetCorrespondingInheritedProperty`.
- Attached properties: `target_type` validated per the C++ (Grid.Row targets FrameworkElement, Canvas.Left targets UIElement; custom attached properties accept any object), stored and resolved through the same precedence path.
- `theming.rs`: `Theme` (None/Light/Dark), per-object effective theme, iterative pre-order `notify_theme_changed` with `RequestedTheme` override per element, per-object theme listeners, `on_requested_theme_changed` (Default falls back to the parent's theme or Light) triggered from the property system's change path, and `apply_enter_theme` called from live-tree Enter.
- Inventories: 4 AttachedPropagation tests and 3 DataContext tests ported; the rest dispositioned (`awaiting:phase4:binding`, `n/a:uno-auto-parenting`, `n/a:uno-is-enabled-propagation`, `n/a:uno-only-precedence-api`); no `awaiting:02-15` or `undecided` remains.

## Task Commits

1. **Task 1: Tracer — inherited property walk and change propagation** - `44d9399` (feat)
2. **Task 2: Attached properties, text formatting family, SC-1 matrix, ported Uno tests** - `b673024` (feat)
3. **Task 3: RequestedTheme theme walk and theme on Enter** - `1d78cfe` (feat)

**Plan metadata:** see final docs commit below (SUMMARY only; STATE/ROADMAP/REQUIREMENTS left to the orchestrator).

## Files Created/Modified

- `crates/uno-props/src/inherited_properties.rs` — inherited walk, propagation, parent-change re-evaluation
- `crates/uno-props/src/text_formatting.rs` — text formatting family mapping
- `crates/uno-props/src/theming.rs` — effective theme, theme walk, listeners, Enter theme
- `crates/uno-props/src/property_system.rs` — inherited routing, attached target_type check, propagation on update, RequestedTheme trigger
- `crates/uno-props/src/dependency_object.rs` — parent-change inherited notification; per-object theme state
- `crates/uno-props/src/lib.rs` — module exports
- `crates/uno-element/src/live_tree.rs` — Enter applies the parent's effective theme
- `crates/uno-props/tests/attached.rs` — 8 tests
- `crates/uno-element/tests/inheritance.rs` — 17 tests (tracer, FlowDirection, font, foreground, matrix, ported Uno, theme, 10k-deep, re-entrancy)
- `tracking/upstream-tests/uno/src/Uno.UI.UnitTests/DependencyProperty/*.json` — new AttachedPropagation and DataContext inventories; dispositions updated in Given_DependencyProperty, ManualPropagation, TypeDefaultValue, Weak

## Decisions Made

- Inherited defaults resolve through the property's registered/generated default; the values WinUI's `GetDefaultInheritedPropertyValue` supplies for the modelled properties match the model defaults.
- Custom attached inherited properties skip the declaring-type check in the walk (their target type is 0), matching Uno's attached inheritance tests; built-in attached properties enforce `target_type`.
- `RequestedTheme` is not an inherited DP; its change starts the theme walk from `property_system.rs`'s change path and clearing falls back to the parent's effective theme or the Light base theme.
- Propagation carries the ancestor value down the walk (O(n)); a mutation epoch detects re-entrant callbacks and falls back to re-reading each descendant only then.
- Uno `IsEnabled`-propagation tests are `n/a:uno-is-enabled-propagation` (Control.IsEnabled is not value-inherited in XamlOM); Uno auto-parenting tests are `n/a:uno-auto-parenting`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Enabling] Parent-change inherited notification added in `DependencyObject::set_parent`**
- **Found during:** Task 2 (AttachedPropagation Early_Event and DataContext child-removed tests)
- **Issue:** The plan's Task 2 files did not list `dependency_object.rs`; the ported Uno tests expect a callback when a child is attached to a valued ancestor and when it is removed.
- **Fix:** `set_parent` snapshots the inherited properties set on the old/new ancestor chains and applies the resulting callouts to the moved subtree.
- **Files modified:** `crates/uno-props/src/dependency_object.rs`, `crates/uno-props/src/inherited_properties.rs`
- **Committed in:** `b673024`

**2. [Rule 2 - Performance/safety] O(n) propagation on deep trees**
- **Found during:** Task 3's 10k-deep propagation test (T-02-33)
- **Issue:** The Task 1 snapshot re-read every descendant's effective value, walking the parent chain per node (O(n²) on a deep chain; the test hung).
- **Fix:** `snapshot_descendants`/`propagate_change` carry the ancestor value down the pre-order walk; a mutation epoch falls back to re-reading only when a callback re-enters (T-02-34).
- **Files modified:** `crates/uno-props/src/inherited_properties.rs`, `crates/uno-props/src/property_system.rs`
- **Committed in:** `1d78cfe`

**3. [Rule 3 - Scope] Inventories beyond the three listed**
- **Found during:** Task 2
- **Issue:** `ManualPropagation.cs.json`, `TypeDefaultValue.cs.json` and `Weak.cs.json` also carried `awaiting:02-15` dispositions; the two listed inventories (AttachedPropagation, DataContext) did not exist at HEAD.
- **Fix:** Created the two inventories with `cargo xtask port-status --capture` and dispositioned all `awaiting:02-15` entries across the four files.
- **Committed in:** `b673024`

**4. [Rule 1 - Plan vs upstream] IsEnabled tests dispositioned as not DP inheritance**
- **Found during:** Task 2, reading the model and WinUI
- **Issue:** Three Uno tests expect `Control.IsEnabled` to propagate to descendants. XamlOM marks `IsEnabled` not inherited; WinUI propagates it through `CControl::PropagateIsEnabled`, outside DP inheritance and outside this plan.
- **Fix:** Dispositioned them `n/a:uno-is-enabled-propagation` instead of porting them through the inheritance walk.
- **Committed in:** `b673024`

**5. [Design] Theme state lives on `DependencyObject`**
- The effective theme is per-object state (`CDependencyObject::m_theme`), not a DP value; a dedicated `theme` slot was added to `DependencyObject` (a file not in the plan's `files_modified`).

### TDD note
Task 2 and Task 3 wrote their tests first and observed them failing (RED: 5 inheritance failures + 3 attached failures; then missing theme symbols) before implementing. Following plan 02-10/02-13 practice, each task landed as the single `feat` commit the plan specifies rather than separate RED/GREEN commits.

## Known Stubs

None. No `todo!()`, `unimplemented!()`, placeholder or hardcoded empty value remains in the new or modified files. Theme resource re-resolution is Phase 4 by plan; the walk and listener hook it needs are provided.

## Threat Flags

None beyond the plan's register: T-02-33 is covered by the 10k-deep 256 KiB-stack propagation test, T-02-34 by the re-entrant ancestor-change test, and the theme walk is iterative with a per-object re-entry guard.

## Verification

- `cargo test -p uno-element --test inheritance`: 17 passed (tracer, flow_direction, font_size_cross_dp, foreground, matrix, 4 ported AttachedPropagation, 3 ported DataContext, 3 theme, 10k-deep, re-entrancy)
- `cargo test -p uno-props --test attached`: 8 passed
- `cargo test --workspace`: all green
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo xtask stub-gate`: exit 0
- `cargo xtask port-status --check`: exit 0 (inherited_properties.rs and text_formatting.rs rows 38/38 ported passing)
- Acceptance: `grep -c 'awaiting:02-15' .../Given_DependencyProperty.cs.json` = 0; no `awaiting:02-15` or `undecided` in any DependencyProperty inventory; `inheritance -- --list` lists `flow_direction`, `font_size_cross_dp`, `foreground`, `matrix`, `theme` tests; `theming.rs` header cites `winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp`; `inherited_properties.rs` header cites `winui@14364e6c src/dxaml/xcp/core/text/common/InheritedProperties.cpp` and `.../components/DependencyObject/PropertySystem.cpp`

---

*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: `crates/uno-props/src/inherited_properties.rs`, `crates/uno-props/src/text_formatting.rs`, `crates/uno-props/src/theming.rs`, `crates/uno-props/tests/attached.rs`, `crates/uno-element/tests/inheritance.rs`, both new inventory JSON files
- Commits `44d9399`, `b673024`, `1d78cfe` are ancestors of HEAD

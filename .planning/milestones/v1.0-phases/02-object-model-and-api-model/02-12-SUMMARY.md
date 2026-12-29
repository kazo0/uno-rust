---
phase: 02-object-model-and-api-model
plan: "12"
subsystem: object-model
tags: [uno-element, uno-props, tree, activation, visual-tree-helper, uielement, panel, canvas, content-control, user-control, textblock, tree-01, objm-01]

requires:
  - phase: 02-object-model-and-api-model
    plan: "02-05"
    provides: uno-host pump contract (unused in this plan's code, kept for 02-13)
  - phase: 02-object-model-and-api-model
    plan: "02-08"
    provides: WinUI-sourced generated defaults in uno-meta
  - phase: 02-object-model-and-api-model
    plan: "02-10"
    provides: DependencyObject sparse store, ClassVTable slots and precedence stack
  - phase: 02-object-model-and-api-model
    plan: "02-11"
    provides: ObservableVector, DependencyObjectCollection, ItemCollection

provides:
  - crates/uno-props/src/dependency_object.rs — weak parent link (parent(), set_parent())
  - crates/uno-props/src/property_system.rs — object-typed DPs accept any value (ContentControl.Content stores strings)
  - crates/uno-element/src/ui_element.rs — UIElement vtable and is_ui_element
  - crates/uno-element/src/framework_element.rs — FrameworkElement vtable
  - crates/uno-element/src/panel.rs — Panel vtable, PanelData Children collection, Panel::children
  - crates/uno-element/src/ui_element_collection.rs — UIElementCollection with parent/cycle/already-parented validation
  - crates/uno-element/src/canvas.rs — Canvas vtable/create
  - crates/uno-element/src/control.rs — Control vtable/create
  - crates/uno-element/src/content_control.rs — ContentControl vtable/create, Content logical-child hook
  - crates/uno-element/src/user_control.rs — UserControl vtable/create, Content logical-child hook
  - crates/uno-element/src/text_block.rs — TextBlock vtable/create (object model only)
  - crates/uno-element/src/visual_tree_helper.rs — get_parent, get_children_count, get_child
  - crates/uno-element/src/activation.rs — VTABLES sorted by TypeIndex, activate(name), activate_type(TypeIndex), ActivationError
  - crates/uno-element/tests/tree.rs — 14 tests (tracer, content/panel behaviour, ported When_NoStubs, VisualTreeHelper edges)
  - crates/uno-element/tests/activation.rs — 7 activation tests
  - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json — triaged inventory

affects: [02-13, 02-15, 02-16, phase-3, phase-4]

actuals:
  tokens: 17899   # chars/4 over the realized diff (71,594 chars)
  tasks: 3
  commits: 3      # measured: git rev-list --count 43c64ec203426a7e8a1fa77723150a2f42ad6da7..6e6813fb79d1e3dd7c81240f2e7d176fbca44af5
plan_head_before: 43c64ec203426a7e8a1fa77723150a2f42ad6da7
plan_head_after: 6e6813fb79d1e3dd7c81240f2e7d176fbca44af5

tech-stack:
  added: []
  patterns:
    - "One weak parent link on DependencyObject (RefCell<Option<Weak<DependencyObject>>>); panel/collection owns children strongly, child points back weakly, iterative drain releases the tree"
    - "Panel class_data holds the Children collection object; UIElementCollection class_data holds owner Weak + Rc<ObservableVector>; ContentControl/UserControl class_data holds Weak self for the after-mutation content hook"
    - "Derived vtables carry Panel's default_value/drain_class_data hooks explicitly (ClassVTable base hooks are not walked automatically)"
    - "Activation uses a static &[&ClassVTable] sorted by TypeIndex and binary_search_by_key; no lazy init or per-type registration"

key-files:
  created:
    - crates/uno-element/src/ui_element.rs
    - crates/uno-element/src/framework_element.rs
    - crates/uno-element/src/panel.rs
    - crates/uno-element/src/ui_element_collection.rs
    - crates/uno-element/src/canvas.rs
    - crates/uno-element/src/control.rs
    - crates/uno-element/src/content_control.rs
    - crates/uno-element/src/user_control.rs
    - crates/uno-element/src/text_block.rs
    - crates/uno-element/src/visual_tree_helper.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-element/tests/activation.rs
    - tracking/upstream-tests/uno/src/Uno.UI.UnitTests/Windows_UI_Xaml/Given_VisualTreeHelper_GetChild.cs.json
  modified:
    - crates/uno-props/src/dependency_object.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-props/src/solid_color_brush.rs
    - crates/uno-element/src/lib.rs
    - crates/uno-element/src/observable_vector.rs
    - crates/uno-element/src/dependency_object_collection.rs
    - crates/uno-element/src/item_collection.rs
    - crates/uno-element/tests/tree.rs

key-decisions:
  - "Implemented Phase 2 types (Open Question 1): UIElement, FrameworkElement, Panel, Canvas, Control, ContentControl, UserControl, TextBlock, plus SolidColorBrush, DependencyObjectCollection and ItemCollection; every other type is table-only and activate returns NotActivatable"
  - "Activation refuses any type flagged TYPE_FLAG_ABSTRACT or TYPE_FLAG_STATIC, and any static type without a vtable; a dynamic type walks bases to the first static vtable and creates with its own TypeIndex"
  - "Control is abstract in the generated model (XamlOM reads WinUI's protected constructor), so activate(\"Microsoft.UI.Xaml.Controls.Control\") returns NotActivatable; ContentControl and UserControl activate (deviation from Task 2's behaviour list, which named Control as activatable)"
  - "UIElementCollection validates child (UIElement, unparented, no cycle through owner ancestors) before mutation and returns CollectionError::{AlreadyParented, Cycle, Detached}; re-adding an element already in the same collection is AlreadyParented (WinUI PreAddToCollection IsObjectAssociated)"
  - "Parent link is set before the vector mutation raises VectorChanged and cleared before removal notifications"
  - "ContentControl.Content/UserControl.Content are logical children (parent link); before templates (Phase 4) they are not visual children, so VisualTreeHelper::get_children_count is 0 (tested)"
  - "VisualTreeHelper::get_child returns None for negative/out-of-range indices (WinUI GetChildStatic errors E_BOUNDS, Uno returns null); recorded in the module header"
  - "Object-typed DPs (VALUE_KIND_OBJECT with value_type 0) accept any value, so ContentControl.Content stores a string with no parent link (WinUI boxes object-typed values)"
  - "Panel.Children read-only DP resolves through the Panel default_value hook to the live UIElementCollection object"

patterns-established:
  - "Class-data hooks: pub(crate) data structs downcast via DependencyObject::class_data/class_data_mut; clone Strong/Rc out before any callout"
  - "Content host hooks store a Weak self in class_data so the after-mutation &DependencyObject hook can set a child's parent without owning itself"

requirements-completed: [TREE-01, OBJM-01]

coverage:
  - id: D1
    description: "activate(name) creates implemented types from generated tables and a static sorted vtable slice with no startup registration; abstract/unimplemented types return NotActivatable, unknown names UnknownType, never a panic"
    requirement: OBJM-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs (7 tests: implemented, abstract, unimplemented, unknown, dynamic, sorted table, by-index)"
        status: pass
    human_judgment: false
  - id: D2
    description: "Dynamic type registered with a static base activates through its base create and reports its own TypeIndex"
    requirement: OBJM-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/activation.rs#activate_dynamic_type_uses_base_create_and_own_type_index"
        status: pass
    human_judgment: false
  - id: D3
    description: "Panel.Children append sets child Parent, raises VectorChanged, refuses an already-parented child and cycles, and removing clears Parent"
    requirement: TREE-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#tracer_canvas_activate_add_child_parent_and_walk, #panel_children_rejects_child_with_parent_and_leaves_both_trees_unchanged, #panel_children_rejects_cycle, #re_adding_child_to_same_parent_is_an_error, #removing_and_replacing_children_clears_parent, #children_vector_changed_raises_after_parent_set"
        status: pass
    human_judgment: false
  - id: D4
    description: "ContentControl/UserControl Content set to a UIElement sets Parent, replacing clears the old child's parent, string content on ContentControl has no parent, UserControl rejects non-UIElement"
    requirement: TREE-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#content_control_content_sets_and_clears_parent, #content_control_accepts_string_content_without_parent, #user_control_content_sets_and_clears_parent"
        status: pass
    human_judgment: false
  - id: D5
    description: "VisualTreeHelper get_parent/get_children_count/get_child walk Panel children as WinUI does; content is not a visual child before templates; out-of-range get_child returns None; Uno When_NoStubs ported and the inventory triaged"
    requirement: TREE-01
    verification:
      - kind: unit
        ref: "crates/uno-element/tests/tree.rs#when_no_stubs, #visual_tree_helper_out_of_range_get_child_returns_none, #content_control_content_is_logical_child_not_visual_child_before_templates"
        status: pass
      - kind: other
        ref: "cargo xtask port-status --check (exit 0; visual_tree_helper.rs 3/10 members, 1/5 tests ported passing)"
        status: pass
    human_judgment: false
  - id: D6
    description: "All Phase 2 element files listed by port-status; stub-gate, clippy -D warnings, workspace tests green"
    requirement: TREE-01
    verification:
      - kind: other
        ref: "cargo test -p uno-element -p uno-props; cargo clippy --workspace --all-targets -- -D warnings; cargo xtask stub-gate; cargo xtask port-status --check"
        status: pass
    human_judgment: false

duration: 2 min
started: 2026-12-16T05:08:24Z
completed: 2026-12-16T05:10:15Z
status: complete
---

# Phase 2 Plan 12: Element object model, tree links and activation by name Summary

**`uno-element` now has the Phase 2 element classes (UIElement, FrameworkElement, Panel, Canvas, Control, ContentControl, UserControl, TextBlock) chained through static vtables, a weak parent link on `DependencyObject`, `UIElementCollection` with WinUI parent/cycle rules, `VisualTreeHelper`, and activation by name from a sorted static vtable slice — backed by 21 passing tests and one triaged Uno inventory.**

## Performance

- **Duration:** about 2 min
- **Started:** 2026-12-16T05:08:24Z
- **Completed:** 2026-12-16T05:10:15Z
- **Tasks:** 3/3
- **Files modified:** 21 (13 created, 8 modified)
- **Tests:** `cargo test -p uno-element -p uno-props`: uno-element 45 passed (7 activation, 24 collections, 14 tree); uno-props 74 passed (57 store, 3 reentrancy, 14 precedence)

## Accomplishments
- `DependencyObject` carries one weak parent link (`parent()`, `set_parent(Option<&Strong<DependencyObject>>)`), framework-internal and not part of the projected API; dropping a tree releases every object (live-objects baseline test).
- Static vtables chained `Canvas -> Panel -> FrameworkElement -> UIElement -> DependencyObject`, `ContentControl/UserControl -> Control -> FrameworkElement`, `TextBlock -> FrameworkElement`. Panel's `class_data` holds its `UIElementCollection`; `Panel.Children` resolves through the `default_value` hook and is read-only.
- `UIElementCollection` validates before mutating: only UIElement-derived values, no already-parented child (WinUI `AG_E_MANAGED_ELEMENT_ASSOCIATED`: "element is already the child of another element"), and no cycle through the owner's ancestors (`CDOCollection::CycleCheck`). Parent links are set before `VectorChanged` and cleared on removal/replacement.
- `ContentControl`/`UserControl` content changes run in the `on_property_changed` hook: a UIElement content gets the host as parent, replacement/clear removes the old child's parent, and `ContentControl.Content` stores strings with no parent link. `UserControl.Content` stays typed UIElement.
- `activation.rs`: `VTABLES: &[&ClassVTable]` sorted by `TypeIndex` (12 entries: UIElement 1, ContentControl 4, Control 5, Panel 10, TextBlock 13, UserControl 14, DependencyObject 15, FrameworkElement 16, Canvas 227, ItemCollection 319, DependencyObjectCollection 509, SolidColorBrush 840), binary search, `activate(name)`, `activate_type(TypeIndex)`, `ActivationError::{UnknownType, NotActivatable}`; dynamic types walk bases to the first static vtable and report their own `TypeIndex`.
- `VisualTreeHelper::{get_parent, get_children_count, get_child}`; `When_NoStubs` ported with Canvas/TextBlock; ElementStub cases are `awaiting:phase4:templates`; the wide-panel perf test is `n/a:uno-elementstub-fast-path-perf`.
- Open Question 1 resolution: implemented types are UIElement, FrameworkElement, Panel, Canvas, Control, ContentControl, UserControl, TextBlock (object model only), SolidColorBrush, DependencyObjectCollection, ItemCollection; every other type is table-only and not activatable.

## Task Commits

1. **Task 1: Tracer — activate Canvas, add a child, Parent set, VisualTreeHelper walks it** - `97f8dc3` (feat)
2. **Task 2: Control, ContentControl, UserControl, TextBlock; Content logical child; parent errors** - `e7c934d` (feat)
3. **Task 3: VisualTreeHelper edge cases and ported Uno test** - `6e6813f` (test)

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Plan vs model] `Control` is abstract in the generated model and is not activatable**
- **Found during:** Task 2, reading the generated type table (`TYPE_FLAG_ABSTRACT` on `Microsoft.UI.Xaml.Controls.Control`)
- **Issue:** Task 2's behaviour list expected `activate("Microsoft.UI.Xaml.Controls.Control")` to work, while the plan's must-have truth and threat T-02-25 require abstract-flagged types to return `NotActivatable`. XamlOM marks `Control` abstract because WinUI's IDL declares `Control` with a protected constructor (`microsoft.ui.xaml.coretypes.idl:3977`, `CreateInstance`), so WinUI cannot activate it by name either; Uno's C# `Control` is a partial class that derived controls inherit.
- **Fix:** `activate` honours `TYPE_FLAG_ABSTRACT | TYPE_FLAG_STATIC` uniformly. `Control` keeps its vtable (for `ContentControl`/`UserControl` base chaining and dynamic subclasses) and returns `NotActivatable`; `ContentControl`, `UserControl`, `TextBlock`, `Canvas` activate. Tested in `activate_abstract_types_is_not_activatable`.
- **Files modified:** crates/uno-element/src/control.rs, crates/uno-element/src/activation.rs, crates/uno-element/tests/activation.rs

**2. [Rule 1 - Property validation] Object-typed DPs accept any value**
- **Found during:** Task 2, implementing `ContentControl.Content` with a string content
- **Issue:** `ContentControl.Content` has `value_kind = VALUE_KIND_OBJECT` and `value_type = 0` (`System.Object`). The 02-09/10 strict kind check rejected `Value::Str` with `TypeMismatch`, but WinUI boxes any value into an object-typed DP slot and the plan requires storing a string content without a parent link.
- **Fix:** `value_matches_kind` accepts any non-null value when `value_kind == VALUE_KIND_OBJECT && value_type == 0`. Existing strict-kind tests (F64, Color, custom I32) are unchanged.
- **Files modified:** crates/uno-props/src/property_system.rs
- **Verification:** `content_control_accepts_string_content_without_parent`; all 74 uno-props tests pass.

**3. [Rule 3 - Enabling change] `class_vtable()` made `const fn` on SolidColorBrush, DependencyObjectCollection, ItemCollection**
- **Found during:** Task 1, building the static `VTABLES` slice
- **Issue:** `static VTABLES: &[&ClassVTable]` needs `'static` references at compile time; non-const `class_vtable()` functions cannot be called in a static initializer and the static tables are private to their modules.
- **Fix:** Changed the three accessors to `pub const fn` (source-compatible).
- **Files modified:** crates/uno-props/src/solid_color_brush.rs, crates/uno-element/src/dependency_object_collection.rs, crates/uno-element/src/item_collection.rs

**4. [Rule 3 - Enabling change] `CollectionError` gained `AlreadyParented`, `Cycle`, `Detached`**
- **Found during:** Task 1, implementing `UIElementCollection` validation
- **Issue:** The 02-11 `CollectionError` had only `OutOfRange` and `TypeMismatch`; parent/cycle failures need distinct WinUI-shaped errors.
- **Fix:** Added the three variants with Display strings ("element is already the child of another element", etc.).
- **Files modified:** crates/uno-element/src/observable_vector.rs

### Upstream-reference notes
- `dxaml/lib/FrameworkElement_Partial.cpp` does not exist at the WinUI pin (only `FrameworkElement_Partial.h` and `components/elements/FrameworkElement.cpp`); `framework_element.rs` cites the files that exist. `VisualTreeHelper.cpp` (not `_Partial`) is the WinUI file cited.

## Known Stubs
None. `TextBlock` is object model only by design (header says text layout is Phase 3); `Control`, `ContentControl` and `UserControl` have no templates until Phase 4 (documented and tested for the visual-child behaviour).

## Threat Flags
None beyond the plan's threat model: abstract/static flags and vtable presence are checked before construction (T-02-25); already-parented and ancestor checks reject cycles before mutation (T-02-26).

## Verification
- `cargo test -p uno-element -p uno-props`: exit 0 (uno-element 45 passed, uno-props 74 passed)
- `cargo test -p uno-element --test activation`: 7 passed (>= 6 required)
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0
- `cargo xtask stub-gate`: exit 0
- `cargo xtask port-status --check`: exit 0; rows listed for ui_element.rs, framework_element.rs, panel.rs, canvas.rs, control.rs, content_control.rs, user_control.rs, text_block.rs, visual_tree_helper.rs (1/5 ported passing)
- `grep -n "OnceLock\|OnceCell\|lazy_static\|HashMap" crates/uno-element/src/activation.rs`: no matches; contains `binary_search_by_key`

---

*Phase: 02-object-model-and-api-model*
*Completed: 2026-12-16*

## Self-Check: PASSED

- Files exist: all 13 created files and the modified files listed above.
- Commits exist on this branch: `97f8dc3`, `e7c934d`, `6e6813f` (all ancestors of HEAD).
- Inventory `Given_VisualTreeHelper_GetChild.cs.json` has no `undecided` disposition.

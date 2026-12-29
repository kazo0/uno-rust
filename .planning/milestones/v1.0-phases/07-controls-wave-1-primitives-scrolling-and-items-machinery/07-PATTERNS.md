# Phase 7: Controls Wave 1 - Primitives, Scrolling and Items Machinery - Pattern Map

**Mapped:** 2026-12-18
**Files analyzed:** 46 new/modified files and file groups (the per-upstream-file module directories `repeater/`, `modern_collection_base_panel/` and `automation/peers/` are counted once each)
**Analogs found:** 42 / 46

All analog paths below are git-tracked source (checked with `git ls-files`). Phase 6 files (`page.rs`, `button.rs`, `crates/uno-theme-fluent/tests/template_contract.rs`) do not exist yet. They are listed as dependencies, not analogs.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `crates/uno-props/src/class_vtable.rs` (MOD: `on_create_automation_peer` slot + `find_*`) | config (vtable) | request-response | same file, `hit_test_local` slot (lines 84-88, 165-168, 196, 317-326) | exact |
| `api/sources/overrides.json` (MOD: one batch of `add_type`/`set_member`) | config (API model) | batch | same file, `PointerPointProperties` / `Compositor` add_type, `UIElement.ProtectedCursor` set_member | exact |
| `ids.lock`, `api/model/uno-api.json`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h` (regen) | generated | batch | `cargo run -p api-gen` output | exact (regenerate, never hand-edit) |
| `crates/uno-element/src/activation.rs` (MOD: `VTABLES` entries) | config | request-response | same file lines 126-175 | exact |
| `crates/uno-element/src/lib.rs` (MOD: `pub mod` + re-exports) | config | — | same file | exact |
| `crates/uno-element/src/composition_target.rs` (MOD: Rendering + phased work in `prepare_frame`) | service (frame pipeline) | event-driven | same file lines 46-76 | exact |
| `crates/uno-element/src/layout_manager.rs` (MOD: effective-viewport pass) | service (layout) | event-driven | same file `raise_size_changed_events` (249-268) + `layout_updated_subscribers` (180-203) | exact |
| `crates/uno-element/src/event_manager.rs` (MOD: EVC registration counting) | service | event-driven | same file lines 96-133 (LayoutUpdated bookkeeping) | exact |
| `crates/uno-element/src/ui_element.rs` (MOD: `StartBringIntoView`, `BringIntoViewRequested`) | model (element API) | request-response | same file `cancel_direct_manipulations` block (863-878) for shape; `framework_element.rs` event consts | role-match |
| `crates/uno-element/src/framework_element.rs` (MOD: `EFFECTIVE_VIEWPORT_CHANGED` const) | model | event-driven | same file lines 252-281 | exact |
| `crates/uno-element/src/direct_manipulation.rs` (NEW, Uno-sourced) | service (input) | event-driven | `crates/uno-element/src/gesture_input.rs` | exact (same thread-local weak registry shape) |
| `crates/uno-element/src/input_manager.rs` (MOD: DM handler registration) | service (input) | event-driven | same file, `window_input` (line 166) | exact |
| `crates/uno-element/src/automation/automation_peer.rs` (NEW) | model (peer base) | request-response | `items_control.rs` (overrides table) + `tool_tip_template_settings.rs` (DO-based type) | role-match |
| `crates/uno-element/src/automation/framework_element_automation_peer.rs` (NEW) | model | request-response | `items_control.rs` lines 79-138 | role-match |
| `crates/uno-element/src/automation/automation_properties.rs` (NEW, attached DPs) | utility (attached props) | CRUD | `crates/uno-element/src/tool_tip_service.rs` (attached `ToolTip` property: `get_tool_tip`/`set_tool_tip`) | role-match |
| `crates/uno-element/src/automation/peers/*.rs` (NEW, one per WinUI `*AutomationPeer_Partial.cpp`) | model | request-response | `tool_tip_template_settings.rs` (small DO type with vtable) | role-match |
| `crates/uno-element/src/scroll_viewer/mod.rs`, `managed.rs`, `snap_points.rs`, `scroll_chaining.rs`, `anchoring.rs`, `focus.rs` (NEW) | component (control) | event-driven | `crates/uno-element/src/tool_tip.rs` (ContentControl subclass, header, vtable) + `control.rs` | role-match |
| `crates/uno-element/src/scroll_content_presenter.rs` → `scroll_content_presenter/mod.rs` + `managed.rs`, `fling_simulation.rs`, `velocity_tracker.rs`, `wheel_simulation.rs` | component (presenter) | event-driven | existing `scroll_content_presenter.rs` (layout half, keep) | exact |
| `crates/uno-element/src/scroll_bar.rs`, `thumb.rs`, `repeat_button.rs`, `range_base.rs` (NEW) | component (control) | event-driven | `tool_tip.rs` + `control.rs` | role-match |
| `crates/uno-element/src/*_template_settings.rs` (NEW per control that has one) | model | CRUD | `crates/uno-element/src/tool_tip_template_settings.rs` | exact |
| `crates/uno-element/src/items_control.rs` (MOD: `IGeneratorHost`) | component | CRUD | same file | exact |
| `crates/uno-element/src/item_container_generator.rs` (NEW) | service | CRUD | `items_control.rs` container sync (Entry / `syncing` / `queued`, lines 140-161) | role-match |
| `crates/uno-element/src/virtualizing_panel.rs`, `oriented_virtualizing_panel.rs`, `virtualizing_stack_panel.rs`, `items_stack_panel.rs`, `items_wrap_grid.rs` (NEW) | component (panel) | CRUD + event-driven | `crates/uno-element/src/stack_panel.rs` | role-match |
| `crates/uno-element/src/modern_collection_base_panel/*.rs` (NEW, one per `MCBP_*.cpp`) | component (panel core) | CRUD | `stack_panel.rs` + `layout_manager.rs` queue-drain pattern | partial |
| `crates/uno-element/src/stacking_layout_strategy.rs`, `wrapping_layout_strategy.rs`, `layout_strategy_base.rs` (NEW) | utility (layout math) | transform | `crates/uno-element/src/wrap_grid.rs` (pure-function partial port) | role-match |
| `crates/uno-element/src/wrap_grid.rs` (MOD: may gain the real WrapGrid OVP class) | component | transform | same file | exact |
| `crates/uno-element/src/repeater/*.rs` (NEW: items_repeater, layout, virtualizing_layout(_context), non_virtualizing_layout(_context), stack_layout, uniform_grid_layout, flow_layout, flow_layout_algorithm, element_manager, view_manager, viewport_manager_with_platform_features, recycle_pool, recycling_element_factory, element_factory, items_source_view, phaser, build_tree_scheduler, items_repeater_scroll_host, *_state) | component + service | CRUD + event-driven | `items_control.rs` (overrides table for `MeasureOverride`-style overridables), `stack_panel.rs` (layout), `gesture_input.rs` (weak registries) | role-match |
| `crates/uno-element/src/data_template.rs`, `data_template_selector.rs` (MOD: `IElementFactory`) | model | request-response | same files | exact |
| `crates/uno-element/src/frame.rs`, `navigation_history.rs`, `navigation_cache.rs`, `page_stack_entry.rs`, `page_stack_entry_tracker_collection.rs` (NEW) | component + service | request-response | `user_control.rs` (ContentControl-family vtable) + `framework_template.rs:212-214` (`TypeName` kept as `Option<TypeIndex>` in class data) | role-match |
| `crates/uno-element/src/page.rs` (MOD, created by 06-10) | component | request-response | `user_control.rs` | role-match (Page derives UserControl) |
| `crates/uno-element/src/icon_element.rs`, `font_icon.rs`, `symbol_icon.rs`, `path_icon.rs`, `bitmap_icon.rs`, `image_icon.rs`, `icon_source_element.rs` (NEW) | component | transform | `crates/uno-element/src/viewbox.rs` / `image.rs` (FrameworkElement with code-built child) | role-match |
| `content_control.rs`, `content_presenter.rs`, `border.rs`, `viewbox.rs`, `image.rs`, `text_block.rs`, `popup.rs`, `popup_root.rs`, `tool_tip.rs` (MOD: peers, template settings, states) | component | mixed | each file itself | exact (extend in place) |
| `crates/uno-element/tests/automation.rs` (NEW) | test | request-response | `crates/uno-element/tests/tool_tip.rs` | role-match |
| `crates/uno-element/tests/scroll_viewer.rs`, `effective_viewport.rs` (NEW) | test | event-driven | `crates/uno-element/tests/manipulations.rs` | exact |
| `crates/uno-element/tests/virtualizing_panels.rs`, `items_repeater.rs` (NEW) | test | CRUD | `crates/uno-element/tests/panels_stack.rs` / `panels_presenters.rs` | role-match |
| `crates/uno-element/tests/frame_navigation.rs`, `content_controls.rs`, `icons.rs` (NEW) | test | request-response | `crates/uno-element/tests/tool_tip.rs`, `templates.rs` | role-match |
| `crates/uno-theme-fluent/tests/contract/*.json` + template contract test | test (data-driven) | batch | `crates/uno-theme-fluent/tests/template_contract.rs` (Phase 6, 06-09, **not yet built**) | none yet |
| `crates/uno-host-headless/src/bin/stress.rs` + shared page builder module + `tests/stress_small.rs` | tool / test | batch | `crates/uno-host-headless/src/headless_host.rs` (`run_until_idle`) | role-match |
| `baseline/stress-07.json` (NEW record) | config (data) | file-I/O | `baseline/results.json` field names | role-match |
| `tools/xtask/src/main.rs` + new module (template-contract extraction, phase-gate `awaiting:phase7` check) | utility (CI tool) | batch | `tools/xtask/src/core_purity.rs` + dispatch in `main.rs:22-35` | exact |
| `tracking/deviations/07-*.md` (NEW: no ScrollPresenter, Uno DM seam, BuildTree budget on pump time, Repeater scope) | config (docs) | — | `tracking/deviations/05-05-manipulation-inertia-follows-uno.md` | exact |
| `tracking/upstream-tests/**.json` (MOD: dispositions) | config | — | `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json` | exact |
| `.github/workflows/ci.yml` (MOD) | config | — | existing jobs in same file | exact |

## Pattern Assignments

### Every new Rust source file: module header (all `crates/uno-element/src/**` files)

**Analog:** `crates/uno-element/src/stack_panel.rs` lines 1-21, `items_control.rs` lines 1-39.

```rust
//! `Microsoft.UI.Xaml.Controls.StackPanel`: arranges children in a single line, ... (LAYT-02).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/StackPanel.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/StackPanel/StackPanel.cs
//! Implements: Microsoft.UI.Xaml.Controls.StackPanel
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_StackPanel.cs
//!
//! <prose: which upstream methods are ported, with :line ranges; what is deferred and to which plan>
```
The `Port of:` / `Implements:` / `Tests:` lines are machine-read by the port tracker. Uno-only sources (DirectManipulation, ScrollViewer managed) list only the `uno@` lines and need a deviation file. Every citation must be read with `git show 14364e6c:<path>` (RESEARCH Pitfall 10: the WinUI working tree is on 1.8).

---

### `crates/uno-props/src/class_vtable.rs` (vtable slot for peer creation)

**Analog:** the `hit_test_local` slot in the same file.

Type alias (lines 84-88):
```rust
pub type HitTestLocalFn = fn(&DependencyObject, PointF) -> bool;
```
Field (lines 165-168), `EMPTY` entry (line 196: `hit_test_local: None,`), walker (lines 317-326):
```rust
pub fn find_hit_test_local(&self) -> Option<HitTestLocalFn> {
    let mut class = self;
    loop {
        if let Some(hook) = class.hit_test_local { return Some(hook); }
        class = class.base?;
    }
}
```
Add `OnCreateAutomationPeerFn = fn(&Strong<DependencyObject>) -> Option<Strong<DependencyObject>>`, field `on_create_automation_peer`, `on_create_automation_peer: None,` in `EMPTY`, and `find_on_create_automation_peer`. Do **not** use `overrides`: `ItemsControl` already fills it (`items_control.rs:136`).

---

### `api/sources/overrides.json` (single batch, one task)

**Analog:** existing patches. Top-level shape is `{"patches": [...]}`, with ops `add_type` (43) and `set_member` (7). Keys used inside `add_type.value`: `name, kind, flags, base, properties, methods, enum_values`.

```json
{
  "type": "Microsoft.UI.Input.PointerPointProperties",
  "op": "add_type",
  "value": {
    "name": "Microsoft.UI.Input.PointerPointProperties",
    "kind": "class",
    "flags": ["sealed"],
    "properties": [ { "name": "ContactRect", "value_type": "Windows.Foundation.Rect", "flags": ["read_only"] } ]
  },
  "reason": "Not present in xamlom.json at winui@14364e6c (...). Full property list ... copied from ... (D-14, D-19)."
}
```
Methods: `{ "name": "CreateContainerVisual", "returns": "Microsoft.UI.Composition.ContainerVisual" }` (Compositor patch).
`set_member` (for the 40 missing `AutomationPeer.*Core` overridables, if the extractor is not fixed):
```json
{ "type": "Microsoft.UI.Xaml.UIElement", "op": "set_member", "member": "ProtectedCursor",
  "value": { "name": "ProtectedCursor", "value_type": "Microsoft.UI.Input.InputCursor", "flags": [] },
  "reason": "WinUI IDL at winui@14364e6c src/dxaml/xcp/dxaml/idl/winrt/core/microsoft.ui.xaml.coretypes.idl:2339 declares ... (D-14, D-19)." }
```
Every patch carries a `reason` that cites the IDL line at `14364e6c` (for the Repeater family, `src/controls/dev/Repeater/ItemsRepeater.idl`). Then run `cargo run -p api-gen` once, followed by `api-gen -- check` and `cargo xtask capi-header-check`. `ids.lock` is append-only.

---

### `crates/uno-element/src/activation.rs` + `lib.rs` (shared registration)

**Analog:** `activation.rs` lines 126-175:
```rust
pub static VTABLES: &[&ClassVTable] = &[
    UIElement::class_vtable(),                  // 1
    ...
    ScrollContentPresenter::class_vtable(),     // 425
    StyleSelector::class_vtable(),              // 445
    crate::tool_tip::ToolTip::class_vtable(),   // 467 TYPE_TOOLTIP
```
The list is sorted by `TypeIndex` (binary search) and each line carries a `// <id>` comment. `lib.rs` holds alphabetical `pub mod x;` lines plus `pub use` re-exports. RESEARCH Pitfall 9: these are shared files, so one task (or the foundation plan) should append them all to avoid worktree conflicts.

---

### `crates/uno-element/src/composition_target.rs` (Rendering + phased work)

**Analog:** same file, `prepare_frame` lines 46-76.
```rust
pub fn prepare_frame(root: &ContentRoot, now_ns: u64) -> Result<bool, LayoutError> {
    uno_anim::time_manager::tick(now_ns);
    update_layout(root)?;
    // NEW: raise CompositionTarget.Rendering (EVENT_COMPOSITIONTARGET_RENDERING = 3849) when listeners exist,
    //      then update_layout(root)? again (xcpcore.cpp ~6176-6189)
    // NEW: phased BuildTree work (Repeater BuildTreeScheduler) with a pump-time budget
    let key_tips_changed = crate::key_tip_manager::update_key_tips(root);
    ...
    Ok(uno_anim::time_manager::has_active_timelines() || !layout_is_clean(root) || key_tips_changed)
}
```
The return expression is the "needs another frame" fold. Add `|| has_rendering_listeners()` there instead of reading a clock. Keep the Rendering subscriber list in a thread-local `Vec<Weak<DependencyObject>>` and snapshot it before raising, as `layout_manager.rs::raise_layout_updated` does (lines 273-289).

---

### `crates/uno-element/src/layout_manager.rs` + `event_manager.rs` (EffectiveViewport pass)

**Analog:** the SizeChanged queue and LayoutUpdated subscriber set in the same file.

Slot to fill (lines 362-364):
```rust
            // Effective-viewport pass: LAYT-05, Phase 7 (no-op slot; WinUI calls
            // EffectiveViewportWalk here).
            raise_size_changed_events();
```
Copy the queue-drain shape (lines 249-268): move the batch out with `std::mem::take`, never hold the `LAYOUT` borrow across a handler (ADR 0003), and raise through `raise_direct_event(&element, FrameworkElement::EFFECTIVE_VIEWPORT_CHANGED, &mut args)`. Copy the subscriber registration counting from `event_manager.rs` lines 109-113 / 127-131:
```rust
    if event == FrameworkElement::LAYOUT_UPDATED {
        crate::layout_manager::add_layout_updated_subscriber(element);
    }
```
The walk only runs while that set is non-empty (WinUI `uielement.cpp:1889-1920`). Add a payload setter on `RoutedEventArgs` the way `set_size_changed(Some(SizeChangedEventArgs{..}))` is used at line 261. The model has no public `FrameworkElement.EffectiveViewport` property, only the event (RESEARCH Pattern 4).

---

### `crates/uno-element/src/framework_element.rs` / `ui_element.rs` (public members)

**Analog:** `framework_element.rs` lines 279-281:
```rust
    /// `FrameworkElement.LayoutUpdated`: raised once per completed layout pass
    /// (`CLayoutManager::UpdateLayout`, LayoutManager.cpp:414-444). Not routed.
    pub const LAYOUT_UPDATED: EventIndex = EventIndex(EVENT_FRAMEWORKELEMENT_LAYOUTUPDATED);
```
`UIElement`'s public name is `start_bring_into_view` / `start_bring_into_view_with_options` (model method ids 4356/4357), not `bring_into_view`. Static entry points on the `UIElement` struct take `element: &Strong<DependencyObject>` and carry a doc comment that names the WinUI method (`ui_element.rs:863-878`).

---

### `crates/uno-element/src/direct_manipulation.rs` (NEW, Uno managed DM seam)

**Analog:** `crates/uno-element/src/gesture_input.rs`.
- Header safety paragraph (lines 30-35): "Recognisers live in a thread-local registry keyed by a never-reused id and hold their element only through a `Weak` reference; ... Events are drained into a local list before any handler runs, and no registry borrow is held while a recogniser is driven or a handler is called."
- Imports (lines 37-74): `uno_base::{Strong, Weak}`, `uno_dispatch::{DispatcherQueue, ...}`, `uno_input::...`, `crate::content_root::{ContentRootState, root_state_for_element}`.
- Per-root state struct with `HashMap<u32, Weak<DependencyObject>>` keyed by pointer id (lines 151-160).
- Frame requests while coasting: `uno_host::services::request_frame(root_state.host_window())` (line 428).

The inertia timer pattern is in `crates/uno-input/src/inertia_processor.rs:217-235`: a `DispatcherTimer`, with time read from `DispatcherQueue::get_for_current_thread().and_then(|q| q.now_ns())`, never a clock. Feed it from `input_manager.rs::window_input` (line 166), the single input path (D-03). Deviation file required.

---

### `crates/uno-element/src/automation/*` (peer base, FE peer, per-control peers)

**Analog for the `*Core` overridables table:** `items_control.rs` lines 79-138.
```rust
pub type GetContainerForItemOverrideFn = fn(control: &Strong<DependencyObject>) -> Strong<DependencyObject>;
pub struct ItemsControlOverrides {
    pub get_container_for_item_override: Option<GetContainerForItemOverrideFn>,
    ...
}
impl ItemsControlOverrides {
    pub const NONE: ItemsControlOverrides = ItemsControlOverrides { get_container_for_item_override: None, ... };
}
static DEFAULT_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides { ...Some(ItemsControl::..._default)... };
pub(crate) static ITEMS_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSCONTROL),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_items_control),
    ...
    overrides: Some(&DEFAULT_OVERRIDES),
    ..ClassVTable::EMPTY
};
```
Build `AutomationPeerOverrides { get_name_core, get_pattern_core, get_children_core, get_automation_control_type_core, ... }` the same way. Readers take the first filled slot from `vtable.overrides_chain::<AutomationPeerOverrides>()` (`class_vtable.rs:202-205`). Each per-control peer (`ScrollViewerAutomationPeer`, `ScrollBarAutomationPeer`/`RangeBaseAutomationPeer`, `RepeatButtonAutomationPeer`, `ThumbAutomationPeer`, `ImageAutomationPeer`, `TextBlockAutomationPeer`, `PopupAutomationPeer`, `PopupRootAutomationPeer`, `ToolTipAutomationPeer`, `RepeaterAutomationPeer`) is a static vtable with `base: Some(&FRAMEWORK_ELEMENT_AUTOMATION_PEER_VTABLE)` and its own overrides table.

**Analog for a small DO-derived type:** `tool_tip_template_settings.rs` lines 27-52: a `pub(crate) static ..._VTABLE` whose `base` is `DEPENDENCY_OBJECT_VTABLE`, a unit struct with `class_vtable()` and `create()`.

**Peer cache (`PeerFromElement`):** keep the peer in the element's class data or in a thread-local `Weak` map, never a `RefCell` borrow held across `OnCreateAutomationPeer`. The weak-registry shape is `items_control.rs` lines 163-181 (`LINKS`/`NEXT_LINK` and `link_ctx`).

**AutomationProperties attached DPs:** follow the attached-property accessor style in `crates/uno-element/src/tool_tip_service.rs` (`get_tool_tip`/`set_tool_tip`, re-exported from `lib.rs`). The 29 properties already exist in the generated `PROP_AUTOMATIONPROPERTIES_*` tables.

---

### `crates/uno-element/src/scroll_viewer/*`, `scroll_bar.rs`, `thumb.rs`, `repeat_button.rs`, `range_base.rs` (templated controls)

**Analog:** `control.rs` (base) + `tool_tip.rs` (ContentControl subclass) + `user_control.rs` (compact vtable).

Vtable and create (`user_control.rs` lines 31-46):
```rust
pub(crate) static USER_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_USERCONTROL),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_user_control),
    validate_set: Some(user_control_validate_set),
    on_property_changed: Some(user_control_property_changed),
    for_each_child: Some(user_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    ..ClassVTable::EMPTY
};
fn create_user_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    let object = create_control_with(type_index, &USER_CONTROL_VTABLE);
    ...
}
```
Chaining `on_property_changed` to the base (lines 73-81):
```rust
    if let Some(base) = USER_CONTROL_VTABLE.base.and_then(|base| base.find_property_changed()) {
        base(object, change);
    }
```
Per-control state goes in `ControlData::extra: Option<Box<dyn Any>>` (`control.rs` lines 53-62). `ItemsControl` uses it the same way (`ItemsControlData`, `items_control.rs:146-161`).

**Template parts:** `Control::get_template_child(control, "VerticalScrollBar")` (`control.rs:398-413`). A miss records `TemplatePartMissing` in strict mode and never panics.

**Visual states:** `VisualStateManager::go_to_state(control, "MouseIndicator", use_transitions) -> bool` (`visual_state_manager.rs:140-160`). It returns false until the template is applied.

**OnApplyTemplate:** `on_apply_template: Some(fn(&Strong<DependencyObject>))` slot. No production control uses it yet; the working example is `tests/templates.rs:734-751` (`SETTINGS_CONTROL_VTABLE` / `fill_template_settings`), which also shows TemplateSettings being written with `set_value_internal`.

**Public entry-point struct** (`control.rs` lines 343-358): `pub struct ScrollViewer;` with `pub const fn class_vtable()`, `pub fn create()`, typed getters/setters over `PropertyIndex(PROP_SCROLLVIEWER_*)`.

**Input:** subscribe to routed pointer/wheel/key/manipulation events and the DM seam. No second path (D-03; Uno `ScrollContentPresenter.Managed.cs:251`).

**Validation:** reject non-finite `ChangeView`/offset arguments in `validate_set` (`ClassVTable::validate_set`, `class_vtable.rs:102-105`). The NaN-as-0 precedent is `scroll_content_presenter.rs:20-22`.

---

### `crates/uno-element/src/scroll_content_presenter/` (split existing file)

**Analog:** current `scroll_content_presenter.rs` lines 54-95. Keep it as the layout half (`mod.rs`).
```rust
#[derive(Clone, Copy, Default)]
struct ScrollState { viewport: SizeF, extent: SizeF, offset_x: f64, offset_y: f64, computed_x: f64, computed_y: f64 }

pub(crate) static SCROLL_CONTENT_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_SCROLLCONTENTPRESENTER),
    base: Some(&CONTENT_PRESENTER_VTABLE),
    ...
    measure_override: Some(scroll_content_presenter_measure),
    arrange_override: Some(scroll_content_presenter_arrange),
    ..ClassVTable::EMPTY
};
fn scroll_state_mut<R>(element: &DependencyObject, f: impl FnOnce(&mut ScrollState) -> R) -> R {
    content_presenter_extra_mut::<ScrollState, _>(element, f).expect("ScrollContentPresenter has scroll state")
}
```
Add the managed fields (velocity tracker, fling/wheel sims, DM handler id) to `ScrollState`, and put `managed.rs` and the three sims beside it. Drive the sims from the Rendering `now_ns`, never a clock. Update the header's "LAYT-05 (Phase 7)" deferral paragraph (lines 24-29).

---

### `crates/uno-element/src/*_template_settings.rs` (any new TemplateSettings)

**Analog:** `tool_tip_template_settings.rs` (entire file, 85 lines). Copy it as is: `DEPENDENCY_OBJECT_VTABLE` base, `create()`, `f64_value` getter, and `set_*` via `set_value_internal` (read-only for app code).

---

### Virtualizing panels (`items_stack_panel.rs`, `items_wrap_grid.rs`, `virtualizing_stack_panel.rs`, `oriented_virtualizing_panel.rs`, `virtualizing_panel.rs`, `modern_collection_base_panel/*`)

**Analog:** `stack_panel.rs` (whole file, 175 lines).
```rust
pub(crate) static STACK_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STACKPANEL),
    base: Some(&PANEL_VTABLE),
    create: Some(create_stack_panel),
    default_value: Some(panel_default_value),
    drain_class_data: Some(drain_panel_class_data),
    for_each_child: Some(panel_for_each_child),
    measure_override: Some(stack_panel_measure),
    arrange_override: Some(stack_panel_arrange),
    ..ClassVTable::EMPTY
};
fn create_stack_panel(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_panel_object(type_index, &STACK_PANEL_VTABLE)
}
```
Measure/arrange signatures are `fn(&DependencyObject, SizeF) -> SizeF` and `fn(&DependencyObject, RectF) -> SizeF` (`class_vtable.rs:30-35`). Property reads follow the `orientation()`/`spacing()` helpers (lines 59-71). Children come from `children_of(element)`.

Realisation and recycling must not hold a class-data borrow across app code (factory, template, `PrepareContainerForItemOverride`). Copy `items_control.rs`'s rule (lines 37-39): "the entries are taken out, reconciled against a snapshot of `Items`, and put back. A sync requested while one runs ... is queued and runs after it (T-04-36)."

**Layout-strategy math (`*_layout_strategy*.rs`):** the analog is `wrap_grid.rs` (49 lines). It is a pure-function partial port with upstream `:line` citations on each fn, and it states in its header which part of the upstream file it ports.

---

### `crates/uno-element/src/items_control.rs` (MOD: `IGeneratorHost`) and `item_container_generator.rs` (NEW)

**Analog:** same file. Extend `ItemsControlOverrides` (lines 94-112). Add new slots with `None` in `NONE`, since subclasses use `..ItemsControlOverrides::NONE`. Rewrite the header's Phase 4 boundary paragraph (lines 11-13: "no virtualization, recycling or `ItemContainerGenerator`"). Collection subscription uses `ItemCollection::add_vector_changed(&items, on_items_vector_changed, link_ctx(link))` (line 199): an `extern`-style fn pointer plus a ctx id, never a closure.

---

### `crates/uno-element/src/repeater/*` (ItemsRepeater + Layout family)

**Analogs:**
- Overridable layout methods (`Layout.MeasureOverride`, `VirtualizingLayout.InitializeForContextCore`, `ElementFactory.GetElementCore`): the `ItemsControlOverrides` table pattern above. One table per public overridable class, read with `overrides_chain`.
- Panel measure/arrange for `ItemsRepeater` itself: `stack_panel.rs`.
- Subscriptions to `LayoutUpdated`, `EffectiveViewportChanged` and Rendering (ViewportManagerWithPlatformFeatures): register through `add_handler_record` so the `event_manager.rs:109-113` bookkeeping fires.
- `RecyclePool` and element-manager registries: `gesture_input.rs` / `items_control.rs` `LINKS` (weak, never-reused ids).
- `BuildTreeScheduler` budget: use pump `now_ns` from `DispatcherQueue::get_for_current_thread().and_then(|q| q.now_ns())` (`inertia_processor.rs:120`). WinUI's `QPCTimer` read becomes a deviation.

---

### `crates/uno-element/src/frame.rs`, `page.rs`, navigation files

**Analog:** `user_control.rs` (whole file). Page is a UserControl subclass; Frame is a ContentControl subclass whose vtable chains to `ContentControl::class_vtable()`.
**`TypeName` precedent** (`framework_template.rs:212-214`): "`ControlTemplate.TargetType` (kept in class data like `Style.TargetType`: the model's `TypeName` is a struct the value system does not model)." Store `SourcePageType` as `Option<TypeIndex>` in class data. Activate pages with `activation::activate_type(type_index)` (`activation.rs:280`, returns `Result<_, ActivationError>`).
**Errors:** `SetNavigationState` uses a bounded parser that returns a typed error and never panics or unwraps. Copy the error-enum style of `LayoutError` (`layout_manager.rs:48-79`: enum + `Display` + `std::error::Error`).

---

### Icon controls (`icon_element.rs`, `font_icon.rs`, `symbol_icon.rs`, `path_icon.rs`, `bitmap_icon.rs`, `image_icon.rs`, `icon_source_element.rs`)

**Analog:** `viewbox.rs` / `image.rs`, which are FrameworkElement types that host a code-built child and own measure/arrange. Use `text_block.rs` for the glyph child of FontIcon/SymbolIcon and `shapes/` for PathIcon. Follow the same vtable, `class_vtable()` and `create()` conventions as `stack_panel.rs`.

---

### Tests: `crates/uno-element/tests/{automation,scroll_viewer,effective_viewport,virtualizing_panels,items_repeater,frame_navigation,content_controls,icons}.rs`

**Analog:** `tests/manipulations.rs` lines 1-60 (input-driven) and `tests/tool_tip.rs` lines 1-90.
```rust
//! Manipulation and inertia routed-event tests (TREE-05): code-built trees driven through
//! `window_input` with pump time through `TestRoot::pump_at` (D-02, D-12, D-17).

mod support;
use uno_element::{Border, EventIndex, Grid, ..., window_input};
use uno_host::input_event::{InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, ...};
use uno_meta::tables::{EVENT_UIELEMENT_MANIPULATIONDELTA, PROP_FRAMEWORKELEMENT_WIDTH, ...};

const MS: u64 = 1_000_000;
const FRAME_STEP: u64 = 40 * MS;
```
Helpers live in `tests/support/mod.rs`: `TestRoot::new(SizeF, scale)`, `set_content`, `layout()`, `pump_at(now_ns)`, `set_f64`, `set_enum`, `set_thickness`, `arranged_rect`, `pointer_event`, `append_child`, `measure_panel`, plus `support::strict` for strict-diagnostic assertions. The host-services install pattern for frame requests and hover time is at `tool_tip.rs:52-64`.

**Ported upstream test naming:** a Rust `#[test] fn` named `snake_case(UpstreamName)` (`tools/xtask/src/port_status.rs:230`). For example `When_Closed_Then_Parent_Cleared` maps to `fn when_closed_then_parent_cleared()` (`tests/tool_tip.rs:1212`). The tracker row's `disposition` flips from `awaiting:phase7:*` to `ported`, and the test must exist, assert something and pass in the same run (`port_status.rs:710-740`).

---

### Template contract suite (`crates/uno-theme-fluent/tests/contract/*.json` + test)

**Analog:** none in the repo yet. 06-09 creates `crates/uno-theme-fluent/tests/template_contract.rs`, and this phase extends it. Until then use RESEARCH Pattern 2: JSON per control (parts + states + upstream citation); the test applies the real Fluent style and asserts part existence and type, state existence, and setter target change. Fail when a contract is empty (Pitfall 3). Reuse `Control::get_template_child` and `VisualStateManager::go_to_state` as the assertion primitives.

---

### `crates/uno-host-headless/src/bin/stress.rs` + shared page builder + `tests/stress_small.rs`

**Analog:** `crates/uno-host-headless/src/headless_host.rs` lines 228-322.
```rust
let mut host = HeadlessHost::new(width_dip, height_dip, 1.0)?;
host.set_content(page)?;
// per scripted frame:
//   dispatcher.pump(clock_ns); composition_target::frame(&root, &factory, clock_ns)?; clock_ns += FRAME_STEP_NS;
host.run_until_idle()?;  // MAX_FRAMES guard -> HostError::NotIdle
```
Scripted scroll input goes through `host.input(&InputEvent)` (same `window_input` path). Live objects come from `uno_base::live_objects()`. Wall-clock timing (`Instant::now`) is allowed only here: `core-purity` excludes this crate (`tools/xtask/src/core_purity.rs:13`). `src/lib.rs:12` has `#![forbid(unsafe_code)]`, which applies to the lib target only. A counting `#[global_allocator]` in the bin is an owner-review item (RESEARCH A2). The page builder should be a `pub mod` in the lib so the bin and `tests/stress_small.rs` share it. `serde_json` is already a workspace dependency, but `uno-host-headless/Cargo.toml` does not list it yet, so adding it there is a manifest edit and needs a mention under D-18.

**Record schema** (`baseline/results.json`): reuse the key names `os`, `cpu`, `frame_p50_median_ms`, `frame_p95_median_ms`, `frame_max_ms`, and add per-layout `peak_alloc_bytes`, `live_objects`, `commit`, `profile`.

---

### `tools/xtask` additions (template-contract extraction, `awaiting:phase7` phase-gate)

**Analog:** `tools/xtask/src/core_purity.rs` (whole module, 135 lines) and the dispatch in `main.rs:22-35`.
```rust
match args.first().map(String::as_str) {
    ...
    Some("core-purity") => core_purity::run(&args[1..], &workspace_root()),
    Some("port-status") => port_status::run(&args[1..], &workspace_root()),
```
Module contract: `pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String>`. The doc header lists the exit codes (`0 clean, 1 findings, 3 usage or I/O error`), and findings print as `path:line: token`. Extraction that reads upstream runs locally only, through `git show 14364e6c:` (same split as `port-status --capture`/`--check`). CI never reads upstream clones.

---

### `tracking/deviations/07-*.md`

**Analog:** `tracking/deviations/05-05-manipulation-inertia-follows-uno.md`. The format is one field per line (`kind:`, `files:`, `upstream:`, `reason:`, `evidence:`), and the file is named `<plan>-<slug>.md` (README). Needed for: no ScrollPresenter (D-01 / LAYT-05 wording), Uno-sourced DM seam, BuildTree budget on pump time, Repeater scope exclusions (LinedFlowLayout, SelectionModel), and ItemsStackPanel source if the owner picks Uno.

---

## Shared Patterns

### Static vtable + unit-struct entry points (every new type)
**Source:** `crates/uno-element/src/stack_panel.rs:42-57,161-175`, `user_control.rs:31-46,83-107`
**Apply to:** every new class
`pub(crate) static X_VTABLE: ClassVTable = ClassVTable { type_index, base: Some(&PARENT_VTABLE), ...slots, ..ClassVTable::EMPTY };` plus `pub struct X;` with `pub const fn class_vtable()` and `pub fn create()`, and one `VTABLES` line in `activation.rs`. No per-type startup registration.

### Class-specific overridables table
**Source:** `crates/uno-element/src/items_control.rs:79-138`; reader `class_vtable.rs:202-205`
**Apply to:** AutomationPeer `*Core`, Layout/VirtualizingLayout/ElementFactory overridables, the `IGeneratorHost` extension

### No borrow across callouts (ADR 0003)
**Source:** `layout_manager.rs:246-268` (take the batch, then raise); `items_control.rs:37-39` (take entries, reconcile, put back, queue re-entrant syncs)
**Apply to:** peer creation, factory/template calls, layout callbacks, EffectiveViewportChanged/Rendering/Navigating handlers

### Weak thread-local registries keyed by never-reused ids
**Source:** `items_control.rs:163-181`, `gesture_input.rs:30-35`
**Apply to:** DM handlers, peer cache, Rendering subscribers, RecyclePool, navigation cache

### Pump time, never a clock
**Source:** `composition_target.rs:46-49`, `inertia_processor.rs:120` (`DispatcherQueue::get_for_current_thread().and_then(|q| q.now_ns())`), `gesture_input.rs:428` (`request_frame`)
**Apply to:** fling/wheel sims, snap/indicator timers, BuildTreeScheduler, Rendering. `cargo xtask core-purity` enforces it.

### Typed errors, no panics at trust boundaries
**Source:** `layout_manager.rs:48-79` (`LayoutError`), `activation.rs:105-121` (`ActivationError`), `control.rs:398-413` (strict-mode diagnostic instead of a panic)
**Apply to:** `SetNavigationState`, `ChangeView`/offset validation, `GetTemplateChild` misses

### Read-only computed properties
**Source:** `tool_tip_template_settings.rs:64-84` (`set_value_internal`)
**Apply to:** TemplateSettings, `ScrollViewer.ExtentWidth`/`ViewportWidth`/`ScrollableWidth`, ScrollBar computed values

## No Analog Found

| File | Role | Data Flow | Reason |
|---|---|---|---|
| `crates/uno-theme-fluent/tests/template_contract.rs` (+ `contract/*.json`) | test | batch | Crate and base test come from Phase 6 (06-09), which has not been executed. Use RESEARCH Pattern 2 |
| `crates/uno-element/src/page.rs` | component | request-response | Created by 06-10 (not executed). If it is missing, build it from `user_control.rs` |
| `crates/uno-element/src/modern_collection_base_panel/*` (window/cache/container-mapper internals) | service | CRUD | No virtualising container manager exists in the repo. Only the panel and queue shapes transfer, so the algorithm comes from WinUI only (Uno has no Skia implementation, RESEARCH Pitfall 1) |
| TextBlock Text pattern (`TextAdapter`/`TextRangeAdapter`) | service | request-response | No text-range model exists. Port core `textadapter.cpp`/`textrangeadapter.cpp` directly |

## Metadata

**Analog search scope:** `crates/uno-props/src`, `crates/uno-element/src`, `crates/uno-element/tests`, `crates/uno-input/src`, `crates/uno-host-headless`, `tools/xtask/src`, `api/sources/overrides.json`, `tracking/deviations`, `tracking/upstream-tests`, `baseline/`
**Files scanned:** ~40 read or grepped
**Pattern extraction date:** 2026-12-18

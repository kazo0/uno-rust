# Phase 4: Styling, Templating, Animation and Binding - Pattern Map

**Mapped:** 2026-12-17
**Files analyzed:** 52 (new + modified, grouped; generated outputs counted once)
**Analogs found:** 48 / 52 (4 generated/markup-only files have no code analog)

## File Classification

### Wave 0 — workspace, foundations, API model

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `Cargo.toml` (workspace members + `[workspace.dependencies]` for 3 crates) | config | — | current `Cargo.toml` Phase 3 block (lines 17-46) | exact |
| `crates/uno-styling/Cargo.toml` + `src/lib.rs` | config + crate root | — | `crates/uno-props/Cargo.toml`, `crates/uno-props/src/lib.rs` | exact |
| `crates/uno-anim/Cargo.toml` + `src/lib.rs` | config + crate root | — | same | exact |
| `crates/uno-binding/Cargo.toml` + `src/lib.rs` | config + crate root | — | same | exact |
| `crates/uno-props/src/expression.rs` (new: `PropertyExpression` trait + per-object map) | service | event-driven | `crates/uno-props/src/dependency_object.rs` slots (`event_list`/`layout_state`/`render_state`), `crates/uno-props/src/dependency_property.rs` | role-match |
| `crates/uno-props/src/diagnostics.rs` (new: strict flag + records) | utility | event-driven | `crates/uno-element/src/live_tree.rs` thread-local observer, `crates/uno-props/src/theming.rs` listener | role-match |
| `crates/uno-props/src/namescope/*` (moved from `uno-element`) | service | CRUD | existing `crates/uno-element/src/namescope/*` | exact (move) |
| `crates/uno-props/src/theming.rs` (modify: walk property-held DOs, expression refresh) | service | event-driven | itself (lines 127-189) | exact |
| `crates/uno-props/src/value.rs` (modify: `StructValue::TimeSpan`/`RepeatBehavior`) | model | transform | itself (lines 36-49, 75-93) | exact |
| `crates/uno-props/src/property_system.rs` (modify: detach expression on local set/clear, `set_value_internal`) | service | CRUD | itself (lines 373-401, 481-540) | exact |
| `crates/uno-props/src/dependency_object.rs` (modify: expression-map slot + drain) | model | — | itself (lines 70-95, 288-315) | exact |
| `crates/uno-props/src/lib.rs` (modify: export new modules) | config | — | itself (lines 11-37) | exact |
| `crates/uno-types/src/repeat_behavior.rs` (new) + `types.rs` + `lib.rs` | model | transform | `crates/uno-types/src/duration.rs`, `key_time.rs` | exact |
| `api/sources/overrides.json` (modify: `Application`, markup types, `DefaultStyleKey`) | config | — | existing `add_type`/`set_member` patches (lines 1-60) | exact |
| `api/model/uno-api.json`, `ids.lock`, `bindings/c/uno.h` (regenerated) | generated | — | `cargo run -p api-gen -- generate` | n/a (generated) |
| `tracking/upstream-tests/uno/**/*.json` (re-disposition `awaiting:phase4:*`) | config | batch | `tracking/upstream-tests/README.md` + `cargo xtask port-status --capture` | exact |

### uno-styling (new crate)

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/resource_dictionary.rs` | model/store | CRUD | `crates/uno-element/src/observable_vector.rs`, `crates/uno-props/src/property_system.rs` sparse store | role-match |
| `src/resource_resolver.rs` | service | request-response | `crates/uno-element/src/namescope/mod.rs` (`find_name` walk) | role-match |
| `src/scoped_resources.rs` | service | request-response | `crates/uno-element/src/namescope/name_scope_root.rs` | role-match |
| `src/theme_resource.rs` | service | event-driven | `crates/uno-props/src/theming.rs` listener pattern | role-match |
| `src/framework_theming.rs` | service | event-driven | `crates/uno-text/src/font_details_cache.rs` provider install, `theming.rs` | role-match |
| `src/style.rs`, `src/setter.rs`, `src/setter_base_collection.rs` | model | CRUD | `crates/uno-props/src/dependency_object.rs`, `crates/uno-element/src/dependency_object_collection.rs` | role-match |
| `src/default_styles.rs` | service | CRUD | `crates/uno-element/src/activation.rs` (`VTABLES` binary-search registry) | role-match |
| `src/application.rs` | model | event-driven | `crates/uno-element/src/xaml_root.rs` (thread-local current) | role-match |
| `src/debug_settings.rs` | model | event-driven | `crates/uno-element/src/routed_event.rs` + `event_manager.rs` | role-match |

### uno-anim (new crate)

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/timeline.rs`, `src/storyboard.rs`, `src/parallel_timeline.rs` | model/engine | event-driven | `crates/uno-dispatch/src/dispatcher_timer.rs` (pump-driven state), `crates/uno-props/src/dependency_property.rs` | role-match |
| `src/time_manager.rs` | service | event-driven | `crates/uno-dispatch/src/dispatcher_timer.rs` + `crates/uno-host/src/lib.rs` timer state | role-match |
| `src/animation.rs`, `double_animation.rs`, `color_animation.rs`, `point_animation.rs` | engine | transform | `crates/uno-types/src/string_conversions.rs` (pure arithmetic/conversion) | partial |
| `src/key_frame*.rs`, `object_animation_using_key_frames.rs` | model | transform | `crates/uno-element/src/grid_definitions.rs` (keyed collection) | partial |
| `src/easing_functions.rs`, `key_spline.rs` | utility | transform | `crates/uno-types/src/duration.rs` (pure math) | role-match |
| `src/repeat_behavior.rs` (or in uno-types) | model | transform | `crates/uno-types/src/duration.rs` | exact |

### uno-binding (new crate)

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/bindable_object.rs` (D-03 trait + `DependencyObject` blanket impl) | service | event-driven | `crates/uno-meta/src/metadata_api.rs` + `crates/uno-props/src/dependency_object.rs` observers | role-match |
| `src/external_object_reference.rs` | model | event-driven | `crates/uno-props/src/solid_color_brush.rs` (`class_data` wrapper DO) | role-match |
| `src/property_path_parser.rs` | utility | transform | `crates/uno-types/src/string_conversions.rs` (`*_from_string` returning `Result<_, ConvertError>`) | exact |
| `src/property_path_listener.rs`, `*_path_step.rs` | service | event-driven | `crates/uno-element/src/observable_vector.rs` observer snapshots | role-match |
| `src/binding.rs`, `binding_expression.rs`, `relative_source.rs`, `binding_operations.rs` | service | event-driven | `crates/uno-props/src/theming.rs` listener + `property_system.rs` `dispatch_change` | role-match |
| `src/default_value_converter.rs`, `dynamic_value_converter.rs` | utility | transform | `crates/uno-types/src/string_conversions.rs` | role-match |

### uno-element (modifications + new modules)

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `src/framework_template.rs`, `control_template.rs`, `data_template.rs`, `items_panel_template.rs` | model | CRUD | `crates/uno-element/src/content_presenter.rs` class_data + vtable, `crates/uno-props/src/class_vtable.rs` | role-match |
| `src/template_binding_expression.rs` | service | event-driven | `crates/uno-props/src/theming.rs` listener; `property_system.rs::set_template_bound` | role-match |
| `src/control.rs` (extend: ApplyTemplate, GetTemplateChild, OnApplyTemplate) | controller | request-response | itself (lines 22-42) + `framework_element.rs` | exact |
| `src/framework_element.rs` (modify: `InvokeApplyTemplate` in `measure_core`) | controller | request-response | itself lines 204-295 | exact |
| `src/content_presenter.rs` (extend: ContentTemplate/Selector, DataContext) | controller | request-response | itself lines 233-270 | exact |
| `src/items_control.rs` (minimal, Open Question 6) | controller | CRUD | `crates/uno-element/src/items_presenter.rs`, `content_control.rs` | role-match |
| `src/visual_state_manager.rs`, `visual_state_group.rs`, `visual_state.rs`, `visual_transition.rs` | controller | event-driven | `crates/uno-element/src/event_manager.rs`, `layout_manager.rs` | role-match |
| `src/state_trigger*.rs`, `adaptive_trigger.rs` | model | event-driven | `crates/uno-element/src/routed_event.rs` | partial |
| `src/theme_animations.rs`, `theme_generator.rs`, `transition_target.rs`, `layout_transition.rs` | service | event-driven | `crates/uno-element/src/composition_target.rs`, `layout_manager.rs` | partial |
| `src/composition_target.rs` (modify: `TimeManager::tick(now_ns)` first in `frame`) | controller | event-driven | itself lines 41-71 | exact |
| `src/live_tree.rs` (modify: theme refs, bindings, built-in style, VSM init on enter) | service | event-driven | itself lines 92-112 | exact |
| `src/activation.rs` (modify: register new vtables in `VTABLES`) | config | — | itself lines 98-100 | exact |
| `src/lib.rs` (modify: modules + re-exports) | config | — | itself | exact |
| `src/namescope/` (delete, re-export from `uno_props::namescope`) | service | CRUD | existing namescope | exact (move) |

### Host, xtask, CI, tests

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `crates/uno-host/src/lib.rs` or new provider seam (system settings: HC, accent, base theme) | service | event-driven | `HostCallbacks` (lines 18-24) + `uno-text/src/font_details_cache.rs::install_font_provider` | role-match |
| `crates/uno-host-win32/src/*` (read system settings once) | provider | request-response | existing `host.rs` init | role-match |
| `crates/uno-host-headless/src/headless_host.rs` (install test settings) | provider | — | existing `install_committed_fonts` | exact |
| `tools/xtask/src/main.rs` (add strict-diagnostics gate) | config | — | existing `core_purity` dispatch (lines 22-45) | exact |
| `tools/xtask/src/strict_diagnostics.rs` (new gate, if a standalone scan is needed) | utility | batch | `tools/xtask/src/core_purity.rs` | exact |
| `.github/workflows/ci.yml` (add gate line) | config | — | existing `cargo xtask core-purity` step (line 46) | exact |
| `crates/uno-styling/tests/{resource_dictionary,theme_resource,style}.rs` | test | CRUD | `crates/uno-props/tests/precedence.rs` | exact |
| `crates/uno-anim/tests/{storyboard,easing,key_frames,dependent_seam}.rs` | test | event-driven | `crates/uno-dispatch/tests/dispatch.rs` | exact |
| `crates/uno-binding/tests/*.rs`, `diagnostics.rs` | test | event-driven | `crates/uno-props/tests/reentrancy.rs` | exact |
| `crates/uno-element/tests/{templates,visual_state_manager,data_templates,theme_flip,default_style,theme_animations,strict_diagnostics}.rs` | test | — | `crates/uno-element/tests/support/mod.rs` + `tests/namescope.rs` | exact |

---

## Pattern Assignments

### Crate root and manifest — `crates/uno-styling` (and `uno-anim`, `uno-binding`)

**Analog:** `crates/uno-props/Cargo.toml`, `crates/uno-props/src/lib.rs`

**Manifest pattern** (`crates/uno-props/Cargo.toml` lines 1-16):
```toml
[package]
name = "uno-props"
version = "0.0.0"
edition.workspace = true
publish = false

[lints]
workspace = true

[dependencies]
uno-base.workspace = true
uno-types.workspace = true
uno-meta.workspace = true
smallvec.workspace = true
bitflags.workspace = true
```
New crates depend on `uno-base`, `uno-meta`, `uno-props`, `uno-types` (all `.workspace = true`), and `uno-element` gains `uno-styling`, `uno-anim`, `uno-binding`. **No new crate may depend on `uno-element`.**

**Crate root pattern** (`crates/uno-props/src/lib.rs` lines 11-37):
```rust
#![forbid(unsafe_code)]

pub mod class_vtable;
...
pub use value::{StructValue, Value};
```
Every new crate opens with `#![forbid(unsafe_code)]` and flat `pub mod` + `pub use` re-exports (no barrel nesting).

**Workspace edit pattern** (`Cargo.toml` lines 28-46): add the three path entries in the `[workspace.dependencies]` block next to the Phase 3 block, once in the Wave 0 plan. `members` already globs `crates/*`, so only `[workspace.dependencies]` changes.

---

### `crates/uno-props/src/expression.rs` + `dependency_object.rs` + `property_system.rs` (F-1)

**Analog:** `crates/uno-props/src/dependency_object.rs`, `crates/uno-props/src/property_system.rs`

**Per-object type-erased slot** (`dependency_object.rs` lines 76-95) — model the expression map on the existing `render_state`/`layout_state` slots:
```rust
    event_list: RefCell<Option<Box<dyn Any>>>,
    layout_state: RefCell<Option<Box<dyn Any>>>,
    render_state: RefCell<Option<Box<dyn Any>>>,
    pub(crate) theme: RefCell<crate::theming::ThemeState>,
    parent: RefCell<Option<Weak<DependencyObject>>>,
```
Add `expressions: RefCell<...>` next to these, drained in `Owner::drain_owned` (lines 288-315) after the store. Expose `with_*`/`*_mut` accessors copied from `with_render_state` (lines 227-251).

**Write path that detaches expressions** (`property_system.rs` lines 383-401, 481-540):
```rust
    fn set_local(&self, property: PropertyIndex, value: Value, template_bound: bool) -> Result<(), PropertyError> {
        self.check_writable(property, &value)?;
        self.update(property, |entry| { ... });
        Ok(())
    }
    pub fn set_value(&self, property: PropertyIndex, value: Value) -> Result<(), PropertyError> {
        self.set_local(property, value, false)
    }
```
The expression detach belongs here (WinUI `UpdateEffectiveValue`, PropertySystem.cpp:1893-1894): copy the `Rc<dyn PropertyExpression>` out of the map before calling `on_detach`, never while holding a store borrow (ADR 0003).

**Internal read-only setter (F-6)** (`property_system.rs` lines 373-381):
```rust
    fn check_writable(&self, property: PropertyIndex, value: &Value) -> Result<(), PropertyError> {
        let info = self.resolve(property)?;
        if info.flags & PROP_FLAG_READ_ONLY != 0 {
            return Err(PropertyError::ReadOnly);
        }
        validate_for_set(value, &info)?;
        validate_float_value(property, value)?;
        self.validate_class(property, value)
    }
```
Add `pub(crate) fn set_value_internal` that repeats this minus the read-only branch, then calls `self.update(...)` so change callouts fire.

**Observer snapshot pattern** (`dependency_object.rs` lines 260-285, `property_system.rs` lines 699-718): clone observer records into a local `Vec`, release the borrow, then call; re-check registration before each call. Every new callback-holding structure (diagnostics listeners, binding listeners, VSM events) copies this shape.

**Existing precedence API the new code calls** (`property_system.rs` lines 481-518, 573-613):
```rust
object.set_value_with_source(prop, value, BaseSource::Style)?;
object.set_value_with_source(prop, value, BaseSource::BuiltInStyle)?;
object.set_template_bound(prop, value)?;
object.set_animated_value(prop, value)?;
object.clear_animated_value(prop)?;
let base = object.get_animation_base_value(prop);
```

---

### `crates/uno-props/src/diagnostics.rs` (F-2, D-06)

**Analog:** `crates/uno-element/src/live_tree.rs` (thread-local observer), `crates/uno-props/src/theming.rs` (listener type)

**Thread-local state + fn-pointer callback** (`live_tree.rs` lines 58-75):
```rust
pub type LiveTreeObserverFn = fn(&DependencyObject, bool);

thread_local! {
    static OBSERVER: Cell<Option<LiveTreeObserverFn>> = const { Cell::new(None) };
}

pub fn set_live_tree_observer(observer: Option<LiveTreeObserverFn>) {
    OBSERVER.with(|cell| cell.set(observer));
}
```
Diagnostics uses the same shape: a `thread_local!` `strict: Cell<bool>` plus a `RefCell<Vec<DiagnosticRecord>>`; `set_strict(bool)`, `take_records() -> Vec<DiagnosticRecord>`, `record(kind, target, property, key_or_path, reason)`. Records hold `Weak<DependencyObject>` (see `name_scope_root.rs` lines 32-44 for the weak-owner pattern). No environment/config read (core purity).

---

### `crates/uno-props/src/theming.rs` (F-4, RES-02/05)

**Analog:** itself, lines 127-189 and 49-57.

**Listener type + registration** (lines 49-57, 87-103):
```rust
pub type ThemeChangedFn =
    fn(ctx: *mut c_void, sender: &DependencyObject, old_theme: Theme, new_theme: Theme);
pub fn register_theme_changed_listener(object: &DependencyObject, callback: ThemeChangedFn, ctx: *mut c_void) -> u64;
```

**Iterative pre-order walk** (lines 141-158):
```rust
    let mut visited: Vec<Strong<DependencyObject>> = Vec::new();
    let mut stack: Vec<(Strong<DependencyObject>, Theme)> = Vec::new();
    apply_theme_to_node(object, theme, force_refresh);
    push_children(object, theme, &mut stack);
    while let Some((node, incoming)) = stack.pop() {
        let effective = requested_theme_override(&node, incoming);
        ...
    }
```
F-4 extends `push_children` to also push object-valued sparse properties (WinUI `NotifyThemeChangedCoreImpl`) so a `SolidColorBrush` held in a property is visited; skip DOs that are already tree children. Add the expression-map refresh call inside `apply_theme_to_node` (snapshot listener list first, lines 177-188).

**Leave-theme hook location:** `live_tree.rs` line 107 calls `uno_props::theming::apply_enter_theme(&element)` — extend here for live Enter theme-reference re-resolution.

---

### `crates/uno-props/src/namescope/*` (F-3 move)

**Analog:** existing `crates/uno-element/src/namescope/*.rs` (verbatim move; imports already only `uno_base` + `uno_props::DependencyObject`).

**Registration / lookup pattern** (`template_namescope.rs` lines 29-59):
```rust
    pub fn register_name(&self, name: &str, element: &Strong<DependencyObject>) -> Result<(), NameScopeError> {
        let Some(owner) = self.owner.upgrade() else { return Err(NameScopeError::OwnerReleased); };
        with_root(|root| {
            let result = root.register_name(&owner, NameScopeType::TemplateNameScope, name, element);
            if result.is_ok() { root.set_templated_parent(element, &owner); }
            result
        })
    }
```
`uno-element/src/namescope/mod.rs` becomes `pub use uno_props::namescope::*;` so `crates/uno-element/tests/namescope.rs` keeps compiling. `NameScopeRoot::templated_parent` (lines 166-174) is the source for `RelativeSource TemplatedParent` and `GetTemplateChild`.

---

### `crates/uno-props/src/value.rs` + `crates/uno-types/src/repeat_behavior.rs` (F-5)

**Analog:** `crates/uno-props/src/value.rs` lines 36-49, 75-93; `crates/uno-types/src/duration.rs`

```rust
pub enum StructValue {
    Point(Point), Size(Size), Rect(Rect), Thickness(Thickness), CornerRadius(CornerRadius),
    Color(Color), GridLength(GridLength), Duration(Duration), KeyTime(KeyTime),
    Matrix(Matrix), FontWeight(FontWeight),
}
```
Add `TimeSpan(i64)` and `RepeatBehavior(RepeatBehavior)` arms + `type_id()` + `zero_of_struct` + `struct_from_fields` entries, and the matching `uno_types::types::{TimeSpan, RepeatBehavior}` types (mirror `duration.rs`: enum variants, `Display`, `*_from_string` returning `Result<_, ConvertError>`).

---

### `crates/uno-styling/src/resource_dictionary.rs` + `resource_resolver.rs` (RES-01)

**Analog:** `crates/uno-element/src/observable_vector.rs` (collection + observers), `crates/uno-element/src/namescope/mod.rs` (tree walk lookup)

**Change-notifying collection pattern** (`observable_vector.rs` lines 106-112, 245-263):
```rust
pub struct ObservableVector {
    items: RefCell<Vec<Value>>,
    observers: RefCell<Vec<VectorObserver>>,
    pending: RefCell<VecDeque<(CollectionChange, u32)>>,
    dispatching: Cell<bool>,
}
pub fn add_vector_changed(&self, callback: VectorChangedFn, ctx: *mut c_void) -> u64 { ... }
```
`ResourceDictionary` stores entries keyed by `ResourceKey` (string interned or `TypeIndex`); lazy entries are `fn(&Ctx) -> Value` factories (fn pointers, not closures); `MergedDictionaries`/`ThemeDictionaries` are `ObservableVector`-like lists. Merge-cycle detection: an explicit stack over the merged graph, returning an error (Uno `Given_ResourceDictionary_MergeCycle.cs`).

**Parent-chain lookup** (`namescope/mod.rs` lines 128-135):
```rust
    let mut parent = element.parent();
    while let Some(current) = parent {
        if root.has_name_scope(&current, NameScopeType::StandardNameScope) {
            return root.get_named_object(&current, NameScopeType::StandardNameScope, name);
        }
        parent = current.parent();
    }
```
Copy this iterative parent walk (never recursion) for element → parent → Application → framework lookup.

---

### `crates/uno-styling/src/theme_resource.rs`, `style.rs`, `default_styles.rs`, `application.rs`, `debug_settings.rs`

**Analog:** `crates/uno-props/src/theming.rs`, `crates/uno-props/src/property_system.rs`, `crates/uno-element/src/activation.rs`

- `ThemeResourceRef: PropertyExpression` lives in the F-1 expression map; `on_theme_changed` re-resolves and re-applies with `set_value_with_source` at the same `BaseSource`.
- Style application: unapply old setters via `clear_value_with_source(prop, BaseSource::Style)`, apply flattened `BasedOn` (explicit stack + cycle check), setter values at `BaseSource::Style` (`property_system.rs` lines 499-518).
- `default_styles`: a static/registry table keyed by `TypeIndex` like `activation.rs` lines 96-100 (`pub static VTABLES: &[&ClassVTable]` sorted by `TypeIndex`, binary search — no per-type startup registration). Per-library `ResourceDictionary` + framework dictionary.
- `Application`: thread-local `Current` (same shape as `namescope::ROOT` in `namescope/mod.rs` lines 61-68).
- `DebugSettings.BindingFailed`: event raise follows `uno-element/src/event_manager.rs::raise_direct_event` (see `layout_manager.rs` line 33 usage).

**API-model patch pattern** (`api/sources/overrides.json` lines 4-13):
```json
{
  "type": "Microsoft.UI.Xaml.Setter",
  "op": "set_member",
  "member": "Property",
  "value": { "name": "Property", "value_type": "Microsoft.UI.Xaml.DependencyProperty", "flags": [] },
  "reason": "..."
}
```
Each new type gets an `add_type` patch with a `reason` citing the upstream IDL/Uno file; run `cargo run -p api-gen -- generate`, then `cargo xtask capi-header-check`.

---

### `crates/uno-anim/src/*` (ANIM-01..04)

**Analog:** `crates/uno-dispatch/src/dispatcher_timer.rs` (pump-driven timer state), `crates/uno-props/src/property_system.rs` (animation modifier)

**Pump-driven tick, no clock** (`dispatcher_timer.rs` lines 30-44, 60-78):
```rust
pub type TickFn = extern "C" fn(*mut c_void);
thread_local! {
    static TIMERS: RefCell<HashMap<usize, Rc<RefCell<TimerState>>>> = RefCell::new(HashMap::new());
}
extern "C" fn on_host_timer(ctx: *mut c_void, _t: &mut TimerCtx) { ... }
```
`TimeManager` keeps active timelines in a thread-local `RefCell<Vec<...>>`, ticks from `now_ns` only, and exposes `has_active_timelines()`/`next_tick_ns()` (mirror `Dispatcher::next_wake`, `uno-host/src/lib.rs` lines 268-275). One active animation per (object, property) → remove old before starting new.

**Frame hook** (`crates/uno-element/src/composition_target.rs` lines 41-48):
```rust
pub fn frame(root: &ContentRoot, factory: &dyn DrawingFactory, now_ns: u64) -> Result<FrameSnapshot, LayoutError> {
    // Host-supplied time; animations arrive in a later plan.
    let _ = now_ns;
    update_layout(root)?;
```
Replace `let _ = now_ns;` with `uno_anim::time_manager::tick(now_ns);` (before layout, matching `CCoreServices::Tick`).

**Write-through precedence** (`property_system.rs` lines 571-613): every tick writes via `set_animated_value` / clears via `clear_animated_value`; `FillBehavior::Stop` clears so the base returns.

**Pure math pattern** (`crates/uno-types/src/duration.rs` lines 18-56): easing/keyframe math is plain pure functions with unit tests next to them; `easing_functions.rs` ports `EasingFunctions.cpp` exactly (Uno `Given_Ease.cs` oracle).

---

### `crates/uno-binding/src/*` (BIND-01/02/04)

**Analog:** `crates/uno-meta/src/metadata_api.rs`, `crates/uno-props/src/dependency_object.rs`, `crates/uno-types/src/string_conversions.rs`

**Name lookup / trait seam** (`metadata_api.rs` lines 170-201):
```rust
pub fn property_by_name(ty: TypeIndex, name: &str) -> Option<PropertyIndex> {
    let mut current = Some(ty);
    while let Some(t) = current {
        let info = type_info(t)?;
        if let Some(prop) = info.properties().into_iter().find(|p| p.name() == name) {
            return Some(prop.id());
        }
        current = info.base();
    }
    None
}
pub fn property_info(index: PropertyIndex) -> Option<PropRef> { ... }
```
`BindableObject`'s `DependencyObject` blanket impl is `property_by_name` + `get_value`/`set_value` + `register_property_changed_callback` (lines 260-285). Rust view-models go in `ExternalObjectReference` DO (`class_data` holds `Rc<dyn BindableObject>`, copied from `solid_color_brush.rs` lines 26-46 class_data pattern and `content_presenter.rs` lines 59-98).

**Parser pattern** (`crates/uno-types/src/string_conversions.rs` lines 286-360): `fn parse(input: &str) -> Result<T, ConvertError>` with offset+kind errors. `PropertyPathParser` returns `Result<Vec<PathStep>, ParseError>`; malformed paths become a `BindingPathBroken` diagnostic, never a panic.

**Re-entrancy rule** (Pitfall 3): snapshot the listener/step list, drop the borrow, then call `BindableObject::get`/converter — see `property_system.rs` lines 699-718 and `observable_vector.rs` lines 287-310 (pending queue for re-entrant notifications).

---

### `crates/uno-element/src/framework_template.rs` + `control.rs` + `framework_element.rs` (TMPL-01/02/05)

**Analog:** `crates/uno-element/src/content_presenter.rs`, `content_control.rs`, `framework_element.rs`

**Class vtable + class_data pattern** (`content_presenter.rs` lines 59-98):
```rust
pub(crate) struct ContentPresenterData {
    pub(crate) self_weak: Weak<DependencyObject>,
    pub(crate) child: Option<Strong<DependencyObject>>,
    pub(crate) child_is_generated: bool,
    pub(crate) extra: Option<Box<dyn Any>>,
}
pub(crate) static CONTENT_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTPRESENTER),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_content_presenter),
    validate_set: Some(...),
    on_property_changed: Some(...),
    drain_class_data: Some(...),
    for_each_child: Some(...),
    measure_override: Some(...),
    arrange_override: Some(...),
    ..ClassVTable::EMPTY
};
```
`Control` gains a `ControlData` class_data (template applied flag, built-in style applied flag, template namescope) and its vtable slots extend `CONTROL_VTABLE` (`control.rs` lines 22-31). `TemplateFactory` is `{ instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>, ctx: Option<Rc<dyn Any>> }` — fn pointer + `Rc<dyn Any>`, exactly the `drain_class_data`/`extra: Option<Box<dyn Any>>` style (binary-size rule: no stored closures).

**ApplyTemplate timing hook** (`framework_element.rs` lines 204-247): call `invoke_apply_template(element)` at the top of `measure_core` (WinUI `framework.cpp:1474-1498`), before `get_min_max`. `OnApplyTemplate` fires only for Control subclasses (vtable hook).

**Child replacement + live tree** (`content_presenter.rs` lines 233-270):
```rust
    if let Some(old) = old {
        if is_live(&old) { live_tree::leave(&old); }
        if old.parent().is_some_and(|parent| parent.ptr_eq(&host)) { old.set_parent(None); }
    }
    ...
    if let Some(child) = new_child {
        child.set_parent(Some(&host));
        if is_live(&host) { live_tree::enter(&child); let _ = request_raise_loaded_on_next_tick(); }
    }
```
Template instantiation, `ContentPresenter` template realisation and `ItemsControl` container creation all follow this exact parent/live-tree/invalidate sequence.

**Live-tree enter extension** (`live_tree.rs` lines 100-111): after `apply_enter_theme(&element)`, add expression-map refresh, built-in style (`ApplyBuiltInStyle` on Control), binding activation, and VSM trigger init.

**GetTemplateChild / VSM lookup** uses `TemplateNamescope::find_name` (`template_namescope.rs` lines 70-73); missing → `None` + strict diagnostic (`TemplatePartMissing`).

---

### `crates/uno-element/src/visual_state_manager.rs` + `visual_state_*.rs` (TMPL-04)

**Analog:** `crates/uno-element/src/event_manager.rs` (event raise), `crates/uno-element/src/content_presenter.rs` (property-changed vtable hook), `crates/uno-props/src/property_system.rs` (animation precedence)

- `GoToState` finds template root via `children_of`/first child (`live_tree.rs` line 82; WinUI `GetFirstChildNoAddRef`), reads `VisualStateGroups` attached property, finds state (missing → return `false`, strict diagnostic `VisualStateMissing`), then `set_animated_value` for setters and storyboard tick for transitions.
- Setters: `Setter.Target` (`Name.Property`) resolves through `TemplateNamescope::find_name`; writes at animation precedence via `set_animated_value`/`clear_animated_value` (Pitfall: never Local).
- Events `CurrentStateChanging`/`CurrentStateChanged`: raise through `raise_direct_event` (see `layout_manager.rs` lines 32-34 usage) with snapshot-then-call handlers.
- `CustomVisualStateManager` intercepts via a class vtable slot (pattern from `class_vtable.rs` lines 54-98, `find_*` helpers lines 120-186).

---

### `crates/uno-element/src/items_control.rs` + `content_presenter.rs` (TMPL-05)

**Analog:** `crates/uno-element/src/items_presenter.rs`, `content_control.rs`

- `ItemsControl` creates its items panel through `ItemsPresenter::set_items_panel` (`items_presenter.rs` lines 302-336) — copy the old-child leave / new-child enter sequence.
- `ContentPresenter` content-template path: `ContentTemplate` → `ContentTemplateSelector` (class vtable slot `select_template_core`) → implicit `DataTemplateKey` lookup; realised root gets DataContext = item and TemplatedParent = presenter.
- `ItemsPresenter`'s `header_host`/`footer_host` ContentPresenters are already in place (lines 71-82).

---

### `crates/uno-element/src/theme_animations.rs`, `theme_generator.rs`, `layout_transition.rs` (ANIM-03)

**Analog:** `crates/uno-element/src/composition_target.rs` (frame), `layout_manager.rs` (layout pass), `crates/uno-element/src/brush_paint.rs` / `solid_color_brush.rs` (brush mutation)

- Storyboard-generating theme animations use the same `TemplateContext`/namescope target lookup as VSM.
- Layout transitions (`Entrance/AddDelete/Reposition/Reorder`) hook `measure_core` (`framework_element.rs` line 204) — the layout manager is the driver (Pitfall 7); `TransitionTarget` keeps leaving elements alive like `layout_manager` keeps its pending queues.
- Transition targets animate `CompositeTransform` (`composite_transform.rs`) and `Opacity` through the same `set_animated_value` path.

---

### Host seams — system settings provider (D-02)

**Analog:** `crates/uno-host/src/lib.rs` `HostCallbacks` (lines 18-24), `crates/uno-text/src/font_details_cache.rs` `install_font_provider` (line 90), `crates/uno-host-headless/src/headless_host.rs` `install_committed_fonts`

**Host callback contract** (`uno-host/src/lib.rs` lines 18-24):
```rust
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostCallbacks {
    pub ctx: *mut c_void,
    pub wake: extern "C" fn(*mut c_void),
    pub request_frame: extern "C" fn(*mut c_void),
}
```
The provider follows the installed-thread-local provider pattern (`install_font_provider(Arc<dyn FontProvider>)`): a `thread_local!` slot with `install_system_settings(Arc<dyn SystemSettingsProvider>)` and a `notify_system_settings_changed()` that triggers the theme walk. `HostServices` does not exist in the tree yet — the analog seam is `HostCallbacks` plus this install pattern. Headless tests install a fixed provider (`HeadlessHost`); Win32 reads once at init (its own crate may read OS state; the core may not).

---

### xtask gate + CI (D-06)

**Analog:** `tools/xtask/src/main.rs` lines 22-45, `tools/xtask/src/core_purity.rs` lines 1-70, `.github/workflows/ci.yml` line 46

**Dispatch pattern** (`main.rs` lines 24-32):
```rust
    let result = match args.first().map(String::as_str) {
        Some("size") => size(&args[1..]),
        Some("image-diff") => image_diff::run(&args[1..], &workspace_root()),
        Some("stub-gate") => stub_gate::run(&args[1..], &workspace_root()),
        ...
        _ => Err("usage: ...".into()),
    };
```
A new `strict_diagnostics` module copies `core_purity.rs`'s `run(args, root) -> Result<ExitCode, String>` signature and scan-loop structure; CI adds `run: cargo xtask strict-diagnostics` next to `core-purity` (line 46). If the strict suite is just a Rust integration test that asserts `take_records().is_empty()`, the existing `cargo test --workspace` step already covers it (RESEARCH Wave 0 says no new job needed).

---

### Tests — ported upstream test convention

**Analog:** `crates/uno-props/tests/precedence.rs` lines 1-60, `crates/uno-element/tests/support/mod.rs`

**Header + helper pattern** (`precedence.rs` lines 1-16, 46-74):
```rust
//! Value precedence (OBJM-02) and ReadLocalValue / ClearValue semantics (OBJM-03): ...

use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_props::{BaseSource, ClassVTable, DependencyObject, ...};

fn new_test_type(prefix: &str) -> TypeIndex { register_type(...).expect(...) }
```
Ported Uno tests: snake_case of the upstream `When_...` name, file header carries `Tests: uno@2644c82a6f <path>`, and each asserts in the same run as the tracker expects (`tools/xtask/src/port_status.rs`). Element-level tests use `crates/uno-element/tests/support/mod.rs::TestRoot` (`new`, `layout`, `pump_at(now_ns)`) for the fake clock — `pump_at` is the storyboard/tick vehicle.

---

## Shared Patterns

### Precedence store writes
**Source:** `crates/uno-props/src/property_system.rs` lines 481-613
**Apply to:** Style setters, VSM setters, animations, TemplateBinding, binding expression writes, ThemeResource re-resolution
```rust
set_value_with_source(prop, value, BaseSource::Style)?;      // Style
set_value_with_source(prop, value, BaseSource::BuiltInStyle)?; // DefaultStyle
set_template_bound(prop, value)?;                              // TemplateBinding
set_animated_value(prop, value)?;                              // Storyboard / VSM setter
clear_animated_value(prop)?;                                   // FillBehavior=Stop / state exit
```

### No borrow held across callbacks (ADR 0003)
**Source:** `crates/uno-props/src/property_system.rs` lines 699-718, `crates/uno-element/src/observable_vector.rs` lines 287-310
**Apply to:** Every new callback path: expression detach, theme listeners, binding listeners, VSM events, converter calls, template instantiation
```rust
let snapshot: Vec<Observer> = self.observers.borrow().iter().filter(...).copied().collect();
for observer in snapshot {
    let still_registered = self.observers.borrow().iter().any(|c| ...);
    if still_registered { (observer.callback)(observer.ctx, sender, &change); }
}
```

### Iterative walks with cycle guards
**Source:** `crates/uno-props/src/theming.rs` lines 141-158, `crates/uno-element/src/live_tree.rs` lines 92-112
**Apply to:** Resource parent/merged-dict lookup, BasedOn flattening, template instantiation, theme walk, binding path chains
Explicit `Vec` stack; `processing`/visited guards; error on cycle (Uno merge-cycle tests).

### Fn pointers over stored closures (binary-size rule)
**Source:** `crates/uno-props/src/class_vtable.rs` lines 24-48, `crates/uno-element/src/observable_vector.rs` line 93, `crates/uno-props/src/theming.rs` line 49
**Apply to:** `TemplateFactory::instantiate`, `BindableObject` callbacks, converter hooks, diagnostics, provider interfaces; `Rc<dyn Any>` context only where WinUI's context is genuinely open-ended (`TemplateContext`, `ExternalObjectReference`).

### API model + generated bindings
**Source:** `api/sources/overrides.json`, `crates/uno-element/src/activation.rs` lines 96-100
**Apply to:** Any new public type (`Application`, markup types, `DefaultStyleKey`) — patch `overrides.json` with a `reason`, run `api-gen generate` (append-only `ids.lock`), register a vtable in `VTABLES` if activatable, run `cargo xtask capi-header-check`.

### Port headers
**Source:** every `crates/*/src/*.rs` header (e.g. `theming.rs` lines 1-23, `content_presenter.rs` lines 1-29)
**Apply to:** Every new source file
```rust
//! Port of:
//!   winui@14364e6c <path>
//!   uno@2644c82a6f <path>
//! Implements: Microsoft.UI.Xaml.X   (omit for internal types, Pitfall 8)
//! Tests: uno@2644c82a6f <path>
```
One upstream file → one Rust file; read upstream with `git show 14364e6c:<path>` (working tree is 1.8-stable, Pitfall 5).

### Core purity
**Source:** `tools/xtask/src/core_purity.rs`
**Apply to:** All new crates and modules — no `thread::spawn`, `thread::Builder`, `thread::sleep`, `Instant::now`, `SystemTime`; time only from `now_ns`.

---

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `api/model/uno-api.json`, `ids.lock`, `bindings/c/uno.h` | generated | — | Produced by `api-gen`; no hand-written analog |
| `crates/uno-anim/src/easing_functions.rs` | utility | transform | No existing curve-evaluation code; port `EasingFunctions.cpp` (353 lines) directly with Uno `Given_Ease.cs` tests |
| `crates/uno-element/src/state_trigger*.rs`, `adaptive_trigger.rs` | model | event-driven | No trigger mechanism exists; follow `routed_event.rs` + `event_manager.rs` callback shapes and WinUI `CVisualStateManager2` trigger loop |
| `crates/uno-element/src/layout_transition.rs` / `transition_target.rs` | service | event-driven | No layout-transition infra; hook `measure_core` and port `LayoutTransition_partial.cpp` / `TransitionTarget.cpp` (Pitfall 7, budget separately) |

## Metadata

**Analog search scope:** `crates/uno-props/src`, `crates/uno-element/src`, `crates/uno-element/tests`, `crates/uno-types/src`, `crates/uno-dispatch/src`, `crates/uno-host*/src`, `crates/uno-text/src`, `crates/uno-meta/src`, `tools/xtask/src`, `api/sources`, `tracking/upstream-tests`, `Cargo.toml`, `.github/workflows/ci.yml`
**Files scanned:** ~35 files (all git-tracked; no gitignored mirrors referenced)
**Pattern extraction date:** 2026-12-17

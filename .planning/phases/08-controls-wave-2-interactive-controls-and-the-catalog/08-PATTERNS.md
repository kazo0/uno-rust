# Phase 8: Controls Wave 2 - Interactive Controls and the Catalog - Pattern Map

**Mapped:** 2026-12-18
**Files analyzed:** 40 new/modified files and file groups (the per-upstream-file control families `buttons/`, `range/`, `text_editing/`, `selectors/`, `flyouts/`, `commands/`, `layout_controls/`, `navigation/`, `tabs/`, `automation/peers/` are counted once each)
**Analogs found:** 38 / 40

All analog paths below are git-tracked source (checked with `git ls-files`). Phase 6 and Phase 7 are planned but not executed at mapping time: `crates/uno-xaml`, `crates/uno-theme-fluent`, `crates/uno-element/src/automation/`, `page.rs`, `button.rs`, `frame.rs`, `scroll_viewer/` and `template_contract.rs` do not exist yet. They are listed as dependencies, never as analogs. No mirror/gitignored paths are used.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `api/sources/overrides.json` (MOD: one batch of 40+ `add_type`/`set_member`) | config (API model) | batch | same file, `PointerPointProperties`/`Compositor` `add_type` patches (lines 1-60) | exact |
| `ids.lock`, `api/model/uno-api.json`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h` (regen) | generated | batch | `cargo run -p api-gen` output | exact (regenerate, never hand-edit) |
| `crates/uno-element/src/lib.rs` (MOD: `pub mod` + re-exports) | config | — | same file lines 15-131, 133-327 | exact |
| `crates/uno-element/src/activation.rs` (MOD: `VTABLES` entries for Tier 2 types) | config | request-response | same file lines 124-175 | exact |
| `crates/uno-element/src/text_editing/mod.rs` (NEW: `TextEditModel`, UTF-16 bridge) | service (editing core) | transform | `crates/uno-element/src/sample_edit.rs` (UTF-16 insert/delete, surrogate pairing) + `text_input.rs` (`utf16_floor`) | role-match |
| `crates/uno-element/src/text_editing/text_box.rs` (NEW) | component (control) | event-driven | `crates/uno-element/src/tool_tip.rs` + `control.rs` + `sample_edit.rs` | role-match |
| `crates/uno-element/src/text_editing/password_box.rs`, `number_box.rs`, `auto_suggest_box.rs` (NEW) | component (control) | event-driven | same as `text_box.rs`; `number_box` wraps `TextBox` (RESEARCH Pattern 2) | role-match |
| `crates/uno-element/src/text_editing/text_selection.rs`, `text_command_bar_flyout.rs` (NEW) | component | event-driven | `crates/uno-element/src/text_block.rs` + `menu_flyout.rs` | partial |
| `crates/uno-element/src/buttons/*.rs` (NEW: hyperlink_button, toggle_button, check_box, radio_button, toggle_switch; button.rs extends 06-09) | component (control) | event-driven | `crates/uno-element/src/tool_tip.rs` (ContentControl subclass, vtable, header) + `content_control.rs` | role-match |
| `crates/uno-element/src/range/slider.rs`, `progress_bar.rs`, `progress_ring.rs` (NEW; range_base/thumb/repeat_button from 07-16) | component (control) | event-driven | `crates/uno-element/src/tool_tip.rs` + `control.rs` | role-match |
| `crates/uno-element/src/selectors/list_box.rs`, `list_view.rs`, `grid_view.rs`, `flip_view.rs` (NEW) | component (control) | CRUD + event-driven | `crates/uno-element/src/items_control.rs` + `tool_tip.rs` | role-match |
| `crates/uno-element/src/flyouts/*.rs` (MOD in place: flyout_base/flyout/menu_flyout/flyout_presenter; NEW menu_flyout_item, menu_flyout_presenter, menu_flyout_sub_item, toggle_menu_flyout_item, radio_menu_flyout_item, content_dialog) | component (control) | event-driven | `crates/uno-element/src/menu_flyout.rs` lines 47-90 (retrofit the D-09 presenter) | exact (extend in place) |
| `crates/uno-element/src/commands/command_bar.rs`, `app_bar_button.rs`, `app_bar_toggle_button.rs`, `app_bar_separator.rs` (NEW) | component (control) | event-driven | `crates/uno-element/src/tool_tip.rs` | role-match |
| `crates/uno-element/src/layout_controls/split_view.rs`, `expander.rs`, `info_bar.rs` (NEW) | component (control) | event-driven | `crates/uno-element/src/tool_tip.rs` + `control.rs` | role-match |
| `crates/uno-element/src/navigation/navigation_view*.rs` (NEW, 4+ files) | component (control family) | event-driven | `crates/uno-element/src/tool_tip.rs` + `items_control.rs` | role-match |
| `crates/uno-element/src/tabs/tab_view*.rs` (NEW, 3 files) | component (control family) | event-driven | `crates/uno-element/src/tool_tip.rs` + `items_control.rs` | role-match |
| `crates/uno-element/src/*_template_settings.rs` (NEW per control that has one) | model | CRUD | `crates/uno-element/src/tool_tip_template_settings.rs` | exact |
| `crates/uno-element/src/automation/peers/*.rs` (NEW, one per WinUI `*AutomationPeer_Partial.cpp`) | model | request-response | `crates/uno-element/src/tool_tip_template_settings.rs` (small DO type with vtable) + Phase 7 `automation/` base (not yet built) | role-match |
| `crates/uno-styling/src/framework_theming.rs` (MOD: built-in HC system-color defaults, in-place HC dictionary update) | service (styling) | event-driven | same file lines 212-330 | exact |
| `crates/uno-styling/src/resource_resolver.rs` (MOD: `UpdateSystemColorAndBrushResources` in place) | service (styling) | event-driven | same file + `resource_dictionary.rs` `HighContrast` selection (lines 530-580) | exact |
| `crates/uno-text/src/text_run_properties.rs` (MOD: change notification on `set_text_scale_factor`) | service (text) | event-driven | same file lines 26-42; mirror `notify_theme_changed_roots` in `framework_theming.rs:205-210` | exact |
| `crates/uno-element/src/text_block.rs` (MOD: text-scale invalidation walk) | component | event-driven | same file + `framework_theming.rs` live-root walk (lines 161-210) | exact |
| `crates/uno-host/src/services.rs` (MOD, only if host owns settings: append-only slots) | config (ABI vtable) | request-response | same file lines 39-71, 115-149 | exact |
| `crates/uno-host-win32/src/host.rs` (MOD: `WM_SETTINGCHANGE` re-install + `notify_system_settings_changed`, text-scale read) | host | event-driven | same file `install_platform_system_settings` lines 566-720 | exact |
| `crates/uno-host-headless/src/headless_host.rs` (MOD: settings/text-scale helper for goldens) | host (test) | request-response | same file + `golden.rs` | exact |
| `apps/catalog/Cargo.toml` (NEW) | config | — | `apps/hello/Cargo.toml` | exact |
| `apps/catalog/build.rs` (NEW: embed `pages/*.xaml`) | utility (build script) | file-I/O | Phase 6 `uno-theme-fluent` embed (not yet built) | none yet |
| `apps/catalog/pages/*.xaml` (NEW, ~10-14 family pages) | config (data) | — | Phase 6 Fluent XAML corpus (not yet built); WinUI Gallery page shape | none yet |
| `apps/catalog/src/main.rs` (NEW: Win32 run + headless mode + flags) | app | request-response | `apps/hello/src/main.rs` lines 28-89, 188-248 | exact |
| `apps/catalog/src/shell.rs` (NEW: NavigationView + Frame + settings area) | component (app shell) | event-driven | Phase 7 `Frame`/`Page` (not yet built) + 08-08 NavigationView | none yet |
| `apps/catalog/src/settings.rs` (NEW: `SystemSettingsProvider` + text scale wiring) | service (app settings) | event-driven | `framework_theming.rs` `FixedSystemSettings`/`install_system_settings`/`notify_system_settings_changed` lines 45-125, 199-201 | exact |
| `apps/catalog/src/pages.rs` (NEW: page registry / loader glue) | service (app) | request-response | `apps/hello/src/scene.rs` (scene registry) + Phase 6 loader (not yet built) | partial |
| `apps/catalog/tests/catalog_pages.rs`, `catalog_a11y.rs`, `goldens_catalog.rs` (NEW) | test | batch | `apps/hello/tests/combined.rs` + `crates/uno-host-headless/tests/goldens_border.rs` | exact |
| `Cargo.toml` (MOD: workspace members += `apps/catalog`) | config | — | same file line 3 | exact |
| `tools/oracles/uno-capture/Program.cs` (MOD: `--theme`, `--text-scale` flags) + `Scenes/Catalog*Scene.cs` (NEW) | tool (oracle) | file-I/O | `tools/oracles/uno-capture/Program.cs` lines 20-115 + `Scenes/ElementSceneBase.cs` | exact |
| `tools/xtask/src/image_diff.rs` (MOD only if subdirectory goldens; default: flat names, no change) | utility (CI tool) | batch | same file lines 274-330 (`all`) | exact |
| `tools/xtask/src/main.rs` + phase-gate module (MOD: `awaiting:phase8` check) | utility (CI tool) | batch | `tools/xtask/src/main.rs` lines 15-38 + `port_status.rs` | exact |
| `crates/uno-theme-fluent/tests/contract/*.json` (NEW, one per control) | test (data-driven) | batch | Phase 7 07-02 `template_contract.rs` (not yet built) | none yet |
| `crates/uno-element/tests/*.rs` (NEW per family: buttons, range, text_input, selectors, dropdowns, flyouts, commands, navigation_view, tab_view, automation_tier2) | test | mixed | `crates/uno-element/tests/tool_tip.rs` + `support/mod.rs` | role-match |
| `crates/uno-styling/tests/high_contrast.rs` (NEW) | test | CRUD | `crates/uno-element/tests/tool_tip.rs` + `resource_dictionary.rs` tests | role-match |
| `tracking/upstream-tests/**.json` (MOD: re-disposition 74 `awaiting:phase8:*` rows) | config (tracker) | — | `tracking/upstream-tests/.../Given_ToolTip.cs.json` | exact |
| `tracking/deviations/08-*.md` (NEW: text-input Uno source, A11Y-02/A11Y-03 scope, HC/text-scale) | config (docs) | — | `tracking/deviations/05-20-menu-flyout-presenter.md` | exact |
| `.github/workflows/ci.yml` (MOD: catalog build, goldens, keyboard/theme/text-scale runs) | config | — | same file `image-diff` job (lines 152-220) and test job (lines 40-85) | exact |

## Pattern Assignments

### Every new Rust source file: module header and port-tracker tags (all `crates/uno-element/src/**`, `crates/uno-styling/src/**`, `crates/uno-text/src/**`)

**Analog:** `crates/uno-element/src/tool_tip.rs` lines 1-22; `crates/uno-element/src/menu_flyout.rs` lines 1-31; `crates/uno-styling/src/framework_theming.rs` lines 1-19.

```rust
//! `Microsoft.UI.Xaml.Controls.ToolTip`: the open/close/placement members of WinUI's tooltip
//! with a code-built presenter (TREE-08, D-09, D-10, D-11).
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ToolTip_Partial.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ToolTip/ToolTip.cs
//! Implements: Microsoft.UI.Xaml.Controls.ToolTip
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs
//!
//! <prose: what is ported with :line ranges; what is deferred to which plan, never stubbed>
```

`Port of:` / `Implements:` / `Tests:` lines are machine-read by `port-status`. Every WinUI citation must be read with `git show 14364e6c:<path>` (the WinUI working tree is on 1.8-stable, RESEARCH Pitfall 10). Uno-only sources (the text-editing model, RESEARCH Pattern 2) list only `uno@` lines and need a deviation file (`tracking/deviations/08-03-text-input-uno-source.md`). `#![forbid(unsafe_code)]` holds everywhere except `uno-base`, `uno-capi`, FFI and host crates (`crates/uno-element/src/lib.rs:13`).

---

### `api/sources/overrides.json` (single batch, one task, before controls fan out)

**Analog:** existing patches in `api/sources/overrides.json` (top-level `{"patches": [...]}`, 50 ops today: `add_type` and `set_member`).

```json
{
  "type": "Microsoft.UI.Xaml.Controls.ProgressBar",
  "op": "add_type",
  "value": {
    "name": "Microsoft.UI.Xaml.Controls.ProgressBar",
    "kind": "class",
    "flags": [],
    "properties": [
      { "name": "IsIndeterminate", "value_type": "Boolean", "flags": [] }
    ]
  },
  "reason": "Not present in XamlOM at winui@14364e6c (XamlOM does not cover controls/dev). Transcribed from src/controls/dev/ProgressBar/ProgressBar.idl at 14364e6c (D-09, D-22)."
}
```

Rules (from RESEARCH §API-model additions): batch all 40+ types (`ProgressBar`, `ProgressRing`, `NumberBox`, `Expander`, `InfoBar`, the whole `NavigationView`/`TabView` families, their peers, `TemplateSettings`, enums, `TextCommandBarFlyout`, `CommandBarFlyout`, `RadioMenuFlyoutItem`, `HyperlinkAutomationPeer`) in the foundation plan, transcribe each from its `.idl` at the pin, give every patch a `reason`, regenerate once (`cargo run -p api-gen`, `cargo xtask capi-header-check`). Control plans never edit this file, `ids.lock`, `uno-api.json`, `activation.rs` or `lib.rs` in parallel (RESEARCH Pitfall 8, Phase 7 Pitfall 9).

---

### `crates/uno-element/src/activation.rs` (register every new activatable type)

**Analog:** same file lines 124-175, `VTABLES` sorted by `TypeIndex`.

```rust
pub static VTABLES: &[&ClassVTable] = &[
    UIElement::class_vtable(),                  // 1
    Border::class_vtable(),                     // 2
    ...
    MenuFlyout::class_vtable(),                 // 343 TYPE_MENUFLYOUT
    ...
    crate::tool_tip::ToolTip::class_vtable(),   // 467 TYPE_TOOLTIP
    ...
];
```

Add one sorted entry per new control/template-settings type with the `TYPE_*` constant from `uno_meta::tables` and its numeric id as the trailing comment. `Frame.Navigate` (Phase 7) activates pages by `TypeName` through `activate_type`; the catalog's page types register here too.

---

### Every Tier 2 control (`crates/uno-element/src/{buttons,range,selectors,commands,layout_controls,navigation,tabs,text_editing}/*.rs`)

**Analog:** `crates/uno-element/src/tool_tip.rs` (header, vtable, `create_*`, public entry struct) and `crates/uno-element/src/content_control.rs` lines 47-55; `crates/uno-element/src/control.rs` lines 64-75, 335-338, 398-413.

Vtable shape (`content_control.rs:47-55`):
```rust
pub(crate) static CONTENT_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTCONTROL),
    base: Some(&CONTROL_VTABLE),
    create: Some(create_content_control),
    validate_set: Some(content_control_validate_set),
    on_property_changed: Some(content_control_property_changed),
    for_each_child: Some(content_control_for_each_child),
    drain_class_data: Some(control_drain_class_data),
    ..ClassVTable::EMPTY
};

fn create_content_control(type_index: TypeIndex) -> Strong<DependencyObject> {
    create_control_with(type_index, &CONTENT_CONTROL_VTABLE)
}
```

Public entry-point shape (`tool_tip_template_settings.rs:43-85`, `control.rs:341-413`): a zero-sized `pub struct ControlName;` with `pub const fn class_vtable()`, `pub fn create()`, property accessors that read/write via `PropertyIndex(PROP_*)` and `get_value`/`set_value`/`set_value_internal`, and `GetTemplateChild` through `Control::get_template_child` (`control.rs:398-413`) so strict mode records `TemplatePartMissing`.

Overrides (`control.rs:335-338`): `on_apply_template` runs after the template root is wired and TemplateBindings attach; `GoToState` calls go there, using the template state names from the contract JSON. No `RefCell` borrow may be held across a callback (ADR 0003). New types are table-only until their plan lands; never `todo!()`/`unimplemented!()`.

`TemplateSettings` (`tool_tip_template_settings.rs:27-31, 49-84`):
```rust
pub(crate) static TOOL_TIP_TEMPLATE_SETTINGS_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_TOOLTIPTEMPLATESETTINGS),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    ..ClassVTable::EMPTY
};
// owner writes through set_value_internal so bindings follow; app code gets PropertyError::ReadOnly
```

One `*_template_settings.rs` per control that declares one in its IDL (`ProgressBarTemplateSettings`, `ProgressRingTemplateSettings`, `ExpanderTemplateSettings`, `InfoBarTemplateSettings`, `NavigationViewTemplateSettings`, `NavigationViewItemPresenterTemplateSettings`, `TabViewItemTemplateSettings`).

---

### `crates/uno-element/src/text_editing/*` (shared editing core, Gray Area A)

**Analog:** `crates/uno-element/src/sample_edit.rs` lines 77-119, 253-327; `crates/uno-element/src/text_input.rs` lines 50-76, 131-151, 212-233.

UTF-16 editing helpers to extend (`sample_edit.rs:77-119`): `insert_utf16` splices UTF-16 code units; `insert_code_unit` pairs surrogate halves via `pending_high`; `delete_previous_code_point` removes a full surrogate pair. Keep public indices in UTF-16 and convert only at the UTF-8 storage boundary, reusing `text_input::utf16_floor` (`text_input.rs:212-225`):
```rust
pub(crate) fn utf16_floor(text: &str, offset: u32) -> u32 {
    let mut units = 0u32;
    for ch in text.chars() {
        let len = ch.len_utf16() as u32;
        if offset < units + len { return units; }
        units += len;
        if offset == units { return units; }
    }
    units
}
```

IME seam registration (`sample_edit.rs:297-309`, `text_input.rs:53-76`): a `TextInputClient` function-pointer table with a context pointer (never a stored closure); `composition_started/updated/committed/cancelled`, `caret_rect`, `input_scope`; call `notify_caret_changed(&element)` after any caret move (no state borrow held while it runs, `sample_edit.rs:153-162`); password scope disables IME (`text_input.rs:106-109`). Replace the `sample_edit.rs` leaked `thread_local` `EDITS` map with per-object class data on the control (its own `ponytail:` comment at lines 50-51 names Phase 8 as the upgrade point).

---

### `crates/uno-element/src/flyouts/*` (retrofit the D-09 presenter in place)

**Analog:** `crates/uno-element/src/menu_flyout.rs` lines 47-90 and its deviation `tracking/deviations/05-20-menu-flyout-presenter.md`.

```rust
pub(crate) fn create_presenter(flyout: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let presenter = ContentControl::create();
    let panel = StackPanel::create();
    let _ = ContentControl::set_content(&presenter, Value::Object(panel));
    let style = flyout.get_value(PropertyIndex(PROP_MENUFLYOUT_MENUFLYOUTPRESENTERSTYLE));
    apply_presenter_style(&presenter, &style);
    presenter
}
```
Plan 08-06 replaces this code-built `ContentControl`/`StackPanel` with `MenuFlyoutPresenter` (an `ItemsControl` subclass) + item types + TemplateSettings + peers + Fluent default style, and keeps the deviation record until the presenter matches upstream. `MenuFlyout::show_at_point` (lines 114-122) shows the `FlyoutShowOptions` path; `flyout_base.rs` owns lifecycle/light dismiss/placement.

---

### `crates/uno-styling/src/framework_theming.rs` + `resource_resolver.rs` (HC system colors, in-place update)

**Analog:** same files — `SystemSettingsProvider` lines 30-43, `FixedSystemSettings` lines 45-99, `install_system_settings`/`notify_system_settings_changed` lines 116-125, 196-210, `system_resource` lines 311-330; `resource_dictionary.rs` HighContrast selection lines 530-580.

```rust
pub trait SystemSettingsProvider {
    fn base_theme(&self) -> Theme;
    fn high_contrast(&self) -> bool;
    fn accent_color(&self) -> Color;
    fn system_color(&self, _key: &str) -> Option<Color> { None }
}

pub fn notify_system_settings_changed() {
    notify_theme_changed_roots();
}
```
Missing work (RESEARCH Pattern 4): built-in system-color table so `SystemAltHighColor` etc. resolve without a provider (`system_resource` currently returns `None` when no provider is installed, lines 313-316); port `RebuildColorAndBrushResources` + `UpdateSystemColorAndBrushResources` so an existing `HighContrast` dictionary is updated in place and merged dictionaries are updated, restoring defaults lazily. `FixedSystemSettings` is the catalog/test provider (base theme + `high_contrast` + `palette`).

---

### `crates/uno-text/src/text_run_properties.rs` + `crates/uno-element/src/text_block.rs` (text-scale invalidation)

**Analog:** `text_run_properties.rs` lines 26-42; mirror the live-root walk in `framework_theming.rs` lines 155-210.

```rust
pub fn set_text_scale_factor(scale: f32) {
    if scale.is_finite() && scale > 0.0 {
        TEXT_SCALE_FACTOR.with(|cell| cell.set(scale));
    }
}
```
Add a notification (mirroring `notify_theme_changed_roots`) that walks live roots and invalidates text measure, honouring `IsTextScaleFactorEnabled` (RESEARCH Pitfall 6). Tests assert existing text re-lays out after `set_text_scale_factor(1.5)`.

---

### `crates/uno-host-win32/src/host.rs` (runtime HC/theme/text-scale changes)

**Analog:** same file `install_platform_system_settings` lines 566-570 and `read_platform_system_settings` lines 699-720.

```rust
/// Installs the host's system-settings provider once at init (D-02): the host crate may read
/// OS state, the core never does. `WM_SETTINGCHANGE` handling is deferred to A11Y-02.
fn install_platform_system_settings() {
    uno_styling::framework_theming::install_system_settings(read_platform_system_settings());
}
```
Add a `WM_SETTINGCHANGE` handler that re-reads the provider and calls `notify_system_settings_changed()`, and read OS text scale (registry `Software\Microsoft\Accessibility\TextScaleFactor`, assumption A4 — verify before implementing) then `set_text_scale_factor` + invalidation. Host crate is allowed `unsafe`; core is not.

---

### `crates/uno-host/src/services.rs` (only if the Win32 host owns settings; append-only)

**Analog:** same file lines 39-71 (`#[repr(C)] HostServices`), lines 115-130 (`install`), lines 141-149 (`request_frame` wrapper).

```rust
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HostServices {
    pub size: u32,
    pub abi_version: u32,
    pub ctx: *mut c_void,
    pub request_frame: Option<extern "C" fn(ctx: *mut c_void, window: u64)>,
    ...
    pub get_hover_time_ms: Option<extern "C" fn(ctx: *mut c_void) -> u32>,
}
```
Append new `Option<extern "C" fn(...)>` fields at the end only; keep `size`/`abi_version` semantics and the unit tests at lines 210-402 (`full_table`, absent-entry no-ops). The catalog can instead own a `SystemSettingsProvider` directly (RESEARCH Pattern 4), so prefer no new slots unless the owner chooses host-owned settings.

---

### `apps/catalog/src/main.rs` + `Cargo.toml` (app on the existing hosts)

**Analog:** `apps/hello/src/main.rs` lines 28-89 (flag parser + headless path), 188-248 (`run_window` with `ElementHost` + `run_with_input`); `apps/hello/Cargo.toml`.

```rust
fn run_headless(out: &str, scale: f32) -> Result<(), String> {
    let (width, height) = scene::WINDOW;
    let mut host = uno_host_headless::HeadlessHost::new(width, height, scale).map_err(|e| e.to_string())?;
    host.set_content(scene::combined_scene().0).map_err(|e| e.to_string())?;
    host.run_until_idle().map_err(|e| e.to_string())?;
    host.write_png(out).map_err(|e| e.to_string())
}
```
Copy the `Options`/`parse` flag style (unknown flag → error, non-finite scale rejected) and the `#[cfg(windows)] mod window` split so headless works on any platform. Add `apps/catalog` to workspace members (`Cargo.toml:3`: `members = ["tools/xtask", "tools/api-gen", "apps/hello", "apps/catalog", "crates/*"]`) in the foundation task, not inside a parallel control plan. No external crate (D-10); workspace pins only.

---

### `apps/catalog/src/settings.rs` (D-04 one mechanism for UI and goldens)

**Analog:** `crates/uno-styling/src/framework_theming.rs` lines 45-125, 199-201.

```rust
use std::sync::Arc;
use uno_props::Theme;
use uno_styling::framework_theming::{
    FixedSystemSettings, SystemSettingsProvider, install_system_settings,
    notify_system_settings_changed,
};

fn apply(settings: &CatalogSettings) {
    install_system_settings(Arc::new(FixedSystemSettings {
        base_theme: settings.base_theme,
        high_contrast: settings.high_contrast,
        accent_color: FixedSystemSettings::light().accent_color,
        palette: Vec::new(),
    }));
    notify_system_settings_changed();
    uno_text::set_text_scale_factor(settings.text_scale);
    // plus the new notify_text_scale_changed() invalidation walk
}
```
The golden runner calls the same `apply`; no catalog-only override mode (D-03).

---

### `apps/catalog/tests/*.rs` + `crates/uno-host-headless` usage

**Analog:** `apps/hello/tests/combined.rs` lines 9-20; `crates/uno-host-headless/tests/goldens_border.rs` lines 8-28; `crates/uno-host-headless/src/golden.rs` lines 17-33; synthetic input `crates/uno-host-headless/src/input.rs` (`host.mouse().move_to/press/release`, `host.keyboard().press_key`, lines 153-391).

```rust
#[test]
fn border_basic_golden_candidates_render_at_100_and_150_percent() {
    for scale in [1.0_f32, 1.5] {
        let path = uno_host_headless::render_scene(
            "border-basic", scale, support::build_border_basic, (200.0, 120.0),
        ).expect("render border-basic");
        assert!(path.is_file(), "candidate {} exists", path.display());
        let bytes = std::fs::read(&path).expect("read candidate");
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "PNG header");
        let width = u32::from_be_bytes(bytes[16..20].try_into().expect("width bytes"));
        let height = u32::from_be_bytes(bytes[20..24].try_into().expect("height bytes"));
        assert_eq!((width, height), ((200.0 * scale).round() as u32, (120.0 * scale).round() as u32));
    }
}
```
Golden names stay flat (`catalog-<page>-<theme>-ts<pct>-<dpi>` → `render_scene` appends `-<round(scale*100)>`) so `image-diff --all` (top-level `tests/golden/*.png` only, `image_diff.rs:274-330`) needs no change. Sidecars must keep all 12 `PROVENANCE_KEYS` + `fonts[]` (`image_diff.rs:28-41, 339-411`); extra keys (`text_scale`, `high_contrast`, `state`) are allowed. Headless tests for controls use the `crates/uno-element/tests/support/mod.rs` helper (`install_committed_fonts`, `ContentRoot`, `window_input`), and the `crates/uno-element/tests/tool_tip.rs` header/import style.

---

### `tools/oracles/uno-capture` (catalog reference renders)

**Analog:** `tools/oracles/uno-capture/Program.cs` lines 20-115 (`--scene`, `--scale`, `--repo`, `--uno` parsing; reflection scene discovery; headless host build) and `Scenes/ElementSceneBase.cs` (PNG + provenance sidecar writer, `tests/golden/<Name>-<round(scale*100)>.png`).

Add `--theme light|dark|highcontrast` and `--text-scale 1.0|1.5|2.0` flags beside `--scale`; add one `Scenes/Catalog*Scene.cs` deriving from the scene base that loads the same `apps/catalog/pages/*.xaml` under Uno's headless host and writes `theme`, `text_scale`, `high_contrast`, `state` into the sidecar. Reuse the committed-font list (`Program.cs:31-40`); never system fonts.

---

### `crates/uno-element/tests/*.rs` (ported tests)

**Analog:** `crates/uno-element/tests/tool_tip.rs` lines 1-40 (header naming the ported Uno cases, `mod support;`, imports) and `crates/uno-element/tests/support/mod.rs` lines 1-60.

```rust
//! ToolTip / ToolTipService tests (TREE-08): code-built trees driven through `window_input`
//! and the dispatcher clock (D-02, D-11, D-17).
//! ...
mod support;
```
Each ported test carries the Uno test name in its Rust function name; the tracker row's disposition flips from `awaiting:phase8:*` to `ported` only when the test exists, asserts something and passes in the same run. Ported test files list per plan are in RESEARCH §Upstream test files to capture.

---

### `tracking/deviations/08-*.md` and `tracking/upstream-tests/**.json`

**Analog:** `tracking/deviations/05-20-menu-flyout-presenter.md` (`kind:`, `files:`, `upstream:` lines, `reason:`, `evidence:`); `tracking/upstream-tests/uno/src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ToolTip.cs.json` (`disposition: "ported"` / `"awaiting:07-09:..."` / `"n/a:..."`).

Deviation file template:
```
kind: behaviour
files: crates/uno-element/src/text_editing/...
upstream: winui@14364e6c src/dxaml/xcp/core/native/text/Controls/TextBoxView.h:62
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/TextBox/TextViewEditor.cs:12-15
reason: WinUI TextBox delegates to closed windowless RichEdit; Uno's managed TextViewEditor is the portable behavioural source.
evidence: <test names>
```
Re-disposition tokens must name a plan (`awaiting:08-03:...`), never only the phase; out-of-list rows (Hyperlink, MenuBar, Pivot, RichTextBlock, mis-tagged ScrollViewer) need an explicit owner decision (D-11, RESEARCH Tracker Triage).

---

### `tools/xtask/src/main.rs` + phase-gate module and `.github/workflows/ci.yml`

**Analog:** `tools/xtask/src/main.rs` lines 15-38 (module list + dispatch `match`), `tools/xtask/src/image_diff.rs`, `.github/workflows/ci.yml` lines 40-85 (test + `port-status --check`) and 152-220 (`image-diff --all` job).

Add a dispatch arm (e.g. `Some("phase-gate")` or extend `port-status`) that fails when any `awaiting:phase8` row remains, mirroring Phase 7's `awaiting:phase7` gate. CI: catalog build, `cargo test -p catalog`, then `cargo xtask image-diff --all` after candidates are rendered.

---

### `crates/uno-theme-fluent/tests/contract/*.json` (CTRL-04 gate)

**Analog:** none in tree yet — Phase 7 07-02 creates `crates/uno-theme-fluent/tests/template_contract.rs` and the JSON shape (see `.planning/phases/07-*/07-02-PLAN.md`). Do not invent a parallel suite; each control plan adds one `contract/<Control>.json` listing parts (name + type) and states extracted from the pinned C++ literals and curated against Uno Fluent XAML. Empty parts+states fails the suite (Phase 7 RESEARCH Pitfall 3).

## Shared Patterns

### Automation peers and patterns
**Source:** Phase 7 `crates/uno-element/src/automation/` base + `on_create_automation_peer` slot in `crates/uno-props/src/class_vtable.rs` (07-01, not yet built); per-peer shape mirrors `crates/uno-element/src/tool_tip_template_settings.rs` (small DO type + vtable).
**Apply to:** every Tier 2 control plan. Pattern map (RESEARCH Pattern 3): Invoke (Button, HyperlinkButton, AppBarButton, MenuFlyoutItem), Toggle (ToggleButton/CheckBox/RadioButton, ToggleSwitch, AppBarToggleButton, ToggleMenuFlyoutItem), Selection (ComboBox, ListBox, ListView, GridView, FlipView, TabView, NavigationView), Value (TextBox, PasswordBox, NumberBox, AutoSuggestBox), RangeValue (Slider, ProgressBar, ProgressRing), ExpandCollapse (ComboBox, Expander, NavigationViewItem, SplitView, MenuFlyout sub-item). Peers hold their owner weakly (Phase 7 D-06).

### No borrow across callbacks (ADR 0003)
**Source:** `crates/uno-element/src/text_input.rs` lines 282-329 (`dispatch_composition` copies state out before invoking client callbacks) and `crates/uno-element/src/sample_edit.rs` lines 151-162.
**Apply to:** text-editing model, peers, template factory hooks, layout, `on_property_changed`, any event raising. Never hold a `RefCell` borrow across a callback; queue re-entrant requests.

### Validation before store mutation
**Source:** `crates/uno-element/src/content_control.rs` lines 47-55 (`validate_set` hook) + `ClassVTable::validate_set`.
**Apply to:** all new control properties with invariants (NumberBox finite/overflow parsing, text offset clamping via `utf16_floor`, selection ranges). Reject with typed `PropertyError`; never panic on user input.

### Event handler registration
**Source:** `apps/hello/src/scene.rs` lines 334-428 (`extern "C"` handler + context pointer via `UIElement::add_handler`) and `crates/uno-element/src/tool_tip.rs`.
**Apply to:** any control or catalog page needing code handlers. Function pointer + ctx only; no stored closures (binary-size rules).

### Theme roots and runtime settings changes
**Source:** `crates/uno-styling/src/framework_theming.rs` lines 161-210 (`register_theme_root`, `live_roots`, `notify_theme_changed_roots`), `crates/uno-styling/src/resource_dictionary.rs` lines 530-580.
**Apply to:** HC/theme/text-scale flips in catalog settings, Win32 `WM_SETTINGCHANGE`, golden runner settings, and `uno-styling/tests/high_contrast.rs`.

### Golden candidates and sidecars
**Source:** `crates/uno-host-headless/src/golden.rs` lines 17-33; `tools/xtask/src/image_diff.rs` lines 28-41, 274-411.
**Apply to:** every catalog golden test. Flat `tests/golden/*.png` names, all 12 provenance keys + `fonts[]`, tolerance from `image-diff-policy.toml` (T=4, F=0.0001) unchanged.

### Testing conventions
**Source:** `crates/uno-element/tests/tool_tip.rs`, `crates/uno-element/tests/support/mod.rs`, `apps/hello/tests/combined.rs`, `crates/uno-host-headless/tests/goldens_border.rs`.
**Apply to:** every control family test. Rust built-in `#[test]`; integration tests in `crates/*/tests/*.rs`; headless trees through `ContentRoot` + `window_input`; ported Uno tests under their mapped names.

### CI gates
**Source:** `.github/workflows/ci.yml` lines 40-85, 152-220; `tools/xtask/src/main.rs`.
**Apply to:** every plan. `cargo xtask stub-gate`, `core-purity`, `skia-gate`, `port-status --check --test-log`, `capi-header-check`, `api-gen check`, `image-diff --all` stay green; the phase adds the catalog build/golden run and the `awaiting:phase8` phase-gate check.

## No Analog Found

Files with no close match (planner should use RESEARCH.md patterns instead):

| File | Role | Data Flow | Reason |
|---|---|---|---|
| `apps/catalog/build.rs` | utility (build script) | file-I/O | Phase 6 `uno-theme-fluent` embed is the intended analog and is not built yet |
| `apps/catalog/pages/*.xaml` | config (data) | — | First real XAML pages in the repo; Phase 6 Fluent corpus + loader not yet built |
| `apps/catalog/src/shell.rs` | component (app shell) | event-driven | Depends on Phase 7 `Frame`/`Page` and 08-08 `NavigationView`, neither built yet |
| `crates/uno-theme-fluent/tests/contract/*.json` | test (data-driven) | batch | Phase 7 07-02 creates the contract suite and JSON shape; not built yet |

## Metadata

**Analog search scope:** `crates/uno-element/src`, `crates/uno-element/tests`, `crates/uno-styling/src`, `crates/uno-text/src`, `crates/uno-host/src`, `crates/uno-host-headless`, `crates/uno-host-win32`, `apps/hello`, `tools/xtask/src`, `tools/oracles/uno-capture`, `api/sources`, `tracking`, `.github/workflows`
**Files scanned:** 30 git-tracked analog files read directly (all verified with `git ls-files`)
**Pattern extraction date:** 2026-12-18

# Phase 6: XAML Loader, Fluent Theme and Readiness Gate - Pattern Map

**Mapped:** 2026-12-17
**Files analyzed:** 46 (new + modified, including generated artifacts and tests)
**Analogs found:** 42 / 46

All analog paths below are git-tracked source (`git ls-files` verified for the files named); none are gitignored mirrors.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|-------------------|------|-----------|----------------|---------------|
| `Cargo.toml` (workspace: `roxmltree`, new crate entries) | config | — | existing `[workspace.dependencies]` block | exact |
| `crates/uno-xaml/Cargo.toml` | config | — | `crates/uno-styling/Cargo.toml` | exact |
| `crates/uno-xaml/src/lib.rs` | config | — | `crates/uno-styling/src/lib.rs` | exact |
| `crates/uno-xaml/src/node.rs` | model | transform | `crates/uno-meta/src/dynamic_metadata.rs` (plain data structs + enums) | role-match |
| `crates/uno-xaml/src/error.rs` | utility | request-response | `crates/uno-imaging/src/ms_appx.rs` (`ResolveError` enum + `Display`) | exact |
| `crates/uno-xaml/src/scanner.rs` | service | streaming | `crates/uno-imaging/src/ms_appx.rs` (pure text parser, no deps) | role-match |
| `crates/uno-xaml/src/parser.rs` | service | streaming | `crates/uno-imaging/src/ms_appx.rs` / `tools/xtask/src/main.rs` (`max_bytes` scanner) | role-match |
| `crates/uno-xaml/src/namespace.rs` | utility | transform | `crates/uno-imaging/src/ms_appx.rs` | partial |
| `crates/uno-xaml/src/predicate.rs` | utility | transform | `crates/uno-imaging/src/ms_appx.rs` | partial |
| `crates/uno-xaml/src/context.rs` | service | CRUD | `crates/uno-meta/src/dynamic_metadata.rs` (thread-local registry) | role-match |
| `crates/uno-xaml/src/type_registry.rs` | service | request-response | `crates/uno-meta/src/metadata_api.rs` + `crates/uno-element/src/activation.rs` | exact |
| `crates/uno-xaml/src/markup_extensions.rs` | service | transform | `crates/uno-styling/src/theme_resource.rs` + `crates/uno-binding/src/binding.rs` | role-match |
| `crates/uno-xaml/src/object_writer.rs` | service | CRUD | `crates/uno-element/src/framework_template.rs` (`instantiate`) + `crates/uno-element/src/control_template.rs` | role-match |
| `crates/uno-xaml/src/deferred.rs` | service | event-driven | `crates/uno-element/src/control.rs` (`template_child`) | partial |
| `crates/uno-xaml/src/unknown_report.rs` | utility | batch | `crates/uno-props/src/diagnostics.rs` (thread-local record list) | role-match |
| `crates/uno-xaml/src/loader.rs` | service | request-response | `crates/uno-styling/src/resource_dictionary.rs` (`set_source`/`load_source`) | exact |
| `crates/uno-xaml/tests/*.rs` | test | — | `crates/uno-element/tests/templates.rs`, `crates/uno-styling/tests/resource_dictionary.rs` | exact |
| `crates/uno-theme-fluent/Cargo.toml` | config | — | `crates/uno-styling/Cargo.toml` | exact |
| `crates/uno-theme-fluent/build.rs` | config | file-I/O | `tools/xtask/src/stub_gate.rs` (`collect_rs` walk) | role-match |
| `crates/uno-theme-fluent/corpus/**` (115 XAML + README/provenance) | config | file-I/O | `tests/assets/package/` (vendored test assets) | role-match |
| `crates/uno-theme-fluent/src/lib.rs` | service | request-response | `crates/uno-styling/src/default_styles.rs` (`register_library_generic`) | exact |
| `crates/uno-appmodel/Cargo.toml` | config | — | `crates/uno-styling/Cargo.toml` | exact |
| `crates/uno-appmodel/src/lib.rs` | config | — | `crates/uno-styling/src/lib.rs` | exact |
| `crates/uno-appmodel/src/{clipboard,data_package}.rs` | service | CRUD | `crates/uno-styling/src/application.rs` (thread-local state + static methods) | role-match |
| `crates/uno-appmodel/src/resource_loader.rs` | service | file-I/O | `crates/uno-imaging/src/asset_loader.rs` + `crates/uno-imaging/src/ms_appx.rs` | role-match |
| `crates/uno-appmodel/src/{application_data,storage_file,ui_settings,display_information,launcher}.rs` | service | CRUD / request-response | `crates/uno-styling/src/framework_theming.rs` (`SystemSettingsProvider` trait + fixed impl) | role-match |
| `crates/uno-styling/src/application.rs` (modify) | service | event-driven | itself (extend in place) | exact |
| `crates/uno-styling/src/resource_dictionary.rs` (modify `load_source`) | service | request-response | itself | exact |
| `crates/uno-styling/src/default_styles.rs` (modify, corpus registration) | service | CRUD | itself | exact |
| `crates/uno-styling/src/lib.rs` (modify exports/vtables) | config | — | itself | exact |
| `crates/uno-element/src/button.rs` (new) | component | event-driven | `crates/uno-element/src/content_control.rs` + `control.rs` | exact |
| `crates/uno-element/src/element_stub.rs` (new) | component | event-driven | `crates/uno-element/src/content_presenter.rs` / `control.rs` | role-match |
| `crates/uno-element/src/window.rs` (new) | component | event-driven | `crates/uno-element/src/xaml_root.rs` + `content_root.rs` | role-match |
| `crates/uno-element/src/{activation.rs,lib.rs}` (modify) | config | — | itself (`VTABLES` sorted slice + mod list) | exact |
| `crates/uno-props/src/class_vtable.rs` (modify: `on_launched` slot) | model | — | itself (`ClassVTable::EMPTY` + `find_*`) | exact |
| `crates/uno-props/src/diagnostics.rs` (modify: new `DiagnosticKind`s) | model | — | itself | exact |
| `crates/uno-capi/src/status.rs` (modify: `UNO_ERR_NOT_SUPPORTED`, `UNO_ERR_XAML_PARSE`) | utility | request-response | itself | exact |
| `crates/uno-capi/src/exports.rs` (modify: foreign classes, metadata provider, `xaml_load`, event subscribe) | controller | request-response | itself (`uno_register_property`, `uno_subscribe_property_changed`, `uno_set_foreign`) | exact |
| `crates/uno-capi/src/{lib.rs,handles.rs}` (modify, if needed) | config | — | itself | exact |
| `crates/uno-capi/tests/capi.rs` (modify/new tests) | test | — | itself | exact |
| `crates/uno-host/src/lib.rs` (modify: `HostServices` slots) | config | request-response | itself (`HostCallbacks` struct) | exact |
| `crates/uno-host-headless/src/headless_host.rs` (modify: fake defaults + Window bind) | controller | event-driven | itself (`install_package_loader`, `new`, `set_content`) | exact |
| `crates/uno-host-win32/src/host.rs` (modify: Window bind + side effects) | controller | event-driven | itself (`ApplicationHandler` impl) | exact |
| `tools/xtask/src/corpus_unknowns.rs` (new) | utility | batch | `tools/xtask/src/stub_gate.rs` | exact |
| `tools/xtask/src/capi.rs` (extend: readiness-gate subcommand) | utility | request-response | itself (`harness`, `find_compiler`) | exact |
| `tools/xtask/src/main.rs` (modify dispatch) | config | — | itself | exact |
| `tests/c/readiness_gate.c` (new) | test | event-driven | `tests/c/capi_harness.c` | exact |
| `tests/c/capi_harness.c` (modify `not_activatable` assertion) | test | — | itself | exact |
| `tracking/xaml-unknowns-baseline.txt` (new) | config | — | `size-budget.toml` / `tracking/upstream-tests` | role-match |
| `api/sources/overrides.json` + generated `api/model/uno-api.json`, `api/model/ids.lock`, `crates/uno-meta/src/generated.rs`, `bindings/c/uno.h` | config / generated | — | existing `overrides.json` `add_type`/`set_member` entries | exact |
| `.github/workflows/ci.yml` (modify) | config | — | existing `capi` job steps | exact |
| `tracking/deviations/*.md`, `tracking/upstream-tests/**` (modify) | config | — | `tracking/deviations/README.md`, existing entries | exact |

## Pattern Assignments

### `crates/uno-xaml/` (new crate) — scaffold, config

**Analog:** `crates/uno-styling/Cargo.toml`, `crates/uno-styling/src/lib.rs`

**Crate Cargo.toml pattern** (`crates/uno-styling/Cargo.toml:1-14`):
```toml
[package]
name = "uno-styling"
version = "0.0.0"
edition.workspace = true
publish = false

[lints]
workspace = true

[dependencies]
uno-base.workspace = true
uno-types.workspace = true
uno-meta.workspace = true
uno-props.workspace = true
```
New crates use the exact same shape; add `roxmltree.workspace = true` only after owner approval (D-15), and add the new crates to `Cargo.toml` `[workspace.dependencies]` with exact pins (workspace convention: every dep is `=x.y.z`). `uno-xaml` deps: `uno-base`, `uno-types`, `uno-meta`, `uno-props`, `uno-element`, `uno-styling`, `uno-binding` (plus `roxmltree` pending approval).

**lib.rs pattern** (`crates/uno-styling/src/lib.rs:1-16`):
```rust
//! Styling, resources, themes and templating (RES-01..05, TMPL-01..05).
//! ...

#![forbid(unsafe_code)]

pub mod application;
...
```
Every non-FFI core crate starts with `#![forbid(unsafe_code)]` and a module list with re-exports; `uno-xaml`, `uno-theme-fluent` and `uno-appmodel` must do the same. Any class vtables they own go into a sorted `static ..._VTABLES: &[&ClassVTable]` exposed as `pub fn vtables() -> &'static [&'static ClassVTable]` and chained into `crates/uno-element/src/activation.rs:246-251` (`find_vtable`).

**Port header pattern** (`tracking/README.md:9-16`):
```rust
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/XamlPullParser.cpp
//!   uno@2644c82a6f src/Uno.UI/UI/Xaml/Markup/Reader/XamlStringParser.cs
//! Implements: Microsoft.UI.Xaml.Markup.XamlReader
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/...
```
Every file ported from WinUI/Uno carries this header; `cargo xtask port-status --check` enforces the pins and the `Implements:` names against the API model. Files that are not ports (build script, xtask, C tests) omit `//! Port of:`.

---

### `crates/uno-xaml/src/error.rs` (utility, request-response)

**Analog:** `crates/uno-imaging/src/ms_appx.rs`

**Error enum + Display pattern** (`ms_appx.rs:57-102`):
```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolveError {
    UnsupportedScheme,
    NonEmptyHost,
    ...
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ResolveError::UnsupportedScheme => f.write_str("URI scheme is not ms-appx"),
            ...
        }
    }
}

impl std::error::Error for ResolveError {}
```
`XamlParseException` should carry `file_id`/`file: String`, 1-based `line`/`column` and a message, implement `Display` + `Error`, and format as `file:line:column: message` for `uno_last_error` (D-08/XAML-07). Other `uno-xaml` errors follow the same `Clone + Debug + PartialEq + Eq` + `Display` shape.

---

### `crates/uno-xaml/src/type_registry.rs` (service, request-response)

**Analogs:** `crates/uno-meta/src/metadata_api.rs`, `crates/uno-element/src/activation.rs`

**Type/property resolution pattern** (`metadata_api.rs:130-181`):
```rust
pub fn type_by_name(name: &str) -> Option<TypeIndex> {
    TYPES_BY_NAME
        .binary_search_by(|&(candidate, _)| candidate.cmp(name))
        .ok()
        .map(|i| TypeIndex(TYPES_BY_NAME[i].1))
        .or_else(|| dynamic_metadata::type_by_name(name))
}

pub fn property_by_name(ty: TypeIndex, name: &str) -> Option<PropertyIndex> { ... }
pub fn is_assignable_from(base: TypeIndex, derived: TypeIndex) -> bool { ... }
```
The loader's registry must call these (never build its own table) so dynamic host types (ABI-04) resolve identically. Activation goes through `crates/uno-element/src/activation.rs:261-280` (`activate_type`), which already walks base chains for dynamic types.

**Vtable registration pattern** (`activation.rs:118-121,246-251`):
```rust
pub static VTABLES: &[&ClassVTable] = &[
    UIElement::class_vtable(), // 1
    ...
];
...
fn find_vtable(type_index: TypeIndex) -> Option<&'static ClassVTable> {
    search_vtables(VTABLES, type_index)
        .or_else(|| search_vtables(uno_styling::vtables(), type_index))
        ...
}
```
New XAML-loadable types (`Button`, `ElementStub`, `Window`, `XamlReader` if it needs a vtable) are added to the sorted slice (binary search by `TypeIndex`); vtable slices must stay sorted.

---

### `crates/uno-xaml/src/context.rs`, `unknown_report.rs` (service/utility)

**Analogs:** `crates/uno-meta/src/dynamic_metadata.rs`, `crates/uno-props/src/diagnostics.rs`

**Thread-local registry pattern** (`dynamic_metadata.rs:88-109`):
```rust
thread_local! {
    static REGISTRY: RefCell<Registry> = const {
        RefCell::new(Registry { types: Vec::new(), properties: Vec::new() })
    };
}

pub fn register_type(name: &str, base: TypeIndex) -> Result<TypeIndex, MetaError> {
    ...
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        ...
    })
}
```
**Record list + drain pattern** (`diagnostics.rs:27-45,75-128`):
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagnosticKind {
    TemplatePartMissing,
    ...
}

thread_local! {
    static STRICT: Cell<bool> = const { Cell::new(false) };
    static RECORDS: RefCell<Vec<DiagnosticRecord>> = const { RefCell::new(Vec::new()) };
}

pub fn take_records() -> Vec<DiagnosticRecord> {
    RECORDS.with(|records| std::mem::take(&mut *records.borrow_mut()))
}
```
New loader diagnostics extend `DiagnosticKind` (or add a parallel XAML parse-error list) — do not create a second strict flag (D-11). The unknown report aggregates `(kind, name) -> (count, first file:line)`, shaped like `DiagnosticRecord` but keyed for the xtask gate (D-04).

---

### `crates/uno-xaml/src/object_writer.rs` (service, CRUD)

**Analogs:** `crates/uno-element/src/framework_template.rs`, `crates/uno-element/src/control_template.rs`

**Template recipe seam** (`framework_template.rs:39-64`):
```rust
#[derive(Clone)]
pub struct TemplateFactory {
    pub instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    pub ctx: Option<Rc<dyn Any>>,
}

impl TemplateFactory {
    pub fn with_context(
        instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
        ctx: Rc<dyn Any>,
    ) -> Self {
        Self { instantiate, ctx: Some(ctx) }
    }
}
```
**Template context helpers** (`framework_template.rs:118-184`): `register_name`, `template_bind`, `set_visual_state_groups`, `lookup_resource`, `resource_scope`, `templated_parent`. The object writer's `<ControlTemplate>`/`<DataTemplate>` path builds `TemplateFactory::with_context(replay_ir, Rc::new(ir_subtree))` and uses `ControlTemplate::create_with_scope(Some(target), factory, scope)` (`control_template.rs:73-84`) / `DataTemplate::create_with_scope` (`data_template.rs:48-52`).

**No-borrow-across-callback rule** (`framework_template.rs:266-273`):
```rust
// Copy the recipe out: no template borrow is held while app code runs.
let (factory, scope) = template
    .class_data::<FrameworkTemplateData, _>(|data| {
        (data.factory.clone(), data.resource_scope.clone())
    })?;
```
The object writer must follow the same rule: copy IR/state out of any `RefCell` before calling `set_value`, activation, binding setup, or a `MarkupExtension::ProvideValue`.

**Object allocation / class-data pattern** (`control_template.rs:45-64`): `DependencyObject::with_type(type_index, vtable)`, `object.set_class_data(...)`, `object.class_data::<T, _>(...)`, `object.class_data_mut::<T, _>(...)`. Every entry point is an associated `pub struct` + `impl` with `class_vtable()` (see `Control`, `Application`, `FrameworkTemplate`).

---

### `crates/uno-xaml/src/markup_extensions.rs` (service, transform)

**Analogs:** `crates/uno-styling/src/theme_resource.rs`, `crates/uno-styling/src/resource_resolver.rs`, `crates/uno-binding/src/binding.rs`

**Resource resolution** (`resource_resolver.rs:32-80`): use `uno_styling::lookup_with_scope(element, Some(scope), key, theme, high_contrast)` for `{StaticResource}`; use `uno_styling::set_theme_resource` / `theme_resource_value(key)` for `{ThemeResource}` (live re-resolution, Pitfall 2) — see `theme_resource.rs:55-68,84-120`.
**Template binding**: `TemplateContext::template_bind` inside templates (`framework_template.rs:141-152`) or `template_binding_expression` for a setter value.
**Binding**: `uno_binding::Binding::create` + `BindingOperations` (`crates/uno-binding/src/binding.rs`, `binding_operations.rs`); `RelativeSource` from `crates/uno-binding/src/relative_source.rs`.
**Namescope**: `uno_props::namescope::{ensure_name_scope, register_name, find_name}` (see `framework_template.rs:278-282` for the exact registration call shape).

---

### `crates/uno-theme-fluent/build.rs` + `src/lib.rs` (config/service)

**Analogs:** `tools/xtask/src/stub_gate.rs` (directory walk), `crates/uno-styling/src/default_styles.rs` (registration)

**Directory walk pattern** (`stub_gate.rs:77-96`):
```rust
pub(crate) fn collect_rs(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)...collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        ...
    }
}
```
`build.rs` walks the vendored corpus directory sorted, emits a path → `include_str!(...)` table into `OUT_DIR` (D-03) with `cargo:rerun-if-changed=<corpus dir>`. Do not inline the XAML as Rust string literals (Pitfall 10).

**Corpus registration pattern** (`default_styles.rs:34-86`):
```rust
struct Registry {
    framework: Option<Strong<DependencyObject>>,
    libraries: Vec<(Rc<str>, Strong<DependencyObject>)>,
}

thread_local! {
    static REGISTRY: RefCell<Registry> = const { RefCell::new(Registry { framework: None, libraries: Vec::new() }) };
}

pub fn register_library_generic(library_key: &str, dictionary: &Strong<DependencyObject>) -> bool { ... }
```
`uno-theme-fluent`'s `install()` creates the `ResourceDictionary`, loads `themeresources.xaml` through `uno-xaml`, and registers it via `register_library_generic` / `framework_generic` (`default_styles.rs:51-61,66-86`). The synchronous `package_provider::lookup(path) -> Option<&'static str>` seam sits beside `uno_imaging::ms_appx::resolve` (`ms_appx.rs:107-153`) and is used by the loader; the async `AssetLoader` (`asset_loader.rs:96-118`) remains for images/fonts.

---

### `crates/uno-styling/src/application.rs` (modify — `Start`, `OnLaunched`, `UnhandledException`, Window)

**Analog:** itself

**Existing shape to extend** (`application.rs:40-66,93-109`):
```rust
pub(crate) static APPLICATION_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_APPLICATION),
    base: Some(&DEPENDENCY_OBJECT_VTABLE),
    create: Some(create_application),
    ..ClassVTable::EMPTY
};

thread_local! {
    static CURRENT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn create_application(type_index: TypeIndex) -> Strong<DependencyObject> { ... }

impl Application {
    pub fn current() -> Strong<DependencyObject> { ... }
    pub fn existing() -> Option<Strong<DependencyObject>> { ... }
}
```
`ClassVTable` gains an `on_launched` slot in `crates/uno-props/src/class_vtable.rs:88-153` and `ClassVTable::EMPTY` (`:159-179`), plus a `find_on_launched()` following `find_on_apply_template()` (`:259-267`). `Application.Start` follows `Application::current`'s thread-local install pattern; `Window` ownership hangs off the same `Application` object (D-06). Existing tests: `crates/uno-styling/tests/model_surface.rs` and `theme_resource.rs`.

---

### `crates/uno-styling/src/resource_dictionary.rs` (modify `load_source`)

**Analog:** itself (`resource_dictionary.rs:430-468`)
```rust
pub fn load_source(dictionary: &DependencyObject) -> Result<Value, ResourceDictionaryError> {
    if !Self::is_resource_dictionary(dictionary) {
        return Err(ResourceDictionaryError::NotAResourceDictionary);
    }
    if Self::source(dictionary).is_none() {
        return Err(ResourceDictionaryError::InvalidSource("Source is not set".into()));
    }
    Err(ResourceDictionaryError::SourceLoadPhase6)
}
```
Replace the last line with the loader call through the embedded provider and remove `SourceLoadPhase6`; update `crates/uno-styling/tests/resource_dictionary.rs:753-762` (Pitfall 7). `set_source` (`:430-452`) already validates `ms-appx:///`.

---

### `crates/uno-element/src/button.rs` (new) and `element_stub.rs` (new)

**Analog:** `crates/uno-element/src/control.rs` (and `content_control.rs`)

**Class vtable + create pattern** (`control.rs:58-78`):
```rust
pub(crate) static CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTROL),
    base: Some(&FRAMEWORK_ELEMENT_VTABLE),
    create: Some(create_control),
    on_property_changed: Some(control_property_changed),
    drain_class_data: Some(control_drain_class_data),
    measure_override: Some(control_measure),
    arrange_override: Some(control_arrange),
    on_enter_tree: Some(control_enter_tree),
    ..ClassVTable::EMPTY
};
```
`Button`/`ButtonBase` derives from `ContentControl` (`Control::create_derived` pattern at `control.rs:320-328`); `Button.Click` is raised through `uno_props::events` (re-exported by `routed_event.rs:1-5`). `ElementStub` is a `FrameworkElement` subclass following the same vtable/create shape with suppressed enter/leave (research Pattern 5). `TYPE_BUTTON = 3`, `TYPE_BUTTONBASE = 11` already exist in `crates/uno-meta/src/generated.rs`.

---

### `crates/uno-element/src/window.rs` (new)

**Analogs:** `crates/uno-element/src/xaml_root.rs`, `crates/uno-element/src/content_root.rs`

`XamlRoot` is a non-`DependencyObject` view over `Rc<ContentRootState>` (`xaml_root.rs:69-100`); `ContentRoot` owns the root visual and scale/size (`content_root.rs:20-50`). Core `Window` holds title/content/events and binds to the host's `ContentRoot` (headless) or HWND (Win32). Event handler list pattern with `release` callbacks: `xaml_root.rs:33-67`.

---

### `crates/uno-appmodel/src/*.rs` (APP-05 subset)

**Analogs:** `crates/uno-styling/src/application.rs`, `crates/uno-styling/src/framework_theming.rs`

Thread-local state + static entry points like `Application::current()` (`application.rs:52-54,93-109`). `UISettings` reads the Phase 4 provider trait `SystemSettingsProvider` (`framework_theming.rs:27-39`) and its installed instance (`install_system_settings`). `ResourceLoader`/`.resw` parse XML via `roxmltree` (or the XAML scanner) and resolve through the package provider; never arbitrary filesystem paths (Security V4/V5). Host side effects go through `HostServices` slots (below); headless provides fake defaults (`headless_host.rs:216-249` sets up fixed settings with `FixedSystemSettings::light()`).

---

### `crates/uno-host/src/lib.rs` (modify — `HostServices` append-only slots)

**Analog:** itself (`host/lib.rs:18-24`)
```rust
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostCallbacks {
    pub ctx: *mut c_void,
    pub wake: extern "C" fn(*mut c_void),
    pub request_frame: extern "C" fn(*mut c_void),
}
```
Append new `extern "C"` function-pointer slots to the Phase 5 `HostServices` shape (append-only, no second vtable — Pitfall 8); callbacks are fn pointers + ctx, never closures (binary-size rule). `HostCallbacks` shows the exact `#[repr(C)]` + `extern "C" fn(*mut c_void)` convention.

**Headless install/fake pattern** (`headless_host.rs:99-128`): `extern "C"` host callbacks read paths via `uno_imaging::request_path` (no `unsafe` in host-headless), complete on the next `DispatcherQueue` pump. Fake defaults for Clipboard/ApplicationData/DisplayInformation land in the same style.

---

### `crates/uno-capi/src/status.rs` + `exports.rs` (ABI-02/04, `UNO_ERR_NOT_SUPPORTED`)

**Analog:** itself

**Status constants** (`status.rs:14-38`): append `UNO_ERR_NOT_SUPPORTED: i32 = -13` (and `UNO_ERR_XAML_PARSE` next) after `UNO_ERR_NOT_INITIALIZED = -12`; add error mapping helpers following `map_property_error` (`:69-82`) and `fail(code, message)` (`:49-52`) so `uno_last_error` names `type.member`.

**Export wrapper pattern** (`exports.rs:97-138`):
```rust
pub(crate) fn guard(f: impl FnOnce() -> i32) -> i32 {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(code) => code,
        Err(_) => fail(UNO_ERR_PANIC, "panic in uno-capi export"),
    }
}

fn read_utf8(ptr: *const u8, len: usize) -> Result<String, i32> { ... }
```
Every new export is `#[unsafe(no_mangle)] pub extern "C" fn`, validates via `require_ui_thread()`, `read_utf8`, null/out-pointer checks, calls `finish(run())` inside `guard`, and uses `#[unsafe(no_mangle)]` (edition 2024 syntax).

**Callback registration pattern** (`exports.rs:53-88,972-1020`):
```rust
struct Subscription {
    id: u64, token: u64, handle: u64, property: PropertyIndex,
    cb: extern "C" fn(*mut c_void, u64, u32), ctx: *mut c_void,
    release: Option<extern "C" fn(*mut c_void)>,
}
```
Trampolines copy `(cb, ctx, ...)` out of the `RefCell` before calling C (re-entry rule, `property_changed_trampoline` `:64-80`). Foreign class vtables need a process-lifetime arena (`Box::leak`/vec) and a hook in `uno-element::activation::find_vtable`; foreign state mirrors `uno_set_foreign`/`uno_get_foreign` (`exports.rs:761-810`) release-once semantics. `uno_register_property` (`:932-967`) is the exact template for `uno_register_type`/metadata-provider exports.

---

### `tools/xtask/src/corpus_unknowns.rs` (new gate) + `main.rs` dispatch

**Analog:** `tools/xtask/src/stub_gate.rs`

**Subcommand pattern** (`stub_gate.rs:32-45`):
```rust
pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    if let Some(a) = args.first() {
        return Err(format!("unknown argument `{a}`; usage: cargo xtask stub-gate"));
    }
    let findings = scan_root(root)?;
    for f in &findings { println!("{}:{}: {}", f.path, f.line, f.kind); }
    Ok(if findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::from(1) })
}
```
Exit codes 0 pass / 1 findings / 3 usage; register the module and match arm in `main.rs:10-37`; unit tests with temp-dir fixtures (`stub_gate.rs:151-279`). `corpus-unknowns --check` parses the embedded/vendored corpus through `uno-xaml`, compares against `tracking/xaml-unknowns-baseline.txt` (new unknown or stale entry fails), same shape as the stub gate and port tracker.

---

### `tools/xtask/src/capi.rs` (extend readiness gate) + `tests/c/readiness_gate.c`

**Analog:** itself (`capi.rs:65-179`) and `tests/c/capi_harness.c`

**Compiler discovery** (`capi.rs:181-202`) is verbatim in RESEARCH Code Examples; reuse `harness()`'s `cargo rustc -p uno-capi --crate-type staticlib -- --print native-static-libs` + compile/link/run sequence, parameterized by source file (`tests/c/readiness_gate.c`) and executable name. Wire the new subcommand into `main.rs` and the `capi` job in `.github/workflows/ci.yml:124-149` (`capi-header-check` + `capi-harness` are already there).

**C harness style** (`tests/c/capi_harness.c:1-55`):
```c
#include "uno.h"
#include "uno_generic.h"
static int failures = 0;
static void check(const char *name, int ok) { ... }
int main(void) {
    int32_t st = uno_init(on_wake, on_request_frame, NULL);
    check("init", st == UNO_OK);
    ...
}
```
Compiled with `-std=c11 -Wall -Werror`; update the `not_activatable` assertion for `Button` (`capi_harness.c:48-52`) in the same plan `Button` lands (Pitfall 1). `crates/uno-capi/tests/capi.rs` is the Rust-side counterpart test style (`init()`, `create_canvas()`, `last_error()` helpers, `#[test]` per behaviour).

---

### Generated artifacts (`api/sources/overrides.json` → `api/model/*`, `generated.rs`, `bindings/c/uno.h`)

**Analog:** existing `overrides.json` patches (`api/sources/overrides.json:1-45`) — `{"type": ..., "op": "add_type" | "set_member", "value": {...}, "reason": "..."}` with a non-empty reason citing the WinUI IDL at `14364e6c`; regenerate with `cargo run -p api-gen -- generate`, check with `cargo run -p api-gen -- check` (CI step `.github/workflows/ci.yml:63-64`). Never hand-edit `uno.h`/`generated.rs`/`ids.lock` (append-only IDs).

## Shared Patterns

### Port header and tracking
**Source:** `tracking/README.md:9-16`, enforced by `tools/xtask/src/port_status.rs`
Apply to: every Rust file ported from WinUI/Uno (`uno-xaml`, `uno-element`, `uno-styling`, `uno-appmodel`). Pins: `winui@14364e6c`, `uno@2644c82a6f`; other SHAs need a `tracking/deviations/*.md` entry listing the Rust file on a `files:` line. Flip `awaiting:phase6:*` dispositions in `tracking/upstream-tests/**` to `ported` as tests land.

### Unsafe boundary
**Source:** `crates/uno-styling/src/lib.rs:6` (`#![forbid(unsafe_code)]`), `crates/uno-capi/src/exports.rs:1-8`
Core crates (`uno-xaml`, `uno-theme-fluent`, `uno-appmodel`, `uno-styling`, `uno-element`) are `forbid(unsafe_code)`; only `uno-base`, `uno-capi`, host crates and FFI may use `unsafe`, and every export runs in `guard`.

### Thread-local registry, no startup registration
**Sources:** `crates/uno-styling/src/default_styles.rs:34-46`, `crates/uno-props/src/diagnostics.rs:75-78`, `crates/uno-meta/src/dynamic_metadata.rs:88-92`
All per-thread state is `thread_local! { static X: RefCell<...> = const { RefCell::new(...) } }`, with values cloned out before any callback (no borrow across callbacks, ADR 0003).

### Callbacks are function pointers + ctx
**Sources:** `crates/uno-host/src/lib.rs:18-30`, `crates/uno-capi/src/exports.rs:53-62`, `crates/uno-imaging/src/asset_loader.rs:36-51`
Never stored closures; `extern "C" fn` plus `*mut c_void`, optional `release: Option<extern "C" fn(*mut c_void)>` invoked once.

### Diagnostics
**Source:** `crates/uno-props/src/diagnostics.rs:80-128`
`set_strict` is host-set; permissive default is a no-op; tests drain with `take_records()`. Extend `DiagnosticKind` for loader diagnostics (D-11) rather than adding a second sink.

### Tests
**Sources:** `crates/uno-element/tests/templates.rs:1-20`, `crates/uno-element/tests/default_style.rs:1-60`, `crates/uno-capi/tests/capi.rs:1-60`, `crates/uno-element/tests/support/mod.rs`
Integration tests live in `crates/<crate>/tests/<topic>.rs`, start with the port/test header, use `support::TestRoot` for headless scenes, `unique_name(prefix)` + `register_type` for dynamic test types, and assert real values. `cargo xtask stub-gate` rejects `todo!`/`unimplemented!`/unwaived `#[ignore]`.

### Generated outputs are checked in
**Sources:** `tools/xtask/src/capi.rs:20-62`, `.github/workflows/ci.yml:63-64`
`api-gen generate` + `capi-header-check` drift checks; never hand-edit generated files.

## No Analog Found

| File | Role | Data Flow | Reason |
|------|------|-----------|--------|
| `crates/uno-xaml/src/scanner.rs` | service | streaming | First XAML/XML tokenizer in the repo; use `roxmltree` per RESEARCH (pending D-15 owner approval) or port WinUI `MeScanner.cpp`; only error/position conventions come from `ms_appx.rs` |
| `crates/uno-xaml/src/parser.rs` | service | streaming | No pull parser exists; port `XamlPullParser.cpp` / Uno `XamlStringParser.cs` |
| `crates/uno-xaml/src/predicate.rs` / `namespace.rs` | utility | transform | No conditional-XAML or xmlns-resolution code exists yet; port `XamlPredicateService.cpp` |
| `crates/uno-theme-fluent/corpus/**` | config | file-I/O | Corpus is vendored from `X:/src/uno/src/Uno.UI.FluentTheme` (D-02); no prior vendored XAML exists. Note `themeresources.xaml` is a merge artifact in a README |
| `crates/uno-element/src/element_stub.rs` | component | event-driven | No deferral/stub type exists; port Uno `ElementStub.cs` |
| `crates/uno-capi` foreign-class registration | controller | request-response | No foreign subclass registration exists; design per RESEARCH Pattern 10 over `dynamic_metadata::register_type` + `ClassVTable` arena |

## Metadata

**Analog search scope:** `crates/`, `tools/xtask/src/`, `tests/c/`, `api/sources/`, `tracking/`, `.github/workflows/`
**Files scanned:** ~60 source files across uno-styling, uno-element, uno-props, uno-meta, uno-binding, uno-imaging, uno-host*, uno-capi, xtask, tests
**Pattern extraction date:** 2026-12-17

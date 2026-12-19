# Phase 9: XAML Compiler and Theme Trimming - Pattern Map

**Mapped:** 2026-12-19
**Files analyzed:** 25 new/modified files and file groups
**Analogs found:** 22 / 25

All analog paths below are git-tracked source (checked with `git ls-files`). `apps/catalog` (Phase 8) does not exist yet at mapping time — `git ls-files apps/catalog` is empty — so the catalog-side files are listed as **no analog yet / depends on Phase 8**, never as analogs. No mirror/gitignored paths are used.

## File Classification

| New/Modified File | Role | Data Flow | Closest Analog | Match Quality |
|---|---|---|---|---|
| `crates/uno-xamlc/Cargo.toml` (NEW) | config | — | `crates/uno-xaml/Cargo.toml` (lib crate) + `tools/api-gen/Cargo.toml` (lib + bin) | exact |
| `crates/uno-xamlc/src/lib.rs` (NEW: `compile_app`, `CompileOptions`, `CompileReport`, `Diagnostic`) | service (compiler library) | transform | `tools/api-gen/src/lib.rs` lines 372-390, 1282-1290 (`Paths`, `generate`, `check` returning `Vec<String>`) | role-match |
| `crates/uno-xamlc/src/main.rs` (NEW: CLI `gen \| check \| theme-units \| size-info`) | CLI | request-response | `tools/api-gen/src/main.rs` lines 7-54 | exact |
| `crates/uno-xamlc/src/front_end.rs` (NEW: single parse+fold path, XAML-06) | service (IR wrapper) | transform | `crates/uno-xaml/src/loader.rs` lines 111-120 + `crates/uno-xaml/src/object_writer.rs` lines 134-204 (`fold`) | exact |
| `crates/uno-xamlc/src/emit/mod.rs` (NEW: layout, header, helpers) | service (codegen) | transform | `tools/api-gen/src/lib.rs` `std::fmt::Write` emitter + `crates/uno-theme-fluent/build.rs` lines 61-67 (generated Rust table) | role-match |
| `crates/uno-xamlc/src/emit/page.rs` (NEW: Page struct, `InitializeComponent`, `x:Name` fields, vtable) | service (codegen) | transform | `crates/uno-element/tests/frame_navigation.rs` lines 246-266 (dynamic page registration) + `crates/uno-element/src/activation.rs` lines 290-300, 333-352 | partial |
| `crates/uno-xamlc/src/emit/object.rs` (NEW: object-graph construction calls) | service (codegen) | transform | `crates/uno-xaml/src/object_writer.rs` lines 369-460 (`build_value`/`build_object`/`populate`) | role-match |
| `crates/uno-xamlc/src/emit/templates.rs` (NEW: TemplateFactory recipes, Style, VSM, ThemeResource) | service (codegen) | transform | `crates/uno-xaml/src/object_writer.rs` lines 1272-1375 (`TemplateRecipe`/`build_template`/`replay_template_ir`) | exact |
| `crates/uno-xamlc/src/emit/events.rs` (NEW: event wiring, markup-extension emission) | service (codegen) | event-driven | `crates/uno-xaml/src/markup_extensions.rs` lines 316-460 (`MarkupContext`, `resolve_markup_extension`) + `object_writer.rs` lines 494-638 (`apply_members`/`apply_member`) | role-match |
| `crates/uno-xamlc/src/bind/mod.rs` (NEW: x:Bind scope, modes, `x:Phase`) | service (codegen) | transform | `crates/uno-xaml/src/deferred.rs` lines 57-86 (directive rules) + `object_writer.rs` lines 1064-1114 (`entry_key` directive dispatch) | role-match |
| `crates/uno-xamlc/src/bind/parser.rs` (NEW: path/function/cast grammar) | utility (parser) | transform | `crates/uno-binding/src/property_path_parser.rs` lines 1-100 (recursive-descent path parser, typed errors with offset) | role-match |
| `crates/uno-xamlc/src/bind/validate.rs` (NEW: path validation vs code-behind struct) | service (validator) | transform | `crates/uno-xaml/src/object_writer.rs` lines 1379-1402 (`validate`, positioned errors via `doc.error`) | role-match |
| `crates/uno-xamlc/src/bind/bindable.rs` (NEW: generated `Bindable` trait + accessors) | service (codegen) | event-driven | `crates/uno-binding/src/bindable_object.rs` lines 40-106 (`BindableObject` trait, `PropertyChangeFn`, `subscribe`/`unsubscribe`) | exact |
| `crates/uno-xamlc/src/theme/mod.rs` (NEW: unit split from corpus) | service | batch | `crates/uno-theme-fluent/build.rs` lines 35-103 (`collect_xaml`, `package_path`) | exact |
| `crates/uno-xamlc/src/theme/graph.rs` (NEW: StaticResource/ThemeResource/BasedOn/type refs) | service (graph) | transform | `crates/uno-theme-fluent/build.rs` lines 159-265 (`Merged::merge_content`, `entry_key`, `Dark`→`Default`) | role-match |
| `crates/uno-xamlc/src/theme/reachable.rs` (NEW: reachability from XAML + Rust types) | service (graph) | transform | `tools/xtask/src/corpus_unknowns.rs` lines 79-98 (walks `corpus_table()` + parser unknowns) | partial |
| `crates/uno-xamlc/tests/{ir_equivalence,diagnostics,emit_pages,templates,xbind,theme_units,size_report}.rs` (NEW) | test | mixed | `crates/uno-xaml/tests/templates.rs`, `diagnostics.rs`, `conditional.rs`; `crates/uno-theme-fluent/tests/corpus.rs` | exact |
| `crates/uno-xamlc/tests/fixtures/*.xaml` (NEW) | config (test data) | — | `crates/uno-xaml/tests/fixtures/` | exact |
| `crates/uno-xaml/src/lib.rs` (MOD: re-export front-end surface, `DirectiveKind::Compile`) | config (re-exports) | — | same file lines 10-37 | exact |
| `crates/uno-xaml/src/object_writer.rs` (MOD: publicize schema context/`validate`/`convert_text`; derive `PartialEq` on IR nodes) | service (shared IR) | transform | same file lines 62-92, 206-258, 838, 1379-1402 | exact |
| `crates/uno-xaml/src/deferred.rs` (MOD: `check_not_root` public) | service | transform | same file lines 76-86 | exact |
| `crates/uno-xaml/src/node.rs` (MOD: `DirectiveKind::Compile` for opt-out D-13) | model (IR) | — | same file lines 26-59 (`DirectiveKind` + `from_local_name`) | exact |
| `crates/uno-props/src/class_vtable.rs` + `crates/uno-element/src/framework_element.rs`/`page.rs` (MOD: page initializer hook or `on_created` chaining, Pitfall 1-2) | service (activation) | event-driven | `class_vtable.rs` lines 363-372 (`find_on_created`) + `framework_element.rs` lines 178-192 (`framework_element_created`) | exact |
| `crates/uno-theme-fluent/src/lib.rs` + `build.rs` (MOD: per-control units + by-use table beside `CORPUS`) | service (theme data) | batch | same files `build.rs` lines 35-68, `src/lib.rs` lines 33-54 | exact |
| `tools/xtask/src/xaml_gen.rs`, `xaml_check.rs`, `size_report.rs` (NEW) | utility (CI tool) | batch | `tools/xtask/src/template_contract.rs` lines 33-84 + `tools/api-gen/src/main.rs` lines 33-53 | exact |
| `tools/xtask/src/main.rs`, `tools/xtask/Cargo.toml` (MOD: dispatch + `uno-xamlc` dep) | utility (CI tool) | request-response | `main.rs` lines 13-46; `Cargo.toml` lines 10-23 | exact |
| `apps/catalog/**` (MOD: `compiled` feature, `src/generated/`, `tests/goldens_compiled.rs`) | app | mixed | **none yet — Phase 8 not landed**; feature-flag shape from `apps/hello/Cargo.toml` lines 10-12 | none |
| `tracking/xaml-unknowns-baseline.txt`, `tracking/deviations/09-*.md`, `tracking/upstream-tests/**.json` (MOD) | config (tracker) | — | existing entries in those files; `tracking/deviations/02-03-converter-winui-differs.md` | exact |
| size-report JSON record (e.g. `tracking/theme-size-09.json`) (NEW) | config (record) | — | `baseline/results.json` | role-match |
| `.github/workflows/ci.yml` (MOD: `xaml-check`, compiled golden run, size report check) | config (CI) | — | same file lines 76-78 (`api-gen check`), 52-60 (XAML/corpus gates), 174-219 (image-diff job) | exact |

## Pattern Assignments

### `crates/uno-xamlc/src/main.rs` (CLI, request-response)

**Analog:** `tools/api-gen/src/main.rs`

**Imports and argument loop** (lines 1-39):
```rust
use api_gen::{Paths, check, generate};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: api-gen (generate|check) [--sources DIR] ...";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { eprintln!("{USAGE}"); return ExitCode::from(2); };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut paths = Paths::under(&root);
    let mut it = args[1..].iter();
    while let Some(flag) = it.next() {
        let Some(v) = it.next().map(PathBuf::from) else { /* usage error */ };
        match flag.as_str() { /* --out-* etc. */ }
    }
```

**Exit-code contract** (lines 33-53): `generate` → `Ok(())`; `check` → `Vec<String>` drift, print each line and exit 1; I/O or usage → exit 2. Mirror this exactly for `uno-xamlc`'s `gen` / `check` / `theme-units` / `size-info` subcommands (D-03, D-01). Note `--profile skia-desktop|wasm` is a compiler parameter (Pitfall 5) — add it to the flag loop.

---

### `crates/uno-xamlc/src/front_end.rs` (service, transform) — XAML-06

**Analog:** `crates/uno-xaml/src/loader.rs` lines 111-120; `crates/uno-xaml/src/object_writer.rs` lines 134-204

**Current loader path** (loader.rs 116-119):
```rust
install_styling_loader();
let file = base_uri.unwrap_or(STRING_DOCUMENT);
let doc = parser::parse_with_options(text, file, options)?;
object_writer::write_document_with(&doc, base_uri, None, options.drop_unresolved_entries)
```

**Fold entry** (object_writer.rs 134):
```rust
pub fn fold(nodes: &[XamlNode], file: &str) -> Result<Vec<ObjectNode>, XamlError>
```

`front_end.rs` should wrap `parser::parse_with_options` + `object_writer::fold` in one public `parse_and_fold(text, file, options) -> Result<FoldedDocument, XamlError>` that both the loader and the compiler call (RESEARCH Pattern 1). The compiler always sets `drop_unresolved_entries: false` (Pitfall 4); unknowns in `XamlDocument::unknowns` and unresolved `ObjectNode.ty`/`MemberNode.prop` become positioned `XamlError`s.

**Error type to reuse** — `crates/uno-xaml/src/error.rs` lines 12-43 (`XamlParseException` with `Display` = `file:line:column: message`) and `loader.rs` lines 36-94 (`XamlError::at(file, pos, message)`).

**Hardening changes in `uno-xaml`** (Pitfall 3): `DocumentInfo` (lines 207-258), `validate` (line 1379), `convert_text` (line 838), `deferred::check_not_root` (`deferred.rs:78`) are `pub(crate)`. Expose a narrow public schema/validation surface; keep `Env` private. Add `#[derive(PartialEq, Eq)]` to `ObjectNode`/`MemberNode`/`ValueNode` (currently `Clone, Debug` only, lines 63-92) for the IR-equality test.

---

### `crates/uno-xamlc/src/emit/object.rs` (service, transform)

**Analog:** `crates/uno-xaml/src/object_writer.rs` lines 369-460 (`build_value` / `build_object` / `populate`) and lines 494-638 (`apply_members` / `apply_member`)

The compiler emits calls to the same runtime APIs the loader calls (`activate_type(ty)`, `set_value(prop, Value)`, `add_item`, `register_name`), never XAML string literals (Pitfall 10). Mirror the loader's ranking and error rules rather than re-deriving them. Helper shape (ROADMAP 09-02: helpers, not inline literals):
```rust
// generated: helpers instead of long inline literals
fn set_f64(obj: &Strong<DependencyObject>, prop: PropertyIndex, v: f64) { /* set_value */ }
fn set_str(obj: &Strong<DependencyObject>, prop: PropertyIndex, v: &str) { /* ... */ }
```
Value conversion must call the same `type_registry::convert_string` / `default_value_converter` as the loader (`crates/uno-xaml/src/type_registry.rs` lines 51-203) — never a bespoke converter.

---

### `crates/uno-xamlc/src/emit/templates.rs` (service, transform) — TemplateFactory seam

**Analog:** `crates/uno-xaml/src/object_writer.rs` lines 1272-1375; `crates/uno-element/src/framework_template.rs` lines 39-225

**Recipe seam to emit** (framework_template.rs 39-64):
```rust
#[derive(Clone)]
pub struct TemplateFactory {
    pub instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    pub ctx: Option<Rc<dyn Any>>,
}
impl TemplateFactory {
    pub fn with_context(instantiate: fn(&mut TemplateContext) -> Strong<DependencyObject>, ctx: Rc<dyn Any>) -> Self { ... }
}
```

**Loader recipe shape to mirror** (object_writer.rs 1312-1344): validate content first (`validate(content, &env.doc)?`), capture the definition `ResourceScope` (`env.scope_nearest_first()`), `ControlTemplate::create_with_scope(target_type, factory, scope)` / `DataTemplate::create_with_scope(factory, scope)` / `ItemsPanelTemplate::create(factory)`, then `FrameworkTemplate::set_resource_scope` and `set_origin`.

**Helpers the generated `instantiate` fn calls** (framework_template.rs 137-224): `register_name`, `template_bind`, `set_visual_state_groups`, `set_theme_resource`, `lookup_resource`. Inside a template use `TemplateContext::set_theme_resource` so the captured `ResourceScope` is used; outside, `uno_styling::set_theme_resource_with_scope` (theme_resource.rs 196-200). Never emit a one-shot resolved value for `ThemeResource` — a theme flip must re-resolve (SC2).

---

### `crates/uno-xamlc/src/emit/page.rs` (service, codegen) — page struct and registration

**Analog:** `crates/uno-element/tests/frame_navigation.rs` lines 246-266; `crates/uno-element/src/activation.rs` lines 290-300, 333-352; `crates/uno-props/src/class_vtable.rs` lines 363-372

**Dynamic page registration to mirror** (frame_navigation.rs 251-265):
```rust
let index = register_type(name, TypeIndex(TYPE_PAGE)).expect("register dynamic page type");
let vtable = Box::leak(Box::new(ClassVTable {
    type_index: index,
    base: Some(Page::class_vtable()),
    overrides: Some(overrides),
    on_created, // see Pitfall 1: do not set without chaining the base hook
    validate_set: Page::class_vtable().validate_set,
    on_property_changed: Page::class_vtable().on_property_changed,
    for_each_child: Page::class_vtable().for_each_child,
    drain_class_data: Page::class_vtable().drain_class_data,
    ..ClassVTable::EMPTY
}));
register_foreign_vtable(vtable);
```

**Pitfall 1/2 (verified):** `find_on_created` (`class_vtable.rs:363-372`) returns the first `Some` and does not chain, so a generated `on_created` shadows `framework_element_created` (`framework_element.rs:178-192`, private) and runs before `ControlData`/`PageData`. `create_foreign` for `TYPE_PAGE` calls `create_page_with` (`activation.rs:333-352`) and never the vtable `create` slot. Plan 09-01/09-02 must choose a post-activation initializer hook or a `Page`-side initializer — not `on_created` as-is. Guard `InitializeComponent` with an initialized flag (Pitfall 10, `Frame` caches pages).

---

### `crates/uno-xamlc/src/bind/bindable.rs` (service, codegen) — BIND-03

**Analog:** `crates/uno-binding/src/bindable_object.rs` lines 40-106

**Trait the generated accessors mirror** (bindable_object.rs 40, 73-106):
```rust
pub type PropertyChangeFn = extern "C" fn(ctx: *mut c_void);

pub trait BindableObject {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError>;
    fn set(&self, name: &str, value: Value) -> Result<(), SourceError>;
    fn subscribe(&self, name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64;
    fn unsubscribe(&self, name: &str, token: u64);
    fn get_index(&self, _key: &IndexKey) -> Result<Option<Value>, SourceError> { Ok(None) }
    fn set_index(&self, _key: &IndexKey, _value: Value) -> Result<(), SourceError> { Err(SourceError::Unsupported) }
    fn subscribe_collection(&self, _callback: VectorChangedFn, _ctx: *mut c_void) -> u64 { 0 }
    fn unsubscribe_collection(&self, _token: u64) {}
}
```
Generated `get_<path>` / `set_<path>` / `subscribe` / `unsubscribe` / `notify_<field>_changed()` adapt to this trait; callbacks are `extern "C"` fn pointers plus `*mut c_void`, never stored closures. OneTime is the default (`DefaultBindMode.OneTime = 0`), OneWay subscribes to source, TwoWay writes back through the setter and notifies (Pitfall 12).

**Path parser analog:** `crates/uno-binding/src/property_path_parser.rs` lines 1-100 — a hand-written state machine returning typed `PathParseError { kind, offset }` with `Display`. Mirror that error shape, then convert offset to `SourcePos` line/column and report via `XamlError::at` (SC3: file, line, column).

---

### `crates/uno-xamlc/src/theme/graph.rs` (service, graph) — theme units

**Analog:** `crates/uno-theme-fluent/build.rs` lines 35-103, 159-265; `tools/xtask/src/corpus_unknowns.rs` lines 79-98

**Corpus walk to mirror** (build.rs 81-103): sorted `read_dir`, reject symlinks, recurse dirs, collect `.xaml` as `/`-separated paths relative to the corpus root. `package_path` (72-77) maps `material/` to `Uno.Material/`, else `Uno.UI.FluentTheme/`.

**Entry key rules to mirror** (`entry_key`, 246-265): `x:Key` else `x:Name` else `Style.TargetType` (keyed by `{namespace-uri}local`, not prefix); conditional-namespace key prefix `IsApiContract...`. Theme dictionaries: `Dark` folds into `Default` (172); a theme-dictionary key hides the top-level entry with the same key (`top.ignore`, 175-177).

Build the dependency graph over all corpus files: index every key in every theme dictionary (`Default`/`Light`/`HighContrast`), collect each unit's outgoing `StaticResource`/`ThemeResource`/`BasedOn`/element-type refs, compute transitive closure from app element types + explicit Rust control type list; missing type = positioned build error (D-08, Pitfall 11). Shared token files (`Common`, `CornerRadius`, `TextBlock`) are always-included base units (D-07).

**Emission:** beside `CORPUS` (`crates/uno-theme-fluent/src/lib.rs` lines 33, 44-54) emit a by-use table and a `lookup`-shaped accessor; whole-theme table stays for comparison/loader path (D-09).

---

### `tools/xtask/src/xaml_check.rs` / `xaml_gen.rs` (utility, CI tool)

**Analog:** `tools/xtask/src/template_contract.rs` lines 33-84 (subcommand shape, exit codes) + `tools/api-gen/src/main.rs` lines 33-53 (generate/check drift contract)

```rust
pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    match args.first().map(String::as_str) {
        Some("--check") if args.len() == 1 => check(root),
        _ => Err(USAGE.into()),
    }
}
```
Drift check prints `<path>: <problem>` / drift lines and returns `ExitCode::from(1)`; clean returns `ExitCode::SUCCESS`; usage/I/O is `Err(...)` → xtask main returns exit 3 (`tools/xtask/src/main.rs:48-54`). Dispatch is one `Some("xaml-gen") => xaml_gen::run(...)` arm in `tools/xtask/src/main.rs` lines 30-46, plus a `mod` line at 13-21 and a `USAGE` update at 44.

**CI wiring** — `.github/workflows/ci.yml`: add `cargo xtask xaml-check` beside `cargo run -p api-gen -- check` (lines 76-78); compiled golden run in the `image-diff` job pattern (lines 174-219), with distinct candidate dir (Pitfall 14).

---

### `crates/uno-xamlc/tests/*.rs` (test, mixed)

**Analog:** `crates/uno-xaml/tests/templates.rs` lines 1-80; `crates/uno-xaml/tests/diagnostics.rs` lines 1-76; `crates/uno-xaml/tests/conditional.rs` lines 1-60; `crates/uno-theme-fluent/tests/corpus.rs` lines 1-50

Test conventions to copy: module doc comment naming the requirement; `const` namespace strings (`PRESENTATION`, `XAML`) and a `ns()` helper; small focused `#[test]` fns with a `tracer_*` first test per behavior; positioned-error assertions on `(error.file, error.line, error.column)` and `error.to_string().starts_with("file:3:9: ")` (diagnostics.rs 24-32); `Strict` RAII guard restoring diagnostics state (diagnostics.rs 57-72); corpus table assertions counting `UNO_FILES = 114` (corpus.rs 7-25).

No `#[ignore]` without a `waiver:` reason; `todo!`/`unimplemented!` denied (workspace lints, `Cargo.toml` lines 62-67). Every test must exist, assert and pass (stub gate).

---

### `crates/uno-xamlc/Cargo.toml` (config)

**Analog:** `crates/uno-xaml/Cargo.toml` lines 1-28; `tools/api-gen/Cargo.toml`

Copy the header shape: `[package] name/version = "0.0.0"/edition.workspace = true/publish = false`, `[lints] workspace = true`, path deps via `.workspace = true` (add `uno-xaml`, `uno-meta`, `uno-props`, `uno-styling`, `uno-element`, `uno-theme-fluent`, `serde_json` — all already workspace members, D-19). `crates/*` is already in workspace `members` (`Cargo.toml` line 3) so no workspace edit is needed. Declare `[[bin]]` (or rely on `src/main.rs`) for the CLI; add `#![forbid(unsafe_code)]` at the top of `lib.rs` like `uno-xaml/src/lib.rs:8`.

---

### `crates/uno-props/src/class_vtable.rs` / `crates/uno-element/src/framework_element.rs` / `page.rs` (MOD, activation)

**Analog:** `class_vtable.rs` lines 363-372; `framework_element.rs` lines 178-192; `page.rs` lines 20-75

Prefer a narrow additive public initializer hook on `Page` (or a public wrapper around `framework_element_created`) over changing `find_on_created` semantics globally (Open Question 1). If chaining is chosen, `find_on_created` is the exact loop to change; `framework_element_created` is private and registers the theme listeners SC2 depends on.

---

### `crates/uno-theme-fluent/build.rs` (MOD, build script)

**Analog:** same file, lines 35-68

Extend the generator loop: in addition to `corpus_table.rs`, emit the per-control unit table (or feed the unit graph to `uno-xamlc` at generation time). Keep the `include_str!` table shape (`writeln!(source, "    ({path:?}, include_str!({file:?})),")`) and the `rerun-if-changed=corpus` line. Update the comment at line 14 ("never compiled to Rust (XAML-05 is Phase 9)") — RESEARCH State of the Art flags it as stale.

---

### `tracking/deviations/09-*.md`, `tracking/xaml-unknowns-baseline.txt` (config, tracker)

**Analog:** `tracking/deviations/02-03-converter-winui-differs.md`; `tools/xtask/src/corpus_unknowns.rs` lines 22-25

Deviations cite `winui@14364e6c <path>:<line>` / `uno@2644c82a6f <path>:<line>` (see `template_contract.rs:29`). Opt-out pages (D-13) go in a checked-in coverage report; stale `phase-9` entries in `xaml-unknowns-baseline.txt` must be removed before the phase exits (Pitfall 15).

---

## Shared Patterns

### Positioned diagnostics
**Source:** `crates/uno-xaml/src/error.rs` lines 12-43; `crates/uno-xaml/src/loader.rs` lines 46-56
**Apply to:** every `uno-xamlc` error path (front_end, bind validate, emit, theme reachability)
```rust
pub struct XamlParseException { pub file: String, pub line: u32, pub column: u32, pub message: String }
// Display: "{file}:{line}:{column}: {message}"
XamlError::at(file, pos, message)
```
Never `unwrap`/`panic!` on IR; no silent fallback (D-13, ASVS V5/V7).

### Parsing and folding
**Source:** `crates/uno-xaml/src/parser.rs` (`parse_with_options`), `object_writer.rs:134` (`fold`)
**Apply to:** compiler front end, IR-equality test, theme unit extraction
Always `ParseOptions { profile, drop_unresolved_entries: false, ..ParseOptions::untrusted() }` for app pages; `trusted_embedded()` + permissive only for the repo corpus, with unknowns reported against the baseline (Pitfall 4).

### Template recipes and ThemeResource
**Source:** `crates/uno-element/src/framework_template.rs` lines 39-225
**Apply to:** compiled ControlTemplate/DataTemplate/ItemsPanelTemplate and Style emission
Emit `TemplateFactory` (fn pointer + `Rc<dyn Any>`), `TemplateContext::register_name`/`template_bind`/`set_visual_state_groups`/`set_theme_resource`; no stored closures, no one-shot `ThemeResource` resolution.

### Binding observation
**Source:** `crates/uno-binding/src/bindable_object.rs` lines 40-106
**Apply to:** generated `x:Bind` Bindable surface
Function-pointer callbacks + context pointer; tokens for unsubscribe; reuse `BindingSource`/`BindingOperations`, do not build a second notification system.

### Checked-in generated output + drift gate
**Source:** `tools/api-gen/src/main.rs` lines 33-53; `.github/workflows/ci.yml` lines 76-78
**Apply to:** `xaml-gen`/`xaml-check`, generated pages under `apps/catalog/src/generated/`, by-use theme table
`generate` writes; `check` regenerates in memory, prints drift, exits 1; CI runs it.

### Dynamic page registration
**Source:** `crates/uno-element/tests/frame_navigation.rs` lines 246-266; `crates/uno-meta/src/dynamic_metadata.rs` lines 96-109
**Apply to:** generated page structs, catalog page registry
`register_type(name, TypeIndex(TYPE_PAGE))` + `register_foreign_vtable(&'static ClassVTable)` before `Frame` navigates (Pitfall 9); append-only dynamic IDs.

## No Analog Found

Files with no close match in the codebase (planner should use RESEARCH.md patterns instead):

| File | Role | Data Flow | Reason |
|---|---|---|---|
| `apps/catalog/src/generated/*.rs` | generated (app) | transform | `apps/catalog` does not exist yet — Phase 8 executing (plans 08-19..08-21 define its contract); generate after it lands |
| `apps/catalog/Cargo.toml` (`compiled` feature) | config (app) | — | No `apps/catalog`; feature-flag shape from `apps/hello/Cargo.toml` |
| `apps/catalog/tests/goldens_compiled.rs` | test (golden) | file-I/O | No `apps/catalog`; `tests/goldens_catalog.rs` is a Phase 8 deliverable |
| `crates/uno-xamlc/src/emit/page.rs` page-struct shape (A1) | service (codegen) | transform | No per-type Rust struct embedded in the object model; shape is discretion pending the 09-01/09-02 initializer decision |
| `crates/uno-xamlc/src/theme/reachable.rs` reachability closure | service (graph) | transform | No existing reachability/closure code; `corpus_unknowns.rs` only shows walking the corpus table |
| `tools/xtask/src/size_report.rs` per-unit rodata attribution | utility (CI tool) | batch | No per-unit symbol-size measurement exists; `xtask size` (`main.rs:57-117`) measures whole binaries only |

## Metadata

**Analog search scope:** `crates/uno-xaml`, `crates/uno-theme-fluent`, `crates/uno-element`, `crates/uno-binding`, `crates/uno-styling`, `crates/uno-props`, `crates/uno-meta`, `tools/xtask`, `tools/api-gen`, `apps/hello`, `.github/workflows`, `tracking`, `baseline`
**Files scanned:** ~35
**Pattern extraction date:** 2026-12-19

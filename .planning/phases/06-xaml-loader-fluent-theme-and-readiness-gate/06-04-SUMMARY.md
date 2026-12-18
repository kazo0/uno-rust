---
phase: 06-xaml-loader-fluent-theme-and-readiness-gate
plan: 04
subsystem: xaml
tags: [xaml, loader, object-writer, resource-dictionary, templates, package-provider]

requires:
  - phase: 06-01
    provides: XAML parser, positioned node stream, ParseOptions, type_registry
  - phase: 06-02
    provides: markup-extension parse and dispatch (resolve_markup_extension, MarkupContext)
  - phase: 06-03
    provides: conditional XAML and mc:Ignorable decided at parse time
  - phase: 04
    provides: ResourceDictionary, ResourceScope, TemplateFactory/TemplateContext, ControlTemplate/DataTemplate/ItemsPanelTemplate, Style/Setter
provides:
  - uno_xaml::XamlReader::{load, load_with_options, load_from_uri} and XamlError (Parse / MarkupExtension, positioned)
  - uno_xaml::{load_dictionary_from_string, load_dictionary_from_uri, install_styling_loader, resolve_uri, take_deferred_errors}
  - object_writer: IR fold to ObjectNode tree, activation, string conversion, property elements, content and collection adds, x:Name, Resources scoping
  - templates loaded as TemplateFactory::with_context recipes with the defining ResourceScope captured
  - XAML-built ResourceDictionary (x:Key, x:Name and implicit type keys, theme/merged dictionaries, Source, lazy entries, x:Shared, element-form StaticResource/ThemeResource, forward references)
  - uno_styling seam: XamlLoadError, XamlUriLoader, install_xaml_loader; ResourceDictionary::load_source wired; Application::load_component / load_component_into
  - uno_styling: LazyContext key/theme/high_contrast/ctx, insert_lazy_with_context, insert_not_shared_with_context, ResourceScope::from_dictionaries
  - uno_imaging::package_provider (install_package_provider, lookup)
  - type_registry: resolve_element, resolve_full_name, resolve_member, converter_for, convert_string
affects: [06-05, 06-06, 06-07, 06-08, 06-09, 06-10, phase-07, phase-09-compiler]

actuals:
  tokens: 33645
  tasks: 3
  commits: 4
plan_head_before: f6519cb7bbc594dd7b82a8d75602aafb9b52ae18
plan_head_after: 736bd766cdd3a46967aaa063e11d08bbe12d9910

tech-stack:
  added: []
  patterns:
    - "The loader folds the flat node stream into an ObjectNode tree; a template keeps its content subtree as an Rc recipe"
    - "Dictionary entries are lazy factories with an Rc context (the entry recipe), so forward {StaticResource} references resolve once the dictionary is complete"
    - "uno-styling reaches the XAML loader through a function-pointer seam (install_xaml_loader) because uno-xaml depends on uno-styling"
    - "Errors from deferred work (lazy entries, template replay) are recorded and read with take_deferred_errors; load-time validation keeps them rare"

key-files:
  created:
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/loader.rs
    - crates/uno-imaging/src/package_provider.rs
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-xaml/tests/templates.rs
    - crates/uno-xaml/tests/dictionary.rs
    - .planning/phases/06-xaml-loader-fluent-theme-and-readiness-gate/deferred-items.md
  modified:
    - crates/uno-xaml/Cargo.toml
    - crates/uno-xaml/src/lib.rs
    - crates/uno-xaml/src/type_registry.rs
    - crates/uno-xaml/src/parser.rs
    - crates/uno-xaml/src/markup_extensions.rs
    - crates/uno-imaging/src/lib.rs
    - crates/uno-styling/src/resource_dictionary.rs
    - crates/uno-styling/src/application.rs
    - crates/uno-styling/src/scoped_resources.rs
    - crates/uno-styling/tests/resource_dictionary.rs
    - tools/xtask/src/port_status.rs
    - tracking/upstream-tests (7 inventories, dispositions only)

key-decisions:
  - "XamlUriLoader takes an optional target object (fn(uri, into)). ResourceDictionary.Source loads into the declaring dictionary, and LoadComponent(component, uri) populates the existing object. No absorb or copy step is needed."
  - "Lazy dictionary entries carry an Rc<dyn Any> recipe (insert_lazy_with_context), mirroring TemplateFactory::with_context. LazyContext gained the key, theme and high-contrast flag of the lookup."
  - "Element-form <ThemeResource x:Key ResourceKey/> is a not-shared entry that re-resolves under each lookup's theme. <StaticResource> is shared and resolves once. An alias that names its own key skips its own dictionary."
  - "Entries capture the dictionaries around them weakly, so an entry never keeps its enclosing dictionaries alive. Templates capture their definition scope strongly, as ResourceScope requires (see Known Limits)."
  - "An entry with no x:Key but an x:Name is keyed by its name (WinUI and Uno dictionaries). The fallback is the implicit key: Style.TargetType, DataTemplate DataType, then the element type."
  - "The presentation namespace also maps Windows.UI, Windows.Foundation and Windows.UI.Text, as WinUI's default namespace list does. Without them <Color>, <Point> and <FontWeight> elements did not resolve."
  - "xtask port-status: a ported row passes when any crate citing the same upstream file has the mapped test. Before this, citing a test file from a second crate made every row already ported elsewhere a violation."

patterns-established:
  - "Loader entry points always install the uno-styling loader seam; hosts call install_styling_loader once at startup for Application::load_component"
  - "Untrusted URIs pass through uno_imaging::ms_appx::resolve before uno_types::Uri::parse can normalise a '..' away"

requirements-completed: [XAML-04]

coverage:
  - id: D1
    description: "XamlReader::load builds a live Border/TextBlock tree with converted values and x:Name registered (tracer)"
    requirement: XAML-04
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/loader.rs#tracer_border_with_named_text_block_loads_into_a_live_tree"
        status: pass
    human_judgment: false
  - id: D2
    description: "ControlTemplate/DataTemplate/ItemsPanelTemplate are replayable recipes: names, TemplateBindings, visual states, independent trees per application, captured definition scope, unknown type is a positioned load error"
    requirement: XAML-04
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/templates.rs (7 tests)"
        status: pass
    human_judgment: false
  - id: D3
    description: "XAML-built ResourceDictionary: x_key, type_key, theme_dictionary, merged_dictionary (inline, Source, cycle), lazy and not-shared entries, static_resource_element, theme_resource_element, forward_based_on, duplicate keys, element Resources scoping, LoadComponent"
    requirement: XAML-04
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/dictionary.rs (29 tests)"
        status: pass
    human_judgment: false
  - id: D4
    description: "ResourceDictionary::load_source loads through the seam; SourceLoadPhase6 removed; unset Source is InvalidSource"
    requirement: XAML-04
    verification:
      - kind: unit
        ref: "crates/uno-styling/tests/resource_dictionary.rs#source_ms_appx_uri_is_validated_and_loads_through_the_xaml_loader"
        status: pass
    human_judgment: false
  - id: D5
    description: "Type registry over static and dynamic types; loader edge cases (unknown type/member, bad value, empty/malformed input, relative and traversal Source, dynamic host type, LoadComponent into an existing object)"
    requirement: XAML-04
    verification:
      - kind: integration
        ref: "crates/uno-xaml/tests/loader.rs (15 tests)"
        status: pass
    human_judgment: false
  - id: D6
    description: "Upstream inventories: 17 rows ported, no awaiting:phase6 rows left in the seven files, port-status --check exits 0"
    requirement: XAML-04
    verification:
      - kind: other
        ref: "cargo xtask port-status --check --test-log <workspace log> (exit 0, 0 violations)"
        status: pass
    human_judgment: false

duration: 28min
completed: 2026-12-18
status: complete
---

# Phase 6 Plan 04: XAML Loader Summary

**`XamlReader::load` turns the parsed IR into live objects. Templates become replayable `TemplateFactory` recipes that capture their definition scope. XAML-built dictionaries support keyed, type-keyed, theme, merged and `Source` entries, all lazy. `ResourceDictionary.Source` and `Application.LoadComponent` load through a function-pointer seam installed into uno-styling.**

## Performance

- **Duration:** about 28 min (2026-12-18T21:49Z to 22:17Z)
- **Tasks:** 3, one of them the tracer
- **Files:** 26 changed (+2901 / -102)

## Accomplishments

- `object_writer.rs` works in two steps:
  - It folds the flat `XamlNode` stream into an `ObjectNode` tree.
  - It then walks the tree. Elements activate through `activate_type`. Attribute strings convert through `type_registry::convert_string`, which uses `DefaultValueConverter`, `Auto` = NaN, Brush, FontFamily and Geometry. `{...}` values dispatch through `resolve_markup_extension`, with the loader's resource scope and template context passed in. Property elements, content properties and implicit collection adds apply through each collection's own API: UIElementCollection, Row/ColumnDefinitions, Inlines (text becomes a `Run`), GradientStops, Transforms, Items, Setters, VisualState(Group) members, Storyboard children and VSM groups.
  - `x:Name` sets `Name` and registers in the root namescope, or in the template namescope when replaying a template.
  - Struct, enum, `x:Double` / `x:String` and other intrinsic elements build from their text content.
- `<Border.Resources>` takes either an explicit or an implicit dictionary. The loader pushes it onto its parser-context scope, so children's `{StaticResource}` resolves before the tree is parented.
- Templates:
  - Content is validated at load: unknown or abstract types are positioned errors.
  - The content is stored in an `Rc` recipe. `replay_template_ir` rebuilds it against `TemplateContext`.
  - ControlTemplate `TargetType` and the definition `ResourceScope` are captured.
- Dictionaries:
  - Every entry is a lazy factory.
  - `x:Shared="False"` makes an entry not shared.
  - ThemeDictionaries and MergedDictionaries are supported, and `Source` resolves relative to the document's URI.
  - A Source cycle and a duplicate key are positioned errors.
  - Element-form `StaticResource` and `ThemeResource` work both as entries and as property values (`<Setter.Value><StaticResource .../></Setter.Value>`).
- uno-styling:
  - `load_source` now loads, and `SourceLoadPhase6` is gone.
  - Added `Application::load_component` and `load_component_into` (06-08 extends `Application` further).
  - Added the lazy-entry context and `ResourceScope::from_dictionaries`.
- uno-imaging `package_provider`: synchronous, append-only lookup through function pointer + ctx, keyed by `PackagePath`.
- Upstream tests: 17 rows ported. Uno's App.xaml, Test_Dictionary*.xaml and Test_Control fixtures load through the runtime loader, including conditional `not_win:` / `win:` and `mc:Ignorable`.

## Task Commits

1. **Task 1 (tracer):** `fbd2ec9` feat(xaml): object writer and XamlReader::load tracer (XAML-04). Tracer gate: auto mode, verify re-run passed, then expansion.
2. **Task 2 (TDD):**
   - RED `9679933` test(06-04): add failing tests for template factories and XAML-built dictionaries
   - GREEN `ae30b44` feat(xaml): replayable template factories, dictionary Source loading and LoadComponent (XAML-04)
3. **Task 3:** `736bd76` test(xaml): full type registry, loader edge cases and ported dictionary/namescope tests (XAML-04)

## TDD Gate Compliance

- **RED (`9679933`):** 20 of 22 new tests failed at run time.
  - All 7 template tests failed: the template content was walked as ordinary content and reported "does not take content".
  - 13 of 15 dictionary tests failed for the same reason.
  - The RED commit also holds the seams the tests compile against: `install_xaml_loader`, `XamlLoadError`, `Application::load_component`, and the loader entry points.
  - Two dictionary tests already passed: the cycle-error test and LoadComponent, because a load error at line 2 and the seam itself already existed.
- **GREEN (`ae30b44`):** templates 7/7 and dictionary 15/15 pass. The Source cycle needed a loading-stack guard; without it the first run overflowed the stack.
- **REFACTOR:** none.

## Decisions Made

See `key-decisions` in the frontmatter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] `ResourceScope::from_dictionaries` added to `scoped_resources.rs`**
- **Found during:** Task 1.
- **Issue:** The loader needs a scope built from the dictionaries of elements that are not parented yet. `ResourceScope` had no constructor for that.
- **Fix:** One constructor. The file was not in `files_modified`.
- **Commit:** `fbd2ec9`.

**2. [Rule 3 - Blocking] The loader seam takes a target object**
- **Issue:** The plan's `fn(uri) -> Result<root>` cannot implement `LoadComponent(component, uri)`. It also cannot load a `Source` into the dictionary that declares it, which WinUI requires.
- **Fix:** `XamlUriLoader = fn(uri, into: Option<&Strong<DependencyObject>>)`.
- **Commits:** `9679933`, `ae30b44`.

**3. [Rule 3 - Blocking] `LazyContext` carries a context object, the key and the theme**
- **Issue:** `LazyFactory` is a bare `fn(&LazyContext)`. Without a per-entry context, a XAML entry has no way to know which subtree to build. Without the theme, a ThemeResource alias has no way to follow the lookup.
- **Fix:** Added `insert_lazy_with_context` and `insert_not_shared_with_context`. Existing callers are unchanged.
- **Commit:** `ae30b44`.

**4. [Rule 1 - Bug] `<Color>`, `<Point>` and `<FontWeight>` elements did not resolve**
- **Issue:** Uno's Test_Dictionary failed to load with "unknown type 'Color'".
- **Fix:** Added WinUI's WinRT struct namespaces to the presentation namespace list.
- **Commit:** `736bd76`.

**5. [Rule 2 - Security, T-06-06] `..` in a relative Source was normalised away before validation**
- **Issue:** `uno_types::Uri::parse` (inside `set_source`) silently turned `../Secret.xaml` into a package-root path.
- **Fix:** The writer now validates the resolved URI with `ms_appx::resolve` first, which refuses `..`. Test: `traversal_in_a_relative_source_is_refused`.
- **Commit:** `736bd76`.

**6. [Rule 3 - Blocking] xtask port-status accepts ported tests from any citing crate**
- **Issue:** All seven inventories were already cited from uno-styling, uno-props or uno-element. Citing them from uno-xaml as well, as the plan asks, made every row already ported in those crates a violation.
- **Fix:** The check now takes the union of crates that cite an inventory. A new xtask unit test covers it.
- **Commit:** `736bd76`.

**7. [Rule 3 - Blocking] Small renames and new edges**
- `resolve_type` was renamed to `resolve_element`, with 4 call sites updated in `parser.rs` and `markup_extensions.rs`.
- uno-xaml gained a `uno-anim` dependency (workspace crate) for Storyboard children.
- **Commits:** `fbd2ec9`, `736bd76`.

**8. [Scope] Unported rows carry dispositions instead of ports**
- **Issue:** Of the 63 `awaiting:phase6` rows, 46 rely on things outside this plan:
  - Uno's compiled x:Class test pages and their generated fields, or `Subclassed_Dictionary` (phase 9 compiler);
  - the `ms-resource:` scheme (06-07);
  - XamlControlsResources (06-09);
  - host-typed ResourceDictionary subclasses (06-10);
  - ContentPresenter and ItemsControl test pages (phase 7).
- **Fix:** Each row cites the upstream reason. `When_Source_And_Globbing_From_Included_File` is `n/a:msbuild-page-globbing`.
- **When_EarlyItems:** ported as the loader-namescope assertion the original disposition named. A `Border x:Name="b1"` declared as an item is findable through `FindName`. The upstream's ItemsPresenter Loaded step needs a live host, which uno-xaml tests do not have.

---

**Total deviations:** 8: 4 blocking, 1 bug, 1 security, 1 tooling, 1 scope. **Impact:** no new external dependency. Every prohibition holds:
- no RefCell borrow is held across property set, activation or markup dispatch;
- template children are never instantiated at load;
- `SourceLoadPhase6` is gone.

## Issues Encountered

- `cargo xtask port-status --capture` fails on a pre-existing bad WinUI citation in `uno-binding/src/property_path_listener.rs`. It is logged in `deferred-items.md`. The inventories already existed, so only their dispositions changed.
- Skia-backed tests need `UNO_SKIA_LIB` pointing at the main checkout's `libSkiaSharp.dll`, as noted in 06-03.

## Known Limits

- A template captures its definition `ResourceScope` strongly. A template stored in a dictionary entry therefore keeps its own dictionary alive (an Rc cycle). This does not matter for theme dictionaries that live for the whole process. It needs a weak scope once dictionaries are unloaded.
- A dictionary entry's `x:Name` registers in the entry's own namescope, not the page's. This is why `When_xName_In_Dictionary_Reference_Equality` waits for phase 9.
- `Setter.Target` setters keep their `Value` as text: the target property is only known when the setter applies.
- An unknown attribute or member is a load error. Strict and lenient diagnostics are 06-05.
- A lazy entry that fails on first lookup materializes as `Null`, and the error goes to `take_deferred_errors()`.

## Known Stubs

None. `replay_template_ir` returns a bare `Border` only when a validated recipe still fails to build, and it reports the error.

## User Setup Required

None.

## Next Phase Readiness

- 06-05 can attach diagnostics to `XamlError` positions and choose between strict and lenient handling of unknown members.
- 06-06 builds `x:Load` / `x:DeferLoadStrategy` on the `ObjectNode` tree. A deferred subtree can be stored the same way template content is.
- 06-07 adds `ms-resource:` and `.resw` behind `resolve_uri` and the package provider.
- 06-09 loads the Fluent corpus with `load_dictionary_from_string` and `ParseOptions::trusted_embedded()`.
- 06-10 host types resolve by name through `resolve_full_name`. This is already tested with `register_type`.

## Self-Check: PASSED

- Created files exist: `object_writer.rs`, `loader.rs`, `package_provider.rs`, `tests/{loader,templates,dictionary}.rs`, `deferred-items.md`.
- Commits `fbd2ec9`, `9679933`, `ae30b44` and `736bd76` are on this branch: 4 commits measured from `plan_head_before`.
- Verification:
  - `cargo test --workspace` (with `UNO_SKIA_LIB` set): 2497 passed, 0 failed.
  - `cargo test -p uno-xaml`: templates 7, dictionary 29, loader 15, all pass.
  - `cargo test -p uno-styling` and `cargo test -p uno-imaging`: pass.
  - `cargo clippy -p uno-xaml -p uno-styling -p uno-imaging -p xtask --all-targets -- -D warnings`: clean.
  - `cargo xtask stub-gate` and `cargo xtask core-purity`: exit 0.
  - `cargo xtask port-status --check --test-log <workspace log>`: exit 0, 0 violations.
  - `cargo run -p api-gen -- check`: clean.
- Acceptance greps:
  - `SourceLoadPhase6` in `crates/`: 0;
  - `TemplateFactory::with_context`: 1;
  - `pub fn load_component`: 2;
  - `insert_lazy|add_theme_dictionary|insert_not_shared`: 4;
  - `dynamic_metadata` in `type_registry.rs`: 2;
  - `awaiting:phase6` in the three ContentPresenter/ItemsControl inventories: 0.

---
*Phase: 06-xaml-loader-fluent-theme-and-readiness-gate*
*Completed: 2026-12-18*

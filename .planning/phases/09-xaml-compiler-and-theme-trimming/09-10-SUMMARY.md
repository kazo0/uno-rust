---
phase: 09-xaml-compiler-and-theme-trimming
plan: "10"
subsystem: xaml
tags: [rust, xaml, markup, binding, resources]
requires:
  - phase: "09-14"
    provides: Integrated component registration, public fields and upstream fixture jobs
  - phase: "09-03"
    provides: Compiled dictionary entries, resource scopes and template factories
provides:
  - Compiled bindings, type and null values, custom resource lookup and app markup extensions
  - Package URI registration, dictionary and application activation and original source locations
  - Nine ported upstream tests and two additional registry regressions
affects: [09-04, 09-09, 09-11, 09-16]
actuals:
  tokens: 64325
  tasks: 2
  commits: 2
plan_head_before: 6c38a13e3c4257d44d77aa911c2ae5d491cd3dcb
plan_head_after: 4aed1378dc4ef5ee755bb6c5a806ad745a083ff5
tech-stack:
  added: []
  patterns: [MarkupServiceProvider, BindingOperations, ClassVTable, thread-local function pointers]
key-files:
  created:
    - crates/uno-xamlc/src/emit/markup.rs
    - crates/uno-xamlc/tests/markup.rs
    - crates/uno-xamlc/tests/ported_uris.rs
    - crates/uno-xamlc/tests/fixtures/markup/
    - crates/uno-xamlc/tests/generated/markup/
  modified:
    - crates/uno-xaml/src/markup_extensions.rs
    - crates/uno-xaml/src/front_end.rs
    - crates/uno-element/src/activation.rs
    - crates/uno-styling/src/resource_resolver.rs
    - crates/uno-styling/src/resource_dictionary.rs
    - crates/uno-xamlc/src/emit/mod.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/page.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/src/types.rs
    - tools/xtask/src/xaml_gen.rs
key-decisions:
  - "Share extension classification and argument validation with the loader. Emit typed calls and escaped literals."
  - "Register factories for new components and builders for existing Source targets."
  - "Keep the first OriginalSourceLocation on the object so a reference cannot overwrite the declaration."
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: Compiled and loaded pages receive the same values, source updates, two-way edits and positioned errors.
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test markup"
        status: pass
    human_judgment: false
  - id: D2
    description: Compiled dictionaries resolve through both package URI forms and preserve declaration locations and lazy creation.
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "cargo test -p uno-xamlc --test ported_uris"
        status: pass
    human_judgment: false
duration: 19min
completed: 2026-12-20
status: complete
---

# Phase 09 Plan 10 — Compiled markup extensions and dictionary sources

**All nine assigned upstream cases pass on compiled objects. The two inventories retain 16 Phase 9 rows for 09-09.**

## Task commits

- `871ca47` emits live bindings, nested resource lookups, relative sources, nulls, types and custom extensions. The tracer checks both directions of a binding, ElementName, a templated parent, an app converter, CustomResource, and an app ProvideValue implementation with a quoted argument. Unknown and malformed extensions match loader messages and positions. The tracer, drift, stub and core purity checks passed before and after commit.
- `4aed137` registers package URIs, initializes typed dictionaries and applications, emits original source locations and ports the five location and four URI cases. Two further tests exercise the converter collection, fallback loader, cycle detection, invalid URIs and independent dictionary instances. Exactly nine dispositions changed to ported.

## Integration notes and deviations

- The loader lacked a CustomResource handler. Added a shared per-thread `uno_styling::resource_resolver::set_custom_resource_loader` callback and exposed the loader's prefix and argument helpers. The app registers its ProvideValue vtable after generated metadata registration. The loader resolves x:Type to the full name string and the compiler emits that value after resolving the type. The XAML name Box becomes the field `box_` while retaining its original namescope spelling.
- The loader's diagnostic position is transient. Added `stamp_source` and `source_location` in the resolver using the attached OriginalSourceLocation property. A source reference leaves stamping to the referenced file. The generator counts the element name after the opening bracket and excludes a UTF-8 signature.
- Compiling the pinned application required an Application root, recursive discovery of package paths, app collection metadata and resource property elements. The application test installs the generated application dictionary on Application.Current. The miscased page also needs the existing Fluent dictionary merged into that scope. The 12 upstream files match Uno at `2644c82a6f` byte for byte before the trailing provenance comments. This preserves the original coordinates and the sample text about spiffiness in Test_Styles.xaml.
- The existing foreign activation path skipped explicit create slots. It now honors the exact type's factory, which calls create_subclass for generated nonvisual components. The test app uses that same path for MyConverter and throwing constructors. The dictionary module validates the Files URI, calls the registry before the loader and exposes a non-materializing theme membership query. Call generated `register_all()` before loading package URIs. Matching folds ASCII case for generated ASCII package paths.
- Source and component registration are thread-local. Builders run outside the registry borrow and a guard rejects recursion through either URI spelling. Markup values use escaped Rust literals. No dependency, threshold, shared planning state or lockfile changes.

## Verification

- Locked build of uno-xamlc and uno-styling passed. All 53 uno-xamlc, 111 uno-styling, 216 uno-xaml and 9 uno-element activation tests passed with no ignored cases.
- Generation and `cargo xtask xaml-check` passed. The WebAssembly compiler profile matched the markup output. Native tests used the assigned Skia DLL. Browser execution and workspace-wide integration remain with the parent.
- Clippy for uno-xamlc and uno-styling with all targets and warnings denied, stub-gate, core-purity, compiler and test rustfmt checks and git diff whitespace checks passed.
- `cargo xtask port-status --check --test-log target/plan-09-10-combined.log` passed with the parent's `X:/src/uno-rust/target/merged-09-14-tests.log` plus fresh local compiler and styling test output. The two cited inventories report 55 of 55 ported cases passing across 78 rows. Global capture was excluded as directed because of the unrelated ValueBuffer.cpp path issue.

## Threat flags

Recursive discovery reads XAML under the configured input directory. It skips linked directories and the output directory, validates package path characters and rejects duplicate generated module names. No network or installation step was added.

## Self-Check: PASSED

Verified both commits and all 66 changed files. The implementation diff measured 257,299 characters. All seven plan acceptance checks passed. No tracked files were deleted.

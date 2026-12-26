---
phase: 09-xaml-compiler-and-theme-trimming
plan: "20"
subsystem: xaml-compiler
tags: [xamlc, binding, resources, ms-resource, x-load, parity]
requires:
  - phase: "09-17"
    provides: The parity compile job and the test that compares it with the loader
  - phase: "09-19"
    provides: The loader's current object writer
provides:
  - Binding elements bind in compiled pages, templates and resource entries
  - One converting assign helper for pages and theme units
  - front_end::is_ms_resource, ms_resource_text, ms_resource_value and check_font_uri in uno-xaml
  - Fixtures BindingElement, StringResources and MsResource in the parity job
affects: ["09-21", "09-22", "09-23"]
actuals:
  tokens: 22234
  tasks: 3
  commits: 7
  plan_head_before: 4d4d7797ac70c002b93a9edc92325379937a382e
  plan_head_after: f1483f0b2d9570ea9deb7c660517f3a553e3b88c
tech-stack:
  added: []
  patterns:
    - Loader functions return a plain message, and each backend adds its own position
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/parity/BindingElement.xaml
    - crates/uno-xamlc/tests/fixtures/parity/StringResources.xaml
    - crates/uno-xamlc/tests/fixtures/parity/MsResource.xaml
  modified:
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xaml/src/xuid.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-xaml/src/front_end.rs
    - crates/uno-xamlc/tests/parity.rs
    - crates/uno-xamlc/tests/ported_resources.rs
    - crates/uno-xamlc/tests/diagnostics.rs
    - crates/uno-xamlc/tests/xbind.rs
    - crates/uno-xamlc/tests/fixtures/xbind/ActionControl.xaml
key-decisions:
  - Generated pages call uno-xaml directly for ms-resource values, so no generated helper changed for them.
  - A malformed ms-resource URI fails the build, because its form does not depend on the string tables.
  - A FontFamily given by a Setter is not checked at build time, because the loader does not check it either.
requirements-completed: [XAML-05, BIND-03]
coverage:
  - id: D1
    description: Binding elements give the loader's values on typed and object properties, in templates and in resource entries, and Setter.Value keeps the Binding object
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#tracer_binding_elements_match_the_loader"
        status: pass
    human_judgment: false
  - id: D2
    description: String resources convert to the property type
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#string_resources_convert_to_the_property_type_as_in_the_loader"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/ported_resources.rs#when_implicit_conversion"
        status: pass
    human_judgment: false
  - id: D3
    description: ms-resource attribute values show the localized value, and a missing key gives an empty string and one record
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#ms_resource_attributes_show_the_localized_value_as_in_the_loader"
        status: pass
    human_judgment: false
  - id: D4
    description: Refused font and ms-resource URIs fail the build with file, line and column
    requirement: XAML-05
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/diagnostics.rs#a_refused_font_uri_fails_the_build, #a_refused_ms_resource_uri_fails_the_build"
        status: pass
    human_judgment: false
  - id: D5
    description: A bound x:Load subtree with a plain Name loads again while the old element is held
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/xbind.rs#bound_load_releases_a_plain_name_while_the_old_element_is_held"
        status: pass
    human_judgment: false
duration: 22 min
completed: 2026-12-25
status: complete
---

# Phase 09 Plan 20: Compiled values match the loader Summary

**Compiled pages now bind `<Binding/>` elements, convert string resources, resolve `ms-resource:` attributes and release plain names on unload, as the loader does. This closes CR-02, CR-03, WR-01 and WR-06.**

## Task commits

1. **Task 1, tracer:** `bb4d2d3f` (feat)
2. **Task 2:** `9e3528ae` (test, failing), `3ef66e93` (feat)
3. **Task 3:** `c44823af` (test, failing), `37b4bbf3` (fix)
4. **Follow-up:** `f1483f0b` (test) covers `/Files/` URIs on the bitmap URI properties

`e14c65c7` is the first commit of this summary, so the measured count is seven. Task 1 is one commit, so its failing run is recorded below and not in a separate commit.

## How each test failed first

| Test | Failure before the change |
|---|---|
| `tracer_binding_elements_match_the_loader` | The compiled page panicked: `compiled property: TypeMismatch` |
| `string_resources_convert_to_the_property_type_as_in_the_loader` | The same panic |
| `when_implicit_conversion` | The same panic, when `FineSpline` was first read |
| `ms_resource_attributes_show_the_localized_value_as_in_the_loader` | The compiled page had `ms-resource:Greeting` where the loader had `Hi`, and it recorded nothing for the missing key |
| `a_refused_font_uri_fails_the_build` | `ms-appx:///../Fonts/x.ttf#X` compiled |
| `bound_load_releases_a_plain_name_while_the_old_element_is_held` | The reload panicked: `compiled name: DuplicateName("PlainInner")`. WR-06 is real |

The panic hid the untyped cases in the first two tests. To see them, the panic in the generated parity helper was removed for one run and then regenerated. `Tag`, `Content` and the resource entry held the `Binding` object itself. `Width`, `Margin`, `Background` and `HorizontalAlignment` stayed at their defaults.

`a_refused_ms_resource_uri_fails_the_build` was added with the fix and was not run before it. The typed `Width="ms-resource:Width"` and Setter cases were also added with the fix. By reading the code, a typed value was converted at build time before the change, so it would have failed the build of the whole parity job.

One part of WR-01 was not a difference. A `/Files/` URI on `Image.Source`, `BitmapImage.UriSource`, `BitmapIcon.UriSource` and `BitmapIconSource.UriSource` already gave the loader's result, because `set_uri_source_from_string` handles that form. A key that names a string, such as `ms-resource:Logo`, did differ. The fixture keeps both forms.

`Inlines="ms-resource:Greeting"` has no case, because the loader refuses text in that attribute. The fix commit also changed the message that the font test expects, from the family name to `contains a '..' path segment`, because one input spells the scheme in capitals. The `both` function in `tests/parity.rs` now runs every fixture in strict diagnostics mode with a string table installed.

## Generated files

Task 1 changed only the shared `helpers.rs` files, apart from the new parity fixtures. Tasks 2 and 3 changed only the parity and xbind fixture output. No catalog page and no theme unit body changed.

## Verification

| Check | Result |
|---|---|
| `cargo test -p uno-xamlc -p uno-xaml -p xtask` | exit 0, 578 passed |
| `cargo test -p uno-theme-fluent --features compiled` | exit 0, 184 passed |
| `cargo test -p catalog --features compiled` | exit 0, 72 passed, including `compiled_popups` and `compiled_reachability` |
| `cargo test -p catalog` (loader build, extra) | exit 0, 65 passed |
| `cargo xtask xaml-check`, `stub-gate`, `core-purity` | exit 0 each |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `set_binding` in object.rs; `fn when_implicit_conversion` in crates | 1 and 1 |
| Diff of Cargo.lock, goldens, image policies and size budget since the base commit | empty |

The suites ran at `37b4bbf3`. After the test-only commit `f1483f0b`, `xaml-check`, the parity test, clippy on uno-xamlc and the loader catalog suite ran and passed. The full workspace suite was not run. `gsd_run check tdd-red-evidence` was not run, because it does not read cargo's output format.

## Deviations from Plan

**1. [Rule 2 - Missing critical] Malformed `ms-resource:` URIs fail the build**
- **Found during:** Task 2
- **Issue:** The loader refuses `ms-resource:///Files/../x.png` with a position. A compiled page would have panicked when it ran.
- **Fix:** The emitter parses the URI with the loader's own function and returns a positioned error.
- **Commit:** `3ef66e93`

**2. The planned single function became two.** `ms_resource_value` resolves and converts. `ms_resource_text` only resolves, because the three bitmap URI properties take text and accept relative paths.

`emit/markup.rs` and `emit/value.rs` are in the plan's file list but needed no change. `object_writer.rs` is not in the list and changed, because the loader now calls the shared functions.

## Open items

- A string that cannot be converted still panics without a position. 09-21 owns this, as the plan says. The new calls end in `.expect("ms-resource value")`.
- The loader records a missing font file in strict mode. A compiled page does not, because it checks the URI at build time only.
- A string resource behind `{ThemeResource}` does not convert, in either build. Recorded in `deferred-items.md`.

## Known Stubs

None.

## Self-Check: PASSED

All listed files exist and all listed commits are ancestors of HEAD.

---
phase: 09-xaml-compiler-and-theme-trimming
plan: "21"
subsystem: xaml-compiler
tags: [xamlc, resources, diagnostics, source-uri, theme-trimming]
requires:
  - phase: "09-20"
    provides: One converting assign helper and the ms-resource functions of the loader
  - phase: "09-17"
    provides: Reachability scopes and the theme size record
provides:
  - Build error for a dictionary Source outside the compile set, with xamlc:Compile="False" as the recorded opt-out
  - ResourceDictionary::load_compiled_source in uno-styling
  - uno_xaml::report_deferred_error for generated code
  - Positioned reports for every run-time resource failure in a compiled page
  - Build errors for forward references between named resources and for theme keys that some themes lack
  - xaml-gen removes generated files that it no longer produces
affects: ["09-22", "09-23"]
actuals:
  tokens: 893848
  tasks: 3
  commits: 10
  plan_head_before: 8346b9359d1e4642b2dcd28044b99c0018710c83
  plan_head_after: 5c9f01993bf4e823978ce91d3e429315c181cc5c
tech-stack:
  added: []
  patterns:
    - Generated code passes FILE, line and column to one helper per kind of lookup
    - A member with a nested lookup is emitted in a closure, so a failure skips it as a whole
    - Theme units call small functions of their own that add the unit's path
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/build_modes/DictionaryOptOut.xaml
    - crates/uno-xamlc/tests/fixtures/build_modes/ComputedSource.xaml
    - crates/uno-xamlc/tests/fixtures/build_modes/Palette.xaml
    - crates/uno-xamlc/tests/fixtures/build_modes/MissingKeys.xaml
    - crates/uno-xamlc/tests/fixtures/build_modes/Failing.xaml
    - crates/uno-xamlc/tests/fixtures/build_modes/xamlc-types.json
  modified:
    - crates/uno-xamlc/src/coverage.rs
    - crates/uno-xamlc/src/emit/markup.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/src/theme/reachable.rs
    - crates/uno-xamlc/src/lib.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-styling/src/resource_dictionary.rs
    - tracking/deviations/09-11-compiler-constructs.md
key-decisions:
  - A compiled page records a resource failure, leaves that one property alone and builds the rest. The loader refuses the page.
  - A theme key must be defined for the themes that can read the reference, not always for all three.
  - The forward-reference rule covers ThemeResource and self-references too, because both fail in the same way.
requirements-completed: [XAML-05]
coverage:
  - id: D1
    description: A literal Source outside the compile set fails the build with a position, and only the marked dictionary can reach the loader
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/build_modes.rs#a_source_outside_the_compile_set_fails_the_build, #the_dictionary_opt_out_is_accepted_in_one_place_only"
        status: pass
    human_judgment: false
  - id: D2
    description: Run-time resource failures name the key, file, line and column that the loader gives, and the page is built
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/build_modes.rs#missing_and_unusable_resources_are_reported_and_the_page_is_built, #failing_extensions_are_reported_like_the_loader"
        status: pass
    human_judgment: false
  - id: D3
    description: A key that Fluent lacks must be defined for every theme that reads it
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/theme_units.rs#a_key_that_fluent_lacks_must_be_defined_for_every_theme"
        status: pass
    human_judgment: false
  - id: D4
    description: A named resource cannot use a later named one or itself
    requirement: XAML-05
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/diagnostics.rs#a_named_resource_cannot_use_a_later_named_one, #a_forward_reference_error_follows_the_scope_of_the_loader"
        status: pass
    human_judgment: false
  - id: D5
    description: generate deletes stale generated files and nothing else
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/diagnostics.rs#generate_removes_stale_output_only"
        status: pass
    human_judgment: false
duration: 85 min
completed: 2026-12-25
status: complete
---

# Phase 09 Plan 21: Positioned resource errors and the Source rule Summary

**A dictionary Source outside the compile set now fails the build unless its element says `xamlc:Compile="False"`, and a resource failure in a compiled page is reported with its key, file, line and column instead of ending the process. This closes D-20 (F-9-2, T-9-16), WR-07, IN-01, IN-04 and IN-05.**

## Task commits

1. **Task 1, tracer:** `6b6a673b` (feat)
2. **Task 2:** `d7220183` (test, failing), `51528d00` (feat), `1b8c6d43` (fix)
3. **Task 3:** `8ded2fc2` (test, failing), `4c549dd4` (feat)
4. **Follow-ups:** `dd7647da` (refactor, a clippy failure from Task 1), `043b2f51` (theme size record), `c66d24da` (deferred item), `5c9f0199` (test, theme suites read the reports)

`d7220183` also changes `types.rs` and `xaml_gen.rs`, because the new fixture needed a registered extension type.

## How each test failed first

| Test or case | Result before the change |
|---|---|
| Source outside the set | It compiled |
| Computed Source that names an uncompiled file | Panic: `compiled dictionary: InvalidSource(… URI scheme is not ms-appx)` |
| Opt-out on a dictionary | `xamlc:Compile requires a Page or UserControl root` |
| Same Source in other spellings | Passed already |
| StaticResource as attribute, element, Setter value, template member and Converter | Panic: `static resource` |
| ThemeResource on a page, in a template, as FallbackValue | Panics: `theme resource`, `template resource`, `binding theme resource` |
| A brush on `Width`; text that does not convert | Panics: `compiled property: TypeMismatch`, `resource conversion: …` |
| `ms-resource:` text that does not convert | Panic: `ms-resource value: …` |
| A markup extension that returns an error | Panic: `ProvideValue: …` |
| Alias of a missing key | No panic and no report. IN-05 is real |
| TemplateBinding in a template without a TargetType | Panic: `templated parent` |
| `RelativeSource=Self` as text | Panic: `literal argument: TypeMismatch` |
| Key defined only under Light | It compiled |
| Named resource that uses a later one | It compiled. With the same key in an outer dictionary it took the outer value, where the loader takes the later one |
| Stale generated file | It stayed |

One part of WR-07 is not a failure: a Binding takes any object as its Converter, in both builds. The fixture keeps that case as `AnyConverter`.

Task 1 is one commit. Its failing run was made with the fixture edited for that run. The Task 2 cases were run one at a time under `catch_unwind`, and that code was removed.

## What changed in the generated code

- The grep gate counted 1,394 bare lookup panics at the base commit (the plan said 1,370) and now prints 0.
- Theme units: `theme_resource` 2,211, `timeline` 1,704, `binding` 372 and `alias` 4,189 calls, as before. The 1,225 static lookups are now `static_resource` calls. They were nested in `assign` or `Setter::set_value` before.
- 26 `expect("binding argument")` and 2 `expect("literal argument")` remain. They guard text that the compiler has checked.

| Size | Before | After |
|---|---|---|
| Catalog, theme units by use (59) | 10,733,568 bytes | 10,621,952 bytes |
| Catalog, whole theme (112) | 11,220,992 bytes | 11,095,552 bytes |
| `hello` (`cargo xtask size`, limit 7,119,974) | 6,789,120 bytes | 6,791,680 bytes |

The "before" theme sizes are the 09-17 record, so they include the effect of the plans in between.

## Verification

All of these ran at `5c9f0199` unless noted.

| Check | Result |
|---|---|
| `cargo test -p uno-xamlc -p uno-xaml -p uno-styling` | exit 0, 594 passed |
| `cargo test -p uno-theme-fluent --features compiled` | exit 0, 184 passed |
| `cargo test -p catalog --features compiled` | exit 0, 72 passed, including `compiled_popups`, `compiled_reachability` and `compiled_theme_flip` |
| `cargo test -p xtask` | exit 0, 111 passed |
| Loader builds, extra: `-p catalog` and `-p uno-theme-fluent` | 65 and 179 passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0; also with the `compiled` features of the catalog and the theme |
| `cargo xtask xaml-check`, `stub-gate`, `core-purity` | exit 0 each |
| Grep gate for bare lookup panics | 0 |
| Coverage files changed since `e40ea090` | only `build_modes/xamlc-coverage.json` |
| Generated files deleted since `e40ea090` | none |
| Diff of Cargo.lock, goldens, image policies and size budget | empty |
| `cargo xtask size-report`, `cargo xtask size` | exit 0, run at `dd7647da`. Later commits change no code of these two binaries |

The full workspace suite and `port-status` were not run.

## Deviations from Plan

**1. [Rule 2 - Missing critical] More run-time failures are reported than the plan lists.** `ms-resource:` text (left over from 09-20), a TemplateBinding without a TargetType, and refused arguments of a Binding or an extension had the same bare panics. Commits `51528d00` and `1b8c6d43`.

**2. [Rule 2 - Missing critical] The compiled theme suites read the reports.** Static lookups no longer panic, so the suites would have missed a gap in the unit selection. `compiled_reachability` now accepts only keys that the whole theme drops, and `compiled_theme` accepts only keys that the loader misses too. The second guard was checked by breaking a key in a generated unit. Commit `5c9f0199`.

**3. The theme rule counts only the themes that can read the reference.** A reference inside the Light dictionary needs its key in Light only. Requiring all three there would refuse correct XAML.

**4. The "outer dictionary" clause of IN-04 became a rule about nearer dictionaries.** The loader always gives the later entry of the same dictionary, so an outer definition never makes a forward reference right. A nearer dictionary with the key does.

**5. The loader gives the position of an alias.** It reported 0:0, so there was no line and column to match. Commit `51528d00`.

**6. Test expectations changed after the failing-test commits:**
- `FAILURES` grew from 13 to 15 for the two added cases.
- `F64(7.0)` became `F64(7)`, which is how the value prints.
- The strict records are taken before the test runs the loader, because the loader adds its own.
- Forward references are expected at the attribute, where the compiler and the loader place all such errors, and the wording changed.

**7. Files outside the plan's list:** `emit/deferred.rs`, `theme/mod.rs`, `types.rs`, `tools/xtask/src/xaml_gen.rs`, two theme suites and the size record. `resource_resolver.rs` needed no change.

`actuals.tokens` covers the whole diff, as in 09-20. Without generated files, the size record and planning files it is 31,356.

## Open items

- The compiled and the loader build both miss `AcrylicBackgroundFillColorDefaultBackdrop`, which the menu flyout names. Its type, `DesktopAcrylicBackdrop`, is not ported. Compiled pages now report this where they said nothing before.
- A missing resource Converter in `x:Bind` is still silent. WR-08 in 09-22 owns it. The positioned helper is `helpers::resources::resolve`.
- A named resource that reaches a later one through an unnamed alias compiles. It is reported at run time.
- A theme unit that uses a new kind of lookup, for example a custom extension, does not compile until `unit_reports!` has a function for it.
- A `<StaticResource/>` element inside a collection member replaces the collection. Recorded in `deferred-items.md`.

## Known Stubs

None.

## Self-Check: PASSED

All listed files exist and all listed commits are ancestors of HEAD.

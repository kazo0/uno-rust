---
phase: 09-xaml-compiler-and-theme-trimming
plan: "27"
subsystem: xaml-compiler
tags: [xaml, xamlc, collections, itemscontrol, theme, diagnostics]
requires:
  - phase: "09-21"
    provides: Generated helpers in helpers.rs.in, recorded resource errors and the build check for keys
  - phase: "09-23"
    provides: Theme reachability and the by-use theme jobs
provides:
  - Resource elements as items of a collection, at their place, as in the loader
  - Build errors for items and objects that a property cannot take, with the loader's position and message
  - Recorded errors instead of a panic for refused literals and text Converters
  - ItemsControl, computed Sources and absolute Sources with dot segments in theme jobs
affects: ["09-28"]
actuals:
  tokens: 430320
  tasks: 3
  commits: 6
  plan_head_before: 8a0901424f367382f7083cb6afd2062170f1ff24
  plan_head_after: 9716b0a4d90e3c4e6fec4685ef78dcda7d3819ef
tech-stack:
  added: []
  patterns:
    - The emitter asks the loader's own function about new objects at build time, so both backends give one answer
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/parity/CollectionItems.xaml
    - crates/uno-xamlc/tests/fixtures/parity/FailingItems.xaml
    - crates/uno-xamlc/tests/fixtures/parity/PlainItemsControl.xaml
  modified:
    - crates/uno-xaml/src/front_end.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-props/src/property_system.rs
    - crates/uno-xamlc/src/emit/object.rs
    - crates/uno-xamlc/src/emit/value.rs
    - crates/uno-xamlc/src/emit/helpers.rs.in
    - crates/uno-xamlc/src/emit/resources.rs
    - crates/uno-xamlc/src/emit/markup.rs
    - crates/uno-xamlc/src/coverage.rs
    - crates/uno-xamlc/src/theme/reachable.rs
    - tracking/deviations/09-11-compiler-constructs.md
key-decisions:
  - Refused literals are recorded at run time and are not build errors, because the answer can differ in a running app (Popup.IsOpen).
  - Refused objects and items are build errors where the compiler can create the parent and the child. Elsewhere the page checks at run time and records.
  - package_path follows the run-time URI rule, so ms-appx:///../A.xaml names A.xaml.
requirements-completed: []
coverage:
  - id: D1
    description: Resource elements among the items of a collection match the loader (case a)
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#static_resources_in_collections_match_the_loader"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#a_static_resource_item_that_fails_is_recorded"
        status: pass
    human_judgment: false
  - id: D2
    description: Items that a property cannot take stop the build with the loader's position and message (case b)
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#items_that_a_property_cannot_take_stop_the_build"
        status: pass
    human_judgment: false
  - id: D3
    description: Refused literals and text Converters are recorded and do not panic the page (WR-05)
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/build_modes.rs#missing_and_unusable_resources_are_reported_and_the_page_is_built"
        status: pass
    human_judgment: false
  - id: D4
    description: A page with an ItemsControl builds in a theme job and has the same tree as the loaded page (case c)
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#an_items_control_matches_the_loader"
        status: pass
      - kind: unit
        ref: "crates/uno-xamlc/tests/theme_units.rs#an_app_type_derived_from_items_control_needs_a_unit"
        status: pass
    human_judgment: false
  - id: D5
    description: Computed Sources, and absolute Sources with dot segments, build when they work at run time (WR-03, WR-04)
    requirement: XAML-05
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/theme_units.rs#a_computed_source_may_define_any_key"
        status: pass
      - kind: integration
        ref: "crates/uno-xamlc/tests/build_modes.rs#a_source_matches_the_file_that_it_names_at_run_time"
        status: pass
    human_judgment: false
duration: 30 min
completed: 2026-12-26
status: complete
---

# Phase 9 Plan 27: Collection items, refused values and Sources Summary

**The compiler now asks the loader's own code whether a collection or property takes an object. Refused objects stop the build, refused text is recorded, and ItemsControl pages build with a trimmed theme.**

## Implementation

**Items (Task 1).** `uno_xaml::front_end` has `add_item` and `append`, and both backends call them. The copies in the generated helpers are gone. At build time the emitter creates the parent and the child and makes the same call, so a refused item stops the build with the loader's message at the loader's position. A `<StaticResource/>` item is emitted at its place among the other items. If it fails at run time, the error is recorded at the element and the rest of the page is built.

**Values (Task 2).** `check_writable` in uno-props is public. The emitter uses it for literals and object values. A refused literal such as `Delay="-1"` goes to `resources::store`, which records the error. A refused object element is a build error. A text `Converter` in a `{Binding}` takes the path that a text `RelativeSource` already took.

**Theme jobs (Task 3).** `ItemsControl` is on the list of controls that need no style unit. A computed Source in scope turns the build check for keys off. `package_path` follows the run-time URI rules for every spelling of a Source.

`BY_USE_UNITS` did not change: `apps/catalog/src/generated/theme.rs` has no diff against the base. The new build checks refused no checked-in markup.

## Test-first record

| Task | Commit | Failure seen before the change |
|---|---|---|
| 1 | `440fe671` | The compiled panels had "first" and "last" without "shared", and the gradient had no stops. A child of `NavigationViewItem.MenuItems` compiled. |
| 2 | `b2c5e42e` | The page panicked with `literal argument: TypeMismatch` for the Converter. With that fixed it panicked with `compiled property: InvalidValue` for the first literal. `Border.Child` with a brush compiled. |
| 3 | `8cdfe761` | `PalBrush` was refused for Light, Dark and HighContrast. `ms-appx:///Views/../Themes/Known.xaml` and `ms-appx:///../Themes/Known.xaml` were refused by the build. |

Limits of this record:

- A test with several cases stops at its first failure, so only the first case of each was seen failing.
- Two cases could not be in a RED commit, because xaml-gen fails as a whole when one page fails. They were run against the old compiler by hand. The bare collection gave `CollectionItems.xaml:29:29: cannot create 'StaticResource': type is not activatable`, and the ItemsControl page gave `PlainItemsControl.xaml:3:9: no Fluent style unit for ItemsControl`.
- `an_app_type_derived_from_items_control_needs_a_unit` passed from the start. It guards existing behaviour.

## Tests changed

Named by the plan, all in `build_modes.rs`:

- `missing_and_unusable_resources_are_reported_and_the_page_is_built`: six more rows, and the text of refused literals is compared with the loader's.
- `a_source_in_the_compile_set_matches_in_every_spelling` and `a_source_outside_the_compile_set_fails_the_build`: more rows.

**Not named by the plan**, both in `theme_units.rs`: `missing_xaml_control_unit_has_element_position` and `rust_type_errors_identify_list_and_entry` used ItemsControl as the control without a unit. They now use `AppBar`. WinUI gives an ItemsControl without a style an ItemsPresenter (`winui@14364e6c src/dxaml/xcp/core/core/elements/ItemsControl.cpp:375-391`), so the old expectation was wrong.

## Verification

All run on `9716b0a4`, the last code commit.

| Check | Result |
|---|---|
| `cargo xtask xaml-gen && cargo xtask xaml-check` | exit 0, no diff after generation |
| `cargo test -p uno-xamlc -p uno-theme-fluent --no-fail-fast` | 462 passed, 0 failed |
| `cargo test -p uno-xaml -p uno-props --no-fail-fast` | 351 passed, 0 failed |
| `cargo test -p catalog --features compiled` | 84 passed, 0 failed |
| `cargo test -p uno-theme-fluent --features compiled` | 185 passed, 0 failed |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask core-purity`, `cargo xtask stub-gate` | exit 0 |
| Scope check of the plan (goldens, policies, budgets, baseline, Cargo files, files of 09-28) | prints nothing |

Not run: the full workspace suite, image-diff and size-report. The orchestrator runs them after both plans are merged.

`actuals.tokens` is the whole diff divided by four, as in 09-21. Most of it is regenerated code. Without generated files it is about 19,200.

## Commits

| Commit | What |
|---|---|
| `440fe671` | test: collection items must match the loader or stop the build |
| `b30a6609` | feat: add collection items as the loader does, or stop the build |
| `b2c5e42e` | test: a value that a property refuses must not panic the page |
| `4ae06c68` | fix: record a refused literal or text Converter instead of a panic |
| `8cdfe761` | test: computed and dotted dictionary Sources, controls without a unit |
| `9716b0a4` | feat: accept ItemsControl, computed and dotted dictionary Sources |

## Deviations from Plan

1. **`..` above the root of an absolute URI.** Threat T-9-70 says that such a path never matches a file. At run time `ms-appx:///../Themes/Known.xaml` does name `Themes/Known.xaml`, so the build now accepts it. The key only selects a file of the compile set and opens nothing. Relative paths that leave the package are still refused.
2. **Refused literals are stored as converted values.** The plan named `assign` with the text. `store` is used instead, so the text is converted once, at build time.
3. **A refused value element is recorded, not a build error.** `<x:Double>-7</x:Double>` for a Width is treated like the literal `-7`.
4. **Some items are only checked at run time.** This applies when the property belongs to a type of the compile set, or when the parent or child has no base that the compiler can create. A failure is recorded. This changed generated code in the markup and ported_resources fixtures.
5. **Two files that the plan does not list.** `emit/value.rs` was split so that the check gets the live value. The `FailingItems.xaml` fixture needs an opted-out dictionary in scope, so that a theme job accepts an unknown key.
6. **Two tests changed that the plan does not name.** See "Tests changed".

## Open

- **A refused value can still panic the page in a few cases**, because `helpers::set` panics on a refusal. The compiler does not check a value when the property belongs to a type of the compile set, when it cannot create the element or its nearest static base (`Width="-5"` on an app type derived from the abstract `Control`), or in a theme unit. Items in the first two cases are recorded, but values are not. Plan 09-28 owns `set` and changes it to record an error without a position. Until it is merged, the truth "does not panic the page" holds only for values that the compiler can check.
- When a `<StaticResource/>` item fails inside a template, the loader skips the rest of that member. The compiled page keeps the other items. This was read in the code and not run.
- New in `deferred-items.md`: tooltips that are set as a property register no owner (with WR-01 and WR-02), resource elements that are lost or refused as items, `NavigationViewItem.MenuItems`, and the template difference above. The 09-21 entry about `<StaticResource/>` in a collection is removed.

XAML-05 is left out of `requirements-completed`, because 09-28 also carries it.

## Known Stubs

None.

## Self-Check: PASSED

The three created fixtures exist, and the six commits are ancestors of HEAD.

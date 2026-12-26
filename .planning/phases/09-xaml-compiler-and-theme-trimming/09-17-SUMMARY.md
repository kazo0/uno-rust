---
phase: 09-xaml-compiler-and-theme-trimming
plan: "17"
subsystem: xaml-compiler
tags: [xamlc, theme-trimming, popups, system-resources, x-bind, ci]
requires:
  - phase: "09-06"
    provides: By-use theme selection from page types, keys and the Rust type list
  - phase: "09-12"
    provides: The x:Bind parser and code-behind jobs
provides:
  - theme/created.rs, the table of controls that uno-element creates in Rust, applied to page seeds and theme graph edges
  - created_controls.rs, which fails when uno-element creates a control that the table does not list
  - compiled_popups.rs, a pixel and element-tree comparison with the loader for 11 open catalog popups, in CI
  - framework_theming::is_system_key
  - The parity compile job (theme selection and code-behind both on) and tests/parity.rs
affects: ["09-20", "09-21", "09-22", "09-23"]
actuals:
  tokens: 32068
  tasks: 3
  commits: 4
  plan_head_before: 3a2af5d7c0310bb245a400a6124303e3037537fe
  plan_head_after: 17c85869d2ab7aca5252d2de4f2b3af4ba629d83
tech-stack:
  added: []
  patterns:
    - A declared table compared with a source scan in both directions, with counts per file
    - Loader and compiled builds run on separate threads, because their registries are thread-local
key-files:
  created:
    - crates/uno-xamlc/src/theme/created.rs
    - crates/uno-xamlc/tests/created_controls.rs
    - crates/uno-xamlc/tests/parity.rs
    - crates/uno-xamlc/tests/fixtures/parity/SystemKeys.xaml
    - crates/uno-xamlc/tests/fixtures/parity/CallPage.xaml
    - crates/uno-xamlc/tests/fixtures/parity/CallPage.xaml.rs
    - crates/uno-xamlc/tests/generated/parity/
    - apps/catalog/tests/compiled_popups.rs
  modified:
    - crates/uno-xamlc/src/theme/graph.rs
    - crates/uno-xamlc/src/theme/reachable.rs
    - crates/uno-xamlc/src/bind/mod.rs
    - crates/uno-styling/src/framework_theming.rs
    - crates/uno-xamlc/tests/theme_units.rs
    - apps/catalog/tests/compiled_reachability.rs
    - apps/catalog/xamlc-rust-types.json
    - apps/catalog/src/generated/theme.rs
    - baseline/theme-size-09.json
    - tools/xtask/src/xaml_gen.rs
    - .github/workflows/ci.yml
key-decisions:
  - A control is linked by what makes uno-element create it, which is either a type or a property that is set.
  - A bool property set to a literal False creates nothing; any other value, including a binding, counts.
  - Fluent definitions are looked up before system keys, so a key that both supply still links its unit.
  - Only the Converter option of an x:Bind can name a resource, so only that option is followed.
  - A self-named alias is resolved against the enclosing scope without the dictionary that holds it.
requirements-completed: [XAML-05, BIND-03]
coverage:
  - id: D1
    description: The flyout and ten other catalog popups match the loader build within the frozen image policy, with the popup proven open and drawn
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "apps/catalog/tests/compiled_popups.rs#tracer_flyout_matches_the_loader, #every_catalog_popup_matches_the_loader"
        status: pass
    human_judgment: false
  - id: D2
    description: A control that uno-element creates but the table does not list fails a test that names the file and the type
    requirement: XAML-05
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/created_controls.rs#every_control_that_uno_element_creates_is_declared, #removing_any_row_is_noticed, #every_form_of_creation_is_seen, #a_second_site_in_a_listed_file_is_noticed"
        status: pass
    human_judgment: false
  - id: D3
    description: A page with only a Slider, or with a tooltip property, links the ToolTip unit
    requirement: XAML-05
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/theme_units.rs#controls_created_by_the_framework_link_their_units, #properties_that_create_controls_link_their_units"
        status: pass
    human_judgment: false
  - id: D4
    description: System keys compile with theme selection on and give the loader's values; unknown keys still fail with a position
    requirement: XAML-05
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#system_keys_and_a_self_named_alias_match_the_loader"
        status: pass
      - kind: unit
        ref: "crates/uno-xamlc/tests/theme_units.rs#system_keys_compile_and_unknown_keys_do_not"
        status: pass
    human_judgment: false
  - id: D5
    description: x:Bind calls compile with theme selection on, and a missing Converter still fails the build
    requirement: BIND-03
    verification:
      - kind: integration
        ref: "crates/uno-xamlc/tests/parity.rs#x_bind_calls_compile_with_theme_selection_on"
        status: pass
      - kind: unit
        ref: "crates/uno-xamlc/tests/theme_units.rs#a_converter_in_x_bind_must_name_a_known_resource"
        status: pass
    human_judgment: false
  - id: D6
    description: A self-named alias links the unit that defines its key
    requirement: XAML-05
    verification:
      - kind: unit
        ref: "crates/uno-xamlc/tests/theme_units.rs#an_alias_of_its_own_name_links_the_outer_definition, #an_alias_of_its_own_name_in_an_app_or_a_dictionary_file_links_the_unit"
        status: pass
    human_judgment: false
  - id: D7
    description: The by-use catalog is still smaller than the whole-theme catalog
    requirement: XAML-05
    verification:
      - kind: other
        ref: "cargo xtask size-report; crates/uno-xamlc/tests/size_report.rs"
        status: pass
    human_judgment: false
duration: 31 min
completed: 2026-12-25
status: complete
---

# Phase 09 Plan 17: Theme units for framework-created controls Summary

**Theme trimming now links the styles of every control that uno-element creates in Rust, so the compiled catalog's popups match the loader. System keys, x:Bind calls and self-named aliases also compile with theme selection on.**

## Performance

- **Duration:** 31 min
- **Started:** 2026-12-25T20:45:12Z
- **Completed:** 2026-12-25T21:16Z
- **Tasks:** 3 of 3

## Accomplishments

- "Show flyout" in the compiled catalog draws the same pixels as the loader build. Before, it drew nothing.
- `created.rs` has 21 rows that say which type or property makes uno-element create which control. The rows apply to page types, to theme templates and to the Rust type list.
- The guard test scans the uno-element source and compares it with the table in both directions, with a count per file.
- CI runs `compiled_popups` and `compiled_reachability` with `--features compiled` in the same step as `compiled_theme_flip`.
- The `parity` job is the first checked-in job with theme selection and code-behind both on. Plans 09-20 to 09-22 can add fixtures to it.

## Sizes

| Catalog build | Before | After | Change |
|---|---|---|---|
| By use | 10,704,384 bytes, 58 units | 10,733,568 bytes, 59 units | +29,184 |
| Whole theme | 11,198,976 bytes, 112 units | 11,220,992 bytes, 112 units | +22,016 |

By use is 487,424 bytes smaller than whole theme. The added unit is `PriorityDefault/FlyoutPresenter_themeresources.xaml`. The whole-theme build has the same units as before, so its growth must come from other code changes since the last record (2026-12-20); this was not broken down.

The record was measured with the Task 2 code. Task 3 changed no catalog output (`xaml-check` reports no drift), so it was not measured again.

## Task Commits

1. **Task 1: tracer, the flyout presenter** - `b93d9c78` (feat)
2. **Task 2: failing tests** - `51fce10a` (test)
3. **Task 2: the full table, popup parity and CI** - `edb24c1f` (feat)
4. **Task 3: keys** - `17c85869` (feat)

## How each test failed first

| Test | Failure before the change |
|---|---|
| `tracer_flyout_matches_the_loader` | `Flyout: 7917/737280 pixels differ`; the compiled tree was only `FlyoutPresenter (no template)` |
| `every_control_that_uno_element_creates_is_declared` | 31 undeclared pairs of file and type |
| `controls_created_by_the_framework_link_their_units` | `<Slider/>` did not link `ToolTip_themeresources.xaml` |
| `properties_that_create_controls_link_their_units` | `ToolTipService.ToolTip="Tip"` did not link it either |
| `system_keys_compile_and_unknown_keys_do_not` | `no local resource or Fluent unit defines 'SystemAccentColor'` |
| `parity` job, CallPage.xaml | `CallPage.xaml:5:41: markup extension: unexpected ')'` |
| `an_alias_of_its_own_name_links_the_outer_definition` | The Slider unit was not linked, so WR-04 is a real defect |
| `an_alias_of_its_own_name_in_an_app_or_a_dictionary_file_links_the_unit` | The Slider unit was not linked |

`every_catalog_popup_matches_the_loader` did not fail apart from the flyout. The other popups already matched, so their units were being linked by some other route, such as another page or the base set. `a_converter_in_x_bind_must_name_a_known_resource` is a guard and passed before the change as well.

## Verification

| Check | Result |
|---|---|
| `cargo test -p uno-xamlc -p uno-styling` | exit 0 |
| `cargo test -p uno-theme-fluent --features compiled` | exit 0 |
| `cargo test -p xtask` | exit 0 |
| `cargo test -p catalog` | exit 0, 65 tests |
| `cargo test -p catalog --features compiled` | exit 0, 72 tests, including popups, reachability and theme flip |
| `cargo xtask xaml-check`, `stub-gate`, `core-purity` | exit 0 each |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0 |
| `cargo xtask size` | exit 0; 6,789,120 of 7,119,974 bytes |
| `grep -c 'theme: Some' tools/xtask/src/xaml_gen.rs` | 5 |
| Diff of Cargo.lock, goldens, image policies and size budget since the base commit | empty |

The CI step was edited but has not run, because nothing was pushed.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] The guard follows three more helpers**
- **Found during:** Task 2
- **Issue:** The plan names three helpers that create controls for their callers. `flyout::create_presenter`, `menu_flyout::create_presenter` and `ListViewBase::prepare_group_header` do so as well.
- **Fix:** The guard counts calls to these too, and the table lists them.
- **Commit:** 51fce10a, edb24c1f

**2. [Rule 2 - Missing critical] Setters and storyboards can also set the properties that create controls**
- **Found during:** Task 2
- **Issue:** A tooltip or text selection can be turned on through `Setter.Property`, `Setter.Target` or `Storyboard.TargetProperty`, not only by an attribute.
- **Fix:** `created_by_properties` reads all of these forms.
- **Commit:** edb24c1f

### Other differences

- `compiled_popups` also covers the InfoBar close button tooltip, which the plan does not list.
- `Priority01/Common_themeresources.xaml` is linked into every app and contains two `TextCommandBarFlyout` resources. The FlyoutPresenter unit is therefore now in every app's base set, and the three by-use fixtures each gained that one unit.
- For the same reason, a compiled page cannot show the effect of `IsTextSelectionEnabled`. That case is tested in `created.rs` instead.
- `bind/mod.rs` is not in the plan's file list. The x:Bind error text moved into a function there so that reachability reports the same error.

## Known Limits

A self-named alias inside a merged or theme dictionary has no value at run time. This was run in the loader for both cases and in the compiled build for the theme dictionary case. The lookup goes through the parent dictionary, reaches the same entry again and stops at null. The compiler links the unit in these cases, but the runtime needs its own fix. The parity fixture therefore covers only an alias directly in a page's resources. Recorded in `deferred-items.md`.

DatePicker, TimePicker and CalendarDatePicker have no popup rows, because uno-element does not implement those controls yet. `picker_popups_need_rows_once_the_pickers_are_ported` fails when they are ported.

## Next Phase Readiness

- Add new parity fixtures to `crates/uno-xamlc/tests/fixtures/parity`. The `both` function in `tests/parity.rs` compares the loader and compiled results.
- Plan 09-23 measures the size record again.
- STATE.md and ROADMAP.md are not updated here; the orchestrator owns them.

## Self-Check: PASSED

All created files exist and all four commits are ancestors of HEAD.

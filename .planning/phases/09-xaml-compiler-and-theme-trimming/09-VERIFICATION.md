---
phase: 09-xaml-compiler-and-theme-trimming
verified: 2026-12-26T15:53:00Z
status: gaps_found
score: 4/5 must-haves verified (4/4 success criteria; the carried XAML-05 / D-13 truth still fails)
covered_files: [".github/workflows/ci.yml",".planning/phases/09-xaml-compiler-and-theme-trimming/09-01-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-01-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-02-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-02-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-03-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-03-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-04-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-04-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-05-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-05-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-06-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-06-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-07-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-07-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-08-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-08-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-09-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-09-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-10-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-10-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-11-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-11-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-12-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-12-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-13-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-13-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-14-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-14-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-15-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-15-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-16-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-16-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-17-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-17-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-18-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-18-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-19-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-19-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-20-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-20-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-21-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-21-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-22-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-22-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-23-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-23-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-24-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-24-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-25-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-25-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-26-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-26-SUMMARY.md","apps/catalog/pages/Buttons.xaml","apps/catalog/pages/CommandsLayout.xaml","apps/catalog/pages/Dropdowns.xaml","apps/catalog/pages/FlyoutsDialogs.xaml","apps/catalog/pages/Lists.xaml","apps/catalog/pages/NavigationView.xaml","apps/catalog/pages/RangeProgress.xaml","apps/catalog/pages/Settings.xaml","apps/catalog/pages/Settings.xaml.rs","apps/catalog/pages/TabView.xaml","apps/catalog/pages/TextInput.xaml","apps/catalog/pages/Toggles.xaml","apps/catalog/src/browser.rs","apps/catalog/src/capture.rs","apps/catalog/src/generated/buttons.rs","apps/catalog/src/generated/commands_layout.rs","apps/catalog/src/generated/dropdowns.rs","apps/catalog/src/generated/flyouts_dialogs.rs","apps/catalog/src/generated/helpers.rs","apps/catalog/src/generated/lists.rs","apps/catalog/src/generated/mod.rs","apps/catalog/src/generated/navigation_view.rs","apps/catalog/src/generated/range_progress.rs","apps/catalog/src/generated/settings.rs","apps/catalog/src/generated/tab_view.rs","apps/catalog/src/generated/text_input.rs","apps/catalog/src/generated/theme.rs","apps/catalog/src/generated/toggles.rs","apps/catalog/src/generated/xamlc-coverage.json","apps/catalog/src/main.rs","apps/catalog/src/pages.rs","apps/catalog/src/settings.rs","apps/catalog/src/shell.rs","apps/catalog/tests/catalog_pages.rs","apps/catalog/tests/compiled_popups.rs","apps/catalog/tests/compiled_reachability.rs","apps/catalog/tests/compiled_theme_flip.rs","apps/catalog/tests/goldens_catalog.rs","apps/catalog/xamlc-rust-types.json","baseline/theme-size-09.json","crates/uno-anim/src/time_manager.rs","crates/uno-anim/src/timeline.rs","crates/uno-anim/tests/storyboard.rs","crates/uno-binding/src/binding.rs","crates/uno-binding/src/binding_expression.rs","crates/uno-binding/tests/binding_expression.rs","crates/uno-capi/src/host_contract.rs","crates/uno-capi/tests/host_contract.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/flyout.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/layout_manager.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/navigation/navigation_view.rs","crates/uno-element/src/page.rs","crates/uno-element/src/popup_root.rs","crates/uno-element/src/simple_transitions.rs","crates/uno-element/tests/binding.rs","crates/uno-element/tests/icons.rs","crates/uno-element/tests/lifetime.rs","crates/uno-element/tests/loaded_order.rs","crates/uno-element/tests/loading_event.rs","crates/uno-element/tests/navigation_view.rs","crates/uno-element/tests/storyboard_frame.rs","crates/uno-element/tests/xaml_root.rs","crates/uno-host-headless/tests/loaded_after_layout.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-win32/tests/element_host.rs","crates/uno-props/src/events.rs","crates/uno-styling/src/framework_theming.rs","crates/uno-styling/src/resource_dictionary.rs","crates/uno-theme-fluent/src/lib.rs","crates/uno-theme-fluent/tests/compiled_theme.rs","crates/uno-theme-fluent/tests/generic_system_resources.rs","crates/uno-theme-fluent/tests/range_fluent.rs","crates/uno-theme-fluent/tests/template_contract.rs","crates/uno-xaml/src/deferred.rs","crates/uno-xaml/src/front_end.rs","crates/uno-xaml/src/lib.rs","crates/uno-xaml/src/loader.rs","crates/uno-xaml/src/object_writer.rs","crates/uno-xaml/src/type_registry.rs","crates/uno-xaml/src/xuid.rs","crates/uno-xaml/tests/loader.rs","crates/uno-xaml/tests/loader_events.rs","crates/uno-xamlc/src/bind/bindable.rs","crates/uno-xamlc/src/bind/mod.rs","crates/uno-xamlc/src/bind/parser.rs","crates/uno-xamlc/src/bind/phase.rs","crates/uno-xamlc/src/bind/validate.rs","crates/uno-xamlc/src/code_behind.rs","crates/uno-xamlc/src/coverage.rs","crates/uno-xamlc/src/emit/deferred.rs","crates/uno-xamlc/src/emit/events.rs","crates/uno-xamlc/src/emit/helpers.rs.in","crates/uno-xamlc/src/emit/ident.rs","crates/uno-xamlc/src/emit/markup.rs","crates/uno-xamlc/src/emit/mod.rs","crates/uno-xamlc/src/emit/object.rs","crates/uno-xamlc/src/emit/page.rs","crates/uno-xamlc/src/emit/resources.rs","crates/uno-xamlc/src/emit/templates.rs","crates/uno-xamlc/src/emit/uid.rs.in","crates/uno-xamlc/src/emit/value.rs","crates/uno-xamlc/src/front_end.rs","crates/uno-xamlc/src/lib.rs","crates/uno-xamlc/src/main.rs","crates/uno-xamlc/src/theme/created.rs","crates/uno-xamlc/src/theme/graph.rs","crates/uno-xamlc/src/theme/mod.rs","crates/uno-xamlc/src/theme/reachable.rs","crates/uno-xamlc/src/types.rs","crates/uno-xamlc/tests/build_modes.rs","crates/uno-xamlc/tests/catalog_regressions.rs","crates/uno-xamlc/tests/created_controls.rs","crates/uno-xamlc/tests/diagnostics.rs","crates/uno-xamlc/tests/emit_pages.rs","crates/uno-xamlc/tests/events.rs","crates/uno-xamlc/tests/fixtures/build_modes/ComputedSource.xaml","crates/uno-xamlc/tests/fixtures/build_modes/DictionaryOptOut.xaml","crates/uno-xamlc/tests/fixtures/build_modes/Failing.xaml","crates/uno-xamlc/tests/fixtures/build_modes/MissingKeys.xaml","crates/uno-xamlc/tests/fixtures/build_modes/Palette.xaml","crates/uno-xamlc/tests/fixtures/build_modes/xamlc-types.json","crates/uno-xamlc/tests/fixtures/parity/BindingElement.xaml","crates/uno-xamlc/tests/fixtures/parity/CallPage.xaml","crates/uno-xamlc/tests/fixtures/parity/CallPage.xaml.rs","crates/uno-xamlc/tests/fixtures/parity/MsResource.xaml","crates/uno-xamlc/tests/fixtures/parity/StringResources.xaml","crates/uno-xamlc/tests/fixtures/parity/SystemKeys.xaml","crates/uno-xamlc/tests/fixtures/xbind/ActionControl.xaml","crates/uno-xamlc/tests/fixtures/xbind/ConverterPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/ConverterPage.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/LoadingChild.xaml","crates/uno-xamlc/tests/fixtures/xbind/LoadingChild.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/LoadingPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/LoadingPage.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/bad/Reserved.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind_templates/ConverterTemplate.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/TextBox_XBind_TwoWay_Null_ViewModel.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/TextBox_XBind_TwoWay_Null_ViewModel.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind_templates/When_TwoWay_Text_Binding.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/When_TwoWay_Text_Binding.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind_templates/xamlc-types.json","crates/uno-xamlc/tests/ir_equivalence.rs","crates/uno-xamlc/tests/markup.rs","crates/uno-xamlc/tests/parity.rs","crates/uno-xamlc/tests/ported_events.rs","crates/uno-xamlc/tests/ported_pages.rs","crates/uno-xamlc/tests/ported_resources.rs","crates/uno-xamlc/tests/ported_uris.rs","crates/uno-xamlc/tests/ported_xbind.rs","crates/uno-xamlc/tests/size_report.rs","crates/uno-xamlc/tests/templates.rs","crates/uno-xamlc/tests/theme_units.rs","crates/uno-xamlc/tests/xbind.rs","crates/uno-xamlc/tests/xbind_parser.rs","crates/uno-xamlc/tests/xbind_templates.rs","image-diff-policy.toml","tools/xtask/src/image_diff.rs","tools/xtask/src/size_report.rs","tools/xtask/src/xaml_gen.rs","tracking/deviations/07-23-image-surface-release.md","tracking/deviations/08-57-catalog-oracle-alignment.md","tracking/deviations/09-11-compiler-constructs.md","tracking/deviations/09-12-xbind-modes.md","tracking/deviations/09-18-loaded-before-first-layout.md","tracking/deviations/09-26-binding-lost-focus.md"]
covered_digest: "v4:sha256:37bed99a8ba5d0a35e4aedb2fc460d6b5c0e3c0e73a0fe5305f531fdd049a181"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 1/4 success criteria verified
  previous_verified: 2026-12-25T18:35:00Z
  previous_source: a0c8a0db
  previous_gaps:
    - truth: "SC1: the compiled catalog is image-identical to the loader catalog on every page and state, and the theme links by use"
      was: failed
      now: closed
    - truth: "SC2: Style and ControlTemplate behave identically in compiled output"
      was: failed
      now: closed
    - truth: "XAML-05 (09-10, 09-11, D-13): every construct the loader honours is compiled to the same behaviour or rejected with a position"
      was: failed
      now: "still failed: its four listed defects are fixed, other constructs break the same rule"
    - truth: "SC3: x:Bind function binding works"
      was: partial
      now: closed
  previous_human_items:
    - item: "Event wiring in SC1"
      now: "settled by D-21; the catalog Settings page uses Checked=\"OnChoiceChecked\""
    - item: "OneTime x:Bind timing"
      now: "settled by D-22; bindings initialise on Loading"
  gaps_closed:
    - "Open flyout differs from the loader (CR-01), and SC2's missing FlyoutPresenter style"
    - "<Binding/> property element (CR-02)"
    - "String resource on a typed property (CR-03)"
    - "ms-resource: attribute values (WR-01)"
    - "{ThemeResource SystemAccentColor} refused at build time (WR-02)"
    - "x:Bind call with a trailing quoted literal under theme selection (WR-03, SC3)"
  gaps_remaining:
    - "XAML-05 / D-13: four constructs still compile to a different result, panic, or are refused although the loader accepts them"
  regressions: []
gaps:
  - truth: "XAML-05 (09-10, 09-11, D-13): every construct the loader honours is compiled to the same behaviour or rejected with a position"
    status: failed
    reason: "Four reproduced cases. (a) A <StaticResource/> element inside a collection is not added: the build succeeds and the element is missing on screen. (b) <NavigationViewItem.MenuItems> with children compiles and then panics when the page is created; the loader refuses it with a position. (c) <ItemsControl/> is refused by every theme job, which includes the CLI and the catalog, although the loader draws it without a style unit. (d) <CheckBox IsChecked=\"True\" Checked=\"H\"/> runs H during the load in the loader and never in a compiled page. Executors recorded (a) and (d) in deferred-items.md, but no deviation file and no owner decision accepts them. No record of (b) or (c) was found."
    artifacts:
      - path: "crates/uno-xamlc/src/emit/object.rs:487-512"
        issue: "(a) The TYPE_STATICRESOURCE branch of the member loop runs before the collection check and assigns the resource to the collection property itself"
      - path: "crates/uno-xamlc/src/emit/helpers.rs.in:60-65"
        issue: "(b) collection() ends in unreachable!(\"compiled collection property\") when the property has no collection, and the compiler does not check for that"
      - path: "crates/uno-xamlc/src/theme/reachable.rs:102-120"
        issue: "(c) The list of controls that need no style unit lacks ItemsControl, which gets its ItemsPresenter from items_control.rs add_default_presenter"
      - path: "crates/uno-xamlc/src/emit/page.rs"
        issue: "(d) connect() adds the event handlers after initialize_component has set every property"
    missing:
      - "(a) Append a resolved StaticResource or ThemeResource element when the member is a collection"
      - "(b) A positioned build error for a collection property that has no collection, or a port of NavigationViewItem.MenuItems"
      - "(c) Accept ItemsControl without a unit"
      - "(d) Connect events before the properties of the element are set, or an owner-accepted deviation"
      - "One compiled-versus-loader fixture for each case, in the theme-enabled parity job"
human_verification:
  - test: "Decide what to do about the x:Bind edit that is lost when its page leaves the tree while the TextBox has focus"
    expected: "A scheduled fix, or an accepted deviation"
    why_human: "WinUI writes the edit. {Binding} does so since 09-26, x:Bind does not. The difference is item 3 of tracking/deviations/09-26-binding-lost-focus.md and is listed in deferred-items.md, which says the owner has to schedule it."
---

# Phase 9: XAML Compiler and Theme Trimming Verification Report

**Phase Goal:** The same markup compiles to Rust as a second backend over the loader's IR, the compiled catalog is image-identical to the loader catalog, and the theme links by use.
**Verified:** 2026-12-26
**Status:** gaps_found
**Re-verification:** Yes, after gap closure (plans 09-17 to 09-26). The previous result, 1/4 at `a0c8a0db`, is summarised in the frontmatter.
**Source checked:** branch `chore/verify-phase-9` at `5ce38f2a`

**Verdict.** All four success criteria now hold on this PC, and all six defects behind the previous gaps are fixed. One of the previous four gaps stays open, because its rule covers every construct and not only the four that were listed. I ran 37 small pages through both backends and found four constructs that still break the rule. The clearest is a `<StaticResource/>` element in a panel's children: the build succeeds and the element is missing on screen. No catalog page uses any of the four.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
| --- | --- | --- | --- |
| 1 | **SC1.** The compiled catalog has `x:Name` fields, `InitializeComponent` and event wiring; images match the loader on every page and state | VERIFIED | 65 of 65 fresh image pairs are byte-identical. 11 open popups match in pixels (within the frozen policy), element tree and bounds. All 11 pages compile, none through the loader. `generated/settings.rs` adds six `Checked` handlers that call `on_choice_checked`, and `settings::wire` adds none. |
| 2 | **SC2.** Style, template, VSM, ThemeResource and part names behave identically; the contract suite passes on both backends; a theme flip updates compiled templates | VERIFIED, with a warning | `contracts_loader_backend`, `contracts_compiled_backend`, `live_template_theme_flips_match_loader_pixels` and `compiled_pages_follow_loader_through_live_theme_changes` pass. `FlyoutPresenter` is linked. See the first warning below for two template parts that only the compiled build has. |
| 3 | **SC3.** `x:Bind` modes, function binding, event binding, `x:Phase`; a bad path fails with file, line and column | VERIFIED | `Join(Title, 'x')` compiles with theme selection on, also as OneWay. `Titel` fails with `CallPage.xaml:2:28: x:Bind unknown member near 'Titel}'`. The tests for each mode, events, phases and `Loading` timing pass. |
| 4 | **SC4.** One IR from one front end, compared by a test; the by-use theme is smaller than the whole theme | VERIFIED | `catalog_pages_ir_is_identical` passes. `size-report --check` rebuilt both binaries: by use 10,624,512 bytes and 59 units, whole theme 11,099,136 bytes and 112 units. The difference is 474,624 bytes (4.3 %). |
| 5 | **XAML-05 / D-13 (carried gap).** Every construct the loader honours is compiled to the same behaviour or rejected with a position | FAILED | The four defects from the last pass are fixed. Four others are reproduced below. |

**Score:** 4/5 truths verified (0 present but behaviour-unverified). The previous score counted only the four success criteria.

### Previous Gaps

| Previous gap | Now | Evidence in the code |
| --- | --- | --- |
| SC1, open flyout | Closed | `theme/created.rs` lists what `uno-element` creates in Rust. `reachable.rs` and `graph.rs` both apply it. `created_controls.rs` compares it with the source in both directions. `BY_USE_UNITS` contains `FlyoutPresenter` and `ToolTip`. |
| SC2, same cause | Closed | As above |
| XAML-05, `<Binding/>` element | Fixed | `emit/object.rs` calls `set_binding`, except on `Setter.Value`. Covered by the parity test and by a page of my own. |
| XAML-05, string resource | Fixed | Parity test, and upstream's `when_implicit_conversion` is ported |
| XAML-05, `ms-resource:` | Fixed | Generated code calls the loader's own function |
| XAML-05, system resource keys | Fixed | `is_system_key` in `reachable.rs`; unknown keys still fail with a position |
| XAML-05 as a rule | **Open** | See the next section |
| SC3, function call with a literal | Closed | `visit_keys` uses the x:Bind parser, and the `parity` job has theme selection on |

The two earlier human items are settled in code: D-21 (event attribute on Settings) and D-22 (`Loading` handler in `emit/page.rs`).

### Reproduced Failures

I used a scratch crate outside the repository and output from `uno-xamlc.exe`, built from this code. Both backends rendered each page in the headless host. I compared pixels, element trees, handler counts and recorded errors.

| Case | Input | Loader | Compiled |
| --- | --- | --- | --- |
| a | `<StackPanel><TextBlock/><StaticResource ResourceKey="Shared"/><TextBlock/></StackPanel>` | Three children | Builds. The middle child is missing. 539 pixels differ. Run-time record: `Children: ReadOnly` |
| a | Two `<StaticResource/>` gradient stops in a `LinearGradientBrush` | Gradient drawn | Builds. All 5,000 pixels of the element differ. Records: `GradientStops: TypeMismatch` |
| b | `<NavigationViewItem.MenuItems><NavigationViewItem/></NavigationViewItem.MenuItems>` | Refused at `2:285`: `the property has no collection to add to` | Builds, then panics: `compiled collection property` |
| c | `<ItemsControl/>` | Draws its items | Build error: `no Fluent style unit for ItemsControl` |
| d | `<CheckBox IsChecked="True" Checked="OnIt"/>` | Handler runs once | Handler runs 0 times |

- **Case a** has no build error and no crash. The app only learns of it by reading the deferred errors.
- **Case b** is valid in WinUI, but `uno-element` does not implement the property yet. D-13 asks for a build error here.
- **Case c** is refused with a position, so it meets the wording of the rule. I count it because the loader accepts the page, as the previous pass did for `SystemAccentColor`. `ListView` and `GridView` are already on the list of controls that need no unit. I tried all 68 control types that `uno-element` registers. `AppBar`, `MenuFlyoutItemBase` and `NavigationViewItemBase` are also refused only by the compiler, but the loader draws nothing for them.
- **Case d:** the loader follows WinUI, which connects events before it sets properties (citation in `09-19-SUMMARY.md`).

Three more of the 37 pages give a value of the wrong type. The loader refuses such a page and the compiled build records the error at run time. The 09-11 matrix documents that difference, so I do not count it.

If the owner accepts case d, record it like this. It covers only that case:

```yaml
overrides:
  - must_have: "Compiled pages connect events before they set properties"
    reason: "{why the difference is acceptable}"
    accepted_by: "{name}"
    accepted_at: "{ISO timestamp}"
```

### Advisory (New Scope, Unevidenced)

None. Each finding above has a reproducible input and output and falls under the carried gap.

### Warnings

- **Two template parts differ between the backends.** In a left-pane `NavigationView`, each item has `ExpandCollapseChevron` and `InfoBadgePresenter` in the compiled build and neither in the loader build. Linking the whole theme does not change that. No pixel differs. The template names a type that is not ported (`AnimatedChevronUpDownSmallVisualSource`), so the two backends probably skip different amounts of it; I did not trace that further. I do not count it against SC2, because the checks SC2 names pass and the compiled build is closer to the template.
- **The full suite never runs the compiled catalog.** The 5,019-test log has no compiled popup, theme-change or Settings test, because they need `--features compiled`. A separate CI step runs them, and I ran them here.

### Required Artifacts and Key Links

`verify.artifacts` passes 29 of 29 and `verify.key-links` passes 16 of 16 for plans 09-17 to 09-26. I checked these links by reading the code or running the CLI:

| From | To | Status |
| --- | --- | --- |
| `theme/created.rs` | `reachable.rs` and `graph.rs` | WIRED |
| `Settings.xaml` `Checked` | `Settings.xaml.rs` (compiled) and `settings::connect_event` (loader) | WIRED |
| `<Binding/>` element | `BindingOperations::set_binding` | WIRED |
| Generated page | `FrameworkElement::LOADING`, then `update_bindings` | WIRED |
| Dictionary `Source` outside the compile set | Build error (D-20) | WIRED; the CLI reports `2:39` and names the opt-out |
| `<StaticResource/>` in a collection | `add_item` | NOT WIRED (case a) |

### Data-Flow Trace (Level 4)

| Artifact | Data | Status |
| --- | --- | --- |
| Compiled pages | Object graph built by generated code | FLOWING, except case a |
| By-use theme | Selected unit builders | FLOWING |
| x:Bind, all modes | Code-behind fields, evaluated on `Loading` | FLOWING |

### Checks Run for This Report

All ran on this PC on 2026-12-26 and exited 0.

| Check | Result |
| --- | --- |
| `goldens_catalog`, loader build | 14 passed |
| `goldens_catalog`, `compiled_popups`, `compiled_reachability`, `compiled_theme_flip`, `--features compiled` | 25 passed |
| `image-diff --compare-dirs`, compiled against loader | 65 PASS, 0 differing pixels; all 130 files newer than the start of the run; `cmp` confirms 65 identical pairs |
| `cargo test -p uno-theme-fluent --features compiled` | 185 passed |
| `cargo test -p uno-xamlc` | 270 passed |
| `xaml-check`, `stub-gate` | Pass |
| `port-status --check`, phases 1 to 9 closed, with the full-suite log | Pass |
| `size-report --check` | Pass; both dist builds relinked |

**Evidence I relied on:** the full-suite log from the same code tree. It has 5,019 passed, 0 failed and 1 ignored, and I found the named gap-closure tests in it. `git diff` shows no change in code, tests or baselines between `e6f2b28c`, where 09-23 ran its final checks, and HEAD.

### CI Must Confirm

[PR #11](https://github.com/kazo0/uno-rust/pull/11) is at `5ce38f2a`. State at 15:53 UTC:

| Job | State |
| --- | --- |
| `image-diff` (Windows, Ubuntu), `capi` (both), `miri`, `production`, `s02`, `plan-gate` | Passed |
| `size` (Windows, Ubuntu), which includes the full suite | Pending |
| `wasm-browser`, the job that checks the browser references | Pending |

Plans 09-23, 09-24 and 09-25 change what the browser build does, so `wasm-browser` must pass before this phase closes.

### Probe Execution

SKIPPED. The phase declares no `probe-*.sh` scripts.

### Requirements Coverage

| Requirement | Status | Evidence |
| --- | --- | --- |
| XAML-05 | BLOCKED | Truth 5 |
| XAML-06 | SATISFIED | One front end; the IR comparison passes |
| BIND-03 | SATISFIED | SC3. One owner decision is open (below) |
| BIND-01, `UpdateSourceTrigger` part | SATISFIED | `when_two_way_text_binding`, `typed_text_reaches_the_source_once_after_the_focus_is_lost` and `an_edit_is_written_when_its_subtree_leaves_the_tree` pass |

No requirement is orphaned. `REQUIREMENTS.md` still lists XAML-05, XAML-06 and BIND-03 as Pending. XAML-06 can be marked complete.

### Decision Coverage

The check reports 18 of 18 trackable `09-CONTEXT.md` decisions as honoured. It is a text check. D-13 is still broken by cases a and b.

### Test Quality Audit

- The only ignored test in the log is a documentation example in `control_template.rs`.
- `compiled_popups` checks that the loader drew something in each popup, so two blank images cannot pass.
- `created_controls.rs` checks its own scanner and fails when any table row is removed.
- **Blind spot:** the parity job covers only forms that were already reported. A generic page comparison found cases a, b and d in one run, and the same pages exposed case c at build time. One such test in the repository would be worth more than single fixtures.

### Anti-Patterns Found

No debt markers. The two search hits are a `\uXXXX` comment in `image_diff.rs` and a test string in `plan_gate.rs`.

| File | Issue | Severity |
| --- | --- | --- |
| `crates/uno-xamlc/src/emit/object.rs:487-512` | Case a | Blocker (carried gap) |
| `crates/uno-xamlc/src/emit/helpers.rs.in:60-65` | Case b | Blocker (carried gap) |
| `crates/uno-xamlc/src/theme/reachable.rs:102-120` | Case c | Blocker (carried gap) |
| `crates/uno-xamlc/src/emit/page.rs` | Case d | Blocker (carried gap), unless accepted |
| x:Bind inside an `x:Load` subtree; `x:DefaultBindMode` | Not supported. Both fail with a position and are in the 09-11 matrix | Info |

### Human Verification Required

**1. x:Bind edit lost when its page leaves the tree**

**Test:** Decide whether to fix this now, schedule it, or accept it.
**Expected:** A plan, or an accepted deviation.
**Why human:** It loses user input where WinUI does not. The difference is recorded, but nobody has decided on it. I did not reproduce it; the evidence is the uncommitted run described in `09-26-SUMMARY.md`.

### Gaps Summary

One gap with four cases, all in `uno-xamlc`. Cases a to c look like small, local changes. Case d changes the order of generated code, so every page with an event attribute is regenerated.

No later phase covers this. Phase 10 is about the browser host, so nothing is deferred.

---

_Verified: 2026-12-26_
_Verifier: Claude (gsd-verifier)_

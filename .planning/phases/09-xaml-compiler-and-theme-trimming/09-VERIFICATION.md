---
phase: 09-xaml-compiler-and-theme-trimming
verified: 2026-12-26T17:35:01Z
status: gaps_found
score: 4/5 must-haves verified (4/4 success criteria; the carried XAML-05 / D-13 truth has two new, undocumented cases)
covered_files: [".github/workflows/ci.yml",".planning/phases/09-xaml-compiler-and-theme-trimming/09-01-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-01-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-02-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-02-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-03-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-03-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-04-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-04-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-05-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-05-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-06-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-06-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-07-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-07-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-08-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-08-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-09-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-09-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-10-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-10-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-11-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-11-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-12-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-12-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-13-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-13-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-14-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-14-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-15-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-15-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-16-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-16-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-17-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-17-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-18-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-18-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-19-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-19-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-20-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-20-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-21-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-21-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-22-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-22-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-23-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-23-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-24-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-24-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-25-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-25-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-26-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-26-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-27-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-27-SUMMARY.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-28-PLAN.md",".planning/phases/09-xaml-compiler-and-theme-trimming/09-28-SUMMARY.md","apps/catalog/pages/Buttons.xaml","apps/catalog/pages/CommandsLayout.xaml","apps/catalog/pages/Dropdowns.xaml","apps/catalog/pages/FlyoutsDialogs.xaml","apps/catalog/pages/Lists.xaml","apps/catalog/pages/NavigationView.xaml","apps/catalog/pages/RangeProgress.xaml","apps/catalog/pages/Settings.xaml","apps/catalog/pages/Settings.xaml.rs","apps/catalog/pages/TabView.xaml","apps/catalog/pages/TextInput.xaml","apps/catalog/pages/Toggles.xaml","apps/catalog/src/browser.rs","apps/catalog/src/capture.rs","apps/catalog/src/generated/buttons.rs","apps/catalog/src/generated/commands_layout.rs","apps/catalog/src/generated/dropdowns.rs","apps/catalog/src/generated/flyouts_dialogs.rs","apps/catalog/src/generated/helpers.rs","apps/catalog/src/generated/lists.rs","apps/catalog/src/generated/mod.rs","apps/catalog/src/generated/navigation_view.rs","apps/catalog/src/generated/range_progress.rs","apps/catalog/src/generated/settings.rs","apps/catalog/src/generated/tab_view.rs","apps/catalog/src/generated/text_input.rs","apps/catalog/src/generated/theme.rs","apps/catalog/src/generated/toggles.rs","apps/catalog/src/generated/xamlc-coverage.json","apps/catalog/src/main.rs","apps/catalog/src/pages.rs","apps/catalog/src/settings.rs","apps/catalog/src/shell.rs","apps/catalog/tests/catalog_pages.rs","apps/catalog/tests/compiled_popups.rs","apps/catalog/tests/compiled_reachability.rs","apps/catalog/tests/compiled_theme_flip.rs","apps/catalog/tests/goldens_catalog.rs","apps/catalog/xamlc-rust-types.json","baseline/theme-size-09.json","crates/uno-anim/src/time_manager.rs","crates/uno-anim/src/timeline.rs","crates/uno-anim/tests/storyboard.rs","crates/uno-binding/src/binding.rs","crates/uno-binding/src/binding_expression.rs","crates/uno-binding/tests/binding_expression.rs","crates/uno-capi/src/host_contract.rs","crates/uno-capi/tests/host_contract.rs","crates/uno-element/src/composition_target.rs","crates/uno-element/src/content_root.rs","crates/uno-element/src/event_manager.rs","crates/uno-element/src/flyout.rs","crates/uno-element/src/framework_element.rs","crates/uno-element/src/layout_manager.rs","crates/uno-element/src/live_tree.rs","crates/uno-element/src/navigation/navigation_view.rs","crates/uno-element/src/page.rs","crates/uno-element/src/popup_root.rs","crates/uno-element/src/simple_transitions.rs","crates/uno-element/tests/binding.rs","crates/uno-element/tests/icons.rs","crates/uno-element/tests/lifetime.rs","crates/uno-element/tests/loaded_order.rs","crates/uno-element/tests/loading_event.rs","crates/uno-element/tests/navigation_view.rs","crates/uno-element/tests/storyboard_frame.rs","crates/uno-element/tests/xaml_root.rs","crates/uno-host-headless/tests/loaded_after_layout.rs","crates/uno-host-wasm/src/lib.rs","crates/uno-host-win32/tests/element_host.rs","crates/uno-props/src/events.rs","crates/uno-props/src/property_system.rs","crates/uno-styling/src/framework_theming.rs","crates/uno-styling/src/resource_dictionary.rs","crates/uno-theme-fluent/src/lib.rs","crates/uno-theme-fluent/tests/compiled_theme.rs","crates/uno-theme-fluent/tests/generic_system_resources.rs","crates/uno-theme-fluent/tests/range_fluent.rs","crates/uno-theme-fluent/tests/template_contract.rs","crates/uno-xaml/src/deferred.rs","crates/uno-xaml/src/front_end.rs","crates/uno-xaml/src/lib.rs","crates/uno-xaml/src/loader.rs","crates/uno-xaml/src/object_writer.rs","crates/uno-xaml/src/type_registry.rs","crates/uno-xaml/src/xuid.rs","crates/uno-xaml/tests/loader.rs","crates/uno-xaml/tests/loader_events.rs","crates/uno-xamlc/src/bind/bindable.rs","crates/uno-xamlc/src/bind/mod.rs","crates/uno-xamlc/src/bind/parser.rs","crates/uno-xamlc/src/bind/phase.rs","crates/uno-xamlc/src/bind/validate.rs","crates/uno-xamlc/src/code_behind.rs","crates/uno-xamlc/src/coverage.rs","crates/uno-xamlc/src/emit/deferred.rs","crates/uno-xamlc/src/emit/events.rs","crates/uno-xamlc/src/emit/helpers.rs.in","crates/uno-xamlc/src/emit/ident.rs","crates/uno-xamlc/src/emit/markup.rs","crates/uno-xamlc/src/emit/mod.rs","crates/uno-xamlc/src/emit/object.rs","crates/uno-xamlc/src/emit/page.rs","crates/uno-xamlc/src/emit/resources.rs","crates/uno-xamlc/src/emit/templates.rs","crates/uno-xamlc/src/emit/uid.rs.in","crates/uno-xamlc/src/emit/value.rs","crates/uno-xamlc/src/front_end.rs","crates/uno-xamlc/src/lib.rs","crates/uno-xamlc/src/main.rs","crates/uno-xamlc/src/theme/created.rs","crates/uno-xamlc/src/theme/graph.rs","crates/uno-xamlc/src/theme/mod.rs","crates/uno-xamlc/src/theme/reachable.rs","crates/uno-xamlc/src/types.rs","crates/uno-xamlc/tests/build_modes.rs","crates/uno-xamlc/tests/catalog_regressions.rs","crates/uno-xamlc/tests/created_controls.rs","crates/uno-xamlc/tests/diagnostics.rs","crates/uno-xamlc/tests/emit_pages.rs","crates/uno-xamlc/tests/events.rs","crates/uno-xamlc/tests/fixtures/build_modes/ComputedSource.xaml","crates/uno-xamlc/tests/fixtures/build_modes/DictionaryOptOut.xaml","crates/uno-xamlc/tests/fixtures/build_modes/Failing.xaml","crates/uno-xamlc/tests/fixtures/build_modes/MissingKeys.xaml","crates/uno-xamlc/tests/fixtures/build_modes/Palette.xaml","crates/uno-xamlc/tests/fixtures/build_modes/xamlc-types.json","crates/uno-xamlc/tests/fixtures/events/MovedItem.xaml","crates/uno-xamlc/tests/fixtures/events/MovedItem.xaml.rs","crates/uno-xamlc/tests/fixtures/events/RefusedText.xaml","crates/uno-xamlc/tests/fixtures/events/RefusedText.xaml.rs","crates/uno-xamlc/tests/fixtures/events/mod.rs","crates/uno-xamlc/tests/fixtures/parity/BindingElement.xaml","crates/uno-xamlc/tests/fixtures/parity/CallPage.xaml","crates/uno-xamlc/tests/fixtures/parity/CallPage.xaml.rs","crates/uno-xamlc/tests/fixtures/parity/CollectionItems.xaml","crates/uno-xamlc/tests/fixtures/parity/EventOrder.xaml","crates/uno-xamlc/tests/fixtures/parity/EventOrder.xaml.rs","crates/uno-xamlc/tests/fixtures/parity/FailingItems.xaml","crates/uno-xamlc/tests/fixtures/parity/MsResource.xaml","crates/uno-xamlc/tests/fixtures/parity/PlainItemsControl.xaml","crates/uno-xamlc/tests/fixtures/parity/StringResources.xaml","crates/uno-xamlc/tests/fixtures/parity/SystemKeys.xaml","crates/uno-xamlc/tests/fixtures/xbind/ActionControl.xaml","crates/uno-xamlc/tests/fixtures/xbind/ConverterPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/ConverterPage.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/EditChild.xaml","crates/uno-xamlc/tests/fixtures/xbind/EditChild.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/EditPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/EditPage.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/HandlerPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/HandlerPage.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/LoadingChild.xaml","crates/uno-xamlc/tests/fixtures/xbind/LoadingChild.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/LoadingPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/LoadingPage.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/RefusedPage.xaml","crates/uno-xamlc/tests/fixtures/xbind/RefusedPage.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind/bad/Reserved.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind_templates/ConverterTemplate.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/EditTemplate.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/RefusedTemplate.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/TextBox_XBind_TwoWay_Null_ViewModel.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/TextBox_XBind_TwoWay_Null_ViewModel.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind_templates/When_TwoWay_Text_Binding.xaml","crates/uno-xamlc/tests/fixtures/xbind_templates/When_TwoWay_Text_Binding.xaml.rs","crates/uno-xamlc/tests/fixtures/xbind_templates/xamlc-types.json","crates/uno-xamlc/tests/ir_equivalence.rs","crates/uno-xamlc/tests/markup.rs","crates/uno-xamlc/tests/parity.rs","crates/uno-xamlc/tests/ported_events.rs","crates/uno-xamlc/tests/ported_pages.rs","crates/uno-xamlc/tests/ported_resources.rs","crates/uno-xamlc/tests/ported_uris.rs","crates/uno-xamlc/tests/ported_xbind.rs","crates/uno-xamlc/tests/size_report.rs","crates/uno-xamlc/tests/templates.rs","crates/uno-xamlc/tests/theme_units.rs","crates/uno-xamlc/tests/xbind.rs","crates/uno-xamlc/tests/xbind_parser.rs","crates/uno-xamlc/tests/xbind_templates.rs","image-diff-policy.toml","tools/xtask/src/image_diff.rs","tools/xtask/src/size_report.rs","tools/xtask/src/xaml_gen.rs","tracking/deviations/07-23-image-surface-release.md","tracking/deviations/08-57-catalog-oracle-alignment.md","tracking/deviations/09-11-compiler-constructs.md","tracking/deviations/09-12-xbind-modes.md","tracking/deviations/09-18-loaded-before-first-layout.md","tracking/deviations/09-26-binding-lost-focus.md"]
covered_digest: "v4:sha256:bd673eac1cf3ba85c8941ad9467f3af2b7aa97c80959d46a7b4ffc7fd6d6cf83"
behavior_unverified: 0
overrides_applied: 0
re_verification:
  previous_status: gaps_found
  previous_score: 4/5
  previous_verified: 2026-12-26T15:53:00Z
  previous_source: 5ce38f2a
  gaps_closed:
    - "XAML-05 / D-13 case a: a <StaticResource/> element in a collection is added"
    - "XAML-05 / D-13 case b: children of NavigationViewItem.MenuItems stop the build at the loader's position"
    - "XAML-05 / D-13 case c: an ItemsControl builds in a theme job"
    - "XAML-05 / D-13 case d: events are connected before properties"
  human_items_closed:
    - "The x:Bind edit in a TextBox is written when its page leaves the tree"
  gaps_remaining:
    - "XAML-05 / D-13: two new cases, e and f, that no record mentions"
  regressions: []
  earlier_result: "2026-12-25, a0c8a0db: gaps_found, 1/4 success criteria. Closed by plans 09-17 to 09-26"
gaps:
  - truth: "XAML-05 (09-10, 09-11, D-13): every construct the loader honours is compiled to the same behaviour or rejected with a position"
    status: partial
    reason: "Cases a to d are closed. Two small differences are left that neither tracking/deviations nor deferred-items.md mentions. (e) {Binding ElementName=X} and FindName reach a resource with x:Name in the compiled page and not in the loader. The compiled page matches WinUI, so the defect is in the loader. (f) When a handler refuses a literal, the loader reports the position (3:2) and the compiled page records <unknown>:0:0, although 09-11-compiler-constructs.md promises the same file, line and column."
    artifacts:
      - path: "crates/uno-xaml/src/object_writer.rs:482-500"
        issue: "(e) A resource is built on demand, as the root of its own name scope, so its x:Name never reaches the page"
      - path: "crates/uno-xamlc/src/emit/helpers.rs.in:33-41, 66-74"
        issue: "(f) set and added record the error without file, line and column"
      - path: "tracking/deviations/09-11-compiler-constructs.md"
        issue: "(f) The sentence about the same file, line and column is not true for this path; (e) is not mentioned"
    missing:
      - "(e) Register named resources with the page in the loader, or an entry in deferred-items.md that names the difference"
      - "(f) Pass the position to these helpers, or correct the sentence in 09-11-compiler-constructs.md"
human_verification:
  - test: "Decide what to do about text typed in a NumberBox that is lost when its page leaves the tree"
    expected: "A scheduled fix, or an accepted deviation"
    why_human: "It loses user input where WinUI does not, for {Binding} and x:Bind. It is item 3 of tracking/deviations/09-26-binding-lost-focus.md, but not in deferred-items.md, and nobody has decided on it. Run for x:Bind: 7 is written after a focus change, 0 stays when the page leaves."
---

# Phase 9: XAML Compiler and Theme Trimming Verification Report

**Phase Goal:** The same markup compiles to Rust as a second backend over the loader's IR, the compiled catalog is image-identical to the loader catalog, and the theme links by use.
**Verified:** 2026-12-26
**Status:** gaps_found
**Re-verification:** Yes, after plans 09-27 and 09-28. The previous result was 4/5 at `5ce38f2a`.
**Source checked:** branch `chore/close-phase-9` at `641109a3`

**Verdict.** The four open cases are closed, and so is the lost `x:Bind` edit. All four success criteria still hold. I ran my earlier pages and about 60 new ones through both backends and found two small differences that no record mentions, cases e and f below.

- **Case e:** the compiled page behaves like WinUI and the loader does not.
- **Case f:** the compiled page reports an error without its position.

The rule accepts a difference only when it is documented, so XAML-05 stays open. A documentation change can close both: an entry in `deferred-items.md` for e and a corrected sentence in `09-11-compiler-constructs.md` for f. Neither affects a catalog page.

**One condition before the phase closes:** the browser references run only in CI. They passed at `5ce38f2a` on [PR #11](https://github.com/kazo0/uno-rust/pull/11), but not yet on this commit. Generated catalog and theme code changed since then, so `wasm-browser` must pass on the next PR.

## Goal Achievement

### Observable Truths

| # | Truth | Status | Evidence |
| --- | --- | --- | --- |
| 1 | **SC1.** The compiled catalog has `x:Name` fields, `InitializeComponent` and event wiring; images match the loader on every page and state | VERIFIED | 65 of 65 image pairs have 0 differing pixels. `every_catalog_popup_matches_the_loader` and `the_compiled_settings_page_applies_its_choices_and_nothing_when_it_opens` pass. |
| 2 | **SC2.** Style, template, VSM, ThemeResource and part names behave identically; the contract suite passes on both backends; a theme flip updates compiled templates | VERIFIED, with the earlier warning about two template parts | `contracts_loader_backend`, `contracts_compiled_backend`, `live_template_theme_flips_match_loader_pixels` and `compiled_pages_follow_loader_through_live_theme_changes` pass. |
| 3 | **SC3.** `x:Bind` modes, function binding, event binding, `x:Phase`; a bad path fails with file, line and column | VERIFIED | My `Join(Title, 'x')` page builds as OneTime and OneWay. `Titel` fails with `X.xaml:2:28: x:Bind unknown member near 'Titel}'`. The `x:Bind` tests pass. |
| 4 | **SC4.** One IR from one front end, compared by a test; the by-use theme is smaller than the whole theme | VERIFIED | `catalog_pages_ir_is_identical` passes. By use 10,479,104 bytes and 59 units, whole theme 10,937,344 bytes and 112 units. The difference is 458,240 bytes (4.2 %). |
| 5 | **XAML-05 / D-13 (carried gap).** Every construct the loader honours is compiled to the same behaviour or rejected with a position | FAILED (partial) | Cases a to d are closed. Cases e and f are new and undocumented. |

**Score:** 4/5 truths verified (0 present but behaviour-unverified)

### The Four Cases

I used a scratch crate outside the repository, with `uno-xamlc.exe` built from this commit. Both backends rendered each page in the headless host. I compared pixels, element trees, handler order, recorded errors and diagnostics.

| Case | My pages | Loader | Compiled | Result |
| --- | --- | --- | --- | --- |
| a | `<StaticResource/>` in a panel, as its only child, in gradient stops, inlines, rows, transforms, a ControlTemplate, a visual state group, keyboard accelerators, a CommandBar, a MenuFlyout, and the items of ItemsControl, ListView, ComboBox, TabView and NavigationView | Added at its place | Same | Closed |
| b | `<NavigationViewItem.MenuItems>` with a child | Refused at `2:285`: `the property has no collection to add to` | Build error, same position and message | Closed |
| b | A brush as `Border.Child` and as a panel child | Refused at `3:1`: `TypeMismatch` | Build error, same position and message | Closed |
| c | `<ItemsControl/>` alone, with items, with its own template, and with an implicit style | Drawn | Same | Closed |
| d | `<CheckBox IsChecked="True" Checked="OnIt"/>` | Handler runs once | Once | Closed |
| d | 14 more event attributes on ToggleSwitch, Slider, RadioButton, ToggleButton, a three-state CheckBox, TextBox, ComboBox, ListView, NumberBox, PasswordBox, Expander and layout events, and one handler in two kinds of template | Each runs | Same handlers in the same order | Closed |

In the code, both backends now add items with one function (`uno_xaml::front_end::add_item`), and the compiler asks it at build time. `populate` in `emit/object.rs` sorts events first, as `member_rank` does in the loader.

### New Cases

**Case e: `ElementName` and named resources**

```xml
<Page.Resources><TextBlock x:Name="Named" Text="r"/></Page.Resources>
<StackPanel><TextBlock Text="{Binding Text, ElementName=Named}"/></StackPanel>
```

| | Loader | Compiled |
| --- | --- | --- |
| Text on screen | Empty | "r" |
| `find_name(page, "Named")` | Nothing, also after a `{StaticResource Named}` | The resource |

The loader builds a resource when it is looked up, as the root of its own name scope. WinUI loads named resources early so that `FindName` can find them (`winui@14364e6c src/dxaml/xcp/core/core/elements/Resources.cpp` 1827-1830). The compiled build has registered these names since the first emitter plan. `09-11-compiler-constructs.md` says that named resources are built with the page, but not that a lookup by name differs. The compiler needs no change.

I count it because the loader accepts the page and the result differs on screen. I used the same standard for case c last time. If you accept it as it is:

```yaml
overrides:
  - must_have: "XAML-05: ElementName and FindName reach a resource with x:Name in compiled pages and not in the loader"
    reason: "{why the difference is acceptable}"
    accepted_by: "{name}"
    accepted_at: "{ISO timestamp}"
```

**Case f: a refused literal without a position**

```xml
<StackPanel><TextBox x:Name="Box" BeforeTextChanging="OnBefore"
 Text="abc"/></StackPanel>
```

`OnBefore` cancels the change. The loader refuses the page at `3:2` with `Text: InvalidValue`. The compiled page records `<unknown>:0:0: cannot set 'Text' on 'Microsoft.UI.Xaml.Controls.TextBox': value is not valid for this property`. `09-28-SUMMARY.md` says that there is no position, but the deviation record promises "the same file, line and column". The same helpers serve items that a handler moved away and values on types that the compiler cannot create; I read those paths and did not run them.

### Review Findings and the Other Fixes

| Item | Status | Evidence |
| --- | --- | --- |
| WR-03, computed dictionary Source | Fixed | `Source="{CustomResource Which}"` builds with a key from another dictionary. A literal Source with an unknown key is still refused. |
| WR-04, dot segments | Fixed | `ms-appx:///A/../B/Pal.xaml`, `ms-appx:///B/./Pal.xaml` and the `ms-resource:` form build. A missing file is still refused at the Source. |
| WR-05, `Converter=Foo` | Fixed | The page opens, and the record is at `3:20` with the loader's message. |
| WR-06, `stop_tracking` in a refresh | Fixed | In my page, a target callback changes the source and then stops. The text stays "one", also after a later change. `update_bindings()` starts it again. |
| Refused value | Fixed | `Delay="-1"`, `Width="-5"` and an `x:Bind` value of -1 are recorded with their position. The page goes on. |
| `x:Bind` edit on leave | Fixed | See below |
| WR-01, WR-02, tooltip style | Left out; the reason holds | See below |

**x:Bind edit.** I clicked into a TextBox, typed with the synthetic keyboard and then made the page leave:

| Action | Source after it |
| --- | --- |
| `Frame` navigates away | `oldtyped` (written) |
| Window content replaced | `oldtyped` (written) |
| Focus moved to a second TextBox, typed there, content replaced | Both edits written |
| `stop_tracking()` first | `old` (not written, as intended) |
| Focus but no edit | `old` |

The repository's tests for templates, user controls and re-entered pages pass too.

**Tooltips.** The claim is correct. For a Button with `ToolTipService.ToolTip="tip"`, neither build registers an owner, and hovering opens nothing. After a call of `set_tool_tip` it registers, and hovering opens the tooltip. An AppBarButton with accelerator text holds the value "Save (Ctrl+S)", but is not registered either. I read the `x:Uid` path and did not run it: it only sets the property.

One correction: the service was written for TREE-08, which belongs to Phase 5. Phase 8 added the AppBarButton that relies on it. `deferred-items.md` names no phase that will fix it.

### Documented Differences

Each one is in `tracking/deviations` or `deferred-items.md`. "Acceptable" means acceptable for "same behaviour or rejected with a position".

| Difference | Checked | Judgement |
| --- | --- | --- |
| The loader refuses a page for a value of the wrong type, a refused literal or a failing `<StaticResource/>` item. The compiled page records the error and goes on. | 7 pages; same position and message each time | Acceptable. The error is reported at the right place. See the first warning. |
| In a template, a failing `<StaticResource/>` item makes the loader skip the items after it. The compiled template keeps them. | I ran it, which the record says nobody had done. It is right. Same error, same position. | Acceptable. Only a page that already reports an error is affected. |
| A string resource as an item of an ItemCollection fails | I ran the compiled side too: same error and position | Acceptable; both the same |
| `<ThemeResource/>` as an item is lost | Same in both | Acceptable for this rule. It is a silent loss in both builds. |
| `NavigationViewItem.MenuItems` is not implemented | Refused in both | Acceptable |
| A cancelled `BeforeTextChanging` is an error for the setter | Both sides run | The behaviour is acceptable. The missing position is case f. |
| `stop_tracking()` inside `update_bindings()` does not end that call | Read | Acceptable; the record cites the same behaviour in WinUI |
| A TextBox that is removed and added again within one dispatcher pass writes twice | Read | Acceptable; it writes the current text both times |
| A NumberBox does not commit typed text when it leaves the tree | I ran it with `x:Bind`: 7 is written after a focus change, and 0 stays when the page leaves | Acceptable for this rule, but it loses user input. See the owner decision below. |

### Warnings

1. **Recorded errors are easy to miss.** A page with `Width="-5"` builds without a message. The error is only in `take_deferred_errors()`, which no host and no app in the repository calls, and strict diagnostics get no record of it.
2. **Two template parts differ (known).** In a left-pane NavigationView, `ExpandCollapseChevron` and `InfoBadgePresenter` exist only in the compiled build. No pixel differs, so I do not count it, but no record mentions it either. Add it when you record case e.

### Pages Compared

| Result | Pages |
| --- | --- |
| Same pixels, tree, handlers, errors and diagnostics | 70 |
| Refused by both. On two of these pages, which have several errors or a Setter without a Style, the first error is reported at another place | 13 |
| Loader refuses, compiled page records the same error (documented) | 7 |
| Failing item in a template (documented) | 1 |
| NavigationView template parts (known, no pixel differs) | 2 |
| `ElementName` of a named resource (case e) | 5 |
| Written for the compiled build only (`x:Bind`, cancelled event) | 4 |
| **Total** | **102** |

### Required Artifacts and Key Links

For 09-27 and 09-28, `verify.artifacts` passes 6 of 6 and `verify.key-links` passes 4 of 4. I also read these links in the code:

| From | To | Status |
| --- | --- | --- |
| `<StaticResource/>` in a collection | `resources::static_item`, then `front_end::add_item` | WIRED |
| `emit/object.rs` `check_item` | The loader's own `add_item`, at build time | WIRED |
| Generated page | Events, then properties, then the `Loading` handler of the bindings | WIRED |
| `x:Bind` link | `PropertyExpression::on_leave` on the target property | WIRED; confirmed by the edit runs |

### Data-Flow Trace (Level 4)

| Artifact | Data | Status |
| --- | --- | --- |
| Compiled pages | Object graph, including resource items | FLOWING |
| By-use theme | Selected unit builders | FLOWING |
| `x:Bind`, both directions | Code-behind fields | FLOWING |

### Automated Checks on This Commit

A background job ran these in this worktree. I read its logs and did not repeat the runs. All were complete when I read them, and none contains a failure.

| Check | Result |
| --- | --- |
| Full suite | 5,053 passed, 0 failed, 1 ignored (a documentation example in `control_template.rs`) |
| Catalog, `--features compiled` | 84 passed |
| `uno-theme-fluent`, `--features compiled` | 185 passed |
| Image comparison, compiled against loader | 65 PASS, 0 differing pixels |
| Image comparison against the stored references | 84 references, 0 failed |
| `size-report --check` | Built both binaries; no error in the log |
| `size` | 6,793,216 bytes, limit 7,119,974 |
| `port-status --check`, phases 1 to 9 closed | No error in the log |
| `clippy` (both feature sets), `core-purity`, `stub-gate`, `xaml-check` | No error in the logs |

The logs do not record exit codes. The job rewrote `baseline/theme-size-09.json`, which is not committed yet. The fingerprint of this report covers the new version.

### CI Must Confirm

| Job | State |
| --- | --- |
| All jobs of [PR #11](https://github.com/kazo0/uno-rust/pull/11) at `5ce38f2a`, including `wasm-browser` | Passed |
| Any job at `641109a3` | Not run yet. `wasm-browser` has to pass on the next PR. |

### Probe Execution

SKIPPED. The phase declares no `probe-*.sh` scripts.

### Requirements Coverage

| Requirement | Status | Evidence |
| --- | --- | --- |
| XAML-05 | BLOCKED | Truth 5, cases e and f |
| XAML-06 | SATISFIED | Truth 4 |
| BIND-03 | SATISFIED | Truth 3, and the edit on leave |

XAML-06 and BIND-03 can be marked complete. XAML-05 can follow when cases e and f are recorded, fixed or accepted. `REQUIREMENTS.md` still lists all three as Pending. No requirement is orphaned.

### Test Quality and Anti-Patterns

- The new parity tests compare with the loader at run time and do not use copied expectations.
- The refusal tests compare position and message with the loader's.
- No debt markers in the files that 09-27 and 09-28 changed.
- The blind spot from the last report is still there: the repository has no generic page comparison. My scratch run found case e with one.

### Human Verification Required

**1. Text typed in a NumberBox is lost when its page leaves the tree**

**Test:** Decide whether to fix it, schedule it, or accept it.
**Expected:** A plan or an entry in `deferred-items.md`, or an accepted deviation.
**Why human:** It loses user input where WinUI does not. It is documented, but nobody has decided on it. The same loss in a TextBox was the human item of the last report, and 09-28 fixed that one.

### Gaps Summary

One gap with two small cases. Neither needs a change to what compiled pages show. No later phase covers them.

### History

| Date | Source | Result | What was open |
| --- | --- | --- | --- |
| 2026-12-25 | `a0c8a0db` | gaps_found, 1/4 success criteria | SC1, SC2, SC3 in part, and four XAML-05 defects. Closed by 09-17 to 09-26. |
| 2026-12-26 | `5ce38f2a` | gaps_found, 4/5 | XAML-05 / D-13 cases a to d, and one human item. Closed by 09-27 and 09-28. |
| 2026-12-26 | `641109a3` | gaps_found, 4/5 | XAML-05 / D-13 cases e and f, and one owner decision |

---

_Verified: 2026-12-26_
_Verifier: Claude (gsd-verifier)_

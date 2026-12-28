---
phase: quick-261227-vgf
plan: 01
subsystem: uno-xaml, api model
tags: [xaml, command-bar, radial-gradient-brush, geometry, navigation-view, CTRL-02, CTRL-03, LAYT-08, XAML-01]
requires: [quick-261227-pyl]
provides:
  - "Buttons inside a CommandBar, stops of a RadialGradientBrush, children of geometries and nested NavigationViewItems load and compile from XAML"
  - "GradientStops of RadialGradientBrush as a get-only property in the model and the C header"
affects: [uno-xamlc, uno-theme-fluent, catalog, bindings/c]
tech-stack:
  added: []
  patterns:
    - "A get-only collection is handed out by the default_value hook of its class; the loader and the compiler then add to it through add_to_collection"
key-files:
  created:
    - crates/uno-xamlc/tests/fixtures/parity/ContentCollections.xaml
    - crates/uno-xamlc/tests/generated/parity/content_collections.rs
    - tracking/deviations/261227-vgf-xaml-content-and-collections.md
  modified:
    - api/sources/overrides.json
    - api/model/ids.lock
    - api/model/uno-api.json
    - bindings/c/uno.h
    - crates/uno-meta/src/generated.rs
    - tools/api-gen/src/lib.rs
    - crates/uno-xaml/src/object_writer.rs
    - crates/uno-element/src/radial_gradient_brush.rs
    - crates/uno-element/src/navigation/navigation_view_item.rs
    - crates/uno-xamlc/tests/parity.rs
    - crates/uno-xaml/tests/loader.rs
    - crates/uno-meta/tests/meta.rs
    - crates/uno-theme-fluent/tests/commands_fluent.rs
    - crates/uno-theme-fluent/tests/command_bar_overflow.rs
    - crates/uno-theme-fluent/tests/navigation_fluent.rs
    - tracking/deviations/09-11-compiler-constructs.md
    - .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md
key-decisions:
  - "The content properties and GradientStops are patches in api/sources/overrides.json; the generated files come from api-gen only"
  - "The parity test compares the child containers of a NavigationViewItem, not the parts of its template, because the loader and the compiler already gave different templates for that type"
requirements-completed: []
actuals:
  tokens: 24408
  tasks: 3
  commits: 6
plan_head_before: a8f550be3e0d2106d1e02eb8320f060ad17e917a
plan_head_after: 37946f3ea16cc42c13ef94608a81a9dbad672e4c
completed: 2026-12-28
status: complete
---

# Quick 261227-vgf: XAML content of CommandBar, RadialGradientBrush, geometries and NavigationViewItem Summary

The four blockers N3, N4, N5 and W9 of the milestone audit are fixed in the runtime loader and in
the XAML compiler. IconSourceElement and MenuFlyoutItem had the cause of N3 and take their content
now too.

## What changed

| | Fix |
|---|---|
| N3 | Three `set_content_property` patches in the model source: CommandBar (PrimaryCommands), IconSourceElement (IconSource), MenuFlyoutItem (Text) |
| N4 | GradientStops is in the model as in RadialGradientBrush.idl: get-only, IObservableVector, the content property. api-gen flags that type as a collection, and the brush hands out its collection |
| N5 | One arm in `add_to_collection` for the five geometry collections, through `GeometryCollections::append`, which checks the item type |
| W9 | `item_default_value` hands out MenuItems of the item, as NavigationView does |

## ABI

- Fingerprint: old `0xc042c12c987b86b1`, new `0x6143dfaa10497716`. `ABI_VERSION` stays 1.
- New ID: 5418, `Microsoft.UI.Xaml.Media.RadialGradientBrush.GradientStops`. No present ID changed.
- If 261227-vgd or 261227-vgp changes the model too, merge the sources and run the generators again. Both values above can change then.

## Messages of the failing tests

Each new test failed before its change, with the messages of the plan:

| Test | Message |
|---|---|
| CommandBar with several children, or with Content and children | `'Content' is set more than once` |
| CommandBar with one child | no error; PrimaryCommands was empty (loader only, it compiled) |
| IconSourceElement, MenuFlyoutItem, ToggleMenuFlyoutItem, RadioMenuFlyoutItem | `'...' does not take content` |
| RadialGradientBrush, direct children | `'RadialGradientBrush' does not take content` |
| RadialGradientBrush.GradientStops | `unknown member 'RadialGradientBrush.GradientStops' on 'RadialGradientBrush'` |
| Geometries, points, dashes | `'Microsoft.UI.Xaml.Media.PathSegmentCollection' is not a collection`, and the same for PathFigureCollection, GeometryCollection, PointCollection and DoubleCollection |
| NavigationViewItem.MenuItems | `the property has no collection to add to` |
| Model (meta.rs) | content property `None` for CommandBar and for RadialGradientBrush |

The test of the refusals stopped at its first new row in RED (`GeometryCollection' is not a
collection` in place of `TypeMismatch`). Its second new row, the explicit GradientStopCollection,
was seen only after the fix. The pixels of ContentCollections.xaml have no RED run either, because
the compiler refuses that page before the fix (decision 5 of the plan).

## Upstream sources ported as tests

- CommandBarIntegrationTests.cs:385-416, the parser half of CanAddToAndRemoveFromCommandCollections (uno@2644c82a6f)
- XamlGenerationTests/PathTest.xaml:26-81, three Path.Data without the TemplateBindings (uno@2644c82a6f)
- RadialGradientBrushPage.xaml:15-19, the three stops (winui@14364e6c)
- HierarchicalNavigationViewMarkup.xaml:14-93, without the event handlers and the x:Bind (winui@14364e6c)

## Checks

| Check | Result |
|---|---|
| Workspace suite (295 programs and the doc tests) | 5718 passed, 0 failed, 1 ignored (not from this task), none needed a second run |
| port-status --check with that log, phases 1 to 9 closed | pass |
| api-gen check, xaml-check, xaml-strict, stub-gate, skia-gate, core-purity, corpus-unknowns, template-contract, capi-header-check, capi-harness, capi-readiness-gate | pass |
| uno-theme-fluent with the feature compiled | 408 passed |
| catalog: a11y, pages, live_win32, focus, goldens | 63 passed |
| catalog compiled: goldens, theme_flip, reachability, popups | 26 passed |
| Goldens of uno-host-headless and hello | 9 and 2 passed |
| clippy, both commands | no warning |
| Size | hello.exe 6902784 of 7119974 bytes; size-report --check passes |
| ids.lock | one line added, none changed |
| Goldens, `.toml` files, Cargo.lock, baselines, contracts, apps, text_editing | unchanged |

## Deviations from Plan

**1. [Test scope] The parity test compares the children of a NavigationViewItem, not its whole tree.**
The first version compared the whole visual tree of the parent and failed: the compiled page had
two more parts, ExpandCollapseChevron and InfoBadgePresenter. That is not one of the four causes,
so it is reported and not fixed, as the plan asks. A plain item without children shows it too.
The test compares the type, the content and the box of each child, and all pixels of the window.
The parity tests install no fonts, so those pixels would not show a chevron glyph.

**2. The plan is not right about the chevron.** It says that the chevron is missing in both builds
and that the cause is not known. Only the runtime loader leaves it out. The tests of uno-theme-fluent
install the loader's theme with `--features compiled` too, which hides that. The cause is in
`build_stub` (crates/uno-xaml/src/deferred.rs): `validate` runs with `drop_unknown = false`, so the
unported AnimatedChevronUpDownSmallVisualSource fails the whole `x:Load="False"` element, and the
loader then drops it and the rest of the children of the Grid. By reading and by temporary tests.
See the deferred items of phase 11.

**3. No deviation entry for NavigationViewItem.MenuItems.** The plan expected one for "takes any
value". NavigationView.idl:355 declares `IVector<Object>`, so WinUI takes any value too.

**4. [Rule 2 - threat T-vgf-02] One more test**, the_stops_of_a_radial_gradient_brush_cannot_be_replaced.
The XAML refusal comes from the add path. This test covers the `read_only` flag itself.

**5. The full suite ran with partest.py**, as the orchestrator asked, in place of `cargo test --workspace`.

## Open points for the owner

1. The chevron and the InfoBadge of NavigationViewItem in the runtime loader (deviation 2). An app whose theme the loader reads shows no chevron on a parent item.
2. The extractor drops every `[ContentProperty]`, so the patches are kept by hand. Carrying them in the extractor would end this kind of defect.
3. String forms of points, dashes and figures (`Points="0,0 10,10"`, `StrokeDashArray="2,1"`, `Figures="M..."`) have no converter.
4. ItemsControl.GroupStyle cannot be filled in XAML.
5. A CommandBar takes any DependencyObject as a command. WinUI refuses one that is no ICommandBarElement.

All of them are in the deferred items of phase 11 or in
tracking/deviations/261227-vgf-xaml-content-and-collections.md.

## Known Stubs

None.

## Self-Check: PASSED

Every check above passed, the files exist, and the six commits are on the branch:
5cbf5066, e3c37571, 69b343b6, 068a7cca, 4d141555, 37946f3e.

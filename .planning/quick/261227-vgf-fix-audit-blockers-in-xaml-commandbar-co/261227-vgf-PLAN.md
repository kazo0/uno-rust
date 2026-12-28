---
phase: quick-261227-vgf
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - api/sources/overrides.json
  - api/model/ids.lock
  - api/model/uno-api.json
  - bindings/c/uno.h
  - crates/uno-meta/src/generated.rs
  - crates/uno-meta/tests/meta.rs
  - tools/api-gen/src/lib.rs
  - crates/uno-xaml/src/object_writer.rs
  - crates/uno-xaml/tests/loader.rs
  - crates/uno-element/src/radial_gradient_brush.rs
  - crates/uno-element/src/navigation/navigation_view_item.rs
  - crates/uno-xamlc/tests/parity.rs
  - crates/uno-xamlc/tests/fixtures/parity/ContentCollections.xaml
  - crates/uno-xamlc/tests/generated/parity
  - crates/uno-theme-fluent/tests/commands_fluent.rs
  - crates/uno-theme-fluent/tests/command_bar_overflow.rs
  - crates/uno-theme-fluent/tests/navigation_fluent.rs
  - tracking/deviations/09-11-compiler-constructs.md
  - tracking/deviations/261227-vgf-xaml-content-and-collections.md
  - .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md
autonomous: true
requirements: [CTRL-02, CTRL-03, LAYT-08, XAML-01]

estimate:
  tokens: 100000
  raw_tokens: 100000
  tasks: 3
  confidence: low

must_haves:
  truths:
    - "Buttons written directly inside <CommandBar> are its PrimaryCommands and are drawn in the bar; Content stays free for <CommandBar.Content>"
    - "A RadialGradientBrush written in XAML, with stops as direct children or in <RadialGradientBrush.GradientStops>, paints those colours"
    - "PathGeometry figures, PathFigure segments, PolyLineSegment and Polygon points and GeometryGroup children written in XAML give the drawn shape"
    - "Items in <NavigationViewItem.MenuItems> show when the user clicks the parent, and can be selected"
    - "Each of these gives the same result through the runtime loader and through the XAML compiler"
    - "Every existing ID in ids.lock is unchanged; no golden, allow list, policy, threshold or size budget changed"
  artifacts:
    - path: "api/sources/overrides.json"
      provides: "the content properties of CommandBar, IconSourceElement and MenuFlyoutItem, and GradientStops of RadialGradientBrush"
      contains: "PrimaryCommands"
    - path: "crates/uno-xaml/src/object_writer.rs"
      provides: "add_to_collection for the five geometry collections, used by loader and compiler"
      contains: "GeometryCollections::append"
    - path: "crates/uno-xamlc/tests/fixtures/parity/ContentCollections.xaml"
      provides: "one page with all four cases, compared between loader and compiler by tree and by pixels"
    - path: "tracking/deviations/261227-vgf-xaml-content-and-collections.md"
      provides: "what still differs from WinUI"
  key_links:
    - from: "api/sources/overrides.json"
      to: "crates/uno-meta/src/generated.rs"
      via: "cargo run -p api-gen -- generate"
      pattern: "PROP_RADIALGRADIENTBRUSH_GRADIENTSTOPS"
    - from: "crates/uno-xaml/src/object_writer.rs"
      to: "crates/uno-element/src/geometry.rs"
      via: "add_to_collection calls GeometryCollections::append, which checks the item type"
      pattern: "GeometryCollections::append"
    - from: "crates/uno-xaml/src/object_writer.rs"
      to: "crates/uno-element/src/navigation/navigation_view_item.rs"
      via: "add_item reads MenuItems with get_value, which the default_value hook of the class answers"
      pattern: "PROP_NAVIGATIONVIEWITEM_MENUITEMS"
---

<objective>
Make four pieces of ordinary WinUI XAML work in the runtime loader and in the XAML compiler: buttons inside a CommandBar, stops of a RadialGradientBrush, figures and children of geometries, and nested NavigationViewItems.

Purpose: these are the blockers N3, N4, N5 and W9 of `.planning/v1.0-MILESTONE-AUDIT.md`. The controls and brushes work from Rust; only XAML cannot fill them.
Output: corrected API model sources and their regenerated files, two class hooks, one more arm in the shared collection writer, tests through both builds that check what is drawn, updated records.
</objective>

<execution_context>
@~/.claude/gsd-core/workflows/execute-plan.md
@~/.claude/gsd-core/templates/summary.md
</execution_context>

<context>
@.planning/STATE.md
@.claude/CLAUDE.md
@tracking/deviations/README.md
@api/sources/SOURCES.md
@crates/uno-xaml/src/object_writer.rs

Line numbers of the port are those at 3619d042. Upstream: `git -C X:/src/microsoft-ui-xaml show 14364e6c:<path>` and `git -C X:/src/uno show 2644c82a6f:<path>`. "controls2.idl" is `src/dxaml/xcp/dxaml/idl/winrt/controls/microsoft.ui.xaml.controls.controls2.idl`.

## Reproduced at 3619d042

The loader and the compiler refuse the same XAML with the same message, because the compiler asks the loader's own function at build time (`crates/uno-xamlc/src/emit/object.rs:405` check_item, `:435` refusal).

| | XAML | Result |
|---|---|---|
| N3 | `<CommandBar>` with two or more children, or with `<CommandBar.Content>` and one child | `'Content' is set more than once` |
| N3 | `<CommandBar>` with one child | loads, but the button is in Content and PrimaryCommands is empty |
| N4 | `<RadialGradientBrush><GradientStop/>...` | `'RadialGradientBrush' does not take content` |
| N4 | `<RadialGradientBrush.GradientStops>` | `unknown member 'RadialGradientBrush.GradientStops' on 'RadialGradientBrush'` |
| N5 | `<GeometryGroup>` with children, `<GeometryGroup.Children>` | `Children: 'Microsoft.UI.Xaml.Media.GeometryCollection' is not a collection` |
| N5 | `<PathGeometry><PathFigure>` | the same for PathFigureCollection; for a figure with segments the inner one comes first: `Segments: '...PathSegmentCollection' is not a collection` |
| N5 | `<Polyline.Points><Point>`, `<PolyLineSegment.Points><Point>` | the same for PointCollection; DoubleCollection too |
| W9 | `<NavigationViewItem.MenuItems>` | `NavigationViewItem.MenuItems: the property has no collection to add to` |

GradientStopCollection and TransformCollection work already.

## Root causes

| | Cause | Upstream |
|---|---|---|
| N3 | The model has no content property for CommandBar, so `type_registry::content_property` (`crates/uno-xaml/src/type_registry.rs:97`) walks up to ContentControl.Content. The extractor does not carry content properties (`tools/xamlom-extract/Program.cs:335` skips them), and the hand-written `set_content_property` patches in `api/sources/overrides.json` were copied from `XamlOM/Model/*.cs` and miss some of `Modules/Controls/*.cs`. CommandBar itself is ready: `command_bar.rs:267-275` returns its collections | `src/dxaml/xcp/tools/XCPTypesAutoGen/Modules/Controls/CommandBar.cs:157`, controls2.idl:2122 |
| N4 | The `add_type` patch of RadialGradientBrush (`overrides.json:836-896`) leaves GradientStops out and says so in its reason. The brush has the collection in its class data, but its vtable (`radial_gradient_brush.rs:44-50`) has no `default_value` hook to hand it out | `src/controls/dev/RadialGradientBrush/RadialGradientBrush.idl` (contentproperty; get-only GradientStops of type IObservableVector, no DependencyProperty) |
| N5 | `add_to_collection` (`object_writer.rs:1108-1158`) has no arm for the five geometry collections. `uno_element::GeometryCollections::append` (`geometry.rs:591`) already takes all five and checks the item type | the collections of `Microsoft.UI.Xaml.Media` |
| W9 | `item_default_value` (`navigation_view_item.rs:221-227`) has no arm for MenuItems. NavigationView has one (`navigation_view.rs:542`) | `src/controls/dev/NavigationView/NavigationView.idl` |

## Other types with the wrong content property

All `[contentproperty]` lines of the WinUI IDL were compared with the model.

- Fixed here, because the port implements them and the cause is that of N3: **IconSourceElement** → IconSource (`Modules/Controls/IconSource.cs:90`, controls2.idl:1389) and **MenuFlyoutItem** → Text (`Modules/Controls/MenuFlyout.cs:122`, controls2.idl:1886). ToggleMenuFlyoutItem and RadioMenuFlyoutItem inherit it. This covers two of the four forms of N6 for free.
- Listed only: Hub (Sections) and HubSection (ContentTemplate) are not implemented; AnimatedIcon (Source) has no such member in the model; PanelEx is internal; FrameworkTemplate is handled apart, by `takes_initialization_content`. AnimatedVisualPlayer, InkToolBar, ItemContainer, MenuBar, MenuBarItem, NavigationThemeTransition, ParallaxView, PickerFlyout, RadioButtons, ScrollPresenter, ScrollView, SelectorBar and TitleBar are not in the model at all.

## Decisions

1. **Change the sources, never the generated files.** `xamlom.json` is extracted and not hand-edited; `overrides.json` is the place (`SOURCES.md`). Each patch needs a `reason` with the upstream file and line. `ids.lock`, `uno-api.json`, `generated.rs` and `uno.h` come from `api-gen` only.
2. **GradientStops is a read-only property of type `Windows.Foundation.Collections.IObservableVector`**, as in the IDL, with the flag `read_only` and without `dp_handle_public`. `collection_flag` in `tools/api-gen/src/lib.rs:60` must then know IObservableVector beside IVector, else the parser takes the property for a single value.
3. **That flag also reaches three properties that already have this type:** ItemsControl.GroupStyle and PrimaryCommands and SecondaryCommands of CommandBarFlyout. They are refused today and stay refused, now with "the property has no collection to add to" in place of "is set more than once" or "ReadOnly". The flag is right for them. Their missing hooks are not in this plan: CommandBarFlyout belongs to quick task 261227-vgp.
4. **One arm for the five geometry types** in `add_to_collection`, in the style of the key frame arm. No new function, no trait.
5. **Compiler tests in RED are in memory.** A fixture file that the compiler refuses stops `xaml-gen` for the whole job and `parity.rs` would not compile. So first the in-memory Job of `items_that_a_property_cannot_take_stop_the_build`; the fixture page comes with GREEN.
6. **RED tests do not name `PROP_RADIALGRADIENTBRUSH_GRADIENTSTOPS`**, which exists only after the regeneration. They go through XAML and `RadialGradientBrush::gradient_stops`, and `meta.rs` through `property_by_name`.
7. **Ported tests name their source, pin and line in the doc comment.** Add no "Tests:" header line and no tracker file below `tracking/upstream-tests`: that needs an inventory of the whole upstream file, which is a decision of the owner.

## What the regeneration changes

Tried in a scratch copy with this fix:
- `ids.lock`: one new line at the end of the property IDs, for RadialGradientBrush.GradientStops. Every existing ID stays. The new number depends on what is merged first, so no check may name it.
- The ABI fingerprint changes; `ABI_VERSION` stays 1. `bindings/c/uno.h` gets the new fingerprint and one new `UNO_PROP_` line.
- `generated.rs`: the new constant and property row, four content properties, and the collection flag on the three properties of decision 3.
- `api-gen check`, capi-header-check, capi-harness, capi-readiness-gate, corpus-unknowns, xaml-check, xaml-strict, template-contract, stub-gate, skia-gate and core-purity pass. So do all tests of uno-element, uno-theme-fluent (both builds) and catalog, with all goldens. One test fails, as expected: the MenuItems row in `parity.rs`, see Task 3.

**Checked-in references.** Regenerated output may change: the four model files and `crates/uno-xamlc/tests/generated`. These may not, because they are policy: `size-budget.toml`, `baseline/theme-size-09.json`, `tracking/xaml-unknowns-baseline.txt`, `tracking/events-not-raised.txt`, `image-diff-policy*.toml`, the goldens, the template contract, the allow list of the C readiness gate. None is expected to change: in the scratch copy `size-report --check` passed and hello.exe had 6902784 bytes, against a budget of 7119974. If a check fails on one of them, stop and report it for the owner's approval.

## Parallel work

261227-vgd owns virtualization, the Page background and ComboBox. 261227-vgp owns `text_editing/` and CommandBarFlyout. Do not edit their files. If either branch also changes the model, never merge `ids.lock`, `uno-api.json`, `generated.rs`, `uno.h` or `tests/generated` by hand: merge the sources, then run the generators again.

## Not in this plan

Record these in `deferred-items.md` (Task 3):
- String forms: `Points="0,0 10,10"`, `StrokeDashArray="2,1"`, `PathGeometry Figures="M..."` ("no string converter for ..."). Another cause: the converters.
- `Shape.StrokeDashArray` has no collection of its own, so `<Rectangle.StrokeDashArray><x:Double>` is refused. An explicit `<DoubleCollection>` works after this plan.
- TransitionCollection, TextHighlighterCollection and TextRangeCollection are no collections for XAML.
- ItemsControl.GroupStyle in XAML.
- The chevron of a NavigationViewItem with children is never drawn in the left pane, in both builds, and also when the children are added from code. `get_template_child` of the presenter does not find `ExpandCollapseChevron`, which the template declares with `x:Load="False"`. The cause is not known. So the upstream test VerifyExpandCollapseChevronVisibility (NavigationViewTests.cs:1089) cannot be ported here.
- The rest of N6: `Grid ColumnDefinitions="*,Auto"` and text inside TextBox (for which the WinUI IDL declares no content property).

## Rules for this work

Set `export PATH="$HOME/.cargo/bin:$PATH" UNO_SKIA_LIB=X:/src/uno-rust/.cache/nuget/skiasharp.nativeassets.win32.4.159.0/libSkiaSharp.dll CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0`. Do not set `CARGO_TARGET_DIR` for the whole shell: the C gates and `cargo xtask size` look only in `target` below the repository root.

- 3619d042 is the base commit in the checks below. If the branch has moved on when you start, for example by a merge of 261227-vgd or 261227-vgp, use your own start commit in its place.
- If a new test still fails after the fix for a cause that is not one of the four in the table, stop and report it. Do not widen the fix.
- Fix the shared path. Before you change a function, look at every caller. No new layer, trait or module.
- No golden, reference, policy, allow list, threshold or size budget may change to make a check pass. If one fails, stop and report.
- Present tests keep their expectations, except the one row named in Task 3.
- No new dependency. `Cargo.lock` must not change. No `cargo fmt`; match the lines around you.
- Nothing stubbed, no `todo!()`, no ignored test.
- NEVER run `cargo xtask port-status` without `--test-log`, `baseline/run.ps1` or `tools/wasm/publish-baseline.ps1`.
- Never print environment variables wholesale. No push. No `git stash`. Do not touch `.planning/ui-reviews/`, STATE.md, ROADMAP.md or REQUIREMENTS.md. Give temporary files your own unique names, and delete only files that you created.
- Conventional Commits, each ending with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
</context>

<tasks>

<task type="tracer" tdd="true">
  <name>Task 1: CommandBar children, from the model source through the generator to drawn buttons in both builds</name>
  <files>api/sources/overrides.json, api/model/ids.lock, api/model/uno-api.json, bindings/c/uno.h, crates/uno-meta/src/generated.rs, crates/uno-meta/tests/meta.rs, crates/uno-xaml/tests/loader.rs, crates/uno-xamlc/tests/parity.rs, crates/uno-xamlc/tests/fixtures/parity/ContentCollections.xaml, crates/uno-xamlc/tests/generated/parity, crates/uno-theme-fluent/tests/commands_fluent.rs, crates/uno-theme-fluent/tests/command_bar_overflow.rs</files>
  <read_first>
    - api/sources/overrides.json 1586-1610 (a present set_content_property patch and its reason) and the end of the file
    - crates/uno-xaml/tests/loader.rs 342-375 (menu_flyout_and_split_view_take_bare_children)
    - crates/uno-xamlc/tests/parity.rs 74-160 (both, named, show), 264-299 and 350-440
    - crates/uno-xamlc/tests/build_modes.rs 30-50 (render of a page to pixels with the dev-dependencies that are there)
    - crates/uno-theme-fluent/tests/commands_fluent.rs 1-110
    - CommandBarIntegrationTests.cs 385-416 in Uno, below src/Uno.UI.RuntimeTests/IntegrationTests/dxaml/controls/commandbar
  </read_first>
  <behavior>
    Loader, command_bar_overflow.rs, whose header already names CommandBarIntegrationTests.cs:
    - The parser half of the upstream test CanAddToAndRemoveFromCommandCollections (385-416): two direct children and two in SecondaryCommands give 2 and 2, in order, with types and labels as upstream.
    - One direct child, on the present page of page_with: PrimaryCommands has one item and Content is null.
    Loader, commands_fluent.rs, with the shipped theme:
    - A `<CommandBar.Content>` TextBlock with an AppBarButton, an AppBarSeparator and an AppBarToggleButton as direct children: Content is the TextBlock, PrimaryCommands has three items. The buttons are drawn, by the helper `draws`, and lie inside the bar and right of the content.
    Loader, loader.rs: `<IconSourceElement><SymbolIconSource/></IconSourceElement>` sets IconSource; text inside MenuFlyoutItem, ToggleMenuFlyoutItem and RadioMenuFlyoutItem sets Text.
    Compiler, parity.rs: a table test beside items_that_a_property_cannot_take_stop_the_build that compiles bodies in memory and expects success, with one row for each form above.
    Model, meta.rs, content_property_is_declared_per_type_and_collections_are_flagged: CommandBar, IconSourceElement and MenuFlyoutItem declare their content property; ToggleMenuFlyoutItem declares none and inherits it.
    After GREEN, parity.rs: the page ContentCollections.xaml with a named CommandBar like the third row gives the same content, commands and window pixels in both builds, and the box of a button is not empty.
  </behavior>
  <action>
    RED: write the loader, the in-memory compiler and the model tests. Run them and check that they fail with the messages of the table in the context, not because of a helper. Note the messages for the SUMMARY. Commit as test(261227-vgf).

    GREEN: append three set_content_property patches to overrides.json: CommandBar with PrimaryCommands, IconSourceElement with IconSource, MenuFlyoutItem with Text. Write each reason like the present ones, with the file and line of the attribute named in the context. Keep the formatting of the file, so that the diff shows only the new patches.
    Run cargo run -p api-gen -- generate. Check that ids.lock did not change in this step.

    Then add ContentCollections.xaml to the parity fixtures with the CommandBar, run cargo xtask xaml-gen, and add the test with both(). Render inside the read closure as build_modes.rs does, at a fixed size, and return the pixels of the parts that matter beside the counts and types. Use the dev-dependencies that uno-xamlc has; add none.

    Commit the sources and the generated files together.
  </action>
  <verify>
    <automated>cargo run -p api-gen -- check && cargo xtask xaml-check && cargo xtask capi-header-check</automated>
    <automated>cargo test -p api-gen -p uno-meta -p uno-xaml -p uno-xamlc --no-fail-fast</automated>
    <automated>for f in "" "--features compiled"; do cargo test -p uno-theme-fluent $f --test commands_fluent --test command_bar_overflow --test flyout_pages || exit 1; done</automated>
    <automated>git diff --quiet 3619d042 -- api/model/ids.lock Cargo.lock</automated>
  </verify>
  <done>
    Each row of the behaviour passes in both builds, and failed before. Direct children of a CommandBar are its primary commands and are drawn. No ID changed.
  </done>
</task>

<task type="auto" tdd="true">
  <name>Task 2: Stops of a RadialGradientBrush and the children of geometries</name>
  <files>api/sources/overrides.json, tools/api-gen/src/lib.rs, api/model/ids.lock, api/model/uno-api.json, bindings/c/uno.h, crates/uno-meta/src/generated.rs, crates/uno-meta/tests/meta.rs, crates/uno-element/src/radial_gradient_brush.rs, crates/uno-xaml/src/object_writer.rs, crates/uno-xaml/tests/loader.rs, crates/uno-xamlc/tests/parity.rs, crates/uno-xamlc/tests/fixtures/parity/ContentCollections.xaml, crates/uno-xamlc/tests/generated/parity</files>
  <read_first>
    - tools/api-gen/src/lib.rs 55-71
    - crates/uno-element/src/radial_gradient_brush.rs, whole file
    - crates/uno-element/src/geometry.rs 520-610 (accepts, append)
    - crates/uno-xaml/src/object_writer.rs 1060-1160
    - crates/uno-element/src/commands/command_bar.rs 260-290 (the pattern of the hook)
    - src/SourceGenerators/XamlGenerationTests/PathTest.xaml 26-79 in Uno
    - src/controls/dev/RadialGradientBrush/TestUI/RadialGradientBrushPage.xaml 15-19 and 49-60 in WinUI
  </read_first>
  <behavior>
    Loader, loader.rs, each also as a row of the in-memory compiler table:
    - RadialGradientBrush with the three stops of the WinUI page as direct children, and with a GradientStops property element: the stops are in `RadialGradientBrush::gradient_stops`, in order, with colour and offset.
    - The geometry forms of the upstream PathTest.xaml: a GeometryGroup with a PathGeometry, a LineGeometry and an EllipseGeometry as direct children; PathGeometry.Figures with two PathFigures; PathGeometry.Figures with an explicit PathFigureCollection and PathSegmentCollection around an ArcSegment. Counts and types are right at each level. The TemplateBindings of that page stand outside a template, so leave them out.
    - Polyline.Points, Polygon.Points and PolyLineSegment.Points with Point children; an explicit DoubleCollection in Rectangle.StrokeDashArray.
    Refusals, in items_that_a_property_cannot_take_stop_the_build, which compares position and message of both builds: a Border inside GeometryGroup gives "Children: TypeMismatch"; an explicit GradientStopCollection inside RadialGradientBrush.GradientStops gives a TypeMismatch, because the vector is get-only.
    Model, meta.rs: GradientStops is the content property of RadialGradientBrush, and is flagged as a collection.
    After GREEN, on the page ContentCollections.xaml, equal in both builds and with these pixels:
    - a 100x100 box with a radial fill from red to blue: the centre is red and the middle of an edge is blue, within the tolerance that brushes.rs of uno-element uses
    - a triangle from a PathGeometry of LineSegments, one from a PolyLineSegment and a Polygon: the fill inside, the background outside
    - a GeometryGroup with FillRule EvenOdd around two nested shapes: the hole shows the background
  </behavior>
  <action>
    RED first, and commit. Follow decision 6: the tests compile before the property exists.

    GREEN:
    (1) In the RadialGradientBrush value of overrides.json add content_property GradientStops and the property GradientStops of decision 2. Change the reason: GradientStops is modelled as the get-only property of the IDL and is no dependency property; InterpolationSpace stays not modelled.
    (2) collection_flag in api-gen also accepts Windows.Foundation.Collections.IObservableVector. Change the doc comment above it to say so.
    (3) Run cargo run -p api-gen -- generate. In ids.lock exactly one line is new and no line is gone.
    (4) Give RADIAL_GRADIENT_BRUSH_VTABLE a default_value hook that returns the collection of the brush for that property, and None for any other. Change the sentence about GradientStops in the header comment of the file.
    (5) In add_to_collection add one arm for TYPE_PATHFIGURECOLLECTION, TYPE_PATHSEGMENTCOLLECTION, TYPE_GEOMETRYCOLLECTION, TYPE_POINTCOLLECTION and TYPE_DOUBLECOLLECTION that calls GeometryCollections::append. Put it where the match on the type stays exact, before the general DependencyObjectCollection arm.
    (6) Extend the fixture page, run cargo xtask xaml-gen, and extend the parity test.
  </action>
  <verify>
    <automated>cargo run -p api-gen -- check && cargo xtask xaml-check && cargo xtask capi-header-check</automated>
    <automated>cargo test -p api-gen -p uno-meta -p uno-xaml -p uno-xamlc --no-fail-fast</automated>
    <automated>cargo test -p uno-element --test brushes --test shapes --test image</automated>
    <automated>test "$(git diff --numstat 3619d042 -- api/model/ids.lock)" = "$(printf '1\t0\tapi/model/ids.lock')"</automated>
  </verify>
  <done>
    Every row passes in both builds and failed before. The pixels show the stops, the figures and the hole. One ID is new, and none changed.
  </done>
</task>

<task type="auto" tdd="true">
  <name>Task 3: Nested navigation items, the records, and every check that CI runs</name>
  <files>crates/uno-element/src/navigation/navigation_view_item.rs, crates/uno-theme-fluent/tests/navigation_fluent.rs, crates/uno-xamlc/tests/parity.rs, crates/uno-xamlc/tests/fixtures/parity/ContentCollections.xaml, crates/uno-xamlc/tests/generated/parity, tracking/deviations/09-11-compiler-constructs.md, tracking/deviations/261227-vgf-xaml-content-and-collections.md, .planning/phases/11-popup-event-and-lost-edit-fixes/deferred-items.md</files>
  <read_first>
    - crates/uno-element/src/navigation/navigation_view.rs 535-548 (the pattern) and navigation_view_item.rs 115-235
    - crates/uno-theme-fluent/tests/navigation_fluent.rs 825-850 and 2571-2608 (a_click_on_a_child_invokes_and_selects_it)
    - src/controls/dev/NavigationView/TestUI/Hierarchical/HierarchicalNavigationViewMarkup.xaml, the NavigationView and its MenuItems, in WinUI
    - tracking/deviations/09-11-compiler-constructs.md line 36
  </read_first>
  <behavior>
    Loader, navigation_fluent.rs, with the shipped theme:
    - The markup of HierarchicalNavigationViewMarkup.xaml, from the NavigationView down to the end of its MenuItems, without the event handlers and the x:Bind: the MenuItems of each item have the counts and names of the page, three levels deep, with separators and headers.
    - A click on a parent expands it. Its children are laid out below it with a size, and are drawn. A click on a child selects it: ItemInvoked and SelectionChanged once each.
    - The sibling lists that work today stay working: NavigationView.MenuItems and FooterMenuItems in the same markup.
    Compiler, parity.rs: a row of the in-memory table; and on ContentCollections.xaml a NavigationView whose parent item has IsExpanded set gives the same tree of children in both builds.
  </behavior>
  <action>
    RED first, and commit.

    GREEN: in item_default_value add the arm for PROP_NAVIGATIONVIEWITEM_MENUITEMS that returns NavigationViewItem::menu_items of the object, and use the object parameter. Say in the doc comment why, as navigation_view.rs does. Extend the fixture page and run cargo xtask xaml-gen.

    Present test: the first row of items_that_a_property_cannot_take_stop_the_build pins the defect W9. Replace it by ListView.GroupStyle with a GroupStyle, on the same lines, which still gives "the property has no collection to add to". Do not use CommandBarFlyout there: 261227-vgp may fill that gap. Say in the commit message that the row held the defect. In 09-11-compiler-constructs.md line 36 replace NavigationViewItem.MenuItems by the same example.

    New record 261227-vgf-xaml-content-and-collections.md in the format of the README, one entry for each point that is true at the end:
    - CommandBar.PrimaryCommands takes any DependencyObject, so a TextBlock directly inside a CommandBar loads and is laid out among the commands. WinUI refuses it (src/dxaml/xcp/dxaml/lib/CommandBarElementCollection_Partial.cpp, ValidateItem, 160). It was so before for the property element.
    - NavigationViewItem.MenuItems takes any value, as in NavigationView.MenuItems.
    - The content properties of Hub, HubSection and AnimatedIcon are not modelled.
    Add what else you found, and leave out what turned out not to differ.

    Deferred rows: change the row "261227-pyl | The XAML loader cannot fill NavigationViewItem.MenuItems" to say that quick task 261227-vgf fixed it, in both builds. Add rows for the points under "Not in this plan" in the context, and one for the extractor, which drops every content property, so that the patches must be kept by hand.

    Then run the checks below. They are the ones CI runs. The slow test, clippy and size commands are independent, so run them side by side. Two cargo commands in one target directory wait for each other: give a parallel one its own CARGO_TARGET_DIR, for that command only. The C gates and cargo xtask size must run without it, because they read target below the repository root.
  </action>
  <verify>
    <automated>cargo run -p api-gen -- check && for c in xaml-check xaml-strict stub-gate skia-gate core-purity "corpus-unknowns --check" "template-contract --check" capi-header-check capi-harness capi-readiness-gate; do cargo xtask $c || exit 1; done</automated>
    <automated>mkdir -p target && set -o pipefail && cargo test --workspace --no-fail-fast 2>&1 | tee target/test.log && cargo xtask port-status --check --test-log target/test.log --closed-phase phase1 --closed-phase phase2 --closed-phase phase3 --closed-phase phase4 --closed-phase phase5 --closed-phase phase6 --closed-phase phase7 --closed-phase phase8 --closed-phase phase9</automated>
    <automated>cargo test -p uno-theme-fluent --features compiled --no-fail-fast</automated>
    <automated>cargo test -p catalog --test catalog_a11y --test catalog_pages --test catalog_live_win32 --test catalog_focus --test goldens_catalog && cargo test -p catalog --features compiled --test goldens_catalog --test compiled_theme_flip --test compiled_reachability --test compiled_popups</automated>
    <automated>cargo test -p uno-host-headless --tests -- golden && cargo test -p hello --test combined -- golden</automated>
    <automated>cargo clippy --workspace --all-targets -- -D warnings && cargo clippy -p uno-theme-fluent -p catalog --features uno-theme-fluent/compiled,catalog/compiled --all-targets -- -D warnings</automated>
    <automated>cargo xtask size && cargo xtask size-report --check</automated>
    <automated>test -z "$(git diff --name-only 3619d042 -- '*.png' '*.toml' Cargo.lock baseline tracking/xaml-unknowns-baseline.txt tracking/events-not-raised.txt tracking/upstream-tests crates/uno-theme-fluent/tests/contract crates/uno-element/src/text_editing apps)"</automated>
  </verify>
  <done>
    All checks pass. Nested items from XAML expand on a click and can be selected, in both builds the tree is the same. The records say what is true now.
  </done>
</task>

</tasks>

<threat_model>
## Trust Boundaries

| Boundary | Description |
|----------|-------------|
| XAML text -> object graph | the loader takes XAML from files and strings, also with `ParseOptions::untrusted()` |
| C and C# hosts -> property API | GradientStops becomes readable and addressable by ID through the C ABI |

## STRIDE Threat Register

| Threat ID | Category | Component | Severity | Disposition | Mitigation Plan |
|-----------|----------|-----------|----------|-------------|-----------------|
| T-vgf-01 | Tampering | `add_to_collection`: XAML puts an object of the wrong type into a geometry collection, and painting reads it | medium | mitigate | `GeometryCollections::append` checks the type and returns TypeMismatch; the refusal rows of Task 2 test it in both builds |
| T-vgf-02 | Tampering | a write to the get-only GradientStops from XAML or the ABI replaces the collection of the brush | medium | mitigate | the property has the flag `read_only`; Task 2 tests that an explicit collection is refused |
| T-vgf-03 | Tampering | a changed ID breaks hosts that were built against the old header | high | mitigate | IDs are append-only; the check on `ids.lock` in Task 2, `api-gen check` and the header check; the fingerprint changes, so a host sees the new model |
| T-vgf-04 | Denial of service | deeply nested geometry groups or menu items in XAML | low | accept | nested panels cost the same today; the plan adds no recursion of its own |
| T-vgf-SC | Tampering | npm/pip/cargo installs | high | mitigate | no package is added; the last check of Task 3 fails when `Cargo.lock` or a `.toml` file changes |
</threat_model>

<verification>
- The new tests of each task failed before its change, with the messages in the table. The SUMMARY holds them.
- All commands in the `<verify>` blocks pass.
- `git diff --name-only 3619d042` shows only the files in `files_modified`, the documents of other merged quick tasks and the files of this one.
</verification>

<success_criteria>
- Every row of the reproduction table loads and compiles, and the content is drawn or usable.
- Loader and compiler agree on the tree and the pixels of ContentCollections.xaml.
- Existing IDs are stable, and the C header and all generated files are in sync with the sources.
- No golden, allow list, policy, threshold or size budget changed.
</success_criteria>

<output>
Create `.planning/quick/261227-vgf-fix-audit-blockers-in-xaml-commandbar-co/261227-vgf-SUMMARY.md` when done. It holds: the messages of the failing tests, the old and the new ABI fingerprint and the new ID, the list of ported upstream tests, the result of the golden and size checks, open points for the owner (content properties in the extractor, string forms of points and dashes, GroupStyle, the content check of CommandBar), and "## Self-Check: PASSED" only when every check passed.
</output>

kind: catalog-data
files: apps/catalog/pages/Lists.xaml, apps/catalog/src/pages.rs, tools/oracles/uno-capture/Scenes/CatalogScene.cs
upstream: uno@2644c82a6f src/Uno.UI/UI/Xaml/Controls/ListViewBase/VirtualizingPanelLayout.managed.cs

## Grouped data on Lists

The page declares the grouped CollectionViewSource under the name `GroupedSource`,
the `FoodGroupStyle` resource with a header template bound to `Name`, and
`GroupedListView`. Plain WinUI XAML needs code behind to supply a collection of
groups. The catalog's `populate_grouped_list` and the oracle's `CatalogScene.Build`
read the same resources before layout. Each sets the source's items path to
`Items`, assigns the source, adds the group style and assigns the view to the list.
Rust registers two properties on a catalog-only data type. C# uses a record with
the same properties. Neither path modifies visual state or draws the groups itself.

| Name | Items in order |
| --- | --- |
| Fruits | Apple, Pear |
| Vegetables | Carrot, Pea |
| Grains | Rice, Oats |

The shell and the headless candidate renderer both call `pages::load_into`.
Removing the sample requires removing its XAML and the two initialization hooks.

## Oracle limitation

The pinned Uno managed virtualizing layout at lines 187, 357 and 685 still
defers group header generation. The oracle rejects an ungrouped ListView or
a view without exactly three groups. Each of the five genuine Uno captures
reports three groups and six realized items but zero realized ListViewHeaderItems.
The Rust panel realizes all three headers. This shifts item positions and,
in high contrast, the rectangles behind them. The references retain the Uno
output and empty exclusion lists. See the 08-47 golden hand-off for the comparisons.

evidence: crates/uno-element/tests/collections.rs grouped_list_view_realizes_a_header_per_group, crates/uno-element/tests/virtualizing_panels.rs group_header_sticks_while_scrolling, tests/golden/catalog-lists-*.json

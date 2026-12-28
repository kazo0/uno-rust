kind: behaviour
files: crates/uno-element/src/navigation/navigation_view_item.rs, crates/uno-element/src/navigation/navigation_view_item_presenter.rs
upstream: winui@14364e6c src/controls/dev/NavigationView/NavigationViewItemPresenter.cpp:134
reason: A click on the expand arrow raises ItemInvoked and selects the item as well as opening it, as a click on the rest of the item does. WinUI handles PointerPressed and PointerReleased on the arrow, so only the expansion changes. The port has no pointer handlers on the arrow.
evidence: a temporary test in apps/catalog/tests/top_navigation.rs, since deleted: one click on the arrow opened the item, raised ItemInvoked once and selected the item

kind: behaviour
files: crates/uno-xaml/src/object_writer.rs, crates/uno-xamlc/src/emit/object.rs
upstream: winui@14364e6c src/dxaml/xcp/core/Parser/ObjectWriterErrorService.cpp:243, uno@2644c82a6f src/SourceGenerators/Uno.UI.SourceGenerators.Tests/XamlCodeGeneratorTests/Given_Grid.cs:12
reason: An attribute and a property element for the same member are both taken: the definitions of a Grid add up, and for a single value the later one wins. WinUI (AG_E_PARSER2_OW_DUPLICATE_MEMBER) and Uno report an error. This holds for every property and is older than quick task 261228-g48.
evidence: a temporary test in crates/uno-xaml/tests/loader.rs, since deleted: a Border with Width="5" and `<Border.Width>7</Border.Width>` is 7 wide, and a Grid with ColumnDefinitions="*,Auto" and one ColumnDefinition in a property element has three columns

kind: default-value
files: crates/uno-element/src/shapes/shape.rs
upstream: winui@14364e6c src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model/Microsoft.UI.Xaml.Shapes.cs:99
reason: Reading an unset Shape.StrokeDashArray from Rust or through the C ABI gives null. WinUI makes an empty collection on demand (IsValueCreatedOnDemand). XAML does not show the difference: the loader makes the collection when `<Rectangle.StrokeDashArray>` holds items.
evidence: crates/uno-xaml/tests/loader.rs stroke_dash_array_takes_items_without_a_collection; `add_item` in crates/uno-xaml/src/object_writer.rs makes the collection because the property reads as null

kind: behaviour
files: crates/uno-types/src/string_conversions.rs
upstream: winui@14364e6c src/dxaml/xcp/components/xstring/StringConversions.cpp:1757
reason: The port refuses a definition list whose last piece is only white space, such as "Auto, ". WinUI trims every piece but the last one, so it does not see that the last one is empty and takes it. A length without a number is an error everywhere else.
evidence: crates/uno-types/tests/converters.rs grid_lengths_from_string_takes_a_list

kind: behaviour
files: crates/uno-element/src/icons/animated_icon.rs
upstream: winui@14364e6c src/controls/dev/AnimatedIcon/AnimatedIcon.cpp:70
reason: The expand arrow does not turn when the item opens. The state of the icon changes from NormalOff to NormalOn, but the rotation is in AnimatedChevronUpDownSmallVisualSource, which is not ported, so the port draws the static glyph U+E70D. See the update of 2026-12-19 in 08-02-checkbox-fluent-style-animated-icon.md.
evidence: apps/catalog/tests/top_navigation.rs the_arrow_of_a_parent_item_is_drawn_and_follows_the_expansion

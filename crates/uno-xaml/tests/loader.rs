//! Loader suite (XAML-04): `XamlReader::load` builds live object graphs from XAML text, and
//! malformed input fails with a positioned error instead of a panic or a half-built tree.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/Parser/ObjectWriter.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml/FrameworkElementTests/Given_FindName.cs

use std::ffi::c_void;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Border, ContentRoot, FocusState, FrameworkElement, GeometryCollections, GradientStopCollection, Grid, IconElement, ItemCollection, ItemsControl, MenuFlyout, MenuFlyoutItem, MenuFlyoutSubItem,
    Panel, RadialGradientBrush, Storyboard, TextBlock, UIElement, UIElementCollection,
};
use uno_element::buttons::HyperlinkButton;
use uno_element::grid_definitions::{ColumnDefinition, ColumnDefinitionCollection, RowDefinition, RowDefinitionCollection};
use uno_element::text_editing::TextBox;
use uno_host::HostCallbacks;
use uno_imaging::{PackagePath, install_package_provider};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, property_by_name, type_info};
use uno_meta::tables::{
    PROP_APPBARBUTTON_ICON, PROP_BORDER_BACKGROUND, PROP_BUTTON_FLYOUT, PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_GRID_ROWDEFINITIONS, PROP_ICONSOURCEELEMENT_ICONSOURCE, PROP_SPLITVIEW_CONTENT, PROP_SYMBOLICON_SYMBOL, PROP_UIELEMENT_CONTEXTFLYOUT, PROP_UIELEMENT_OPACITY, TYPE_ANIMATEDICON, TYPE_BORDER, TYPE_STACKPANEL, TYPE_SYMBOLICON,
    PROP_GEOMETRYGROUP_CHILDREN, PROP_GRADIENTSTOP_COLOR, PROP_GRADIENTSTOP_OFFSET, PROP_PATHFIGURE_SEGMENTS,
    PROP_PATHGEOMETRY_FIGURES, PROP_PATH_DATA, PROP_POLYGON_POINTS, PROP_POLYLINESEGMENT_POINTS, PROP_POLYLINE_POINTS,
    PROP_SHAPE_STROKEDASHARRAY, TYPE_GEOMETRYGROUP, TYPE_PATHFIGURE, TYPE_PATHGEOMETRY, TYPE_SYMBOLICONSOURCE, TYPE_TEXTBLOCK,
};
use uno_props::namescope;
use uno_props::{DependencyObject, PropertyError, SolidColorBrush, StructValue, Value};
use uno_styling::{Application, ResourceDictionary, ResourceKey};
use uno_types::{Color, GridLength, GridUnitType, Point};
use uno_xaml::{XamlError, XamlReader, resolve_uri};

const PRESENTATION: &str = "http://schemas.microsoft.com/winfx/2006/xaml/presentation";
const XAML: &str = "http://schemas.microsoft.com/winfx/2006/xaml";

#[test]
fn tracer_border_with_named_text_block_loads_into_a_live_tree() {
    let xaml = format!(
        r#"<Border xmlns="{PRESENTATION}" xmlns:x="{XAML}" Background="Red"><TextBlock x:Name="label" Text="hi"/></Border>"#
    );
    let root = XamlReader::load(&xaml, None).expect("loads");
    assert_eq!(root.type_index(), TypeIndex(TYPE_BORDER));

    let Value::Object(brush) = root.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) else {
        panic!("Background is a brush object");
    };
    assert_eq!(
        SolidColorBrush::color(&brush),
        Some(Color { a: 0xFF, r: 0xFF, g: 0x00, b: 0x00 })
    );

    let child = Border::child(&root).expect("one child");
    assert_eq!(child.type_index(), TypeIndex(TYPE_TEXTBLOCK));
    assert_eq!(TextBlock::text(&child), Value::Str("hi".into()));

    let found = namescope::find_name(&root, "label").expect("x:Name registered");
    assert!(found.ptr_eq(&child));
}

/// `xaml` with the two namespaces for its `NS`.
fn with_namespaces(xaml: &str) -> String {
    xaml.replace("NS", &format!(r#"xmlns="{PRESENTATION}" xmlns:x="{XAML}""#))
}

fn load(xaml: &str) -> Strong<DependencyObject> {
    XamlReader::load(&with_namespaces(xaml), None).unwrap_or_else(|error| panic!("{error}"))
}

/// The two items of a `MenuFlyout`.
fn menu_items(flyout: &Value) -> [Value; 2] {
    let Value::Object(flyout) = flyout else {
        panic!("no flyout: {flyout:?}");
    };
    let items = MenuFlyout::items(flyout);
    [0, 1].map(|index| ItemCollection::get_at(&items, index).expect("an item"))
}

/// Each of the 16 loads as a timeline, and an element in a Storyboard is still an error.
#[test]
fn a_storyboard_takes_every_theme_animation() {
    let board = |children: &str| {
        let xaml = format!("<Storyboard NS>{children}</Storyboard>");
        XamlReader::load(&with_namespaces(&xaml), None)
    };
    for name in [
        "FadeIn", "FadeOut", "PopIn", "PopOut", "PointerDown", "PointerUp", "Reposition", "DragItem",
        "DragOver", "DrillIn", "DrillOut", "DropTargetItem", "SplitOpen", "SplitClose", "SwipeBack",
        "SwipeHint",
    ] {
        let board = board(&format!("<{name}ThemeAnimation/>")).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(Storyboard::children(&board).len(), 1, "{name}");
    }
    assert!(board("<Border/>").is_err(), "an element is no timeline");
}

/// Success criterion 4 of phase 14: the theme animation of a page runs and moves the visual, not
/// the property of the app.
#[test]
fn a_theme_animation_of_a_page_fades_its_target() {
    let page = load(
        r#"<Grid NS><Grid.Resources>
            <Storyboard x:Key="Out"><FadeOutThemeAnimation TargetName="Part"/></Storyboard>
            <Storyboard x:Key="In"><FadeInThemeAnimation TargetName="Part"/></Storyboard>
        </Grid.Resources><Border x:Name="Part" Width="50" Height="50" Opacity="0.5"/></Grid>"#,
    );
    let part = FrameworkElement::find_name(&page, "Part").expect("Part");
    let Value::Object(resources) = page.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)) else {
        panic!("Grid.Resources");
    };
    let play = |key: &str, start: u64| {
        let Some(Value::Object(board)) = ResourceDictionary::lookup_own(&resources, &ResourceKey::string(key)) else {
            panic!("no Storyboard {key}");
        };
        Storyboard::begin(&board).expect("begin");
        [0, 83, 200].map(|ms| {
            uno_anim::time_manager::tick((start + ms) * 1_000_000);
            assert_eq!(part.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)), Value::F64(0.5), "{key}");
            let hidden = uno_element::theme_layer::opacity_property(&part).expect("a number");
            let Value::F64(hidden) = part.get_value(hidden) else { panic!("a number") };
            hidden
        })
    };
    for (key, start, [first, last]) in [("Out", 1000, [1.0, 0.0]), ("In", 2000, [0.0, 1.0])] {
        let values = play(key, start);
        assert_eq!([values[0], values[2]], [first, last], "{key}");
        assert!((values[1] - 0.5).abs() < 0.01, "{key} at 83 ms: {}", values[1]);
    }
}

/// `SUT.FindName(name)`.
fn find_name(root: &Strong<DependencyObject>, name: &str) -> Value {
    FrameworkElement::find_name(root, name).map_or(Value::Null, Value::Object)
}

/// Upstream builds this tree in code, where Uno's `FindName` looks into the flyouts. Here, as in
/// WinUI, the names belong to the page that declares them.
#[test]
fn when_context_flyout() {
    let grid = load(
        r#"<Grid NS>
            <Grid.ContextFlyout>
                <MenuFlyout><MenuFlyoutItem x:Name="test1"/><MenuFlyoutItem x:Name="test2"/></MenuFlyout>
            </Grid.ContextFlyout>
        </Grid>"#,
    );
    let items = menu_items(&grid.get_value(PropertyIndex(PROP_UIELEMENT_CONTEXTFLYOUT)));
    assert_eq!([find_name(&grid, "test1"), find_name(&grid, "test2")], items);
}

/// Built from markup, see [`when_context_flyout`].
#[test]
fn when_button_flyout() {
    let grid = load(
        r#"<Grid NS>
            <Button>
                <Button.Flyout>
                    <MenuFlyout><MenuFlyoutItem x:Name="test1"/><MenuFlyoutItem x:Name="test2"/></MenuFlyout>
                </Button.Flyout>
            </Button>
        </Grid>"#,
    );
    let children = Panel::children(&grid).expect("children");
    let Ok(Value::Object(button)) = UIElementCollection::get_at(&children, 0) else {
        panic!("no button");
    };
    let items = menu_items(&button.get_value(PropertyIndex(PROP_BUTTON_FLYOUT)));
    assert_eq!([find_name(&grid, "test1"), find_name(&grid, "test2")], items);
}

fn load_error(xaml: &str) -> XamlError {
    XamlReader::load(&with_namespaces(xaml), None)
        .err()
        .expect("load fails")
}

#[test]
fn unknown_root_type_is_a_positioned_error() {
    let error = load_error("<Bogus NS/>");
    assert_eq!((error.position().line, error.position().column), (1, 1), "{error}");
    assert!(error.message().contains("Bogus"), "{error}");
    assert!(error.to_string().starts_with("<string>:1:1:"), "{error}");
}

#[test]
fn unknown_nested_type_is_a_positioned_error() {
    let error = load_error("<StackPanel NS>\n  <TextBlock/>\n  <Bogus/>\n</StackPanel>");
    assert_eq!((error.position().line, error.position().column), (3, 3), "{error}");
}

#[test]
fn unknown_member_is_a_positioned_error() {
    let error = load_error("<Border NS\n  Bogosity=\"1\"/>");
    assert_eq!(error.position().line, 2, "{error}");
    assert!(error.message().contains("Bogosity"), "{error}");
}

/// The theme layer registers its hidden properties on `UIElement` at run time. Their names hold a
/// character that XML does not allow, so no markup reaches them.
#[test]
fn the_hidden_properties_of_the_theme_layer_are_unknown_members() {
    use uno_element::theme_layer::{self, OPACITY_NAME, TRANSFORM_ORIGIN_NAME};
    let border = uno_element::Border::create();
    assert!(theme_layer::opacity_property(&border).is_some());
    assert!(theme_layer::transform_origin_property(&border).is_some());
    for name in [OPACITY_NAME, TRANSFORM_ORIGIN_NAME] {
        assert!(name.contains('\u{1}'));
        for name in [name.to_string(), name.replace('\u{1}', "&#1;"), name.replace('\u{1}', "")] {
            for xaml in [
                format!(r#"<Border NS {name}="0"/>"#),
                format!(r#"<Border NS UIElement.{name}="0"/>"#),
                format!("<Border NS><{name}>0</{name}></Border>"),
                format!("<Border NS><Border.{name}>0</Border.{name}></Border>"),
                format!(r#"<Style NS TargetType="Border"><Setter Property="{name}" Value="0"/></Style>"#),
                format!(r#"<Style NS TargetType="Border"><Setter Property="UIElement.{name}" Value="0"/></Style>"#),
            ] {
                assert!(XamlReader::load(&with_namespaces(&xaml), None).is_err(), "{xaml:?} loads");
            }
        }
    }
}

#[test]
fn value_that_does_not_convert_is_a_positioned_error() {
    let error = load_error(r#"<Border NS Width="wide"/>"#);
    assert!(error.message().contains("wide"), "{error}");
    assert_eq!(error.position().line, 1);
}

#[test]
fn unresolved_static_resource_is_a_markup_extension_error() {
    let error = load_error(r#"<Border NS Background="{StaticResource Missing}"/>"#);
    assert!(matches!(error, XamlError::MarkupExtension { .. }), "{error:?}");
    assert_eq!(error.position().line, 1);
}

#[test]
fn empty_and_malformed_documents_are_errors_not_panics() {
    for text in ["", "   \n  ", "<Border", "<Border/><Border/>", "not xml at all"] {
        let error = XamlReader::load(text, None).err().expect("malformed input fails");
        assert!(error.position().line >= 1 || !error.message().is_empty(), "{text:?}: {error}");
    }
}

#[test]
fn auto_width_and_collections_load() {
    let root = XamlReader::load(
        &format!(
            r#"<Grid xmlns="{PRESENTATION}" Width="Auto"><Grid.RowDefinitions><RowDefinition Height="*"/><RowDefinition Height="Auto"/></Grid.RowDefinitions><StackPanel/><TextBlock>hi</TextBlock></Grid>"#
        ),
        None,
    )
    .expect("loads");
    assert!(matches!(root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)), Value::F64(w) if w.is_nan()));
    let Value::Object(rows) = root.get_value(PropertyIndex(PROP_GRID_ROWDEFINITIONS)) else {
        panic!("RowDefinitions");
    };
    assert_eq!(RowDefinitionCollection::size(&rows), 2);
    let children = Panel::children(&root).expect("children");
    assert_eq!(UIElementCollection::size(&children), 2);
    let Ok(Value::Object(first)) = UIElementCollection::get_at(&children, 0) else {
        panic!("first child");
    };
    assert_eq!(first.type_index(), TypeIndex(TYPE_STACKPANEL));
    let _ = Grid::create();
}

#[test]
fn when_relative_path_with_leading_slash_from_non_root() {
    // Uno `XamlFilePathHelper.ResolveAbsoluteSource`, on package URIs.
    let with_slash = resolve_uri(Some("ms-appx:///Dictionaries/App.xaml"), "/App/Xaml/Test_Dictionary.xaml");
    let without_slash = resolve_uri(Some("ms-appx:///Dictionaries/App.xaml"), "App/Xaml/Test_Dictionary.xaml");
    assert_eq!(with_slash, "ms-appx:///App/Xaml/Test_Dictionary.xaml");
    assert_eq!(without_slash, "ms-appx:///Dictionaries/App/Xaml/Test_Dictionary.xaml");
}

#[test]
fn when_relative_path_with_leading_slash_from_root() {
    let with_slash = resolve_uri(Some("ms-appx:///App.xaml"), "/App/Xaml/Test_Dictionary.xaml");
    let without_slash = resolve_uri(Some("ms-appx:///App.xaml"), "App/Xaml/Test_Dictionary.xaml");
    assert_eq!(without_slash, with_slash);
}

fn package(_ctx: *mut c_void, path: &PackagePath) -> Option<&'static str> {
    match path.as_str() {
        "Pages/Main.xaml" => Some(
            r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><Border.Resources><ResourceDictionary Source="Shared.xaml"/></Border.Resources><TextBlock Text="{StaticResource Greeting}"/></Border>"#,
        ),
        "Pages/Shared.xaml" => Some(
            r#"<ResourceDictionary xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml"><x:String x:Key="Greeting">hello</x:String></ResourceDictionary>"#,
        ),
        "Pages/Escape.xaml" => Some(
            r#"<Border xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"><Border.Resources><ResourceDictionary Source="../Secret.xaml"/></Border.Resources></Border>"#,
        ),
        "Pages/Panel.xaml" => Some(
            r#"<StackPanel xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Width="12"><TextBlock/></StackPanel>"#,
        ),
        _ => None,
    }
}

#[test]
fn relative_source_resolves_against_the_document_uri() {
    install_package_provider(std::ptr::null_mut(), package);
    let root = XamlReader::load_from_uri("ms-appx:///Pages/Main.xaml").expect("loads");
    let text = Border::child(&root).expect("child");
    assert_eq!(TextBlock::text(&text), Value::Str("hello".into()));
}

#[test]
fn traversal_in_a_relative_source_is_refused() {
    install_package_provider(std::ptr::null_mut(), package);
    let error = XamlReader::load_from_uri("ms-appx:///Pages/Escape.xaml").err().expect("refused");
    assert!(error.message().contains(".."), "{error}");
}

#[test]
fn load_component_into_populates_the_existing_object() {
    install_package_provider(std::ptr::null_mut(), package);
    uno_xaml::install_styling_loader();
    let panel = uno_element::stack_panel::StackPanel::create();
    Application::load_component_into(&panel, "ms-appx:///Pages/Panel.xaml").expect("loads into");
    assert_eq!(panel.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)), Value::F64(12.0));
    let border = Border::create();
    assert!(Application::load_component_into(&border, "ms-appx:///Pages/Panel.xaml").is_err(), "type mismatch");
}

#[test]
fn dynamic_type_registered_at_runtime_resolves_by_name() {
    let fancy = register_type("LoaderTests.Controls.FancyBorder", TypeIndex(TYPE_BORDER)).expect("registers");
    let root = XamlReader::load(
        &format!(
            r#"<StackPanel xmlns="{PRESENTATION}" xmlns:x="{XAML}" xmlns:local="using:LoaderTests.Controls"><local:FancyBorder x:Name="Fancy" Background="Red"/><Border Tag="{{x:Type local:FancyBorder}}"/></StackPanel>"#
        ),
        None,
    )
    .expect("loads");
    let element = namescope::find_name(&root, "Fancy").expect("named");
    assert_eq!(element.type_index(), fancy);
    assert!(matches!(element.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)), Value::Object(_)));
}

#[test]
fn when_early_items() {
    // Uno `Given_ItemsControl.When_EarlyItems`: an item declared on the ItemsControl is
    // findable by name. Declared in XAML, its x:Name registers in the loader's namescope.
    let root = XamlReader::load(
        &format!(r#"<ItemsControl xmlns="{PRESENTATION}" xmlns:x="{XAML}"><Border x:Name="b1"/></ItemsControl>"#),
        None,
    )
    .expect("loads");
    let items = ItemsControl::items(&root);
    assert_eq!(ItemCollection::size(&items), 1);
    let Ok(Value::Object(item)) = ItemCollection::get_at(&items, 0) else {
        panic!("one item");
    };
    let found = namescope::find_name(&root, "b1").expect("FindName(\"b1\")");
    assert!(found.ptr_eq(&item));
}

/// An `AnimatedIcon` with a `FallbackIconSource` loads as a real `AnimatedIcon` and shows the
/// `SymbolIcon` the source builds (quick task 261219-oaa).
#[test]
fn animated_icon_with_fallback_icon_source_loads_its_symbol_icon() {
    let xaml = format!(
        r#"<AnimatedIcon xmlns="{PRESENTATION}" xmlns:x="{XAML}"><AnimatedIcon.FallbackIconSource><SymbolIconSource Symbol="Accept"/></AnimatedIcon.FallbackIconSource></AnimatedIcon>"#
    );
    let root = XamlReader::load(&xaml, None).expect("loads");
    assert_eq!(root.type_index(), TypeIndex(TYPE_ANIMATEDICON));
    let child = IconElement::child(&root).expect("SymbolIcon fallback");
    assert_eq!(child.type_index(), TypeIndex(TYPE_SYMBOLICON));
    assert_eq!(
        child.get_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL)),
        Value::Enum(57611),
        "Symbol.Accept"
    );
}

/// `Icon="Add"` on an `IconElement`-typed property builds a `SymbolIcon` (`CIconElement::Create`,
/// icon.cpp:21-36), as WinUI's XAML parser does for `<AppBarButton Icon="Add"/>`.
#[test]
fn icon_attribute_builds_symbol_icon() {
    let root = XamlReader::load(&format!(r#"<AppBarButton xmlns="{PRESENTATION}" Icon="Add" Label="Add"/>"#), None)
        .expect("loads");
    let Value::Object(icon) = root.get_value(PropertyIndex(PROP_APPBARBUTTON_ICON)) else {
        panic!("Icon is an object");
    };
    assert_eq!(icon.type_index(), TypeIndex(TYPE_SYMBOLICON));
    assert_eq!(icon.get_value(PropertyIndex(PROP_SYMBOLICON_SYMBOL)), Value::Enum(57609), "Symbol.Add");
}

#[test]
fn invalid_symbol_name_is_a_load_error() {
    let error = load_error("<AppBarButton NS\n  Icon=\"NotASymbol\"/>");
    assert_eq!(error.position().line, 2, "{error}");
    assert!(error.message().contains("NotASymbol"), "{error}");
}

/// `NavigateUri="https://..."` converts to a `Windows.Foundation.Uri`; a relative or malformed
/// string is a positioned load error (no base URI to resolve against).
#[test]
fn uri_attribute_converts() {
    let root = XamlReader::load(
        &format!(r#"<HyperlinkButton xmlns="{PRESENTATION}" NavigateUri="https://platform.uno/" Content="Uno"/>"#),
        None,
    )
    .expect("loads");
    let uri = HyperlinkButton::navigate_uri(&root).expect("NavigateUri set");
    assert_eq!((uri.scheme(), uri.host()), ("https", "platform.uno"));
    assert_eq!(uri.to_string(), "https://platform.uno/");

    for bad in ["not a uri", "relative/path"] {
        let error = load_error(&format!("<HyperlinkButton NS\n  NavigateUri=\"{bad}\"/>"));
        assert_eq!(error.position().line, 2, "{error}");
        assert!(error.message().contains(bad), "{error}");
    }
}

/// `[ContentProperty("Items")]` on MenuFlyout and MenuFlyoutSubItem and
/// `[ContentProperty("Content")]` on SplitView (XamlOM, Modules/Controls/MenuFlyout.cs:178,248 and
/// SplitView/SplitView.cs:44): bare children load without a property element.
#[test]
fn menu_flyout_and_split_view_take_bare_children() {
    let root = XamlReader::load(
        &format!(
            r#"<StackPanel xmlns="{PRESENTATION}" xmlns:x="{XAML}">
                 <Button Content="Menu"><Button.Flyout><MenuFlyout x:Name="Menu">
                   <MenuFlyoutItem Text="Open"/>
                   <MenuFlyoutSubItem x:Name="Sub" Text="More"><MenuFlyoutItem Text="A"/><MenuFlyoutItem Text="B"/></MenuFlyoutSubItem>
                 </MenuFlyout></Button.Flyout></Button>
                 <SplitView x:Name="Split"><SplitView.Pane><TextBlock Text="Pane"/></SplitView.Pane><TextBlock x:Name="Body" Text="Content"/></SplitView>
               </StackPanel>"#
        ),
        None,
    )
    .expect("loads");
    let menu = namescope::find_name(&root, "Menu").expect("MenuFlyout");
    assert_eq!(ItemCollection::size(&MenuFlyout::items(&menu)), 2);
    let sub = namescope::find_name(&root, "Sub").expect("MenuFlyoutSubItem");
    assert_eq!(ItemCollection::size(&MenuFlyoutSubItem::items(&sub)), 2);
    let split = namescope::find_name(&root, "Split").expect("SplitView");
    let body = namescope::find_name(&root, "Body").expect("content");
    let Value::Object(content) = split.get_value(PropertyIndex(PROP_SPLITVIEW_CONTENT)) else {
        panic!("SplitView.Content is the bare child");
    };
    assert!(content.ptr_eq(&body));
}

/// The object in `property` of `object`.
fn object_in(object: &DependencyObject, property: u32) -> Strong<DependencyObject> {
    match object.get_value(PropertyIndex(property)) {
        Value::Object(value) => value,
        other => panic!("no object: {other:?}"),
    }
}

/// `[ContentProperty("IconSource")]` (XamlOM, Modules/Controls/IconSource.cs:90).
#[test]
fn icon_source_element_takes_its_source_as_content() {
    let icon = load(r#"<IconSourceElement NS><SymbolIconSource Symbol="Add"/></IconSourceElement>"#);
    assert_eq!(object_in(&icon, PROP_ICONSOURCEELEMENT_ICONSOURCE).type_index(), TypeIndex(TYPE_SYMBOLICONSOURCE));
}

/// `[ContentProperty("Text")]` on MenuFlyoutItem (XamlOM, Modules/Controls/MenuFlyout.cs:122),
/// which the other two inherit.
#[test]
fn menu_flyout_items_take_text_as_content() {
    let texts = ["MenuFlyoutItem", "ToggleMenuFlyoutItem", "RadioMenuFlyoutItem"].map(|name| {
        let item = XamlReader::load(&with_namespaces(&format!("<{name} NS>Open</{name}>")), None);
        item.map(|item| MenuFlyoutItem::text(&item)).map_err(|error| error.to_string())
    });
    assert_eq!(texts, [(); 3].map(|()| Ok("Open".to_owned())));
}

/// The colours and offsets of the stops of a RadialGradientBrush.
fn radial_stops(brush: &DependencyObject) -> Vec<(Value, Value)> {
    let stops = GradientStopCollection::items(&RadialGradientBrush::gradient_stops(brush));
    let value = |stop: &DependencyObject, property| stop.get_value(PropertyIndex(property));
    stops.iter().map(|stop| (value(stop, PROP_GRADIENTSTOP_COLOR), value(stop, PROP_GRADIENTSTOP_OFFSET))).collect()
}

/// The three stops of winui@14364e6c src/controls/dev/RadialGradientBrush/TestUI/RadialGradientBrushPage.xaml:15-19.
const RADIAL_STOPS: &str = r#"<GradientStop Color="Red" Offset="0" />
    <GradientStop Color="Green" Offset="0.5" />
    <GradientStop Color="Blue" Offset="1" />"#;

fn check_radial_stops(brush: &DependencyObject) {
    let color = |r, g, b| Value::Struct(StructValue::Color(Color { a: 0xFF, r, g, b }));
    let expected = [(color(255, 0, 0), 0.0), (color(0, 128, 0), 0.5), (color(0, 0, 255), 1.0)];
    assert_eq!(radial_stops(brush), expected.map(|(color, offset)| (color, Value::F64(offset))));
}

#[test]
fn radial_gradient_brush_takes_its_stops_as_content() {
    check_radial_stops(&load(&format!(r#"<RadialGradientBrush NS FallbackColor="Orange">{RADIAL_STOPS}</RadialGradientBrush>"#)));
}

#[test]
fn radial_gradient_brush_takes_its_stops_in_a_property_element() {
    check_radial_stops(&load(&format!(
        "<RadialGradientBrush NS><RadialGradientBrush.GradientStops>{RADIAL_STOPS}</RadialGradientBrush.GradientStops></RadialGradientBrush>"
    )));
}

/// T-vgf-02: the vector is get-only (RadialGradientBrush.idl).
#[test]
fn the_stops_of_a_radial_gradient_brush_cannot_be_replaced() {
    let brush = RadialGradientBrush::create();
    let stops = RadialGradientBrush::gradient_stops(&brush);
    let property = property_by_name(brush.type_index(), "GradientStops").expect("GradientStops");
    assert_eq!(brush.get_value(property), Value::Object(stops.clone()));
    let other = Value::Object(GradientStopCollection::create());
    assert_eq!(brush.set_value(property, other), Err(PropertyError::ReadOnly));
    assert!(RadialGradientBrush::gradient_stops(&brush).ptr_eq(&stops));
}

/// The type of a geometry, a figure or a segment, with what it holds.
fn outline(object: &Strong<DependencyObject>) -> String {
    let name = type_info(object.type_index()).expect("a type").name().rsplit('.').next().expect("a name").to_owned();
    let children = match object.type_index().0 {
        TYPE_GEOMETRYGROUP => PROP_GEOMETRYGROUP_CHILDREN,
        TYPE_PATHGEOMETRY => PROP_PATHGEOMETRY_FIGURES,
        TYPE_PATHFIGURE => PROP_PATHFIGURE_SEGMENTS,
        _ => return name,
    };
    let children = GeometryCollections::objects(&object_in(object, children));
    format!("{name}[{}]", children.iter().map(outline).collect::<Vec<_>>().join(", "))
}

/// The three Path.Data below are those of uno@2644c82a6f
/// src/SourceGenerators/XamlGenerationTests/PathTest.xaml:26-81, without the TemplateBindings,
/// which stand outside a template there.
#[test]
fn geometry_group_takes_geometries_as_content() {
    let path = load(
        r#"<Path NS x:Name="PART_Path">
            <Path.Data>
                <GeometryGroup>
                    <PathGeometry>
                        <PathFigure x:Name="PART_ArrowHead" IsClosed="True">
                            <LineSegment x:Name="PART_ArrowBottom" />
                            <LineSegment x:Name="PART_ArrowTop" />
                        </PathFigure>
                    </PathGeometry>
                    <LineGeometry x:Name="PART_ArrowShaft" />
                    <EllipseGeometry x:Name="PART_ArrowTail" RadiusX="2" RadiusY="2" />
                </GeometryGroup>
            </Path.Data>
        </Path>"#,
    );
    let data = object_in(&path, PROP_PATH_DATA);
    assert_eq!(
        outline(&data),
        "GeometryGroup[PathGeometry[PathFigure[LineSegment, LineSegment]], LineGeometry, EllipseGeometry]"
    );
}

#[test]
fn path_geometry_takes_figures_in_a_property_element() {
    let path = load(
        r#"<Path NS x:Name="PART_Path2">
            <Path.Data>
                <PathGeometry>
                    <PathGeometry.Figures>
                        <PathFigure x:Name="PART_Figure2" />
                        <PathFigure x:Name="PART_Figure3" />
                    </PathGeometry.Figures>
                </PathGeometry>
            </Path.Data>
        </Path>"#,
    );
    assert_eq!(outline(&object_in(&path, PROP_PATH_DATA)), "PathGeometry[PathFigure[], PathFigure[]]");
}

#[test]
fn path_geometry_takes_explicit_collections() {
    let path = load(
        r#"<Path NS x:Name="OutlinePath" StrokeThickness="10">
            <Path.Data>
                <PathGeometry>
                    <PathGeometry.Figures>
                        <PathFigureCollection>
                            <PathFigure StartPoint="50,5">
                                <PathFigure.Segments>
                                    <PathSegmentCollection>
                                        <ArcSegment IsLargeArc="True" SweepDirection="Clockwise" Size="45,45" Point="49.99,5" />
                                    </PathSegmentCollection>
                                </PathFigure.Segments>
                            </PathFigure>
                        </PathFigureCollection>
                    </PathGeometry.Figures>
                </PathGeometry>
            </Path.Data>
        </Path>"#,
    );
    assert_eq!(outline(&object_in(&path, PROP_PATH_DATA)), "PathGeometry[PathFigure[ArcSegment]]");
}

#[test]
fn point_and_double_collections_take_items() {
    let mut errors = Vec::new();
    for (name, property) in [
        ("Polyline", PROP_POLYLINE_POINTS),
        ("Polygon", PROP_POLYGON_POINTS),
        ("PolyLineSegment", PROP_POLYLINESEGMENT_POINTS),
    ] {
        let xaml = format!("<{name} NS><{name}.Points><Point>1,2</Point><Point>3,4</Point></{name}.Points></{name}>");
        match XamlReader::load(&with_namespaces(&xaml), None) {
            Ok(shape) => {
                let points = GeometryCollections::points(&object_in(&shape, property));
                assert_eq!(points, [Point { x: 1.0, y: 2.0 }, Point { x: 3.0, y: 4.0 }], "{name}");
            }
            Err(error) => errors.push(error.to_string()),
        }
    }
    let dashes = "<Rectangle NS><Rectangle.StrokeDashArray><DoubleCollection><x:Double>2</x:Double><x:Double>1</x:Double></DoubleCollection></Rectangle.StrokeDashArray></Rectangle>";
    match XamlReader::load(&with_namespaces(dashes), None) {
        Ok(shape) => {
            let dashes = GeometryCollections::items(&object_in(&shape, PROP_SHAPE_STROKEDASHARRAY));
            assert_eq!(dashes, [Value::F64(2.0), Value::F64(1.0)]);
        }
        Err(error) => errors.push(error.to_string()),
    }
    assert!(errors.is_empty(), "{errors:#?}");
}

/// The `KeySpline` of a loaded `<SplineDoubleKeyFrame KeySpline="..."/>`, as its two control points.
fn key_spline_points(spline: &str) -> (uno_types::Point, uno_types::Point) {
    let frame = XamlReader::load(
        &format!(r#"<SplineDoubleKeyFrame xmlns="{PRESENTATION}" KeySpline="{spline}"/>"#),
        None,
    )
    .expect("loads");
    let Value::Object(spline) =
        frame.get_value(PropertyIndex(uno_meta::tables::PROP_SPLINEDOUBLEKEYFRAME_KEYSPLINE))
    else {
        panic!("KeySpline is set");
    };
    (uno_anim::KeySpline::control_point1(&spline), uno_anim::KeySpline::control_point2(&spline))
}

/// `CKeySpline::Create` from a string (winui@14364e6c core/animation/KeySpline.cpp:9-88): the
/// Fluent ProgressBar's `KeySpline="0.4, 0.0, 0.6, 1.0"`.
#[test]
fn key_spline_parses_control_points() {
    let (one, two) = key_spline_points("0.4, 0.0, 0.6, 1.0");
    assert_eq!((one.x, one.y), (0.4, 0.0));
    assert_eq!((two.x, two.y), (0.6, 1.0));
}

/// `InitFromString` takes whitespace and/or one comma between the numbers.
#[test]
fn key_spline_space_separated_pairs() {
    let (one, two) = key_spline_points("0.4,0 0.6,1");
    assert_eq!((one.x, one.y), (0.4, 0.0));
    assert_eq!((two.x, two.y), (0.6, 1.0));
}

/// A string with one control point, or a point outside [0, 1], fails the load.
#[test]
fn key_spline_malformed_is_load_error() {
    let error = load_error("<SplineDoubleKeyFrame NS\n  KeySpline=\"0.4, 0.0\"/>");
    assert_eq!(error.position().line, 2, "{error}");
    assert!(error.message().contains("0.4, 0.0"), "{error}");
    let error = load_error(r#"<SplineDoubleKeyFrame NS KeySpline="0, 0, 2, 1"/>"#);
    assert!(error.message().contains("KeySpline"), "{error}");
}

/// A TwoWay `{Binding}` on `TextBox.Text` writes when the focus is lost, as in a compiled page
/// (uno-xamlc `when_two_way_text_binding`).
#[test]
fn loaded_two_way_text_binding_writes_when_the_focus_is_lost() {
    extern "C" fn noop(_: *mut c_void) {}
    let queue = DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    });
    let page = XamlReader::load(
        &format!(
            r#"<StackPanel xmlns="{PRESENTATION}" xmlns:x="{XAML}">
                 <TextBlock x:Name="shown" Text="old"/>
                 <TextBox x:Name="editor" Text="{{Binding Text, ElementName=shown, Mode=TwoWay}}"/>
                 <Button x:Name="next"/>
               </StackPanel>"#
        ),
        None,
    )
    .expect("loads");
    let root = ContentRoot::new();
    root.set_root_visual(Some(page.clone())).expect("root visual");
    let find = |name| namescope::find_name(&page, name).expect("x:Name");
    let (shown, editor, next) = (find("shown"), find("editor"), find("next"));
    assert_eq!(TextBox::text(&editor), "old");

    assert!(UIElement::focus(&editor, FocusState::Programmatic));
    TextBox::set_text(&editor, "new").expect("Text");
    assert_eq!(TextBlock::text(&shown), Value::Str("old".into()));
    assert!(UIElement::focus(&next, FocusState::Programmatic));
    queue.pump(0).expect("pump");
    assert_eq!(TextBlock::text(&shown), Value::Str("new".into()));
}

/// The points in a list of coordinates.
fn points_of(numbers: &[f64]) -> Vec<Point> {
    numbers.chunks(2).map(|pair| Point { x: pair[0], y: pair[1] }).collect()
}

/// Uno Given_XamlReader.When_DoubleCollection
/// (uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Markup/Given_XamlReader.cs:28). The
/// half that calls XamlBindingHelper.ConvertValue calls `convert_string_to_object`, which a
/// binding uses too; the port has no XamlBindingHelper.
#[test]
fn when_double_collection() {
    let rectangle = load(r#"<Rectangle NS StrokeDashArray="1,2" />"#);
    let dashes = GeometryCollections::items(&object_in(&rectangle, PROP_SHAPE_STROKEDASHARRAY));
    assert_eq!(dashes, [Value::F64(1.0), Value::F64(2.0)]);

    let converted = uno_xaml::type_registry::convert_string_to_object("1,2", uno_meta::tables::TYPE_DOUBLECOLLECTION);
    let Some(Value::Object(converted)) = converted else { panic!("no DoubleCollection") };
    assert_eq!(GeometryCollections::items(&converted), [Value::F64(1.0), Value::F64(2.0)]);
}

/// Uno Given_XamlReader.When_PointCollection (the same file, line 110), with the same change.
#[test]
fn when_point_collection() {
    let expected = points_of(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
    let polygon = load(r#"<Polygon NS Points="0,1 2,3 4,5" />"#);
    assert_eq!(GeometryCollections::points(&object_in(&polygon, PROP_POLYGON_POINTS)), expected);

    let converted = uno_xaml::type_registry::convert_string_to_object("0,1 2,3 4,5", uno_meta::tables::TYPE_POINTCOLLECTION);
    let Some(Value::Object(converted)) = converted else { panic!("no PointCollection") };
    assert_eq!(GeometryCollections::points(&converted), expected);
}

#[test]
fn every_property_of_type_point_collection_takes_text() {
    for (name, property) in [
        ("Polyline", PROP_POLYLINE_POINTS),
        ("PolyLineSegment", PROP_POLYLINESEGMENT_POINTS),
        ("PolyBezierSegment", uno_meta::tables::PROP_POLYBEZIERSEGMENT_POINTS),
        ("PolyQuadraticBezierSegment", uno_meta::tables::PROP_POLYQUADRATICBEZIERSEGMENT_POINTS),
    ] {
        let shape = load(&format!(r#"<{name} NS Points="1,2 3 4"/>"#));
        let points = GeometryCollections::points(&object_in(&shape, property));
        assert_eq!(points, points_of(&[1.0, 2.0, 3.0, 4.0]), "{name}");
    }
}

/// WinUI makes the collection of an unset StrokeDashArray on demand
/// (winui@14364e6c src/dxaml/xcp/tools/XCPTypesAutoGen/XamlOM/Model/Microsoft.UI.Xaml.Shapes.cs:99).
#[test]
fn stroke_dash_array_takes_items_without_a_collection() {
    let rectangle = load("<Rectangle NS><Rectangle.StrokeDashArray><x:Double>2</x:Double><x:Double>1</x:Double></Rectangle.StrokeDashArray></Rectangle>");
    let dashes = GeometryCollections::items(&object_in(&rectangle, PROP_SHAPE_STROKEDASHARRAY));
    assert_eq!(dashes, [Value::F64(2.0), Value::F64(1.0)]);
}

/// The list is there from the first read on (winui@14364e6c src/dxaml/xcp/dxaml/lib/ScrollViewer_Partial.cpp:6417).
#[test]
fn zoom_snap_points_take_items() {
    let sv = load("<ScrollViewer NS><ScrollViewer.ZoomSnapPoints><x:Double>1</x:Double><x:Double>2.5</x:Double></ScrollViewer.ZoomSnapPoints></ScrollViewer>");
    let points = GeometryCollections::items(&object_in(&sv, uno_meta::tables::PROP_SCROLLVIEWER_ZOOMSNAPPOINTS));
    assert_eq!(points, [Value::F64(1.0), Value::F64(2.5)]);
}

/// The row heights and the column widths of `grid`.
fn definitions(grid: &DependencyObject) -> [Vec<GridLength>; 2] {
    let rows = Grid::row_definitions(grid);
    let columns = Grid::column_definitions(grid);
    [
        (0..).map_while(|index| RowDefinitionCollection::get(&rows, index)).map(|row| RowDefinition::height(&row)).collect(),
        (0..).map_while(|index| ColumnDefinitionCollection::get(&columns, index)).map(|column| ColumnDefinition::width(&column)).collect(),
    ]
}

/// Uno Given_XamlReader.When_Grid_Uses_New_Succinct_Syntax
/// (uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_Xaml_Markup/XamlReaderTests/Given_XamlReader.cs:817),
/// with the XAML of When_Grid_Uses_New_Succinct_Syntax.xamltest, and the column definitions of the
/// WinUI sample (winui@14364e6c src/controls/dev/Breadcrumb/TestUI/BreadcrumbBarPage.xaml:88).
#[test]
fn when_grid_uses_new_succinct_syntax() {
    let star = |value| GridLength { value, unit: GridUnitType::Star };
    let pixel = |value| GridLength { value, unit: GridUnitType::Pixel };
    let page = load(
        r#"<Page NS Name="rootPage">
          <Grid
            x:Name="grid"
            ColumnDefinitions="1*, 2*, Auto, *, 300"
            RowDefinitions="1*, Auto, 25, 14, 20"
            />
        </Page>"#,
    );
    let grid = FrameworkElement::find_name(&page, "grid").expect("grid");
    let [rows, columns] = definitions(&grid);
    assert_eq!(rows, [star(1.0), GridLength::AUTO, pixel(25.0), pixel(14.0), pixel(20.0)]);
    assert_eq!(columns, [star(1.0), star(2.0), GridLength::AUTO, star(1.0), pixel(300.0)]);

    let grid = load(r#"<Grid NS ColumnDefinitions="*, 500px"><Grid.RowDefinitions>Auto,*</Grid.RowDefinitions></Grid>"#);
    assert_eq!(definitions(&grid), [vec![GridLength::AUTO, star(1.0)], vec![star(1.0), pixel(500.0)]]);
}

// CParser (winui@14364e6c parser.cpp:288): InitializeComponent may run after a Page
// has already entered a live Frame, including when the app supplies an event connector.
fn adaptive_page(extra_setter: &str) -> String {
    with_namespaces(&format!(
        r#"<Page NS>
             <Grid>
               <VisualStateManager.VisualStateGroups>
                 <VisualStateGroup>
                   <VisualState x:Name="Wide">
                     <VisualState.StateTriggers>
                       <AdaptiveTrigger MinWindowWidth="900"/>
                     </VisualState.StateTriggers>
                     <VisualState.Setters>
                       {extra_setter}
                       <Setter Target="column.Width" Value="420"/>
                     </VisualState.Setters>
                   </VisualState>
                 </VisualStateGroup>
               </VisualStateManager.VisualStateGroups>
               <Border x:Name="column" Width="300"/>
             </Grid>
           </Page>"#
    ))
}

fn dispatcher() -> DispatcherQueue {
    extern "C" fn noop(_: *mut c_void) {}
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: std::ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn window_size(width: f32) -> uno_types::SizeF {
    uno_types::SizeF { width, height: 720.0 }
}

fn live_page() -> (ContentRoot, Strong<DependencyObject>) {
    let root = ContentRoot::new();
    root.set_size(window_size(1024.0));
    let page = uno_element::Page::create();
    root.set_root_visual(Some(page.clone())).expect("empty page");
    uno_element::update_layout(&root).expect("first frame");
    (root, page)
}

fn column_width(page: &DependencyObject) -> Value {
    namescope::find_name(page, "column").expect("column").get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH))
}

#[test]
fn a_component_loaded_into_a_live_page_starts_its_state_triggers() {
    let _queue = dispatcher();
    let (root, page) = live_page();
    XamlReader::load_into_with_options(&adaptive_page(""), None, &uno_xaml::ParseOptions::untrusted(), Some(&page))
        .expect("initialize component");
    uno_element::update_layout(&root).expect("next frame");
    assert_eq!(column_width(&page), Value::F64(420.0));
}

#[test]
fn a_component_loaded_with_events_into_a_live_page_starts_its_state_triggers() {
    let _queue = dispatcher();
    let (root, page) = live_page();
    let xaml = adaptive_page("").replace("</Grid>", r#"<Button Click="OnClick"/></Grid>"#);
    XamlReader::load_into_with_events(&xaml, None, &uno_xaml::ParseOptions::untrusted(), &page,
        |_, _, event, handler| event.0 == uno_meta::tables::EVENT_BUTTONBASE_CLICK && handler == "OnClick",
    ).expect("initialize component with events");
    uno_element::update_layout(&root).expect("next frame");
    assert_eq!(column_width(&page), Value::F64(420.0));
}

#[test]
fn the_entering_decides_the_state_again() {
    let _queue = dispatcher();
    let wide = ContentRoot::new();
    wide.set_size(window_size(1024.0));
    let narrow = ContentRoot::new();
    narrow.set_size(window_size(360.0));
    narrow.set_root_visual(Some(Grid::create())).expect("narrow window");
    let page = XamlReader::load(&adaptive_page(""), None).expect("detached page");
    assert_eq!(column_width(&page), Value::F64(300.0));
    wide.set_root_visual(Some(page.clone())).expect("enter wide window");
    assert_eq!(column_width(&page), Value::F64(420.0));
    wide.set_size(window_size(899.0));
    assert_eq!(column_width(&page), Value::F64(300.0));
    wide.set_size(window_size(900.0));
    assert_eq!(column_width(&page), Value::F64(420.0));
}

#[test]
fn a_state_with_a_missing_target_keeps_the_page() {
    let _queue = dispatcher();
    let root = ContentRoot::new();
    root.set_size(window_size(1024.0));
    root.set_root_visual(Some(Grid::create())).expect("wide window");
    let xaml = adaptive_page(r#"<Setter Target="missing.Width" Value="100"/>"#);
    let page = XamlReader::load(&xaml, None).expect("a missing target does not abort the load");
    assert_eq!(column_width(&page), Value::F64(420.0));
    root.set_root_visual(Some(page.clone())).expect("show page");
    uno_element::update_layout(&root).expect("next frame");
    assert_eq!(column_width(&page), Value::F64(420.0));
}

#[test]
fn without_a_window_the_parser_leaves_triggers_for_tree_entry() {
    let _queue = dispatcher();
    let xaml = adaptive_page("").replace("MinWindowWidth=\"900\"", "MinWindowWidth=\"0\"");
    let page = XamlReader::load(&xaml, None).expect("page before startup");
    assert_eq!(column_width(&page), Value::F64(300.0));
    let root = ContentRoot::new();
    root.set_size(window_size(360.0));
    root.set_root_visual(Some(page.clone())).expect("first window");
    assert_eq!(column_width(&page), Value::F64(420.0));
}

// CParser::CreateNamescope (winui@14364e6c parser.cpp:303-325) makes the parse root
// the owner. The same markup written inline shares the surrounding names.
fn inline_control(tag: &str) -> Strong<DependencyObject> {
    load(&format!(r#"<Page NS>
        <StackPanel x:Name="Outer">
            <{tag} x:Name="Inline">
                <Grid>
                    <VisualStateManager.VisualStateGroups>
                        <VisualStateGroup>
                            <VisualState x:Name="On">
                                <VisualState.Setters>
                                    <Setter Target="Label.Text" Value="on"/>
                                </VisualState.Setters>
                            </VisualState>
                        </VisualStateGroup>
                    </VisualStateManager.VisualStateGroups>
                    <TextBlock Name="Label" Text="off"/>
                </Grid>
            </{tag}>
            <Border x:Name="After"/>
        </StackPanel>
    </Page>"#))
}

#[test]
fn the_states_of_an_inline_user_control_work() {
    let page = inline_control("UserControl");
    let control = FrameworkElement::find_name(&page, "Inline").unwrap();
    let label = FrameworkElement::find_name(&page, "Label").unwrap();
    assert_eq!(TextBlock::text(&label), Value::Str("off".into()));
    assert!(uno_element::VisualStateManager::go_to_state(&control, "On", false));
    assert_eq!(TextBlock::text(&label), Value::Str("on".into()));
    assert!(FrameworkElement::find_name(&control, "Label").unwrap().ptr_eq(&label));
    assert!(FrameworkElement::find_name(&label, "Outer").unwrap().ptr_eq(&control.parent().unwrap()));
}

#[test]
fn an_inline_page_finds_its_names() {
    let page = inline_control("Page");
    let nested = FrameworkElement::find_name(&page, "Inline").unwrap();
    let label = FrameworkElement::find_name(&page, "Label").unwrap();
    assert!(uno_element::VisualStateManager::go_to_state(&nested, "On", false));
    assert_eq!(TextBlock::text(&label), Value::Str("on".into()));
    assert!(FrameworkElement::find_name(&nested, "Label").unwrap().ptr_eq(&label));
    assert!(FrameworkElement::find_name(&label, "Outer").is_none());
    assert!(FrameworkElement::find_name(&nested, "After").is_none());
}

#[test]
fn two_components_with_the_same_names_do_not_meet() {
    let page = load(r#"<Page NS><StackPanel x:Name="Outer"/></Page>"#);
    let outer = FrameworkElement::find_name(&page, "Outer").unwrap();
    let children = Panel::children(&outer).unwrap();
    let attach = |xaml| {
        let control = load(xaml);
        UIElementCollection::append(&children, Value::Object(control.clone())).unwrap();
        assert!(FrameworkElement::find_name(&control, "Outer").is_none());
        control
    };
    let child = || {
        let control = attach(r#"<UserControl NS><Border x:Name="Part"/></UserControl>"#);
        let part = FrameworkElement::find_name(&control, "Part").unwrap();
        assert!(part.parent().unwrap().ptr_eq(&control));
        assert!(FrameworkElement::find_name(&part, "Outer").is_none());
        part
    };
    assert!(!child().ptr_eq(&child()));
    assert!(FrameworkElement::find_name(&page, "Part").is_none());
    attach("<UserControl NS/>");
}

#[test]
fn the_same_name_in_a_page_and_in_an_inline_user_control_is_an_error() {
    let text = with_namespaces(r#"<Page NS
      x:Name="Repeated">
    <UserControl>
        <Border x:Name="Repeated"/>
    </UserControl>
</Page>"#);
    let error = XamlReader::load(&text, None).err().expect("duplicate name");
    assert_eq!((error.position().line, error.position().column), (4, 9));
    assert_eq!(error.message(), r#"x:Name 'Repeated': DuplicateName("Repeated")"#);
}

#[test]
fn an_inline_page_replaces_a_deferred_name_in_both_tables() {
    let page = load(r#"<Page NS><Page x:Name="Inner">
        <Border x:Load="False" x:Name="Later"><Border x:Name="Child"/></Border>
    </Page></Page>"#);
    let inner = FrameworkElement::find_name(&page, "Inner").unwrap();
    let later = FrameworkElement::find_name(&inner, "Later").unwrap();
    assert_eq!(later.type_index(), TypeIndex(TYPE_BORDER));
    assert!(FrameworkElement::find_name(&page, "Later").unwrap().ptr_eq(&later));
    assert!(FrameworkElement::find_name(&inner, "Child").unwrap().ptr_eq(&Border::child(&later).unwrap()));
}
